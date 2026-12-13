
    // B39b.1: factor the finite grammar across candidates. Every sample
    // gets a real, metered vector of 54 match flags. The three primitive
    // features are computed once, not once per descriptor.
    fn b39_sample_filter()->Program{b39_sample_filter_shared(false)}

    // B39b.5: preserve the 54-byte output, sharing commutative pairs and
    // previous-depth arithmetic only; no labels or answers at construction.
    fn b39_sample_filter_shared(shared:bool)->Program{b39_sample_filter_format(shared,false)}

    fn b39_sample_filter_format(shared:bool,packed:bool)->Program{
        assert!(!packed||shared);
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![
            i(1,literal(b"input")),i(2,Op::JsonFieldBytes(0,1)),i(3,literal(b"output")),
            i(4,Op::JsonFieldU32(0,3)),i(5,Op::ConstU32(0)),
            i(6,Op::Len(2)),i(7,Op::XorFold(2)),i(8,Op::ByteAt(2,5)),
            i(9,Op::ConstU32(1)),i(10,Op::ConstU32(0x80000000))];
        let mut next=20u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[6,7,8];
        let mut flags=vec![];
        let mut results=vec![];
        for j in 0..54{
            let r=b39_ordinal_rule(j);
            // Ordinal a+3*b+9*op+18*depth: placing max(a,b) first
            // yields the earlier representative for each commutative pair.
            if shared&&r[0]<r[1]{
                let canonical=usize::from(r[1])+3*usize::from(r[0])+9*usize::from(r[2])+18*usize::from(r[3]);
                assert!(canonical<j);flags.push(flags[canonical]);results.push(results[canonical]);continue;
            }
            let a=features[usize::from(r[0])];let b=features[usize::from(r[1])];
            let result=if shared&&r[3]>0{emit(Op::Add(results[j-18],6))}else{
                let mut result=emit(if r[2]==0{Op::Add(a,b)}else{Op::Xor(a,b)});
                for _ in 0..r[3]{result=emit(Op::Add(result,6));}result
            };
            results.push(result);
            // For the frozen nonnegative labels < 2^31, xor is also
            // < 2^31. Its decrement has the sign bit iff xor == 0.
            let diff=emit(Op::Xor(result,4));let minus=emit(Op::Sub(diff,9));
            let bit=emit(Op::And(minus,10));let flag=emit(Op::Div(bit,10));
            flags.push(if packed{flag}else{emit(Op::PackByte(flag))});
        }
        // B39b.7: ordinal j occupies bit j%8 of byte j/8.
        if packed{
            flags=flags.chunks(8).map(|chunk|{
                let mut acc=*chunk.last().unwrap();
                for &flag in chunk[..chunk.len()-1].iter().rev(){
                    let doubled=emit(Op::Add(acc,acc));acc=emit(Op::Add(doubled,flag));
                }
                emit(Op::PackByte(acc))
            }).collect();
        }
        // Balanced concatenation avoids repeatedly copying a growing vector.
        while flags.len()>1{
            flags=flags.chunks(2).map(|pair|if pair.len()==2{emit(Op::Concat(pair[0],pair[1]))}else{pair[0]}).collect();
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:flags[0]}}]}]};
        p.validate().expect("B39 factored sample filter");p
    }

    fn b39_factored_learning_root(factored:bool,ih:&str,fh:&str)->Program{
        let mut p=b39_learning_root(false,ih);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let load=f.blocks.iter_mut().find(|b|b.id=="learn_load").unwrap();
        load.instructions.push(i(90,Op::ConstBool(factored)));
        load.terminator=Terminator::Branch{condition:90,if_true:"filter_sample_0".into(),true_args:vec![70],
            if_false:"learn_header".into(),false_args:vec![70,71]};
        for k in 0..3u32{
            let name=format!("filter_sample_{k}");let checked=format!("filter_checked_{k}");
            let decode=format!("filter_decode_{k}");let next=if k==2{"filter_start".into()}else{format!("filter_sample_{}",k+1)};
            let mut params=vec![b(70)];for j in 0..k{params.push(b(100+j));}
            let args=params.iter().map(|p|p.id).collect::<Vec<_>>();
            f.blocks.push(block(&name,params.clone(),vec![
                i(10,Op::ConstU32(k)),i(11,Op::JsonIndex(70,10)),i(12,literal(fh.as_bytes()))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![12,11],next:checked.clone(),next_args:args.clone()}));
            params.push(b(2));let mut with_fb=args.clone();with_fb.push(2);
            f.blocks.push(block(&checked,params.clone(),vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),
                i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],guard(13,&decode,with_fb)));
            let mut next_args=args;next_args.push(100+k);
            f.blocks.push(block(&decode,params,vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(100+k,Op::JsonFieldBytes(11,12)),i(13,Op::Len(100+k)),i(14,Op::ConstU32(54)),i(15,Op::EqU32(13,14))],
                guard(15,&next,next_args)));
        }
        let ctx=||vec![b(70),b(100),b(101),b(102),u(71)];
        f.blocks.extend([
            block("filter_start",vec![b(70),b(100),b(101),b(102)],vec![i(71,Op::ConstU32(0))],
                jump("filter_header",vec![70,100,101,102,71])),
            block("filter_header",ctx(),vec![],Terminator::RepeatBounded{limit:54,body:"filter_try".into(),
                body_args:vec![70,100,101,102,71],done:"failed".into(),done_args:vec![]}),
            block("filter_try",ctx(),vec![i(10,Op::ByteAt(100,71)),i(11,Op::ByteAt(101,71)),i(12,Op::ByteAt(102,71)),
                i(13,Op::And(10,11)),i(14,Op::And(13,12)),i(15,Op::ConstU32(1)),i(16,Op::EqU32(14,15))],
                Terminator::Branch{condition:16,if_true:"learn_candidate".into(),true_args:vec![70,71],
                    if_false:"filter_next".into(),false_args:vec![70,100,101,102,71]}),
            block("filter_next",ctx(),vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))],
                jump("filter_header",vec![70,100,101,102,72]))
        ]);
        // Independently verify the chosen descriptor on all original
        // labels using the already-installed interpreter. No silent
        // publication if the filter disagrees; fail closed.
        if factored{
            let next=f.blocks.iter_mut().find(|b|b.id=="learn_next").unwrap();
            next.instructions.clear();next.terminator=jump("failed",vec![]);
        }
        p.validate().expect("B39 factored learning root");p
    }

    // B39b.2: retain cheap sequential attempts for ordinals 0..3.
    // Only a real mismatch on ordinal 3 opens the shared-feature filter.
    // The filter sees the same labels and verifies its first match.
    fn b39_hybrid_learning_root(ih:&str,fh:&str)->Program{
        b39_hybrid_prefix_root(ih,fh,4)
    }

    fn b39_hybrid_prefix_root(ih:&str,fh:&str,prefix:u32)->Program{
        assert!((1..=4).contains(&prefix));
        let mut p=b39_factored_learning_root(true,ih,fh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let load=blocks.iter_mut().find(|b|b.id=="learn_load").unwrap();
        load.instructions.iter_mut().find(|x|x.id==90).unwrap().op=Op::ConstBool(false);
        let next=blocks.iter_mut().find(|b|b.id=="learn_next").unwrap();
        next.instructions=vec![i(10,Op::ConstU32(prefix-1)),i(11,Op::EqU32(71,10))];
        next.terminator=Terminator::Branch{condition:11,if_true:"filter_sample_0".into(),true_args:vec![70],
            if_false:"hybrid_prefix_next".into(),false_args:vec![70,71]};
        blocks.extend([
            Block{id:"hybrid_prefix_next".into(),params:vec![b(70),u(71)],instructions:vec![
                i(10,Op::ConstU32(prefix-1)),i(11,Op::Sub(71,10)),i(12,Op::ConstU32(0x80000000)),
                i(13,Op::And(11,12)),i(14,Op::EqU32(13,12))],
                terminator:Terminator::Branch{condition:14,if_true:"hybrid_advance".into(),true_args:vec![70,71],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"hybrid_advance".into(),params:vec![b(70),u(71)],instructions:vec![
                i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))],
                terminator:Terminator::Jump{target:"learn_header".into(),args:vec![70,72]}}
        ]);
        // Prefix mismatches alone can advance the sequential search.
        // A correctly filtered descriptor cannot be in the rejected prefix.
        // Filter verification mismatch at >=4 fails closed.
        p.validate().expect("B39 hybrid finite learning");p
    }

    // B39b.6: an empty per-sample mask is a proof of inconsistency.
    // No change to the filter, candidate ordering, or positive verification.
    fn b39_empty_mask_root(hybrid:bool,ih:&str,fh:&str)->Program{
        let mut p=if hybrid{b39_hybrid_prefix_root(ih,fh,2)}else{b39_factored_learning_root(true,ih,fh)};
        let blocks=&mut p.functions[0].blocks;
        for k in 0..3u32{
            let name=format!("filter_decode_{k}");
            let check=format!("filter_nonempty_{k}");
            let decode=blocks.iter_mut().find(|b|b.id==name).unwrap();
            let (next,args)=match &mut decode.terminator{
                Terminator::Branch{if_true,true_args,..}=>{
                    let next=std::mem::replace(if_true,check.clone());(next,true_args.clone())
                },_=>unreachable!()
            };
            blocks.push(Block{id:check,params:args.iter().map(|&id|Param{id,ty:Type::Bytes}).collect(),
                instructions:vec![Instruction{id:10,op:literal(&[0u8;54])},Instruction{id:11,op:Op::EqBytes(100+k,10)}],
                terminator:Terminator::Branch{condition:11,if_true:"failed".into(),true_args:vec![],if_false:next,false_args:args}});
        }
        p.validate().expect("B39 empty-mask early rejection");p
    }

    // B39b.7: same candidate order and verification, packed bitmaps.
    // Test the first two masks' intersection before the third EXEC.
    fn b39_packed_mask_root(hybrid:bool,ih:&str,fh:&str)->Program{
        let mut p=b39_empty_mask_root(hybrid,ih,fh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        for k in 0..3u32{
            let decode=blocks.iter_mut().find(|b|b.id==format!("filter_decode_{k}")).unwrap();
            decode.instructions.iter_mut().find(|x|x.id==14).unwrap().op=Op::ConstU32(7);
            let check=blocks.iter_mut().find(|b|b.id==format!("filter_nonempty_{k}")).unwrap();
            check.instructions[0].op=literal(&[0u8;7]);
            if k==1{
                match &mut check.terminator{Terminator::Branch{if_false,..}=>*if_false="filter_pair".into(),_=>unreachable!()}
            }
        }
        let mut ins=vec![i(10,Op::ConstU32(0))];
        let mut sum=10;let mut next=20u32;
        for k in 0..7{
            ins.extend([i(next,Op::ConstU32(k)),i(next+1,Op::ByteAt(100,next)),
                i(next+2,Op::ByteAt(101,next)),i(next+3,Op::And(next+1,next+2)),
                i(next+4,Op::Add(sum,next+3))]);sum=next+4;next+=5;
        }
        ins.push(i(80,Op::EqU32(sum,10)));
        blocks.push(Block{id:"filter_pair".into(),params:vec![b(70),b(100),b(101)],instructions:ins,
            terminator:Terminator::Branch{condition:80,if_true:"failed".into(),true_args:vec![],
                if_false:"filter_sample_2".into(),false_args:vec![70,100,101]}});
        let header=blocks.iter_mut().find(|b|b.id=="filter_header").unwrap();
        match &mut header.terminator{Terminator::RepeatBounded{limit,..}=>*limit=7,_=>unreachable!()}
        let try_block=blocks.iter_mut().find(|b|b.id=="filter_try").unwrap();
        try_block.instructions=vec![i(10,Op::ByteAt(100,71)),i(11,Op::ByteAt(101,71)),i(12,Op::ByteAt(102,71)),
            i(13,Op::And(10,11)),i(14,Op::And(13,12)),i(15,Op::ConstU32(0)),i(16,Op::EqU32(14,15))];
        try_block.terminator=Terminator::Branch{condition:16,if_true:"filter_next".into(),true_args:vec![70,100,101,102,71],
            if_false:"filter_bit_start".into(),false_args:vec![70,71,14]};
        blocks.extend([
            Block{id:"filter_bit_start".into(),params:vec![b(70),u(71),u(14)],instructions:vec![
                i(10,Op::Add(71,71)),i(11,Op::Add(10,10)),i(12,Op::Add(11,11))],
                terminator:jump("filter_bit_header",vec![70,12,14])},
            Block{id:"filter_bit_header".into(),params:vec![b(70),u(71),u(14)],instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:8,body:"filter_bit_try".into(),body_args:vec![70,71,14],
                    done:"failed".into(),done_args:vec![]}},
            Block{id:"filter_bit_try".into(),params:vec![b(70),u(71),u(14)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::And(14,10)),i(12,Op::EqU32(11,10))],
                terminator:Terminator::Branch{condition:12,if_true:"learn_candidate".into(),true_args:vec![70,71],
                    if_false:"filter_bit_next".into(),false_args:vec![70,71,14]}},
            Block{id:"filter_bit_next".into(),params:vec![b(70),u(71),u(14)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(2)),i(12,Op::Add(71,10)),i(13,Op::Div(14,11))],
                terminator:jump("filter_bit_header",vec![70,12,13])}
        ]);
        p.validate().expect("B39 packed bitmap intersection");p
    }


    // B39f.5t: pack all original ordinal identities, sharing prediction
    // work by the established sufficient normal form, not sample labels.
    // Within the learning/partition domain (1..255 input bytes), every
    // prediction is <=1020. Labels >=2^24 therefore match nothing.
    // For lower labels, (prediction XOR label)-1 has bits 24..31 set
    // exactly on equality; gather those bits directly into each mask byte.
    fn b39_weighted_learning_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let mut ins=vec![i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ConstU32(1<<24)),
            i(13,Op::XorFold(0)),i(14,Op::ByteAt(0,10))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[6,13,14];
        let mut groups=std::collections::BTreeMap::<[u8;4],(usize,[u8;7])>::new();
        for j in 0..54usize{
            let g=groups.entry(b39_rule_normal_form(j)).or_insert((j,[0;7]));
            g.1[j/8]|=1u8<<(j%8);
        }
        assert_eq!(groups.len(),29);
        let mut rows=[10u32;7];
        let mut base=std::collections::BTreeMap::<[u8;3],u32>::new();
        let twice_len=emit(Op::Add(6,6));
        for (_, (j,weights)) in groups{
            let r=b39_ordinal_rule(j);
            let k=[r[0].min(r[1]),r[0].max(r[1]),r[2]];
            let v=if let Some(&v)=base.get(&k){v}else{
                let a=features[usize::from(r[0])];let b=features[usize::from(r[1])];
                let v=emit(if r[2]==0{Op::Add(a,b)}else{Op::Xor(a,b)});base.insert(k,v);v
            };
            let pred=match r[3]{0=>v,1=>emit(Op::Add(v,6)),2=>emit(Op::Add(v,twice_len)),_=>unreachable!()};
            let diff=emit(Op::Xor(pred,4));let minus=emit(Op::Sub(diff,11));
            for (row,weight) in weights.into_iter().enumerate(){
                if weight==0{continue;}
                let w=emit(Op::ConstU32(u32::from(weight)<<24));
                let bits=emit(Op::And(minus,w));
                rows[row]=if rows[row]==10{bits}else{emit(Op::Add(rows[row],bits))};
            }
        }
        let bytes=rows.map(|r|{let v=emit(Op::Div(r,12));emit(Op::PackByte(v))});
        let a=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let tail=emit(Op::Concat(bytes[4],bytes[5]));
        let tail=emit(Op::Concat(tail,bytes[6]));
        let result=emit(Op::Concat(a,tail));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
                    i(1,literal(b"input")),i(2,Op::JsonFieldBytes(0,1)),i(3,literal(b"output")),
                    i(4,Op::JsonFieldU32(0,3)),i(6,Op::Len(2)),i(7,Op::ConstU32(0xffffff00)),
                    i(8,Op::And(6,7)),i(9,Op::ConstU32(0)),i(10,Op::EqU32(8,9))],
                    terminator:Terminator::Branch{condition:10,if_true:"label_bound".into(),true_args:vec![2,4,6],if_false:"empty".into(),false_args:vec![]}},
                Block{id:"label_bound".into(),params:vec![b(0),u(4),u(6)],instructions:vec![
                    i(10,Op::ConstU32(0xff000000)),i(11,Op::And(4,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),
                    i(14,Op::EqU32(6,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"nonempty".into(),true_args:vec![0,4,6,14],if_false:"empty".into(),false_args:vec![]}},
                Block{id:"nonempty".into(),params:vec![b(0),u(4),u(6),Param{id:14,ty:Type::Bool}],instructions:vec![],
                    terminator:Terminator::Branch{condition:14,if_true:"empty".into(),true_args:vec![],if_false:"compare".into(),false_args:vec![0,4,6]}},
                Block{id:"compare".into(),params:vec![b(0),u(4),u(6)],instructions:ins,terminator:Terminator::Return{value:result}},
                Block{id:"empty".into(),params:vec![],instructions:vec![i(10,literal(&[0u8;7]))],terminator:Terminator::Return{value:10}}
            ]}]};
        p.validate().expect("B39 weighted normal-form learning mask");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_weighted_learning_filter(){
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],(0..255).map(|n|(n*31%256) as u8).collect()];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let mut examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:b39_rule_value(prior,x)}).collect::<Vec<_>>();
            examples.push(TransformExample{input:vec![1,2],output:0x00ff_ffff});
            examples.push(TransformExample{input:vec![1,2],output:0x0100_0000});
            let mut costs=vec![];
            for (kind,tool) in [("packed",b39_sample_filter_format(true,true)),("weighted",b39_weighted_learning_filter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;let mut samples=vec![];
                for e in &examples{
                    let mut mask=vec![0u8;7];
                    for j in 0..54usize{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{mask[j/8]|=1u8<<(j%8);}}
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input:serde_json::to_vec(e).unwrap()};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"weighted learning {kind} ordinal={ordinal}");
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask));
                    assert_eq!(t.a_credited,0);let fee=t.gas_charged+t.vm_gas_charged;samples.push(fee);fees+=fee;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_WEIGHTED_LEARNING ordinal={ordinal} kind={kind} setup_A={setup} samples={samples:?} first_five_A={} total_A={fees} tool_B={} replay=true",setup+samples[..5].iter().sum::<u64>(),tool.canonical_bytes().len());
                costs.push(fees);
            }
            println!("B39_WEIGHTED_LEARNING_COMPARISON ordinal={ordinal} packed={} weighted={}",costs[0],costs[1]);
        }
    }


    fn b39_inverse_depth_learning_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let mut ins=vec![i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ConstU32(1<<24)),
            i(13,Op::XorFold(0)),i(14,Op::ByteAt(0,10))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[6,13,14];
        let mut groups=std::collections::BTreeMap::<[u8;4],(usize,[u8;7])>::new();
        for j in 0..54usize{
            let g=groups.entry(b39_rule_normal_form(j)).or_insert((j,[0;7]));
            g.1[j/8]|=1u8<<(j%8);
        }
        assert_eq!(groups.len(),29);
        let mut rows=[10u32;7];
        let mut base=std::collections::BTreeMap::<[u8;3],u32>::new();
        let twice_len=emit(Op::Add(6,6));
        // Invert the three legal depth offsets once, not for each
        // normal-form prediction. Equality is modulo 2^24; both
        // original forward values and accepted labels are <2^24.
        let mask=emit(Op::ConstU32(0x00ff_ffff));
        let one=emit(Op::Sub(4,6));let one=emit(Op::And(one,mask));
        let two=emit(Op::Sub(4,twice_len));let two=emit(Op::And(two,mask));
        let targets=[4,one,two];
        let mut weights_cache=std::collections::BTreeMap::<u8,u32>::new();
        for (_, (j,weights)) in groups{
            let r=b39_ordinal_rule(j);
            let k=[r[0].min(r[1]),r[0].max(r[1]),r[2]];
            let v=if let Some(&v)=base.get(&k){v}else{
                let a=features[usize::from(r[0])];let b=features[usize::from(r[1])];
                let v=emit(if r[2]==0{Op::Add(a,b)}else{Op::Xor(a,b)});base.insert(k,v);v
            };
            let diff=emit(Op::Xor(v,targets[usize::from(r[3])]));let minus=emit(Op::Sub(diff,11));
            for (row,weight) in weights.into_iter().enumerate(){
                if weight==0{continue;}
                let w=*weights_cache.entry(weight).or_insert_with(||emit(Op::ConstU32(u32::from(weight)<<24)));
                let bits=emit(Op::And(minus,w));
                rows[row]=if rows[row]==10{bits}else{emit(Op::Add(rows[row],bits))};
            }
        }
        let bytes=rows.map(|r|{let v=emit(Op::Div(r,12));emit(Op::PackByte(v))});
        let a=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let tail=emit(Op::Concat(bytes[4],bytes[5]));
        let tail=emit(Op::Concat(tail,bytes[6]));
        let result=emit(Op::Concat(a,tail));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
                    i(1,literal(b"input")),i(2,Op::JsonFieldBytes(0,1)),i(3,literal(b"output")),
                    i(4,Op::JsonFieldU32(0,3)),i(6,Op::Len(2)),i(7,Op::ConstU32(0xffffff00)),
                    i(8,Op::And(6,7)),i(9,Op::ConstU32(0)),i(10,Op::EqU32(8,9))],
                    terminator:Terminator::Branch{condition:10,if_true:"label_bound".into(),true_args:vec![2,4,6],if_false:"empty".into(),false_args:vec![]}},
                Block{id:"label_bound".into(),params:vec![b(0),u(4),u(6)],instructions:vec![
                    i(10,Op::ConstU32(0xff000000)),i(11,Op::And(4,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),
                    i(14,Op::EqU32(6,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"nonempty".into(),true_args:vec![0,4,6,14],if_false:"empty".into(),false_args:vec![]}},
                Block{id:"nonempty".into(),params:vec![b(0),u(4),u(6),Param{id:14,ty:Type::Bool}],instructions:vec![],
                    terminator:Terminator::Branch{condition:14,if_true:"empty".into(),true_args:vec![],if_false:"compare".into(),false_args:vec![0,4,6]}},
                Block{id:"compare".into(),params:vec![b(0),u(4),u(6)],instructions:ins,terminator:Terminator::Return{value:result}},
                Block{id:"empty".into(),params:vec![],instructions:vec![i(10,literal(&[0u8;7]))],terminator:Terminator::Return{value:10}}
            ]}]};
        p.validate().expect("B39 inverse-depth weighted learning mask");b39_compact_lifecycle_registers(p)
    }

    #[test]
    fn s29_b39_depth_handoff_native_inverse_depth_learning_filter(){
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],(0..255).map(|n|(n*31%256) as u8).collect()];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let mut examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:b39_rule_value(prior,x)}).collect::<Vec<_>>();
            examples.push(TransformExample{input:vec![1,2],output:0x00ff_ffff});
            examples.push(TransformExample{input:vec![1,2],output:0x0100_0000});
            // Labels below the length offsets must not alias on underflow.
            for output in [0u32,1,254,255,510,1020]{examples.push(TransformExample{input:vec![255u8;255],output});}
            let mut costs=vec![];
            for (kind,tool) in [("weighted",b39_compact_lifecycle_registers(b39_weighted_learning_filter())),("inverse",b39_inverse_depth_learning_filter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;let mut samples=vec![];
                for e in &examples{
                    let mut mask=vec![0u8;7];
                    for j in 0..54usize{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{mask[j/8]|=1u8<<(j%8);}}
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input:serde_json::to_vec(e).unwrap()};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"weighted learning {kind} ordinal={ordinal}");
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask));
                    assert_eq!(t.a_credited,0);let fee=t.gas_charged+t.vm_gas_charged;samples.push(fee);fees+=fee;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_INVERSE_DEPTH_LEARNING ordinal={ordinal} kind={kind} setup_A={setup} samples={samples:?} first_five_A={} total_A={fees} tool_B={} replay=true",setup+samples[..5].iter().sum::<u64>(),tool.canonical_bytes().len());
                costs.push(fees);
            }
            println!("B39_INVERSE_DEPTH_LEARNING_COMPARISON ordinal={ordinal} weighted={} inverse={}",costs[0],costs[1]);
        }
    }
