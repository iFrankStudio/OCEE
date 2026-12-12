
    // B39f.4z: use the bound feedback record, reread it and the evidence,
    // verify all seven labels independently, then reuse the production graph.
    // The initial third-depth mask remains a fixture, not a life-generated mask.
    fn b39_third_publication_root(old:&str,selector:&str,score:&str,verify:&str)->Program{
        let mut p=b39_third_feedback_root(selector,score,verify);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let q=blocks.iter_mut().find(|q|q.id=="staged").unwrap();
        q.terminator=guard(13,"staged_read",vec![]);
        blocks.retain(|q|q.id!="done");
        blocks.extend([
            block("staged_read",vec![],vec![i(10,literal(B39_THIRD_STAGED.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"staged_status",vec![])),
            block("staged_status",vec![b(2)],status(),guard(12,"staged_decode",vec![2])),
            block("staged_decode",vec![b(2)],{let mut v=strip(80);v.extend([i(20,Op::Len(80)),i(21,Op::ConstU32(42)),i(22,Op::EqU32(20,21))]);v},guard(22,"bound_labels_read",vec![80])),
            block("bound_labels_read",vec![b(80)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"bound_labels_status",vec![80])),
            block("bound_labels_status",vec![b(80),b(2)],status(),guard(12,"bound_labels_decode",vec![80,2])),
            block("bound_labels_decode",vec![b(80),b(2)],{let mut v=strip(70);v.extend([
                i(20,Op::ConstU32(0)),i(21,Op::ConstU32(10)),i(22,Op::ConstU32(32)),
                i(90,Op::Slice(80,20,21)),i(23,Op::Slice(80,21,22)),i(24,Op::Sha256(70)),
                i(25,Op::EqBytes(23,24)),i(71,Op::ConstU32(0))]);v},guard(25,"verify_loop",vec![70,90,71]))
        ]);
        // Reuse the independently accepted publication/production subgraph;
        // prepend the descriptor length only on interpreter calls.
        let tail=b39_active_recovery_root(old,selector,selector,verify);
        for mut q in tail.functions[0].blocks.iter().filter(|q|q.id.starts_with("verify_")||
            matches!(q.id.as_str(),"save"|"save_ok"|"read_rule"|"rule_status"|"produce_init"|"produce_loop"|"produce_call"|"produce_ok"|"done")).cloned(){
            if matches!(q.id.as_str(),"verify_call"|"produce_call"){
                let raw=if q.id=="verify_call"{82}else{19};
                q.instructions.extend([i(300,Op::ConstU32(10)),i(301,Op::PackByte(300)),i(302,Op::Concat(301,raw))]);
                if let Terminator::Yield{args,..}=&mut q.terminator{args[1]=302;}else{unreachable!()}
            }
            blocks.push(q);
        }
        p.validate().expect("B39 third-depth publication root");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_publication(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let decoder=b39_third_pair_selector();let dh=decoder.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let verify=b39_folded_depth_interpreter();let vh=verify.content_hash().unwrap();
        let root=b39_third_publication_root(&oh,&dh,&sh,&vh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);let mut target=prior.to_vec();target.extend([0,3,0,3,0,3]);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let truth=|x:&[u8]|b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
        let mut examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let six=serde_json::to_vec(&examples).unwrap();let probe=vec![0,5];
        examples.push(TransformExample{input:probe.clone(),output:truth(&probe)});
        let seven=serde_json::to_vec(&examples).unwrap();
        let mut live=vec![0u8;64];
        for n in 0..512usize{
            if obs.iter().all(|x|{
                let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                [n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,x),|a,&k|if k<4{a+features[k]}else{a^features[k%4]})==truth(x)
            }){live[n/8]|=1u8<<(n%8);}
        }
        assert_eq!(live.iter().map(|v|v.count_ones()).sum::<u32>(),2);
        let mut record=prior.to_vec();record.extend(live);
        for mode in 0..3usize{
            let positive=mode==0;
            let mut feedback=examples.iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            let mut initial=examples[..6].iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            // In mode 2, a supplied mask is inconsistent with a historical
            // observation from the start. The seventh feedback still selects
            // the target, but full independent verification must reject it.
            if mode==2{initial[0].output+=1;feedback[0].output+=1;}
            let initial=if mode==2{serde_json::to_vec(&initial).unwrap()}else{six.clone()};
            let feedback=if mode==2{serde_json::to_vec(&feedback).unwrap()}else{seven.clone()};
            let mut staged=target.clone();use sha2::Digest as _;staged.extend(sha2::Sha256::digest(&feedback));
            let mut altered=examples.iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            altered[0].output+=1;let altered=serde_json::to_vec(&altered).unwrap();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{dh}"),decoder.canonical_bytes()),
                (format!("/self/versions/{sh}"),score.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_THIRD_MASK.into(),record.clone()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut decodes=0;let mut scores=0;let mut requests=0;let mut evaluations=0;let mut trials=0usize;let mut outputs=0usize;let mut stages=0;let mut staged_reads=0;let mut published=false;let mut loaded=false;let mut reads=0;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_THIRD_MASK=>assert_eq!(t.payload,record),
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        let expected=if reads==0{&initial}else if reads==2&&mode==1{&altered}else{&feedback};
                        assert_eq!(&t.payload,expected);reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{assert_eq!(input,record);decodes+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert_eq!(&input[20..],probe.as_slice());assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(2));scores+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY=>{
                        assert_eq!(bytes,probe);assert_eq!(expected_version,None);requests+=1;
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:feedback.clone(),expected_version:Some(0)};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_THIRD_STAGED=>{
                        assert_eq!(evaluations,2);assert_eq!(bytes,staged);assert_eq!(expected_version,None);stages+=1;
                        if mode==1{
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:altered.clone(),expected_version:Some(1)};
                            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                        }
                    },
                    Some(Action::Read{key,..}) if key==B39_THIRD_STAGED=>{assert_eq!(t.payload,staged);staged_reads+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh=>{
                        let mut d=vec![10];d.extend(&target);
                        if stages==0{
                            if evaluations==1{d[7]=1;}
                            d.extend(&probe);assert_eq!(input,d);evaluations+=1;
                        }else if !published{
                            assert!(mode!=1&&trials<7);let x=&examples[trials].input;d.extend(x);assert_eq!(input,d);
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(x)));trials+=1;
                        }else{
                            assert!(positive&&loaded&&outputs<24);let x=(0..8*(outputs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            d.extend(&x);assert_eq!(input,d);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));outputs+=1;
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(positive&&trials==7&&!published);assert_eq!(bytes,target);assert_eq!(expected_version,None);published=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{assert!(published&&!loaded);assert_eq!(t.payload,target);loaded=true;},
                    None=>{},_=>panic!("unexpected third publication action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((decodes,scores,requests,evaluations,stages,staged_reads,reads),(1,1,1,2,1,1,3));
            assert_eq!((trials,outputs),match mode{0=>(7,24),1=>(0,0),_=>(1,0)});
            assert_eq!((published,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(positive,positive,positive));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if positive{24}else{u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_PUBLICATION mode={mode} trials={trials} outputs={outputs} published={published} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
    }
