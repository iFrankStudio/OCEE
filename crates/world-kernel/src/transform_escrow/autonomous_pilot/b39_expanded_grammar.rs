
    // B39f.2a: bounded extension of the description language, not a
    // new VM instruction. A neutral third term encodes two-term rules.
    fn b39_extended_descriptors()->Vec<[u8;4]>{
        let mut rules=vec![];
        for op in 0..2u8{for a in 0..4u8{for b in a..4u8{for c in b..=4u8{
            rules.push([op,a,b,c]);
        }}}}
        assert_eq!(rules.len(),60);rules
    }

    fn b39_extended_value(d:[u8;4],x:&[u8])->u32{
        let f=[x.len() as u32,x.iter().fold(0u8,|a,b|a^*b) as u32,
            x[0] as u32,*x.last().unwrap() as u32,0];
        let (a,b,c)=(f[d[1] as usize],f[d[2] as usize],f[d[3] as usize]);
        if d[0]==0{a+b+c}else{a^b^c}
    }

    // Legal sample: nonempty input, <=255 bytes, label <2^31.
    // Each of the 60 candidate expressions is computed from shared features.
    // Return eight bytes in descriptor order, high four bits of final byte zero.
    fn b39_extended_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![
            i(1,literal(b"input")),i(2,Op::JsonFieldBytes(0,1)),
            i(3,literal(b"output")),i(4,Op::JsonFieldU32(0,3)),
            i(5,Op::ConstU32(0)),i(6,Op::Len(2)),i(7,Op::XorFold(2)),
            i(8,Op::ByteAt(2,5)),i(9,Op::ConstU32(1)),i(10,Op::Sub(6,9)),
            i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(0x80000000))];
        let mut next=20u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[6,7,8,11,5];
        let mut flags=vec![];
        for [op,a,b,c] in b39_extended_descriptors(){
            let a=features[a as usize];let b=features[b as usize];let c=features[c as usize];
            let first=emit(if op==0{Op::Add(a,b)}else{Op::Xor(a,b)});
            let result=emit(if op==0{Op::Add(first,c)}else{Op::Xor(first,c)});
            let diff=emit(Op::Xor(result,4));let minus=emit(Op::Sub(diff,9));
            let bit=emit(Op::And(minus,12));flags.push(emit(Op::Div(bit,12)));
        }
        let mut bytes=flags.chunks(8).map(|chunk|{
            let mut acc=*chunk.last().unwrap();
            for &flag in chunk[..chunk.len()-1].iter().rev(){
                let doubled=emit(Op::Add(acc,acc));acc=emit(Op::Add(doubled,flag));
            }
            emit(Op::PackByte(acc))
        }).collect::<Vec<_>>();
        while bytes.len()>1{
            bytes=bytes.chunks(2).map(|pair|if pair.len()==2{emit(Op::Concat(pair[0],pair[1]))}else{pair[0]}).collect();
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:bytes[0]}}]}]};
        p.validate().expect("B39 extended expression filter");p
    }

    // Independent evaluation path: dynamic feature selection using the
    // descriptor bytes, not the filter's unrolled expression graph.
    fn b39_extended_interpreter()->Program{
        let i=|id,op|Instruction{id,op};
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:vec![
                    i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),
                    i(4,Op::ConstU32(3)),i(5,Op::ConstU32(4)),i(6,Op::Len(0)),
                    i(7,Op::Sub(6,5)),i(8,Op::Slice(0,5,7)),i(9,Op::XorFold(8)),
                    i(10,Op::ByteAt(8,1)),i(11,Op::Sub(7,2)),i(12,Op::ByteAt(8,11)),
                    i(13,Op::PackByte(7)),i(14,Op::PackByte(9)),i(15,Op::PackByte(10)),
                    i(16,Op::PackByte(12)),i(17,Op::PackByte(1)),i(18,Op::Concat4(13,14,15,16)),
                    i(19,Op::Concat(18,17)),i(20,Op::ByteAt(0,1)),i(21,Op::ByteAt(0,2)),
                    i(22,Op::ByteAt(0,3)),i(23,Op::ByteAt(0,4)),i(24,Op::ByteAt(19,21)),
                    i(25,Op::ByteAt(19,22)),i(26,Op::ByteAt(19,23)),i(27,Op::EqU32(20,1))],
                    terminator:Terminator::Branch{condition:27,if_true:"add".into(),true_args:vec![24,25,26],
                        if_false:"xor".into(),false_args:vec![24,25,26]}},
                Block{id:"add".into(),params:(24..=26).map(|id|Param{id,ty:Type::U32}).collect(),
                    instructions:vec![i(30,Op::Add(24,25)),i(31,Op::Add(30,26))],
                    terminator:Terminator::Return{value:31}},
                Block{id:"xor".into(),params:(24..=26).map(|id|Param{id,ty:Type::U32}).collect(),
                    instructions:vec![i(30,Op::Xor(24,25)),i(31,Op::Xor(30,26))],
                    terminator:Terminator::Return{value:31}}
            ]}]};
        p.validate().expect("B39 extended interpreter");p
    }

    #[test]
    fn s29_b39_extended_grammar_tools_native(){
        let rules=b39_extended_descriptors();
        let filter=b39_extended_filter();let fh=filter.content_hash().unwrap();
        let interp=b39_extended_interpreter();let ih=interp.content_hash().unwrap();
        let rule_key="/self/b39-expanded-rule";
        for kind in 0..3usize{
            for negative in [false,true]{
                // These six observations are the actual f.1.1 fixture inputs.
                // Host supplies labels and intersects masks in this tool-only study.
                let (target,mut inputs)=match kind{
                    0=>([1u8,0,1,2],vec![vec![1,1],vec![0],vec![0,0],vec![0,1],vec![3,0],vec![0,3]]),
                    1=>([0u8,0,3,4],vec![vec![4],vec![0],vec![0,0],vec![5],vec![0,1],vec![1,0]]),
                    _=>([0u8,0,1,3],vec![vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]])
                };
                // Separate host reference, expressed directly as the fixture's true function.
                let truth=|x:&[u8]|{
                    let len=x.len() as u32;let xor=x.iter().fold(0u8,|a,b|a^*b) as u32;
                    let first=x[0] as u32;let last=*x.last().unwrap() as u32;
                    match kind{0=>len^xor^first,1=>len+last,_=>len+last+xor}
                };
                let mut challenge=inputs.last().unwrap().clone();challenge.push(challenge[0]);
                assert!(!inputs.contains(&challenge));inputs.push(challenge.clone());
                let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
                assert_eq!(examples[6].output,[0,4,6][kind]);if negative{examples[6].output=10;}
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut filter_a=0u64;let mut interp_a=0u64;
                for (key,bytes) in [(format!("/self/versions/{fh}"),filter.canonical_bytes()),
                    (format!("/self/versions/{ih}"),interp.canonical_bytes()),
                    (B39_EXAMPLES.into(),serde_json::to_vec(&examples).unwrap())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                let setup=fees;
                let a=Action::Read{actor:ORGANISM_ID,key:B39_EXAMPLES.into()};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                fees+=r.gas_charged+r.vm_gas_charged;
                let observed=serde_json::from_slice::<Vec<TransformExample>>(&r.payload).unwrap();
                assert_eq!(observed,examples);
                let mut live=vec![0xffu8;8];live[7]=0x0f;
                let mut six=vec![];
                let mut counts=vec![];
                for (n,e) in observed.iter().enumerate(){
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:fh.clone(),input:serde_json::to_vec(e).unwrap()};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;filter_a+=fee;
                    let mut expected=vec![0u8;8];
                    for (j,&d) in rules.iter().enumerate(){
                        if b39_extended_value(d,&e.input)==e.output{expected[j/8]|=1<<(j%8);}
                    }
                    assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(expected.clone()));
                    for (a,b) in live.iter_mut().zip(expected){*a&=b;}
                    let survivors=rules.iter().enumerate().filter_map(|(j,&d)|(live[j/8]&(1<<(j%8))!=0).then_some(d)).collect::<Vec<_>>();
                    counts.push(survivors.len());
                    if n==5{
                        six=survivors;
                        if kind==0{assert_eq!(six,vec![[1,0,1,2],[1,0,3,4]]);}
                        else{assert_eq!(six,vec![target]);}
                    }
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                }
                let survivors=rules.iter().enumerate().filter_map(|(j,&d)|(live[j/8]&(1<<(j%8))!=0).then_some(d)).collect::<Vec<_>>();
                let mut correct=0usize;let mut trials=0usize;
                if negative{assert!(survivors.is_empty());}
                else{
                    assert_eq!(survivors,vec![target]);
                    // Independent interpreter rechecks all seven observed labels BEFORE
                    // the host saves the uniquely matching description.
                    let selected=survivors[0];
                    for e in &observed{
                        let mut input=selected.to_vec();input.extend(&e.input);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:ih.clone(),input};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;interp_a+=fee;trials+=1;
                    }
                    let a=Action::Write{actor:ORGANISM_ID,key:rule_key.into(),bytes:selected.to_vec(),expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    let a=Action::Read{actor:ORGANISM_ID,key:rule_key.into()};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    assert_eq!(r.payload,selected.to_vec());let stored=r.payload;
                    for j in 0..24usize{
                        let x=(0..8*(j+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut input=stored.clone();input.extend(&x);
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:ih.clone(),input};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(truth(&x)));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;interp_a+=fee;correct+=1;
                    }
                }
                assert_eq!((trials,correct),if negative{(0,0)}else{(7,24)});
                assert_eq!(w.state.objects.contains_key(rule_key),!negative);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_EXPANDED kind={kind} negative={negative} descriptors={} filter={fh} interpreter={ih} filter_B={} interpreter_B={} counts={counts:?} six={six:?} seventh={challenge:?} survivors={survivors:?} trials={trials} correct={correct} wrong=0 setup_A={setup} filter_A={filter_a} interpreter_A={interp_a} total_A={fees} replay=true",rules.len(),filter.canonical_bytes().len(),interp.canonical_bytes().len());
            }
        }
    }
