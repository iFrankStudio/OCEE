
    #[test]
    fn s29_plain_reuse_mixed_size_policy_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,true,true);
        }
    }

    fn committed_production_matrix(cache_matrix:bool,amortization:bool,turnover:bool,boundary:bool,semantic:bool,refresh:bool,write_boundary:bool,repair_contract:Option<bool>,verification:bool,scale_rows:Option<usize>,copy_elimination:bool,size_policy:bool,mixed_size:bool){
        let rows=scale_rows.unwrap_or(16);
        let source_len=(rows*32) as u32;
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let yield_to=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let program=|returns,blocks|Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns,blocks}]};
        let lookup=|faulty|vec![i(1,Op::ConstU32(0)),i(2,Op::ByteAt(0,1)),i(3,Op::ConstU32(1)),
            i(4,Op::ConstU32(32)),i(5,Op::ConstU32(if mixed_size{16}else{rows} as u32)),
            i(6,if faulty{Op::ConstU32(1)}else{Op::FindByteStrided(0,3,4,5,2)}),
            i(7,Op::ConstU32(3)),i(8,Op::Add(6,7)),i(9,Op::ConstU32(29)),i(10,Op::Slice(0,8,9))];
        let make_source=|generation:u8,size:usize|TableSource{version:7+u64::from(generation),bytes:(0..size as u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,generation,tag,91])[..29]);row
        }).collect()};
        let base_sources=vec![make_source(0,rows),make_source(1,rows)];
        // Nested deterministic prefixes per generation. The six-offer
        // fixture is exactly B33c/d; longer tapes extend each generation.
        let tags=[[0u8,7,3,11,5,15,2,8,6,10,12,4],
                  [9u8,0,14,1,12,6,8,4,10,5,3,15]];
        for &changed in if scale_rows.is_some(){&[true][..]}else if semantic{&[false,true][..]}else{&[false][..]}{
        for &per_version in if scale_rows.is_some(){&[4usize,12][..]}else if semantic{&[4usize][..]}else if boundary{&[1usize,2,3][..]}else if turnover{&[4usize,6,12][..]}else if amortization{&[3usize,6,12][..]}else{&[3usize][..]}{
        // Fixed total workload for turnover: only generation boundaries
        // vary. Same payload per slot across schedules; version labels
        // change independently, so no buyer price or output shift.
        let work=if boundary{6*per_version}else if turnover{24}else{2*per_version};
        let sources=if turnover{(0..work/per_version).map(|g|{
            let size=if mixed_size&&g%2==1{80-rows}else{rows};
            let mut src=make_source(if changed{g as u8}else{0},size);src.version=7+g as u64;src
        }).collect::<Vec<_>>()}else{base_sources.clone()};
        let demands=(0..work).map(|j|TableDemand{
            nonce:[(j+1) as u8;16],tag:if turnover{tags[j/12][j%12]}else{tags[j/per_version][j%per_version]},
            version:7+(j/per_version) as u64,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let n=demands.len();let endowment=demands.iter().map(|d|d.price).sum::<u64>();
        for &mode in if size_policy{&[13u32,14,15][..]}else if copy_elimination{&[10u32,11,13,14][..]}else if scale_rows.is_some(){&[5u32,10,11][..]}else if verification{&[0u32,5,6,10,11,12][..]}else if repair_contract.is_some(){&[5u32,7,9][..]}else if write_boundary{&[0u32,5,7,8][..]}else if refresh{&[0u32,5,6,7][..]}else if semantic{&[0u32,4,5,6][..]}else if turnover||amortization{&[0u32,4,5][..]}else if cache_matrix{&[4u32,5][..]}else{&[0u32,1,2,3][..]}{
            let unverified=mode>=10;
            let adaptive=mode==15;
            let raw_lookup=mode==13||mode==14||adaptive;
            let cache_matrix=mode>=4&&mode!=10&&mode!=13;
            let reuse=mode==5||mode==6||mode==7||mode==8||mode==9||mode==11||mode==12||mode==14||adaptive;
            let stale=mode==6||mode==7||mode==8||mode==9||mode==12;
            let recover=mode==7||mode==8||mode==9;
            let late=mode==8||mode==9;
            let cas=mode==9;
            let faulty=mode==2||mode==3;
            let producer=program(Type::Bytes,vec![block("entry",vec![b(0)],lookup(faulty),Terminator::Return{value:10})]);
            let ph=producer.content_hash().unwrap();
            let ctx=||vec![u(90),b(81),b(82),b(0)];
            let mut direct_ops=lookup(false);
            direct_ops.push(i(83,Op::Concat(81,10)));
            let mut blocks=vec![
                block("entry",vec![b(0)],vec![i(90,Op::ConstU32(0))],jump("header",vec![90])),
                block("header",vec![u(90)],vec![],Terminator::RepeatBounded{limit:n as u32,body:"offer".into(),body_args:vec![90],
                    done:"done".into(),done_args:vec![90]}),
                block("offer",vec![u(90)],vec![i(10,literal(OFFER.as_bytes()))],
                    yield_to(WorldCall::ReadBinary,vec![10],"offer_reply",vec![90])),
                block("offer_reply",vec![u(90),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"commit",vec![90,2])),
                block("commit",vec![u(90),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(83,Op::Slice(2,12,10)),i(13,literal(b"/sys/table-commitment"))],
                    yield_to(WorldCall::ReadBinary,vec![13],"commit_reply",vec![90,81,83])),
                block("commit_reply",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(65)),i(12,Op::EqU32(10,11))],
                    guard(12,"bind_nonce",vec![90,81,83,2])),
                block("bind_nonce",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),
                    i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,81))],guard(13,"bind_index",vec![90,81,83,2])),
                block("bind_index",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(25)),i(11,Op::ConstU32(8)),
                    i(12,Op::Slice(2,10,11)),i(13,Op::PackByte(90)),i(14,literal(&[0;7])),i(15,Op::Concat(13,14)),
                    i(16,Op::EqBytes(12,15))],guard(16,"version",vec![90,81,83,2])),
                block("version",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(17)),i(11,Op::ConstU32(8)),
                    i(84,Op::Slice(2,10,11)),i(12,Op::ConstU32(33)),i(13,Op::ConstU32(32)),i(82,Op::Slice(2,12,13)),
                    i(14,literal(b"/sys/public-compose-version"))],
                    yield_to(WorldCall::ReadBinary,vec![14],"version_reply",vec![90,81,83,82,84])),
                block("version_reply",vec![u(90),b(81),b(83),b(82),b(84),b(2)],vec![i(10,literal(&[0])),
                    i(11,Op::Concat(10,84)),i(12,Op::EqBytes(11,2))],guard(12,"source",vec![90,81,83,82])),
                block("source",vec![u(90),b(81),b(83),b(82)],vec![i(10,literal(b"/public/E001/compose"))],
                    yield_to(WorldCall::ReadBinary,vec![10],"source_reply",vec![90,81,83,82])),
                block("source_reply",vec![u(90),b(81),b(83),b(82),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(source_len+1)),i(12,Op::EqU32(10,11))],
                    guard(12,"produce",vec![90,81,83,82,2])),
                block("produce",vec![u(90),b(81),b(83),b(82),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),
                    i(12,Op::Slice(2,10,11)),i(0,Op::Concat(83,12)),i(13,Op::ConstBool(mode==0||cache_matrix))],
                    Terminator::Branch{condition:13,if_true:"direct".into(),true_args:vec![90,81,82,0],if_false:"tool".into(),false_args:vec![90,81,82,0]}),
                block("tool",ctx(),vec![i(80,literal(ph.as_bytes()))],yield_to(WorldCall::Exec,vec![80,0],"tool_reply",vec![90,81,82,0])),
                block("tool_reply",vec![u(90),b(81),b(82),b(0),b(2)],vec![i(10,literal(b"code")),
                    i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],guard(13,"candidate",vec![90,81,82,0,2])),
                block("candidate",vec![u(90),b(81),b(82),b(0),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                    i(12,literal(b"Bytes")),i(13,Op::JsonFieldBytes(11,12)),i(83,Op::Concat(81,13)),i(14,Op::Sha256(83)),
                    i(15,Op::EqBytes(14,82))],Terminator::Branch{condition:15,if_true:"emit".into(),true_args:vec![90,81,83],
                    if_false:if mode==3{"direct".into()}else{"failed".into()},false_args:if mode==3{vec![90,81,82,0]}else{vec![]}}),
                block("direct",ctx(),direct_ops,jump("direct_check",vec![90,81,82,83])),
                block("direct_check",vec![u(90),b(81),b(82),b(83)],vec![i(10,Op::Sha256(83)),i(11,Op::EqBytes(10,82))],guard(11,"emit",vec![90,81,83])),
                block("emit",vec![u(90),b(81),b(83)],vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),
                    i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],yield_to(WorldCall::Write,vec![12,83,13],"credited",vec![90])),
                block("credited",vec![u(90),b(2)],vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),i(14,Op::ConstU32(1)),i(15,Op::Add(90,14))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"header".into(),false_args:vec![15]}),
                block("done",vec![u(90)],vec![],Terminator::Return{value:90}),
                block("failed",vec![],vec![i(10,Op::ConstU32(0))],Terminator::Return{value:10})
            ];
            if cache_matrix{
                // Carry only observed version and source bytes. Both arms
                // have identical state shape; mode4 always re-reads.
                // Keep the live version check and commitment for EVERY job.
                for bl in &mut blocks{
                    if bl.id=="entry"{
                        bl.instructions.extend([i(100,literal(b"")),i(101,literal(b""))]);
                    }else if bl.id!="failed"{
                        bl.params.insert(0,b(101));bl.params.insert(0,b(100));
                    }
                    let forward=|target:&str,args:&mut Vec<u32>|{
                        if target!="failed"{args.splice(0..0,[100,101]);}
                    };
                    match &mut bl.terminator{
                        Terminator::Jump{target,args}=>forward(target,args),
                        Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                            forward(if_true,true_args);forward(if_false,false_args);
                        },
                        Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                        Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                            forward(body,body_args);forward(done,done_args);
                        },
                        _=>{}
                    }
                }
                let v=blocks.iter_mut().find(|bl|bl.id=="version_reply").unwrap();
                v.terminator=guard(12,"cache_check",vec![100,101,90,81,83,82,84]);
                let source=blocks.iter_mut().find(|bl|bl.id=="source").unwrap();
                source.params.push(b(84));
                if let Terminator::Yield{next_args,..}=&mut source.terminator{next_args.push(84);}
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                reply.params.insert(reply.params.len()-1,b(84));
                // Preserve binary feedback including success prefix. Cache
                // exactly what the normal length-checked path consumed.
                reply.terminator=guard(12,"produce",vec![84,2,90,81,83,82,2]);
                blocks.extend([
                    block("cache_check",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(84)],
                        if stale{vec![i(12,Op::Len(101)),i(13,Op::ConstU32(source_len+1)),i(10,Op::EqU32(12,13)),i(11,Op::ConstBool(reuse))]}else{vec![i(10,Op::EqBytes(100,84)),i(11,Op::ConstBool(reuse))]},
                        Terminator::Branch{condition:10,if_true:"cache_gate".into(),true_args:vec![100,101,90,81,83,82,84,11],
                            if_false:"source".into(),false_args:vec![100,101,90,81,83,82,84]}),
                    block("cache_gate",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(84),p(11,Type::Bool)],vec![],
                        Terminator::Branch{condition:11,if_true:if recover{"spec_prepare".into()}else{"produce".into()},
                            true_args:if recover{vec![100,101,90,81,83,82,84]}else{vec![100,101,90,81,83,82,101]},
                            if_false:"source".into(),false_args:vec![100,101,90,81,83,82,84]})
                ]);
                if recover{
                    // Try the observed cached source. A rejected commitment
                    // leads once to the ordinary fresh-read path, whose own
                    // independent candidate check still fails closed.
                    let mut spec_ops=lookup(false);
                    spec_ops.extend([i(83,Op::Concat(81,10)),i(14,Op::Sha256(83)),i(15,Op::EqBytes(14,82))]);
                    // tag is kept under register 85 to avoid the receipt ID.
                    blocks.extend([
                        block("spec_prepare",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84)],
                            vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),i(12,Op::Slice(101,10,11)),i(0,Op::Concat(85,12))],
                            jump("spec_check",vec![100,101,90,81,85,82,84,0])),
                        block("spec_check",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(0)],spec_ops,
                            Terminator::Branch{condition:15,if_true:"emit".into(),true_args:vec![100,101,90,81,83],
                                if_false:if late{"spec_emit".into()}else{"source".into()},
                                false_args:if late{vec![100,101,90,81,85,82,84,83]}else{vec![100,101,90,81,85,82,84]}})
                    ]);
                    if late{
                        // Deliberately commit despite the rejected digest.
                        // On actual successful write feedback, refresh:
                        // a_credited is omitted on zero in the JSON ABI.
                        // The observer independently checks zero payment.
                        blocks.extend([
                            block("spec_emit",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(83)],
                                vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],
                                yield_to(WorldCall::Write,vec![12,83,13],"spec_credit",vec![100,101,90,81,85,82,84])),
                            block("spec_credit",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                                guard(13,if cas{"repair_version"}else{"source"},if cas{vec![100,101,90,81,85,82,84,2]}else{vec![100,101,90,81,85,82,84]}))
                        ]);
                        if cas{
                            let mut repair_ops=lookup(false);
                            repair_ops.extend([i(83,Op::Concat(81,10)),i(14,Op::Sha256(83)),i(15,Op::EqBytes(14,82))]);
                            blocks.extend([
                                // Verify the actual create-only success payload (version 0).
                                block("repair_version",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                    vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(&[0;8])),i(13,Op::EqBytes(11,12))],
                                    guard(13,"repair_read",vec![100,101,90,81,85,82,84])),
                                block("repair_read",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84)],
                                    vec![i(10,literal(b"/public/E001/compose"))],
                                    yield_to(WorldCall::ReadBinary,vec![10],"repair_reply",vec![100,101,90,81,85,82,84])),
                                block("repair_reply",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(source_len+1)),i(12,Op::EqU32(10,11))],
                                    guard(12,"repair_prepare",vec![84,2,90,81,85,82])),
                                block("repair_prepare",vec![b(100),b(101),u(90),b(81),b(85),b(82)],
                                    vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),i(12,Op::Slice(101,10,11)),i(0,Op::Concat(85,12))],
                                    jump("repair_check",vec![100,101,90,81,82,0])),
                                block("repair_check",vec![b(100),b(101),u(90),b(81),b(82),b(0)],repair_ops,
                                    guard(15,"repair_emit",vec![100,101,90,81,83])),
                                block("repair_emit",vec![b(100),b(101),u(90),b(81),b(83)],
                                    vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),i(13,Op::ConstU32(0))],
                                    yield_to(WorldCall::Write,vec![12,83,13],"repair_written",vec![100,101,90,81])),
                                block("repair_written",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                                    guard(13,"repair_confirm",vec![100,101,90,81])),
                                // The unchanged legacy ABI omits zero credit. Read
                                // the actual FIFO offer instead; no direct policy
                                // flag is visible to the organism.
                                block("repair_confirm",vec![b(100),b(101),u(90),b(81)],
                                    vec![i(10,literal(OFFER.as_bytes()))],
                                    yield_to(WorldCall::ReadBinary,vec![10],"repair_offer",vec![100,101,90,81])),
                                block("repair_offer",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                                    guard(12,"repair_advance",vec![100,101,90,81,2])),
                                block("repair_advance",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,81)),i(14,Op::Add(90,10))],
                                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"header".into(),false_args:vec![100,101,14]})
                            ]);
                        }
                    }
                }
            }
            if unverified{
                // No commitment observation, no digest, no hidden answer.
                // Direct arm does not need a version read. Cache arms still
                // obtain the actual current version via the paid public read.
                let offer_reply=blocks.iter_mut().find(|bl|bl.id=="offer_reply").unwrap();
                offer_reply.terminator=guard(12,"plain_offer",if cache_matrix{vec![100,101,90,2]}else{vec![90,2]});
                let offer_ops=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(83,Op::Slice(2,12,10)),i(82,literal(b""))];
                if cache_matrix{
                    let mut ops=offer_ops;
                    ops.push(i(14,literal(b"/sys/public-compose-version")));
                    blocks.extend([
                        block("plain_offer",vec![b(100),b(101),u(90),b(2)],ops,
                            yield_to(WorldCall::ReadBinary,vec![14],"plain_version",vec![100,101,90,81,83,82])),
                        block("plain_version",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(2)],
                            vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                            guard(12,"plain_bind",vec![100,101,90,81,83,82,2])),
                        block("plain_bind",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(2)],
                            vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11)),
                                i(13,Op::ConstU32(1)),i(14,Op::ConstU32(8)),i(84,Op::Slice(2,13,14))],
                            guard(12,"cache_check",vec![100,101,90,81,83,82,84]))
                    ]);
                }else{
                    blocks.push(block("plain_offer",vec![u(90),b(2)],offer_ops,jump("source",vec![90,81,83,82])));
                }
                let check=blocks.iter_mut().find(|bl|bl.id=="direct_check").unwrap();
                check.instructions.clear();
                check.terminator=jump("emit",if cache_matrix{vec![100,101,90,81,83]}else{vec![90,81,83]});
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.terminator=jump("direct",if cache_matrix{vec![100,101,90,81,82,0]}else{vec![90,81,82,0]});
                blocks.retain(|bl|!matches!(bl.id.as_str(),"commit"|"commit_reply"|"bind_nonce"|"bind_index"|"version"|"version_reply"|"tool"|"tool_reply"|"candidate"));
            }
            if raw_lookup{
                // The already observed binary reply is status byte + full
                // source. Query tag remains separate; search from offset 1.
                // No full-source Slice or Concat; only the 29-byte payload
                // is sliced. The full scan and actual source reads remain
                // metered, no changes to the VM or world contract.
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(83,10)),i(12,Op::ConstU32(1)),
                    i(13,Op::ConstU32(32)),i(14,Op::ConstU32(rows as u32)),i(15,Op::FindByteStrided(2,12,13,14,11)),
                    i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),i(18,Op::ConstU32(29)),i(19,Op::Slice(2,17,18)),
                    i(20,Op::Concat(81,19))];
                prod.terminator=jump("emit",if cache_matrix{vec![100,101,90,81,20]}else{vec![90,81,20]});
                blocks.retain(|bl|!matches!(bl.id.as_str(),"direct"|"direct_check"));
            }
            if adaptive{
                // Same root for both actual source sizes: no host-side size
                // constant enters its executable blocks. Use the last
                // observed source length to choose the next observation path.
                let offer=blocks.iter_mut().find(|bl|bl.id=="plain_offer").unwrap();
                offer.instructions.pop(); // old version-read literal
                offer.instructions.extend([i(14,Op::Len(101)),i(15,Op::ConstU32(2049)),i(16,Op::EqU32(14,15))]);
                offer.terminator=Terminator::Branch{condition:16,if_true:"size_version".into(),
                    true_args:vec![100,101,90,81,83,82],if_false:"source".into(),
                    false_args:vec![100,101,90,81,83,82,82]};
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                reply.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))];
                reply.terminator=Terminator::Branch{condition:12,if_true:"produce".into(),
                    true_args:vec![82,2,90,81,83,82,2],if_false:"size_large".into(),false_args:vec![90,81,83,82,84,2]};
                // Count rows from the received binary reply, not the fixture.
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions.splice(4..5,[i(21,Op::Len(2)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13))]);
                blocks.extend([
                    block("size_version",vec![b(100),b(101),u(90),b(81),b(83),b(82)],
                        vec![i(14,literal(b"/sys/public-compose-version"))],
                        yield_to(WorldCall::ReadBinary,vec![14],"plain_version",vec![100,101,90,81,83,82])),
                    block("size_large",vec![u(90),b(81),b(83),b(82),b(84),b(2)],
                        vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                        guard(12,"size_bound",vec![90,81,83,82,84,2])),
                    block("size_bound",vec![u(90),b(81),b(83),b(82),b(84),b(2)],
                        vec![i(10,Op::Len(84)),i(11,Op::ConstU32(8)),i(12,Op::EqU32(10,11))],
                        Terminator::Branch{condition:12,if_true:"produce".into(),true_args:vec![84,2,90,81,83,82,2],
                            if_false:"size_bind_read".into(),false_args:vec![90,81,83,82,2]}),
                    // Cold or previously small: bind a newly observed large
                    // source before any result write. FIFO cannot advance
                    // between this source read and this paid version read.
                    block("size_bind_read",vec![u(90),b(81),b(83),b(82),b(101)],
                        vec![i(14,literal(b"/sys/public-compose-version"))],
                        yield_to(WorldCall::ReadBinary,vec![14],"size_bind_reply",vec![90,81,83,82,101])),
                    block("size_bind_reply",vec![u(90),b(81),b(83),b(82),b(101),b(2)],
                        vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                        guard(12,"size_bind_ok",vec![90,81,83,82,101,2])),
                    block("size_bind_ok",vec![u(90),b(81),b(83),b(82),b(101),b(2)],
                        vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11)),
                            i(13,Op::ConstU32(1)),i(14,Op::ConstU32(8)),i(84,Op::Slice(2,13,14))],
                        guard(12,"produce",vec![84,101,90,81,83,82,101]))
                ]);
            }
            if mixed_size&&!adaptive{
                // Strong fixed-policy controls accept either observed shape.
                // Only their caching decisions stay fixed. No size label is
                // passed into the root; count rows from actual bytes.
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                let ok_args=if cache_matrix{vec![84,2,90,81,83,82,2]}else{vec![90,81,83,82,2]};
                let params=reply.params.clone();
                let forwarded:Vec<u32>=params.iter().map(|p|p.id).collect();
                reply.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))];
                reply.terminator=Terminator::Branch{condition:12,if_true:"produce".into(),true_args:ok_args.clone(),
                    if_false:"fixed_large".into(),false_args:forwarded};
                blocks.push(block("fixed_large",params,
                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"produce",ok_args)));
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions.splice(4..5,[i(21,Op::Len(2)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13))]);
            }
            // Static false branches are still valid and accounted installation.
            let root=program(Type::U32,std::mem::take(&mut blocks));
            let hash=root.content_hash().expect("committed production graph");
            if mixed_size&&adaptive{
                assert_eq!(hash,"d0528661708c253d31fc6f044276ae2ad15230c36d0c32281f1480e14392e13b");
            }
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
            let mut w=if repair_contract==Some(true){World::with_repairable_committed_table_escrow(cfg,sources.clone(),demands.clone(),endowment,8)}
                else{World::with_committed_table_escrow(cfg,sources.clone(),demands.clone(),endowment,8)}.unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{ph}"),producer.canonical_bytes()),
                (format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            while w.state.step<118{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut paid=0usize;let mut execs=0usize;let mut commits=0usize;let mut mismatches=0usize;
            let mut first_paid=None;let mut gas_stop=false;let mut poison_writes=0usize;let mut cas_writes=0usize;let mut cas_paid=0usize;let mut conflict_stop=false;let mut source_reads=0usize;let mut version_reads=0usize;let mut version_at=vec![];let mut source_at=vec![];let mut prefix_earned=vec![];
            while w.state.step<if turnover||amortization{400}else{220}{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                if late&&r.code==Code::Conflict{
                    assert_eq!(poison_writes,1);assert_eq!(r.a_credited,0);
                    let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                    let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                    let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                    let expected_key=format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
                    match &w.audit.last().unwrap().action{
                        Some(Action::Write{key,bytes,..})=>{assert_eq!(key,&expected_key);assert_eq!(bytes,&receipt);}
                        _=>panic!("expected corrected create-only write")
                    }
                    let poisoned=&w.state.objects[&expected_key];
                    assert_eq!(poisoned.version,0);assert_ne!(poisoned.bytes,receipt);
                    conflict_stop=true;break;
                }
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/table-commitment"=>{
                        let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                        let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                        let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                        assert_eq!(r.gas_charged,8);assert_eq!(&r.payload[..16],&d.nonce);
                        assert_eq!(&r.payload[16..24],&d.version.to_le_bytes());assert_eq!(&r.payload[24..32],&(paid as u64).to_le_bytes());
                        assert_eq!(&r.payload[32..],Sha256::digest(&receipt).as_slice());commits+=1;
                    },
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                        let d=&demands[paid];assert_eq!(r.payload,d.version.to_le_bytes());assert_eq!(r.a_credited,0);
                        version_reads+=1;version_at.push(paid);
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                        let d=&demands[paid];assert_eq!(r.payload,sources[(d.version-7) as usize].bytes);
                        source_reads+=1;source_at.push(paid);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(program_hash,&ph);assert_eq!(input[0],demands[paid].tag);
                        let source=&sources[(demands[paid].version-7) as usize].bytes;
                        assert_eq!(&input[1..],source.as_slice());
                        let row=if faulty{&source[..32]}else{source.chunks_exact(32).find(|r|r[0]==input[0]).unwrap()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(row[3..].to_vec()));
                        if row[0]!=input[0]{mismatches+=1;}execs+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                        let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                        let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        if (late||unverified)&&bytes!=&receipt{
                            assert_eq!(r.a_credited,0);assert_eq!(w.state.objects[key].bytes,*bytes);
                            poison_writes+=1;assert_eq!(*expected_version,None);
                            assert_eq!(poison_writes,cas_writes+1);
                            if unverified{assert_eq!(mode,12);assert!(changed);break;}
                        }else{
                            assert_eq!(bytes,&receipt);
                            if cas&&*expected_version==Some(0){
                                cas_writes+=1;assert_eq!(poison_writes,cas_writes);
                                assert_eq!(w.state.objects[key].version,1);
                                assert_eq!(w.state.objects[key].bytes,receipt);
                                assert_eq!(r.a_credited,if repair_contract==Some(true){d.price}else{0});
                                if r.a_credited>0{cas_paid+=1;paid+=1;prefix_earned.push(earned);}
                            }else{
                                assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                if paid==0{first_paid=Some(k);}paid+=1;prefix_earned.push(earned);
                            }
                        }
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(first_paid.is_some_and(|k|k<128));
            if mode==2{assert_eq!(paid,1);assert_eq!(mismatches,1);assert_eq!(execs,2);assert!(!gas_stop);}
            else if unverified&&stale&&changed{assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,0);assert_eq!(poison_writes,1);}
            else if cas&&changed&&repair_contract==Some(false){assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);assert_eq!(cas_writes,1);assert_eq!(cas_paid,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            else if late&&!cas&&changed{assert!(!gas_stop);assert!(conflict_stop);assert_eq!(poison_writes,1);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);}
            else if stale&&!recover&&changed{assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            else if !gas_stop{assert_eq!(paid,n);assert_eq!(commits,if unverified{0}else{n});assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(n as u32)));}
            if mode==0||cache_matrix||unverified{assert_eq!(execs,0);}
            if !gas_stop&&mixed_size{
                let expected_source=(0..n).filter(|&j|mode==13||j%per_version==0||(adaptive&&sources[j/per_version].bytes.len()==512)).collect::<Vec<_>>();
                let expected_version=(0..n).filter(|&j|mode==14||(adaptive&&(sources[j/per_version].bytes.len()==2048||(j>0&&sources[(j-1)/per_version].bytes.len()==2048)))).collect::<Vec<_>>();
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
            }else if !gas_stop&&mode!=2{assert_eq!(source_at,if late&&changed&&(!cas||repair_contract==Some(false)){vec![0,per_version]}else if recover{if changed{(0..n).step_by(per_version).collect::<Vec<_>>()}else{vec![0]}}else if stale{vec![0]}else if reuse&&(!adaptive||rows==64){(0..n).step_by(per_version).collect::<Vec<_>>()}else{(0..n).collect::<Vec<_>>()});}
            if let Some(repair)=repair_contract{
                if !gas_stop&&cas&&changed&&repair{assert_eq!(cas_writes,5);assert_eq!(cas_paid,5);assert_eq!(poison_writes,5);}
                if !cas||!changed{assert_eq!(cas_writes,0);assert_eq!(cas_paid,0);}
                println!("S29_CAS_REPAIR_AUDIT repair={repair} changed={changed} mode={mode} poison_writes={poison_writes} cas_writes={cas_writes} cas_paid={cas_paid} conflict_stop={conflict_stop}");
            }else if write_boundary{println!("S29_WRITE_BOUNDARY_AUDIT changed={changed} mode={mode} poison_writes={poison_writes} conflict_stop={conflict_stop}");}
            if (!late&&!unverified)||!changed||mode==10||mode==11{assert_eq!(poison_writes,0);assert!(!conflict_stop);}
            if mixed_size{
                if !gas_stop{assert_eq!(paid,n);assert_eq!(poison_writes,0);}
                println!("S29_MIXED_SIZE_AUDIT first_rows={rows} per_version={per_version} mode={mode} version_reads={version_reads} version_at={version_at:?} poison_writes={poison_writes}");
            }else if size_policy{
                if !gas_stop{
                    assert_eq!(paid,n);assert_eq!(poison_writes,0);
                    assert_eq!(version_reads,if mode==14||(adaptive&&rows==64){n}else{0});
                }
                println!("S29_SIZE_POLICY_AUDIT rows={rows} per_version={per_version} mode={mode} version_reads={version_reads} poison_writes={poison_writes}");
            }else if let Some(rows)=scale_rows{if copy_elimination{println!("S29_COPY_ELIMINATION_AUDIT rows={rows} per_version={per_version} mode={mode} poison_writes={poison_writes}");}else{println!("S29_SOURCE_SCALE_AUDIT rows={rows} per_version={per_version} mode={mode} poison_writes={poison_writes}");}}
            else if verification{println!("S29_VERIFICATION_AUDIT changed={changed} mode={mode} poison_writes={poison_writes}");}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("{} per_version={per_version} mode={mode} reuse={reuse} source_reads={source_reads} source_at={source_at:?} prefix_earned={prefix_earned:?} paid={paid} commits={commits} execs={execs} mismatches={mismatches} first_paid={first_paid:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true",if mixed_size{"S29_MIXED_SIZE"}else if size_policy{"S29_SIZE_POLICY"}else if copy_elimination{"S29_COPY_ELIMINATION"}else if scale_rows.is_some(){ "S29_SOURCE_SCALE" }else if verification{if changed{"S29_VERIFICATION_VALUE_CHANGED"}else{"S29_VERIFICATION_VALUE_IDENTICAL"}}else if repair_contract.is_some(){if changed{"S29_COMMITTED_CAS_REPAIR_CHANGED"}else{"S29_COMMITTED_CAS_REPAIR_IDENTICAL"}}else if write_boundary{if changed{"S29_COMMITTED_WRITE_BOUNDARY_CHANGED"}else{"S29_COMMITTED_WRITE_BOUNDARY_IDENTICAL"}}else if refresh{if changed{"S29_COMMITTED_REUSE_REFRESH_CHANGED"}else{"S29_COMMITTED_REUSE_REFRESH_IDENTICAL"}}else if semantic{if changed{"S29_COMMITTED_REUSE_SEMANTIC_CHANGED"}else{"S29_COMMITTED_REUSE_SEMANTIC_IDENTICAL"}}else if boundary{"S29_COMMITTED_REUSE_BREAK_EVEN"}else if turnover{"S29_COMMITTED_REUSE_TURNOVER"}else if amortization{"S29_COMMITTED_REUSE_AMORTIZATION"}else if cache_matrix{"S29_COMMITTED_SOURCE_REUSE"}else{"S29_COMMITTED_PRODUCTION"});
        }
        }
        }
    }
