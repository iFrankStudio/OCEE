    use super::*;
    fn source(version:u64,delta:u8)->TableSource{
        let bytes=(0..16u8).rev().flat_map(|tag|{
            let mut v=vec![tag,0,29];v.extend((0..29u8).map(|x|x.wrapping_add(tag).wrapping_add(delta)));v
        }).collect();TableSource{version,bytes}
    }
    fn world(gas:u64)->World{
        let cfg=Config{epoch_length:128,a_gas_per_epoch:gas,..Config::default()};
        World::with_table_escrow(cfg,vec![source(7,0),source(8,13)],
            vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
                 TableDemand{nonce:[2;16],tag:3,version:8,price:100}],201).unwrap()
    }
    fn write(k:String,bytes:Vec<u8>,expected_version:Option<u64>)->Action{
        Action::Write{actor:ORGANISM_ID,key:k,bytes,expected_version}
    }


    #[test]
    fn s29_table_commitment_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:3,version:8,price:100}];
        let read=||Action::Read{actor:ORGANISM_ID,key:"/sys/table-commitment".into()};
        let mut legacy=World::with_carrying_table_escrow(cfg.clone(),sources.clone(),demands.clone(),200).unwrap();
        legacy.tick(None);let absent=legacy.tick(Some(read()));
        assert_eq!(absent.code,Code::NotFound);assert_eq!(absent.gas_charged,0);
        assert!(World::with_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),200,0).is_err());
        let mut w=World::with_committed_table_escrow(cfg,sources.clone(),demands.clone(),200,8).unwrap();
        w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut fees=0;let mut credit=0;
        for (index,d) in demands.iter().enumerate(){
            let before=w.state.nodes[&NodeId::A].gas_available;
            let r=w.tick(Some(read()));assert_eq!(r,replay.tick(Some(read())));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,8);assert_eq!(r.a_credited,0);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,before-8);
            let receipt=expected(d,&sources[index].bytes).unwrap();
            assert_eq!(r.payload.len(),64);assert_eq!(&r.payload[..16],&d.nonce);
            assert_eq!(&r.payload[16..24],&d.version.to_le_bytes());
            assert_eq!(&r.payload[24..32],&(index as u64).to_le_bytes());
            assert_eq!(&r.payload[32..],Sha256::digest(&receipt).as_slice());
            let mut wrong=receipt.clone();wrong[16]^=1;
            assert_ne!(&r.payload[32..],Sha256::digest(&wrong).as_slice());
            let again=w.tick(Some(read()));assert_eq!(again,replay.tick(Some(read())));
            assert_eq!(again,r);fees+=r.gas_charged+again.gas_charged;
            let action=write(key(d),receipt,None);
            let paid=w.tick(Some(action.clone()));assert_eq!(paid,replay.tick(Some(action)));
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.a_credited,100);
            fees+=paid.gas_charged;credit+=paid.a_credited;
            println!("S29_TABLE_COMMITMENT index={index} version={} fee_A={} receipt_credit_A={} digest={} replay=true",
                d.version,r.gas_charged,paid.a_credited,r.payload[32..].iter().map(|b|format!("{b:02x}")).collect::<String>());
        }
        let ended=w.tick(Some(read()));assert_eq!(ended,replay.tick(Some(read())));
        assert_eq!(ended.code,Code::NotFound);assert_eq!(ended.gas_charged,8);assert_eq!(ended.a_credited,0);
        fees+=ended.gas_charged;
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);assert_eq!(credit,200);
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000+credit-fees);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    }

    #[test]
    fn s29_table_repair_once_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:8,price:200},
            TableDemand{nonce:[3;16],tag:5,version:8,price:300}];
        let good=|j:usize|expected(&demands[j],&sources[usize::from(j>0)].bytes).unwrap();
        let bad=|j:usize|{let mut v=good(j);v[16]^=1;v};
        for &repair in &[false,true]{
            let mut w=if repair{World::with_repairable_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8)}
                else{World::with_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8)}.unwrap();
            w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut income=0u64;
            let mut run=|w:&mut World,replay:&mut World,a:Action,code:Code,credit:u64|{
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                assert_eq!(r.code,code);assert_eq!(r.a_credited,credit);
                fees+=r.gas_charged+r.vm_gas_charged;income+=r.a_credited;
            };
            run(&mut w,&mut replay,write(key(&demands[0]),bad(0),None),Code::Ok,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),None),Code::Conflict,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(0)),Code::Ok,if repair{100}else{0});
            assert_eq!(w.state.objects[&key(&demands[0])].version,1);
            assert_eq!(w.state.objects[&key(&demands[0])].bytes,good(0));
            // Stale CAS fails. A subsequent legal overwrite cannot earn twice.
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(0)),Code::Conflict,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(1)),Code::Ok,0);
            if repair{
                run(&mut w,&mut replay,write(key(&demands[1]),good(1),None),Code::Ok,200);
                // Wrong first correction consumes the single settlement opportunity.
                run(&mut w,&mut replay,write(key(&demands[2]),bad(2),None),Code::Ok,0);
                run(&mut w,&mut replay,write(key(&demands[2]),bad(2),Some(0)),Code::Ok,0);
                run(&mut w,&mut replay,write(key(&demands[2]),good(2),Some(1)),Code::Ok,0);
                assert_eq!(w.state.objects[&key(&demands[2])].version,2);
            }
            assert_eq!(income,if repair{300}else{0});
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,600-income);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(income));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000+income-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_TABLE_REPAIR_ONCE repair={repair} income_A={income} fees_A={fees} first_corrected=true replay=true");
        }
        // Expiry: a v0 error before the deadline, correct v1 after it,
        // and an otherwise-valid current task must still earn nothing.
        let mut w=World::with_repairable_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8).unwrap();
        w.tick(None);
        assert_eq!(w.tick(Some(write(key(&demands[0]),good(0),None))).a_credited,100);
        assert_eq!(w.tick(Some(write(key(&demands[1]),bad(1),None))).a_credited,0);
        while w.state.step<512{w.tick(None);}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let a=write(key(&demands[1]),good(1),Some(0));
        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,500);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_TABLE_REPAIR_ONCE expired_credit_A=0 replay=true");
    }

    #[test]
    fn s29_table_ready_choice_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:150,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![
            TableDemand{nonce:[1;16],tag:3,version:7,price:80},
            TableDemand{nonce:[2;16],tag:4,version:7,price:240},
            TableDemand{nonce:[3;16],tag:5,version:7,price:160},
            TableDemand{nonce:[4;16],tag:6,version:8,price:240},
            TableDemand{nonce:[5;16],tag:7,version:8,price:80}];
        let make=|gas|World::with_choice_table_escrow(
            Config{a_gas_per_epoch:gas,..cfg.clone()},sources.clone(),demands.clone(),800,vec![4,4,4,4,500]).unwrap();
        let menu=||Action::Read{actor:ORGANISM_ID,key:"/sys/table-ready-menu".into()};
        let result=|j:usize|write(key(&demands[j]),expected(&demands[j],&sources[usize::from(j>=3)].bytes).unwrap(),None);
        let payload=|indices:&[usize]|{
            let mut b=demands[indices[0]].version.to_le_bytes().to_vec();b.push(indices.len() as u8);
            for &j in indices{b.extend_from_slice(&offer(&demands[j]));b.extend_from_slice(&(demands[j].price as u16).to_le_bytes());}
            b
        };
        let mut w=make(150);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut quota=150u64;let mut earned=0u64;let mut expired=0u64;let mut credit=0u64;let mut fees=0u64;
        for step in 0..=512{
            assert_eq!(w.state.step,step);
            let action=match step{
                1|4|6|8|10|12|127|128|499|500|512=>Some(menu()),
                5=>Some(result(1)),7=>Some(result(2)),9=>Some(result(0)),11=>Some(result(3)),
                _=>None
            };
            let r=w.tick(action.clone());assert_eq!(r,replay.tick(action));
            if step==128{expired=quota;quota=0;}
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(e.remaining_a,800-credit);assert_eq!(e.earned_a,Some(earned));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
            assert_eq!(150+credit,fees+expired+quota+earned);
            match step{
                1|12|127|128|499|512=>{assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,2);},
                4|6|8|10|500=>{
                    let ix:&[usize]=match step{4=>&[0,1],6=>&[0,2],8=>&[0],10=>&[3],_=>&[4]};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,payload(ix));assert_eq!(r.gas_charged,2);
                    assert_eq!(w.state.objects[OFFER].version,ix[0] as u64);
                },
                5|7|9|11=>{
                    let j=match step{5=>1,7=>2,9=>0,_=>3};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,demands[j].price);
                    assert!(!w.state.objects.contains_key(OFFER));
                },
                _=>assert_eq!(r.a_credited,0)
            }
        }
        assert_eq!(credit,720);assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,80);
        let late=w.tick(Some(result(4)));assert_eq!(late,replay.tick(Some(result(4))));assert_eq!(late.a_credited,0);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // No payment for a third candidate outside the bounded menu, a
        // later version, a premature release, or an already settled nonce.
        for j in [2usize,3,4]{
            let mut w=make(150);while w.state.step<4{w.tick(None);}
            let r=w.tick(Some(result(j)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,800);
        }
        let mut dup=make(150);while dup.state.step<4{dup.tick(None);}
        assert_eq!(dup.tick(Some(result(1))).a_credited,240);
        let r=dup.tick(Some(result(1)));assert_eq!(r.code,Code::Conflict);assert_eq!(r.a_credited,0);
        let mut poor=make(1);while poor.state.step<4{poor.tick(None);}
        let before=poor.state.nodes[&NodeId::A].gas_available;
        let r=poor.tick(Some(menu()));assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
        assert_eq!(poor.state.nodes[&NodeId::A].gas_available,before);
        let mut legacy=World::with_local_wait_table_escrow(cfg,sources,demands,800,vec![4,4,4,4,500]).unwrap();
        while legacy.state.step<4{legacy.tick(None);}
        let r=legacy.tick(Some(menu()));assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,0);
        println!("B30a table ready choice: credit={credit} fees={fees} expired={expired} earned={earned} non-FIFO=1,2,0,3 replay=true");
    }

    #[test]
    fn s29_timed_table_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:150,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:8,price:100},
            TableDemand{nonce:[3;16],tag:5,version:8,price:100}];
        let make=|times|World::with_timed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),300,64,times);
        for bad in [vec![4,128],vec![4,3,500],vec![4,128,512]]{assert!(matches!(make(bad),Err(Code::BadRequest)));}
        let mut w=make(vec![4,128,500]).unwrap();
        assert!(!w.state.objects.contains_key(OFFER));assert!(!w.state.objects.contains_key(SOURCE));
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let read=|path:&str|Action::Read{actor:ORGANISM_ID,key:path.into()};
        let result=|j:usize|write(key(&demands[j]),expected(&demands[j],&sources[usize::from(j>0)].bytes).unwrap(),None);
        let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
            let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
        };
        let mut fees=0u64;let mut credit=0u64;let mut expired=0u64;
        let mut quota=150u64;let mut earned=0u64;
        for step in 0..=512u64{
            assert_eq!(w.state.step,step);
            let a=match step{
                0|3|4|6|127|128|130|499|500|511|512=>Some(read(OFFER)),
                5=>Some(result(0)),
                129=>Some(result(1)),
                _=>None,
            };
            let r=tick(&mut w,&mut replay,a);
            if step==128{expired=quota;quota=0;}
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,300-credit);
            assert_eq!(150+credit,fees+expired+quota+earned);
            assert_eq!(r.a_credited,if matches!(step,5|129){100}else{0});
            match step{
                0|3|6|127|130|499|512=>{assert_eq!(r.code,Code::NotFound);assert!(!w.state.objects.contains_key(OFFER));}
                4|128|500|511=>{
                    let j=if step==4{0}else if step==128{1}else{2};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,offer(&demands[j]));
                    assert_eq!(w.state.objects[OFFER].version,j as u64);
                },
                5|129=>{assert_eq!(r.code,Code::Ok);assert!(!w.state.objects.contains_key(OFFER));}
                _=>assert_eq!(r.code,Code::Ok),
            }
            if step<4{assert!(!w.state.objects.contains_key(SOURCE));}
            else{assert_eq!(w.state.objects[SOURCE].version,if step<128{7}else{8});}
        }
        assert_eq!(credit,200);assert_eq!(w.state.table_escrow.as_ref().unwrap().receipts.len(),2);
        let late=tick(&mut w,&mut replay,Some(result(2)));assert_eq!(late.code,Code::Ok);assert_eq!(late.a_credited,0);
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,100);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // Already-due backlog releases next tick, without bypassing the
        // unsettled head. Premature correct bytes still earn nothing.
        let mut backlog=make(vec![4,4,4]).unwrap();
        let premature=backlog.tick(Some(result(1)));assert_eq!(premature.code,Code::Ok);assert_eq!(premature.a_credited,0);
        while backlog.state.step<4{backlog.tick(None);}
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[0]));
        assert_eq!(backlog.tick(Some(result(0))).a_credited,100);
        assert!(!backlog.state.objects.contains_key(OFFER));
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[1]));
        assert_eq!(backlog.tick(Some(result(1))).a_credited,0); // create-only conflict, no bypass
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[1]));
        println!("S29_TIMED_TABLE credit_A={credit} fees_A={fees} expired_A={expired} earned_before_late_A={earned} payer_A=100 gap=true backlog=true early=false late=false replay=true");
    }

    // B36a: equal single paid resource observations, unequal composition.
    // Both worlds obtain income through a genuine independently verified
    // settlement. Different trusted initial quota and price are explicit.
    #[test]
    fn s29_resource_observation_alias_native(){
        let src=source(7,0);
        let mut observations=Vec::new();
        for (startup,price) in [(120u64,100u64),(20,200)]{
            let demand=TableDemand{nonce:[1;16],tag:3,version:7,price};
            let cfg=Config{epoch_length:128,a_gas_per_epoch:startup,..Config::default()};
            let mut w=World::with_carrying_table_escrow(cfg,vec![src.clone()],vec![demand.clone()],price).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
                let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
            };
            let r=tick(&mut w,&mut replay,Some(write(key(&demand),expected(&demand,&src.bytes).unwrap(),None)));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,5);assert_eq!(r.vm_gas_charged,0);assert_eq!(r.a_credited,price);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,215);
            let r=tick(&mut w,&mut replay,Some(Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()}));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
            let first=r.payload;
            let status:serde_json::Value=serde_json::from_slice(&first).unwrap();
            assert_eq!(status["a_available"].as_u64(),Some(213));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,213);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(price));
            let expired=startup-7;assert_eq!(expired+price,213);
            while w.state.step<=128{tick(&mut w,&mut replay,None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,price);
            let r=tick(&mut w,&mut replay,Some(Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()}));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
            let status:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
            assert_eq!(status["a_available"].as_u64(),Some(price-2));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(price-2));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(startup+price,9+expired+price-2);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RESOURCE_OBSERVATION_ALIAS startup_A={startup} payment_A={price} first={} expired_A={expired} second={} final_A={} replay=true",
                String::from_utf8_lossy(&first),String::from_utf8_lossy(&r.payload),price-2);
            observations.push((first,r.payload));
        }
        assert_eq!(observations[0].0,observations[1].0);
        assert_ne!(observations[0].1,observations[1].1);
    }

    #[test]
    fn s29_table_carry_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:20,..Config::default()};
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:7,price:100},
            TableDemand{nonce:[3;16],tag:5,version:7,price:100}];
        let src=source(7,0);
        let mut w=World::with_carrying_table_escrow(cfg,vec![src.clone()],demands.clone(),300).unwrap();
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
            let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
        };
        let account=|w:&World,total:u64,earned:u64,remaining:u64|{
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,total);
            assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,remaining);
            assert!(earned<=300-remaining);
        };
        let receipt=|j:usize|write(key(&demands[j]),expected(&demands[j],&src.bytes).unwrap(),None);
        let r=tick(&mut w,&mut replay,Some(receipt(0)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);assert_eq!(r.gas_charged,5);
        account(&w,115,100,200);
        // Failed writes never debit balance or earn.
        let r=tick(&mut w,&mut replay,Some(write("/self/overspend".into(),vec![0;2048],None)));
        assert_eq!(r.code,Code::Gas);assert_eq!(r.a_credited,0);account(&w,115,100,200);
        let r=tick(&mut w,&mut replay,Some(Action::Observe{actor:ORGANISM_ID}));assert_eq!(r.code,Code::Ok);account(&w,114,100,200);
        // At epoch1 the remaining 14 startup units expire. No new grant.
        while w.state.step<=128{tick(&mut w,&mut replay,None);}
        account(&w,100,100,200);
        let r=tick(&mut w,&mut replay,Some(receipt(0)));assert_eq!(r.code,Code::Conflict);assert_eq!(r.a_credited,0);account(&w,100,100,200);
        let r=tick(&mut w,&mut replay,Some(receipt(1)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);account(&w,195,195,100);
        let r=tick(&mut w,&mut replay,Some(Action::Observe{actor:ORGANISM_ID}));assert_eq!(r.code,Code::Ok);account(&w,194,194,100);
        // No-action ticks must not mint or decay earned A.
        while w.state.step<=512{tick(&mut w,&mut replay,None);}
        account(&w,194,194,100);
        // Correct receipt after finite contract expiry is not paid.
        let r=tick(&mut w,&mut replay,Some(receipt(2)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);account(&w,189,189,100);
        assert_eq!(w.audit,replay.audit);assert_eq!(w.snapshot_json(),replay.snapshot_json());
        println!("S29_TABLE_CARRY credit_A=200 expired_startup_A=14 earned_A=189 payer_A=100 no_refill=true deadline=true replay=true");
    }

    #[test]
    fn s29_table_payment_contract_native(){
        let mut w=world(1000);w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let e=w.state.table_escrow.as_ref().unwrap();let d=e.demands.clone();
        let out0=expected(&d[0],&source(7,0).bytes).unwrap();
        let out1=expected(&d[1],&source(8,13).bytes).unwrap();
        let actions=[
            write("/self/table-artifact/test".into(),vec![0;32],None),
            write(key(&d[0]),out0.clone(),None),
            write(key(&d[0]),out0.clone(),None),
            write(key(&d[0]),out0.clone(),Some(0)),
            write(key(&d[1]),out1.clone(),None),
        ];
        let mut fees=0;let mut credit=0;
        for (i,a) in actions.into_iter().enumerate(){
            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
            assert_eq!(r.a_credited,if matches!(i,1|4){100}else{0});
            if matches!(i,0|1|4){assert_eq!(r.code,Code::Ok);}
            fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,1000+credit-fees);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,201-credit);
            assert_eq!(w.state.objects[SOURCE].version,if i==0{7}else{8});
        }
        assert_eq!(credit,200);assert_eq!(w.state.table_escrow.as_ref().unwrap().receipts.len(),2);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // Wrong-version result has the current nonce but an obsolete value.
        let mut stale=world(1000);stale.tick(None);
        assert_eq!(stale.tick(Some(write(key(&d[0]),out0.clone(),None))).a_credited,100);
        let mut wrong=d[1].nonce.to_vec();wrong.extend_from_slice(&out0[16..]);
        let r=stale.tick(Some(write(key(&d[1]),wrong,None)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(stale.state.table_escrow.as_ref().unwrap().remaining_a,101);
        // Future key and insufficient compute cannot unlock payer credit.
        let mut future=world(1000);future.tick(None);
        assert_eq!(future.tick(Some(write(key(&d[1]),out1,None))).a_credited,0);
        assert_eq!(future.state.table_escrow.as_ref().unwrap().remaining_a,201);
        let mut poor=world(0);poor.tick(None);
        let r=poor.tick(Some(write(key(&d[0]),out0,None)));assert_eq!(r.code,Code::Gas);assert_eq!(r.a_credited,0);
        assert_eq!(poor.state.table_escrow.as_ref().unwrap().remaining_a,201);
        println!("S29_TABLE_PAYMENT settled=2 credit={credit} fees={fees} payer_A=1 final_A={} stale=true future=true gas=true replay=true",w.state.nodes[&NodeId::A].gas_available);
    }
