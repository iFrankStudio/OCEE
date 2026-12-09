
    const B39_DEEP_QUERY:&str="/self/b39-deep-query";

    // Two appended operators, evaluated left to right. Independent
    // branch and mask paths reuse the calibrated base feature decoder.
    fn b39_double_expression_interpreter(branching:bool)->Program{
        let mut p=b39_append_expression_interpreter(branching);
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        q.instructions.iter_mut().find(|i|i.id==7).unwrap().op=Op::ConstU32(8);
        let pos=q.instructions.iter().position(|i|i.id==37).unwrap();
        q.instructions.splice(pos..pos,[
            i(52,Op::ConstU32(6)),i(53,Op::ConstU32(7)),i(54,Op::ByteAt(0,52)),
            i(55,Op::ByteAt(0,53)),i(56,Op::ByteAt(19,55))]);
        if branching{
            match &mut q.terminator{
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([54,56]);false_args.extend([54,56]);},
                _=>unreachable!()
            }
            let q=blocks.iter_mut().find(|q|q.id=="append").unwrap();
            q.params.extend([u(54),u(56)]);
            q.terminator=Terminator::Branch{condition:48,if_true:"append_second".into(),true_args:vec![45,54,56],
                if_false:"append_second".into(),false_args:vec![46,54,56]};
            blocks.push(Block{id:"append_second".into(),params:vec![u(49),u(54),u(56)],instructions:vec![
                i(57,Op::Add(49,56)),i(58,Op::Xor(49,56)),i(59,Op::ConstU32(0)),i(60,Op::EqU32(54,59))],
                terminator:Terminator::Branch{condition:60,if_true:"done".into(),true_args:vec![57],
                    if_false:"done".into(),false_args:vec![58]}});
        }else{
            q.instructions.extend([i(57,Op::Add(51,56)),i(58,Op::Xor(51,56)),
                i(59,Op::Sub(1,54)),i(60,Op::Sub(54,2)),i(61,Op::And(58,59)),
                i(62,Op::And(57,60)),i(63,Op::Add(61,62))]);
            q.terminator=Terminator::Return{value:63};
        }
        p.validate().expect("B39 double append interpreter");p
    }

    fn b39_double_expression_value(d:&[u8],x:&[u8])->u32{
        assert_eq!(d.len(),8);let base=b39_append_expression_value(&d[..6],x);
        let f=[x.len() as u32,x.iter().fold(0u8,|a,b|a^*b) as u32,x[0] as u32,*x.last().unwrap() as u32];
        if d[6]==0{base+f[d[7] as usize]}else{base^f[d[7] as usize]}
    }

    fn b39_second_depth_root(old:&str,mh:&str,vh:&str,dm:&str,dv:&str)->Program{
        let mut p=b39_runtime_expression_root(old,mh,vh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        // Clone only the bounded search and publication subgraphs.
        let names=blocks.iter().filter(|q|q.id.starts_with("mut_")||
            q.id.starts_with("verify_")||matches!(q.id.as_str(),"save"|"save_ok"|"read_rule"|"rule_status"|"produce_init"|"produce_loop"|"produce_call"|"produce_ok"|"done"))
            .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let rename=|s:&mut String|{if names.contains(s){*s=format!("deep_{s}");}};
        let mut deep=blocks.iter().filter(|q|names.contains(&q.id)).cloned().collect::<Vec<_>>();
        for q in &mut deep{
            let original=q.id.clone();rename(&mut q.id);
            for ins in &mut q.instructions{
                if ins.op==literal(mh.as_bytes()){ins.op=literal(dm.as_bytes());}
                if ins.op==literal(vh.as_bytes()){ins.op=literal(dv.as_bytes());}
            }
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,limit,..}=>{
                    rename(body);rename(done);
                    if original=="mut_candidates"{*limit=64;}
                    if original=="verify_loop"{*limit=8;}
                },
                Terminator::RepeatScoped{body,done,limit,aggregate_limit,..}=>{
                    rename(body);rename(done);assert_eq!(original,"mut_screen");*limit=8;*aggregate_limit=512;
                },
                Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{}
            }
            if original=="mut_build"{
                q.instructions=vec![
                    i(10,Op::ConstU32(8)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                    i(13,Op::ConstU32(4)),i(14,Op::Div(11,13)),i(15,Op::Mod(11,13)),
                    i(16,Op::Div(12,13)),i(17,Op::Mod(12,13)),
                    i(18,Op::PackByte(14)),i(19,Op::PackByte(15)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
                    i(22,Op::Concat4(18,19,20,21)),i(90,Op::Concat(91,22)),i(72,Op::ConstU32(0))];
            }
            if original=="mut_eval"{
                assert_eq!(q.instructions[0].op,Op::JsonIndex(70,72));
                q.instructions[0].op=Op::JsonIndex(70,201);
                q.instructions.splice(0..0,[i(200,literal(&[5,7,0,1,2,3,4,6])),i(201,Op::ByteAt(200,72))]);
            }
        }
        // A unique first-depth candidate is verified as before. Multiple
        // candidates are not an excuse to expand. Only zero opens depth two.
        let q=blocks.iter_mut().find(|q|q.id=="mut_finish").unwrap();
        match &mut q.terminator{Terminator::Branch{if_false,false_args,..}=>{*if_false="zero_gate".into();*false_args=vec![70,93];},_=>unreachable!()}
        blocks.extend([
            block("zero_gate",vec![b(70),u(93)],vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(93,10))],
                guard(11,"eighth_prepare",vec![70])),
            block("eighth_prepare",vec![b(70)],vec![
                i(10,Op::ConstU32(2)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),
                i(14,Op::ConstU32(0)),i(15,Op::ByteAt(13,14)),i(84,Op::PackByte(15)),
                i(16,literal(B39_DEEP_QUERY.as_bytes())),i(17,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![16,84,17],"eighth_written",vec![84])),
            block("eighth_written",vec![b(84),b(2)],ok(),guard(13,"eighth_read",vec![84])),
            block("eighth_read",vec![b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"eighth_status",vec![84])),
            block("eighth_status",vec![b(84),b(2)],status(),guard(12,"eighth_bind",vec![84,2])),
            block("eighth_bind",vec![b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(7)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),
                i(23,Op::JsonFieldBytes(21,22)),i(24,Op::EqBytes(23,84))]);x},
                guard(24,"deep_mut_read",vec![70]))
        ]);
        blocks.extend(deep);
        p.validate().expect("B39 bounded second-depth construction");p
    }
