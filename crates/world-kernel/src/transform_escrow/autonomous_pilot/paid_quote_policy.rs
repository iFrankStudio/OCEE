
    #[test]
    fn s29_hidden_price_decision_native(){
        let tape="DENSE_TO_SPARSE";
        let grant=1152u64;
        let mut projections=std::collections::BTreeMap::new();
        let mut deltas=Vec::new();
        for third_price in [1u64,400]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=encoded_feature_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                tasks[2].1=third_price;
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
                let mut prefix=Vec::new();let mut third_paid=false;
                let mut features=Vec::new();let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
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
                    if !third_paid{
                        let mut projected=r.clone();
                        if settlements.len()==2&&r.a_credited>0{projected.a_credited=0;third_paid=true;}
                        prefix.push((e.step,e.action.clone(),projected));
                    }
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
                        let raw_len=tasks[slot].0.held_out_input.len() as u32;
                        let json_len=r.payload.len() as u32;
                        let feature=if estimate{(raw_len+json_len)/2}else{raw_len};
                        if slot>0{
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&93),Some(&Value::U32(features[slot-1])));
                        }
                        assert_eq!(features.len(),slot);features.push(feature);
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                        assert_eq!(c.registers.get(&98),Some(&Value::U32(features[slot])));
                        // No feature or price is supplied by the host.
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_HIDDEN_PRICE third_price={third_price} tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} features={features:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert_eq!(expected,if estimate{3}else{2});
                assert_eq!(gas,0);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(expected as u32)));
                assert_eq!(third_paid,estimate);
                if third_price==1{projections.insert(estimate,prefix);}else{
                    assert_eq!(projections.get(&estimate),Some(&prefix),"price-blind actual projection before payout");
                }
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
                outcomes.push((expected,intervals.first().copied(),gas,balance,fees,paid));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"same first observed interval");
            let (raw,encoded)=(&outcomes[0],&outcomes[1]);
            let delta=encoded.3 as i64-raw.3 as i64;
            deltas.push((third_price,delta));
            if third_price==1{assert!(delta<0);}else{assert!(delta>0);}
        }
        println!("S29_HIDDEN_PRICE_RESULTS deltas={deltas:?} exact_projection=true");
    }


    // Selected fixture only: threshold from the previous measured 158 A
    // marginal difference; not a learned or universally valid cost estimate.
    // mode 0=stop, 1=continue, 2=paid quote. All retain the same encoded
    // liquidity policy for the first two offers and any authorized third.
    fn price_decision_root(mode:u32)->Program{
        let mut p=encoded_feature_root(true);let f=&mut p.functions[0];
        let ctx=f.blocks.iter().find(|b|b.id=="size_model_start").unwrap().params.clone();
        let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        let fail=vec![90,91,93,94];
        let i=|id,op|Instruction{id,op};
        let mut slot_ctx=ctx.clone();slot_ctx.push(Param{id:13,ty:Type::Bytes});
        let mut slot_args=args.clone();slot_args.push(13);
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut compute.terminator{
            assert_eq!(if_false,"size_model_start");
            // Arguments are source-block registers; params are destination IDs.
            // ENCODED supplies computed feature r35 to destination r98.
            let mut source_args=args.clone();
            assert_eq!(source_args.pop(),Some(98));source_args.push(35);
            assert_eq!(*false_args,source_args);
            *if_false="price_slot".into();false_args.push(13);
        }else{panic!("expected compute branch");}
        f.blocks.push(Block{id:"price_slot".into(),params:slot_ctx.clone(),instructions:vec![
            i(10,Op::ConstU32(2)),i(11,Op::EqU32(90,10))
        ],terminator:Terminator::Branch{condition:11,
            if_true:"price_choice".into(),true_args:slot_args.clone(),
            if_false:"size_model_start".into(),false_args:args.clone()}});
        if mode<2{
            f.blocks.push(Block{id:"price_choice".into(),params:slot_ctx,instructions:vec![],
                terminator:Terminator::Jump{target:if mode==0{"failed"}else{"size_model_start"}.into(),
                    args:if mode==0{fail}else{args}}});
        }else{
            let mut reply=slot_ctx.clone();reply.push(Param{id:2,ty:Type::Bytes});
            let mut payload_ctx=slot_ctx.clone();payload_ctx.push(Param{id:14,ty:Type::Bytes});
            let mut payload_args=slot_args.clone();payload_args.push(14);
            f.blocks.extend([
                Block{id:"price_choice".into(),params:slot_ctx.clone(),instructions:vec![
                    i(10,literal(b"/sys/transform-price/")),i(11,Op::Concat(10,13)),
                    i(12,literal(b"/2")),i(20,Op::Concat(11,12))
                ],terminator:Terminator::Yield{call:WorldCall::Read,args:vec![20],
                    next:"price_reply".into(),next_args:slot_args.clone()}},
                Block{id:"price_reply".into(),params:reply.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),
                    i(12,literal(b"Ok")),i(20,Op::EqBytes(11,12))
                ],terminator:Terminator::Branch{condition:20,if_true:"price_identity".into(),
                    true_args:{let mut a=slot_args.clone();a.push(2);a},
                    if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_identity".into(),params:reply,instructions:vec![
                    i(10,literal(b"payload")),i(14,Op::JsonFieldBytes(2,10)),
                    i(11,literal(b"task_id")),i(12,Op::JsonFieldString(14,11)),
                    i(20,Op::EqBytes(12,13))
                ],terminator:Terminator::Branch{condition:20,if_true:"price_version".into(),
                    true_args:payload_args.clone(),if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_version".into(),params:payload_ctx.clone(),instructions:vec![
                    i(10,literal(b"offer_version")),i(11,Op::JsonFieldU32(14,10)),
                    i(12,Op::EqU32(11,90))
                ],terminator:Terminator::Branch{condition:12,if_true:"price_threshold".into(),
                    true_args:payload_args,if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_threshold".into(),params:payload_ctx,instructions:vec![
                    i(10,literal(b"price_a")),i(11,Op::JsonFieldU32(14,10)),
                    i(12,Op::ConstU32(159)),i(20,Op::Div(11,12)),
                    i(21,Op::ConstU32(0)),i(22,Op::EqU32(20,21))
                ],terminator:Terminator::Branch{condition:22,if_true:"failed".into(),
                    true_args:fail,if_false:"size_model_start".into(),false_args:args}}
            ]);
        }
        if mode==3{
            // The synchronous, exact-key kernel READ already binds this reply
            // to the requested current task/version. Keep code guard and
            // price parsing, remove only duplicate identity/version checks.
            let b=f.blocks.iter_mut().find(|b|b.id=="price_identity").unwrap();
            b.instructions.truncate(2);
            let mut a=b.params.iter().map(|p|p.id).collect::<Vec<_>>();
            assert_eq!(a.pop(),Some(2));a.push(14);
            b.terminator=Terminator::Jump{target:"price_threshold".into(),args:a};
            f.blocks.retain(|b|b.id!="price_version");
        }
        p.validate().expect("typed price decision root");p
    }

    #[test]
    fn s29_paid_price_decision_native(){
        let mut totals=Vec::new();
        for fee in [8u64,32,96]{
            let mut sums=[0u64;3];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2]{
                    let p=price_decision_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:1152}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=1152u64;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,2552-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert_eq!(mode,2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            assert_ne!(mode,0);
                            if mode==2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled>=2);assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode==0{assert_eq!(settled,2);assert_eq!(quotes,0);}
                    if mode==1{assert_eq!(quotes,0);}
                    if mode==2{assert_eq!(quotes,1);if third_price==1{assert_eq!(third_attempts,0);assert_eq!(settled,2);}}
                    sums[mode as usize]+=balance;
                    println!("S29_PRICE_POLICY fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            totals.push((fee,sums,delta));
        }
        println!("S29_PRICE_POLICY_RESULTS equal_mixture_twice_mean={totals:?}");
    }


    #[test]
    fn s29_bound_quote_elision_native(){
        let mut totals=Vec::new();
        for fee in [8u64,32,96]{
            let mut sums=[0u64;4];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3]{
                    let p=price_decision_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:1152}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=1152u64;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,2552-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            assert_ne!(mode,0);
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled>=2);assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode==0{assert_eq!(settled,2);assert_eq!(quotes,0);}
                    if mode==1{assert_eq!(quotes,0);}
                    if mode>=2{assert_eq!(quotes,1);if third_price==1{assert_eq!(third_attempts,0);assert_eq!(settled,2);}}
                    sums[mode as usize]+=balance;
                    println!("S29_BOUND_QUOTE fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let lean_delta=sums[3] as i64-sums[0].max(sums[1]) as i64;
            totals.push((fee,sums,delta,lean_delta));
        }
        println!("S29_BOUND_QUOTE_RESULTS equal_mixture_twice_mean={totals:?}");
    }


    #[test]
    fn s29_bound_quote_transfer_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;3];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),_=>price_decision_root(3)};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode==2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_QUOTE_TRANSFER tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta));
        }
        }
        }
        println!("S29_QUOTE_TRANSFER_RESULTS equal_mixture_twice_mean={totals:?}");
    }



    // Move the existing encoded liquidity gate before the third-slot quote.
    // This is an ordering ablation, NOT a guarantee that the estimated
    // remaining resources cover the subsequent quote and production.
    fn liquidity_first_quote_root()->Program{
        let mut p=price_decision_root(3);let f=&mut p.functions[0];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        if let Terminator::Branch{if_false,..}=&mut compute.terminator{
            assert_eq!(if_false,"price_slot");*if_false="size_model_start".into();
        }else{panic!("expected compute branch");}
        for id in ["size_model_start","additive_compare","size_gate"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            b.params.push(Param{id:99,ty:Type::Bytes});
            if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
                if id=="size_gate"{
                    assert_eq!(if_false,"size_submit");*if_false="price_slot".into();
                }
                false_args.push(99);
            }else{panic!("expected liquidity branch");}
        }
        let slot=f.blocks.iter_mut().find(|b|b.id=="price_slot").unwrap();
        if let Terminator::Branch{if_false,..}=&mut slot.terminator{
            assert_eq!(if_false,"size_model_start");*if_false="size_submit".into();
        }else{panic!("expected slot branch");}
        let threshold=f.blocks.iter_mut().find(|b|b.id=="price_threshold").unwrap();
        if let Terminator::Branch{if_false,..}=&mut threshold.terminator{
            assert_eq!(if_false,"size_model_start");*if_false="size_submit".into();
        }else{panic!("expected threshold branch");}
        p.validate().expect("typed liquidity-first quote");p
    }

    #[test]
    fn s29_liquidity_first_quote_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;4];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),2=>price_decision_root(3),_=>liquidity_first_quote_root()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode>=2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_LIQUIDITY_FIRST tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let reordered=sums[3] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta,reordered));
        }
        }
        }
        println!("S29_LIQUIDITY_FIRST_RESULTS equal_mixture_twice_mean={totals:?}");
    }



    fn compact_liquidity_quote_root()->Program{
        let mut p=liquidity_first_quote_root();let f=&mut p.functions[0];
        let choice=f.blocks.iter_mut().find(|b|b.id=="price_choice").unwrap();
        choice.instructions[0].op=literal(b"/sys/transform-price-u16/");
        let threshold=f.blocks.iter_mut().find(|b|b.id=="price_threshold").unwrap();
        // Fixed LE u16, price>=159 iff high byte>0 or low byte>=159.
        // Reuses the paid exact-key synchronous READ and Ok guard.
        let i=|id,op|Instruction{id,op};
        threshold.instructions=vec![
            i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),
            i(12,Op::ByteAt(14,10)),i(20,Op::ByteAt(14,11)),
            i(21,Op::ConstU32(159)),i(23,Op::Div(12,21)),
            i(24,Op::Add(20,23)),i(22,Op::EqU32(24,10))
        ];
        p.validate().expect("typed compact liquidity quote");p
    }

    #[test]
    fn s29_compact_quote_transfer_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;5];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3,4]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),2=>price_decision_root(3),3=>liquidity_first_quote_root(),_=>compact_liquidity_quote_root()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")||key.starts_with("/sys/transform-price-u16/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            let expected_key=if mode==4{"/sys/transform-price-u16/c/2"}else{"/sys/transform-price/c/2"};
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key==expected_key));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                if mode==4{assert_eq!(r.payload,(third_price as u16).to_le_bytes().to_vec());}
                                else{assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));}
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode>=2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_COMPACT_QUOTE tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let reordered=sums[3] as i64-sums[0].max(sums[1]) as i64;
            let compact=sums[4] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta,reordered,compact));
        }
        }
        }
        println!("S29_COMPACT_QUOTE_RESULTS equal_mixture_twice_mean={totals:?}");
    }

