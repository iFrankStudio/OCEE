
    // B38a.1: a real paid measurement interval before any program revision.
    const B38_POLICY_REG:&str="/self/tools/b38-resource-policy";

    fn b38_initial_policy()->Program{
        let i=|id,op|Instruction{id,op};
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bool,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(1,literal(b"q")),i(2,Op::JsonFieldU32(0,1)),
                    i(3,Op::ConstU32(256)),i(4,Op::Sub(2,3)),i(5,Op::ConstU32(0x80000000)),
                    i(6,Op::And(4,5)),i(7,Op::ConstU32(0)),i(8,Op::EqU32(6,7))],
                terminator:Terminator::Return{value:8}}]}]};
        p.validate().unwrap();p
    }

    fn b38_calibration_root()->Program{
        let mut root=turnover_fixed_root(false);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let read=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:next.into(),next_args:args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let decode=|id|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(id,Op::JsonFieldU32(13,14))];
        let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(10,literal(b"/sys/resource-status"))];
        entry.terminator=read("b38_start_status",vec![]);
        // The direct production path forwards register 95 but never uses it
        // to choose a source. Carry the first actual observed balance there.
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=1;}
        else{panic!("bounded calibration");}
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.instructions.truncate(4); // actual credited amount and zero check
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"b38_end_read".into(),false_args:vec![95,11]};
        blocks.extend([
            Block{id:"b38_start_status".into(),params:vec![b(2)],instructions:status(),
                terminator:guard(12,"b38_start_decode",vec![2])},
            Block{id:"b38_start_decode".into(),params:vec![b(2)],instructions:{
                let mut v=decode(95);v.extend([i(18,literal(b"")),i(84,literal(b"")),
                    i(101,literal(b"")),i(90,Op::ConstU32(0))]);v
            },terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
            Block{id:"b38_end_read".into(),params:vec![u(95),u(91)],
                instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:read("b38_end_status",vec![95,91])},
            Block{id:"b38_end_status".into(),params:vec![u(95),u(91),b(2)],instructions:status(),
                terminator:guard(12,"b38_measure",vec![95,91,2])},
            Block{id:"b38_measure".into(),params:vec![u(95),u(91),b(2)],instructions:{
                let mut v=decode(92);v.extend([i(93,Op::Add(95,91)),i(94,Op::Sub(93,92)),
                    i(96,Op::Sub(94,91)),i(97,Op::ConstU32(0x80000000)),i(98,Op::And(96,97)),
                    i(99,Op::ConstU32(0)),i(100,Op::EqU32(98,99))]);v
            },terminator:Terminator::Branch{condition:100,if_true:"b38_report".into(),true_args:vec![95,92,91,94,96],
                if_false:"b38_report".into(),false_args:vec![95,92,91,94,99]}},
            Block{id:"b38_report".into(),params:vec![u(95),u(92),u(91),u(94),u(96)],instructions:vec![
                i(10,Op::PackU16Le(95)),i(11,Op::PackU16Le(92)),i(12,Op::PackU16Le(91)),
                i(13,Op::PackU16Le(94)),i(14,Op::PackU16Le(96)),i(15,Op::Concat4(10,11,12,13)),
                i(16,Op::Concat(15,14))],terminator:Terminator::Return{value:16}}
        ]);
        root.validate().expect("B38a calibration graph");root
    }

    #[test]
    fn s29_b38_paid_calibration_native(){
        let old=b38_initial_policy();let old_hash=old.content_hash().unwrap();
        let root=b38_calibration_root();let hash=root.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");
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
            let mut fees=0u64;let mut credit=0u64;let mut expired=0u64;
            let mut stop=None;let mut paid=0;let mut observations=vec![];
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(B38_POLICY_REG.into(),old_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let action=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));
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
                        let data:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let balance=data["a_available"].as_u64().unwrap();
                        assert_eq!(balance,startup+credit-fees);
                        assert_eq!(paid,observations.len());
                        observations.push((w.state.step-1,balance,fees,credit));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert_eq!(paid,0);assert_eq!(observations.len(),1);
                        let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);
                        assert_eq!(key,&format!("/self/artifact-result/{}","02".repeat(16)));
                        assert_eq!(r.a_credited,price);paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected B38 calibration action"),
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            let mut report=None;
            if stop.is_none()&&w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){
                let Some(Value::Bytes(raw))=&w.state.organisms[&ORGANISM_ID].last_return else{panic!("calibration return type")};
                if raw.is_empty(){println!("B38_CALIBRATION_UNKNOWN price_A={price}");}
                else{
                    assert_eq!(observations.len(),2);assert_eq!(paid,1);assert_eq!(raw.len(),10);
                    let (s0,b0,f0,c0)=observations[0];let (s1,b1,f1,c1)=observations[1];
                    assert!(s0<s1&&s1<128);assert_eq!(c0,0);assert_eq!(c1,price);
                    let measured=f1-f0;let audit_fee=w.audit.iter().filter(|a|a.step>s0&&a.step<=s1)
                        .map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
                    assert_eq!(measured,audit_fee);
                    let threshold=measured.saturating_sub(price);
                    let got=raw.chunks_exact(2).map(|x|u16::from_le_bytes([x[0],x[1]]) as u64).collect::<Vec<_>>();
                    assert_eq!(got,vec![b0,b1,price,measured,threshold]);
                    report=Some((measured,threshold));
                    println!("B38_CALIBRATION_INTERVAL price_A={price} first_step={s0} last_step={s1} B0={b0} B1={b1} D_A={measured} threshold_A={threshold} audit_A={audit_fee} return={got:?}");
                }
            }else if stop.is_none(){stop=Some(Code::Gas);}
            while w.state.step<=128{
                if w.state.step==128{expired=startup.saturating_sub(fees);}
                let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
            }
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B38_CALIBRATION_RESULT price_A={price} root={hash} initial_policy={old_hash} setup_A={setup} paid={paid} credit_A={credit} fees_A={fees} expired_A={expired} final_A={final_a} report={report:?} stop={stop:?} replay=true");
        }
    }
