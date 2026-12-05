


    // A real paid code replacement, not a policy flag. Candidate is supplied
    // by the researcher as a literal, never preinstalled by the host.
    fn six_slot_continuation()->Program{
        let mut p=chain_root();
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}
        else{panic!("bounded continuation");}
        p.validate().unwrap();p
    }

    fn earned_upgrade_root(activate:bool)->Program{
        let mut p=repeated_summary_choice_root(3);
        let candidate=six_slot_continuation();
        let hash=candidate.content_hash().unwrap();
        let bytes=candidate.canonical_bytes();
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="upgrade_dispatch".into();}
        else{panic!("bounded root");}
        f.blocks.extend([
            Block{id:"upgrade_dispatch".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"upgrade_install".into(),true_args:vec![90],
                    if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"upgrade_install".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(format!("/self/versions/{hash}").as_bytes())),i(11,literal(&bytes)),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"upgrade_installed".into(),next_args:vec![90]}},
            Block{id:"upgrade_installed".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"upgrade_activate".into(),true_args:vec![90],
                    if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"upgrade_activate".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/active")),i(11,literal(hash.as_bytes())),i(12,Op::ConstU32(0))],
                terminator:if activate{
                    Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"upgrade_failed".into(),next_args:vec![90]}
                }else{
                    Terminator::Jump{target:"summary_dispatch".into(),args:vec![90]}
                }},
            // Successful active CAS invalidates this continuation; any reply
            // delivered here means activation did not switch to the candidate.
            Block{id:"upgrade_failed".into(),params:fb,instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        // The non-activating control does not need a dangling unreachable block.
        if !activate{f.blocks.retain(|b|b.id!="upgrade_failed");}
        p.validate().expect("typed earned-funded replacement");p
    }

    // The source is the actually installed active root. The researcher
    // supplies only a compact splice recipe, not the full candidate.
    fn compact_earned_upgrade_root(activate:bool,range:bool,binary:bool,fused:bool)->Program{
        let mut p=earned_upgrade_root(activate);
        let candidate=six_slot_continuation();
        let target=candidate.canonical_bytes();
        let hash=candidate.content_hash().unwrap();
        let canonical_block=|b:&Block|serde_json::to_vec(&serde_json::to_value(b).unwrap()).unwrap();
        let find=|hay:&[u8],needle:&[u8]|hay.windows(needle.len()).position(|w|w==needle).unwrap();
        let cb=&candidate.functions[0].blocks;
        let header=canonical_block(cb.iter().find(|b|b.id=="chain_header").unwrap());
        let read=canonical_block(cb.iter().find(|b|b.id=="chain_read").unwrap());
        let last=canonical_block(cb.last().unwrap());
        let prefix=find(&target,&header);
        let start=find(&target,&read);
        let end=find(&target,&last)+last.len();
        let middle=target[prefix..start].to_vec();
        let tail=target[end..].to_vec();
        let source=p.canonical_bytes();
        let source_start=find(&source,&read);
        let source_end=find(&source,&last)+last.len();
        assert_eq!(&source[..prefix],&target[..prefix]);
        assert_eq!(&source[source_start..source_end],&target[start..end]);
        assert!(middle.len()+tail.len()<target.len()/4);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let install=f.blocks.iter_mut().find(|b|b.id=="upgrade_install").unwrap();
        install.instructions=vec![i(10,literal(b"/self/active"))];
        install.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"compact_active".into(),next_args:vec![90]};
        f.blocks.extend([
            Block{id:"compact_active".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compact_read".into(),true_args:vec![90,2],if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"compact_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"/self/versions/")),i(13,Op::Concat(12,11))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![13],next:"compact_source".into(),next_args:vec![90]}},
            Block{id:"compact_source".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compact_build".into(),true_args:vec![90,2],if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"compact_build".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,Op::ConstU32(0)),i(13,Op::ConstU32(prefix as u32)),i(14,Op::Slice(11,12,13)),
                i(15,literal(&middle)),i(16,Op::Concat(14,15)),
                i(17,Op::ConstU32(source_start as u32)),i(18,Op::ConstU32((source_end-source_start) as u32)),
                i(19,Op::Slice(11,17,18)),i(20,Op::Concat(16,19)),
                i(21,literal(&tail)),i(22,Op::Concat(20,21)),
                i(23,literal(format!("/self/versions/{hash}").as_bytes())),i(24,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,22,24],next:"upgrade_installed".into(),next_args:vec![90]}}
        ]);
        if range{
            assert!((1..=4096).contains(&prefix));
            assert!((1..=4096).contains(&(source_end-source_start)));
            f.blocks.retain(|b|!matches!(b.id.as_str(),"compact_read"|"compact_source"|"compact_build"));
            let hash_ctx=vec![ctx[0].clone(),Param{id:91,ty:Type::Bytes}];
            let mut first_fb=hash_ctx.clone();first_fb.push(Param{id:2,ty:Type::Bytes});
            let mut prefix_ctx=hash_ctx.clone();prefix_ctx.push(Param{id:92,ty:Type::Bytes});
            let mut second_fb=prefix_ctx.clone();second_fb.push(Param{id:2,ty:Type::Bytes});
            f.blocks.extend([
                Block{id:"compact_read".into(),params:vec![ctx[0].clone(),Param{id:2,ty:Type::Bytes}],
                    instructions:vec![
                        i(10,literal(b"payload")),i(91,Op::JsonFieldBytes(2,10)),
                        i(11,literal(format!("/sys/self-range/0/{prefix}/versions/").as_bytes())),
                        i(12,Op::Concat(11,91))],
                    terminator:Terminator::Yield{call:WorldCall::Read,args:vec![12],next:"range_first".into(),next_args:vec![90,91]}},
                Block{id:"range_first".into(),params:first_fb,instructions:vec![
                    // Decode once; errors have empty payload, never the exact positive length.
                    i(10,literal(b"payload")),i(92,Op::JsonFieldBytes(2,10)),i(11,Op::Len(92)),
                    i(12,Op::ConstU32(prefix as u32)),i(13,Op::EqU32(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"range_second_read".into(),true_args:vec![90,91,92],
                        if_false:"failed".into(),false_args:vec![90]}},
                Block{id:"range_second_read".into(),params:prefix_ctx,instructions:vec![
                    i(10,literal(format!("/sys/self-range/{source_start}/{}/versions/",source_end-source_start).as_bytes())),
                    i(11,Op::Concat(10,91))],
                    terminator:Terminator::Yield{call:WorldCall::Read,args:vec![11],next:"range_second".into(),next_args:vec![90,91,92]}},
                Block{id:"range_second".into(),params:second_fb,instructions:vec![
                    i(10,literal(b"payload")),i(93,Op::JsonFieldBytes(2,10)),i(11,Op::Len(93)),
                    i(12,Op::ConstU32((source_end-source_start) as u32)),i(13,Op::EqU32(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"range_build".into(),true_args:vec![90,92,93],
                        if_false:"failed".into(),false_args:vec![90]}},
                Block{id:"range_build".into(),params:vec![ctx[0].clone(),Param{id:92,ty:Type::Bytes},Param{id:93,ty:Type::Bytes}],
                    instructions:vec![
                        i(10,literal(&middle)),i(11,Op::Concat(92,10)),
                        i(12,literal(&tail)),i(13,Op::Concat(93,12)),i(14,Op::Concat(11,13)),
                        i(15,literal(format!("/self/versions/{hash}").as_bytes())),i(16,Op::ConstU32(u32::MAX))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![15,14,16],next:"upgrade_installed".into(),next_args:vec![90]}}
            ]);
        }
        if binary{
            assert!(range);
            for name in ["compact_read","range_second_read"]{
                let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
                if let Terminator::Yield{call,..}=&mut b.terminator{*call=WorldCall::ReadBinary;}
                else{panic!("range read");}
            }
            // Decode the exact same two ranges using the compact status + bytes
            // view. Length and status are independently checked before slicing.
            for (name,reg,count,ok,args) in [
                ("range_first",92,prefix,"range_first_decode",vec![90,91,2]),
                ("range_second",93,source_end-source_start,"range_second_decode",vec![90,91,92,2])
            ]{
                let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
                let params=b.params.clone();
                let old_terminator=b.terminator.clone();
                b.instructions=vec![
                    i(10,Op::Len(2)),i(11,Op::ConstU32((count+1) as u32)),i(12,Op::EqU32(10,11))];
                b.terminator=Terminator::Branch{condition:12,if_true:ok.into(),true_args:args,
                    if_false:"failed".into(),false_args:vec![90]};
                let (status_target,status_args)=if reg==92{("range_first_payload",vec![90,91,2])}
                    else{("range_second_payload",vec![90,91,92,2])};
                f.blocks.push(Block{id:ok.into(),params:params.clone(),instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))],
                    terminator:Terminator::Branch{condition:12,if_true:status_target.into(),true_args:status_args,
                        if_false:"failed".into(),false_args:vec![90]}});
                let (next,next_args)=match old_terminator{
                    Terminator::Branch{if_true,true_args,..}=>(if_true,true_args),
                    _=>panic!("range decode branch")
                };
                f.blocks.push(Block{id:status_target.into(),params,instructions:vec![
                    i(10,Op::ConstU32(1)),i(11,Op::ConstU32(count as u32)),i(reg,Op::Slice(2,10,11))],
                    terminator:Terminator::Jump{target:next,args:next_args}});
            }
        }
        if fused{
            assert!(binary);
            let b=f.blocks.iter_mut().find(|b|b.id=="range_build").unwrap();
            b.instructions=vec![
                i(10,literal(&middle)),i(12,literal(&tail)),i(14,Op::Concat4(92,10,93,12)),
                i(15,literal(format!("/self/versions/{hash}").as_bytes())),i(16,Op::ConstU32(u32::MAX))];
        }
        p.validate().expect("typed compact splice root");
        // The recipe offsets are deliberately frozen against the actual
        // resulting root. Appended blocks must not shift shared sections.
        let actual=p.canonical_bytes();
        assert_eq!(&actual[..prefix],&target[..prefix]);
        assert_eq!(&actual[source_start..source_end],&target[start..end]);
        assert!(!actual.windows(target.len()).any(|v|v==target.as_slice()));
        assert!(actual.len()<source.len());
        p
    }

    // Prior native cost: fused construction 865A + activation 29A.
    // Reserve 200A for the first short productive task, plus 64A for
    // paid observation/decision overhead. A one-step liquidity test,
    // not a prediction of future profits or of the full task tape.
    const UPGRADE_RESERVE_GATE:u32=865+29+200+64;
    fn reserve_earned_upgrade_root(enforce:bool)->Program{
        let mut p=compact_earned_upgrade_root(true,true,true,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let d=f.blocks.iter_mut().find(|b|b.id=="upgrade_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="reserve_read".into();}
        else{panic!("upgrade dispatch");}
        f.blocks.extend([
            Block{id:"reserve_read".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"reserve_reply".into(),next_args:vec![90]}},
            Block{id:"reserve_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"reserve_decide".into(),true_args:vec![90,2],
                    if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"reserve_decide".into(),params:fb,instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(UPGRADE_RESERVE_GATE)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if enforce{"summary_dispatch".into()}else{"upgrade_install".into()},
                    true_args:vec![90],if_false:"upgrade_install".into(),false_args:vec![90]}}
        ]);
        p.validate().unwrap();p
    }

    // Favorable counterfactual: the identical candidate is already
    // installed and paid for during setup in BOTH arms. Only the decision
    // to keep the old root or CAS to the candidate differs at slot six.
    // Researcher-proposed productive candidate: preserve the original
    // absolute-slot choice rule, remove redundant outer JSON decoding.
    // Same offered task bytes, SHA256 receipt, prices and ordinary writes.
    fn efficient_value_tail(start:u32)->Program{
        assert!(start==0||start==3||start==6);
        let mut p=repeated_summary_choice_root(3);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(90,Op::ConstU32(start))];
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12-start;}
        else{panic!("tail bound");}
        let read=f.blocks.iter_mut().find(|b|b.id=="chain_read").unwrap();
        if let Terminator::Yield{call,..}=&mut read.terminator{*call=WorldCall::ReadBinary;}
        else{panic!("offer read");}
        let offer=f.blocks.iter_mut().find(|b|b.id=="offer").unwrap();
        offer.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        assert_eq!(compute.instructions[1].op,Op::JsonFieldBytes(2,10));
        compute.instructions.splice(0..2,[
            i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),i(11,Op::Slice(2,31,32))]);
        // The summary itself already is a six-byte wire record.
        for name in ["summary_read_ten","summary_read_digit"]{
            let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
            if let Terminator::Yield{call,..}=&mut b.terminator{*call=WorldCall::ReadBinary;}
            else{panic!("summary read");}
        }
        let reply=f.blocks.iter_mut().find(|b|b.id=="summary_reply").unwrap();
        reply.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))];
        let shape=f.blocks.iter_mut().find(|b|b.id=="summary_shape").unwrap();
        shape.instructions=vec![i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),
            i(11,Op::Slice(2,31,32)),i(12,Op::Len(11)),i(13,Op::ConstU32(6)),i(14,Op::EqU32(12,13))];
        p.validate().unwrap();p
    }

    // Small persistent policy record; both executable branches are already
    // present in the initial root. This is reconfiguration, not code invention.
    fn local_policy_root(fast:bool)->Program{
        let mut p=repeated_summary_choice_root(3);
        let tail=efficient_value_tail(3);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="policy_dispatch".into();}
        else{panic!("bounded root");}
        f.blocks.extend([
            Block{id:"policy_dispatch".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(3)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"policy_write".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"policy_write".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/production-policy")),i(11,literal(&[u8::from(fast)])),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"policy_written".into(),next_args:vec![90]}},
            Block{id:"policy_written".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"policy_read".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"policy_read".into(),params:ctx.clone(),instructions:vec![i(10,literal(b"/self/production-policy"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"policy_choose".into(),next_args:vec![90]}},
            Block{id:"policy_choose".into(),params:fb,instructions:vec![i(10,literal(&[0,1])),i(11,Op::EqBytes(2,10))],
                terminator:Terminator::Branch{condition:11,if_true:"fast_chain_header".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}}
        ]);
        let rename=|s:&mut String|{*s=format!("fast_{s}");};
        for mut b in tail.functions[0].blocks.iter().filter(|b|b.id!="entry").cloned(){
            rename(&mut b.id);
            match &mut b.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}|Terminator::RepeatScoped{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                Terminator::Return{..}=>{}
            }
            f.blocks.push(b);
        }
        p.validate().unwrap();p
    }

    // Share all task processing, choice, output, receipt and loop blocks.
    // Only wire adapters differ; the persistent policy selects the adapter.
    fn shared_policy_root(fast:bool)->Program{
        let mut p=local_policy_root(fast);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        f.blocks.retain(|b|!b.id.starts_with("fast_"));
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut key_ctx=ctx.clone();key_ctx.push(Param{id:14,ty:Type::Bytes});
        let find=|blocks:&[Block],name:&str|blocks.iter().position(|b|b.id==name).unwrap();
        let n=find(&f.blocks,"policy_choose");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="policy_fast".into();}
        else{panic!("policy choice");}
        let n=find(&f.blocks,"chain_read");
        f.blocks[n].instructions.clear();
        f.blocks[n].terminator=Terminator::Branch{condition:91,if_true:"offer_read_binary".into(),true_args:vec![90],
            if_false:"offer_read_json".into(),false_args:vec![90]};
        let n=find(&f.blocks,"offer");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="offer_payload_json".into();}
        else{panic!("offer status");}
        let n=find(&f.blocks,"compute");
        assert_eq!(f.blocks[n].instructions[1].op,Op::JsonFieldBytes(2,10));
        f.blocks[n].instructions.drain(0..2);
        f.blocks[n].params[1].id=11;
        for (name,key) in [("summary_read_ten",10),("summary_read_digit",14)]{
            let n=find(&f.blocks,name);
            f.blocks[n].terminator=Terminator::Jump{target:"summary_wire".into(),args:vec![90,key]};
        }
        let n=find(&f.blocks,"summary_reply");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="summary_payload_json".into();}
        else{panic!("summary status");}
        let n=find(&f.blocks,"summary_shape");
        f.blocks[n].instructions.drain(0..2);
        f.blocks[n].params[1].id=11;
        f.blocks.push(Block{id:"policy_fast".into(),params:ctx.clone(),instructions:vec![i(92,Op::ConstBool(true))],
            terminator:Terminator::Jump{target:"summary_dispatch".into(),args:vec![90]}});
        for (name,call,next) in [
            ("offer_read_json",WorldCall::Read,"offer"),("offer_read_binary",WorldCall::ReadBinary,"offer_binary")
        ]{
            f.blocks.push(Block{id:name.into(),params:ctx.clone(),instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call,args:vec![10],next:next.into(),next_args:vec![90]}});
        }
        f.blocks.push(Block{id:"summary_wire".into(),params:key_ctx.clone(),instructions:vec![],
            terminator:Terminator::Branch{condition:91,if_true:"summary_wire_binary".into(),true_args:vec![90,14],
                if_false:"summary_wire_json".into(),false_args:vec![90,14]}});
        for (name,call,next) in [
            ("summary_wire_json",WorldCall::Read,"summary_reply"),
            ("summary_wire_binary",WorldCall::ReadBinary,"summary_binary")
        ]{
            f.blocks.push(Block{id:name.into(),params:key_ctx.clone(),instructions:vec![],
                terminator:Terminator::Yield{call,args:vec![14],next:next.into(),next_args:vec![90]}});
        }
        for (prefix,target) in [("offer","compute"),("summary","summary_shape")]{
            f.blocks.push(Block{id:format!("{prefix}_binary"),params:fb.clone(),
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))],
                terminator:Terminator::Branch{condition:13,if_true:format!("{prefix}_payload_binary"),true_args:vec![90,2],
                    if_false:"failed".into(),false_args:vec![90]}});
            f.blocks.push(Block{id:format!("{prefix}_payload_binary"),params:fb.clone(),
                instructions:vec![i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),i(11,Op::Slice(2,31,32))],
                terminator:Terminator::Jump{target:target.into(),args:vec![90,11]}});
            f.blocks.push(Block{id:format!("{prefix}_payload_json"),params:fb.clone(),
                instructions:vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10))],
                terminator:Terminator::Jump{target:target.into(),args:vec![90,11]}});
        }
        // Thread one Bool through the existing continuation. The only
        // transition false->true is the branch on the actual policy read.
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstBool(false)));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bool});}
            let policy=if b.id=="policy_fast"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,policy);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("shared typed production policy");
        assert!(p.canonical_bytes().len()<local_policy_root(fast).canonical_bytes().len());
        p
    }
