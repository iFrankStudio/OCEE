
    // B39c.1: independently verify a fourth real label before publishing.
    // Reject on mismatch; this arm deliberately does not search a replacement.
    fn b39_fourth_label_root(ih:&str,fh:&str)->Program{
        let mut p=b39_packed_mask_root(false,ih,fh);
        let blocks=&mut p.functions[0].blocks;
        let mut sample=blocks.iter().find(|b|b.id=="learn_sample_2").unwrap().clone();
        let mut check=blocks.iter().find(|b|b.id=="learn_check_2").unwrap().clone();
        let mut compare=blocks.iter().find(|b|b.id=="learn_compare_2").unwrap().clone();
        sample.id="learn_sample_3".into();
        sample.instructions.iter_mut().find(|x|x.id==10).unwrap().op=Op::ConstU32(3);
        match &mut sample.terminator{Terminator::Yield{next,..}=>*next="learn_check_3".into(),_=>unreachable!()}
        check.id="learn_check_3".into();
        match &mut check.terminator{Terminator::Branch{if_true,..}=>*if_true="learn_compare_3".into(),_=>unreachable!()}
        compare.id="learn_compare_3".into();
        match &mut compare.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="failed".into();false_args.clear();
        },_=>unreachable!()}
        let old=blocks.iter_mut().find(|b|b.id=="learn_compare_2").unwrap();
        match &mut old.terminator{Terminator::Branch{if_true,..}=>*if_true="learn_sample_3".into(),_=>unreachable!()}
        blocks.extend([sample,check,compare]);
        p.validate().expect("B39 fourth-label verification");p
    }

    #[test]
    fn s29_b39_ambiguous_labels_native(){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        for verify in [false,true]{
            let root=if verify{b39_fourth_label_root(&ih,&fh)}else{b39_packed_mask_root(false,&ih,&fh)};
            let rh=root.content_hash().unwrap();
            for target_j in [0usize,4,8,20,50,32]{
                let target=b39_ordinal_rule(target_j);
                let samples=if target_j==32{[vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9],vec![21,3]]}
                    else{[vec![1],vec![2],vec![3],vec![21,3]]};
                let examples=samples.iter().map(|input|TransformExample{input:input.clone(),output:b39_rule_value(target,input)}).collect::<Vec<_>>();
                let matches=(0..54).filter(|&j|examples[..3].iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                let ordinal=matches[0];let selected=b39_ordinal_rule(ordinal);
                let fourth_ok=b39_rule_value(selected,&examples[3].input)==examples[3].output;
                assert_eq!(fourth_ok,matches!(target_j,0|4|32));
                let reject=verify&&!fourth_ok;let labels=serde_json::to_vec(&examples).unwrap();
                let startup=30000u64;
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
                let setup=fees;let mut read=false;let mut filters=0usize;let mut trials=0usize;
                let mut saved=false;let mut loaded=false;let mut execs=0usize;let mut wrong=0usize;
                while w.state.step<256{
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                            assert!(!read);assert_eq!(r.payload,labels);read=true;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==&fh=>{
                            assert!(read&&!saved&&filters<3&&trials==0);
                            let e=&examples[filters];assert_eq!(serde_json::from_slice::<TransformExample>(input).unwrap(),*e);
                            let mut expected=vec![0u8;7];
                            for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{expected[j/8]|=1<<(j%8);}}
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(expected));filters+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if !saved=>{
                            assert_eq!(program_hash,&ih);assert_eq!(filters,3);assert!(trials<if verify{4}else{3});
                            let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);
                            assert_eq!(input,&expected);let value=b39_rule_value(selected,&e.input);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));
                            assert_eq!(value==e.output,trials<3||fourth_ok);trials+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                            assert!(!reject&&!saved);assert_eq!(trials,if verify{4}else{3});
                            assert_eq!(bytes,&selected.to_vec());assert_eq!(*expected_version,None);saved=true;
                        },
                        Some(Action::Read{key,..}) if key==B39_RULE=>{
                            assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert!(loaded&&!reject&&execs<24);assert_eq!(program_hash,&ih);
                            let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,&expected);
                            let value=b39_rule_value(selected,&raw);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));
                            if value!=b39_rule_value(target,&raw){wrong+=1;}execs+=1;
                        },
                        None=>{},_=>panic!("unexpected B39 fourth-label action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                assert!(read);assert_eq!(filters,3);assert_eq!(trials,if verify{4}else{3});
                assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(!reject,!reject,!reject));
                assert_eq!(execs,if reject{0}else{24});
                assert_eq!(wrong,if !verify&&!fourth_ok{24}else{0});
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if reject{u32::MAX}else{24})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_AMBIGUITY verify={verify} target={target_j} root={rh} candidates={matches:?} ordinal={ordinal} fourth_ok={fourth_ok} rejected={reject} filters={filters} trials={trials} saved={saved} execs={execs} wrong={wrong} setup_A={setup} run_A={} total_A={fees} replay=true",fees-setup);
            }
        }
    }
