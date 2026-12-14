

    // B39f.5g: eight aligned rows share one first edit. Keep the
    // four-row tool and accepted isolated roots unchanged as controls.
    fn b39_third_wide_filter()->Program{
        let mut p=b39_third_live_filter();
        let blocks=&mut p.functions[0].blocks;
        let entry=&mut blocks[0];
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(13);
        entry.instructions.iter_mut().find(|i|i.id==70).unwrap().op=Op::Slice(0,76,92);
        entry.instructions.iter_mut().find(|i|i.id==71).unwrap().op=literal(&[0u8;8]);
        entry.instructions.iter_mut().find(|i|i.id==78).unwrap().op=Op::ConstU32(12);
        let at=entry.instructions.iter().position(|i|i.id==70).unwrap();
        entry.instructions.insert(at,Instruction{id:92,op:Op::ConstU32(8)});
        entry.instructions.iter_mut().find(|i|i.id==79).unwrap().op=Op::Div(72,92);
        blocks.iter_mut().find(|q|q.id=="empty").unwrap().instructions[0].op=literal(&[0u8;8]);
        let q=blocks.iter_mut().find(|q|q.id=="third_scan").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut q.terminator{*limit=8;}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="third_member").unwrap();
        q.instructions.iter_mut().find(|i|i.id==112).unwrap().op=Op::ConstU32(8);
        let q=blocks.iter_mut().find(|q|q.id=="third_predict").unwrap();
        q.instructions.iter_mut().find(|i|i.op==Op::Mod(72,11)).unwrap().op=Op::Mod(72,10);
        p.validate().expect("B39 eight-row third-depth filter");p
    }


    // B39f.5m: reuse the accepted exact high-bit packing arithmetic
    // in the eight-row third-depth tool. Hoist the eight weights into
    // the entry, not into every prediction row.
    fn b39_packed_third_wide_filter()->Program{
        let mut p=b39_third_wide_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let weights=(300..308u32).collect::<Vec<_>>();
        let entry=&mut blocks[0];
        for (k,&id) in weights.iter().enumerate(){
            entry.instructions.push(i(id,Op::ConstU32(1u32<<(24+k))));
        }
        entry.instructions.push(i(308,Op::ConstU32(1<<24)));
        let extra=(300..309u32).collect::<Vec<_>>();
        if let Terminator::Branch{true_args,..}=&mut entry.terminator{true_args.extend(&extra);}else{unreachable!()}
        for name in ["third_scan","third_member","third_predict","third_next"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.params.extend(extra.iter().map(|&id|Param{id,ty:Type::U32}));
            match &mut q.terminator{
                Terminator::RepeatBounded{body_args,..}=>body_args.extend(&extra),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend(&extra);false_args.extend(&extra);},
                Terminator::Jump{args,..}=>args.extend(&extra),
                _=>unreachable!()
            }
        }
        let q=blocks.iter_mut().find(|q|q.id=="third_predict").unwrap();
        let start=q.instructions.iter().position(|x|matches!(x.op,Op::Xor(_,200))).unwrap();
        let end=q.instructions.iter().position(|x|matches!(x.op,Op::And(_,73))).unwrap();
        let acc=match q.instructions[start].op{Op::Xor(a,200)=>a,_=>unreachable!()};
        let old_packed=match q.instructions[end].op{Op::And(a,73)=>a,_=>unreachable!()};
        let mut ins=vec![];let mut next=400u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut flags=vec![];
        for (target,weight) in (200..208u32).zip(weights){
            let d=emit(Op::Xor(acc,target));let minus=emit(Op::Sub(d,14));
            flags.push(emit(Op::And(minus,weight)));
        }
        let mut sum=flags[0];
        for &flag in &flags[1..]{sum=emit(Op::Add(sum,flag));}
        ins.push(i(old_packed,Op::Div(sum,308)));
        q.instructions.splice(start..end,ins);
        p.validate().expect("B39 packed eight-row third-depth filter");p
    }


    // B39f.5n: compute the earliest equal first-edit prefix for the
    // actual first observation. Input prior4||JSON example. Output
    // eight representative row offsets (0,8,...,56). Equality applies
    // to this observation only, never to the candidate descriptors.
    fn b39_first_prefix_groups()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        let i=|id,op|Instruction{id,op};
        let table=(0..=255u32).map(|n|if n==0{0}else{8*n.trailing_zeros() as u8}).collect::<Vec<_>>();
        let mut ins=vec![i(49,Op::ConstU32(1<<24)),i(50,literal(&table))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let weights=(0..8).map(|k|emit(Op::ConstU32(1u32<<(24+k)))).collect::<Vec<_>>();
        let mut first=vec![];
        for op in 0..2{for feature in [13u32,14,15,17]{
            first.push(emit(if op==0{Op::Add(44,feature)}else{Op::Xor(44,feature)}));
        }}
        let mut bytes=vec![];
        for k in 0..8usize{
            let mut acc=weights[k];
            for j in 0..k{
                let d=emit(Op::Xor(first[k],first[j]));let minus=emit(Op::Sub(d,2));
                let flag=emit(Op::And(minus,weights[j]));acc=emit(Op::Add(acc,flag));
            }
            let bits=emit(Op::Div(acc,49));let rep=emit(Op::ByteAt(50,bits));bytes.push(emit(Op::PackByte(rep)));
        }
        let lo=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let hi=emit(Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7]));
        let result=emit(Op::Concat(lo,hi));
        q.instructions=ins;q.terminator=Terminator::Return{value:result};
        // Grouping does not depend on the observed target, even if high.
        let q=blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        q.terminator=Terminator::Jump{target:"compare".into(),args:vec![44,13,14,15,17,12,2,45]};
        blocks.retain(|q|q.id!="empty");
        p.validate().expect("B39 observation-local first-prefix groups");p
    }

    // B39f.5f: consume the evidence-bound record actually generated by
    // the active challenge root. Never recalculate its lower-depth mask.
    fn b39_challenge_third_root(old:&str,filter:&str,selector:&str,score:&str,verify:&str,group:&str)->Program{
        let mut p=b39_third_recovery_root(old,filter,selector,score,verify);
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|!matches!(q.id.as_str(),"entry"|"screen_prior_status"|"screen_prior_decode"|"screen_labels_read"|"screen_labels_status"|"screen_init"));
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let entry=vec![
            block("entry",vec![b(0)],vec![i(10,literal(b"/self/b39-challenge-live"))],y(WorldCall::ReadBinary,vec![10],"handoff_record_status",vec![])),
            block("handoff_record_status",vec![b(2)],status(),guard(12,"handoff_record_decode",vec![2])),
            block("handoff_record_decode",vec![b(2)],{let mut v=strip(81);v.extend([i(20,Op::Len(81)),i(21,Op::ConstU32(45)),i(22,Op::EqU32(20,21))]);v},guard(22,"handoff_prior_read",vec![81])),
            block("handoff_prior_read",vec![b(81)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"handoff_prior_status",vec![81])),
            block("handoff_prior_status",vec![b(81),b(2)],status(),guard(12,"handoff_prior_bind",vec![81,2])),
            block("handoff_prior_bind",vec![b(81),b(2)],{let mut v=strip(90);v.extend([i(20,Op::ConstU32(0)),i(21,Op::ConstU32(4)),i(22,Op::Slice(81,20,21)),i(23,Op::EqBytes(22,90))]);v},guard(23,"handoff_labels_read",vec![81,90])),
            block("handoff_labels_read",vec![b(81),b(90)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"handoff_labels_status",vec![81,90])),
            block("handoff_labels_status",vec![b(81),b(90),b(2)],status(),guard(12,"handoff_labels_bind",vec![81,90,2])),
            block("handoff_labels_bind",vec![b(81),b(90),b(2)],{let mut v=strip(70);v.extend([
                i(20,Op::ConstU32(4)),i(21,Op::ConstU32(32)),i(22,Op::Slice(81,20,21)),i(23,Op::Sha256(70)),i(24,Op::EqBytes(22,23))]);v},guard(24,"handoff_empty",vec![81,90,70])),
            block("handoff_empty",vec![b(81),b(90),b(70)],vec![i(10,Op::ConstU32(36)),i(11,Op::ConstU32(9)),i(12,Op::Slice(81,10,11)),i(13,literal(&[0u8;9])),i(14,Op::EqBytes(12,13))],
                Terminator::Branch{condition:14,if_true:"handoff_screen_init".into(),true_args:vec![70,90],if_false:"handoff_defer".into(),false_args:vec![]}),
            block("handoff_screen_init",vec![b(70),b(90)],vec![i(80,literal(&[255u8;64])),i(71,Op::ConstU32(0))],Terminator::Jump{target:"screen_samples".into(),args:vec![70,90,80,71]}),
            block("handoff_defer",vec![],vec![i(1,Op::ConstU32(0))],Terminator::Return{value:1})
        ];
        blocks.splice(0..0,entry);
        // B39f.5n: first observation is screened once per equal-prefix
        // group. Copy only its local mask; process the other five
        // observations separately for every surviving batch.
        blocks.retain(|q|!matches!(q.id.as_str(),"screen_samples"|"screen_sample_start"|"screen_batches"|"screen_batch_live"|"screen_batch_exec"|"screen_batch_ok"|"screen_batch_decode"|"screen_batch_append"|"screen_sample_done"));
        let u=|id|Param{id,ty:Type::U32};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let decode=|out|vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
            i(out,Op::JsonFieldBytes(11,12)),i(13,Op::Len(out)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14))];
        let first=||vec![b(70),b(90),b(80),u(72),b(85),b(82)];
        let fa=||vec![70,90,80,72,85,82];
        let outer=||vec![b(70),b(90),b(80),u(72),b(86)];
        let oa=||vec![70,90,80,72,86];
        let inner=||{let mut p=outer();p.extend([b(83),u(71)]);p};
        let ia=||{let mut a=oa();a.extend([83,71]);a};
        let feedback=||{let mut p=inner();p.push(b(2));p};
        let feed_args=||{let mut a=ia();a.push(2);a};
        let q=blocks.iter_mut().find(|q|q.id=="handoff_screen_init").unwrap();
        q.instructions=vec![i(10,Op::ConstU32(5)),i(82,Op::JsonIndex(70,10)),i(11,Op::Concat(90,82)),i(12,literal(group.as_bytes()))];
        q.terminator=y(WorldCall::Exec,vec![12,11],"prefix_screen_group_ok",vec![70,90,82]);
        blocks.extend([
            block("prefix_screen_group_ok",vec![b(70),b(90),b(82),b(2)],ok(),guard(13,"prefix_screen_group_decode",vec![70,90,82,2])),
            block("prefix_screen_group_decode",vec![b(70),b(90),b(82),b(2)],{let mut v=decode(85);v.extend([i(80,literal(b"")),i(72,Op::ConstU32(0))]);v},guard(15,"prefix_screen_first_batches",fa())),
            block("prefix_screen_first_batches",first(),vec![],Terminator::RepeatBounded{limit:8,body:"prefix_screen_first_group".into(),body_args:fa(),done:"local_start".into(),done_args:vec![70,90,80]}),
            block("prefix_screen_first_group",first(),vec![i(10,Op::ConstU32(8)),i(11,Op::Div(72,10)),i(84,Op::ByteAt(85,11)),i(12,Op::EqU32(72,84))],
                Terminator::Branch{condition:12,if_true:"prefix_screen_first_call".into(),true_args:fa(),if_false:"prefix_screen_first_copy".into(),false_args:{let mut a=fa();a.push(84);a}}),
            block("prefix_screen_first_copy",{let mut p=first();p.push(u(84));p},vec![i(10,Op::ConstU32(8)),i(83,Op::Slice(80,84,10))],
                Terminator::Jump{target:"prefix_screen_first_append".into(),args:{let mut a=fa();a.push(83);a}}),
            block("prefix_screen_first_call",first(),vec![i(10,literal(&[255u8;8])),i(11,Op::PackByte(72)),i(12,Op::Concat4(90,10,11,82)),i(13,literal(filter.as_bytes()))],
                y(WorldCall::Exec,vec![13,12],"prefix_screen_first_ok",fa())),
            block("prefix_screen_first_ok",{let mut p=first();p.push(b(2));p},ok(),guard(13,"prefix_screen_first_decode",{let mut a=fa();a.push(2);a})),
            block("prefix_screen_first_decode",{let mut p=first();p.push(b(2));p},decode(83),guard(15,"prefix_screen_first_append",{let mut a=fa();a.push(83);a})),
            block("prefix_screen_first_append",{let mut p=first();p.push(b(83));p},vec![i(10,Op::Concat(80,83)),i(11,Op::ConstU32(8)),i(12,Op::Add(72,11))],
                Terminator::Jump{target:"prefix_screen_first_batches".into(),args:vec![70,90,10,12,85,82]}),
            block("local_start",vec![b(70),b(90),b(86)],vec![i(80,literal(b"")),i(72,Op::ConstU32(0))],
                Terminator::Jump{target:"local_batches".into(),args:oa()}),
            block("local_batches",outer(),vec![],Terminator::RepeatBounded{limit:8,body:"local_init".into(),body_args:oa(),done:"screen_save_mask".into(),done_args:vec![70,90,80]}),
            block("local_init",outer(),vec![i(10,Op::ConstU32(8)),i(83,Op::Slice(86,72,10)),i(71,Op::ConstU32(0)),i(11,literal(&[0u8;8])),i(12,Op::EqBytes(83,11))],
                Terminator::Branch{condition:12,if_true:"local_append".into(),true_args:vec![70,90,80,72,86,83],if_false:"local_samples".into(),false_args:ia()}),
            block("local_samples",inner(),vec![],Terminator::RepeatScoped{limit:5,aggregate_limit:40,scope:72,body:"local_call".into(),body_args:ia(),done:"local_append".into(),done_args:vec![70,90,80,72,86,83]}),
            block("local_call",inner(),vec![
                i(10,literal(&[4,0,1,2,3])),i(11,Op::ByteAt(10,71)),i(12,Op::JsonIndex(70,11)),
                i(13,Op::PackByte(72)),i(14,Op::Concat4(90,83,13,12)),i(15,literal(filter.as_bytes()))],
                y(WorldCall::Exec,vec![15,14],"local_ok",ia())),
            block("local_ok",feedback(),ok(),guard(13,"local_decode",feed_args())),
            block("local_decode",feedback(),decode(84),guard(15,"local_advance",vec![70,90,80,72,86,84,71])),
            block("local_advance",inner(),vec![i(10,literal(&[0u8;8])),i(11,Op::EqBytes(83,10)),i(12,Op::ConstU32(1)),i(13,Op::Add(71,12))],
                Terminator::Branch{condition:11,if_true:"local_append".into(),true_args:vec![70,90,80,72,86,83],
                    if_false:"local_samples".into(),false_args:vec![70,90,80,72,86,83,13]}),
            block("local_append",{let mut p=outer();p.push(b(83));p},vec![i(10,Op::Concat(80,83)),i(11,Op::ConstU32(8)),i(12,Op::Add(72,11))],
                Terminator::Jump{target:"local_batches".into(),args:vec![70,90,10,12,86]})
        ]);
        p.validate().expect("B39 evidence-bound challenge to third-depth recovery");p
    }

    // B39f.5s: mode-tagged shared tool, preserving challenge control flow.
    fn b39_third_shared_challenge_root(old:&str,shared:&str,next:&str)->Program{
        let mut p=b39_active_challenge_root(old,shared,shared,shared,true,Some(next),1,true);
        let blocks=&mut p.functions[0].blocks;
        for name in ["single_call","carry_single_call","score_call"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            let score=name=="score_call";
            let input=if score{17}else{11};
            q.instructions.extend([
                Instruction{id:700,op:literal(&[u8::from(score)])},
                Instruction{id:701,op:Op::Concat(700,input)}
            ]);
            if let Terminator::Yield{args,..}=&mut q.terminator{
                assert_eq!(args[1],input);args[1]=701;
            }else{unreachable!()}
        }
        let q=blocks.iter_mut().find(|q|q.id=="score_compare").unwrap();
        q.instructions.iter_mut().find(|i|i.id==12).unwrap().op=literal(b"Bytes");
        let pos=q.instructions.iter().position(|i|i.id==87).unwrap();
        q.instructions.splice(pos..pos+1,[
            Instruction{id:88,op:Op::JsonFieldBytes(11,12)},
            Instruction{id:89,op:Op::ConstU32(0)},
            Instruction{id:87,op:Op::ByteAt(88,89)}
        ]);
        p.validate().expect("B39 shared challenge ABI");p
    }

    // B39f.5w: shorten only graph-local block identifiers and every
    // corresponding edge. No instructions, limits or arguments change.
    fn b39_compact_third_lifecycle_root(mut p:Program)->Program{
        for f in &mut p.functions{
            let names=f.blocks.iter().enumerate().map(|(n,q)|(q.id.clone(),format!("b{n}")))
                .collect::<std::collections::BTreeMap<_,_>>();
            assert_eq!(names.len(),f.blocks.len());
            let rename=|name:&mut String|{*name=names.get(name).expect("local graph edge").clone();};
            for q in &mut f.blocks{
                rename(&mut q.id);
                match &mut q.terminator{
                    Terminator::Jump{target,..}=>rename(target),
                    Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                    Terminator::RepeatBounded{body,done,..}|
                    Terminator::RepeatScoped{body,done,..}=>{rename(body);rename(done);},
                    Terminator::Yield{next,..}=>rename(next),
                    Terminator::Return{..}=>{},
                    _=>unreachable!("unexpected lifecycle edge")
                }
            }
        }
        p.validate().expect("B39 compact lifecycle root");p
    }


    // B39f.7a: block-local common subexpressions only. A prior identical
    // instruction has already succeeded on the same immutable SSA operands.
    // Never move instructions across a guard, yield or bounded loop header.
    fn b39_local_scalar_cse(mut p:Program)->Program{
        for f in &mut p.functions{
            for q in &mut f.blocks{
                let mut aliases=std::collections::BTreeMap::<u32,u32>::new();
                let mut seen=Vec::<(Op,u32)>::new();
                let mut kept=Vec::new();
                for mut ins in std::mem::take(&mut q.instructions){
                    let remap=|id:&mut u32|{if let Some(&v)=aliases.get(id){*id=v;}};
                    match &mut ins.op{
                        Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}=>{},
                        Op::Len(a)|Op::Sha256(a)|Op::HexEncode(a)|Op::XorFold(a)|Op::PackByte(a)|Op::PackU16Le(a)|Op::PackU16Be(a)|Op::TlvDecode(a)=>remap(a),
                        Op::Add(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Mod(a,b)|Op::Div(a,b)|
                        Op::EqU32(a,b)|Op::EqBytes(a,b)|Op::ByteAt(a,b)|Op::Concat(a,b)|Op::JsonFieldBytes(a,b)|
                        Op::JsonFieldString(a,b)|Op::JsonFieldU32(a,b)|Op::JsonFieldJson(a,b)|Op::JsonIndex(a,b)|
                        Op::TlvEncode(a,b)|Op::TlvLookup(a,b)|Op::TlvReorder(a,b)|Op::TlvMatchesOrder(a,b)=>{remap(a);remap(b);},
                        Op::Slice(a,b,c)|Op::ReplaceByte(a,b,c)=>{remap(a);remap(b);remap(c);},
                        Op::Concat4(a,b,c,d)|Op::ByteStuffEncode(a,b,c,d)|Op::ByteStuffDecode(a,b,c,d)|
                        Op::RewriteOp(a,b,c,d)|Op::AppendInstructions(a,b,c,d)=>{remap(a);remap(b);remap(c);remap(d);},
                        Op::PrependBlocks(a,b)=>{remap(a);remap(b);},
                        Op::FindByteStrided(a,b,c,d,e)=>{remap(a);remap(b);remap(c);remap(d);remap(e);}
                    }
                    let eligible=matches!(&ins.op,Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}|
                        Op::Add(..)|Op::Sub(..)|Op::Xor(..)|Op::And(..)|Op::Mod(..)|Op::Div(..)|
                        Op::EqU32(..)|Op::EqBytes(..)|Op::Len(..));
                    if eligible{
                        if let Some((_,id))=seen.iter().find(|(op,_)|op==&ins.op){
                            aliases.insert(ins.id,*id);continue;
                        }
                        seen.push((ins.op.clone(),ins.id));
                    }
                    kept.push(ins);
                }
                q.instructions=kept;
                let remap=|id:&mut u32|{if let Some(&v)=aliases.get(id){*id=v;}};
                let args=|v:&mut Vec<u32>|{for id in v{remap(id);}};
                match &mut q.terminator{
                    Terminator::Return{value}=>remap(value),
                    Terminator::Jump{args:v,..}=>args(v),
                    Terminator::Branch{condition,true_args,false_args,..}=>{remap(condition);args(true_args);args(false_args);},
                    Terminator::RepeatBounded{body_args,done_args,..}=>{args(body_args);args(done_args);},
                    Terminator::RepeatScoped{scope,body_args,done_args,..}=>{remap(scope);args(body_args);args(done_args);},
                    Terminator::Yield{args:v,next_args,..}=>{args(v);args(next_args);}
                }
            }
        }
        p.validate().expect("B39 local scalar common-subexpression elimination");p
    }

    fn b39_measure_local_scalar_cse(name:&str,p:Program)->Program{
        let before=p.canonical_bytes().len();
        let count=|p:&Program|p.functions.iter().flat_map(|f|&f.blocks).map(|q|q.instructions.len()).sum::<usize>();
        let old_count=count(&p);
        let q=b39_local_scalar_cse(p.clone());
        let after=q.canonical_bytes().len();let new_count=count(&q);
        assert!(new_count<=old_count);
        println!("B39_LOCAL_CSE name={name} before_B={before} candidate_B={after} before_ops={old_count} candidate_ops={new_count} selected={}",after<=before&&new_count<old_count);
        if after<=before&&new_count<old_count{q}else{p}
    }


    // B39f.7b: reverse local use-def walk. Only remove statically total
    // operations; preserve even unused potentially trapping operations.
    fn b39_local_total_dce(mut p:Program)->Program{
        for f in &mut p.functions{
            for q in &mut f.blocks{
                let mut live=std::collections::BTreeSet::<u32>::new();
                match &q.terminator{
                    Terminator::Return{value}=>{live.insert(*value);},
                    Terminator::Jump{args,..}=>live.extend(args.iter().copied()),
                    Terminator::Branch{condition,true_args,false_args,..}=>{live.insert(*condition);live.extend(true_args.iter().chain(false_args).copied());},
                    Terminator::RepeatBounded{body_args,done_args,..}=>live.extend(body_args.iter().chain(done_args).copied()),
                    Terminator::RepeatScoped{scope,body_args,done_args,..}=>{live.insert(*scope);live.extend(body_args.iter().chain(done_args).copied());},
                    Terminator::Yield{args,next_args,..}=>live.extend(args.iter().chain(next_args).copied())
                }
                let mut kept=Vec::new();
                for ins in std::mem::take(&mut q.instructions).into_iter().rev(){
                    let total=matches!(&ins.op,Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}|
                        Op::Add(..)|Op::Sub(..)|Op::Xor(..)|Op::And(..)|Op::EqU32(..)|Op::EqBytes(..)|Op::Len(..));
                    if total&&!live.contains(&ins.id){continue;}
                    live.remove(&ins.id);
                    match &ins.op{
                        Op::ConstU32(_)|Op::ConstBool(_)|Op::ConstBytes{..}=>{},
                        Op::Len(a)|Op::Sha256(a)|Op::HexEncode(a)|Op::XorFold(a)|Op::PackByte(a)|Op::PackU16Le(a)|Op::PackU16Be(a)|Op::TlvDecode(a)=>{live.insert(*a);},
                        Op::Add(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Mod(a,b)|Op::Div(a,b)|
                        Op::EqU32(a,b)|Op::EqBytes(a,b)|Op::ByteAt(a,b)|Op::Concat(a,b)|Op::JsonFieldBytes(a,b)|
                        Op::JsonFieldString(a,b)|Op::JsonFieldU32(a,b)|Op::JsonFieldJson(a,b)|Op::JsonIndex(a,b)|
                        Op::TlvEncode(a,b)|Op::TlvLookup(a,b)|Op::TlvReorder(a,b)|Op::TlvMatchesOrder(a,b)|
                        Op::PrependBlocks(a,b)=>live.extend([*a,*b]),
                        Op::Slice(a,b,c)|Op::ReplaceByte(a,b,c)=>live.extend([*a,*b,*c]),
                        Op::Concat4(a,b,c,d)|Op::ByteStuffEncode(a,b,c,d)|Op::ByteStuffDecode(a,b,c,d)|
                        Op::RewriteOp(a,b,c,d)|Op::AppendInstructions(a,b,c,d)=>live.extend([*a,*b,*c,*d]),
                        Op::FindByteStrided(a,b,c,d,e)=>live.extend([*a,*b,*c,*d,*e])
                    }
                    kept.push(ins);
                }
                kept.reverse();q.instructions=kept;
            }
        }
        p.validate().expect("B39 local total dead-code elimination");p
    }

    fn b39_measure_local_total_dce(name:&str,p:Program)->Program{
        let count=|p:&Program|p.functions.iter().flat_map(|f|&f.blocks).map(|q|q.instructions.len()).sum::<usize>();
        let before=p.canonical_bytes().len();let old_count=count(&p);
        let q=b39_local_total_dce(p.clone());
        let after=q.canonical_bytes().len();let new_count=count(&q);
        assert!(new_count<=old_count);
        println!("B39_LOCAL_DCE name={name} before_B={before} candidate_B={after} before_ops={old_count} candidate_ops={new_count}");
        if after<=before&&new_count<old_count{q}else{p}
    }

    // B39f.6e: compare end-to-end production overhead before rejecting
    // the batch algorithm on isolated tool costs alone.
    fn b39_batch_production_root(p:Program,batch:&str)->Program{
        b39_width_production_root(p,batch,4)
    }

    // B39f.6y: use the same raw-prefix ABI, with the independently accepted width.
    fn b39_width_production_root(p:Program,batch:&str,width:u32)->Program{
        b39_width_production_root_with_salt(p,batch,width,17)
    }

    fn b39_width_production_root_with_salt(mut p:Program,batch:&str,width:u32,salt:usize)->Program{
        assert!([4,8,12].contains(&width));
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let q=blocks.iter_mut().find(|q|q.id=="produce_loop").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut q.terminator{*limit=(24/width) as _;}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="produce_call").unwrap();
        q.instructions=vec![
            i(10,literal(&(0..192usize).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>())),
            i(11,Op::ConstU32(width)),i(12,Op::Add(71,11)),
            i(13,Op::Add(12,12)),i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),
            i(16,Op::Add(71,71)),i(17,Op::Add(16,16)),i(18,Op::Add(17,17)),
            i(19,Op::PackByte(18)),i(20,Op::ConstU32(0)),i(21,Op::Slice(10,20,15)),
            i(22,Op::Concat(90,19)),i(23,Op::Concat(22,21)),i(24,literal(batch.as_bytes()))];
        q.terminator=Terminator::Yield{call:WorldCall::Exec,args:vec![24,23],next:"produce_ok".into(),next_args:vec![90,12]};
        let q=blocks.iter_mut().find(|q|q.id=="produce_ok").unwrap();
        if let Terminator::Branch{if_true,true_args,..}=&mut q.terminator{
            *if_true="batch_output".into();*true_args=vec![90,71,2];
        }else{unreachable!()}
        blocks.push(Block{id:"batch_output".into(),params:vec![Param{id:90,ty:Type::Bytes},Param{id:71,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
            instructions:vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(13,Op::JsonFieldBytes(11,12)),i(14,Op::Len(13)),i(15,Op::ConstU32(2*width)),i(16,Op::EqU32(14,15))],
            terminator:Terminator::Branch{condition:16,if_true:"produce_loop".into(),true_args:vec![90,71],if_false:"failed".into(),false_args:vec![]}});
        p.validate().expect("B39 width-specific production root");p
    }


    // B39f.7d: production input is supplied after publication, not in
    // the program. Read and validate the real binary object on each batch.
    const B39_RUNTIME_PRODUCTION_INPUT:&str="/self/b39-runtime-production-input";
    fn b39_runtime_production_root(mut p:Program)->Program{
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let q=blocks.iter_mut().find(|q|q.id=="produce_call").unwrap();
        let mut exec=q.clone();exec.id="runtime_production_exec".into();
        let mut feedback=q.params.clone();
        feedback.push(Param{id:2,ty:Type::Bytes});
        let args=q.params.iter().map(|p|p.id).collect::<Vec<_>>();
        let mut feedback_args=args.clone();feedback_args.push(2);
        q.instructions=vec![i(10,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes()))];
        q.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"runtime_production_status".into(),next_args:args};
        exec.params=feedback.clone();
        assert_eq!(exec.instructions[0].id,10);
        assert!(matches!(&exec.instructions[0].op,Op::ConstBytes{..}));
        exec.instructions.splice(0..1,[i(1000,Op::ConstU32(1)),i(1001,Op::ConstU32(192)),i(10,Op::Slice(2,1000,1001))]);
        blocks.push(Block{id:"runtime_production_status".into(),params:feedback.clone(),
            instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
            terminator:Terminator::Branch{condition:12,if_true:"runtime_production_length".into(),true_args:feedback_args.clone(),if_false:"failed".into(),false_args:vec![]}});
        blocks.push(Block{id:"runtime_production_length".into(),params:feedback,
            instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(193)),i(12,Op::EqU32(10,11))],
            terminator:Terminator::Branch{condition:12,if_true:"runtime_production_exec".into(),true_args:feedback_args,if_false:"failed".into(),false_args:vec![]}});
        blocks.push(exec);
        p.validate().expect("B39 runtime input production root");p
    }


    // B39f.7e: a single validated snapshot is shared by both prefix
    // batches. The actual data stays in the metered VM continuation.
    fn b39_cached_runtime_production_root(mut p:Program)->Program{
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="produce_init").unwrap();
        assert!(matches!(&q.terminator,Terminator::Jump{target,args} if target=="produce_loop"&&args==&vec![90,71]));
        q.instructions.push(i(1000,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes())));
        q.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![1000],next:"snapshot_input_status".into(),next_args:vec![90,71]};
        blocks.extend([
            Block{id:"snapshot_input_status".into(),params:vec![b(90),u(71),b(2)],
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"snapshot_input_length".into(),true_args:vec![90,71,2],if_false:"failed".into(),false_args:vec![]}},
            Block{id:"snapshot_input_length".into(),params:vec![b(90),u(71),b(2)],
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(193)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"snapshot_input_decode".into(),true_args:vec![90,71,2],if_false:"failed".into(),false_args:vec![]}},
            Block{id:"snapshot_input_decode".into(),params:vec![b(90),u(71),b(2)],
                instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(192)),i(91,Op::Slice(2,10,11))],
                terminator:Terminator::Jump{target:"produce_loop".into(),args:vec![90,71,91]}}
        ]);
        let q=blocks.iter_mut().find(|q|q.id=="produce_loop").unwrap();
        q.params.push(b(91));
        if let Terminator::RepeatBounded{body_args,..}=&mut q.terminator{body_args.push(91);}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="produce_call").unwrap();
        q.params.push(b(91));
        assert_eq!(q.instructions[0].id,10);
        assert!(matches!(&q.instructions[0].op,Op::ConstBytes{..}));
        q.instructions.remove(0);
        for ins in &mut q.instructions{
            if let Op::Slice(source,_,_)=&mut ins.op{assert_eq!(*source,10);*source=91;}
        }
        if let Terminator::Yield{next_args,..}=&mut q.terminator{next_args.push(91);}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="produce_ok").unwrap();
        assert_eq!(q.params.last().unwrap().id,2);
        q.params.insert(2,b(91));
        if let Terminator::Branch{true_args,..}=&mut q.terminator{true_args.insert(2,91);}else{unreachable!()}
        let q=blocks.iter_mut().find(|q|q.id=="batch_output").unwrap();
        q.params.insert(2,b(91));
        if let Terminator::Branch{true_args,..}=&mut q.terminator{true_args.push(91);}else{unreachable!()}
        p.validate().expect("B39 cached runtime input production root");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_challenge_third(){
        b39_challenge_third_lifecycle(0..26,129,17,30000,None);
    }

    #[test]
    fn s29_b39_depth_handoff_native_lifecycle_boundary(){
        // Freeze mode25; no search for favorable seeds or budget.
        // Two new input/seed cases are exploratory; the exact boundary
        // pair has a preregistered prediction from the accepted trace.
        for (seed,salt,budget,expected) in [(130,29,30000,None),(131,41,30000,None),
            (129,17,29891,Some(true)),(129,17,29890,Some(false))]{
            b39_challenge_third_lifecycle(25..26,seed,salt,budget,expected);
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_production_input(){
        // The same learned/recovery program bytes must serve both
        // separately supplied production sequences. Failure is recorded.
        let a=b39_challenge_third_lifecycle(26..27,129,17,30000,None);
        let b=b39_challenge_third_lifecycle(26..27,129,41,30000,None);
        assert_eq!(a,b,"runtime data must not specialize installed roots");
    }

    #[test]
    fn s29_b39_depth_handoff_native_cached_runtime_input(){
        let a=b39_challenge_third_lifecycle(27..28,129,17,30000,None);
        let b=b39_challenge_third_lifecycle(27..28,129,41,30000,None);
        assert_eq!(a,b,"cached runtime input must not specialize installed roots");
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_input_revision(){
        // No graph changes. Compare the existing two policies under
        // exactly one paid CAS revision after the first successful batch.
        for mode in [26usize,27]{
            b39_challenge_third_lifecycle_with_revision(mode..mode+1,129,17,30000,None,Some(41));
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_version_only(){
        // Negative control: a real CAS updates the version, but the
        // entire data payload is identical to the original input.
        for mode in [26usize,27]{
            b39_challenge_third_lifecycle_with_revision(mode..mode+1,129,17,30000,None,Some(17));
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_runtime_suffix_revision(){
        // A real revision touches only the suffix not yet produced.
        // The first 12 prefix results remain valid for both versions.
        for mode in [26usize,27]{
            b39_challenge_third_lifecycle_revision_shape(mode..mode+1,129,17,30000,None,Some(41),true);
        }
    }

    fn b39_challenge_third_lifecycle(modes:std::ops::Range<usize>,seed:u64,salt:usize,budget:u64,expected:Option<bool>)->Vec<(String,String,String)>{
        b39_challenge_third_lifecycle_with_revision(modes,seed,salt,budget,expected,None)
    }

    fn b39_challenge_third_lifecycle_with_revision(modes:std::ops::Range<usize>,seed:u64,salt:usize,budget:u64,expected:Option<bool>,revision_salt:Option<usize>)->Vec<(String,String,String)>{
        b39_challenge_third_lifecycle_revision_shape(modes,seed,salt,budget,expected,revision_salt,false)
    }

    fn b39_challenge_third_lifecycle_revision_shape(modes:std::ops::Range<usize>,seed:u64,salt:usize,budget:u64,expected:Option<bool>,revision_salt:Option<usize>,suffix_only:bool)->Vec<(String,String,String)>{
        let mut roots=Vec::new();
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let joint=b39_packed_joint_filter();let jh=joint.content_hash().unwrap();
        let sparse=b39_sparse_prior_agreement_tool();let sph=sparse.content_hash().unwrap();
        let filter=b39_packed_third_wide_filter();let fh=filter.content_hash().unwrap();
        let row_selector=b39_third_pair_selector();let row_hash=row_selector.content_hash().unwrap();
        let grouped_selector=b39_grouped_third_pair_selector();let grouped_hash=grouped_selector.content_hash().unwrap();
        let score=b39_third_pair_score();let sh=score.content_hash().unwrap();
        let verify=b39_exact_third_interpreter();let vh=verify.content_hash().unwrap();
        let group=b39_first_prefix_groups();let gh=group.content_hash().unwrap();
        let baseline_recovery=b39_challenge_third_root(&oh,&fh,&row_hash,&sh,&vh,&gh);
        let compact_recovery=b39_compact_third_lifecycle_root(baseline_recovery.clone());
        let grouped_recovery=b39_challenge_third_root(&oh,&fh,&grouped_hash,&sh,&vh,&gh);
        let compact_grouped_recovery=b39_compact_third_lifecycle_root(grouped_recovery.clone());
        let batch_tool=b39_prefix_batch_interpreter();let batch_hash=batch_tool.content_hash().unwrap();
        let batch_recovery=b39_batch_production_root(baseline_recovery.clone(),&batch_hash);
        let cumulative_batch_recovery=b39_compact_third_lifecycle_root(b39_batch_production_root(grouped_recovery.clone(),&batch_hash));
        let pair_tool=b39_two_group_third_index();let pair_hash=pair_tool.content_hash().unwrap();
        let pair_recovery=b39_compact_third_lifecycle_root(b39_pair_first_screen_root(b39_batch_production_root(grouped_recovery.clone(),&batch_hash),&pair_hash));
        let alpha_recovery=b39_compact_lifecycle_registers(pair_recovery.clone());
        assert!(alpha_recovery.canonical_bytes().len()<pair_recovery.canonical_bytes().len());
        let baseline_learning_filter=b39_sample_filter_format(true,true);let weighted_learning_filter=b39_weighted_learning_filter();
        let partition=b39_live_partition_tool();let lph=partition.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3],vec![0,5]];
        // B39f.5r: fourth arm starts from three true labels only.
        // B39f.5s: fifth arm changes only the low-depth challenge tool ABI.
        // A budget fault is measured, not counted as recovery acceptance.
        let packed_fused=b39_shared_joint_score_tool();let indexed_fused=b39_indexed_shared_joint_score_tool();
        // B39f.5u: sixth arm changes only the initial learning filter.
        // B39f.5w: seventh arm uses the same mode5 algorithms, with
        // compact names only in challenge and recovery graphs.
        // B39f.5x: eighth arm isolates the accepted grouped decoder
        // against mode5, without depending on the pending compact graph.
        // B39f.5z: ninth arm prunes only dead learning-root parameters.
        // B39f.6a: tenth arm changes only the three cardinality gates.
        // B39f.6b: cumulative arm combines only individually accepted
        // changes, keeping the pending 6a count rewrite isolated.
        // B39f.6c: add the now accepted cardinality rewrite to mode10.
        // B39f.6e: independent positive recovery control against mode0.
        // B39f.6f: add accepted batch scheduling to the cumulative arm.
        // B39f.6j: same cumulative lifecycle as mode13, only indexed low-depth tool.
        // B39f.6l: replace only the first observation's representative calls.
        // B39f.6m: keep all prior modes and isolate local SSA compaction.
        // B39f.6n: extend accepted local SSA compaction to installed tools.
        // B39f.6p: isolate the accepted hoisted production interpreter on mode17.
        // B39f.6q: extend the accepted conservative liveness pass to the other two roots.
        // B39f.6t: isolate the accepted inverse-depth initial learning filter.
        // B39f.6w: isolate the accepted streamed canonical partition tool.
        // B39f.6y: mode22 changes only the accepted production width on mode21.
        // B39f.6z: mode23 changes only graph-local block names of installed tools and learning root.
        // B39f.7a: mode24 applies only local scalar CSE to mode23's graphs.
        // B39f.7b: mode25 removes only locally dead total operations from mode24.
        for mode in modes{
            println!("B39_LIFECYCLE_CASE mode={mode} seed={seed} salt={salt} budget_A={budget} expected={expected:?}");
            let paired=mode>=15;let alpha=mode>=16;let tool_alpha=mode>=17;let hoisted_batch=mode>=18;let root_live=mode>=19;let inverse_learning=mode>=20;let streamed_partition=mode>=21;let production_width=if mode>=22{12usize}else{4usize};
            let compact_blocks=|name:&str,p:Program|{
                if mode<23{return p;}
                let before=p.canonical_bytes().len();let q=b39_compact_third_lifecycle_root(p.clone());
                let after=q.canonical_bytes().len();
                println!("B39_BLOCK_NAMES name={name} before_B={before} candidate_B={after} selected_B={}",before.min(after));
                let selected=if after<before{q}else{p};
                let selected=if mode>=24{b39_measure_local_scalar_cse(name,selected)}else{selected};
                if mode>=25{b39_measure_local_total_dce(name,selected)}else{selected}
            };
            let fused=if mode>=14{&indexed_fused}else{&packed_fused};
            let shrink=|p:&Program|{let q=b39_compact_lifecycle_registers(p.clone());if q.canonical_bytes().len()<p.canonical_bytes().len(){q}else{p.clone()}};
            let fused_compact=if tool_alpha{shrink(fused)}else{fused.clone()};let fused_compact=compact_blocks("shared_challenge",fused_compact);let fused=&fused_compact;let fused_hash=fused.content_hash().unwrap();
            let old_compact=if tool_alpha{shrink(&old)}else{old.clone()};let old_compact=compact_blocks("old_interpreter",old_compact);let old=&old_compact;let oh=old.content_hash().unwrap();
            let filter_compact=if tool_alpha{shrink(&filter)}else{filter.clone()};let filter_compact=compact_blocks("third_filter",filter_compact);let filter=&filter_compact;let fh=filter.content_hash().unwrap();
            let score_compact=if tool_alpha{shrink(&score)}else{score.clone()};let score_compact=compact_blocks("third_score",score_compact);let score=&score_compact;let sh=score.content_hash().unwrap();
            let verify_compact=if tool_alpha{shrink(&verify)}else{verify.clone()};let verify_compact=compact_blocks("third_interpreter",verify_compact);let verify=&verify_compact;let vh=verify.content_hash().unwrap();
            let group_compact=if tool_alpha{shrink(&group)}else{group.clone()};let group_compact=compact_blocks("prefix_groups",group_compact);let group=&group_compact;let gh=group.content_hash().unwrap();
            let batch_compact=if mode>=22{b39_wider_hoisted_prefix_batch(production_width as u32)}else if hoisted_batch{b39_hoisted_prefix_batch_interpreter()}else if tool_alpha{shrink(&batch_tool)}else{batch_tool.clone()};let batch_compact=compact_blocks("batch_interpreter",batch_compact);let batch_tool=&batch_compact;let batch_hash=batch_tool.content_hash().unwrap();
            let pair_compact=if tool_alpha{shrink(&pair_tool)}else{pair_tool.clone()};let pair_compact=compact_blocks("paired_first_filter",pair_compact);let pair_tool=&pair_compact;let pair_hash=pair_tool.content_hash().unwrap();
            let partition_compact=if streamed_partition{b39_streamed_live_partition_tool()}else if tool_alpha{shrink(&partition)}else{partition.clone()};let partition_compact=compact_blocks("learning_partition",partition_compact);let partition=&partition_compact;let lph=partition.content_hash().unwrap();
            let batched=mode>=12;
            let cumulative=(10..12).contains(&mode)||mode>=13;let compact_counts=mode==9||mode==11||mode>=13;
            let full=(3..12).contains(&mode)||mode>=13;let shared=full&&mode>=4;let weighted=full&&mode>=5;let compact=mode==6||cumulative;let grouped=mode==7||cumulative;let positive=mode==0||full||batched;
            let selector=if grouped{&grouped_selector}else{&row_selector};
            let selector_compact=if tool_alpha{shrink(selector)}else{selector.clone()};let selector_compact=compact_blocks("third_selector",selector_compact);let selector=&selector_compact;let dh=selector.content_hash().unwrap();
            let tool_alpha_recovery=if tool_alpha{
                let p=b39_width_production_root_with_salt(b39_challenge_third_root(&oh,&fh,&dh,&sh,&vh,&gh),&batch_hash,production_width as u32,if mode>=26{17}else{salt});
                let p=if mode==26{b39_runtime_production_root(p)}else if mode==27{b39_cached_runtime_production_root(p)}else{p};
                let q=b39_compact_third_lifecycle_root(b39_pair_first_screen_root(p,&pair_hash));
                let before=b39_compact_lifecycle_registers(q.clone());
                let q=if root_live{b39_compact_lifecycle_registers(b39_prune_learning_parameters(q))}else{before.clone()};
                if root_live{println!("B39_ROOT_LIVE recovery before_B={} after_B={} before_params={} after_params={}",before.canonical_bytes().len(),q.canonical_bytes().len(),before.functions[0].blocks.iter().map(|b|b.params.len()).sum::<usize>(),q.functions[0].blocks.iter().map(|b|b.params.len()).sum::<usize>());assert!(q.canonical_bytes().len()<=before.canonical_bytes().len());}
                let q=if mode>=24{b39_measure_local_scalar_cse("recovery_root",q)}else{q};
                Some(if mode>=25{b39_measure_local_total_dce("recovery_root",q)}else{q})
            }else{None};
            let recovery=if let Some(q)=&tool_alpha_recovery{q}else if alpha{&alpha_recovery}else if paired{&pair_recovery}else if mode>=13{&cumulative_batch_recovery}else if batched{&batch_recovery}else if cumulative{&compact_grouped_recovery}else if compact{&compact_recovery}else if grouped{&grouped_recovery}else{&baseline_recovery};let rh=recovery.content_hash().unwrap();
            let learning_filter=if weighted{&weighted_learning_filter}else{&baseline_learning_filter};
            let learning_filter_compact=if inverse_learning{b39_inverse_depth_learning_filter()}else if tool_alpha{shrink(learning_filter)}else{learning_filter.clone()};let learning_filter_compact=compact_blocks("learning_filter",learning_filter_compact);let learning_filter=&learning_filter_compact;let lfh=learning_filter.content_hash().unwrap();
            let challenge=if shared{b39_third_shared_challenge_root(&oh,&fused_hash,&rh)}else{b39_active_challenge_root(&oh,&jh,&jh,&sph,true,Some(&rh),u32::from(full),true)};
            let challenge=if compact{b39_compact_third_lifecycle_root(challenge)}else{challenge};
            let challenge=if alpha{
                let size=challenge.canonical_bytes().len();let before=b39_compact_lifecycle_registers(challenge.clone());
                let q=if root_live{b39_compact_lifecycle_registers(b39_prune_learning_parameters(challenge))}else{before.clone()};
                if root_live{println!("B39_ROOT_LIVE challenge before_B={} after_B={} before_params={} after_params={}",before.canonical_bytes().len(),q.canonical_bytes().len(),before.functions[0].blocks.iter().map(|b|b.params.len()).sum::<usize>(),q.functions[0].blocks.iter().map(|b|b.params.len()).sum::<usize>());assert!(q.canonical_bytes().len()<=before.canonical_bytes().len());}
                assert!(q.canonical_bytes().len()<size);q
            }else{challenge};
            let challenge=if mode>=24{b39_measure_local_scalar_cse("challenge_root",challenge)}else{challenge};
            let challenge=if mode>=25{b39_measure_local_total_dce("challenge_root",challenge)}else{challenge};let ch=challenge.content_hash().unwrap();
            println!("B39_LIFECYCLE_GRAPH_SIZE mode={mode} challenge_B={} recovery_B={}",challenge.canonical_bytes().len(),recovery.canonical_bytes().len());
            let learning=b39_handoff_learning_root(&oh,&lfh,&lph,&ch);
            let before=learning.canonical_bytes().len();
            let params_before=learning.functions[0].blocks.iter().map(|q|q.params.len()).sum::<usize>();
            let learning=if compact_counts{b39_compact_learning_counts(learning,&oh,&lfh,&lph)}else{learning};
            let learning=if mode==8||cumulative{b39_prune_learning_parameters(learning)}else{learning};
            let after=learning.canonical_bytes().len();
            let params_after=learning.functions[0].blocks.iter().map(|q|q.params.len()).sum::<usize>();
            if mode==8||cumulative{assert!(params_after<params_before&&after<before);}
            if mode==9{assert_eq!(params_after,params_before);assert!(after<before);}
            println!("B39_LEARNING_LIVENESS mode={mode} before_B={before} after_B={after} params_before={params_before} params_after={params_after}");
            let learning=if alpha{let size=learning.canonical_bytes().len();let q=b39_compact_lifecycle_registers(learning);assert!(q.canonical_bytes().len()<size);println!("B39_ALPHA_LEARNING before_B={size} after_B={}",q.canonical_bytes().len());q}else{learning};
            let learning=compact_blocks("learning_root",learning);let lh=learning.content_hash().unwrap();
            roots.push((lh.clone(),ch.clone(),rh.clone()));
            if mode>=26{println!("B39_RUNTIME_INPUT_ROOTS learning={lh} challenge={ch} recovery={rh}");}
            let depth=if mode==1{2}else{3};
            let truth=|x:&[u8]|b39_rule_value(prior,x)+depth*u32::from(*x.last().unwrap());
            let examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            let labels=(5..=7).map(|n|serde_json::to_vec(&examples[..n]).unwrap()).collect::<Vec<_>>();
            let mut lower=vec![255u8;9];let mut lower_calls=vec![];
            let features=|x:&[u8]|[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            let pred=|edits:&[usize],x:&[u8]|{let f=features(x);edits.iter().fold(b39_rule_value(prior,x),|a,&e|if e<4{a+f[e]}else{a^f[e%4]})};
            for (k,x) in obs[..6].iter().enumerate(){
                let mut m=vec![0u8;9];
                for a in 0..8usize{if pred(&[a],x)==truth(x){m[0]|=1u8<<a;}
                    for b in 0..8usize{if pred(&[a,b],x)==truth(x){m[a+1]|=1u8<<b;}}}
                for (a,b) in lower.iter_mut().zip(&m){*a&=*b;}
                let mut input=prior.to_vec();input.extend(serde_json::to_vec(&examples[k]).unwrap());lower_calls.push((input,m));
            }
            assert_eq!(lower.iter().all(|&v|v==0),depth==3);
            let mut record=prior.to_vec();use sha2::Digest as _;record.extend(sha2::Sha256::digest(&labels[1]));record.extend(lower);
            let mut stale=examples[..6].iter().map(|e|TransformExample{input:e.input.clone(),output:e.output}).collect::<Vec<_>>();
            stale[0].output+=1;let stale=serde_json::to_vec(&stale).unwrap();
            let mut live=vec![255u8;64];let mut third_calls=vec![];
            let mut group_input=prior.to_vec();group_input.extend(serde_json::to_vec(&examples[5]).unwrap());
            let first_values=(0..8usize).map(|a|pred(&[a],&obs[5])).collect::<Vec<_>>();
            let groups=(0..8usize).map(|a|(8*first_values.iter().position(|&v|v==first_values[a]).unwrap()) as u8).collect::<Vec<_>>();
            if positive{
                for row in (0..64usize).step_by(8){
                    let rep=usize::from(groups[row/8]);
                    if rep!=row{
                        let copy=live[rep..rep+8].to_vec();live[row..row+8].copy_from_slice(&copy);
                        continue;
                    }
                    let x=&obs[5];let mut next=vec![255u8;8];
                    for n in 8*row..8*(row+8){if pred(&[n/64,(n/8)%8,n%8],x)!=truth(x){next[n/8-row]&=!(1u8<<(n%8));}}
                    let mut input=prior.to_vec();input.extend(&live[row..row+8]);input.push(row as u8);input.extend(serde_json::to_vec(&examples[5]).unwrap());
                    third_calls.push((input,next.clone()));live[row..row+8].copy_from_slice(&next);
                }
                for row in (0..64usize).step_by(8){
                    for k in [4usize,0,1,2,3]{
                        if live[row..row+8].iter().all(|&v|v==0){break;}
                        let x=&obs[k];let mut next=live[row..row+8].to_vec();
                        for n in 8*row..8*(row+8){if pred(&[n/64,(n/8)%8,n%8],x)!=truth(x){next[n/8-row]&=!(1u8<<(n%8));}}
                        let mut input=prior.to_vec();input.extend(&live[row..row+8]);input.push(row as u8);input.extend(serde_json::to_vec(&examples[k]).unwrap());
                        third_calls.push((input,next.clone()));live[row..row+8].copy_from_slice(&next);
                    }
                }
                // Independently compare the transposed traversal against
                // the full conjunction, not merely the expected call order.
                for n in 0..512usize{
                    let fits=obs[..6].iter().all(|x|pred(&[n/64,(n/8)%8,n%8],x)==truth(x));
                    assert_eq!(live[n/8]&(1u8<<(n%8))!=0,fits);
                }
                assert_eq!(third_calls.len(),10);
            }
            let mut target=prior.to_vec();target.extend([0,3,0,3,0,3]);
            let mut bound=prior.to_vec();bound.extend(live);bound.extend(sha2::Sha256::digest(&labels[1]));
            let mut staged=target.clone();staged.extend(sha2::Sha256::digest(&labels[2]));
            let mut w=World::new(Config{seed,epoch_length:256,a_gas_per_epoch:budget,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            // B39f.5y: account for every installed object independently.
            let mut install_cost=std::collections::BTreeMap::<&str,(usize,u64)>::new();
            let install_name=|key:&str|->&'static str{
                if key==format!("/self/versions/{oh}"){"old_interpreter"}
                else if key==format!("/self/versions/{jh}"){"joint_filter"}
                else if key==format!("/self/versions/{sph}"){"prior_score"}
                else if key==format!("/self/versions/{fused_hash}"){"shared_challenge"}
                else if key==format!("/self/versions/{gh}"){"prefix_groups"}
                else if key==format!("/self/versions/{fh}"){"third_filter"}
                else if key==format!("/self/versions/{dh}"){"third_selector"}
                else if key==format!("/self/versions/{sh}"){"third_score"}
                else if key==format!("/self/versions/{vh}"){"third_interpreter"}
                else if key==format!("/self/versions/{rh}"){"recovery_root"}
                else if key==format!("/self/versions/{ch}"){"challenge_root"}
                else if key==format!("/self/versions/{lfh}"){"learning_filter"}
                else if key==format!("/self/versions/{lph}"){"learning_partition"}
                else if key==format!("/self/versions/{lh}"){"learning_root"}
                else if key==B39_OLD_CANDIDATE{"prior_record"}
                else if key==B39_EXAMPLES{"initial_labels"}
                else if key=="/self/active"{"active_pointer"}
                else{panic!("unknown setup object {key}")}
            };
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),(format!("/self/versions/{jh}"),joint.canonical_bytes()),
                (format!("/self/versions/{sph}"),sparse.canonical_bytes()),(format!("/self/versions/{gh}"),group.canonical_bytes()),(format!("/self/versions/{fh}"),filter.canonical_bytes()),
                (format!("/self/versions/{dh}"),selector.canonical_bytes()),(format!("/self/versions/{sh}"),score.canonical_bytes()),
                (format!("/self/versions/{vh}"),verify.canonical_bytes()),(format!("/self/versions/{rh}"),recovery.canonical_bytes()),
                (format!("/self/versions/{ch}"),challenge.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                (B39_EXAMPLES.into(),if full{serde_json::to_vec(&examples[..3]).unwrap()}else{labels[0].clone()}),("/self/active".into(),if full{lh.as_bytes().to_vec()}else{ch.as_bytes().to_vec()})]{
                if shared&&(key==format!("/self/versions/{jh}")||key==format!("/self/versions/{sph}")){continue;}
                if full&&key==B39_OLD_CANDIDATE{continue;}
                if full&&key=="/self/active"{continue;}
                let name=install_name(&key);let size=bytes.len();
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert!(install_cost.insert(name,(size,cost)).is_none());
            }
            if shared{
                let bytes=fused.canonical_bytes();let size=bytes.len();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{fused_hash}"),bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert!(install_cost.insert("shared_challenge",(size,cost)).is_none());
            }
            if batched{
                let bytes=batch_tool.canonical_bytes();let size=bytes.len();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{batch_hash}"),bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert!(install_cost.insert("batch_interpreter",(size,cost)).is_none());
            }
            if paired{
                let bytes=pair_tool.canonical_bytes();let size=bytes.len();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{pair_hash}"),bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert!(install_cost.insert("paired_first_filter",(size,cost)).is_none());
            }
            if full{
                for (key,bytes) in [(format!("/self/versions/{lfh}"),learning_filter.canonical_bytes()),(format!("/self/versions/{lph}"),partition.canonical_bytes()),
                    (format!("/self/versions/{lh}"),learning.canonical_bytes()),("/self/active".into(),lh.as_bytes().to_vec())]{
                    let name=install_name(&key);let size=bytes.len();
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;assert!(install_cost.insert(name,(size,cost)).is_none());
                }
                assert!(!w.state.objects.contains_key(B39_OLD_CANDIDATE));
            }
            assert!(!w.state.objects.contains_key("/self/b39-challenge-live"));
            let mut learned=!full;let mut learn_requests=0usize;let mut learn_trials=0usize;let mut learn_filters=0usize;let mut learn_scores=0usize;let mut candidate_written=false;
            let mut budget_fault=false;
            let setup=fees;let mut response_cost=0u64;
            assert_eq!(install_cost.values().map(|&(_,a)|a).sum::<u64>(),setup);
            println!("B39_LIFECYCLE_INSTALL mode={mode} setup_A={setup} objects={install_cost:?}");
            // B39f.5k: account for every actual autonomous tick exactly
            // once, including root VM overhead in tool-call ticks.
            let mut phase_cost=std::collections::BTreeMap::<&str,(u64,u64,u64)>::new();
            let mut lc=0usize;let mut tc=0usize;let mut gc=0usize;let mut scores=0usize;let mut requests=0usize;let mut carry=0usize;let mut carried_read=0usize;let mut switched=false;
            let runtime_raw=(0..192usize).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>();
            let mut runtime_reads=0usize;
            let revision_raw=revision_salt.map(|s|(0..192usize).map(|k|{
                if suffix_only&&k<96{runtime_raw[k]}else{((k*31+s+k/10)%256) as u8}
            }).collect::<Vec<_>>());
            let mut runtime_revised=false;
            let mut revision_cost=0u64;
            let mut mismatch_original=0usize;let mut mismatch_revised=0usize;
            let mut differs_first=0usize;let mut differs_second=0usize;
            if let Some(raw)=&revision_raw{
                assert!([26,27].contains(&mode));
                differs_first=(1..=12).filter(|&k|truth(&raw[..8*k])!=truth(&runtime_raw[..8*k])).count();
                differs_second=(13..=24).filter(|&k|truth(&raw[..8*k])!=truth(&runtime_raw[..8*k])).count();
                if revision_salt==Some(salt){assert_eq!(raw,&runtime_raw);assert_eq!((differs_first,differs_second),(0,0));}
                else{assert_ne!(raw,&runtime_raw);assert!(differs_second>0);
                    if suffix_only{assert_eq!(&raw[..96],&runtime_raw[..96]);assert_eq!(differs_first,0);}else{assert!(differs_first>0);}
                }
                println!("B39_REVISION_ORACLE mode={mode} suffix_only={suffix_only} differs_first={differs_first} differs_second={differs_second}");
                println!("B39_RUNTIME_REVISION_CASE mode={mode} salt={salt} revision_salt={revision_salt:?}");
            }
            let mut mask_saved=false;let mut stage_saved=false;let mut published=false;let mut outputs=0usize;let mut trials=0usize;let mut evals=0usize;let mut pair_calls=0usize;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                if full&&t.code==Code::Gas{
                    budget_fault=true;
                    let remaining=w.state.nodes[&NodeId::A].gas_available;
                    println!("B39_FULL_THIRD_BUDGET_FAULT mode={mode} learned={learned} switched={switched} grouped={gc} third={tc} verified={trials} published={published} outputs={outputs} spent_before={fees} failing_action_A={} failing_vm_A={} remaining_A={remaining} step={} continuation={:?}",t.gas_charged,t.vm_gas_charged,w.state.step,w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().map(|c|(&c.block,c.pc)));
                    assert_eq!(t.a_credited,0);
                    assert_eq!(remaining,budget-fees-t.gas_charged-t.vm_gas_charged);
                    break;
                }
                assert_eq!(t.code,Code::Ok,"challenge-third mode={mode} switched={switched} third={tc} outputs={outputs} fees={fees} step={}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                let action=w.audit.last().unwrap().action.clone();
                let phase=if !learned{"learning"}else{match &action{
                    Some(Action::Exec{program_hash,input,..}) if shared&&program_hash==&fused_hash=>if input[0]==0{"lower_screen"}else{"challenge_score"},
                    Some(Action::Exec{program_hash,..}) if program_hash==&jh=>"lower_screen",
                    Some(Action::Exec{program_hash,..}) if program_hash==&sph=>"challenge_score",
                    Some(Action::Exec{program_hash,..}) if program_hash==&oh=>"prior_verify",
                    Some(Action::Exec{program_hash,..}) if program_hash==&gh=>"prefix_group",
                    Some(Action::Exec{program_hash,..}) if paired&&program_hash==&pair_hash=>"third_pair_screen",
                    Some(Action::Exec{program_hash,..}) if program_hash==&fh=>"third_screen",
                    Some(Action::Exec{program_hash,..}) if program_hash==&dh=>"third_decode",
                    Some(Action::Exec{program_hash,..}) if program_hash==&sh=>"third_score",
                    Some(Action::Exec{program_hash,..}) if batched&&program_hash==&batch_hash=>"production_exec",
                    Some(Action::Exec{program_hash,..}) if program_hash==&vh=>{
                        if published{"production_exec"}else if stage_saved{"full_verify"}else{"pair_verify"}
                    },
                    Some(Action::Write{key,..}) if key=="/self/active"=>"switch",
                    Some(Action::Write{key,..}) if key==B39_EXPANDED_RULE=>"publish",
                    Some(Action::Write{key,..}) if key==B39_CHALLENGE||key==B39_EXPANSION_QUERY=>"query",
                    Some(Action::Write{key,..}) if key==B39_THIRD_BOUND_MASK||key==B39_THIRD_STAGED||key=="/self/b39-challenge-live"=>"record_write",
                    Some(Action::Read{key,..}) if key==B39_RUNTIME_PRODUCTION_INPUT=>"production_input_read",
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>"evidence_read",
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>"prior_read",
                    Some(Action::Read{..})=>"record_read",
                    None=>"internal",
                    _=>"other"
                }};
                let entry=phase_cost.entry(phase).or_default();entry.0+=1;entry.1+=t.gas_charged;entry.2+=t.vm_gas_charged;
                if !learned{
                    match action{
                        Some(Action::Read{key,..}) if key==B39_EXAMPLES=>assert_eq!(t.payload,serde_json::to_vec(&examples[..3+learn_requests]).unwrap()),
                        Some(Action::Exec{program_hash,input,..}) if program_hash==lfh=>{
                            assert!(learn_filters<3+learn_requests);let e=&examples[learn_filters];assert_eq!(input,serde_json::to_vec(e).unwrap());
                            let mut m=vec![0u8;7];for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(m));learn_filters+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==lph=>{
                            assert!(input.len()>21);let mut bins=std::collections::BTreeMap::<u32,u32>::new();
                            for j in b39_canonical_ordinals(){
                                if (input[j/8]&input[7+j/8]&input[14+j/8])&(1<<(j%8))!=0{
                                    *bins.entry(b39_rule_value(b39_ordinal_rule(j),&input[21..])).or_default()+=1;
                                }
                            }
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(bins.values().copied().max().unwrap_or(0)));learn_scores+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2=>{
                            assert!(learn_requests<2);assert_eq!(key,if learn_requests==0{B39_QUERY_REQUEST}else{B39_QUERY_REQUEST_2});
                            assert_eq!(bytes,obs[3+learn_requests]);assert_eq!(expected_version,None);
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&examples[..4+learn_requests]).unwrap(),expected_version:Some(learn_requests as u64)};
                            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                            let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response_cost+=cost;learn_requests+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                            assert!(learn_trials<5&&learn_requests==2);let mut expected=prior.to_vec();expected.extend(&obs[learn_trials]);
                            assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(examples[learn_trials].output));learn_trials+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_OLD_CANDIDATE=>{
                            assert!(!candidate_written&&learn_trials==5);assert_eq!(bytes,prior);assert_eq!(expected_version,None);candidate_written=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/active"=>{
                            assert!(candidate_written);assert_eq!(bytes,ch.as_bytes());assert_eq!(expected_version,Some(0));learned=true;
                            assert_eq!((learn_requests,learn_trials,learn_filters,learn_scores),(2,5,5,6));
                        },
                        None=>{},_=>panic!("unexpected initial learning action")
                    }
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,budget-fees);
                    assert!(!w.state.objects.contains_key(B39_RULE)&&!w.state.objects.contains_key(B39_EXPANDED_RULE));
                    continue;
                }
                match action{
                    Some(Action::Exec{program_hash,input,..}) if program_hash==jh||(shared&&program_hash==fused_hash&&input.first()==Some(&0))=>{
                        assert!(!switched);let (expected,mask)=&lower_calls[lc];assert_eq!(if shared{&input[1..]}else{input.as_slice()},expected.as_slice());
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));lc+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sph||(shared&&program_hash==fused_hash&&input.first()==Some(&1))=>{
                        assert!(!switched);
                        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
                        let query=&menu[scores];
                        let mut mask=vec![255u8;9];
                        for (_,m) in &lower_calls[..5]{for (a,b) in mask.iter_mut().zip(m){*a&=*b;}}
                        let mut expected=if shared{vec![1]}else{vec![]};expected.extend(prior);expected.extend(&mask);expected.extend(query);
                        assert_eq!(input,expected);
                        let mut count=0u32;
                        for row in 0..9usize{for k in 0..8usize{
                            if mask[row]&(1u8<<k)!=0&&if row==0{pred(&[k],query)==b39_rule_value(prior,query)}else{pred(&[row-1,k],query)==b39_rule_value(prior,query)}{count+=1;}
                        }}
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),if shared{Value::Bytes(vec![count as u8])}else{Value::U32(count)});
                        scores+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                        assert!(!switched&&requests==1);let mut expected=prior.to_vec();expected.extend(&obs[5]);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(b39_rule_value(prior,&obs[5])));
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_CHALLENGE||key==B39_EXPANSION_QUERY=>{
                        assert_eq!(expected_version,None);assert_eq!(bytes,obs[5+requests]);assert_eq!(switched,requests==1);
                        if switched{assert!(positive&&mask_saved&&tc==10);}
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:labels[requests+1].clone(),expected_version:Some(requests as u64+if full{2}else{0})};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response_cost+=cost;requests+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/b39-challenge-live"=>{
                        assert_eq!(lc,6);assert_eq!(bytes,record);assert_eq!(expected_version,None);carry+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/active"=>{
                        assert!(!switched&&carry==1);assert_eq!(bytes,rh.as_bytes());assert_eq!(expected_version,Some(u64::from(full)));switched=true;
                        if mode==2{let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:stale.clone(),expected_version:Some(1)};
                            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response_cost+=cost;}
                    },
                    Some(Action::Read{key,..}) if key=="/self/b39-challenge-live"=>{assert!(switched);assert_eq!(t.payload,record);carried_read+=1;},
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        let expected=if mode==2&&switched{&stale}else{&labels[requests]};assert_eq!(&t.payload,expected);
                    },
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>assert_eq!(t.payload,prior.to_vec()),
                    Some(Action::Exec{program_hash,input,..}) if program_hash==gh=>{
                        assert!(positive&&switched&&carried_read==1&&gc==0);assert_eq!(input,group_input);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(groups.clone()));gc+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if paired&&program_hash==pair_hash=>{
                        assert!(positive&&switched&&carried_read==1&&gc==1&&tc<4);
                        assert_eq!(tc,pair_calls*2);
                        let mut expected=prior.to_vec();let mut mask=vec![];
                        for (raw,result) in &third_calls[tc..tc+2]{
                            expected.push(raw[12]/8);mask.extend(result);
                        }
                        expected.extend(serde_json::to_vec(&examples[5]).unwrap());
                        assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask));
                        tc+=2;pair_calls+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert!(positive&&switched&&carried_read==1);if paired{assert_eq!(pair_calls,2);assert!(tc>=4);}let (expected,mask)=&third_calls[tc];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));tc+=1;
                    },
                    Some(Action::Write{key,bytes,..}) if key==B39_THIRD_BOUND_MASK=>{assert!(positive&&tc==10&&!mask_saved);assert_eq!(bytes,bound);mask_saved=true;},
                    Some(Action::Read{key,..}) if key==B39_THIRD_BOUND_MASK=>assert_eq!(t.payload,bound),
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{assert!(mask_saved);assert_eq!(&input,&bound[..68]);},
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{assert!(mask_saved);assert_eq!(&input[20..],obs[6].as_slice());assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(2));},
                    Some(Action::Write{key,bytes,..}) if key==B39_THIRD_STAGED=>{assert!(positive&&evals==2);assert_eq!(bytes,staged);stage_saved=true;},
                    Some(Action::Read{key,..}) if key==B39_THIRD_STAGED=>assert_eq!(t.payload,staged),
                    Some(Action::Exec{program_hash,input,..}) if batched&&program_hash==batch_hash=>{
                        assert!(published&&trials==7&&outputs+production_width<=24);
                        if mode==26{assert_eq!(runtime_reads,outputs/production_width+1);}else if mode==27{assert_eq!(runtime_reads,1);}
                        let batch_salt=if mode==26&&runtime_revised{revision_salt.unwrap()}else{salt};
                        let raw=if mode==26&&runtime_revised{
                            revision_raw.as_ref().unwrap()[..8*(outputs+production_width)].to_vec()
                        }else{runtime_raw[..8*(outputs+production_width)].to_vec()};
                        let mut expected=target.clone();expected.push((8*outputs) as u8);expected.extend(&raw);
                        assert_eq!(input,expected);
                        let result=(1..=production_width).flat_map(|k|u16::try_from(truth(&raw[..8*(outputs+k)])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                        let actual=match serde_json::from_slice::<Value>(&t.payload).unwrap(){
                            Value::Bytes(bytes)=>bytes,
                            other=>panic!("expected production bytes, got {other:?}")
                        };
                        assert_eq!(actual,result);
                        if let Some(revised)=&revision_raw{
                            for (k,bytes) in actual.chunks_exact(2).enumerate(){
                                let n=8*(outputs+k+1);let value=u32::from(u16::from_le_bytes([bytes[0],bytes[1]]));
                                mismatch_original+=usize::from(value!=truth(&runtime_raw[..n]));
                                mismatch_revised+=usize::from(value!=truth(&revised[..n]));
                            }
                            println!("B39_RUNTIME_REVISION_BATCH mode={mode} first_index={} count={production_width} input_salt={batch_salt} correct=true",outputs+1);
                        }
                        outputs+=production_width;
                        if outputs==production_width{
                            if let Some(raw)=&revision_raw{
                                assert!(!runtime_revised);
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_RUNTIME_PRODUCTION_INPUT.into(),bytes:raw.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response_cost+=cost;runtime_revised=true;revision_cost=cost;
                                assert_eq!(w.state.objects.get(B39_RUNTIME_PRODUCTION_INPUT).unwrap().version,1);
                                println!("B39_RUNTIME_REVISION_CAS mode={mode} step={} cost_A={cost}",w.state.step);
                            }
                        }
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh=>{
                        let mut expected=vec![10];expected.extend(&target);
                        if !stage_saved{
                            assert!(evals<2);
                            if evals==1{expected[7]=1;}
                            expected.extend(&obs[6]);assert_eq!(input,expected);
                            let edits=if evals==0{[3usize,3,3]}else{[3usize,7,3]};
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(pred(&edits,&obs[6])));
                            evals+=1;
                        }
                        else if !published{expected.extend(&obs[trials]);assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&obs[trials])));trials+=1;}
                        else{assert!(!batched);let x=(0..8*(outputs+1)).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>();expected.extend(&x);assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));outputs+=1;}
                    },
                    Some(Action::Write{key,bytes,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(positive&&trials==7&&!published);assert_eq!(bytes,target);published=true;
                        if mode>=26{
                            assert!(!w.state.objects.contains_key(B39_RUNTIME_PRODUCTION_INPUT));
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_RUNTIME_PRODUCTION_INPUT.into(),bytes:runtime_raw.clone(),expected_version:None};
                            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                            let cost=r.gas_charged+r.vm_gas_charged;fees+=cost;response_cost+=cost;
                            println!("B39_RUNTIME_INPUT_SUPPLY salt={salt} bytes={} cost_A={cost}",runtime_raw.len());
                        }
                    },
                    Some(Action::Read{key,..}) if key==B39_RUNTIME_PRODUCTION_INPUT=>{
                        assert!(mode>=26&&published&&trials==7&&runtime_reads==outputs/production_width);
                        if mode==27{assert_eq!(runtime_reads,0);}
                        let expected_raw=if runtime_revised{revision_raw.as_ref().unwrap()}else{&runtime_raw};
                        assert_eq!(&t.payload,expected_raw);runtime_reads+=1;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{assert!(published);assert_eq!(t.payload,target);},
                    None=>{},_=>panic!("unexpected challenge-third action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,budget-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if let Some(want)=expected{assert_eq!(!budget_fault,want,"frozen resource boundary seed={seed} salt={salt} budget={budget}");}
            if budget_fault{
                assert!(full&&learned&&candidate_written&&switched);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let autonomous=phase_cost.values().map(|&(_,a,v)|a+v).sum::<u64>();
                assert_eq!(setup+response_cost+autonomous,fees);
                println!("B39_FULL_THIRD_PARTIAL mode={mode} pair_calls={pair_calls} setup_A={setup} response_A={response_cost} spent_before_A={fees} phases={phase_cost:?} replay=true accepted=false");
                continue;
            }
            assert_eq!((lc,scores,carry,carried_read,switched),(6,4,1,1,true));
            assert_eq!(gc,usize::from(positive));assert_eq!(pair_calls,if paired{2}else{0});
            assert_eq!((requests,tc,evals,trials,outputs,published),if positive{(2,10,2,7,24,true)}else{(1,0,0,0,0,false)});
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(match mode{0|3|4|5|6|7|8|9|10|11|12|13|14|15|16|17|18|19|20|21|22|23|24|25|26|27=>24,1=>0,_=>u32::MAX})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let autonomous=phase_cost.values().map(|&(_,a,v)|a+v).sum::<u64>();
            assert_eq!(setup+response_cost+autonomous,fees);
            println!("B39_CHALLENGE_THIRD_PHASE mode={mode} setup_A={setup} response_A={response_cost} autonomous_A={autonomous} phases={phase_cost:?}");
            if expected==Some(true){assert_eq!(fees,budget);}
            if mode>=26{assert_eq!(runtime_reads,if mode==26{2}else{1});}
            if revision_salt.is_some(){
                assert!(runtime_revised);
                assert_eq!((mismatch_original,mismatch_revised),if mode==26{(differs_second,differs_first)}else{(0,differs_first+differs_second)});
                println!("B39_RUNTIME_REVISION_COMPLETE mode={mode} snapshot_consistent={} latest_second_batch={} total_A={fees}",mismatch_original==0,mode==26||differs_second==0);
                println!("B39_REVISION_OUTCOME mode={mode} suffix_only={suffix_only} version_only={} mismatch_original={mismatch_original} mismatch_revised={mismatch_revised} cas_A={revision_cost} total_A={fees}",revision_salt==Some(salt));
            }
            println!("B39_CHALLENGE_THIRD mode={mode} lower={lc} groups={gc} third={tc} outputs={outputs} published={published} setup_A={setup} total_A={fees} steps={} replay=true",w.state.step);
        }
        roots
    }


    // B39f.5h: measure an exact-depth interpreter against the folded
    // one, without changing the accepted verification or production graph.
    // Legal ten-byte descriptors only; non-ten length tags are rejected.
    fn b39_exact_third_interpreter()->Program{
        let mut p=b39_shared_depth_interpreter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let entry=&mut blocks[0];
        entry.instructions.extend([i(10,Op::ConstU32(10)),i(11,Op::EqU32(2,10))]);
        entry.terminator=Terminator::Branch{condition:11,if_true:"shared_eval".into(),true_args:vec![6,2],if_false:"wrong_depth".into(),false_args:vec![]};
        let q=blocks.iter_mut().find(|q|q.id=="shared_depth").unwrap();
        q.instructions.clear();q.terminator=Terminator::Jump{target:"exact_second".into(),args:vec![49,0,19]};
        blocks.retain(|q|q.id!="shared_second");
        for (name,offset,next) in [("exact_second",6u32,"exact_third"),("exact_third",8,"done")]{
            let a=if offset==6{vec![15,0,19]}else{vec![15]};
            let bargs=if offset==6{vec![16,0,19]}else{vec![16]};
            blocks.push(Block{id:name.into(),params:vec![u(49),b(0),b(19)],instructions:vec![
                i(10,Op::ConstU32(offset)),i(11,Op::ConstU32(offset+1)),i(12,Op::ByteAt(0,10)),i(13,Op::ByteAt(0,11)),
                i(14,Op::ByteAt(19,13)),i(15,Op::Add(49,14)),i(16,Op::Xor(49,14)),i(17,Op::ConstU32(0)),i(18,Op::EqU32(12,17))],
                terminator:Terminator::Branch{condition:18,if_true:next.into(),true_args:a,if_false:next.into(),false_args:bargs}});
        }
        blocks.push(Block{id:"wrong_depth".into(),params:vec![],instructions:vec![i(1,Op::ConstU32(u32::MAX))],terminator:Terminator::Return{value:1}});
        p.validate().expect("B39 exact third interpreter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_execution_cost(){
        let prior=b39_ordinal_rule(1);
        let mut results=vec![];
        for (kind,tool) in [("folded",b39_folded_depth_interpreter()),("exact",b39_exact_third_interpreter())]{
            let hash=tool.content_hash().unwrap();
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
            let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;
            // Same 24 production inputs, alternating valid Add/Xor edits
            // to ensure the optimization does not specialize to a winner.
            for n in 1..=24usize{
                let edits=if n%2==0{[0u8,3,1,2,0,0]}else{[1u8,1,0,3,1,0]};
                let x=(0..8*n).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let expected=edits.chunks_exact(2).fold(b39_rule_value(prior,&x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]});
                let mut input=vec![10];input.extend(prior);input.extend(edits);input.extend(&x);
                let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(expected));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
            }
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_EXECUTION_COST kind={kind} outputs=24 setup_A={setup} execution_A={} total_A={fees} tool_B={} replay=true",fees-setup,tool.canonical_bytes().len());
            results.push((fees-setup,fees));
        }
        println!("B39_THIRD_EXECUTION_COMPARISON folded={:?} exact={:?}",results[0],results[1]);
    }


    // B39f.5j: incrementally screen the union of one- and two-edit
    // candidates. Input prior4||live9||JSON example; output live9.
    // Row zero is the single-edit domain; rows 1..8 are two-edit prefixes.
    fn b39_sparse_joint_live_filter()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let targets=200..208u32;
        let ctx=||{let mut p=vec![u(44),b(22),b(70),b(71),u(72)];p.extend(targets.clone().map(u));p};
        let args=||{let mut a=vec![44,22,70,71,72];a.extend(targets.clone());a};
        let carry=|mut a:Vec<u32>|{a.extend(targets.clone());a};
        let entry=&mut blocks[0];
        entry.instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::ConstU32(13);
        entry.instructions.extend([i(76,Op::ConstU32(4)),i(77,Op::ConstU32(9)),i(70,Op::Slice(0,76,77)),
            i(71,literal(&[0u8;9])),i(72,Op::ConstU32(0)),i(91,Op::ConstU32(2047))]);
        for (k,feature) in [13u32,14,15,17].into_iter().enumerate(){
            let k=k as u32;
            entry.instructions.extend([i(100+k,Op::Sub(12,feature)),i(200+k,Op::And(100+k,91)),i(204+k,Op::Xor(12,feature))]);
        }
        entry.terminator=Terminator::Branch{condition:48,if_true:"joint_rows".into(),true_args:args(),if_false:"empty".into(),false_args:vec![]};
        blocks.retain(|q|q.id!="compare");
        blocks.iter_mut().find(|q|q.id=="empty").unwrap().instructions[0].op=literal(&[0u8;9]);
        let row_ctx=||{let mut p=ctx();p.push(u(73));p};
        let row_args=||{let mut a=args();a.push(73);a};
        let pred_ctx=||{let mut p=row_ctx();p.push(u(74));p};
        let mut calc=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(0x80000000))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;calc.push(i(id,op));id};
        let mut flags=vec![];
        for target in targets.clone(){
            let diff=emit(Op::Xor(74,target));let minus=emit(Op::Sub(diff,10));flags.push(emit(Op::Div(minus,11)));
        }
        let mut packed=flags[7];
        for &flag in flags[..7].iter().rev(){let d=emit(Op::Add(packed,packed));packed=emit(Op::Add(d,flag));}
        let live=emit(Op::And(packed,73));let updated=emit(Op::ReplaceByte(71,72,live));
        blocks.extend([
            Block{id:"joint_rows".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:9,body:"joint_row".into(),body_args:args(),done:"joint_done".into(),done_args:vec![71]}},
            Block{id:"joint_row".into(),params:ctx(),instructions:vec![i(73,Op::ByteAt(70,72)),i(10,Op::ConstU32(0)),i(11,Op::EqU32(73,10))],
                terminator:Terminator::Branch{condition:11,if_true:"joint_next".into(),true_args:args(),if_false:"joint_depth".into(),false_args:row_args()}},
            Block{id:"joint_depth".into(),params:row_ctx(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(72,10))],
                terminator:Terminator::Branch{condition:11,if_true:"joint_predict".into(),true_args:{let mut a=row_args();a.push(44);a},if_false:"joint_first".into(),false_args:row_args()}},
            Block{id:"joint_first".into(),params:row_ctx(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Sub(72,10)),i(12,Op::ConstU32(4)),i(13,Op::Div(11,12)),i(14,Op::Mod(11,12)),
                i(15,Op::ByteAt(22,14)),i(16,Op::Add(44,15)),i(17,Op::Xor(44,15)),i(18,Op::ConstU32(0)),i(19,Op::EqU32(13,18))],
                terminator:Terminator::Branch{condition:19,if_true:"joint_predict".into(),true_args:{let mut a=row_args();a.push(16);a},
                    if_false:"joint_predict".into(),false_args:{let mut a=row_args();a.push(17);a}}},
            Block{id:"joint_predict".into(),params:pred_ctx(),instructions:calc,
                terminator:Terminator::Jump{target:"joint_next".into(),args:carry(vec![44,22,70,updated,72])}},
            Block{id:"joint_next".into(),params:ctx(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(72,10))],
                terminator:Terminator::Jump{target:"joint_rows".into(),args:carry(vec![44,22,70,71,11])}},
            Block{id:"joint_done".into(),params:vec![b(71)],instructions:vec![],terminator:Terminator::Return{value:71}}
        ]);
        p.validate().expect("B39 incremental sparse joint filter");p
    }


    // B39f.5l: high-bit flag packing without a per-flag divide or
    // repeated doubling. For the bounded <2048 prediction/target
    // domain, (a XOR z)-1 has all bits 24..31 set iff a==z.
    // Each flag occupies a distinct bit; their sum cannot carry.
    fn b39_packed_joint_filter()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![i(49,Op::ConstU32(2047)),i(50,Op::ConstU32(1<<24))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let weights=(0..8).map(|k|emit(Op::ConstU32(1u32<<(24+k)))).collect::<Vec<_>>();
        let mut first=vec![44];let mut inverse=vec![];
        for op in 0..2{for feature in [13u32,14,15,17]{
            first.push(emit(if op==0{Op::Add(44,feature)}else{Op::Xor(44,feature)}));
            let z=emit(if op==0{Op::Sub(12,feature)}else{Op::Xor(12,feature)});
            inverse.push(if op==0{emit(Op::And(z,49))}else{z});
        }}
        let mut bytes=vec![];
        for a in first{
            let mut flags=vec![];
            for (&z,&w) in inverse.iter().zip(&weights){
                let d=emit(Op::Xor(a,z));let minus=emit(Op::Sub(d,2));flags.push(emit(Op::And(minus,w)));
            }
            let mut acc=flags[0];
            for &flag in &flags[1..]{acc=emit(Op::Add(acc,flag));}
            let packed=emit(Op::Div(acc,50));bytes.push(emit(Op::PackByte(packed)));
        }
        let lo=emit(Op::Concat4(bytes[1],bytes[2],bytes[3],bytes[4]));
        let hi=emit(Op::Concat4(bytes[5],bytes[6],bytes[7],bytes[8]));
        let deep=emit(Op::Concat(lo,hi));let result=emit(Op::Concat(bytes[0],deep));
        q.instructions=ins;q.terminator=Terminator::Return{value:result};
        blocks.iter_mut().find(|q|q.id=="empty").unwrap().instructions[0].op=literal(&[0u8;9]);
        p.validate().expect("B39 packed exact joint mask");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_sparse_joint_live(){
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        for depth in 1..=3u32{
            let prior=b39_ordinal_rule(1);
            let mut costs=vec![];
            for (kind,tool) in [("dense",b39_joint_depth_filter()),("sparse",b39_sparse_joint_live_filter()),("packed",b39_packed_joint_filter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;let mut live=vec![255u8;9];
                let mut sample_costs=vec![];
                for x in &obs{
                    let y=b39_rule_value(prior,x);
                    let features=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    let target=y+depth*features[3];
                    let step=|a:u32,e:usize|if e<4{a+features[e]}else{a^features[e%4]};
                    let mut mask=vec![0u8;9];
                    for a in 0..8usize{
                        if step(y,a)==target{mask[0]|=1u8<<a;}
                        for b in 0..8usize{if step(step(y,a),b)==target{mask[a+1]|=1u8<<b;}}
                    }
                    let expected=live.iter().zip(&mask).map(|(a,b)|*a&*b).collect::<Vec<_>>();
                    let mut input=prior.to_vec();if kind=="sparse"{input.extend(&live);}
                    input.extend(serde_json::to_vec(&TransformExample{input:x.clone(),output:target}).unwrap());
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"joint kind={kind} depth={depth} x={x:?}");
                    let actual=serde_json::from_slice::<Value>(&t.payload).unwrap();
                    assert_eq!(actual,Value::Bytes(if kind=="sparse"{expected.clone()}else{mask}));
                    live=expected;assert_eq!(t.a_credited,0);let fee=t.gas_charged+t.vm_gas_charged;fees+=fee;sample_costs.push(fee);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                }
                assert_eq!(live.iter().map(|b|b.count_ones()).sum::<u32>(),match depth{1=>1,2=>2,_=>0});
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_SPARSE_JOINT depth={depth} kind={kind} setup_A={setup} samples={sample_costs:?} total_A={fees} tool_B={} replay=true",tool.canonical_bytes().len());
                costs.push(fees);
            }
            println!("B39_SPARSE_JOINT_COMPARISON depth={depth} dense={} sparse={} packed={}",costs[0],costs[1],costs[2]);
        }
    }


    // B39f.6d: evaluate four successive 8-byte prefix tasks in one
    // isolated call. ABI: descriptor10 || start_offset1 || raw_prefix.
    // start_offset is the length before the four new chunks. The
    // full raw prefix is supplied; no caller-supplied XOR or prediction.
    fn b39_prefix_batch_interpreter()->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let ctx=||vec![b(70),b(90),u(71),u(72),b(80)];
        let args=||vec![70,90,71,72,80];
        let mut calc=vec![i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::ConstU32(8)),
            i(13,Op::Slice(70,71,12)),i(14,Op::XorFold(13)),i(73,Op::Xor(72,14)),
            i(74,Op::Add(71,12)),i(15,Op::Sub(74,11)),i(16,Op::ByteAt(70,10)),i(17,Op::ByteAt(70,15)),
            i(18,Op::PackByte(74)),i(19,Op::PackByte(73)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
            i(22,Op::Concat4(18,19,20,21)),i(23,Op::ConstU32(u32::MAX))];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;calc.push(i(id,op));id};
        let mut field=|offset:u32|->u32{let k=emit(Op::ConstU32(offset));emit(Op::ByteAt(90,k))};
        let a=field(0);let c=field(1);let kind=field(2);let depth=field(3);
        drop(field);
        let a=emit(Op::ByteAt(22,a));let c=emit(Op::ByteAt(22,c));
        let add=emit(Op::Add(a,c));let xor=emit(Op::Xor(a,c));
        let mask=emit(Op::Sub(10,kind));let inv=emit(Op::Xor(mask,23));
        let av=emit(Op::And(add,inv));let xv=emit(Op::And(xor,mask));
        let base=emit(Op::Add(av,xv));
        // Base depth is 0, 1 or 2; compute d*len without multiplication.
        let low=emit(Op::And(depth,11));
        let two_const=emit(Op::ConstU32(2));let high=emit(Op::Div(depth,two_const));
        let m1=emit(Op::Sub(10,low));let m2=emit(Op::Sub(10,high));
        let twice=emit(Op::Add(74,74));let d1=emit(Op::And(74,m1));let d2=emit(Op::And(twice,m2));
        let d=emit(Op::Add(d1,d2));let mut y=emit(Op::Add(base,d));
        for k in [4u32,6,8]{
            let a=emit(Op::ConstU32(k));let b=emit(Op::ConstU32(k+1));
            let kind=emit(Op::ByteAt(90,a));let f=emit(Op::ByteAt(90,b));let v=emit(Op::ByteAt(22,f));
            let add=emit(Op::Add(y,v));let xor=emit(Op::Xor(y,v));
            let mask=emit(Op::Sub(10,kind));let inv=emit(Op::Xor(mask,23));
            let a=emit(Op::And(add,inv));let b=emit(Op::And(xor,mask));y=emit(Op::Add(a,b));
        }
        let packed=emit(Op::PackU16Le(y));let out=emit(Op::Concat(80,packed));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ConstU32(10)),i(12,Op::ConstU32(11)),
                    i(13,Op::Len(0)),i(14,Op::Sub(13,12)),i(90,Op::Slice(0,10,11)),
                    i(71,Op::ByteAt(0,11)),i(70,Op::Slice(0,12,14)),
                    i(15,Op::ConstU32(32)),i(16,Op::Add(71,15)),i(17,Op::EqU32(14,16))],
                    terminator:Terminator::Branch{condition:17,if_true:"bound".into(),true_args:vec![70,90,71],if_false:"invalid".into(),false_args:vec![]}},
                Block{id:"bound".into(),params:vec![b(70),b(90),u(71)],instructions:vec![
                    i(10,Op::ConstU32(160)),i(11,Op::Sub(10,71)),i(12,Op::ConstU32(0x80000000)),
                    i(13,Op::And(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))],
                    terminator:Terminator::Branch{condition:15,if_true:"init".into(),true_args:vec![70,90,71],if_false:"invalid".into(),false_args:vec![]}},
                Block{id:"init".into(),params:vec![b(70),b(90),u(71)],instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::Slice(70,10,71)),i(72,Op::XorFold(11)),i(80,literal(b""))],
                    terminator:Terminator::Jump{target:"loop".into(),args:args()}},
                Block{id:"loop".into(),params:ctx(),instructions:vec![],
                    terminator:Terminator::RepeatBounded{limit:4,body:"eval".into(),body_args:args(),done:"done".into(),done_args:vec![80]}},
                Block{id:"eval".into(),params:ctx(),instructions:calc,
                    terminator:Terminator::Jump{target:"loop".into(),args:vec![70,90,74,73,out]}},
                Block{id:"done".into(),params:vec![b(80)],instructions:vec![],terminator:Terminator::Return{value:80}},
                Block{id:"invalid".into(),params:vec![],instructions:vec![i(10,literal(b""))],terminator:Terminator::Return{value:10}}
            ]}]};
        p.validate().expect("B39 four-prefix isolated interpreter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_prefix_batch(){
        for (ordinal,edits,salt) in [(1usize,[0u8,3,0,3,0,3],17usize),(10,[1,1,0,3,1,0],29),(28,[0,0,1,2,0,1],41)]{
            let prior=b39_ordinal_rule(ordinal);
            let raw=(0..192usize).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>();
            let predict=|x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                edits.chunks_exact(2).fold(b39_rule_value(prior,x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]})
            };
            for batched in [false,true]{
                let exact=b39_exact_third_interpreter();let eh=exact.content_hash().unwrap();
                let batch=b39_prefix_batch_interpreter();let bh=batch.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                // Both arms still need the exact interpreter for independent
                // verification; the new batch tool's install is extra.
                for (hash,tool) in [(&eh,&exact),(&bh,&batch)]{
                    if !batched&&hash==&bh{continue;}
                    let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let setup=fees;let mut outputs=0usize;let mut calls=0usize;
                while outputs<24{
                    let mut input=vec![];
                    if !batched{input.push(10);}
                    input.extend(prior);input.extend(edits);
                    let expected=if batched{
                        input.push((8*outputs) as u8);input.extend(&raw[..8*(outputs+4)]);
                        let bytes=(1..=4).flat_map(|k|u16::try_from(predict(&raw[..8*(outputs+k)])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                        Value::Bytes(bytes)
                    }else{
                        input.extend(&raw[..8*(outputs+1)]);Value::U32(predict(&raw[..8*(outputs+1)]))
                    };
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:if batched{bh.clone()}else{eh.clone()},input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"prefix batch={batched} ordinal={ordinal} outputs={outputs}");
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),expected);
                    fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);calls+=1;
                    outputs+=if batched{4}else{1};
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_PREFIX_BATCH ordinal={ordinal} batched={batched} outputs={outputs} calls={calls} setup_A={setup} execution_A={} total_A={fees} batch_B={} replay=true",fees-setup,batch.canonical_bytes().len());
            }
        }
    }


    // B39f.6g: a row with one live final edit does not need eight
    // inverse comparisons. The dense path remains exact and unchanged.
    fn b39_singleton_third_wide_filter()->Program{
        let mut p=b39_packed_third_wide_filter();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="third_predict").unwrap();
        let start=q.instructions.iter().position(|x|matches!(x.op,Op::Xor(_,200))).unwrap();
        let acc=match q.instructions[start].op{Op::Xor(a,200)=>a,_=>unreachable!()};
        let mut dense=q.clone();dense.id="third_dense".into();
        dense.instructions=q.instructions.split_off(start);
        dense.params.extend([u(10),u(14),u(acc)]);
        let args=dense.params.iter().map(|p|p.id).collect::<Vec<_>>();
        let next=dense.terminator.clone();
        q.instructions.extend([i(800,Op::Sub(73,14)),i(801,Op::And(73,800)),i(802,Op::ConstU32(0)),i(803,Op::EqU32(801,802))]);
        q.terminator=Terminator::Branch{condition:803,if_true:"third_singleton".into(),true_args:args.clone(),if_false:"third_dense".into(),false_args:args};
        let mut ins=vec![i(810,literal(&[1,2,4,8,16,32,64,128])),i(811,Op::ConstU32(0)),i(812,Op::ConstU32(1)),
            i(813,Op::ConstU32(8)),i(814,Op::FindByteStrided(810,811,812,813,73)),i(815,Op::ConstU32(4)),
            i(816,Op::Mod(814,815)),i(817,Op::Div(814,815)),i(818,Op::ByteAt(22,816)),
            i(819,Op::Add(acc,818)),i(820,Op::Xor(acc,818)),i(821,Op::Sub(811,817)),
            i(822,Op::ConstU32(u32::MAX)),i(823,Op::Xor(821,822)),i(824,Op::And(819,823)),
            i(825,Op::And(820,821)),i(826,Op::Add(824,825)),
            i(827,Op::Xor(826,12)),i(828,Op::Sub(827,812)),i(829,Op::ConstU32(0x80000000)),
            i(830,Op::And(828,829)),i(831,Op::Div(830,829)),i(832,Op::Sub(811,831)),i(833,Op::And(832,73)),
            i(834,Op::Mod(72,10))];
        let mut single_next=next;
        if let Terminator::Jump{args,..}=&mut single_next{
            let updated=args[4];ins.push(i(updated,Op::ReplaceByte(71,834,833)));
        }else{unreachable!()}
        blocks.push(Block{id:"third_singleton".into(),params:dense.params.clone(),instructions:ins,terminator:single_next});
        blocks.push(dense);
        p.validate().expect("B39 singleton-aware exact third filter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_singleton_third_filter(){
        let obs=[vec![0,3],vec![3,0],vec![0,0],vec![0],vec![1,0],vec![0,0,1,0]];
        for ordinal in [1usize,10,28]{
            let prior=b39_ordinal_rule(ordinal);
            let mut totals=vec![];
            for (kind,tool) in [("packed",b39_packed_third_wide_filter()),("singleton",b39_singleton_third_wide_filter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut live=vec![255u8;64];let mut calls=0usize;let mut single_rows=0usize;
                for (sample,x) in obs.iter().enumerate(){
                    let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                    let pred=|y:u32,k:usize|if k<4{y+f[k]}else{y^f[k%4]};
                    let y=b39_rule_value(prior,x);let target=y+3*f[3];
                    let e=TransformExample{input:x.clone(),output:target};
                    let mut expected=live.clone();
                    for n in 0..512usize{
                        if pred(pred(pred(y,n/64),(n/8)%8),n%8)!=target{expected[n/8]&=!(1u8<<(n%8));}
                    }
                    let mut actual=vec![0u8;64];
                    let mut groups=[0usize;8];let first=(0..8usize).map(|k|pred(y,k)).collect::<Vec<_>>();
                    for k in 0..8{groups[k]=first.iter().position(|&v|v==first[k]).unwrap()*8;}
                    for row in (0..64usize).step_by(8){
                        if live[row..row+8].iter().all(|&v|v==0){continue;}
                        if sample==0&&groups[row/8]!=row{
                            let rep=groups[row/8];let copied=actual[rep..rep+8].to_vec();actual[row..row+8].copy_from_slice(&copied);continue;
                        }
                        single_rows+=live[row..row+8].iter().filter(|v|v.count_ones()==1).count();
                        let mut input=prior.to_vec();input.extend(&live[row..row+8]);input.push(row as u8);input.extend(serde_json::to_vec(&e).unwrap());
                        let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok,"third singleton kind={kind} ordinal={ordinal} sample={sample} row={row}");
                        let part=expected[row..row+8].to_vec();
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(part.clone()));
                        actual[row..row+8].copy_from_slice(&part);fees+=t.gas_charged+t.vm_gas_charged;calls+=1;assert_eq!(t.a_credited,0);
                    }
                    assert_eq!(actual,expected);live=actual;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_SINGLETON_THIRD ordinal={ordinal} kind={kind} calls={calls} singleton_rows={single_rows} setup_A={setup} execution_A={} total_A={fees} tool_B={} replay=true",fees-setup,tool.canonical_bytes().len());
                totals.push(fees);
            }
            println!("B39_SINGLETON_THIRD_COMPARISON ordinal={ordinal} packed={} singleton={}",totals[0],totals[1]);
        }
    }


    // B39f.6o: hoist immutable descriptor fields and their operation
    // masks out of the four-prefix loop. The values remain runtime
    // derived from the actual descriptor, never from the winning rule.
    fn b39_hoisted_prefix_batch_interpreter()->Program{
        let mut p=b39_prefix_batch_interpreter();
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter().find(|q|q.id=="eval").unwrap();
        let mut invariant=std::collections::BTreeSet::from([90u32]);
        let mut hoisted=vec![];
        // Deliberately keep constants used by the feature extraction
        // within the loop: only hoist descriptor-dependent operations
        // and their independent literal operands from the rule suffix.
        let mut available=std::collections::BTreeSet::from([90u32]);
        for ins in &q.instructions{
            let operands=match &ins.op{
                Op::ConstU32(_)=>Some(vec![]),
                Op::ByteAt(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Div(a,b)=>Some(vec![*a,*b]),
                _=>None
            };
            if operands.as_ref().is_some_and(|args|args.iter().all(|id|available.contains(id))){
                available.insert(ins.id);
                if !matches!(ins.op,Op::ConstU32(_)) {invariant.insert(ins.id);}
                hoisted.push(ins.clone());
            }
        }
        // Only move nonconstant invariant definitions. Constants that
        // are needed to compute them are copied into init, and remain
        // in eval to avoid increasing live parameters unnecessarily.
        let moved=hoisted.iter().filter(|ins|invariant.contains(&ins.id)).map(|ins|ins.id).collect::<Vec<_>>();
        assert!(moved.len()>=10);
        let mut needed=std::collections::BTreeSet::new();
        for ins in &hoisted{
            if invariant.contains(&ins.id){
                match ins.op{
                    Op::ByteAt(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Div(a,b)=>{needed.insert(a);needed.insert(b);},
                    _=>unreachable!()
                }
            }
        }
        hoisted.retain(|ins|invariant.contains(&ins.id)||needed.contains(&ins.id));
        let init=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        // Init has its own register namespace. Shift all new temporary
        // IDs and use descriptor parameter 90 directly.
        let i=|id,op|Instruction{id,op};
        let remap=|id:u32|if id==90{90}else{id+1000};
        for ins in hoisted{
            let op=match ins.op{
                Op::ConstU32(v)=>Op::ConstU32(v),
                Op::ByteAt(a,b)=>Op::ByteAt(remap(a),remap(b)),
                Op::Sub(a,b)=>Op::Sub(remap(a),remap(b)),
                Op::Xor(a,b)=>Op::Xor(remap(a),remap(b)),
                Op::And(a,b)=>Op::And(remap(a),remap(b)),
                Op::Div(a,b)=>Op::Div(remap(a),remap(b)),
                _=>unreachable!()
            };
            init.instructions.push(i(remap(ins.id),op));
        }
        if let Terminator::Jump{args,..}=&mut init.terminator{args.extend(moved.iter().map(|id|remap(*id)));}else{unreachable!()}
        for name in ["loop","eval"]{
            let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
            q.params.extend(moved.iter().map(|&id|Param{id,ty:Type::U32}));
            if name=="eval"{q.instructions.retain(|ins|!invariant.contains(&ins.id)||ins.id==90);}
            match &mut q.terminator{
                Terminator::RepeatBounded{body_args,..}=>body_args.extend(&moved),
                Terminator::Jump{args,..}=>args.extend(&moved),
                _=>unreachable!()
            }
        }
        p.validate().expect("B39 descriptor-hoisted prefix batch");
        let p=b39_prune_learning_parameters(p);
        b39_compact_lifecycle_registers(p)
    }

    #[test]
    fn s29_b39_depth_handoff_native_hoisted_prefix_batch(){
        for (ordinal,edits,salt) in [(1usize,[0u8,3,0,3,0,3],17usize),(10,[1,1,0,3,1,0],29),(28,[0,0,1,2,0,1],41)]{
            let prior=b39_ordinal_rule(ordinal);
            let raw=(0..192usize).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>();
            let predict=|x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                edits.chunks_exact(2).fold(b39_rule_value(prior,x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]})
            };
            for (kind,tool) in [("baseline",b39_compact_lifecycle_registers(b39_prefix_batch_interpreter())),("hoisted",b39_hoisted_prefix_batch_interpreter())]{
                let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                let setup=fees;let mut outputs=0usize;
                while outputs<24{
                    let mut input=prior.to_vec();input.extend(edits);input.push((8*outputs) as u8);input.extend(&raw[..8*(outputs+4)]);
                    let expected=(1..=4).flat_map(|k|u16::try_from(predict(&raw[..8*(outputs+k)])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected));
                    fees+=t.gas_charged+t.vm_gas_charged;assert_eq!(t.a_credited,0);outputs+=4;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("B39_HOISTED_PREFIX ordinal={ordinal} kind={kind} outputs={outputs} setup_A={setup} exec_A={} total_A={fees} tool_B={} replay=true",fees-setup,tool.canonical_bytes().len());
            }
        }
    }


    // B39f.6x: vary batch width without changing descriptor semantics,
    // the actual raw prefix ABI, or the total 24 production tasks.
    fn b39_wider_hoisted_prefix_batch(width:u32)->Program{
        assert!([4,8,12].contains(&width));
        // Match the existing width and bound constants by value; the
        // accepted invariant pass has already renamed local registers.
        let mut p=b39_hoisted_prefix_batch_interpreter();
        let entry=p.functions[0].blocks.iter_mut().find(|q|q.id=="entry").unwrap();
        let bound=entry.instructions.iter_mut().filter(|i|i.op==Op::ConstU32(32)).collect::<Vec<_>>();
        assert_eq!(bound.len(),1);
        for i in bound{i.op=Op::ConstU32(8*width);}
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="bound").unwrap();
        let limit=q.instructions.iter_mut().find(|i|i.op==Op::ConstU32(160)).unwrap();
        limit.op=Op::ConstU32(192-8*width);
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="loop").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut q.terminator{*limit=width as _;}else{unreachable!()}
        p.validate().expect("B39 widened hoisted prefix interpreter");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_wider_prefix_batch(){
        for (ordinal,edits,salt) in [(1usize,[0u8,3,0,3,0,3],17usize),(10,[1,1,0,3,1,0],29),(28,[0,0,1,2,0,1],41)]{
            let prior=b39_ordinal_rule(ordinal);
            let raw=(0..192usize).map(|k|((k*31+salt+k/10)%256) as u8).collect::<Vec<_>>();
            let predict=|x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                edits.chunks_exact(2).fold(b39_rule_value(prior,x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]})
            };
            for width in [4usize,8,12]{
                let tool=b39_wider_hoisted_prefix_batch(width as u32);let hash=tool.content_hash().unwrap();
                let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:tool.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;let mut outputs=0usize;let mut batch_costs=vec![];let mut fault=None;
                while outputs<24{
                    let mut input=prior.to_vec();input.extend(edits);input.push((8*outputs) as u8);
                    input.extend(&raw[..8*(outputs+width)]);
                    let expected=(1..=width).flat_map(|k|u16::try_from(predict(&raw[..8*(outputs+k)])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.a_credited,0);
                    let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;batch_costs.push(cost);
                    if t.code==Code::Gas{
                        assert!(width>4,"accepted four-prefix control must succeed");
                        fault=Some(cost);break;
                    }
                    assert_eq!(t.code,Code::Ok,"wider prefix width={width} ordinal={ordinal}");
                    assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected));outputs+=width;
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                if fault.is_none(){assert_eq!(outputs,24);}
                println!("B39_WIDER_PREFIX ordinal={ordinal} width={width} outputs={outputs} setup_A={setup} batches={batch_costs:?} exec_A={} total_A={fees} tool_B={} fault={fault:?} accepted={} replay=true",fees-setup,tool.canonical_bytes().len(),fault.is_none()&&outputs==24);
            }
        }
    }


    // B39f.7i: independent metered dependency classifier. No host
    // change label, version hint or output oracle enters the graph.
    fn b39_runtime_prefix_dependency_probe()->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"invalid".into(),false_args:vec![]};
        let read=|next:&str,next_args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let length=||vec![i(10,Op::Len(2)),i(11,Op::ConstU32(193)),i(12,Op::EqU32(10,11))];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![
                block("entry",vec![b(0)],vec![i(10,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes()))],read("first_status",vec![])),
                block("first_status",vec![b(2)],status(),guard(12,"first_length",vec![2])),
                block("first_length",vec![b(2)],length(),guard(12,"first_read",vec![2])),
                block("first_read",vec![b(2)],vec![i(10,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes()))],read("second_status",vec![2])),
                block("second_status",vec![b(90),b(2)],status(),guard(12,"second_length",vec![90,2])),
                block("second_length",vec![b(90),b(2)],length(),guard(12,"compare",vec![90,2])),
                block("compare",vec![b(90),b(2)],vec![i(10,Op::EqBytes(90,2))],
                    Terminator::Branch{condition:10,if_true:"same".into(),true_args:vec![],if_false:"prefix".into(),false_args:vec![90,2]}),
                block("prefix",vec![b(90),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(96)),i(12,Op::Slice(90,10,11)),i(13,Op::Slice(2,10,11)),i(14,Op::EqBytes(12,13))],
                    Terminator::Branch{condition:14,if_true:"suffix".into(),true_args:vec![],if_false:"changed".into(),false_args:vec![]}),
                block("same",vec![],vec![i(1,Op::ConstU32(0))],Terminator::Return{value:1}),
                block("suffix",vec![],vec![i(1,Op::ConstU32(1))],Terminator::Return{value:1}),
                block("changed",vec![],vec![i(1,Op::ConstU32(2))],Terminator::Return{value:1}),
                block("invalid",vec![],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1})
            ]}]};
        p.validate().expect("B39 prefix dependency probe");p
    }

    // B39f.7k: sufficient feature equivalence for the first twelve
    // prefix tasks. Equal per-chunk XORs imply equal cumulative XORs.
    // Same first byte, each boundary byte and length complete the proof.
    fn b39_runtime_semantic_dependency_probe()->Program{
        let mut p=b39_runtime_prefix_dependency_probe();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="prefix").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut q.terminator{
            *if_false="feature_first".into();*false_args=vec![90,2];
        }else{unreachable!()}
        let ctx=||vec![b(90),b(2),u(71)];
        let args=||vec![90,2,71];
        blocks.extend([
            Block{id:"feature_first".into(),params:vec![b(90),b(2)],
                instructions:vec![i(71,Op::ConstU32(1)),i(10,Op::ByteAt(90,71)),i(11,Op::ByteAt(2,71)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"feature_loop".into(),true_args:args(),if_false:"changed".into(),false_args:vec![]}},
            Block{id:"feature_loop".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:12,body:"feature_xor".into(),body_args:args(),done:"equivalent".into(),done_args:vec![]}},
            Block{id:"feature_xor".into(),params:ctx(),
                instructions:vec![i(10,Op::ConstU32(8)),i(11,Op::Slice(90,71,10)),i(12,Op::Slice(2,71,10)),i(13,Op::XorFold(11)),i(14,Op::XorFold(12)),i(15,Op::EqU32(13,14))],
                terminator:Terminator::Branch{condition:15,if_true:"feature_last".into(),true_args:args(),if_false:"changed".into(),false_args:vec![]}},
            Block{id:"feature_last".into(),params:ctx(),
                instructions:vec![i(10,Op::ConstU32(7)),i(11,Op::Add(71,10)),i(12,Op::ByteAt(90,11)),i(13,Op::ByteAt(2,11)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1)),i(16,Op::Add(11,15))],
                terminator:Terminator::Branch{condition:14,if_true:"feature_loop".into(),true_args:vec![90,2,16],if_false:"changed".into(),false_args:vec![]}},
            Block{id:"equivalent".into(),params:vec![],instructions:vec![i(1,Op::ConstU32(3))],terminator:Terminator::Return{value:1}}
        ]);
        p.validate().expect("B39 semantic dependency probe");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_prefix_dependency_probe(){
        b39_measure_prefix_dependency(b39_runtime_prefix_dependency_probe(),false);
    }

    #[test]
    fn s29_b39_depth_handoff_native_semantic_dependency_probe(){
        b39_measure_prefix_dependency(b39_runtime_semantic_dependency_probe(),true);
    }

    fn b39_measure_prefix_dependency(p:Program,semantic:bool){
        let hash=p.content_hash().unwrap();
        let original=(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
        let changed=(0..192usize).map(|k|((k*31+41+k/10)%256) as u8).collect::<Vec<_>>();
        let mut suffix=original.clone();suffix[96..].copy_from_slice(&changed[96..]);
        let mut prefix=original.clone();prefix[..96].copy_from_slice(&changed[..96]);
        let mut cases=vec![
            ("stable",None,0u32),("version_only",Some(original.clone()),0),
            ("suffix",Some(suffix),1),("prefix",Some(prefix),2),("full",Some(changed),2),
            ("invalid_length",Some(vec![0u8;191]),u32::MAX)
        ];
        if semantic{
            let mut interior=original.clone();interior.swap(1,2);
            let mut cross=original.clone();cross.swap(1,9);
            let mut first=original.clone();first.swap(0,1);
            let mut last=original.clone();last.swap(6,7);
            for raw in [&interior,&cross,&first,&last]{assert_ne!(&raw[..96],&original[..96]);}
            let features=|x:&[u8]|[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            assert!((1..=12).all(|n|features(&interior[..8*n])==features(&original[..8*n])));
            for raw in [&cross,&first,&last]{
                assert!((1..=12).any(|n|features(&raw[..8*n])!=features(&original[..8*n])));
            }
            cases.extend([("interior_permutation",Some(interior),3),("cross_chunk_permutation",Some(cross),2),
                ("first_byte_permutation",Some(first),2),("last_byte_permutation",Some(last),2)]);
        }
        for (kind,update,want) in cases{
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{hash}"),p.canonical_bytes()),
                (B39_RUNTIME_PRODUCTION_INPUT.into(),original.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut cas=0u64;let mut reads=0usize;
            while w.state.step<32{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..})=>{
                        assert_eq!(key,B39_RUNTIME_PRODUCTION_INPUT);
                        assert!(reads<2);
                        let expected=if reads==0{&original}else{update.as_ref().unwrap_or(&original)};
                        assert_eq!(&t.payload,expected);reads+=1;
                        if reads==1{
                            if let Some(raw)=&update{
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_RUNTIME_PRODUCTION_INPUT.into(),bytes:raw.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                                cas=r.gas_charged+r.vm_gas_charged;fees+=cas;
                                assert_eq!(w.state.objects.get(B39_RUNTIME_PRODUCTION_INPUT).unwrap().version,1);
                            }
                        }
                    },
                    None=>{},_=>panic!("unexpected dependency probe action")
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(reads,2);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(want)));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_PREFIX_DEPENDENCY semantic={semantic} kind={kind} class={want} reads={reads} setup_A={setup} cas_A={cas} autonomous_A={} total_A={fees} root_B={} hash={hash} replay=true",fees-setup-cas,p.canonical_bytes().len());
        }
    }


    // B39f.7j: a byte dependency can change without changing any
    // observed production result. Compare actual native tool outputs.
    #[test]
    fn s29_b39_depth_handoff_native_prefix_semantic_equivalence(){
        let p=b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
        let hash=p.content_hash().unwrap();
        let original=(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
        let mut permuted=original.clone();permuted.swap(1,2);
        let mut changed=original.clone();changed[7]^=1;
        assert_ne!(&permuted[..96],&original[..96]);assert_ne!(&changed[..96],&original[..96]);
        // Interior swap preserves len, XOR, first and last on every
        // evaluated 8-byte boundary, independently of the descriptor.
        for n in 1..=24usize{
            let features=|x:&[u8]|[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            assert_eq!(features(&original[..8*n]),features(&permuted[..8*n]));
        }
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(10,[1,1,0,3,1,0]),(28,[0,0,1,2,0,1])]{
            let prior=b39_ordinal_rule(ordinal);
            let predict=|x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                edits.chunks_exact(2).fold(b39_rule_value(prior,x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]})
            };
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),bytes:p.canonical_bytes(),expected_version:None};
            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
            let setup=t.gas_charged+t.vm_gas_charged;let mut fees=setup;
            let mut baseline:Option<Vec<u8>>=None;
            for (kind,raw) in [("original",&original),("interior_permutation",&permuted),("boundary_change",&changed)]{
                let mut actual_all=Vec::new();let mut execution=0u64;
                for offset in [0usize,12]{
                    let mut input=prior.to_vec();input.extend(edits);input.push((8*offset) as u8);
                    input.extend(&raw[..8*(offset+12)]);
                    let expected=(1..=12).flat_map(|k|u16::try_from(predict(&raw[..8*(offset+k)])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:hash.clone(),input};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
                    let actual=match serde_json::from_slice::<Value>(&t.payload).unwrap(){Value::Bytes(v)=>v,other=>panic!("unexpected {other:?}")};
                    assert_eq!(actual,expected);actual_all.extend(actual);
                    let cost=t.gas_charged+t.vm_gas_charged;fees+=cost;execution+=cost;
                }
                let different=if let Some(old)=&baseline{
                    old.chunks_exact(2).zip(actual_all.chunks_exact(2)).filter(|(a,b)|a!=b).count()
                }else{0};
                let first_different=if let Some(old)=&baseline{
                    old[..24].chunks_exact(2).zip(actual_all[..24].chunks_exact(2)).filter(|(a,b)|a!=b).count()
                }else{0};
                if kind=="original"{baseline=Some(actual_all);}
                else if kind=="interior_permutation"{assert_eq!(different,0);}
                if kind=="boundary_change"&&ordinal==1{assert!(first_different>0);}
                println!("B39_SEMANTIC_PREFIX ordinal={ordinal} kind={kind} prefix_bytes_equal={} first_different={first_different} all_different={different} execution_A={execution}",raw[..96]==original[..96]);
            }
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_SEMANTIC_PREFIX_LEDGER ordinal={ordinal} setup_A={setup} total_A={fees} replay=true");
        }
    }


    // B39f.7l: actual dependency-directed production, with a matched
    // unconditional recomputation control. The second read is a snapshot.
    fn b39_prefix_repair_root(tool:&str,descriptor:&[u8],reuse:bool)->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"invalid".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let length=||vec![i(10,Op::Len(2)),i(11,Op::ConstU32(193)),i(12,Op::EqU32(10,11))];
        let exec=|source,offset:u32,end:u32|vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(end)),i(12,Op::Slice(source,10,11)),
            i(13,literal(descriptor)),i(14,Op::ConstU32(offset)),i(15,Op::PackByte(14)),i(16,Op::Concat(13,15)),
            i(17,Op::Concat(16,12)),i(18,literal(tool.as_bytes()))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let decode=||vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(80,Op::JsonFieldBytes(11,12)),
            i(14,Op::Len(80)),i(15,Op::ConstU32(24)),i(16,Op::EqU32(14,15))];
        let decide=if reuse{
            block("decide",vec![b(90),b(81),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(96)),i(12,Op::Slice(90,10,11)),i(13,Op::Slice(2,10,11)),i(14,Op::EqBytes(12,13))],
                Terminator::Branch{condition:14,if_true:"second_exec".into(),true_args:vec![2,81],if_false:"repair_exec".into(),false_args:vec![2]})
        }else{
            block("decide",vec![b(90),b(81),b(2)],vec![],Terminator::Jump{target:"repair_exec".into(),args:vec![2]})
        };
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"first_status",vec![])),
            block("first_status",vec![b(2)],status(),guard(12,"first_length",vec![2])),
            block("first_length",vec![b(2)],length(),guard(12,"first_exec",vec![2])),
            block("first_exec",vec![b(2)],exec(2,0,96),y(WorldCall::Exec,vec![18,17],"first_ok",vec![2])),
            block("first_ok",vec![b(90),b(2)],ok(),guard(13,"first_decode",vec![90,2])),
            block("first_decode",vec![b(90),b(2)],decode(),guard(16,"reread",vec![90,80])),
            block("reread",vec![b(90),b(81)],vec![i(10,literal(B39_RUNTIME_PRODUCTION_INPUT.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"second_status",vec![90,81])),
            block("second_status",vec![b(90),b(81),b(2)],status(),guard(12,"second_length",vec![90,81,2])),
            block("second_length",vec![b(90),b(81),b(2)],length(),guard(12,"decide",vec![90,81,2])),
            decide,
            block("repair_exec",vec![b(2)],exec(2,0,96),y(WorldCall::Exec,vec![18,17],"repair_ok",vec![2])),
            block("repair_ok",vec![b(90),b(2)],ok(),guard(13,"repair_decode",vec![90,2])),
            block("repair_decode",vec![b(90),b(2)],decode(),guard(16,"second_exec",vec![90,80])),
            block("second_exec",vec![b(90),b(81)],exec(90,96,192),y(WorldCall::Exec,vec![18,17],"second_ok",vec![81])),
            block("second_ok",vec![b(81),b(2)],ok(),guard(13,"second_decode",vec![81,2])),
            block("second_decode",vec![b(81),b(2)],decode(),guard(16,"done",vec![81,80])),
            block("done",vec![b(81),b(80)],vec![i(10,Op::Concat(81,80))],Terminator::Return{value:10}),
            block("invalid",vec![],vec![i(10,literal(b""))],Terminator::Return{value:10})
        ]}]};
        p.validate().expect("B39 dependency-directed prefix repair");p
    }

    // B39f.7m: reuse only when the sufficient feature-equivalence
    // proof holds for every consumed 8-byte boundary.
    fn b39_semantic_prefix_repair_root(tool:&str,descriptor:&[u8])->Program{
        let mut p=b39_prefix_repair_root(tool,descriptor,true);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let q=blocks.iter_mut().find(|q|q.id=="decide").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut q.terminator{
            *if_false="semantic_first".into();*false_args=vec![90,81,2];
        }else{unreachable!()}
        let ctx=||vec![b(90),b(81),b(2),u(71)];
        let args=||vec![90,81,2,71];
        blocks.extend([
            Block{id:"semantic_first".into(),params:vec![b(90),b(81),b(2)],
                instructions:vec![i(71,Op::ConstU32(1)),i(10,Op::ByteAt(90,71)),i(11,Op::ByteAt(2,71)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"semantic_loop".into(),true_args:args(),if_false:"repair_exec".into(),false_args:vec![2]}},
            Block{id:"semantic_loop".into(),params:ctx(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:12,body:"semantic_xor".into(),body_args:args(),done:"second_exec".into(),done_args:vec![2,81]}},
            Block{id:"semantic_xor".into(),params:ctx(),
                instructions:vec![i(10,Op::ConstU32(8)),i(11,Op::Slice(90,71,10)),i(12,Op::Slice(2,71,10)),i(13,Op::XorFold(11)),i(14,Op::XorFold(12)),i(15,Op::EqU32(13,14))],
                terminator:Terminator::Branch{condition:15,if_true:"semantic_last".into(),true_args:args(),if_false:"repair_exec".into(),false_args:vec![2]}},
            Block{id:"semantic_last".into(),params:ctx(),
                instructions:vec![i(10,Op::ConstU32(7)),i(11,Op::Add(71,10)),i(12,Op::ByteAt(90,11)),i(13,Op::ByteAt(2,11)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1)),i(16,Op::Add(11,15))],
                terminator:Terminator::Branch{condition:14,if_true:"semantic_loop".into(),true_args:vec![90,81,2,16],if_false:"repair_exec".into(),false_args:vec![2]}}
        ]);
        p.validate().expect("B39 semantic dependency repair");p
    }

    // B39f.7n: specialize the sufficient feature proof to the actual
    // fixed descriptor. This is a host compiler pass, not VM discovery.
    fn b39_descriptor_dependency_features(descriptor:&[u8])->[bool;4]{
        assert_eq!(descriptor.len(),10);
        assert!(descriptor[0]<4&&descriptor[1]<4&&descriptor[2]<2&&descriptor[3]<3);
        let mut used=[false;4];used[0]=true; // fixed length, including depth term
        for k in [0usize,1,5,7,9]{
            let f=usize::from(descriptor[k]);assert!(f<4);used[f]=true;
        }
        for k in [4usize,6,8]{assert!(descriptor[k]<2);}
        used
    }

    fn b39_specialized_prefix_repair_root(tool:&str,descriptor:&[u8])->Program{
        let used=b39_descriptor_dependency_features(descriptor);
        let mut p=b39_semantic_prefix_repair_root(tool,descriptor);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        if !used[2]{
            let q=blocks.iter_mut().find(|q|q.id=="semantic_first").unwrap();
            q.instructions=vec![i(71,Op::ConstU32(1))];
            q.terminator=Terminator::Jump{target:"semantic_loop".into(),args:vec![90,81,2,71]};
        }
        if !used[1]{
            let q=blocks.iter_mut().find(|q|q.id=="semantic_xor").unwrap();
            q.instructions.clear();
            q.terminator=Terminator::Jump{target:"semantic_last".into(),args:vec![90,81,2,71]};
        }
        if !used[3]{
            let q=blocks.iter_mut().find(|q|q.id=="semantic_last").unwrap();
            q.instructions=vec![i(10,Op::ConstU32(8)),i(16,Op::Add(71,10))];
            q.terminator=Terminator::Jump{target:"semantic_loop".into(),args:vec![90,81,2,16]};
        }
        if !used[1]&&!used[3]{
            let q=blocks.iter_mut().find(|q|q.id=="semantic_loop").unwrap();
            q.terminator=Terminator::Jump{target:"second_exec".into(),args:vec![2,81]};
            blocks.retain(|q|q.id!="semantic_xor"&&q.id!="semantic_last");
        }
        p.validate().expect("B39 descriptor-specialized dependency proof");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_descriptor_specialized_repair(){
        for (ordinal,edits) in [(1usize,[0u8,3,0,3,0,3]),(10,[1,1,0,3,1,0]),(28,[0,0,1,2,0,1])]{
            b39_measure_dependency_repair_matrix(vec![2,3],ordinal,edits,RepairCases::Specialized);
        }
    }

    #[test]
    fn s29_b39_depth_handoff_native_dependency_directed_repair(){
        b39_measure_dependency_repair(false);
    }

    #[test]
    fn s29_b39_depth_handoff_native_semantic_directed_repair(){
        b39_measure_dependency_repair(true);
    }

    fn b39_measure_dependency_repair(semantic:bool){
        b39_measure_dependency_repair_matrix(if semantic{vec![2]}else{vec![0,1]},1,[0u8,3,0,3,0,3],RepairCases::Basic);
    }

    enum RepairCases{Basic,Specialized,Runtime,Resident}

    fn b39_measure_dependency_repair_matrix(policies:Vec<u8>,ordinal:usize,edits:[u8;6],suite:RepairCases){
        let resident=matches!(suite,RepairCases::Resident);
        let tool=b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
        let th=tool.content_hash().unwrap();let prior=b39_ordinal_rule(ordinal);
        let mut descriptor=prior.to_vec();descriptor.extend(edits);
        let used=b39_descriptor_dependency_features(&descriptor);
        let original=(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
        let changed=(0..192usize).map(|k|((k*31+41+k/10)%256) as u8).collect::<Vec<_>>();
        let mut suffix=original.clone();suffix[96..].copy_from_slice(&changed[96..]);
        let mut interior=original.clone();interior.swap(1,2);
        let predict=|x:&[u8]|{
            let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
            edits.chunks_exact(2).fold(b39_rule_value(prior,x),|a,e|if e[0]==0{a+f[e[1] as usize]}else{a^f[e[1] as usize]})
        };
        let mut boundary=original.clone();boundary[6]^=1;boundary[7]^=1; // XOR preserved, last differs
        let mut first=original.clone();first.swap(0,1); // XOR and last preserved
        // Policies 4 and 5 compare runtime byte and masked repair on identical updates.
        let cases=if matches!(suite,RepairCases::Runtime|RepairCases::Resident){
            vec![("stable",None),("suffix",Some(suffix)),("full",Some(changed)),
                 ("interior",Some(interior)),("boundary_xor_preserved",Some(boundary)),("first_swap",Some(first))]
        }else if matches!(suite,RepairCases::Specialized){vec![("interior",Some(interior)),("boundary_xor_preserved",Some(boundary)),("first_swap",Some(first))]}
            else{vec![("stable",None),("version_only",Some(original.clone())),("suffix",Some(suffix)),("full",Some(changed)),("interior",Some(interior))]};
        for &policy in &policies{
            let mut saved_world=None;
            for (round,(kind,update)) in cases.iter().enumerate(){
                let final_raw=update.as_ref().unwrap_or(&original);
                let reuse=policy!=0;
                let runtime=policy>=4;let mut rule_reads=0;
                let root=match policy{
                    0|1=>b39_prefix_repair_root(&th,&descriptor,reuse),
                    2=>b39_semantic_prefix_repair_root(&th,&descriptor),
                    3=>b39_specialized_prefix_repair_root(&th,&descriptor),
                    4|5=>b39_runtime_repair_root(&th,policy==5),
                    _=>unreachable!(),
                };
                let rh=root.content_hash().unwrap();
                let (mut w,mut replay,mut fees)=saved_world.take().unwrap_or_else(||{
                    let w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
                    let replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    (w,replay,0u64)
                });
                let start=w.state.step;
                let prior_fees=fees;
                let mut objects=vec![];
                if !resident||round==0{
                    if runtime{objects.push((B39_EXPANDED_RULE.to_string(),descriptor.clone()));}
                    objects.push((format!("/self/versions/{th}"),tool.canonical_bytes()));
                    objects.push((format!("/self/versions/{rh}"),root.canonical_bytes()));
                }else{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));
                }
                // Paid input reset and activation, even when the bytes are unchanged.
                objects.push((B39_RUNTIME_PRODUCTION_INPUT.into(),original.clone()));
                objects.push(("/self/active".into(),rh.as_bytes().to_vec()));
                for (key,bytes) in objects{
                    let expected_version=w.state.objects.get(&key).map(|o|o.version);
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                }
                let input_version=w.state.objects[B39_RUNTIME_PRODUCTION_INPUT].version;
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,None);
                let setup=fees-prior_fees;let mut cas=0u64;let mut reads=0usize;let mut calls=0usize;let mut offsets=vec![];
                while w.state.step<start+32{
                    let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok);assert_eq!(t.a_credited,0);
                    fees+=t.gas_charged+t.vm_gas_charged;
                    match w.audit.last().unwrap().action.clone(){
                        Some(Action::Read{key,..}) if runtime && key==B39_EXPANDED_RULE=>{
                            assert_eq!((rule_reads,reads),(0,0));assert_eq!(t.payload,descriptor);rule_reads+=1;
                        }
                        Some(Action::Read{key,..})=>{
                            assert_eq!(rule_reads,usize::from(runtime));
                            assert_eq!(key,B39_RUNTIME_PRODUCTION_INPUT);assert!(reads<2);
                            assert_eq!(&t.payload,if reads==0{&original}else{final_raw});reads+=1;
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert_eq!(program_hash,th);
                            let offset=usize::from(input[10]);assert!([0,96].contains(&offset));
                            let raw=if calls==0{assert_eq!((reads,offset),(1,0));&original}else{assert_eq!(reads,2);final_raw};
                            let mut expected_input=descriptor.clone();expected_input.push(offset as u8);expected_input.extend(&raw[..offset+96]);
                            assert_eq!(input,expected_input);
                            let expected=(1..=12).flat_map(|k|u16::try_from(predict(&raw[..offset+8*k])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(expected));
                            offsets.push(offset);calls+=1;
                            if calls==1{if let Some(raw)=update{
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_RUNTIME_PRODUCTION_INPUT.into(),bytes:raw.clone(),expected_version:Some(input_version)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);cas=r.gas_charged+r.vm_gas_charged;fees+=cas;
                            }}
                        },
                        None=>{},_=>panic!("unexpected repair action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                assert_eq!(reads,2);
                let features=|x:&[u8]|[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                let equivalent=(1..=12).all(|n|features(&original[..8*n])==features(&final_raw[..8*n]));
                let relevant_equivalent=(1..=12).all(|n|{
                    let a=features(&original[..8*n]);let b=features(&final_raw[..8*n]);
                    (0..4).all(|f|!used[f]||a[f]==b[f])
                });
                let saved=reuse&&(original[..96]==final_raw[..96]||(policy==2&&equivalent)||(matches!(policy,3|5)&&relevant_equivalent));
                assert_eq!(offsets,if saved{vec![0,96]}else{vec![0,0,96]});
                let expected=(1..=24).flat_map(|k|u16::try_from(predict(&final_raw[..8*k])).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(expected)));
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                if resident{
                    assert!(w.state.step<256);
                    println!("B39_RESIDENT_REPAIR ordinal={ordinal} kind={kind} policy={policy} round={round} calls={calls} setup_A={setup} cas_A={cas} autonomous_A={} total_A={} cumulative_A={fees} step={} outputs=24 replay=true",fees-prior_fees-setup-cas,fees-prior_fees,w.state.step);
                    saved_world=Some((w,replay,fees));
                    continue;
                }
                println!("B39_DEPENDENCY_REPAIR ordinal={ordinal} used={used:?} kind={kind} policy={policy} reuse={reuse} calls={calls} offsets={offsets:?} setup_A={setup} cas_A={cas} autonomous_A={} total_A={fees} outputs=24 replay=true",fees-setup-cas);
            }
        }
    }

