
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
        // The second-round path independently verifies all five labels.
        // Share production and save blocks, keep the original three/four
        // verification branches unchanged.
        let names=["filter_start","filter_header","filter_try","filter_next","filter_bit_start","filter_bit_header",
            "filter_bit_try","filter_bit_next","learn_candidate","learn_sample_0","learn_check_0","learn_compare_0",
            "learn_sample_1","learn_check_1","learn_compare_1","learn_sample_2","learn_check_2","learn_compare_2",
            "learn_sample_3","learn_check_3","learn_compare_3"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("r2_{name}");}};
        let originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for mut q in originals{
            let name=q.id.clone();rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                _=>unreachable!()
            }
            if name=="learn_compare_3"{match &mut q.terminator{Terminator::Branch{if_true,..}=>*if_true="r2_learn_sample_4".into(),_=>unreachable!()}}
            blocks.push(q);
        }
        for name in ["learn_sample_3","learn_check_3","learn_compare_3"]{
            let mut q=blocks.iter().find(|q|q.id==name).unwrap().clone();
            q.id=format!("r2_{}",name.replace("_3","_4"));
            if name=="learn_sample_3"{q.instructions[0].op=Op::ConstU32(4);}
            match &mut q.terminator{
                Terminator::Yield{next,..}=>*next="r2_learn_check_4".into(),
                Terminator::Branch{if_true,..} if name=="learn_check_3"=>*if_true="r2_learn_compare_4".into(),
                _=>{}
            }
            blocks.push(q);
        }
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
        p.validate().expect("B39 two-round query root");p
    }
