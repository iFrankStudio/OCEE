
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


    // B39f.4e: bounded pair-only recovery arm. Reuse the genuine six-label
    // record, choose the first fresh discriminating menu input, intersect
    // one new observation, then independently verify all seven labels.
    fn b39_pair_recovery_root(old:&str,selector:&str,verify:&str,pair:&str,filter:&str)->Program{
        let mut p=b39_bound_recovery_root(old,selector,verify,None);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ctx=||vec![b(80),b(90),b(70),u(71)];
        let args=||vec![80,90,70,71];
        let q=blocks.iter_mut().find(|q|q.id=="single_gate").unwrap();
        q.terminator=guard(13,"pair_init",vec![80,90,70]);
        let q=blocks.iter_mut().find(|q|q.id=="verify_loop").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut q.terminator{*limit=7;}else{unreachable!()}
        // Replace selector entry with a direct selection on the incrementally
        // updated mask, not another full scan of the original observations.
        let q=blocks.iter_mut().find(|q|q.id=="select").unwrap();
        q.params=vec![b(80),b(90),b(70)];
        q.instructions=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(8)),i(12,Op::Slice(80,10,11)),
            i(13,Op::Concat(90,12)),i(14,literal(selector.as_bytes()))];
        blocks.extend([
            block("pair_init",vec![b(80),b(90),b(70)],vec![i(10,Op::ConstU32(36)),i(11,Op::ConstU32(9)),
                i(81,Op::Slice(80,10,11)),i(71,Op::ConstU32(0))],jump("pair_loop",vec![81,90,70,71])),
            block("pair_loop",ctx(),vec![],Terminator::RepeatBounded{limit:4,body:"pair_menu".into(),body_args:args(),done:"failed".into(),done_args:vec![]}),
            block("pair_menu",ctx(),vec![i(10,literal(&[2,0,3,0,2,0,5,0,3,1,0,7,3,1,2,7])),
                i(11,Op::Add(71,71)),i(12,Op::Add(11,11)),i(13,Op::ByteAt(10,12)),i(14,Op::ConstU32(1)),i(15,Op::Add(12,14)),
                i(83,Op::Slice(10,15,13)),i(72,Op::Add(71,14))],jump("fresh_0",vec![80,90,70,72,83])),
        ]);
        // Exact freshness checks, bounded by the six-label contract.
        for k in 0..6u32{
            let next=if k==5{"pair_call".into()}else{format!("fresh_{}",k+1)};
            blocks.push(block(&format!("fresh_{k}"),vec![b(80),b(90),b(70),u(71),b(83)],vec![
                i(10,Op::ConstU32(k)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),i(14,Op::EqBytes(13,83))],
                Terminator::Branch{condition:14,if_true:"pair_loop".into(),true_args:args(),if_false:next,false_args:vec![80,90,70,71,83]}));
        }
        blocks.extend([
            block("pair_call",vec![b(80),b(90),b(70),u(71),b(83)],vec![i(10,Op::Concat(90,80)),i(11,Op::Concat(10,83)),i(12,literal(pair.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"pair_ok",vec![80,90,70,71,83])),
            block("pair_ok",vec![b(80),b(90),b(70),u(71),b(83),b(2)],ok(),guard(13,"pair_result",vec![80,90,70,71,83,2])),
            block("pair_result",vec![b(80),b(90),b(70),u(71),b(83),b(2)],vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(2)),i(15,Op::EqU32(13,14))],
                Terminator::Branch{condition:15,if_true:"pair_request".into(),true_args:vec![80,90,70,83],if_false:"pair_nondiscriminating".into(),false_args:vec![80,90,70,71,13]}),
            block("pair_nondiscriminating",vec![b(80),b(90),b(70),u(71),u(73)],vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(73,10))],
                guard(11,"pair_loop",args())),
            block("pair_request",vec![b(80),b(90),b(70),b(83)],vec![i(10,literal(B39_EXPANSION_QUERY.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![10,83,11],"pair_written",vec![80,90,70,83])),
            block("pair_written",vec![b(80),b(90),b(70),b(83),b(2)],ok(),guard(13,"pair_read",vec![80,90,70,83])),
            block("pair_read",vec![b(80),b(90),b(70),b(83)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"pair_status",vec![80,90,70,83])),
            block("pair_status",vec![b(80),b(90),b(70),b(83),b(2)],status(),guard(12,"pair_bind",vec![80,90,70,83,2])),
            block("pair_bind",vec![b(80),b(90),b(70),b(83),b(2)],{
                let mut v=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(84,Op::Slice(2,11,12)),
                    i(20,Op::ConstU32(6)),i(21,Op::JsonIndex(84,20)),i(22,literal(b"input")),i(23,Op::JsonFieldBytes(21,22)),i(24,Op::EqBytes(23,83))];
                let mut before=vec![];let mut after=vec![];
                for k in 0..6u32{let n=100+3*k;v.extend([i(n,Op::ConstU32(k)),i(n+1,Op::JsonIndex(70,n)),i(n+2,Op::JsonIndex(84,n))]);before.push(n+1);after.push(n+2);}
                v.extend([i(150,Op::Concat4(before[0],before[1],before[2],before[3])),i(151,Op::Concat(before[4],before[5])),
                    i(152,Op::Concat(150,151)),i(153,Op::Concat4(after[0],after[1],after[2],after[3])),
                    i(154,Op::Concat(after[4],after[5])),i(155,Op::Concat(153,154)),i(156,Op::EqBytes(152,155))]);v
            },guard(24,"pair_prefix",vec![80,90,84,21,156])),
            block("pair_prefix",vec![b(80),b(90),b(70),b(21),Param{id:156,ty:Type::Bool}],vec![],
                guard(156,"pair_filter",vec![80,90,70,21])),
            block("pair_filter",vec![b(80),b(90),b(70),b(21)],vec![i(10,Op::Concat(90,21)),i(11,literal(filter.as_bytes()))],
                y(WorldCall::Exec,vec![11,10],"pair_filter_ok",vec![80,90,70])),
            block("pair_filter_ok",vec![b(80),b(90),b(70),b(2)],ok(),guard(13,"pair_filter_decode",vec![80,90,70,2])),
            block("pair_filter_decode",vec![b(80),b(90),b(70),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"Bytes")),i(85,Op::JsonFieldBytes(11,12)),i(13,Op::Len(85)),i(14,Op::ConstU32(9)),i(15,Op::EqU32(13,14))],
                guard(15,"pair_intersect",vec![80,90,70,85])),
            block("pair_intersect",vec![b(80),b(90),b(70),b(85)],{
                let mut v=vec![];let mut bytes=vec![];
                for k in 0..9u32{let n=100+5*k;v.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),i(n+2,Op::ByteAt(85,n)),
                    i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);bytes.push(n+4);}
                v.extend([i(200,Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3])),i(201,Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7])),
                    i(202,Op::Concat(200,201)),i(203,Op::Concat(202,bytes[8]))]);v
            },jump("select",vec![203,90,70]))
        ]);
        p.validate().expect("B39 pair recovery");p
    }


    // B39f.4i: one common two-depth consumer chooses direct recovery or
    // an additional probe from the actual bound survivor cardinality.
    // Nonzero shallow mask is still outside this module's contract.
    fn b39_adaptive_double_recovery_root(old:&str,selector:&str,verify:&str,pair:&str,filter:&str)->Program{
        let mut p=b39_pair_recovery_root(old,selector,verify,pair,filter);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="pair_init").unwrap();
        q.instructions.truncate(3);
        // Count all 9 bytes (the preceding gate guarantees single=0).
        // Static table contains only byte population counts.
        let table=(0..=255u32).map(|v|v.count_ones() as u8).collect::<Vec<_>>();
        q.instructions.extend([i(10+10,literal(&table)),i(21,Op::ConstU32(0))]);
        let mut n=100u32;let mut count=21;
        for k in 0..9u32{
            q.instructions.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(81,n)),i(n+2,Op::ByteAt(20,n+1)),i(n+3,Op::Add(count,n+2))]);
            count=n+3;n+=4;
        }
        q.instructions.extend([i(22,Op::ConstU32(1)),i(23,Op::EqU32(count,22)),i(75,Op::ConstU32(6))]);
        q.terminator=Terminator::Branch{condition:23,if_true:"select".into(),true_args:vec![81,90,70,75],
            if_false:"adaptive_pair_gate".into(),false_args:vec![81,90,70,count]};
        blocks.push(Block{id:"adaptive_pair_gate".into(),params:vec![b(80),b(90),b(70),u(73)],
            instructions:vec![i(10,Op::ConstU32(2)),i(11,Op::EqU32(73,10)),i(71,Op::ConstU32(0))],
            terminator:Terminator::Branch{condition:11,if_true:"pair_loop".into(),true_args:vec![80,90,70,71],
                if_false:"failed".into(),false_args:vec![]}});
        let q=blocks.iter_mut().find(|q|q.id=="pair_intersect").unwrap();
        q.instructions.push(i(75,Op::ConstU32(7)));
        if let Terminator::Jump{args,..}=&mut q.terminator{args.push(75);}else{unreachable!()}
        // Preserve the evidence count across yields (before feedback).
        // The seven-iteration bound remains a hard limit; direct recovery
        // reaches the same publication block after exactly six checks.
        for name in ["select","select_ok","select_decode","verify_loop","verify_call","verify_ok","verify_compare"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            if let Some(pos)=q.params.iter().position(|p|p.id==2){q.params.insert(pos,u(75));}else{q.params.push(u(75));}
            match &mut q.terminator{
                Terminator::Yield{next_args,..}=>next_args.push(75),
                Terminator::Branch{true_args,..}=>{
                    if let Some(pos)=true_args.iter().position(|&id|id==2){true_args.insert(pos,75);}else{true_args.push(75);}
                },
                Terminator::RepeatBounded{body_args,..}=>body_args.push(75),
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="verify_call").unwrap();
        q.id="verify_call_actual".into();
        blocks.push(Block{id:"verify_call".into(),params:vec![b(70),b(90),u(71),u(75)],
            instructions:vec![i(10,Op::EqU32(71,75))],
            terminator:Terminator::Branch{condition:10,if_true:"save".into(),true_args:vec![90],
                if_false:"verify_call_actual".into(),false_args:vec![70,90,71,75]}});
        p.validate().expect("B39 adaptive double recovery");p
    }


    // B39f.4j: explicit descriptor length followed by descriptor and input.
    // Both depths share feature extraction and the first edit. The length
    // byte is transport metadata, never part of the published descriptor.
    fn b39_shared_depth_interpreter()->Program{
        let mut p=b39_append_expression_interpreter(true);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let q=blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        q.id="shared_eval".into();q.params.extend([u(70)]);
        q.instructions.iter_mut().find(|i|i.id==7).unwrap().op=Op::Add(70,1);
        if let Terminator::Branch{true_args,false_args,..}=&mut q.terminator{
            true_args.extend([0,70,19]);false_args.extend([0,70,19]);
        }else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="append").unwrap();
        q.params.extend([b(0),u(70),b(19)]);
        q.terminator=Terminator::Branch{condition:48,if_true:"shared_depth".into(),true_args:vec![45,0,70,19],
            if_false:"shared_depth".into(),false_args:vec![46,0,70,19]};
        blocks.splice(0..0,[Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
            i(1,Op::ConstU32(0)),i(2,Op::ByteAt(0,1)),i(3,Op::ConstU32(1)),i(4,Op::Len(0)),
            i(5,Op::Sub(4,3)),i(6,Op::Slice(0,3,5))],
            terminator:Terminator::Jump{target:"shared_eval".into(),args:vec![6,2]}}]);
        blocks.extend([
            Block{id:"shared_depth".into(),params:vec![u(49),b(0),u(70),b(19)],instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::EqU32(70,10))],
                terminator:Terminator::Branch{condition:11,if_true:"done".into(),true_args:vec![49],
                    if_false:"shared_second".into(),false_args:vec![49,0,19]}},
            Block{id:"shared_second".into(),params:vec![u(49),b(0),b(19)],instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::ConstU32(7)),i(12,Op::ByteAt(0,10)),i(13,Op::ByteAt(0,11)),
                i(14,Op::ByteAt(19,13)),i(15,Op::Add(49,14)),i(16,Op::Xor(49,14)),i(17,Op::ConstU32(0)),i(18,Op::EqU32(12,17))],
                terminator:Terminator::Branch{condition:18,if_true:"done".into(),true_args:vec![15],
                    if_false:"done".into(),false_args:vec![16]}}
        ]);
        p.validate().expect("B39 shared depth interpreter");p
    }

    // Unified recovery graph. A unique shallow descriptor uses the same
    // verification and publication blocks as direct/deferred deep selection.
    // Multiple shallow survivors still reject rather than choosing by bias.
    fn b39_unified_recovery_root(old:&str,selector:&str,verify:&str,pair:&str,filter:&str)->Program{
        let mut p=b39_adaptive_double_recovery_root(old,selector,verify,pair,filter);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="single_gate").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut q.terminator{
            *if_false="shallow_unique".into();*false_args=vec![90,70,11];
        }else{unreachable!()}
        let table=(0..=255u32).map(|n|if n==0{0}else{n.trailing_zeros() as u8}).collect::<Vec<_>>();
        blocks.extend([
            Block{id:"shallow_unique".into(),params:vec![b(90),b(70),u(73)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Sub(73,10)),i(12,Op::And(73,11)),
                i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"shallow_build".into(),true_args:vec![90,70,73],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"shallow_build".into(),params:vec![b(90),b(70),u(73)],instructions:vec![
                i(10,literal(&table)),i(11,Op::ByteAt(10,73)),i(12,Op::ConstU32(4)),i(13,Op::Div(11,12)),
                i(14,Op::Mod(11,12)),i(15,Op::PackByte(13)),i(16,Op::PackByte(14)),i(17,Op::Concat(15,16)),
                i(91,Op::Concat(90,17)),i(71,Op::ConstU32(0)),i(75,Op::ConstU32(6))],
                terminator:Terminator::Jump{target:"verify_loop".into(),args:vec![70,91,71,75]}}
        ]);
        for (name,argument) in [("verify_call_actual",82u32),("produce_call",19u32)]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.instructions.extend([i(300,Op::Len(90)),i(301,Op::PackByte(300)),i(302,Op::Concat(301,argument))]);
            if let Terminator::Yield{args,..}=&mut q.terminator{args[1]=302;}else{unreachable!()}
        }
        p.validate().expect("B39 shared-depth adaptive recovery");p
    }


    // B39f.4q isolated representation study: reuse the same base/feature
    // extraction and first edit, then fold up to two additional edits.
    // Valid input contract: length tag 6/8/10, legal descriptors, nonempty
    // input <=255 bytes. This is not installed in the lifecycle organism.
    fn b39_folded_depth_interpreter()->Program{
        let mut p=b39_shared_depth_interpreter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let ctx=||vec![u(49),b(0),u(70),b(19),u(74)];
        let args=||vec![49,0,70,19,74];
        let q=blocks.iter_mut().find(|q|q.id=="shared_depth").unwrap();
        q.instructions=vec![i(74,Op::ConstU32(6))];
        q.terminator=Terminator::Jump{target:"fold_loop".into(),args:args()};
        blocks.retain(|q|q.id!="shared_second");
        blocks.extend([
            Block{id:"fold_loop".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:2,body:"fold_check".into(),body_args:args(),
                    done:"done".into(),done_args:vec![49]}},
            Block{id:"fold_check".into(),params:ctx(),instructions:vec![i(10,Op::EqU32(74,70))],
                terminator:Terminator::Branch{condition:10,if_true:"done".into(),true_args:vec![49],
                    if_false:"fold_edit".into(),false_args:args()}},
            Block{id:"fold_edit".into(),params:ctx(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Add(74,10)),i(12,Op::ByteAt(0,74)),i(13,Op::ByteAt(0,11)),
                i(14,Op::ByteAt(19,13)),i(15,Op::Add(49,14)),i(16,Op::Xor(49,14)),
                i(17,Op::ConstU32(0)),i(18,Op::EqU32(12,17)),i(75,Op::Add(11,10))],
                terminator:Terminator::Branch{condition:18,if_true:"fold_loop".into(),true_args:vec![15,0,70,19,75],
                    if_false:"fold_loop".into(),false_args:vec![16,0,70,19,75]}}
        ]);
        p.validate().expect("B39 bounded folded depth interpreter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_folded_interpreter(){
        let tool=b39_folded_depth_interpreter();let hash=tool.content_hash().unwrap();
        let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
        let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
        let setup=fees;let prior=b39_ordinal_rule(1);
        for edits in [vec![0u8,3],vec![1,3,0,3],vec![0,3,0,3,0,3],vec![0,3,1,3,0,3]]{
            let mut d=prior.to_vec();d.extend(&edits);
            let before=fees;
            for x in [vec![0,3],vec![0,5],vec![1,2,7],vec![255;192]]{
                let features=[x.len() as u32,x.iter().fold(0u8,|a,&b|a^b) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let expected=edits.chunks_exact(2).fold(b39_rule_value(prior,&x),|y,e|{
                    let v=features[e[1] as usize];if e[0]==0{y+v}else{y^v}
                });
                let mut input=vec![d.len() as u8];input.extend(&d);input.extend(&x);
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            }
            println!("B39_FOLDED_INTERPRETER edits={edits:?} correct=4 setup_A={setup} exec_A={} tool_B={} replay=true",fees-before,tool.canonical_bytes().len());
        }
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    }


    // B39f.4r: one sample, exact third-depth incremental filter.
    // B39f.4t: four prefix rows per call, bounded by the existing VM gas cap.
    // B39f.4v: compact batch transport and shared first-edit prediction.
    // Input prior4 || batch_live4 || row_start (0,4,...,60) || JSON example.
    // Return only the selected four rows, in the same order. Bit (8*a+b)*8+c denotes
    // three ordered edits a,b,c; each edit is op*4+feature. Generate
    // prefix predictions in the VM, never accept host predictions.
    // Valid prior and nonempty <=255-byte input, arbitrary U32 label.
    fn b39_third_live_filter()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let targets=200..208u32;
        let ctx=||{let mut p=vec![b(22),u(44),u(12),b(70),b(71),u(72)];p.extend(targets.clone().map(u));p};
        let args=||{let mut a=vec![22,44,12,70,71,72];a.extend(targets.clone());a};
        let carry=|mut a:Vec<u32>|{a.extend(targets.clone());a};
        let entry=&mut blocks[0];
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(9);
        entry.instructions.extend([i(76,Op::ConstU32(4)),i(70,Op::Slice(0,76,76)),
            i(71,literal(&[0u8;4])),i(78,Op::ConstU32(8)),i(72,Op::ByteAt(0,78)),
            // A four-row aligned batch never crosses a first-edit boundary.
            i(79,Op::Div(72,78)),i(80,Op::Div(79,76)),i(81,Op::Mod(79,76)),
            i(82,Op::ByteAt(22,81)),i(83,Op::Add(44,82)),i(84,Op::Xor(44,82)),
            i(85,Op::Sub(1,80)),i(86,Op::ConstU32(u32::MAX)),i(87,Op::Xor(85,86)),
            i(88,Op::And(83,87)),i(89,Op::And(84,85)),i(90,Op::Add(88,89))]);
        // B39f.4w: invert the final edit once per batch. For legal
        // inputs all forward predictions are <2048; modulo 2048
        // subtraction and XOR therefore preserve exact equality.
        entry.instructions.push(i(91,Op::ConstU32(2047)));
        for (k,feature) in [13u32,14,15,17].into_iter().enumerate(){
            let k=k as u32;
            entry.instructions.extend([i(100+k,Op::Sub(12,feature)),
                i(200+k,Op::And(100+k,91)),i(204+k,Op::Xor(12,feature))]);
        }
        entry.terminator=Terminator::Branch{condition:48,if_true:"third_scan".into(),true_args:carry(vec![22,90,12,70,71,72]),if_false:"empty".into(),false_args:vec![]};
        blocks.retain(|q|q.id!="compare");
        blocks.iter_mut().find(|q|q.id=="empty").unwrap().instructions[0].op=literal(&[0u8;4]);
        let mut calc=vec![i(10,Op::ConstU32(8)),i(11,Op::ConstU32(4)),i(13,Op::ConstU32(0)),
            i(14,Op::ConstU32(1)),i(15,Op::ConstU32(u32::MAX)),i(16,Op::ConstU32(0x80000000)),
            i(18,Op::Mod(72,10))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;calc.push(i(id,op));id};
        let mut acc=44;
        for edit in [18]{
            let kind=emit(Op::Div(edit,11));let feature=emit(Op::Mod(edit,11));
            let v=emit(Op::ByteAt(22,feature));let add=emit(Op::Add(acc,v));let xor=emit(Op::Xor(acc,v));
            let mask=emit(Op::Sub(13,kind));let inv=emit(Op::Xor(mask,15));
            let a=emit(Op::And(add,inv));let x=emit(Op::And(xor,mask));acc=emit(Op::Add(a,x));
        }
        let mut flags=vec![];
        for target in targets.clone(){
            let diff=emit(Op::Xor(acc,target));let minus=emit(Op::Sub(diff,14));flags.push(emit(Op::Div(minus,16)));
        }
        let mut packed=flags[7];
        for &flag in flags[..7].iter().rev(){let d=emit(Op::Add(packed,packed));packed=emit(Op::Add(d,flag));}
        let live=emit(Op::And(packed,73));let local=emit(Op::Mod(72,11));let updated=emit(Op::ReplaceByte(71,local,live));
        let mut row_ctx=ctx();row_ctx.push(u(73));let mut row_args=args();row_args.push(73);
        blocks.extend([
            Block{id:"third_scan".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:4,body:"third_member".into(),body_args:args(),
                    done:"third_done".into(),done_args:vec![71]}},
            Block{id:"third_member".into(),params:ctx(),instructions:vec![i(12+100,Op::ConstU32(4)),i(113,Op::Mod(72,112)),i(73,Op::ByteAt(70,113)),i(10,Op::ConstU32(0)),i(11,Op::EqU32(73,10))],
                terminator:Terminator::Branch{condition:11,if_true:"third_next".into(),true_args:args(),if_false:"third_predict".into(),false_args:row_args}},
            Block{id:"third_predict".into(),params:row_ctx,instructions:calc,
                terminator:Terminator::Jump{target:"third_next".into(),args:carry(vec![22,44,12,70,updated,72])}},
            Block{id:"third_next".into(),params:ctx(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(72,10))],
                terminator:Terminator::Jump{target:"third_scan".into(),args:carry(vec![22,44,12,70,71,11])}},
            Block{id:"third_done".into(),params:vec![b(71)],instructions:vec![],terminator:Terminator::Return{value:71}}
        ]);
        p.validate().expect("B39 third live incremental filter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_filter(){
        let tool=b39_third_live_filter();let hash=tool.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
        let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
        let setup=fees;let mut live=vec![255u8;64];
        // Begin with the actual falsifying observation, then check the
        // other five bound labels and finally a discriminating fresh one.
        for x in [vec![0,3],vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,5]]{
            let last=u32::from(*x.last().unwrap());let output=b39_rule_value(prior,&x)+3*last;
            let e=TransformExample{input:x.clone(),output};
            let before=live.iter().map(|v|v.count_ones()).sum::<u32>();
            let features=[x.len() as u32,x.iter().fold(0u8,|a,&b|a^b) as u32,u32::from(x[0]),last];
            let mut expected=live.clone();
            for n in 0..512usize{
                let pred=[n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,&x),|y,&k|{
                    let v=features[k%4];if k<4{y+v}else{y^v}
                });
                if pred!=output{expected[n/8]&=!(1u8<<(n%8));}
            }
            let mut merged=vec![0u8;64];let mut calls=0usize;let start_fee=fees;
            for row in (0..64usize).step_by(4){
                if live[row..row+4].iter().all(|&v|v==0){continue;}
                let mut input=prior.to_vec();input.extend(&live[row..row+4]);input.push(row as u8);input.extend(serde_json::to_vec(&e).unwrap());
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"third filter x={x:?} row={row} before={before} fees={fees}");
                let partial=expected[row..row+4].to_vec();
                let actual=serde_json::from_slice::<Value>(&t.payload).unwrap();assert_eq!(actual,Value::Bytes(partial));
                if let Value::Bytes(v)=actual{merged[row..row+4].copy_from_slice(&v);}else{unreachable!()}
                fees+=t.gas_charged+t.vm_gas_charged;calls+=1;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);assert_eq!(t.a_credited,0);
            }
            assert_eq!(merged,expected);live=merged;
            println!("B39_THIRD_FILTER x={x:?} before={before} after={} setup_A={setup} calls={calls} sample_A={} total_A={fees} tool_B={} replay=true",live.iter().map(|v|v.count_ones()).sum::<u32>(),fees-start_fee,tool.canonical_bytes().len());
        }
        let ordinals=(0..512usize).filter(|&n|live[n/8]&(1u8<<(n%8))!=0).collect::<Vec<_>>();
        assert_eq!(ordinals,vec![3*64+3*8+3]);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    }


    // B39f.4s: decode zero, one or two surviving third-depth descriptors.
    // Input prior4 || mask64; output empty / 10B / 20B in ordinal order.
    // A one-byte marker [3] means >2 survivors: never truncate to a pair.
    // Only the bit-position table is static; descriptors are built in VM.
    fn b39_third_pair_selector()->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let ctx=||vec![b(0),b(1),b(2),b(3),u(4)];
        let args=||vec![0,1,2,3,4];
        let row_ctx=||{let mut p=ctx();p.push(u(5));p};
        let row_args=||vec![0,1,2,3,4,5];
        let table=(0..=255u32).map(|n|if n==0{0}else{n.trailing_zeros() as u8}).collect::<Vec<_>>();
        let mut calc=vec![i(10,Op::ConstU32(8)),i(11,Op::ConstU32(4)),
            i(12,Op::Div(4,10)),i(13,Op::Mod(4,10)),i(14,Op::ByteAt(2,5))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;calc.push(i(id,op));id};
        let mut d=0;
        for edit in [12,13,14]{
            let kind=emit(Op::Div(edit,11));let feature=emit(Op::Mod(edit,11));
            let a=emit(Op::PackByte(kind));let b=emit(Op::PackByte(feature));
            let pair=emit(Op::Concat(a,b));d=emit(Op::Concat(d,pair));
        }
        let out=emit(Op::Concat(3,d));
        let one=emit(Op::ConstU32(1));let minus=emit(Op::Sub(5,one));let rest=emit(Op::And(5,minus));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ConstU32(4)),i(12,Op::ConstU32(64)),
                    i(13,Op::Slice(0,10,11)),i(1,Op::Slice(0,11,12)),i(2,literal(&table)),i(3,literal(b"")),i(4,Op::ConstU32(0))],
                    terminator:Terminator::Jump{target:"scan".into(),args:vec![13,1,2,3,4]}},
                Block{id:"scan".into(),params:ctx(),instructions:vec![],
                    terminator:Terminator::RepeatBounded{limit:64,body:"row".into(),body_args:args(),done:"done".into(),done_args:vec![3]}},
                Block{id:"row".into(),params:ctx(),instructions:vec![i(5,Op::ByteAt(1,4))],
                    terminator:Terminator::Jump{target:"bits".into(),args:row_args()}},
                Block{id:"bits".into(),params:row_ctx(),instructions:vec![],
                    terminator:Terminator::RepeatScoped{limit:3,aggregate_limit:192,scope:4,body:"check".into(),body_args:row_args(),
                        done:"advance".into(),done_args:args()}},
                Block{id:"check".into(),params:row_ctx(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(5,10))],
                    terminator:Terminator::Branch{condition:11,if_true:"advance".into(),true_args:args(),if_false:"cap".into(),false_args:row_args()}},
                Block{id:"cap".into(),params:row_ctx(),instructions:vec![i(10,Op::Len(3)),i(11,Op::ConstU32(20)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"many".into(),true_args:vec![],if_false:"decode".into(),false_args:row_args()}},
                Block{id:"decode".into(),params:row_ctx(),instructions:calc,
                    terminator:Terminator::Jump{target:"bits".into(),args:vec![0,1,2,out,4,rest]}},
                Block{id:"advance".into(),params:ctx(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(4,10))],
                    terminator:Terminator::Jump{target:"scan".into(),args:vec![0,1,2,3,11]}},
                Block{id:"many".into(),params:vec![],instructions:vec![i(10,literal(&[3u8]))],
                    terminator:Terminator::Return{value:10}},
                Block{id:"done".into(),params:vec![b(3)],instructions:vec![],terminator:Terminator::Return{value:3}}
            ]}]};
        p.validate().expect("B39 third-depth pair selector");p
    }


    // B39f.5v: skip aligned empty eight-row groups before decoding live bits.
    // No change to ordering, cardinality cap, or the original 512 identities.
    fn b39_grouped_third_pair_selector()->Program{
        let mut p=b39_third_pair_selector();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let ctx=blocks.iter().find(|q|q.id=="scan").unwrap().params.clone();
        let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        let q=blocks.iter_mut().find(|q|q.id=="scan").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut q.terminator{*body="scan_end".into();}else{unreachable!()}
        let branch=|condition,yes:&str,yes_args,no:&str,no_args|Terminator::Branch{condition,if_true:yes.into(),true_args:yes_args,if_false:no.into(),false_args:no_args};
        let mut skip_args=args.clone();skip_args[4]=12;
        blocks.extend([
            Block{id:"scan_end".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(64)),i(11,Op::EqU32(4,10))],
                terminator:branch(11,"done",vec![3],"scan_align",args.clone())},
            Block{id:"scan_align".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(7)),i(11,Op::And(4,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:branch(13,"scan_group",args.clone(),"row",args.clone())},
            Block{id:"scan_group".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(8)),i(11,Op::Slice(1,4,10)),i(12,literal(&[0u8;8])),i(13,Op::EqBytes(11,12))],
                terminator:branch(13,"skip_group",args.clone(),"row",args.clone())},
            Block{id:"skip_group".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(8)),i(12,Op::Add(4,10))],
                terminator:Terminator::Jump{target:"scan".into(),args:skip_args}}
        ]);
        p.validate().expect("B39 grouped third pair selector");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_pair_selector(){
        let prior=b39_ordinal_rule(1);
        for (kind,tool) in [("row",b39_third_pair_selector()),("grouped",b39_grouped_third_pair_selector())]{
        let hash=tool.content_hash().unwrap();
        let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
        let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
        let setup=fees;
        for ordinals in [vec![],vec![219usize],vec![219,251],vec![0,511],vec![510,511],vec![0,1,2],vec![0,255,511],vec![63,64],vec![64,127],vec![448,511],vec![64,128,192],(0..512).collect()]{
            let mut mask=vec![0u8;64];for &n in &ordinals{mask[n/8]|=1u8<<(n%8);}
            let mut expected=vec![];
            if ordinals.len()>2{expected.push(3);}else{for &n in &ordinals{
                expected.extend(&prior);for k in [n/64,(n/8)%8,n%8]{expected.extend([(k/4) as u8,(k%4) as u8]);}
            }}
            let mut input=prior.to_vec();input.extend(mask);
            let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected.clone()));
            let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert_eq!(t.a_credited,0);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            println!("B39_THIRD_PAIR_SELECTOR kind={kind} candidates={} result_B={} setup_A={setup} call_A={cost} total_A={fees} tool_B={} replay=true",ordinals.len(),expected.len(),tool.canonical_bytes().len());
        }
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        }
    }


    // B39f.4u: evaluate a decoded third-depth pair on an actual probe.
    // Input two legal 10B descriptors sharing a prior || nonempty probe
    // (<=255B). Return 1 for agreement, 2 for disagreement. No label input.
    fn b39_third_pair_score()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let entry=&mut blocks[0];
        entry.instructions.retain(|i|!matches!(i.id,8|9|11|12|45|46|47|48));
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(20);
        entry.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::Slice(0,5,7);
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;entry.instructions.push(i(id,op));id};
        let mut results=vec![];
        for start in [4u32,14]{
            let mut y=44;
            for offset in [start,start+2,start+4]{
                let k=emit(Op::ConstU32(offset));let f=emit(Op::ConstU32(offset+1));
                let op=emit(Op::ByteAt(0,k));let feature=emit(Op::ByteAt(0,f));
                let v=emit(Op::ByteAt(22,feature));
                let add=emit(Op::Add(y,v));let xor=emit(Op::Xor(y,v));
                let mask=emit(Op::Sub(1,op));let all=emit(Op::ConstU32(u32::MAX));let inv=emit(Op::Xor(mask,all));
                let a=emit(Op::And(add,inv));let x=emit(Op::And(xor,mask));y=emit(Op::Add(a,x));
            }
            results.push(y);
        }
        let same=emit(Op::EqU32(results[0],results[1]));
        entry.terminator=Terminator::Branch{condition:same,if_true:"agree".into(),true_args:vec![],if_false:"disagree".into(),false_args:vec![]};
        blocks.truncate(1);
        blocks.extend([
            Block{id:"agree".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(1))],terminator:Terminator::Return{value:10}},
            Block{id:"disagree".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(2))],terminator:Terminator::Return{value:10}}
        ]);
        p.functions[0].returns=Type::U32;
        p.validate().expect("B39 third-depth probe disagreement");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_pair_score(){
        let tool=b39_third_pair_score();let hash=tool.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
        let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
        let setup=fees;
        let mut scores=vec![];
        for x in [vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7],vec![255;192]]{
            let y=b39_rule_value(prior,&x);let v=u32::from(*x.last().unwrap());
            let expected=if y+v+v+v==((y+v)^v)+v{1}else{2};
            let mut input=prior.to_vec();input.extend([0,3,0,3,0,3]);
            input.extend(prior);input.extend([0,3,1,3,0,3]);input.extend(&x);
            let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
            fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);scores.push(expected);
        }
        assert_eq!(&scores[..4],&[1,2,1,2]);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("B39_THIRD_PAIR_SCORE scores={scores:?} setup_A={setup} total_A={fees} tool_B={} replay=true",tool.canonical_bytes().len());
    }


    // B39f.4x: isolated autonomous probe acquisition from a supplied
    // third-depth mask. No host candidate decoding or probe choice.
    // This root does not publish a recovered rule.
    const B39_THIRD_MASK:&str="/self/b39-third-mask";
    fn b39_third_probe_root(selector:&str,score:&str)->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let ctx=||vec![b(80),b(70),u(71)];
        let args=||vec![80,70,71];
        let probe_ctx=||vec![b(80),b(70),u(71),b(83)];
        let probe_args=||vec![80,70,71,83];
        let mut blocks=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_THIRD_MASK.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"mask_status",vec![])),
            block("mask_status",vec![b(2)],status(),guard(12,"mask_decode",vec![2])),
            block("mask_decode",vec![b(2)],{let mut v=strip(81);v.extend([i(20,Op::Len(81)),i(21,Op::ConstU32(68)),i(22,Op::EqU32(20,21))]);v},guard(22,"decode_call",vec![81])),
            block("decode_call",vec![b(81)],vec![i(10,literal(selector.as_bytes()))],y(WorldCall::Exec,vec![10,81],"decode_ok",vec![])),
            block("decode_ok",vec![b(2)],ok(),guard(13,"decode_pair",vec![2])),
            block("decode_pair",vec![b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(80,Op::JsonFieldBytes(11,12)),i(13,Op::Len(80)),i(14,Op::ConstU32(20)),i(15,Op::EqU32(13,14))],guard(15,"labels_read",vec![80])),
            block("labels_read",vec![b(80)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"labels_status",vec![80])),
            block("labels_status",vec![b(80),b(2)],status(),guard(12,"labels_decode",vec![80,2])),
            block("labels_decode",vec![b(80),b(2)],{let mut v=strip(70);v.push(i(71,Op::ConstU32(0)));v},jump("menu_loop",args())),
            block("menu_loop",ctx(),vec![],Terminator::RepeatBounded{limit:4,body:"menu".into(),body_args:args(),done:"failed".into(),done_args:vec![]}),
            block("menu",ctx(),vec![i(10,literal(&[2,0,3,0,2,0,5,0,3,1,0,7,3,1,2,7])),
                i(11,Op::Add(71,71)),i(12,Op::Add(11,11)),i(13,Op::ByteAt(10,12)),i(14,Op::ConstU32(1)),i(15,Op::Add(12,14)),
                i(83,Op::Slice(10,15,13)),i(72,Op::Add(71,14))],jump("fresh_0",vec![80,70,72,83])),
        ];
        // Six previously bound examples in this experimental contract.
        for k in 0..6u32{
            let next=if k==5{"score".into()}else{format!("fresh_{}",k+1)};
            blocks.push(block(&format!("fresh_{k}"),probe_ctx(),vec![i(10,Op::ConstU32(k)),i(11,Op::JsonIndex(70,10)),
                i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),i(14,Op::EqBytes(13,83))],
                Terminator::Branch{condition:14,if_true:"menu_loop".into(),true_args:args(),if_false:next,false_args:probe_args()}));
        }
        blocks.extend([
            block("score",probe_ctx(),vec![i(10,Op::Concat(80,83)),i(11,literal(score.as_bytes()))],y(WorldCall::Exec,vec![11,10],"score_ok",probe_args())),
            block("score_ok",{let mut p=probe_ctx();p.push(b(2));p},ok(),guard(13,"score_result",vec![80,70,71,83,2])),
            block("score_result",{let mut p=probe_ctx();p.push(b(2));p},vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),i(14,Op::ConstU32(2)),i(15,Op::EqU32(13,14))],
                Terminator::Branch{condition:15,if_true:"request".into(),true_args:vec![83],if_false:"score_agreement".into(),false_args:vec![80,70,71,13]}),
            block("score_agreement",{let mut p=ctx();p.push(u(13));p},vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(13,10))],guard(11,"menu_loop",args())),
            block("request",vec![b(83)],vec![i(10,literal(B39_EXPANSION_QUERY.as_bytes())),i(11,Op::ConstU32(u32::MAX))],y(WorldCall::Write,vec![10,83,11],"written",vec![])),
            block("written",vec![b(2)],ok(),guard(13,"done",vec![])),
            block("done",vec![],vec![i(1,Op::ConstU32(1))],Terminator::Return{value:1}),
            block("failed",vec![],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1})
        ]);
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 autonomous third probe selection");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_probe_root(){
        let decoder=b39_third_pair_selector();let dh=decoder.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let root=b39_third_probe_root(&dh,&sh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let truth=|x:&[u8]|b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
        let examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let labels=serde_json::to_vec(&examples).unwrap();
        let mut live=vec![0u8;64];
        for n in 0..512usize{
            let fits=obs.iter().all(|x|{
                let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                [n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,x),|a,&k|if k<4{a+features[k]}else{a^features[k%4]})==truth(x)
            });
            if fits{live[n/8]|=1u8<<(n%8);}
        }
        assert_eq!(live.iter().map(|v|v.count_ones()).sum::<u32>(),2);
        for positive in [true,false]{
            let mut mask=live.clone();if !positive{mask[0]|=1;}
            let mut record=prior.to_vec();record.extend(&mask);
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{dh}"),decoder.canonical_bytes()),
                (format!("/self/versions/{sh}"),score.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                (B39_THIRD_MASK.into(),record.clone()),(B39_EXAMPLES.into(),labels.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut decodes=0;let mut scores=0;let mut requests=0;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_THIRD_MASK=>assert_eq!(t.payload,record),
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{assert!(positive);assert_eq!(t.payload,labels);},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{assert_eq!(input,record);decodes+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(positive);assert_eq!(input.len(),22);assert_eq!(&input[20..],&[0,5]);scores+=1;
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(2));
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY=>{
                        assert!(positive);assert_eq!(bytes,vec![0,5]);assert_eq!(expected_version,None);requests+=1;
                    },
                    None=>{},_=>panic!("unexpected third probe action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert!(!w.state.objects.contains_key(B39_EXPANDED_RULE));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((decodes,scores,requests),(1,usize::from(positive),usize::from(positive)));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if positive{1}else{u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_PROBE_ROOT positive={positive} scores={scores} requests={requests} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
    }


    // B39f.4y: bind seventh feedback to the actual request and six
    // previous observations. Stage, but do not publish, a unique match.
    const B39_THIRD_STAGED:&str="/self/b39-third-staged";
    fn b39_third_feedback_root(selector:&str,score:&str,verify:&str)->Program{
        let mut p=b39_third_probe_root(selector,score);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let q=blocks.iter_mut().find(|q|q.id=="score_result").unwrap();
        if let Terminator::Branch{true_args,..}=&mut q.terminator{*true_args=vec![80,70,83];}else{unreachable!()}
        let ctx=||vec![b(80),b(70),b(83)];
        let args=||vec![80,70,83];
        let q=blocks.iter_mut().find(|q|q.id=="request").unwrap();
        q.params=ctx();q.terminator=y(WorldCall::Write,vec![10,83,11],"written",args());
        let q=blocks.iter_mut().find(|q|q.id=="written").unwrap();
        q.params=ctx();q.params.push(b(2));q.terminator=guard(13,"feedback_read",args());
        blocks.extend([
            block("feedback_read",ctx(),vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"feedback_status",args())),
            block("feedback_status",{let mut p=ctx();p.push(b(2));p},vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"feedback_bind",vec![80,70,83,2])),
            block("feedback_bind",{let mut p=ctx();p.push(b(2));p},{
                let mut v=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(84,Op::Slice(2,11,12)),
                    i(20,Op::ConstU32(6)),i(21,Op::JsonIndex(84,20)),i(22,literal(b"input")),i(23,Op::JsonFieldBytes(21,22)),i(24,Op::EqBytes(23,83))];
                let mut before=vec![];let mut after=vec![];
                for k in 0..6u32{let n=100+3*k;v.extend([i(n,Op::ConstU32(k)),i(n+1,Op::JsonIndex(70,n)),i(n+2,Op::JsonIndex(84,n))]);before.push(n+1);after.push(n+2);}
                v.extend([i(150,Op::Concat4(before[0],before[1],before[2],before[3])),i(151,Op::Concat(before[4],before[5])),
                    i(152,Op::Concat(150,151)),i(153,Op::Concat4(after[0],after[1],after[2],after[3])),
                    i(154,Op::Concat(after[4],after[5])),i(155,Op::Concat(153,154)),i(156,Op::EqBytes(152,155)),
                    i(157,literal(b"output")),i(85,Op::JsonFieldU32(21,157))]);v
            },guard(24,"feedback_prefix",vec![80,84,83,85,156])),
            block("feedback_prefix",vec![b(80),b(84),b(83),u(85),Param{id:156,ty:Type::Bool}],vec![],
                guard(156,"first_eval",vec![80,84,83,85])),
            block("first_eval",vec![b(80),b(84),b(83),u(85)],vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(10)),i(90,Op::Slice(80,10,11)),i(91,Op::Slice(80,11,11)),
                i(12,Op::PackByte(11)),i(15,Op::Concat(12,90)),i(13,Op::Concat(15,83)),
                i(14,literal(verify.as_bytes()))],y(WorldCall::Exec,vec![14,13],"first_ok",vec![90,91,84,83,85])),
            block("first_ok",vec![b(90),b(91),b(84),b(83),u(85),b(2)],ok(),guard(13,"first_result",vec![90,91,84,83,85,2])),
            block("first_result",vec![b(90),b(91),b(84),b(83),u(85),b(2)],vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),
                i(86,Op::EqU32(13,85)),i(14,Op::ConstU32(10)),i(15,Op::PackByte(14)),i(16,Op::Concat(15,91)),i(17,Op::Concat(16,83)),i(18,literal(verify.as_bytes()))],
                y(WorldCall::Exec,vec![18,17],"second_ok",vec![90,91,84,85,86])),
            block("second_ok",vec![b(90),b(91),b(84),u(85),Param{id:86,ty:Type::Bool},b(2)],ok(),guard(13,"second_result",vec![90,91,84,85,86,2])),
            block("second_result",vec![b(90),b(91),b(84),u(85),Param{id:86,ty:Type::Bool},b(2)],vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),i(87,Op::EqU32(13,85))],
                Terminator::Branch{condition:86,if_true:"first_match".into(),true_args:vec![90,84,87],if_false:"second_match".into(),false_args:vec![91,84,87]}),
            block("first_match",vec![b(90),b(84),Param{id:87,ty:Type::Bool}],vec![],
                Terminator::Branch{condition:87,if_true:"failed".into(),true_args:vec![],if_false:"stage".into(),false_args:vec![90,84]}),
            block("second_match",vec![b(91),b(84),Param{id:87,ty:Type::Bool}],vec![],guard(87,"stage",vec![91,84])),
            block("stage",vec![b(90),b(84)],vec![i(10,Op::Sha256(84)),i(11,Op::Concat(90,10)),i(12,literal(B39_THIRD_STAGED.as_bytes())),i(13,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![12,11,13],"staged",vec![])),
            block("staged",vec![b(2)],ok(),guard(13,"done",vec![]))
        ]);
        p.validate().expect("B39 bound third feedback staging");p
    }
    #[test]
    fn s29_b39_depth_handoff_native_third_feedback_root(){
        let decoder=b39_third_pair_selector();let dh=decoder.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let verify=b39_folded_depth_interpreter();let vh=verify.content_hash().unwrap();
        let root=b39_third_feedback_root(&dh,&sh,&vh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let truth=|x:&[u8]|b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
        let examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let labels=serde_json::to_vec(&examples).unwrap();
        let mut live=vec![0u8;64];
        for n in 0..512usize{
            let fits=obs.iter().all(|x|{
                let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                [n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,x),|a,&k|if k<4{a+features[k]}else{a^features[k%4]})==truth(x)
            });
            if fits{live[n/8]|=1u8<<(n%8);}
        }
        assert_eq!(live.iter().map(|v|v.count_ones()).sum::<u32>(),2);
        for mode in 0..4usize{
            let positive=mode==0;let requested=mode!=3;
            let mut mask=live.clone();if !requested{mask[0]|=1;}
            let mut feedback=examples.iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            if mode==2{feedback[0].output+=1;}
            let x=vec![0,5];feedback.push(TransformExample{input:x.clone(),output:if mode==1{u32::MAX}else{truth(&x)}});
            let feedback=serde_json::to_vec(&feedback).unwrap();
            let mut staged=prior.to_vec();staged.extend([0,3,0,3,0,3]);use sha2::Digest as _;staged.extend(sha2::Sha256::digest(&feedback));
            let mut record=prior.to_vec();record.extend(&mask);
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{dh}"),decoder.canonical_bytes()),
                (format!("/self/versions/{sh}"),score.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                (B39_THIRD_MASK.into(),record.clone()),(B39_EXAMPLES.into(),labels.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut decodes=0;let mut scores=0;let mut requests=0;let mut evaluations=0;let mut stages=0;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_THIRD_MASK=>assert_eq!(t.payload,record),
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{assert!(requested);assert_eq!(&t.payload,if requests==0{&labels}else{&feedback});},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{assert_eq!(input,record);decodes+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(requested);assert_eq!(input.len(),22);assert_eq!(&input[20..],&[0,5]);scores+=1;
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(2));
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY=>{
                        assert!(requested);assert_eq!(bytes,vec![0,5]);assert_eq!(expected_version,None);requests+=1;
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:feedback.clone(),expected_version:Some(0)};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh=>{
                        assert!(mode<2&&requests==1);let mut d=vec![10];d.extend(prior);d.extend(if evaluations==0{[0,3,0,3,0,3]}else{[0,3,1,3,0,3]});d.extend([0,5]);assert_eq!(input,d);evaluations+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_THIRD_STAGED=>{
                        assert!(positive&&evaluations==2);assert_eq!(bytes,staged);assert_eq!(expected_version,None);stages+=1;
                    },
                    None=>{},_=>panic!("unexpected third feedback action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert!(!w.state.objects.contains_key(B39_EXPANDED_RULE));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((decodes,scores,requests),(1,usize::from(requested),usize::from(requested)));
            assert_eq!((evaluations,stages),(if mode<2{2}else{0},usize::from(positive)));
            assert_eq!(w.state.objects.contains_key(B39_THIRD_STAGED),positive);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if positive{1}else{u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_FEEDBACK_ROOT mode={mode} scores={scores} requests={requests} evaluations={evaluations} stages={stages} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
    }


