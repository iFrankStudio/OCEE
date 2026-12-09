
    const B39_DEEP_QUERY:&str="/self/b39-deep-query";

    // Two appended operators, evaluated left to right. Independent
    // branch and mask paths reuse the calibrated base feature decoder.
    fn b39_double_expression_interpreter(branching:bool)->Program{
        let mut p=b39_append_expression_interpreter(branching);
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        q.instructions.iter_mut().find(|i|i.id==7).unwrap().op=Op::ConstU32(8);
        let pos=q.instructions.iter().position(|i|i.id==37).unwrap();
        q.instructions.splice(pos..pos,[
            i(52,Op::ConstU32(6)),i(53,Op::ConstU32(7)),i(54,Op::ByteAt(0,52)),
            i(55,Op::ByteAt(0,53)),i(56,Op::ByteAt(19,55))]);
        if branching{
            match &mut q.terminator{
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([54,56]);false_args.extend([54,56]);},
                _=>unreachable!()
            }
            let q=blocks.iter_mut().find(|q|q.id=="append").unwrap();
            q.params.extend([u(54),u(56)]);
            q.terminator=Terminator::Branch{condition:48,if_true:"append_second".into(),true_args:vec![45,54,56],
                if_false:"append_second".into(),false_args:vec![46,54,56]};
            blocks.push(Block{id:"append_second".into(),params:vec![u(49),u(54),u(56)],instructions:vec![
                i(57,Op::Add(49,56)),i(58,Op::Xor(49,56)),i(59,Op::ConstU32(0)),i(60,Op::EqU32(54,59))],
                terminator:Terminator::Branch{condition:60,if_true:"done".into(),true_args:vec![57],
                    if_false:"done".into(),false_args:vec![58]}});
        }else{
            q.instructions.extend([i(57,Op::Add(51,56)),i(58,Op::Xor(51,56)),
                i(59,Op::Sub(1,54)),i(60,Op::Sub(54,2)),i(61,Op::And(58,59)),
                i(62,Op::And(57,60)),i(63,Op::Add(61,62))]);
            q.terminator=Terminator::Return{value:63};
        }
        p.validate().expect("B39 double append interpreter");p
    }

    fn b39_double_expression_value(d:&[u8],x:&[u8])->u32{
        assert_eq!(d.len(),8);let base=b39_append_expression_value(&d[..6],x);
        let f=[x.len() as u32,x.iter().fold(0u8,|a,b|a^*b) as u32,x[0] as u32,*x.last().unwrap() as u32];
        if d[6]==0{base+f[d[7] as usize]}else{base^f[d[7] as usize]}
    }

    fn b39_second_depth_root(old:&str,mh:&str,vh:&str,dm:&str,dv:&str)->Program{
        let mut p=b39_runtime_expression_root(old,mh,vh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        // Clone only the bounded search and publication subgraphs.
        let names=blocks.iter().filter(|q|q.id.starts_with("mut_")||
            q.id.starts_with("verify_")||matches!(q.id.as_str(),"save"|"save_ok"|"read_rule"|"rule_status"|"produce_init"|"produce_loop"|"produce_call"|"produce_ok"|"done"))
            .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let rename=|s:&mut String|{if names.contains(s){*s=format!("deep_{s}");}};
        let mut deep=blocks.iter().filter(|q|names.contains(&q.id)).cloned().collect::<Vec<_>>();
        for q in &mut deep{
            let original=q.id.clone();rename(&mut q.id);
            for ins in &mut q.instructions{
                if ins.op==literal(mh.as_bytes()){ins.op=literal(dm.as_bytes());}
                if ins.op==literal(vh.as_bytes()){ins.op=literal(dv.as_bytes());}
            }
            match &mut q.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,limit,..}=>{
                    rename(body);rename(done);
                    if original=="mut_candidates"{*limit=64;}
                    if original=="verify_loop"{*limit=8;}
                },
                Terminator::RepeatScoped{body,done,limit,aggregate_limit,..}=>{
                    rename(body);rename(done);assert_eq!(original,"mut_screen");*limit=8;*aggregate_limit=512;
                },
                Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{}
            }
            if original=="mut_build"{
                q.instructions=vec![
                    i(10,Op::ConstU32(8)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                    i(13,Op::ConstU32(4)),i(14,Op::Div(11,13)),i(15,Op::Mod(11,13)),
                    i(16,Op::Div(12,13)),i(17,Op::Mod(12,13)),
                    i(18,Op::PackByte(14)),i(19,Op::PackByte(15)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
                    i(22,Op::Concat4(18,19,20,21)),i(90,Op::Concat(91,22)),i(72,Op::ConstU32(0))];
            }
            if original=="mut_eval"{
                assert_eq!(q.instructions[0].op,Op::JsonIndex(70,72));
                q.instructions[0].op=Op::JsonIndex(70,201);
                q.instructions.splice(0..0,[i(200,literal(&[5,7,0,1,2,3,4,6])),i(201,Op::ByteAt(200,72))]);
            }
        }
        // A unique first-depth candidate is verified as before. Multiple
        // candidates are not an excuse to expand. Only zero opens depth two.
        let q=blocks.iter_mut().find(|q|q.id=="mut_finish").unwrap();
        match &mut q.terminator{Terminator::Branch{if_false,false_args,..}=>{*if_false="zero_gate".into();*false_args=vec![70,93];},_=>unreachable!()}
        blocks.extend([
            block("zero_gate",vec![b(70),u(93)],vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(93,10))],
                guard(11,"eighth_prepare",vec![70])),
            block("eighth_prepare",vec![b(70)],vec![
                i(10,Op::ConstU32(2)),i(11,Op::JsonIndex(70,10)),i(12,literal(b"input")),i(13,Op::JsonFieldBytes(11,12)),
                i(14,Op::ConstU32(0)),i(15,Op::ByteAt(13,14)),i(84,Op::PackByte(15)),
                i(16,literal(B39_DEEP_QUERY.as_bytes())),i(17,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![16,84,17],"eighth_written",vec![84])),
            block("eighth_written",vec![b(84),b(2)],ok(),guard(13,"eighth_read",vec![84])),
            block("eighth_read",vec![b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"eighth_status",vec![84])),
            block("eighth_status",vec![b(84),b(2)],status(),guard(12,"eighth_bind",vec![84,2])),
            block("eighth_bind",vec![b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(7)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),
                i(23,Op::JsonFieldBytes(21,22)),i(24,Op::EqBytes(23,84))]);x},
                guard(24,"deep_mut_read",vec![70]))
        ]);
        blocks.extend(deep);
        p.validate().expect("B39 bounded second-depth construction");p
    }

    #[test]
    fn s29_b39_second_depth_native(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let one=b39_append_expression_interpreter(false);let mh=one.content_hash().unwrap();
        let verify=b39_append_expression_interpreter(true);let vh=verify.content_hash().unwrap();
        let two=b39_double_expression_interpreter(false);let dm=two.content_hash().unwrap();
        let deep_verify=b39_double_expression_interpreter(true);let dv=deep_verify.content_hash().unwrap();
        let root=b39_second_depth_root(&oh,&mh,&vh,&dm,&dv);let rh=root.content_hash().unwrap();
        println!("B39_DEPTH_SIZE root={rh} bytes={} blocks={} deep_screen_B={} deep_verify_B={}",
            root.canonical_bytes().len(),root.functions[0].blocks.len(),two.canonical_bytes().len(),deep_verify.canonical_bytes().len());
        for ordinal in [1usize,19]{for mode in 0..3usize{
            let negative=mode==1;let shallow=mode==2;
            let prior=b39_ordinal_rule(ordinal);
            let mut target=prior.to_vec();target.extend(if shallow{vec![1,3]}else{vec![0,3,0,3]});
            let truth=|x:&[u8]|{
                let base=b39_rule_value(prior,x);let last=*x.last().unwrap() as u32;
                if shallow{base^last}else{base+last+last}
            };
            let inputs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
            let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            assert!(examples[..5].iter().all(|e|b39_rule_value(prior,&e.input)==e.output));
            assert_ne!(b39_rule_value(prior,&examples[5].input),examples[5].output);
            let six=serde_json::to_vec(&examples).unwrap();
            let q7=vec![0,3,0];examples.push(TransformExample{input:q7.clone(),output:truth(&q7)});
            let seven=serde_json::to_vec(&examples).unwrap();
            let q8=vec![1];assert!(!examples.iter().any(|e|e.input==q8));
            if !shallow{examples.push(TransformExample{input:q8.clone(),output:if negative{99}else{truth(&q8)}});}
            let eight=serde_json::to_vec(&examples).unwrap();
            let mut first_calls=vec![];let mut first_survivors=vec![];
            for o in 0..2u8{for k in 0..4u8{
                let mut d=prior.to_vec();d.extend([o,k]);let mut fits=true;
                for e in &examples[..7]{
                    let pred=b39_append_expression_value(&d,&e.input);
                    let mut input=d.clone();input.extend(&e.input);first_calls.push((input,pred));
                    if pred!=e.output{fits=false;break;}
                }
                if fits{first_survivors.push(d);}
            }}
            assert_eq!(first_survivors,if shallow{vec![target.clone()]}else{vec![]});
            assert_eq!(first_calls.len(),if shallow{27}else{26});
            let mut deep_calls=vec![];let mut survivors=vec![];
            if !shallow{
                for a in 0..8u8{for b in 0..8u8{
                    let mut d=prior.to_vec();d.extend([a/4,a%4,b/4,b%4]);let mut fits=true;
                    for k in [5usize,7,0,1,2,3,4,6]{
                        let e=&examples[k];let pred=b39_double_expression_value(&d,&e.input);
                        let mut input=d.clone();input.extend(&e.input);deep_calls.push((input,pred));
                        if pred!=e.output{fits=false;break;}
                    }
                    if fits{survivors.push(d);}
                }}
                assert_eq!(survivors,if negative{vec![]}else{vec![target.clone()]});
                if !negative{assert_eq!(deep_calls.len(),if ordinal==1{87}else{83});}
            }
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),
                (format!("/self/versions/{mh}"),one.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),
                (format!("/self/versions/{dm}"),two.canonical_bytes()),(format!("/self/versions/{dv}"),deep_verify.canonical_bytes()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_EXAMPLES.into(),six.clone()),
                (B39_OLD_CANDIDATE.into(),prior.to_vec()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut old_calls=0usize;let mut old_reads=0usize;let mut reads=0usize;let mut requests=0usize;
            let mut first=0usize;let mut second=0usize;let mut trials=0usize;let mut execs=0usize;
            let mut saved=false;let mut loaded=false;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok,"ordinal={ordinal} mode={mode} step={} spent={fees}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{
                        assert_eq!(t.payload,prior.to_vec());
                        assert_eq!(old_reads,requests);old_reads+=1;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(reads,requests);
                        assert_eq!(t.payload,match reads{0=>six.clone(),1=>seven.clone(),2 if !shallow=>eight.clone(),_=>panic!("extra evidence read")});reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                        assert_eq!((old_calls,old_reads,reads),(0,1,1));
                        let mut expected=prior.to_vec();expected.extend(&examples[5].input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(b39_rule_value(prior,&examples[5].input)));old_calls+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY||key==B39_DEEP_QUERY=>{
                        assert_eq!(expected_version,None);
                        let payload=if requests==0{
                            assert_eq!(key,B39_EXPANSION_QUERY);assert_eq!(bytes,q7);assert_eq!(old_calls,1);seven.clone()
                        }else{
                            assert_eq!(requests,1);assert!(!shallow&&first==first_calls.len()&&second==0);
                            assert_eq!(key,B39_DEEP_QUERY);assert_eq!(bytes,q8);eight.clone()
                        };
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:payload,expected_version:Some(requests as u64)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        let cost=t.gas_charged+t.vm_gas_charged;response+=cost;fees+=cost;requests+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==mh=>{
                        assert_eq!((requests,old_reads),(1,2));assert!(first<first_calls.len()&&second==0&&trials==0);
                        let (expected,pred)=&first_calls[first];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(*pred));first+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dm=>{
                        assert!(!shallow&&first==first_calls.len()&&second<deep_calls.len()&&trials==0);
                        assert_eq!((requests,old_reads),(2,3));
                        let (expected,pred)=&deep_calls[second];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(*pred));second+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if (program_hash==vh||program_hash==dv)&&!saved=>{
                        assert!(!negative&&first==first_calls.len()&&second==deep_calls.len()&&trials<examples.len());
                        assert_eq!(program_hash,if shallow{vh.clone()}else{dv.clone()});
                        let e=&examples[trials];let mut expected=target.clone();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!saved&&trials==examples.len());assert_eq!(bytes,target);assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(t.payload,target);loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh||program_hash==dv=>{
                        assert!(saved&&loaded&&execs<24);assert_eq!(program_hash,if shallow{vh.clone()}else{dv.clone()});
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=target.clone();expected.extend(&x);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));execs+=1;
                    },
                    None=>{},_=>panic!("unexpected second depth action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((old_calls,old_reads,reads,requests),if shallow{(1,2,2,1)}else{(1,3,3,2)});
            assert_eq!((first,second),(first_calls.len(),deep_calls.len()));
            assert_eq!((trials,execs),if negative{(0,0)}else{(examples.len(),24)});
            assert_eq!((saved,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(!negative,!negative,!negative));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if negative{u32::MAX}else{24})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_DEPTH ordinal={ordinal} mode={mode} requests={requests} first_calls={first} second_calls={second} trials={trials} correct={execs} wrong=0 published={saved} setup_A={setup} response_A={response} total_A={fees} replay=true");
        }}
    }
