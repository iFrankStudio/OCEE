
    // B39f.2d: exact symbolic union. Additive coefficient vectors,
    // XOR parity, and additive length depth; no label-derived equivalence.
    fn b39_union_descriptors()->Vec<[u8;5]>{
        let key=|op:u8,terms:&[u8],depth:u8|{
            let mut c=[0u8;4];
            for &t in terms{if t<4{c[t as usize]+=1;}}
            if op==0{c[0]+=depth;return [0,c[0],c[1],c[2],c[3],0];}
            for n in &mut c{*n%=2;}
            if c.iter().sum::<u8>()<=1{c[0]+=depth;[0,c[0],c[1],c[2],c[3],0]}
            else{[1,c[0],c[1],c[2],c[3],depth]}
        };
        let mut seen=std::collections::BTreeSet::new();let mut rules=vec![];
        for j in b39_canonical_ordinals(){
            let d=b39_ordinal_rule(j);
            assert!(seen.insert(key(d[2],&d[..2],d[3])));
            rules.push([0,d[0],d[1],d[2],d[3]]);
        }
        assert_eq!(rules.len(),29);
        for [op,a,b,c] in b39_extended_descriptors(){
            if seen.insert(key(op,&[a,b,c],0)){rules.push([1,op,a,b,c]);}
        }
        assert_eq!(rules.len(),57);rules
    }

    fn b39_union_value(d:[u8;5],x:&[u8])->u32{
        let rule=[d[1],d[2],d[3],d[4]];
        if d[0]==0{b39_rule_value(rule,x)}else{b39_extended_value(rule,x)}
    }

    fn b39_union_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![
            i(1,literal(b"input")),i(2,Op::JsonFieldBytes(0,1)),
            i(3,literal(b"output")),i(4,Op::JsonFieldU32(0,3)),
            i(5,Op::ConstU32(0)),i(6,Op::Len(2)),i(7,Op::XorFold(2)),
            i(8,Op::ByteAt(2,5)),i(9,Op::ConstU32(1)),i(10,Op::Sub(6,9)),
            i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(0x80000000))];
        let mut next=20u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let f=[6,7,8,11,5];let mut flags=vec![];
        for [tag,a,b,c,d] in b39_union_descriptors(){
            let result=if tag==0{
                let mut v=emit(if c==0{Op::Add(f[a as usize],f[b as usize])}else{Op::Xor(f[a as usize],f[b as usize])});
                for _ in 0..d{v=emit(Op::Add(v,6));}v
            }else{
                let x=emit(if a==0{Op::Add(f[b as usize],f[c as usize])}else{Op::Xor(f[b as usize],f[c as usize])});
                emit(if a==0{Op::Add(x,f[d as usize])}else{Op::Xor(x,f[d as usize])})
            };
            let diff=emit(Op::Xor(result,4));let minus=emit(Op::Sub(diff,9));
            let bit=emit(Op::And(minus,12));flags.push(emit(Op::Div(bit,12)));
        }
        let mut bytes=flags.chunks(8).map(|chunk|{
            let mut acc=*chunk.last().unwrap();
            for &flag in chunk[..chunk.len()-1].iter().rev(){
                let double=emit(Op::Add(acc,acc));acc=emit(Op::Add(double,flag));
            }emit(Op::PackByte(acc))
        }).collect::<Vec<_>>();
        while bytes.len()>1{
            bytes=bytes.chunks(2).map(|p|if p.len()==2{emit(Op::Concat(p[0],p[1]))}else{p[0]}).collect();
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:bytes[0]}}]}]};
        p.validate().expect("B39 union filter");p
    }

    fn b39_union_selector()->Program{
        // Reuse the paid 60-bit counting graph. A legal union mask has
        // its top seven bits cleared; only ordinals 0..56 can survive.
        let mut p=b39_extended_selector();
        let table=b39_union_descriptors().into_iter().flatten().collect::<Vec<_>>();
        let i=|id,op|Instruction{id,op};
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="one").unwrap();
        q.instructions=vec![i(4,literal(&table)),i(5,Op::Add(3,3)),i(6,Op::Add(5,5)),
            i(7,Op::Add(6,3)),i(8,Op::ConstU32(5)),i(9,Op::Slice(4,7,8))];
        q.terminator=Terminator::Return{value:9};
        p.validate().expect("B39 union selector");p
    }

    // The independent interpreter dispatches a tagged descriptor to
    // either of the previously validated dynamic interpreters.
    fn b39_union_interpreter()->Program{
        let i=|id,op|Instruction{id,op};
        let old=b39_rule_interpreter();let extended=b39_extended_interpreter();
        let mut blocks=vec![Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:vec![
            i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ByteAt(0,1)),
            i(4,Op::EqU32(3,1)),i(5,Op::Len(0)),i(6,Op::Sub(5,2)),i(7,Op::Slice(0,2,6))],
            terminator:Terminator::Branch{condition:4,if_true:format!("old_{}",old.functions[0].blocks[0].id),
                true_args:vec![7],if_false:format!("new_{}",extended.functions[0].blocks[0].id),false_args:vec![7]}}];
        for (prefix,p) in [("old_",old),("new_",extended)]{
            let rename=|s:&mut String|*s=format!("{prefix}{s}");
            for mut q in p.functions[0].blocks.clone(){
                rename(&mut q.id);
                match &mut q.terminator{
                    Terminator::Jump{target,..}=>rename(target),
                    Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                    Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                    Terminator::Return{..}=>{},_=>unreachable!()
                }
                blocks.push(q);
            }
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 union interpreter");p
    }
