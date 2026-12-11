
    // B39f.4d: exact two-survivor discrimination. Input has the same
    // prior4||live9||query layout as sparse prior-agreement scoring.
    // Output 0 = not exactly two live descriptors; 1 = equal predictions;
    // 2 = differing predictions. No truth label is needed to score a query.
    fn b39_pair_disagreement_tool()->Program{
        let mut p=b39_sparse_prior_agreement_tool();
        let blocks=&mut p.functions[0].blocks;
        let u=|id|Param{id,ty:Type::U32};
        let i=|id,op|Instruction{id,op};
        // XOR of exactly two predictions is zero iff they are equal.
        // Track cardinality independently: zero or many must not be
        // mistaken for a pair. All live bits are still traversed.
        for q in blocks.iter_mut(){
            if q.id=="entry"{
                if let Terminator::Jump{args,..}=&mut q.terminator{args.push(1);}else{unreachable!()}
                continue;
            }
            q.params.push(u(79));
            if q.id=="bit_count"{
                q.instructions=vec![i(10,Op::ConstU32(1)),i(77,Op::Xor(72,76)),i(78,Op::Add(79,10))];
                q.terminator=Terminator::Jump{target:"bits".into(),args:vec![22,50,44,71,77,73,74,78]};
                continue;
            }
            if q.id=="done"{
                q.instructions=vec![i(10,Op::ConstU32(2)),i(11,Op::EqU32(79,10))];
                q.terminator=Terminator::Branch{condition:11,if_true:"pair_compare".into(),true_args:vec![72],
                    if_false:"pair_invalid".into(),false_args:vec![]};
                continue;
            }
            match &mut q.terminator{
                Terminator::Jump{args,..}=>args.push(79),
                Terminator::Branch{true_args,false_args,..}=>{true_args.push(79);false_args.push(79);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{
                    body_args.push(79);done_args.push(79);
                },
                _=>unreachable!()
            }
        }
        blocks.extend([
            Block{id:"pair_compare".into(),params:vec![u(72)],instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(72,10))],
                terminator:Terminator::Branch{condition:11,if_true:"pair_equal".into(),true_args:vec![],if_false:"pair_different".into(),false_args:vec![]}},
            Block{id:"pair_invalid".into(),params:vec![],instructions:vec![i(1,Op::ConstU32(0))],terminator:Terminator::Return{value:1}},
            Block{id:"pair_equal".into(),params:vec![],instructions:vec![i(1,Op::ConstU32(1))],terminator:Terminator::Return{value:1}},
            Block{id:"pair_different".into(),params:vec![],instructions:vec![i(1,Op::ConstU32(2))],terminator:Terminator::Return{value:1}},
        ]);
        p.validate().expect("B39 exact pair disagreement");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_pair_disagreement(){
        let tool=b39_pair_disagreement_tool();let hash=tool.content_hash().unwrap();
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        for ordinal in [1usize,10]{
            let prior=b39_ordinal_rule(ordinal);
            let truth=|x:&[u8]|b39_rule_value(prior,x)+2*u32::from(*x.last().unwrap());
            let pred=|row:usize,k:usize,x:&[u8]|{
                let mut d=prior.to_vec();
                if row==0{d.extend([(k/4) as u8,(k%4) as u8]);b39_append_expression_value(&d,x)}
                else{let a=row-1;d.extend([(a/4) as u8,(a%4) as u8,(k/4) as u8,(k%4) as u8]);b39_double_expression_value(&d,x)}
            };
            // Host reconstructs the six-evidence mask for isolated calibration.
            // The scorer receives the mask, not the two descriptors or labels.
            let mut live=vec![0u8;9];
            for row in 0..9{for k in 0..8{
                if obs.iter().all(|x|pred(row,k,x)==truth(x)){live[row]|=1<<k;}
            }}
            assert_eq!(live.iter().map(|b|b.count_ones()).sum::<u32>(),2);
            assert_eq!(live[0],0);
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
            let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;let mut scores=vec![];
            for x in &menu{
                let mut ys=std::collections::BTreeSet::new();
                for row in 0..9{for k in 0..8{if live[row]&(1<<k)!=0{ys.insert(pred(row,k,x));}}}
                let mut input=prior.to_vec();input.extend(&live);input.extend(x);
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(ys.len() as u32));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;scores.push(ys.len());
            }
            let chosen=menu.iter().enumerate().find(|(k,x)|scores[*k]==2&&!obs.contains(x)).unwrap().0;
            assert_eq!(chosen,1);
            // The empty, singleton and three-bit controls must not be
            // interpreted as a valid discriminating pair.
            let mut one=vec![0u8;9];one[4]=8;
            let mut three=live.clone();three[0]=1;
            let positive_cost=fees;
            for mask in [vec![0u8;9],one,three]{
                let mut input=prior.to_vec();input.extend(mask);input.extend(&menu[chosen]);
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(0));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
            }
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_PAIR_DISAGREEMENT ordinal={ordinal} scores={scores:?} chosen={:?} setup_A={setup} menu_total_A={positive_cost} control_total_A={fees} tool_B={} replay=true",menu[chosen],tool.canonical_bytes().len());
        }
    }
