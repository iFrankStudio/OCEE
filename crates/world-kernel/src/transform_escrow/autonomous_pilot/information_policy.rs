
    fn blind_binary_root()->Program{
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];
        f.blocks.retain(|b|!b.id.starts_with("summary_"));
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="chain_read".into();}
        else{panic!("bounded production");}
        p.validate().expect("fixed blind binary production");p
    }

    // Same paid first two samples in all three arms. The adaptive arm
    // subsequently buys information only if both observed decisions declined.
    // No tape label or future prices are read by this program.
    fn sampled_information_root(mode:u32)->Program{
        assert!((27..=29).contains(&mode));
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="sample_gate".into();}
        else{panic!("summary dispatch");}
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="sample_record".into();}
        else{panic!("decline receipt");}
        f.blocks.extend([
            Block{id:"sample_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"sample_tail".into(),false_args:vec![90]}},
            Block{id:"sample_tail".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(2)),i(11,Op::Div(91,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,
                    if_true:if mode==28{"summary_read".into()}else{"chain_read".into()},
                    true_args:vec![90],if_false:if mode==27{"chain_read".into()}else{"summary_read".into()},
                    false_args:vec![90]}},
            Block{id:"sample_record".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(1)),i(92,Op::Add(91,10))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstU32(0)));}
            else{b.params.insert(0,Param{id:91,ty:Type::U32});}
            let count=if b.id=="sample_record"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,count);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("sampled information policy");p
    }

    // Reversible latest-receipt policy. A paid decline marks an observed
    // unprofitable opportunity; a paid production receipt below 200A
    // also marks a low-return opportunity. Only uncertain slots update.
    // The fixed controls have exactly the same state and receipt handling.
    fn rolling_information_root(mode:u32)->Program{
        assert!((30..=32).contains(&mode));
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut receipt=ctx.clone();receipt.push(Param{id:11,ty:Type::U32});
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="rolling_gate".into();}
        else{panic!("summary dispatch");}
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="rolling_decline".into();}
        else{panic!("decline receipt");}
        let d=f.blocks.iter_mut().find(|b|b.id=="chain_credit").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut d.terminator{
            *if_false="rolling_receipt".into();*false_args=vec![90,11];
        }else{panic!("credit receipt");}
        f.blocks.extend([
            Block{id:"rolling_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"rolling_choose".into(),false_args:vec![90]}},
            Block{id:"rolling_choose".into(),params:ctx.clone(),instructions:vec![],
                terminator:Terminator::Branch{condition:91,
                    if_true:if mode==31{"chain_read".into()}else{"summary_read".into()},
                    true_args:vec![90],if_false:if mode==32{"summary_read".into()}else{"chain_read".into()},
                    false_args:vec![90]}},
            Block{id:"rolling_receipt".into(),params:receipt.clone(),instructions:vec![
                i(10,Op::ConstU32(3)),i(12,Op::Mod(90,10)),i(13,Op::ConstU32(1)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"rolling_classify".into(),true_args:vec![90,11],
                    if_false:"chain_advance".into(),false_args:vec![90]}},
            Block{id:"rolling_classify".into(),params:receipt,instructions:vec![
                i(10,Op::ConstU32(200)),i(12,Op::Div(11,10)),i(13,Op::ConstU32(0)),i(92,Op::EqU32(12,13))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}},
            Block{id:"rolling_decline".into(),params:ctx,instructions:vec![i(92,Op::ConstBool(true))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstBool(false)));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bool});}
            let state=if matches!(b.id.as_str(),"rolling_classify"|"rolling_decline"){92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,state);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("reversible receipt-driven information policy");p
    }

    // Exhaustive fixed schedules, NOT a deployable oracle. The auditor
    // may select the best observed schedule after all runs finish.
    fn information_schedule_root(mask:u32)->Program{
        assert!(mask<16);
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="schedule_gate_0".into();}
        else{panic!("summary dispatch");}
        for j in 0..4{
            let target=if mask&(1<<j)!=0{"summary_read"}else{"chain_read"};
            let next=if j==3{"failed".into()}else{format!("schedule_gate_{}",j+1)};
            f.blocks.push(Block{id:format!("schedule_gate_{j}"),params:ctx.clone(),
                instructions:vec![i(10,Op::ConstU32(1+3*j)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:target.into(),true_args:vec![90],
                    if_false:next,false_args:vec![90]}});
        }
        p.validate().expect("typed fixed information schedule");p
    }

    fn sustained_service_root(selective:bool)->Program{
        let mut p=if selective{efficient_value_tail(0)}else{blind_binary_root()};
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=24;}
        else{panic!("service bound");}
        if selective{
            let read=f.blocks.iter_mut().find(|b|b.id=="summary_read").unwrap();
            read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))];
            read.terminator=Terminator::Branch{condition:13,if_true:"summary_read_digit".into(),true_args:vec![90],
                if_false:"summary_read_ten".into(),false_args:vec![90]};
            let read=f.blocks.iter_mut().find(|b|b.id=="summary_read_ten").unwrap();
            read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::Div(90,10)),i(12,Op::Mod(90,10)),
                i(13,Op::ConstU32(48)),i(14,Op::Add(11,13)),i(15,Op::PackByte(14)),i(16,Op::Add(12,13)),
                i(17,Op::PackByte(16)),i(18,literal(b"/sys/transform-summary/")),i(19,Op::Concat(18,15)),i(20,Op::Concat(19,17))];
            if let Terminator::Yield{args,..}=&mut read.terminator{*args=vec![20];}else{panic!("summary yield");}
        }
        p.validate().expect("bounded sustained service");p
    }

    // A four-byte local memory indexed by the opportunity's phase.
    // First cycle samples; second cycle reuses successful decline receipts.
    // Controls pay identical sample and memory costs, differing only in
    // the second-cycle decision targets.
    fn service_phase_memory_root(mode:u32)->Program{
        assert!((51..=53).contains(&mode));
        let mut p=sustained_service_root(true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let b=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="phase_gate".into();}
        else{panic!("dispatch");}
        let b=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="phase_record".into();}
        else{panic!("receipt");}
        f.blocks.extend([
            Block{id:"phase_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(12)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"phase_recall".into(),false_args:vec![90]}},
            Block{id:"phase_recall".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(3)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(4)),i(13,Op::Mod(11,12)),
                i(14,Op::ByteAt(91,13)),i(15,Op::ConstU32(1)),i(16,Op::EqU32(14,15))],
                terminator:Terminator::Branch{condition:16,
                    if_true:if mode==51{"chain_read".into()}else{"summary_read".into()},true_args:vec![90],
                    if_false:if mode==52{"summary_read".into()}else{"chain_read".into()},false_args:vec![90]}},
            Block{id:"phase_record".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(3)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(4)),i(13,Op::Mod(11,12)),
                i(14,Op::ConstU32(1)),i(92,Op::ReplaceByte(91,13,14))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,literal(&[0;4])));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bytes});}
            let memory=if b.id=="phase_record"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,memory);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("typed service phase memory");p
    }

    #[test]
    fn s29_service_phase_memory_causal_native(){
        // Same active root, no difference in initial setup or prefix.
        // 53 identity; 54 erase; 55 invert, at one trusted test boundary.
        run_earned_code_replacement_cells(53..56,&[650],true);
    }

    #[test]
    fn s29_service_phase_transfer_native(){
        run_earned_code_replacement_cells(49..54,&[650],true);
    }

    #[test]
    fn s29_sustained_service_native(){
        // Old cap remains rejected, new trusted constructor bounded.
        let cfg=Config{seed:129,..Config::default()};
        let tasks=(0..24u8).map(|j|(TransformTask{task_id:char::from(b'a'+j).to_string(),examples:vec![],
            held_out_input:vec![7]},250)).collect::<Vec<_>>();
        assert!(World::with_long_summarized_transform_sequence(cfg.clone(),tasks.clone(),8192,2).is_err());
        assert!(World::with_sustained_summarized_transform_sequence(cfg.clone(),tasks.clone(),8193,2).is_err());
        assert!(World::with_sustained_summarized_transform_sequence(cfg.clone(),tasks.clone(),5999,2).is_err());
        let mut duplicate=tasks.clone();duplicate[23]=duplicate[0].clone();
        assert!(World::with_sustained_summarized_transform_sequence(cfg,duplicate,8192,2).is_err());
        run_earned_code_replacement_first([49,50],&[650]);
    }

    #[test]
    fn s29_information_schedule_envelope_native(){
        // Six tapes x two fees x one first receipt x 17 arms.
        // Include compact fixed blind root as a separate lifecycle anchor.
        run_earned_code_replacement_first(std::iter::once(25).chain(33..49),&[650]);
    }

    #[test]
    fn s29_rolling_information_native(){
        run_earned_code_replacement([25,26,30,31,32]);
    }

    #[test]
    fn s29_sampled_information_transfer_native(){
        run_earned_code_replacement([25,26,27,28,29]);
    }

    #[test]
    fn s29_information_value_crossover_native(){
        // Fixed policies only: establish an actual environmental crossover
        // before asking the organism to learn which action is valuable.
        run_earned_code_replacement([25,26]);
    }

    #[test]
    fn s29_fixed_binary_dominance_native(){
        // Strong fixed-policy baseline, no policy record or switching.
        // Same actual task tapes and fixed resource budget.
        run_earned_code_replacement([1,24]);
    }

    #[test]
    fn s29_shared_policy_value_native(){
        run_earned_code_replacement([1,22,23]);
    }

    #[test]
    fn s29_local_policy_value_native(){
        run_earned_code_replacement([1,20,21]);
    }
