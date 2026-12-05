

    // B34k: use existing full action feedback, not a new meter or oracle.
    // Compare the two actual read+write slices; their VM fees include the
    // different JSON decoding/production paths and local pre-read work.
    fn receipt_observation_root()->Program{
        let mut root=productive_observation_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:next.into(),next_args:args};
        let read=|next:&str,args|Terminator::Yield{call:WorldCall::Read,args:vec![20],next:next.into(),next_args:args};
        let fee=|out|vec![i(30,literal(b"gas_charged")),i(31,Op::JsonFieldU32(2,30)),
            i(32,literal(b"vm_gas_charged")),i(33,Op::JsonFieldU32(2,32)),i(out,Op::Add(31,33))];
        let ok=||vec![i(34,literal(b"code")),i(35,Op::JsonFieldString(2,34)),i(36,literal(b"Ok")),i(37,Op::EqBytes(35,36))];
        let payload=||vec![i(40,literal(b"payload")),i(41,Op::JsonFieldBytes(2,40)),i(42,literal(&[0])),i(43,Op::Concat(42,41))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        let emit=||vec![i(50,Op::HexEncode(81)),i(51,literal(b"/self/artifact-result/")),i(52,Op::Concat(51,50)),i(53,Op::ConstU32(u32::MAX))];
        let credited=||vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))];
        blocks.retain(|bl|matches!(bl.id.as_str(),"entry"|"offer"|"bind"|"bound"|"done"|"failed"|"sample_done"|"productive_offer"|"productive_offer_reply")||bl.id.starts_with("future_"));
        blocks.iter_mut().find(|bl|bl.id=="bound").unwrap().terminator=guard(12,"receipt_direct",vec![81,85,2]);
        blocks.iter_mut().find(|bl|bl.id=="productive_offer_reply").unwrap().terminator=guard(12,"receipt_bind",vec![84,101,93,2]);
        blocks.extend([
            block("receipt_direct",vec![b(81),b(85),b(84)],vec![i(20,literal(b"/public/E001/compose"))],read("receipt_source",vec![81,85,84])),
            block("receipt_source",vec![b(81),b(85),b(84),b(2)],{
                let mut v=ok();v.extend(fee(90));v.extend(payload());v
            },guard(37,"receipt_produce",vec![81,85,84,90,43])),
            block("receipt_produce",vec![b(81),b(85),b(84),u(90),b(101)],{
                let mut v=lookup(101,83);v.extend(emit());v
            },Terminator::Yield{call:WorldCall::Write,args:vec![52,83,53],next:"receipt_direct_paid".into(),next_args:vec![84,101,90]}),
            block("receipt_direct_paid",vec![b(84),b(101),u(90),b(2)],{
                let mut v=credited();v.extend(fee(91));v.push(i(93,Op::Add(90,91)));v
            },Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"productive_offer".into(),false_args:vec![84,101,93]}),
            block("receipt_bind",vec![b(84),b(101),u(93),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/public-compose-version"))],
                read("receipt_version",vec![84,101,93,81,85])),
            block("receipt_version",vec![b(84),b(101),u(93),b(81),b(85),b(2)],{
                let mut v=ok();v.extend(fee(90));v.extend(payload());v
            },guard(37,"receipt_check",vec![84,101,93,81,85,90,43])),
            block("receipt_check",vec![b(84),b(101),u(93),b(81),b(85),u(90),b(43)],
                vec![i(10,Op::EqBytes(84,43))],guard(10,"receipt_hit",vec![84,101,93,81,85,90])),
            block("receipt_hit",vec![b(84),b(101),u(93),b(81),b(85),u(90)],{
                let mut v=lookup(101,82);v.extend(emit());v
            },Terminator::Yield{call:WorldCall::Write,args:vec![52,82,53],next:"receipt_hit_paid".into(),next_args:vec![84,101,93,90]}),
            block("receipt_hit_paid",vec![b(84),b(101),u(93),u(90),b(2)],{
                let mut v=credited();v.extend(fee(91));v.push(i(94,Op::Add(90,91)));v
            },Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"receipt_choose".into(),false_args:vec![84,101,93,94]}),
            block("receipt_choose",vec![b(84),b(101),u(93),u(94)],vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1))],
                Terminator::Branch{condition:14,if_true:"receipt_report".into(),true_args:vec![84,101,93,94,15],
                    if_false:"receipt_report".into(),false_args:vec![84,101,93,94,13]}),
            block("receipt_report",vec![b(84),b(101),u(93),u(94),u(95)],vec![i(14,Op::PackU16Le(93)),i(15,Op::PackU16Le(94)),i(16,Op::PackByte(95)),
                i(17,Op::Concat(14,15)),i(18,Op::Concat(17,16))],jump("sample_done",vec![18,84,101,95]))
        ]);
        root.validate().expect("typed receipt observation");root
    }



    // B34m: identical productive receipt policy, but use the opt-in
    // metered read format for the two actual sample reads. Write feedback
    // stays JSON. Preserve the legacy binary cache representation.
    fn metered_observation_root()->Program{
        let mut root=receipt_observation_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        for id in ["receipt_direct","receipt_bind"]{
            let bl=blocks.iter_mut().find(|b|b.id==id).unwrap();
            if let Terminator::Yield{call,..}=&mut bl.terminator{
                assert_eq!(*call,WorldCall::Read);*call=WorldCall::ReadMetered;
            }else{panic!("expected sample read");}
        }
        for id in ["receipt_source","receipt_version"]{
            let bl=blocks.iter_mut().find(|b|b.id==id).unwrap();
            // Header: status at 0, world u64 at 1, VM u64 at 9.
            // This bounded experiment only accepts u16-sized fees.
            // Reject nonzero upper 6 bytes instead of truncating u64.
            bl.instructions=vec![
                i(30,Op::ConstU32(0)),i(31,Op::ByteAt(2,30)),i(32,Op::EqU32(31,30)),
                i(33,Op::ConstU32(3)),i(34,Op::ConstU32(6)),i(35,Op::Slice(2,33,34)),
             ];
            // Booleans are not U32. Check each via a separate branch,
            // carrying the original bytes until all checks succeed.
            let original=bl.terminator.clone();
            let (next,args)=match original{Terminator::Branch{if_true,true_args,..}=>(if_true,true_args),_=>panic!("sample guard")};
            let carry=bl.params.iter().map(|p|p.id).collect::<Vec<_>>();
            let params=bl.params.clone();
            let upper=format!("{id}_upper");let decode=format!("{id}_decode");
            // Check status and both upper portions in one EqBytes:
            // the concatenated high-byte regions must be all zero.
            bl.instructions.extend([i(36,Op::ConstU32(11)),i(38,Op::Slice(2,36,34)),
                i(39,Op::Concat(35,38)),i(40,literal(&[0;12])),i(41,Op::EqBytes(39,40))]);
            bl.terminator=Terminator::Branch{condition:32,if_true:upper.clone(),true_args:{let mut c=carry.clone();c.push(41);c},if_false:"failed".into(),false_args:vec![]};
            let mut upper_params=params.clone();upper_params.push(Param{id:41,ty:Type::Bool});
            let upper_block=Block{id:upper,params:upper_params,instructions:vec![],
                terminator:Terminator::Branch{condition:41,if_true:decode.clone(),true_args:carry,if_false:"failed".into(),false_args:vec![]}};
            let decode_block=Block{id:decode,params,instructions:vec![
                i(30,Op::ConstU32(1)),i(31,Op::ConstU32(2)),i(32,Op::ConstU32(9)),i(33,Op::ConstU32(10)),
                i(35,Op::ByteAt(2,30)),i(36,Op::ByteAt(2,31)),
                i(37,Op::ByteAt(2,32)),i(38,Op::ByteAt(2,33)),
                // Sum the high bytes and multiply by 256 using eight doublings.
                i(44,Op::Add(36,38)),i(45,Op::Add(44,44)),i(46,Op::Add(45,45)),
                i(47,Op::Add(46,46)),i(48,Op::Add(47,47)),i(49,Op::Add(48,48)),
                i(54,Op::Add(49,49)),i(55,Op::Add(54,54)),i(56,Op::Add(55,55)),
                i(57,Op::Add(35,37)),i(90,Op::Add(57,56)),
                i(58,Op::Len(2)),i(59,Op::ConstU32(17)),i(60,Op::Sub(58,59)),
                i(61,Op::Slice(2,59,60)),i(62,literal(&[0])),i(43,Op::Concat(62,61)),
            ],terminator:Terminator::Jump{target:next,args}};
            blocks.extend([upper_block,decode_block]);
        }
        root.validate().expect("typed metered observation");root
    }


    // B35a: separate learning and use across a real active-root switch.
    // Only a version-bound 5-byte report survives in owned ordinary storage.
    const EXPERIENCE_KEY:&str="/self/experience/b34m";
    fn experience_writer_root(save:bool)->Program{
        let mut root=metered_observation_root();
        let blocks=&mut root.functions[0].blocks;
        blocks.retain(|b|!b.id.starts_with("future_"));
        let i=|id,op|Instruction{id,op};
        let bl=blocks.iter_mut().find(|b|b.id=="sample_done").unwrap();
        bl.instructions.clear();
        if save{
            bl.instructions=vec![i(10,literal(EXPERIENCE_KEY.as_bytes())),i(11,Op::Concat(84,18)),i(12,Op::ConstU32(u32::MAX))];
            bl.terminator=Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"experience_saved".into(),next_args:vec![18]};
            blocks.push(Block{id:"experience_saved".into(),params:vec![Param{id:18,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                instructions:vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"done".into(),true_args:vec![18],if_false:"failed".into(),false_args:vec![]}});
        }else{bl.terminator=Terminator::Jump{target:"done".into(),args:vec![18]};}
        root.validate().expect("experience writer");root
    }

    fn experience_consumer_root()->Program{
        let mut root=measured_observation_root(Some(0));
        let blocks=&mut root.functions[0].blocks;
        blocks.retain(|b|b.id.starts_with("future_")||matches!(b.id.as_str(),"done"|"failed"));
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=10;}else{panic!("header");}
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let branch=|condition,yes:&str,ya,no:&str,na|Terminator::Branch{condition,if_true:yes.into(),true_args:ya,if_false:no.into(),false_args:na};
        let read=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:next.into(),next_args:args};
        blocks.extend([
            block("entry",vec![b(0)],vec![i(10,literal(EXPERIENCE_KEY.as_bytes()))],read("experience_reply",vec![])),
            block("experience_reply",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(15)),i(12,Op::EqU32(10,11))],
                branch(12,"experience_parse",vec![2],"experience_direct",vec![])),
            block("experience_parse",vec![b(2)],vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                branch(12,"experience_choice",vec![2],"experience_direct",vec![])),
            block("experience_choice",vec![b(2)],vec![i(10,Op::ConstU32(14)),i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(1)),i(13,Op::EqU32(11,12))],
                branch(13,"experience_bind",vec![2],"experience_direct",vec![])),
            block("experience_bind",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(84,Op::Slice(2,10,11)),
                i(12,Op::ConstU32(10)),i(13,Op::ConstU32(5)),i(18,Op::Slice(2,12,13)),i(14,literal(b"/sys/public-compose-version"))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![14],next:"experience_version".into(),next_args:vec![18,84]}),
            block("experience_version",vec![b(18),b(84),b(2)],vec![i(10,Op::EqBytes(84,2))],
                branch(10,"experience_cold",vec![18,84],"experience_direct",vec![])),
            block("experience_cold",vec![b(18),b(84)],vec![i(10,literal(b"/public/E001/compose"))],read("experience_cached",vec![18,84])),
            block("experience_cached",vec![b(18),b(84),b(2)],vec![i(95,Op::ConstU32(1)),i(90,Op::ConstU32(2))],
                jump("future_header",vec![18,84,2,95,90])),
            block("experience_direct",vec![],vec![i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),i(95,Op::ConstU32(0)),i(90,Op::ConstU32(2))],
                jump("future_header",vec![18,84,101,95,90]))
        ]);
        // VM starts at blocks[0], not at a block looked up by its name.
        let entry=blocks.iter().position(|b|b.id=="entry").expect("consumer entry");
        let entry=blocks.remove(entry);blocks.insert(0,entry);
        root.validate().expect("experience consumer");root
    }

    #[test]
    fn s29_experience_handoff_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        let consumer=experience_consumer_root();
        let consumer_hash=consumer.content_hash().unwrap();
        for rows in [16usize,64]{
            let bytes=(0..rows as u8).flat_map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).collect::<Vec<_>>();
            let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
                nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
            }).collect::<Vec<_>>();
            for save in [false,true]{
                let writer=experience_writer_root(save);let writer_hash=writer.content_hash().unwrap();
                let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                    vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),4300,8).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{writer_hash}"),writer.canonical_bytes()),
                    (format!("/self/versions/{consumer_hash}"),consumer.canonical_bytes()),("/self/active".into(),writer_hash.as_bytes().to_vec())]{
                    assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                while w.state.step<96{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut quota=12000-setup;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
                let mut paid=0usize;let mut source_at=vec![];let mut version_at=vec![];
                let mut saved=0usize;let mut restored=0usize;let mut sample_fees=[0u64;2];let mut report=vec![];
                let mut switch_fee=0u64;let mut phase0_fee=0u64;let mut gas_stop=false;
                for phase in 0..2{
                    if phase==1{
                        assert_eq!(paid,2);assert!(!gas_stop);
                        phase0_fee=fees;
                        let version=w.state.objects["/self/active"].version;
                        let action=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:consumer_hash.as_bytes().to_vec(),expected_version:Some(version)};
                        let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));assert_eq!(r.code,Code::Ok);
                        switch_fee=r.gas_charged+r.vm_gas_charged;fees+=switch_fee;
                        let debit=switch_fee.min(quota);quota-=debit;earned=earned.checked_sub(switch_fee-debit).unwrap();
                        let host=&w.state.organisms[&ORGANISM_ID];
                        assert!(host.vm_continuation.is_none()&&host.pending_feedback.is_none()&&host.last_return.is_none());
                        assert_eq!(host.active_program_hash.as_deref(),Some(consumer_hash.as_str()));
                    }
                    while w.state.step<400{
                        let k=w.state.step;if k==128{expired=quota;quota=0;}
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,4300-credit);
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(12000+credit,setup+fees+expired+quota+earned);
                        if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                        match &w.audit.last().unwrap().action{
                            Some(Action::Read{key,..}) if key==EXPERIENCE_KEY=>{
                                assert_eq!(phase,1);restored+=1;
                                if save{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,w.state.objects[EXPERIENCE_KEY].bytes);}
                                else{assert_eq!(r.code,Code::NotFound);assert!(r.payload.is_empty());}
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                                assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,bytes);source_at.push(paid);
                                if phase==0{assert_eq!(paid,0);sample_fees[0]+=fee;}
                            },
                            Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                                assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);
                                if phase==0&&paid==1{sample_fees[1]+=fee;}
                            },
                            Some(Action::Write{key,bytes:out,..}) if key==EXPERIENCE_KEY=>{
                                assert_eq!(phase,0);assert!(save);assert_eq!(paid,2);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                                let mut expected=vec![0];expected.extend(7u64.to_le_bytes());expected.extend(&report);
                                // report independently reconstructed immediately after payment 2
                                assert_eq!(out,&expected);assert_eq!(w.state.objects[EXPERIENCE_KEY].bytes,expected);saved+=1;
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..})=>{
                                assert_eq!(r.code,Code::Ok);let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                                receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                if phase==0{sample_fees[paid]+=fee;}
                                paid+=1;
                                if paid==2{
                                    assert!(sample_fees.iter().all(|&x|x<65536));
                                    report.extend((sample_fees[0] as u16).to_le_bytes());report.extend((sample_fees[1] as u16).to_le_bytes());
                                    report.push(u8::from(sample_fees[1]<=sample_fees[0]));
                                }
                            },
                            _=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);}
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    if phase==0{
                        assert!(!gas_stop);assert_eq!(paid,2);
                        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report.clone())));
                        assert_eq!(saved,usize::from(save));assert_eq!(w.state.objects.contains_key(EXPERIENCE_KEY),save);
                        assert!(w.state.step<128); // switch before quota expiry
                    }
                }
                assert!(!gas_stop);assert_eq!(paid,12);assert_eq!(credit,4300);assert_eq!(restored,1);
                let chosen=save&&report[4]==1;
                let mut expected_source=vec![0];let mut expected_version=vec![0,1];
                if chosen{expected_source.push(2);expected_version.push(2);expected_version.extend(2..tags.len());}
                else{expected_source.extend(2..tags.len());}
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(if chosen{report.clone()}else{vec![]})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_EXPERIENCE_HANDOFF rows={rows} save={save} report={report:?} paid={paid} saved={saved} restored={restored} chosen_cache={chosen} source_at={source_at:?} version_at={version_at:?} setup_A={setup} phase0_A={phase0_fee} switch_A={switch_fee} phase1_A={} full_A={} expired_A={expired} earned_A={earned} writer={writer_hash} consumer={consumer_hash} replay=true",fees-phase0_fee-switch_fee,setup+fees);
            }
        }
    }

    #[test]
    fn s29_experience_causality_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        let consumer=experience_consumer_root();
        let consumer_hash=consumer.content_hash().unwrap();
        for rows in [16usize,64]{
            let bytes=(0..rows as u8).flat_map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).collect::<Vec<_>>();
            for turnover in [false,true]{
            let mut changed=bytes.clone();
            for row in changed.chunks_exact_mut(32){for value in &mut row[3..]{*value^=0x5a;}}
            assert_ne!(bytes,changed);
            let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
                nonce:[(j+1) as u8;16],tag,version:if turnover&&j>=2{8}else{7},price:if j==0{1000}else{300}
            }).collect::<Vec<_>>();
            let mut sources=vec![TableSource{version:7,bytes:bytes.clone()}];
            if turnover{sources.push(TableSource{version:8,bytes:changed.clone()});}
            let mut comparison=[None;2];
            for quarantine in [false,true]{
                let writer=experience_writer_root(true);let writer_hash=writer.content_hash().unwrap();
                let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                    sources.clone(),demands.clone(),4300,8).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{writer_hash}"),writer.canonical_bytes()),
                    (format!("/self/versions/{consumer_hash}"),consumer.canonical_bytes()),("/self/active".into(),writer_hash.as_bytes().to_vec())]{
                    assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                while w.state.step<96{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut quota=12000-setup;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
                let mut paid=0usize;let mut source_at=vec![];let mut version_at=vec![];
                let mut saved=0usize;let mut restored=0usize;let mut sample_fees=[0u64;2];let mut report=vec![];
                let mut switch_fee=0u64;let mut phase0_fee=0u64;let mut gas_stop=false;
                for phase in 0..2{
                    if phase==1{
                        assert_eq!(paid,2);assert!(!gas_stop);
                        phase0_fee=fees;
                        // Controlled observer intervention: preserve bytes,
                        // owner, version and occupied storage, remove only
                        // the name through which the new root can read them.
                        if quarantine{
                            for world in [&mut w,&mut replay]{
                                let gas=world.state.nodes[&NodeId::A].gas_available;
                                let space=world.state.organisms[&ORGANISM_ID].storage_used;
                                let payer=world.state.table_escrow.as_ref().unwrap().remaining_a;
                                let obj=world.state.objects.remove(EXPERIENCE_KEY).expect("paid memory write");
                                assert_eq!(obj.owner,ORGANISM_ID);
                                assert!(world.state.objects.insert("/self/experiment-quarantined-experience".into(),obj).is_none());
                                world.state.version_ref_index=None;
                                assert_eq!(world.state.nodes[&NodeId::A].gas_available,gas);
                                assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                                assert_eq!(world.state.table_escrow.as_ref().unwrap().remaining_a,payer);
                            }
                        }
                        let version=w.state.objects["/self/active"].version;
                        let action=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:consumer_hash.as_bytes().to_vec(),expected_version:Some(version)};
                        let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));assert_eq!(r.code,Code::Ok);
                        switch_fee=r.gas_charged+r.vm_gas_charged;fees+=switch_fee;
                        let debit=switch_fee.min(quota);quota-=debit;earned=earned.checked_sub(switch_fee-debit).unwrap();
                        let host=&w.state.organisms[&ORGANISM_ID];
                        assert!(host.vm_continuation.is_none()&&host.pending_feedback.is_none()&&host.last_return.is_none());
                        assert_eq!(host.active_program_hash.as_deref(),Some(consumer_hash.as_str()));
                    }
                    while w.state.step<400{
                        let k=w.state.step;if k==128{expired=quota;quota=0;}
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,4300-credit);
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(12000+credit,setup+fees+expired+quota+earned);
                        if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                        match &w.audit.last().unwrap().action{
                            Some(Action::Read{key,..}) if key==EXPERIENCE_KEY=>{
                                assert_eq!(phase,1);restored+=1;
                                if !quarantine{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,w.state.objects[EXPERIENCE_KEY].bytes);}
                                else{assert_eq!(r.code,Code::NotFound);assert!(r.payload.is_empty());}
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                                assert_eq!(r.code,Code::Ok);assert_eq!(&r.payload,if turnover&&paid>=2{&changed}else{&bytes});source_at.push(paid);
                                if phase==0{assert_eq!(paid,0);sample_fees[0]+=fee;}
                            },
                            Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                                assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,(if turnover&&paid>=2{8u64}else{7u64}).to_le_bytes());version_at.push(paid);
                                if phase==0&&paid==1{sample_fees[1]+=fee;}
                            },
                            Some(Action::Write{key,bytes:out,..}) if key==EXPERIENCE_KEY=>{
                                assert_eq!(phase,0);assert_eq!(paid,2);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                                let mut expected=vec![0];expected.extend(7u64.to_le_bytes());expected.extend(&report);
                                // report independently reconstructed immediately after payment 2
                                assert_eq!(out,&expected);assert_eq!(w.state.objects[EXPERIENCE_KEY].bytes,expected);saved+=1;
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..})=>{
                                assert_eq!(r.code,Code::Ok);let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                                let current=if turnover&&paid>=2{&changed}else{&bytes};
                                receipt.extend(&current.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                if phase==0{sample_fees[paid]+=fee;}
                                paid+=1;
                                if paid==2{
                                    assert!(sample_fees.iter().all(|&x|x<65536));
                                    report.extend((sample_fees[0] as u16).to_le_bytes());report.extend((sample_fees[1] as u16).to_le_bytes());
                                    report.push(u8::from(sample_fees[1]<=sample_fees[0]));
                                }
                            },
                            _=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);}
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    if phase==0{
                        assert!(!gas_stop);assert_eq!(paid,2);
                        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report.clone())));
                        assert_eq!(saved,1);assert!(w.state.objects.contains_key(EXPERIENCE_KEY));
                        assert!(w.state.step<128); // switch before quota expiry
                    }
                }
                assert!(!gas_stop);assert_eq!(paid,12);assert_eq!(credit,4300);assert_eq!(restored,1);
                let chosen=!quarantine&&!turnover&&report[4]==1;
                let mut expected_source=vec![0];let mut expected_version=vec![0,1];
                if chosen{expected_source.push(2);expected_version.push(2);expected_version.extend(2..tags.len());}
                else{expected_source.extend(2..tags.len());if !quarantine&&report[4]==1{expected_version.push(2);}}
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(if chosen{report.clone()}else{vec![]})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                comparison[usize::from(quarantine)]=Some((setup,phase0_fee,switch_fee,fees-phase0_fee-switch_fee,setup+fees));
                println!("S29_EXPERIENCE_CAUSALITY rows={rows} turnover={turnover} quarantine={quarantine} report={report:?} paid={paid} saved={saved} restored={restored} chosen_cache={chosen} source_at={source_at:?} version_at={version_at:?} setup_A={setup} phase0_A={phase0_fee} switch_A={switch_fee} phase1_A={} full_A={} expired_A={expired} earned_A={earned} writer={writer_hash} consumer={consumer_hash} replay=true",fees-phase0_fee-switch_fee,setup+fees);
            }
            let [kept,hidden]=comparison.map(|v|v.expect("complete matched pair"));
            assert_eq!((kept.0,kept.1,kept.2),(hidden.0,hidden.1,hidden.2));
            println!("S29_EXPERIENCE_CAUSALITY_PAIR rows={rows} turnover={turnover} kept_A={} hidden_A={} delta_A={} equal_pre_switch=true",kept.4,hidden.4,hidden.4 as i64-kept.4 as i64);
            }
        }
    }


    // B35c: actual stale detection followed by two new paid measurements.
    // CAS=0 is an explicit one-refresh bound of this diagnostic, not a
    // general object-version discovery or indefinite learning algorithm.
    fn experience_refresh_root()->Program{
        let mut root=experience_writer_root(true);
        let blocks=&mut root.functions[0].blocks;
        blocks.iter_mut().find(|b|b.id=="entry").unwrap().id="refresh_measure".into();
        let save=blocks.iter_mut().find(|b|b.id=="sample_done").unwrap();
        assert_eq!(save.instructions[2].op,Op::ConstU32(u32::MAX));
        save.instructions[2].op=Op::ConstU32(0);
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        blocks.insert(0,block("entry",vec![b(0)],vec![i(10,literal(EXPERIENCE_KEY.as_bytes()))],
            Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"refresh_old".into(),next_args:vec![]}));
        blocks.extend([
            block("refresh_old",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(15)),i(12,Op::EqU32(10,11))],
                guard(12,"refresh_parse",vec![2])),
            block("refresh_parse",vec![b(2)],vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"refresh_bind",vec![2])),
            block("refresh_bind",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(84,Op::Slice(2,10,11)),
                i(12,literal(b"/sys/public-compose-version"))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![12],next:"refresh_current".into(),next_args:vec![84]}),
            block("refresh_current",vec![b(84),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                guard(12,"refresh_compare",vec![84,2])),
            block("refresh_compare",vec![b(84),b(2)],vec![i(10,Op::EqBytes(84,2)),i(11,literal(b""))],
                Terminator::Branch{condition:10,if_true:"failed".into(),true_args:vec![],
                    if_false:"refresh_measure".into(),false_args:vec![11]})
        ]);
        root.validate().expect("refresh root");root
    }

    #[test]
    fn s29_experience_refresh_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        let first=experience_writer_root(true);let first_hash=first.content_hash().unwrap();
        let refresh=experience_refresh_root();let refresh_hash=refresh.content_hash().unwrap();
        let mut consumer=experience_consumer_root();
        let header=consumer.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=8;}else{panic!("consumer header");}
        let consumer_hash=consumer.content_hash().unwrap();
        let table=|rows:usize,g:u8|(0..rows as u8).map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,g,tag,91])[..29]);row
        }).flatten().collect::<Vec<u8>>();
        for (old_rows,new_rows) in [(16usize,64usize),(64,16)]{
            let old=table(old_rows,0);let new=table(new_rows,1);
            let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
                nonce:[(j+1) as u8;16],tag,version:if j<2{7}else{8},price:if j==0{1000}else{300}
            }).collect::<Vec<_>>();
            let mut comparison=[None;2];
            for stale_control in [false,true]{
                let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                    vec![TableSource{version:7,bytes:old.clone()},TableSource{version:8,bytes:new.clone()}],demands.clone(),4300,8).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{first_hash}"),first.canonical_bytes()),
                    (format!("/self/versions/{refresh_hash}"),refresh.canonical_bytes()),
                    (format!("/self/versions/{consumer_hash}"),consumer.canonical_bytes()),
                    ("/self/active".into(),first_hash.as_bytes().to_vec())]{
                    assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                while w.state.step<96{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut quota=12000-setup;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
                let mut paid=0usize;let mut source_at=vec![];let mut version_at=vec![];let mut experience_reads=vec![];
                let mut samples=[[0u64;2];2];let mut reports=[vec![],vec![]];let mut old_record=vec![];
                let mut saved=0usize;let mut phase_fees=[0u64;3];let mut switch_fees=[0u64;2];let mut gas_stop=false;
                for phase in 0..3{
                    let start=fees;
                    if phase>0{
                        assert_eq!(paid,phase*2);
                        if phase==2&&stale_control{
                            // Same bytes length, object version, ownership and
                            // resource state. Only content replaced by the
                            // genuinely observed previous report as intervention.
                            for world in [&mut w,&mut replay]{
                                let gas=world.state.nodes[&NodeId::A].gas_available;
                                let space=world.state.organisms[&ORGANISM_ID].storage_used;
                                let obj=world.state.objects.get_mut(EXPERIENCE_KEY).unwrap();
                                assert_eq!(obj.version,1);assert_eq!(obj.bytes.len(),old_record.len());
                                assert_ne!(obj.bytes,old_record);obj.bytes=old_record.clone();
                                world.state.version_ref_index=None;
                                assert_eq!(world.state.nodes[&NodeId::A].gas_available,gas);
                                assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                            }
                        }
                        let hash=if phase==1{&refresh_hash}else{&consumer_hash};
                        let version=w.state.objects["/self/active"].version;
                        let action=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:hash.as_bytes().to_vec(),expected_version:Some(version)};
                        // Account for epoch expiry even on a switch tick.
                        if w.state.step==128{expired=quota;quota=0;}
                        let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));assert_eq!(r.code,Code::Ok);
                        let fee=r.gas_charged+r.vm_gas_charged;switch_fees[phase-1]=fee;fees+=fee;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap();
                        let host=&w.state.organisms[&ORGANISM_ID];
                        assert!(host.vm_continuation.is_none()&&host.pending_feedback.is_none()&&host.last_return.is_none());
                        assert_eq!(host.active_program_hash.as_deref(),Some(hash.as_str()));
                    }
                    while w.state.step<400{
                        let k=w.state.step;if k==128{expired=quota;quota=0;}
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,4300-credit);
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(12000+credit,setup+fees+expired+quota+earned);
                        if r.code==Code::Gas{gas_stop=true;break;}
                        assert_eq!(r.code,Code::Ok,"phase={phase} paid={paid}");
                        match &w.audit.last().unwrap().action{
                            Some(Action::Read{key,..}) if key==EXPERIENCE_KEY=>{
                                experience_reads.push(paid);assert_eq!(r.payload,w.state.objects[EXPERIENCE_KEY].bytes);
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                                assert_eq!(&r.payload,if paid<2{&old}else{&new});source_at.push(paid);
                                if phase<2{assert_eq!(paid,phase*2);samples[phase][0]+=fee;}
                            },
                            Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                                assert_eq!(r.payload,(if paid<2{7u64}else{8u64}).to_le_bytes());version_at.push(paid);
                                if phase<2&&paid==phase*2+1{samples[phase][1]+=fee;}
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..}) if key==EXPERIENCE_KEY=>{
                                assert!(phase<2);assert_eq!(paid,(phase+1)*2);assert_eq!(r.a_credited,0);
                                assert_eq!(*expected_version,if phase==0{None}else{Some(0)});
                                let mut expected=vec![0];expected.extend((7+phase as u64).to_le_bytes());expected.extend(&reports[phase]);
                                assert_eq!(out,&expected);let obj=&w.state.objects[EXPERIENCE_KEY];
                                assert_eq!(obj.bytes,expected);assert_eq!(obj.version,phase as u64);
                                if phase==0{old_record=expected;}saved+=1;
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..})=>{
                                let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                                let current=if paid<2{&old}else{&new};
                                receipt.extend(&current.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                if phase<2{samples[phase][paid-phase*2]+=fee;}
                                paid+=1;
                                if phase<2&&paid==(phase+1)*2{
                                    let [d,h]=samples[phase];assert!(d<65536&&h<65536);
                                    reports[phase].extend((d as u16).to_le_bytes());reports[phase].extend((h as u16).to_le_bytes());
                                    reports[phase].push(u8::from(h<=d));
                                }
                            },
                            _=>assert_eq!(r.a_credited,0)
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    phase_fees[phase]=fees-start;
                    assert!(!gas_stop);
                    if phase<2{
                        assert_eq!(paid,(phase+1)*2);assert_eq!(saved,phase+1);
                        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(reports[phase].clone())));
                    }
                }
                assert_eq!(paid,12);assert_eq!(credit,4300);assert_eq!(saved,2);assert_eq!(experience_reads,vec![2,4]);
                let chosen=!stale_control&&reports[1][4]==1;
                let mut expected_source=vec![0,2];let mut expected_version=vec![0,1,2,2,3];
                if chosen{expected_source.push(4);expected_version.push(4);expected_version.extend(4..tags.len());}
                else{expected_source.extend(4..tags.len());if (if stale_control{reports[0][4]}else{reports[1][4]})==1{expected_version.push(4);}}
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(if chosen{reports[1].clone()}else{vec![]})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                comparison[usize::from(stale_control)]=Some((setup,phase_fees[0],phase_fees[1],setup+fees));
                println!("S29_EXPERIENCE_REFRESH old_rows={old_rows} new_rows={new_rows} stale_control={stale_control} reports={reports:?} paid={paid} chosen_cache={chosen} source_at={source_at:?} version_at={version_at:?} setup_A={setup} phase_A={phase_fees:?} switch_A={switch_fees:?} full_A={} expired_A={expired} earned_A={earned} replay=true",setup+fees);
            }
            let [fresh,stale]=comparison.map(|v|v.expect("complete pair"));
            assert_eq!((fresh.0,fresh.1,fresh.2),(stale.0,stale.1,stale.2));
            println!("S29_EXPERIENCE_REFRESH_PAIR old_rows={old_rows} new_rows={new_rows} fresh_A={} stale_A={} delta_A={}",fresh.3,stale.3,stale.3 as i64-fresh.3 as i64);
        }
    }



    // B35e: a strategy observation is not a cached answer. Retain the
    // old report unchanged, bind newly read data to the actual current
    // version, and never claim the old measured fees are current.
    fn experience_transfer_root()->Program{
        let mut root=experience_consumer_root();
        let blocks=&mut root.functions[0].blocks;
        let bl=blocks.iter_mut().find(|b|b.id=="experience_version").unwrap();
        bl.instructions=vec![
            Instruction{id:10,op:Op::Len(2)},Instruction{id:11,op:Op::ConstU32(9)},
            Instruction{id:12,op:Op::EqU32(10,11)}];
        bl.terminator=Terminator::Branch{condition:12,if_true:"transfer_status".into(),true_args:vec![18,2],
            if_false:"experience_direct".into(),false_args:vec![]};
        blocks.push(Block{id:"transfer_status".into(),params:vec![Param{id:18,ty:Type::Bytes},Param{id:84,ty:Type::Bytes}],
            instructions:vec![Instruction{id:10,op:Op::ConstU32(0)},Instruction{id:11,op:Op::ByteAt(84,10)},
                Instruction{id:12,op:Op::EqU32(10,11)}],
            terminator:Terminator::Branch{condition:12,if_true:"experience_cold".into(),true_args:vec![18,84],
                if_false:"experience_direct".into(),false_args:vec![]}});
        root.validate().expect("strategy transfer");root
    }

    #[test]
    fn s29_experience_refresh_payback_native(){experience_payback_matrix(false);}
