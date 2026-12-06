
    // B38b.1: same organism, two active roots; no continuation or
    // return-value transfer. Code and data are competing durable memories.
    const B38_MEMORY:&str="/self/b38-calibration-memory";

    fn b38_memory_writer(code:bool)->Program{
        let mut root=if code{b38_revision_root()}else{b38_calibration_root()};
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        if code{
            let probe=blocks.iter_mut().find(|b|b.id=="b38_exec").unwrap();
            probe.instructions=vec![i(10,literal(&64u16.to_le_bytes()))];
        }
        let end=blocks.iter_mut().find(|b|b.id==if code{"b38_revision_done"}else{"b38_report"}).unwrap();
        end.terminator=Terminator::Jump{target:"b38_memory_save".into(),args:vec![16]};
        let mut pack=vec![i(10,Op::ConstU32(4)),i(11,Op::ConstU32(2)),i(12,Op::Slice(16,10,11))];
        if !code{pack.extend([i(13,Op::ConstU32(8)),i(14,Op::Slice(16,13,11)),i(15,Op::Concat(12,14))]);}
        pack.extend([i(17,literal(B38_MEMORY.as_bytes())),i(18,Op::ConstU32(u32::MAX))]);
        blocks.extend([
            Block{id:"b38_memory_save".into(),params:vec![b(16)],instructions:pack,
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![17,if code{12}else{15},18],
                    next:"b38_memory_saved".into(),next_args:vec![16]}},
            Block{id:"b38_memory_saved".into(),params:vec![b(16),b(2)],instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"b38_memory_end".into(),true_args:vec![16],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"b38_memory_end".into(),params:vec![b(16)],instructions:vec![],terminator:Terminator::Return{value:16}}
        ]);
        root.validate().expect("B38 persistent writer");root
    }

    // Decode a u16LE pair from the status-prefixed memory reply.
    fn b38_memory_decode(offset:u32,base:u32,out:u32)->Vec<Instruction>{
        let i=|id,op|Instruction{id,op};
        let mut v=vec![i(base,Op::ConstU32(offset)),i(base+1,Op::ConstU32(offset+1)),
            i(base+2,Op::ByteAt(2,base)),i(base+3,Op::ByteAt(2,base+1))];
        let mut hi=base+3;
        for r in base+4..base+12{v.push(i(r,Op::Add(hi,hi)));hi=r;}
        v.push(i(out,Op::Add(base+2,hi)));v
    }

    fn b38_memory_consumer(code:bool)->Program{
        let mut root=turnover_fixed_root(false);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=1;}else{panic!("memory production bound");}
        let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(10,literal(B38_MEMORY.as_bytes()))];
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_memory_status".into(),next_args:vec![]};
        let mut decode=b38_memory_decode(1,110,91);
        if code{decode.push(i(10,literal(B38_POLICY_REG.as_bytes())));}
        else{decode.extend(b38_memory_decode(3,130,96));decode.push(i(60,literal(b"")));}
        blocks.extend([
            Block{id:"b38_memory_status".into(),params:vec![b(2)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:guard(12,"b38_memory_length",vec![2])},
            Block{id:"b38_memory_length".into(),params:vec![b(2)],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(if code{3}else{5})),i(12,Op::EqU32(10,11))],
                terminator:guard(12,"b38_memory_load",vec![2])},
            Block{id:"b38_memory_load".into(),params:vec![b(2)],instructions:decode,
                terminator:if code{Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_memory_registry".into(),next_args:vec![91]}}
                else{Terminator::Jump{target:"b38_memory_observe".into(),args:vec![60,91,96]}}},
            Block{id:"b38_memory_observe".into(),params:vec![b(60),u(91),u(96)],instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_memory_balance".into(),next_args:vec![60,91,96]}},
            Block{id:"b38_memory_balance".into(),params:vec![b(60),u(91),u(96),b(2)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:guard(12,"b38_memory_quota",vec![60,91,96,2])},
            Block{id:"b38_memory_quota".into(),params:vec![b(60),u(91),u(96),b(2)],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(13,Op::Slice(2,11,12)),
                i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),i(16,Op::Sub(15,91)),
                i(17,Op::ConstU32(0x80000000)),i(18,Op::And(16,17)),i(19,Op::ConstU32(0)),i(20,Op::EqU32(18,19))],
                terminator:Terminator::Branch{condition:20,if_true:"b38_memory_decide".into(),true_args:vec![60,96,16],
                    if_false:"b38_memory_decide".into(),false_args:vec![60,96,19]}},
            Block{id:"b38_memory_continue".into(),params:vec![],instructions:vec![
                i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),i(95,Op::ConstU32(0)),i(90,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
            Block{id:"b38_memory_stop".into(),params:vec![],instructions:vec![i(18,literal(b""))],terminator:Terminator::Return{value:18}}
        ]);
        if code{
            blocks.extend([
                Block{id:"b38_memory_registry".into(),params:vec![u(91),b(2)],instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                    terminator:guard(12,"b38_memory_hash",vec![91,2])},
                Block{id:"b38_memory_hash".into(),params:vec![u(91),b(2)],instructions:vec![
                    i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(60,Op::Slice(2,10,12)),i(96,Op::ConstU32(0))],
                    terminator:Terminator::Jump{target:"b38_memory_observe".into(),args:vec![60,91,96]}},
                Block{id:"b38_memory_decide".into(),params:vec![b(60),u(96),u(95)],instructions:vec![i(10,Op::PackU16Le(95))],
                    terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![60,10],next:"b38_memory_exec_ok".into(),next_args:vec![]}},
                Block{id:"b38_memory_exec_ok".into(),params:vec![b(2)],instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:guard(13,"b38_memory_exec_result",vec![2])},
                Block{id:"b38_memory_exec_result".into(),params:vec![b(2)],instructions:vec![
                    i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"{\"Bool\":true}")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"b38_memory_continue".into(),true_args:vec![],
                        if_false:"b38_memory_false".into(),false_args:vec![11]}},
                Block{id:"b38_memory_false".into(),params:vec![b(11)],instructions:vec![i(10,literal(b"{\"Bool\":false}")),i(12,Op::EqBytes(11,10))],
                    terminator:guard(12,"b38_memory_stop",vec![])}
            ]);
        }else{
            blocks.push(Block{id:"b38_memory_decide".into(),params:vec![b(60),u(96),u(95)],instructions:vec![
                i(10,Op::Sub(95,96)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"b38_memory_continue".into(),true_args:vec![],
                    if_false:"b38_memory_stop".into(),false_args:vec![]}});
        }
        root.validate().expect("B38 persistent consumer");root
    }

    #[test]
    fn s29_b38_persistent_policy_handoff_native(){
        let old=b38_compact_policy();let oh=old.content_hash().unwrap();let old_key=format!("/self/versions/{oh}");
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        for code in [false,true]{
        let writer=b38_memory_writer(code);let wh=writer.content_hash().unwrap();
        let consumer=b38_memory_consumer(code);let ch=consumer.content_hash().unwrap();
        for price in [100u64,400]{
        for pause in [false,true]{
            let startup=12000u64;let endowment=2*price;
            let demands=vec![TableDemand{nonce:[2;16],tag:11,version:7,price},TableDemand{nonce:[1;16],tag:7,version:7,price}];
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],demands.clone(),endowment).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut paid=0usize;let mut stop=None;
            let mut obs:Vec<(u64,u64,u64)>=vec![];let mut candidate=None::<String>;
            let mut verified=false;let mut adopted=false;let mut saved=false;let mut old_read=false;
            let mut memory_read=false;let mut registry_read=false;let mut quota_seen=None;let mut decision=None;
            let mut expired=None;let mut switch_fee=0;let mut writer_fees=0;
            let mut install=vec![(format!("/self/versions/{wh}"),writer.canonical_bytes()),
                (format!("/self/versions/{ch}"),consumer.canonical_bytes()),("/self/active".into(),wh.as_bytes().to_vec())];
            if code{install.splice(0..0,[(old_key.clone(),old.canonical_bytes()),(B38_POLICY_REG.into(),oh.as_bytes().to_vec())]);}
            for (key,bytes) in install{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                fees+=r.gas_charged+r.vm_gas_charged;if r.code!=Code::Ok{stop=Some(r.code);break;}
            }
            let setup=fees;
            for phase in 0..2{
                if stop.is_some(){break;}
                if phase==1{
                    if !saved{break;}
                    assert_eq!(paid,1);assert_eq!(obs.len(),2);
                    if code{assert!(adopted&&verified);}
                    writer_fees=fees;
                    // Host intervention selects only the preinstalled consumer,
                    // never a candidate hash, threshold, quota or return value.
                    let a=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:ch.as_bytes().to_vec(),expected_version:Some(0)};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                    switch_fee=r.gas_charged+r.vm_gas_charged;fees+=switch_fee;
                    if r.code!=Code::Ok{stop=Some(r.code);break;}
                    let org=&w.state.organisms[&ORGANISM_ID];
                    assert!(org.vm_continuation.is_none()&&org.pending_feedback.is_none()&&org.last_return.is_none());
                    if pause{
                        expired=Some(startup.saturating_sub(fees));
                        let objects=w.state.objects.clone();let escrow=w.state.table_escrow.clone();
                        while w.state.step<129{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
                        assert_eq!(w.state.objects,objects);assert_eq!(w.state.table_escrow,escrow);
                    }
                }
                while stop.is_none()&&w.state.step<if phase==1&&pause{256}else{128}{
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                    let q=if expired.is_some(){0}else{startup.saturating_sub(fees)};
                    let balance=startup+credit-fees-expired.unwrap_or(0);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,balance);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(balance-q));
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    if r.code!=Code::Ok{stop=Some(r.code);break;}
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                            let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();assert_eq!(v["a_available"].as_u64(),Some(balance));
                            if phase==0{obs.push((w.state.step-1,balance,fees));}
                            else{assert!(memory_read);assert_eq!(paid,1);assert_eq!(q,balance.saturating_sub(credit));quota_seen=Some(q);
                                if !code{decision=Some(q>=(obs[1].2-obs[0].2).saturating_sub(price));}}
                        },
                        Some(Action::Read{key,..}) if key==B38_MEMORY=>{
                            assert_eq!(phase,1);assert!(saved&&!memory_read);assert_eq!(r.payload,w.state.objects[B38_MEMORY].bytes);memory_read=true;
                        },
                        Some(Action::Read{key,..}) if key==B38_POLICY_REG=>{
                            assert!(code);
                            if phase==0{assert_eq!(r.payload,oh.as_bytes());}
                            else{assert!(memory_read&&!registry_read&&adopted);assert_eq!(r.payload,candidate.as_ref().unwrap().as_bytes());registry_read=true;}
                        },
                        Some(Action::Read{key,..}) if key==&old_key=>{assert!(code&&phase==0);assert_eq!(r.payload,old.canonical_bytes());old_read=true;},
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                        Some(Action::Read{key,..})=>{assert_eq!(key,OFFER);if phase==1{assert_eq!(decision,Some(true));}},
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                            assert!(code&&phase==0&&old_read&&candidate.is_none());assert_eq!(*expected_version,None);
                            let t=(obs[1].2-obs[0].2).saturating_sub(price) as u32;
                            let mut expected=old.clone();expected.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==3).unwrap().op=Op::ConstU32(t);
                            assert_eq!(bytes,&expected.canonical_bytes());let h=expected.content_hash().unwrap();assert_eq!(key,&format!("/self/versions/{h}"));candidate=Some(h);
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert!(code);assert_eq!(Some(program_hash),candidate.as_ref());
                            let t=(obs[1].2-obs[0].2).saturating_sub(price);
                            let q=if phase==0{64}else{assert!(registry_read);quota_seen.unwrap()};
                            assert_eq!(input.as_slice(),&(q as u16).to_le_bytes());
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bool(q>=t));
                            if phase==0{verified=true;}else{decision=Some(q>=t);}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B38_POLICY_REG=>{
                            assert!(code&&phase==0&&verified&&!adopted);assert_eq!(*expected_version,Some(0));
                            assert_eq!(bytes,candidate.as_ref().unwrap().as_bytes());adopted=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B38_MEMORY=>{
                            assert!(phase==0&&!saved&&paid==1&&obs.len()==2);assert_eq!(*expected_version,None);
                            let mut expected=(price as u16).to_le_bytes().to_vec();
                            if !code{expected.extend(((obs[1].2-obs[0].2).saturating_sub(price) as u16).to_le_bytes());}
                            assert_eq!(bytes,&expected);saved=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert_eq!(paid,phase);if phase==1{assert_eq!(decision,Some(true));}
                            let demand=&demands[paid];let mut expected=demand.nonce.to_vec();
                            expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                            assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);
                            assert_eq!(key,&format!("/self/artifact-result/{}",demand.nonce.iter().map(|x|format!("{x:02x}")).collect::<String>()));paid+=1;
                        },
                        None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected B38 handoff action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
                if phase==0&&stop.is_none()&&saved{
                    let (s0,b0,f0)=obs[0];let(s1,b1,f1)=obs[1];assert!(s0<s1&&s1<128);
                    let d=f1-f0;assert_eq!(b0+price-b1,d);
                    assert_eq!(d,w.audit.iter().filter(|a|a.step>s0&&a.step<=s1).map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>());
                    let Some(Value::Bytes(raw))=&w.state.organisms[&ORGANISM_ID].last_return else{panic!("memory writer report")};
                    assert_eq!(raw.chunks_exact(2).map(|x|u16::from_le_bytes([x[0],x[1]]) as u64).collect::<Vec<_>>(),vec![b0,b1,price,d,d.saturating_sub(price)]);
                }
                if phase==1&&stop.is_none(){
                    if let Some(decision)=decision{assert_eq!(paid,1+usize::from(decision));}
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                }
            }
            if code{assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());}
            else{assert!(!w.state.objects.contains_key(B38_POLICY_REG));assert!(candidate.is_none()&&!adopted);}
            let expired=expired.unwrap_or_else(||startup.saturating_sub(fees));
            while w.state.step<=128{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let measured=if obs.len()==2{Some(obs[1].2-obs[0].2)}else{None};
            println!("B38_HANDOFF code={code} price_A={price} pause={pause} writer={wh} consumer={ch} measured_A={measured:?} candidate={candidate:?} adopted={adopted} saved={saved} memory_read={memory_read} registry_read={registry_read} quota_seen={quota_seen:?} decision={decision:?} paid={paid} setup_A={setup} writer_prefix_A={writer_fees} switch_A={switch_fee} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");
        }
        }
        }
    }
