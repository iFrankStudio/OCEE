
    fn measured_observation_root(transfer:Option<u32>)->Program{
        // Narrow diagnostic: actual charged alternatives on the SAME
        // still-unpaid demand, with a cold cache already acquired.
        // No payment or epoch boundary inside the measurement windows.
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let read=|key:&[u8]|vec![i(10,literal(key))];
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:next.into(),next_args:args};
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        let mut root=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                block("entry",vec![b(0)],read(OFFER.as_bytes()),y("offer",vec![])),
                block("offer",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"bind",vec![2])),
                block("bind",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/public-compose-version"))],
                    Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"bound".into(),next_args:vec![81,85]}),
                block("bound",vec![b(81),b(85),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                    guard(12,"cold_read",vec![81,85,2])),
                block("cold_read",vec![b(81),b(85),b(84)],read(b"/public/E001/compose"),y("cold_reply",vec![81,85,84])),
                block("cold_reply",vec![b(81),b(85),b(84),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                    Terminator::Branch{condition:12,if_true:"start".into(),true_args:vec![81,85,84,2],
                        if_false:"cold_large".into(),false_args:vec![81,85,84,2]}),
                block("cold_large",vec![b(81),b(85),b(84),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"start",vec![81,85,84,2])),
                block("start",vec![b(81),b(85),b(84),b(101)],read(b"/sys/resource-status"),y("direct_read",vec![81,85,84,101])),
                block("direct_read",vec![b(81),b(85),b(84),b(101),b(2)],{
                    let mut v=balance(90);v.push(i(20,literal(b"/public/E001/compose")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"direct_candidate".into(),next_args:vec![81,85,84,101,90]}),
                block("direct_candidate",vec![b(81),b(85),b(84),b(101),u(90),b(2)],{
                    let mut v=lookup(2,83);v.push(i(20,literal(b"/sys/resource-status")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"cache_version".into(),next_args:vec![81,85,84,101,90,83]}),
                block("cache_version",vec![b(81),b(85),b(84),b(101),u(90),b(83),b(2)],{
                    let mut v=balance(91);v.push(i(20,literal(b"/sys/public-compose-version")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"cache_check".into(),next_args:vec![81,85,84,101,90,91,83]}),
                block("cache_check",vec![b(81),b(85),b(84),b(101),u(90),u(91),b(83),b(2)],
                    vec![i(10,Op::EqBytes(84,2))],guard(10,"cache_candidate",vec![81,85,101,90,91,83])),
                block("cache_candidate",vec![b(81),b(85),b(101),u(90),u(91),b(83)],{
                    let mut v=lookup(101,82);v.push(i(20,literal(b"/sys/resource-status")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"compare".into(),next_args:vec![81,90,91,83,82]}),
                block("compare",vec![b(81),u(90),u(91),b(83),b(82),b(2)],{
                    let mut v=balance(92);v.extend([i(93,Op::Sub(90,91)),i(94,Op::Sub(91,92)),
                        i(95,Op::EqBytes(83,82))]);v
                },guard(95,"choose",vec![81,83,82,93,94])),
                block("choose",vec![b(81),b(83),b(82),u(93),u(94)],
                    vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                        i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1))],
                    Terminator::Branch{condition:14,if_true:"emit".into(),true_args:vec![81,82,93,94,15],
                        if_false:"emit".into(),false_args:vec![81,83,93,94,13]}),
                block("emit",vec![b(81),b(83),u(93),u(94),u(95)],
                    vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),
                        i(13,Op::ConstU32(u32::MAX)),i(14,Op::PackU16Le(93)),i(15,Op::PackU16Le(94)),
                        i(16,Op::PackByte(95)),i(17,Op::Concat(14,15)),i(18,Op::Concat(17,16))],
                    Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"credited".into(),next_args:vec![18]}),
                block("credited",vec![b(18),b(2)],vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"done".into(),false_args:vec![18]}),
                block("done",vec![b(18)],vec![],Terminator::Return{value:18}),
                block("failed",vec![],vec![i(10,literal(b""))],Terminator::Return{value:10})
            ]}]};
        if let Some(mode)=transfer{
            let blocks=&mut root.functions[0].blocks;
            // Keep the actual sample, report and selected policy across
            // subsequent tasks. Fixed baselines use the identical future
            // production loop but skip the experiment entirely.
            if mode==0{
                let bl=blocks.iter_mut().find(|b|b.id=="cache_check").unwrap();
                bl.terminator=guard(10,"cache_candidate",vec![81,85,101,90,91,83,84]);
                let bl=blocks.iter_mut().find(|b|b.id=="cache_candidate").unwrap();
                bl.params.push(b(84));
                if let Terminator::Yield{next_args,..}=&mut bl.terminator{next_args.extend([84,101]);}
                let bl=blocks.iter_mut().find(|b|b.id=="compare").unwrap();
                bl.params.splice(bl.params.len()-1..bl.params.len()-1,[b(84),b(101)]);
                bl.terminator=guard(95,"choose",vec![81,83,82,93,94,84,101]);
                let bl=blocks.iter_mut().find(|b|b.id=="choose").unwrap();
                bl.params.extend([b(84),b(101)]);
                if let Terminator::Branch{true_args,false_args,..}=&mut bl.terminator{
                    true_args.extend([84,101]);false_args.extend([84,101]);
                }
                let bl=blocks.iter_mut().find(|b|b.id=="emit").unwrap();
                bl.params.extend([b(84),b(101)]);
                if let Terminator::Yield{next_args,..}=&mut bl.terminator{next_args.extend([84,101,95]);}
                let bl=blocks.iter_mut().find(|b|b.id=="credited").unwrap();
                bl.params.splice(1..1,[b(84),b(101),u(95)]);
                bl.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                    if_false:"sample_done".into(),false_args:vec![18,84,101,95]};
                blocks.push(block("sample_done",vec![b(18),b(84),b(101),u(95)],vec![i(90,Op::ConstU32(1))],
                    jump("future_header",vec![18,84,101,95,90])));
            }else{
                // No sampling blocks installed or executed in the fixed arms.
                blocks.retain(|b|matches!(b.id.as_str(),"entry"|"done"|"failed"));
                let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
                entry.instructions=vec![i(18,literal(b"")),i(90,Op::ConstU32(0)),i(95,Op::ConstU32(u32::from(mode==2)))];
                if mode==1{
                    entry.instructions.extend([i(84,literal(b"")),i(101,literal(b""))]);
                    entry.terminator=jump("future_header",vec![18,84,101,95,90]);
                }else{
                    entry.instructions.push(i(10,literal(b"/sys/public-compose-version")));
                    entry.terminator=y("fixed_bound",vec![18,95,90]);
                    blocks.extend([
                        block("fixed_bound",vec![b(18),u(95),u(90),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                            guard(12,"fixed_source",vec![18,95,90,2])),
                        block("fixed_source",vec![b(18),u(95),u(90),b(84)],read(b"/public/E001/compose"),
                            y("fixed_cached",vec![18,95,90,84])),
                        block("fixed_cached",vec![b(18),u(95),u(90),b(84),b(2)],vec![],
                            jump("future_header",vec![18,84,2,95,90]))
                    ]);
                }
            }
            let state=||vec![b(18),b(84),b(101),u(95),u(90)];
            let args=||vec![18,84,101,95,90];
            let mut offer_params=state();offer_params.push(b(2));
            let mut lookup_params=state();lookup_params.extend([b(81),b(85)]);
            let mut feedback=lookup_params.clone();feedback.push(b(2));
            let mut result_params=state();result_params.extend([b(81),b(83)]);
            let mut paid_params=state();paid_params.push(b(2));
            // The source and version feedback are actual world observations.
            // This initial transfer test is deliberately one fixed version:
            // a changed version fails closed instead of silently using stale data.
            blocks.extend([
                block("future_header",state(),vec![],
                    Terminator::RepeatBounded{limit:if mode==0{11}else{12},body:"future_offer".into(),body_args:args(),
                        done:"done".into(),done_args:vec![18]}),
                block("future_offer",state(),read(OFFER.as_bytes()),y("future_offer_reply",args())),
                block("future_offer_reply",offer_params.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"future_bind",vec![18,84,101,95,90,2])),
                block("future_bind",offer_params,vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(13,Op::ConstU32(1)),i(14,Op::EqU32(95,13))],
                    Terminator::Branch{condition:14,if_true:"future_version".into(),true_args:vec![18,84,101,95,90,81,85],
                        if_false:"future_source".into(),false_args:vec![18,84,101,95,90,81,85]}),
                block("future_version",lookup_params.clone(),read(b"/sys/public-compose-version"),y("future_version_reply",vec![18,84,101,95,90,81,85])),
                block("future_version_reply",feedback.clone(),vec![i(10,Op::EqBytes(84,2))],
                    guard(10,"future_lookup",vec![18,84,101,95,90,81,85,101])),
                block("future_source",lookup_params,read(b"/public/E001/compose"),y("future_lookup",vec![18,84,101,95,90,81,85])),
                block("future_lookup",feedback.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                    Terminator::Branch{condition:12,if_true:"future_produce".into(),true_args:vec![18,84,101,95,90,81,85,2],
                        if_false:"future_large".into(),false_args:vec![18,84,101,95,90,81,85,2]}),
                block("future_large",feedback.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"future_produce",vec![18,84,101,95,90,81,85,2])),
                // Rename the sample lookup's local registers so that 18
                // (the measured report) survives in this continuation.
                block("future_produce",feedback,{
                    let mut v=lookup(2,83);
                    for inst in &mut v{
                        if inst.id==18{inst.id=118;}
                        if inst.id==19{inst.op=Op::Slice(2,17,118);}
                    }
                    v
                },jump("future_emit",vec![18,84,101,95,90,81,83])),
                block("future_emit",result_params,vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),
                    i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],
                    Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"future_paid".into(),next_args:args()}),
                block("future_paid",paid_params,vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),i(14,Op::ConstU32(1)),i(91,Op::Add(90,14))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"future_header".into(),
                        false_args:vec![18,84,101,95,91]})
            ]);
            // Prune provably unreachable strategy blocks from fixed roots
            // (their future_bind chooses the single configured path).
            if mode!=0{
                let bind=blocks.iter_mut().find(|b|b.id=="future_bind").unwrap();
                bind.instructions.truncate(5); // nonce/tag decoding only
                bind.terminator=jump(if mode==1{"future_source"}else{"future_version"},vec![18,84,101,95,90,81,85]);
                blocks.retain(|b|if mode==1{!matches!(b.id.as_str(),"future_version"|"future_version_reply")}else{b.id!="future_source"});
            }
        }
        root
    }

    #[test]
    fn s29_measured_observation_choice_native(){
        let root=measured_observation_root(None);
        let hash=root.content_hash().expect("measurement graph");
        for &rows in &[16usize,64]{
        for &tag in &[7u8,11]{
            let bytes=(0..rows as u8).map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).flatten().collect::<Vec<u8>>();
            let demand=TableDemand{nonce:[tag;16],tag,version:7,price:1000};
            let mut receipt=demand.nonce.to_vec();receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..]);
            let key=format!("/self/artifact-result/{}",demand.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],vec![demand],1000,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            // Entire trial before startup expiry; no settlement between samples.
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut statuses=vec![];let mut reads=0usize;let mut versions=0usize;let mut writes=0usize;
            while w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-install-fees+credit);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(credit,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,w.state.nodes[&NodeId::A].gas_available);
                        statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);reads+=1;},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());versions+=1;},
                    Some(Action::Write{key:k,bytes,expected_version,..})=>{
                        assert_eq!(k,&key);assert_eq!(bytes,&receipt);assert_eq!(*expected_version,None);
                        assert_eq!(r.a_credited,1000);writes+=1;
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),3);assert_eq!((reads,versions,writes,credit),(2,2,1,1000));
            let direct=statuses[0].0-statuses[1].0;let cached=statuses[1].0-statuses[2].0;
            assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cached,statuses[2].1-statuses[1].1);
            assert!(direct<65536&&cached<65536);
            let choice=u8::from(cached<=direct);
            let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cached as u16).to_le_bytes());report.push(choice);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(1000));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_MEASURED_CHOICE rows={rows} tag={tag} direct_A={direct} cache_A={cached} choice={choice} install_A={install} total_runtime_A={fees} credit_A={credit} root_hash={hash} replay=true");
        }
        }
    }

    #[test]
    fn s29_measured_cache_payback_native(){
        // Preserve B34f's actual matched-path evaluation. Add an observed
        // pre-acquisition balance and compute the break-even count inside
        // the VM; there is no input about the future workload.
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let branch=|condition,yes:&str,ya,no:&str,na|Terminator::Branch{condition,if_true:yes.into(),true_args:ya,if_false:no.into(),false_args:na};
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let mut root=measured_observation_root(None);
        let blocks=&mut root.functions[0].blocks;
        let bind=blocks.iter_mut().find(|b|b.id=="bind").unwrap();
        bind.instructions.last_mut().unwrap().op=literal(b"/sys/resource-status");
        bind.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"acquisition_start".into(),next_args:vec![81,85]};
        blocks.push(block("acquisition_start",vec![b(81),b(85),b(2)],{
            let mut v=balance(89);v.push(i(20,literal(b"/sys/public-compose-version")));v
        },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"bound".into(),next_args:vec![89,81,85]}));
        // A single carried scalar, not an injected cost or a future hint.
        for bl in blocks.iter_mut().filter(|b|matches!(b.id.as_str(),"bound"|"cold_read"|"cold_reply"|"cold_large"|"start"|"direct_read"|"direct_candidate"|"cache_version"|"cache_check"|"cache_candidate"|"compare")){
            bl.params.insert(0,u(89));
            let forward=|target:&str,args:&mut Vec<u32>|if target!="failed"&&target!="choose"{args.insert(0,89);};
            match &mut bl.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                _=>panic!("unexpected sample block")
            }
        }
        let compare=blocks.iter_mut().find(|b|b.id=="compare").unwrap();
        compare.instructions.push(i(96,Op::Sub(89,90)));
        compare.terminator=branch(95,"payback",vec![81,83,82,96,93,94],"failed",vec![]);
        // Strict amortization: C + n*H < n*D. D <= H has no finite
        // threshold. U32 subtraction sign test is valid in this finite
        // 12000A envelope. Zero is the no-payback sentinel.
        blocks.extend([
            block("payback",vec![b(81),b(83),b(82),u(96),u(93),u(94)],
                vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                    i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                branch(14,"payback_positive",vec![81,83,82,96,93,94,10],"payback_none",vec![81,83,96,93,94])),
            block("payback_positive",vec![b(81),b(83),b(82),u(96),u(93),u(94),u(97)],
                vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(97,10))],
                branch(11,"payback_none",vec![81,83,96,93,94],"payback_count",vec![81,82,96,93,94,97])),
            block("payback_count",vec![b(81),b(83),u(96),u(93),u(94),u(97)],
                vec![i(10,Op::Div(96,97)),i(11,Op::ConstU32(1)),i(98,Op::Add(10,11))],
                jump("payback_emit",vec![81,83,96,93,94,98])),
            block("payback_none",vec![b(81),b(83),u(96),u(93),u(94)],vec![i(98,Op::ConstU32(0))],
                jump("payback_emit",vec![81,83,96,93,94,98])),
            block("payback_emit",vec![b(81),b(83),u(96),u(93),u(94),u(98)],
                vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),
                    i(13,Op::ConstU32(u32::MAX)),i(14,Op::PackU16Le(96)),i(15,Op::PackU16Le(93)),
                    i(16,Op::PackU16Le(94)),i(17,Op::PackU16Le(98)),i(18,Op::Concat4(14,15,16,17))],
                Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"credited".into(),next_args:vec![18]})
        ]);
        blocks.retain(|b|b.id!="choose"&&b.id!="emit");
        let hash=root.content_hash().expect("payback graph");
        for &rows in &[16usize,64]{
        for &tag in &[7u8,11]{
            let bytes=(0..rows as u8).flat_map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).collect::<Vec<u8>>();
            let demand=TableDemand{nonce:[tag;16],tag,version:7,price:1000};
            let mut receipt=demand.nonce.to_vec();receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..]);
            let key=format!("/self/artifact-result/{}",demand.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],vec![demand],1000,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut statuses=vec![];let mut reads=0usize;let mut versions=0usize;let mut writes=0usize;
            while w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-install-fees+credit);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(credit,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,w.state.nodes[&NodeId::A].gas_available);
                        statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);reads+=1;},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());versions+=1;},
                    Some(Action::Write{key:k,bytes,expected_version,..})=>{
                        assert_eq!(k,&key);assert_eq!(bytes,&receipt);assert_eq!(*expected_version,None);
                        assert_eq!(r.a_credited,1000);writes+=1;
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),4);assert_eq!((reads,versions,writes,credit),(2,2,1,1000));
            let costs=(0..3).map(|j|{
                let delta=statuses[j].0-statuses[j+1].0;
                assert_eq!(delta,statuses[j+1].1-statuses[j].1);delta
            }).collect::<Vec<_>>();
            let (cold,direct,hit)=(costs[0],costs[1],costs[2]);
            let count=if direct>hit{cold/(direct-hit)+1}else{0};
            if count>0{
                assert!(cold+count*hit<count*direct);
                assert!(cold+(count-1)*hit>=(count-1)*direct);
            }
            let mut report=vec![];for x in [cold,direct,hit,count]{assert!(x<65536);report.extend((x as u16).to_le_bytes());}
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(1000));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_CACHE_PAYBACK rows={rows} tag={tag} cold_A={cold} direct_A={direct} hit_A={hit} strict_count={count} install_A={install} runtime_A={fees} credit_A={credit} root_hash={hash} replay=true");
        }
        }
    }

    #[test]
    fn s29_measured_choice_transfer_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;3]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;3];
        for mode in 0..=2u32{
            let root=measured_observation_root(Some(mode));
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(mode,0);assert_eq!(paid,0);assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_MEASURED_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        // Matched prefixes are observed immediately after the nth real paid
        // write in the SAME 12-offer tape; exclude later exit overhead here.
        // Terminal totals below include it. No future count is given to VM.
        let matched=prefixes.iter().map(Vec::len).min().unwrap();
        let model_count=if rows==16{10usize}else{3usize}; // prior B34h evidence, observer only
        let mut first_cache_win=None;let mut first_sample_win=None;
        for n in 1..=matched{
            let [sample,direct,cache]=std::array::from_fn(|m|prefixes[m][n-1]);
            if cache<direct && first_cache_win.is_none(){first_cache_win=Some(n);}
            if sample<direct.min(cache) && first_sample_win.is_none(){first_sample_win=Some(n);}
            println!("S29_PAYBACK_PREFIX rows={rows} paid={n} measured_full_A={sample} direct_full_A={direct} cached_full_A={cache} cache_delta_A={} sample_delta_vs_best_A={}",direct as i64-cache as i64,direct.min(cache) as i64-sample as i64);
        }
        println!("S29_PAYBACK_PREFIX_SUMMARY rows={rows} matched={matched} prior_marginal_count={model_count} first_fixed_cache_win={first_cache_win:?} first_measured_win={first_sample_win:?} terminal_full_A={terminals:?}");
        }
    }


    // B34j: sample two actual paying jobs, never execute a discarded
    // competing candidate on either job. Bind the source before the first
    // productive read and carry that same read into the second job.
    fn productive_observation_root()->Program{
        let mut root=measured_observation_root(Some(0));
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:next.into(),next_args:args};
        let read=|key:&[u8]|vec![i(20,literal(key))];
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        blocks.retain(|bl|matches!(bl.id.as_str(),"entry"|"offer"|"bind"|"bound"|"choose"|"emit"|"credited"|"sample_done"|"done"|"failed")||bl.id.starts_with("future_"));
        blocks.iter_mut().find(|bl|bl.id=="bound").unwrap().terminator=guard(12,"productive_start",vec![81,85,2]);
        blocks.iter_mut().find(|bl|bl.id=="sample_done").unwrap().instructions[0].op=Op::ConstU32(2);
        if let Terminator::RepeatBounded{limit,..}=&mut blocks.iter_mut().find(|bl|bl.id=="future_header").unwrap().terminator{*limit=10;}else{panic!("loop");}
        blocks.extend([
            block("productive_start",vec![b(81),b(85),b(84)],read(b"/sys/resource-status"),y("productive_direct",vec![81,85,84])),
            block("productive_direct",vec![b(81),b(85),b(84),b(2)],{
                let mut v=balance(90);v.extend(read(b"/public/E001/compose"));v
            },y("productive_source",vec![81,85,84,90])),
            block("productive_source",vec![b(81),b(85),b(84),u(90),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                Terminator::Branch{condition:12,if_true:"productive_lookup".into(),true_args:vec![81,85,84,90,2],
                    if_false:"productive_large".into(),false_args:vec![81,85,84,90,2]}),
            block("productive_large",vec![b(81),b(85),b(84),u(90),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                guard(12,"productive_lookup",vec![81,85,84,90,2])),
            block("productive_lookup",vec![b(81),b(85),b(84),u(90),b(101)],{
                let mut v=lookup(101,83);v.extend(read(b"/sys/resource-status"));v
            },y("productive_direct_end",vec![81,84,101,90,83])),
            block("productive_direct_end",vec![b(81),b(84),b(101),u(90),b(83),b(2)],{
                let mut v=balance(91);v.extend([i(93,Op::Sub(90,91)),i(20,Op::HexEncode(81)),i(21,literal(b"/self/artifact-result/")),
                    i(22,Op::Concat(21,20)),i(23,Op::ConstU32(u32::MAX))]);v
            },Terminator::Yield{call:WorldCall::Write,args:vec![22,83,23],next:"productive_paid".into(),next_args:vec![84,101,93]}),
            block("productive_paid",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"productive_offer".into(),false_args:vec![84,101,93]}),
            block("productive_offer",vec![b(84),b(101),u(93)],read(OFFER.as_bytes()),y("productive_offer_reply",vec![84,101,93])),
            block("productive_offer_reply",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                guard(12,"productive_bind",vec![84,101,93,2])),
            block("productive_bind",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/resource-status"))],
                y("productive_hit_start",vec![84,101,93,81,85])),
            block("productive_hit_start",vec![b(84),b(101),u(93),b(81),b(85),b(2)],{
                let mut v=balance(90);v.extend(read(b"/sys/public-compose-version"));v
            },y("productive_hit_check",vec![84,101,93,81,85,90])),
            block("productive_hit_check",vec![b(84),b(101),u(93),b(81),b(85),u(90),b(2)],
                vec![i(10,Op::EqBytes(84,2))],guard(10,"productive_hit",vec![84,101,93,81,85,90])),
            block("productive_hit",vec![b(84),b(101),u(93),b(81),b(85),u(90)],{
                let mut v=lookup(101,82);v.extend(read(b"/sys/resource-status"));v
            },y("productive_hit_end",vec![84,101,93,81,90,82])),
            block("productive_hit_end",vec![b(84),b(101),u(93),b(81),u(90),b(82),b(2)],{
                let mut v=balance(91);v.extend([i(94,Op::Sub(90,91))]);v
            },Terminator::Jump{target:"choose".into(),args:vec![81,82,82,93,94,84,101]})
        ]);
        root.validate().expect("typed productive measurement");root
    }


    #[test]
    fn s29_productive_observation_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;4]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;4];
        for mode in 0..=3u32{
            let root=if mode==3{productive_observation_root()}else{measured_observation_root(Some(mode))};
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert!(mode==0||mode==3);assert_eq!(paid,if mode==3{statuses.len()/2}else{0});assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else if mode==3{4}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==3{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[2].0-statuses[3].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[3].1-statuses[2].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PRODUCTIVE_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        let matched=prefixes.iter().map(Vec::len).min().unwrap();
        for n in 1..=matched{
            let [sample,direct,cache,productive]=std::array::from_fn(|m|prefixes[m][n-1]);
            println!("S29_PRODUCTIVE_PREFIX rows={rows} paid={n} sample_A={sample} direct_A={direct} cache_A={cache} productive_A={productive} delta_vs_sample_A={} delta_vs_best_fixed_A={}",sample as i64-productive as i64,direct.min(cache) as i64-productive as i64);
        }
        println!("S29_PRODUCTIVE_SUMMARY rows={rows} matched={matched} terminal_full_A={terminals:?}");
        }
    }
