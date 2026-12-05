
    // B32a: small deliberately redundant pure tool. The new version
    // reuses a digest already computed, rather than hashing twice.
    fn earned_digest_tool(revised:bool)->Program{
        let i=|id,op|Instruction{id,op};
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(2,Op::Sha256(0)),i(3,Op::ConstU32(0)),i(4,Op::ConstU32(32)),
                    i(5,if revised{Op::Slice(2,3,4)}else{Op::Sha256(0)})],
                terminator:Terminator::Return{value:5}}]}]};
        p.validate().unwrap();p
    }

    fn earned_revision_root(old_hash:&str,revise:bool)->Program{
        let mut p=root();let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"workspace"|"worked"|"done"));
        let b=f.blocks.iter_mut().find(|b|b.id=="submitted").unwrap();
        b.terminator=Terminator::Branch{condition:13,if_true:"revision_gate".into(),true_args:vec![],
            if_false:"failed".into(),false_args:vec![]};
        let hash=Param{id:80,ty:Type::Bytes};let fb=Param{id:2,ty:Type::Bytes};
        let target=Param{id:81,ty:Type::Bytes};let input=Param{id:82,ty:Type::Bytes};
        let digest=Param{id:83,ty:Type::Bytes};
        let success=|yes:&str,args:Vec<u32>|Terminator::Branch{condition:13,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        f.blocks.extend([
            Block{id:"revision_gate".into(),params:vec![],instructions:vec![
                i(80,literal(old_hash.as_bytes())),i(10,Op::ConstBool(revise))],
                terminator:Terminator::Branch{condition:10,if_true:"read_old_tool".into(),true_args:vec![80],
                    if_false:"read_second".into(),false_args:vec![80]}},
            Block{id:"read_old_tool".into(),params:vec![hash.clone()],instructions:vec![
                i(10,literal(b"/self/versions/")),i(11,Op::Concat(10,80))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![11],next:"rewrite_tool".into(),next_args:vec![]}},
            Block{id:"rewrite_tool".into(),params:vec![fb.clone()],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(14,Op::Slice(2,10,12)),
                i(15,literal(b"entry")),i(16,Op::ConstU32(5)),
                i(17,literal(&serde_json::to_vec(&Op::Slice(2,3,4)).unwrap())),
                i(18,Op::RewriteOp(14,15,16,17)),i(19,literal(b"OCEE-PROGRAM-V1\0")),
                i(20,Op::Concat(19,18)),i(21,Op::Sha256(20)),i(80,Op::HexEncode(21)),
                i(22,literal(b"/self/versions/")),i(23,Op::Concat(22,80)),i(24,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,18,24],next:"tool_written".into(),next_args:vec![80]}},
            Block{id:"tool_written".into(),params:vec![hash.clone(),fb.clone()],instructions:ok(),
                terminator:success("read_second",vec![80])},
            Block{id:"read_second".into(),params:vec![hash.clone()],instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"second_input".into(),next_args:vec![80]}},
            Block{id:"second_input".into(),params:vec![hash.clone(),fb.clone()],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"task_id")),
                i(13,Op::JsonFieldString(11,12)),i(14,Op::HexEncode(13)),i(15,literal(OUTCOME.as_bytes())),i(81,Op::Concat(15,14)),
                i(17,literal(b"held_out_input")),i(82,Op::JsonFieldBytes(11,17))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![80,82],next:"exec_checked".into(),next_args:vec![80,81,82]}},
            Block{id:"exec_checked".into(),params:vec![hash.clone(),target.clone(),input.clone(),fb.clone()],instructions:ok(),
                terminator:success("verify_digest",vec![80,81,82,2])},
            Block{id:"verify_digest".into(),params:vec![hash.clone(),target.clone(),input.clone(),fb.clone()],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(83,Op::JsonFieldBytes(11,12)),
                i(14,Op::Sha256(82)),i(13,Op::EqBytes(83,14))],
                terminator:success("adopt_gate",vec![80,81,82,83])},
            Block{id:"adopt_gate".into(),params:vec![hash.clone(),target.clone(),input.clone(),digest.clone()],
                instructions:vec![i(10,Op::ConstBool(revise))],
                terminator:Terminator::Branch{condition:10,if_true:"adopt_tool".into(),true_args:vec![80,81,82,83],
                    if_false:"second_emit".into(),false_args:vec![81,82,83]}},
            Block{id:"adopt_tool".into(),params:vec![hash.clone(),target.clone(),input.clone(),digest.clone()],
                instructions:vec![i(10,literal(b"/self/tools/production-digest")),i(11,Op::ConstU32(0))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,80,11],next:"adopted".into(),next_args:vec![81,82,83]}},
            Block{id:"adopted".into(),params:vec![target.clone(),input.clone(),digest.clone(),fb.clone()],instructions:ok(),
                terminator:success("second_emit",vec![81,82,83])},
            Block{id:"second_emit".into(),params:vec![target,input,digest],instructions:vec![
                i(19,Op::Len(82)),i(20,Op::PackByte(19)),i(22,Op::Concat(20,83)),i(23,literal(&[0x55;247])),
                i(24,Op::Concat(22,23)),i(25,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![81,24,25],next:"second_written".into(),next_args:vec![]}},
            Block{id:"second_written".into(),params:vec![fb],instructions:ok(),terminator:success("second_done",vec![])},
            Block{id:"second_done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(2))],terminator:Terminator::Return{value:10}}
        ]);
        p.validate().expect("earned executable tool revision");p
    }

    #[test]
    fn s29_earned_tool_revision_native(){
        let old=earned_digest_tool(false);let new=earned_digest_tool(true);
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        assert_ne!(old_hash,new_hash);
        for first in [200u64,1000]{
        for size in [16usize,255]{
        for revise in [false,true]{
            let p=earned_revision_root(&old_hash,revise);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let input=(0..size).map(|j|((j*31+17)%256) as u8).collect::<Vec<_>>();
            let tasks=vec![(TransformTask{task_id:"a".into(),examples:vec![],held_out_input:vec![44,7,2]},first),
                (TransformTask{task_id:"b".into(),examples:vec![],held_out_input:input.clone()},200)];
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_persistent_transform_sequence(cfg,tasks.clone(),1400).unwrap();
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(REG.into(),old_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut first_paid=false;let mut second_paid=false;let mut old_read=false;
            let mut installed=false;let mut adopted=false;let mut exec_fee=0u64;let mut edit_fees=0u64;
            let mut fail_block=String::from("none");let mut at32=0u64;
            while w.state.step<64{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,1400-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(quota,0);assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Read{key,..}) if key==&old_key=>{
                        assert!(revise&&first_paid&&k>=32&&!old_read);assert_eq!(r.payload,old.canonical_bytes());old_read=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&old_read&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,*bytes);assert_eq!(r.a_credited,0);installed=true;
                    },
                    Some(Action::Exec{program_hash,input:actual,..})=>{
                        assert!(first_paid&&k>=32);assert_eq!(actual,&input);assert_eq!(program_hash,if revise{&new_hash}else{&old_hash});
                        if revise{assert!(installed);}
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(Sha256::digest(&input).to_vec()));
                        exec_fee=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&exec_fee>0&&k>=32&&!adopted);assert_eq!(bytes,new_hash.as_bytes());
                        assert_eq!(*expected_version,Some(0));assert_eq!(w.state.objects[key].version,1);adopted=true;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let j=usize::from(first_paid);let task=&tasks[j].0;
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));assert_eq!(bytes,&expected);
                        assert_eq!(r.a_credited,tasks[j].1);
                        if j==0{assert_eq!(k,31);first_paid=true;}else{assert!(exec_fee>0&&(!revise||adopted));second_paid=true;}
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(first_paid);assert_eq!(at32,first);
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&new_key),installed);
            assert_eq!(w.state.objects[REG].bytes,if adopted{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_EARNED_REVISION first={first} size={size} revise={revise} root_hash={hash} root_B={} install_A={install} old_B={} new_B={} step={} first_paid={first_paid} second_paid={second_paid} old_read={old_read} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} edit_action_slice_A={edit_fees} exec_A={exec_fee} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} replay=true",
                raw.len(),old.canonical_bytes().len(),new.canonical_bytes().len(),w.state.step);
        }
        }
        }
    }

    // B32b: after the B32a path, read the actual registry again and
    // execute its selected immutable tool for a further 22 distinct jobs.
    fn earned_revision_reuse_root(old_hash:&str,revise:bool)->Program{
        let mut p=earned_revision_root(old_hash,revise);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let mut blocks=vec![];
        // Reuse the existing paid offer/EXEC/validation/output path.
        // Bypass only the one-time adoption gate on subsequent invocations.
        let names=["read_second","second_input","exec_checked","verify_digest","second_emit","second_written"];
        let rename=|s:&str|if names.contains(&s){format!("reuse_{s}")}else{s.to_string()};
        for name in names{
            let mut b=f.blocks.iter().find(|b|b.id==name).unwrap().clone();
            b.id=rename(&b.id);
            b.params.insert(0,Param{id:99,ty:Type::Bytes});
            let forward=|target:&mut String,args:&mut Vec<u32>|{
                if target=="adopt_gate"{*target="reuse_emit_bridge".into();}
                else if target=="second_done"{*target="reuse_header".into();}
                else{*target=rename(target);}
                if target!="failed"{args.insert(0,99);}
            };
            match &mut b.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                _=>panic!("unexpected reuse block")
            }
            blocks.push(b);
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="second_done").unwrap();
        b.instructions=vec![i(10,literal(b"/self/tools/production-digest"))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"reuse_registry".into(),next_args:vec![]};
        blocks.extend([
            Block{id:"reuse_registry".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(65)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"reuse_registry_hash".into(),true_args:vec![2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"reuse_registry_hash".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(64)),i(99,Op::Slice(2,10,11))],
                terminator:Terminator::Jump{target:"reuse_header".into(),args:vec![99]}},
            Block{id:"reuse_header".into(),params:vec![Param{id:99,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:22,body:"reuse_read_second".into(),body_args:vec![99,99],
                    done:"reuse_done".into(),done_args:vec![]}},
            Block{id:"reuse_emit_bridge".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:80,ty:Type::Bytes},
                Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes},Param{id:83,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Jump{target:"reuse_second_emit".into(),args:vec![99,81,82,83]}},
            Block{id:"reuse_done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(24))],
                terminator:Terminator::Return{value:10}}
        ]);
        f.blocks.extend(blocks);p.validate().expect("bounded paid registry reuse");p
    }

    #[test]
    fn s29_earned_revision_amortization_native(){
        earned_revision_verification_matrix(&[0,1],&[true]);
    }

    #[test]
    fn s29_earned_revision_verification_native(){
        earned_revision_verification_matrix(&[0,1,2],&[true,false]);
    }

    fn earned_revision_verification_matrix(modes:&[u32],verification:&[bool]){
        let old=earned_digest_tool(false);let new=earned_digest_tool(true);
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        for size in [64usize,128]{
        for &mode in modes{
        for &verify_each in verification{
            assert!(mode<=2);
            let revise=mode==1;let efficient_genesis=mode==2;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            if !verify_each{
                // Keep first candidate verification unchanged. For later
                // jobs retain EXEC success checks and actual digest parsing;
                // the independent buyer still verifies every result.
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                assert!(matches!(b.instructions.iter().find(|i|i.id==14).unwrap().op,Op::Sha256(82)));
                b.instructions.retain(|i|i.id!=14);
                b.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstBool(true);
                p.validate().expect("one-time validation ablation");
            }
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{1000u64}else{300})
            }).collect::<Vec<_>>();
            let endowment=7900u64;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&execs==1&&!adopted);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);assert_eq!(execs,paid-1);
                        assert_eq!(program_hash,if revise||efficient_genesis{&new_hash}else{&old_hash});
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(Sha256::digest(input).to_vec()));
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));assert_eq!(bytes,&expected);
                        assert_eq!(r.a_credited,*price);if paid==0{assert_eq!(k,31);}else{assert_eq!(execs,paid);}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,1000);
            assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if adopted||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_EARNED_AMORTIZE size={size} mode={mode} verify_each={verify_each} revise={revise} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
        }
    }

    #[test]
    fn s29_earned_revision_fault_native(){
        // Same old executable in all four arms. Register 6 holds a deliberately
        // stale digest from the first validation sample, not a learned feature.
        let size=64usize;
        let sample=|j:usize| (0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect::<Vec<_>>();
        let stale=Sha256::digest(sample(1)).to_vec();
        assert_ne!(stale,Sha256::digest(sample(2)).to_vec());
        let mut old=earned_digest_tool(false);
        old.functions[0].blocks[0].instructions.insert(3,Instruction{id:6,op:literal(&stale)});
        old.validate().unwrap();
        for faulty in [false,true]{
        let replacement=if faulty{Op::Slice(6,3,4)}else{Op::Slice(2,3,4)};
        let mut new=old.clone();
        new.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=replacement.clone();
        new.validate().unwrap();
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        // Independent isolated execution preflight: the same actual candidate
        // is correct on sample 1 and either correct or stale on sample 2.
        let mut pre=World::with_bounded_transform_sequence(Config{seed:129,a_gas_per_epoch:12000,..Config::default()},
            vec![(TransformTask{task_id:"p".into(),examples:vec![],held_out_input:sample(1)},300),
                (TransformTask{task_id:"q".into(),examples:vec![],held_out_input:sample(2)},300)],600,Some(24)).unwrap();
        assert_eq!(pre.tick(Some(Action::Write{actor:ORGANISM_ID,key:new_key.clone(),bytes:new.canonical_bytes(),expected_version:None})).code,Code::Ok);
        for j in [1usize,2]{
            let input=sample(j);
            let res=pre.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:new_hash.clone(),input:input.clone()}));
            assert_eq!(res.code,Code::Ok);
            let expected=if faulty{stale.clone()}else{Sha256::digest(&input).to_vec()};
            assert_eq!(serde_json::from_slice::<Value>(&res.payload).unwrap(),Value::Bytes(expected));
        }
        for verify_each in [true,false]{
            let revise=true;let efficient_genesis=false;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="rewrite_tool").unwrap();
            b.instructions.iter_mut().find(|i|i.id==17).unwrap().op=literal(&serde_json::to_vec(&replacement).unwrap());
            p.validate().unwrap();
            if !verify_each{
                // Keep first candidate verification unchanged. For later
                // jobs retain EXEC success checks and actual digest parsing;
                // the independent buyer still verifies every result.
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                assert!(matches!(b.instructions.iter().find(|i|i.id==14).unwrap().op,Op::Sha256(82)));
                b.instructions.retain(|i|i.id!=14);
                b.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstBool(true);
                p.validate().expect("one-time validation ablation");
            }
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{1000u64}else{300})
            }).collect::<Vec<_>>();
            let endowment=7900u64;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut first_mismatch=None;let mut wrong_writes=0usize;let mut conflict_at=None;let mut wrong_key=None;
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                if r.code==Code::Conflict{
                    assert!(faulty&&!verify_each&&wrong_writes==1);assert_eq!(r.a_credited,0);
                    assert!(matches!(action,Some(Action::Write{key,..}) if Some(key)==wrong_key.as_ref()));
                    conflict_at=Some(k);
                    // Continue through the controller's actual failed return.
                    continue;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&execs==1&&!adopted);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);
                        if wrong_writes==0{assert_eq!(execs,paid-1);}
                        assert_eq!(program_hash,if revise||efficient_genesis{&new_hash}else{&old_hash});
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        let truth=Sha256::digest(input).to_vec();
                        let actual=if faulty{stale.clone()}else{truth.clone()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(actual.clone()));
                        if actual!=truth&&first_mismatch.is_none(){first_mismatch=Some(k);assert_eq!(paid,2);}
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));
                        if bytes!=&expected{
                            assert!(faulty&&!verify_each&&paid==2&&wrong_writes==0);
                            assert_eq!(&bytes[1..33],stale.as_slice());assert_eq!(r.a_credited,0);
                            assert_eq!(w.state.objects[key].bytes,*bytes);
                            wrong_writes+=1;wrong_key=Some(key.clone());
                        }else{
                        assert_eq!(r.a_credited,*price);if paid==0{assert_eq!(k,31);}else{assert_eq!(execs,paid);}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                        }
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,1000);
            assert!(installed&&adopted);assert_eq!(registry_reads,1);
            if faulty{
                assert_eq!(paid,2);assert!(first_mismatch.is_some());assert!(!gas_stop);
                assert_eq!(wrong_writes,usize::from(!verify_each));
                assert_eq!(conflict_at.is_some(),!verify_each);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                let third_key=format!("{OUTCOME}{:02x}",tasks[2].0.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&third_key),!verify_each);
            }else{
                assert_eq!(paid,24);assert!(first_mismatch.is_none());assert_eq!(wrong_writes,0);
                assert!(!gas_stop);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));
            }
            assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if adopted||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_EARNED_FAULT size={size} faulty={faulty} verify_each={verify_each} mismatch={first_mismatch:?} wrong_writes={wrong_writes} conflict_at={conflict_at:?} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
    }
