
    // B39f.2c: two bounded modules within one simulated individual.
    // The first module saves only an untrusted candidate, never a rule.
    fn b39_handoff_learning_root(ih:&str,fh:&str,dh:&str,next:&str)->Program{
        let mut p=b39_falsification_root(false,ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let q=blocks.iter_mut().find(|q|matches!(&q.terminator,Terminator::Yield{call:WorldCall::Write,..})&&
            q.instructions.iter().any(|ins|ins.op==literal(B39_RULE.as_bytes()))).expect("five-label publication edge");
        let literal_ins=q.instructions.iter_mut().find(|ins|ins.op==literal(B39_RULE.as_bytes())).unwrap();
        literal_ins.op=literal(B39_OLD_CANDIDATE.as_bytes());
        match &mut q.terminator{Terminator::Yield{next,next_args,..}=>{*next="handoff_check".into();assert!(next_args.is_empty());},_=>unreachable!()}
        blocks.extend([
            Block{id:"handoff_check".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"handoff_activate".into(),true_args:vec![],if_false:"handoff_stop".into(),false_args:vec![]}},
            Block{id:"handoff_activate".into(),params:vec![],instructions:vec![
                i(10,literal(b"/self/active")),i(11,literal(next.as_bytes())),i(12,Op::ConstU32(0))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"handoff_failed".into(),next_args:vec![]}},
            // A successful switch invalidates this continuation in the kernel.
            // Reaching this feedback block means the switch did not occur.
            Block{id:"handoff_failed".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Jump{target:"handoff_stop".into(),args:vec![]}},
            Block{id:"handoff_stop".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Return{value:10}}
        ]);
        let mut live=std::collections::BTreeSet::new();let mut todo=vec![blocks[0].id.clone()];
        while let Some(name)=todo.pop(){
            if !live.insert(name.clone()){continue;}
            let q=blocks.iter().find(|q|q.id==name).expect("handoff edge");
            match &q.terminator{
                Terminator::Jump{target,..}=>todo.push(target.clone()),
                Terminator::Branch{if_true,if_false,..}=>todo.extend([if_true.clone(),if_false.clone()]),
                Terminator::RepeatBounded{body,done,..}=>todo.extend([body.clone(),done.clone()]),
                Terminator::Yield{next,..}=>todo.push(next.clone()),
                Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        blocks.retain(|q|live.contains(&q.id));
        p.validate().expect("B39 candidate handoff root");p
    }

    // Stage two creates the sixth label request itself. The old candidate
    // is checked against the actual new label before either publication path.
    fn b39_handoff_recovery_root(old:&str,fh:&str,sh:&str,ih:&str)->Program{
        b39_add_handoff_challenge(b39_active_recovery_root(old,fh,sh,ih),old,ih)
    }

    // Shared handoff wrapper: both recovery algorithms start from the
    // same actual fifth label and use the same old-rule publication path.
    fn b39_add_handoff_challenge(mut p:Program,old:&str,ih:&str)->Program{
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let q=blocks.iter_mut().find(|q|q.id=="six_status").unwrap();
        q.terminator=guard(12,"six_prepare",vec![90,2]);
        blocks.extend([
            block("six_prepare",vec![b(90),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(4)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(83,Op::JsonFieldBytes(21,22)),
                i(23,Op::Len(83)),i(24,Op::ConstU32(2)),i(25,Op::EqU32(23,24))]);x},
                guard(25,"six_request",vec![90,83])),
            block("six_request",vec![b(90),b(83)],vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ByteAt(83,10)),i(13,Op::ByteAt(83,11)),
                i(14,Op::PackByte(13)),i(15,Op::PackByte(12)),i(84,Op::Concat(14,15)),i(16,literal(B39_CHALLENGE.as_bytes())),
                i(17,Op::ConstU32(u32::MAX))],y(WorldCall::Write,vec![16,84,17],"six_written",vec![90,84])),
            block("six_written",vec![b(90),b(84),b(2)],ok(),guard(13,"six_read",vec![90,84])),
            block("six_read",vec![b(90),b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"six_read_status",vec![90,84])),
            block("six_read_status",vec![b(90),b(84),b(2)],status(),guard(12,"six_bind",vec![90,84,2])),
            block("six_bind",vec![b(90),b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(5)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(83,Op::JsonFieldBytes(21,22)),
                i(23,Op::EqBytes(83,84))]);x},guard(23,"old_trial",vec![90,2]))
        ]);
        let q=blocks.iter_mut().find(|q|q.id=="old_trial").unwrap();
        q.terminator=y(WorldCall::Exec,vec![60,82],"old_ok",vec![90,83,81]);
        let q=blocks.iter_mut().find(|q|q.id=="old_ok").unwrap();
        q.params.insert(0,b(90));q.terminator=guard(13,"old_compare",vec![90,83,81,2]);
        let q=blocks.iter_mut().find(|q|q.id=="old_compare").unwrap();
        q.params.insert(0,b(90));q.terminator=Terminator::Branch{condition:14,if_true:"valid_save".into(),true_args:vec![90],
            if_false:"query".into(),false_args:vec![83]};
        // Reuse the publication and production graph for the valid old rule,
        // with its original interpreter and a separate record key.
        let names=["save","save_ok","read_rule","rule_status","produce_init","produce_loop","produce_call","produce_ok","done"];
        let rename=|name:&mut String|{if names.contains(&name.as_str()){*name=format!("valid_{name}");}};
        let mut originals=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
        for q in &mut originals{
            rename(&mut q.id);
            for ins in &mut q.instructions{
                if ins.op==literal(B39_EXPANDED_RULE.as_bytes()){ins.op=literal(B39_RULE.as_bytes());}
                if ins.op==literal(ih.as_bytes()){ins.op=literal(old.as_bytes());}
            }
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{},_=>unreachable!()
            }
        }
        blocks.extend(originals);
        blocks.retain(|q|q.id!="unchanged");
        p.validate().expect("B39 challenge and recovery module");p
    }

    #[test]
    fn s29_b39_module_handoff_native(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_canonical_partition_tool();let dh=partition.content_hash().unwrap();
        let extended=b39_extended_filter();let eh=extended.content_hash().unwrap();
        let selector=b39_extended_selector();let sh=selector.content_hash().unwrap();
        let interp=b39_extended_interpreter();let ih=interp.content_hash().unwrap();
        let recovery=b39_handoff_recovery_root(&oh,&eh,&sh,&ih);let rh=recovery.content_hash().unwrap();
        let learning=b39_handoff_learning_root(&oh,&fh,&dh,&rh);let lh=learning.content_hash().unwrap();
        let rules=b39_extended_descriptors();let reps=b39_canonical_ordinals();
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
        println!("B39_HANDOFF_SIZE learning={lh} recovery={rh} learning_B={} recovery_B={} learning_blocks={} recovery_blocks={}",learning.canonical_bytes().len(),recovery.canonical_bytes().len(),learning.functions[0].blocks.len(),recovery.functions[0].blocks.len());
        for kind in 0..3usize{for mode in 0..3usize{
            let outside=mode!=0;let negative=mode==2;
            let prior=b39_ordinal_rule(if kind==0{32}else{1});
            let (target,inputs)=match kind{
                0=>([1u8,0,1,2],vec![vec![1,1],vec![0],vec![0,0]]),
                1=>([0u8,0,3,4],vec![vec![4],vec![0],vec![0,0]]),
                _=>([0u8,0,1,3],vec![vec![0,0],vec![0],vec![1,0]])
            };
            let truth=|x:&[u8]|->u32{
                if !outside{return b39_rule_value(prior,x);}
                let len=x.len() as u32;let xor=x.iter().fold(0u8,|a,b|a^*b) as u32;
                let first=x[0] as u32;let last=*x.last().unwrap() as u32;
                match kind{0=>len^xor^first,1=>len+last,_=>len+last+xor}
            };
            let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            let initial=serde_json::to_vec(&examples).unwrap();
            let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
            assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),4);
            let mut alt=inputs[0].clone();alt[0]^=1;
            let probes=[[inputs[0].clone(),inputs[1].clone()].concat(),[inputs[0].clone(),inputs[2].clone()].concat(),alt.clone()];
            let q1=probes[(0..3).min_by_key(|&k|(bucket(&candidates,&probes[k]),k)).unwrap()].clone();
            assert_eq!(q1,match kind{0=>vec![0,1],1=>vec![5],_=>vec![0,0,1,0]});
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
            let selected=b39_ordinal_rule(final_set[0]);
            let q3=vec![q2[1],q2[0]];
            assert!(!examples.iter().any(|e|e.input==q3));
            examples.push(TransformExample{input:q3.clone(),output:truth(&q3)});
            assert_eq!(b39_rule_value(selected,&q3)!=examples[5].output,outside);
            let mut q4=q3.clone();q4.push(q4[0]);
            assert!(!examples.iter().any(|e|e.input==q4));
            examples.push(TransformExample{input:q4.clone(),output:if negative{10}else{truth(&q4)}});
            let labels=(3..=7).map(|n|serde_json::to_vec(&examples[..n]).unwrap()).collect::<Vec<_>>();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),(format!("/self/versions/{fh}"),filter.canonical_bytes()),
                (format!("/self/versions/{dh}"),partition.canonical_bytes()),(format!("/self/versions/{eh}"),extended.canonical_bytes()),
                (format!("/self/versions/{sh}"),selector.canonical_bytes()),(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                (format!("/self/versions/{rh}"),recovery.canonical_bytes()),(format!("/self/versions/{lh}"),learning.canonical_bytes()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),lh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut filters=0usize;let mut scored=0usize;let mut requests=0usize;let mut trials=0usize;
            let mut reads=0usize;let mut ext_filters=0usize;let mut selections=0usize;let mut ext_trials=0usize;let mut execs=0usize;
            let mut candidate=false;let mut switched=false;let mut old_read=false;let mut saved=false;let mut loaded=false;
            let mut switch_fee=0u64;let mut live=vec![255u8;8];live[7]=15;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
                let fee=t.gas_charged+t.vm_gas_charged;fees+=fee;
                match w.audit.last().unwrap().action.clone(){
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
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2||key==B39_CHALLENGE||key==B39_EXPANSION_QUERY=>{
                        assert_eq!(expected_version,None);
                        match requests{
                            0=>{assert!(!switched);assert_eq!(key,B39_QUERY_REQUEST);assert_eq!(bytes,q1);assert_eq!((filters,scored),(3,3));},
                            1=>{assert!(!switched);assert_eq!(key,B39_QUERY_REQUEST_2);assert_eq!(bytes,q2);assert_eq!((filters,scored),(4,scores.len()));},
                            2=>{assert!(switched&&old_read);assert_eq!(key,B39_CHALLENGE);assert_eq!(bytes,q3);assert_eq!(trials,5);},
                            3=>{assert!(switched&&outside&&trials==6);assert_eq!(key,B39_EXPANSION_QUERY);assert_eq!(bytes,q4);},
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
                        assert!(switched&&!old_read);assert_eq!(t.payload,selected);old_read=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==eh=>{
                        assert!(switched&&outside&&requests==4&&ext_filters<7&&selections==0);
                        let e=&examples[ext_filters];assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                        let mut m=vec![0u8;8];for (j,&d) in rules.iter().enumerate(){if b39_extended_value(d,&e.input)==e.output{m[j/8]|=1<<(j%8);}}
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(m.clone()));
                        for (a,b) in live.iter_mut().zip(m){*a&=b;}ext_filters+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(outside&&ext_filters==7&&selections==0);assert_eq!(input,live);
                        let survivors=rules.iter().enumerate().filter_map(|(j,&d)|(live[j/8]&(1<<(j%8))!=0).then_some(d)).collect::<Vec<_>>();
                        assert_eq!(survivors,if negative{vec![]}else{vec![target]});
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if negative{vec![]}else{target.to_vec()}));selections+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==ih&&!saved=>{
                        assert!(outside&&!negative&&selections==1&&ext_trials<7);
                        let e=&examples[ext_trials];let mut expected=target.to_vec();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));ext_trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE||key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!saved&&switched&&trials==6);
                        if outside{assert_eq!(key,B39_EXPANDED_RULE);assert_eq!(bytes,target);assert_eq!(ext_trials,7);}
                        else{assert_eq!(key,B39_RULE);assert_eq!(bytes,selected);assert_eq!(ext_trials,0);}
                        assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_RULE||key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(key,if outside{B39_EXPANDED_RULE}else{B39_RULE});
                        assert_eq!(t.payload,if outside{target.to_vec()}else{selected.to_vec()});loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(saved&&loaded&&!negative&&execs<24);
                        assert_eq!(program_hash,if outside{ih.clone()}else{oh.clone()});
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=if outside{target.to_vec()}else{selected.to_vec()};expected.extend(&x);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));execs+=1;
                    },
                    None=>{},_=>panic!("unexpected B39 module handoff action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(if switched{&rh}else{&lh}));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(candidate&&switched&&old_read);assert_eq!((filters,scored,trials),(5,scores.len(),6));
            assert_eq!((reads,requests,ext_filters,selections,ext_trials,execs),
                if !outside{(5,3,0,0,0,24)}else if negative{(6,4,7,1,0,0)}else{(6,4,7,1,7,24)});
            assert_eq!((saved,loaded),(!negative,!negative));
            assert_eq!(w.state.objects.contains_key(B39_RULE),!outside);assert_eq!(w.state.objects.contains_key(B39_EXPANDED_RULE),outside&&!negative);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if negative{u32::MAX}else{24})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_MODULE kind={kind} mode={mode} switched={switched} requests={requests} filters={filters} ext_filters={ext_filters} selections={selections} trials={trials} ext_trials={ext_trials} correct={execs} wrong=0 rejected={negative} setup_A={setup} response_A={response} switch_A={switch_fee} total_A={fees} replay=true");
        }}
    }


    // B39f.5z: backward parameter liveness on the frozen learning graph.
    // Instructions (including unused computations that may fault) are
    // untouched. Only dead forwarded values and matching parameters go.
    // All return values, branch conditions, scope IDs, call arguments,
    // and incoming feedback slots remain roots of liveness.
    fn b39_prune_learning_parameters(mut p:Program)->Program{
        use std::collections::{BTreeMap,BTreeSet};
        fn operands(op:&Op)->Vec<u32>{
            match op{
                Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}=>vec![],
                Op::Len(a)|Op::Sha256(a)|Op::HexEncode(a)|Op::XorFold(a)|Op::PackByte(a)|
                Op::PackU16Le(a)|Op::PackU16Be(a)|Op::TlvDecode(a)=>vec![*a],
                Op::Add(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Mod(a,b)|Op::Div(a,b)|
                Op::EqU32(a,b)|Op::EqBytes(a,b)|Op::ByteAt(a,b)|Op::Concat(a,b)|
                Op::JsonFieldBytes(a,b)|Op::JsonFieldString(a,b)|Op::JsonFieldU32(a,b)|
                Op::JsonFieldJson(a,b)|Op::JsonIndex(a,b)|Op::TlvEncode(a,b)|Op::TlvLookup(a,b)|
                Op::TlvReorder(a,b)|Op::TlvMatchesOrder(a,b)=>vec![*a,*b],
                Op::Slice(a,b,c)|Op::ReplaceByte(a,b,c)=>vec![*a,*b,*c],
                Op::Concat4(a,b,c,d)|Op::ByteStuffEncode(a,b,c,d)|Op::ByteStuffDecode(a,b,c,d)=>vec![*a,*b,*c,*d],
                Op::FindByteStrided(a,b,c,d,e)=>vec![*a,*b,*c,*d,*e],
                // Graph editors can interpret register identities in their
                // own input programs; do not apply this pass to them.
                _=>panic!("unsupported operation in learning liveness pass")
            }
        }
        fn edges(t:&Terminator)->Vec<(&str,&[u32],bool)>{
            match t{
                Terminator::Jump{target,args}=>vec![(target,args,false)],
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>vec![(if_true,true_args,false),(if_false,false_args,false)],
                Terminator::RepeatBounded{body,body_args,done,done_args,..}|
                Terminator::RepeatScoped{body,body_args,done,done_args,..}=>vec![(body,body_args,false),(done,done_args,false)],
                Terminator::Yield{next,next_args,..}=>vec![(next,next_args,true)],
                Terminator::Return{..}=>vec![]
            }
        }
        p.validate().expect("original learning graph");
        for f in &mut p.functions{
            let params=f.blocks.iter().map(|q|(q.id.clone(),q.params.iter().map(|p|p.id).collect::<Vec<_>>())).collect::<BTreeMap<_,_>>();
            let mut live=f.blocks.iter().map(|q|{
                let mut ids=BTreeSet::new();
                for ins in &q.instructions{ids.extend(operands(&ins.op));}
                match &q.terminator{
                    Terminator::Return{value}=>{ids.insert(*value);},
                    Terminator::Branch{condition,..}=>{ids.insert(*condition);},
                    Terminator::RepeatScoped{scope,..}=>{ids.insert(*scope);},
                    Terminator::Yield{args,..}=>ids.extend(args.iter().copied()),
                    _=>{}
                }
                (q.id.clone(),ids)
            }).collect::<BTreeMap<_,_>>();
            let entry=&f.blocks[0].id;
            live.get_mut(entry).unwrap().extend(params[entry].iter().copied());
            for q in &f.blocks{for (target,args,feedback) in edges(&q.terminator){
                assert_eq!(params[target].len(),args.len()+usize::from(feedback));
                if feedback{live.get_mut(target).unwrap().insert(*params[target].last().unwrap());}
            }}
            loop{
                let previous=live.clone();let mut changed=false;
                for q in &f.blocks{for (target,args,_) in edges(&q.terminator){
                    for (&arg,&param) in args.iter().zip(&params[target]){
                        if previous[target].contains(&param){changed|=live.get_mut(&q.id).unwrap().insert(arg);}
                    }
                }}
                if !changed{break;}
            }
            let keep=params.iter().map(|(name,ids)|(name.clone(),ids.iter().map(|id|live[name].contains(id)).collect::<Vec<_>>())).collect::<BTreeMap<_,_>>();
            let prune=|target:&str,args:&mut Vec<u32>|{
                assert!(keep[target].len()==args.len()||keep[target].len()==args.len()+1);
                *args=args.iter().enumerate().filter_map(|(n,&id)|keep[target][n].then_some(id)).collect();
            };
            for q in &mut f.blocks{
                q.params.retain(|p|live[&q.id].contains(&p.id));
                match &mut q.terminator{
                    Terminator::Jump{target,args}=>prune(target,args),
                    Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{prune(if_true,true_args);prune(if_false,false_args);},
                    Terminator::RepeatBounded{body,body_args,done,done_args,..}|
                    Terminator::RepeatScoped{body,body_args,done,done_args,..}=>{prune(body,body_args);prune(done,done_args);},
                    Terminator::Yield{next,next_args,..}=>prune(next,next_args),
                    Terminator::Return{..}=>{}
                }
            }
        }
        p.validate().expect("parameter-pruned learning graph");p
    }


    // B39f.6a: replace the three duplicated ordinal-by-ordinal counts
    // with byte-level population counts of the same canonical live set.
    // The table is generic popcount, not predictions, labels or winners.
    fn b39_compact_learning_counts(mut p:Program,ih:&str,fh:&str,dh:&str)->Program{
        let reference=b39_query_sufficiency_root(ih,fh,dh);
        let q=reference.functions[0].blocks.iter().find(|q|q.id=="sufficiency_count").unwrap();
        let count=match &q.terminator{Terminator::Branch{false_args,..}=>*false_args.last().unwrap(),_=>unreachable!()};
        let prefix=&q.instructions[..q.instructions.len()-1];
        assert_eq!(prefix.last().unwrap().id,count);
        let mut canonical=[0u8;7];
        for j in b39_canonical_ordinals(){canonical[j/8]|=1u8<<(j%8);}
        let table=(0..256u32).map(|x|x.count_ones() as u8).collect::<Vec<_>>();
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![i(1,Op::ConstU32(0))];
        let mut next=1000u32;
        let mut emit=|op|{let id=next;next+=1;ins.push(i(id,op));id};
        let t=emit(literal(&table));
        let mut acc=1;
        for (row,mask) in canonical.into_iter().enumerate(){
            let k=emit(Op::ConstU32(row as u32));
            let a=emit(Op::ByteAt(100,k));let b=emit(Op::ByteAt(101,k));let c=emit(Op::ByteAt(102,k));
            let ab=emit(Op::And(a,b));let abc=emit(Op::And(ab,c));
            let m=emit(Op::ConstU32(u32::from(mask)));
            let live=emit(Op::And(abc,m));let n=emit(Op::ByteAt(t,live));
            acc=emit(Op::Add(acc,n));
        }
        ins.push(i(count,Op::Add(acc,1)));
        let mut replaced=0;
        for block in &mut p.functions[0].blocks{
            if block.instructions.starts_with(prefix){
                assert!(block.params.iter().any(|p|p.id==100));
                assert!(block.instructions.iter().all(|i|i.id<1000));
                block.instructions.splice(..prefix.len(),ins.clone());
                replaced+=1;
            }
        }
        assert_eq!(replaced,3,"all three learning cardinality gates must be preserved");
        p.validate().expect("B39 bytewise canonical live count");p
    }


    // B39f.6m: local SSA alpha-renaming. Every block is an independent
    // register namespace; edges pass values in parameter order.
    // No constants, graph edges, loop counters or world-call semantics
    // change. Do not use on graph-introspective programs.
    fn b39_compact_lifecycle_registers(mut p:Program)->Program{
        use std::collections::BTreeMap;
        p.validate().expect("original alpha-renaming input");
        for f in &mut p.functions{for q in &mut f.blocks{
            let mut ids=BTreeMap::new();
            for (n,id) in q.params.iter().map(|p|p.id).chain(q.instructions.iter().map(|i|i.id)).enumerate(){
                assert!(ids.insert(id,n as u32).is_none(),"duplicate local register");
            }
            let remap=|a:&mut u32|*a=*ids.get(a).expect("local register operand");
            let many=|a:&mut Vec<u32>|{for v in a{remap(v);}};
            for param in &mut q.params{remap(&mut param.id);}
            for ins in &mut q.instructions{
                remap(&mut ins.id);
                match &mut ins.op{
                    Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}=>{},
                    Op::Len(a)|Op::Sha256(a)|Op::HexEncode(a)|Op::XorFold(a)|Op::PackByte(a)|
                    Op::PackU16Le(a)|Op::PackU16Be(a)|Op::TlvDecode(a)=>remap(a),
                    Op::Add(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Mod(a,b)|Op::Div(a,b)|
                    Op::EqU32(a,b)|Op::EqBytes(a,b)|Op::ByteAt(a,b)|Op::Concat(a,b)|
                    Op::JsonFieldBytes(a,b)|Op::JsonFieldString(a,b)|Op::JsonFieldU32(a,b)|
                    Op::JsonFieldJson(a,b)|Op::JsonIndex(a,b)|Op::TlvEncode(a,b)|Op::TlvLookup(a,b)|
                    Op::TlvReorder(a,b)|Op::TlvMatchesOrder(a,b)=>{remap(a);remap(b);},
                    Op::Slice(a,b,c)|Op::ReplaceByte(a,b,c)=>{remap(a);remap(b);remap(c);},
                    Op::Concat4(a,b,c,d)|Op::ByteStuffEncode(a,b,c,d)|Op::ByteStuffDecode(a,b,c,d)=>{
                        remap(a);remap(b);remap(c);remap(d);
                    },
                    Op::FindByteStrided(a,b,c,d,e)=>{remap(a);remap(b);remap(c);remap(d);remap(e);},
                    _=>panic!("unsupported alpha-renaming operation")
                }
            }
            match &mut q.terminator{
                Terminator::Return{value}=>remap(value),
                Terminator::Jump{args,..}=>many(args),
                Terminator::Branch{condition,true_args,false_args,..}=>{remap(condition);many(true_args);many(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}=>{many(body_args);many(done_args);},
                Terminator::RepeatScoped{scope,body_args,done_args,..}=>{remap(scope);many(body_args);many(done_args);},
                Terminator::Yield{args,next_args,..}=>{many(args);many(next_args);}
            }
        }}
        p.validate().expect("alpha-renamed lifecycle graph");p
    }
