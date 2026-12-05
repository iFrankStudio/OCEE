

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
