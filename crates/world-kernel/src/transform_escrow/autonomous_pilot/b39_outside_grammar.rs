
    const B39_CHALLENGE:&str="/self/b39-challenge";

    // Fixed grammar uniqueness is conditional on the grammar being adequate.
    // Ask one novel question after the fifth label, before storing the rule.
    fn b39_falsification_root(challenge:bool,ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_static_order_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let ctx=||vec![b(70),b(80)];
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        for name in ["sufficiency_check","release_count"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            match &mut q.terminator{
                Terminator::Branch{if_true,true_args,..}=>{*if_true="failed".into();true_args.clear();},
                _=>unreachable!()
            }
        }
        blocks.retain(|q|!matches!(q.id.as_str(),"round_verify_3"|"round_verify_4"));
        if challenge{
            let q=blocks.iter_mut().find(|q|q.id=="round_verify_advance").unwrap();
            match &mut q.terminator{
                Terminator::Branch{if_true,true_args,..}=>{assert_eq!(if_true,"learn_save");assert_eq!(true_args.as_slice(),&[70,71,80]);*if_true="challenge_prepare".into();*true_args=vec![70,80];},
                _=>unreachable!()
            }
            let query=vec![b(80),b(83)];
            let mut feedback=query.clone();feedback.push(b(2));
            let trial=vec![b(80),u(81),b(2)];
            blocks.extend([
                Block{id:"challenge_prepare".into(),params:ctx(),instructions:vec![
                    i(10,Op::ConstU32(4)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),
                    i(83,Op::JsonFieldBytes(11,12)),i(13,Op::Len(83)),i(14,Op::ConstU32(2)),
                    i(15,Op::EqU32(13,14))],terminator:guard(15,"challenge_request",vec![80,83])},
                Block{id:"challenge_request".into(),params:query.clone(),instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ByteAt(83,10)),
                    i(13,Op::ByteAt(83,11)),i(14,Op::PackByte(13)),i(15,Op::PackByte(12)),
                    i(84,Op::Concat(14,15)),i(16,literal(B39_CHALLENGE.as_bytes())),i(17,Op::ConstU32(u32::MAX))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,84,17],
                        next:"challenge_written".into(),next_args:vec![80,84]}},
                Block{id:"challenge_written".into(),params:feedback.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:guard(13,"challenge_read",vec![80,83])},
                Block{id:"challenge_read".into(),params:query.clone(),instructions:vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
                        next:"challenge_label_status".into(),next_args:vec![80,83]}},
                Block{id:"challenge_label_status".into(),params:feedback.clone(),instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                    terminator:guard(12,"challenge_label",vec![80,83,2])},
                Block{id:"challenge_label".into(),params:feedback,instructions:vec![
                    i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                    i(84,Op::Slice(2,11,12)),i(13,Op::ConstU32(5)),i(14,Op::JsonIndex(84,13)),
                    i(15,literal(b"input")),i(16,Op::JsonFieldBytes(14,15)),
                    i(17,Op::EqBytes(16,83)),i(18,literal(b"output")),i(81,Op::JsonFieldU32(14,18))],
                    terminator:guard(17,"challenge_trial",vec![80,83,81])},
                Block{id:"challenge_trial".into(),params:{let mut p=query;p.push(u(81));p},
                    instructions:vec![i(82,Op::Concat(80,83)),i(60,literal(ih.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![60,82],
                        next:"challenge_ok".into(),next_args:vec![80,81]}},
                Block{id:"challenge_ok".into(),params:trial.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:guard(13,"challenge_compare",vec![80,81,2])},
                Block{id:"challenge_compare".into(),params:trial,instructions:vec![
                    i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
                    i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],
                    terminator:guard(14,"learn_save",vec![80])}
            ]);
        }
        // B39f.1.1: the saved rule needs only the descriptor, not the
        // old sample bytes or ordinal. Keep validation and world calls.
        let save=blocks.iter_mut().find(|q|q.id=="learn_save").unwrap();
        assert_eq!(save.params.iter().map(|p|p.id).collect::<Vec<_>>(),vec![70,71,80]);
        save.params.retain(|p|p.id==80);
        let shrink=|target:&str,args:&mut Vec<u32>|{
            if target=="learn_save"{
                if args.len()==3{let descriptor=args[2];*args=vec![descriptor];}
                else{assert_eq!(args.len(),1);}
            }
        };
        for q in blocks.iter_mut(){
            match &mut q.terminator{
                Terminator::Jump{target,args}=>shrink(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{shrink(if_true,true_args);shrink(if_false,false_args);},
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{shrink(body,body_args);shrink(done,done_args);},
                Terminator::Yield{next,next_args,..}=>shrink(next,next_args),
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        let names=blocks.iter().enumerate().map(|(n,q)|(q.id.clone(),format!("{}{}",(b'a'+(n/26) as u8) as char,(b'a'+(n%26) as u8) as char)))
            .collect::<std::collections::BTreeMap<_,_>>();
        let rename=|name:&mut String|{*name=names.get(name).expect("control-flow target").clone();};
        for q in blocks{
            rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        println!("B39_FALSIFY_SIZE challenge={challenge} bytes={} blocks={}",p.canonical_bytes().len(),p.functions[0].blocks.len());
        p.validate().expect("B39 falsification root");p
    }

    #[test]
    fn s29_b39_outside_grammar_native(){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_canonical_partition_tool();let dh=partition.content_hash().unwrap();
        let reps=b39_canonical_ordinals();
        let mask=|e:&TransformExample|{
            let mut m=vec![0u8;7];
            for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}m
        };
        let bucket=|c:&[usize],q:&[u8]|{
            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
            for &j in c{if reps.contains(&j){*bins.entry(b39_rule_value(b39_ordinal_rule(j),q)).or_default()+=1;}}
            bins.values().copied().max().unwrap_or(0)
        };
        for challenge in [false,true]{
            let root=b39_falsification_root(challenge,&ih,&fh,&dh);
            let rh=root.content_hash().unwrap();
            for kind in 0..3{
                for outside in [false,true]{
                    let target=b39_ordinal_rule(if kind==0{32}else{1});
                    let truth=|x:&[u8]|->u32{
                        if !outside{return b39_rule_value(target,x);}
                        let l=x.len() as u32;let xor=x.iter().fold(0u8,|a,b|a^*b) as u32;
                        let first=x[0] as u32;let last=*x.last().unwrap() as u32;
                        match kind{0=>l^xor^first,1=>l+last,2=>l+last+xor,_=>unreachable!()}
                    };
                    let inputs=match kind{0=>vec![vec![1,1],vec![0],vec![0,0]],
                        1=>vec![vec![4],vec![0],vec![0,0]],_=>vec![vec![0,0],vec![0],vec![1,0]]};
                    let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
                    let initial=serde_json::to_vec(&examples).unwrap();
                    let c=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                    assert_eq!(c.iter().filter(|j|reps.contains(j)).count(),4);
                    let mut alt=inputs[0].clone();alt[0]^=1;
                    let probes=[ [inputs[0].clone(),inputs[1].clone()].concat(),[inputs[0].clone(),inputs[2].clone()].concat(),alt.clone()];
                    let q1=probes[(0..3).min_by_key(|&k|(bucket(&c,&probes[k]),k)).unwrap()].clone();
                    assert_eq!(bucket(&c,&q1),2);
                    assert_eq!(q1,match kind{0=>vec![0,1],1=>vec![5],_=>vec![0,0,1,0]});
                    examples.push(TransformExample{input:q1.clone(),output:truth(&q1)});
                    let fourth=serde_json::to_vec(&examples).unwrap();
                    let residual=c.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q1)==examples[3].output).collect::<Vec<_>>();
                    assert_eq!(residual.iter().filter(|j|reps.contains(j)).count(),2);
                    let mut tail=q1.clone();*tail.last_mut().unwrap()^=1;
                    assert_eq!((bucket(&residual,&alt),bucket(&residual,&tail)),(2,2));
                    let mut scores=probes.to_vec();scores.extend([alt,tail]);
                    let mut q2=None;
                    for q in [vec![3,0],vec![0,1]]{
                        scores.push(q.clone());if bucket(&residual,&q)==1{q2=Some(q);break;}
                    }
                    let q2=q2.unwrap();assert_eq!(q2,if kind==1{vec![0,1]}else{vec![3,0]});
                    examples.push(TransformExample{input:q2.clone(),output:truth(&q2)});
                    let fifth=serde_json::to_vec(&examples).unwrap();
                    assert!(examples.iter().all(|e|b39_rule_value(target,&e.input)==e.output));
                    let final_set=residual.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q2)==examples[4].output).collect::<Vec<_>>();
                    assert_eq!(final_set.iter().filter(|j|reps.contains(j)).count(),1);
                    let selected=b39_ordinal_rule(final_set[0]);
                    let q3=vec![q2[1],q2[0]];
                    assert!(examples.iter().all(|e|e.input!=q3));
                    assert_eq!(b39_rule_value(selected,&q3)!=truth(&q3),outside);
                    examples.push(TransformExample{input:q3.clone(),output:truth(&q3)});
                    let sixth=serde_json::to_vec(&examples).unwrap();
                    let produce=!challenge||!outside;
                    let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut fees=0u64;let mut response=0u64;
                    for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                        (format!("/self/versions/{fh}"),filter.canonical_bytes()),
                        (format!("/self/versions/{dh}"),partition.canonical_bytes()),
                        (B39_EXAMPLES.into(),initial.clone()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                        ("/self/active".into(),rh.as_bytes().to_vec())]{
                        let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    let setup=fees;
                    let (mut reads,mut filters,mut scored,mut requests,mut trials,mut execs,mut wrong)=(0usize,0usize,0usize,0usize,0usize,0usize,0usize);
                    let mut saved=false;let mut loaded=false;
                    while w.state.step<256{
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);fees+=r.gas_charged+r.vm_gas_charged;
                        match w.audit.last().unwrap().action.clone(){
                            Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                                assert_eq!(r.payload,match reads{0=>initial.clone(),1=>fourth.clone(),2=>fifth.clone(),3 if challenge=>sixth.clone(),_=>panic!("extra label read")});reads+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                                assert!(filters<5);let e=&examples[filters];
                                assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(mask(e)));filters+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                                assert!(scored<scores.len());
                                let mut expected=mask(&examples[0]);expected.extend(mask(&examples[1]));
                                let mut third=mask(&examples[2]);if scored>=3{
                                    assert_eq!((filters,requests),(4,1));for (a,b) in third.iter_mut().zip(mask(&examples[3])){*a&=b;}
                                }else{assert_eq!((filters,requests),(3,0));}
                                expected.extend(third);expected.extend(&scores[scored]);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(bucket(if scored>=3{&residual}else{&c},&scores[scored])));scored+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2||key==B39_CHALLENGE=>{
                                assert_eq!(expected_version,None);
                                let payload=match requests{
                                    0=>{assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,q1);assert_eq!((scored,filters),(3,3));fourth.clone()},
                                    1=>{assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,q2);assert_eq!((scored,filters),(scores.len(),4));fifth.clone()},
                                    2 if challenge=>{assert_eq!(key,B39_CHALLENGE);assert_eq!(bytes,q3);assert_eq!((filters,trials),(5,5));sixth.clone()},
                                    _=>panic!("extra query")
                                };
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:payload,expected_version:Some(requests as u64)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;response+=fee;requests+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if !saved=>{
                                assert_eq!(program_hash,ih);assert!(trials<5+usize::from(challenge));
                                let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);assert_eq!(input,expected);
                                let prediction=b39_rule_value(selected,&e.input);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(prediction));
                                assert_eq!(prediction!=e.output,outside&&trials==5);trials+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                                assert!(produce&&!saved);assert_eq!(trials,5+usize::from(challenge));assert_eq!(bytes,selected);assert_eq!(expected_version,None);saved=true;
                            },
                            Some(Action::Read{key,..}) if key==B39_RULE=>{assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;},
                            Some(Action::Exec{program_hash,input,..})=>{
                                assert!(produce&&loaded&&execs<24);assert_eq!(program_hash,ih);
                                let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                                let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                                let prediction=b39_rule_value(selected,&raw);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(prediction));
                                wrong+=usize::from(prediction!=truth(&raw));execs+=1;
                            },
                            None=>{},_=>panic!("unexpected B39 challenge action")
                        }
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    assert_eq!((reads,filters,scored,requests,trials,execs),
                        (3+usize::from(challenge),5,scores.len(),2+usize::from(challenge),5+usize::from(challenge),if produce{24}else{0}));
                    assert_eq!(wrong,if outside&&!challenge{[21,24,24][kind]}else{0});
                    assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(produce,produce,produce));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if produce{24}else{u32::MAX})));
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    println!("B39_FALSIFY challenge={challenge} outside={outside} kind={kind} root={rh} first={q1:?} second={q2:?} novel={q3:?} queries={requests} trials={trials} correct={} wrong={wrong} rejected={} setup_A={setup} response_A={response} total_A={fees} replay=true",execs-wrong,!produce);
                }
            }
        }
    }
