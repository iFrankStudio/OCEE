
    // Two real paid trials, then a bounded policy-state revision.
    // Modes 2/3/4 share exploration and arithmetic; only selection differs.
    // 91=start observation, 92=middle observation, 93=chosen policy
    // (0=accept without summary, 1=existing value gate).
    fn trial_policy_root(mode:u32)->Program{
        assert!((2..=4).contains(&mode));
        let mut p=repeated_summary_choice_root(3);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=(90..=93).map(|id|Param{id,ty:Type::U32}).collect::<Vec<_>>();
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90,91,92,93];let fba=vec![90,91,92,93,2];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(91,Op::ConstU32(0)),i(92,Op::ConstU32(0)),i(93,Op::ConstU32(0))]);
            }else{b.params.splice(1..1,ctx[1..].iter().cloned());}
            let extend=|a:&mut Vec<u32>|{a.splice(1..1,[91,92,93]);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>extend(args),
                Terminator::Branch{true_args,false_args,..}=>{extend(true_args);extend(false_args);},
                Terminator::Yield{next_args,..}=>extend(next_args),
                Terminator::RepeatBounded{body_args,done_args,..}=>{extend(body_args);extend(done_args);},
                Terminator::Return{..}=>{},
                _=>panic!("unexpected repeated graph")
            }
        }
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut dispatch.terminator{*if_true="trial_slot".into();}
        else{panic!("dispatch");}
        f.blocks.extend([
            Block{id:"trial_slot".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(10)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"trial_route".into(),true_args:args.clone(),
                    if_false:"trial_status".into(),false_args:args.clone()}},
            Block{id:"trial_status".into(),params:ctx.clone(),instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"trial_reply".into(),next_args:args.clone()}},
            Block{id:"trial_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"trial_measure".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"trial_measure".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(1)),i(15,Op::EqU32(90,14))],
                terminator:Terminator::Branch{condition:15,if_true:"trial_first".into(),true_args:vec![90,13,92,93],
                    if_false:"trial_middle_or_end".into(),false_args:vec![90,91,92,93,13]}},
            Block{id:"trial_first".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"trial_route".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_middle_or_end".into(),params:{
                let mut ps=ctx.clone();ps.push(Param{id:3,ty:Type::U32});ps
            },instructions:vec![i(10,Op::ConstU32(4)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"trial_second".into(),true_args:vec![90,91,3,93],
                    if_false:"trial_compare".into(),false_args:vec![90,91,92,93,3]}},
            Block{id:"trial_second".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"trial_route".into(),args:vec![90,91,92,10]}},
            // Compare signed gains without underflow: accept iff 2*middle >= start+end.
            // +1 on both sides makes the divisor nonzero.
            Block{id:"trial_compare".into(),params:{
                let mut ps=ctx.clone();ps.push(Param{id:3,ty:Type::U32});ps
            },instructions:vec![
                i(10,Op::Add(92,92)),i(11,Op::Add(91,3)),i(12,Op::ConstU32(1)),
                i(13,Op::Add(10,12)),i(14,Op::Add(11,12)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if mode==3{"trial_choose_accept".into()}else{"trial_choose_value".into()},
                    true_args:args.clone(),
                    if_false:if mode==4{"trial_choose_value".into()}else{"trial_choose_accept".into()},
                    false_args:args.clone()}},
            Block{id:"trial_choose_accept".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"trial_save".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_choose_value".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"trial_save".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_save".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/learned/production-policy")),i(11,Op::PackByte(93)),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"trial_saved".into(),next_args:args.clone()}},
            Block{id:"trial_saved".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"trial_route".into(),true_args:args.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"trial_route".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(93,10))],
                terminator:Terminator::Branch{condition:11,if_true:"chain_read".into(),true_args:args.clone(),
                    if_false:"summary_read".into(),false_args:args}}
        ]);
        p.validate().expect("typed paid trial policy");p
    }

    #[test]
    fn s29_trial_policy_revision_native(){
        for mode in 0..5{
            let p=if mode==0{repeated_summary_choice_root(0)}else if mode==1{repeated_summary_choice_root(3)}else{trial_policy_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [650u64,1000]{
            for tape in ["LOW_FIRST","HIGH_FIRST","INTERLEAVED","REVERSE"]{
            for summary_fee in [2u64,32]{
                // Equal opportunity multiset, different ordering.
                let choices:[(bool,u64);4]=match tape{
                    "LOW_FIRST"=>[(false,1),(true,250),(false,250),(true,600)],
                    "HIGH_FIRST"=>[(true,600),(false,250),(true,250),(false,1)],
                    "INTERLEAVED"=>[(false,250),(true,600),(false,1),(true,250)],
                    _=>[(true,250),(false,1),(true,600),(false,250)]
                };
                let templates=chain_tasks(first);
                let tasks=(0..12usize).map(|slot|{
                    let mut task=templates[slot%3].0.clone();
                    task.task_id=char::from(b'a'+slot as u8).to_string();
                    let price=if slot==0{first}else if slot%3==1{
                        let (long,price)=choices[slot/3];
                        if long{task.held_out_input=vec![255;96];}price
                    }else{250};
                    (task,price)
                }).collect::<Vec<_>>();
                assert_eq!(tasks.iter().map(|(_,p)|*p).sum::<u64>(),first+2851);
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_long_summarized_transform_sequence(config,tasks.clone(),4096,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,4096u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut at64,mut gas)=(0u64,0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summaries=Vec::new();
                let mut observations=Vec::<(usize,u64)>::new();
                let mut selected=None;
                let use_value=|slot:usize,selected:Option<u8>|mode==1||(mode>=2&&(slot==4||(slot>=7&&selected==Some(1))));
                let want_decline=|slot:usize,selected:Option<u8>|slot%3==1&&use_value(slot,selected)&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64;
                let mut milestones=Vec::new();
                for step in 30..78{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48||step==64{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else if step==48{at48=balance;}else{at64=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,4352-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert!(mode>=2);assert_eq!(slot,[1,4,7][observations.len()]);
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        observations.push((slot,balance));
                    }
                    if matches!(&a.action,Some(Action::Write{key,..}) if key=="/self/learned/production-policy")&&r.code==Code::Ok{
                        assert!(mode>=2&&slot==7);assert_eq!(observations.len(),3);assert!(selected.is_none());
                        assert_eq!(r.a_credited,0);assert!(fee>0);
                        let chosen=if mode==3{0}else if mode==4{1}else{
                            u8::from(2*observations[1].1<observations[0].1+observations[2].1)
                        };
                        let object=&w.state.objects["/self/learned/production-policy"];
                        assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                        assert_eq!(object.bytes,vec![chosen]);selected=Some(chosen);
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<12&&slot%3==1&&use_value(slot,selected));
                        assert!(!summaries.iter().any(|(_,i)|*i==slot));
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![tasks[slot].0.task_id.as_bytes()[0],slot as u8,0,tasks[slot].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(tasks[slot].1 as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summaries.push((step,slot));
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<12);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot%3==1&&use_value(slot,selected){assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot,selected));}
                        if mode>=2&&slot>=7{assert!(selected.is_some());}
                    }
                    if r.a_credited>0{
                        assert!(slot<12);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert!(slot<12&&slot%3==1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!reads.iter().any(|(_,i)|*i==slot));
                        let id=tasks[slot].0.task_id.as_bytes()[0];let key=format!("{DECLINE}{id:02x}");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,(slot as u64).to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}{id:02x}"),offer_version:slot as u64,step});
                        assert_eq!(w.state.objects[OFFER].version,slot as u64+1);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[slot+1].0);
                        assert!(want_decline(slot,selected));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                    let resolved=settlements.len()+declines.len();
                    if resolved>0&&resolved%3==0&&milestones.len()<resolved/3{milestones.push((step,resolved,balance,post_fees,post_credit));}
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode==0{assert!(declines.is_empty());}
                assert_eq!(w.state.objects.contains_key("/self/learned/production-policy"),selected.is_some());
                if mode==0{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==12{
                    assert!(settlements.iter().any(|s|s.1==11));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                    assert_eq!(milestones.len(),4);
                    if mode==1{assert_eq!(summaries.len(),4);}
                    if mode>=2{assert_eq!(observations.len(),3);assert_eq!(summaries.len(),if selected==Some(1){3}else{1});}
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_TRIAL_POLICY mode={mode} selected={selected:?} observations={observations:?} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }

    // A second gate only on long, nominally profitable offers.
    // Both arms pay the same status observation and comparison cost.
    fn summary_liquidity_choice_root(use_gate:bool)->Program{
        let mut p=summary_choice_root(3);let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut reply=fb.clone();reply.push(Param{id:3,ty:Type::Bytes});
        let args=vec![90];let fba=vec![90,2];let rep=vec![90,2,3];
        let accept=f.blocks.iter_mut().find(|b|b.id=="summary_accept").unwrap();
        accept.instructions=vec![
            i(10,Op::ConstU32(3)),i(11,Op::ByteAt(2,10)),
            i(12,Op::ConstU32(32)),i(13,Op::Div(11,12)),
            i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))];
        accept.terminator=Terminator::Branch{condition:15,if_true:"chain_read".into(),true_args:args.clone(),
            if_false:"summary_cash_read".into(),false_args:fba.clone()};
        f.blocks.extend([
            Block{id:"summary_cash_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_cash_reply".into(),next_args:fba.clone()}},
            Block{id:"summary_cash_reply".into(),params:reply.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(3,10)),
                i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_cash_decide".into(),true_args:rep,
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_cash_decide".into(),params:reply,instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(3,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(500)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if use_gate{"summary_decline".into()}else{"summary_cash_continue".into()},
                    true_args:fba.clone(),if_false:"summary_cash_continue".into(),false_args:fba}},
            Block{id:"summary_cash_continue".into(),params:fb,instructions:vec![],
                terminator:Terminator::Jump{target:"chain_read".into(),args}}
        ]);
        p.validate().expect("typed long-offer cash gate");p
    }

    #[test]
    fn s29_summary_liquidity_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else if mode==1{summary_choice_root(3)}else{summary_liquidity_choice_root(mode==3)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,450,550,650,1000]{
            for long in [false,true]{
            for middle_price in [250u64,600]{
            for summary_fee in [2u64,32]{
                let mut tasks=chain_tasks(first);
                if long{tasks[1].0.held_out_input=vec![255;96];}
                tasks[1].1=middle_price;tasks[2].1=400;
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_summarized_transform_sequence(config,tasks.clone(),2200,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,2200u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut gas)=(0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summary_at=None;let mut middle_reads=0u64;
                let mut want_decline=mode>0&&middle_price<200+2*tasks[1].0.held_out_input.len() as u64;
                let mut cash_at=None;let mut cash_available=None;
                for step in 30..54{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else{at48=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,2456-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/transform-summary/1")&&r.code==Code::Ok{
                        assert_eq!(slot,1);assert!(mode>0);assert!(summary_at.is_none());
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![b'b',1,0,tasks[1].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(middle_price as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summary_at=Some(step);
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert!(mode>=2&&long&&!want_decline);assert_eq!(slot,1);
                        assert!(summary_at.is_some_and(|s|s<step));assert!(cash_at.is_none());
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        cash_at=Some(step);cash_available=Some(balance);
                        if mode==3&&balance<500{want_decline=true;}
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot==1{middle_reads+=1;if mode>0{assert!(summary_at.is_some());assert!(!want_decline);}
                            if mode>=2&&long{assert!(cash_at.is_some());}}
                    }
                    if r.a_credited>0{
                        assert!(slot<3);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert_eq!(slot,1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summary_at.is_some_and(|s|s<step));assert_eq!(middle_reads,0);
                        let key=format!("{DECLINE}62");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,1u64.to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}62"),offer_version:1,step});
                        assert_eq!(w.state.objects[OFFER].version,2);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[2].0);
                        assert!(want_decline);
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if !want_decline{assert!(declines.is_empty());}
                if mode==0{assert!(summary_at.is_none());}
                if summary_at.is_some()&&want_decline{assert_eq!(middle_reads,0);}
                if settlements.len()+declines.len()==3{
                    assert!(settlements.iter().any(|s|s.1==2));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_SUMMARY_LIQUIDITY mode={mode} cash_at={cash_at:?} cash_available={cash_available:?} summary_fee={summary_fee} summary_at={summary_at:?} middle_reads={middle_reads} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
            }
        }
    }
