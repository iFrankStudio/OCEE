
    const B39_QUERY_REQUEST_2:&str="/self/b39-query-request-2";

    // B39e.4: after the first real label has changed the mask intersection,
    // re-evaluate the observed-input mutation against the residual classes.
    // Only request the fifth label when this probe guarantees a singleton.
    fn b39_query_two_round_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_expand_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let base=||vec![b(70),b(100),b(101),b(102)];
        let args=||vec![70,100,101,102];
        let count=blocks.iter_mut().find(|q|q.id=="release_count").unwrap();
        match &mut count.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="round2_score".into();*false_args=args();
        },_=>unreachable!()}
        blocks.push(Block{id:"round2_score".into(),params:base(),instructions:vec![
            i(10,Op::ConstU32(0)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),
            i(13,Op::JsonFieldBytes(11,12)),i(14,Op::ByteAt(13,10)),i(15,Op::ConstU32(1)),
            i(16,Op::Xor(14,15)),i(83,Op::ReplaceByte(13,10,16)),i(17,Op::Concat4(100,101,102,83)),
            i(18,literal(dh.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![18,17],next:"round2_ok".into(),
                next_args:vec![70,100,101,102,83]}});
        let mut params=base();params.extend([b(83),b(2)]);
        blocks.push(Block{id:"round2_ok".into(),params:params.clone(),instructions:vec![
            i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
            terminator:Terminator::Branch{condition:13,if_true:"round2_decide".into(),
                true_args:vec![70,100,101,102,83,2],if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"round2_decide".into(),params,instructions:vec![
            i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
            i(13,Op::JsonFieldU32(11,12)),i(14,Op::ConstU32(1)),i(15,Op::EqU32(13,14))],
            terminator:Terminator::Branch{condition:15,if_true:"r2_query_request".into(),
                true_args:vec![70,100,101,102,83],if_false:"failed".into(),false_args:vec![]}});
        // Clone the existing paid request/binding/filter path. Its third
        // mask already includes the fourth sample, so the next AND
        // incorporates the fifth without dropping earlier evidence.
        let names=["query_request","query_written","query_read_label","query_label_ok","query_label_check",
            "filter_sample_3","filter_checked_3","filter_decode_3","filter_nonempty_3","filter_four_intersect","release_count"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("r2_{name}");}};
        let originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for mut q in originals{
            let name=q.id.clone();rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::Yield{next,..}=>rename(next),
                _=>unreachable!()
            }
            if name=="query_request"{q.instructions[0].op=literal(B39_QUERY_REQUEST_2.as_bytes());}
            if name=="query_label_check"{q.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstU32(4);}
            if name=="filter_sample_3"{q.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::ConstU32(4);}
            if name=="release_count"{
                match &mut q.terminator{Terminator::Branch{if_true,if_false,false_args,..}=>{
                    *if_true="r2_filter_start".into();*if_false="failed".into();false_args.clear();
                },_=>unreachable!()}
            }
            blocks.push(q);
        }
        // The second-round path independently verifies all five labels.
        // Share production and save blocks, keep the original three/four
        // verification branches unchanged.
        let names=["filter_start","filter_header","filter_try","filter_next","filter_bit_start","filter_bit_header",
            "filter_bit_try","filter_bit_next","learn_candidate","learn_sample_0","learn_check_0","learn_compare_0",
            "learn_sample_1","learn_check_1","learn_compare_1","learn_sample_2","learn_check_2","learn_compare_2",
            "learn_sample_3","learn_check_3","learn_compare_3"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("r2_{name}");}};
        let originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for mut q in originals{
            let name=q.id.clone();rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                _=>unreachable!()
            }
            if name=="learn_compare_3"{match &mut q.terminator{Terminator::Branch{if_true,..}=>*if_true="r2_learn_sample_4".into(),_=>unreachable!()}}
            blocks.push(q);
        }
        for name in ["learn_sample_3","learn_check_3","learn_compare_3"]{
            let mut q=blocks.iter().find(|q|q.id==name).unwrap().clone();
            q.id=format!("r2_{}",name.replace("_3","_4"));
            if name=="learn_sample_3"{q.instructions[0].op=Op::ConstU32(4);}
            match &mut q.terminator{
                Terminator::Yield{next,..}=>*next="r2_learn_check_4".into(),
                Terminator::Branch{if_true,..} if name=="learn_check_3"=>*if_true="r2_learn_compare_4".into(),
                _=>{}
            }
            blocks.push(q);
        }
        // Remove statically unreachable legacy blocks before validation;
        // no world limit is increased.
        let mut live=std::collections::BTreeSet::new();let mut todo=vec![blocks[0].id.clone()];
        while let Some(name)=todo.pop(){
            if !live.insert(name.clone()){continue;}
            let q=blocks.iter().find(|q|q.id==name).unwrap();
            match &q.terminator{
                Terminator::Jump{target,..}=>todo.push(target.clone()),
                Terminator::Branch{if_true,if_false,..}=>todo.extend([if_true.clone(),if_false.clone()]),
                Terminator::RepeatBounded{body,done,..}=>todo.extend([body.clone(),done.clone()]),
                Terminator::Yield{next,..}=>todo.push(next.clone()),
                Terminator::Return{..}=>{},
                _=>unreachable!("unexpected root terminator")
            }
        }
        blocks.retain(|q|live.contains(&q.id));
        p.validate().expect("B39 two-round query root");p
    }

    #[test]
    fn s29_b39_query_two_round_native(){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_canonical_partition_tool();let dh=partition.content_hash().unwrap();
        let reps=[0usize,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50];
        let mask=|e:&TransformExample|{
            let mut m=vec![0u8;7];for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}m
        };
        let bucket=|candidates:&[usize],input:&[u8]|{
            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
            for &j in candidates{if reps.contains(&j){*bins.entry(b39_rule_value(b39_ordinal_rule(j),input)).or_default()+=1;}}
            bins.values().copied().max().unwrap_or(0)
        };
        for two in [false,true]{
            let root=if two{b39_query_two_round_root(&ih,&fh,&dh)}else{b39_query_expand_root(&ih,&fh,&dh)};
            let rh=root.content_hash().unwrap();
            for (target_j,hard) in [(2,false),(11,false),(20,false),(29,false),(38,false),(47,false),(2,true),(50,true)]{
                for reverse in [false,true]{
                    let target=b39_ordinal_rule(target_j);
                    let mut inputs=if hard{vec![vec![1],vec![0],vec![0,0]]}else{vec![vec![0],vec![2],vec![4]]};
                    if reverse{inputs.swap(1,2);}
                    let mut examples=inputs.iter().map(|input|TransformExample{input:input.clone(),output:b39_rule_value(target,input)}).collect::<Vec<_>>();
                    let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                    let q0=[inputs[0].clone(),inputs[1].clone()].concat();
                    let q1=[inputs[0].clone(),inputs[2].clone()].concat();
                    let mut alt=inputs[0].clone();alt[0]^=1;
                    let probes=[q0.clone(),q1,alt.clone()];
                    assert_eq!(probes.iter().map(|q|bucket(&candidates,q)).collect::<Vec<_>>(),vec![2,2,2]);
                    let initial=serde_json::to_vec(&examples).unwrap();
                    examples.push(TransformExample{input:q0.clone(),output:b39_rule_value(target,&q0)});
                    let fourth=serde_json::to_vec(&examples).unwrap();
                    let residual=candidates.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q0)==examples[3].output).collect::<Vec<_>>();
                    assert_eq!(residual.iter().filter(|j|reps.contains(j)).count(),2);
                    assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),if hard{2}else{4});
                    let second_bucket=bucket(&residual,&alt);assert_eq!(second_bucket,if hard{2}else{1});
                    examples.push(TransformExample{input:alt.clone(),output:b39_rule_value(target,&alt)});
                    let fifth=serde_json::to_vec(&examples).unwrap();
                    let final_set=residual.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&alt)==examples[4].output).collect::<Vec<_>>();
                    let selected=b39_ordinal_rule(final_set[0]);
                    let produce=two&&!hard;
                    if produce{assert_eq!(final_set.iter().filter(|j|reps.contains(j)).count(),1);}
                    let startup=30000u64;let mut fees=0u64;let mut response=0u64;
                    let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                        (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{dh}"),partition.canonical_bytes()),
                        (B39_EXAMPLES.into(),initial.clone()),(format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())]{
                        let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};let r=w.tick(Some(a.clone()));
                        assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    let setup=fees;let mut reads=0usize;let mut filters=0usize;let mut scored=0usize;let mut requests=0usize;
                    let mut trials=0usize;let mut execs=0usize;let mut saved=false;let mut loaded=false;
                    while w.state.step<256{
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);fees+=r.gas_charged+r.vm_gas_charged;
                        match w.audit.last().unwrap().action.clone(){
                            Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                                assert_eq!(r.payload,match reads{0=>initial.clone(),1=>fourth.clone(),2=>fifth.clone(),_=>panic!("extra read")});reads+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                                assert!(filters<if produce{5}else{4});let e=&examples[filters];
                                assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(mask(e)));filters+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                                assert!(scored<if two{4}else{3});
                                let mut expected=mask(&examples[0]);expected.extend(mask(&examples[1]));
                                let mut third=mask(&examples[2]);
                                if scored==3{assert_eq!(filters,4);assert_eq!(requests,1);for (a,b) in third.iter_mut().zip(mask(&examples[3])){*a&=b;}}
                                else{assert_eq!(filters,3);assert_eq!(requests,0);}
                                expected.extend(third);expected.extend(if scored==3{&alt}else{&probes[scored]});
                                assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(if scored==3{second_bucket}else{2}));scored+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2=>{
                                assert_eq!(expected_version,None);
                                if requests==0{assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,q0);assert_eq!(scored,3);assert_eq!(filters,3);}
                                else{assert!(produce&&requests==1);assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,alt);assert_eq!(scored,4);assert_eq!(filters,4);}
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:if requests==0{fourth.clone()}else{fifth.clone()},expected_version:Some(requests as u64)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response+=cost;requests+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if !saved=>{
                                assert!(produce&&filters==5&&requests==2&&trials<5);assert_eq!(program_hash,ih);
                                let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                                assert!(produce&&!saved&&trials==5);assert_eq!(bytes,selected);assert_eq!(expected_version,None);saved=true;
                            },
                            Some(Action::Read{key,..}) if key==B39_RULE=>{assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;},
                            Some(Action::Exec{program_hash,input,..})=>{
                                assert!(produce&&loaded&&execs<24);assert_eq!(program_hash,ih);
                                let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                                let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(b39_rule_value(target,&raw)));execs+=1;
                            },
                            None=>{},_=>panic!("unexpected B39 two-round action")
                        }
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    assert_eq!((reads,filters,requests,trials,execs),if produce{(3,5,2,5,24)}else{(2,4,1,0,0)});
                    assert_eq!(scored,if two{4}else{3});assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(produce,produce,produce));
                    assert_eq!(w.state.objects.contains_key(B39_QUERY_REQUEST_2),produce);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if produce{24}else{u32::MAX})));
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    println!("B39_ROUNDS two={two} hard={hard} target={target_j} reverse={reverse} root={rh} blocks={} candidates={candidates:?} residual={residual:?} final_set={final_set:?} second_bucket={second_bucket} requests={requests} scored={scored} filters={filters} trials={trials} execs={execs} setup_A={setup} response_A={response} total_A={fees} replay=true",root.functions[0].blocks.len());
                }
            }
        }
    }
