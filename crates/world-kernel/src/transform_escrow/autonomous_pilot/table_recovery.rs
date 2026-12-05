
    #[test]
    fn s29_repeated_table_recovery_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    boundaries[phase-1]=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode==2&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode==2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            println!("S29_REPEATED_RECOVERY mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_earned_only_table_epochs_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    }
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode==2&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode==2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_EARNED_EPOCHS expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }
