
    // B38a.2: generic decimal encoding from a bounded VM register, not
    // a lookup table of the expected candidate thresholds.
    fn b38_decimal_ops(value:u32)->Vec<Instruction>{
        let i=|id,op|Instruction{id,op};
        let mut v=vec![i(200,Op::ConstU32(10)),i(201,Op::ConstU32(48)),
            i(202,Op::ConstU32(0x80000000)),i(203,Op::ConstU32(0)),i(204,literal(b""))];
        let mut offset=203;let mut digits=204;
        for (j,divisor) in [10000u32,1000,100,10,1].into_iter().enumerate(){
            let r=210+10*j as u32;
            v.extend([i(r,Op::ConstU32(divisor)),i(r+1,Op::Div(value,r)),
                i(r+2,Op::Mod(r+1,200)),i(r+3,Op::Add(r+2,201)),
                i(r+4,Op::PackByte(r+3)),i(r+5,Op::Concat(digits,r+4))]);
            digits=r+5;
            if divisor>1{
                v.extend([i(r+6,Op::Sub(value,r)),i(r+7,Op::And(r+6,202)),
                    i(r+8,Op::Div(r+7,202)),i(r+9,Op::Add(offset,r+8))]);
                offset=r+9;
            }
        }
        v.extend([i(270,Op::Len(digits)),i(271,Op::Sub(270,offset)),
            i(272,Op::Slice(digits,offset,271))]);v
    }

    fn b38_revision_root()->Program{
        let mut root=b38_calibration_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let read=|key,next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![key],
            next:next.into(),next_args:args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),
            i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let report=blocks.iter_mut().find(|b|b.id=="b38_report").unwrap();
        report.instructions.push(i(17,literal(B38_POLICY_REG.as_bytes())));
        report.terminator=read(17,"b38_registry",vec![16,96]);
        blocks.extend([
            Block{id:"b38_registry".into(),params:vec![b(16),u(96),b(2)],instructions:status(),
                terminator:guard(12,"b38_old_read",vec![16,96,2])},
            Block{id:"b38_old_read".into(),params:vec![b(16),u(96),b(2)],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(14,Op::Slice(2,11,12)),
                i(15,literal(b"/self/versions/")),i(17,Op::Concat(15,14))],
                terminator:read(17,"b38_old_status",vec![16,96])},
            Block{id:"b38_old_status".into(),params:vec![b(16),u(96),b(2)],instructions:status(),
                terminator:guard(12,"b38_rewrite",vec![16,96,2])},
            Block{id:"b38_rewrite".into(),params:vec![b(16),u(96),b(2)],instructions:{
                let mut v=b38_decimal_ops(96);
                v.extend([i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(14,Op::Slice(2,10,12)),
                    i(15,literal(b"entry")),i(17,Op::ConstU32(3)),
                    i(18,literal(b"{\"ConstU32\":")),i(19,literal(b"}")),i(20,Op::Concat(18,272)),i(21,Op::Concat(20,19)),
                    i(22,Op::RewriteOp(14,15,17,21)),i(23,literal(b"OCEE-PROGRAM-V1\0")),
                    i(24,Op::Concat(23,22)),i(25,Op::Sha256(24)),i(80,Op::HexEncode(25)),
                    i(26,literal(b"/self/versions/")),i(27,Op::Concat(26,80)),i(28,Op::ConstU32(u32::MAX))]);v
                },terminator:Terminator::Yield{call:WorldCall::Write,args:vec![27,22,28],next:"b38_written".into(),next_args:vec![16,96,80]}},
            Block{id:"b38_written".into(),params:vec![b(16),u(96),b(80),b(2)],instructions:ok(),
                terminator:guard(13,"b38_exec",vec![16,96,80])},
            Block{id:"b38_exec".into(),params:vec![b(16),u(96),b(80)],instructions:vec![i(10,literal(b"{\"q\":64}"))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![80,10],next:"b38_exec_status".into(),next_args:vec![16,96,80]}},
            Block{id:"b38_exec_status".into(),params:vec![b(16),u(96),b(80),b(2)],instructions:ok(),
                terminator:guard(13,"b38_verify",vec![16,96,80,2])},
            Block{id:"b38_verify".into(),params:vec![b(16),u(96),b(80),b(2)],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::ConstU32(64)),
                i(13,Op::Sub(12,96)),i(14,Op::ConstU32(0x80000000)),i(15,Op::And(13,14)),
                i(17,Op::ConstU32(0)),i(18,Op::EqU32(15,17))],
                terminator:Terminator::Branch{condition:18,if_true:"b38_verify_yes".into(),true_args:vec![16,80,11],
                    if_false:"b38_verify_no".into(),false_args:vec![16,80,11]}},
            Block{id:"b38_verify_yes".into(),params:vec![b(16),b(80),b(11)],
                instructions:vec![i(10,literal(b"{\"Bool\":true}")),i(12,Op::EqBytes(11,10))],
                terminator:guard(12,"b38_adopt",vec![16,80])},
            Block{id:"b38_verify_no".into(),params:vec![b(16),b(80),b(11)],
                instructions:vec![i(10,literal(b"{\"Bool\":false}")),i(12,Op::EqBytes(11,10))],
                terminator:guard(12,"b38_adopt",vec![16,80])},
            Block{id:"b38_adopt".into(),params:vec![b(16),b(80)],instructions:vec![
                i(10,literal(B38_POLICY_REG.as_bytes())),i(11,Op::ConstU32(0))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,80,11],next:"b38_adopted".into(),next_args:vec![16]}},
            Block{id:"b38_adopted".into(),params:vec![b(16),b(2)],instructions:ok(),
                terminator:guard(13,"b38_revision_done",vec![16])},
            Block{id:"b38_revision_done".into(),params:vec![b(16)],instructions:vec![],terminator:Terminator::Return{value:16}}
        ]);
        root.validate().expect("B38a.2 runtime-generated policy revision");root
    }

    // B38a.3: identical graph structure across causal arms, with only
    // experiment gates changed. Missing feedback is not a fabricated zero.
    fn b38_causal_revision_root(mode:u8)->Program{
        assert!(mode<=2);
        let mut root=b38_revision_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let end=blocks.iter_mut().find(|b|b.id=="b38_end_read").unwrap();
        let mut actual=end.clone();actual.id="b38_end_read_actual".into();
        end.instructions=vec![i(10,Op::ConstBool(mode!=2))];
        end.terminator=Terminator::Branch{condition:10,if_true:"b38_end_read_actual".into(),
            true_args:vec![95,91],if_false:"b38_no_evidence".into(),false_args:vec![]};
        let report=blocks.iter_mut().find(|b|b.id=="b38_report").unwrap();
        report.instructions.push(i(18,Op::ConstBool(mode!=1)));
        report.terminator=Terminator::Branch{condition:18,if_true:"b38_edit_enabled".into(),
            true_args:vec![16,96],if_false:"b38_use_registry".into(),false_args:vec![16]};
        let done=blocks.iter_mut().find(|b|b.id=="b38_revision_done").unwrap();
        done.terminator=Terminator::Jump{target:"b38_use_registry".into(),args:vec![16]};
        blocks.extend([actual,
            Block{id:"b38_no_evidence".into(),params:vec![],instructions:vec![i(16,literal(b""))],
                terminator:Terminator::Jump{target:"b38_use_registry".into(),args:vec![16]}},
            Block{id:"b38_edit_enabled".into(),params:vec![b(16),u(96)],
                instructions:vec![i(10,literal(B38_POLICY_REG.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_registry".into(),next_args:vec![16,96]}},
            Block{id:"b38_use_registry".into(),params:vec![b(16)],
                instructions:vec![i(10,literal(B38_POLICY_REG.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_use_status".into(),next_args:vec![16]}},
            Block{id:"b38_use_status".into(),params:vec![b(16),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:guard(12,"b38_use_exec",vec![16,2])},
            Block{id:"b38_use_exec".into(),params:vec![b(16),b(2)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(80,Op::Slice(2,10,12)),
                i(17,literal(b"{\"q\":64}"))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![80,17],next:"b38_use_reply".into(),next_args:vec![16]}},
            Block{id:"b38_use_reply".into(),params:vec![b(16),b(2)],instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:guard(13,"b38_use_return",vec![16,2])},
            Block{id:"b38_use_return".into(),params:vec![b(16),b(2)],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::Concat(16,11))],
                terminator:Terminator::Return{value:12}}
        ]);
        root.validate().expect("B38a.3 feedback causal graph");root
    }

    #[test]
    fn s29_b38_paid_policy_revision_native(){b38_revision_matrix(None);}

    #[test]
    fn s29_b38_feedback_causal_native(){
        for mode in [0,1,2]{b38_revision_matrix(Some(mode));}
    }

    fn b38_revision_matrix(mode:Option<u8>){
        let old=b38_initial_policy();let old_hash=old.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");
        let root=mode.map_or_else(b38_revision_root,b38_causal_revision_root);let hash=root.content_hash().unwrap();
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        for price in [100u64,400]{
            let startup=12000u64;
            let demand=TableDemand{nonce:[2;16],tag:11,version:7,price};
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],vec![demand.clone()],price).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut stop=None;let mut paid=0;
            let mut obs=vec![];let mut registry_read=false;let mut old_read=false;
            let mut candidate=None::<String>;let mut verified=false;let mut adopted=false;
            let mut used_registry=false;let mut used_decision=None;
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(B38_POLICY_REG.into(),old_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                fees+=r.gas_charged+r.vm_gas_charged;
                if r.code!=Code::Ok{stop=Some(r.code);break;}
            }
            let setup=fees;
            while stop.is_none()&&w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup+credit-fees);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(startup+credit-fees-startup.saturating_sub(fees)));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,price-credit);
                if r.code!=Code::Ok{stop=Some(r.code);break;}
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let balance=v["a_available"].as_u64().unwrap();assert_eq!(balance,startup+credit-fees);
                        assert_eq!(paid,obs.len());obs.push((w.state.step-1,balance,fees));
                    },
                    Some(Action::Read{key,..}) if key==B38_POLICY_REG=>{
                        if mode.is_some()&&(adopted||matches!(mode,Some(1|2))){
                            assert!(!used_registry);
                            assert_eq!(r.payload,if adopted{candidate.as_ref().unwrap().as_bytes()}else{old_hash.as_bytes()});
                            used_registry=true;
                        }else{
                            assert_eq!(obs.len(),2);assert!(!registry_read);assert_eq!(r.payload,old_hash.as_bytes());registry_read=true;
                        }
                    },
                    Some(Action::Read{key,..}) if key==&old_key=>{
                        assert!(registry_read&&!old_read);assert_eq!(r.payload,old.canonical_bytes());old_read=true;
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                        assert!(old_read&&candidate.is_none());assert_eq!(*expected_version,None);assert_eq!(r.a_credited,0);
                        let threshold=(obs[1].2-obs[0].2).saturating_sub(price) as u32;
                        let mut expected=old.clone();expected.functions[0].blocks[0].instructions[2].op=Op::ConstU32(threshold);
                        assert_eq!(bytes,&expected.canonical_bytes());let ch=expected.content_hash().unwrap();
                        assert_eq!(key,&format!("/self/versions/{ch}"));assert_ne!(ch,old_hash);
                        candidate=Some(ch);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(input,b"{\"q\":64}");
                        if used_registry{
                            assert!(used_decision.is_none());
                            assert_eq!(program_hash,if adopted{candidate.as_ref().unwrap()}else{&old_hash});
                            let threshold=if adopted{(obs[1].2-obs[0].2).saturating_sub(price)}else{256};
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bool(64>=threshold));
                            used_decision=Some(64>=threshold);
                        }else{
                            assert!(!verified);assert_eq!(Some(program_hash),candidate.as_ref());
                            let threshold=(obs[1].2-obs[0].2).saturating_sub(price);
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bool(64>=threshold));verified=true;
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B38_POLICY_REG=>{
                        assert!(verified&&!adopted);assert_eq!(*expected_version,Some(0));assert_eq!(bytes,candidate.as_ref().unwrap().as_bytes());
                        assert_eq!(w.state.objects[key].version,1);assert_eq!(r.a_credited,0);adopted=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert_eq!(paid,0);assert_eq!(obs.len(),1);assert_eq!(*expected_version,None);
                        let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(key,&format!("/self/artifact-result/{}","02".repeat(16)));
                        assert_eq!(r.a_credited,price);paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected B38 revision action")
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
            let mut measured=None;
            if obs.len()==2{
                let (s0,b0,f0)=obs[0];let (s1,b1,f1)=obs[1];
                assert!(s0<s1&&s1<128);
                let d=f1-f0;assert_eq!(b0+price-b1,d);
                assert_eq!(d,w.audit.iter().filter(|a|a.step>s0&&a.step<=s1).map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>());
                measured=Some((d,d.saturating_sub(price)));
            }
            if matches!(mode,Some(1|2)){assert!(candidate.is_none()&&!verified&&!adopted&&!old_read&&!registry_read);}
            if mode==Some(2){assert!(obs.len()<=1);assert!(measured.is_none());}
            if mode.is_some()&&stop.is_none(){
                let Some(Value::Bytes(raw))=&w.state.organisms[&ORGANISM_ID].last_return else{panic!("causal return type")};
                if let Some(decision)=used_decision{
                    assert!(used_registry);assert_eq!(paid,1);
                    let mut expected=vec![];
                    if let Some((d,t))=measured{
                        for n in [obs[0].1,obs[1].1,price,d,t]{expected.extend((n as u16).to_le_bytes());}
                    }
                    expected.extend(serde_json::to_vec(&Value::Bool(decision)).unwrap());
                    assert_eq!(raw,&expected);
                    assert_eq!(adopted,mode==Some(0));
                }else{assert!(raw.is_empty());}
            }
            if mode.is_none()&&adopted&&stop.is_none(){
                let (d,t)=measured.unwrap();
                let Some(Value::Bytes(raw))=&w.state.organisms[&ORGANISM_ID].last_return else{panic!("revision report type")};
                assert_eq!(raw.chunks_exact(2).map(|x|u16::from_le_bytes([x[0],x[1]]) as u64).collect::<Vec<_>>(),
                    vec![obs[0].1,obs[1].1,price,d,t]);
            }
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects[B38_POLICY_REG].bytes,if adopted{candidate.as_ref().unwrap().as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            let expired=startup.saturating_sub(fees);
            while w.state.step<=128{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            if let Some(mode)=mode{
                println!("B38_CAUSAL mode={mode} price_A={price} observations={} measured={measured:?} candidate={candidate:?} verified={verified} adopted={adopted} registry_used={used_registry} decision={used_decision:?} root={hash} fees_A={fees} setup_A={setup} final_A={final_a} stop={stop:?} replay=true",obs.len());
            }
            println!("B38_POLICY_REVISION price_A={price} root={hash} old={old_hash} measured={measured:?} candidate={candidate:?} verified={verified} adopted={adopted} paid={paid} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");
        }
    }
