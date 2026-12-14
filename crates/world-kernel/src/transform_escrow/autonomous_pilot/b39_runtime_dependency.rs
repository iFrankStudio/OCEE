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


    // B39f.7p: compose the runtime descriptor reader and the semantic
    // probe. The dependency mask is carried through real VM edges.
    fn b39_masked_data_graph()->Program{
        let mut data=b39_runtime_semantic_dependency_probe();
        let blocks=&mut data.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        // Route only the relevant features through the existing proof.
        // These gate instructions refer to the mask parameter inserted below.
        let q=blocks.iter_mut().find(|q|q.id=="prefix").unwrap();
        if let Terminator::Branch{if_false,..}=&mut q.terminator{*if_false="mask_first_gate".into();}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="feature_loop").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut q.terminator{*body="mask_xor_gate".into();}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="feature_xor").unwrap();
        if let Terminator::Branch{if_true,..}=&mut q.terminator{*if_true="mask_last_gate".into();}else{unreachable!()}
        let ctx=||vec![b(90),b(2),u(71)];let args=||vec![90,2,71];
        let gate=|bit|vec![i(50,Op::ConstU32(bit)),i(51,Op::And(99,50)),i(52,Op::ConstU32(0)),i(53,Op::EqU32(51,52))];
        blocks.extend([
            Block{id:"mask_first_gate".into(),params:vec![b(90),b(2)],instructions:gate(4),
                terminator:Terminator::Branch{condition:53,if_true:"mask_first_skip".into(),true_args:vec![90,2],if_false:"feature_first".into(),false_args:vec![90,2]}},
            Block{id:"mask_first_skip".into(),params:vec![b(90),b(2)],instructions:vec![i(71,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"feature_loop".into(),args:args()}},
            Block{id:"mask_xor_gate".into(),params:ctx(),instructions:gate(2),
                terminator:Terminator::Branch{condition:53,if_true:"mask_last_gate".into(),true_args:args(),if_false:"feature_xor".into(),false_args:args()}},
            Block{id:"mask_last_gate".into(),params:ctx(),instructions:gate(8),
                terminator:Terminator::Branch{condition:53,if_true:"mask_advance".into(),true_args:args(),if_false:"feature_last".into(),false_args:args()}},
            Block{id:"mask_advance".into(),params:ctx(),instructions:vec![i(10,Op::ConstU32(8)),i(16,Op::Add(71,10))],
                terminator:Terminator::Jump{target:"feature_loop".into(),args:vec![90,2,16]}}
        ]);
        data
    }

    fn b39_runtime_masked_dependency_probe()->Program{
        let mut p=b39_runtime_descriptor_dependency_root();
        let mut data=b39_masked_data_graph();
        let blocks=&mut data.functions[0].blocks;
        let u=|id|Param{id,ty:Type::U32};
        // Preserve the feedback-as-last-parameter ABI by prepending the
        // new parameter and edge argument, including across both reads.
        for q in blocks.iter_mut(){
            if q.id=="entry"{q.params.clear();}
            q.id=format!("data_{}",q.id);
            q.params.insert(0,u(99));
            b39_visit_edges(q,|name,values|{*name=format!("data_{name}");values.insert(0,99);});
        }
        let root=&mut p.functions[0].blocks;
        let q=root.iter_mut().find(|q|q.id=="mask").unwrap();
        let mask=match &q.terminator{Terminator::Return{value}=>*value,_=>unreachable!()};
        q.terminator=Terminator::Jump{target:"data_entry".into(),args:vec![mask]};
        root.append(blocks);
        p.validate().expect("B39 runtime masked dependency probe");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_masked_dependency(){
        let root=b39_runtime_masked_dependency_probe();let rh=root.content_hash().unwrap();
        let original=(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
        let mut interior=original.clone();interior.swap(1,2);
        let mut boundary=original.clone();boundary[6]^=1;boundary[7]^=1;
        let mut first=original.clone();first.swap(0,1);
        let mut cross=original.clone();cross.swap(1,9);
        let mut suffix=original.clone();suffix[96]^=1;
        let features=|x:&[u8]|[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(10,[1,1,0,3,1,0]),
            (28,[0,0,1,2,0,1]),(0,[0,0,0,0,0,0]),(53,[1,3,0,1,1,2])]{
            let mut descriptor=b39_ordinal_rule(ordinal).to_vec();descriptor.extend(edits);
            let used=b39_descriptor_dependency_features(&descriptor);
            for (kind,update) in [("same",&original),("suffix",&suffix),("interior",&interior),
                ("boundary",&boundary),("first",&first),("cross",&cross)]{
                let want=if update==&original{0}else if update[..96]==original[..96]{1}else{
                    if (1..=12).all(|n|{
                        let a=features(&original[..8*n]);let b=features(&update[..8*n]);
                        (0..4).all(|f|!used[f]||a[f]==b[f])
                    }){3}else{2}
                };
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                for (key,bytes) in [(format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec()),
                    (B39_EXPANDED_RULE.into(),descriptor.clone()),(B39_RUNTIME_PRODUCTION_INPUT.into(),original.clone())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let setup=fees;let mut rule_reads=0usize;let mut reads=0usize;let mut cas=0u64;
                while w.state.step<32{
                    let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
                    fees+=t.gas_charged+t.vm_gas_charged;
                    match w.audit.last().unwrap().action.clone(){
                        Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                            assert_eq!((rule_reads,reads),(0,0));assert_eq!(&t.payload,&descriptor);rule_reads+=1;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,B39_RUNTIME_PRODUCTION_INPUT);assert_eq!(rule_reads,1);assert!(reads<2);
                            assert_eq!(&t.payload,if reads==0{&original}else{update});reads+=1;
                            if reads==1&&kind!="same"{
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_RUNTIME_PRODUCTION_INPUT.into(),bytes:update.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                                cas=r.gas_charged+r.vm_gas_charged;fees+=cas;
                            }
                        },
                        None=>{},_=>panic!("unexpected masked dependency action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                assert_eq!((rule_reads,reads),(1,2));assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(want)));
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_RUNTIME_MASKED_DEPENDENCY ordinal={ordinal} kind={kind} used={used:?} class={want} root_B={} setup_A={setup} cas_A={cas} autonomous_A={} total_A={fees} hash={rh} replay=true",root.canonical_bytes().len(),fees-setup-cas);
            }
        }
    }


    // B39f.7q: freeze a validated descriptor at the first rule read.
    // Both controls use that snapshot for every paid Exec.
    fn b39_runtime_repair_root(tool:&str,masked:bool)->Program{
        let mut p=b39_runtime_descriptor_dependency_root();
        p.functions[0].returns=Type::Bytes;
        let root=&mut p.functions[0].blocks;
        for q in root.iter_mut(){
            match q.id.as_str(){
                "validate_fields"=>{
                    let Terminator::Branch{true_args,..}=&mut q.terminator else{unreachable!()};
                    if !masked{true_args.clear();}
                    true_args.push(2);
                }
                "mask"=>{
                    // The byte control validates the same rule but never computes a mask.
                    if !masked{q.params.clear();q.instructions.clear();}
                    q.params.push(Param{id:2,ty:Type::Bytes});
                    let Terminator::Return{value:mask}=q.terminator else{unreachable!()};
                    q.instructions.extend([
                        Instruction{id:300,op:Op::ConstU32(1)},
                        Instruction{id:301,op:Op::ConstU32(10)},
                        Instruction{id:302,op:Op::Slice(2,300,301)},
                    ]);
                    q.terminator=Terminator::Jump{target:"prod_entry".into(),args:if masked{vec![mask,302]}else{vec![302]}};
                }
                "invalid"=>q.instructions[0].op=literal(b""),
                _=>{}
            }
        }
        let mut prod=b39_prefix_repair_root(tool,&[],true);
        let blocks=&mut prod.functions[0].blocks;
        if masked{
            let mut graph=b39_masked_data_graph();
            let decide=blocks.iter_mut().find(|q|q.id=="decide").unwrap();
            let Terminator::Branch{if_false,false_args,..}=&mut decide.terminator else{unreachable!()};
            *if_false="mask_first_gate".into();
            *false_args=vec![81,90,2];
            // Carry the first batch until the proof succeeds or a mismatch forces repair.
            for mut q in graph.functions.remove(0).blocks{
                if !(q.id.starts_with("feature_")||q.id.starts_with("mask_")){continue;}
                q.params.insert(0,Param{id:81,ty:Type::Bytes});
                b39_visit_edges(&mut q,|target,args|match target.as_str(){
                    "changed"=>{*target="repair_exec".into();*args=vec![2];}
                    "equivalent"=>{*target="second_exec".into();*args=vec![2,81];}
                    _=>args.insert(0,81)
                });
                blocks.push(q);
            }
        }
        for q in blocks.iter_mut(){
            if q.id=="entry"{q.params.clear();}
            if q.id.ends_with("_exec"){
                // Replace the fixed rule literal with the descriptor carried on VM edges.
                q.instructions.retain(|i|i.id!=13);
                let concat=q.instructions.iter_mut().find(|i|i.id==16).unwrap();
                assert!(matches!(concat.op,Op::Concat(13,15)));
                concat.op=Op::Concat(98,15);
            }
            q.id=format!("prod_{}",q.id);
            q.params.insert(0,Param{id:98,ty:Type::Bytes});
            if masked{q.params.insert(0,Param{id:99,ty:Type::U32});}
            b39_visit_edges(q,|target,args|{
                *target=format!("prod_{target}");
                args.insert(0,98);if masked{args.insert(0,99);}
            });
        }
        root.append(blocks);
        p.validate().expect("B39 runtime repair graph");p
    }

    fn b39_visit_edges(q:&mut Block,edge:impl Fn(&mut String,&mut Vec<u32>)){
        match &mut q.terminator{
            Terminator::Jump{target,args}=>edge(target,args),
            Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                edge(if_true,true_args);edge(if_false,false_args);
            }
            Terminator::RepeatBounded{body,body_args,done,done_args,..}|
            Terminator::RepeatScoped{body,body_args,done,done_args,..}=>{
                edge(body,body_args);edge(done,done_args);
            }
            Terminator::Yield{next,next_args,..}=>edge(next,next_args),
            Terminator::Return{..}=>{}
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_masked_repair(){
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(28,[0,0,1,2,0,1]),
            (0,[0,0,0,0,0,0]),(53,[1,3,0,1,1,2])]{
            b39_measure_dependency_repair_matrix(vec![4,5],ordinal,edits,RepairCases::Runtime);
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_resident_masked_repair(){
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(28,[0,0,1,2,0,1]),
            (0,[0,0,0,0,0,0]),(53,[1,3,0,1,1,2])]{
            b39_measure_dependency_repair_matrix(vec![4,5],ordinal,edits,RepairCases::Resident);
        }
    }
