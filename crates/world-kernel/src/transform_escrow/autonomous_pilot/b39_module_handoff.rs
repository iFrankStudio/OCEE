
    // B39f.2c: two bounded modules within one simulated individual.
    // The first module saves only an untrusted candidate, never a rule.
    fn b39_handoff_learning_root(ih:&str,fh:&str,dh:&str,next:&str)->Program{
        let mut p=b39_falsification_root(false,ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let q=blocks.iter_mut().find(|q|matches!(&q.terminator,Terminator::Yield{call:WorldCall::Write,..})&&
            q.instructions.iter().any(|ins|ins.op==literal(B39_RULE.as_bytes()))).expect("five-label publication edge");
        let literal_ins=q.instructions.iter_mut().find(|ins|ins.op==literal(B39_RULE.as_bytes())).unwrap();
        literal_ins.op=literal(B39_OLD_CANDIDATE.as_bytes());
        match &mut q.terminator{Terminator::Yield{next,next_args,..}=>{*next="handoff_check".into();assert!(next_args.is_empty());},_=>unreachable!()}
        blocks.extend([
            Block{id:"handoff_check".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"handoff_activate".into(),true_args:vec![],if_false:"handoff_stop".into(),false_args:vec![]}},
            Block{id:"handoff_activate".into(),params:vec![],instructions:vec![
                i(10,literal(b"/self/active")),i(11,literal(next.as_bytes())),i(12,Op::ConstU32(0))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"handoff_failed".into(),next_args:vec![]}},
            // A successful switch invalidates this continuation in the kernel.
            // Reaching this feedback block means the switch did not occur.
            Block{id:"handoff_failed".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Jump{target:"handoff_stop".into(),args:vec![]}},
            Block{id:"handoff_stop".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Return{value:10}}
        ]);
        let mut live=std::collections::BTreeSet::new();let mut todo=vec![blocks[0].id.clone()];
        while let Some(name)=todo.pop(){
            if !live.insert(name.clone()){continue;}
            let q=blocks.iter().find(|q|q.id==name).expect("handoff edge");
            match &q.terminator{
                Terminator::Jump{target,..}=>todo.push(target.clone()),
                Terminator::Branch{if_true,if_false,..}=>todo.extend([if_true.clone(),if_false.clone()]),
                Terminator::RepeatBounded{body,done,..}=>todo.extend([body.clone(),done.clone()]),
                Terminator::Yield{next,..}=>todo.push(next.clone()),
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        blocks.retain(|q|live.contains(&q.id));
        p.validate().expect("B39 candidate handoff root");p
    }

    // Stage two creates the sixth label request itself. The old candidate
    // is checked against the actual new label before either publication path.
    fn b39_handoff_recovery_root(old:&str,fh:&str,sh:&str,ih:&str)->Program{
        let mut p=b39_active_recovery_root(old,fh,sh,ih);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let q=blocks.iter_mut().find(|q|q.id=="six_status").unwrap();
        q.terminator=guard(12,"six_prepare",vec![90,2]);
        blocks.extend([
            block("six_prepare",vec![b(90),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(4)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(83,Op::JsonFieldBytes(21,22)),
                i(23,Op::Len(83)),i(24,Op::ConstU32(2)),i(25,Op::EqU32(23,24))]);x},
                guard(25,"six_request",vec![90,83])),
            block("six_request",vec![b(90),b(83)],vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ByteAt(83,10)),i(13,Op::ByteAt(83,11)),
                i(14,Op::PackByte(13)),i(15,Op::PackByte(12)),i(84,Op::Concat(14,15)),i(16,literal(B39_CHALLENGE.as_bytes())),
                i(17,Op::ConstU32(u32::MAX))],y(WorldCall::Write,vec![16,84,17],"six_written",vec![90,84])),
            block("six_written",vec![b(90),b(84),b(2)],ok(),guard(13,"six_read",vec![90,84])),
            block("six_read",vec![b(90),b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"six_read_status",vec![90,84])),
            block("six_read_status",vec![b(90),b(84),b(2)],status(),guard(12,"six_bind",vec![90,84,2])),
            block("six_bind",vec![b(90),b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(5)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(83,Op::JsonFieldBytes(21,22)),
                i(23,Op::EqBytes(83,84))]);x},guard(23,"old_trial",vec![90,2]))
        ]);
        let q=blocks.iter_mut().find(|q|q.id=="old_trial").unwrap();
        q.terminator=y(WorldCall::Exec,vec![60,82],"old_ok",vec![90,83,81]);
        let q=blocks.iter_mut().find(|q|q.id=="old_ok").unwrap();
        q.params.insert(0,b(90));q.terminator=guard(13,"old_compare",vec![90,83,81,2]);
        let q=blocks.iter_mut().find(|q|q.id=="old_compare").unwrap();
        q.params.insert(0,b(90));q.terminator=Terminator::Branch{condition:14,if_true:"valid_save".into(),true_args:vec![90],
            if_false:"query".into(),false_args:vec![83]};
        // Reuse the publication and production graph for the valid old rule,
        // with its original interpreter and a separate record key.
        let names=["save","save_ok","read_rule","rule_status","produce_init","produce_loop","produce_call","produce_ok","done"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("valid_{name}");}};
        let mut originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for q in &mut originals{
            rename(&mut q.id);
            for ins in &mut q.instructions{
                if ins.op==literal(B39_EXPANDED_RULE.as_bytes()){ins.op=literal(B39_RULE.as_bytes());}
                if ins.op==literal(ih.as_bytes()){ins.op=literal(old.as_bytes());}
            }
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        blocks.extend(originals);
        blocks.retain(|q|q.id!="unchanged");
        p.validate().expect("B39 challenge and recovery module");p
    }
