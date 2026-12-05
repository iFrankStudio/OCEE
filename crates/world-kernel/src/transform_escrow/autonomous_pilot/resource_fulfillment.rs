
    // B37a: an actual optional third fulfillment, not just a report.
    // mode 0 uses temporary quota, 1 always continues, 2 always stops.
    fn resource_fulfillment_root(mode:u8)->Program{
        assert!(mode<=4);
        if mode>=3{
            let mut root=resource_fulfillment_root(0);
            let len=root.canonical_bytes().len();
            let report=root.functions[0].blocks.iter_mut().find(|b|b.id=="balance_pack").unwrap();
            let decision=report.instructions.last_mut().unwrap();
            assert_eq!(decision.id,15);
            decision.op=if mode==3{Op::EqU32(13,13)}else{Op::EqU32(10,12)};
            assert_eq!(root.canonical_bytes().len(),len);
            root.validate().expect("equal-information-cost ablation");
            return root;
        }
        let mut root=resource_history_balance_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        header.terminator=Terminator::RepeatBounded{limit:2,body:"future_offer".into(),body_args:vec![18,84,101,95,90],
            done:"fulfill_done".into(),done_args:vec![]};
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        // Register 90 is carried by the original production path; entry
        // sets it to 0. Optional third task sets it to 1.
        paid.instructions.extend([i(14,Op::ConstU32(1)),i(15,Op::EqU32(90,14))]);
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"fulfill_paid".into(),false_args:vec![11,15]};
        blocks.push(Block{id:"fulfill_paid".into(),params:vec![u(91),Param{id:15,ty:Type::Bool}],
            instructions:vec![],terminator:Terminator::Branch{condition:15,if_true:"fulfill_done".into(),true_args:vec![],
                if_false:match mode{0=>"history_read",1=>"fulfill_continue",_=>"fulfill_done"}.into(),
                false_args:if mode==0{vec![91]}else{vec![]}}});
        if mode==0{
            let report=blocks.iter_mut().find(|b|b.id=="balance_pack").unwrap();
            report.instructions=vec![i(10,Op::ConstU32(256)),i(11,Op::Sub(26,10)),
                i(12,Op::ConstU32(0x80000000)),i(13,Op::And(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))];
            report.terminator=Terminator::Branch{condition:15,if_true:"fulfill_continue".into(),true_args:vec![],
                if_false:"fulfill_done".into(),false_args:vec![]};
        }else{
            blocks.retain(|b|!b.id.starts_with("history_")&&!b.id.starts_with("resource_infer_")&&b.id!="balance_pack");
        }
        // Retain the old return block as a statically reachable target only
        // if needed; no extra sample production or host input.
        blocks.retain(|b|b.id!="done");
        blocks.push(Block{id:"fulfill_done".into(),params:vec![],instructions:vec![i(18,literal(b""))],
            terminator:Terminator::Return{value:18}});
        if mode!=2{
            blocks.push(Block{id:"fulfill_continue".into(),params:vec![],
                instructions:vec![i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),
                    i(95,Op::ConstU32(0)),i(90,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}});
        }
        root.validate().expect("resource fulfillment root");root
    }

    // B37e: single active graph; register 95 carries actual credited income
    // across the first two direct-production iterations, 90 counts payments.
    fn single_resource_fulfillment_root(mode:u8,optional:usize)->Program{
        assert!(mode<=14);assert!(matches!(optional,1|3));assert!(mode<=4||optional==3);
        if mode==13{
            let mut root=single_resource_fulfillment_root(11,optional);
            let phase=single_resource_fulfillment_root(12,optional);
            let blocks=&mut root.functions[0].blocks;
            let decide=blocks.iter_mut().find(|b|b.id=="early_decide").unwrap();
            if let Terminator::Branch{if_true,..}=&mut decide.terminator{*if_true="phase_observe".into();}
            else{panic!("combined early branch");}
            blocks.extend(phase.functions[0].blocks.iter().filter(|b|matches!(b.id.as_str(),"phase_observe"|"phase_status"|"phase_decode")).cloned());
            root.validate().expect("combined early and phase control");return root;
        }
        if mode==12{
            let mut root=single_resource_fulfillment_root(1,optional);
            let blocks=&mut root.functions[0].blocks;
            let i=|id,op|Instruction{id,op};
            let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
            let state=||vec![b(18),b(84),b(101),u(95),u(90)];
            let args=||vec![18,84,101,95,90];
            let feedback=||{let mut p=state();p.push(b(2));p};
            let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
            if let Terminator::Branch{if_false,false_args,..}=&mut paid.terminator{
                *if_false="phase_paid".into();*false_args=vec![18,84,101,95,91];
            }else{panic!("phase paid branch");}
            blocks.extend([
                Block{id:"phase_paid".into(),params:state(),
                    instructions:vec![i(10,Op::ConstU32(2)),i(11,Op::EqU32(90,10))],
                    terminator:Terminator::Branch{condition:11,if_true:"phase_observe".into(),true_args:args(),
                        if_false:"future_header".into(),false_args:args()}},
                Block{id:"phase_observe".into(),params:state(),instructions:vec![],
                    terminator:Terminator::Yield{call:WorldCall::Observe,args:vec![],next:"phase_status".into(),next_args:args()}},
                Block{id:"phase_status".into(),params:feedback(),
                    instructions:vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"phase_decode".into(),true_args:vec![18,84,101,95,90,2],
                        if_false:"failed".into(),false_args:vec![]}},
                Block{id:"phase_decode".into(),params:feedback(),
                    instructions:vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::ConstU32(0)),
                        i(14,Op::JsonIndex(11,12)),i(16,literal(b"{\"v\":")),i(17,literal(b"}")),i(20,literal(b"v")),
                        i(21,Op::Concat(16,14)),i(22,Op::Concat(21,17)),i(23,Op::JsonFieldU32(22,20)),
                        i(27,Op::ConstU32(128)),i(28,Op::Div(23,27)),i(29,Op::EqU32(28,12))],
                    terminator:Terminator::Branch{condition:29,if_true:"future_header".into(),true_args:args(),
                        if_false:"done".into(),false_args:vec![18]}}
            ]);
            root.validate().expect("phase-only resource control");return root;
        }
        if mode==11{
            let mut root=single_resource_fulfillment_root(1,optional);
            let blocks=&mut root.functions[0].blocks;
            let i=|id,op|Instruction{id,op};
            let u=|id|Param{id,ty:Type::U32};
            let b=|id|Param{id,ty:Type::Bytes};
            let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
            entry.instructions=vec![i(10,literal(b"/sys/resource-status"))];
            entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"early_status".into(),next_args:vec![]};
            let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
            if let Terminator::Branch{if_false,false_args,..}=&mut paid.terminator{
                *if_false="early_paid".into();*false_args=vec![18,84,101,95,91];
            }else{panic!("early paid branch");}
            blocks.extend([
                Block{id:"early_status".into(),params:vec![b(2)],
                    instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"early_report".into(),true_args:vec![2],
                        if_false:"failed".into(),false_args:vec![]}},
                Block{id:"early_report".into(),params:vec![b(2)],
                    instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                        i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),
                        i(16,Op::ConstU32(700)),i(17,Op::Sub(15,16)),i(19,Op::ConstU32(0x80000000)),
                        i(20,Op::And(17,19)),i(21,Op::ConstU32(0)),i(22,Op::EqU32(20,21))],
                    terminator:Terminator::Branch{condition:22,if_true:"early_init".into(),true_args:vec![11],
                        if_false:"early_init".into(),false_args:vec![21]}},
                Block{id:"early_init".into(),params:vec![u(95)],
                    instructions:vec![i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b"")),i(90,Op::ConstU32(0))],
                    terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
                Block{id:"early_paid".into(),params:vec![b(18),b(84),b(101),u(95),u(90)],
                    instructions:vec![i(10,Op::ConstU32(2)),i(11,Op::EqU32(90,10))],
                    terminator:Terminator::Branch{condition:11,if_true:"early_decide".into(),true_args:vec![18,84,101,95,90],
                        if_false:"future_header".into(),false_args:vec![18,84,101,95,90]}},
                Block{id:"early_decide".into(),params:vec![b(18),b(84),b(101),u(95),u(90)],
                    instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(95,10))],
                    terminator:Terminator::Branch{condition:11,if_true:"future_header".into(),true_args:vec![18,84,101,95,90],
                        if_false:"done".into(),false_args:vec![18]}}
            ]);
            root.validate().expect("early resource control");return root;
        }
        if matches!(mode,1|2|5|6){
            let mut root=turnover_fixed_root(false);
            let header=root.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=match mode{1=>(2+optional) as u32,2=>2,5=>3,6=>4,_=>unreachable!()};}else{panic!("single fixed header");}
            root.validate().unwrap();return root;
        }
        let mut root=resource_fulfillment_root(if mode>=7{0}else{mode});
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let u=|id|Param{id,ty:Type::U32};
        blocks.retain(|b|!b.id.starts_with("history_")&&b.id!="fulfill_paid");
        let header=blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=(2+optional) as u32;}else{panic!("single adaptive header");}
        let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
        paid.instructions.truncate(4); // true a_credited and nonzero guard
        paid.instructions.extend([i(14,Op::ConstU32(1)),i(92,Op::Add(90,14)),i(93,Op::Add(95,11))]);
        paid.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
            if_false:"single_paid".into(),false_args:vec![92,93]};
        blocks.extend([
            Block{id:"single_paid".into(),params:vec![u(90),u(95)],
                instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"single_next".into(),true_args:vec![90,95],
                    if_false:"single_decide".into(),false_args:vec![90,95]}},
            Block{id:"single_next".into(),params:vec![u(90),u(95)],
                instructions:vec![i(18,literal(b"")),i(84,literal(b"")),i(101,literal(b""))],
                terminator:Terminator::Jump{target:"future_header".into(),args:vec![18,84,101,95,90]}},
            Block{id:"single_decide".into(),params:vec![u(90),u(95)],
                instructions:vec![i(10,Op::ConstU32(2)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"resource_infer_read".into(),true_args:vec![95],
                    if_false:if optional==1{"fulfill_done"}else{"single_next"}.into(),false_args:if optional==1{vec![]}else{vec![90,95]}}}
        ]);
        let next=blocks.iter_mut().find(|b|b.id=="fulfill_continue").unwrap();
        // The final third task needs no subsequent income decision.
        next.instructions.iter_mut().find(|i|i.id==90).unwrap().op=Op::ConstU32(2);
        // B37i: remove rather than merely ignore costly information.
        if matches!(mode,7|8){
            let paid=blocks.iter_mut().find(|b|b.id=="future_paid").unwrap();
            assert_eq!(paid.instructions.pop().unwrap().id,93);
            if let Terminator::Branch{false_args,..}=&mut paid.terminator{*false_args=vec![92,95];}
            else{panic!("paid branch");}
            blocks.retain(|b|b.id!="balance_pack");
            let report=blocks.iter_mut().find(|b|b.id=="resource_infer_report").unwrap();
            let decoded=report.instructions.iter().position(|i|i.id==15).unwrap();
            report.instructions.truncate(decoded+1);
            report.instructions.extend([i(16,Op::ConstU32(if mode==7{1800}else{2400})),
                i(17,Op::Sub(15,16)),i(19,Op::ConstU32(0x80000000)),i(20,Op::And(17,19)),
                i(21,Op::ConstU32(0)),i(22,Op::EqU32(20,21))]);
            report.terminator=Terminator::Branch{condition:22,if_true:"fulfill_continue".into(),true_args:vec![],
                if_false:"fulfill_done".into(),false_args:vec![]};
        }
        if matches!(mode,9|10){
            blocks.retain(|b|!b.id.starts_with("resource_infer_")&&b.id!="balance_pack");
            let decide=blocks.iter_mut().find(|b|b.id=="single_decide").unwrap();
            if let Terminator::Branch{if_true,..}=&mut decide.terminator{*if_true="income_compare".into();}
            else{panic!("income branch");}
            blocks.push(Block{id:"income_compare".into(),params:vec![u(91)],
                instructions:vec![i(10,Op::ConstU32(1675)),i(11,Op::Sub(91,10)),i(12,Op::ConstU32(0x80000000)),
                    i(13,Op::And(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))],
                terminator:Terminator::Branch{condition:15,
                    if_true:if mode==9{"fulfill_continue"}else{"fulfill_done"}.into(),true_args:vec![],
                    if_false:if mode==9{"fulfill_done"}else{"fulfill_continue"}.into(),false_args:vec![]}});
        }
        if mode==14{
            blocks.retain(|b|b.id!="balance_pack");
            let report=blocks.iter_mut().find(|b|b.id=="resource_infer_report").unwrap();
            let decoded=report.instructions.iter().position(|i|i.id==15).unwrap();
            report.instructions.truncate(decoded+1);
            // Within the fixture's small-value domain, signed B-C-256 >= 0
            // is equivalent to max(B-C,0) >= 256.
            report.instructions.extend([i(16,Op::Sub(15,91)),i(17,Op::ConstU32(256)),i(19,Op::Sub(16,17)),
                i(20,Op::ConstU32(0x80000000)),i(21,Op::And(19,20)),i(22,Op::ConstU32(0)),i(23,Op::EqU32(21,22))]);
            report.terminator=Terminator::Branch{condition:23,if_true:"fulfill_continue".into(),true_args:vec![],
                if_false:"fulfill_done".into(),false_args:vec![]};
        }
        root.validate().expect("single continuous fulfillment");root
    }

    #[test]
    fn s29_resource_fulfillment_native(){resource_fulfillment_matrix(&[(12000,1000),(1450,1000)],&[0,1,2],false,1);}

    #[test]
    fn s29_resource_fulfillment_crossover_native(){resource_fulfillment_matrix(&[(1200,1000),(1260,1000),(1320,1000)],&[0,1,2],false,1);}

    #[test]
    fn s29_resource_fulfillment_matched_total_native(){resource_fulfillment_matrix(&[(1700,1000),(1200,1500)],&[0,1,2],false,1);}

    #[test]
    fn s29_resource_fulfillment_equal_information_native(){resource_fulfillment_matrix(&[(1700,1000),(1200,1500)],&[0,3,4],false,1);}

    #[test]
    fn s29_resource_fulfillment_single_root_native(){resource_fulfillment_matrix(&[(1700,1000),(1200,1500)],&[0,1,2,3,4],true,1);}

    #[test]
    fn s29_resource_fulfillment_single_scarce_native(){resource_fulfillment_matrix(&[(1700,1000),(750,1950)],&[0,1,2,3,4],true,1);}

    #[test]
    fn s29_resource_fulfillment_batch_native(){resource_fulfillment_matrix(&[(1700,1000),(750,1950)],&[0,1,2,3,4],true,3);}

    #[test]
    fn s29_resource_fulfillment_factorial_native(){resource_fulfillment_matrix(&[(1700,1000),(1700,1950),(750,1000),(750,1950)],&[0,1,2,3,4,5,6],true,3);}

    #[test]
    fn s29_resource_fulfillment_cheap_information_native(){resource_fulfillment_matrix(&[(1700,1000),(1700,1950),(750,1000),(750,1950)],&[7,8,9,10],true,3);}

    #[test]
    fn s29_resource_fulfillment_early_information_native(){resource_fulfillment_matrix(&[(1700,1000),(1700,1950),(750,1000),(750,1950)],&[11],true,3);}

    #[test]
    fn s29_resource_fulfillment_expiry_native(){
        for pause in [false,true]{
            resource_fulfillment_matrix_intervention(&[(1700,1000)],&[0,11,1,2],true,3,pause);
        }
    }

    #[test]
    fn s29_resource_fulfillment_phase_controls_native(){
        for (startup,second,pause) in [(1700,1000,false),(1700,1000,true),(750,1950,false),(1700,1950,true)]{
            resource_fulfillment_matrix_intervention(&[(startup,second)],&[0,11,7,8,1,2,12],true,3,pause);
        }
    }

    #[test]
    fn s29_resource_fulfillment_combined_compact_native(){
        for (startup,second,pause) in [(1700,1000,false),(1700,1000,true),(750,1950,false),(1700,1950,true)]{
            resource_fulfillment_matrix_intervention(&[(startup,second)],&[13,14],true,3,pause);
        }
    }

    fn resource_fulfillment_matrix(environments:&[(u64,u64)],modes:&[u8],single:bool,optional:usize){
        resource_fulfillment_matrix_intervention(environments,modes,single,optional,false);
    }

    fn resource_fulfillment_matrix_intervention(environments:&[(u64,u64)],modes:&[u8],single:bool,optional:usize,pause:bool){
        resource_fulfillment_matrix_timed(environments,modes,single,optional,128,pause.then_some(129));
    }

    #[test]
    fn s29_resource_fulfillment_unknown_expiry_native(){
        for (epoch_length,resume_at) in [(64,65),(128,65),(128,129),(256,129)]{
            resource_fulfillment_matrix_timed(&[(1700,1000)],&[14,13,12,1,2],true,3,epoch_length,Some(resume_at));
        }
    }

    #[test]
    fn s29_resource_fulfillment_expiry_income_cross_native(){
        for (epoch_length,resume_at) in [(64,65),(128,65),(128,129),(256,129)]{
            resource_fulfillment_matrix_timed(&[(1700,1000),(1700,1950)],&[14,7,8,1,2],true,3,epoch_length,Some(resume_at));
        }
    }

    #[test]
    fn s29_resource_fulfillment_expiry_observation_alias_native(){
        // The 849A income difference is frozen from B37o's actual
        // 2021A vs 1172A cheap-sensor readings, not a fitted policy.
        let modes=[14,7,8,1,2,5,6];
        for (expired_epoch,live_epoch,resume_at) in [(64,128,65),(128,256,129)]{
            resource_fulfillment_matrix_timed(&[(1700,1849)],&modes,true,3,expired_epoch,Some(resume_at));
            resource_fulfillment_matrix_timed(&[(1700,1000)],&modes,true,3,live_epoch,Some(resume_at));
        }
    }

    fn resource_fulfillment_matrix_timed(environments:&[(u64,u64)],modes:&[u8],single:bool,optional:usize,epoch_length:u64,resume_at:Option<u64>){
        let pause=resume_at.is_some();
        assert!(optional==1||single);assert!(!pause||single);
        assert!(epoch_length>0);
        if let Some(resume)=resume_at{assert!(resume<2*epoch_length);}
        println!("S29_RESOURCE_FULFILLMENT_TIMING epoch_length={epoch_length} resume_at={resume_at:?}");
        let writer=resource_history_writer_root();let wh=writer.content_hash().unwrap();
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        for &(startup,second_price) in environments{
        let endowment=second_price+200+100*optional as u64;
        let mut demands=vec![TableDemand{nonce:[2;16],tag:11,version:7,price:200},
            TableDemand{nonce:[1;16],tag:7,version:7,price:second_price},
            TableDemand{nonce:[3;16],tag:3,version:7,price:100}];
        if optional==3{demands.extend([TableDemand{nonce:[4;16],tag:5,version:7,price:100},TableDemand{nonce:[5;16],tag:9,version:7,price:100}]);}
            let mut results=vec![];
            for &mode in modes{
                let observes=matches!(mode,0|3|4|7|8|11|13|14);
                let consumer=if single{single_resource_fulfillment_root(mode,optional)}else{resource_fulfillment_root(mode)};let ch=consumer.content_hash().unwrap();
                let config=Config{seed:129,epoch_length,a_gas_per_epoch:startup,..Config::default()};
                // B37n-r1: the production table constructor intentionally accepts
                // only 128-tick epochs. Preserve that gate; vary the test fixture
                // at genesis, before any grant, action, observation or snapshot.
                // This is a development-only out-of-contract configuration.
                if epoch_length!=128{
                    assert!(matches!(epoch_length,64|256));
                    assert!(matches!(World::with_carrying_table_escrow(config.clone(),
                        vec![source.clone()],demands.clone(),endowment),Err(Code::BadRequest)));
                }
                let mut w=World::with_carrying_table_escrow(Config{epoch_length:128,..config},
                    vec![source.clone()],demands.clone(),endowment).unwrap();
                assert_eq!(w.state.step,0);
                assert_eq!(w.state.last_granted_epoch,None);
                assert!(w.audit.is_empty());
                w.state.config.epoch_length=epoch_length;
                w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut credit=0u64;let mut paid=0usize;let mut stop=None;
                let installs=if single{vec![(format!("/self/versions/{ch}"),consumer.canonical_bytes()),("/self/active".into(),ch.as_bytes().to_vec())]}else{vec![(format!("/self/versions/{wh}"),writer.canonical_bytes()),
                    (format!("/self/versions/{ch}"),consumer.canonical_bytes()),("/self/active".into(),wh.as_bytes().to_vec())]};
                for (key,bytes) in installs{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                    fees+=r.gas_charged+r.vm_gas_charged;
                    if r.code!=Code::Ok{stop=Some(r.code);break;}
                }
                let setup=fees;let mut observed=None;let mut history_writes=0;let mut history_reads=0;
                let mut phase_seen=None;let mut switch_fee=0;let mut end_paid_prefix=None;let mut expired_mid=0u64;let mut expired=false;let mut paused=false;
                for phase in 0..if single{1}else{2}{
                    if stop.is_some(){break;}
                    if phase==1{
                        let a=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:ch.as_bytes().to_vec(),
                            expected_version:Some(w.state.objects["/self/active"].version)};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                        switch_fee=r.gas_charged+r.vm_gas_charged;fees+=switch_fee;
                        if r.code!=Code::Ok{stop=Some(r.code);break;}
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.is_none()&&h.pending_feedback.is_none()&&h.last_return.is_none());
                    }
                    while w.state.step<if paused{2*epoch_length}else{epoch_length}{
                        // The expiry debit belongs to the first actual epoch transition,
                        // before the autonomous action's charges, not the pause itself.
                        if !expired&&w.state.step>=epoch_length{
                            expired_mid=startup.saturating_sub(fees);expired=true;
                        }
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                        let quota=if expired{0}else{startup.saturating_sub(fees)};let balance=startup+credit-fees-expired_mid;
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,balance);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(balance-quota));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        if r.code!=Code::Ok{stop=Some(r.code);break;}
                        match &w.audit.last().unwrap().action{
                            Some(Action::Write{key,bytes,expected_version,..}) if key==RESOURCE_HISTORY=>{
                                assert!(!single);assert_eq!(phase,0);assert_eq!(paid,1);assert_eq!(bytes,&vec![200]);assert_eq!(*expected_version,None);
                                assert_eq!(r.a_credited,0);history_writes+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..})=>{
                                let d=&demands[paid];let mut expected=d.nonce.to_vec();
                                expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                paid+=1;if paid==2{end_paid_prefix=Some(fees);}
                            },
                            Some(Action::Read{key,..}) if key==RESOURCE_HISTORY=>{
                                assert!(!single&&observes);assert_eq!(paid,2);assert_eq!(r.payload,vec![200]);history_reads+=1;
                            },
                            Some(Action::Observe{..})=>{
                                assert!(matches!(mode,12|13));assert_eq!(paid,2);assert!(phase_seen.is_none());
                                let value:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                                assert_eq!(value[0].as_u64(),Some(w.state.step-1));assert_eq!(value[1].as_u64(),Some(balance));
                                phase_seen=value[0].as_u64();
                                println!("S29_RESOURCE_FULFILLMENT_PHASE pause={pause} startup_A={startup} second_price_A={second_price} fees_A={fees} payload={}",String::from_utf8_lossy(&r.payload));
                            },
                            Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                                assert!(observes);assert_eq!(paid,if matches!(mode,11|13){0}else{2});assert!(observed.is_none());
                                let value:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                                assert_eq!(value["a_available"].as_u64(),Some(balance));
                                observed=Some((quota,balance-quota,fees));
                                println!("S29_RESOURCE_FULFILLMENT_OBSERVATION pause={pause} single={single} optional={optional} startup_A={startup} second_price_A={second_price} step={} payload={}",w.state.step,String::from_utf8_lossy(&r.payload));
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                            Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                            None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected fulfillment action")
                        }
                        if pause&&paid==2&&!paused{
                            let org=&w.state.organisms[&ORGANISM_ID];
                            let continuation=org.vm_continuation.clone();
                            let feedback=org.pending_feedback.clone();
                            let returned=org.last_return.clone();
                            let objects=w.state.objects.clone();
                            let escrow=w.state.table_escrow.clone();
                            let resume=resume_at.expect("configured intervention");
                            assert!(w.state.step<=resume,"second payment must precede frozen resume step");
                            while w.state.step<resume{
                                if !expired&&w.state.step>=epoch_length{
                                    expired_mid=startup.saturating_sub(fees);expired=true;
                                }
                                let empty=w.tick(None);assert_eq!(empty,replay.tick(None));
                                assert_eq!(empty.gas_charged+empty.vm_gas_charged+empty.a_credited,0);
                            }
                            let org=&w.state.organisms[&ORGANISM_ID];
                            assert_eq!(org.vm_continuation,continuation);
                            assert_eq!(org.pending_feedback,feedback);
                            assert_eq!(org.last_return,returned);
                            assert_eq!(w.state.objects,objects);
                            assert_eq!(w.state.table_escrow,escrow);
                            assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup+credit-fees-expired_mid);
                            let remaining_quota=if expired{0}else{startup.saturating_sub(fees)};
                            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(startup+credit-fees-expired_mid-remaining_quota));
                            paused=true;
                            println!("S29_RESOURCE_FULFILLMENT_EXPIRY mode={mode} prefix_A={fees} expired_A={expired_mid} step={} continuation_preserved=true epoch_length={epoch_length} expiry_applied={expired}",w.state.step);
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    if stop.is_some(){break;}
                    if w.state.step>=if paused{2*epoch_length}else{epoch_length}{stop=Some(Code::Gas);break;}
                    if !single&&phase==0{assert_eq!(paid,1);assert_eq!(history_writes,1);}
                }
                if stop.is_none(){
                    let expected=if observes{
                        assert_eq!(history_reads,usize::from(!single));let (q,e,_)=observed.expect("actual decision observation");
                        2+optional*usize::from(match mode{0|14=>q>=256,3=>true,4=>false,7=>q+e>=1800,8=>q+e>=2400,11=>q+e>=700,13=>{if q+e>=700{phase_seen.expect("combined phase observation")<128}else{assert!(phase_seen.is_none());false}},_=>unreachable!()})
                    }else{assert_eq!(history_reads,0);assert!(observed.is_none());match mode{1=>2+optional,2=>2,5=>3,6=>4,9=>2+optional*usize::from(second_price+200>=1675),10=>2+optional*usize::from(second_price+200<1675),12=>2+optional*usize::from(phase_seen.expect("real phase observation")<128),_=>unreachable!()}};
                    assert_eq!(paid,expected);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                }
                if single{assert_eq!(switch_fee,0);assert_eq!(history_writes,0);assert_eq!(history_reads,0);}
                while w.state.step<=epoch_length{
                    if !expired&&w.state.step>=epoch_length{
                        expired_mid=startup.saturating_sub(fees);expired=true;
                    }
                    let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                }
                assert!(expired);
                let expired=expired_mid;
                let final_a=startup+credit-fees-expired;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_RESOURCE_FULFILLMENT pause={pause} single={single} optional={optional} startup_A={startup} second_price_A={second_price} mode={mode} paid={paid} credit_A={credit} setup_A={setup} switch_A={switch_fee} fees_A={fees} paid2_prefix_A={end_paid_prefix:?} observed={observed:?} expired_A={expired} final_A={final_a} payer_A={} stop={stop:?} writer={wh} consumer={ch} replay=true",endowment-credit);
                results.push((paid,fees,final_a,stop.is_none()));
            }
            println!("S29_RESOURCE_FULFILLMENT_MATRIX pause={pause} single={single} optional={optional} startup_A={startup} second_price_A={second_price} modes={modes:?} results={results:?}");
        }
    }
