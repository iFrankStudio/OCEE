
    // B39f.5d: combine the accepted exhaustion decision with the
    // accepted autonomous recovery graph. Lower-depth nonempty masks
    // defer; only exact exhaustion starts third-depth screening.
    fn b39_gated_third_recovery_root(old:&str,joint:&str,filter:&str,selector:&str,score:&str,verify:&str)->Program{
        let mut p=b39_third_recovery_root(old,filter,selector,score,verify);
        let gate=b39_gated_third_screening_root(joint,filter);
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="screen_init").unwrap();
        let init=gate.functions[0].blocks.iter().find(|q|q.id=="init").unwrap();
        q.instructions=init.instructions.clone();q.terminator=init.terminator.clone();
        for mut q in gate.functions[0].blocks.iter().filter(|q|q.id.starts_with("lower_")||
            matches!(q.id.as_str(),"third_init"|"defer_lower")).cloned(){
            if q.id=="third_init"{
                if let Terminator::Jump{target,..}=&mut q.terminator{*target="screen_samples".into();}else{unreachable!()}
            }
            blocks.push(q);
        }
        // B39f.5e: process the actual falsification label first.
        // Empty intersections cannot be revived by more intersections.
        // The third-depth screen still consumes all six original labels.
        let i=|id,op|Instruction{id,op};
        let q=blocks.iter_mut().find(|q|q.id=="lower_call").unwrap();
        q.instructions[0].op=Op::JsonIndex(70,301);
        q.instructions.splice(0..0,[i(300,literal(&[5,0,1,2,3,4])),i(301,Op::ByteAt(300,71))]);
        let q=blocks.iter_mut().find(|q|q.id=="lower_intersect").unwrap();
        q.instructions.extend([i(300,literal(&[0u8;9])),i(301,Op::EqBytes(203,300))]);
        q.terminator=Terminator::Branch{condition:301,if_true:"third_init".into(),true_args:vec![70,90],
            if_false:"lower_loop".into(),false_args:vec![70,90,203,72]};
        p.validate().expect("B39 gated autonomous third-depth recovery");p
    }
    #[test]
    fn s29_b39_depth_handoff_native_gated_third_recovery(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let decoder=b39_third_pair_selector();let dh=decoder.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let verify=b39_folded_depth_interpreter();let vh=verify.content_hash().unwrap();
        let filter=b39_third_live_filter();let fh=filter.content_hash().unwrap();
        let joint=b39_joint_depth_filter();let jh=joint.content_hash().unwrap();
        let root=b39_gated_third_recovery_root(&oh,&jh,&fh,&dh,&sh,&vh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);let mut target=prior.to_vec();target.extend([0,3,0,3,0,3]);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        for depth in 1..=3u32{
        let expand=depth==3;
        let truth=|x:&[u8]|b39_rule_value(prior,x)+depth*u32::from(*x.last().unwrap());
        let mut examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let six=serde_json::to_vec(&examples).unwrap();let probe=vec![0,5];
        examples.push(TransformExample{input:probe.clone(),output:truth(&probe)});
        let seven=serde_json::to_vec(&examples).unwrap();
        let mut lower=vec![255u8;9];let mut lower_calls=vec![];
        for k in [5usize,0,1,2,3,4]{
            let x=&obs[k];
            let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            let pred=|edits:&[usize]|edits.iter().fold(b39_rule_value(prior,x),|a,&e|if e<4{a+features[e]}else{a^features[e%4]});
            let mut m=vec![0u8;9];
            for a in 0..8usize{
                if pred(&[a])==truth(x){m[0]|=1u8<<a;}
                for b in 0..8usize{if pred(&[a,b])==truth(x){m[a+1]|=1u8<<b;}}
            }
            for (a,b) in lower.iter_mut().zip(&m){*a&=*b;}
            let mut input=prior.to_vec();input.extend(serde_json::to_vec(&examples[k]).unwrap());lower_calls.push((input,m));
            if lower.iter().all(|&v|v==0){break;}
        }
        assert_eq!(lower.iter().all(|&v|v==0),expand);
        assert_eq!(lower_calls.len(),if expand{1}else{6});
        let mut live=vec![255u8;64];let mut expected_calls=vec![];
        if expand{for k in [5usize,0,1,2,3,4]{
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
        assert_eq!(live.iter().map(|v|v.count_ones()).sum::<u32>(),2);assert_eq!(expected_calls.len(),32);}
        let mut record=prior.to_vec();record.extend(live);let mut bound=record.clone();use sha2::Digest as _;bound.extend(sha2::Sha256::digest(&six));
        for mode in 0..if expand{2usize}else{1usize}{
            let positive=expand&&mode==0;
            let initial=six.clone();let feedback=seven.clone();
            let mut staged=target.clone();use sha2::Digest as _;staged.extend(sha2::Sha256::digest(&feedback));
            let mut altered=examples[..6].iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            altered[0].output+=1;let altered=serde_json::to_vec(&altered).unwrap();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{dh}"),decoder.canonical_bytes()),
                (format!("/self/versions/{sh}"),score.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),
                (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{jh}"),joint.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            assert!(!w.state.objects.contains_key(B39_THIRD_BOUND_MASK)&&!w.state.objects.contains_key(B39_THIRD_MASK));
            let setup=fees;let mut lower_count=0usize;let mut calls=0usize;let mut mask_writes=0;let mut mask_reads=0;let mut prior_reads=0;let mut decodes=0;let mut scores=0;let mut requests=0;let mut evaluations=0;let mut trials=0usize;let mut outputs=0usize;let mut stages=0;let mut staged_reads=0;let mut published=false;let mut loaded=false;let mut reads=0;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok,"gated third recovery depth={depth} mode={mode} lower={lower_count} calls={calls} outputs={outputs} fees={fees} step={}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{assert_eq!(t.payload,prior.to_vec());prior_reads+=1;},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==jh=>{
                        let (expected,mask)=&lower_calls[lower_count];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));lower_count+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert!(expand&&lower_count==lower_calls.len());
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
            assert_eq!(lower_count,lower_calls.len());
            assert_eq!((calls,mask_writes,mask_reads,prior_reads),if expand{(32,1,1,2)}else{(0,0,0,1)});
            assert_eq!((decodes,scores,requests,evaluations,stages,staged_reads,reads),if positive{(1,1,1,2,1,1,4)}else if expand{(0,0,0,0,0,0,2)}else{(0,0,0,0,0,0,1)});
            assert_eq!((trials,outputs),if positive{(7,24)}else{(0,0)});
            assert_eq!((published,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(positive,positive,positive));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if positive{24}else if expand{u32::MAX}else{0})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_GATED_THIRD_RECOVERY depth={depth} mode={mode} lower={lower_count} calls={calls} trials={trials} outputs={outputs} published={published} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
    }
    }
