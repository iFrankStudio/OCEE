

    // Independent capability-value screen: repeated content digest, bound
    // to a distinct request nonce. No escrow or reward in this cost probe.
    // mode 0 direct, 1 matched compare-and-recompute sham, 2 reuse.
    fn artifact_digest_root(mode:u32)->Program{
        assert!(mode<=2);
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut req=ctx.clone();req.extend([Param{id:40,ty:Type::Bytes},Param{id:41,ty:Type::Bytes}]);
        let mut emit=req.clone();emit.push(Param{id:42,ty:Type::Bytes});
        let mut blocks=vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(90,Op::ConstU32(0))],terminator:Terminator::Jump{target:"header".into(),args:vec![90]}},
            Block{id:"header".into(),params:ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:8,body:"read".into(),body_args:vec![90],done:"end".into(),done_args:vec![90]}},
            Block{id:"read".into(),params:ctx.clone(),instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"status".into(),next_args:vec![90]}},
            Block{id:"status".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))],
                terminator:Terminator::Branch{condition:12,if_true:"split".into(),true_args:vec![90,2],if_false:"end".into(),false_args:vec![90]}},
            Block{id:"split".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(40,Op::Slice(2,10,11)),
                i(12,Op::ConstU32(17)),i(13,Op::Len(2)),i(14,Op::Sub(13,12)),i(41,Op::Slice(2,12,14))],
                terminator:Terminator::Jump{target:if mode==0{"hash".into()}else{"compare".into()},args:vec![90,40,41]}},
            Block{id:"hash".into(),params:req.clone(),instructions:vec![i(42,Op::Sha256(41))],
                terminator:Terminator::Jump{target:"emit".into(),args:vec![90,40,41,42]}},
            Block{id:"emit".into(),params:emit,instructions:vec![
                i(10,literal(b"/self/artifact-result/")),i(11,Op::HexEncode(40)),i(12,Op::Concat(10,11)),
                i(13,Op::Concat(40,42)),i(14,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![12,13,14],next:"written".into(),next_args:vec![90]}},
            Block{id:"written".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"advance".into(),true_args:vec![90],if_false:"end".into(),false_args:vec![90]}},
            Block{id:"advance".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(90,10))],
                terminator:Terminator::Jump{target:"header".into(),args:vec![11]}},
            Block{id:"end".into(),params:ctx,instructions:vec![],terminator:Terminator::Return{value:90}}
        ];
        if mode!=0{
            blocks.push(Block{id:"compare".into(),params:req.clone(),instructions:vec![i(10,Op::EqBytes(41,91))],
                terminator:Terminator::Branch{condition:10,if_true:if mode==2{"reuse".into()}else{"hash".into()},
                    true_args:vec![90,40,41],if_false:"hash".into(),false_args:vec![90,40,41]}});
            if mode==2{
                blocks.push(Block{id:"reuse".into(),params:req,instructions:vec![],
                    terminator:Terminator::Jump{target:"emit".into(),args:vec![90,40,41,92]}});
            }
            for b in &mut blocks{
                if b.id=="entry"{b.instructions.extend([i(91,literal(b"")),i(92,literal(b""))]);}
                else{b.params.splice(0..0,[Param{id:91,ty:Type::Bytes},Param{id:92,ty:Type::Bytes}]);}
                // The new cache is the exact input and actual digest passed
                // to emit; other blocks preserve prior cache.
                let state=if b.id=="emit"{[41,42]}else{[91,92]};
                let add=|args:&mut Vec<u32>|{args.splice(0..0,state);};
                match &mut b.terminator{
                    Terminator::Jump{args,..}=>add(args),
                    Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                    Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                    Terminator::Yield{next_args,..}=>add(next_args),
                    _=>{}
                }
            }
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("typed digest capability");p
    }

    #[test]
    fn s29_artifact_digest_value_native(){
        for size in [256usize,4096]{
        for tape in ["REPEAT","PAIRS","ALTERNATE","UNIQUE"]{
            let requests=(0..8u8).map(|j|{
                let id=match tape{"REPEAT"=>0,"PAIRS"=>j/2,"ALTERNATE"=>j%2,_=>j};
                let blob=(0..size).map(|k|((k*31+id as usize*17)%256) as u8).collect::<Vec<_>>();
                let nonce=vec![j+1;16];
                let mut request=nonce.clone();request.extend_from_slice(&blob);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend_from_slice(Sha256::digest(&blob).as_slice());
                (request,key,expected)
            }).collect::<Vec<_>>();
            let mut results=Vec::new();
            for mode in 0..3{
                let p=artifact_digest_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::new(cfg);
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut compare_shadow=0u64;let mut slot=0usize;let mut read=false;
                for _ in 0..32{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    if finished{break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    fees+=r.gas_charged+r.vm_gas_charged;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..})=>{
                            assert!(!read&&slot<8);assert_eq!(key,OFFER);assert_eq!(r.payload,requests[slot].0);
                            if mode!=0&&slot>0{compare_shadow+=(size as u64).div_ceil(16);}
                            read=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<8);assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            if mode!=0{
                                let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                                let f=&c.awaiting.as_ref().unwrap().forwarded;
                                assert_eq!(f.first(),Some(&Value::Bytes(requests[slot].0[16..].to_vec())));
                                assert_eq!(f.get(1),Some(&Value::Bytes(requests[slot].2[16..].to_vec())));
                            }
                            slot+=1;read=false;
                            if slot<8{
                                // Explicit trusted demand publication, replayed
                                // at the same resolved-request boundary.
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected action")
                    }
                }
                assert_eq!(slot,8);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(8)));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let hits=(1..8).filter(|&j|requests[j].0[16..]==requests[j-1].0[16..]).count();
                println!("S29_ARTIFACT_DIGEST mode={mode} size={size} tape={tape} hits={hits} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} compare_shadow_A={compare_shadow} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
                results.push((setup,fees));
            }
            // Same actual output and demands; no assumed positive gain.
            assert_eq!(results.len(),3);
        }
        }
    }


    // Independent immutable-table lookup service: all arms read the
    // same table once, retain one same-sized value and serve fresh queries.
    // The fixture guarantees dense tags and fixed 29-byte record values.
    fn artifact_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2&&matches!(rows,16|64)&&matches!(queries,1|8|24));
        let mut p=artifact_digest_root(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions.push(i(10,literal(b"/public/E001/compose")));
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"table_status".into(),next_args:vec![90]};
        let header=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=queries;}
        else{panic!("query bound");}
        let h=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        h.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10))];
        if mode==2{
            // 32-byte records; 5 doublings, then skip 3-byte TLV header.
            h.instructions.extend([i(12,Op::Add(11,11)),i(13,Op::Add(12,12)),
                i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),i(16,Op::Add(15,15)),
                i(17,Op::ConstU32(3)),i(18,Op::Add(16,17)),i(19,Op::ConstU32(29)),
                i(42,Op::Slice(91,18,19))]);
        }else{h.instructions.push(i(42,Op::TlvLookup(91,11)));}
        for b in &mut f.blocks{
            if b.id=="entry"{continue;}
            b.params.insert(0,Param{id:91,ty:Type::Bytes});
            let add=|args:&mut Vec<u32>|args.insert(0,91);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{},
                _=>panic!("unexpected table root")
            }
        }
        let fb=vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}];
        let mut prepare=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(rows*32)),i(12,Op::Slice(2,10,11))];
        if mode!=0{
            prepare.push(i(13,literal(&(0..rows as u8).collect::<Vec<_>>())));
            prepare.push(i(14,Op::TlvReorder(12,13)));
        }
        f.blocks.extend([
            Block{id:"table_status".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10)),
                i(13,Op::Len(2)),i(14,Op::ConstU32(rows*32+1)),i(15,Op::EqU32(13,14))],
                terminator:Terminator::Branch{condition:12,if_true:"table_length".into(),true_args:vec![90,2,15],
                    if_false:"table_failed".into(),false_args:vec![90]}},
            Block{id:"table_length".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes},Param{id:15,ty:Type::Bool}],
                instructions:vec![],terminator:Terminator::Branch{condition:15,if_true:"table_prepare".into(),true_args:vec![90,2],
                    if_false:"table_failed".into(),false_args:vec![90]}},
            Block{id:"table_prepare".into(),params:fb,instructions:prepare,
                terminator:Terminator::Jump{target:"header".into(),args:vec![if mode==2{14}else{12},90]}},
            Block{id:"table_failed".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],
                terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("typed immutable table service");p
    }

    #[test]
    fn s29_artifact_table_value_native(){
        for rows in [16u32,64]{
        for queries in [1u32,8,24]{
        for order in ["REVERSE","PERMUTED"]{
            let value=|tag:u8| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31))).collect::<Vec<_>>();
            let record=|tag:u8|{
                let mut v=vec![tag,0,29];v.extend(value(tag));v
            };
            let canonical=(0..rows as u8).flat_map(record).collect::<Vec<_>>();
            let source=(0..rows).flat_map(|j|record(if order=="REVERSE"{(rows-1-j) as u8}else{((j*5+3)%rows) as u8})).collect::<Vec<_>>();
            assert_ne!(source,canonical);
            let requests=(0..queries).map(|j|{
                // Distinct tags even at n=1,8; at n=24 with 16 rows,
                // repeated queries must still produce distinct nonce results.
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag));(input,key,expected)
            }).collect::<Vec<_>>();
            for mode in 0..3{
                let p=artifact_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:0,bytes:source.clone()});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;let mut source_reads=0;let mut first_query_cost=None;
                for _ in 0..(2*queries+8){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    assert_eq!(w.state.objects["/public/E001/compose"].bytes,source);
                    assert_eq!(w.state.objects["/public/E001/compose"].version,0);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(source_reads,0);assert_eq!(slot,0);assert_eq!(r.payload,source);source_reads+=1;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded.first(),Some(&Value::Bytes(if mode==2{canonical.clone()}else{source.clone()})));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;if slot==1{first_query_cost=Some(fees);}
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected table action")
                    }
                }
                assert_eq!(source_reads,1);assert_eq!(slot,queries as usize);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_ARTIFACT_TABLE mode={mode} rows={rows} queries={queries} order={order} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} first_query_A={} table_B={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,first_query_cost.unwrap(),source.len(),w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }


    const TABLE_VERSION:&str="/sys/public-compose-version";
    const TABLE_ARTIFACT:&str="/self/table-artifact";
    fn durable_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2);
        let mut p=artifact_table_root(if mode==2{2}else{0},rows,queries);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let bound=Param{id:93,ty:Type::Bytes};
        for b in &mut f.blocks{
            if b.id=="entry"{continue;}
            b.params.insert(0,bound.clone());
            let add=|args:&mut Vec<u32>|args.insert(0,93);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{},
                _=>panic!("unexpected table root")
            }
        }
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(90,Op::ConstU32(0)),i(10,literal(TABLE_VERSION.as_bytes()))];
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"bind_version".into(),next_args:vec![90]};
        let ctx=vec![bound.clone(),Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        b.instructions=vec![i(10,literal(TABLE_VERSION.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"check_version".into(),next_args:vec![93,91,90]};
        f.blocks.extend([
            Block{id:"bind_version".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"source_start".into(),true_args:vec![2,90],
                    if_false:"unbound_fail".into(),false_args:vec![90]}},
            Block{id:"unbound_fail".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],
                terminator:Terminator::Return{value:90}},
            Block{id:"source_start".into(),params:vec![bound.clone(),Param{id:90,ty:Type::U32}],
                instructions:vec![i(10,literal(b"/public/E001/compose"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
                    next:"table_status".into(),next_args:vec![93,90]}},
            Block{id:"check_version".into(),params:fb,instructions:vec![i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"read_query".into(),true_args:vec![93,91,90],
                    if_false:"end".into(),false_args:vec![93,91,90]}},
            Block{id:"read_query".into(),params:ctx,instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"status".into(),
                    next_args:vec![93,91,90]}}
        ]);
        if mode!=0{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.instructions.extend([i(20,literal(TABLE_ARTIFACT.as_bytes())),
                i(21,Op::Concat(93,if mode==2{14}else{12})),i(22,Op::ConstU32(u32::MAX))]);
            // No table forwarded across persistence: use only actual readback.
            b.terminator=Terminator::Yield{call:WorldCall::Write,args:vec![20,21,22],
                next:"artifact_written".into(),next_args:vec![93,90]};
            let bc=vec![bound.clone(),Param{id:90,ty:Type::U32}];
            let mut bf=bc.clone();bf.push(Param{id:2,ty:Type::Bytes});
            f.blocks.extend([
                Block{id:"artifact_written".into(),params:bf.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"artifact_read".into(),true_args:vec![93,90],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_read".into(),params:bc.clone(),instructions:vec![i(10,literal(TABLE_ARTIFACT.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"artifact_shape".into(),next_args:vec![93,90]}},
                Block{id:"artifact_shape".into(),params:bf.clone(),instructions:vec![
                    i(10,Op::Len(2)),i(11,Op::ConstU32(rows*32+10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"artifact_binding".into(),true_args:vec![93,90,2],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_binding".into(),params:bf.clone(),instructions:vec![
                    i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93))],
                    terminator:Terminator::Branch{condition:13,if_true:"artifact_load".into(),true_args:vec![93,90,2],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_load".into(),params:bf,instructions:vec![
                    i(10,Op::ConstU32(10)),i(11,Op::ConstU32(rows*32)),i(91,Op::Slice(2,10,11))],
                    terminator:Terminator::Jump{target:"header".into(),args:vec![93,91,90]}}
            ]);
        }
        p.validate().expect("typed durable version-bound table");p
    }

    #[test]
    fn s29_durable_table_binding_native(){
        // One narrow sensor contract check: absence, real version, ownership
        // and insufficient budget use the ordinary action/accounting path.
        let cfg=Config{epoch_length:128,a_gas_per_epoch:2,..Config::default()};
        let mut sensor=World::new(cfg);sensor.tick(None);
        let read=||Action::Read{actor:ORGANISM_ID,key:TABLE_VERSION.into()};
        assert_eq!(sensor.tick(Some(read())).code,Code::NotFound);
        sensor.state.objects.insert("/public/E001/compose".into(),Object{owner:ORGANISM_ID,version:7,bytes:vec![0]});
        assert_eq!(sensor.tick(Some(read())).code,Code::Denied);
        sensor.state.objects.get_mut("/public/E001/compose").unwrap().owner=0;
        let r=sensor.tick(Some(read()));assert_eq!(r.code,Code::Ok);
        assert_eq!(r.payload,7u64.to_le_bytes());assert_eq!(r.gas_charged,2);
        assert_eq!(sensor.tick(Some(read())).code,Code::Gas);
        for rows in [16u32,64]{
        for queries in [8u32,24]{
        for changed in [false,true]{
            let value=|tag:u8| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31))).collect::<Vec<_>>();
            let record=|tag:u8|{let mut v=vec![tag,0,29];v.extend(value(tag));v};
            let canonical=(0..rows as u8).flat_map(record).collect::<Vec<_>>();
            let source=(0..rows).flat_map(|j|record(((j*5+3)%rows) as u8)).collect::<Vec<_>>();
            let mut changed_source=source.clone();changed_source[3]^=1;
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag));(input,key,expected)
            }).collect::<Vec<_>>();
            for mode in 0..3{
                let p=durable_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:7,bytes:source.clone()});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut binding=vec![0];binding.extend_from_slice(&7u64.to_le_bytes());
                let mut artifact=binding.clone();artifact.extend_from_slice(if mode==2{&canonical}else{&source});
                let mut fees=0u64;let mut slot=0usize;let mut read=false;let mut source_reads=0;
                let mut version_reads=0;let mut artifact_writes=0;let mut artifact_reads=0;let mut artifact_fees=0u64;
                let stop=if changed{queries as usize/2}else{queries as usize};
                for _ in 0..(3*queries+12){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            let current=if changed&&slot==stop{8u64}else{7u64};
                            assert_eq!(r.payload,current.to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(source_reads,0);assert_eq!(version_reads,1);
                            assert_eq!(r.payload,source);source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==TABLE_ARTIFACT=>{
                            assert!(mode!=0&&slot==0);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(0)]);
                        },
                        Some(Action::Read{key,..}) if key==TABLE_ARTIFACT=>{
                            assert_eq!(artifact_writes,1);assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,1);assert!(!read&&slot<stop);assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+2);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));
                            assert_eq!(f.get(1),Some(&Value::Bytes(if mode==2{canonical.clone()}else{source.clone()})));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<stop);assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                            if changed&&slot==stop{
                                // Trusted demand-side publication, not organism input
                                // beyond the actual paid version response.
                                let o=Object{owner:0,version:8,bytes:changed_source.clone()};
                                w.state.objects.insert("/public/E001/compose".into(),o.clone());
                                replay.state.objects.insert("/public/E001/compose".into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected durable table action")
                    }
                }
                assert_eq!(source_reads,1);assert_eq!(slot,stop);
                assert_eq!(version_reads,1+stop+usize::from(changed));
                assert_eq!(artifact_writes,usize::from(mode!=0));assert_eq!(artifact_reads,usize::from(mode!=0));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(stop as u32)));
                for req in &requests[stop..]{assert!(!w.state.objects.contains_key(&req.1));}
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_DURABLE_TABLE mode={mode} rows={rows} queries={queries} changed={changed} completed={slot} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }


    // Refresh uses the actual paid version reply, never the fixture tape.
    // A distinct immutable artifact key per observed generation avoids a
    // guessed CAS counter; superseded objects remain charged storage.
    fn refreshing_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2);
        let mut p=durable_table_root(mode,rows,queries);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        b.instructions=vec![i(90,Op::ConstU32(0)),i(93,literal(b"")),i(91,literal(b""))];
        b.terminator=Terminator::Jump{target:"header".into(),args:vec![93,91,90]};
        let b=f.blocks.iter_mut().find(|b|b.id=="check_version").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
            *if_false="bind_version".into();*false_args=vec![90,2];
        }else{panic!("version check");}
        // Both initial construction and refresh are within the bounded
        // query body; do not consume a second iteration or skip a query.
        if mode==0{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,12,90]};
        }else{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.instructions.retain(|ins|ins.id!=20);
            b.instructions.extend([i(23,literal(b"/self/table-artifact/")),i(24,Op::HexEncode(93)),i(20,Op::Concat(23,24))]);
            let b=f.blocks.iter_mut().find(|b|b.id=="artifact_read").unwrap();
            b.instructions=vec![i(23,literal(b"/self/table-artifact/")),i(24,Op::HexEncode(93)),i(10,Op::Concat(23,24))];
            let b=f.blocks.iter_mut().find(|b|b.id=="artifact_load").unwrap();
            b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,91,90]};
        }
        p.validate().expect("bounded version-triggered table reconstruction");p
    }

    #[test]
    fn s29_table_reconstruction_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [8u32,24]{
        for tape in ["STABLE","HALF","EVERY4"]{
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
            for mode in 0..3{
                let p=refreshing_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:7,bytes:table(0,false)});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.a_credited,0);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let retained=table(g,mode==2);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode!=0);assert_eq!(artifact_writes,g);assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(artifact_writes,g+1);assert_eq!(artifact_reads,g);
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                                let next=generation(slot);
                                if next!=g{
                                    let o=Object{owner:0,version:7+next,bytes:table(next,false)};
                                    w.state.objects.insert("/public/E001/compose".into(),o.clone());
                                    replay.state.objects.insert("/public/E001/compose".into(),o);
                                }
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    assert_eq!(artifact_writes,if mode==0{0}else{generations});assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if mode!=0&&g<artifact_writes{
                        let mut expected=binding.clone();expected.extend(table(g,mode==2));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_TABLE_REFRESH mode={mode} rows={rows} queries={queries} tape={tape} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }

    #[test]
    fn s29_paid_table_economy_native(){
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
            for mode in 0..3{
                let p=refreshing_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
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
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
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
                    let retained=table(g,mode==2);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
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
                            assert!(mode!=0);assert_eq!(artifact_writes,g);assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(artifact_writes,g+1);assert_eq!(artifact_reads,g);
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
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
                    assert_eq!(artifact_writes,if mode==0{0}else{generations});assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if mode!=0&&g<artifact_writes{
                        let mut expected=binding.clone();expected.extend(table(g,mode==2));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_PAID_TABLE mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Staged investment: the same graph in both staged arms, differing
    // only in the frozen cutoff (4 versus 24, never reached during work).
    // No new resources or host synthesis; convert the actual retained table.
    fn staged_table_root(rows:u32,cutoff:u32)->Program{
        let mut p=refreshing_table_root(2,rows,24);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
        let mut construct=b.clone();
        construct.id="stage_construct".into();construct.params=ctx.clone();
        construct.instructions.drain(0..3);
        for ins in &mut construct.instructions{
            if ins.id==14{ins.op=Op::TlvReorder(91,13);}
        }
        b.instructions.truncate(3);
        b.instructions.extend([i(25,Op::ConstU32(cutoff)),i(26,Op::Div(90,25)),i(27,Op::ConstU32(0)),i(28,Op::EqU32(26,27))]);
        b.terminator=Terminator::Branch{condition:28,if_true:"read_query".into(),true_args:vec![93,12,90],
            if_false:"stage_construct".into(),false_args:vec![93,12,90]};
        let b=f.blocks.iter_mut().find(|b|b.id=="check_version").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="stage_gate".into();}else{panic!("check version");}
        let gate=Block{id:"stage_gate".into(),params:ctx.clone(),instructions:vec![i(25,Op::ConstU32(cutoff)),i(26,Op::EqU32(90,25))],
            terminator:Terminator::Branch{condition:26,if_true:"stage_construct".into(),true_args:vec![93,91,90],
                if_false:"read_query".into(),false_args:vec![93,91,90]}};
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let mut ordered=b.clone();ordered.id="stage_ordered".into();
        let mut direct=b.clone();direct.id="stage_direct".into();
        direct.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),i(42,Op::TlvLookup(91,11))];
        b.instructions=vec![i(25,Op::ConstU32(cutoff)),i(26,Op::Div(90,25)),i(27,Op::ConstU32(0)),i(28,Op::EqU32(26,27))];
        b.terminator=Terminator::Branch{condition:28,if_true:"stage_direct".into(),true_args:vec![93,91,90,40,41],
            if_false:"stage_ordered".into(),false_args:vec![93,91,90,40,41]};
        f.blocks.extend([construct,gate,direct,ordered]);
        p.validate().expect("staged table investment");p
    }

    #[test]
    fn s29_staged_table_investment_native(){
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
            for mode in [0u32,2,3,4]{
                let p=if mode<3{refreshing_table_root(mode,rows,queries)}else{staged_table_root(rows,if mode==4{4}else{24})};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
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
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                let mut built=std::collections::BTreeSet::new();let mut loaded=std::collections::BTreeSet::new();
                let mut first_investment=None;let mut first_investment_paid=0u64;let mut investment_cost=0u64;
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
                    let ordered=mode==2||(mode==4&&slot>=4);
                    let retained=table(g,ordered);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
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
                            assert!(ordered);assert!(built.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            if first_investment.is_none(){first_investment=Some(slot);first_investment_paid=credit;investment_cost+=fee;}
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(ordered&&built.contains(&g));assert!(loaded.insert(g));
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                            if first_investment==Some(slot){investment_cost+=fee;}
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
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
                    let expected_generations=if mode==2{generations}else if mode==4{generations-generation(4)}else{0};
                    assert_eq!(artifact_writes,expected_generations);assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0||mode==3{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if built.contains(&g){
                        let mut expected=binding.clone();expected.extend(table(g,true));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                if mode==4&&first_investment.is_some(){assert_eq!(first_investment,Some(4));assert_eq!(first_investment_paid,4*price);}
                assert_eq!(artifact_writes,built.len() as u64);assert_eq!(artifact_reads,loaded.len() as u64);
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_STAGED_TABLE first_investment={first_investment:?} prior_credit_A={first_investment_paid} first_investment_A={investment_cost} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }
