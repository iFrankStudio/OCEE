
    // Evaluate all eight one-edit candidates against one observed label.
    // Candidate descriptors are generated from the observed prior rule inside
    // the VM; the host supplies neither candidates nor a winner.
    fn b39_single_depth_filter()->Program{
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let entry=Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:vec![
            i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),i(4,Op::ConstU32(3)),i(5,Op::ConstU32(4)),
            i(6,Op::Len(0)),i(7,Op::Sub(6,5)),i(8,Op::Slice(0,5,7)),
            i(9,literal(b"input")),i(10,Op::JsonFieldBytes(8,9)),i(11,literal(b"output")),i(12,Op::JsonFieldU32(8,11)),
            i(13,Op::Len(10)),i(14,Op::XorFold(10)),i(15,Op::ByteAt(10,1)),
            i(16,Op::Sub(13,2)),i(17,Op::ByteAt(10,16)),
            i(18,Op::PackByte(13)),i(19,Op::PackByte(14)),i(20,Op::PackByte(15)),i(21,Op::PackByte(17)),
            i(22,Op::Concat4(18,19,20,21)),
            i(23,Op::ByteAt(0,1)),i(24,Op::ByteAt(0,2)),i(25,Op::ByteAt(0,3)),i(26,Op::ByteAt(0,4)),
            i(27,Op::ByteAt(22,23)),i(28,Op::ByteAt(22,24)),
            i(29,Op::And(26,2)),i(30,Op::Div(26,3)),i(31,Op::Sub(1,29)),i(32,Op::Sub(1,30)),
            i(33,Op::And(13,31)),i(34,Op::Add(13,13)),i(35,Op::And(34,32)),i(36,Op::Add(33,35)),
            i(37,Op::Add(27,28)),i(38,Op::Xor(27,28)),i(39,Op::Sub(1,25)),i(40,Op::Sub(25,2)),
            i(41,Op::And(38,39)),i(42,Op::And(37,40)),i(43,Op::Add(41,42)),i(44,Op::Add(43,36))
        ],terminator:Terminator::Jump{target:"candidate_7".into(),args:vec![44,13,14,15,17,12,1]}};
        let params=(50..=56).map(u).collect::<Vec<_>>();
        let context=vec![50,51,52,53,54,55,56];
        let mut blocks=vec![entry];
        for k in (0..8u32).rev(){
            let feature=51+(k%4);let prediction=if k<4{Op::Add(50,feature)}else{Op::Xor(50,feature)};
            let yes=format!("candidate_{k}_yes");let no=format!("candidate_{k}_no");
            let next=if k==0{None}else{Some(format!("candidate_{}",k-1))};
            blocks.push(Block{id:format!("candidate_{k}"),params:params.clone(),instructions:vec![
                i(60,prediction),i(61,Op::EqU32(60,55))],
                terminator:Terminator::Branch{condition:61,if_true:yes.clone(),true_args:context.clone(),
                    if_false:no.clone(),false_args:context.clone()}});
            let mut yes_ins=vec![i(62,Op::Add(56,56)),i(63,Op::ConstU32(1)),i(64,Op::Add(62,63))];
            let yes_term=if let Some(target)=&next{
                Terminator::Jump{target:target.clone(),args:vec![50,51,52,53,54,55,64]}
            }else{
                yes_ins.push(i(65,Op::PackByte(64)));Terminator::Return{value:65}
            };
            blocks.push(Block{id:yes,params:params.clone(),instructions:yes_ins,terminator:yes_term});
            let mut no_ins=vec![i(62,Op::Add(56,56))];
            let no_term=if let Some(target)=&next{
                Terminator::Jump{target:target.clone(),args:vec![50,51,52,53,54,55,62]}
            }else{
                no_ins.push(i(65,Op::PackByte(62)));Terminator::Return{value:65}
            };
            blocks.push(Block{id:no,params:params.clone(),instructions:no_ins,terminator:no_term});
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks}]};
        p.validate().expect("B39 single-depth batch filter");p
    }

    // Replace candidate-by-candidate world calls with one exact eight-bit
    // filter per observed label. The same mask is intersected in the VM.
    fn b39_single_batch_depth_root(old:&str,mh:&str,vh:&str,bh:&str,sh:&str,dv:&str)->Program{
        let mut p=b39_batched_depth_root(old,mh,vh,bh,sh,dv);
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|!matches!(q.id.as_str(),
            "mut_candidates"|"mut_build"|"mut_screen"|"mut_eval"|"mut_eval_ok"|"mut_compare"|"mut_accept"|"mut_next"|"mut_finish"));
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let ctx=||vec![b(70),b(91),b(80),u(71)];
        let args=||vec![70,91,80,71];
        let init=blocks.iter_mut().find(|q|q.id=="mut_init").unwrap();
        init.instructions.truncate(4);
        init.instructions.extend([i(80,literal(&[255u8])),i(71,Op::ConstU32(0))]);
        init.terminator=jump("single_batch_loop",args());
        blocks.extend([
            block("single_batch_loop",ctx(),vec![],Terminator::RepeatBounded{
                limit:7,body:"single_batch_call".into(),body_args:args(),
                done:"mut_finish".into(),done_args:vec![70,91,80]}),
            block("single_batch_call",ctx(),vec![
                i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(91,10)),i(12,literal(mh.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"single_batch_ok",args())),
            block("single_batch_ok",{let mut p=ctx();p.push(b(2));p},ok(),
                guard(13,"single_batch_decode",vec![70,91,80,71,2])),
            block("single_batch_decode",{let mut p=ctx();p.push(b(2));p},vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(85,Op::JsonFieldBytes(11,12)),i(13,Op::Len(85)),i(14,Op::ConstU32(1)),i(15,Op::EqU32(13,14))],
                guard(15,"single_batch_intersect",vec![70,91,80,71,85])),
            block("single_batch_intersect",{let mut p=ctx();p.push(b(85));p},vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(80,10)),i(12,Op::ByteAt(85,10)),
                i(13,Op::And(11,12)),i(14,Op::PackByte(13)),i(15,Op::ConstU32(1)),i(16,Op::Add(71,15))],
                jump("single_batch_loop",vec![70,91,14,16]))
        ]);
        let mut ins=vec![i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ConstU32(4)),i(13,Op::ByteAt(80,10))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=10u32;let mut ordinal=10u32;
        for k in 0..8u32{
            let bit=emit(Op::ConstU32(1<<k));
            let selected=emit(Op::And(13,bit));
            let flag=emit(Op::Div(selected,bit));
            count=emit(Op::Add(count,flag));
            let negative=emit(Op::Sub(10,flag));
            let weight=emit(Op::ConstU32(k));
            let position=emit(Op::And(negative,weight));
            ordinal=emit(Op::Add(ordinal,position));
        }
        let unique=emit(Op::EqU32(count,11));
        let op=emit(Op::Div(ordinal,12));let feature=emit(Op::Mod(ordinal,12));
        let op_byte=emit(Op::PackByte(op));let feature_byte=emit(Op::PackByte(feature));
        let pair=emit(Op::Concat(op_byte,feature_byte));let descriptor=emit(Op::Concat(91,pair));
        let zero=emit(Op::ConstU32(0));
        blocks.push(block("mut_finish",vec![b(70),b(91),b(80)],ins,
            Terminator::Branch{condition:unique,if_true:"verify_loop".into(),true_args:vec![70,descriptor,zero],
                if_false:"zero_gate".into(),false_args:vec![70,count]}));
        p.validate().expect("B39 single and double batch depth root");p
    }
