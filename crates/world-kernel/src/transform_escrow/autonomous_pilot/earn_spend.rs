    fn literal(bytes:&[u8])->Op{
        Op::ConstBytes{hex:bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()}
    }
    fn root()->Program{
        let i=|id,op|Instruction{id,op};
        let feedback=||vec![Param{id:2,ty:Type::Bytes}];
        let blocks=vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"offer".into(),next_args:vec![]}},
            Block{id:"offer".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compute".into(),true_args:vec![2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"compute".into(),params:feedback(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"task_id")),i(13,Op::JsonFieldString(11,12)),i(14,Op::HexEncode(13)),
                i(15,literal(OUTCOME.as_bytes())),i(16,Op::Concat(15,14)),
                i(17,literal(b"held_out_input")),i(18,Op::JsonFieldBytes(11,17)),
                i(19,Op::Len(18)),i(20,Op::PackByte(19)),i(21,Op::Sha256(18)),
                i(22,Op::Concat(20,21)),i(23,literal(&[0x55;247])),i(24,Op::Concat(22,23)),
                i(25,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,24,25],next:"submitted".into(),next_args:vec![]}},
            Block{id:"submitted".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"workspace".into(),true_args:vec![],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"workspace".into(),params:vec![],instructions:vec![
                i(10,literal(b"/self/earned-workspace")),i(11,literal(&[0x37;2048])),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"worked".into(),next_args:vec![]}},
            Block{id:"worked".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"done".into(),true_args:vec![],if_false:"failed".into(),false_args:vec![]}},
            Block{id:"done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(1))],terminator:Terminator::Return{value:10}},
            Block{id:"failed".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(0))],terminator:Terminator::Return{value:10}}
        ];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("typed earn-spend root");p
    }
    // Isolate representation costs before another code replacement experiment.
    fn binary_read_probe_root(binary:bool,key:&str,expected:&[u8])->Program{
        let mut p=root();
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let fb=vec![Param{id:2,ty:Type::Bytes}];
        let workspace=f.blocks.iter_mut().find(|b|b.id=="workspace").unwrap();
        workspace.instructions=vec![i(10,literal(key.as_bytes()))];
        workspace.terminator=Terminator::Yield{call:if binary{WorldCall::ReadBinary}else{WorldCall::Read},
            args:vec![10],next:"worked".into(),next_args:vec![]};
        let worked=f.blocks.iter_mut().find(|b|b.id=="worked").unwrap();
        worked.instructions=if binary{vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))]}
            else{vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(13,literal(b"Ok")),i(12,Op::EqBytes(11,13))]};
        worked.terminator=Terminator::Branch{condition:12,if_true:"probe_digest".into(),true_args:vec![2],
            if_false:"failed".into(),false_args:vec![]};
        let mut instructions=if binary{vec![
            i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(14,Op::Slice(2,11,12))
        ]}else{vec![i(10,literal(b"payload")),i(14,Op::JsonFieldBytes(2,10))]};
        instructions.extend([i(15,Op::Sha256(14)),i(16,literal(expected)),i(17,Op::EqBytes(15,16))]);
        f.blocks.push(Block{id:"probe_digest".into(),params:fb,instructions,
            terminator:Terminator::Branch{condition:17,if_true:"done".into(),true_args:vec![],
                if_false:"failed".into(),false_args:vec![]}});
        p.validate().unwrap();p
    }

    #[test]
    fn s29_binary_read_feedback_native(){
        // Same read and earned budget in each pair. No additional production
        // after the first receipt; no candidate synthesis or activation.
        for (size,price,foreign) in [(256usize,650u64,false),(1024,650,false),(3281,650,false),
            (3281,1000,false),(3281,32,false),(256,650,true)]{
            let bytes=(0..size).map(|j|(j%256) as u8).collect::<Vec<_>>();
            let expected=Sha256::digest(&bytes);
            let key=if foreign{"/self/binary-foreign"}else{"/self/binary-source"};
            let mut read_pair=None;
            for binary in [false,true]{
                let p=binary_read_probe_root(binary,key,expected.as_slice());
                let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let task=chain_tasks(price)[0].0.clone();
                let mut w=World::with_persistent_transform_escrow(cfg,task,4096,price).unwrap();
                for (key,data) in [(format!("/self/versions/{hash}"),raw.clone()),
                    ("/self/active".into(),hash.as_bytes().to_vec()),("/self/binary-source".into(),bytes.clone())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes:data,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                if foreign{
                    w.state.objects.insert(key.into(),Object{owner:0,version:0,bytes:bytes.clone()});
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,4096u64);
                let (mut fees,mut expired,mut post_fees,mut gas)=(0u64,0u64,0u64,0u64);
                let mut observed=None;let mut feedback_b=0usize;let mut read_step=None;let mut decode_fees=0u64;
                for step in 30..56{
                    if step==32||step==48{expired+=balance-earned;balance=earned;}
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;
                    if step>=32{post_fees+=fee;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if read_step.is_some(){decode_fees+=fee;}
                    if r.code==Code::Gas{gas+=1;}
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let e=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(payer,e.remaining_a);assert_eq!(e.earned_a,Some(earned));
                    assert_eq!(balance+payer,4352-fees-expired);
                    if r.a_credited>0{assert_eq!(step,31);assert_eq!(r.a_credited,price);}
                    if matches!(&w.audit.last().unwrap().action,Some(Action::Read{key:k,..}) if k==key){
                        assert!(observed.is_none());assert!(step>=32);assert_eq!(r.a_credited,0);
                        let expected_code=if foreign{Code::Denied}else if price==32{Code::Gas}else{Code::Ok};
                        assert_eq!(r.code,expected_code);
                        if r.code==Code::Ok{assert_eq!(r.payload,bytes);assert_eq!(r.gas_charged,1+(size as u64).div_ceil(64));}
                        else{assert!(r.payload.is_empty());assert_eq!(r.gas_charged,0);}
                        let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();
                        if binary{
                            let tag=match expected_code{Code::Ok=>0,Code::Denied=>1,Code::Gas=>5,_=>unreachable!()};
                            assert_eq!(feedback[0],tag);assert_eq!(&feedback[1..],r.payload.as_slice());
                        }else{assert_eq!(serde_json::from_slice::<ActionResult>(feedback).unwrap(),r);}
                        feedback_b=feedback.len();read_step=Some(step);
                        observed=Some((r.code,r.gas_charged,r.payload.clone()));
                    }
                }
                assert_eq!(payer,4096-price);
                assert!(observed.is_some());
                if !binary{read_pair=observed.clone();}else{assert_eq!(observed,read_pair);}
                let returned=&w.state.organisms[&ORGANISM_ID].last_return;
                if binary&&!foreign&&price>=650{assert_eq!(*returned,Some(Value::U32(1)));}
                if foreign||price==32{assert_ne!(*returned,Some(Value::U32(1)));}
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_BINARY_READ binary={binary} size={size} price={price} foreign={foreign} root_B={} setup_A={setup} read_step={read_step:?} code={:?} feedback_B={feedback_b} decode_A={decode_fees} post_A={post_fees} final_A={balance} gas={gas} return={returned:?} replay=true",
                    raw.len(),observed.as_ref().map(|v|v.0));
            }
        }
    }

    #[test]
    fn finite_escrow_autonomous_earn_spend(){
        let p=root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        for (id,input) in [("a",vec![44,7,2]),("b",vec![13,9,4,8,2])]{
            let task=TransformTask{task_id:id.into(),examples:vec![],held_out_input:input.clone()};
            let key=format!("{OUTCOME}{:02x}",id.as_bytes()[0]);
            let mut setup_cost=None;
            for price in [1,1000]{
                let config=Config{seed:129,a_gas_per_epoch:12_000,epoch_length:16,..Config::default()};
                let mut w=World::with_transform_escrow(config,task.clone(),1000,price).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                if let Some(previous)=setup_cost{assert_eq!(paid,previous);}else{setup_cost=Some(paid);}
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                while w.state.step<16{w.tick(None);}
                assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=256u64;let mut remaining=1000u64;let mut fees=0;let mut after_fees=0;
                let mut received=0;let mut submitted_at=None;let mut workspace_ok=false;let mut gas=0;
                for _ in 0..12{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    if submitted_at.is_some(){after_fees+=fee;}
                    balance=balance.checked_sub(fee).expect("fees before credit").checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();fees+=fee;received+=r.a_credited;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(remaining,w.state.transform_escrow.as_ref().unwrap().remaining_a);
                    assert_eq!(balance+remaining,1256-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if r.a_credited>0{
                        assert_eq!(r.a_credited,price);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged,20);assert!(submitted_at.is_none());
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        submitted_at=Some(e.step);
                    }
                    if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/earned-workspace")&&r.code==Code::Ok{
                        assert!(submitted_at.is_some());workspace_ok=true;
                    }
                }
                println!("S29_AUTONOMOUS_ESCROW id={id} price={price} root={hash} root_B={} install_A={paid} submitted_at={submitted_at:?} received={received} fees={fees} after_fees={after_fees} final_A={balance} escrow_A={remaining} workspace={workspace_ok} gas={gas} return={:?} storage_B={} replay=true",
                    raw.len(),w.state.organisms[&ORGANISM_ID].last_return,w.state.organisms[&ORGANISM_ID].storage_used);
                assert_eq!(received,price);assert!(submitted_at.is_some());
                let receipt=&w.state.objects[&key];
                assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);assert_eq!(receipt.bytes.len(),280);
                assert_eq!(receipt.bytes[0],input.len() as u8);
                assert_eq!(&receipt.bytes[1..33],Sha256::digest(&input).as_slice());
                assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                assert_eq!(w.state.transform_escrow.as_ref().unwrap().paid_at,submitted_at);
                assert_eq!(w.state.transform_escrow.as_ref().unwrap().paid_a,price);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(w.audit.iter().filter(|e|matches!(&e.action,Some(Action::Write{key:k,..}) if k==&key)).count(),1);
                if price==1000{
                    assert!(workspace_ok);assert_eq!(w.state.objects["/self/earned-workspace"].bytes,vec![0x37;2048]);
                    assert_eq!(w.state.objects["/self/earned-workspace"].version,0);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
                    assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap().finished);
                    assert_eq!(gas,0);assert!(fees>257);
                }else{
                    assert!(!workspace_ok);assert!(!w.state.objects.contains_key("/self/earned-workspace"));assert!(gas>0);
                }
            }
        }
    }


    #[test]
    fn s29_autonomous_persistent_earned_native(){
        let p=root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        for (id,input) in [("a",vec![44,7,2]),("b",vec![13,9,4,8,2])]{
        for price in [1u64,1000]{
        for persistent in [false,true]{
            let task=TransformTask{task_id:id.into(),examples:vec![],held_out_input:input.clone()};
            let key=format!("{OUTCOME}{:02x}",id.as_bytes()[0]);
            let config=Config{seed:129,a_gas_per_epoch:12000,epoch_length:16,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_escrow(config,task,1000,price)}
                else{World::with_transform_escrow(config,task,1000,price)}.unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            // Begin two ticks before boundary. The unchanged root reads then
            // submits, and its next autonomous action occurs at/after step32.
            while w.state.step<30{w.tick(None);}
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=1000u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut submitted_at=None;let mut worked_at=None;let mut post_fees=0u64;let mut gas=0;
            for step in 30..44{
                assert_eq!(w.state.step,step);
                if step==32{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);
                assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,1256-fees-expired);
                let e=w.audit.last().unwrap();
                if r.a_credited>0{
                    assert_eq!(r.a_credited,price);assert!(submitted_at.is_none());
                    assert_eq!(step,31);assert_eq!(r.code,Code::Ok);
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    submitted_at=Some(step);
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/earned-workspace")&&r.code==Code::Ok{
                    assert!(step>=32);assert!(worked_at.is_none());worked_at=Some(step);
                }
            }
            assert_eq!(credit,price);assert_eq!(submitted_at,Some(31));
            let receipt=&w.state.objects[&key];assert_eq!(receipt.owner,ORGANISM_ID);
            assert_eq!(receipt.version,0);assert_eq!(receipt.bytes.len(),280);
            assert_eq!(receipt.bytes[0],input.len() as u8);
            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&input).as_slice());
            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
            let success=persistent&&price==1000;
            assert_eq!(worked_at.is_some(),success);
            assert_eq!(w.state.objects.contains_key("/self/earned-workspace"),success);
            if success{
                assert_eq!(w.state.objects["/self/earned-workspace"].bytes,vec![0x37;2048]);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
                assert!(post_fees>0);assert_eq!(gas,0);
            }
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_AUTONOMOUS_PERSISTENT id={id} persistent={persistent} price={price} root={hash} root_B={} install_A={install} credit={credit} fees={fees} expired_A={expired} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} submitted_at={submitted_at:?} worked_at={worked_at:?} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
        }
    }
