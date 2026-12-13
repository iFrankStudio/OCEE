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


    // B39f.6k: two representative first-edit groups of the SAME
    // observation share one inverse-target index. Input prior4 ||
    // first_group1 || second_group1 (255 means absent) || JSON example.
    // Each group produces its complete 8-byte mask, not a selected winner.
    fn b39_two_group_third_index()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let entry=&mut blocks[0];
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(6);
        entry.instructions.extend([i(700,Op::ConstU32(4)),i(701,Op::ConstU32(2)),i(702,Op::Slice(0,700,701))]);
        if let Terminator::Branch{true_args,..}=&mut entry.terminator{true_args.push(702);}else{unreachable!()}
        blocks.iter_mut().find(|q|q.id=="empty").unwrap().instructions[0].op=literal(b"");
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        q.params.push(b(702));
        let mut ins=vec![i(1000,literal(&[0u8;32])),i(1001,literal(&[0u8;64])),
            i(1002,Op::ConstU32(31)),i(1003,Op::ConstU32(32)),i(1004,Op::ConstU32(2047))];
        let mut next=1005u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut lo=1000;let mut hi=1001;
        let features=[13u32,14,15,17];
        for op in 0..2u32{for (k,f) in features.into_iter().enumerate(){
            let z=emit(if op==0{Op::Sub(12,f)}else{Op::Xor(12,f)});
            let z=emit(Op::And(z,1004));let a=emit(Op::And(z,1002));let c=emit(Op::Div(z,1003));
            let w=emit(Op::ConstU32(1<<(4*op+k as u32)));
            let old=emit(Op::ByteAt(lo,a));let sum=emit(Op::Add(old,w));lo=emit(Op::ReplaceByte(lo,a,sum));
            let old=emit(Op::ByteAt(hi,c));let sum=emit(Op::Add(old,w));hi=emit(Op::ReplaceByte(hi,c,sum));
        }}
        let f=features.map(|f|emit(Op::PackByte(f)));
        let packed=emit(Op::Concat4(f[0],f[1],f[2],f[3]));
        let zero=emit(Op::ConstU32(0));let out=emit(literal(b""));
        q.instructions=ins;
        q.terminator=Terminator::Jump{target:"group_loop".into(),args:vec![44,packed,lo,hi,702,zero,out]};
        let ctx=||vec![u(44),b(22),b(310),b(311),b(702),u(72),b(71)];
        let args=||vec![44,22,310,311,702,72,71];
        let mut calc=vec![i(10,Op::ConstU32(4)),i(11,Op::Div(73,10)),i(12,Op::Mod(73,10)),
            i(13,Op::ByteAt(22,12)),i(14,Op::Add(44,13)),i(15,Op::Xor(44,13)),
            i(16,Op::ConstU32(0)),i(17,Op::Sub(16,11)),i(18,Op::ConstU32(u32::MAX)),
            i(19,Op::Xor(17,18)),i(20,Op::And(14,19)),i(21,Op::And(15,17)),i(23,Op::Add(20,21)),
            i(24,Op::ConstU32(31)),i(25,Op::ConstU32(32))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;calc.push(i(id,op));id};
        let mut masks=vec![];
        for op in 0..2{for k in 0..4u32{
            let k=emit(Op::ConstU32(k));let f=emit(Op::ByteAt(22,k));
            let y=emit(if op==0{Op::Add(23,f)}else{Op::Xor(23,f)});
            let l=emit(Op::And(y,24));let h=emit(Op::Div(y,25));
            let l=emit(Op::ByteAt(310,l));let h=emit(Op::ByteAt(311,h));
            let m=emit(Op::And(l,h));masks.push(emit(Op::PackByte(m)));
        }}
        let a=emit(Op::Concat4(masks[0],masks[1],masks[2],masks[3]));
        let c=emit(Op::Concat4(masks[4],masks[5],masks[6],masks[7]));
        let out=emit(Op::Concat(a,c));let out=emit(Op::Concat(71,out));
        let one=emit(Op::ConstU32(1));let index=emit(Op::Add(72,one));
        let mut group_params=ctx();group_params.push(u(73));
        let mut group_args=args();group_args.push(73);
        blocks.extend([
            Block{id:"group_loop".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:2,body:"group_check".into(),body_args:args(),done:"group_done".into(),done_args:vec![71]}},
            Block{id:"group_check".into(),params:ctx(),instructions:vec![
                i(73,Op::ByteAt(702,72)),i(10,Op::ConstU32(8)),i(11,Op::Div(73,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"group_eval".into(),true_args:group_args,if_false:"group_done".into(),false_args:vec![71]}},
            Block{id:"group_eval".into(),params:group_params,instructions:calc,
                terminator:Terminator::Jump{target:"group_loop".into(),args:vec![44,22,310,311,702,index,out]}},
            Block{id:"group_done".into(),params:vec![b(71)],instructions:vec![],terminator:Terminator::Return{value:71}}
        ]);
        p.validate().expect("B39 two-group inverse index");b39_prune_learning_parameters(p)
    }

    #[test]
    fn s29_b39_depth_handoff_native_two_group_third_index(){
        for ordinal in [1usize,10,28]{
            let prior=b39_ordinal_rule(ordinal);
            for paired in [false,true]{
                let base=b39_packed_third_wide_filter();let bh=base.content_hash().unwrap();
                let tool=b39_two_group_third_index();let th=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                // Existing eight-row tool remains necessary for later
                // sparse intersections, so count the new tool as extra.
                for (hash,program) in [(&bh,&base),(&th,&tool)]{
                    if !paired&&hash==&th{continue;}
                    let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:program.canonical_bytes(),expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let setup=fees;let mut calls=0usize;
                for x in [vec![0,3],vec![1,2,7],vec![255u8;192]]{
                    let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    let edit=|y:u32,k:usize|if k<4{y+f[k]}else{y^f[k%4]};
                    let y=b39_rule_value(prior,&x);let target=y+3*f[3];
                    let mut reps=vec![];let mut first=vec![];
                    for k in 0..8usize{let v=edit(y,k);if !first.contains(&v){reps.push(k);first.push(v);}}
                    let mut expected=vec![0u8;64];
                    for n in 0..512usize{if edit(edit(edit(y,n/64),(n/8)%8),n%8)==target{expected[n/8]|=1<<(n%8);}}
                    let e=serde_json::to_vec(&TransformExample{input:x,output:target}).unwrap();
                    let mut observed=vec![0u8;64];let before=fees;let before_calls=calls;
                    for group in reps.chunks(if paired{2}else{1}){
                        let mut input=prior.to_vec();
                        if paired{input.push(group[0] as u8);input.push(group.get(1).copied().unwrap_or(255) as u8);}
                        else{input.extend([255u8;8]);input.push((group[0]*8) as u8);}
                        input.extend(&e);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:if paired{th.clone()}else{bh.clone()},input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"two group paired={paired} ordinal={ordinal} group={group:?}");
                        let mask=group.iter().flat_map(|&k|expected[8*k..8*k+8].iter().copied()).collect::<Vec<_>>();
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));
                        for (j,&k) in group.iter().enumerate(){observed[8*k..8*k+8].copy_from_slice(&mask[8*j..8*j+8]);}
                        fees+=t.gas_charged+t.vm_gas_charged;calls+=1;assert_eq!(t.a_credited,0);
                    }
                    for k in 0..8usize{
                        let rep=reps.iter().copied().find(|&j|edit(y,j)==edit(y,k)).unwrap();
                        let mask=observed[8*rep..8*rep+8].to_vec();observed[8*k..8*k+8].copy_from_slice(&mask);
                    }
                    assert_eq!(observed,expected);
                    println!("B39_TWO_GROUP_SAMPLE ordinal={ordinal} paired={paired} reps={} calls={} cost_A={}",reps.len(),calls-before_calls,fees-before);
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_TWO_GROUP_THIRD ordinal={ordinal} paired={paired} calls={calls} setup_A={setup} execution_A={} total_A={fees} tool_B={} replay=true",fees-setup,tool.canonical_bytes().len());
            }
        }
    }


    // B39f.6l: the active root constructs representative pairs from
    // the paid observation-local group mapping, then expands each
    // actual returned mask to its original candidate identity.
    fn b39_pair_first_screen_root(mut p:Program,tool:&str)->Program{
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="prefix_screen_group_decode").unwrap();
        q.instructions.retain(|i|!matches!(i.id,80|72));
        if let Terminator::Branch{if_true,true_args,..}=&mut q.terminator{
            *if_true="pair_collect_init".into();*true_args=vec![70,90,82,85];
        }else{unreachable!()}
        blocks.retain(|q|!q.id.starts_with("prefix_screen_first_"));
        let collect=||vec![b(70),b(90),b(82),b(85),b(86),u(72)];
        let ca=||vec![70,90,82,85,86,72];
        let scan=||vec![b(70),b(90),b(82),b(85),b(86),b(87),u(72)];
        let sa=||vec![70,90,82,85,86,87,72];
        let expand=||vec![b(70),b(90),b(85),b(86),b(87),b(80),u(72)];
        let ea=||vec![70,90,85,86,87,80,72];
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        blocks.extend([
            Block{id:"pair_collect_init".into(),params:vec![b(70),b(90),b(82),b(85)],instructions:vec![
                i(86,literal(b"")),i(72,Op::ConstU32(0))],terminator:jump("pair_collect",ca())},
            Block{id:"pair_collect".into(),params:collect(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:8,body:"pair_collect_check".into(),body_args:ca(),
                    done:"pair_scan_init".into(),done_args:vec![70,90,82,85,86]}},
            Block{id:"pair_collect_check".into(),params:collect(),instructions:vec![
                i(10,Op::ConstU32(8)),i(11,Op::Div(72,10)),i(12,Op::ByteAt(85,11)),i(13,Op::EqU32(72,12))],
                terminator:Terminator::Branch{condition:13,if_true:"pair_collect_add".into(),true_args:ca(),if_false:"pair_collect_next".into(),false_args:ca()}},
            Block{id:"pair_collect_add".into(),params:collect(),instructions:vec![
                i(10,Op::ConstU32(8)),i(11,Op::Div(72,10)),i(12,Op::PackByte(11)),i(13,Op::Concat(86,12))],
                terminator:jump("pair_collect_next",vec![70,90,82,85,13,72])},
            Block{id:"pair_collect_next".into(),params:collect(),instructions:vec![i(10,Op::ConstU32(8)),i(11,Op::Add(72,10))],
                terminator:jump("pair_collect",vec![70,90,82,85,86,11])},
            Block{id:"pair_scan_init".into(),params:vec![b(70),b(90),b(82),b(85),b(86)],instructions:vec![
                i(10,literal(&[255u8;2])),i(11,Op::Concat(86,10)),i(87,literal(b"")),i(72,Op::ConstU32(0))],
                terminator:jump("pair_scan",vec![70,90,82,85,11,87,72])},
            Block{id:"pair_scan".into(),params:scan(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:4,body:"pair_scan_check".into(),body_args:sa(),
                    done:"pair_expand_init".into(),done_args:vec![70,90,85,86,87]}},
            Block{id:"pair_scan_check".into(),params:scan(),instructions:vec![
                i(10,Op::ByteAt(86,72)),i(11,Op::ConstU32(255)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"pair_expand_init".into(),true_args:vec![70,90,85,86,87],if_false:"pair_call".into(),false_args:sa()}},
            Block{id:"pair_call".into(),params:scan(),instructions:vec![
                i(10,Op::ConstU32(2)),i(11,Op::Slice(86,72,10)),i(12,Op::Concat(90,11)),i(13,Op::Concat(12,82)),
                i(14,literal(tool.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![14,13],next:"pair_ok".into(),next_args:sa()}},
            Block{id:"pair_ok".into(),params:{let mut p=scan();p.push(b(2));p},instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:guard(13,"pair_decode",{let mut a=sa();a.push(2);a})},
            Block{id:"pair_decode".into(),params:{let mut p=scan();p.push(b(2));p},instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(13,Op::JsonFieldBytes(11,12)),
                i(14,Op::Len(13)),i(15,Op::ConstU32(1)),i(16,Op::Add(72,15)),i(17,Op::ByteAt(86,16)),
                i(18,Op::ConstU32(255)),i(19,Op::EqU32(17,18))],
                terminator:Terminator::Branch{condition:19,if_true:"pair_short".into(),true_args:{let mut a=sa();a.extend([13,14]);a},if_false:"pair_long".into(),false_args:{let mut a=sa();a.extend([13,14]);a}}},
            Block{id:"pair_short".into(),params:{let mut p=scan();p.extend([b(13),u(14)]);p},instructions:vec![
                i(10,Op::ConstU32(8)),i(11,Op::EqU32(10,14))],
                terminator:guard(11,"pair_append",{let mut a=sa();a.push(13);a})},
            Block{id:"pair_long".into(),params:{let mut p=scan();p.extend([b(13),u(14)]);p},instructions:vec![
                i(10,Op::ConstU32(16)),i(11,Op::EqU32(10,14))],
                terminator:guard(11,"pair_append",{let mut a=sa();a.push(13);a})},
            Block{id:"pair_append".into(),params:{let mut p=scan();p.push(b(13));p},instructions:vec![
                i(10,Op::Concat(87,13)),i(11,Op::ConstU32(2)),i(12,Op::Add(72,11))],
                terminator:jump("pair_scan",vec![70,90,82,85,86,10,12])},
            Block{id:"pair_expand_init".into(),params:vec![b(70),b(90),b(85),b(86),b(87)],instructions:vec![
                i(80,literal(b"")),i(72,Op::ConstU32(0))],terminator:jump("pair_expand",ea())},
            Block{id:"pair_expand".into(),params:expand(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:8,body:"pair_expand_row".into(),body_args:ea(),
                    done:"local_start".into(),done_args:vec![70,90,80]}},
            Block{id:"pair_expand_row".into(),params:expand(),instructions:vec![
                i(10,Op::ByteAt(85,72)),i(11,Op::ConstU32(8)),i(12,Op::Div(10,11)),
                i(13,Op::ConstU32(0)),i(14,Op::ConstU32(1)),i(15,Op::Len(86)),
                i(16,Op::FindByteStrided(86,13,14,15,12)),i(17,Op::Add(16,16)),i(18,Op::Add(17,17)),i(19,Op::Add(18,18)),
                i(20,Op::Slice(87,19,11)),i(21,Op::Concat(80,20)),i(22,Op::Add(72,14))],
                terminator:jump("pair_expand",vec![70,90,85,86,87,21,22])}
        ]);
        p.validate().expect("B39 active paired first observation");p
    }


    // B39f.6r: a single third-depth tool handles both dense first-group
    // pairs and sparse later intersections, without rebuilding two
    // separately installed implementations. ABI:
    // 0 || prior4 || group1 || group2 || JSON -> 8/16B complete masks
    // 1 || prior4 || live8 || row_offset || JSON -> 8B intersection
    // Normalize both inputs to prior4 || groups2 || live8 || JSON.
    fn b39_fused_third_group_filter()->Program{
        let mut p=b39_two_group_third_index();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let entry=&mut blocks[0];
        entry.id="normalized".into();
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(14);
        entry.instructions.extend([i(750,Op::ConstU32(6)),i(751,Op::ConstU32(8)),i(752,Op::Slice(0,750,751))]);
        if let Terminator::Branch{true_args,..}=&mut entry.terminator{true_args.push(752);}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        q.params.push(b(752));
        if let Terminator::Jump{args,..}=&mut q.terminator{args.push(752);}else{unreachable!()}
        for name in ["group_loop","group_check","group_eval"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();q.params.push(b(752));
            match &mut q.terminator{
                Terminator::RepeatBounded{body_args,..}=>body_args.push(752),
                Terminator::Branch{true_args,..}=>true_args.push(752),
                Terminator::Jump{args,..}=>args.push(752),
                _=>unreachable!()
            }
        }
        // The indexed core emits all eight exact row masks. Intersect
        // each with the supplied live byte before packing the result.
        // Dense calls use all-ones masks for both groups.
        let q=blocks.iter_mut().find(|q|q.id=="group_eval").unwrap();
        let mut at=0usize;let mut row=0u32;let mut rewritten=vec![];
        for ins in &q.instructions{
            if let Op::PackByte(value)=ins.op{
                let k=2000+row*3;rewritten.extend([i(k,Op::ConstU32(row)),i(k+1,Op::ByteAt(752,k)),i(k+2,Op::And(value,k+1))]);
                rewritten.push(i(ins.id,Op::PackByte(k+2)));row+=1;
            }else{rewritten.push(ins.clone());}
            at+=1;
        }
        assert_eq!(row,8);assert_eq!(at,q.instructions.len());q.instructions=rewritten;
        // Preserve empty-label behavior: sparse calls require 8 zeros,
        // dense calls use the existing empty rejection marker.
        let q=blocks.iter_mut().find(|q|q.id=="normalized").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut q.terminator{
            *if_false="normalized_empty".into();*false_args=vec![702];
        }else{unreachable!()}
        blocks.insert(0,Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
            i(10,Op::ConstU32(0)),i(11,Op::ByteAt(0,10)),i(12,Op::EqU32(11,10))],
            terminator:Terminator::Branch{condition:12,if_true:"dense_input".into(),true_args:vec![0],if_false:"mode_check".into(),false_args:vec![0,11]}});
        blocks.extend([
            Block{id:"dense_input".into(),params:vec![b(0)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(6)),i(12,Op::Slice(0,10,11)),i(13,Op::ConstU32(7)),
                i(14,Op::Len(0)),i(15,Op::Sub(14,13)),i(16,Op::Slice(0,13,15)),i(17,literal(&[255u8;8])),
                i(18,Op::Concat(12,17)),i(19,Op::Concat(18,16))],
                terminator:Terminator::Jump{target:"normalized".into(),args:vec![19]}},
            Block{id:"mode_check".into(),params:vec![b(0),u(11)],instructions:vec![i(10,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"sparse_input".into(),true_args:vec![0],if_false:"empty".into(),false_args:vec![]}},
            Block{id:"sparse_input".into(),params:vec![b(0)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(4)),i(12,Op::Slice(0,10,11)),
                i(13,Op::ConstU32(5)),i(14,Op::ConstU32(8)),i(15,Op::Slice(0,13,14)),
                i(16,Op::ConstU32(13)),i(17,Op::ByteAt(0,16)),i(18,Op::Div(17,14)),i(19,Op::PackByte(18)),
                i(20,literal(&[255u8])),i(21,Op::Concat(19,20)),i(22,Op::ConstU32(14)),i(23,Op::Len(0)),
                i(24,Op::Sub(23,22)),i(25,Op::Slice(0,22,24)),i(26,Op::Concat4(12,21,15,25))],
                terminator:Terminator::Jump{target:"normalized".into(),args:vec![26]}},
            Block{id:"normalized_empty".into(),params:vec![b(702)],instructions:vec![i(10,literal(&[0u8;8]))],
                terminator:Terminator::Return{value:10}}
        ]);
        p.validate().expect("B39 fused dense/sparse third-depth index");
        b39_compact_lifecycle_registers(b39_prune_learning_parameters(p))
    }

    #[test]
    fn s29_b39_depth_handoff_native_fused_third_group_filter(){
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        for ordinal in [1usize,10,28]{
            let prior=b39_ordinal_rule(ordinal);
            for fused in [false,true]{
                let dense=b39_compact_lifecycle_registers(b39_two_group_third_index());
                let sparse=b39_compact_lifecycle_registers(b39_packed_third_wide_filter());
                let shared=b39_fused_third_group_filter();
                let dh=dense.content_hash().unwrap();let sh=sparse.content_hash().unwrap();let fh=shared.content_hash().unwrap();
                let installs=if fused{vec![(&fh,&shared)]}else{vec![(&dh,&dense),(&sh,&sparse)]};
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                for (hash,program) in installs{
                    let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:program.canonical_bytes(),expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let setup=fees;let mut live=vec![255u8;64];let mut calls=0usize;
                let predict=|x:&[u8],n:usize|{
                    let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    [n/64,(n/8)%8,n%8].into_iter().fold(b39_rule_value(prior,x),|a,k|if k<4{a+f[k]}else{a^f[k%4]})
                };
                let x=&observations[5];let target=b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
                let e=serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap();
                let mut expected=vec![0u8;64];
                for n in 0..512usize{if predict(x,n)==target{expected[n/8]|=1<<(n%8);}}
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let y=b39_rule_value(prior,x);
                let first=(0..8usize).map(|k|if k<4{y+f[k]}else{y^f[k%4]}).collect::<Vec<_>>();
                let groups=(0..8usize).map(|k|first.iter().position(|&v|v==first[k]).unwrap()).collect::<Vec<_>>();
                let reps=(0..8usize).filter(|&k|groups[k]==k).collect::<Vec<_>>();
                for pair in reps.chunks(2){
                    let mut input=if fused{vec![0]}else{vec![]};input.extend(prior);input.push(pair[0] as u8);input.push(pair.get(1).copied().unwrap_or(255) as u8);input.extend(&e);
                    let mask=pair.iter().flat_map(|&k|expected[8*k..8*k+8].iter().copied()).collect::<Vec<_>>();
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:if fused{fh.clone()}else{dh.clone()},input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));
                    for (j,&k) in pair.iter().enumerate(){live[8*k..8*k+8].copy_from_slice(&mask[8*j..8*j+8]);}
                    fees+=t.gas_charged+t.vm_gas_charged;calls+=1;assert_eq!(t.a_credited,0);
                }
                for k in 0..8usize{let mask=live[8*groups[k]..8*groups[k]+8].to_vec();live[8*k..8*k+8].copy_from_slice(&mask);}
                assert_eq!(live,expected);
                for row in (0..64usize).step_by(8){
                    for k in [4usize,0,1,2,3]{
                        if live[row..row+8].iter().all(|&v|v==0){break;}
                        let x=&observations[k];let target=b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
                        let mut mask=live[row..row+8].to_vec();
                        for n in 8*row..8*(row+8){if predict(x,n)!=target{mask[n/8-row]&=!(1<<(n%8));}}
                        let mut input=if fused{vec![1]}else{vec![]};input.extend(prior);input.extend(&live[row..row+8]);input.push(row as u8);
                        input.extend(serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap());
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:if fused{fh.clone()}else{sh.clone()},input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));
                        live[row..row+8].copy_from_slice(&mask);fees+=t.gas_charged+t.vm_gas_charged;calls+=1;assert_eq!(t.a_credited,0);
                    }
                }
                for n in 0..512usize{
                    assert_eq!(live[n/8]&(1<<(n%8))!=0,observations.iter().all(|x|predict(x,n)==b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap())));
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_FUSED_THIRD_GROUP ordinal={ordinal} fused={fused} calls={calls} setup_A={setup} execution_A={} total_A={fees} tool_B={} replay=true",fees-setup,if fused{shared.canonical_bytes().len()}else{dense.canonical_bytes().len()+sparse.canonical_bytes().len()});
            }
        }
    }
