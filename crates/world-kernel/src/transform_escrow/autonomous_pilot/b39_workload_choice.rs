
    const B39_WORKLOAD:&str="/self/b39-workload";
    // B39a.4: same label-driven learner, both representations, and a
    // measured-history-derived but researcher-frozen admission threshold.
    // Two ordinary paid reads of the unchanged one-byte workload record:
    // before representation choice, and before the common execution loop.
    fn b39_workload_root(mode:u8,ih:&str)->Program{
        assert!(mode<=2);
        let mut root=b39_learning_root(false,ih);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let choose=|condition|Terminator::Branch{condition,if_true:"compile".into(),true_args:vec![80],
            if_false:"interpret".into(),false_args:vec![80]};
        let status=||vec![i(1,Op::ConstU32(0)),i(3,Op::ByteAt(2,1)),i(4,Op::EqU32(1,3))];
        let load=blocks.iter_mut().find(|b|b.id=="rule_load").unwrap();
        load.instructions.retain(|x|x.id!=12);
        load.instructions.push(i(10_000,literal(B39_WORKLOAD.as_bytes())));
        load.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10_000],
            next:"workload_decision_status".into(),next_args:vec![80]};
        for name in ["interpret","compiled_load"]{
            let blk=blocks.iter_mut().find(|b|b.id==name).unwrap();
            blk.terminator=jump("workload_begin",vec![60,80,90]);
        }
        let names=["reuse","sample","prefix","invoke","invoked","advance"];
        let slots=blocks.iter().filter(|b|names.contains(&b.id.as_str()))
            .map(|b|(b.id.clone(),if b.params.last().is_some_and(|p|p.id==2){b.params.len()-1}else{b.params.len()}))
            .collect::<std::collections::BTreeMap<_,_>>();
        for blk in blocks.iter_mut().filter(|b|names.contains(&b.id.as_str())){
            blk.params.insert(slots[&blk.id],u(92));
            let forward=|target:&str,args:&mut Vec<u32>|{
                if let Some(&slot)=slots.get(target){assert!(slot<=args.len());args.insert(slot,92);}
            };
            match &mut blk.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    forward(body,body_args);forward(done,done_args);},
                _=>panic!("workload propagation")
            }
        }
        let sample=blocks.iter_mut().find(|b|b.id=="sample").unwrap();
        let mut generate=sample.clone();generate.id="workload_generate".into();
        generate.instructions.retain(|x|x.id!=17);
        generate.instructions.extend([i(17,Op::Len(80)),i(18,Op::ConstU32(0)),i(19,Op::EqU32(17,18))]);
        if let Terminator::Branch{condition,..}=&mut generate.terminator{*condition=19;}
        else{panic!("representation call gate");}
        sample.instructions=vec![i(10,Op::EqU32(90,92))];
        sample.terminator=Terminator::Branch{condition:10,if_true:"done".into(),true_args:vec![90],
            if_false:"workload_generate".into(),false_args:vec![60,80,90,92]};
        let ctx=||vec![b(60),b(80),u(90)];
        let fb=||vec![b(60),b(80),u(90),b(2)];
        blocks.extend([
            generate,
            block("workload_decision_status",vec![b(80),b(2)],status(),guard(4,"workload_decision_size",vec![80,2])),
            block("workload_decision_size",vec![b(80),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2)),i(12,Op::EqU32(10,11))],
                guard(12,"workload_decision",vec![80,2])),
            block("workload_decision",vec![b(80),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ByteAt(2,10)),
                i(12,Op::ConstU32(16)),i(13,Op::Sub(11,12)),i(14,Op::ConstU32(0x80000000)),
                i(15,Op::And(13,14)),i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16)),i(18,Op::ConstBool(mode==2))],
                Terminator::Branch{condition:18,if_true:"workload_adaptive".into(),true_args:vec![80,17],
                    if_false:"workload_fixed".into(),false_args:vec![80]}),
            block("workload_adaptive",vec![b(80),Param{id:17,ty:Type::Bool}],vec![],choose(17)),
            block("workload_fixed",vec![b(80)],vec![i(17,Op::ConstBool(mode==1))],choose(17)),
            block("workload_begin",ctx(),vec![i(10,literal(B39_WORKLOAD.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"workload_status".into(),next_args:vec![60,80,90]}),
            block("workload_status",fb(),status(),guard(4,"workload_size",vec![60,80,90,2])),
            block("workload_size",fb(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2)),i(12,Op::EqU32(10,11))],
                guard(12,"workload_load",vec![60,80,90,2])),
            block("workload_load",fb(),vec![i(10,Op::ConstU32(1)),i(92,Op::ByteAt(2,10))],
                jump("reuse",vec![60,80,90,92]))
        ]);
        root.validate().expect("B39 workload-conditioned compilation");root
    }
