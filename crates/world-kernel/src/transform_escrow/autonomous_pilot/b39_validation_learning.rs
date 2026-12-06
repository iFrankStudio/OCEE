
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


    // B39c.2: on actual fourth-label mismatch, advance through the
    // remaining finite ordinals, checking all four labels before writing.
    fn b39_repair_label_root(ih:&str,fh:&str)->Program{
        let mut p=b39_fourth_label_root(ih,fh);
        let blocks=&mut p.functions[0].blocks;
        let compare=blocks.iter_mut().find(|b|b.id=="learn_compare_3").unwrap();
        match &mut compare.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="learn_next".into();*false_args=vec![70,71];
        },_=>unreachable!()}
        let next=blocks.iter_mut().find(|b|b.id=="learn_next").unwrap();
        next.instructions=vec![
            Instruction{id:10,op:Op::ConstU32(53)},Instruction{id:11,op:Op::EqU32(71,10)}];
        next.terminator=Terminator::Branch{condition:11,if_true:"failed".into(),true_args:vec![],
            if_false:"repair_advance".into(),false_args:vec![70,71]};
        blocks.push(Block{id:"repair_advance".into(),params:vec![Param{id:70,ty:Type::Bytes},Param{id:71,ty:Type::U32}],
            instructions:vec![Instruction{id:10,op:Op::ConstU32(1)},Instruction{id:72,op:Op::Add(71,10)}],
            terminator:Terminator::Jump{target:"learn_header".into(),args:vec![70,72]}});
        p.validate().expect("B39 counterexample-driven bounded repair");p
    }


    // B39c.3: all four supplied labels constrain the candidate bitmap.
    // The fourth bitmap is intersected with the third, then the existing
    // ordered scan and four independent interpreter checks remain intact.
    fn b39_four_mask_root(ih:&str,fh:&str)->Program{
        let mut p=b39_fourth_label_root(ih,fh);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let mut sample=blocks.iter().find(|b|b.id=="filter_sample_2").unwrap().clone();
        let mut checked=blocks.iter().find(|b|b.id=="filter_checked_2").unwrap().clone();
        let mut decode=blocks.iter().find(|b|b.id=="filter_decode_2").unwrap().clone();
        let mut nonempty=blocks.iter().find(|b|b.id=="filter_nonempty_2").unwrap().clone();
        sample.id="filter_sample_3".into();sample.params.push(b(102));
        sample.instructions.iter_mut().find(|x|x.id==10).unwrap().op=Op::ConstU32(3);
        match &mut sample.terminator{Terminator::Yield{next,next_args,..}=>{
            *next="filter_checked_3".into();next_args.push(102);
        },_=>unreachable!()}
        checked.id="filter_checked_3".into();checked.params.insert(3,b(102));
        match &mut checked.terminator{Terminator::Branch{if_true,true_args,..}=>{
            *if_true="filter_decode_3".into();true_args.insert(3,102);
        },_=>unreachable!()}
        decode.id="filter_decode_3".into();decode.params.insert(3,b(102));
        decode.instructions.iter_mut().find(|x|x.id==102).unwrap().id=103;
        decode.instructions.iter_mut().find(|x|x.id==13).unwrap().op=Op::Len(103);
        match &mut decode.terminator{Terminator::Branch{if_true,true_args,..}=>{
            *if_true="filter_nonempty_3".into();true_args.push(103);
        },_=>unreachable!()}
        nonempty.id="filter_nonempty_3".into();nonempty.params.push(b(103));
        nonempty.instructions[1].op=Op::EqBytes(103,10);
        match &mut nonempty.terminator{Terminator::Branch{if_false,false_args,..}=>{
            *if_false="filter_four_intersect".into();false_args.push(103);
        },_=>unreachable!()}
        let old=blocks.iter_mut().find(|b|b.id=="filter_nonempty_2").unwrap();
        match &mut old.terminator{Terminator::Branch{if_false,..}=>*if_false="filter_sample_3".into(),_=>unreachable!()}
        let mut ins=vec![];let mut bytes=vec![];
        for k in 0..7u32{
            let n=20+5*k;
            ins.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(102,n)),i(n+2,Op::ByteAt(103,n)),
                i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);bytes.push(n+4);
        }
        let mut n=60;
        while bytes.len()>1{
            bytes=bytes.chunks(2).map(|pair|if pair.len()==2{let id=n;n+=1;ins.push(i(id,Op::Concat(pair[0],pair[1])));id}else{pair[0]}).collect();
        }
        blocks.extend([sample,checked,decode,nonempty,
            Block{id:"filter_four_intersect".into(),params:vec![b(70),b(100),b(101),b(102),b(103)],
                instructions:ins,terminator:Terminator::Jump{target:"filter_start".into(),args:vec![70,100,101,bytes[0]]}}]);
        p.validate().expect("B39 four-label bitmap");p
    }

    #[test]
    fn s29_b39_ambiguous_labels_native(){b39_validation_matrix(0);}

    #[test]
    fn s29_b39_counterexample_repair_native(){b39_validation_matrix(1);}

    #[test]
    fn s29_b39_four_mask_native(){b39_validation_matrix(2);}

    #[test]
    fn s29_b39_evidence_quality_native(){
        // Same four-label learner and label count, different fourth input.
        b39_validation_matrix(3);b39_validation_matrix(4);
    }

    fn b39_validation_matrix(variant:u8){
        let repair_matrix=variant!=0;
        let quality=variant>=3;let weak=variant==3;
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        for &mode in if quality{&[3u8][..]}else if variant==2{&[2u8,3][..]}else if repair_matrix{&[1u8,2][..]}else{&[0u8,1][..]}{
            let verify=mode!=0;let repair=mode==2;let four=mode==3;
            let filter_count=if four{4}else{3};
            let root=if four{b39_four_mask_root(&ih,&fh)}else if repair{b39_repair_label_root(&ih,&fh)}else if verify{b39_fourth_label_root(&ih,&fh)}else{b39_packed_mask_root(false,&ih,&fh)};
            let rh=root.content_hash().unwrap();
            for &target_j in if quality{&[0usize,4,8,20,50,32][..]}else if repair_matrix{&[0usize,4,8,20,50,32,54][..]}else{&[0usize,4,8,20,50,32][..]}{
                let negative=target_j==54;
                let target=b39_ordinal_rule(if negative{0}else{target_j});
                let mut samples=if target_j==32{[vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9],vec![21,3]]}
                    else{[vec![1],vec![2],vec![3],vec![21,3]]};
                if weak{samples[3]=vec![4];}
                let examples=samples.iter().enumerate().map(|(k,input)|TransformExample{input:input.clone(),output:if negative&&k==3{1_000_000}else{b39_rule_value(target,input)}}).collect::<Vec<_>>();
                let matches=(0..54).filter(|&j|examples[..3].iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                let ordinal=matches[0];let initial=b39_ordinal_rule(ordinal);
                let fourth_ok=b39_rule_value(initial,&examples[3].input)==examples[3].output;
                assert_eq!(fourth_ok,weak||matches!(target_j,0|4|32));
                let survivors=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                if weak{assert_eq!(survivors,matches);}
                let winner=(ordinal..54).find(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output));
                let final_ordinal=if repair||four{winner}else if verify&&!fourth_ok{None}else{Some(ordinal)};
                let reject=final_ordinal.is_none();let selected=b39_ordinal_rule(final_ordinal.unwrap_or(ordinal));
                let mut expected_trials=if four{winner.map(|j|(0..4).map(|k|(j,k)).collect::<Vec<_>>()).unwrap_or_default()}
                    else{(0..if verify{4}else{3}).map(|k|(ordinal,k)).collect::<Vec<_>>()};
                if repair&&!fourth_ok{
                    for j in ordinal+1..54{
                        for (k,e) in examples.iter().enumerate(){expected_trials.push((j,k));if b39_rule_value(b39_ordinal_rule(j),&e.input)!=e.output{break;}}
                        if Some(j)==winner{break;}
                    }
                }
                let labels=serde_json::to_vec(&examples).unwrap();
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
                            assert!(read&&!saved&&filters<filter_count&&trials==0);
                            let e=&examples[filters];assert_eq!(serde_json::from_slice::<TransformExample>(input).unwrap(),*e);
                            let mut expected=vec![0u8;7];
                            for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{expected[j/8]|=1<<(j%8);}}
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(expected));filters+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if !saved=>{
                            assert_eq!(program_hash,&ih);assert_eq!(filters,filter_count);assert!(trials<expected_trials.len());
                            let (j,k)=expected_trials[trials];let descriptor=b39_ordinal_rule(j);let e=&examples[k];
                            let mut expected=descriptor.to_vec();expected.extend(&e.input);
                            assert_eq!(input,&expected);let value=b39_rule_value(descriptor,&e.input);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));trials+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                            assert!(!reject&&!saved);assert_eq!(trials,expected_trials.len());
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
                assert!(read);assert_eq!(filters,filter_count);assert_eq!(trials,expected_trials.len());
                assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(!reject,!reject,!reject));
                assert_eq!(execs,if reject{0}else{24});
                assert_eq!(wrong,if (!verify&&!fourth_ok)||(weak&&matches!(target_j,8|20|50)){24}else{0});
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if reject{u32::MAX}else{24})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_AMBIGUITY quality={quality} weak={weak} survivors={survivors:?} verify={verify} repair={repair} four={four} final_ordinal={final_ordinal:?} target={target_j} root={rh} candidates={matches:?} ordinal={ordinal} fourth_ok={fourth_ok} rejected={reject} filters={filters} trials={trials} saved={saved} execs={execs} wrong={wrong} setup_A={setup} run_A={} total_A={fees} replay=true",fees-setup);
            }
        }
    }
