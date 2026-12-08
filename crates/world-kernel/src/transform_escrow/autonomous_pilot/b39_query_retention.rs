
    // B39e.9b: same actor, same world, same root hash across paid task
    // boundaries. The host supplies only labels and explicit CAS metadata.
    fn b39_query_retention_root(retain:bool,contextual:bool,evidence:bool,selective:bool,conditional:bool,ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_static_order_root(ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        // The experimental lifecycle uses the five-label path only.
        for name in ["sufficiency_check","release_count"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            match &mut q.terminator{
                Terminator::Branch{if_true,true_args,..}=>{*if_true="failed".into();true_args.clear();},
                _=>unreachable!()
            }
        }
        blocks.retain(|q|!matches!(q.id.as_str(),"round_verify_3"|"round_verify_4"));
        // Explicit external task generation, not target-dependent policy.
        // All three mutable task objects have the same prior version.
        for name in ["query_request","r2_query_request","learn_save"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            assert!(q.instructions.iter().any(|x|x.id==11&&x.op==Op::ConstU32(u32::MAX)));
            q.instructions.retain(|x|x.id!=11);
            q.instructions.extend([
                i(90,Op::ConstU32(0)),i(91,Op::JsonIndex(70,90)),
                i(92,literal(b"task_version")),i(11,Op::JsonFieldU32(91,92))
            ]);
        }
        if retain{
            let base=||vec![b(70),b(100),b(101),b(102)];
            let args=||vec![70,100,101,102];
            let start=blocks.iter_mut().find(|q|q.id=="round2_generate_start").unwrap();
            let mut cold=start.clone();cold.id="ret_cold".into();
            let mut warm=cold.clone();warm.id="ret_warm".into();
            warm.instructions=vec![i(112,Op::ConstU32(8))];
            start.instructions=vec![i(20,literal(B39_PROBE_HISTORY.as_bytes()))];
            start.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],
                next:"ret_choice".into(),next_args:args()};
            let mut reply=base();reply.push(b(2));
            blocks.extend([cold,warm,Block{id:"ret_choice".into(),params:reply,
                instructions:if evidence{vec![
                    i(12,Op::ConstU32(3)),i(13,Op::JsonIndex(70,12)),i(16,literal(&[0u8])),
                    i(17,Op::Concat(16,13)),i(18,literal(&[0u8,1])),i(10,Op::Concat(17,18)),i(11,Op::EqBytes(2,10))]
                }else if contextual{vec![
                    i(12,Op::ConstU32(3)),i(13,Op::JsonIndex(70,12)),i(14,literal(b"input")),
                    i(15,Op::JsonFieldBytes(13,14)),i(16,literal(&[0u8])),i(17,Op::Concat(16,15)),
                    i(18,literal(&[0u8,1])),i(10,Op::Concat(17,18)),i(11,Op::EqBytes(2,10))]
                }else{vec![i(10,literal(&[0u8,0,1])),i(11,Op::EqBytes(2,10))]},
                terminator:Terminator::Branch{condition:11,if_true:"ret_warm".into(),true_args:args(),
                    if_false:"ret_cold".into(),false_args:args()}}]);
            let score=blocks.iter_mut().find(|q|q.id=="round2_generate_score").unwrap();
            // For a warm counter 8..15, swap adjacent ranks by XOR 1.
            // The same eight candidates remain available and each is scored.
            score.instructions=vec![
                i(24,Op::ConstU32(8)),i(25,Op::Div(112,24)),i(26,Op::ConstU32(7)),
                i(27,Op::And(112,26)),i(28,Op::Xor(27,25)),
                i(22,literal(&[6,1,0,2,3,4,5,7])),i(21,Op::ByteAt(22,28)),
                i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(12,Op::And(21,11)),
                i(13,Op::Add(21,11)),i(14,Op::ConstU32(2)),i(15,Op::Div(13,14)),
                i(83,Op::ReplaceByte(10,12,15)),i(17,Op::Concat4(100,101,102,83)),
                i(18,literal(dh.as_bytes()))];
            let q=blocks.iter_mut().find(|q|q.id=="round_verify_advance").unwrap();
            match &mut q.terminator{
                Terminator::Branch{if_true,..}=>{assert_eq!(if_true,"learn_save");*if_true="ret_save".into();},
                _=>unreachable!()
            }
            let ctx=||vec![b(70),u(71),b(80)];
            let mut reply=ctx();reply.push(b(2));
            blocks.extend([
                Block{id:"ret_save".into(),params:ctx(),instructions:vec![
                    i(10,Op::ConstU32(4)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),
                    i(13,Op::JsonFieldBytes(11,12)),i(14,Op::ConstU32(0)),i(15,Op::JsonIndex(70,14)),
                    i(16,literal(b"history_version")),i(17,Op::JsonFieldU32(15,16)),
                    i(20,literal(B39_PROBE_HISTORY.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![20,13,17],
                        next:"ret_saved".into(),next_args:vec![70,71,80]}},
                Block{id:"ret_saved".into(),params:reply,instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"learn_save".into(),true_args:vec![70,71,80],
                        if_false:"failed".into(),false_args:vec![]}}
            ]);
            if contextual||evidence{
                let q=blocks.iter_mut().find(|q|q.id=="ret_save").unwrap();
                if evidence{q.instructions.extend([
                    i(21,Op::ConstU32(3)),i(22,Op::JsonIndex(70,21)),i(25,Op::Concat(22,13))
                ]);}else{q.instructions.extend([
                    i(21,Op::ConstU32(3)),i(22,Op::JsonIndex(70,21)),
                    i(23,Op::JsonFieldBytes(22,12)),i(25,Op::Concat(23,13))
                ]);}
                match &mut q.terminator{
                    Terminator::Yield{args,..}=>{assert_eq!(*args,vec![20,13,17]);args[1]=25;},
                    _=>unreachable!()
                }
            }
        }
        if selective{
            assert!(retain&&evidence);
            let q=blocks.iter_mut().find(|q|q.id=="round2_generate_start").unwrap();
            let mut read=q.clone();read.id="ret_read".into();
            q.instructions=vec![i(12,Op::ConstU32(3)),i(13,Op::JsonIndex(70,12)),
                i(14,literal(b"input")),i(15,Op::JsonFieldBytes(13,14)),i(16,Op::Len(15)),
                i(17,Op::ConstU32(2)),i(18,Op::EqU32(16,17))];
            q.terminator=Terminator::Branch{condition:18,if_true:"ret_cold".into(),true_args:vec![70,100,101,102],
                if_false:"ret_read".into(),false_args:vec![70,100,101,102]};
            blocks.push(read);
            let q=blocks.iter_mut().find(|q|q.id=="ret_save").unwrap();
            let mut write=q.clone();write.id="ret_write".into();
            q.instructions.truncate(4);
            q.instructions.extend([i(18,literal(&[0u8,1])),i(19,Op::EqBytes(13,18))]);
            q.terminator=Terminator::Branch{condition:19,if_true:"ret_write".into(),true_args:vec![70,71,80],
                if_false:"learn_save".into(),false_args:vec![70,71,80]};
            blocks.push(write);
        }
        if conditional{
            assert!(!retain);
            let q=blocks.iter_mut().find(|q|q.id=="round2_generate_start").unwrap();
            // A fixed policy conditioned on the same observed input length,
            // with no history object read or learning-dependent state.
            let mut cold=q.clone();cold.id="cond_cold".into();
            let mut warm=cold.clone();warm.id="cond_warm".into();warm.instructions=vec![i(112,Op::ConstU32(8))];
            q.instructions=vec![i(12,Op::ConstU32(3)),i(13,Op::JsonIndex(70,12)),
                i(14,literal(b"input")),i(15,Op::JsonFieldBytes(13,14)),i(16,Op::Len(15)),
                i(17,Op::ConstU32(1)),i(18,Op::EqU32(16,17))];
            q.terminator=Terminator::Branch{condition:18,if_true:"cond_warm".into(),true_args:vec![70,100,101,102],
                if_false:"cond_cold".into(),false_args:vec![70,100,101,102]};
            blocks.extend([cold,warm]);
            let score=blocks.iter_mut().find(|q|q.id=="round2_generate_score").unwrap();
            score.instructions=vec![
                i(24,Op::ConstU32(8)),i(25,Op::Div(112,24)),i(26,Op::ConstU32(7)),
                i(27,Op::And(112,26)),i(28,Op::Xor(27,25)),
                i(22,literal(&[6,1,0,2,3,4,5,7])),i(21,Op::ByteAt(22,28)),
                i(10,literal(&[0u8,0])),i(11,Op::ConstU32(1)),i(12,Op::And(21,11)),
                i(13,Op::Add(21,11)),i(14,Op::ConstU32(2)),i(15,Op::Div(13,14)),
                i(83,Op::ReplaceByte(10,12,15)),i(17,Op::Concat4(100,101,102,83)),
                i(18,literal(dh.as_bytes()))];
        }
        // Compact both arms identically: representation only, no VM limit changes.
        let names=blocks.iter().enumerate().map(|(n,q)|(q.id.clone(),if selective{format!("{}{}", (b'a'+(n/26) as u8) as char,(b'a'+(n%26) as u8) as char)}else{format!("b{n}")}))
            .collect::<std::collections::BTreeMap<_,_>>();
        let rename=|name:&mut String|{*name=names.get(name).expect("control-flow target").clone();};
        for q in blocks{
            rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                Terminator::Return{..}=>{},
                _=>unreachable!()
            }
        }
        println!("B39_RETENTION_SIZE retain={retain} contextual={contextual} evidence={evidence} bytes={} blocks={}",p.canonical_bytes().len(),p.functions[0].blocks.len());
        p.validate().expect("B39 retention root");p
    }

    #[test]
    fn s29_b39_query_retention_native(){b39_retention_matrix(false,false,false,false);}

    #[test]
    fn s29_b39_query_contextual_retention_native(){b39_retention_matrix(true,false,false,false);}

    #[test]
    fn s29_b39_query_evidence_retention_native(){b39_retention_matrix(true,true,false,false);}

    #[test]
    fn s29_b39_query_selective_retention_native(){b39_retention_matrix(true,true,true,false);}

    #[test]
    fn s29_b39_query_conditional_retention_native(){b39_retention_matrix(true,true,true,true);}

    fn b39_retention_matrix(context_study:bool,evidence_study:bool,selective_study:bool,conditional_study:bool){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_canonical_partition_tool();let dh=partition.content_hash().unwrap();
        let reps=[0usize,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50];
        let mask=|e:&TransformExample|{
            let mut m=vec![0u8;7];for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}m
        };
        let bucket=|c:&[usize],q:&[u8]|{
            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
            for &j in c{if reps.contains(&j){*bins.entry(b39_rule_value(b39_ordinal_rule(j),q)).or_default()+=1;}}
            bins.values().copied().max().unwrap_or(0)
        };
        let modes=if selective_study{3}else if evidence_study{4}else if context_study{3}else{2};
        for mode in 0..modes{
            let conditional=conditional_study&&mode==1;
            let retain=mode!=0&&!conditional;let contextual=!selective_study&&mode==2;let evidence=if selective_study{retain}else{mode==3};let selective=selective_study&&mode==2;
            let root=b39_query_retention_root(retain,contextual,evidence,selective,conditional,&ih,&fh,&dh);
            let rh=root.content_hash().unwrap();
            for scenario in 0..if conditional_study{4}else if selective_study{2}else if evidence_study{4}else if context_study{3}else{2}{
                let shift=scenario==1;let alias=scenario==2;let recurrence=scenario==3;
                let startup=30000u64;
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut total=0u64;let mut previous=Vec::new();let mut history_version=0u64;
                for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                    (format!("/self/versions/{fh}"),filter.canonical_bytes()),
                    (format!("/self/versions/{dh}"),partition.canonical_bytes()),
                    (format!("/self/versions/{rh}"),root.canonical_bytes()),
                    (B39_PROBE_HISTORY.into(),vec![])]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                let episodes=if selective_study{3u64}else{2};
                for episode in 0..episodes{
                    let (target_j,inputs)=if selective_study{
                        if conditional_study&&scenario>=2&&episode!=1{
                            (if episode==0{1}else if scenario==2{46}else{20},vec![vec![0,2],vec![4,2],vec![5,2]])
                        }else if scenario==0&&episode!=1{
                            if episode==0{(19,vec![vec![4],vec![0],vec![0,0]])}
                            else{(20,vec![vec![4],vec![0,0],vec![0]])}
                        }else{(if scenario==1&&episode==1{10}else{1},vec![vec![0,0],vec![0],vec![0,1]])}
                    }else if alias{(if episode==0{1}else{20},vec![vec![0,2],vec![4,2],vec![5,2]])}
                        else if episode==0{(19,vec![vec![4],vec![0],vec![0,0]])}
                        else if shift{(38,vec![vec![0,0],vec![2],vec![0]])}
                        else{(if recurrence{20}else{28},vec![vec![4],vec![0,0],vec![0]])};
                    let target=b39_ordinal_rule(target_j);
                    let prior=episode.checked_sub(1);
                    let encode=|examples:&[TransformExample]|{
                        let mut data=serde_json::to_value(examples).unwrap();
                        data[0]["task_version"]=serde_json::json!(prior.map_or(u32::MAX,|v|v as u32));
                        data[0]["history_version"]=serde_json::json!(if selective_study{history_version}else{episode});
                        serde_json::to_vec(&data).unwrap()
                    };
                    let mut examples=inputs.iter().map(|input|TransformExample{input:input.clone(),output:b39_rule_value(target,input)}).collect::<Vec<_>>();
                    let initial=encode(&examples);
                    let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                    assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),4);
                    let mut alt=inputs[0].clone();alt[0]^=1;
                    let probes=[ [inputs[0].clone(),inputs[1].clone()].concat(),[inputs[0].clone(),inputs[2].clone()].concat(),alt.clone()];
                    let pick=(0..3).min_by_key(|&k|(bucket(&candidates,&probes[k]),k)).unwrap();
                    let q1=probes[pick].clone();assert_eq!(bucket(&candidates,&q1),2);
                    examples.push(TransformExample{input:q1.clone(),output:b39_rule_value(target,&q1)});
                    let fourth=encode(&examples);
                    let residual=candidates.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q1)==examples[3].output).collect::<Vec<_>>();
                    assert_eq!(residual.iter().filter(|j|reps.contains(j)).count(),2);
                    let mut tail=q1.clone();*tail.last_mut().unwrap()^=1;
                    assert_eq!((bucket(&residual,&alt),bucket(&residual,&tail)),(2,2));
                    let evidence_key=serde_json::to_vec(&serde_json::to_value(&examples[3]).unwrap()).unwrap();
                    let expected_history=[if evidence{evidence_key.clone()}else{q1.clone()},vec![0,1]].concat();
                    let read_history=retain&&(!selective||q1.len()!=2);
                    let warm=(conditional&&q1.len()==1)||(read_history&&if contextual||evidence{previous==expected_history}else{previous==vec![0,1]});
                    let order=if warm{[1,6,2,0,4,3,7,5]}else{[6,1,0,2,3,4,5,7]};
                    let mut scores=probes.to_vec();scores.extend([alt,tail]);
                    let mut q2=None;
                    for k in order{
                        let q=if k%2==0{vec![k/2,0]}else{vec![0,(k+1)/2]};
                        scores.push(q.clone());
                        if bucket(&residual,&q)==1{q2=Some(q);break;}
                    }
                    let q2=q2.expect("distinguishing input");
                    assert_eq!(scores.len()-5,if conditional_study{
                        if scenario==1||episode==1||(scenario==3&&episode==2)||(conditional&&scenario==0)||(selective&&scenario!=1&&episode==2){1}else{2}
                    }else if selective_study{if scenario==1||episode==1||(selective&&episode==2){1}else{2}}else if episode==0{2}else if alias{if retain&&!evidence{2}else{1}}
                        else if shift{if retain&&!contextual&&!evidence{2}else{1}}
                        else if retain&&(!evidence||recurrence){1}else{2});
                    let write_history=retain&&(!selective||q2==vec![0,1]);
                    let stored=if evidence{[evidence_key.clone(),q2.clone()].concat()}else if contextual{[q1.clone(),q2.clone()].concat()}else{q2.clone()};
                    examples.push(TransformExample{input:q2.clone(),output:b39_rule_value(target,&q2)});
                    let fifth=encode(&examples);
                    let final_set=residual.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q2)==examples[4].output).collect::<Vec<_>>();
                    assert_eq!(final_set.iter().filter(|j|reps.contains(j)).count(),1);
                    let selected=b39_ordinal_rule(final_set[0]);
                    // Only task labels and the active pointer change externally.
                    // Epoch grant is the existing kernel mechanism.
                    for (key,bytes,version) in [
                        (B39_EXAMPLES.into(),initial.clone(),prior.map(|v|v*3+2)),
                        ("/self/active".into(),rh.as_bytes().to_vec(),prior)]{
                        let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:version};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                        fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    let setup=fees;let mut response=0;let mut memory_a=0;
                    let (mut reads,mut filters,mut scored,mut requests,mut trials,mut execs,mut hreads,mut hwrites)=(0usize,0usize,0usize,0usize,0usize,0usize,0usize,0usize);
                    let mut saved=false;let mut loaded=false;
                    while w.state.step<(episode+1)*256{
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;
                        match w.audit.last().unwrap().action.clone(){
                            Some(Action::Read{key,..}) if key==B39_PROBE_HISTORY=>{
                                assert!(read_history&&hreads==0&&scored==5&&requests==1);
                                assert_eq!(r.payload,previous);hreads+=1;memory_a+=fee;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_PROBE_HISTORY=>{
                                assert!(write_history&&hwrites==0&&trials==5&&!saved);
                                assert_eq!(bytes,stored);assert_eq!(expected_version,Some(history_version));
                                assert_eq!(w.state.objects[B39_PROBE_HISTORY].version,history_version+1);
                                assert_eq!(w.state.objects[B39_PROBE_HISTORY].bytes,stored);
                                hwrites+=1;memory_a+=fee;
                            },
                            Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                                assert_eq!(r.payload,match reads{0=>initial.clone(),1=>fourth.clone(),2=>fifth.clone(),_=>panic!("extra labels")});reads+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                                assert!(filters<5);let e=&examples[filters];
                                assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(mask(e)));filters+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                                assert!(scored<scores.len());let mut expected=mask(&examples[0]);expected.extend(mask(&examples[1]));
                                let mut third=mask(&examples[2]);
                                if scored>=3{assert_eq!((filters,requests),(4,1));for (a,b) in third.iter_mut().zip(mask(&examples[3])){*a&=b;}}
                                else{assert_eq!((filters,requests),(3,0));}
                                expected.extend(third);expected.extend(&scores[scored]);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(bucket(if scored>=3{&residual}else{&candidates},&scores[scored])));scored+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2=>{
                                assert_eq!(expected_version,prior);
                                if requests==0{assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,q1);assert_eq!((scored,filters),(3,3));}
                                else{assert_eq!(requests,1);assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,q2);assert_eq!((scored,filters),(scores.len(),4));}
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),
                                    bytes:if requests==0{fourth.clone()}else{fifth.clone()},expected_version:Some(episode*3+requests as u64)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;response+=fee;requests+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if !saved=>{
                                assert_eq!(program_hash,ih);assert_eq!((filters,requests),(5,2));assert!(trials<5);
                                let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);
                                assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                                assert!(!saved&&trials==5);assert_eq!(hwrites,usize::from(write_history));
                                assert_eq!(bytes,selected);assert_eq!(expected_version,prior);saved=true;
                            },
                            Some(Action::Read{key,..}) if key==B39_RULE=>{assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;},
                            Some(Action::Exec{program_hash,input,..})=>{
                                assert!(loaded&&execs<24);assert_eq!(program_hash,ih);
                                let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                                let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(b39_rule_value(target,&raw)));execs+=1;
                            },
                            None=>{},_=>panic!("unexpected B39 retention action")
                        }
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    assert_eq!((reads,filters,scored,requests,trials,execs),(3,5,scores.len(),2,5,24));
                    assert_eq!((hreads,hwrites),(usize::from(read_history),usize::from(write_history)));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));
                    assert_eq!(w.state.objects[B39_RULE].version,episode);
                    if write_history{previous=stored.clone();history_version+=1;}
                    assert_eq!(w.state.objects[B39_PROBE_HISTORY].version,history_version);
                    assert_eq!(w.state.objects[B39_PROBE_HISTORY].bytes,previous);
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    total+=fees;
                    println!("B39_RETENTION retain={retain} contextual={contextual} evidence={evidence} selective={selective} conditional={conditional} hreads={hreads} hwrites={hwrites} scenario={scenario} recurrence={recurrence} shift={shift} alias={alias} episode={episode} target={target_j} warm={warm} root={rh} history_version={} query={q2:?} generated={} execs={execs} setup_A={setup} response_A={response} memory_A={memory_a} total_A={fees} cumulative_A={total} replay=true",w.state.objects[B39_PROBE_HISTORY].version,scored-5);
                    if episode+1<episodes{
                        let history=w.state.objects[B39_PROBE_HISTORY].clone();
                        while w.state.step<(episode+1)*256{
                            let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                            assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                            assert_eq!(w.state.objects[B39_PROBE_HISTORY],history);
                        }
                        fees=0;
                    }
                }
            }
        }
    }
