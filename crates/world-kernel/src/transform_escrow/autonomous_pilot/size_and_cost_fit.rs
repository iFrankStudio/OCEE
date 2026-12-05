

    // Paid next-offer inspection in both arms; finite 9-bit multiplication
    // implements the exact ratio without adding a VM primitive.
    fn size_conditioned_root(scale:bool)->Program{
        let mut p=liquidity_root(false);let f=&mut p.functions[0];
        let ys=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        let u=|id|Param{id,ty:Type::U32};
        let bts=|id|Param{id,ty:Type::Bytes};
        let ctx=vec![u(90),u(91),u(93),u(94)];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([Instruction{id:93,op:Op::ConstU32(0)},Instruction{id:94,op:Op::ConstU32(0)}]);
            }else{
                let at=if ys.contains(&b.id){b.params.len()-1}else{b.params.len()};
                b.params.insert(at,u(93));b.params.insert(at+1,u(94));
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.extend([93,94]),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([93,94]);false_args.extend([93,94]);},
                Terminator::Yield{next_args,..}=>next_args.extend([93,94]),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend([93,94]);done_args.extend([93,94]);},
                Terminator::Return{..}=>{}
            }
        }
        let m=f.blocks.iter_mut().find(|b|b.id=="liquidity_measure").unwrap();
        m.terminator=Terminator::Branch{condition:17,if_true:"failed".into(),true_args:vec![19,13,93,15],
            if_false:"chain_header".into(),false_args:vec![19,13,93,15]};
        f.blocks.retain(|b|b.id!="liquidity_compare");
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        assert_eq!(compute.params.iter().map(|p|p.id).collect::<Vec<_>>(),vec![90,2,91,93,94]);
        let tail=compute.instructions.split_off(compute.instructions.iter().position(|i|i.id==20).unwrap());
        compute.instructions.extend([Instruction{id:30,op:Op::ConstU32(0)},Instruction{id:31,op:Op::EqU32(90,30)}]);
        let args=vec![90,91,93,94,16,18,19];
        let mut offer_ctx=ctx.clone();offer_ctx.extend([bts(16),bts(18),u(19)]);
        compute.terminator=Terminator::Branch{condition:31,if_true:"size_submit".into(),
            true_args:args.clone(),if_false:"size_model_start".into(),false_args:args.clone()};
        let mut mul_ctx=offer_ctx.clone();mul_ctx.extend([u(95),u(96),u(97)]);
        let mut mul_args=args.clone();mul_args.extend([95,96,97]);
        f.blocks.extend([
            Block{id:"size_submit".into(),params:offer_ctx.clone(),instructions:tail,
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,24,25],next:"submitted".into(),next_args:vec![90,91,19,94]}},
            Block{id:"size_model_start".into(),params:offer_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::ConstU32(128)},Instruction{id:11,op:Op::Add(19,10)},
                Instruction{id:12,op:Op::ConstU32(0)}
            ],terminator:Terminator::Jump{target:"size_mul_header".into(),
                args:{let mut a=args.clone();a.extend([12,94,11]);a}}},
            Block{id:"size_mul_header".into(),params:mul_ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatScoped{limit:9,aggregate_limit:18,scope:90,
                    body:"size_mul_step".into(),body_args:mul_args.clone(),done:"size_compare".into(),done_args:mul_args.clone()}},
            Block{id:"size_mul_step".into(),params:mul_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::ConstU32(2)},Instruction{id:11,op:Op::Mod(97,10)},
                Instruction{id:12,op:Op::ConstU32(0)},Instruction{id:13,op:Op::Sub(12,11)},
                Instruction{id:14,op:Op::And(96,13)},Instruction{id:15,op:Op::Add(95,14)},
                Instruction{id:20,op:Op::Add(96,96)},Instruction{id:21,op:Op::Div(97,10)}
            ],terminator:Terminator::Jump{target:"size_mul_header".into(),
                args:{let mut a=args.clone();a.extend([15,20,21]);a}}},
            Block{id:"size_compare".into(),params:mul_ctx,instructions:vec![
                Instruction{id:10,op:Op::ConstU32(128)},Instruction{id:11,op:Op::Add(93,10)},
                Instruction{id:12,op:Op::Div(95,11)},Instruction{id:13,op:Op::ConstU32(0)},
                Instruction{id:14,op:Op::EqU32(if scale{12}else{94},13)}
            ],terminator:Terminator::Branch{condition:14,if_true:"failed".into(),true_args:vec![90,91,93,94],
                if_false:"size_gate".into(),false_args:{let mut a=args.clone();a.push(if scale{12}else{94});a}}},
            Block{id:"size_gate".into(),params:{let mut c=offer_ctx;c.push(u(92));c},instructions:vec![
                Instruction{id:10,op:Op::Div(91,92)},Instruction{id:11,op:Op::ConstU32(0)},
                Instruction{id:12,op:Op::EqU32(10,11)}
            ],terminator:Terminator::Branch{condition:12,if_true:"failed".into(),true_args:vec![90,91,93,94],
                if_false:"size_submit".into(),false_args:args}}
        ]);
        p.validate().expect("typed size conditioned liquidity");p
    }

    #[test]
    fn s29_size_conditioned_liquidity_native(){
        let mut avoided=Vec::new();let mut recovered=Vec::new();let mut lost=Vec::new();
        for tape in ["INCREASE","DECREASE"]{
        for grant in [384u64,512,640,768,896,1024,1280]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=size_conditioned_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                if tape=="INCREASE"{tasks[1].0.held_out_input=vec![7;255];}
                else{tasks[0].0.held_out_input=vec![7;128];}
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_SIZE_LIQUIDITY tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                let first_interval=intervals.first().copied();
                let read_second=reads.iter().any(|(_,slot)|*slot==1);
                let normal_one=w.state.organisms[&ORGANISM_ID].last_return==Some(Value::U32(1));
                outcomes.push((expected,first_interval,read_second,gas,normal_one));
            }
            let (count_c,interval_c,read_c,gas_c,_)=outcomes[0];
            let (count_e,interval_e,_,gas_e,normal_e)=outcomes[1];
            assert_eq!(interval_c,interval_e,"identical first-task measurement");
            if tape=="INCREASE"&&count_c==1&&read_c&&gas_c>0&&count_e==1&&normal_e&&gas_e==0{
                avoided.push(grant);
            }
            if tape=="DECREASE"&&count_e>count_c&&gas_e==0{recovered.push(grant);}
            if count_e<count_c{lost.push((tape,grant,count_c,count_e));}
        }
        }
        println!("S29_SIZE_COUNTEREXAMPLES avoided={avoided:?} recovered={recovered:?} lost={lost:?}");
        assert!(!avoided.is_empty());
        assert!(!recovered.is_empty());
    }


    // Same paid inspection, much cheaper additive size prior. All quantities
    // bounded by the fixture; division by L is safe after a paid nonempty task.
    fn additive_liquidity_root(add:bool)->Program{
        let mut p=size_conditioned_root(false);let f=&mut p.functions[0];
        f.blocks.retain(|b|!matches!(b.id.as_str(),"size_mul_header"|"size_mul_step"|"size_compare"));
        let start=f.blocks.iter_mut().find(|b|b.id=="size_model_start").unwrap();
        let args=vec![90,91,93,94,16,18,19];
        let ctx=start.params.clone();
        assert_eq!(ctx.iter().map(|p|p.id).collect::<Vec<_>>(),args);
        start.instructions=vec![
            Instruction{id:10,op:Op::Add(94,19)},
            Instruction{id:11,op:Op::Div(10,93)},
            Instruction{id:12,op:Op::ConstU32(0)},
            Instruction{id:13,op:Op::EqU32(11,12)}
        ];
        start.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),
            true_args:vec![90,91,93,94],if_false:"additive_compare".into(),false_args:args.clone()};
        f.blocks.push(Block{id:"additive_compare".into(),params:ctx,instructions:vec![
            Instruction{id:10,op:Op::Add(94,19)},Instruction{id:11,op:Op::Sub(10,93)},
            Instruction{id:12,op:Op::ConstU32(0)},Instruction{id:13,op:Op::EqU32(11,12)}
        ],terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![90,91,93,94],
            if_false:"size_gate".into(),false_args:{let mut a=args;a.push(if add{11}else{94});a}}});
        p.validate().expect("typed bounded additive liquidity");p
    }

    #[test]
    fn s29_additive_liquidity_native(){
        let mut avoided=Vec::new();let mut recovered=Vec::new();let mut lost=Vec::new();
        for tape in ["INCREASE","DECREASE"]{
        for grant in [384u64,512,640,768,896,1024,1280]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=additive_liquidity_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                if tape=="INCREASE"{tasks[1].0.held_out_input=vec![7;255];}
                else{tasks[0].0.held_out_input=vec![7;128];}
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_ADDITIVE_LIQUIDITY tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                let first_interval=intervals.first().copied();
                let read_second=reads.iter().any(|(_,slot)|*slot==1);
                let normal_one=w.state.organisms[&ORGANISM_ID].last_return==Some(Value::U32(1));
                outcomes.push((expected,first_interval,read_second,gas,normal_one));
            }
            let (count_c,interval_c,read_c,gas_c,_)=outcomes[0];
            let (count_e,interval_e,_,gas_e,normal_e)=outcomes[1];
            assert_eq!(interval_c,interval_e,"identical first-task measurement");
            if tape=="INCREASE"&&count_c==1&&read_c&&gas_c>0&&count_e==1&&normal_e&&gas_e==0{
                avoided.push(grant);
            }
            if tape=="DECREASE"&&count_e>count_c&&gas_e==0{recovered.push(grant);}
            if count_e<count_c{lost.push((tape,grant,count_c,count_e));}
        }
        }
        println!("S29_ADDITIVE_COUNTEREXAMPLES avoided={avoided:?} recovered={recovered:?} lost={lost:?}");
        assert!(!avoided.is_empty());
        assert!(!recovered.is_empty());
    }


    // Same fitting computation in both arms; only the prediction slope differs.
    fn two_sample_fit_root(use_fit:bool)->Program{
        let mut p=additive_liquidity_root(true);let f=&mut p.functions[0];
        let ys=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        let u=|id|Param{id,ty:Type::U32};
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([Instruction{id:95,op:Op::ConstU32(0)},Instruction{id:96,op:Op::ConstU32(1)}]);
            }else{
                let at=if ys.contains(&b.id){b.params.len()-1}else{b.params.len()};
                b.params.insert(at,u(95));b.params.insert(at+1,u(96));
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.extend([95,96]),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([95,96]);false_args.extend([95,96]);},
                Terminator::Yield{next_args,..}=>next_args.extend([95,96]),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend([95,96]);done_args.extend([95,96]);},
                Terminator::Return{..}=>{}
            }
        }
        let submit=f.blocks.iter_mut().find(|b|b.id=="size_submit").unwrap();
        if let Terminator::Yield{next_args,..}=&mut submit.terminator{
            *next_args=vec![90,91,19,94,93,96];
        }else{panic!("submission must yield");}
        let m=f.blocks.iter_mut().find(|b|b.id=="liquidity_measure").unwrap();
        m.instructions.extend([Instruction{id:20,op:Op::ConstU32(1)},Instruction{id:21,op:Op::EqU32(90,20)}]);
        m.terminator=Terminator::Branch{condition:21,if_true:"fit_second".into(),
            true_args:vec![19,13,93,15,95,96,94],if_false:"chain_header".into(),
            false_args:vec![19,13,93,15,95,96]};
        let base=vec![u(90),u(91),u(93),u(94),u(95),u(96)];
        let mut fit_ctx=base.clone();fit_ctx.push(u(97));
        f.blocks.extend([
            Block{id:"fit_second".into(),params:fit_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::Div(95,93)},Instruction{id:11,op:Op::ConstU32(0)},Instruction{id:12,op:Op::EqU32(10,11)}
            ],terminator:Terminator::Branch{condition:12,if_true:"fit_increasing".into(),true_args:vec![90,91,93,94,95,96,97],
                if_false:"chain_header".into(),false_args:vec![90,91,93,94,95,96]}},
            Block{id:"fit_increasing".into(),params:fit_ctx,instructions:vec![
                Instruction{id:10,op:Op::Sub(93,95)},Instruction{id:11,op:Op::ConstU32(2)},
                Instruction{id:12,op:Op::Div(10,11)},Instruction{id:13,op:Op::Add(97,10)},
                Instruction{id:14,op:Op::Add(13,12)},Instruction{id:15,op:Op::Div(94,14)},
                Instruction{id:16,op:Op::ConstU32(0)},Instruction{id:17,op:Op::EqU32(15,16)}
            ],terminator:Terminator::Branch{condition:17,if_true:"chain_header".into(),true_args:vec![90,91,93,94,95,96],
                if_false:"chain_header".into(),false_args:vec![90,91,93,94,95,11]}}
        ]);
        // Reuse two-block checked additive prediction, computing both candidate
        // weighted lengths before selecting the actual operands for the gate.
        for id in ["size_model_start","additive_compare"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            let mut prefix=vec![
                Instruction{id:30,op:Op::ConstU32(1)},Instruction{id:31,op:Op::Sub(96,30)},
                Instruction{id:32,op:Op::ConstU32(0)},Instruction{id:33,op:Op::Sub(32,31)},
                Instruction{id:34,op:Op::And(19,33)},Instruction{id:35,op:Op::And(93,33)},
                Instruction{id:36,op:Op::Add(19,34)},Instruction{id:37,op:Op::Add(93,35)}
            ];
            for i in &mut b.instructions{
                if i.id==10{i.op=Op::Add(94,if use_fit{36}else{19});}
                if i.id==11{i.op=if id=="size_model_start"{Op::Div(10,if use_fit{37}else{93})}
                    else{Op::Sub(10,if use_fit{37}else{93})};}
            }
            prefix.append(&mut b.instructions);b.instructions=prefix;
        }
        p.validate().expect("typed two-sample fitting root");p
    }

    #[test]
    fn s29_two_sample_cost_fit_native(){
        let mut observed=std::collections::BTreeSet::new();let mut paired=Vec::new();
        for tape in ["DENSE_BYTES","SPARSE_BYTES"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=two_sample_fit_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_BYTES"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![byte;255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut fitted=None;let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        if slot==2{
                            assert_eq!(intervals.len(),2);
                            let delta=125u64;
                            let coefficient=if intervals[1].0>=intervals[0].0+delta+delta/2{2}else{1};
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&96),Some(&Value::U32(coefficient)));
                            observed.insert(coefficient);fitted=Some(coefficient);
                        }
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_TWO_SAMPLE_FIT tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} fitted={fitted:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.into_iter().take(2).collect::<Vec<_>>(),fitted,gas,balance,fees,paid));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical pre-fit measurements");
            assert_eq!(outcomes[0].2,outcomes[1].2,"same actual coefficient at third offer");
            paired.push((tape,grant,outcomes[0].0,outcomes[1].0,outcomes[0].3,outcomes[1].3,outcomes[0].4,outcomes[1].4));
        }
        }
        println!("S29_FIT_RESULTS observed={observed:?} pairs={paired:?}");
        assert!(observed.contains(&1));assert!(observed.contains(&2));
    }


    #[test]
    fn s29_cost_fit_transfer_limits_native(){
        let mut observed=std::collections::BTreeSet::new();let mut paired=Vec::new();
        let mut negative=Vec::new();let mut insufficient=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=two_sample_fit_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_TO_SPARSE"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![if byte==255{7}else{255};255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut fitted=None;let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        if slot==2{
                            assert_eq!(intervals.len(),2);
                            let delta=125u64;
                            let coefficient=if intervals[1].0>=intervals[0].0+delta+delta/2{2}else{1};
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&96),Some(&Value::U32(coefficient)));
                            observed.insert(coefficient);fitted=Some(coefficient);
                        }
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_FIT_TRANSFER tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} fitted={fitted:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.into_iter().take(2).collect::<Vec<_>>(),fitted,gas,balance,fees,paid,w.state.organisms[&ORGANISM_ID].last_return.clone()));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical pre-fit measurements");
            assert_eq!(outcomes[0].2,outcomes[1].2,"same actual coefficient at third offer");
            let (fixed,fit)=(&outcomes[0],&outcomes[1]);
            if tape=="DENSE_TO_SPARSE"&&fit.2==Some(2)&&fit.0==2&&fit.3==0&&fit.7==Some(Value::U32(2))&&fixed.0==3&&fixed.3==0{
                negative.push(grant);
            }
            if tape=="SPARSE_TO_DENSE"&&fit.2==Some(1)&&fit.0==2&&fit.3>0&&fit.1.len()==2&&fit.1[1].1>=fit.1[1].0+127{
                insufficient.push(grant);
            }
            paired.push((tape,grant,fixed.0,fit.0,fixed.3,fit.3,fixed.4,fit.4));
        }
        }
        println!("S29_FIT_TRANSFER_RESULTS observed={observed:?} negative={negative:?} insufficient={insufficient:?} pairs={paired:?}");
        assert!(observed.contains(&1));assert!(observed.contains(&2));
        assert!(!negative.is_empty());assert!(!insufficient.is_empty());
    }
