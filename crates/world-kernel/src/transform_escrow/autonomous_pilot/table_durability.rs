
    #[test]
    fn s29_table_durability_ablation_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in [0u32,5,6,7]{
                let p=match mode{0=>refreshing_table_root(0,rows,queries),5=>volatile_table_root(rows,None),6=>volatile_table_root(rows,Some(24)),7=>volatile_table_root(rows,Some(4)),_=>unreachable!()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                
                let mut first_ordered=None;let mut first_ordered_paid=0u64;
                let mut boundary_balance=None;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let ordered=mode==5||(mode==7&&slot>=4);
                    let retained=table(g,ordered);
                    
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile arm wrote artifact"),
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile arm read artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                            if ordered&&first_ordered.is_none(){first_ordered=Some(slot);first_ordered_paid=credit;}
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot==4{boundary_balance=Some(w.state.nodes[&NodeId::A].gas_available);}
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    if mode==5{assert_eq!(first_ordered,Some(0));}else if mode==7{assert_eq!(first_ordered,Some(4));}else{assert_eq!(first_ordered,None);}
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    assert!(!w.state.objects.contains_key(&key_for(&binding)));
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                if mode==7&&first_ordered.is_some(){assert_eq!(first_ordered,Some(4));assert_eq!(first_ordered_paid,4*price);}
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_VOLATILE_TABLE first_ordered={first_ordered:?} prior_credit_A={first_ordered_paid} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Build a compact tag -> physical row index from actual source bytes.
    // Source remains in continuation; only the version-bound index is durable.
    fn compact_table_index_root(rows:u32,durable:bool)->Program{
        let mut p=refreshing_table_root(2,rows,24);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut loop_ctx=ctx.clone();loop_ctx.extend([Param{id:94,ty:Type::Bytes},Param{id:95,ty:Type::U32}]);
        let mut idx_ctx=ctx.clone();idx_ctx.push(Param{id:94,ty:Type::Bytes});
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
        b.instructions.truncate(3);
        b.instructions.extend([i(94,literal(&vec![0;rows as usize])),i(95,Op::ConstU32(0))]);
        b.terminator=Terminator::Jump{target:"index_loop".into(),args:vec![93,12,90,94,95]};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"artifact_written"|"artifact_read"|"artifact_shape"|"artifact_binding"|"artifact_load"));
        f.blocks.extend([
            Block{id:"index_loop".into(),params:loop_ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatScoped{limit:rows,aggregate_limit:rows*6,scope:90,body:"index_row".into(),body_args:vec![93,91,90,94,95],done:"index_done".into(),done_args:vec![93,91,90,94]}},
            Block{id:"index_row".into(),params:loop_ctx,instructions:vec![
                i(10,Op::Add(95,95)),i(11,Op::Add(10,10)),i(12,Op::Add(11,11)),i(13,Op::Add(12,12)),i(14,Op::Add(13,13)),
                i(15,Op::ByteAt(91,14)),i(16,Op::ReplaceByte(94,15,95)),i(17,Op::ConstU32(1)),i(18,Op::Add(95,17))],
                terminator:Terminator::Jump{target:"index_loop".into(),args:vec![93,91,90,16,18]}},
            Block{id:"index_done".into(),params:idx_ctx.clone(),instructions:if durable{vec![
                i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21)),i(23,Op::Concat(93,94)),i(24,Op::ConstU32(u32::MAX))
            ]}else{vec![i(25,Op::Concat(91,94))]},
                terminator:if durable{Terminator::Yield{call:WorldCall::Write,args:vec![22,23,24],next:"index_written".into(),next_args:vec![93,91,90]}}
                else{Terminator::Jump{target:"read_query".into(),args:vec![93,25,90]}}}
        ]);
        if durable{
            f.blocks.extend([
                Block{id:"index_written".into(),params:fb.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"index_read".into(),true_args:vec![93,91,90],if_false:"end".into(),false_args:vec![93,91,90]}},
                Block{id:"index_read".into(),params:ctx.clone(),instructions:vec![i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"index_shape".into(),next_args:vec![93,91,90]}},
                Block{id:"index_shape".into(),params:fb.clone(),instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(rows+10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"index_binding".into(),true_args:vec![93,91,90,2],if_false:"end".into(),false_args:vec![93,91,90]}},
                Block{id:"index_binding".into(),params:fb.clone(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93)),i(14,Op::ConstU32(10)),i(15,Op::ConstU32(rows)),i(16,Op::Slice(2,14,15)),i(17,Op::Concat(91,16))],
                    terminator:Terminator::Branch{condition:13,if_true:"read_query".into(),true_args:vec![93,17,90],if_false:"end".into(),false_args:vec![93,91,90]}}
            ]);
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        b.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),i(20,Op::ConstU32(rows*32)),i(21,Op::Add(20,11)),i(22,Op::ByteAt(91,21)),
            i(12,Op::Add(22,22)),i(13,Op::Add(12,12)),i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),i(16,Op::Add(15,15)),i(17,Op::ConstU32(3)),i(18,Op::Add(16,17)),i(19,Op::ConstU32(29)),i(42,Op::Slice(91,18,19))];
        p.validate().expect("compact physical row index");p
    }

    #[test]
    fn s29_compact_table_index_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in [0u32,5,8,9]{
                let p=match mode{0=>refreshing_table_root(0,rows,queries),5=>volatile_table_root(rows,None),8=>compact_table_index_root(rows,false),9=>compact_table_index_root(rows,true),_=>unreachable!()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                
                let mut first_ordered=None;let mut first_ordered_paid=0u64;let mut built=std::collections::BTreeSet::new();let mut loaded=std::collections::BTreeSet::new();let mut index_fees=0u64;
                let mut boundary_balance=None;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let ordered=mode!=0;
                    let raw_table=table(g,false);
                    let mut index=vec![0;rows as usize];for (physical,rec) in raw_table.chunks_exact(32).enumerate(){index[rec[0] as usize]=physical as u8;}
                    let mut retained=table(g,mode==5);if mode>=8{retained.extend_from_slice(&index);}
                    let mut index_artifact=binding.clone();index_artifact.extend_from_slice(&index);
                    
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,9);assert!(built.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&index_artifact);assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,index_artifact);index_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::Bytes(raw_table.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,9);assert!(built.contains(&g));assert!(loaded.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,index_artifact);index_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                            if ordered&&first_ordered.is_none(){first_ordered=Some(slot);first_ordered_paid=credit;}
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot==4{boundary_balance=Some(w.state.nodes[&NodeId::A].gas_available);}
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    if mode!=0{assert_eq!(first_ordered,Some(0));}else{assert_eq!(first_ordered,None);}
                    assert_eq!(built.len(),if mode==9{generations as usize}else{0});assert_eq!(built,loaded);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if built.contains(&g){let mut expected=binding.clone();let mut index=vec![0;rows as usize];for (physical,rec) in table(g,false).chunks_exact(32).enumerate(){index[rec[0] as usize]=physical as u8;}expected.extend(index);assert_eq!(w.state.objects[&key_for(&binding)].bytes,expected);}else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                assert!(loaded.is_subset(&built));assert_eq!(first_ordered_paid,0);
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_COMPACT_TABLE_INDEX index_writes={} index_reads={} index_A={index_fees} first_ordered={first_ordered:?} prior_credit_A={first_ordered_paid} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    built.len(),loaded.len(),raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Produce twelve results before optional durability. Both matched arms
    // probe the same actual version-keyed cache; only the save flag differs.
    fn deferred_table_checkpoint_root(rows:u32,save:bool)->Program{
        let mut p=volatile_table_root(rows,None);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let bc=vec![Param{id:93,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut bf=bc.clone();bf.push(Param{id:2,ty:Type::Bytes});
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let key_ops=||vec![i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21))];
        let b=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=12;}else{panic!("bound");}
        let b=f.blocks.iter_mut().find(|b|b.id=="bind_version").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="checkpoint_probe".into();}else{panic!("bind");}
        let b=f.blocks.iter_mut().find(|b|b.id=="end").unwrap();
        b.instructions=vec![i(10,Op::ConstU32(12)),i(11,Op::EqU32(90,10))];
        b.terminator=Terminator::Branch{condition:11,if_true:"checkpoint_save_probe".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]};
        f.blocks.extend([
            Block{id:"checkpoint_probe".into(),params:bc.clone(),instructions:key_ops(),
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"checkpoint_status".into(),next_args:vec![93,90]}},
            Block{id:"checkpoint_status".into(),params:bf.clone(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(2)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"source_start".into(),true_args:vec![93,90],if_false:"checkpoint_shape".into(),false_args:vec![93,90,2]}},
            Block{id:"checkpoint_shape".into(),params:bf.clone(),instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(rows*32+10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_bind".into(),true_args:vec![93,90,2],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_bind".into(),params:bf,instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93)),i(14,Op::ConstU32(10)),i(15,Op::ConstU32(rows*32)),i(16,Op::Slice(2,14,15))],
                terminator:Terminator::Branch{condition:13,if_true:"read_query".into(),true_args:vec![93,16,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save_probe".into(),params:ctx.clone(),instructions:key_ops(),
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"checkpoint_save_check".into(),next_args:vec![93,91,90]}},
            Block{id:"checkpoint_save_check".into(),params:fb.clone(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(2)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"checkpoint_save_gate".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save_gate".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstBool(save))],
                terminator:Terminator::Branch{condition:10,if_true:"checkpoint_save".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save".into(),params:ctx,instructions:{
                let mut v=key_ops();v.extend([i(23,Op::Concat(93,91)),i(24,Op::ConstU32(u32::MAX))]);v},
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![22,23,24],next:"checkpoint_saved".into(),next_args:vec![90]}},
            Block{id:"checkpoint_saved".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Return{value:90}},
            Block{id:"checkpoint_return".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("deferred table checkpoint");p
    }

    #[test]
    fn s29_deferred_table_checkpoint_native(){
        for rows in [16u32,64]{
        for changed in [false,true]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|u64::from(changed&&slot>=12);
            let sources=(0..=u64::from(changed)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            if mode==0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=12;}else{panic!("bound");}
                p.validate().unwrap();
            }
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;2];
            let mut sources_read=[0u32;2];let mut cache_hits=[0u32;2];let mut writes=[0u32;2];let mut failed=false;
            let mut reset=false;let mut boundary=None;let mut paid_before_save=[0u64;2];
            let mut built=std::collections::BTreeSet::new();
            for phase in 0..2{
                if phase==1{
                    assert_eq!(slot,12);
                    boundary=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    reset=true;
                }
                let mut read=false;
                for _ in 0..48{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;break;}
                    let g=u64::from(changed&&phase==1);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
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
                            assert!(slot<12*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,12*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==12*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,12*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,12*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<12*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<12*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,12*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                let expect_hit=phase==1&&mode==2&&!changed;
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
            println!("S29_DEFERRED_CHECKPOINT mode={mode} rows={rows} changed={changed} grant={grant} price={price} completed={slot} gas_stop={failed} reset={reset} boundary_A={boundary:?} source_reads0={} source_reads1={} cache_hits0={} cache_hits1={} writes0={} writes1={} prior_credit0={} prior_credit1={} setup_A={setup} phase0_A={} phase1_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                sources_read[0],sources_read[1],cache_hits[0],cache_hits[1],writes[0],writes[1],paid_before_save[0],paid_before_save[1],phase_fees[0],phase_fees[1],credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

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
