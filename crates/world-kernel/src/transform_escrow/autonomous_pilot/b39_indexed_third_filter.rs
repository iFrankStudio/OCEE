    // B39f.6h: exact inverted-final-edit matching by two small runtime
    // index tables. A bit is set in both tables iff that edit's complete
    // 11-bit inverse target equals the computed second-prefix value.
    // Table entries are derived from the current label and features.
    fn b39_indexed_third_wide_filter()->Program{
        let mut p=b39_packed_third_wide_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let entry=&mut blocks[0];
        entry.instructions.retain(|x|!(300..309).contains(&x.id));
        let mut ins=vec![i(1000,literal(&[0u8;32])),i(1001,literal(&[0u8;64])),
            i(1002,Op::ConstU32(31)),i(1003,Op::ConstU32(32)),i(1004,Op::ConstU32(2047))];
        let mut id=1005u32;
        let mut emit=|op:Op|{let n=id;id+=1;ins.push(i(n,op));n};
        let mut lo=1000;let mut hi=1001;
        for (k,target) in (200..208u32).enumerate(){
            // Clamp the index even on the existing out-of-domain reject
            // path; the original label guard is still authoritative.
            let value=emit(Op::And(target,1004));
            let a=emit(Op::And(value,1002));let c=emit(Op::Div(value,1003));
            let weight=emit(Op::ConstU32(1u32<<k));
            let old=emit(Op::ByteAt(lo,a));let sum=emit(Op::Add(old,weight));
            lo=emit(Op::ReplaceByte(lo,a,sum));
            let old=emit(Op::ByteAt(hi,c));let sum=emit(Op::Add(old,weight));
            hi=emit(Op::ReplaceByte(hi,c,sum));
        }
        entry.instructions.extend(ins);
        let replace=|args:&mut Vec<u32>,a:u32,c:u32|{
            let n=args.len();assert_eq!(&args[n-9..],&(300..309u32).collect::<Vec<_>>());
            args.truncate(n-9);args.extend([a,c]);
        };
        if let Terminator::Branch{true_args,..}=&mut entry.terminator{replace(true_args,lo,hi);}else{unreachable!()}
        for name in ["third_scan","third_member","third_predict","third_next"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.params.retain(|x|!(300..309).contains(&x.id));
            q.params.extend([b(310),b(311)]);
            match &mut q.terminator{
                Terminator::RepeatBounded{body_args,..}=>replace(body_args,310,311),
                Terminator::Branch{true_args,false_args,..}=>{replace(true_args,310,311);replace(false_args,310,311);},
                Terminator::Jump{args,..}=>replace(args,310,311),
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="third_predict").unwrap();
        let start=q.instructions.iter().position(|x|matches!(x.op,Op::Xor(_,200))).unwrap();
        let end=q.instructions.iter().position(|x|matches!(x.op,Op::And(_,73))).unwrap();
        let acc=match q.instructions[start].op{Op::Xor(a,200)=>a,_=>unreachable!()};
        let packed=match q.instructions[end].op{Op::And(a,73)=>a,_=>unreachable!()};
        q.instructions.splice(start..end,[
            i(900,Op::ConstU32(31)),i(901,Op::ConstU32(32)),
            i(902,Op::And(acc,900)),i(903,Op::Div(acc,901)),
            i(904,Op::ByteAt(310,902)),i(905,Op::ByteAt(311,903)),
            i(packed,Op::And(904,905))]);
        // Original target/weight values no longer needed across rows.
        // Use the already accepted conservative graph liveness pass.
        p.validate().expect("B39 exact indexed third filter");
        b39_prune_learning_parameters(p)
    }

    #[test]
    fn s29_b39_depth_handoff_native_indexed_third_filter(){
        for ordinal in [1usize,10,28]{
            let prior=b39_ordinal_rule(ordinal);
            let obs=[vec![0,3],vec![3,0],vec![0,0],vec![0],vec![1,0],vec![0,0,1,0]];
            let mut totals=vec![];
            for (kind,tool) in [("packed",b39_packed_third_wide_filter()),("indexed",b39_indexed_third_wide_filter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut live=vec![255u8;64];let mut calls=0usize;
                for (sample,x) in obs.iter().enumerate(){
                    let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    let pred=|y:u32,k:usize|if k<4{y+f[k]}else{y^f[k%4]};
                    let y=b39_rule_value(prior,x);let target=y+3*f[3];
                    let e=TransformExample{input:x.clone(),output:target};
                    let mut expected=live.clone();
                    for n in 0..512usize{if pred(pred(pred(y,n/64),(n/8)%8),n%8)!=target{expected[n/8]&=!(1u8<<(n%8));}}
                    let mut actual=vec![0u8;64];
                    let first=(0..8usize).map(|k|pred(y,k)).collect::<Vec<_>>();
                    for row in (0..64usize).step_by(8){
                        if live[row..row+8].iter().all(|&v|v==0){continue;}
                        let rep=first.iter().position(|&v|v==first[row/8]).unwrap()*8;
                        if sample==0&&rep!=row{
                            let copied=actual[rep..rep+8].to_vec();actual[row..row+8].copy_from_slice(&copied);continue;
                        }
                        let mut input=prior.to_vec();input.extend(&live[row..row+8]);input.push(row as u8);input.extend(serde_json::to_vec(&e).unwrap());
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"third indexed kind={kind} ordinal={ordinal} sample={sample} row={row}");
                        let part=expected[row..row+8].to_vec();
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(part.clone()));
                        actual[row..row+8].copy_from_slice(&part);fees+=t.gas_charged+t.vm_gas_charged;calls+=1;assert_eq!(t.a_credited,0);
                    }
                    assert_eq!(actual,expected);live=actual;
                }
                // Independent high-bit cases: exercise the complete
                // 11-bit key rather than just the small learning examples.
                let before=fees;
                for x in [vec![255u8;192],(0..255usize).map(|k|(k*31%256) as u8).collect()]{
                    let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    let pred=|y:u32,k:usize|if k<4{y+f[k]}else{y^f[k%4]};
                    let y=b39_rule_value(prior,&x);
                    for target in [y+3*f[3],2047,2048]{
                        let e=TransformExample{input:x.clone(),output:target};
                        let row=24usize;let mut mask=vec![0u8;8];
                        for n in 8*row..8*(row+8){
                            if pred(pred(pred(y,n/64),(n/8)%8),n%8)==target{mask[n/8-row]|=1<<(n%8);}
                        }
                        let mut input=prior.to_vec();input.extend([255u8;8]);input.push(row as u8);input.extend(serde_json::to_vec(&e).unwrap());
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"third indexed boundary {kind}");
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask));fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
                    }
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_INDEXED_THIRD ordinal={ordinal} kind={kind} calls={calls} setup_A={setup} execution_A={} total_A={before} boundary_A={} tool_B={} replay=true",before-setup,fees-before,tool.canonical_bytes().len());
                totals.push(before);
            }
            println!("B39_INDEXED_THIRD_COMPARISON ordinal={ordinal} packed={} indexed={}",totals[0],totals[1]);
        }
    }
