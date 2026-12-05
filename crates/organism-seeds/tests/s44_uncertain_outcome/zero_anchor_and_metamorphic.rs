

/// Public task-law anchor: FOLD32 of four zero words is exactly zero.
/// This is a RESEARCHER-AUTHORED domain constraint, not a newly learned
/// theorem or a world API that leaks the unknown job's true answer.
/// The active root really calls its own installed tool on zero bytes,
/// pays A gas, and accepts only the genuine typed zero response.
fn p2_zero_anchor_witness_root()->Program{
    use ocee_organism_vm::{Block,Instruction,Op,Param,Terminator,Type,WorldCall};
    fn lit(v:&[u8])->Op{
        Op::ConstBytes{hex:v.iter().map(|x|format!("{x:02x}")).collect()}
    }
    fn p(id:u32)->Param{Param{id,ty:Type::Bytes}}
    fn ins(id:u32,op:Op)->Instruction{Instruction{id,op}}
    fn branch(
        cond:u32,yes:&str,ya:Vec<u32>,no:&str,na:Vec<u32>
    )->Terminator{
        Terminator::Branch{
            condition:cond,if_true:yes.into(),true_args:ya,
            if_false:no.into(),false_args:na
        }
    }
    let zero_response=serde_json::to_vec(&Value::U32(0)).unwrap();
    let mut root=p2_metered_disagreement_root();
    let f=&mut root.functions[0];
    let compare=f.blocks.iter_mut().find(|b|b.id=="dual_agreement")
        .expect("two real Exec results must already have been compared");
    compare.terminator=branch(19064,"zero_anchor_registry_read",
        vec![19000],"failed",vec![]);
    f.blocks.extend([
        Block{
            id:"zero_anchor_registry_read".into(),
            params:vec![p(19500)],
            instructions:vec![
                ins(19501,lit(b"/self/work/local-fold-candidate"))
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Read,args:vec![19501],
                next:"zero_anchor_registry_reply".into(),
                next_args:vec![19500]
            }
        },
        Block{
            id:"zero_anchor_registry_reply".into(),
            params:vec![p(19500),p(19510)],
            instructions:vec![
                ins(19511,lit(b"code")),
                ins(19512,Op::JsonFieldString(19510,19511)),
                ins(19513,lit(b"Ok")),
                ins(19514,Op::EqBytes(19512,19513))
            ],
            terminator:branch(19514,"zero_anchor_exec",
                vec![19500,19510],"failed",vec![])
        },
        Block{
            id:"zero_anchor_exec".into(),
            params:vec![p(19500),p(19520)],
            instructions:vec![
                ins(19521,lit(b"payload")),
                ins(19522,Op::JsonFieldBytes(19520,19521)),
                ins(19523,lit(&[0u8;16]))
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Exec,args:vec![19522,19523],
                next:"zero_anchor_status".into(),next_args:vec![19500]
            }
        },
        Block{
            id:"zero_anchor_status".into(),
            params:vec![p(19500),p(19530)],
            instructions:vec![
                ins(19531,lit(b"code")),
                ins(19532,Op::JsonFieldString(19530,19531)),
                ins(19533,lit(b"Ok")),
                ins(19534,Op::EqBytes(19532,19533))
            ],
            terminator:branch(19534,"zero_anchor_value",
                vec![19500,19530],"failed",vec![])
        },
        Block{
            id:"zero_anchor_value".into(),
            params:vec![p(19500),p(19540)],
            instructions:vec![
                ins(19541,lit(b"payload")),
                ins(19542,Op::JsonFieldBytes(19540,19541)),
                ins(19543,lit(&zero_response)),
                ins(19544,Op::EqBytes(19542,19543))
            ],
            terminator:branch(19544,"equal_local_pack",
                vec![19500],"failed",vec![])
        }
    ]);
    // The S45 lineage retains blocks whose edges became unreachable
    // after the researcher changed the P2 handover to two local tools.
    // The VM has a HARD 128-block program limit, so remove ONLY blocks
    // not reachable from the function's original entry. This is a
    // semantics-preserving control-flow projection, not a raised limit.
    // Jump/Yield/Branch/Repeat edges are all visited explicitly.
    let mut reachable=std::collections::BTreeSet::<String>::new();
    let mut pending=vec![f.blocks[0].id.clone()];
    while let Some(id)=pending.pop(){
        if !reachable.insert(id.clone()){continue;}
        let block=f.blocks.iter().find(|candidate|candidate.id==id)
            .expect("every reachable target must exist");
        match &block.terminator{
            Terminator::Return{..}=>(),
            Terminator::Jump{target,..}=>pending.push(target.clone()),
            Terminator::Branch{if_true,if_false,..}=>{
                pending.push(if_true.clone());
                pending.push(if_false.clone());
            },
            Terminator::RepeatBounded{body,done,..} |
            Terminator::RepeatScoped{body,done,..}=>{
                pending.push(body.clone());
                pending.push(done.clone());
            },
            Terminator::Yield{next,..}=>pending.push(next.clone())
        }
    }
    let original_block_count=f.blocks.len();
    f.blocks.retain(|candidate|reachable.contains(&candidate.id));
    assert!(f.blocks.len()<original_block_count,
        "this corrective patch must really prune dead blocks");
    root.validate().expect("typed paid zero-anchor witness root");
    root
}

/// A deliberately adversarial shared fault that defeats a zero anchor:
/// output F(x)+F(x), hence F(0)=0 yet general nonzero results are wrong.
/// Two distinct program graphs receive the same semantic defect.
fn doubled_fold4(mut p:Program)->Program{
    use ocee_organism_vm::{Instruction,Op,Terminator};
    let block=&mut p.functions[0].blocks[0];
    let old=match block.terminator{
        Terminator::Return{value}=>value,
        _=>panic!("pure candidate must return a U32")
    };
    let next=block.instructions.iter().map(|i|i.id).max().unwrap()+1;
    block.instructions.push(Instruction{
        id:next,op:Op::Add(old,old)
    });
    block.terminator=Terminator::Return{value:next};
    p.validate().expect("typed zero-preserving wrong tool");
    p
}

/// Four arms, one active root: an honest success, detected common +1,
/// zero-preserving shared x2 failure, and the earlier disagreement guard.
/// The only expected answer in the ROOT is the public zero-input law.
/// In particular, no true job answer crosses from host into the VM.
#[test]
#[ignore = "four real paid native zero-anchor trajectories"]
fn p2_zero_anchor_witness_native(){
    let arm=std::env::var("OCEE_P2_ZERO_ANCHOR_ARM").expect("matrix arm");
    assert!(["VALID","COMMON_PLUS_ONE","COMMON_DOUBLE","DISAGREE"]
        .contains(&arm.as_str()));
    let first_good=local_fold4_vm_program();
    let second_good=alternate_fold4_vm_program();
    let first_plus=corrupted_fold4_ok();
    let second_plus=alternate_corrupted_fold4();
    let first_double=doubled_fold4(local_fold4_vm_program());
    let second_double=doubled_fold4(alternate_fold4_vm_program());
    let (primary,secondary)=match arm.as_str(){
        "VALID"=>(&first_good,&second_good),
        "COMMON_PLUS_ONE"=>(&first_plus,&second_plus),
        "COMMON_DOUBLE"=>(&first_double,&second_double),
        "DISAGREE"=>(&first_good,&second_plus),
        _=>unreachable!()
    };
    let primary_hash=primary.content_hash().unwrap();
    let secondary_hash=secondary.content_hash().unwrap();
    assert_ne!(primary_hash,secondary_hash);
    let root=p2_zero_anchor_witness_root();
    let root_hash=root.content_hash().unwrap();
    let mut w=boot_with_protocol_seed_budget(
        8,2027,12_000,s45_p2_scoped_result_wait(),root);
    for tool in [primary,secondary]{
        let hash=tool.content_hash().unwrap();
        let install=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,
            key:format!("/self/versions/{hash}"),
            expected_version:None,bytes:tool.canonical_bytes()
        }));
        assert_eq!(install.code,Code::Ok);
    }
    for (key,value) in [
        ("/self/work/local-fold-candidate",&primary_hash),
        ("/self/work/local-fold-verifier",&secondary_hash)
    ]{
        let write=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:key.into(),expected_version:None,
            bytes:value.as_bytes().to_vec()
        }));
        assert_eq!(write.code,Code::Ok);
    }
    let genesis=w.audit.iter().map(|a|
        a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
    assert_eq!(genesis+w.state.nodes[&NodeId::A].gas_available,12_000);
    let init_hash=w.state_hash();
    assert_eq!(init_hash,World::from_snapshot(&w.snapshot_json())
        .unwrap().state_hash());
    let mut invalid=0usize;
    let mut gas_denied=0usize;
    for _ in 0..14_000{
        let action=w.tick_autonomous(ORGANISM_ID);
        if action.code==Code::Gas{gas_denied+=1;}
        if matches!(action.code,Code::InvalidCode|Code::Denied){
            invalid+=1;
        }
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let host=&w.state.organisms[&ORGANISM_ID];
    let finished=host.vm_continuation.as_ref()
        .is_some_and(|c|c.finished);
    let claimed=finished&&host.last_return==Some(Value::U32(1));
    let raw=&w.state.objects.get(REMOTE_VALUES)
        .expect("actual organism-created operands").bytes;
    assert_eq!(raw.len(),16);
    let inputs=raw.chunks_exact(4).map(|b|
        u32::from_le_bytes(b.try_into().unwrap())).collect::<Vec<_>>();
    let correct=fold32(&inputs).unwrap();
    assert_ne!(correct,0);
    let saved=w.state.objects.get("/self/results/p2-job0/value_le")
        .map(|obj|u32::from_le_bytes(obj.bytes[..4].try_into().unwrap()));
    let mut task_first=Vec::<u32>::new();
    let mut task_second=Vec::<u32>::new();
    let mut anchor_first=Vec::<(Code,Option<u32>,u64)>::new();
    let mut anchor_second=Vec::<(Code,Option<u32>,u64)>::new();
    let mut send_count=0usize;
    for audit in &w.audit{
        match &audit.action{
            Some(Action::Exec{program_hash,input,..})
                if program_hash==&primary_hash ||
                   program_hash==&secondary_hash=>{
                let value=if audit.result.code==Code::Ok{
                    let Value::U32(n)=serde_json::from_slice::<Value>(
                        &audit.result.payload).unwrap() else{
                        panic!("only typed U32 payloads are allowed")
                    };
                    Some(n)
                }else{None};
                let target=program_hash==&primary_hash;
                if input.as_slice()==raw.as_slice(){
                    if let Some(n)=value{
                        if target{task_first.push(n)}
                        else{task_second.push(n)}
                    }
                }else if input.as_slice()==[0u8;16]{
                    if target{
                        anchor_first.push((audit.result.code,value,
                            audit.result.gas_charged));
                    }else{
                        anchor_second.push((audit.result.code,value,
                            audit.result.gas_charged));
                    }
                }else{
                    panic!("any other Exec input violates frozen protocol");
                }
            },
            Some(Action::Send{destination:NodeId::C,..})
                if audit.result.code==Code::Ok=>send_count+=1,
            _=>()
        }
    }
    let a_vm=w.audit.iter().map(|a|a.result.vm_gas_charged).sum::<u64>();
    let a_actions=w.audit.iter().map(|a|a.result.gas_charged).sum::<u64>();
    let b=b_total(&w);
    println!(
        "P2_ZERO_ANCHOR arm={arm} root={root_hash} primary={primary_hash} \\
         secondary={secondary_hash} init_hash={init_hash} \\
         genesis_A={genesis} A_vm={a_vm} A_actions={a_actions} \\
         A_total={} B={b} C_sends={send_count} \\
         first={task_first:?} second={task_second:?} \\
         witness_primary={anchor_first:?} witness_secondary={anchor_second:?} \\
         finished={finished} return={:?} claimed={claimed} \\
         actual_correct={correct} stored={saved:?} \\
         invalid={invalid} gas_denied={gas_denied} step={}",
        a_vm+a_actions,host.last_return,w.state.step
    );
    assert_eq!(invalid,0);
    assert_eq!(b,0);
    assert_eq!(send_count,0);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(finished);
    let correct_result=correct;
    let plus=correct.wrapping_add(1);
    let double=correct.wrapping_mul(2);
    match arm.as_str(){
        "VALID"=>{
            assert_eq!(task_first,vec![correct_result]);
            assert_eq!(task_second,vec![correct_result]);
            assert_eq!(anchor_first.iter().filter(|(c,v,_)|
                *c==Code::Ok&&*v==Some(0)).count(),1);
            assert!(anchor_second.is_empty());
            assert!(claimed);
            assert_eq!(saved,Some(correct_result));
        },
        "COMMON_PLUS_ONE"=>{
            assert_eq!(task_first,vec![plus]);
            assert_eq!(task_second,vec![plus]);
            assert_eq!(anchor_first.iter().filter(|(c,v,_)|
                *c==Code::Ok&&*v==Some(1)).count(),1);
            assert!(!claimed);
            assert_eq!(host.last_return,Some(Value::U32(0)));
            assert_eq!(saved,None);
        },
        "COMMON_DOUBLE"=>{
            assert_ne!(double,correct_result);
            assert_eq!(task_first,vec![double]);
            assert_eq!(task_second,vec![double]);
            assert_eq!(anchor_first.iter().filter(|(c,v,_)|
                *c==Code::Ok&&*v==Some(0)).count(),1);
            assert!(claimed,
                "zero-preserving shared fault must expose a false success");
            assert_eq!(saved,Some(double));
        },
        "DISAGREE"=>{
            assert_eq!(task_first,vec![correct_result]);
            assert_eq!(task_second,vec![plus]);
            assert!(anchor_first.is_empty()&&anchor_second.is_empty(),
                "disagreement must exit before extra witness");
            assert!(!claimed);
            assert_eq!(host.last_return,Some(Value::U32(0)));
            assert_eq!(saved,None);
        },
        _=>unreachable!()
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}


/// Publicly derivable task-local relation:
/// for FOLD32, toggling the lowest bit of word0 changes its contribution
/// by +1 or -1 modulo 2^32. No target answer is supplied to the root.
/// Existing two real Exec calls and the paid zero anchor are prerequisites.
fn p2_task_metamorphic_root()->Program{
    use ocee_organism_vm::{Block,Instruction,Op,Param,Terminator,Type,WorldCall};
    fn lit(v:&[u8])->Op{
        Op::ConstBytes{hex:v.iter().map(|n|format!("{n:02x}")).collect()}
    }
    fn b(id:u32)->Param{Param{id,ty:Type::Bytes}}
    fn u(id:u32)->Param{Param{id,ty:Type::U32}}
    fn i(id:u32,op:Op)->Instruction{Instruction{id,op}}
    fn br(c:u32,t:&str,ta:Vec<u32>,f:&str,fa:Vec<u32>)->Terminator{
        Terminator::Branch{
            condition:c,if_true:t.into(),true_args:ta,
            if_false:f.into(),false_args:fa
        }
    }
    let mut root=p2_zero_anchor_witness_root();
    let f=&mut root.functions[0];
    // Preserve the already-paid registry hash across the original zero
    // witness, rather than looking it up a second time.
    let zexec=f.blocks.iter_mut().find(|x|x.id=="zero_anchor_exec").unwrap();
    zexec.terminator=Terminator::Yield{
        call:WorldCall::Exec,args:vec![19522,19523],
        next:"zero_anchor_status".into(),next_args:vec![19500,19522]
    };
    let zstatus=f.blocks.iter_mut().find(|x|x.id=="zero_anchor_status").unwrap();
    zstatus.params=vec![b(19500),b(19600),b(19530)];
    zstatus.terminator=br(19534,"zero_anchor_value",
        vec![19500,19600,19530],"failed",vec![]);
    let zvalue=f.blocks.iter_mut().find(|x|x.id=="zero_anchor_value").unwrap();
    zvalue.params=vec![b(19500),b(19600),b(19540)];
    zvalue.terminator=br(19544,"meta_input_read",
        vec![19500,19600],"failed",vec![]);
    f.blocks.extend([
        Block{
            id:"meta_input_read".into(),params:vec![b(19610),b(19611)],
            instructions:vec![i(19612,lit(REMOTE_VALUES.as_bytes()))],
            terminator:Terminator::Yield{
                call:WorldCall::Read,args:vec![19612],
                next:"meta_input_status".into(),next_args:vec![19610,19611]
            }
        },
        Block{
            id:"meta_input_status".into(),
            params:vec![b(19620),b(19621),b(19622)],
            instructions:vec![
                i(19623,lit(b"code")),
                i(19624,Op::JsonFieldString(19622,19623)),
                i(19625,lit(b"Ok")),
                i(19626,Op::EqBytes(19624,19625))
            ],
            terminator:br(19626,"meta_prepare",
                vec![19620,19621,19622],"failed",vec![])
        },
        Block{
            id:"meta_prepare".into(),
            params:vec![b(19700),b(19701),b(19702)],
            instructions:vec![
                i(19703,lit(b"payload")),
                i(19704,Op::JsonFieldBytes(19702,19703)),
                i(19705,Op::ConstU32(0)),
                i(19706,Op::ConstU32(1)),
                i(19707,Op::ByteAt(19704,19705)),
                i(19708,Op::Xor(19707,19706)),
                i(19709,Op::ReplaceByte(19704,19705,19708)),
                i(19710,Op::And(19707,19706)),
                i(19711,Op::Add(19710,19710)),
                i(19712,Op::Sub(19706,19711)),
                i(19713,Op::JsonFieldBytes(19700,19703)),
                i(19714,lit(b"U32")),
                i(19715,Op::JsonFieldU32(19713,19714)),
                i(19716,Op::Add(19715,19712))
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Exec,args:vec![19701,19709],
                next:"meta_exec_status".into(),next_args:vec![19700,19716]
            }
        },
        Block{
            id:"meta_exec_status".into(),
            params:vec![b(19800),u(19801),b(19802)],
            instructions:vec![
                i(19803,lit(b"code")),
                i(19804,Op::JsonFieldString(19802,19803)),
                i(19805,lit(b"Ok")),
                i(19806,Op::EqBytes(19804,19805))
            ],
            terminator:br(19806,"meta_compare",
                vec![19800,19801,19802],"failed",vec![])
        },
        Block{
            id:"meta_compare".into(),
            params:vec![b(19810),u(19811),b(19812)],
            instructions:vec![
                i(19813,lit(b"payload")),
                i(19814,Op::JsonFieldBytes(19812,19813)),
                i(19815,lit(b"U32")),
                i(19816,Op::JsonFieldU32(19814,19815)),
                i(19817,Op::EqU32(19816,19811))
            ],
            terminator:br(19817,"equal_local_pack",vec![19810],
                "failed",vec![])
        }
    ]);
    // Preserve strict VM hard limits; all new blocks are reached only
    // after actual dual Exec and zero witness succeed.

    // The native first run #45099227328 rejected the inherited root at
    // MAX_BLOCKS=128 before any world task. Reduce only same-edge parser
    // blocks, keeping all FOUR world calls and the public ±1 relation.
    // A missing/non-Ok feedback without the expected typed payload
    // traps before any success artifact and is NOT accepted as Ok.
    let registry=f.blocks.iter_mut().find(|x|
        x.id=="zero_anchor_registry_reply").unwrap();
    registry.instructions=vec![
        i(19901,lit(b"payload")),
        i(19902,Op::JsonFieldBytes(19510,19901)),
        i(19903,lit(&[0u8;16]))
    ];
    registry.terminator=Terminator::Yield{
        call:WorldCall::Exec,args:vec![19902,19903],
        next:"zero_anchor_status".into(),next_args:vec![19500,19902]
    };
    f.blocks.retain(|x|x.id!="zero_anchor_exec");
    let zstatus=f.blocks.iter_mut().find(|x|
        x.id=="zero_anchor_status").unwrap();
    let zero_expected=serde_json::to_vec(&Value::U32(0)).unwrap();
    zstatus.instructions=vec![
        i(19904,lit(b"payload")),
        i(19905,Op::JsonFieldBytes(19530,19904)),
        i(19906,lit(&zero_expected)),
        i(19907,Op::EqBytes(19905,19906))
    ];
    zstatus.terminator=br(19907,"meta_input_read",
        vec![19500,19600],"failed",vec![]);
    f.blocks.retain(|x|x.id!="zero_anchor_value");
    let input_status=f.blocks.iter_mut().find(|x|
        x.id=="meta_input_status").unwrap();
    input_status.instructions=vec![
        i(19703,lit(b"payload")),
        i(19704,Op::JsonFieldBytes(19622,19703)),
        i(19705,Op::ConstU32(0)),
        i(19706,Op::ConstU32(1)),
        i(19707,Op::ByteAt(19704,19705)),
        i(19708,Op::Xor(19707,19706)),
        i(19709,Op::ReplaceByte(19704,19705,19708)),
        i(19710,Op::And(19707,19706)),
        i(19711,Op::Add(19710,19710)),
        i(19712,Op::Sub(19706,19711)),
        i(19713,Op::JsonFieldBytes(19620,19703)),
        i(19714,lit(b"U32")),
        i(19715,Op::JsonFieldU32(19713,19714)),
        i(19716,Op::Add(19715,19712))
    ];
    input_status.terminator=Terminator::Yield{
        call:WorldCall::Exec,args:vec![19621,19709],
        next:"meta_exec_status".into(),next_args:vec![19620,19716]
    };
    f.blocks.retain(|x|x.id!="meta_prepare");
    let morph_response=f.blocks.iter_mut().find(|x|
        x.id=="meta_exec_status").unwrap();
    morph_response.instructions=vec![
        i(19813,lit(b"payload")),
        i(19814,Op::JsonFieldBytes(19802,19813)),
        i(19815,lit(b"U32")),
        i(19816,Op::JsonFieldU32(19814,19815)),
        i(19817,Op::EqU32(19816,19801))
    ];
    morph_response.terminator=br(19817,
        "equal_local_pack",vec![19800],"failed",vec![]);
    f.blocks.retain(|x|x.id!="meta_compare");
    // The new root still has the same 128-block hard limit and
    // must have an entirely valid statically typed graph.

    // Native forensic Run #45099701115 established paid P1 Write at
    // step27 returned Code::Gas with only the initial 12k A budget.
    // Shorten identifiers of ONLY researcher-added P2 witness blocks
    // to pay for fewer program bytes during genesis. Every Jump/Branch/
    // Repeat/Yield edge is changed bijectively with its block ID;
    // neither actual computation nor task nor VM gas policy changes.
    // No stored continuation is carried across branches of this test.
    let short_names=[
        ("zero_anchor_registry_read","zr"),
        ("zero_anchor_registry_reply","zq"),
        ("zero_anchor_status","zs"),
        ("meta_input_read","mr"),
        ("meta_input_status","mi"),
        ("meta_exec_status","me"),
        ("dual_secondary_key_read","dr"),
        ("dual_secondary_key_reply","dq"),
        ("dual_secondary_input_read","di"),
        ("dual_secondary_input_reply","dj"),
        ("dual_secondary_exec","de"),
        ("dual_secondary_reply","df"),
        ("dual_agreement","dg")
    ];
    let compact=|name:&mut String|{
        for (old,new) in short_names{
            if name==old{*name=new.into();break;}
        }
    };
    for block in &mut f.blocks{
        compact(&mut block.id);
        match &mut block.terminator{
            Terminator::Return{..}=>(),
            Terminator::Jump{target,..}=>compact(target),
            Terminator::Branch{if_true,if_false,..}=>{
                compact(if_true);
                compact(if_false);
            },
            Terminator::RepeatBounded{body,done,..}|
            Terminator::RepeatScoped{body,done,..}=>{
                compact(body);
                compact(done);
            },
            Terminator::Yield{next,..}=>compact(next)
        }
    }

    println!("P2_METAMORPHIC_GRAPH_BLOCKS total={}",f.blocks.len());
    root.validate().expect("typed bounded active metamorphic root");
    root
}

/// A zero-preserving common bug that is also invariant to toggling byte0:
/// FOLD32(input) + sum(input[1..15]). The sum is zero for all-zero inputs,
/// and unchanged by the exact metamorphic mutation, but nonzero on the
/// frozen real task input. Two independently coded implementations carry
/// the same semantic defect.
fn invariant_byte_tail_fault(mut p:Program)->Program{
    use ocee_organism_vm::{Instruction,Op,Terminator};
    let block=&mut p.functions[0].blocks[0];
    let correct_reg=match block.terminator{
        Terminator::Return{value}=>value,
        _=>panic!("pure FOLD32 must return U32")
    };
    let mut id=block.instructions.iter().map(|i|i.id).max().unwrap()+1;
    let mut acc=id;
    block.instructions.push(Instruction{id,op:Op::ConstU32(0)});
    id+=1;
    for index in 1u32..16{
        let idx=id;
        block.instructions.push(Instruction{
            id:idx,op:Op::ConstU32(index)
        });
        id+=1;
        let byte=id;
        block.instructions.push(Instruction{
            id:byte,op:Op::ByteAt(0,idx)
        });
        id+=1;
        acc=id;
        let old=id-3;
        // At the first iteration the previous accumulator is the zero
        // literal immediately before this three-instruction suffix.
        block.instructions.push(Instruction{
            id:acc,op:Op::Add(old,byte)
        });
        id+=1;
    }
    block.instructions.push(Instruction{
        id,op:Op::Add(correct_reg,acc)
    });
    block.terminator=Terminator::Return{value:id};
    p.validate().expect("zero-preserving context-dependent wrong tool");
    p
}

/// Actual paid metamorphic Exec on ACTIVE organism-created task bytes.
/// Both root and all world-visible bytes are identical across four arms
/// except researcher-installed legitimate programs and paid registry.
#[test]
#[ignore = "four charged task-metamorphic native world trajectories"]
fn p2_task_metamorphic_native(){
    let arm=std::env::var("OCEE_P2_META_ARM").expect("matrix arm");
    assert!(["VALID","COMMON_DOUBLE","COMMON_PLUS_ONE","INVARIANT_FAULT"]
        .contains(&arm.as_str()));
    let a_good=local_fold4_vm_program();
    let b_good=alternate_fold4_vm_program();
    let a_plus=corrupted_fold4_ok();
    let b_plus=alternate_corrupted_fold4();
    let a_double=doubled_fold4(local_fold4_vm_program());
    let b_double=doubled_fold4(alternate_fold4_vm_program());
    let a_invariant=invariant_byte_tail_fault(local_fold4_vm_program());
    let b_invariant=invariant_byte_tail_fault(alternate_fold4_vm_program());
    let (primary,verifier)=match arm.as_str(){
        "VALID"=>(&a_good,&b_good),
        "COMMON_DOUBLE"=>(&a_double,&b_double),
        "COMMON_PLUS_ONE"=>(&a_plus,&b_plus),
        "INVARIANT_FAULT"=>(&a_invariant,&b_invariant),
        _=>unreachable!()
    };
    let primary_hash=primary.content_hash().unwrap();
    let verifier_hash=verifier.content_hash().unwrap();
    assert_ne!(primary_hash,verifier_hash);
    let root=p2_task_metamorphic_root();
    let root_hash=root.content_hash().unwrap();
    let mut w=boot_with_protocol_seed_budget(
        8,2027,12_000,s45_p2_scoped_result_wait(),root
    );
    for prog in [primary,verifier]{
        let hash=prog.content_hash().unwrap();
        let response=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),
            bytes:prog.canonical_bytes(),expected_version:None
        }));
        assert_eq!(response.code,Code::Ok,
            "researcher-installed executable must pay its A cost");
    }
    for (key,value) in [
        ("/self/work/local-fold-candidate",&primary_hash),
        ("/self/work/local-fold-verifier",&verifier_hash)
    ]{
        let response=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:key.into(),
            bytes:value.as_bytes().to_vec(),expected_version:None
        }));
        assert_eq!(response.code,Code::Ok);
    }
    let genesis=w.audit.iter().map(|r|
        r.result.gas_charged+r.result.vm_gas_charged).sum::<u64>();
    assert_eq!(genesis+w.state.nodes[&NodeId::A].gas_available,12_000);
    let prehash=w.state_hash();
    assert_eq!(prehash,
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
    let mut gas_denied=0usize;
    let mut invalid=0usize;
    for _ in 0..14_000{
        let response=w.tick_autonomous(ORGANISM_ID);
        if response.code==Code::Gas{gas_denied+=1;}
        if matches!(response.code,Code::Denied|Code::InvalidCode){invalid+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let organism=&w.state.organisms[&ORGANISM_ID];
    let finished=organism.vm_continuation.as_ref()
        .is_some_and(|c|c.finished);
    let last=organism.last_return.clone();
    let claimed=finished&&last==Some(Value::U32(1));
    if !w.state.objects.contains_key(REMOTE_VALUES){
        println!(
            "P2_META_EARLY_FAILURE arm={arm} finished={finished} \\
             last={last:?} step={} genesis_A={genesis} \\
             gas_denied={gas_denied} invalid={invalid} \\
             audit_count={} restarts={:?} continuation={:?}",
            w.state.step,w.audit.len(),w.state.guarded_restarts,
            w.state.organisms[&ORGANISM_ID].vm_continuation
                .as_ref().map(|c|(&c.block,&c.loop_counters)));
        for rec in w.audit.iter().rev().filter(|x|x.action.is_some()).take(30){
            println!(
                "P2_META_EARLY_AUDIT step={} code={:?} vm_gas={} A_gas={} action={:?}",
                rec.step,rec.result.code,rec.result.vm_gas_charged,
                rec.result.gas_charged,rec.action);
        }
        panic!("root did not produce P2 input; preserve genuine native failure");
    }
    let raw=&w.state.objects[REMOTE_VALUES].bytes;
    assert_eq!(raw.len(),16);
    let mut transformed=raw.clone();
    transformed[0]^=1;
    let old0=raw[0];
    let delta=if old0&1==0{1u32}else{u32::MAX};
    let values=raw.chunks_exact(4).map(|x|
        u32::from_le_bytes(x.try_into().unwrap())).collect::<Vec<_>>();
    let correct=fold32(&values).unwrap();
    let mut new_values=values.clone();
    new_values[0]^=1;
    let transformed_true=fold32(&new_values).unwrap();
    assert_eq!(transformed_true,correct.wrapping_add(delta));
    let tail_bias=raw.iter().skip(1).map(|v|u32::from(*v)).sum::<u32>();
    assert!(tail_bias>0,"frozen adversarial invariant fault must be observable");
    let saved=w.state.objects.get("/self/results/p2-job0/value_le")
        .map(|x|{
            assert_eq!(x.bytes.len(),4);
            u32::from_le_bytes(x.bytes[..4].try_into().unwrap())
        });
    let mut primary_task=Vec::<(Code,Option<u32>)>::new();
    let mut verifier_task=Vec::<(Code,Option<u32>)>::new();
    let mut anchor=Vec::<(Code,Option<u32>,u64)>::new();
    let mut morph=Vec::<(Code,Option<u32>,u64)>::new();
    let mut sends=0usize;
    for event in &w.audit{
        match &event.action{
            Some(Action::Exec{program_hash,input,..})
                if program_hash==&primary_hash ||
                    program_hash==&verifier_hash=>{
                let output=if event.result.code==Code::Ok{
                    let Value::U32(value)=serde_json::from_slice::<Value>(
                        &event.result.payload).unwrap() else{
                        panic!("all candidate results must be genuine typed U32")
                    };
                    Some(value)
                }else{None};
                if input.as_slice()==raw.as_slice(){
                    if program_hash==&primary_hash{
                        primary_task.push((event.result.code,output));
                    }else{
                        verifier_task.push((event.result.code,output));
                    }
                }else if input.as_slice()==[0u8;16]{
                    assert_eq!(program_hash,&primary_hash);
                    anchor.push((event.result.code,output,
                        event.result.gas_charged));
                }else if input.as_slice()==transformed.as_slice(){
                    assert_eq!(program_hash,&primary_hash);
                    morph.push((event.result.code,output,
                        event.result.gas_charged));
                }else{
                    panic!("world Exec must use only real, zero or flipped input")
                }
            },
            Some(Action::Send{destination:NodeId::C,..})
                if event.result.code==Code::Ok=>sends+=1,
            _=>()
        }
    }
    let total_vm=w.audit.iter().map(|r|r.result.vm_gas_charged).sum::<u64>();
    let total_actions=w.audit.iter().map(|r|r.result.gas_charged).sum::<u64>();
    let b=b_total(&w);
    println!(
        "P2_METAMORPHIC arm={arm} root={root_hash} \\
         primary={primary_hash} verifier={verifier_hash} prehash={prehash} \\
         genesis_A={genesis} A_vm={total_vm} A_actions={total_actions} \\
         A_total={} B={b} C_SEND={sends} old_bit={} delta={delta} \\
         first={primary_task:?} second={verifier_task:?} \\
         zero={anchor:?} morph={morph:?} expected={correct} \\
         expected_morph={transformed_true} tail_bias={tail_bias} \\
         returned={last:?} finished={finished} claimed={claimed} \\
         saved={saved:?} gas_refused={gas_denied} invalid={invalid} step={}",
        total_vm+total_actions,old0&1,w.state.step
    );
    assert_eq!(invalid,0);
    assert_eq!(b,0);
    assert_eq!(sends,0);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(finished);
    let result_primary=match arm.as_str(){
        "VALID"=>correct,
        "COMMON_DOUBLE"=>correct.wrapping_mul(2),
        "COMMON_PLUS_ONE"=>correct.wrapping_add(1),
        "INVARIANT_FAULT"=>correct.wrapping_add(tail_bias),
        _=>unreachable!()
    };
    assert_eq!(primary_task.iter().filter(|(c,v)|
        *c==Code::Ok&&*v==Some(result_primary)).count(),1);
    assert_eq!(verifier_task.iter().filter(|(c,v)|
        *c==Code::Ok&&*v==Some(result_primary)).count(),1);
    if arm=="COMMON_PLUS_ONE"{
        assert_eq!(anchor.iter().filter(|(c,v,_)|
            *c==Code::Ok&&*v==Some(1)).count(),1);
        assert!(morph.is_empty(),"zero failure must skip metamorphic work");
        assert!(!claimed&&saved.is_none()&&last==Some(Value::U32(0)));
    }else{
        assert_eq!(anchor.iter().filter(|(c,v,_)|
            *c==Code::Ok&&*v==Some(0)).count(),1);
        let expected_morphed=match arm.as_str(){
            "VALID"=>transformed_true,
            "COMMON_DOUBLE"=>transformed_true.wrapping_mul(2),
            "INVARIANT_FAULT"=>transformed_true.wrapping_add(tail_bias),
            _=>unreachable!()
        };
        assert_eq!(morph.iter().filter(|(c,v,_)|
            *c==Code::Ok&&*v==Some(expected_morphed)).count(),1,
            "metamorphic proof must be a genuine paid Exec");
        match arm.as_str(){
            "VALID"=>{
                assert!(claimed&&saved==Some(correct));
            },
            "COMMON_DOUBLE"=>{
                assert!(!claimed&&saved.is_none()&&last==Some(Value::U32(0)));
            },
            "INVARIANT_FAULT"=>{
                assert!(claimed && saved==Some(result_primary));
                assert_ne!(saved,Some(correct),
                    "frozen negative control must be a false success");
            },
            _=>unreachable!()
        }
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}
