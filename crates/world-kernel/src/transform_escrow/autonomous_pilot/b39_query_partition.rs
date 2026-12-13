
    // B39d.8: exact largest prediction bucket over live ordinal bits.
    // Input: three seven-byte masks followed by a nonempty query <=255 bytes.
    // No target label, candidate winner, or host-derived partition is supplied.
    fn b39_partition_tool()->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let ctx=||vec![b(0),b(1),b(2),u(3),u(4),b(5)];
        let args=||vec![0,1,2,3,4,5];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![
                block("entry",vec![b(0)],vec![i(10,Op::ConstU32(21)),i(11,Op::Len(0)),
                    i(12,Op::Sub(11,10)),i(13,Op::ConstU32(0xffffff00)),i(14,Op::And(12,13)),
                    i(15,Op::ConstU32(0)),i(16,Op::EqU32(14,15))],
                    Terminator::Branch{condition:16,if_true:"init".into(),true_args:vec![0,12],
                        if_false:"invalid".into(),false_args:vec![]}),
                block("invalid",vec![],vec![i(10,literal(b"")),i(11,Op::ConstU32(0)),i(12,Op::ByteAt(10,11))],
                    Terminator::Return{value:12}),
                block("init",vec![b(0),u(12)],vec![
                    i(10,Op::ConstU32(21)),i(11,Op::Slice(0,10,12)),i(3,Op::ConstU32(0)),
                    i(13,Op::XorFold(11)),i(14,Op::ByteAt(11,3)),
                    i(15,Op::PackByte(12)),i(16,Op::PackByte(13)),i(17,Op::PackByte(14)),
                    i(18,Op::Concat(15,16)),i(1,Op::Concat(18,17)),
                    // Upper bound 2*(length+xor+first)+2*length <=2040.
                    i(19,Op::Add(12,13)),i(20,Op::Add(19,14)),i(21,Op::Add(20,20)),
                    i(22,Op::Add(21,12)),i(23,Op::Add(22,12)),i(24,Op::ConstU32(1)),i(25,Op::Add(23,24)),
                    i(26,literal(&vec![0u8;2048])),i(2,Op::Slice(26,3,25)),
                    i(4,Op::ConstU32(0)),i(5,literal(&[1,2,4,8,16,32,64,128]))],
                    jump("scan",args())),
                block("scan",ctx(),vec![],Terminator::RepeatBounded{limit:54,body:"member".into(),
                    body_args:args(),done:"done".into(),done_args:vec![4]}),
                block("member",ctx(),vec![i(10,Op::ConstU32(8)),i(11,Op::Div(3,10)),i(12,Op::Mod(3,10)),
                    i(13,Op::ByteAt(5,12)),i(14,Op::ConstU32(7)),i(15,Op::Add(11,14)),i(16,Op::Add(15,14)),
                    i(17,Op::ByteAt(0,11)),i(18,Op::ByteAt(0,15)),i(19,Op::ByteAt(0,16)),
                    i(20,Op::And(17,18)),i(21,Op::And(20,19)),i(22,Op::And(21,13)),
                    i(23,Op::ConstU32(0)),i(24,Op::EqU32(22,23))],
                    Terminator::Branch{condition:24,if_true:"advance".into(),true_args:args(),
                        if_false:"predict".into(),false_args:args()}),
                block("predict",ctx(),vec![
                    i(10,Op::ConstU32(3)),i(11,Op::ConstU32(9)),i(12,Op::ConstU32(2)),i(13,Op::ConstU32(18)),
                    i(14,Op::ConstU32(0)),i(15,Op::ConstU32(1)),i(16,Op::ConstU32(u32::MAX)),
                    i(17,Op::Mod(3,10)),i(18,Op::Div(3,10)),i(19,Op::Mod(18,10)),
                    i(20,Op::Div(3,11)),i(21,Op::Mod(20,12)),i(22,Op::Div(3,13)),
                    i(23,Op::ByteAt(1,17)),i(24,Op::ByteAt(1,19)),i(25,Op::ByteAt(1,14)),
                    i(26,Op::Add(23,24)),i(27,Op::Xor(23,24)),i(28,Op::Sub(14,21)),
                    i(29,Op::Xor(28,16)),i(30,Op::And(26,29)),i(31,Op::And(27,28)),i(32,Op::Add(30,31)),
                    i(33,Op::And(22,15)),i(34,Op::Div(22,12)),i(35,Op::Sub(14,33)),i(36,Op::Sub(14,34)),
                    i(37,Op::Add(25,25)),i(38,Op::And(25,35)),i(39,Op::And(37,36)),
                    i(40,Op::Add(32,38)),i(41,Op::Add(40,39)),
                    i(42,Op::ByteAt(2,41)),i(43,Op::Add(42,15)),i(44,Op::ReplaceByte(2,41,43)),
                    // Counts <=54: the high bit of max-count identifies an increase.
                    i(45,Op::Sub(4,43)),i(46,Op::ConstU32(0x80000000)),i(47,Op::And(45,46)),
                    i(48,Op::EqU32(47,14))],
                    Terminator::Branch{condition:48,if_true:"advance".into(),true_args:vec![0,1,44,3,4,5],
                        if_false:"advance".into(),false_args:vec![0,1,44,3,43,5]}),
                block("advance",ctx(),vec![i(10,Op::ConstU32(1)),i(11,Op::Add(3,10))],
                    jump("scan",vec![0,1,2,11,4,5])),
                block("done",vec![u(4)],vec![],Terminator::Return{value:4})
            ]}]};
        p.validate().expect("B39 exact partition counter");p
    }

    fn b39_query_minimax_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_partition_boundary_root(1,ih,fh,dh);
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="query_select").unwrap();
        q.instructions.truncate(4);
        q.instructions.extend([Instruction{id:14,op:Op::Sub(13,82)},
            Instruction{id:15,op:Op::ConstU32(0x80000000)},Instruction{id:16,op:Op::And(14,15)},
            Instruction{id:17,op:Op::ConstU32(0)},Instruction{id:18,op:Op::EqU32(16,17)}]);
        // Prefer first on equality, second only if its worst bucket is smaller.
        q.terminator=Terminator::Branch{condition:18,if_true:"query_request".into(),true_args:vec![70,100,101,102,80],
            if_false:"query_request".into(),false_args:vec![70,100,101,102,81]};
        p.validate().expect("B39 minimax query choice");p
    }

    // A sufficient, not claimed complete, equivalence normal form:
    // addition becomes coefficients of (length,xor-fold,first-byte);
    // self-XOR is zero; distinct XOR operands are sorted.
    fn b39_rule_normal_form(j:usize)->[u8;4]{
        let [a,b,op,d]=b39_ordinal_rule(j);
        if op==0||a==b{
            let mut out=[0,d,0,0];
            if op==0{out[1+a as usize]+=1;out[1+b as usize]+=1;}
            out
        }else{[1,a.min(b),a.max(b),d]}
    }

    fn b39_canonical_ordinals()->Vec<usize>{
        let mut seen=std::collections::BTreeSet::new();
        (0..54).filter(|&j|seen.insert(b39_rule_normal_form(j))).collect()
    }

    // B39d.9: count only the first ordinal of each proven equivalent
    // class. Contract: all three masks come from exact B39 label filters;
    // equivalent members therefore have identical live status.
    fn b39_canonical_partition_tool()->Program{
        let mut p=b39_partition_tool();
        let reps=b39_canonical_ordinals();assert_eq!(reps.len(),29);
        let mut canonical=[0u8;7];for j in reps{canonical[j/8]|=1<<(j%8);}
        let blocks=&mut p.functions[0].blocks;
        let init=blocks.iter_mut().find(|b|b.id=="init").unwrap();
        let i=|id,op|Instruction{id,op};
        // Pre-intersect the exact sample masks with the representative
        // mask once; the hot scan then reads only one live byte.
        init.instructions.push(i(60,literal(&canonical)));
        let mut bytes=vec![];
        for k in 0..7u32{
            let n=100+9*k;
            init.instructions.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ConstU32(k+7)),
                i(n+2,Op::ConstU32(k+14)),i(n+3,Op::ByteAt(0,n)),i(n+4,Op::ByteAt(0,n+1)),
                i(n+5,Op::ByteAt(0,n+2)),i(n+6,Op::And(n+3,n+4)),i(n+7,Op::And(n+6,n+5)),
                i(n+8,Op::ByteAt(60,n))]);
            let id=200+2*k;init.instructions.push(i(id,Op::And(n+7,n+8)));
            init.instructions.push(i(id+1,Op::PackByte(id)));bytes.push(id+1);
        }
        let mut n=250u32;
        while bytes.len()>1{bytes=bytes.chunks(2).map(|pair|if pair.len()==2{
            let id=n;n+=1;init.instructions.push(i(id,Op::Concat(pair[0],pair[1])));id
        }else{pair[0]}).collect();}
        match &mut init.terminator{Terminator::Jump{args,..}=>args[0]=bytes[0],_=>unreachable!()}
        let member=blocks.iter_mut().find(|b|b.id=="member").unwrap();
        member.instructions=vec![i(10,Op::ConstU32(8)),i(11,Op::Div(3,10)),i(12,Op::Mod(3,10)),
            i(13,Op::ByteAt(5,12)),i(17,Op::ByteAt(0,11)),i(22,Op::And(17,13)),
            i(23,Op::ConstU32(0)),i(24,Op::EqU32(22,23))];
        p.validate().expect("B39 canonical partition counter");p
    }

    // B39e.10a: same histogram, but visit only canonical representatives
    // instead of scanning 25 positions known to be zero after intersection.
    fn b39_sparse_partition_tool()->Program{
        let mut p=b39_canonical_partition_tool();
        let reps=b39_canonical_ordinals().into_iter().map(|j|j as u8).collect::<Vec<_>>();
        assert_eq!(reps.len(),29);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.push(i(6,literal(&reps)));
        match &mut init.terminator{Terminator::Jump{args,..}=>args.push(6),_=>unreachable!()}
        for name in ["scan","member","predict","advance"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.params.push(b(6));
            match &mut q.terminator{
                Terminator::RepeatBounded{limit,body_args,..}=>{*limit=29;body_args.push(6);},
                Terminator::Jump{args,..}=>args.push(6),
                Terminator::Branch{true_args,false_args,..}=>{true_args.push(6);false_args.push(6);},
                _=>unreachable!()
            }
        }
        let member=blocks.iter_mut().find(|q|q.id=="member").unwrap();
        member.instructions.insert(0,i(50,Op::ByteAt(6,3)));
        for op in &mut member.instructions{
            match &mut op.op{Op::Div(a,_)|Op::Mod(a,_) if *a==3=>*a=50,_=>{}}
        }
        match &mut member.terminator{
            Terminator::Branch{if_false,false_args,..}=>{assert_eq!(if_false,"predict");false_args.push(50);},
            _=>unreachable!()
        }
        let predict=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        predict.params.push(Param{id:50,ty:Type::U32});
        for op in &mut predict.instructions{
            match &mut op.op{Op::Div(a,_)|Op::Mod(a,_) if *a==3=>*a=50,_=>{}}
        }
        p.validate().expect("B39 sparse canonical partition");p
    }

    // B39f.3m: precompute only static representative membership metadata.
    // Runtime masks, query features, predictions, and histogram remain exact.
    // Dead representatives no longer decode their ordinal or divide/mod by 8.
    fn b39_indexed_partition_tool()->Program{
        let mut p=b39_sparse_partition_tool();
        let reps=b39_canonical_ordinals();
        let bits=reps.iter().map(|j|1u8<<(j%8)).collect::<Vec<_>>();
        let offsets=reps.iter().map(|j|(j/8) as u8).collect::<Vec<_>>();
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let blocks=&mut p.functions[0].blocks;
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.iter_mut().find(|i|i.id==5).unwrap().op=literal(&bits);
        init.instructions.push(i(7,literal(&offsets)));
        match &mut init.terminator{Terminator::Jump{args,..}=>args.push(7),_=>unreachable!()}
        for name in ["scan","member","predict","advance"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            if name=="predict"{q.params.retain(|p|p.id!=50);}
            q.params.push(b(7));
            match &mut q.terminator{
                Terminator::RepeatBounded{body_args,..}=>body_args.push(7),
                Terminator::Jump{args,..}=>args.push(7),
                Terminator::Branch{true_args,false_args,..}=>{
                    if name=="member"{assert_eq!(false_args.pop(),Some(50));}
                    true_args.push(7);false_args.push(7);
                },
                _=>unreachable!()
            }
        }
        let member=blocks.iter_mut().find(|q|q.id=="member").unwrap();
        member.instructions=vec![i(11,Op::ByteAt(7,3)),i(13,Op::ByteAt(5,3)),
            i(17,Op::ByteAt(0,11)),i(22,Op::And(17,13)),
            i(23,Op::ConstU32(0)),i(24,Op::EqU32(22,23))];
        let predict=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        predict.instructions.insert(0,i(50,Op::ByteAt(6,3)));
        p.validate().expect("B39 indexed canonical partition");p
    }

    // B39f.4g: compact exact histogram allocation. Build zero storage
    // from a 32-byte literal by doubling only until its dynamic upper
    // bound is covered. Small real probes need small histograms. No
    // prediction, candidate choice or bound is precomputed from labels.
    fn b39_growing_partition_tool()->Program{
        let mut p=b39_indexed_partition_tool();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.retain(|i|!matches!(i.id,26|2));
        let mut scan_args=match &init.terminator{Terminator::Jump{args,..}=>args.clone(),_=>unreachable!()};
        assert_eq!(scan_args[2],2);
        init.instructions.push(i(26,literal(&[0u8;32])));
        init.instructions.push(i(27,Op::ConstU32(32)));
        scan_args[2]=26;
        scan_args.extend([25,27]);
        init.terminator=Terminator::Jump{target:"hist_grow".into(),args:scan_args.clone()};
        // scan parameters are reused, with histogram size and required bound
        // appended. 32*2^6=2048 covers the entire existing admitted domain.
        let scan=blocks.iter().find(|q|q.id=="scan").unwrap();
        let mut params=scan.params.clone();params.extend([u(25),u(27)]);
        let mut args=params.iter().map(|p|p.id).collect::<Vec<_>>();
        let scan_ctx=args[..args.len()-2].to_vec();
        assert_eq!(scan_ctx[2],2);
        let mut grow_args=args.clone();grow_args[2]=102;*grow_args.last_mut().unwrap()=103;
        blocks.extend([
            Block{id:"hist_grow".into(),params:params.clone(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:6,body:"hist_check".into(),body_args:args.clone(),
                    done:"scan".into(),done_args:scan_ctx.clone()}},
            Block{id:"hist_check".into(),params:params.clone(),instructions:vec![
                i(100,Op::Sub(27,25)),i(101,Op::ConstU32(0x80000000)),i(104,Op::And(100,101)),i(105,Op::ConstU32(0)),i(106,Op::EqU32(104,105))],
                terminator:Terminator::Branch{condition:106,if_true:"scan".into(),true_args:scan_ctx,
                    if_false:"hist_double".into(),false_args:args.clone()}},
            Block{id:"hist_double".into(),params,instructions:vec![i(102,Op::Concat(2,2)),i(103,Op::Add(27,27))],
                terminator:Terminator::Jump{target:"hist_grow".into(),args:grow_args}}
        ]);
        p.validate().expect("B39 dynamically bounded histogram");p
    }

    // B39f.4k: traverse only the set bits in the canonical live mask.
    // B39f.4l: hoist the generic bit decoder into init and drop dead scan metadata.
    // Exact same histogram and query scoring; no precomputed predictions.
    fn b39_live_partition_tool()->Program{
        let mut p=b39_growing_partition_tool();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let scan=blocks.iter_mut().find(|q|q.id=="scan").unwrap();
        let ctx=scan.params.clone();
        let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        scan.terminator=Terminator::RepeatBounded{limit:7,body:"live_row".into(),body_args:args.clone(),done:"done".into(),done_args:vec![4]};
        let mut bit_ctx=ctx.clone();bit_ctx.push(u(73));
        let mut bit_args=args.clone();bit_args.push(73);
        let table=(0..=255u32).map(|n|if n==0{0}else{n.trailing_zeros() as u8}).collect::<Vec<_>>();
        let predict=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        predict.instructions.retain(|i|i.id!=50);
        predict.params.extend([u(73),u(50)]);
        if let Terminator::Branch{true_args,false_args,..}=&mut predict.terminator{
            true_args.push(73);false_args.push(73);
        }else{unreachable!()}
        let advance=blocks.iter_mut().find(|q|q.id=="advance").unwrap();
        advance.params=bit_ctx.clone();advance.instructions.clear();
        advance.terminator=Terminator::Jump{target:"live_bits".into(),args:bit_args.clone()};
        blocks.retain(|q|q.id!="member");
        let mut predict_args=args.clone();predict_args.extend([79,78]);
        let mut row_args=args.clone();row_args[3]=11;
        blocks.extend([
            Block{id:"live_row".into(),params:ctx.clone(),instructions:vec![i(73,Op::ByteAt(0,3))],
                terminator:Terminator::Jump{target:"live_bits".into(),args:bit_args.clone()}},
            Block{id:"live_bits".into(),params:bit_ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatScoped{limit:8,aggregate_limit:56,scope:3,body:"live_check".into(),body_args:bit_args.clone(),
                    done:"live_next".into(),done_args:args.clone()}},
            Block{id:"live_check".into(),params:bit_ctx.clone(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(73,10))],
                terminator:Terminator::Branch{condition:11,if_true:"live_next".into(),true_args:args.clone(),
                    if_false:"live_decode".into(),false_args:bit_args}},
            Block{id:"live_decode".into(),params:bit_ctx,instructions:vec![
                i(11,Op::ByteAt(5,73)),
                i(13,Op::Add(3,3)),i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),i(78,Op::Add(15,11)),
                i(16,Op::ConstU32(1)),i(17,Op::Sub(73,16)),i(79,Op::And(73,17))],
                terminator:Terminator::Jump{target:"predict".into(),args:predict_args}},
            Block{id:"live_next".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(3,10))],
                terminator:Terminator::Jump{target:"scan".into(),args:row_args}}
        ]);
        // IDs 6/7 carry the old representative ordinal/offset tables. After
        // removing member and decoding the actual live ordinal, neither is read.
        // Reuse slot 5 for the generic decoder, once per tool invocation.
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.iter_mut().find(|i|i.id==5).unwrap().op=literal(&table);
        init.instructions.retain(|i|!matches!(i.id,6|7));
        let strip=|args:&mut Vec<u32>|args.retain(|id|!matches!(*id,6|7));
        for q in blocks.iter_mut(){
            q.params.retain(|p|!matches!(p.id,6|7));
            match &mut q.terminator{
                Terminator::Jump{args,..}=>strip(args),
                Terminator::Branch{true_args,false_args,..}=>{strip(true_args);strip(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{strip(body_args);strip(done_args);},
                Terminator::Return{..}=>{},
                _=>unreachable!("unexpected live partition terminator")
            }
        }
        p.validate().expect("B39 hoisted live-only canonical partition");p
    }

    // B39f.3n: canonical representatives have static feature indices,
    // combine masks and depth flags. Decode these once at tool generation,
    // not once per live candidate. Actual feature values are still read
    // from the current query; no prediction or observation is cached.
    fn b39_decoded_partition_tool()->Program{
        let mut p=b39_indexed_partition_tool();
        let reps=b39_canonical_ordinals();
        let desc=reps.iter().map(|&j|b39_ordinal_rule(j)).collect::<Vec<_>>();
        let mut table=vec![];
        for field in 0..4{table.extend(desc.iter().map(|d|d[field]));}
        let i=|id,op|Instruction{id,op};
        let blocks=&mut p.functions[0].blocks;
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.iter_mut().find(|i|i.id==6).unwrap().op=literal(&table);
        let predict=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        predict.instructions.retain(|i|!matches!(i.id,50|10|11|12|13|17|18|19|20|21|22));
        let mut prefix=vec![i(17,Op::ByteAt(6,3)),i(10,Op::ConstU32(29)),
            i(11,Op::Add(3,10)),i(19,Op::ByteAt(6,11)),
            i(12,Op::Add(11,10)),i(21,Op::ByteAt(6,12)),
            i(13,Op::Add(12,10)),i(22,Op::ByteAt(6,13)),
            i(51,Op::ConstU32(2))];
        for ins in &mut predict.instructions{
            if let Op::Div(a,b)=&mut ins.op{if *a==22&&*b==12{*b=51;}}
        }
        prefix.append(&mut predict.instructions);predict.instructions=prefix;
        p.validate().expect("B39 decoded canonical partition");p
    }

    // B39e.1: decide sufficiency by exact live representative count,
    // not by how many syntactic descriptors happen to survive.
    fn b39_query_sufficiency_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_minimax_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let base=||vec![b(70),b(100),b(101),b(102)];
        let args=||vec![70,100,101,102];
        let old=blocks.iter_mut().find(|b|b.id=="filter_nonempty_2").unwrap();
        match &mut old.terminator{Terminator::Branch{if_false,..}=>*if_false="sufficiency_count".into(),_=>unreachable!()}
        let mut ins=vec![i(1,Op::ConstU32(0))];let mut next=200u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let live=(0..7u32).map(|k|{
            let k=emit(Op::ConstU32(k));let a=emit(Op::ByteAt(100,k));
            let b=emit(Op::ByteAt(101,k));let c=emit(Op::ByteAt(102,k));
            let ab=emit(Op::And(a,b));emit(Op::And(ab,c))
        }).collect::<Vec<_>>();
        let bits=(0..8).map(|k|emit(Op::ConstU32(1u32<<k))).collect::<Vec<_>>();
        let mut count=1;
        for j in b39_canonical_ordinals(){
            let flag=emit(Op::And(live[j/8],bits[j%8]));
            let flag=emit(Op::Div(flag,bits[j%8]));count=emit(Op::Add(count,flag));
        }
        let empty=emit(Op::EqU32(count,1));let mut with_count=args();with_count.push(count);
        blocks.push(Block{id:"sufficiency_count".into(),params:base(),instructions:ins,
            terminator:Terminator::Branch{condition:empty,if_true:"failed".into(),true_args:vec![],
                if_false:"sufficiency_check".into(),false_args:with_count}});
        let mut params=base();params.push(u(10));
        blocks.push(Block{id:"sufficiency_check".into(),params,instructions:vec![i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
            terminator:Terminator::Branch{condition:12,if_true:"s_filter_start".into(),true_args:args(),
                if_false:"query_menu".into(),false_args:args()}});
        // Separate bounded scan and three-label verification path so that
        // no skipped fourth label is read or fabricated. Shared save/reuse.
        let three=b39_packed_mask_root(false,ih,fh);
        let names=["filter_start","filter_header","filter_try","filter_next","filter_bit_start","filter_bit_header",
            "filter_bit_try","filter_bit_next","learn_candidate","learn_sample_0","learn_check_0","learn_compare_0",
            "learn_sample_1","learn_check_1","learn_compare_1","learn_sample_2","learn_check_2","learn_compare_2"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("s_{name}");}};
        for name in names{
            let mut q=three.functions[0].blocks.iter().find(|b|b.id==name).unwrap().clone();
            rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                _=>unreachable!("unexpected sufficiency block")
            }
            blocks.push(q);
        }
        p.validate().expect("B39 semantic sufficiency root");p
    }

    // B39e.2: sufficient before querying OR after the fourth exact filter.
    // If the bounded opportunity is exhausted with several classes live,
    // do not publish an arbitrary rule; no claim of global unsolvability.
    fn b39_query_release_gate_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_sufficiency_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let old=blocks.iter_mut().find(|b|b.id=="filter_four_intersect").unwrap();
        match &mut old.terminator{Terminator::Jump{target,..}=>*target="release_count".into(),_=>unreachable!()}
        let mut count=blocks.iter().find(|b|b.id=="sufficiency_count").unwrap().clone();
        count.id="release_count".into();
        // Count after intersection of third and fourth masks; the other
        // two masks have not changed.
        let reg=match &count.terminator{Terminator::Branch{false_args,..}=>*false_args.last().unwrap(),_=>unreachable!()};
        let id=count.instructions.iter().map(|i|i.id).max().unwrap()+1;
        count.instructions.push(Instruction{id,op:Op::ConstU32(1)});
        count.instructions.push(Instruction{id:id+1,op:Op::EqU32(reg,id)});
        count.terminator=Terminator::Branch{condition:id+1,if_true:"filter_start".into(),true_args:vec![70,100,101,102],
            if_false:"failed".into(),false_args:vec![]};
        blocks.push(count);p.validate().expect("B39 release gate");p
    }

    // B39e.3: if neither composition guarantees a singleton class,
    // evaluate one new input obtained by changing the first observed byte.
    // Only a strictly better partition replaces the original best choice.
    fn b39_query_expand_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_release_gate_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let base=||vec![b(70),b(100),b(101),b(102),b(83),u(84)];
        let args=||vec![70,100,101,102,83,84];
        let q=blocks.iter_mut().find(|q|q.id=="query_select").unwrap();
        q.terminator=Terminator::Branch{condition:18,if_true:"expand_gate".into(),true_args:vec![70,100,101,102,80,82],
            if_false:"expand_gate".into(),false_args:vec![70,100,101,102,81,13]};
        blocks.push(Block{id:"expand_gate".into(),params:base(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(84,10))],
            terminator:Terminator::Branch{condition:11,if_true:"query_request".into(),true_args:vec![70,100,101,102,83],
                if_false:"expand_score".into(),false_args:args()}});
        let mut feedback=base();feedback.extend([b(85),b(2)]);
        blocks.push(Block{id:"expand_score".into(),params:base(),instructions:vec![i(10,Op::ConstU32(0)),
            i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),
            i(14,Op::ByteAt(13,10)),i(15,Op::ConstU32(1)),i(16,Op::Xor(14,15)),i(85,Op::ReplaceByte(13,10,16)),
            i(17,Op::Concat4(100,101,102,85)),i(18,literal(dh.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![18,17],next:"expand_checked".into(),
                next_args:vec![70,100,101,102,83,84,85]}});
        blocks.push(Block{id:"expand_checked".into(),params:feedback.clone(),instructions:vec![i(10,literal(b"code")),
            i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"expand_choose".into(),true_args:vec![70,100,101,102,83,84,85,2],
                if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"expand_choose".into(),params:feedback,instructions:vec![i(10,literal(b"payload")),
            i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),
            i(14,Op::Sub(13,84)),i(15,Op::ConstU32(0x80000000)),i(16,Op::And(14,15)),
            i(17,Op::ConstU32(0)),i(18,Op::EqU32(16,17))],
            terminator:Terminator::Branch{condition:18,if_true:"query_request".into(),true_args:vec![70,100,101,102,83],
                if_false:"query_request".into(),false_args:vec![70,100,101,102,85]}});
        p.validate().expect("B39 bounded query expansion");p
    }


    // B39f.5p: combine live-only traversal with static ordinal decoding.
    // The table contains grammar fields, not predictions or learned labels.
    fn b39_decoded_live_partition_tool()->Program{
        let mut p=b39_live_partition_tool();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let mut table=vec![];
        for field in 0..4usize{
            table.extend((0..54usize).map(|j|b39_ordinal_rule(j)[field]));
        }
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.push(i(6,literal(&table)));
        let carrying=blocks.iter().filter(|q|!matches!(q.id.as_str(),"entry"|"invalid"|"init"|"done"))
            .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let add=|target:&str,args:&mut Vec<u32>|{if carrying.contains(target){args.push(6);}};
        for q in blocks.iter_mut(){
            if carrying.contains(&q.id){q.params.push(Param{id:6,ty:Type::Bytes});}
            match &mut q.terminator{
                Terminator::Jump{target,args}=>add(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{add(if_true,true_args);add(if_false,false_args);},
                Terminator::RepeatBounded{body,body_args,done,done_args,..}|
                Terminator::RepeatScoped{body,body_args,done,done_args,..}=>{add(body,body_args);add(done,done_args);},
                Terminator::Return{..}=>{},
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        q.instructions.retain(|i|!matches!(i.id,10|11|12|13|17|18|19|20|21|22));
        let mut prefix=vec![i(10,Op::ConstU32(54)),i(11,Op::Add(50,10)),i(13,Op::Add(11,10)),i(18,Op::Add(13,10)),
            i(17,Op::ByteAt(6,50)),i(19,Op::ByteAt(6,11)),i(21,Op::ByteAt(6,13)),i(22,Op::ByteAt(6,18)),i(12,Op::ConstU32(2))];
        prefix.append(&mut q.instructions);q.instructions=prefix;
        p.validate().expect("B39 decoded live-only partition");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_decoded_live_partition(){
        let reps=b39_canonical_ordinals();
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let queries=[vec![0,0,0],vec![0,0,1,0],vec![1,0],vec![0,0,1,1],vec![3,0],vec![0,1],vec![255;192]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let mut totals=vec![];
            for (kind,tool) in [("live",b39_live_partition_tool()),("decoded_live",b39_decoded_live_partition_tool())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;
                for count in [3usize,4,5]{
                    let mut input_prefix=vec![255u8;21];
                    for (k,x) in obs[..count].iter().enumerate(){
                        let slot=k.min(2)*7;let target=b39_rule_value(prior,x);
                        for j in 0..54usize{
                            if b39_rule_value(b39_ordinal_rule(j),x)!=target{input_prefix[slot+j/8]&=!(1u8<<(j%8));}
                        }
                    }
                    let live=reps.iter().copied().filter(|&j|obs[..count].iter().all(|x|b39_rule_value(b39_ordinal_rule(j),x)==b39_rule_value(prior,x))).collect::<Vec<_>>();
                    for x in &queries{
                        let mut bins=std::collections::BTreeMap::<u32,u32>::new();
                        for &j in &live{*bins.entry(b39_rule_value(b39_ordinal_rule(j),x)).or_default()+=1;}
                        let expected=bins.values().copied().max().unwrap_or(0);
                        let mut input=input_prefix.clone();input.extend(x);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));
                        assert_eq!(t.code,Code::Ok,"partition kind={kind} ordinal={ordinal} count={count}");
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                        assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                    }
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_DECODED_LIVE_PARTITION ordinal={ordinal} kind={kind} calls=21 setup_A={setup} execution_A={} total_A={fees} tool_B={} replay=true",fees-setup,tool.canonical_bytes().len());
                totals.push(fees);
            }
            println!("B39_DECODED_LIVE_PARTITION_COMPARISON ordinal={ordinal} live={} decoded_live={}",totals[0],totals[1]);
        }
    }


    // B39f.6u: store one static byte per ordinal (two 2-bit feature
    // indices, one operation bit, two depth bits). Decode the actual
    // live ordinal only; hoist query-dependent depth contributions.
    fn b39_compact_decoded_partition_tool()->Program{
        let mut p=b39_live_partition_tool();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let table=(0..54usize).map(|j|{let [a,b,op,d]=b39_ordinal_rule(j);a+4*b+16*op+32*d}).collect::<Vec<_>>();
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        init.instructions.extend([i(700,literal(&table)),i(701,Op::Add(12,12))]);
        let carry=blocks.iter().filter(|q|!matches!(q.id.as_str(),"entry"|"invalid"|"init"|"done"))
            .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let add=|target:&str,args:&mut Vec<u32>,initial:bool|{
            if carry.contains(target){args.extend(if initial{[700,12,701]}else{[700,702,701]});}
        };
        for q in blocks.iter_mut(){
            let initial=q.id=="init";
            if carry.contains(&q.id){q.params.extend([b(700),u(702),u(701)]);}
            match &mut q.terminator{
                Terminator::Jump{target,args}=>add(target,args,initial),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    add(if_true,true_args,initial);add(if_false,false_args,initial);
                },
                Terminator::RepeatBounded{body,body_args,done,done_args,..}|
                Terminator::RepeatScoped{body,body_args,done,done_args,..}=>{
                    add(body,body_args,initial);add(done,done_args,initial);
                },
                Terminator::Return{..}=>{},
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        // Preserve all downstream arithmetic/IDs and histogram updates.
        // Decode the packed static descriptor and reuse the actual
        // query length and doubled length rather than rereading them.
        q.instructions.retain(|i|!matches!(i.id,10|11|12|13|17|18|19|20|21|22|25|37));
        let mut prefix=vec![i(10,Op::ConstU32(4)),i(11,Op::ConstU32(16)),i(12,Op::ConstU32(2)),
            i(13,Op::ConstU32(32)),i(703,Op::ByteAt(700,50)),i(17,Op::Mod(703,10)),
            i(18,Op::Div(703,10)),i(19,Op::Mod(18,10)),i(20,Op::Div(703,11)),
            i(21,Op::Mod(20,12)),i(22,Op::Div(703,13))];
        for ins in &mut q.instructions{
            match &mut ins.op{
                Op::And(a,_) if *a==25=>*a=702,
                Op::And(a,_) if *a==37=>*a=701,
                _=>{}
            }
        }
        prefix.append(&mut q.instructions);q.instructions=prefix;
        p.validate().expect("B39 compact decoded partition");
        b39_compact_lifecycle_registers(b39_prune_learning_parameters(p))
    }

    #[test]
    fn s29_b39_depth_handoff_native_compact_decoded_partition(){
        let reps=b39_canonical_ordinals();
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let queries=[vec![0,0,0],vec![0,0,1,0],vec![1,0],vec![0,0,1,1],vec![3,0],vec![0,1],vec![255;192],vec![255;255]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            for (kind,tool) in [("live",b39_compact_lifecycle_registers(b39_live_partition_tool())),("compact",b39_compact_decoded_partition_tool())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut stage_costs=vec![];let mut dense_cost=0u64;
                for count in [0usize,3,4,5]{
                    let before=fees;let mut input_prefix=vec![255u8;21];
                    for (k,x) in obs[..count].iter().enumerate(){
                        let slot=k.min(2)*7;let target=b39_rule_value(prior,x);
                        for j in 0..54usize{if b39_rule_value(b39_ordinal_rule(j),x)!=target{input_prefix[slot+j/8]&=!(1u8<<(j%8));}}
                    }
                    let live=reps.iter().copied().filter(|&j|obs[..count].iter().all(|x|b39_rule_value(b39_ordinal_rule(j),x)==b39_rule_value(prior,x))).collect::<Vec<_>>();
                    // Dense control only uses short probes, avoiding a
                    // change to the existing single-call gas ceiling.
                    for x in if count==0{&queries[..2]}else{&queries[..]}{
                        let mut bins=std::collections::BTreeMap::<u32,u32>::new();
                        for &j in &live{*bins.entry(b39_rule_value(b39_ordinal_rule(j),x)).or_default()+=1;}
                        let expected=bins.values().copied().max().unwrap_or(0);
                        let mut input=input_prefix.clone();input.extend(x);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"compact partition kind={kind} ordinal={ordinal} count={count}");
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                        fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
                    }
                    if count==0{dense_cost=fees-before;}else{stage_costs.push((count,live.len(),fees-before));}
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_COMPACT_PARTITION ordinal={ordinal} kind={kind} setup_A={setup} dense_A={dense_cost} stages={stage_costs:?} total_A={fees} tool_B={} replay=true",tool.canonical_bytes().len());
            }
        }
    }


    // B39f.6v: intersect three actual evidence masks and the canonical
    // representative mask a row at a time. Avoid materializing a full
    // seven-byte temporary, unrolled row code, and its concatenations.
    // The histogram and exact live-candidate predictor are unchanged.
    fn b39_streamed_live_partition_tool()->Program{
        let mut p=b39_live_partition_tool();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        assert!(init.instructions.iter().any(|i|i.id==60));
        // IDs >=100 belong exclusively to the original unrolled
        // canonical-mask intersection in this block.
        init.instructions.retain(|i|i.id<100);
        init.instructions.iter_mut().find(|i|i.id==60).unwrap().id=800;
        if let Terminator::Jump{args,..}=&mut init.terminator{args[0]=0;}else{unreachable!()}
        let carrying=blocks.iter().filter(|q|!matches!(q.id.as_str(),"entry"|"invalid"|"init"|"done"))
            .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let add=|target:&str,args:&mut Vec<u32>|{if carrying.contains(target){args.push(800);}};
        for q in blocks.iter_mut(){
            if carrying.contains(&q.id){q.params.push(b(800));}
            match &mut q.terminator{
                Terminator::Jump{target,args}=>add(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{add(if_true,true_args);add(if_false,false_args);},
                Terminator::RepeatBounded{body,body_args,done,done_args,..}|
                Terminator::RepeatScoped{body,body_args,done,done_args,..}=>{add(body,body_args);add(done,done_args);},
                Terminator::Return{..}=>{},
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="live_row").unwrap();
        q.instructions=vec![i(810,Op::ConstU32(7)),i(811,Op::Add(3,810)),i(812,Op::Add(811,810)),
            i(813,Op::ByteAt(0,3)),i(814,Op::ByteAt(0,811)),i(815,Op::ByteAt(0,812)),
            i(816,Op::ByteAt(800,3)),i(817,Op::And(813,814)),i(818,Op::And(815,816)),i(73,Op::And(817,818))];
        // Remove the existing instruction-free forwarding block; the
        // same ordered actual values go to the same scoped loop.
        let advance=blocks.iter().find(|q|q.id=="advance").unwrap();
        assert!(advance.instructions.is_empty());
        let target=match &advance.terminator{
            Terminator::Jump{target,args}=>{
                assert_eq!(args,&advance.params.iter().map(|p|p.id).collect::<Vec<_>>());target.clone()
            },_=>unreachable!()
        };
        assert_eq!(target,"live_bits");
        let q=blocks.iter_mut().find(|q|q.id=="predict").unwrap();
        if let Terminator::Branch{if_true,if_false,..}=&mut q.terminator{
            assert_eq!(if_true,"advance");assert_eq!(if_false,"advance");*if_true=target.clone();*if_false=target;
        }else{unreachable!()}
        blocks.retain(|q|q.id!="advance");
        p.validate().expect("B39 streamed canonical live partition");
        b39_compact_lifecycle_registers(b39_prune_learning_parameters(p))
    }

    #[test]
    fn s29_b39_depth_handoff_native_streamed_live_partition(){
        let reps=b39_canonical_ordinals();
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let queries=[vec![0,0,0],vec![0,0,1,0],vec![1,0],vec![0,0,1,1],vec![3,0],vec![0,1],vec![255;192],vec![255;255]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            for (kind,tool) in [("live",b39_compact_lifecycle_registers(b39_live_partition_tool())),("streamed",b39_streamed_live_partition_tool())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut stage_costs=vec![];let mut dense_cost=0u64;
                for count in [0usize,3,4,5]{
                    let before=fees;let mut input_prefix=vec![255u8;21];
                    for (k,x) in obs[..count].iter().enumerate(){
                        let slot=k.min(2)*7;let target=b39_rule_value(prior,x);
                        for j in 0..54usize{if b39_rule_value(b39_ordinal_rule(j),x)!=target{input_prefix[slot+j/8]&=!(1u8<<(j%8));}}
                    }
                    let live=reps.iter().copied().filter(|&j|obs[..count].iter().all(|x|b39_rule_value(b39_ordinal_rule(j),x)==b39_rule_value(prior,x))).collect::<Vec<_>>();
                    // Dense control only uses short probes, avoiding a
                    // change to the existing single-call gas ceiling.
                    for x in if count==0{&queries[..2]}else{&queries[..]}{
                        let mut bins=std::collections::BTreeMap::<u32,u32>::new();
                        for &j in &live{*bins.entry(b39_rule_value(b39_ordinal_rule(j),x)).or_default()+=1;}
                        let expected=bins.values().copied().max().unwrap_or(0);
                        let mut input=input_prefix.clone();input.extend(x);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"compact partition kind={kind} ordinal={ordinal} count={count}");
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                        fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
                    }
                    if count==0{dense_cost=fees-before;}else{stage_costs.push((count,live.len(),fees-before));}
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_STREAMED_PARTITION ordinal={ordinal} kind={kind} setup_A={setup} dense_A={dense_cost} stages={stage_costs:?} total_A={fees} tool_B={} replay=true",tool.canonical_bytes().len());
            }
        }
    }
