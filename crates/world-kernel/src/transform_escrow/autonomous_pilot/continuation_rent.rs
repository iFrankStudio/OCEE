
    #[test]
    fn s29_continuation_carry_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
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
                    // At the exact same settled prefix, retain or clear
                    // continuation and pending receipt. Neither arm is
                    // allowed to undo the already committed payment.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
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
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_CONTINUATION_CARRY clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_continuation_footprint_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    }
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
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
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_CONTINUATION_FOOTPRINT idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_idle_residency_rent_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        for mode in [2u32,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_rented_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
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
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if clear{assert_eq!(rent_paid,0);}
            println!("S29_IDLE_RENT rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_compact_awaiting_rent_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        let mut reference=None::<Vec<(Option<Action>,ActionResult)>>;
        for mode in [2u32,4,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical ordered root across all three representations.
            let ordered=true;let clear=mode==3;let compact=mode==4;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=if compact{World::with_compacted_rented_table_escrow(cfg,sources,demands,endowment,rate)}
                else{World::with_rented_table_escrow(cfg,sources,demands,endowment,rate)}.unwrap();
            let mut active_trace=Vec::<(Option<Action>,ActionResult)>::new();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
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
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    active_trace.push((action.clone(),r.clone()));
                    if compact{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                            assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        }
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if clear{assert_eq!(rent_paid,0);}
            let mut matched=0usize;
            if mode==2{reference=Some(active_trace.clone());}
            if compact{
                let baseline=reference.as_ref().unwrap();
                matched=baseline.len().min(active_trace.len());
                assert_eq!(&baseline[..matched],&active_trace[..matched]);
                assert!(matched>0);
            }
            println!("S29_COMPACT_AWAITING compact={compact} matched_active={matched} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_return_release_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        for mode in [0u32,1]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let ordered=true;let release=mode==1;
            let mut p=volatile_table_root(rows,None);
            if release{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
                p.validate().unwrap();
            }
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_reentrant_rented_table_escrow(cfg,sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // No intervention in organism state: both arms pause
                    // scheduling, release arm has itself returned.
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if release{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert_eq!(h.last_return,Some(Value::U32(6)));
                    }else{
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));
                        if release{assert_eq!(logical,4);}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;let mut returned=false;
                for _ in 0..32{
                    if slot==6*(phase+1)&&(!release||returned){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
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
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                        assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        assert!(h.last_return.is_none());
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>{
                            assert!(release&&slot==6*(phase+1)&&!returned&&!read);
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32(6)));
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            returned=true;returns+=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||release||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                if release{
                    assert!(returned);assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                    assert_eq!(paused_payload[phase],4);
                }else{
                    assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                    assert!(h.pending_feedback.is_some());
                    assert!(paused_payload[phase]>=rows as u64*32);
                }
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if !failed{assert_eq!(returns,if release{4}else{0});}
            println!("S29_RETURN_RELEASE release={release} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }
