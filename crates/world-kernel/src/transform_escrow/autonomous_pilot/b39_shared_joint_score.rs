
    // B39f.5q: one installed exact mask engine for both supervised
    // screening and unlabeled prior-agreement scoring. The mode byte
    // selects input parsing and result reduction, not a target rule.
    // 0 || prior4 || JSON example -> mask9
    // 1 || prior4 || live9 || raw query -> count1 (Bytes)
    fn b39_shared_joint_score_tool()->Program{
        let mut p=b39_packed_joint_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        q.id="mask_input".into();
        q.instructions.extend([i(80,Op::ConstU32(0)),i(81,literal(&[0u8;9]))]);
        if let Terminator::Branch{true_args,..}=&mut q.terminator{true_args.extend([80,81]);}else{unreachable!()}
        let raw=b39_prior_agreement_tool();
        let mut q=raw.functions[0].blocks[0].clone();
        q.id="score_input".into();
        q.instructions.push(i(80,Op::ConstU32(1)));
        q.terminator=Terminator::Jump{target:"compare".into(),args:vec![44,13,14,15,17,44,2,45,80,50]};
        blocks.push(q);
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        q.params.extend([u(80),b(81)]);
        let mask=match q.terminator{Terminator::Return{value}=>value,_=>unreachable!()};
        q.instructions.extend([i(900,Op::ConstU32(0)),i(901,Op::EqU32(80,900))]);
        q.terminator=Terminator::Branch{condition:901,if_true:"mask_return".into(),true_args:vec![mask],if_false:"score_reduce".into(),false_args:vec![mask,81]};
        let table=(0..=255u32).map(|n|n.count_ones() as u8).collect::<Vec<_>>();
        let mut ins=vec![i(10,literal(&table)),i(11,Op::ConstU32(0))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=11;
        for row in 0..9u32{
            let k=emit(Op::ConstU32(row));let a=emit(Op::ByteAt(0,k));let b=emit(Op::ByteAt(1,k));
            let live=emit(Op::And(a,b));let n=emit(Op::ByteAt(10,live));count=emit(Op::Add(count,n));
        }
        let packed=emit(Op::PackByte(count));
        blocks.extend([
            Block{id:"mask_return".into(),params:vec![b(0)],instructions:vec![],terminator:Terminator::Return{value:0}},
            Block{id:"score_reduce".into(),params:vec![b(0),b(1)],instructions:ins,terminator:Terminator::Return{value:packed}},
            Block{id:"mode_check".into(),params:vec![b(0),u(10)],instructions:vec![i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"score_input".into(),true_args:vec![0],if_false:"bad_mode".into(),false_args:vec![]}},
            Block{id:"bad_mode".into(),params:vec![],instructions:vec![i(10,literal(b""))],terminator:Terminator::Return{value:10}}
        ]);
        blocks.insert(0,Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
            i(10,Op::ConstU32(0)),i(11,Op::ByteAt(0,10)),i(12,Op::ConstU32(1)),
            i(13,Op::Len(0)),i(14,Op::Sub(13,12)),i(15,Op::Slice(0,12,14)),i(16,Op::EqU32(11,10))],
            terminator:Terminator::Branch{condition:16,if_true:"mask_input".into(),true_args:vec![15],if_false:"mode_check".into(),false_args:vec![15,11]}});
        p.validate().expect("B39 shared joint mask and agreement scorer");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_shared_joint_score(){
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let predict=|row:usize,k:usize,x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let edit=|y:u32,a:usize|if a<4{y+f[a]}else{y^f[a%4]};
                let y=b39_rule_value(prior,x);
                edit(if row==0{y}else{edit(y,row-1)},k)
            };
            let mut costs=vec![];
            for shared in [false,true]{
                let mask=b39_packed_joint_filter();let mh=mask.content_hash().unwrap();
                let score=b39_sparse_prior_agreement_tool();let sh=score.content_hash().unwrap();
                let fused=b39_shared_joint_score_tool();let fh=fused.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let installs=if shared{vec![(&fh,&fused)]}else{vec![(&mh,&mask),(&sh,&score)]};
                for (h,p) in installs{
                    let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{h}"),bytes:p.canonical_bytes(),expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let setup=fees;let mut live=vec![255u8;9];let mut scores=vec![];
                for (index,x) in observations.iter().enumerate(){
                    if index==5{
                        for q in &menu{
                            let expected=(0..9usize).map(|row|(0..8usize).filter(|&k|live[row]&(1u8<<k)!=0&&predict(row,k,q)==b39_rule_value(prior,q)).count()).sum::<usize>() as u32;
                            let mut input=if shared{vec![1]}else{vec![]};input.extend(prior);input.extend(&live);input.extend(q);
                            let a=Action::Exec{actor:ORGANISM_ID,program_hash:if shared{fh.clone()}else{sh.clone()},input};
                            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),if shared{Value::Bytes(vec![expected as u8])}else{Value::U32(expected)});
                            assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;scores.push(expected);
                        }
                    }
                    let target=b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
                    let mut expected=vec![0u8;9];
                    for row in 0..9usize{for k in 0..8usize{if predict(row,k,x)==target{expected[row]|=1u8<<k;}}}
                    let mut input=if shared{vec![0]}else{vec![]};input.extend(prior);
                    input.extend(serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap());
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:if shared{fh.clone()}else{mh.clone()},input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected.clone()));
                    for (a,b) in live.iter_mut().zip(expected){*a&=b;}
                    assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let bytes=if shared{fused.canonical_bytes().len()}else{mask.canonical_bytes().len()+score.canonical_bytes().len()};
                println!("B39_SHARED_JOINT_SCORE ordinal={ordinal} shared={shared} scores={scores:?} setup_A={setup} execution_A={} total_A={fees} tool_B={bytes} replay=true",fees-setup);
                costs.push(fees);
            }
            println!("B39_SHARED_JOINT_SCORE_COMPARISON ordinal={ordinal} separate={} shared={}",costs[0],costs[1]);
        }
    }
