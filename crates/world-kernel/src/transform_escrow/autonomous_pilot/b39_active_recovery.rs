
    const B39_OLD_CANDIDATE:&str="/self/b39-old-candidate";
    const B39_EXPANSION_QUERY:&str="/self/b39-expansion-query";
    const B39_EXPANDED_RULE:&str="/self/b39-expanded-rule";

    // Paid pure selection, with no label or target input. Reject empty
    // and ambiguous masks equally; select only a single live descriptor.
    fn b39_extended_selector()->Program{
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1))];
        let mut next=10u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=1;let mut ordinal=1;
        for j in 0..60u32{
            let byte=emit(Op::ConstU32(j/8));let bit=emit(Op::ConstU32(1<<(j%8)));
            let x=emit(Op::ByteAt(0,byte));let masked=emit(Op::And(x,bit));
            let flag=emit(Op::Div(masked,bit));count=emit(Op::Add(count,flag));
            let m=emit(Op::Sub(1,flag));let k=emit(Op::ConstU32(j));
            let selected=emit(Op::And(m,k));ordinal=emit(Op::Add(ordinal,selected));
        }
        let unique=emit(Op::EqU32(count,2));
        let table=b39_extended_descriptors().into_iter().flatten().collect::<Vec<_>>();
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                    terminator:Terminator::Branch{condition:unique,if_true:"one".into(),true_args:vec![ordinal],if_false:"none".into(),false_args:vec![]}},
                Block{id:"one".into(),params:vec![Param{id:3,ty:Type::U32}],instructions:vec![
                    i(4,literal(&table)),i(5,Op::Add(3,3)),i(6,Op::Add(5,5)),i(7,Op::ConstU32(4)),i(8,Op::Slice(4,6,7))],
                    terminator:Terminator::Return{value:8}},
                Block{id:"none".into(),params:vec![],instructions:vec![i(1,literal(b""))],terminator:Terminator::Return{value:1}}
            ]}]};
        p.validate().expect("B39 extended unique selector");p
    }

    fn b39_active_recovery_root(old:&str,fh:&str,sh:&str,ih:&str)->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let yield_to=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let fc=||vec![b(70),b(80),u(71)];let fa=||vec![70,80,71];
        let vc=||vec![b(70),b(90),u(71)];let va=||vec![70,90,71];
        let mut blocks=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],
                yield_to(WorldCall::ReadBinary,vec![10],"old_status",vec![])),
            block("old_status",vec![b(2)],status(),guard(12,"old_read",vec![2])),
            block("old_read",vec![b(2)],{let mut x=strip(90);x.push(i(20,literal(B39_EXAMPLES.as_bytes())));x},
                yield_to(WorldCall::ReadBinary,vec![20],"six_status",vec![90])),
            block("six_status",vec![b(90),b(2)],status(),guard(12,"old_trial",vec![90,2])),
            block("old_trial",vec![b(90),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(5)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(83,Op::JsonFieldBytes(21,22)),
                i(23,literal(b"output")),i(81,Op::JsonFieldU32(21,23)),i(82,Op::Concat(90,83)),i(60,literal(old.as_bytes()))]);x},
                yield_to(WorldCall::Exec,vec![60,82],"old_ok",vec![83,81])),
            block("old_ok",vec![b(83),u(81),b(2)],ok(),guard(13,"old_compare",vec![83,81,2])),
            block("old_compare",vec![b(83),u(81),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],
                Terminator::Branch{condition:14,if_true:"unchanged".into(),true_args:vec![],if_false:"query".into(),false_args:vec![83]}),
            block("unchanged",vec![],vec![i(1,Op::ConstU32(0))],Terminator::Return{value:1}),
            block("query",vec![b(83)],vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(83,10)),i(12,Op::PackByte(11)),
                i(84,Op::Concat(83,12)),i(13,literal(B39_EXPANSION_QUERY.as_bytes())),i(14,Op::ConstU32(u32::MAX))],
                yield_to(WorldCall::Write,vec![13,84,14],"query_ok",vec![84])),
            block("query_ok",vec![b(84),b(2)],ok(),guard(13,"query_read",vec![84])),
            block("query_read",vec![b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                yield_to(WorldCall::ReadBinary,vec![10],"query_status",vec![84])),
            block("query_status",vec![b(84),b(2)],status(),guard(12,"bind",vec![84,2])),
            block("bind",vec![b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(6)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(23,Op::JsonFieldBytes(21,22)),i(24,Op::EqBytes(23,84))]);x},
                guard(24,"filter_init",vec![70])),
            block("filter_init",vec![b(70)],vec![i(80,literal(&[255,255,255,255,255,255,255,15])),i(71,Op::ConstU32(0))],jump("filter_loop",fa())),
            block("filter_loop",fc(),vec![],Terminator::RepeatBounded{limit:7,body:"filter_call".into(),body_args:fa(),done:"select".into(),done_args:vec![70,80]}),
            block("filter_call",fc(),vec![i(10,Op::JsonIndex(70,71)),i(11,literal(fh.as_bytes()))],
                yield_to(WorldCall::Exec,vec![11,10],"filter_ok",fa())),
            block("filter_ok",{let mut p=fc();p.push(b(2));p},ok(),guard(13,"filter_decode",vec![70,80,71,2])),
            block("filter_decode",{let mut p=fc();p.push(b(2));p},vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"Bytes")),i(85,Op::JsonFieldBytes(11,12)),i(13,Op::Len(85)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14))],
                guard(15,"intersect",vec![70,80,71,85])),
            block("intersect",{let mut p=fc();p.push(b(85));p},{
                let mut x=vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))];
                let mut packed=vec![];
                for k in 0..8u32{let n=100+5*k;x.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),
                    i(n+2,Op::ByteAt(85,n)),i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);packed.push(n+4);}
                x.extend([i(200,Op::Concat4(packed[0],packed[1],packed[2],packed[3])),
                    i(201,Op::Concat4(packed[4],packed[5],packed[6],packed[7])),i(202,Op::Concat(200,201))]);x
            },jump("filter_loop",vec![70,202,72])),
            block("select",vec![b(70),b(80)],vec![i(10,literal(sh.as_bytes()))],
                yield_to(WorldCall::Exec,vec![10,80],"select_ok",vec![70])),
            block("select_ok",vec![b(70),b(2)],ok(),guard(13,"select_decode",vec![70,2])),
            block("select_decode",vec![b(70),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"Bytes")),i(90,Op::JsonFieldBytes(11,12)),i(13,Op::Len(90)),i(14,Op::ConstU32(4)),i(15,Op::EqU32(13,14)),i(71,Op::ConstU32(0))],
                guard(15,"verify_loop",va())),
            block("verify_loop",vc(),vec![],Terminator::RepeatBounded{limit:7,body:"verify_call".into(),body_args:va(),done:"save".into(),done_args:vec![90]}),
            block("verify_call",vc(),vec![i(10,Op::JsonIndex(70,71)),i(11,literal(b"input")),i(12,Op::JsonFieldBytes(10,11)),
                i(13,literal(b"output")),i(81,Op::JsonFieldU32(10,13)),i(82,Op::Concat(90,12)),i(60,literal(ih.as_bytes()))],
                yield_to(WorldCall::Exec,vec![60,82],"verify_ok",vec![70,90,71,81])),
            block("verify_ok",{let mut p=vc();p.extend([u(81),b(2)]);p},ok(),guard(13,"verify_compare",vec![70,90,71,81,2])),
            block("verify_compare",{let mut p=vc();p.extend([u(81),b(2)]);p},vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"U32")),i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81)),i(15,Op::ConstU32(1)),i(72,Op::Add(71,15))],
                guard(14,"verify_loop",vec![70,90,72])),
            block("save",vec![b(90)],vec![i(10,literal(B39_EXPANDED_RULE.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                yield_to(WorldCall::Write,vec![10,90,11],"save_ok",vec![])),
            block("save_ok",vec![b(2)],ok(),guard(13,"read_rule",vec![])),
            block("read_rule",vec![],vec![i(10,literal(B39_EXPANDED_RULE.as_bytes()))],
                yield_to(WorldCall::ReadBinary,vec![10],"rule_status",vec![])),
            block("rule_status",vec![b(2)],status(),guard(12,"produce_init",vec![2])),
            block("produce_init",vec![b(2)],{let mut x=strip(90);x.push(i(71,Op::ConstU32(0)));x},
                jump("produce_loop",vec![90,71])),
            block("produce_loop",vec![b(90),u(71)],vec![],Terminator::RepeatBounded{limit:24,body:"produce_call".into(),
                body_args:vec![90,71],done:"done".into(),done_args:vec![71]}),
            block("produce_call",vec![b(90),u(71)],vec![
                i(10,literal(&(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>())),
                i(11,Op::ConstU32(1)),i(12,Op::Add(71,11)),i(13,Op::ConstU32(8)),i(14,Op::Add(12,12)),
                i(15,Op::Add(14,14)),i(16,Op::Add(15,15)),i(17,Op::ConstU32(0)),i(18,Op::Slice(10,17,16)),
                i(19,Op::Concat(90,18)),i(20,literal(ih.as_bytes()))],
                yield_to(WorldCall::Exec,vec![20,19],"produce_ok",vec![90,12])),
            block("produce_ok",vec![b(90),u(71),b(2)],ok(),guard(13,"produce_loop",vec![90,71])),
            block("done",vec![u(71)],vec![],Terminator::Return{value:71}),
            block("failed",vec![],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1})
        ];
        // All loops run in the active root and all tools remain isolated.
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:std::mem::take(&mut blocks)}]};
        p.validate().expect("B39 active expansion recovery");p
    }

    #[test]
    fn s29_b39_active_recovery_native(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let filter=b39_extended_filter();let fh=filter.content_hash().unwrap();
        let selector=b39_extended_selector();let sh=selector.content_hash().unwrap();
        let interp=b39_extended_interpreter();let ih=interp.content_hash().unwrap();
        let root=b39_active_recovery_root(&oh,&fh,&sh,&ih);let rh=root.content_hash().unwrap();
        let rules=b39_extended_descriptors();
        println!("B39_RECOVER_SIZE root={rh} bytes={} blocks={} selector_B={}",root.canonical_bytes().len(),root.functions[0].blocks.len(),selector.canonical_bytes().len());
        for kind in 0..3usize{for mode in 0..3usize{
            let negative=mode==1;let unchanged=mode==2;
            let prior=b39_ordinal_rule(if kind==0{32}else{1});
            let (target,mut inputs)=match kind{
                0=>([1u8,0,1,2],vec![vec![1,1],vec![0],vec![0,0],vec![0,1],vec![3,0],vec![0,3]]),
                1=>([0u8,0,3,4],vec![vec![4],vec![0],vec![0,0],vec![5],vec![0,1],vec![1,0]]),
                _=>([0u8,0,1,3],vec![vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]])
            };
            let truth=|x:&[u8]|->u32{
                if unchanged{return b39_rule_value(prior,x);}
                let len=x.len() as u32;let xor=x.iter().fold(0u8,|a,b|a^*b) as u32;
                let first=x[0] as u32;let last=*x.last().unwrap() as u32;
                match kind{0=>len^xor^first,1=>len+last,_=>len+last+xor}
            };
            let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            assert!(examples[..5].iter().all(|e|b39_rule_value(prior,&e.input)==e.output));
            assert_eq!(b39_rule_value(prior,&examples[5].input)==examples[5].output,unchanged);
            let six=serde_json::to_vec(&examples).unwrap();
            let mut q=inputs.last().unwrap().clone();q.push(q[0]);assert!(!inputs.contains(&q));inputs.push(q.clone());
            examples.push(TransformExample{input:q.clone(),output:if negative{10}else{truth(&q)}});
            let seven=serde_json::to_vec(&examples).unwrap();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),
                (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{sh}"),selector.canonical_bytes()),
                (format!("/self/versions/{ih}"),interp.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                (B39_EXAMPLES.into(),six.clone()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                ("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut old_calls=0usize;let mut reads=0usize;let mut old_reads=0usize;
            let mut requests=0usize;let mut filters=0usize;let mut selections=0usize;let mut trials=0usize;let mut execs=0usize;
            let mut saved=false;let mut loaded=false;let mut live=vec![255u8;8];live[7]=15;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{
                        assert_eq!(old_reads,0);assert_eq!(t.payload,prior.to_vec());old_reads+=1;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(t.payload,match reads{0=>six.clone(),1 if !unchanged=>seven.clone(),_=>panic!("extra read")});reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                        assert_eq!((old_reads,reads,old_calls),(1,1,0));
                        let mut expected=prior.to_vec();expected.extend(&examples[5].input);
                        assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(b39_rule_value(prior,&examples[5].input)));
                        old_calls+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY=>{
                        assert!(!unchanged&&old_calls==1&&requests==0);assert_eq!(bytes,q);assert_eq!(expected_version,None);
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:seven.clone(),expected_version:Some(0)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        response=t.gas_charged+t.vm_gas_charged;fees+=response;requests+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert!(!unchanged&&reads==2&&filters<7&&selections==0);
                        let e=&examples[filters];assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                        let mut mask=vec![0u8;8];for (j,&d) in rules.iter().enumerate(){
                            if b39_extended_value(d,&e.input)==e.output{mask[j/8]|=1<<(j%8);}
                        }
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));
                        for (a,b) in live.iter_mut().zip(mask){*a&=b;}
                        filters+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(!unchanged&&filters==7&&selections==0);assert_eq!(input,live);
                        let expected=rules.iter().enumerate().filter_map(|(j,&d)|(live[j/8]&(1<<(j%8))!=0).then_some(d)).collect::<Vec<_>>();
                        assert_eq!(expected,if negative{vec![]}else{vec![target]});
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if negative{vec![]}else{target.to_vec()}));
                        selections+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==ih&&!saved=>{
                        assert!(!negative&&!unchanged&&selections==1&&trials<7);
                        let e=&examples[trials];let mut expected=target.to_vec();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!unchanged&&!saved&&trials==7);assert_eq!(bytes,target.to_vec());assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(t.payload,target.to_vec());loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==ih=>{
                        assert!(saved&&loaded&&execs<24);
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=target.to_vec();expected.extend(&x);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));execs+=1;
                    },
                    None=>{},_=>panic!("unexpected active recovery action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((old_reads,old_calls),(1,1));
            let recovered=!negative&&!unchanged;
            assert_eq!((reads,requests,filters,selections,trials,execs),if unchanged{(1,0,0,0,0,0)}else if negative{(2,1,7,1,0,0)}else{(2,1,7,1,7,24)});
            assert_eq!((saved,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(recovered,recovered,recovered));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if recovered{24}else if unchanged{0}else{u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_RECOVER kind={kind} negative={negative} unchanged={unchanged} old_calls={old_calls} requests={requests} filters={filters} selections={selections} trials={trials} correct={execs} wrong=0 published={saved} setup_A={setup} response_A={response} total_A={fees} replay=true");
        }}
    }
