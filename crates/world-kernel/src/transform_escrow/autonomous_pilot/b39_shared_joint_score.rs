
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


    // B39f.6i: reuse exact inverse-target index across all nine prefix
    // rows of the low-depth shared screening/scoring core. Both indices
    // retain the original eight final-edit identities, including aliases.
    fn b39_indexed_shared_joint_score_tool()->Program{
        let mut p=b39_shared_joint_score_tool();
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        let result=match &q.terminator{Terminator::Branch{true_args,..}=>true_args[0],_=>unreachable!()};
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![i(1000,literal(&[0u8;32])),i(1001,literal(&[0u8;64])),
            i(1002,Op::ConstU32(31)),i(1003,Op::ConstU32(32)),i(1004,Op::ConstU32(2047))];
        let mut next=1005u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut first=vec![44];let mut lo=1000;let mut hi=1001;
        for op in 0..2u32{for (k,feature) in [13u32,14,15,17].into_iter().enumerate(){
            first.push(emit(if op==0{Op::Add(44,feature)}else{Op::Xor(44,feature)}));
            let z=emit(if op==0{Op::Sub(12,feature)}else{Op::Xor(12,feature)});
            let z=emit(Op::And(z,1004));
            let a=emit(Op::And(z,1002));let c=emit(Op::Div(z,1003));
            let w=emit(Op::ConstU32(1u32<<(4*op+k as u32)));
            let old=emit(Op::ByteAt(lo,a));let sum=emit(Op::Add(old,w));lo=emit(Op::ReplaceByte(lo,a,sum));
            let old=emit(Op::ByteAt(hi,c));let sum=emit(Op::Add(old,w));hi=emit(Op::ReplaceByte(hi,c,sum));
        }}
        let mut bytes=vec![];
        for a in first{
            let l=emit(Op::And(a,1002));let h=emit(Op::Div(a,1003));
            let l=emit(Op::ByteAt(lo,l));let h=emit(Op::ByteAt(hi,h));
            let mask=emit(Op::And(l,h));bytes.push(emit(Op::PackByte(mask)));
        }
        let a=emit(Op::Concat4(bytes[1],bytes[2],bytes[3],bytes[4]));
        let c=emit(Op::Concat4(bytes[5],bytes[6],bytes[7],bytes[8]));
        let tail=emit(Op::Concat(a,c));
        ins.extend([i(result,Op::Concat(bytes[0],tail)),i(900,Op::ConstU32(0)),i(901,Op::EqU32(80,900))]);
        q.instructions=ins;
        p.validate().expect("B39 indexed shared joint mask and score");
        b39_prune_learning_parameters(p)
    }

    #[test]
    fn s29_b39_depth_handoff_native_indexed_shared_joint_score(){
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let predict=|row:usize,k:usize,x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let edit=|y:u32,e:usize|if e<4{y+f[e]}else{y^f[e%4]};
                let y=b39_rule_value(prior,x);
                edit(if row==0{y}else{edit(y,row-1)},k)
            };
            for (kind,tool) in [("packed",b39_shared_joint_score_tool()),("indexed",b39_indexed_shared_joint_score_tool())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut live=vec![255u8;9];let mut scores=vec![];let mut screen_A=0u64;let mut score_A=0u64;
                for (index,x) in observations.iter().enumerate(){
                    if index==5{
                        for q in &menu{
                            let expected=(0..9usize).map(|row|(0..8usize).filter(|&k|live[row]&(1u8<<k)!=0&&predict(row,k,q)==b39_rule_value(prior,q)).count()).sum::<usize>() as u8;
                            let mut input=vec![1];input.extend(prior);input.extend(&live);input.extend(q);
                            let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(vec![expected]));
                            let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;score_A+=cost;assert_eq!(t.a_credited,0);scores.push(expected);
                        }
                    }
                    let target=b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
                    let mut expected=vec![0u8;9];
                    for row in 0..9usize{for k in 0..8usize{if predict(row,k,x)==target{expected[row]|=1u8<<k;}}}
                    let mut input=vec![0];input.extend(prior);input.extend(serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap());
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected.clone()));
                    for (a,b) in live.iter_mut().zip(expected){*a&=b;}
                    let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;screen_A+=cost;assert_eq!(t.a_credited,0);
                }
                let main=fees;
                for x in [vec![255u8;192],(0..255usize).map(|k|(k*31%256) as u8).collect()]{
                    for target in [b39_rule_value(prior,&x),2047,2048]{
                        let mut expected=vec![0u8;9];
                        for row in 0..9usize{for k in 0..8usize{if predict(row,k,&x)==target{expected[row]|=1u8<<k;}}}
                        let mut input=vec![0];input.extend(prior);input.extend(serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap());
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected));fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
                    }
                    let mask=vec![255u8;9];
                    let expected=(0..9usize).map(|row|(0..8usize).filter(|&k|predict(row,k,&x)==b39_rule_value(prior,&x)).count()).sum::<usize>() as u8;
                    let mut input=vec![1];input.extend(prior);input.extend(mask);input.extend(&x);
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(vec![expected]));fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
                }
                assert_eq!(main,setup+screen_A+score_A);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_INDEXED_SHARED_JOINT ordinal={ordinal} kind={kind} scores={scores:?} setup_A={setup} screen_A={screen_A} score_A={score_A} total_A={main} boundary_A={} tool_B={} replay=true",fees-main,tool.canonical_bytes().len());
            }
        }
    }
