
    const B39_QUERY_REQUEST_2:&str="/self/b39-query-request-2";

    // B39e.4: after the first real label has changed the mask intersection,
    // re-evaluate the observed-input mutation against the residual classes.
    // Only request the fifth label when this probe guarantees a singleton.
    fn b39_query_two_round_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_expand_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let base=||vec![b(70),b(100),b(101),b(102)];
        let args=||vec![70,100,101,102];
        let count=blocks.iter_mut().find(|q|q.id=="release_count").unwrap();
        match &mut count.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="round2_score".into();*false_args=args();
        },_=>unreachable!()}
        blocks.push(Block{id:"round2_score".into(),params:base(),instructions:vec![
            i(10,Op::ConstU32(0)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),
            i(13,Op::JsonFieldBytes(11,12)),i(14,Op::ByteAt(13,10)),i(15,Op::ConstU32(1)),
            i(16,Op::Xor(14,15)),i(83,Op::ReplaceByte(13,10,16)),i(17,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![18,17],next:"round2_ok".into(),
                next_args:vec![70,100,101,102,83]}});
        let mut params=base();params.extend([b(83),b(2)]);
        blocks.push(Block{id:"round2_ok".into(),params:params.clone(),instructions:vec![
            i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round2_decide".into(),
                true_args:vec![70,100,101,102,83,2],if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"round2_decide".into(),params,instructions:vec![
            i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
            i(13,Op::JsonFieldU32(11,12)),i(14,Op::ConstU32(1)),i(15,Op::EqU32(13,14))],
            terminator:Terminator::Branch{condition:15,if_true:"r2_query_request".into(),
                true_args:vec![70,100,101,102,83],if_false:"failed".into(),false_args:vec![]}});
        // Clone the existing paid request/binding/filter path. Its third
        // mask already includes the fourth sample, so the next AND
        // incorporates the fifth without dropping earlier evidence.
        let names=["query_request","query_written","query_read_label","query_label_ok","query_label_check",
            "filter_sample_3","filter_checked_3","filter_decode_3","filter_nonempty_3","filter_four_intersect","release_count"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("r2_{name}");}};
        let originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for mut q in originals{
            let name=q.id.clone();rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::Yield{next,..}=>rename(next),
                _=>unreachable!()
            }
            if name=="query_request"{q.instructions[0].op=literal(B39_QUERY_REQUEST_2.as_bytes());}
            if name=="query_label_check"{q.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstU32(4);}
            if name=="filter_sample_3"{q.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::ConstU32(4);}
            if name=="release_count"{
                match &mut q.terminator{Terminator::Branch{if_true,if_false,false_args,..}=>{
                    *if_true="r2_filter_start".into();*if_false="failed".into();false_args.clear();
                },_=>unreachable!()}
            }
            blocks.push(q);
        }
        // B39e.4.1: share the scan and independent verification loop
        // across the three-, four-, and five-label branches. Carry the
        // evidence count explicitly; never infer sufficiency from padding.
        let u=|id|Param{id,ty:Type::U32};
        for (source,previous,n) in [("sufficiency_check","s_filter_start",3u32),
            ("release_count","filter_start",4),("r2_release_count","r2_filter_start",5)]{
            let q=blocks.iter_mut().find(|q|q.id==source).unwrap();
            let target=format!("round_verify_{n}");
            match &mut q.terminator{Terminator::Branch{if_true,..}=>{
                assert_eq!(if_true.as_str(),previous);*if_true=target.clone();
            },_=>unreachable!()}
            blocks.push(Block{id:target,params:base(),instructions:vec![i(110,Op::ConstU32(n))],
                terminator:Terminator::Jump{target:"filter_start".into(),args:vec![70,100,101,102,110]}});
        }
        let scan=["filter_start","filter_header","filter_try","filter_next","filter_bit_start","filter_bit_header",
            "filter_bit_try","filter_bit_next","learn_candidate"];
        let carry=|target:&str,args:&mut Vec<u32>|{if scan.contains(&target){args.push(110);}};
        for name in scan{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.params.push(u(110));
            match &mut q.terminator{
                Terminator::Jump{target,args}=>carry(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    carry(if_true,true_args);carry(if_false,false_args);
                },
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    carry(body,body_args);carry(done,done_args);
                },
                _=>unreachable!("unexpected candidate scan terminator")
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="learn_candidate").unwrap();
        q.instructions.push(i(111,Op::ConstU32(0)));
        q.terminator=Terminator::Jump{target:"round_verify_header".into(),args:vec![70,71,80,110,111]};
        let verify=||vec![b(70),u(71),b(80),u(110),u(111)];
        let va=||vec![70,71,80,110,111];
        blocks.push(Block{id:"round_verify_header".into(),params:verify(),instructions:vec![],
            terminator:Terminator::RepeatBounded{limit:5,body:"round_verify_exec".into(),body_args:va(),
                done:"failed".into(),done_args:vec![]}});
        blocks.push(Block{id:"round_verify_exec".into(),params:verify(),instructions:vec![
            i(11,Op::JsonIndex(70,111)),i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),
            i(14,literal(b"output")),i(81,Op::JsonFieldU32(11,14)),i(82,Op::Concat(80,13)),
            i(60,literal(ih.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![60,82],next:"round_verify_ok".into(),
                next_args:vec![70,71,80,110,111,81]}});
        let mut feedback=verify();feedback.extend([u(81),b(2)]);
        blocks.push(Block{id:"round_verify_ok".into(),params:feedback.clone(),instructions:vec![
            i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round_verify_compare".into(),
                true_args:vec![70,71,80,110,111,81,2],if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"round_verify_compare".into(),params:feedback,instructions:vec![
            i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
            i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],
            terminator:Terminator::Branch{condition:14,if_true:"round_verify_advance".into(),
                true_args:va(),if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"round_verify_advance".into(),params:verify(),instructions:vec![
            i(10,Op::ConstU32(1)),i(11,Op::Add(111,10)),i(12,Op::EqU32(11,110))],
            terminator:Terminator::Branch{condition:12,if_true:"learn_save".into(),true_args:vec![70,71,80],
                if_false:"round_verify_header".into(),false_args:vec![70,71,80,110,11]}});
        // The packed learner selects the factored branch unconditionally.
        // The retained constant-false legacy sequential edge cannot carry
        // the new verification count and must not survive graph validation.
        let load=blocks.iter_mut().find(|q|q.id=="learn_load").unwrap();
        match &load.terminator{
            Terminator::Branch{if_true,true_args,..}=>assert_eq!((if_true.as_str(),true_args.as_slice()),("filter_sample_0",&[70u32][..])),
            _=>unreachable!()
        }
        load.terminator=Terminator::Jump{target:"filter_sample_0".into(),args:vec![70]};
        // Remove statically unreachable legacy blocks before validation;
        // no world limit is increased.
        let mut live=std::collections::BTreeSet::new();let mut todo=vec![blocks[0].id.clone()];
        while let Some(name)=todo.pop(){
            if !live.insert(name.clone()){continue;}
            let q=blocks.iter().find(|q|q.id==name).unwrap();
            match &q.terminator{
                Terminator::Jump{target,..}=>todo.push(target.clone()),
                Terminator::Branch{if_true,if_false,..}=>todo.extend([if_true.clone(),if_false.clone()]),
                Terminator::RepeatBounded{body,done,..}=>todo.extend([body.clone(),done.clone()]),
                Terminator::Yield{next,..}=>todo.push(next.clone()),
                Terminator::Return{..}=>{},
                _=>unreachable!("unexpected root terminator")
            }
        }
        blocks.retain(|q|live.contains(&q.id));
        // Constructor-only diagnostics: do not modify the VM validator.
        // Check each actual edge after pruning and name any bad connection.
        for q in blocks.iter(){
            let edge=|target:&str,args:&[u32],feedback:usize|{
                let dest=blocks.iter().find(|b|b.id==target)
                    .unwrap_or_else(||panic!("{} -> {} missing destination",q.id,target));
                assert_eq!(args.len()+feedback,dest.params.len(),"{} -> {} parameter arity",q.id,target);
            };
            match &q.terminator{
                Terminator::Jump{target,args}=>edge(target,args,0),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    edge(if_true,true_args,0);edge(if_false,false_args,0);
                },
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    edge(body,body_args,0);edge(done,done_args,0);
                },
                Terminator::Yield{next,next_args,..}=>edge(next,next_args,1),
                Terminator::Return{..}=>{},
                _=>unreachable!()
            }
        }
        p.validate().expect("B39 two-round query root");p
    }


    // B39e.5: only when the original second-round probe cannot certify
    // a singleton, mutate the last byte of the actual fourth sample.
    // Keep the same paid partition tool, label binding and release gate.
    fn b39_query_residual_expand_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_two_round_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let mut ok=blocks.iter().find(|q|q.id=="round2_ok").unwrap().clone();
        let mut decide=blocks.iter().find(|q|q.id=="round2_decide").unwrap().clone();
        ok.id="round2_fallback_ok".into();
        match &mut ok.terminator{Terminator::Branch{if_true,..}=>*if_true="round2_fallback_decide".into(),_=>unreachable!()}
        decide.id="round2_fallback_decide".into();
        let old=blocks.iter_mut().find(|q|q.id=="round2_decide").unwrap();
        match &mut old.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="round2_fallback_score".into();*false_args=vec![70,100,101,102];
        },_=>unreachable!()}
        blocks.push(Block{id:"round2_fallback_score".into(),params:vec![b(70),b(100),b(101),b(102)],instructions:vec![
            i(10,Op::ConstU32(3)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),
            i(13,Op::JsonFieldBytes(11,12)),i(14,Op::Len(13)),i(15,Op::ConstU32(1)),
            i(16,Op::Sub(14,15)),i(17,Op::ByteAt(13,16)),i(19,Op::Xor(17,15)),
            i(83,Op::ReplaceByte(13,16,19)),i(20,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![18,20],next:"round2_fallback_ok".into(),
                next_args:vec![70,100,101,102,83]}});
        blocks.extend([ok,decide]);
        p.validate().expect("B39 residual query expansion root");p
    }


    // B39e.6: generate a bounded family of probes inside the active VM,
    // after the previous two second-round transformations fail.
    fn b39_query_generated_residual_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_residual_expand_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let base=||vec![b(70),b(100),b(101),b(102)];
        let args=||vec![70,100,101,102];
        let ctx=||vec![b(70),b(100),b(101),b(102),u(112)];
        let ca=||vec![70,100,101,102,112];
        let q=blocks.iter_mut().find(|q|q.id=="round2_fallback_decide").unwrap();
        match &mut q.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="round2_generate_start".into();*false_args=args();
        },_=>unreachable!()}
        blocks.push(Block{id:"round2_generate_start".into(),params:base(),instructions:vec![i(112,Op::ConstU32(0))],
            terminator:Terminator::Jump{target:"round2_generate_header".into(),args:ca()}});
        blocks.push(Block{id:"round2_generate_header".into(),params:ctx(),instructions:vec![],
            terminator:Terminator::RepeatBounded{limit:8,body:"round2_generate_score".into(),body_args:ca(),
                done:"failed".into(),done_args:vec![]}});
        blocks.push(Block{id:"round2_generate_score".into(),params:ctx(),instructions:vec![
            i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(83,Op::ReplaceByte(10,11,112)),
            i(17,Op::Concat4(100,101,102,83)),i(18,literal(dh.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![18,17],next:"round2_generate_ok".into(),
                next_args:vec![70,100,101,102,112,83]}});
        let mut fb=ctx();fb.extend([b(83),b(2)]);
        blocks.push(Block{id:"round2_generate_ok".into(),params:fb.clone(),instructions:vec![
            i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round2_generate_decide".into(),
                true_args:vec![70,100,101,102,112,83,2],if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"round2_generate_decide".into(),params:fb,instructions:vec![
            i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
            i(13,Op::JsonFieldU32(11,12)),i(14,Op::ConstU32(1)),i(15,Op::EqU32(13,14))],
            terminator:Terminator::Branch{condition:15,if_true:"r2_query_request".into(),
                true_args:vec![70,100,101,102,83],if_false:"round2_generate_advance".into(),false_args:ca()}});
        blocks.push(Block{id:"round2_generate_advance".into(),params:ctx(),instructions:vec![
            i(10,Op::ConstU32(1)),i(11,Op::Add(112,10))],
            terminator:Terminator::Jump{target:"round2_generate_header".into(),args:vec![70,100,101,102,11]}});
        p.validate().expect("B39 bounded residual generator");p
    }

    // B39e.7: interleave both byte axes in the same eight-probe budget.
    // Index k maps to coordinate k & 1 and value floor((k+1)/2).
    fn b39_query_axis_residual_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_generated_residual_root(ih,fh,dh);
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="round2_generate_score").unwrap();
        let i=|id,op|Instruction{id,op};
        q.instructions=vec![
            i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(12,Op::And(112,11)),
            i(13,Op::Add(112,11)),i(14,Op::ConstU32(2)),i(15,Op::Div(13,14)),
            i(83,Op::ReplaceByte(10,12,15)),i(17,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))];
        p.validate().expect("B39 interleaved-axis residual generator");p
    }

    const B39_PROBE_HISTORY:&str="/self/b39-probe-history";

    // B39e.8: history changes only the order of the same eight candidates.
    // The current paid partition score and independent verification remain
    // necessary; historical bytes are never treated as a label or rule.
    fn b39_query_history_residual_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_axis_residual_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let base=||vec![b(70),b(100),b(101),b(102)];
        let args=||vec![70,100,101,102];
        let mut reply=base();reply.push(b(2));
        let mut bytes=base();bytes.push(b(113));
        let mut coords=base();coords.extend([u(114),u(115)]);
        let q=blocks.iter_mut().find(|q|q.id=="round2_generate_start").unwrap();
        q.instructions=vec![i(20,literal(B39_PROBE_HISTORY.as_bytes()))];
        q.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![20],next:"round2_history_ok".into(),next_args:args()};
        blocks.push(Block{id:"round2_history_ok".into(),params:reply,instructions:vec![
            i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round2_history_bytes".into(),
                true_args:vec![70,100,101,102,2],if_false:"round2_history_default".into(),false_args:args()}});
        let mut reply=base();reply.push(b(2));
        blocks.push(Block{id:"round2_history_bytes".into(),params:reply,instructions:vec![
            i(10,literal(b"payload")),i(113,Op::JsonFieldBytes(2,10)),i(11,Op::Len(113)),
            i(12,Op::ConstU32(2)),i(13,Op::EqU32(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round2_history_coords".into(),
                true_args:vec![70,100,101,102,113],if_false:"round2_history_default".into(),false_args:args()}});
        blocks.push(Block{id:"round2_history_coords".into(),params:bytes,instructions:vec![
            i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(114,Op::ByteAt(113,10)),
            i(115,Op::ByteAt(113,11)),i(12,Op::EqU32(115,10))],
            terminator:Terminator::Branch{condition:12,if_true:"round2_history_even".into(),
                true_args:vec![70,100,101,102,114,115],if_false:"round2_history_odd".into(),false_args:vec![70,100,101,102,114,115]}});
        blocks.push(Block{id:"round2_history_even".into(),params:coords.clone(),instructions:vec![
            i(112,Op::Add(114,114))],
            terminator:Terminator::Jump{target:"round2_generate_header".into(),args:vec![70,100,101,102,112]}});
        blocks.push(Block{id:"round2_history_odd".into(),params:coords,instructions:vec![
            i(10,Op::Add(115,115)),i(11,Op::ConstU32(1)),i(112,Op::Sub(10,11))],
            terminator:Terminator::Jump{target:"round2_generate_header".into(),args:vec![70,100,101,102,112]}});
        blocks.push(Block{id:"round2_history_default".into(),params:base(),instructions:vec![i(112,Op::ConstU32(0))],
            terminator:Terminator::Jump{target:"round2_generate_header".into(),args:vec![70,100,101,102,112]}});
        let q=blocks.iter_mut().find(|q|q.id=="round2_generate_score").unwrap();
        q.instructions=vec![
            i(19,Op::ConstU32(7)),i(21,Op::And(112,19)),
            i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(12,Op::And(21,11)),
            i(13,Op::Add(21,11)),i(14,Op::ConstU32(2)),i(15,Op::Div(13,14)),
            i(83,Op::ReplaceByte(10,12,15)),i(17,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))];
        // Canonical JSON repeats block identifiers in every control-flow
        // edge. Compact only the labels; preserve block order, operations,
        // arguments, loop limits and world calls. No VM limit changes.
        let before=p.canonical_bytes().len();
        let blocks=&mut p.functions[0].blocks;
        let names=blocks.iter().enumerate().map(|(n,q)|(q.id.clone(),format!("b{n}")))
            .collect::<std::collections::BTreeMap<_,_>>();
        let rename=|name:&mut String|{*name=names.get(name).expect("existing control-flow target").clone();};
        for q in blocks{
            rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                Terminator::Return{..}=>{},
                _=>unreachable!("unexpected root terminator")
            }
        }
        let after=p.canonical_bytes().len();
        println!("B39_HISTORY_COMPACT bytes_before={before} bytes_after={after} blocks={}",p.functions[0].blocks.len());
        assert!(after<before);
        p.validate().expect("B39 history-conditioned residual generator");p
    }

    #[test]
    fn s29_b39_query_two_round_native(){b39_query_round_matrix(false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_residual_expand_native(){b39_query_round_matrix(true,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_generated_residual_native(){b39_query_round_matrix(true,true,false,false,false,false);}

    #[test]
    fn s29_b39_query_axis_residual_native(){b39_query_round_matrix(true,true,true,false,false,false);}

    #[test]
    fn s29_b39_query_history_residual_native(){b39_query_round_matrix(true,true,true,true,false,false);}

    #[test]
    fn s29_b39_query_static_order_native(){b39_query_round_matrix(true,true,true,false,true,false);}

    fn b39_query_static_order_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_axis_residual_root(ih,fh,dh);
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="round2_generate_score").unwrap();
        let i=|id,op|Instruction{id,op};
        q.instructions=vec![
            i(22,literal(&[6,1,0,2,3,4,5,7])),i(21,Op::ByteAt(22,112)),
            i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(12,Op::And(21,11)),
            i(13,Op::Add(21,11)),i(14,Op::ConstU32(2)),i(15,Op::Div(13,14)),
            i(83,Op::ReplaceByte(10,12,15)),i(17,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))];
        p.validate().expect("B39 strong static order root");p
    }

    #[test]
    fn s29_b39_query_sparse_partition_native(){b39_query_round_matrix(true,true,true,false,true,true);}

    fn b39_query_round_matrix(recovery:bool,generated:bool,axes:bool,transfer:bool,static_baseline:bool,partition_study:bool){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let reps=[0usize,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50];
        let mask=|e:&TransformExample|{
            let mut m=vec![0u8;7];for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}m
        };
        let bucket=|candidates:&[usize],input:&[u8]|{
            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
            for &j in candidates{if reps.contains(&j){*bins.entry(b39_rule_value(b39_ordinal_rule(j),input)).or_default()+=1;}}
            bins.values().copied().max().unwrap_or(0)
        };
        if axes{
            let single=(0..8u8).map(|k|vec![0,k]).collect::<Vec<_>>();
            let dual=(0..8u8).map(|k|if k%2==0{vec![k/2,0]}else{vec![0,(k+1)/2]}).collect::<Vec<_>>();
            let mut pairs=0;let mut blind_single=0;let mut blind_dual=0;
            for (index,&a) in reps.iter().enumerate(){
                for &b in &reps[index+1..]{
                    let distinct=|q:&[u8]|b39_rule_value(b39_ordinal_rule(a),q)!=b39_rule_value(b39_ordinal_rule(b),q);
                    pairs+=1;
                    if !single.iter().any(|q|distinct(q)){blind_single+=1;}
                    if !dual.iter().any(|q|distinct(q)){blind_dual+=1;}
                }
            }
            assert_eq!((pairs,blind_single,blind_dual),(406,23,0));
            println!("B39_AXIS_COVERAGE pairs={pairs} blind_single={blind_single} blind_dual={blind_dual}");
        }
        let mut memories:Vec<Option<Vec<u8>>>=vec![None;3];
        for two in [false,true]{
            let optimized=partition_study&&two;
            let partition=if optimized{b39_sparse_partition_tool()}else{b39_canonical_partition_tool()};
            let dh=partition.content_hash().unwrap();
            let two_round=two||recovery;
            let fallback=generated||(recovery&&two);
            let search=generated&&(two||axes);
            let dual=axes&&(two||transfer||static_baseline);
            let strong=static_baseline&&(two||partition_study);
            let recipient=transfer&&two;
            let root=if strong{b39_query_static_order_root(&ih,&fh,&dh)}else if recipient{b39_query_history_residual_root(&ih,&fh,&dh)}else if dual{b39_query_axis_residual_root(&ih,&fh,&dh)}else if search{b39_query_generated_residual_root(&ih,&fh,&dh)}else if fallback{b39_query_residual_expand_root(&ih,&fh,&dh)}else if two_round{b39_query_two_round_root(&ih,&fh,&dh)}else{b39_query_expand_root(&ih,&fh,&dh)};
            let rh=root.content_hash().unwrap();
            let cases=if generated{vec![(2,true,1u8),(47,true,1),(1,true,2),(10,true,2),(2,true,3),(11,true,3)]}
                else{vec![(2,false,0u8),(11,false,0),(20,false,0),(29,false,0),(38,false,0),(47,false,0),(2,true,0),(50,true,0)]};
            for (target_j,hard,kind) in cases{
                for reverse in [false,true]{
                    let is_donor=match kind{1|3=>target_j==2,2=>target_j==1,_=>false};
                    if transfer&&((two&&(!reverse||is_donor))||(!two&&(reverse||!is_donor))){continue;}
                    let origins:Vec<usize>=if recipient{vec![1,2,3]}else{vec![0]};
                    for origin in origins{
                    let memory=if origin!=0{Some(memories[origin-1].clone().expect("verified donor request"))}else{None};
                    let offset=memory.as_ref().map(|q|if q[1]==0{2*q[0]}else{2*q[1]-1}).unwrap_or(0);
                    let target=b39_ordinal_rule(target_j);
                    let mut inputs=match kind{
                        1=>vec![vec![3,0],vec![1],vec![3]],
                        2=>vec![vec![0,0],vec![0],vec![1,0]],
                        3=>vec![vec![0,0],vec![0],vec![2]],
                        _=>if hard{vec![vec![1],vec![0],vec![0,0]]}else{vec![vec![0],vec![2],vec![4]]}
                    };
                    if reverse{inputs.swap(1,2);}
                    let mut examples=inputs.iter().map(|input|TransformExample{input:input.clone(),output:b39_rule_value(target,input)}).collect::<Vec<_>>();
                    let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                    let q0=[inputs[0].clone(),inputs[1].clone()].concat();
                    let q1=[inputs[0].clone(),inputs[2].clone()].concat();
                    let mut alt=inputs[0].clone();alt[0]^=1;
                    let probes=[q0.clone(),q1,alt.clone()];
                    let first_scores=probes.iter().map(|q|bucket(&candidates,q)).collect::<Vec<_>>();
                    if !generated{assert_eq!(first_scores,vec![2,2,2]);}
                    let pick=(0..3).min_by_key(|&k|(first_scores[k],k)).unwrap();
                    assert_eq!(first_scores[pick],2);
                    let first_query=probes[pick].clone();
                    let initial=serde_json::to_vec(&examples).unwrap();
                    examples.push(TransformExample{input:first_query.clone(),output:b39_rule_value(target,&first_query)});
                    let fourth=serde_json::to_vec(&examples).unwrap();
                    let residual=candidates.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&first_query)==examples[3].output).collect::<Vec<_>>();
                    assert_eq!(residual.iter().filter(|j|reps.contains(j)).count(),2);
                    assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),if hard&&!generated{2}else{4});
                    let second_bucket=bucket(&residual,&alt);assert_eq!(second_bucket,if hard{2}else{1});
                    let mut tail_probe=first_query.clone();*tail_probe.last_mut().unwrap()^=1;
                    let tail_bucket=bucket(&residual,&tail_probe);
                    if hard{assert_eq!(tail_bucket,if generated{2}else{1});}
                    let need_tail=fallback&&second_bucket!=1;
                    let need_search=search&&need_tail&&tail_bucket!=1;
                    let mut generated_probes=Vec::new();
                    let mut found=None;
                    if need_search{
                        for step in 0..8u8{
                            let k=if strong{[6u8,1,0,2,3,4,5,7][step as usize]}else{(offset+step)%8};
                            let q=if dual{if k%2==0{vec![k/2,0]}else{vec![0,(k+1)/2]}}else{vec![0,k]};
                            let worst=bucket(&residual,&q);
                            generated_probes.push(q.clone());
                            if worst==1{found=Some(q);break;}
                        }
                        let expected_count=if strong{[2usize,1,1][kind as usize-1]}else if recipient{[[1usize,1,2],[4,1,1],[5,2,1]][kind as usize-1][origin-1]}
                            else{match (dual,kind){(_,1)=>1,(false,2)=>3,(false,3)=>8,(true,2)=>4,(true,3)=>5,_=>unreachable!()}};
                        assert_eq!(generated_probes.len(),expected_count);
                        assert_eq!(found.is_some(),dual||kind!=3);
                    }
                    let mut score_inputs=probes.to_vec();
                    if two_round{score_inputs.push(alt.clone());}
                    if need_tail{score_inputs.push(tail_probe.clone());}
                    score_inputs.extend(generated_probes);
                    let second_query=found.clone().unwrap_or_else(||if need_tail&&tail_bucket==1{tail_probe.clone()}else{alt.clone()});
                    examples.push(TransformExample{input:second_query.clone(),output:b39_rule_value(target,&second_query)});
                    let fifth=serde_json::to_vec(&examples).unwrap();
                    let final_set=residual.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&second_query)==examples[4].output).collect::<Vec<_>>();
                    let selected=b39_ordinal_rule(final_set[0]);
                    let produce=two_round&&(second_bucket==1||(need_tail&&tail_bucket==1)||found.is_some());
                    if produce{assert_eq!(final_set.iter().filter(|j|reps.contains(j)).count(),1);}
                    let startup=30000u64;let mut fees=0u64;let mut response=0u64;
                    let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                        (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{dh}"),partition.canonical_bytes()),
                        (B39_EXAMPLES.into(),initial.clone()),(format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())]{
                        let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};let r=w.tick(Some(a.clone()));
                        assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    if let Some(bytes)=&memory{
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_PROBE_HISTORY.into(),bytes:bytes.clone(),expected_version:None};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                        fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    let mut history_reads=0usize;let mut observed_second=None;let mut partition_a=0u64;
                    let setup=fees;let mut reads=0usize;let mut filters=0usize;let mut scored=0usize;let mut requests=0usize;
                    let mut trials=0usize;let mut execs=0usize;let mut saved=false;let mut loaded=false;
                    while w.state.step<256{
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);fees+=r.gas_charged+r.vm_gas_charged;
                        match w.audit.last().unwrap().action.clone(){
                            Some(Action::Read{key,..}) if key==B39_PROBE_HISTORY=>{
                                assert!(recipient&&history_reads==0&&scored==5&&requests==1);
                                assert_eq!(&r.payload,memory.as_ref().unwrap());history_reads+=1;
                            },
                            Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                                assert_eq!(r.payload,match reads{0=>initial.clone(),1=>fourth.clone(),2=>fifth.clone(),_=>panic!("extra read")});reads+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                                assert!(filters<if produce{5}else{4});let e=&examples[filters];
                                assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(mask(e)));filters+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                                partition_a+=r.gas_charged+r.vm_gas_charged;
                                assert!(scored<score_inputs.len());
                                let mut expected=mask(&examples[0]);expected.extend(mask(&examples[1]));
                                let mut third=mask(&examples[2]);
                                if scored>=3{assert_eq!(filters,4);assert_eq!(requests,1);for (a,b) in third.iter_mut().zip(mask(&examples[3])){*a&=b;}}
                                else{assert_eq!(filters,3);assert_eq!(requests,0);}
                                expected.extend(third);expected.extend(&score_inputs[scored]);
                                assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(bucket(if scored>=3{&residual}else{&candidates},&score_inputs[scored])));scored+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2=>{
                                assert_eq!(expected_version,None);
                                if requests==0{assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,first_query);assert_eq!(scored,3);assert_eq!(filters,3);}
                                else{assert!(produce&&requests==1);assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,second_query);assert_eq!(scored,score_inputs.len());assert_eq!(filters,4);observed_second=Some(bytes.clone());}
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:if requests==0{fourth.clone()}else{fifth.clone()},expected_version:Some(requests as u64)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response+=cost;requests+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if !saved=>{
                                assert!(produce&&filters==5&&requests==2&&trials<5);assert_eq!(program_hash,ih);
                                let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                                assert!(produce&&!saved&&trials==5);assert_eq!(bytes,selected);assert_eq!(expected_version,None);saved=true;
                            },
                            Some(Action::Read{key,..}) if key==B39_RULE=>{assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;},
                            Some(Action::Exec{program_hash,input,..})=>{
                                assert!(produce&&loaded&&execs<24);assert_eq!(program_hash,ih);
                                let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                                let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(b39_rule_value(target,&raw)));execs+=1;
                            },
                            None=>{},_=>panic!("unexpected B39 two-round action")
                        }
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    assert_eq!((reads,filters,requests,trials,execs),if produce{(3,5,2,5,24)}else{(2,4,1,0,0)});
                    assert_eq!(scored,score_inputs.len());assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(produce,produce,produce));
                    assert_eq!(w.state.objects.contains_key(B39_QUERY_REQUEST_2),produce);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if produce{24}else{u32::MAX})));
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(history_reads,usize::from(recipient));
                    if transfer&&!recipient{
                        assert!(produce&&execs==24);
                        let observed=observed_second.expect("actual verified second request");
                        assert_eq!(observed,match kind{1=>vec![0,0],2=>vec![0,2],3=>vec![2,0],_=>unreachable!()});
                        memories[kind as usize-1]=Some(observed);
                    }
                    println!("B39_ROUNDS partition_study={partition_study} optimized={optimized} partition_A={partition_a} static_baseline={static_baseline} strong={strong} transfer={transfer} recipient={recipient} origin={origin} offset={offset} history_reads={history_reads} axes={axes} dual={dual} generated={generated} search={search} kind={kind} recovery={recovery} fallback={fallback} two={two_round} hard={hard} target={target_j} reverse={reverse} root={rh} blocks={} candidates={candidates:?} residual={residual:?} final_set={final_set:?} second_bucket={second_bucket} tail_bucket={tail_bucket} second_query={second_query:?} requests={requests} scored={scored} filters={filters} trials={trials} execs={execs} setup_A={setup} response_A={response} total_A={fees} replay=true",root.functions[0].blocks.len());
                    }
                }
            }
        }
    }
