
    // Evaluate all 64 ordered two-edit candidates against one observed
    // example. The input contains the actual old descriptor, not a target.
    fn b39_batched_depth_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![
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
            i(41,Op::And(38,39)),i(42,Op::And(37,40)),i(43,Op::Add(41,42)),i(44,Op::Add(43,36)),
            i(45,Op::ConstU32(0x80000000))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[13,14,15,17];let mut first=vec![];
        for o in 0..2{for f in features{first.push(emit(if o==0{Op::Add(44,f)}else{Op::Xor(44,f)}));}}
        let mut bytes=vec![];
        for a in first{
            let mut flags=vec![];
            for o in 0..2{for f in features{
                let value=emit(if o==0{Op::Add(a,f)}else{Op::Xor(a,f)});
                let diff=emit(Op::Xor(value,12));let minus=emit(Op::Sub(diff,2));
                let bit=emit(Op::And(minus,45));flags.push(emit(Op::Div(bit,45)));
            }}
            let mut acc=flags[7];
            for &f in flags[..7].iter().rev(){let double=emit(Op::Add(acc,acc));acc=emit(Op::Add(double,f));}
            bytes.push(emit(Op::PackByte(acc)));
        }
        let lo=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let hi=emit(Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7]));
        let result=emit(Op::Concat(lo,hi));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,terminator:Terminator::Return{value:result}}]}]};
        p.validate().expect("B39 batched depth mask");p
    }

    // Only one set bit permits construction. The ordinal is decoded
    // arithmetically, with no table of complete expression descriptions.
    fn b39_batched_depth_selector()->Program{
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let mut ins=vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(4)),i(4,Op::ConstU32(8)),
            i(5,Op::Slice(0,1,3)),i(6,Op::Slice(0,3,4))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=1;let mut ordinal=1;
        for j in 0..64u32{
            let byte=emit(Op::ConstU32(j/8));let bit=emit(Op::ConstU32(1<<(j%8)));
            let x=emit(Op::ByteAt(6,byte));let masked=emit(Op::And(x,bit));let flag=emit(Op::Div(masked,bit));
            count=emit(Op::Add(count,flag));
            let m=emit(Op::Sub(1,flag));let k=emit(Op::ConstU32(j));
            let selected=emit(Op::And(m,k));ordinal=emit(Op::Add(ordinal,selected));
        }
        let unique=emit(Op::EqU32(count,2));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:ins,
                    terminator:Terminator::Branch{condition:unique,if_true:"one".into(),true_args:vec![5,ordinal],if_false:"none".into(),false_args:vec![]}},
                Block{id:"one".into(),params:vec![b(91),u(71)],instructions:vec![
                    i(10,Op::ConstU32(8)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                    i(13,Op::ConstU32(4)),i(14,Op::Div(11,13)),i(15,Op::Mod(11,13)),
                    i(16,Op::Div(12,13)),i(17,Op::Mod(12,13)),
                    i(18,Op::PackByte(14)),i(19,Op::PackByte(15)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
                    i(22,Op::Concat4(18,19,20,21)),i(90,Op::Concat(91,22))],
                    terminator:Terminator::Return{value:90}},
                Block{id:"none".into(),params:vec![],instructions:vec![i(1,literal(b""))],terminator:Terminator::Return{value:1}}
            ]}]};
        p.validate().expect("B39 batched unique descriptor");p
    }

    fn b39_batched_depth_root(old:&str,mh:&str,vh:&str,bh:&str,sh:&str,dv:&str)->Program{
        let mut p=b39_second_depth_root(old,mh,vh,bh,dv);
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|!q.id.starts_with("deep_mut_")||matches!(q.id.as_str(),"deep_mut_read"|"deep_mut_status"|"deep_mut_init"));
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let ctx=||vec![b(70),b(91),b(80),u(71)];let args=||vec![70,91,80,71];
        let q=blocks.iter_mut().find(|q|q.id=="deep_mut_init").unwrap();
        q.instructions.truncate(4);q.instructions.extend([i(80,literal(&[255u8;8])),i(71,Op::ConstU32(0))]);
        q.terminator=jump("batch_loop",args());
        blocks.extend([
            block("batch_loop",ctx(),vec![],Terminator::RepeatBounded{limit:8,body:"batch_call".into(),body_args:args(),
                done:"batch_select".into(),done_args:vec![70,91,80]}),
            block("batch_call",ctx(),vec![i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(91,10)),i(12,literal(bh.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"batch_ok",args())),
            block("batch_ok",{let mut p=ctx();p.push(b(2));p},ok(),guard(13,"batch_decode",vec![70,91,80,71,2])),
            block("batch_decode",{let mut p=ctx();p.push(b(2));p},vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(85,Op::JsonFieldBytes(11,12)),
                i(13,Op::Len(85)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14))],guard(15,"batch_intersect",vec![70,91,80,71,85])),
            block("batch_intersect",{let mut p=ctx();p.push(b(85));p},{
                let mut x=vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))];let mut packed=vec![];
                for k in 0..8u32{let n=100+5*k;x.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),
                    i(n+2,Op::ByteAt(85,n)),i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);packed.push(n+4);}
                x.extend([i(200,Op::Concat4(packed[0],packed[1],packed[2],packed[3])),
                    i(201,Op::Concat4(packed[4],packed[5],packed[6],packed[7])),i(202,Op::Concat(200,201))]);x
            },jump("batch_loop",vec![70,91,202,72])),
            block("batch_select",vec![b(70),b(91),b(80)],vec![i(10,Op::Concat(91,80)),i(11,literal(sh.as_bytes()))],
                y(WorldCall::Exec,vec![11,10],"batch_select_ok",vec![70])),
            block("batch_select_ok",vec![b(70),b(2)],ok(),guard(13,"batch_select_decode",vec![70,2])),
            block("batch_select_decode",vec![b(70),b(2)],vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(90,Op::JsonFieldBytes(11,12)),
                i(13,Op::Len(90)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14)),i(71,Op::ConstU32(0))],
                guard(15,"deep_verify_loop",vec![70,90,71]))
        ]);
        p.validate().expect("B39 batch depth root");p
    }
