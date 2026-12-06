
    // B38a.4: resolve the actual registered strategy, infer Q from real
    // balance and credited income, and route its result into paid production.
    fn b38_live_policy_root(mode:u8)->Program{
        let mut root=b38_causal_revision_root(mode);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=2;}
        else{panic!("live bounded production");}
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"b38_live_paid".into(),false_args:vec![95,90,11]};
        // Retain the known real payment even when the second calibration
        // observation is suppressed; no fabricated measurement is supplied.
        let gate=blocks.iter_mut().find(|b|b.id=="b38_end_read").unwrap();
        if let Terminator::Branch{false_args,..}=&mut gate.terminator{*false_args=vec![91];}
        else{panic!("calibration gate");}
        let missing=blocks.iter_mut().find(|b|b.id=="b38_no_evidence").unwrap();
        missing.params=vec![u(91)];missing.instructions=vec![i(16,Op::PackU16Le(91))];
        let exec=blocks.iter_mut().find(|b|b.id=="b38_use_exec").unwrap();
        exec.instructions.truncate(4); // extract the actual registry hash
        exec.instructions.push(i(17,literal(b"/sys/resource-status")));
        exec.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![17],
            next:"b38_live_status".into(),next_args:vec![16,80]};
        let returned=blocks.iter_mut().find(|b|b.id=="b38_use_return").unwrap();
        returned.instructions=vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
            i(12,literal(b"{\"Bool\":true}")),i(13,Op::EqBytes(11,12))];
        returned.terminator=Terminator::Branch{condition:13,if_true:"b38_live_continue".into(),true_args:vec![],
            if_false:"b38_live_reject".into(),false_args:vec![11]};
        blocks.extend([
            Block{id:"b38_live_paid".into(),params:vec![u(95),u(90),u(91)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"b38_end_read".into(),true_args:vec![95,91],
                    if_false:"b38_live_done".into(),false_args:vec![]}},
            Block{id:"b38_live_status".into(),params:vec![b(16),b(80),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:guard(12,"b38_live_infer",vec![16,80,2])},
            Block{id:"b38_live_infer".into(),params:vec![b(16),b(80),b(2)],instructions:{
                let mut v=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                    i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),
                    i(20,Op::ConstU32(if mode==2{0}else{4})),i(21,Op::ConstU32(if mode==2{1}else{5})),
                    i(22,Op::ByteAt(16,20)),i(23,Op::ByteAt(16,21))];
                // Decode the actual credited u16LE carried by the report.
                let mut hi=23;
                for r in 24..32{v.push(i(r,Op::Add(hi,hi)));hi=r;}
                v.extend([i(32,Op::Add(22,hi)),i(33,Op::Sub(15,32)),i(34,Op::ConstU32(0x80000000)),
                    i(35,Op::And(33,34)),i(36,Op::ConstU32(0)),i(37,Op::EqU32(35,36))]);v
            },terminator:Terminator::Branch{condition:37,if_true:"b38_live_exec".into(),true_args:vec![16,80,33],
                if_false:"b38_live_exec".into(),false_args:vec![16,80,36]}},
            Block{id:"b38_live_exec".into(),params:vec![b(16),b(80),u(96)],instructions:{
                let mut v=b38_decimal_ops(96);v.extend([i(10,literal(b"{\"q\":")),i(11,literal(b"}")),
                    i(12,Op::Concat(10,272)),i(13,Op::Concat(12,11))]);v
            },terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![80,13],next:"b38_use_reply".into(),next_args:vec![16]}},
            Block{id:"b38_live_continue".into(),params:vec![],instructions:vec![
                i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),i(95,Op::ConstU32(0)),i(90,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
            Block{id:"b38_live_reject".into(),params:vec![b(11)],instructions:vec![i(10,literal(b"{\"Bool\":false}")),i(12,Op::EqBytes(11,10))],
                terminator:guard(12,"b38_live_done",vec![])},
            Block{id:"b38_live_done".into(),params:vec![],instructions:vec![i(10,literal(b""))],terminator:Terminator::Return{value:10}}
        ]);
        root.validate().expect("B38a.4 live registered policy");root
    }

    // B38a.5: keep the same decision and mutation target, but use
    // a bounded two-byte LE input instead of decimal JSON. No new VM op.
    fn b38_compact_policy()->Program{
        let mut p=b38_initial_policy();
        let i=|id,op|Instruction{id,op};
        let mut decode=vec![i(100,Op::ConstU32(0)),i(101,Op::ConstU32(1)),
            i(102,Op::ByteAt(0,100)),i(103,Op::ByteAt(0,101))];
        let mut hi=103;
        for r in 104..112{decode.push(i(r,Op::Add(hi,hi)));hi=r;}
        decode.push(i(2,Op::Add(102,hi)));
        p.functions[0].blocks[0].instructions.splice(0..2,decode);
        p.validate().expect("bounded LE policy ABI");p
    }

    fn b38_compact_live_root(mode:u8)->Program{
        let mut root=b38_live_policy_root(mode);
        let blocks=&mut root.functions[0].blocks;
        let probe=blocks.iter_mut().find(|b|b.id=="b38_exec").unwrap();
        probe.instructions=vec![Instruction{id:10,op:literal(&64u16.to_le_bytes())}];
        let live=blocks.iter_mut().find(|b|b.id=="b38_live_exec").unwrap();
        live.instructions=vec![Instruction{id:13,op:Op::PackU16Le(96)}];
        root.validate().expect("compact live policy ABI");root
    }

    #[test]
    fn s29_b38_live_policy_native(){b38_live_policy_matrix(false);}

    #[test]
    fn s29_b38_compact_live_policy_native(){b38_live_policy_matrix(true);}

    fn b38_live_policy_matrix(compact:bool){
        let old=if compact{b38_compact_policy()}else{b38_initial_policy()};let oh=old.content_hash().unwrap();let old_key=format!("/self/versions/{oh}");
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        for mode in [0,1,2]{
        let root=if compact{b38_compact_live_root(mode)}else{b38_live_policy_root(mode)};let hash=root.content_hash().unwrap();
        for price in [100u64,400]{
        for pause in [false,true]{
            let startup=12000u64;let endowment=2*price;
            let demands=vec![TableDemand{nonce:[2;16],tag:11,version:7,price},TableDemand{nonce:[1;16],tag:7,version:7,price}];
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],demands.clone(),endowment).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut stop=None;let mut paid=0usize;
            let mut obs=vec![];let mut old_read=false;let mut verified=false;let mut adopted=false;
            let mut candidate=None::<String>;let mut registry_used=false;let mut quota_seen=None;let mut decision=None;
            let mut expired=None;let mut paused=false;
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(B38_POLICY_REG.into(),oh.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                fees+=r.gas_charged+r.vm_gas_charged;if r.code!=Code::Ok{stop=Some(r.code);break;}
            }
            let setup=fees;
            while stop.is_none()&&w.state.step<if paused{256}else{128}{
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
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        if registry_used{
                            assert_eq!(paid,1);assert!(quota_seen.is_none());assert_eq!(q,balance.saturating_sub(credit));
                            quota_seen=Some(q);
                        }else{obs.push((w.state.step-1,balance,fees));}
                    },
                    Some(Action::Read{key,..}) if key==B38_POLICY_REG=>{
                        if adopted||mode!=0{
                            assert!(!registry_used);assert_eq!(r.payload,if adopted{candidate.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
                            registry_used=true;
                        }else{assert_eq!(r.payload,oh.as_bytes());}
                    },
                    Some(Action::Read{key,..}) if key==&old_key=>{assert_eq!(mode,0);assert_eq!(r.payload,old.canonical_bytes());old_read=true;},
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                        assert!(old_read&&candidate.is_none());assert_eq!(obs.len(),2);assert_eq!(*expected_version,None);
                        let t=(obs[1].2-obs[0].2).saturating_sub(price) as u32;
                        let mut expected=old.clone();expected.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==3).unwrap().op=Op::ConstU32(t);
                        assert_eq!(bytes,&expected.canonical_bytes());let ch=expected.content_hash().unwrap();
                        assert_eq!(key,&format!("/self/versions/{ch}"));candidate=Some(ch);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        let actual=serde_json::from_slice::<Value>(&r.payload).unwrap();
                        let t=if adopted||!registry_used{(obs[1].2-obs[0].2).saturating_sub(price)}else{256};
                        if registry_used{
                            let observed=quota_seen.unwrap();
                            if compact{assert!(observed<=u16::MAX as u64);assert_eq!(input.as_slice(),&(observed as u16).to_le_bytes());}
                            else{let json:serde_json::Value=serde_json::from_slice(input).unwrap();assert_eq!(json["q"].as_u64(),Some(observed));}
                            assert_eq!(program_hash,if adopted{candidate.as_ref().unwrap()}else{&oh});
                            assert_eq!(actual,Value::Bool(observed>=t));decision=Some(observed>=t);
                        }else{
                            assert!(!verified);assert_eq!(Some(program_hash),candidate.as_ref());
                            if compact{assert_eq!(input.as_slice(),&64u16.to_le_bytes());}
                            else{assert_eq!(input,b"{\"q\":64}");}
                            assert_eq!(actual,Value::Bool(64>=t));verified=true;
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B38_POLICY_REG=>{
                        assert!(verified&&!adopted);assert_eq!(*expected_version,Some(0));assert_eq!(bytes,candidate.as_ref().unwrap().as_bytes());adopted=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert!(paid<2);if paid==1{assert_eq!(decision,Some(true));}
                        let demand=&demands[paid];let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",demand.nonce.iter().map(|x|format!("{x:02x}")).collect::<String>()));paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected B38 live action"),
                }
                if pause&&registry_used&&!paused{
                    assert_eq!(paid,1);assert!(quota_seen.is_none());assert!(w.state.step<128);
                    let org=w.state.organisms[&ORGANISM_ID].clone();let objects=w.state.objects.clone();let escrow=w.state.table_escrow.clone();
                    expired=Some(startup.saturating_sub(fees));
                    while w.state.step<129{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
                    let now=&w.state.organisms[&ORGANISM_ID];assert_eq!(now.vm_continuation,org.vm_continuation);assert_eq!(now.pending_feedback,org.pending_feedback);
                    assert_eq!(w.state.objects,objects);assert_eq!(w.state.table_escrow,escrow);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup+credit-fees-expired.unwrap());
                    paused=true;
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
            if let Some(false)=decision{assert_eq!(paid,1);}
            if stop.is_none()&&decision==Some(true){assert_eq!(paid,2);}
            if mode!=0{assert!(candidate.is_none()&&!verified&&!adopted);}
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects[B38_POLICY_REG].bytes,if adopted{candidate.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
            if obs.len()==2{
                let (s0,b0,f0)=obs[0];let(s1,b1,f1)=obs[1];
                assert_eq!(b0+price-b1,f1-f0);assert!(s0<s1&&s1<128);
                assert_eq!(f1-f0,w.audit.iter().filter(|a|a.step>s0&&a.step<=s1).map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>());
            }
            let expired=expired.unwrap_or_else(||startup.saturating_sub(fees));
            while w.state.step<=128{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let measured=if obs.len()==2{Some(obs[1].2-obs[0].2)}else{None};
            if compact{println!("B38_COMPACT_LIVE mode={mode} price_A={price} pause={pause} root={hash} initial_policy={oh} measured_A={measured:?} candidate={candidate:?} adopted={adopted} quota_seen={quota_seen:?} decision={decision:?} paid={paid} credit_A={credit} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");}
            else{println!("B38_LIVE mode={mode} price_A={price} pause={pause} root={hash} measured_A={measured:?} candidate={candidate:?} adopted={adopted} quota_seen={quota_seen:?} decision={decision:?} paid={paid} credit_A={credit} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");}
        }
        }
        }
    }
