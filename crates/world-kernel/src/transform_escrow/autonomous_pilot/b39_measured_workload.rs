
    const B39_FEE_OBSERVATION:&str="/self/b39-interpret-fee";
    // B39a.5: reuse a real learning feedback fee. No extra diagnostic EXEC.
    // Only the interpreter fee is observed; the compiler allowance and
    // per-call savings model are researcher-provided, not learned costs.
    fn b39_measured_workload_root(mode:u8,ih:&str)->Program{
        assert!(matches!(mode,2|3|4));
        let mut root=b39_workload_root(2,ih);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        if mode==4{
            let decision=blocks.iter_mut().find(|b|b.id=="workload_decision").unwrap();
            decision.instructions.iter_mut().find(|x|x.id==12).unwrap().op=Op::ConstU32(14);
        }
        if mode!=3{root.validate().unwrap();return root;}
        let compare=blocks.iter_mut().find(|b|b.id=="learn_compare_2").unwrap();
        if let Terminator::Branch{if_true,true_args,..}=&mut compare.terminator{
            assert_eq!(if_true,"learn_save");
            *if_true="measure_save".into();true_args.push(2);
        }else{panic!("last actual learning feedback");}
        let decision=blocks.iter_mut().find(|b|b.id=="workload_decision").unwrap();
        decision.instructions=vec![i(10,Op::ConstU32(1)),i(92,Op::ByteAt(2,10)),
            i(11,literal(B39_FEE_OBSERVATION.as_bytes()))];
        decision.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![11],
            next:"measure_status".into(),next_args:vec![80,92]};
        blocks.extend([
            block("measure_save",vec![b(70),u(71),b(80),b(2)],vec![
                i(10,literal(b"gas_charged")),i(11,Op::JsonFieldU32(2,10)),i(12,Op::PackByte(11)),
                i(13,literal(B39_FEE_OBSERVATION.as_bytes())),i(14,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![13,12,14],next:"measure_saved".into(),next_args:vec![70,71,80]}),
            block("measure_saved",vec![b(70),u(71),b(80),b(2)],vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                guard(13,"learn_save",vec![70,71,80])),
            block("measure_status",vec![b(80),u(92),b(2)],vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"measure_size",vec![80,92,2])),
            block("measure_size",vec![b(80),u(92),b(2)],vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(2)),i(12,Op::EqU32(10,11))],
                guard(12,"measure_decide",vec![80,92,2])),
            block("measure_decide",vec![b(80),u(92),b(2)],vec![
                i(10,Op::ConstU32(1)),i(11,Op::ByteAt(2,10)),
                i(12,Op::ConstU32(3)),i(13,Op::ByteAt(80,12)),
                // These frozen two rule families have exactly one XorFold,
                // so estimated specialized fee at the 5-byte learning
                // sample is 6 + 2*depth. Do not present this as measured.
                i(14,Op::Add(13,13)),i(15,Op::ConstU32(6)),i(16,Op::Add(14,15)),
                i(17,Op::Sub(11,16)),i(18,Op::ConstU32(8)),i(19,Op::Add(17,18)),
                // Allowance 550 + 40*depth: prior measured compiler costs
                // rounded upward; +8 is a modeled mean dispatch saving.
                i(20,Op::Add(14,14)),i(21,Op::Add(20,20)),i(22,Op::Add(21,21)),
                i(23,Op::Add(22,22)),i(24,Op::Add(23,21)),i(25,Op::ConstU32(550)),
                i(26,Op::Add(25,24)),i(27,Op::Sub(19,10)),i(28,Op::Add(26,27)),i(29,Op::Div(28,19)),
                i(30,Op::Sub(92,29)),i(31,Op::ConstU32(0x80000000)),i(32,Op::And(30,31)),
                i(33,Op::ConstU32(0)),i(34,Op::EqU32(32,33))],
                Terminator::Branch{condition:34,if_true:"compile".into(),true_args:vec![80],
                    if_false:"interpret".into(),false_args:vec![80]})
        ]);
        root.validate().expect("B39 observation-conditioned compilation");root
    }

    fn b39_measured_threshold(fee:u64,depth:u8)->u64{
        let saving=fee-(6+2*u64::from(depth))+8;
        let allowance=550+40*u64::from(depth);
        (allowance+saving-1)/saving
    }
