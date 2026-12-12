
    // B39f.5a: autonomously drive the accepted four-row screening tool.
    // Input fixtures contain only the prior and six observed labels.
    // The root creates the full 512-position mask, schedules all batches,
    // and stores a result bound to the exact observed evidence.
    const B39_THIRD_BOUND_MASK:&str="/self/b39-third-bound-mask";
    fn b39_third_screening_root(filter:&str)->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let outer=||vec![b(70),b(90),b(80),u(71)];
        let oa=||vec![70,90,80,71];
        let inner=||{let mut p=outer();p.extend([u(72),b(81),b(82)]);p};
        let ia=||{let mut a=oa();a.extend([72,81,82]);a};
        let feedback=||{let mut p=inner();p.push(b(2));p};
        let fa=||{let mut a=ia();a.push(2);a};
        let chunk=||{let mut p=inner();p.push(b(83));p};
        let ca=||{let mut a=ia();a.push(83);a};
        let blocks=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"prior_status",vec![])),
            block("prior_status",vec![b(2)],status(),guard(12,"prior_decode",vec![2])),
            block("prior_decode",vec![b(2)],{let mut v=strip(90);v.extend([i(20,Op::Len(90)),i(21,Op::ConstU32(4)),i(22,Op::EqU32(20,21))]);v},guard(22,"labels_read",vec![90])),
            block("labels_read",vec![b(90)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"labels_status",vec![90])),
            block("labels_status",vec![b(90),b(2)],status(),guard(12,"init",vec![90,2])),
            block("init",vec![b(90),b(2)],{let mut v=strip(70);v.extend([i(80,literal(&[255u8;64])),i(71,Op::ConstU32(0))]);v},jump("samples",oa())),
            block("samples",outer(),vec![],Terminator::RepeatBounded{limit:6,body:"sample_start".into(),body_args:oa(),
                done:"save_mask".into(),done_args:vec![70,90,80]}),
            block("sample_start",outer(),vec![
                i(10,literal(&[5,0,1,2,3,4])),i(11,Op::ByteAt(10,71)),i(82,Op::JsonIndex(70,11)),
                i(72,Op::ConstU32(0)),i(81,literal(b""))],jump("batches",ia())),
            block("batches",inner(),vec![],Terminator::RepeatScoped{limit:16,aggregate_limit:96,scope:71,body:"batch_live".into(),body_args:ia(),
                done:"sample_done".into(),done_args:vec![70,90,81,71]}),
            block("batch_live",inner(),vec![i(10,Op::ConstU32(4)),i(83,Op::Slice(80,72,10)),
                i(11,literal(&[0u8;4])),i(12,Op::EqBytes(83,11))],
                Terminator::Branch{condition:12,if_true:"batch_append".into(),true_args:ca(),if_false:"batch_exec".into(),false_args:ca()}),
            block("batch_exec",chunk(),vec![i(10,Op::PackByte(72)),i(11,Op::Concat4(90,83,10,82)),
                i(12,literal(filter.as_bytes()))],y(WorldCall::Exec,vec![12,11],"batch_ok",ia())),
            block("batch_ok",feedback(),ok(),guard(13,"batch_decode",fa())),
            block("batch_decode",feedback(),vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(83,Op::JsonFieldBytes(11,12)),i(13,Op::Len(83)),i(14,Op::ConstU32(4)),i(15,Op::EqU32(13,14))],guard(15,"batch_append",ca())),
            block("batch_append",chunk(),vec![i(10,Op::Concat(81,83)),i(11,Op::ConstU32(4)),i(12,Op::Add(72,11))],
                jump("batches",vec![70,90,80,71,12,10,82])),
            block("sample_done",outer(),vec![i(10,Op::Len(80)),i(11,Op::ConstU32(64)),i(12,Op::EqU32(10,11)),
                i(13,Op::ConstU32(1)),i(14,Op::Add(71,13))],guard(12,"samples",vec![70,90,80,14])),
            block("save_mask",vec![b(70),b(90),b(80)],vec![i(10,Op::Sha256(70)),i(11,Op::Concat(90,80)),i(12,Op::Concat(11,10)),
                i(13,literal(B39_THIRD_BOUND_MASK.as_bytes())),i(14,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![13,12,14],"saved",vec![])),
            block("saved",vec![b(2)],ok(),guard(13,"done",vec![])),
            block("done",vec![],vec![i(1,Op::ConstU32(1))],Terminator::Return{value:1}),
            block("failed",vec![],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1})
        ];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 autonomous third-depth screening");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_screening(){
        let filter=b39_third_live_filter();let fh=filter.content_hash().unwrap();
        let root=b39_third_screening_root(&fh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        let truth=|x:&[u8]|b39_rule_value(prior,x)+3*u32::from(*x.last().unwrap());
        let examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
        let labels=serde_json::to_vec(&examples).unwrap();
        // Independent reference enumerates all ordered triples, with
        // no candidate masks or scheduling data installed in the world.
        let mut live=vec![255u8;64];let mut expected_calls=vec![];
        for k in [5usize,0,1,2,3,4]{
            let x=&obs[k];let target=truth(x);
            let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            let mut next=live.clone();
            for n in 0..512usize{
                let pred=[n/64,(n/8)%8,n%8].iter().fold(b39_rule_value(prior,x),|a,&e|if e<4{a+features[e]}else{a^features[e%4]});
                if pred!=target{next[n/8]&=!(1u8<<(n%8));}
            }
            for row in (0..64usize).step_by(4){
                if live[row..row+4].iter().all(|&v|v==0){continue;}
                let mut input=prior.to_vec();input.extend(&live[row..row+4]);input.push(row as u8);input.extend(serde_json::to_vec(&examples[k]).unwrap());
                expected_calls.push((input,next[row..row+4].to_vec()));
            }
            live=next;
        }
        let survivors=(0..512usize).filter(|&n|live[n/8]&(1u8<<(n%8))!=0).collect::<Vec<_>>();
        assert_eq!(survivors,vec![219,251]);assert_eq!(expected_calls.len(),32);
        let mut record=prior.to_vec();record.extend(live);use sha2::Digest as _;record.extend(sha2::Sha256::digest(&labels));
        let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
        for (key,bytes) in [(format!("/self/versions/{fh}"),filter.canonical_bytes()),
            (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
            (B39_EXAMPLES.into(),labels.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
            let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
        }
        assert!(!w.state.objects.contains_key(B39_THIRD_BOUND_MASK));
        let setup=fees;let mut calls=0usize;let mut saved=0usize;let mut reads=0usize;
        while w.state.step<256{
            let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
            assert_eq!(t.code,Code::Ok,"third screening calls={calls} fees={fees} step={}",w.state.step);
            assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
            match w.audit.last().unwrap().action.clone(){
                Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{assert_eq!(t.payload,prior.to_vec());reads+=1;},
                Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{assert_eq!(t.payload,labels);reads+=1;},
                Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                    let (expected,mask)=&expected_calls[calls];assert_eq!(&input,expected);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));calls+=1;
                },
                Some(Action::Write{key,bytes,expected_version,..}) if key==B39_THIRD_BOUND_MASK=>{
                    assert_eq!(calls,expected_calls.len());assert_eq!(bytes,record);assert_eq!(expected_version,None);saved+=1;
                },
                None=>{},_=>panic!("unexpected autonomous third screening action")
            }
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert!(!w.state.objects.contains_key(B39_EXPANDED_RULE));
            if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
        }
        assert_eq!((reads,calls,saved),(2,32,1));assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("B39_THIRD_SCREENING calls={calls} survivors={survivors:?} setup_A={setup} total_A={fees} steps={} root_B={} replay=true",w.state.step,root.canonical_bytes().len());
    }
