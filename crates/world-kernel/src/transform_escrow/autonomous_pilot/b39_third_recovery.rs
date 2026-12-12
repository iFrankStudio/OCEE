
    // B39f.5b: compose the autonomous screen and publication graphs in
    // one active root. The persisted mask is reread and bound to the
    // actual prior and six observations before candidate decoding.
    fn b39_third_recovery_root(old:&str,filter:&str,selector:&str,score:&str,verify:&str)->Program{
        let mut p=b39_third_screening_root(filter);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        blocks.retain(|q|q.id!="done");
        let names=blocks.iter().filter(|q|!matches!(q.id.as_str(),"entry"|"failed")).map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let rename=|s:&mut String|{if names.contains(s){*s=format!("screen_{s}");}};
        for q in blocks.iter_mut(){
            rename(&mut q.id);
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}|Terminator::RepeatScoped{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{}
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="screen_saved").unwrap();
        q.terminator=guard(13,"recover_entry",vec![]);
        let mut recovery=b39_third_publication_root(old,selector,score,verify);
        let tail=&mut recovery.functions[0].blocks;
        tail.retain(|q|!matches!(q.id.as_str(),"failed"|"labels_read"|"labels_status"|"labels_decode"));
        let q=tail.iter_mut().find(|q|q.id=="entry").unwrap();
        q.id="recover_entry".into();q.params.clear();q.instructions[0].op=literal(B39_THIRD_BOUND_MASK.as_bytes());
        let q=tail.iter_mut().find(|q|q.id=="mask_decode").unwrap();
        q.instructions.iter_mut().find(|i|i.id==21).unwrap().op=Op::ConstU32(100);
        q.terminator=guard(22,"screen_prior_read",vec![81]);
        let q=tail.iter_mut().find(|q|q.id=="decode_call").unwrap();
        q.params.push(b(70));q.terminator=y(WorldCall::Exec,vec![10,81],"decode_ok",vec![70]);
        let q=tail.iter_mut().find(|q|q.id=="decode_ok").unwrap();
        q.params.insert(0,b(70));q.terminator=guard(13,"decode_pair",vec![70,2]);
        let q=tail.iter_mut().find(|q|q.id=="decode_pair").unwrap();
        q.params.insert(0,b(70));q.instructions.push(i(71,Op::ConstU32(0)));q.terminator=guard(15,"menu_loop",vec![80,70,71]);
        blocks.append(tail);
        blocks.extend([
            block("screen_prior_read",vec![b(81)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"screen_prior_status2",vec![81])),
            block("screen_prior_status2",vec![b(81),b(2)],status(),guard(12,"screen_prior_bind",vec![81,2])),
            block("screen_prior_bind",vec![b(81),b(2)],{let mut v=strip(90);v.extend([i(20,Op::ConstU32(0)),i(21,Op::ConstU32(4)),i(22,Op::Slice(81,20,21)),i(23,Op::EqBytes(22,90))]);v},guard(23,"screen_evidence_read",vec![81])),
            block("screen_evidence_read",vec![b(81)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"screen_evidence_status",vec![81])),
            block("screen_evidence_status",vec![b(81),b(2)],status(),guard(12,"screen_evidence_bind",vec![81,2])),
            block("screen_evidence_bind",vec![b(81),b(2)],{let mut v=strip(70);v.extend([i(20,Op::ConstU32(0)),i(21,Op::ConstU32(68)),i(22,Op::ConstU32(32)),
                i(23,Op::Slice(81,21,22)),i(24,Op::Sha256(70)),i(25,Op::EqBytes(23,24)),i(26,Op::Slice(81,20,21))]);v},guard(25,"decode_call",vec![26,70]))
        ]);
        p.validate().expect("B39 autonomous third-depth recovery composition");p
    }
    #[test]
    fn s29_b39_depth_handoff_native_third_recovery(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let decoder=b39_third_pair_selector();let dh=decoder.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let verify=b39_folded_depth_interpreter();let vh=verify.content_hash().unwrap();
        let filter=b39_third_live_filter();let fh=filter.content_hash().unwrap();
        let root=b39_third_recovery_root(&oh,&fh,&dh,&sh,&vh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);let mut target=prior.to_vec();target.extend([0,3,0,3,0,3]);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let truth=|x:&[u8]|b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
        let mut examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let six=serde_json::to_vec(&examples).unwrap();let probe=vec![0,5];
        examples.push(TransformExample{input:probe.clone(),output:truth(&probe)});
        let seven=serde_json::to_vec(&examples).unwrap();
        let mut live=vec![255u8;64];let mut expected_calls=vec![];
        for k in [5usize,0,1,2,3,4]{
            let x=&obs[k];let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            let mut next=live.clone();
            for n in 0..512usize{
                let pred=[n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,x),|a,&e|if e<4{a+features[e]}else{a^features[e%4]});
                if pred!=truth(x){next[n/8]&=!(1u8<<(n%8));}
            }
            for row in (0..64usize).step_by(4){
                if live[row..row+4].iter().all(|&v|v==0){continue;}
                let mut input=prior.to_vec();input.extend(&live[row..row+4]);input.push(row as u8);input.extend(serde_json::to_vec(&examples[k]).unwrap());
                expected_calls.push((input,next[row..row+4].to_vec()));
            }
            live=next;
        }
        assert_eq!(live.iter().map(|v|v.count_ones()).sum::<u32>(),2);assert_eq!(expected_calls.len(),32);
        let mut record=prior.to_vec();record.extend(live);let mut bound=record.clone();use sha2::Digest as _;bound.extend(sha2::Sha256::digest(&six));
        for mode in 0..2usize{
            let positive=mode==0;
            let initial=six.clone();let feedback=seven.clone();
            let mut staged=target.clone();use sha2::Digest as _;staged.extend(sha2::Sha256::digest(&feedback));
            let mut altered=examples[..6].iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            altered[0].output+=1;let altered=serde_json::to_vec(&altered).unwrap();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{dh}"),decoder.canonical_bytes()),
                (format!("/self/versions/{sh}"),score.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),
                (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            assert!(!w.state.objects.contains_key(B39_THIRD_BOUND_MASK)&&!w.state.objects.contains_key(B39_THIRD_MASK));
            let setup=fees;let mut calls=0usize;let mut mask_writes=0;let mut mask_reads=0;let mut prior_reads=0;let mut decodes=0;let mut scores=0;let mut requests=0;let mut evaluations=0;let mut trials=0usize;let mut outputs=0usize;let mut stages=0;let mut staged_reads=0;let mut published=false;let mut loaded=false;let mut reads=0;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok,"third recovery mode={mode} calls={calls} outputs={outputs} fees={fees} step={}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{assert_eq!(t.payload,prior.to_vec());prior_reads+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        let (expected,mask)=&expected_calls[calls];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));calls+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_THIRD_BOUND_MASK=>{
                        assert_eq!(calls,32);assert_eq!(bytes,bound);assert_eq!(expected_version,None);mask_writes+=1;
                        if !positive{
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:altered.clone(),expected_version:Some(0)};
                            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                        }
                    },
                    Some(Action::Read{key,..}) if key==B39_THIRD_BOUND_MASK=>{assert_eq!(t.payload,bound);mask_reads+=1;},
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        let expected=if reads==0{&initial}else if reads==1{if positive{&initial}else{&altered}}else{&feedback};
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
            assert_eq!((calls,mask_writes,mask_reads,prior_reads),(32,1,1,2));
            assert_eq!((decodes,scores,requests,evaluations,stages,staged_reads,reads),if positive{(1,1,1,2,1,1,4)}else{(0,0,0,0,0,0,2)});
            assert_eq!((trials,outputs),if positive{(7,24)}else{(0,0)});
            assert_eq!((published,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(positive,positive,positive));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if positive{24}else{u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_RECOVERY mode={mode} calls={calls} trials={trials} outputs={outputs} published={published} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
    }
