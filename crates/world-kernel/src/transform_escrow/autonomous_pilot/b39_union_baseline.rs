
    const B39_UNION_QUERY:&str="/self/b39-union-query/";
    fn b39_union_baseline_root(fh:&str,sh:&str,ih:&str)->Program{
        let mut p=b39_active_recovery_root(ih,fh,sh,ih);
        let blocks=&mut p.functions[0].blocks;
        // Remove the old-grammar gate and query path. Reuse only the
        // seven-label filter, intersection, verification and publication.
        let start=blocks.iter().position(|q|q.id=="filter_init").unwrap();
        blocks.drain(..start);
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let mut prefix=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"initial_status",vec![])),
            block("initial_status",vec![b(2)],status(),guard(12,"initial",vec![2])),
            block("initial",vec![b(2)],{let mut x=strip(70);x.push(i(71,Op::ConstU32(0)));x},jump("probe_loop",vec![70,71])),
            block("probe_loop",vec![b(70),u(71)],vec![],Terminator::RepeatBounded{limit:4,body:"probe_request".into(),body_args:vec![70,71],done:"filter_init".into(),done_args:vec![70]}),
            block("probe_request",vec![b(70),u(71)],vec![
                i(10,literal(&[0,3,0,1,0,1,3,0,0,0,3,0])),
                i(11,Op::ConstU32(3)),i(12,Op::Add(71,71)),i(13,Op::Add(12,71)),
                i(14,Op::ConstU32(2)),i(15,Op::Div(71,14)),i(16,Op::Sub(11,15)),
                i(84,Op::Slice(10,13,16)),i(20,literal(B39_UNION_QUERY.as_bytes())),
                i(21,Op::ConstU32(48)),i(22,Op::Add(71,21)),i(23,Op::PackByte(22)),
                i(24,Op::Concat(20,23)),i(25,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![24,84,25],"probe_written",vec![71,84])),
            block("probe_written",vec![u(71),b(84),b(2)],ok(),guard(13,"probe_read",vec![71,84])),
            block("probe_read",vec![u(71),b(84)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                y(WorldCall::ReadBinary,vec![10],"probe_status",vec![71,84])),
            block("probe_status",vec![u(71),b(84),b(2)],status(),guard(12,"probe_bind",vec![71,84,2])),
            block("probe_bind",vec![u(71),b(84),b(2)],{let mut x=strip(70);x.extend([
                i(20,Op::ConstU32(3)),i(21,Op::Add(71,20)),i(22,Op::JsonIndex(70,21)),
                i(23,literal(b"input")),i(24,Op::JsonFieldBytes(22,23)),i(25,Op::EqBytes(24,84)),
                i(26,Op::ConstU32(1)),i(72,Op::Add(71,26))]);x},guard(25,"probe_loop",vec![70,72]))
        ];
        let init=blocks.iter_mut().find(|q|q.id=="filter_init").unwrap();
        init.instructions[0].op=literal(&[255,255,255,255,255,255,255,1]);
        let select=blocks.iter_mut().find(|q|q.id=="select_decode").unwrap();
        select.instructions.iter_mut().find(|ins|ins.id==14).unwrap().op=Op::ConstU32(5);
        prefix.append(blocks);*blocks=prefix;
        p.validate().expect("B39 fixed union root");p
    }

    #[test]
    fn s29_b39_union_baseline_native(){
        let filter=b39_union_filter();let fh=filter.content_hash().unwrap();
        let selector=b39_union_selector();let sh=selector.content_hash().unwrap();
        let interp=b39_union_interpreter();let ih=interp.content_hash().unwrap();
        let root=b39_union_baseline_root(&fh,&sh,&ih);let rh=root.content_hash().unwrap();
        let rules=b39_union_descriptors();
        let probes=[vec![0,3,0],vec![1,0,1],vec![3,0],vec![0,3]];
        println!("B39_UNION_SIZE root={rh} root_B={} blocks={} filter_B={} selector_B={} interpreter_B={} descriptors={}",root.canonical_bytes().len(),root.functions[0].blocks.len(),filter.canonical_bytes().len(),selector.canonical_bytes().len(),interp.canonical_bytes().len(),rules.len());
        for kind in 0..3usize{for mode in 0..3usize{
            let outside=mode!=0;let negative=mode==2;
            let prior=b39_ordinal_rule(if kind==0{32}else{1});
            let (extended,mut inputs)=match kind{
                0=>([1u8,0,1,2],vec![vec![1,1],vec![0],vec![0,0]]),
                1=>([0u8,0,3,4],vec![vec![4],vec![0],vec![0,0]]),
                _=>([0u8,0,1,3],vec![vec![0,0],vec![0],vec![1,0]])
            };
            let target=if outside{[1,extended[0],extended[1],extended[2],extended[3]]}
                else{[0,prior[0],prior[1],prior[2],prior[3]]};
            let truth=|x:&[u8]|->u32{
                if !outside{return b39_rule_value(prior,x);}
                if negative&&x==probes[usize::from(kind==1)].as_slice(){return 10;}
                let len=x.len() as u32;let xor=x.iter().fold(0u8,|a,b|a^*b) as u32;
                let first=x[0] as u32;let last=*x.last().unwrap() as u32;
                match kind{0=>len^xor^first,1=>len+last,_=>len+last+xor}
            };
            for q in &probes{assert!(!inputs.contains(q));inputs.push(q.clone());}
            let examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            let labels=(3..=7).map(|n|serde_json::to_vec(&examples[..n]).unwrap()).collect::<Vec<_>>();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{sh}"),selector.canonical_bytes()),
                (format!("/self/versions/{ih}"),interp.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                (B39_EXAMPLES.into(),labels[0].clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut reads=0usize;let mut requests=0usize;let mut filters=0usize;let mut selections=0usize;
            let mut trials=0usize;let mut execs=0usize;let mut saved=false;let mut loaded=false;
            let mut live=vec![255u8;8];live[7]=1;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(reads,requests);assert_eq!(t.payload,labels[requests]);reads+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with(B39_UNION_QUERY)=>{
                        assert!(requests<4&&reads==requests+1&&filters==0);assert_eq!(key,format!("{B39_UNION_QUERY}{requests}"));
                        assert_eq!(bytes,probes[requests]);assert_eq!(expected_version,None);
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:labels[requests+1].clone(),expected_version:Some(requests as u64)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        let fee=t.gas_charged+t.vm_gas_charged;fees+=fee;response+=fee;requests+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert_eq!((reads,requests),(5,4));assert!(filters<7&&selections==0);
                        let e=&examples[filters];assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                        let mut m=vec![0u8;8];for (j,&d) in rules.iter().enumerate(){if b39_union_value(d,&e.input)==e.output{m[j/8]|=1<<(j%8);}}
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(m.clone()));
                        for (a,b) in live.iter_mut().zip(m){*a&=b;}filters+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert_eq!((filters,selections),(7,0));assert_eq!(input,live);
                        let survivors=rules.iter().enumerate().filter_map(|(j,&d)|(live[j/8]&(1<<(j%8))!=0).then_some(d)).collect::<Vec<_>>();
                        assert_eq!(survivors,if negative{vec![]}else{vec![target]});
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if negative{vec![]}else{target.to_vec()}));selections+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==ih&&!saved=>{
                        assert!(!negative&&selections==1&&trials<7);
                        let e=&examples[trials];let mut expected=target.to_vec();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!saved&&trials==7);assert_eq!(bytes,target);assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(t.payload,target);loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==ih=>{
                        assert!(saved&&loaded&&!negative&&execs<24);
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=target.to_vec();expected.extend(&x);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));execs+=1;
                    },
                    None=>{},_=>panic!("unexpected fixed union action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((reads,requests,filters,selections),(5,4,7,1));assert_eq!((trials,execs),if negative{(0,0)}else{(7,24)});
            assert_eq!((saved,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(!negative,!negative,!negative));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if negative{u32::MAX}else{24})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_UNION kind={kind} mode={mode} requests={requests} filters={filters} selections={selections} trials={trials} correct={execs} wrong=0 rejected={negative} setup_A={setup} response_A={response} total_A={fees} storage_B={} replay=true",w.state.organisms[&ORGANISM_ID].storage_used);
        }}
    }
