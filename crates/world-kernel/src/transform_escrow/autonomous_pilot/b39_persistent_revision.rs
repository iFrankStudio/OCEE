
    // B39c.4: learn and commit from the original three labels; a later
    // audited fixture update supplies the fourth label. Same actor/root,
    // no reset or replacement of the continuation. A real mismatch
    // invalidates the stored rule by CAS before any new production.
    fn b39_persistent_revision_root(repair:bool,ih:&str,fh:&str)->Program{
        b39_persistent_revision_root_with_use(repair,false,ih,fh)
    }

    fn b39_persistent_revision_root_with_use(repair:bool,used:bool,ih:&str,fh:&str)->Program{
        let mut p=b39_packed_mask_root(false,ih,fh);
        let mut second=b39_four_mask_root(ih,fh);
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let status=||vec![i(1,Op::ConstU32(0)),i(3,Op::ByteAt(2,1)),i(4,Op::EqU32(1,3))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        // Both phases intentionally interpret the descriptor, never compile it.
        // Specialize constant-false branches before the existing reachability
        // pass, keeping the frozen interpreter and VM block cap unchanged.
        if used{
            for program in [&mut p,&mut second]{
                let blocks=&mut program.functions[0].blocks;
                for (id,target) in [("rule_load","interpret"),("sample","prefix")]{
                    let q=blocks.iter_mut().find(|q|q.id==id).unwrap();
                    let args=match &q.terminator{
                        Terminator::Branch{if_false,false_args,..}=>{
                            assert_eq!(if_false,target);false_args.clone()
                        },_=>unreachable!()
                    };
                    q.terminator=jump(target,args);
                }
            }
        }
        let s=&mut second.functions[0].blocks;
        let save=s.iter_mut().find(|b|b.id=="learn_save").unwrap();
        save.instructions.iter_mut().find(|x|x.id==11).unwrap().op=Op::ConstU32(1);
        // Separate loop counters/CFG IDs for the second acquisition.
        for q in s.iter_mut(){
            q.id=format!("r_{}",q.id);
            let prefix=|x:&mut String|*x=format!("r_{x}");
            match &mut q.terminator{
                Terminator::Jump{target,..}=>prefix(target),
                Terminator::Branch{if_true,if_false,..}=>{prefix(if_true);prefix(if_false);},
                Terminator::Yield{next,..}=>prefix(next),
                Terminator::RepeatBounded{body,done,..}=>{prefix(body);prefix(done);},
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        let blocks=&mut p.functions[0].blocks;
        let old=blocks.iter_mut().find(|b|b.id=="learn_saved").unwrap();
        if used{
            // The original three executions consume the actual stored v0.
            // The second acquisition/production loop has independent IDs.
            let reuse=blocks.iter_mut().find(|b|b.id=="reuse").unwrap();
            match &mut reuse.terminator{Terminator::RepeatBounded{limit,..}=>*limit=3,_=>unreachable!()}
            let done=blocks.iter_mut().find(|b|b.id=="done").unwrap();
            done.terminator=jump("revision_read_old",vec![]);
        }else{
            match &mut old.terminator{Terminator::Branch{if_true,..}=>*if_true="revision_read_old".into(),_=>unreachable!()}
        }
        blocks.extend([
            block("revision_read_old",vec![],vec![i(10,literal(B39_RULE.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"revision_old_status".into(),next_args:vec![]}),
            block("revision_old_status",vec![b(2)],status(),guard(4,"revision_old_length",vec![2])),
            block("revision_old_length",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(5)),i(12,Op::EqU32(10,11))],
                guard(12,"revision_read_labels",vec![2])),
            block("revision_read_labels",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(4)),i(80,Op::Slice(2,10,11)),
                i(12,literal(B39_EXAMPLES.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![12],next:"revision_label_status".into(),next_args:vec![80]}),
            block("revision_label_status",vec![b(80),b(2)],status(),guard(4,"revision_probe",vec![80,2])),
            block("revision_probe",vec![b(80),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(70,Op::Slice(2,11,12)),i(13,Op::ConstU32(3)),i(14,Op::JsonIndex(70,13)),
                i(15,literal(b"input")),i(16,Op::JsonFieldBytes(14,15)),i(17,literal(b"output")),
                i(81,Op::JsonFieldU32(14,17)),i(82,Op::Concat(80,16)),i(60,literal(ih.as_bytes()))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![60,82],next:"revision_probe_ok".into(),next_args:vec![81]}),
            block("revision_probe_ok",vec![u(81),b(2)],ok(),guard(13,"revision_compare",vec![81,2])),
            block("revision_compare",vec![u(81),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],
                Terminator::Branch{condition:14,if_true:"revision_keep".into(),true_args:vec![],
                    if_false:"revision_quarantine".into(),false_args:vec![]}),
            block("revision_keep",vec![],vec![i(10,literal(b""))],jump("r_learned_entry",vec![10])),
            block("revision_quarantine",vec![],vec![i(10,literal(B39_RULE.as_bytes())),i(11,literal(b"")),i(12,Op::ConstU32(0))],
                Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"revision_quarantined".into(),next_args:vec![]}),
            block("revision_quarantined",vec![b(2)],ok(),guard(13,"revision_decide",vec![])),
            block("revision_decide",vec![],vec![i(10,Op::ConstBool(repair)),i(11,literal(b""))],
                Terminator::Branch{condition:10,if_true:"r_entry".into(),true_args:vec![11],
                    if_false:"failed".into(),false_args:vec![]})
        ]);
        blocks.append(s);
        // Remove disconnected first-stage production/compilation blocks.
        let mut reachable=std::collections::BTreeSet::new();let mut todo=vec!["entry".to_string()];
        while let Some(id)=todo.pop(){
            if !reachable.insert(id.clone()){continue;}
            let q=blocks.iter().find(|b|b.id==id).unwrap();
            match &q.terminator{
                Terminator::Jump{target,..}=>todo.push(target.clone()),
                Terminator::Branch{if_true,if_false,..}=>todo.extend([if_true.clone(),if_false.clone()]),
                Terminator::Yield{next,..}=>todo.push(next.clone()),
                Terminator::RepeatBounded{body,done,..}=>todo.extend([body.clone(),done.clone()]),
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        blocks.retain(|q|reachable.contains(&q.id));
        if used{println!("B39_USED_ROOT_BLOCKS count={}",blocks.len());}
        p.validate().expect("B39 persistent revision");p
    }


    // B39c.8: only the four read-only relearning filters may retry, once,
    // and only on the actual Gas receipt. No retry for a CAS or bad payload.
    fn b39_revision_retry_root(ih:&str,fh:&str)->Program{
        let mut p=b39_persistent_revision_root_with_use(true,true,ih,fh);
        let blocks=&mut p.functions[0].blocks;
        // Both roots always select the factored path. Remove the dead
        // sequential header and redirect its fail-only successor.
        for prefix in ["","r_"]{
            let load=blocks.iter_mut().find(|q|q.id==format!("{prefix}learn_load")).unwrap();
            let (target,args)=match &load.terminator{
                Terminator::Branch{if_true,true_args,..}=>(if_true.clone(),true_args.clone()),
                _=>unreachable!()
            };
            load.terminator=Terminator::Jump{target,args};
            for k in 0..(if prefix.is_empty(){3}else{4}){
                let compare=blocks.iter_mut().find(|q|q.id==format!("{prefix}learn_compare_{k}")).unwrap();
                match &mut compare.terminator{
                    Terminator::Branch{if_false,false_args,..}=>{
                        *if_false=format!("{prefix}failed");false_args.clear();
                    },_=>unreachable!()
                }
            }
        }
        blocks.retain(|q|!matches!(q.id.as_str(),"learn_header"|"r_learn_header"|"learn_next"|"r_learn_next"));
        for k in 0..4{
            let name=format!("r_filter_sample_{k}");let attempt=format!("r_filter_attempt_{k}");
            let checked=format!("r_filter_checked_{k}");let retry=format!("r_filter_retry_{k}");
            let sample=blocks.iter_mut().find(|q|q.id==name).unwrap();
            let mut body=sample.clone();body.id=attempt.clone();
            let params=sample.params.clone();let args=params.iter().map(|p|p.id).collect::<Vec<_>>();
            sample.instructions.clear();
            sample.terminator=Terminator::RepeatBounded{limit:2,body:attempt,body_args:args.clone(),
                done:"r_failed".into(),done_args:vec![]};
            let check=blocks.iter_mut().find(|q|q.id==checked).unwrap();
            match &mut check.terminator{
                Terminator::Branch{if_false,false_args,..}=>{
                    *if_false=retry.clone();*false_args=args.clone();false_args.push(11);
                },_=>unreachable!()
            }
            let mut retry_params=params;retry_params.push(Param{id:11,ty:Type::Bytes});
            blocks.extend([body,Block{id:retry,params:retry_params,instructions:vec![
                Instruction{id:10,op:literal(b"Gas")},Instruction{id:12,op:Op::EqBytes(11,10)}],
                terminator:Terminator::Branch{condition:12,if_true:name,true_args:args,
                    if_false:"r_failed".into(),false_args:vec![]}}]);
        }
        println!("B39_RETRY_ROOT_BLOCKS count={}",blocks.len());
        p.validate().expect("B39 bounded Gas retry");p
    }

    #[test]
    fn s29_b39_persistent_revision_native(){b39_persistent_revision_matrix(false);}

    #[test]
    fn s29_b39_used_knowledge_revision_native(){b39_persistent_revision_matrix(true);}

    #[test]
    fn s29_b39_revision_budget_native(){
        for startup in [6500u64,7000]{b39_persistent_revision_matrix_budget(true,Some(startup),false,false,false);}
    }

    #[test]
    fn s29_b39_revision_epoch_resume_native(){
        for startup in [6500u64,7000]{b39_persistent_revision_matrix_budget(true,Some(startup),true,false,false);}
    }

    #[test]
    fn s29_b39_revision_gas_retry_native(){
        for startup in [6500u64,7000]{b39_persistent_revision_matrix_budget(true,Some(startup),true,true,false);}
    }

    #[test]
    fn s29_b39_revision_continuous_schedule_native(){
        for startup in [6500u64,7000]{b39_persistent_revision_matrix_budget(true,Some(startup),true,true,true);}
    }

    fn b39_persistent_revision_matrix(used:bool){b39_persistent_revision_matrix_budget(used,None,false,false,false);}

    fn b39_persistent_revision_matrix_budget(used:bool,limit:Option<u64>,resume:bool,retry:bool,continuous:bool){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        for &repair in if limit.is_some(){&[true][..]}else{&[false,true][..]}{
            let root=if retry{b39_revision_retry_root(&ih,&fh)}else if used{b39_persistent_revision_root_with_use(repair,true,&ih,&fh)}else{b39_persistent_revision_root(repair,&ih,&fh)};let rh=root.content_hash().unwrap();
            for &target_j in if limit.is_some(){&[8usize,20,50,54][..]}else{&[0usize,4,8,20,50,32,54][..]}{
                let negative=target_j==54;let target=b39_ordinal_rule(if negative{0}else{target_j});
                let samples=if target_j==32{[vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9],vec![21,3]]}
                    else{[vec![1],vec![2],vec![3],vec![21,3]]};
                let examples=samples.iter().enumerate().map(|(k,input)|TransformExample{input:input.clone(),
                    output:if negative&&k==3{1_000_000}else{b39_rule_value(target,input)}}).collect::<Vec<_>>();
                let first=(0..54).find(|&j|examples[..3].iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).unwrap();
                let old=b39_ordinal_rule(first);
                let mismatch=b39_rule_value(old,&examples[3].input)!=examples[3].output;
                assert_eq!(mismatch,matches!(target_j,8|20|50|54));
                let winner=(0..54).find(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output));
                let final_rule=if !mismatch{Some(old)}else if repair{winner.map(b39_ordinal_rule)}else{None};
                let labels=serde_json::to_vec(&examples[..3]).unwrap();
                let revised=serde_json::to_vec(&examples).unwrap();
                let startup=limit.unwrap_or(30000);
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                    (format!("/self/versions/{fh}"),filter.canonical_bytes()),(B39_EXAMPLES.into(),labels.clone()),
                    (format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                assert!(!w.state.objects.contains_key(B39_RULE));
                let setup=fees;let mut reads=0usize;let mut filters=0usize;let mut trials=0usize;let mut writes=0usize;
                let mut old_reads=0usize;let mut probed=false;let mut execs=0usize;
                let mut intervention_fee=0u64;let mut old_execs=0usize;let mut old_wrong=0usize;
                let old_limit=if used{3}else{0};let mut exhausted=false;
                let mut ledger= startup;let mut expired=0u64;let mut gas_action=false;let mut interrupted_step=0u64;
                let mut interrupted_filters=0usize;let mut idle_ticks=0u64;
                let mut starvation_ticks=0u64;let mut failed_calls=0usize;let mut starvation_a=0u64;
                while w.state.step<(if resume{512}else{256}){
                    if resume&&w.state.step==256{
                        assert!(exhausted);
                        if continuous{expired=w.state.nodes[&NodeId::A].gas_available;}
                        ledger+=startup-expired;
                    }
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(r.a_credited,0);
                    if r.code!=Code::Ok{
                        assert!(limit.is_some());assert_eq!(r.code,Code::Gas);
                        assert_eq!(writes,2);assert!(probed);assert_eq!(execs,0);
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,ledger-fees);
                        if continuous&&exhausted{
                            assert!(w.state.step<=256,"unexpected second-epoch Gas");
                            let object=&w.state.objects[B39_RULE];assert_eq!(object.version,1);assert!(object.bytes.is_empty());
                            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                            if let Some(action)=&w.audit.last().unwrap().action{
                                match action{
                                    Action::Exec{program_hash,input,..}=>{
                                        assert_eq!(program_hash,&fh);assert!(filters>=3&&filters<7);
                                        assert_eq!(serde_json::from_slice::<TransformExample>(input).unwrap(),examples[filters-3]);
                                        failed_calls+=1;
                                    },_=>panic!("Gas outside retryable filter during starvation")
                                }
                            }
                            starvation_ticks+=1;starvation_a+=r.gas_charged+r.vm_gas_charged;
                            continue;
                        }
                        assert!(!exhausted);exhausted=true;
                        if !resume{break;}
                        interrupted_step=w.state.step;interrupted_filters=filters;
                        gas_action=w.audit.last().unwrap().action.is_some();
                        if retry&&gas_action{
                            match &w.audit.last().unwrap().action{
                                Some(Action::Exec{program_hash,input,..})=>{
                                    assert_eq!(program_hash,&fh);assert!(filters>=3&&filters<7);
                                    assert_eq!(serde_json::from_slice::<TransformExample>(input).unwrap(),examples[filters-3]);
                                },_=>panic!("Gas outside retryable filter")
                            }
                        }
                        if continuous{
                            failed_calls=usize::from(gas_action);
                            continue;
                        }
                        expired=w.state.nodes[&NodeId::A].gas_available;
                        let saved_host=w.state.organisms[&ORGANISM_ID].clone();
                        let saved_rule=w.state.objects[B39_RULE].clone();
                        assert_eq!(saved_rule.version,1);assert!(saved_rule.bytes.is_empty());
                        while w.state.step<256{
                            let idle=w.tick(None);assert_eq!(idle,replay.tick(None));assert_eq!(idle.code,Code::Ok);
                            assert_eq!(idle.gas_charged+idle.vm_gas_charged+idle.a_credited,0);
                            assert_eq!(w.state.organisms[&ORGANISM_ID],saved_host);
                            assert_eq!(w.state.objects[B39_RULE],saved_rule);
                            assert_eq!(w.state.nodes[&NodeId::A].gas_available,expired);idle_ticks+=1;
                        }
                        assert_eq!(w.snapshot_json(),replay.snapshot_json());
                        continue;
                    }
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,ledger-fees);
                    if continuous&&exhausted&&w.state.step<=256{
                        let object=&w.state.objects[B39_RULE];assert_eq!(object.version,1);assert!(object.bytes.is_empty());
                        assert!(w.audit.last().unwrap().action.is_none(),"unexpected successful action during starvation");
                        starvation_ticks+=1;starvation_a+=r.gas_charged+r.vm_gas_charged;
                    }
                    let action=w.audit.last().unwrap().action.clone();
                    match action{
                        Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                            assert_eq!(r.payload,if reads==0{labels.clone()}else{revised.clone()});
                            reads+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                            let k=if writes==0{filters}else{filters-3};
                            assert!(if writes==0{k<3}else{repair&&mismatch&&writes==2&&k<4&&probed});
                            let e=&examples[k];assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                            let mut expected=vec![0u8;7];
                            for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{expected[j/8]|=1<<(j%8);}}
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(expected));filters+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if writes==0=>{
                            assert_eq!(program_hash,ih);assert_eq!(filters,3);assert!(trials<3);
                            let e=&examples[trials];let mut expected=old.to_vec();expected.extend(&e.input);
                            assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if !probed&&used&&old_execs<old_limit=>{
                            assert_eq!(writes,1);assert_eq!(reads,1);assert_eq!(old_reads,1);assert_eq!(program_hash,ih);
                            let raw=(0..8*(old_execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            let mut expected=old.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                            let value=b39_rule_value(old,&raw);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));
                            if value!=b39_rule_value(target,&raw){old_wrong+=1;}old_execs+=1;
                            if old_execs==old_limit{
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:revised.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                intervention_fee=r.gas_charged+r.vm_gas_charged;fees+=intervention_fee;
                                assert_eq!(w.state.objects[B39_EXAMPLES].version,1);
                            }
                        },
                        Some(Action::Exec{program_hash,input,..}) if !probed=>{
                            assert_eq!(program_hash,ih);assert_eq!(writes,1);assert_eq!(old_reads,if used{2}else{1});assert_eq!(reads,2);assert_eq!(old_execs,old_limit);
                            let e=&examples[3];let mut expected=old.to_vec();expected.extend(&e.input);assert_eq!(input,expected);
                            let value=b39_rule_value(old,&e.input);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));assert_eq!(value!=e.output,mismatch);
                            probed=true;
                        },
                        Some(Action::Exec{program_hash,input,..}) if writes==2=>{
                            assert_eq!(program_hash,ih);assert!(repair&&mismatch&&filters==7);
                            let e=&examples[trials-3];let rule=final_rule.unwrap();let mut expected=rule.to_vec();expected.extend(&e.input);
                            assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                            let object=&w.state.objects[B39_RULE];
                            assert_eq!(object.version,writes as u64);assert_eq!(object.bytes,bytes);
                            match writes{
                                0=>{assert_eq!(expected_version,None);assert_eq!(bytes,old.to_vec());assert_eq!(trials,3);},
                                1=>{assert!(mismatch&&probed);assert_eq!(expected_version,Some(0));assert!(bytes.is_empty());},
                                2=>{assert!(repair&&mismatch&&probed);assert_eq!(expected_version,Some(1));
                                    assert_eq!(bytes,final_rule.unwrap().to_vec());assert_eq!(trials,7);},
                                _=>panic!("unexpected rule update")
                            }
                            writes+=1;
                            if writes==1&&!used{
                                // One paid external data update only, no rule/root edit.
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:revised.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                intervention_fee=r.gas_charged+r.vm_gas_charged;fees+=intervention_fee;
                                assert_eq!(w.state.objects[B39_EXAMPLES].version,1);
                            }
                        },
                        Some(Action::Read{key,..}) if key==B39_RULE=>{
                            old_reads+=1;
                            if !probed{assert_eq!(writes,1);assert_eq!(r.payload,old);assert!(old_reads<=if used{2}else{1});}
                            else{assert_eq!(r.payload,final_rule.unwrap());assert_eq!(writes,if mismatch{3}else{1});}
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert!(probed&&final_rule.is_some()&&old_reads==(if used{3}else{2})&&execs<24);
                            assert_eq!(program_hash,ih);let rule=final_rule.unwrap();
                            let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            let mut expected=rule.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                            assert_eq!(b39_rule_value(rule,&raw),b39_rule_value(target,&raw));
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(b39_rule_value(target,&raw)));execs+=1;
                        },
                        None=>{},_=>panic!("unexpected persistent revision action")
                    }
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,ledger-fees);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                if resume{
                    assert!(exhausted);assert_eq!(old_execs,3);assert_eq!(old_wrong,if negative{0}else{3});
                    assert!(probed);assert_eq!(reads,3);
                    if continuous{assert_eq!(idle_ticks,0);assert!(starvation_ticks<=256-interrupted_step);}
                    else{assert_eq!(idle_ticks,256-interrupted_step);}
                    let object=&w.state.objects[B39_RULE];
                    // VM exhaustion preserves the next microstep; an actual failed
                    // world call instead delivers a failure receipt to the existing guard.
                    let completed=if continuous{execs==24}else{(!gas_action||retry)&&!negative};
                    if continuous{
                        assert!(!negative||!completed);assert!(failed_calls<=2);
                        if completed{assert_eq!(w.state.last_granted_epoch,Some(1));}
                    }
                    if completed{
                        assert_eq!((writes,filters,trials,execs),(3,7,7,24));
                        assert_eq!(object.version,2);assert_eq!(object.bytes,final_rule.unwrap().to_vec());
                    }else{
                        assert_eq!(writes,2);assert_eq!(execs,0);assert_eq!(object.version,1);assert!(object.bytes.is_empty());
                        assert_eq!(trials,3);
                        if continuous{assert!((interrupted_filters..=7).contains(&filters));}
                        else{assert_eq!(filters,if gas_action&&!retry{interrupted_filters}else{7});}
                    }
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if completed{24}else{u32::MAX})));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,ledger-fees);
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    println!("B39_REVISION_RESUME continuous={continuous} starvation_ticks={starvation_ticks} starvation_A={starvation_a} failed_calls={failed_calls} retry={retry} target={target_j} root={rh} budget={startup} gas_action={gas_action} interrupted_step={interrupted_step} interrupted_filters={interrupted_filters} idle_ticks={idle_ticks} expired_A={expired} completed={completed} version={} writes={writes} filters={filters} trials={trials} execs={execs} total_A={fees} remaining_A={} replay=true",object.version,ledger-fees);
                    continue;
                }
                if limit.is_some(){
                    assert!(exhausted);assert_eq!(old_execs,3);assert_eq!(old_wrong,if negative{0}else{3});
                    assert!(probed);assert_eq!(writes,2);assert_eq!(execs,0);assert_eq!(reads,3);
                    assert!((3..7).contains(&filters));assert_eq!(trials,3);
                    let object=&w.state.objects[B39_RULE];assert_eq!(object.version,1);assert!(object.bytes.is_empty());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    println!("B39_REVISION_BUDGET target={target_j} root={rh} budget={startup} stop=Gas version={} writes={writes} filters={filters} trials={trials} old_execs={old_execs} old_wrong={old_wrong} execs={execs} total_A={fees} remaining_A={} replay=true",object.version,startup-fees);
                    continue;
                }
                let replaced=mismatch&&final_rule.is_some();
                assert_eq!(old_execs,old_limit);assert_eq!(old_wrong,if used&&matches!(target_j,8|20|50){3}else{0});
                assert!(probed);assert_eq!(reads,if repair&&mismatch{3}else{2});
                assert_eq!(filters,if repair&&mismatch{7}else{3});
                assert_eq!(trials,if replaced{7}else{3});
                assert_eq!(writes,if replaced{3}else if mismatch{2}else{1});
                assert_eq!(execs,if final_rule.is_some(){24}else{0});
                let object=&w.state.objects[B39_RULE];assert_eq!(object.version,(writes-1) as u64);
                assert_eq!(object.bytes,final_rule.map(|r|r.to_vec()).unwrap_or_default());
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if final_rule.is_some(){24}else{u32::MAX})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_PERSISTENT used={used} old_execs={old_execs} old_wrong={old_wrong} repair={repair} target={target_j} root={rh} old={old:?} mismatch={mismatch} final_rule={final_rule:?} version={} writes={writes} filters={filters} trials={trials} execs={execs} setup_A={setup} intervention_A={intervention_fee} total_A={fees} replay=true",object.version);
            }
        }
    }
