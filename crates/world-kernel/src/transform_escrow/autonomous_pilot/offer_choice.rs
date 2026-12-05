

    // Fixed policies only: no oracle price, no learning or changing the world.
    // Count is resolved slots (paid or declined), not the receipt count.
    fn decline_choice_root(mode:u32)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut work=ctx.clone();
        for id in [14,16,18]{work.push(Param{id,ty:Type::Bytes});}
        work.push(Param{id:19,ty:Type::U32});
        let args=vec![90,14,16,18,19];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        let pos=compute.instructions.iter().position(|i|i.id==20).unwrap();
        let tail=compute.instructions.split_off(pos);
        let submit=compute.terminator.clone();
        compute.instructions.extend([i(26,Op::ConstU32(1)),i(27,Op::EqU32(90,26))]);
        compute.terminator=Terminator::Branch{condition:27,if_true:"middle_decision".into(),true_args:args.clone(),
            if_false:"produce_receipt".into(),false_args:args.clone()};
        let yes=if mode==2{"decline_middle"}else{"produce_receipt"};
        let no=if mode==1{"produce_receipt"}else{"decline_middle"};
        f.blocks.extend([
            Block{id:"middle_decision".into(),params:work.clone(),instructions:vec![
                i(26,Op::ConstU32(32)),i(27,Op::Div(19,26)),i(28,Op::ConstU32(0)),i(29,Op::EqU32(27,28))],
                terminator:Terminator::Branch{condition:29,if_true:yes.into(),true_args:args.clone(),
                    if_false:no.into(),false_args:args.clone()}},
            Block{id:"produce_receipt".into(),params:work.clone(),instructions:tail,terminator:submit},
            Block{id:"decline_middle".into(),params:work,instructions:vec![
                i(10,literal(DECLINE.as_bytes())),i(11,Op::Concat(10,14)),
                i(12,Op::PackByte(90)),i(13,literal(&[0;7])),i(15,Op::Concat(12,13)),
                i(17,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![11,15,17],next:"decline_written".into(),next_args:vec![90]}},
            Block{id:"decline_written".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"chain_advance".into(),true_args:vec![90],
                    if_false:"failed".into(),false_args:vec![90]}}
        ]);
        p.validate().expect("typed finite choice root");p
    }

    #[test]
    fn s29_autonomous_decline_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else{decline_choice_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
            for long in [false,true]{
            for middle_price in [1u64,600]{
                let mut tasks=chain_tasks(first);
                if long{tasks[1].0.held_out_input=vec![255;96];}
                tasks[1].1=middle_price;tasks[2].1=400;
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_declining_transform_sequence(config,tasks.clone(),2200).unwrap();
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
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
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
                        assert!(fee>0);assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        let key=format!("{DECLINE}62");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,1u64.to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}62"),offer_version:1,step});
                        assert_eq!(w.state.objects[OFFER].version,2);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[2].0);
                        assert!(mode==2||(mode==3&&long));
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
                if mode<=1||(mode==3&&!long){assert!(declines.is_empty());}
                if settlements.len()+declines.len()==3{
                    assert!(settlements.iter().any(|s|s.1==2));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_DECLINE_CHOICE mode={mode} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }


    // Paid compact discovery before acquiring the expensive middle payload.
    // Fixed policy ablation, not a learned cost estimate.
    fn summary_choice_root(mode:u32)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90];let fba=vec![90,2];
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="summary_dispatch".into();}
        else{panic!("bounded chain");}
        let mut decode=vec![
            i(10,Op::ConstU32(3)),i(11,Op::ByteAt(2,10)),
            i(12,Op::ConstU32(4)),i(13,Op::ByteAt(2,12)),
            i(14,Op::ConstU32(5)),i(15,Op::ByteAt(2,14)),
            i(16,Op::Add(15,15))
        ];
        // Eight doublings decode the high byte of the LE price.
        for id in 17..=23{decode.push(i(id,Op::Add(id-1,id-1)));}
        decode.extend([
            i(24,Op::Add(13,23)),i(25,Op::ConstU32(200)),
            i(26,Op::Add(11,11)),i(27,Op::Add(25,26)),
            i(28,Op::Div(24,27)),i(29,Op::ConstU32(0)),i(30,Op::EqU32(28,29))
        ]);
        let reject=if mode==1{"chain_read"}else{"summary_decline"};
        let accept=if mode==2{"summary_decline"}else{"chain_read"};
        // Keep the same branch arity in all modes using an adapter.
        let reject=if reject=="chain_read"{"summary_accept"}else{reject};
        let accept=if accept=="chain_read"{"summary_accept"}else{accept};
        f.blocks.extend([
            Block{id:"summary_dispatch".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"summary_read".into(),true_args:args.clone(),
                    if_false:"chain_read".into(),false_args:args.clone()}},
            Block{id:"summary_read".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/transform-summary/1"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_reply".into(),next_args:args.clone()}},
            Block{id:"summary_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_shape".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_shape".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::Len(11)),
                i(13,Op::ConstU32(6)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"summary_version".into(),true_args:vec![90,11],
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_version".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(2)),i(12,Op::Slice(2,10,11)),
                i(13,literal(&[1,0])),i(14,Op::EqBytes(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"summary_decide".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_decide".into(),params:fb.clone(),instructions:decode,
                terminator:Terminator::Branch{condition:30,if_true:reject.into(),true_args:fba.clone(),
                    if_false:accept.into(),false_args:fba.clone()}},
            Block{id:"summary_accept".into(),params:fb.clone(),instructions:vec![],
                terminator:Terminator::Jump{target:"chain_read".into(),args:args.clone()}},
            Block{id:"summary_decline".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::Slice(2,10,11)),
                i(13,Op::HexEncode(12)),i(14,literal(DECLINE.as_bytes())),i(15,Op::Concat(14,13)),
                i(16,Op::PackByte(90)),i(17,literal(&[0;7])),i(18,Op::Concat(16,17)),
                i(19,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![15,18,19],next:"summary_declined".into(),next_args:args.clone()}},
            Block{id:"summary_declined".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"chain_advance".into(),true_args:args.clone(),
                    if_false:"failed".into(),false_args:args}}
        ]);
        p.validate().expect("typed summary choice root");p
    }

    #[test]
    fn s29_summary_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else{summary_choice_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
            for long in [false,true]{
            for middle_price in [1u64,250,600]{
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
                let want_decline=mode==2||(mode==3&&middle_price<200+2*tasks[1].0.held_out_input.len() as u64);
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
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot==1{middle_reads+=1;if mode>0{assert!(summary_at.is_some());assert!(!want_decline);}}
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
                println!("S29_SUMMARY_CHOICE mode={mode} summary_fee={summary_fee} summary_at={summary_at:?} middle_reads={middle_reads} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
            }
        }
    }



    // Four reuse occasions in one finite world. No reset or reinstall.
    fn repeated_summary_choice_root(mode:u32)->Program{
        let mut p=if mode==0{chain_root()}else{summary_choice_root(mode)};
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
        else{panic!("bounded chain");}
        if mode==0{p.validate().unwrap();return p;}
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        dispatch.instructions=vec![i(10,Op::ConstU32(3)),i(11,Op::Mod(90,10)),
            i(12,Op::ConstU32(1)),i(13,Op::EqU32(11,12))];
        if let Terminator::Branch{condition,..}=&mut dispatch.terminator{*condition=13;}
        else{panic!("dispatch branch");}
        let read=f.blocks.iter_mut().find(|b|b.id=="summary_read").unwrap();
        read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::EqU32(90,10))];
        read.terminator=Terminator::Branch{condition:11,if_true:"summary_read_ten".into(),
            true_args:vec![90],if_false:"summary_read_digit".into(),false_args:vec![90]};
        let version=f.blocks.iter_mut().find(|b|b.id=="summary_version").unwrap();
        version.instructions[3].op=Op::PackU16Le(90);
        f.blocks.extend([
            Block{id:"summary_read_ten".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/transform-summary/10"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_reply".into(),next_args:vec![90]}},
            Block{id:"summary_read_digit".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(48)),i(11,Op::Add(90,10)),i(12,Op::PackByte(11)),
                i(13,literal(b"/sys/transform-summary/")),i(14,Op::Concat(13,12))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![14],next:"summary_reply".into(),next_args:vec![90]}}
        ]);
        p.validate().expect("typed repeated summary choice");p
    }

    #[test]
    fn s29_repeated_summary_choice_native(){
        for mode in 0..4{
            let p=repeated_summary_choice_root(mode);
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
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
                let want_decline=|slot:usize|slot%3==1&&(mode==2||(mode==3&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64));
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
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<12&&slot%3==1&&mode>0);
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
                        if slot%3==1&&mode>0{assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot));}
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
                        assert!(want_decline(slot));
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
                if mode<=1{assert!(declines.is_empty());}
                if mode==0{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==12{
                    assert!(settlements.iter().any(|s|s.1==11));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                    assert_eq!(milestones.len(),4);
                    if mode>0{assert_eq!(summaries.len(),4);}
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_REPEATED_CHOICE mode={mode} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }
