    // B39f.7o: a single VM graph derives a conservative feature mask
    // from the actual published descriptor, not from a host-supplied mask.
    // Bit 0 (length) is always retained; bits 1/2/3 = XOR/first/last.
    fn b39_runtime_descriptor_dependency_root()->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let mut checks=vec![];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;checks.push(i(id,op));id};
        let zero=emit(Op::ConstU32(0));
        let mut bad=zero;
        let mut features=vec![];
        // Feedback byte 0 is the successful ReadBinary status.
        // The base grammar has 3 feature choices, the extensions 4.
        for (k,bound,is_feature) in [(0u32,3u32,true),(1,3,true),(2,2,false),(3,3,false),
            (4,2,false),(5,4,true),(6,2,false),(7,4,true),(8,2,false),(9,4,true)]{
            let at=emit(Op::ConstU32(k+1));let value=emit(Op::ByteAt(2,at));
            let limit=emit(Op::ConstU32(bound));let quotient=emit(Op::Div(value,limit));
            bad=emit(Op::Add(bad,quotient));
            if is_feature{features.push(value);}
        }
        let valid=emit(Op::EqU32(bad,zero));
        let mut mask_ops=vec![];
        let mut next=200u32;
        let mut emit=|op:Op|{let id=next;next+=1;mask_ops.push(i(id,op));id};
        let table=emit(literal(&[1,2,4,8]));
        let mut mask=emit(Op::ConstU32(1));
        for &f in &features{
            let bit=emit(Op::ByteAt(table,f));
            let x=emit(Op::Xor(mask,bit));let a=emit(Op::And(mask,bit));
            mask=emit(Op::Add(x,a)); // exact OR for disjoint x and a
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:vec![i(10,literal(B39_EXPANDED_RULE.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"status".into(),next_args:vec![]}},
                Block{id:"status".into(),params:vec![b(2)],instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"length".into(),true_args:vec![2],if_false:"invalid".into(),false_args:vec![]}},
                Block{id:"length".into(),params:vec![b(2)],instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(11)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"validate_fields".into(),true_args:vec![2],if_false:"invalid".into(),false_args:vec![]}},
                Block{id:"validate_fields".into(),params:vec![b(2)],instructions:checks,
                    terminator:Terminator::Branch{condition:valid,if_true:"mask".into(),true_args:features.clone(),if_false:"invalid".into(),false_args:vec![]}},
                Block{id:"mask".into(),params:features.iter().map(|&id|u(id)).collect(),instructions:mask_ops,terminator:Terminator::Return{value:mask}},
                Block{id:"invalid".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(u32::MAX))],terminator:Terminator::Return{value:10}}
            ]}]};
        p.validate().expect("B39 runtime descriptor dependency mask");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_descriptor_dependency(){
        let root=b39_runtime_descriptor_dependency_root();let rh=root.content_hash().unwrap();
        let mut cases=vec![];
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(10,[1,1,0,3,1,0]),
            (28,[0,0,1,2,0,1]),(0,[0,0,0,0,0,0]),(53,[1,3,0,1,1,2]) ]{
            let mut raw=b39_ordinal_rule(ordinal).to_vec();raw.extend(edits);
            let used=b39_descriptor_dependency_features(&raw);
            let expected=used.iter().enumerate().fold(0u32,|m,(n,&v)|if v{m|(1u32<<n)}else{m});
            cases.push((format!("ordinal_{ordinal}"),Some(raw),expected));
        }
        let legal=cases[0].1.clone().unwrap();
        for (name,index,value) in [("base_feature",0usize,3u8),("base_op",2,2),("depth",3,3),("edit_op",4,2),("edit_feature",9,4)]{
            let mut raw=legal.clone();raw[index]=value;cases.push((name.into(),Some(raw),u32::MAX));
        }
        cases.push(("short".into(),Some(legal[..9].to_vec()),u32::MAX));
        let mut long=legal.clone();long.push(0);cases.push(("long".into(),Some(long),u32::MAX));
        cases.push(("missing".into(),None,u32::MAX));
        for (kind,raw,want) in cases{
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            let mut objects=vec![(format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())];
            if let Some(raw)=&raw{objects.push((B39_EXPANDED_RULE.into(),raw.clone()));}
            for (key,bytes) in objects{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
                fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut reads=0usize;
            while w.state.step<32{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.a_credited,0);
                fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..})=>{
                        assert_eq!(key,B39_EXPANDED_RULE);assert_eq!(reads,0);reads+=1;
                        if let Some(raw)=&raw{assert_eq!(t.code,Code::Ok);assert_eq!(&t.payload,raw);}
                        else{assert_eq!(t.code,Code::NotFound);}
                    },
                    None=>assert_eq!(t.code,Code::Ok),
                    _=>panic!("unexpected dependency extraction action")
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(reads,1);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(want)));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_RUNTIME_DESCRIPTOR_DEPENDENCY kind={kind} mask={want} root_B={} setup_A={setup} autonomous_A={} total_A={fees} hash={rh} replay=true",root.canonical_bytes().len(),fees-setup);
        }
    }
