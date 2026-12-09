
    // Six-byte expression: existing four-byte descriptor, then one
    // binary operator and one feature. No complete candidate table.
    fn b39_append_expression_interpreter(branching:bool)->Program{
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let mut ins=vec![
            i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),
            i(4,Op::ConstU32(3)),i(5,Op::ConstU32(4)),i(6,Op::ConstU32(5)),i(7,Op::ConstU32(6)),
            i(8,Op::Len(0)),i(9,Op::Sub(8,7)),i(10,Op::Slice(0,7,9)),
            i(11,Op::XorFold(10)),i(12,Op::ByteAt(10,1)),i(13,Op::Sub(9,2)),i(14,Op::ByteAt(10,13)),
            i(15,Op::PackByte(9)),i(16,Op::PackByte(11)),i(17,Op::PackByte(12)),i(18,Op::PackByte(14)),
            i(19,Op::Concat4(15,16,17,18)),
            i(20,Op::ByteAt(0,1)),i(21,Op::ByteAt(0,2)),i(22,Op::ByteAt(0,3)),
            i(23,Op::ByteAt(0,4)),i(24,Op::ByteAt(0,5)),i(25,Op::ByteAt(0,6)),
            i(26,Op::ByteAt(19,20)),i(27,Op::ByteAt(19,21)),i(28,Op::ByteAt(19,25)),
            // Depth is 0,1,2. Compute additive length depth without
            // truncating the intermediate result to one byte.
            i(29,Op::And(23,2)),i(30,Op::Div(23,3)),i(31,Op::Sub(1,29)),i(32,Op::Sub(1,30)),
            i(33,Op::And(9,31)),i(34,Op::Add(9,9)),i(35,Op::And(34,32)),i(36,Op::Add(33,35)),
            i(37,Op::Add(26,27)),i(38,Op::Xor(26,27))];
        let mut blocks=vec![];
        if branching{
            ins.push(i(39,Op::EqU32(22,1)));
            blocks.push(Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Branch{condition:39,if_true:"append".into(),true_args:vec![37,36,28,24],
                    if_false:"append".into(),false_args:vec![38,36,28,24]}});
            blocks.push(Block{id:"append".into(),params:(40..44).map(u).collect(),instructions:vec![
                i(44,Op::Add(40,41)),i(45,Op::Add(44,42)),i(46,Op::Xor(44,42)),
                i(47,Op::ConstU32(0)),i(48,Op::EqU32(43,47))],
                terminator:Terminator::Branch{condition:48,if_true:"done".into(),true_args:vec![45],
                    if_false:"done".into(),false_args:vec![46]}});
            blocks.push(Block{id:"done".into(),params:vec![u(49)],instructions:vec![],terminator:Terminator::Return{value:49}});
        }else{
            ins.extend([i(39,Op::Sub(1,22)),i(40,Op::Sub(22,2)),
                i(41,Op::And(38,39)),i(42,Op::And(37,40)),i(43,Op::Add(41,42)),
                i(44,Op::Add(43,36)),i(45,Op::Add(44,28)),i(46,Op::Xor(44,28)),
                i(47,Op::Sub(1,24)),i(48,Op::Sub(24,2)),i(49,Op::And(46,47)),
                i(50,Op::And(45,48)),i(51,Op::Add(49,50))]);
            blocks.push(Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:51}});
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 append expression interpreter");p
    }

    fn b39_runtime_expression_root(old:&str,mh:&str,vh:&str)->Program{
        let mut p=b39_active_recovery_root(old,mh,mh,vh);
        let blocks=&mut p.functions[0].blocks;
        let start=blocks.iter().position(|q|q.id=="filter_init").unwrap();
        let end=blocks.iter().position(|q|q.id=="verify_loop").unwrap();
        blocks.drain(start..end);
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let ctx=||vec![b(70),b(91),u(71),b(92),u(93)];
        let args=||vec![70,91,71,92,93];
        let screen=||{let mut p=ctx();p.extend([b(90),u(72)]);p};
        let sa=||{let mut a=args();a.extend([90,72]);a};
        blocks.iter_mut().find(|q|q.id=="bind").unwrap().terminator=guard(24,"mut_read",vec![70]);
        blocks.extend([
            block("mut_read",vec![b(70)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"mut_status",vec![70])),
            block("mut_status",vec![b(70),b(2)],vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"mut_init",vec![70,2])),
            block("mut_init",vec![b(70),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(91,Op::Slice(2,11,12)),i(71,Op::ConstU32(0)),i(92,literal(b"")),i(93,Op::ConstU32(0))],
                jump("mut_candidates",args())),
            block("mut_candidates",ctx(),vec![],Terminator::RepeatBounded{limit:8,body:"mut_build".into(),body_args:args(),
                done:"mut_finish".into(),done_args:vec![70,92,93]}),
            block("mut_build",ctx(),vec![
                i(10,Op::ConstU32(4)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                i(13,Op::PackByte(11)),i(14,Op::PackByte(12)),i(15,Op::Concat(13,14)),
                i(90,Op::Concat(91,15)),i(72,Op::ConstU32(0))],jump("mut_screen",sa())),
            block("mut_screen",screen(),vec![],Terminator::RepeatScoped{limit:7,aggregate_limit:56,scope:71,
                body:"mut_eval".into(),body_args:sa(),done:"mut_accept".into(),done_args:{let mut a=args();a.push(90);a}}),
            block("mut_eval",screen(),vec![i(10,Op::JsonIndex(70,72)),i(11,literal(b"input")),i(12,Op::JsonFieldBytes(10,11)),
                i(13,literal(b"output")),i(81,Op::JsonFieldU32(10,13)),i(82,Op::Concat(90,12)),i(60,literal(mh.as_bytes()))],
                y(WorldCall::Exec,vec![60,82],"mut_eval_ok",{let mut a=sa();a.push(81);a})),
            block("mut_eval_ok",{let mut p=screen();p.extend([u(81),b(2)]);p},ok(),
                guard(13,"mut_compare",{let mut a=sa();a.extend([81,2]);a})),
            block("mut_compare",{let mut p=screen();p.extend([u(81),b(2)]);p},vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::EqU32(13,81)),i(15,Op::ConstU32(1)),i(73,Op::Add(72,15))],
                Terminator::Branch{condition:14,if_true:"mut_screen".into(),true_args:vec![70,91,71,92,93,90,73],
                    if_false:"mut_next".into(),false_args:args()}),
            block("mut_accept",{let mut p=ctx();p.push(b(90));p},vec![i(10,Op::ConstU32(1)),i(94,Op::Add(93,10))],
                jump("mut_next",vec![70,91,71,90,94])),
            block("mut_next",ctx(),vec![i(10,Op::ConstU32(1)),i(74,Op::Add(71,10))],
                jump("mut_candidates",vec![70,91,74,92,93])),
            block("mut_finish",vec![b(70),b(92),u(93)],vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(93,10)),i(71,Op::ConstU32(0))],
                guard(11,"verify_loop",vec![70,92,71]))
        ]);
        p.validate().expect("B39 runtime expression recovery");p
    }

    fn b39_append_expression_value(d:&[u8],x:&[u8])->u32{
        assert_eq!(d.len(),6);
        let base=b39_rule_value([d[0],d[1],d[2],d[3]],x);
        let f=[x.len() as u32,x.iter().fold(0u8,|a,b|a^*b) as u32,x[0] as u32,*x.last().unwrap() as u32];
        if d[4]==0{base+f[d[5] as usize]}else{base^f[d[5] as usize]}
    }
