
    const B39_EXAMPLES:&str="/self/b39-examples";

    // B39a.3: acquire the same descriptor through actual interpreter
    // executions before deciding its representation. No descriptor, rule
    // number, specialized version, or winning hash is installed at genesis.
    fn b39_learning_root(compile:bool,ih:&str)->Program{
        let mut root=b39_compile_reuse_root(compile,ih);
        let f=&mut root.functions[0];
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        let mut original=entry.clone();original.id="learned_entry".into();
        entry.instructions=vec![i(10,literal(B39_EXAMPLES.as_bytes()))];
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"learn_status".into(),next_args:vec![]};
        let ctx=||vec![b(70),u(71),b(80)];
        let args=||vec![70,71,80];
        f.blocks.extend([
            original,
            block("learn_status",vec![b(2)],vec![i(1,Op::ConstU32(0)),i(3,Op::ByteAt(2,1)),i(4,Op::EqU32(1,3))],
                guard(4,"learn_load",vec![2])),
            block("learn_load",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(70,Op::Slice(2,11,12)),i(71,Op::ConstU32(0))],jump("learn_header",vec![70,71])),
            block("learn_header",vec![b(70),u(71)],vec![],Terminator::RepeatBounded{limit:54,
                body:"learn_candidate".into(),body_args:vec![70,71],done:"failed".into(),done_args:vec![]}),
            block("learn_candidate",vec![b(70),u(71)],vec![
                i(10,Op::ConstU32(3)),i(11,Op::ConstU32(9)),i(12,Op::ConstU32(2)),i(13,Op::ConstU32(18)),
                i(14,Op::Mod(71,10)),i(15,Op::Div(71,10)),i(16,Op::Mod(15,10)),
                i(17,Op::Div(71,11)),i(18,Op::Mod(17,12)),i(19,Op::Div(71,13)),
                i(20,Op::PackByte(14)),i(21,Op::PackByte(16)),i(22,Op::PackByte(18)),i(23,Op::PackByte(19)),
                i(80,Op::Concat4(20,21,22,23))],jump("learn_sample_0",args())),
            block("learn_next",vec![b(70),u(71)],vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))],
                jump("learn_header",vec![70,72])),
            block("learn_save",ctx(),vec![i(10,literal(B39_RULE.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![10,80,11],next:"learn_saved".into(),next_args:vec![]}),
            block("learn_saved",vec![b(2)],vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),
                i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],guard(13,"learn_resume",vec![])),
            block("learn_resume",vec![],vec![i(10,literal(b""))],jump("learned_entry",vec![10]))
        ]);
        for k in 0..3u32{
            let sample=format!("learn_sample_{k}");let check=format!("learn_check_{k}");let compare=format!("learn_compare_{k}");
            let next=if k==2{"learn_save".into()}else{format!("learn_sample_{}",k+1)};
            f.blocks.push(block(&sample,ctx(),vec![
                i(10,Op::ConstU32(k)),i(11,Op::JsonIndex(70,10)),
                i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),i(14,literal(b"output")),
                i(81,Op::JsonFieldU32(11,14)),i(82,Op::Concat(80,13)),i(60,literal(ih.as_bytes()))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![60,82],next:check.clone(),next_args:vec![70,71,80,81]}));
            let mut check_params=ctx();check_params.extend([u(81),b(2)]);
            f.blocks.push(block(&check,check_params.clone(),vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                guard(13,&compare,vec![70,71,80,81,2])));
            f.blocks.push(block(&compare,check_params,vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
                i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],
                Terminator::Branch{condition:14,if_true:next,true_args:args(),if_false:"learn_next".into(),false_args:vec![70,71]}));
        }
        root.validate().expect("B39 common label-driven learning");root
    }

    fn b39_rule_value(rule:[u8;4],input:&[u8])->u32{
        let unary=|k|match k{0=>input.len() as u32,1=>input.iter().fold(0u32,|a,&v|a^u32::from(v)),
            2=>u32::from(input[0]),_=>panic!("invalid descriptor")};
        let a=unary(rule[0]);let b=unary(rule[1]);
        (if rule[2]==0{a+b}else{a^b})+u32::from(rule[3])*input.len() as u32
    }

    fn b39_ordinal_rule(j:usize)->[u8;4]{
        [(j%3) as u8,(j/3%3) as u8,(j/9%2) as u8,(j/18) as u8]
    }

    #[test]
    fn s29_b39_learn_then_compile_native(){b39_learning_matrix(0);}

    #[test]
    fn s29_b39_workload_choice_native(){b39_learning_matrix(1);}

    #[test]
    fn s29_b39_measured_workload_native(){b39_learning_matrix(2);}

    #[test]
    fn s29_b39_factored_learning_native(){b39_learning_matrix(3);}

    #[test]
    fn s29_b39_hybrid_learning_native(){b39_learning_matrix(4);}

    #[test]
    fn s29_b39_prefix_budget_native(){b39_learning_matrix(5);}

    #[test]
    fn s29_b39_heldout_learning_native(){b39_learning_matrix(6);}

    #[test]
    fn s29_b39_shared_filter_native(){b39_learning_matrix(7);}

    #[test]
    fn s29_b39_empty_mask_native(){b39_learning_matrix(8);}

    #[test]
    fn s29_b39_packed_mask_native(){b39_learning_matrix(9);}

    fn b39_learning_matrix(variant:u8){
        let packed_matrix=variant==9;
        let empty_matrix=variant==8||packed_matrix;
        let shared_matrix=variant==7||empty_matrix;
        let heldout=variant==6||shared_matrix;
        let budget_matrix=variant==5||heldout;
        let hybrid_matrix=variant==4||budget_matrix;
        let factoring=variant==3||hybrid_matrix;
        let workload=variant==1||variant==2;
        let measured=variant==2;
        let original_filter=if factoring{Some(b39_sample_filter())}else{None};
        let shared_filter=if shared_matrix{Some(b39_sample_filter_shared(true))}else{None};
        let packed_filter=if packed_matrix{Some(b39_sample_filter_format(true,true))}else{None};
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let mut outcomes=vec![];
        let mut comparisons=vec![];
        for &mode in if packed_matrix{&[8u8,9,10,11][..]}else if empty_matrix{&[6u8,7,8,9][..]}else if shared_matrix{&[1u8,5,6,7][..]}else if heldout{&[0u8,1,2,5][..]}else if budget_matrix{&[1u8,2,5][..]}else if hybrid_matrix{&[0u8,1,2][..]}else if measured{&[2u8,3,4][..]}else if workload{&[0u8,1,2][..]}else{&[0u8,1][..]}{
            let packed=packed_matrix&&(mode==10||mode==11);
            let filter=if packed{packed_filter.as_ref()}else if shared_matrix&&(6..=9).contains(&mode){shared_filter.as_ref()}else{original_filter.as_ref()};
            let fh=filter.map(|p|p.content_hash().unwrap());
            let early=empty_matrix&&(mode==8||mode==9||packed);
            let factored=factoring&&(mode==1||mode==6||mode==8||mode==10);
            let hybrid=hybrid_matrix&&(mode==2||mode==5||mode==7||mode==9||mode==11);
            let prefix=if mode==5||mode==7||mode==9||mode==11{2usize}else{4usize};
            let root=if packed{b39_packed_mask_root(hybrid,&ih,fh.as_ref().unwrap())}
                else if early{b39_empty_mask_root(hybrid,&ih,fh.as_ref().unwrap())}
                else if (mode==5||mode==7)&&budget_matrix{b39_hybrid_prefix_root(&ih,fh.as_ref().unwrap(),prefix as u32)}
                else if hybrid{b39_hybrid_learning_root(&ih,fh.as_ref().unwrap())}
                else if factoring{b39_factored_learning_root(factored,&ih,fh.as_ref().unwrap())}
                else if measured{b39_measured_workload_root(mode,&ih)}else if workload{b39_workload_root(mode,&ih)}else{b39_learning_root(mode==1,&ih)};
            let rh=root.content_hash().unwrap();
            for &horizon in if measured{&[6u8,14,24][..]}else if workload{&[6u8,24][..]}else{&[24u8][..]}{
            let mut compile=!factoring&&(mode==1||(mode==2&&horizon>=16)||(mode==4&&horizon>=14));
            let mut targets=if heldout{
                [0usize,3,10,20,30,40,50].into_iter().map(|j|(b39_ordinal_rule(j),false))
                    .chain(std::iter::once(([0,0,0,0],true))).collect::<Vec<_>>()
            }else{vec![([0u8,1,0,0],false),([2,1,1,1],false),([1,2,0,2],false),([0,0,0,0],true)]};
            if empty_matrix{targets.extend([([0,0,0,0],true);3]);}
            for (case,(target,negative)) in targets.into_iter().enumerate(){
                if workload&&(negative||target[3]==1){continue;}
                if negative&&!compile&&!factoring{continue;}
                let samples=if heldout{[vec![21,3],vec![9,17,2,8,11],vec![43,6,13,2,1,7,19]]}
                    else{[vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9]]};
                let examples=samples.iter().enumerate().map(|(k,input)|TransformExample{
                    input:input.clone(),output:if empty_matrix&&case==10&&k==1{b39_rule_value([1,0,0,0],input)}
                    else if negative&&case!=10&&k==if empty_matrix&&case>=8{case-7}else{0}{1_000_000}
                    else{b39_rule_value(target,input)}
                }).collect::<Vec<_>>();
                let labels=serde_json::to_vec(&examples).unwrap();
                let winner=(0..54).find(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output));
                if heldout{
                    assert_eq!(winner,if negative{None}else{Some(match target{
                        [0,0,0,0]=>0,[0,1,0,0]=>1,[1,0,1,0]=>10,[2,0,0,1]=>20,
                        [0,1,1,1]=>28,[1,1,0,2]=>40,[2,1,1,2]=>50,_=>unreachable!()})});
                }else{assert_eq!(winner,if negative{None}else{Some(match target[3]{0=>1,1=>32,_=>41})});}
                let empty_at=examples.iter().position(|e|!(0..54).any(|j|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output));
                let expected_filters=if packed{(1..=3).find(|&n|!(0..54).any(|j|examples[..n].iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output))).unwrap_or(3)}
                    else if early{empty_at.map_or(3,|k|k+1)}else{3};
                let selected=winner.map(b39_ordinal_rule);
                let specialized=selected.map(b39_specialized_rule);let sh=specialized.as_ref().map(|p|p.content_hash().unwrap());
                let startup=30000u64;
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let mut initial=vec![(format!("/self/versions/{ih}"),interp.canonical_bytes()),(B39_EXAMPLES.into(),labels.clone()),
                    (format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())];
                if workload{initial.insert(2,(B39_WORKLOAD.into(),vec![horizon]));}
                if factoring{initial.insert(1,(format!("/self/versions/{}",fh.as_ref().unwrap()),filter.as_ref().unwrap().canonical_bytes()));}
                for (key,bytes) in initial{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                assert!(!w.state.objects.contains_key(B39_RULE));assert!(!w.state.objects.contains_key(B39_COMPILED));
                let setup=fees;let mut stop=None;let mut examples_read=false;let mut saved=false;let mut loaded=false;
                let mut created=false;let mut registered=false;let mut reread=false;
                let mut ordinal=0usize;let mut sample_index=0usize;let mut learning_execs=0usize;let mut matched=false;
                let mut execs=0usize;let mut learn_fee=None;let mut prepare_fee=None;let mut prefixes=vec![];
                let mut workload_reads=0usize;let mut observed_fee=None;let mut observation_saved=false;
                let mut observation_read=false;let mut estimated_threshold=None;let mut filters=0usize;
                let mut prefix_trials=0usize;
                while w.state.step<256{
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(r.a_credited,0);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                    if r.code!=Code::Ok{stop=Some(r.code);break;}
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                            assert!(!examples_read);assert_eq!(r.payload,labels);examples_read=true;
                        },
                        Some(Action::Exec{program_hash,input,..}) if factoring&&Some(program_hash)==fh.as_ref()=>{
                            assert!((factored||hybrid)&&examples_read&&!saved&&filters<3);
                            if hybrid&&filters==0{assert_eq!(ordinal,prefix);assert_eq!(sample_index,0);assert!(!matched);prefix_trials=learning_execs;}
                            if factored{assert_eq!(learning_execs,0);}
                            let e=&examples[filters];
                            assert_eq!(serde_json::from_slice::<TransformExample>(input).unwrap(),*e);
                            let flags=(0..54).map(|j|u8::from(b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                            let expected=if packed{flags.chunks(8).map(|chunk|chunk.iter().enumerate().fold(0u8,|a,(k,&v)|a|(v<<k))).collect()}else{flags};
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(expected));
                            filters+=1;
                            if filters==expected_filters{ordinal=winner.unwrap_or(54);}
                        },
                        Some(Action::Exec{program_hash,input,..}) if !saved=>{
                            if factored||(hybrid&&filters>0){assert_eq!(filters,3);assert_eq!(Some(ordinal),winner);}
                            if hybrid&&filters==0{assert!(ordinal<prefix);}
                            assert!(examples_read&&!matched&&ordinal<54);assert_eq!(program_hash,&ih);
                            let descriptor=b39_ordinal_rule(ordinal);let e=&examples[sample_index];
                            let mut actual=descriptor.to_vec();actual.extend(&e.input);assert_eq!(input,&actual);
                            let value=b39_rule_value(descriptor,&e.input);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));
                            learning_execs+=1;
                            if value==e.output{
                                sample_index+=1;if sample_index==3{matched=true;observed_fee=Some(r.gas_charged);}
                            }else{ordinal+=1;sample_index=0;}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_FEE_OBSERVATION=>{
                            assert!(mode==3&&matched&&!saved&&!observation_saved);
                            assert_eq!(*expected_version,None);
                            assert_eq!(bytes,&vec![u8::try_from(observed_fee.unwrap()).unwrap()]);
                            observation_saved=true;
                        },
                        Some(Action::Read{key,..}) if key==B39_FEE_OBSERVATION=>{
                            assert!(mode==3&&observation_saved&&!observation_read&&workload_reads==1);
                            let fee=observed_fee.unwrap();assert_eq!(r.payload,vec![u8::try_from(fee).unwrap()]);
                            let threshold=b39_measured_threshold(fee,selected.unwrap()[3]);
                            estimated_threshold=Some(threshold);compile=u64::from(horizon)>=threshold;
                            observation_read=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                            assert!(matched&&!saved&&!negative);assert_eq!(Some(ordinal),winner);
                            assert_eq!(bytes,&selected.unwrap().to_vec());assert_eq!(*expected_version,None);
                            saved=true;learn_fee=Some(fees-setup);
                        },
                        Some(Action::Read{key,..}) if key==B39_RULE=>{
                            assert!(saved&&!loaded);assert_eq!(r.payload,selected.unwrap());loaded=true;
                            if !compile{prepare_fee=Some(fees-setup);}
                        },
                        Some(Action::Read{key,..}) if key==B39_WORKLOAD=>{
                            assert!(workload&&loaded&&execs==0);assert_eq!(r.payload,vec![horizon]);
                            workload_reads+=1;assert!(workload_reads<=2);
                            if workload_reads==2{
                                assert_eq!(registered,compile);assert_eq!(reread,compile);
                                prepare_fee=Some(fees-setup);
                            }
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                            assert!(compile&&loaded&&!created);
                            if workload{assert_eq!(workload_reads,1);}assert_eq!(*expected_version,None);
                            assert_eq!(key,&format!("/self/versions/{}",sh.as_ref().unwrap()));
                            assert_eq!(bytes,&specialized.as_ref().unwrap().canonical_bytes());created=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_COMPILED=>{
                            assert!(compile&&created&&!registered);assert_eq!(*expected_version,None);
                            assert_eq!(bytes,sh.as_ref().unwrap().as_bytes());registered=true;
                        },
                        Some(Action::Read{key,..}) if key==B39_COMPILED=>{
                            assert!(compile&&registered&&!reread);assert_eq!(r.payload,sh.as_ref().unwrap().as_bytes());
                            reread=true;prepare_fee=Some(fees-setup);
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert!(loaded&&execs<usize::from(horizon)&&!negative);if compile{assert!(reread);}
                            if workload{assert_eq!(workload_reads,2);}
                            let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            let actual=if compile{raw.clone()}else{let mut v=selected.unwrap().to_vec();v.extend(&raw);v};
                            assert_eq!(input,&actual);assert_eq!(program_hash,if compile{sh.as_ref().unwrap()}else{&ih});
                            assert_eq!(b39_rule_value(selected.unwrap(),&raw),b39_rule_value(target,&raw));
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(b39_rule_value(target,&raw)));
                            execs+=1;prefixes.push(fees-setup);
                        },
                        None=>{},_=>panic!("unexpected label learning action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                let returned=w.state.organisms[&ORGANISM_ID].last_return.clone();
                assert_eq!(w.state.objects.contains_key(B39_RULE),saved);assert_eq!(w.state.objects.contains_key(B39_COMPILED),registered);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
                if hybrid_matrix{
                    let switched=hybrid&&winner.is_none_or(|j|j>=prefix);
                    assert_eq!(filters,if factored||switched{expected_filters}else{0});
                    if switched{assert!(prefix_trials>=prefix);assert_eq!(learning_execs,prefix_trials+if negative{0}else{3});}
                    if factored{assert_eq!(learning_execs,if negative{0}else{3});}
                    println!("B39_HYBRID mode={mode} case={case} negative={negative} target={target:?} root={rh} selected={selected:?} ordinal={ordinal} filters={filters} prefix_trials={prefix_trials} learning_execs={learning_execs} matched={matched} saved={saved} execs={execs} setup_A={setup} learn_A={learn_fee:?} run_A={} total_A={fees} stop={stop:?} returned={returned:?} replay=true",fees-setup);
                }else if factoring{
                    println!("B39_FACTOR factored={factored} negative={negative} target={target:?} root={rh} selected={selected:?} ordinal={ordinal} filters={filters} learning_execs={learning_execs} matched={matched} saved={saved} execs={execs} setup_A={setup} learn_A={learn_fee:?} run_A={} total_A={fees} stop={stop:?} returned={returned:?} replay=true",fees-setup);
                    assert_eq!(filters,if factored{3}else{0});
                    if factored{assert_eq!(learning_execs,if negative{0}else{3});}
                }else if measured{
                    println!("B39_MEASURED mode={mode} horizon={horizon} compile={compile} target={target:?} root={rh} selected={selected:?} learning_execs={learning_execs} observation_A={observed_fee:?} observation_saved={observation_saved} observation_read={observation_read} threshold={estimated_threshold:?} created={created} execs={execs} setup_A={setup} learn_A={learn_fee:?} prepare_A={prepare_fee:?} run_A={} total_A={fees} stop={stop:?} returned={returned:?} prefix_fees_A={} replay=true",fees-setup,csv(&prefixes));
                    assert_eq!(observation_saved,mode==3);assert_eq!(observation_read,mode==3);
                    assert_eq!(w.state.objects.contains_key(B39_FEE_OBSERVATION),mode==3);
                    comparisons.push((mode,horizon,target[3],fees-setup,setup));
                }else if workload{
                    println!("B39_WORKLOAD mode={mode} horizon={horizon} compile={compile} target={target:?} root={rh} selected={selected:?} ordinal={ordinal} learning_execs={learning_execs} workload_reads={workload_reads} saved={saved} created={created} registered={registered} execs={execs} setup_A={setup} learn_A={learn_fee:?} prepare_A={prepare_fee:?} run_A={} total_A={fees} stop={stop:?} returned={returned:?} prefix_fees_A={} replay=true",fees-setup,csv(&prefixes));
                    comparisons.push((mode,horizon,target[3],fees-setup,setup));
                }else{println!("B39_LEARN compile={compile} negative={negative} target={target:?} root={rh} selected={selected:?} ordinal={ordinal} learning_execs={learning_execs} matched={matched} saved={saved} created={created} registered={registered} execs={execs} setup_A={setup} learn_A={learn_fee:?} prepare_A={prepare_fee:?} run_A={} total_A={fees} stop={stop:?} returned={returned:?} prefix_fees_A={} replay=true",fees-setup,csv(&prefixes));}
                outcomes.push((compile,negative,stop,ordinal,matched,saved,loaded,created,registered,reread,execs,returned,horizon,workload_reads));
            }
            }
        }
        assert_eq!(outcomes.len(),if empty_matrix{44}else if heldout{32}else if hybrid_matrix{12}else if factoring{8}else if measured{18}else if workload{12}else{7});
        for (compile,negative,stop,ordinal,matched,saved,loaded,created,registered,reread,execs,returned,horizon,reads) in outcomes{
            assert_eq!(reads,if workload{2}else{0});
            if negative{
                assert_eq!((stop,ordinal,matched,saved,loaded,created,registered,reread,execs,returned),
                    (None,54,false,false,false,false,false,false,0,Some(Value::U32(u32::MAX))));
            }else{
                assert_eq!((stop,matched,saved,loaded,created,registered,reread,execs,returned),
                    (None,true,true,true,compile,compile,compile,usize::from(horizon),Some(Value::U32(u32::from(horizon)))));
            }
        }
        if measured{
            assert_eq!(comparisons.len(),18);
            let mut total=[0u64;3];let mut total_install=[0u64;3];
            for &(mode,_,_,run,setup) in &comparisons{total[usize::from(mode-2)]+=run;total_install[usize::from(mode-2)]+=setup;}
            println!("B39_MEASURED_TOTAL modes=fixed16,measured,fixed14 run_A={total:?} install_A={total_install:?}");
        }else if workload{
            assert_eq!(comparisons.len(),12);
            let mut total=[0u64;3];let mut total_install=[0u64;3];
            for &(mode,_,_,run,setup) in &comparisons{total[usize::from(mode)]+=run;total_install[usize::from(mode)]+=setup;}
            println!("B39_WORKLOAD_TOTAL modes=interpret,compile,adaptive run_A={total:?} install_A={total_install:?}");
        }
    }

    include!("b39_validation_learning.rs");
