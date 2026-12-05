
    #[test]
    fn s29_earned_revision_rollback_native(){
        earned_revision_recovery_matrix(false,false,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_verification_native(){
        earned_revision_recovery_matrix(true,false,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_candidate_repair_native(){
        earned_revision_recovery_matrix(false,true,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_reserve_native(){
        earned_revision_recovery_matrix(false,true,true,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_version_loss_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_failover_native(){
        earned_revision_recovery_matrix(false,true,false,true,true,false,false,false);
    }

    #[test]
    fn s29_earned_structural_repair_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,false,false);
    }

    #[test]
    fn s29_earned_repair_financing_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,true,false);
    }

    #[test]
    fn s29_earned_direct_fallback_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,true,true);
    }

    fn earned_revision_recovery_matrix(selective_matrix:bool,repair_matrix:bool,reserve_matrix:bool,loss_matrix:bool,failover_matrix:bool,structural_matrix:bool,finance_matrix:bool,direct_matrix:bool){
        const REPAIR_GATE:u32=700;
        // Same old executable in all four arms. Register 6 holds a deliberately
        // stale digest from the first validation sample, not a learned feature.
        let size=64usize;
        let sample=|j:usize| (0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect::<Vec<_>>();
        let stale=Sha256::digest(sample(1)).to_vec();
        assert_ne!(stale,Sha256::digest(sample(2)).to_vec());
        for &digest_reg in if structural_matrix{&[2u32,7][..]}else{&[2u32][..]}{
        let mut old=earned_digest_tool(false);
        old.functions[0].blocks[0].instructions.insert(3,Instruction{id:6,op:literal(&stale)});
        if structural_matrix{
            let ins=&mut old.functions[0].blocks[0].instructions;
            ins[0].id=digest_reg;
            ins.insert(1,Instruction{id:if digest_reg==2{7}else{2},op:literal(&stale)});
        }
        old.validate().unwrap();
        for &faulty in if loss_matrix{&[true][..]}else{&[false,true][..]}{
        let replacement=if faulty{Op::Slice(6,3,4)}else{Op::Slice(2,3,4)};
        let mut new=old.clone();
        new.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=replacement.clone();
        new.validate().unwrap();
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        // Independent isolated execution preflight: the same actual candidate
        // is correct on sample 1 and either correct or stale on sample 2.
        let mut pre=World::with_bounded_transform_sequence(Config{seed:129,a_gas_per_epoch:12000,..Config::default()},
            vec![(TransformTask{task_id:"p".into(),examples:vec![],held_out_input:sample(1)},300),
                (TransformTask{task_id:"q".into(),examples:vec![],held_out_input:sample(2)},300)],600,Some(24)).unwrap();
        assert_eq!(pre.tick(Some(Action::Write{actor:ORGANISM_ID,key:new_key.clone(),bytes:new.canonical_bytes(),expected_version:None})).code,Code::Ok);
        for j in [1usize,2]{
            let input=sample(j);
            let res=pre.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:new_hash.clone(),input:input.clone()}));
            assert_eq!(res.code,Code::Ok);
            let expected=if faulty{stale.clone()}else{Sha256::digest(&input).to_vec()};
            assert_eq!(serde_json::from_slice::<Value>(&res.payload).unwrap(),Value::Bytes(expected));
        }
        for &first in if loss_matrix{&[1280u64][..]}else if reserve_matrix{&[1000u64,1280][..]}else{&[1000u64][..]}{
        for &isolate_old in if structural_matrix{&[true][..]}else if loss_matrix{&[false,true][..]}else{&[false][..]}{
        for mode in (if direct_matrix{3}else if finance_matrix{2}else if structural_matrix{1}else{0})..if direct_matrix{6}else if finance_matrix{5}else if reserve_matrix||failover_matrix||structural_matrix{3}else{2}{
            let direct=direct_matrix&&mode==5;
            let deferred=finance_matrix&&mode==3;
            let reference_only=finance_matrix&&(mode==4||direct);
            let repair_slot=if deferred{3}else{2};
            let arm=mode==1;
            let structural=structural_matrix&&mode>=2;
            let proposed_source=if structural{digest_reg}else{2};
            let repair_valid=!structural_matrix||proposed_source==digest_reg;
            // Observer-only expected program. Never inject proposed_source into
            // the structural controller's patch construction.
            let mut repaired=old.clone();
            repaired.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::Slice(proposed_source,3,4);
            repaired.validate().unwrap();
            let repaired_hash=repaired.content_hash().unwrap();
            let repaired_key=format!("/self/versions/{repaired_hash}");
            let recovery=selective_matrix||repair_matrix||arm;
            let mut repair=repair_matrix&&(arm||structural)&&!reference_only;
            let skip_old_verification=selective_matrix&&arm;
            // B32e: both always verify, toggle rollback. B32f: both recover,
            // toggle redundant verification only for the known immutable old hash.
            let revise=true;let efficient_genesis=false;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="rewrite_tool").unwrap();
            b.instructions.iter_mut().find(|i|i.id==17).unwrap().op=literal(&serde_json::to_vec(&replacement).unwrap());
            p.validate().unwrap();
            // On a real observed mismatch, optionally execute the retained old
            // immutable tool on the same input, verify, CAS registry1->2, then
            // emit the repaired task and carry the restored hash into the loop.
            let i=|id,op|Instruction{id,op};
            let bs=&mut p.functions[0].blocks;
            let b=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
            if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
                *if_false="rollback_gate".into();*false_args=vec![99,81,82];
            }else{panic!("expected verification branch");}
            let hp=Param{id:99,ty:Type::Bytes};let tp=Param{id:81,ty:Type::Bytes};
            let ip=Param{id:82,ty:Type::Bytes};let dp=Param{id:83,ty:Type::Bytes};
            let fb=Param{id:2,ty:Type::Bytes};
            let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
            let branch=|yes:&str,args:Vec<u32>|Terminator::Branch{condition:13,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
            bs.extend([
                Block{id:"rollback_gate".into(),params:vec![hp.clone(),tp.clone(),ip.clone()],instructions:vec![i(10,Op::ConstBool(recovery))],
                    terminator:Terminator::Branch{condition:10,if_true:"rollback_exec".into(),true_args:vec![81,82],if_false:"failed".into(),false_args:vec![]}},
                Block{id:"rollback_exec".into(),params:vec![tp.clone(),ip.clone()],instructions:vec![i(99,literal(old_hash.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![99,82],next:"rollback_exec_ok".into(),next_args:vec![99,81,82]}},
                Block{id:"rollback_exec_ok".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),fb.clone()],instructions:ok(),
                    terminator:branch("rollback_verify",vec![99,81,82,2])},
                Block{id:"rollback_verify".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),fb.clone()],instructions:vec![
                    i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(83,Op::JsonFieldBytes(11,12)),
                    i(14,Op::Sha256(82)),i(13,Op::EqBytes(83,14))],
                    terminator:branch("rollback_cas",vec![99,81,82,83])},
                Block{id:"rollback_cas".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),dp.clone()],
                    instructions:vec![i(10,literal(REG.as_bytes())),i(11,Op::ConstU32(1))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,99,11],next:"rollback_cas_ok".into(),next_args:vec![99,81,82,83]}},
                Block{id:"rollback_cas_ok".into(),params:vec![hp,tp,ip,dp,fb],instructions:ok(),
                    terminator:branch("reuse_second_emit",vec![99,81,82,83])}
            ]);
            if repair_matrix{
                // Same graph, differing only in the repair/rollback choice.
                // Re-read the actual failing version and pay for a fresh
                // single-op rewrite; never inject the expected repaired hash.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions=vec![i(10,Op::ConstBool(repair))];
                gate.terminator=Terminator::Branch{condition:10,if_true:"repair_read".into(),true_args:vec![99,81,82],
                    if_false:"rollback_exec".into(),false_args:vec![81,82]};
                let h=Param{id:99,ty:Type::Bytes};let t=Param{id:81,ty:Type::Bytes};
                let inp=Param{id:82,ty:Type::Bytes};let feedback=Param{id:2,ty:Type::Bytes};
                bs.extend([
                    Block{id:"repair_read".into(),params:vec![h.clone(),t.clone(),inp.clone()],
                        instructions:vec![i(10,literal(b"/self/versions/")),i(11,Op::Concat(10,99))],
                        terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![11],next:"repair_rewrite".into(),next_args:vec![81,82]}},
                    Block{id:"repair_rewrite".into(),params:vec![t.clone(),inp.clone(),feedback.clone()],instructions:vec![
                        i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(14,Op::Slice(2,10,12)),
                        i(15,literal(b"entry")),i(16,Op::ConstU32(5)),
                        i(17,literal(&serde_json::to_vec(&Op::Slice(2,3,4)).unwrap())),
                        i(18,Op::RewriteOp(14,15,16,17)),i(19,literal(b"OCEE-PROGRAM-V1\0")),
                        i(20,Op::Concat(19,18)),i(21,Op::Sha256(20)),i(99,Op::HexEncode(21)),
                        i(22,literal(b"/self/versions/")),i(23,Op::Concat(22,99)),i(24,Op::ConstU32(u32::MAX))],
                        terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,18,24],next:"repair_written".into(),next_args:vec![99,81,82]}},
                    Block{id:"repair_written".into(),params:vec![h.clone(),t.clone(),inp.clone(),feedback],instructions:ok(),
                        terminator:branch("repair_exec",vec![99,81,82])},
                    Block{id:"repair_exec".into(),params:vec![h,t,inp],instructions:vec![],
                        terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![99,82],next:"rollback_exec_ok".into(),next_args:vec![99,81,82]}}
                ]);
            }
            if structural{
                // Read the canonical graph actually returned by ReadBinary.
                // Narrow template: main/first block/first instruction is the
                // digest producer, one-digit register IDs, fixed Slice shape.
                // Construct the serialized operand from the observed id.
                let b=bs.iter_mut().find(|b|b.id=="repair_rewrite").unwrap();
                let pos=b.instructions.iter().position(|i|i.id==17).unwrap();
                b.instructions.splice(pos..pos+1,[
                    i(30,literal(b"functions")),i(31,Op::JsonFieldJson(14,30)),
                    i(32,Op::ConstU32(0)),i(33,Op::JsonIndex(31,32)),
                    i(34,literal(b"blocks")),i(35,Op::JsonFieldJson(33,34)),
                    i(36,Op::JsonIndex(35,32)),i(37,literal(b"instructions")),
                    i(38,Op::JsonFieldJson(36,37)),i(39,Op::JsonIndex(38,32)),
                    i(40,literal(b"id")),i(41,Op::JsonFieldU32(39,40)),
                    i(42,Op::ConstU32(48)),i(43,Op::Add(41,42)),
                    i(44,Op::PackByte(43)),i(45,literal(b"{\"Slice\":[")),
                    i(46,literal(b",3,4]}")),i(47,Op::Concat(45,44)),i(17,Op::Concat(47,46))
                ]);
            }
            if finance_matrix{
                // The reference digest has already been computed by the
                // ordinary verifier. Reuse it as actual production output.
                // Mode3 pays one real receipt before attempting a repair on
                // the next real offer; mode4 never repairs, testing the
                // dependency on this redundant tool in the fixture.
                if deferred||reference_only{
                    let v=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                    if let Terminator::Branch{if_false,false_args,..}=&mut v.terminator{
                        *if_false=if deferred{"finance_emit".into()}else if direct{"direct_emit".into()}else{"reuse_second_emit".into()};
                        *false_args=vec![99,81,82,14];
                    }else{panic!("expected mismatch branch");}
                }
                if direct{
                    // A verified mismatch triggers a bounded direct-output
                    // path. No future use of the defective tool, no repair.
                    let mut emit=bs.iter().find(|b|b.id=="reuse_second_emit").unwrap().clone();
                    emit.id="direct_emit".into();
                    if let Terminator::Yield{next,..}=&mut emit.terminator{*next="direct_written".into();}else{panic!("emit");}
                    let mut read=bs.iter().find(|b|b.id=="reuse_read_second").unwrap().clone();
                    read.id="direct_read".into();
                    if let Terminator::Yield{next,..}=&mut read.terminator{*next="direct_input".into();}else{panic!("read");}
                    let mut input=bs.iter().find(|b|b.id=="reuse_second_input").unwrap().clone();
                    input.id="direct_input".into();
                    input.instructions.push(i(83,Op::Sha256(82)));
                    input.terminator=Terminator::Jump{target:"direct_emit".into(),args:vec![99,81,82,83]};
                    bs.extend([emit,read,input,
                        Block{id:"direct_written".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:ok(),terminator:branch("direct_credit",vec![99,2])},
                        Block{id:"direct_credit".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                                i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                            terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                                if_false:"direct_header".into(),false_args:vec![99]}},
                        Block{id:"direct_header".into(),params:vec![Param{id:99,ty:Type::Bytes}],instructions:vec![],
                            terminator:Terminator::RepeatBounded{limit:21,body:"direct_read".into(),body_args:vec![99,99],
                                done:"reuse_done".into(),done_args:vec![]}}
                    ]);
                }
                if deferred{
                    let mut emit=bs.iter().find(|b|b.id=="reuse_second_emit").unwrap().clone();
                    emit.id="finance_emit".into();
                    if let Terminator::Yield{next,..}=&mut emit.terminator{*next="finance_written".into();}else{panic!("emit");}
                    let mut read=bs.iter().find(|b|b.id=="reuse_read_second").unwrap().clone();
                    read.id="finance_read".into();
                    if let Terminator::Yield{next,..}=&mut read.terminator{*next="finance_input".into();}else{panic!("read");}
                    let mut input=bs.iter().find(|b|b.id=="reuse_second_input").unwrap().clone();
                    input.id="finance_input".into();
                    input.terminator=Terminator::Jump{target:"repair_read".into(),args:vec![99,81,82]};
                    let header=bs.iter_mut().find(|b|b.id=="reuse_header").unwrap();
                    if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=21;}else{panic!("reuse bound");}
                    bs.extend([emit,read,input,
                        Block{id:"finance_written".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:ok(),terminator:branch("finance_credit",vec![99,2])},
                        Block{id:"finance_credit".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                                i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                            terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                                if_false:"finance_read".into(),false_args:vec![99,99]}}
                    ]);
                }
            }
            if failover_matrix&&mode==2{
                // The decision is made inside the controller from actual EXEC
                // feedback. Preserve the failing candidate hash across the probe.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions.clear();
                gate.terminator=Terminator::Jump{target:"failover_probe".into(),args:vec![99,81,82]};
                let candidate=Param{id:99,ty:Type::Bytes};let previous=Param{id:98,ty:Type::Bytes};
                let target=Param{id:81,ty:Type::Bytes};let input=Param{id:82,ty:Type::Bytes};
                let reply=Param{id:2,ty:Type::Bytes};
                bs.extend([
                    Block{id:"failover_probe".into(),params:vec![candidate.clone(),target.clone(),input.clone()],
                        instructions:vec![i(98,literal(old_hash.as_bytes()))],
                        terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![98,82],next:"failover_reply".into(),
                            next_args:vec![99,98,81,82]}},
                    Block{id:"failover_reply".into(),params:vec![candidate.clone(),previous,target.clone(),input.clone(),reply.clone()],
                        instructions:ok(),
                        terminator:Terminator::Branch{condition:13,if_true:"rollback_verify".into(),true_args:vec![98,81,82,2],
                            if_false:"failover_missing".into(),false_args:vec![99,81,82,2]}},
                    Block{id:"failover_missing".into(),params:vec![candidate,target,input,reply],instructions:vec![
                        i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"NotFound")),i(13,Op::EqBytes(11,12))],
                        terminator:branch("repair_read",vec![99,81,82])}
                ]);
            }
            if reserve_matrix{
                // All three policies pay for the identical status observation.
                // Mode0 always rollback; mode1 always repair; mode2 uses
                // a frozen conservative reserve threshold, not future income.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions=vec![i(10,literal(b"/sys/resource-status"))];
                gate.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],
                    next:"recovery_reserve_reply".into(),next_args:vec![99,81,82]};
                let ctx=vec![Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes}];
                let mut reply=ctx.clone();reply.push(Param{id:2,ty:Type::Bytes});
                bs.extend([
                    Block{id:"recovery_reserve_reply".into(),params:reply.clone(),instructions:ok(),
                        terminator:branch("recovery_reserve_decide",vec![99,81,82,2])},
                    Block{id:"recovery_reserve_decide".into(),params:reply,instructions:vec![
                        i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                        i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                        i(14,Op::ConstU32(REPAIR_GATE)),i(15,Op::Div(13,14)),
                        i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16)),i(18,Op::ConstU32(mode)),
                        i(19,Op::EqU32(18,16)),i(20,Op::ConstU32(1)),i(21,Op::EqU32(18,20))],
                        terminator:Terminator::Branch{condition:19,if_true:"rollback_exec".into(),true_args:vec![81,82],
                            if_false:"recovery_reserve_policy".into(),false_args:vec![99,81,82,17,21]}},
                    Block{id:"recovery_reserve_policy".into(),params:vec![ctx[0].clone(),ctx[1].clone(),ctx[2].clone(),
                        Param{id:17,ty:Type::Bool},Param{id:21,ty:Type::Bool}],instructions:vec![],
                        terminator:Terminator::Branch{condition:21,if_true:"repair_read".into(),true_args:vec![99,81,82],
                            if_false:"recovery_reserve_threshold".into(),false_args:vec![99,81,82,17]}},
                    Block{id:"recovery_reserve_threshold".into(),params:vec![ctx[0].clone(),ctx[1].clone(),ctx[2].clone(),
                        Param{id:17,ty:Type::Bool}],instructions:vec![],
                        terminator:Terminator::Branch{condition:17,if_true:"rollback_exec".into(),true_args:vec![81,82],
                            if_false:"repair_read".into(),false_args:vec![99,81,82]}}
                ]);
            }
            if selective_matrix{
                // The original first candidate verification and rollback_verify
                // are untouched. Only subsequent reuse of the known old tool
                // may bypass the duplicate reference. Both arms pay the same
                // hash-comparison and branching overhead.
                let b=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                let mut check=b.clone();check.id="reuse_reference_check".into();
                check.params=vec![Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},
                    Param{id:82,ty:Type::Bytes},Param{id:83,ty:Type::Bytes}];
                check.instructions.retain(|i|matches!(i.id,14|13));
                // Existing verification success forwards both copies of the
                // program hash; preserve that bridge interface.
                check.terminator=Terminator::Branch{condition:13,if_true:"reuse_second_emit".into(),
                    true_args:vec![99,81,82,83],if_false:"rollback_gate".into(),false_args:vec![99,81,82]};
                b.instructions.retain(|i|!matches!(i.id,14|13));
                b.instructions.extend([i(20,literal(old_hash.as_bytes())),i(21,Op::EqBytes(99,20)),
                    i(22,Op::ConstBool(skip_old_verification))]);
                b.terminator=Terminator::Branch{condition:21,if_true:"reuse_known_old_gate".into(),true_args:vec![99,81,82,83,22],
                    if_false:"reuse_reference_check".into(),false_args:vec![99,81,82,83]};
                bs.extend([check,Block{id:"reuse_known_old_gate".into(),params:vec![
                    Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes},
                    Param{id:83,ty:Type::Bytes},Param{id:22,ty:Type::Bool}],instructions:vec![],
                    terminator:Terminator::Branch{condition:22,if_true:"reuse_second_emit".into(),true_args:vec![99,81,82,83],
                        if_false:"reuse_reference_check".into(),false_args:vec![99,81,82,83]}}]);
            }
            p.validate().expect("paid rollback graph");
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{first}else{300})
            }).collect::<Vec<_>>();
            let endowment=first+6900;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut first_mismatch=None;let mut rollback_at=None;let mut fallback_execs=0usize;let mut wrong_writes=0usize;
            let mut repair_reads=0usize;let mut repair_written=false;let mut gate_balance=None;
            let mut moved_at=None;let mut unavailable_at=None;let mut pre_repair_paid=0usize;
            const QUARANTINE:&str="/self/research-isolated-old-version";
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                // External causal availability intervention, identical in replay.
                // Preserve owned bytes, charged space, funds and active root.
                if isolate_old&&paid==2&&moved_at.is_none(){
                    for world in [&mut w,&mut replay]{
                        let before=world.state.nodes[&NodeId::A].gas_available;
                        let space=world.state.organisms[&ORGANISM_ID].storage_used;
                        let payer=world.state.transform_escrow.as_ref().unwrap().remaining_a;
                        assert_eq!(world.state.objects[REG].bytes,new_hash.as_bytes());
                        let obj=world.state.objects.remove(&old_key).expect("retained old tool");
                        assert_eq!(obj.bytes,old.canonical_bytes());assert_eq!(obj.owner,ORGANISM_ID);
                        assert!(world.state.objects.insert(QUARANTINE.into(),obj).is_none());
                        world.state.version_ref_index=None;
                        assert_eq!(world.state.nodes[&NodeId::A].gas_available,before);
                        assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                        assert_eq!(world.state.transform_escrow.as_ref().unwrap().remaining_a,payer);
                    }
                    moved_at=Some(k);assert_eq!(w.snapshot_json(),replay.snapshot_json());
                }
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                if loss_matrix&&r.code==Code::NotFound{
                    assert!(isolate_old&&!repair&&first_mismatch.is_some());
                    assert!(matches!(action,Some(Action::Exec{program_hash,..}) if program_hash==&old_hash));
                    assert_eq!(r.a_credited,0);assert!(unavailable_at.is_none());unavailable_at=Some(k);
                    if failover_matrix&&mode==2{repair=true;}
                    continue;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Read{key,..}) if reserve_matrix&&key=="/sys/resource-status"=>{
                        assert!(faulty&&paid==2&&first_mismatch.is_some());assert!(gate_balance.is_none());
                        let payload:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=payload["a_available"].as_u64().unwrap();
                        assert_eq!(observed,earned);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        gate_balance=Some(observed);
                        repair=mode==1||(mode==2&&observed>=u64::from(REPAIR_GATE));
                    },
                    Some(Action::Read{key,..}) if repair&&faulty&&key==&new_key=>{
                        assert_eq!(paid,repair_slot);assert!(first_mismatch.is_some());assert_eq!(repair_reads,0);
                        assert_eq!(r.payload,new.canonical_bytes());repair_reads+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if repair&&faulty&&key==&repaired_key=>{
                        assert_eq!(paid,repair_slot);assert_eq!(repair_reads,1);assert!(!repair_written);
                        assert_eq!(bytes,&repaired.canonical_bytes());assert_eq!(*expected_version,None);repair_written=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        if !adopted{
                            assert!(revise&&installed&&execs==1);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                        }else{
                            assert!(faulty&&recovery&&first_mismatch.is_some()&&fallback_execs==1&&paid==repair_slot);
                            assert_eq!(bytes,if repair{repaired_hash.as_bytes()}else{old_hash.as_bytes()});
                            if repair{assert!(repair_written);}
                            assert_eq!(*expected_version,Some(1));assert!(rollback_at.is_none());rollback_at=Some(k);
                        }
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);
                        let fallback=program_hash==&old_hash||(repair&&faulty&&program_hash==&repaired_hash);
                        if repair&&fallback{assert_eq!(program_hash,&repaired_hash);assert!(repair_written);}
                        if fallback{
                            assert!(faulty&&recovery&&first_mismatch.is_some());
                            if rollback_at.is_none(){assert_eq!(paid,repair_slot);assert_eq!(fallback_execs,0);}
                            fallback_execs+=1;
                        }else{assert_eq!(program_hash,&new_hash);assert!(rollback_at.is_none());}
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        let truth=Sha256::digest(input).to_vec();
                        let actual=if faulty&&(!fallback||(structural_matrix&&repair&&!repair_valid)){stale.clone()}else{truth.clone()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(actual.clone()));
                        if actual!=truth&&first_mismatch.is_none(){first_mismatch=Some(k);assert_eq!(paid,2);}
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));
                        if bytes!=&expected{wrong_writes+=1;}
                        assert_eq!(bytes,&expected);assert_eq!(r.a_credited,*price);
                        if paid==0{assert_eq!(k,31);}
                        if finance_matrix&&paid>=2&&rollback_at.is_none(){pre_repair_paid+=1;}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,first);
            assert!(installed&&adopted);assert_eq!(registry_reads,1);
            assert_eq!(wrong_writes,0);
            if reserve_matrix{assert_eq!(gate_balance.is_some(),faulty);}
            if faulty{
                assert!(first_mismatch.is_some());
                if !recovery{
                    assert_eq!(paid,2);assert!(!gas_stop);assert!(rollback_at.is_none());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                }else{
                    // Preserve genuine resource censorship if the fallback is unaffordable.
                    if rollback_at.is_none(){assert!(reference_only||gas_stop||unavailable_at.is_some()||(structural_matrix&&!repair_valid&&repair_written&&fallback_execs==1));}
                    if paid>repair_slot&&!reference_only{assert!(rollback_at.is_some());}
                }
            }else{
                assert_eq!(paid,24);assert!(first_mismatch.is_none());assert!(rollback_at.is_none());
                assert!(!gas_stop);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));
            }
            if isolate_old{
                assert!(moved_at.is_some());assert_eq!(w.state.objects[QUARANTINE].bytes,initial.canonical_bytes());
                assert!(!w.state.objects.contains_key(initial_key));
                if reference_only{
                    assert!(unavailable_at.is_none());assert_eq!(repair_reads,0);assert!(!repair_written);assert!(rollback_at.is_none());
                }else if !repair{
                    assert!(unavailable_at.is_some());assert_eq!(paid,2);assert!(rollback_at.is_none());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                }else if failover_matrix&&mode==2{
                    assert!(unavailable_at.is_some());assert!(repair_reads<=1);
                }else{assert!(unavailable_at.is_none());}
            }else{
                assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
                assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
                assert!(!w.state.objects.contains_key(QUARANTINE));
            }
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if rollback_at.is_some(){if repair{repaired_hash.as_bytes()}else{old_hash.as_bytes()}}else{new_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,if rollback_at.is_some(){2}else{1});
            if structural_matrix&&!repair_valid{
                assert_eq!(paid,2);assert!(rollback_at.is_none());
                if !gas_stop{assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            }
            if finance_matrix{
                if deferred{assert!(pre_repair_paid<=1);if repair_reads>0{assert_eq!(pre_repair_paid,1);}}
                else if reference_only{assert_eq!(pre_repair_paid,paid-2);}
                else{assert_eq!(pre_repair_paid,0);}
            }
            if direct{
                assert_eq!(execs,2);assert_eq!(fallback_execs,0);assert_eq!(repair_reads,0);
                if !gas_stop{assert_eq!(paid,24);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));}
            }
            if repair&&faulty{
                assert_eq!(w.state.objects.contains_key(&repaired_key),repair_written);
                if repair_written{assert_eq!(w.state.objects[&repaired_key].bytes,repaired.canonical_bytes());}
            }
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("{} size={size} first={first} mode={mode} structural={structural} direct={direct} deferred={deferred} reference_only={reference_only} pre_repair_paid={pre_repair_paid} digest_reg={digest_reg} repair_valid={repair_valid} isolate_old={isolate_old} moved_at={moved_at:?} unavailable_at={unavailable_at:?} gate_balance={gate_balance:?} faulty={faulty} recovery={recovery} skip_old_verification={skip_old_verification} repair={repair} repair_reads={repair_reads} repair_written={repair_written} mismatch={first_mismatch:?} wrong_writes={wrong_writes} rollback_at={rollback_at:?} fallback_execs={fallback_execs} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                if direct_matrix{"S29_EARNED_DIRECT_FALLBACK"}else if finance_matrix{"S29_EARNED_REPAIR_FINANCING"}else if structural_matrix{"S29_EARNED_STRUCTURAL_REPAIR"}else if failover_matrix{"S29_EARNED_RECOVERY_FAILOVER"}else if loss_matrix{"S29_EARNED_RECOVERY_VERSION_LOSS"}else if reserve_matrix{"S29_EARNED_RECOVERY_RESERVE"}else if repair_matrix{"S29_EARNED_CANDIDATE_REPAIR"}else if selective_matrix{"S29_EARNED_RECOVERY_VERIFY"}else{"S29_EARNED_ROLLBACK"},raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
        }
        }
        }
    }
