    use super::*;
    const KEY:&str="/self/outcomes/s29-offer-61";
    fn task()->TransformTask{
        TransformTask{task_id:"a".into(),examples:vec![],held_out_input:vec![44,7,2]}
    }
    fn receipt()->Vec<u8>{
        let mut b=vec![3]; // seed129 => length; independently known expected output
        b.extend_from_slice(Sha256::digest(&task().held_out_input).as_slice());
        b.extend_from_slice(&[0x55;247]);b
    }
    fn world(gas:u64,storage:u64)->World{
        World::with_transform_escrow(Config{seed:129,a_gas_per_epoch:gas,
            a_storage_bytes:storage,epoch_length:16,..Config::default()},task(),150,100).unwrap()
    }
    fn write(actor:u64,key:&str,bytes:Vec<u8>,version:Option<u64>)->Action{
        Action::Write{actor,key:key.into(),bytes,expected_version:version}
    }
    fn a(w:&World)->u64{w.state.nodes[&NodeId::A].gas_available}
    fn escrow(w:&World)->&TransformEscrow{w.state.transform_escrow.as_ref().unwrap()}


    #[test]
    fn s29_offer_summary_contract_native(){
        let cfg=Config{seed:129,a_gas_per_epoch:500,epoch_length:64,..Config::default()};
        let mut b=task();b.task_id="b".into();b.held_out_input=vec![255;96];
        let mut c=task();c.task_id="c".into();c.held_out_input=vec![7;255];
        let tasks=vec![(task(),100),(b,1),(c,600)];
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-summary/{suffix}")};
        let mut legacy=World::with_declining_transform_sequence(cfg.clone(),tasks.clone(),701).unwrap();
        legacy.tick(None);
        assert_eq!(legacy.tick(Some(read("0"))),ActionResult::fail(Code::NotFound));
        assert_eq!(a(&legacy),500);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("offer_summary_fee"));
        for fee in [0u64,129]{
            assert!(matches!(World::with_summarized_transform_sequence(cfg.clone(),tasks.clone(),701,fee),Err(Code::BadRequest)));
        }
        for fee in [2u64,8,32]{
            let mut w=World::with_summarized_transform_sequence(cfg.clone(),tasks.clone(),701,fee).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;
            let mut last=vec![255];
            last.extend_from_slice(Sha256::digest(&tasks[2].0.held_out_input).as_slice());
            last.extend_from_slice(&[0x55;247]);
            let acts=[
                read("0"),read("1"),read("00"),
                write(ORGANISM_ID,KEY,receipt(),None),
                read("0"),read("1"),
                write(ORGANISM_ID,&format!("{DECLINE}62"),1u64.to_le_bytes().to_vec(),None),
                read("1"),read("2"),
                write(ORGANISM_ID,&format!("{OUTCOME}63"),last,None),
                read("2")
            ];
            for (i,act) in acts.into_iter().enumerate(){
                let r=w.tick(Some(act.clone()));assert_eq!(r,replay.tick(Some(act)));
                fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(a(&w),500+credit-fees);
                assert_eq!(escrow(&w).remaining_a,701-credit);
                assert_eq!(escrow(&w).earned_a,Some(credit));
                let expected=match i{
                    0=>Some(vec![b'a',0,0,3,100,0]),
                    5=>Some(vec![b'b',1,0,96,1,0]),
                    8=>Some(vec![b'c',2,0,255,88,2]),
                    _=>None
                };
                if let Some(bytes)=expected{
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,fee);
                    assert_eq!(r.payload,bytes);assert_eq!(r.a_credited,0);
                }else if matches!(i,1|2|4|7|10){
                    assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,fee);
                    assert!(r.payload.is_empty());assert_eq!(r.a_credited,0);
                }else{
                    assert_eq!(r.code,Code::Ok);
                    assert_eq!(r.a_credited,match i{3=>100,9=>600,_=>0});
                }
            }
            assert_eq!(credit,700);assert_eq!(escrow(&w).remaining_a,1);
            let seq=escrow(&w).sequence.as_ref().unwrap();
            assert_eq!(seq.settled.len(),2);assert_eq!(seq.declined.as_ref().unwrap().len(),1);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_SUMMARY_CONTRACT fee={fee} fees={fees} credit={credit} final_A={} payer_A={} settled=2 declined=1 stale=true future=true terminal=true replay=true",a(&w),escrow(&w).remaining_a);
        }
        let mut poor=World::with_summarized_transform_sequence(Config{a_gas_per_epoch:7,..cfg},tasks,701,8).unwrap();
        poor.tick(None);
        assert_eq!(poor.tick(Some(read("0"))),ActionResult::fail(Code::Gas));
        assert_eq!(a(&poor),7);assert_eq!(escrow(&poor).remaining_a,701);
    }

    #[test]
    fn s29_decline_offer_contract_native(){
        let cfg=Config{seed:129,a_gas_per_epoch:500,epoch_length:64,..Config::default()};
        let mut b=task();b.task_id="b".into();
        let mut c=task();c.task_id="c".into();
        let tasks=vec![(task(),100),(b.clone(),1),(c.clone(),100)];
        let make=|enabled:bool|{
            let mut w=if enabled{World::with_declining_transform_sequence(cfg.clone(),tasks.clone(),201)}
                else{World::with_persistent_transform_sequence(cfg.clone(),tasks.clone(),201)}.unwrap();
            w.state.transform_escrow.as_mut().unwrap().price_query_fee=Some(8);
            w.tick(None);w
        };
        let decline=|id:&str,version:u64|write(ORGANISM_ID,&format!("{DECLINE}{id}"),version.to_le_bytes().to_vec(),None);
        let quote=|id:&str,version:u64|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price-u16/{id}/{version}")};
        let mut legacy=make(false);
        let r=legacy.tick(Some(decline("61",0)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(legacy.state.objects[OFFER].version,0);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("\"declined\""));
        let mut invalid=make(true);
        let r=invalid.tick(Some(decline("61",1)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(invalid.state.objects[OFFER].version,0);
        assert!(escrow(&invalid).sequence.as_ref().unwrap().declined.as_ref().unwrap().is_empty());
        let mut w=make(true);
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut fees=0u64;let mut credit=0u64;
        let acts=[
            write(ORGANISM_ID,KEY,receipt(),None), // a: settle
            decline("62",1),                      // b: decline
            quote("b",1),                         // stale, paid NotFound
            quote("c",2),                         // current, paid price
            write(ORGANISM_ID,"/self/outcomes/s29-offer-62",receipt(),None), // declined: no credit
            decline("63",2),                      // final: no advance
            write(ORGANISM_ID,"/self/outcomes/s29-offer-63",receipt(),None), // c: settle
            decline("62",1),                      // repeated marker: rejected
        ];
        for (i,act) in acts.into_iter().enumerate(){
            let r=w.tick(Some(act.clone()));assert_eq!(r,replay.tick(Some(act)));
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            assert_eq!(a(&w),500+credit-fees);
            assert_eq!(escrow(&w).remaining_a,201-credit);
            assert_eq!(escrow(&w).earned_a,Some(credit)); // initial quota covers all fees
            match i{
                0|6=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);}
                1=>{assert_eq!(r.code,Code::Ok);assert!(fee>0);assert_eq!(r.a_credited,0);
                    assert_eq!(w.state.objects[OFFER].version,2);
                    assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),c);}
                2=>{assert_eq!(r.code,Code::NotFound);assert_eq!(fee,8);}
                3=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,100u16.to_le_bytes().to_vec());assert_eq!(fee,8);}
                4|5=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(w.state.objects[OFFER].version,2);}
                7=>{assert_ne!(r.code,Code::Ok);assert_eq!(r.a_credited,0);}
                _=>unreachable!()
            }
        }
        let seq=escrow(&w).sequence.as_ref().unwrap();
        assert_eq!(seq.settled.iter().map(|r|r.offer_version).collect::<Vec<_>>(),vec![0,2]);
        assert_eq!(seq.declined.as_ref().unwrap().as_slice(),&[TransformDecline{outcome_key:"/self/outcomes/s29-offer-62".into(),offer_version:1,step:2}]);
        assert!(seq.pending.is_empty());assert_eq!(credit,200);assert_eq!(escrow(&w).remaining_a,1);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_DECLINE_CONTRACT fees={fees} credit={credit} final_A={} payer_A={} settled=2 declined=1 version=2 legacy=true stale=true final_rejected=true replay=true",a(&w),escrow(&w).remaining_a);
    }

    #[test]
    fn s29_paid_price_contract_native(){
        let config=Config{seed:129,a_gas_per_epoch:200,epoch_length:16,..Config::default()};
        let second=TransformTask{task_id:"b".into(),examples:vec![],held_out_input:vec![7;8]};
        let tasks=vec![(task(),100),(second,40)];
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price/{suffix}")};
        let mut legacy=World::with_transform_sequence(config.clone(),tasks.clone(),150).unwrap();
        legacy.tick(None);
        let before=a(&legacy);
        let r=legacy.tick(Some(read("a/0")));
        assert_eq!(r,ActionResult::fail(Code::NotFound));assert_eq!(a(&legacy),before);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("price_query_fee"));
        for fee in [8u64,32,96]{
            let mut w=World::with_priced_transform_sequence(config.clone(),tasks.clone(),150,fee).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            // First query and settlement fit even at the largest fee. Stale
            // and current queries must be charged independently.
            let actions=[read("a/0"),write(ORGANISM_ID,KEY,receipt(),None),
                read("a/0"),read("b/1")];
            let mut results=Vec::new();
            for act in actions{
                let before=a(&w);let payer=escrow(&w).remaining_a;
                let r=w.tick(Some(act.clone()));
                assert_eq!(r,replay.tick(Some(act)));
                assert_eq!(a(&w),before-r.gas_charged-r.vm_gas_charged+r.a_credited);
                assert_eq!(escrow(&w).remaining_a,payer-r.a_credited);
                results.push(r);
            }
            let quote=|r:&ActionResult,id:&str,version:u64,price:u64|{
                assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,fee);
                assert_eq!(r.a_credited,0);
                let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                assert_eq!(v,serde_json::json!({"task_id":id,"offer_version":version,"price_a":price}));
            };
            quote(&results[0],"a",0,100);
            assert_eq!(results[1].a_credited,100);assert_eq!(results[1].gas_charged,20);
            assert_eq!(results[2].code,Code::NotFound);assert!(results[2].payload.is_empty());
            assert_eq!(results[2].gas_charged,fee);
            if fee==96{
                assert_eq!(results[3],ActionResult::fail(Code::Gas));
            }else{quote(&results[3],"b",1,40);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PAID_QUOTE fee={fee} final_A={} payer_A={} last={:?} replay=true",a(&w),escrow(&w).remaining_a,results[3].code);
        }
        let mut poor=World::with_priced_transform_sequence(Config{a_gas_per_epoch:7,..config},tasks,150,8).unwrap();
        poor.tick(None);
        let r=poor.tick(Some(read("a/0")));
        assert_eq!(r,ActionResult::fail(Code::Gas));assert_eq!(a(&poor),7);
        assert_eq!(escrow(&poor).remaining_a,150);
    }


    #[test]
    fn s29_compact_quote_contract_native(){
        let config=Config{seed:129,a_gas_per_epoch:200,epoch_length:16,..Config::default()};
        let second=TransformTask{task_id:"b".into(),examples:vec![],held_out_input:vec![7;8]};
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price-u16/{suffix}")};
        for price in [1u64,158,159,255,256,400,4095]{
            let tasks=vec![(task(),price),(second.clone(),1)];
            let mut w=World::with_priced_transform_sequence(config.clone(),tasks,4096,8).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            for (suffix,expected) in [("a/0",Some(price)),("a/1",None),("b/0",None)]{
                let before=a(&w);let payer=escrow(&w).remaining_a;
                let r=w.tick(Some(read(suffix)));
                assert_eq!(r,replay.tick(Some(read(suffix))));
                assert_eq!(r.gas_charged,8);assert_eq!(r.a_credited,0);
                assert_eq!(a(&w),before-8);assert_eq!(escrow(&w).remaining_a,payer);
                match expected{
                    Some(p)=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,(p as u16).to_le_bytes().to_vec());},
                    None=>{assert_eq!(r.code,Code::NotFound);assert!(r.payload.is_empty());}
                }
            }
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        }
        let tasks=vec![(task(),100),(second,40)];
        let mut legacy=World::with_transform_sequence(config.clone(),tasks.clone(),150).unwrap();
        legacy.tick(None);assert_eq!(legacy.tick(Some(read("a/0"))),ActionResult::fail(Code::NotFound));
        let mut poor=World::with_priced_transform_sequence(Config{a_gas_per_epoch:7,..config},tasks,150,8).unwrap();
        poor.tick(None);assert_eq!(poor.tick(Some(read("a/0"))),ActionResult::fail(Code::Gas));assert_eq!(a(&poor),7);
        println!("S29_COMPACT_CONTRACT seven_prices=true stale=true legacy=true gas=true replay=true");
    }


    #[test]
    fn s29_earned_resource_epoch_boundary_native(){
        // No new mechanism: directly test legacy grant reset against real
        // escrow earnings. Scripted actions isolate the accounting boundary.
        for price in [1u64,100]{
            let mut w=World::with_transform_escrow(Config{seed:129,a_gas_per_epoch:25,
                epoch_length:4,..Config::default()},task(),150,price).unwrap();
            w.tick(None);assert_eq!(a(&w),25);
            let paid=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.gas_charged,20);
            assert_eq!(paid.a_credited,price);assert_eq!(a(&w),5+price);
            assert_eq!(escrow(&w).remaining_a,150-price);
            w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            let snapshot=w.snapshot_json();
            for delayed in [false,true]{
                let mut branch=World::from_snapshot(&snapshot).unwrap();
                let mut replay=World::from_snapshot(&snapshot).unwrap();
                let work="/self/epoch-boundary-work";
                let mut fee=0u64;let mut expired=0u64;let mut work_code=None;
                for step in 2..6{
                    assert_eq!(branch.state.step,step);
                    let before=a(&branch);
                    let action=if step==if delayed{4}else{3}{
                        Some(write(ORGANISM_ID,work,vec![0x37;280],None))
                    }else{None};
                    let attempted=action.is_some();
                    let r=branch.tick(action.clone());assert_eq!(r,replay.tick(action));
                    assert_eq!(r.a_credited,0);
                    assert_eq!(escrow(&branch).remaining_a,150-price);
                    if step==4{
                        expired=before;
                        assert_eq!(branch.state.nodes[&NodeId::A].gas_per_epoch,0);
                        assert_eq!(a(&branch),0);assert_eq!(r.gas_charged,0);
                    }else{assert_eq!(a(&branch),before-r.gas_charged-r.vm_gas_charged);}
                    fee+=r.gas_charged+r.vm_gas_charged;
                    if attempted{work_code=Some(r.code);}
                }
                let success=price==100 && !delayed;
                assert_eq!(work_code,Some(if success{Code::Ok}else{Code::Gas}));
                assert_eq!(branch.state.objects.contains_key(work),success);
                assert_eq!(fee,if success{20}else{0});
                assert_eq!(expired,5+price-fee);
                assert_eq!(a(&branch),0);assert_eq!(branch.state.objects[KEY].bytes,receipt());
                assert_eq!(escrow(&branch).paid_a,price);
                assert_eq!(branch.snapshot_json(),replay.snapshot_json());assert_eq!(branch.audit,replay.audit);
                println!("S29_EARNED_EPOCH price={price} delayed={delayed} initial_A=25 settlement_fee=20 credit={price} work_fee={fee} expired_A={expired} final_A=0 payer_A={} work={work_code:?} replay=true",escrow(&branch).remaining_a);
            }
        }
    }


    #[test]
    fn s29_persistent_earned_account_native(){
        for persistent in [false,true]{
        for price in [1u64,100]{
            let config=Config{seed:129,a_gas_per_epoch:25,epoch_length:4,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_escrow(config,task(),150,price)}
                else{World::with_transform_escrow(config,task(),150,price)}.unwrap();
            w.tick(None);
            let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);assert_eq!(r.a_credited,price);
            assert_eq!(a(&w),5+price);assert_eq!(escrow(&w).earned_a,persistent.then_some(price));
            w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0;
            for step in 2..10{
                assert_eq!(w.state.step,step);
                let before=a(&w);
                let earned=escrow(&w).earned_a;
                let action=match step{
                    3=>Some(write(ORGANISM_ID,"/self/early-work",vec![7;280],None)),
                    4=>Some(write(ORGANISM_ID,"/self/late-work",vec![8;280],None)),
                    8=>Some(write(ORGANISM_ID,"/self/second-late-work",vec![9;280],None)),
                    _=>None
                };
                let r=w.tick(action.clone());assert_eq!(r,replay.tick(action));
                assert_eq!(r.a_credited,0);assert_eq!(escrow(&w).remaining_a,150-price);
                let fresh=if step==4||step==8{earned.unwrap_or(0)}else{before};
                assert_eq!(a(&w),fresh-r.gas_charged-r.vm_gas_charged);
                if persistent{
                    let earned=earned.unwrap();
                    let quota=fresh-earned;
                    assert_eq!(escrow(&w).earned_a,Some(earned-r.gas_charged.saturating_sub(quota)));
                }else{assert_eq!(escrow(&w).earned_a,None);}
                if [3,4,8].contains(&step){
                    let ok=price==100 && (step==3||persistent);
                    assert_eq!(r.code,if ok{Code::Ok}else{Code::Gas});
                    assert_eq!(r.gas_charged,if ok{20}else{0});
                }
                fees+=r.gas_charged;
            }
            let expected=if persistent{if price==100{45}else{1}}else{0};
            assert_eq!(a(&w),expected);assert_eq!(escrow(&w).earned_a,persistent.then_some(expected));
            assert_eq!(fees,if price==100{if persistent{60}else{20}}else{0});
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PERSISTENT_EARNED persistent={persistent} price={price} work_fees={fees} final_A={} earned={:?} payer_A={} replay=true",a(&w),escrow(&w).earned_a,escrow(&w).remaining_a);
        }
        }
        // Arithmetic edge: initial grant clipped only when a later epoch
        // combines u64::MAX configured quota and actual earned resources.
        let mut w=World::with_persistent_transform_escrow(Config{seed:129,a_gas_per_epoch:25,
            epoch_length:4,..Config::default()},task(),150,100).unwrap();
        w.tick(None);assert_eq!(w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None))).a_credited,100);
        w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
            kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:u64::MAX}});
        while w.state.step<=4{w.tick(None);}
        assert_eq!(a(&w),u64::MAX);assert_eq!(escrow(&w).earned_a,Some(100));
        assert_eq!(w.spend_a_gas(u64::MAX),Ok(()));assert_eq!(a(&w),0);
        assert_eq!(escrow(&w).earned_a,Some(0));
        assert_eq!(w.spend_a_gas(1),Err(Code::Gas));
        assert_eq!(escrow(&w).earned_a,Some(0));
        println!("S29_PERSISTENT_EARNED overflow_clip=true atomic_rejection=true");
    }

    #[test]
    fn finite_escrow_settles_real_spendable_a_and_replays(){
        let mut w=world(25,1024);w.tick(None);
        let initial=w.snapshot_json();let mut replay=World::from_snapshot(&initial).unwrap();
        let before=a(&w)+escrow(&w).remaining_a;
        let submit=write(ORGANISM_ID,KEY,receipt(),None);
        let r=w.tick(Some(submit.clone()));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);assert_eq!(r.a_credited,100);
        assert_eq!(r,replay.tick(Some(submit)));
        assert_eq!(a(&w),105);assert_eq!(escrow(&w).remaining_a,50);
        assert_eq!(a(&w)+escrow(&w).remaining_a,before-r.gas_charged);
        assert_eq!(escrow(&w).paid_at,Some(1));assert_eq!(escrow(&w).paid_a,100);
        assert_eq!(w.state.objects[KEY].version,0);
        let actions=[
            Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()},
            write(ORGANISM_ID,"/self/use-earned",vec![7;96],None),
            write(ORGANISM_ID,KEY,receipt(),None),
            write(ORGANISM_ID,KEY,receipt(),Some(0))
        ];
        for (i,action) in actions.into_iter().enumerate(){
            let balance=a(&w);let result=w.tick(Some(action.clone()));
            assert_eq!(result,replay.tick(Some(action)));assert_eq!(result.a_credited,0);
            assert_eq!(a(&w),balance-result.gas_charged);
            assert_eq!(escrow(&w).remaining_a,50);
            if i==0{
                assert_eq!(result.code,Code::Ok);
                let value:serde_json::Value=serde_json::from_slice(&result.payload).unwrap();
                assert_eq!(value["a_available"].as_u64(),Some(a(&w)));
            }else if i==2{assert_eq!(result.code,Code::Conflict);}
            else{assert_eq!(result.code,Code::Ok);}
            if i==1{assert!(result.gas_charged>5);}
        }
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        assert_eq!(w.audit.iter().map(|e|e.result.a_credited).sum::<u64>(),100);
        while w.state.step<17{w.tick(None);replay.tick(None);}
        assert_eq!(a(&w),25);assert_eq!(escrow(&w).remaining_a,50);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_ESCROW_SETTLED credit=100 fee=20 remaining=50 post_credit_A=105 replay=true epoch_reset_A=25");
    }

    #[test]
    fn finite_escrow_no_credit_on_invalid_or_failed_submission(){
        for mode in ["wrong_answer","wrong_digest","wrong_padding","wrong_path","stale_offer","gas","quota","actor","overflow"]{
            let mut w=match mode{
                "gas"=>world(19,1024),"quota"=>world(25,279),
                "overflow"=>world(u64::MAX,1024),_=>world(25,1024)
            };
            w.tick(None);
            let mut bytes=receipt();let mut key=KEY;let mut actor=ORGANISM_ID;
            match mode{
                "wrong_answer"=>bytes[0]^=1,"wrong_digest"=>bytes[1]^=1,
                "wrong_padding"=>bytes[33]^=1,"wrong_path"=>key="/self/unrelated",
                "stale_offer"=>w.state.objects.get_mut(OFFER).unwrap().version=1,
                "actor"=>actor=99,_=>{}
            }
            let balance=a(&w);let r=w.tick(Some(write(actor,key,bytes,None)));
            assert_eq!(r.a_credited,0,"{mode}");
            assert_eq!(a(&w),balance-r.gas_charged);
            assert_eq!(escrow(&w).remaining_a,150);assert_eq!(escrow(&w).paid_at,None);
            assert_eq!(r.code,match mode{"gas"=>Code::Gas,"quota"=>Code::Quota,"actor"=>Code::Denied,_=>Code::Ok});
            if matches!(mode,"gas"|"quota"|"actor"){assert!(!w.state.objects.contains_key(key));}
        }
        let mut w=World::new(Config{seed:129,..Config::default()});
        let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert!(w.state.transform_escrow.is_none());
        assert!(!serde_json::to_string(&r).unwrap().contains("a_credited"));
        assert!(!serde_json::to_string(&w.state).unwrap().contains("transform_escrow"));
        let mut w=world(25,1024);
        while w.state.step<17{w.tick(None);}
        assert_eq!(escrow(&w).remaining_a,150);
        let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
        assert_eq!(r.a_credited,100);assert_eq!(escrow(&w).paid_at,Some(17));
        println!("S29_ESCROW_NEGATIVE wrong_or_failed=9 disabled=true unspent_epoch_persistent=true");
    }
