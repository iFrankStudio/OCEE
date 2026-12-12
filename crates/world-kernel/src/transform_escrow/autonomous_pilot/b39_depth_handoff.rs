    #[test]
    fn s29_b39_depth_handoff_native(){b39_depth_challenge_matrix(false);b39_depth_challenge_matrix(true);}

    fn b39_depth_challenge_matrix(alternate:bool){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_indexed_partition_tool();let dh=partition.content_hash().unwrap();
        let single_filter=b39_single_depth_filter();let mh=single_filter.content_hash().unwrap();
        let interp=b39_append_expression_interpreter(true);let ih=interp.content_hash().unwrap();
        let deep_filter=b39_factored_depth_filter();let bh=deep_filter.content_hash().unwrap();
        let selector=b39_compact_depth_selector();let sh=selector.content_hash().unwrap();
        let deep_verify=b39_double_expression_interpreter(true);let dv=deep_verify.content_hash().unwrap();
        let mut recovery=b39_add_handoff_challenge(b39_single_batch_depth_root(&oh,&mh,&ih,&bh,&sh,&dv),&oh,&ih);
        if alternate{
            // Controlled intervention: change only the sixth probe from
            // reversed fifth input [0,3] to [0,5]. No target supplied.
            let q=recovery.functions[0].blocks.iter_mut().find(|q|q.id=="six_request").unwrap();
            let at=q.instructions.iter().position(|i|i.id==15).unwrap();
            q.instructions.insert(at,Instruction{id:30,op:Op::ConstU32(2)});
            q.instructions.insert(at+1,Instruction{id:31,op:Op::Add(12,30)});
            q.instructions.iter_mut().find(|i|i.id==15).unwrap().op=Op::PackByte(31);
            recovery.validate().expect("B39 alternate challenge");
        }
        let rh=recovery.content_hash().unwrap();
        println!("B39_CHALLENGE_ARM alternate={alternate}");
        let learning=b39_handoff_learning_root(&oh,&fh,&dh,&rh);let lh=learning.content_hash().unwrap();
        let rules=b39_union_descriptors();let reps=b39_canonical_ordinals();
        let mask=|e:&TransformExample|{
            let mut m=vec![0u8;7];for j in 0..54{
                if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}
            }m
        };
        let bucket=|c:&[usize],x:&[u8]|{
            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
            for &j in c{if reps.contains(&j){*bins.entry(b39_rule_value(b39_ordinal_rule(j),x)).or_default()+=1;}}
            bins.values().copied().max().unwrap_or(0)
        };
        println!("B39_DEPTH_HANDOFF_SIZE learning={lh} recovery={rh} learning_B={} recovery_B={} learning_blocks={} recovery_blocks={}",learning.canonical_bytes().len(),recovery.canonical_bytes().len(),learning.functions[0].blocks.len(),recovery.functions[0].blocks.len());
        for mode in 0..9usize{for ordinal in [1usize,10,19,28]{
            // Mode 4 is the supplemental Add Last positive control for ordinal 10.
            if mode==4&&ordinal!=10{continue;}
            // Out-of-range U32 label: all 64 bits must be zero, not a false match.
            if mode==5&&ordinal!=28{continue;}
            // Mode 6: Add then Xor Last; mode 7: Xor then Add Last.
            // Only the first two priors pass the existing challenge gate in mode 7.
            if mode==7&&ordinal>=19{continue;}
            // Mode 8 measures false-negative challenge acceptance separately.
            if mode==8&&ordinal<19{continue;}
            if alternate&&(ordinal<19||!matches!(mode,0|8)){continue;}
            let missed=mode==8&&!alternate;
            let outside=mode!=0&&!missed;let deep=matches!(mode,2|3|5|6|7)||(mode==8&&alternate);let negative=mode==3||mode==5;
            let single_op=if mode==4{0u8}else{1u8};
            let expected_single_mask=if deep{0u8}else{1u8<<(single_op*4+3)};
            let prior=b39_ordinal_rule(ordinal);
            let mut target=prior.to_vec();if deep{target.extend(match mode{6=>[0,3,1,3],7|8=>[1,3,0,3],_=>[0,3,0,3]});}else if outside{target.extend([single_op,3]);}
            let inputs=vec![vec![0,0],vec![0],vec![1,0]];
            let truth=|x:&[u8]|->u32{
                let base=b39_rule_value(prior,x);
                if mode==8{return (base^u32::from(*x.last().unwrap()))+u32::from(*x.last().unwrap());}
                if !outside{return base;}
                let last=*x.last().unwrap() as u32;
                if mode==6{(base+last)^last}else if mode==7{(base^last)+last}else if deep{base+last+last}else if single_op==0{base+last}else{base^last}
            };
            let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            let initial=serde_json::to_vec(&examples).unwrap();
            let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
            assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),4);
            let mut alt=inputs[0].clone();alt[0]^=1;
            let probes=[[inputs[0].clone(),inputs[1].clone()].concat(),[inputs[0].clone(),inputs[2].clone()].concat(),alt.clone()];
            let q1=probes[(0..3).min_by_key(|&k|(bucket(&candidates,&probes[k]),k)).unwrap()].clone();
            assert_eq!(q1,vec![0,0,1,0]);
            examples.push(TransformExample{input:q1.clone(),output:truth(&q1)});
            let residual=candidates.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q1)==examples[3].output).collect::<Vec<_>>();
            assert_eq!(residual.iter().filter(|j|reps.contains(j)).count(),2);
            let mut tail=q1.clone();*tail.last_mut().unwrap()^=1;
            assert_eq!((bucket(&residual,&alt),bucket(&residual,&tail)),(2,2));
            let mut scores=probes.to_vec();scores.extend([alt,tail]);
            let mut q2=None;for q in [vec![3,0],vec![0,1]]{
                scores.push(q.clone());if bucket(&residual,&q)==1{q2=Some(q);break;}
            }
            let q2=q2.unwrap();
            examples.push(TransformExample{input:q2.clone(),output:truth(&q2)});
            let final_set=residual.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&q2)==examples[4].output).collect::<Vec<_>>();
            assert_eq!(final_set.iter().filter(|j|reps.contains(j)).count(),1);
            let selected=b39_ordinal_rule(final_set[0]);assert_eq!(selected,prior);assert_eq!(q2,vec![3,0]);
            let q3=vec![q2[1],q2[0]+if alternate{2}else{0}];
            assert!(!examples.iter().any(|e|e.input==q3));
            examples.push(TransformExample{input:q3.clone(),output:truth(&q3)});
            assert_eq!(b39_rule_value(selected,&q3)!=examples[5].output,outside);
            let mut q4=q3.clone();q4.push(q4[0]);
            assert!(!examples.iter().any(|e|e.input==q4));
            examples.push(TransformExample{input:q4.clone(),output:truth(&q4)});
            assert_eq!(q3,vec![0,if alternate{5}else{3}]);assert_eq!(q4,vec![0,if alternate{5}else{3},0]);
            let mut single_masks=vec![];let mut single_live=255u8;
            if outside{
                let union_matches=rules.iter().filter(|&&d|examples.iter().all(|e|b39_union_value(d,&e.input)==e.output)).count();
                if mode==1&&ordinal==10 {
                    assert_eq!(union_matches,1,"expected diagnostic overlap changed");
                    // Separate diagnostic stratum: the fixed union also fits the seven observations.
                    // Audit its predictions on the same post-publication inputs, without sending
                    // the union candidate or these audit results to the active organism.
                    let rival=*rules.iter().find(|&&d|examples.iter().all(|e|b39_union_value(d,&e.input)==e.output)).unwrap();
                    let mut rival_correct=0usize;
                    for n in 1..=24usize{
                        let x=(0..8*n).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        if b39_union_value(rival,&x)==truth(&x){rival_correct+=1;}
                    }
                    println!("B39_DEPTH_HANDOFF_OVERLAP ordinal={ordinal} mode={mode} survivors={union_matches} rival={rival:?} rival_correct={rival_correct} rival_wrong={}",24-rival_correct);
                }else if mode>=6{
                    // Mixed-order targets are a separate diagnostic stratum.
                    // Record smaller fixed-union overlap without excluding cases.
                    println!("B39_DEPTH_MIXED_UNION ordinal={ordinal} mode={mode} survivors={union_matches}");
                }else{
                    assert_eq!(union_matches,0,"unexpected union overlap ordinal={ordinal} mode={mode}");
                }
                for e in &examples{
                    let mut mask=0u8;
                    for o in 0..2u8{for k in 0..4u8{
                        let mut d=selected.to_vec();d.extend([o,k]);
                        if b39_append_expression_value(&d,&e.input)==e.output{mask|=1<<(o*4+k);}
                    }}
                    single_masks.push(mask);single_live&=mask;
                }
                assert_eq!(single_live,expected_single_mask,"unexpected single-depth ambiguity ordinal={ordinal} mode={mode}");
            }
            let q5=vec![1];let mut masks=vec![];let mut live=vec![255u8;8];
            if deep{
                assert!(!examples.iter().any(|e|e.input==q5));
                examples.push(TransformExample{input:q5.clone(),output:if mode==5{0x80000000}else if negative{99}else{truth(&q5)}});
                for e in &examples{
                    let mut mask=vec![0u8;8];
                    for a in 0..8u8{for b in 0..8u8{
                        let mut d=prior.to_vec();d.extend([a/4,a%4,b/4,b%4]);
                        if b39_double_expression_value(&d,&e.input)==e.output{mask[a as usize]|=1<<b;}
                    }}
                    masks.push(mask);
                }
                let mut intersection=vec![255u8;8];
                for m in &masks{for (a,b) in intersection.iter_mut().zip(m){*a&=*b;}}
                let mut survivors=vec![];
                for a in 0..8u8{for b in 0..8u8{
                    if intersection[a as usize]&(1<<b)!=0{
                        let mut d=prior.to_vec();d.extend([a/4,a%4,b/4,b%4]);survivors.push(d);
                    }
                }}
                assert_eq!(survivors,if negative{vec![]}else{vec![target.clone()]});
            }
            // Host-only matched-evidence audit. Compare local recovery against the
            // full fixed depth<=2 grammar, not merely the smaller f.2d union.
            // Include every canonical prior and all 0/1/2 appended edits.
            // Group surviving descriptions by finite holdout prediction signature;
            // equal signatures are not a proof of global semantic equivalence.
            let observed=&examples[..if outside{examples.len()}else{6}];
            let mut holdouts=(1..=24usize).map(|n|(0..8*n).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>()).collect::<Vec<_>>();
            let alphabet=[0u8,1,2,3,127,128,255];
            for &a in &alphabet{
                holdouts.push(vec![a]);
                for &b in &alphabet{
                    holdouts.push(vec![a,b]);
                    for &c in &alphabet{holdouts.push(vec![a,b,c]);}
                }
            }
            holdouts.retain(|x|!observed.iter().any(|e|e.input==*x));
            let truth_signature=holdouts.iter().map(|x|truth(x)).collect::<Vec<_>>();
            let mut global_counts=[0usize;3];
            let mut global_live=[0usize;3];
            let mut global_signatures=std::collections::BTreeMap::<Vec<u32>,usize>::new();
            let mut audit_desc=|d:&[u8]|{
                let depth=(d.len()-4)/2;
                global_counts[depth]+=1;
                let value=|x:&[u8]|match depth{
                    0=>b39_rule_value([d[0],d[1],d[2],d[3]],x),
                    1=>b39_append_expression_value(d,x),
                    2=>b39_double_expression_value(d,x),
                    _=>unreachable!(),
                };
                if observed.iter().all(|e|value(&e.input)==e.output){
                    global_live[depth]+=1;
                    let signature=holdouts.iter().map(|x|value(x)).collect::<Vec<_>>();
                    *global_signatures.entry(signature).or_default()+=1;
                }
            };
            for &j in &reps{
                let p=b39_ordinal_rule(j);
                audit_desc(&p);
                for a in 0..8u8{
                    let mut d=p.to_vec();d.extend([a/4,a%4]);audit_desc(&d);
                    for b in 0..8u8{
                        let mut dd=d.clone();dd.extend([b/4,b%4]);audit_desc(&dd);
                    }
                }
            }
            assert_eq!(global_counts,[reps.len(),reps.len()*8,reps.len()*64]);
            let global_correct=global_signatures.get(&truth_signature).copied().unwrap_or(0);
            if !negative{assert!(global_correct>0,"true description absent from matched fixed grammar");}
            println!("B39_DEPTH_MATCHED_AUDIT ordinal={ordinal} mode={mode} observations={} holdouts={} counts={global_counts:?} live={global_live:?} signatures={} correct_descriptions={global_correct}",observed.len(),holdouts.len(),global_signatures.len());
            let labels=(3..=examples.len()).map(|n|serde_json::to_vec(&examples[..n]).unwrap()).collect::<Vec<_>>();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),(format!("/self/versions/{fh}"),filter.canonical_bytes()),
                (format!("/self/versions/{dh}"),partition.canonical_bytes()),(format!("/self/versions/{mh}"),single_filter.canonical_bytes()),
                (format!("/self/versions/{ih}"),interp.canonical_bytes()),
                (format!("/self/versions/{bh}"),deep_filter.canonical_bytes()),(format!("/self/versions/{sh}"),selector.canonical_bytes()),
                (format!("/self/versions/{dv}"),deep_verify.canonical_bytes()),(format!("/self/versions/{rh}"),recovery.canonical_bytes()),(format!("/self/versions/{lh}"),learning.canonical_bytes()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),lh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut filters=0usize;let mut scored=0usize;let mut requests=0usize;let mut trials=0usize;
            let mut reads=0usize;let mut single_batches=0usize;let mut ext_trials=0usize;let mut execs=0usize;let mut wrong=0usize;
            let mut candidate=false;let mut switched=false;let mut old_reads=0usize;let mut saved=false;let mut loaded=false;
            let mut switch_fee=0u64;let mut batches=0usize;let mut selections=0usize;
            // Non-invasive accounting: each autonomous tick is assigned exactly once.
            // An Exec tick includes the active root's VM overhead, not just the child tool.
            let mut phase_fees=std::collections::BTreeMap::<&str,(usize,u64,u64)>::new();
            println!("B39_DEPTH_HANDOFF_START ordinal={ordinal} mode={mode} setup_A={setup}");
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok,"ordinal={ordinal} mode={mode} step={} spent={fees} requests={requests} single_batches={single_batches} batches={batches} trials={ext_trials} outputs={execs}",w.state.step);assert_eq!(t.a_credited,0);
                let fee=t.gas_charged+t.vm_gas_charged;fees+=fee;
                let action=w.audit.last().unwrap().action.clone();
                let phase=match &action{
                    Some(Action::Exec{program_hash,..}) if program_hash==&fh=>"old_filter",
                    Some(Action::Exec{program_hash,..}) if program_hash==&dh=>"partition",
                    Some(Action::Exec{program_hash,..}) if program_hash==&mh=>"single_filter",
                    Some(Action::Exec{program_hash,..}) if program_hash==&bh=>"double_filter",
                    Some(Action::Exec{program_hash,..}) if program_hash==&sh=>"selector",
                    Some(Action::Exec{..}) if saved=>"output",
                    Some(Action::Exec{program_hash,..}) if program_hash==&oh=>"old_verify",
                    Some(Action::Exec{..})=>"expanded_verify",
                    Some(Action::Write{key,..}) if key=="/self/active"=>"handoff",
                    Some(Action::Write{key,..}) if key==B39_RULE||key==B39_EXPANDED_RULE=>"publish",
                    Some(Action::Write{key,..}) if key==B39_OLD_CANDIDATE=>"candidate_write",
                    Some(Action::Write{..})=>"query_write",
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>"labels_read",
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>"candidate_read",
                    Some(Action::Read{..})=>"published_read",
                    None=>"internal",
                    _=>"other",
                };
                let entry=phase_fees.entry(phase).or_default();
                entry.0+=1;entry.1+=t.gas_charged;entry.2+=t.vm_gas_charged;
                match action{
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(t.payload,labels[requests].clone());reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert!(!switched&&filters<5);let e=&examples[filters];
                        assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask(e)));filters+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                        assert!(!switched&&scored<scores.len());let mut expected=mask(&examples[0]);expected.extend(mask(&examples[1]));
                        let mut third=mask(&examples[2]);if scored>=3{
                            assert_eq!((filters,requests),(4,1));for (a,b) in third.iter_mut().zip(mask(&examples[3])){*a&=b;}
                        }else{assert_eq!((filters,requests),(3,0));}
                        expected.extend(third);expected.extend(&scores[scored]);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(bucket(if scored>=3{&residual}else{&candidates},&scores[scored])));scored+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2||key==B39_CHALLENGE||key==B39_EXPANSION_QUERY||key==B39_DEEP_QUERY=>{
                        assert_eq!(expected_version,None);
                        match requests{
                            0=>{assert!(!switched);assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,q1);assert_eq!((filters,scored),(3,3));},
                            1=>{assert!(!switched);assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,q2);assert_eq!((filters,scored),(4,scores.len()));},
                            2=>{assert!(switched&&old_reads==1);assert_eq!(key,B39_CHALLENGE);assert_eq!(bytes,q3);assert_eq!(trials,5);},
                            3=>{assert!(switched&&outside&&trials==6);assert_eq!(key,B39_EXPANSION_QUERY);assert_eq!(bytes,q4);},
                            4=>{assert!(switched&&deep&&single_batches==7&&batches==0);assert_eq!(key,B39_DEEP_QUERY);assert_eq!(bytes,q5);},
                            _=>panic!("unexpected extra query")
                        }
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:labels[requests+1].clone(),expected_version:Some(requests as u64)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;response+=cost;requests+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh&&!saved=>{
                        assert!(trials<6);assert_eq!(switched,trials==5);
                        let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);
                        assert_eq!(input,expected);let prediction=b39_rule_value(selected,&e.input);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(prediction));
                        assert_eq!(prediction!=e.output,outside&&trials==5);trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_OLD_CANDIDATE=>{
                        assert!(!candidate&&!switched&&trials==5&&requests==2);assert_eq!(bytes,selected);assert_eq!(expected_version,None);candidate=true;
                        assert!(!w.state.objects.contains_key(B39_RULE));
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/active"=>{
                        assert!(candidate&&!switched);assert_eq!(bytes,rh.as_bytes());assert_eq!(expected_version,Some(0));
                        assert_eq!(w.state.objects["/self/active"].version,1);
                        let actor=&w.state.organisms[&ORGANISM_ID];assert_eq!(actor.active_program_hash.as_ref(),Some(&rh));
                        assert!(actor.vm_continuation.is_none());assert!(actor.pending_feedback.is_none());
                        switch_fee=fee;switched=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{
                        assert!(switched&&(old_reads==0||(old_reads==1&&outside&&requests==4&&trials==6)||(old_reads==2&&deep&&requests==5&&single_batches==7)));assert_eq!(t.payload,selected);old_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==mh=>{
                        assert!(switched&&outside&&requests==4&&old_reads==2&&single_batches<single_masks.len()&&ext_trials==0);
                        let e=&examples[single_batches];let mut expected=selected.to_vec();expected.extend(serde_json::to_vec(e).unwrap());
                        assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(vec![single_masks[single_batches]]));
                        single_live&=single_masks[single_batches];single_batches+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==bh=>{
                        assert!(deep&&requests==5&&old_reads==3&&single_batches==7&&batches<8&&selections==0);
                        let mut expected=prior.to_vec();expected.extend(serde_json::to_vec(&examples[batches]).unwrap());
                        assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(masks[batches].clone()));
                        for (a,b) in live.iter_mut().zip(&masks[batches]){*a&=*b;}batches+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(deep&&batches==8&&selections==0&&ext_trials==0);
                        let mut expected=prior.to_vec();expected.extend(&live);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if negative{vec![]}else{target.clone()}));selections+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if (program_hash==ih||program_hash==dv)&&!saved=>{
                        assert!(outside&&!negative&&single_batches==7&&ext_trials<examples.len());
                        assert_eq!(program_hash,if deep{dv.clone()}else{ih.clone()});
                        assert_eq!((batches,selections),if deep{(8,1)}else{(0,0)});
                        let e=&examples[ext_trials];let mut expected=target.to_vec();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));ext_trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE||key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!saved&&switched&&trials==6);
                        if outside{assert_eq!(key,B39_EXPANDED_RULE);assert_eq!(bytes,target);assert_eq!(ext_trials,if deep{8}else{7});}
                        else{assert_eq!(key,B39_RULE);assert_eq!(bytes,selected);assert_eq!(ext_trials,0);}
                        assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_RULE||key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(key,if outside{B39_EXPANDED_RULE}else{B39_RULE});
                        assert_eq!(t.payload,if outside{target.to_vec()}else{selected.to_vec()});loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(saved&&loaded&&!negative&&execs<24);
                        assert_eq!(program_hash,if deep{dv.clone()}else if outside{ih.clone()}else{oh.clone()});
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=if outside{target.to_vec()}else{selected.to_vec()};expected.extend(&x);
                        assert_eq!(input,expected);
                        let actual=serde_json::from_slice::<Value>(&t.payload).unwrap();
                        let expected_value=if missed{b39_rule_value(selected,&x)}else{truth(&x)};
                        assert_eq!(actual,Value::U32(expected_value));
                        if actual!=Value::U32(truth(&x)){wrong+=1;}
                        execs+=1;
                    },
                    None=>{},_=>panic!("unexpected B39 module handoff action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(if switched{&rh}else{&lh}));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(wrong,if missed{24}else{0});
            if missed{println!("B39_DEPTH_FALSE_NEGATIVE ordinal={ordinal} published_old=true wrong={wrong} checked={execs} recovery_triggered=false");}
            assert!(candidate&&switched);assert_eq!(old_reads,if deep{3}else if outside{2}else{1});assert_eq!((filters,scored,trials),(5,scores.len(),6));
            assert_eq!((reads,requests,single_batches,ext_trials,execs),
                if !outside{(5,3,0,0,24)}else if negative{(7,5,7,0,0)}else if deep{(7,5,7,8,24)}else{(6,4,7,7,24)});
            if outside{assert_eq!(single_live,expected_single_mask);}
            assert_eq!((batches,selections),if deep{(8,1)}else{(0,0)});
            assert_eq!((saved,loaded),(!negative,!negative));
            assert_eq!(w.state.objects.contains_key(B39_RULE),!outside);assert_eq!(w.state.objects.contains_key(B39_EXPANDED_RULE),outside&&!negative);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if negative{u32::MAX}else{24})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let autonomous_fee=phase_fees.values().map(|&(_,a,v)|a+v).sum::<u64>();
            assert_eq!(setup+response+autonomous_fee,fees);
            assert_eq!(phase_fees.get("handoff").map(|&(_,a,v)|a+v),Some(switch_fee));
            for (phase,(ticks,action_a,vm_a)) in &phase_fees{
                println!("B39_DEPTH_COST ordinal={ordinal} mode={mode} phase={phase} ticks={ticks} action_A={action_a} vm_A={vm_a} total_A={}",action_a+vm_a);
            }
            println!("B39_DEPTH_COST_SUM ordinal={ordinal} mode={mode} setup_A={setup} response_A={response} autonomous_A={autonomous_fee} total_A={fees} steps={} remaining_A={}",w.state.step,30000-fees);
            println!("B39_DEPTH_HANDOFF alternate={alternate} batches={batches} selections={selections} ordinal={ordinal} mode={mode} switched={switched} requests={requests} filters={filters} single_batches={single_batches} trials={trials} ext_trials={ext_trials} correct={} wrong={wrong} rejected={negative} setup_A={setup} response_A={response} switch_A={switch_fee} total_A={fees} replay=true",execs-wrong);
        }}
    }


    // B39f.3r: paid primitive for prior-agreement scoring.
    // Input = prior4 || live-single byte || live-double8 || nonempty query.
    // Score counts surviving edit descriptors agreeing with the prior's
    // prediction, not an observed label. No candidate answer is supplied.
    fn b39_prior_agreement_tool()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|q.id=="entry");
        let entry=&mut blocks[0];
        entry.instructions.retain(|i|i.id<=5||(13..=45).contains(&i.id));
        let i=|id,op|Instruction{id,op};
        entry.instructions.splice(5..5,[
            i(6,Op::ConstU32(13)),i(7,Op::Len(0)),i(8,Op::Sub(7,6)),
            i(10,Op::Slice(0,6,8)),i(9,Op::ConstU32(9)),
            i(50,Op::Slice(0,5,9)),
        ]);
        let ctx=vec![44,13,14,15,17,1,2,45,50];
        entry.terminator=Terminator::Jump{target:"score".into(),args:ctx.clone()};
        let mut ins=vec![];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[13,14,15,17];
        let mut first=vec![];
        for o in 0..2{for f in features{
            first.push(emit(if o==0{Op::Add(44,f)}else{Op::Xor(44,f)}));
        }}
        let mut count=1u32;
        // Direct per-bit intersection, using live mask bytes from the caller.
        for row in 0..9u32{
            let index=emit(Op::ConstU32(row));
            let live=emit(Op::ByteAt(50,index));
            for k in 0..8u32{
                let feature=features[(k%4) as usize];
                let pred=if row==0{first[k as usize]}else{
                    let a=first[(row-1) as usize];
                    emit(if k<4{Op::Add(a,feature)}else{Op::Xor(a,feature)})
                };
                // All predictions <2048 under the existing input contract.
                let diff=emit(Op::Xor(pred,44));
                let prev=emit(Op::Sub(diff,2));
                let equal=emit(Op::Div(prev,45));
                let weight=emit(Op::ConstU32(1<<k));
                let masked=emit(Op::And(live,weight));
                let bit=emit(Op::Div(masked,weight));
                let surviving=emit(Op::And(equal,bit));
                count=emit(Op::Add(count,surviving));
            }
        }
        blocks.push(Block{id:"score".into(),params:ctx.into_iter().map(|id|Param{id,ty:if id==50{Type::Bytes}else{Type::U32}}).collect(),
            instructions:ins,terminator:Terminator::Return{value:count}});
        p.functions[0].returns=Type::U32;
        p.validate().expect("B39 prior-agreement score");p
    }

    // B39f.3t: count matching live descriptors by row masks and an
    // eight-bit population-count table. The table contains only popcounts
    // of bytes, not rule predictions, observations, or query rankings.
    fn b39_packed_prior_agreement_tool()->Program{
        let mut p=b39_prior_agreement_tool();
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="score").unwrap();
        let i=|id,op|Instruction{id,op};
        let table=(0..=255u32).map(|x|x.count_ones() as u8).collect::<Vec<_>>();
        let mut ins=vec![i(51,literal(&table)),i(52,Op::ConstU32(2047))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[13,14,15,17];
        let mut first=vec![];let mut inverse=vec![];
        for o in 0..2{for f in features{
            first.push(emit(if o==0{Op::Add(44,f)}else{Op::Xor(44,f)}));
            let z=emit(if o==0{Op::Sub(44,f)}else{Op::Xor(44,f)});
            inverse.push(if o==0{emit(Op::And(z,52))}else{z});
        }}
        let weights=(0..8u32).map(|k|emit(Op::ConstU32(1<<k))).collect::<Vec<_>>();
        let mut count=1u32;
        for row in 0..9usize{
            let index=emit(Op::ConstU32(row as u32));
            let live=emit(Op::ByteAt(50,index));
            let mut flags=vec![];
            for k in 0..8usize{
                let (a,z)=if row==0{(first[k],44)}else{(first[row-1],inverse[k])};
                let diff=emit(Op::Xor(a,z));let prev=emit(Op::Sub(diff,2));
                let flag=emit(Op::Div(prev,45));
                let negative=emit(Op::Sub(1,flag));
                flags.push(emit(Op::And(negative,weights[k])));
            }
            let mut mask=1u32;
            for bit in flags{mask=emit(Op::Add(mask,bit));}
            let matching=emit(Op::And(mask,live));
            let n=emit(Op::ByteAt(51,matching));count=emit(Op::Add(count,n));
        }
        q.instructions=ins;q.terminator=Terminator::Return{value:count};
        p.validate().expect("B39 packed prior agreement");p
    }

    // B39f.4a: exact score over the actual live bits only. The byte table
    // maps a nonzero mask to its least-set-bit index; no predictions cached.
    fn b39_sparse_prior_agreement_tool()->Program{
        let mut p=b39_prior_agreement_tool();
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|q.id=="entry");
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let branch=|condition,yes:&str,ya,no:&str,na|Terminator::Branch{condition,if_true:yes.into(),true_args:ya,if_false:no.into(),false_args:na};
        // features, live bytes, prior prediction, row index, count.
        let ctx=||vec![b(22),b(50),u(44),u(71),u(72)];
        let a=||vec![22,50,44,71,72];
        let row=||{let mut v=ctx();v.push(u(73));v};
        let ra=||{let mut v=a();v.push(73);v};
        let bit=||{let mut v=row();v.push(u(74));v};
        let ba=||{let mut v=ra();v.push(74);v};
        blocks[0].terminator=jump("rows",vec![22,50,44,1,1]);
        let table=(0..=255u32).map(|n|if n==0{0}else{n.trailing_zeros() as u8}).collect::<Vec<_>>();
        blocks.extend([
            block("rows",ctx(),vec![],Terminator::RepeatBounded{limit:9,body:"row_read".into(),body_args:a(),done:"done".into(),done_args:vec![72]}),
            block("row_read",ctx(),vec![i(10,Op::ConstU32(0)),i(73,Op::ByteAt(50,71)),i(11,Op::EqU32(73,10))],
                branch(11,"row_next",a(),"row_kind",ra())),
            block("row_kind",row(),vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(71,10))],
                branch(11,"bits",vec![22,50,44,71,72,73,44],"row_first",ra())),
            block("row_first",row(),vec![i(10,Op::ConstU32(1)),i(11,Op::Sub(71,10)),i(12,Op::ConstU32(4)),
                i(13,Op::Mod(11,12)),i(14,Op::ByteAt(22,13)),i(15,Op::Div(11,12)),i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16)),
                i(18,Op::Add(44,14)),i(19,Op::Xor(44,14))],
                branch(17,"bits",vec![22,50,44,71,72,73,18],"bits",vec![22,50,44,71,72,73,19])),
            block("bits",bit(),vec![],Terminator::RepeatScoped{limit:8,aggregate_limit:72,scope:71,
                body:"bit_check".into(),body_args:ba(),done:"row_next".into(),done_args:a()}),
            block("bit_check",bit(),vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(73,10))],
                branch(11,"row_next",a(),"bit_eval",ba())),
            block("bit_eval",bit(),vec![
                i(10,literal(&table)),i(11,Op::ByteAt(10,73)),i(12,Op::ConstU32(4)),i(13,Op::Mod(11,12)),
                i(14,Op::ByteAt(22,13)),i(15,Op::Div(11,12)),i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16)),
                i(18,Op::Add(74,14)),i(19,Op::Xor(74,14)),i(20,Op::ConstU32(1)),
                i(21,Op::Sub(73,20)),i(75,Op::And(73,21))],
                branch(17,"bit_count",vec![22,50,44,71,72,75,74,18],"bit_count",vec![22,50,44,71,72,75,74,19])),
            block("bit_count",{let mut v=bit();v.push(u(76));v},vec![
                i(10,Op::Xor(76,44)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(13,Op::ConstU32(0x80000000)),i(14,Op::Div(12,13)),i(77,Op::Add(72,14))],
                jump("bits",vec![22,50,44,71,77,73,74])),
            block("row_next",ctx(),vec![i(10,Op::ConstU32(1)),i(78,Op::Add(71,10))],
                jump("rows",vec![22,50,44,78,72])),
            block("done",vec![u(72)],vec![],Terminator::Return{value:72})
        ]);
        p.validate().expect("B39 sparse prior agreement");p
    }

    // Isolated native calibration; masks are independently constructed by
    // the host from five observations, not yet acquired by an active root.

    // B39f.5o: exact prior-agreement count using high-bit packing and
    // one popcount lookup per row. Identical raw query / live-mask ABI
    // to the three earlier scorers. No target label is read.
    fn b39_highbit_prior_agreement_tool()->Program{
        let mut p=b39_prior_agreement_tool();
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="score").unwrap();
        let i=|id,op|Instruction{id,op};
        let table=(0..=255u32).map(|x|x.count_ones() as u8).collect::<Vec<_>>();
        let mut ins=vec![i(51,literal(&table)),i(52,Op::ConstU32(2047)),i(53,Op::ConstU32(1<<24))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let weights=(0..8u32).map(|k|emit(Op::ConstU32(1u32<<(24+k)))).collect::<Vec<_>>();
        let mut first=vec![44];let mut inverse=vec![];
        for op in 0..2{for f in [13u32,14,15,17]{
            first.push(emit(if op==0{Op::Add(44,f)}else{Op::Xor(44,f)}));
            let z=emit(if op==0{Op::Sub(44,f)}else{Op::Xor(44,f)});
            inverse.push(if op==0{emit(Op::And(z,52))}else{z});
        }}
        let mut count=1u32;
        for (row,&a) in first.iter().enumerate(){
            let index=emit(Op::ConstU32(row as u32));let live=emit(Op::ByteAt(50,index));
            let mut mask=1u32;
            for (&z,&w) in inverse.iter().zip(&weights){
                let diff=emit(Op::Xor(a,z));let prev=emit(Op::Sub(diff,2));
                let flag=emit(Op::And(prev,w));mask=emit(Op::Add(mask,flag));
            }
            let packed=emit(Op::Div(mask,53));let matching=emit(Op::And(packed,live));
            let n=emit(Op::ByteAt(51,matching));count=emit(Op::Add(count,n));
        }
        q.instructions=ins;q.terminator=Terminator::Return{value:count};
        p.validate().expect("B39 high-bit prior-agreement score");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_prior_agreement(){
        for variant in 0..4usize{
        let packed=variant==1;
        let tool=match variant{0=>b39_prior_agreement_tool(),1=>b39_packed_prior_agreement_tool(),2=>b39_sparse_prior_agreement_tool(),_=>b39_highbit_prior_agreement_tool()};let hash=tool.content_hash().unwrap();
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        for ordinal in [1usize,10,19,28]{
            let prior=b39_ordinal_rule(ordinal);
            let predict=|row:usize,k:usize,x:&[u8]|{
                let mut d=prior.to_vec();
                if row==0{d.extend([(k/4) as u8,(k%4) as u8]);b39_append_expression_value(&d,x)}
                else{let a=row-1;d.extend([(a/4) as u8,(a%4) as u8,(k/4) as u8,(k%4) as u8]);b39_double_expression_value(&d,x)}
            };
            let mut live=vec![0u8;9];
            for row in 0..9{for k in 0..8{
                if observations.iter().all(|x|predict(row,k,x)==b39_rule_value(prior,x)){live[row]|=1<<k;}
            }}
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
            let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;
            let mut scores=vec![];
            for x in &menu{
                let mut expected=0u32;
                for row in 0..9{for k in 0..8{
                    if live[row]&(1<<k)!=0&&predict(row,k,x)==b39_rule_value(prior,x){expected+=1;}
                }}
                let mut input=prior.to_vec();input.extend(&live);input.extend(x);
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;scores.push(expected);
            }
            let chosen=(0..menu.len()).min_by_key(|&j|(scores[j],j)).unwrap();
            assert_eq!(chosen,match ordinal{1|10=>0,19=>2,28=>3,_=>unreachable!()});
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_PRIOR_AGREEMENT variant={variant} packed={packed} ordinal={ordinal} scores={scores:?} chosen={chosen} setup_A={setup} total_A={fees} tool_B={} replay=true",tool.canonical_bytes().len());
        }}
    }
