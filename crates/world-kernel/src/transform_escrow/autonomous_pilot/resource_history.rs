

    // B35f: fixed policy, no experience, no extra installed helper, and
    // no knowledge of future version boundaries.
    fn turnover_fixed_root(cache:bool)->Program{
        let mut root=measured_observation_root(Some(if cache{2}else{1}));
        if cache{
            let blocks=&mut root.functions[0].blocks;
            let i=|id,op|Instruction{id,op};
            let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
            let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
            let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
            let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
            entry.instructions.pop(); // old eager version read
            entry.instructions.extend([i(84,literal(b"")),i(101,literal(b""))]);
            entry.terminator=Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]};
            blocks.retain(|b|!b.id.starts_with("fixed_"));
            let reply=blocks.iter_mut().find(|b|b.id=="future_version_reply").unwrap();
            reply.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))];
            reply.terminator=guard(12,"turnover_status",vec![18,84,101,95,90,81,85,2]);
            let params=||vec![b(18),b(84),b(101),u(95),u(90),b(81),b(85),b(2)];
            blocks.extend([
                block("turnover_status",params(),vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                    guard(12,"turnover_match",vec![18,84,101,95,90,81,85,2])),
                block("turnover_match",params(),vec![i(10,Op::EqBytes(84,2))],
                    Terminator::Branch{condition:10,if_true:"future_lookup".into(),true_args:vec![18,84,101,95,90,81,85,101],
                        if_false:"turnover_read".into(),false_args:vec![18,2,95,90,81,85]}),
                block("turnover_read",vec![b(18),b(84),u(95),u(90),b(81),b(85)],
                    vec![i(10,literal(b"/public/E001/compose"))],
                    Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"turnover_source".into(),next_args:vec![18,84,95,90,81,85]}),
                block("turnover_source",vec![b(18),b(84),u(95),u(90),b(81),b(85),b(2)],vec![],
                    Terminator::Jump{target:"future_lookup".into(),args:vec![18,84,2,95,90,81,85,2]})
            ]);
        }
        root.validate().expect("fixed turnover root");root
    }


    // B35g: one-way abandonment of caching on the first actual turnover.
    // No extra observation, counterfactual result or future schedule input.
    fn turnover_abandon_root()->Program{
        let mut root=turnover_fixed_root(true);
        let direct=turnover_fixed_root(false);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let bind=blocks.iter_mut().find(|b|b.id=="future_bind").unwrap();
        bind.instructions.extend([i(13,Op::ConstU32(1)),i(14,Op::EqU32(95,13))]);
        bind.terminator=Terminator::Branch{condition:14,if_true:"future_version".into(),
            true_args:vec![18,84,101,95,90,81,85],if_false:"future_source".into(),
            false_args:vec![18,84,101,95,90,81,85]};
        blocks.push(direct.functions[0].blocks.iter().find(|b|b.id=="future_source").unwrap().clone());
        let m=blocks.iter_mut().find(|b|b.id=="turnover_match").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut m.terminator{
            *if_false="turnover_decide".into();*false_args=vec![18,84,95,90,81,85,2];
        }else{panic!("turnover match branch");}
        blocks.push(Block{id:"turnover_decide".into(),
            params:vec![b(18),b(84),u(95),u(90),b(81),b(85),b(2)],
            instructions:vec![i(10,Op::Len(84)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11)),i(13,literal(b""))],
            // Empty prior binding is ordinary cold start, not a turnover.
            // On actual mismatch clear the binding and cache, set policy=0,
            // and produce this and subsequent tasks from fresh reads.
            terminator:Terminator::Branch{condition:12,if_true:"turnover_read".into(),
                true_args:vec![18,2,95,90,81,85],if_false:"future_source".into(),
                false_args:vec![18,13,13,11,90,81,85]}});
        root.validate().expect("turnover abandonment root");root
    }

    // B36b: known pre-expiry single-payment history; no new world sensor.
    fn resource_credit_inference_root()->Program{
        let mut root=turnover_fixed_root(false);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        header.terminator=Terminator::Jump{target:"future_offer".into(),args:vec![18,84,101,95,90]};
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.instructions=vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
            i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))];
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"resource_infer_read".into(),false_args:vec![11]};
        blocks.extend([
            Block{id:"resource_infer_read".into(),params:vec![u(91)],
                instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"resource_infer_status".into(),next_args:vec![91]}},
            Block{id:"resource_infer_status".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"resource_infer_report".into(),true_args:vec![91,2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"resource_infer_report".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(13,Op::Slice(2,11,12)),
                    i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),i(16,Op::Sub(15,91)),
                    i(17,Op::PackU16Le(91)),i(19,Op::PackU16Le(16)),i(18,Op::Concat(17,19))],
                terminator:Terminator::Jump{target:"done".into(),args:vec![18]}}
        ]);
        root.validate().expect("resource inference root");root
    }

    #[test]
    fn s29_resource_credit_inference_native(){resource_credit_history_matrix(false);}

    #[test]
    fn s29_resource_missing_history_native(){resource_credit_history_matrix(true);}

    fn resource_credit_history_matrix(missing_history:bool){
        let root=resource_credit_inference_root();let hash=root.content_hash().unwrap();
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        let mut observations=vec![];
        let cases=if missing_history{[(12000u64,1000u64,100u64),(11900,1000,200)]}
            else{[(12000,1000,0),(11900,1100,0)]};
        let mut reports=vec![];
        for (startup,price,prior) in cases{
            let demand=TableDemand{nonce:[1;16],tag:7,version:7,price};
            let mut demands=vec![demand.clone()];
            let earlier=TableDemand{nonce:[2;16],tag:11,version:7,price:prior};
            if missing_history{demands.insert(0,earlier.clone());}
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],demands,price+prior).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            if missing_history{
                let mut receipt=earlier.nonce.to_vec();
                receipt.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==earlier.tag).unwrap()[3..]);
                let key=format!("/self/artifact-result/{}",earlier.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
                let action=Action::Write{actor:ORGANISM_ID,key,bytes:receipt,expected_version:None};
                let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,prior);assert_eq!(r.gas_charged,5);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(prior));
                assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            }
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let action=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));assert_eq!(r.code,Code::Ok);
            }
            let mut fees=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut credit=prior;let mut observed=None;let mut paid=0;
            while w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert!(fees<startup);assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup+credit-fees);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(credit));
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(paid,1);assert_eq!(r.gas_charged,2);assert!(observed.is_none());
                        let status:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(status["a_available"].as_u64(),Some(startup+price+prior-fees));
                        observed=Some((r.payload.clone(),startup-fees,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",demand.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected action")
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(w.state.step<128);assert_eq!(paid,1);assert_eq!(credit,price+prior);
            let (payload,quota_at_read,read_fees)=observed.unwrap();
            let inferred_quota=quota_at_read+prior;
            let mut expected_report=(price as u16).to_le_bytes().to_vec();expected_report.extend((inferred_quota as u16).to_le_bytes());
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(expected_report.clone())));
            assert_eq!(credit-price,inferred_quota-quota_at_read);
            reports.push(expected_report.clone());
            let expired=startup-fees;
            while w.state.step<=128{assert_eq!(w.tick(None),replay.tick(None));}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,credit);
            let action=Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()};
            let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,credit-2);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(startup+credit,fees+expired+2+credit-2);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RESOURCE_CREDIT_INFERENCE missing_history={missing_history} startup_A={startup} credit_A={credit} prior_A={prior} observed={} inferred_earned_A={price} inferred_quota_A={inferred_quota} actual_earned_A={credit} actual_quota_A={quota_at_read} report={expected_report:?} fees_at_read_A={read_fees} tail_A={} expired_A={expired} final_A={} root={hash} replay=true",String::from_utf8_lossy(&payload),fees-read_fees,credit-2);
            observations.push(payload);
        }
        assert_eq!(observations[0],observations[1]);
        if missing_history{assert_eq!(reports[0],reports[1]);}else{assert_ne!(reports[0],reports[1]);}
    }

    const RESOURCE_HISTORY:&str="/self/resource-history";
    const RESOURCE_HISTORY_ISOLATED:&str="/self/resource-historx";

    fn resource_history_writer_root()->Program{
        let mut root=resource_credit_inference_root();
        let blocks=&mut root.functions[0].blocks;
        blocks.retain(|b|!b.id.starts_with("resource_infer_"));
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"history_range".into(),false_args:vec![11]};
        // Check the value really fits the deliberately bounded one-byte record.
        blocks.extend([
            Block{id:"history_range".into(),params:vec![u(91)],
                instructions:vec![i(10,Op::ConstU32(255)),i(11,Op::And(91,10)),i(12,Op::EqU32(91,11))],
                terminator:Terminator::Branch{condition:12,if_true:"history_save".into(),true_args:vec![91],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"history_save".into(),params:vec![u(91)],
                instructions:vec![i(10,literal(RESOURCE_HISTORY.as_bytes())),i(18,Op::PackByte(91)),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,18,12],next:"history_saved".into(),next_args:vec![18]}},
            Block{id:"history_saved".into(),params:vec![b(18),b(2)],
                instructions:vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"done".into(),true_args:vec![18],if_false:"failed".into(),false_args:vec![]}}
        ]);
        root.validate().expect("resource history writer");root
    }

    fn resource_history_consumer_root()->Program{
        let mut root=resource_credit_inference_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"history_read".into(),false_args:vec![11]};
        blocks.extend([
            Block{id:"history_read".into(),params:vec![u(91)],
                instructions:vec![i(10,literal(RESOURCE_HISTORY.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"history_length".into(),next_args:vec![91]}},
            Block{id:"history_length".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"history_status".into(),true_args:vec![91,2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"history_status".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"history_add".into(),true_args:vec![91,2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"history_add".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ByteAt(2,10)),i(12,Op::Add(91,11))],
                terminator:Terminator::Jump{target:"resource_infer_read".into(),args:vec![12]}}
        ]);
        root.validate().expect("resource history consumer");root
    }

    // B36f: explicit knowledge of the finite carrying contract, not learned.
    fn resource_history_phase_root()->Program{
        let mut root=resource_history_consumer_root();
        let blocks=&mut root.functions[0].blocks;
        blocks.retain(|b|!b.id.starts_with("resource_infer_"));
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let branch=|condition,yes:&str,ya,no:&str,na|Terminator::Branch{condition,if_true:yes.into(),true_args:ya,if_false:no.into(),false_args:na};
        blocks.extend([
            Block{id:"resource_infer_read".into(),params:vec![u(91)],instructions:vec![],
                terminator:Terminator::Yield{call:WorldCall::Observe,args:vec![],next:"phase_status".into(),next_args:vec![91]}},
            Block{id:"phase_status".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:branch(13,"phase_decode",vec![91,2],"failed",vec![])},
            Block{id:"phase_decode".into(),params:vec![u(91),b(2)],
                instructions:vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::ConstU32(0)),i(13,Op::ConstU32(1)),
                    i(14,Op::JsonIndex(11,12)),i(15,Op::JsonIndex(11,13)),
                    i(16,literal(b"{\"v\":")),i(17,literal(b"}")),i(20,literal(b"v")),
                    i(21,Op::Concat(16,14)),i(22,Op::Concat(21,17)),i(23,Op::JsonFieldU32(22,20)),
                    i(24,Op::Concat(16,15)),i(25,Op::Concat(24,17)),i(26,Op::JsonFieldU32(25,20)),
                    i(27,Op::ConstU32(128)),i(28,Op::Div(23,27)),i(29,Op::EqU32(28,12))],
                terminator:branch(29,"phase_before",vec![91,26],"phase_after",vec![26])},
            Block{id:"phase_before".into(),params:vec![u(91),u(26)],
                instructions:vec![i(10,Op::Sub(26,91)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                    i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                terminator:branch(14,"phase_report",vec![91,10],"failed",vec![])},
            Block{id:"phase_after".into(),params:vec![u(26)],instructions:vec![i(10,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"phase_report".into(),args:vec![26,10]}},
            Block{id:"phase_report".into(),params:vec![u(91),u(26)],
                instructions:vec![i(17,Op::PackU16Le(91)),i(19,Op::PackU16Le(26)),i(18,Op::Concat(17,19))],
                terminator:Terminator::Jump{target:"done".into(),args:vec![18]}}
        ]);
        root.validate().expect("phase conditioned resource root");root
    }

    // B36g: under the finite non-replenishing quota-first contract,
    // positive temporary quota implies no earned A has ever been spent.
    // Thus earned=min(total, cumulative_credit), quota=total-earned.
    // No tick, expiry constant or additional world observation is needed.
    fn resource_history_balance_root()->Program{
        let mut root=resource_history_consumer_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let u=|id|Param{id,ty:Type::U32};
        let report=blocks.iter_mut().find(|b|b.id=="resource_infer_report").unwrap();
        let decoded=report.instructions.iter().position(|i|i.id==15).expect("decoded balance");
        report.instructions.truncate(decoded+1); // retain through a_available extraction
        assert_eq!(report.instructions.last().unwrap().id,15);
        report.instructions.extend([i(16,Op::Sub(15,91)),i(17,Op::ConstU32(0x80000000)),
            i(19,Op::And(16,17)),i(20,Op::ConstU32(0)),i(21,Op::EqU32(19,20))]);
        report.terminator=Terminator::Branch{condition:21,if_true:"balance_pack".into(),true_args:vec![91,16],
            if_false:"balance_pack".into(),false_args:vec![15,20]};
        blocks.push(Block{id:"balance_pack".into(),params:vec![u(91),u(26)],
            instructions:vec![i(17,Op::PackU16Le(91)),i(19,Op::PackU16Le(26)),i(18,Op::Concat(17,19))],
            terminator:Terminator::Jump{target:"done".into(),args:vec![18]}});
        assert!(blocks.iter().all(|b|!matches!(&b.terminator,Terminator::Yield{call:WorldCall::Observe,..})));
        assert!(blocks.iter().filter(|b|b.id.starts_with("resource_infer_")||b.id=="balance_pack")
            .flat_map(|b|b.instructions.iter()).all(|i|!matches!(&i.op,Op::ConstU32(128))));
        root.validate().expect("phase-free resource root");root
    }

    #[test]
    fn s29_resource_history_balance_native(){
        for crossing in [false,true]{resource_history_matrix(crossing,true,true);}
    }

    #[test]
    fn s29_resource_history_phase_native(){
        for crossing in [false,true]{resource_history_handoff_matrix(crossing,true);}
    }

    #[test]
    fn s29_resource_history_handoff_native(){resource_history_handoff_matrix(false,false);}

    #[test]
    fn s29_resource_history_expiry_native(){resource_history_handoff_matrix(true,false);}

    fn resource_history_handoff_matrix(crossing:bool,phase_aware:bool){
        resource_history_matrix(crossing,phase_aware,false);
    }

    fn resource_history_matrix(crossing:bool,phase_aware:bool,balance_only:bool){
        resource_history_quota_matrix(crossing,phase_aware,balance_only,false);
    }

    #[test]
    fn s29_resource_history_early_exhaustion_native(){
        resource_history_quota_matrix(false,true,true,true);
    }

    fn resource_history_quota_matrix(crossing:bool,phase_aware:bool,balance_only:bool,early_exhaustion:bool){
        assert!(!early_exhaustion||(!crossing&&balance_only));
        let writer=resource_history_writer_root();let consumer=if balance_only{resource_history_balance_root()}else if phase_aware{resource_history_phase_root()}else{resource_history_consumer_root()};
        let wh=writer.content_hash().unwrap();let ch=consumer.content_hash().unwrap();
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        let cases=if early_exhaustion{[(1280u64,100u64),(1250,200)]}else{[(12000u64,100u64),(11900,200)]};
        for (startup,prior) in cases{
            let demands=vec![TableDemand{nonce:[2;16],tag:11,version:7,price:prior},
                TableDemand{nonce:[1;16],tag:7,version:7,price:1000}];
            let mut matched_prefix=None;
            for &isolate in if crossing&&!phase_aware{&[false][..]}else{&[false,true][..]}{
                let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                    vec![source.clone()],demands.clone(),prior+1000).unwrap();
                w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                for (key,bytes) in [(format!("/self/versions/{wh}"),writer.canonical_bytes()),
                    (format!("/self/versions/{ch}"),consumer.canonical_bytes()),("/self/active".into(),wh.as_bytes().to_vec())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                }
                let mut fees=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let setup=fees;let mut credit=0u64;let mut paid=0usize;
                let mut record_writes=0;let mut record_reads=0;let mut observed=None;let mut switch_fee=0;
                let mut expired=0u64;let mut paused=false;let mut fault_fee=None;
                let mut exhausted_at=None;
                for phase in 0..2{
                    if phase==1{
                        if isolate{
                            for world in [&mut w,&mut replay]{
                                let gas=world.state.nodes[&NodeId::A].gas_available;
                                let space=world.state.organisms[&ORGANISM_ID].storage_used;
                                let payer=world.state.table_escrow.as_ref().unwrap().remaining_a;
                                let obj=world.state.objects.remove(RESOURCE_HISTORY).expect("paid history record");
                                assert_eq!(obj.owner,ORGANISM_ID);assert_eq!(obj.bytes,vec![prior as u8]);assert_eq!(obj.version,0);
                                assert!(world.state.objects.insert(RESOURCE_HISTORY_ISOLATED.into(),obj).is_none());
                                world.state.version_ref_index=None;
                                assert_eq!(world.state.nodes[&NodeId::A].gas_available,gas);
                                assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                                assert_eq!(world.state.table_escrow.as_ref().unwrap().remaining_a,payer);
                            }
                        }
                        let a=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:ch.as_bytes().to_vec(),
                            expected_version:Some(w.state.objects["/self/active"].version)};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                        switch_fee=r.gas_charged+r.vm_gas_charged;fees+=switch_fee;
                        let host=&w.state.organisms[&ORGANISM_ID];
                        assert!(host.vm_continuation.is_none()&&host.pending_feedback.is_none()&&host.last_return.is_none());
                        assert_eq!(host.active_program_hash.as_deref(),Some(ch.as_str()));
                    }
                    while w.state.step < (if crossing{256}else{128}){
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                        let quota=if paused{0}else{if !early_exhaustion{assert!(fees<startup);}startup.saturating_sub(fees)};
                        if early_exhaustion&&quota==0&&exhausted_at.is_none(){exhausted_at=Some((w.state.step-1,paid,fees));}
                        let balance=startup+credit-fees-expired;
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,balance);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(balance-quota));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,prior+1000-credit);
                        if r.code==Code::InvalidCode{
                            assert!(crossing&&!phase_aware&&paused&&phase==1&&paid==2&&observed.is_some());
                            assert!(w.audit.last().unwrap().action.is_none());assert_eq!(r.a_credited,0);
                            assert!(r.vm_gas_charged>0);fault_fee=Some(r.gas_charged+r.vm_gas_charged);
                            break;
                        }
                        match &w.audit.last().unwrap().action{
                            Some(Action::Write{key,bytes,expected_version,..}) if key==RESOURCE_HISTORY=>{
                                assert_eq!(phase,0);assert_eq!(paid,1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                                assert_eq!(bytes,&vec![prior as u8]);assert_eq!(*expected_version,None);record_writes+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..})=>{
                                let d=&demands[paid];let mut expected=d.nonce.to_vec();
                                expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,d.price);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                paid+=1;
                            },
                            Some(Action::Read{key,..}) if key==RESOURCE_HISTORY=>{
                                assert_eq!(phase,1);assert_eq!(paid,2);record_reads+=1;
                                if isolate{assert_eq!(r.code,Code::NotFound);}else{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,vec![prior as u8]);}
                            },
                            Some(Action::Observe{..})=>{
                                assert!(phase_aware&&!balance_only&&!isolate&&!early_exhaustion);assert_eq!(paid,2);assert!(observed.is_none());
                                assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,1);
                                let value:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                                assert_eq!(value[0].as_u64(),Some(w.state.step-1));
                                assert_eq!(value[1].as_u64(),Some(balance));
                                observed=Some((quota,fees));
                                if crossing{assert!(paused);assert!(balance<credit);}
                            },
                            Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                                assert_eq!(r.code,Code::Ok);assert!(!isolate);assert_eq!(paid,2);assert!(observed.is_none());
                                let value:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                                assert_eq!(value["a_available"].as_u64(),Some(balance));
                                observed=Some((quota,fees));
                                if crossing{assert!(paused);assert!(balance<credit);}
                                if early_exhaustion{assert_eq!(quota,0);assert!(balance<credit);assert!(w.state.step<=128);}
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,source.bytes);},
                            Some(Action::Read{key,..})=>{assert_eq!(key,OFFER);assert_eq!(r.code,Code::Ok);},
                            None=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);},_=>panic!("unexpected history action")
                        }
                        if crossing&&phase==1&&record_reads==1&&!paused{
                            assert!(w.state.step<128);assert_eq!(paid,2);
                            let h=&w.state.organisms[&ORGANISM_ID];
                            let old_feedback=h.pending_feedback.clone();
                            let old_cont=serde_json::to_vec(&h.vm_continuation).unwrap();
                            assert!(old_feedback.is_some());
                            expired=startup-fees;
                            while w.state.step<=128{
                                let idle=w.tick(None);assert_eq!(idle,replay.tick(None));assert_eq!(idle.code,Code::Ok);
                                assert_eq!(idle.gas_charged+idle.vm_gas_charged+idle.a_credited,0);
                            }
                            let h=&w.state.organisms[&ORGANISM_ID];
                            assert_eq!(old_feedback,h.pending_feedback);
                            assert_eq!(old_cont,serde_json::to_vec(&h.vm_continuation).unwrap());
                            assert_eq!(w.state.nodes[&NodeId::A].gas_available,credit);
                            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(credit));
                            paused=true;
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    if crossing&&phase==1{assert!(paused);assert_eq!(fault_fee.is_some(),!phase_aware);assert!(w.state.step<256);}
                    else{assert!(w.state.step<128);}
                    assert_eq!(paid,phase+1);
                    if phase==0{
                        assert_eq!(record_writes,1);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![prior as u8])));
                        let prefix=(fees,w.state.step);
                        if let Some(old)=matched_prefix{assert_eq!(prefix,old);}else{matched_prefix=Some(prefix);}
                    }
                }
                assert_eq!(record_reads,1);assert_eq!(credit,prior+1000);
                let mut report=vec![];
                if crossing&&!phase_aware{
                    let (quota,at_read)=observed.unwrap();
                    assert_eq!(quota,0);assert!(startup+credit-at_read-expired<credit);
                    assert!(w.state.organisms[&ORGANISM_ID].last_return.is_none());
                }else{
                    if !isolate{
                        let (quota,at_read)=observed.unwrap();
                        let earned_at_read=startup+credit-at_read-expired-quota;
                        report.extend((earned_at_read as u16).to_le_bytes());report.extend((quota as u16).to_le_bytes());
                    }else{assert!(observed.is_none());}
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report.clone())));
                    if !crossing{
                        expired=startup.saturating_sub(fees);
                        while w.state.step<=128{assert_eq!(w.tick(None),replay.tick(None));}
                    }
                }
                if early_exhaustion{assert!(exhausted_at.is_some());assert_eq!(expired,0);}
                let final_a=startup+credit-fees-expired;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
                assert_eq!(startup+credit,fees+expired+final_a);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_RESOURCE_HISTORY_HANDOFF startup_A={startup} prior_A={prior} isolate={isolate} paid={paid} credit_A={credit} setup_A={setup} switch_A={switch_fee} fees_A={fees} observed={observed:?} report={report:?} expired_A={expired} final_A={final_a} crossing={crossing} phase_aware={phase_aware} balance_only={balance_only} early_exhaustion={early_exhaustion} exhausted_at={exhausted_at:?} fault_fee={fault_fee:?} writer={wh} consumer={ch} replay=true");
            }
        }
    }
