
    // B38a.6: no version rewrite, registry or isolated policy EXEC.
    // The same measured threshold is applied directly in the active root.
    fn b38_direct_feedback_root()->Program{
        let mut root=b38_calibration_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=2;}
        else{panic!("direct bounded production");}
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"b38_direct_paid".into(),false_args:vec![95,90,11]};
        let report=blocks.iter_mut().find(|b|b.id=="b38_report").unwrap();
        report.instructions=vec![i(10,literal(b"/sys/resource-status"))];
        report.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_direct_status".into(),next_args:vec![91,96]};
        blocks.extend([
            Block{id:"b38_direct_paid".into(),params:vec![u(95),u(90),u(91)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"b38_end_read".into(),true_args:vec![95,91],
                    if_false:"b38_direct_done".into(),false_args:vec![]}},
            Block{id:"b38_direct_status".into(),params:vec![u(91),u(96),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"b38_direct_infer".into(),true_args:vec![91,96,2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"b38_direct_infer".into(),params:vec![u(91),u(96),b(2)],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(13,Op::Slice(2,11,12)),
                i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),i(16,Op::Sub(15,91)),
                i(17,Op::ConstU32(0x80000000)),i(18,Op::And(16,17)),i(19,Op::ConstU32(0)),i(20,Op::EqU32(18,19))],
                terminator:Terminator::Branch{condition:20,if_true:"b38_direct_compare".into(),true_args:vec![16,96],
                    if_false:"b38_direct_compare".into(),false_args:vec![19,96]}},
            Block{id:"b38_direct_compare".into(),params:vec![u(95),u(96)],instructions:vec![
                i(10,Op::Sub(95,96)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"b38_direct_continue".into(),true_args:vec![],
                    if_false:"b38_direct_done".into(),false_args:vec![]}},
            Block{id:"b38_direct_continue".into(),params:vec![],instructions:vec![
                i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),i(95,Op::ConstU32(0)),i(90,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
            Block{id:"b38_direct_done".into(),params:vec![],instructions:vec![i(10,literal(b""))],terminator:Terminator::Return{value:10}}
        ]);
        root.validate().expect("B38 direct measured policy");root
    }

    #[test]
    fn s29_b38_strong_baselines_native(){
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        // 0 direct feedback, 1 fixed continue, 2 fixed stop.
        for mode in [0u8,1,2]{
        let root=if mode==0{b38_direct_feedback_root()}else{
            // B38a.6-r1: the B37 root assumes TWO mandatory tasks.
            // This experiment has ONE mandatory task and one optional.
            // Preserve the fixed direct production path, correct only
            // its task count before execution, and keep old roots intact.
            let mut p=single_resource_fulfillment_root(mode,1);
            let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{
                assert_eq!(*limit,if mode==1{3}else{2});
                *limit=if mode==1{2}else{1};
            }else{panic!("fixed baseline task bound");}
            p.validate().expect("one mandatory one optional fixed policy");p
        };
        let hash=root.content_hash().unwrap();
        for price in [100u64,400]{
        for pause in [false,true]{
            let startup=12000u64;let endowment=2*price;
            let demands=vec![TableDemand{nonce:[2;16],tag:11,version:7,price},TableDemand{nonce:[1;16],tag:7,version:7,price}];
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],demands.clone(),endowment).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut paid=0usize;let mut stop=None;
            let mut obs:Vec<(u64,u64,u64)>=vec![];let mut expected_continue=None;
            let mut expired=None;let mut paused=false;let mut second_offer=false;
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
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
                        assert_eq!(mode,0);assert!(obs.len()<3);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        obs.push((w.state.step-1,balance,fees));
                        if obs.len()==3{
                            assert_eq!(paid,1);assert_eq!(q,balance.saturating_sub(credit));
                            let d=obs[1].2-obs[0].2;
                            expected_continue=Some(q>=d.saturating_sub(price));
                        }
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..})=>{
                        assert_eq!(key,OFFER);
                        if paid==1{
                            assert!(!second_offer);assert_ne!(mode,2);
                            if mode==0{assert_eq!(expected_continue,Some(true));}
                            second_offer=true;
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert!(paid<2);if paid==1{assert!(second_offer);}
                        let demand=&demands[paid];let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",demand.nonce.iter().map(|x|format!("{x:02x}")).collect::<String>()));
                        paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected strong baseline action"),
                }
                if pause&&!paused&&if mode==0{obs.len()==2}else{paid==1}{
                    assert_eq!(paid,1);assert!(w.state.step<128);
                    let org=w.state.organisms[&ORGANISM_ID].clone();let objects=w.state.objects.clone();let escrow=w.state.table_escrow.clone();
                    expired=Some(startup.saturating_sub(fees));
                    while w.state.step<129{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
                    let now=&w.state.organisms[&ORGANISM_ID];assert_eq!(now.vm_continuation,org.vm_continuation);
                    assert_eq!(now.pending_feedback,org.pending_feedback);assert_eq!(w.state.objects,objects);assert_eq!(w.state.table_escrow,escrow);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup+credit-fees-expired.unwrap());
                    paused=true;
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
            if stop.is_none(){
                assert_eq!(paid,if mode==0{1+usize::from(expected_continue.expect("measured direct decision"))}else{if mode==1{2}else{1}});
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
            }
            let measured=if obs.len()>=2{
                let (s0,b0,f0)=obs[0];let(s1,b1,f1)=obs[1];assert!(s0<s1&&s1<128);
                assert_eq!(b0+price-b1,f1-f0);
                assert_eq!(f1-f0,w.audit.iter().filter(|a|a.step>s0&&a.step<=s1).map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>());
                Some(f1-f0)
            }else{None};
            assert!(!w.state.objects.contains_key(B38_POLICY_REG));
            let expired=expired.unwrap_or_else(||startup.saturating_sub(fees));
            while w.state.step<=128{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B38_STRONG mode={mode} price_A={price} pause={pause} root={hash} measured_A={measured:?} expected_continue={expected_continue:?} second_offer={second_offer} paid={paid} credit_A={credit} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");
        }
        }
        }
    }
