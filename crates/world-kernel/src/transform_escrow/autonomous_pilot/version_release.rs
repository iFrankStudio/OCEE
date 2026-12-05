
    // Six-result decision opportunity, independent of source generation.
    // All policies share the same sensor/branch graph and ordinary VM calls.
    fn version_release_root(rows:u32,policy:u32)->Program{
        assert!(policy<=2);
        let mut p=volatile_table_root(rows,None);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="advance").unwrap();
        b.instructions.extend([i(12,Op::ConstU32(6)),i(13,Op::Mod(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))]);
        b.terminator=Terminator::Branch{condition:15,if_true:"release_probe".into(),true_args:vec![93,91,11],if_false:"header".into(),false_args:vec![93,91,11]};
        f.blocks.extend([
            Block{id:"release_probe".into(),params:ctx.clone(),instructions:vec![i(10,literal(TABLE_VERSION.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"release_decide".into(),next_args:vec![93,91,90]}},
            Block{id:"release_decide".into(),params:fb.clone(),instructions:vec![i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"release_fresh".into(),true_args:vec![93,91,90],if_false:"release_stale".into(),false_args:vec![93,91,90]}},
            Block{id:"release_fresh".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"release_return".into(),true_args:vec![90],if_false:"release_pause".into(),false_args:vec![93,91,90]}},
            Block{id:"release_stale".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"release_pause".into(),true_args:vec![93,91,90],if_false:"release_return".into(),false_args:vec![90]}},
            Block{id:"release_return".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],terminator:Terminator::Return{value:90}},
            // A second ordinary paid read provides a schedulable yield after
            // the decision. Its response is NOT used as future knowledge.
            Block{id:"release_pause".into(),params:ctx,instructions:vec![i(10,literal(TABLE_VERSION.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"release_resume".into(),next_args:vec![93,91,90]}},
            Block{id:"release_resume".into(),params:fb,instructions:vec![],terminator:Terminator::Jump{target:"header".into(),args:vec![93,91,90]}}
        ]);
        p.validate().expect("version-conditioned release");p
    }

    #[test]
    fn s29_version_release_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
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
            let ordered=true;
            let p=version_release_root(rows,mode);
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
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];
            let mut released=[0u32;4];let mut probes=[0u32;4];let mut stale=[0u32;4];let mut pause_reads=[0u32;4];let mut last_release_slot=0usize;let mut failed_fee=0u64;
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
                    if released[phase-1]==1{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert!(matches!(h.last_return,Some(Value::U32(_))));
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
                        if released[phase-1]==1{assert_eq!(logical,4);}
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
                let mut read=false;let mut decided=false;
                let next_g=generation((6*(phase+1)).min(23));
                let changed=next_g!=generation(6*phase);
                let expect_release=mode==1||(mode==2&&changed);
                for _ in 0..34{
                    if slot==6*(phase+1)&&decided{break;}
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
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                            if slot==6*(phase+1){
                                assert_eq!(r.payload,(7+next_g).to_le_bytes());
                                let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                                if next=="release_decide"{
                                    assert_eq!(probes[phase],0);probes[phase]=1;stale[phase]=u32::from(changed);
                                }else{
                                    assert_eq!(next,"release_resume");assert_eq!(probes[phase],1);assert!(!expect_release);
                                    assert_eq!(pause_reads[phase],0);pause_reads[phase]=1;decided=true;
                                }
                            }else{
                                assert_eq!(slot,6*phase+version_reads[phase] as usize);
                                assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());version_reads[phase]+=1;
                            }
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
                            assert!(expect_release&&slot==6*(phase+1)&&!decided&&!read);assert_eq!(probes[phase],1);
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32((slot-last_release_slot) as u32)));last_release_slot=slot;
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            decided=true;returns+=1;released[phase]=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||released[phase-1]==1||generation(6*(phase-1))!=generation(6*phase)));
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(decided);assert_eq!(probes[phase],1);assert_eq!(released[phase],u32::from(expect_release));
                assert_eq!(pause_reads[phase],u32::from(!expect_release));
                if expect_release{
                    assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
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
            assert_eq!(returns,released.iter().sum::<u32>());
            println!("S29_VERSION_RELEASE released={} probes={} stale={} pause_reads={} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(released),csv32(probes),csv32(stale),csv32(pause_reads),csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_shifted_release_native(){
        for rows in [16u32,64]{
        for tape in ["PAIRS","EARLY","LATE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [200u64]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"PAIRS"=>u64::from(slot>=12),"EARLY"=>u64::from(slot>=5)+u64::from(slot>=17),_=>u64::from(slot>=7)+u64::from(slot>=19)};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let ordered=true;
            let mut p=if mode==2{version_release_root(rows,2)}else{volatile_table_root(rows,None)};
            if mode==1{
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
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];
            let mut released=[0u32;4];let mut probes=[0u32;4];let mut stale=[0u32;4];let mut pause_reads=[0u32;4];let mut last_release_slot=0usize;let mut failed_fee=0u64;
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
                    if released[phase-1]==1{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert!(matches!(h.last_return,Some(Value::U32(_))));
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
                        if released[phase-1]==1{assert_eq!(logical,4);}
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
                let mut read=false;let mut decided=false;
                let next_g=generation((6*(phase+1)).min(23));
                let changed=next_g!=generation(6*(phase+1)-1);
                let expect_release=mode==1||(mode==2&&changed);
                for _ in 0..34{
                    if slot==6*(phase+1)&&(mode==0||decided){break;}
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
                    let g=generation(slot.min(23));let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                        assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        assert!(h.last_return.is_none());
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                            if slot==6*(phase+1){
                                assert_eq!(mode,2);assert_eq!(r.payload,(7+next_g).to_le_bytes());
                                let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                                if next=="release_decide"{
                                    assert_eq!(probes[phase],0);probes[phase]=1;stale[phase]=u32::from(changed);
                                }else{
                                    assert_eq!(next,"release_resume");assert_eq!(probes[phase],1);assert!(!expect_release);
                                    assert_eq!(pause_reads[phase],0);pause_reads[phase]=1;decided=true;
                                }
                            }else{
                                assert_eq!(slot,6*phase+version_reads[phase] as usize);
                                assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());version_reads[phase]+=1;
                            }
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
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
                            assert!(expect_release&&slot==6*(phase+1)&&!decided&&!read);assert_eq!(probes[phase],u32::from(mode==2));
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32((slot-last_release_slot) as u32)));last_release_slot=slot;
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            decided=true;returns+=1;released[phase]=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                let first=6*phase;
                let expected_sources=u32::from(phase==0||released[phase-1]==1||generation(first-1)!=generation(first))
                    +(first+1..first+6).filter(|&j|generation(j-1)!=generation(j)).count() as u32;
                assert_eq!(sources_read[phase],expected_sources);
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(mode==0||decided);assert_eq!(probes[phase],u32::from(mode==2));assert_eq!(released[phase],u32::from(expect_release));
                assert_eq!(pause_reads[phase],u32::from(mode==2&&!expect_release));
                if expect_release{
                    assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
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
            assert_eq!(returns,released.iter().sum::<u32>());
            println!("S29_SHIFTED_RELEASE released={} probes={} stale={} pause_reads={} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(released),csv32(probes),csv32(stale),csv32(pause_reads),csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    // Paid contemporaneous version observation, not a future-use oracle.
    // All policy arms share the same graph; only the policy literal differs.
    fn version_conditioned_checkpoint_root(rows:u32,policy:u32)->Program{
        assert!(policy<=2);
        let mut p=deferred_table_checkpoint_root(rows,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="checkpoint_save_gate").unwrap();
        b.instructions=vec![i(10,literal(TABLE_VERSION.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"checkpoint_current".into(),next_args:vec![93,91,90]};
        f.blocks.extend([
            Block{id:"checkpoint_current".into(),params:fb,instructions:vec![
                i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"checkpoint_match".into(),true_args:vec![93,91,90],
                    if_false:"checkpoint_stale".into(),false_args:vec![93,91,90]}},
            Block{id:"checkpoint_match".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_return".into(),true_args:vec![90],
                    if_false:"checkpoint_save".into(),false_args:vec![93,91,90]}},
            Block{id:"checkpoint_stale".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_save".into(),true_args:vec![93,91,90],
                    if_false:"checkpoint_return".into(),false_args:vec![90]}}
        ]);
        p.validate().expect("current-version checkpoint policy");p
    }

    #[test]
    fn s29_version_conditioned_checkpoint_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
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
            let mut p=if mode==0{volatile_table_root(rows,None)}else{version_conditioned_checkpoint_root(rows,mode-1)};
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
            let mut built=std::collections::BTreeSet::new();let mut save_observations=[0u32;4];let mut stale_observations=[0u32;4];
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
                let expect_hit=mode>=2&&built.contains(&generation(6*phase));
                let current_at_end=generation((6*(phase+1)).min(23));
                let stale_at_end=current_at_end!=generation(6*phase);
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
                            if slot==6*(phase+1){
                                assert_ne!(mode,0);assert_eq!(r.payload,(7+current_at_end).to_le_bytes());
                                save_observations[phase]+=1;stale_observations[phase]+=u32::from(stale_at_end);
                            }else{assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());}
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode>=2);assert!(mode==2||!stale_at_end);assert_eq!(save_observations[phase],1);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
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
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(save_observations[phase],u32::from(mode!=0&&!expect_hit));
                assert_eq!(stale_observations[phase],u32::from(mode!=0&&!expect_hit&&stale_at_end));
                assert_eq!(writes[phase],u32::from(!expect_hit&&(mode==2||(mode==3&&!stale_at_end))));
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
            println!("S29_VERSION_CHECKPOINT save_observations={} stale_observations={} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(save_observations),csv32(stale_observations),csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_table_asset_causality_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS"]{
        for grant in [1500u64,12000]{
        for price in [200u64]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|{
                let mut input=b"OCEE-S29-B8-value".to_vec();input.extend_from_slice(&g.to_le_bytes());input.push(tag);
                Sha256::digest(&input)[..29].to_vec()
            };
            let table=|g:u64,ordered:bool|{
                let mut tags=(0..rows as u8).collect::<Vec<_>>();
                if !ordered{tags.sort_by_key(|&tag|{
                    let mut input=b"OCEE-S29-B8-order".to_vec();input.extend_from_slice(&g.to_le_bytes());input.push(tag);
                    let digest:[u8;32]=Sha256::digest(&input).into();digest
                });}
                tags.into_iter().flat_map(|tag|{
                    let mut v=vec![tag,0,29];v.extend(value(tag,g));v
                }).collect::<Vec<_>>()
            };
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*11+9)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode>=2)};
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
            let mut built=std::collections::BTreeSet::new();let mut moved_bytes=0usize;
            const QUARANTINE:&str="/self/experiment-quarantined-artifact";
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    boundaries[phase-1]=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Same ephemeral loss in all arms. In mode3 only,
                    // move the first saved object to an unreferenced owned
                    // key, preserving every byte and storage occupation.
                    if mode==3&&phase==1{
                        let g=generation(0);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                        let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                        let mut expected=binding;expected.extend(table(g,true));
                        for world in [&mut w,&mut replay]{
                            let before=world.state.nodes[&NodeId::A].gas_available;
                            let space=world.state.organisms[&ORGANISM_ID].storage_used;
                            let payer=world.state.table_escrow.as_ref().unwrap().remaining_a;
                            let obj=world.state.objects.remove(&k).expect("successful phase0 save");
                            assert_eq!(obj.bytes,expected);assert_eq!(obj.owner,ORGANISM_ID);
                            assert!(world.state.objects.insert(QUARANTINE.into(),obj).is_none());
                            world.state.version_ref_index=None;
                            assert_eq!(world.state.nodes[&NodeId::A].gas_available,before);
                            assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                            assert_eq!(world.state.table_escrow.as_ref().unwrap().remaining_a,payer);
                        }
                        moved_bytes=expected.len();assert!(built.remove(&g));
                        assert_eq!(w.snapshot_json(),replay.snapshot_json());
                    }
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
                            assert!(mode>=2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*11+9)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*11+9)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode>=2&&!(mode==3&&phase==1)&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode>=2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*11+9)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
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
            if moved_bytes>0{
                assert_eq!(mode,3);let mut v=vec![0];v.extend_from_slice(&7u64.to_le_bytes());v.extend(table(0,true));
                assert_eq!(w.state.objects[QUARANTINE].bytes,v);assert_eq!(moved_bytes,v.len());
            }else{assert!(!w.state.objects.contains_key(QUARANTINE));}
            let occupied=w.state.objects.values().filter(|o|o.owner==ORGANISM_ID).map(|o|o.bytes.len() as u64).sum::<u64>();
            assert_eq!(occupied,w.state.organisms[&ORGANISM_ID].storage_used);
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            println!("S29_ASSET_CAUSALITY moved_B={moved_bytes} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }
