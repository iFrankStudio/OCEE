

const S29_RISK_KEY:&str="/self/maintenance/risk-s29";

/// Researcher-designed one-episode backoff using actual VM read/write
/// feedback. No privileged oracle or new kernel action.
fn feedback_backoff_root(targets:&[String])->Program {
    let mut p=pressure_gc_policy(targets);
    let f=&mut p.functions[0];
    let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
    let resource_code=std::mem::replace(&mut entry.instructions,
        vec![Instruction{id:50,op:lit(S29_RISK_KEY.as_bytes())}]);
    let resource_yield=std::mem::replace(&mut entry.terminator,
        Terminator::Yield{
            call:WorldCall::Read,args:vec![50],
            next:"risk_reply".into(),next_args:vec![]
        });
    let first_reply=f.blocks.iter_mut().find(|b|b.id=="reply0").unwrap();
    first_reply.terminator=Terminator::Branch{
        condition:6,if_true:"delete1".into(),true_args:vec![],
        if_false:"risk_failure_class".into(),false_args:vec![2]
    };
    let pars=|id|vec![Param{id,ty:Type::Bytes}];
    let check_code=|reg|vec![
        Instruction{id:3,op:lit(b"code")},
        Instruction{id:4,op:Op::JsonFieldString(reg,3)},
        Instruction{id:5,op:lit(b"Ok")},
        Instruction{id:6,op:Op::EqBytes(4,5)}
    ];
    f.blocks.extend([
        Block{
            id:"policy_read_resources".into(),params:vec![],
            instructions:resource_code,terminator:resource_yield
        },
        Block{
            id:"risk_reply".into(),params:pars(2),
            instructions:check_code(2),
            terminator:Terminator::Branch{
                condition:6,if_true:"risk_parse".into(),true_args:vec![2],
                if_false:"risk_missing".into(),false_args:vec![2]
            }
        },
        Block{
            id:"risk_missing".into(),params:pars(2),
            instructions:vec![
                Instruction{id:3,op:lit(b"code")},
                Instruction{id:4,op:Op::JsonFieldString(2,3)},
                Instruction{id:5,op:lit(b"NotFound")},
                Instruction{id:6,op:Op::EqBytes(4,5)}
            ],
            terminator:Terminator::Branch{
                condition:6,if_true:"policy_read_resources".into(),
                true_args:vec![],if_false:"failed".into(),false_args:vec![]
            }
        },
        Block{
            id:"risk_parse".into(),params:pars(2),
            instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:lit(b"1")},
                Instruction{id:13,op:Op::EqBytes(11,12)}
            ],
            terminator:Terminator::Branch{
                condition:13,if_true:"risk_cooldown".into(),
                true_args:vec![],if_false:"risk_zero".into(),
                false_args:vec![11]
            }
        },
        Block{
            id:"risk_zero".into(),params:pars(2),
            instructions:vec![
                Instruction{id:10,op:lit(b"0")},
                Instruction{id:11,op:Op::EqBytes(2,10)}
            ],
            terminator:Terminator::Branch{
                condition:11,if_true:"policy_read_resources".into(),
                true_args:vec![],if_false:"failed".into(),false_args:vec![]
            }
        },
        Block{
            id:"risk_cooldown".into(),params:vec![],
            instructions:vec![
                Instruction{id:10,op:lit(S29_RISK_KEY.as_bytes())},
                Instruction{id:11,op:lit(b"0")},
                Instruction{id:12,op:Op::ConstU32(0)}
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Write,args:vec![10,11,12],
                next:"risk_written_cooldown".into(),next_args:vec![]
            }
        },
        Block{
            id:"risk_written_cooldown".into(),params:pars(2),
            instructions:vec![],
            terminator:Terminator::Jump{
                target:"failed".into(),args:vec![]
            }
        },
        Block{
            id:"risk_failure_class".into(),params:pars(2),
            instructions:vec![
                Instruction{id:3,op:lit(b"code")},
                Instruction{id:4,op:Op::JsonFieldString(2,3)},
                Instruction{id:5,op:lit(b"Conflict")},
                Instruction{id:6,op:Op::EqBytes(4,5)}
            ],
            terminator:Terminator::Branch{
                condition:6,if_true:"risk_set".into(),true_args:vec![],
                if_false:"failed".into(),false_args:vec![]
            }
        },
        Block{
            id:"risk_set".into(),params:vec![],
            instructions:vec![
                Instruction{id:10,op:lit(S29_RISK_KEY.as_bytes())},
                Instruction{id:11,op:lit(b"1")},
                Instruction{id:12,op:Op::ConstU32(u32::MAX)}
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Write,args:vec![10,11,12],
                next:"risk_written_failure".into(),next_args:vec![]
            }
        },
        Block{
            id:"risk_written_failure".into(),params:pars(2),
            instructions:vec![],
            terminator:Terminator::Jump{
                target:"failed".into(),args:vec![]
            }
        }
    ]);
    p.validate().expect("bounded typed feedback-memory policy program");
    p
}

fn setup_backoff_world(include_fixed_baseline:bool)
    ->(World,Vec<String>,String,Option<String>,String,u64)
{
    let (mut w,old_hash,new_hash,_)=boot_repaired();
    let mut targets=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let hash=p.content_hash().unwrap();
        put(&mut w,version_key(&hash),p.canonical_bytes());
        targets.push(hash);
    }
    let policy=feedback_backoff_root(&targets);
    let root=policy.content_hash().unwrap();
    put(&mut w,version_key(&root),policy.canonical_bytes());
    let baseline=if include_fixed_baseline{
        let p=pressure_gc_policy(&targets);
        let hash=p.content_hash().unwrap();
        put(&mut w,version_key(&hash),p.canonical_bytes());
        Some(hash)
    }else{None};
    let r=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(r.code,Code::Ok);
    let payload:serde_json::Value=
        serde_json::from_slice(&r.payload).unwrap();
    alter(&mut w,"/self/active",root.as_bytes().to_vec(),
        payload["version"].as_u64().unwrap());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap()
        .storage_capacity=used+2048;
    assert_eq!(b_gas(&w),20);
    (w,targets,root,baseline,new_hash,used)
}
fn reactivate_program(w:&mut World,hash:&str){
    let meta=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(meta.code,Code::Ok);
    let payload:serde_json::Value=
        serde_json::from_slice(&meta.payload).unwrap();
    alter(w,"/self/active",hash.as_bytes().to_vec(),
        payload["version"].as_u64().unwrap());
}
fn gc_actions_since(w:&World,start:u64)->(usize,Vec<Code>,Vec<(Vec<u8>,Code,u64)>){
    let mut count=0;
    let mut results=Vec::<Code>::new();
    let mut risk_writes=Vec::<(Vec<u8>,Code,u64)>::new();
    for e in &w.audit{
        if e.step<start{continue;}
        match &e.action{
            Some(Action::IndexVersionRefs{..})=>count+=1,
            Some(Action::ReclaimIndexedVersion{..})=>
                results.push(e.result.code),
            Some(Action::Write{key,bytes,..}) if key==S29_RISK_KEY=>
                risk_writes.push((bytes.clone(),e.result.code,
                    e.result.gas_charged)),
            _=>{}
        }
    }
    (count,results,risk_writes)
}
fn verify_memory(w:&World,bytes:&[u8],version:u64){
    let obj=&w.state.objects[S29_RISK_KEY];
    assert_eq!(obj.owner,ORGANISM_ID);
    assert_eq!(obj.version,version);
    assert_eq!(obj.bytes,bytes);
}
fn run_first_real_conflict(w:&mut World,targets:&[String]){
    let start=w.state.step;
    let mut did_index=false;
    for _ in 0..32{
        let tick=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(tick.code,Code::Denied|Code::InvalidCode));
        if matches!(&w.audit.last().unwrap().action,
            Some(Action::IndexVersionRefs{..})){
            assert_eq!(tick.code,Code::Ok);
            did_index=true;break;
        }
    }
    assert!(did_index,"active VM must genuinely build paid index");
    put(w,"/self/pins/s29-backoff".into(),
        targets[0].as_bytes().to_vec());
    assert!(w.state.version_ref_index.is_none());
    run(w,64);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    let (scans,gc,mem)=gc_actions_since(w,start);
    assert_eq!(scans,1);
    assert_eq!(gc,vec![Code::Conflict]);
    assert_eq!(mem.len(),1);
    assert_eq!(mem[0].0,b"1");
    assert_eq!(mem[0].1,Code::Ok);
    assert!(mem[0].2>0);
    verify_memory(w,b"1",0);
    assert!(targets.iter().all(|h|w.state.objects.contains_key(
        &version_key(h))));
}


fn test_backoff_recovery(){
    let (mut w,targets,root,_,new_hash,used)=setup_backoff_world(false);
    let total_target=targets.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64
    ).sum::<u64>();
    assert_eq!(total_target,834);
    run_first_real_conflict(&mut w,&targets);
    // The actually paid ordinary /self/ memory survives a world snapshot.
    w=World::from_snapshot(&w.snapshot_json()).unwrap();
    verify_memory(&w,b"1",0);
    let step2=w.state.step;
    reactivate_program(&mut w,&root);
    run(&mut w,64);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    verify_memory(&w,b"0",1);
    let (scan2,gc2,mem2)=gc_actions_since(&w,step2);
    assert_eq!(scan2,0);
    assert!(gc2.is_empty());
    assert_eq!(mem2.len(),1);
    assert_eq!(mem2[0].0,b"0");
    assert_eq!(mem2[0].1,Code::Ok);
    assert!(mem2[0].2>0);
    // The environment later releases its real pin with paid CAS;
    // the organism has no hidden ability to change that external fact.
    let original=w.state.organisms[&ORGANISM_ID].storage_used;
    alter(&mut w,"/self/pins/s29-backoff",vec![b'-';64],0);
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,original);
    let start3=w.state.step;
    reactivate_program(&mut w,&root);
    run(&mut w,64);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    verify_memory(&w,b"0",1);
    let (scan3,gc3,mem3)=gc_actions_since(&w,start3);
    assert_eq!(scan3,1);
    assert_eq!(gc3,vec![Code::Ok,Code::Ok,Code::Ok]);
    assert!(mem3.is_empty());
    assert!(targets.iter().all(|h|!w.state.objects.contains_key(
        &version_key(h))));
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1-total_target);
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    let (vm,action)=spend(&w);
    println!("S29_BACKOFF RECOVER root={root} \
        targets={targets:?} episodes=[Conflict,Skipped,Recovered] \
        index_count=[1,0,1] memory=[(1,v0),(0,v1),(0,v1)] \
        freed={total_target} initial_storage={used} \
        final_storage={} B={} paid_VM_A={vm} paid_Action_A={action} \
        step={}",w.state.organisms[&ORGANISM_ID].storage_used,
        b_gas(&w),w.state.step);
}
fn test_paired_reattempt(){
    let (mut w,targets,root,baseline,new_hash,_used)=
        setup_backoff_world(true);
    let baseline=baseline.expect("preinstalled fixed control root");
    run_first_real_conflict(&mut w,&targets);
    let mut control=World::from_snapshot(&w.snapshot_json()).unwrap();
    assert_eq!(w.state_hash(),control.state_hash());
    let start=w.state.step;
    reactivate_program(&mut w,&root);
    run(&mut w,64);
    let (scan_skip,gc_skip,mem)=gc_actions_since(&w,start);
    assert_eq!(scan_skip,0);
    assert!(gc_skip.is_empty());
    assert_eq!(mem.len(),1);
    assert_eq!(mem[0].0,b"0");
    verify_memory(&w,b"0",1);
    let start_control=control.state.step;
    reactivate_program(&mut control,&baseline);
    run(&mut control,64);
    let (scan_fixed,gc_fixed,_) =
        gc_actions_since(&control,start_control);
    assert_eq!(scan_fixed,1,
        "fixed threshold must pay for an unnecessary rescan");
    assert_eq!(gc_fixed,vec![Code::Conflict]);
    let skip_fee=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::IndexVersionRefs{..})))
        .map(|e|e.result.gas_charged).sum::<u64>();
    let fixed_fee=control.audit.iter().filter(|e|
        e.step>=start_control && matches!(&e.action,
            Some(Action::IndexVersionRefs{..})))
        .map(|e|e.result.gas_charged).sum::<u64>();
    assert_eq!(skip_fee,0);
    assert!(fixed_fee>=1600);
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        control.state.organisms[&ORGANISM_ID].storage_used);
    assert!(targets.iter().all(|h|
        w.state.objects.contains_key(&version_key(h)) &&
        control.state.objects.contains_key(&version_key(h))));
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    assert_eq!(b_gas(&control),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    assert_eq!(control.state_hash(),World::from_snapshot(
        &control.snapshot_json()).unwrap().state_hash());
    println!("S29_BACKOFF PAIRED same_snapshot_before=true \
        remembered_skip_scan_A={skip_fee} fixed_scan_A={fixed_fee} \
        fixed_gc={gc_fixed:?} both_freed=0 VM_roots_not_equivalent=true");
}
fn test_corrupt_memory(){
    let (mut w,targets,root,_,_new,used)=setup_backoff_world(false);
    put(&mut w,S29_RISK_KEY.into(),vec![2u8]);
    let start=w.state.step;
    run(&mut w,64);
    let (scans,gc,memory)=gc_actions_since(&w,start);
    assert_eq!(scans,0);
    assert!(gc.is_empty()&&memory.is_empty());
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+1);
    assert!(targets.iter().all(|h|w.state.objects.contains_key(
        &version_key(h))));
    verify_memory(&w,&[2],0);
    assert_eq!(b_gas(&w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    println!("S29_BACKOFF CORRUPT same_root={root} \
        opaque_self_memory_fail_closed=true index=0 gc=0");
}
#[test]
#[ignore="native paid backoff memory across independently activated VM episodes"]
fn s29_feedback_backoff_native(){
    let arm=std::env::var("OCEE_S29_BACKOFF_ARM")
        .expect("scoped research arm");
    match arm.as_str(){
        "RACE_BACKOFF_RECOVER"=>test_backoff_recovery(),
        "PAIRED_REATTEMPT"=>test_paired_reattempt(),
        "CORRUPT_MEMORY"=>test_corrupt_memory(),
        other=>panic!("unknown research arm {other}")
    }
}


/// One researcher-provided fixed graph, one INITIAL paid activation only.
/// The following three episodes are entries into an already-active VM
/// continuation, bounded by the existing native RepeatBounded verifier.
fn self_retry_maintenance_root(targets:&[String])->Program{
    let mut p=feedback_backoff_root(targets);
    let f=&mut p.functions[0];
    let entry=f.blocks.iter_mut().find(|b|b.id=="entry")
        .expect("program entry");
    let original_code=std::mem::take(&mut entry.instructions);
    let original_call=std::mem::replace(&mut entry.terminator,
        Terminator::Jump{
            target:"retry_header".into(),args:vec![]
        });
    let failed=f.blocks.iter_mut().find(|b|b.id=="failed")
        .expect("bounded feedback policy return0");
    failed.instructions.clear();
    failed.terminator=Terminator::Yield{
        call:WorldCall::Observe,args:vec![],
        next:"retry_observed".into(),next_args:vec![]
    };
    f.blocks.extend([
        Block{
            id:"retry_header".into(),params:vec![],
            instructions:vec![],
            terminator:Terminator::RepeatBounded{
                limit:3,body:"retry_body".into(),body_args:vec![],
                done:"retry_exhausted".into(),done_args:vec![]
            }
        },
        Block{
            id:"retry_body".into(),params:vec![],
            instructions:original_code,
            terminator:original_call
        },
        Block{
            id:"retry_observed".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![],
            terminator:Terminator::Jump{
                target:"retry_header".into(),args:vec![]
            }
        },
        Block{
            id:"retry_exhausted".into(),params:vec![],
            instructions:vec![Instruction{id:1,op:Op::ConstU32(0)}],
            terminator:Terminator::Return{value:1}
        }
    ]);
    p.validate().expect("finite cyclic graph verified by RepeatBounded");
    p
}
fn setup_self_retry_world()->(World,Vec<String>,String,String,u64){
    let (mut w,old_hash,new_hash,_)=boot_repaired();
    let mut targets=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let hash=p.content_hash().unwrap();
        put(&mut w,version_key(&hash),p.canonical_bytes());
        targets.push(hash);
    }
    let p=self_retry_maintenance_root(&targets);
    let root=p.content_hash().unwrap();
    put(&mut w,version_key(&root),p.canonical_bytes());
    let meta=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(meta.code,Code::Ok);
    let payload:serde_json::Value=
        serde_json::from_slice(&meta.payload).unwrap();
    alter(&mut w,"/self/active",root.as_bytes().to_vec(),
        payload["version"].as_u64().unwrap());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap()
        .storage_capacity=used+2048;
    assert_eq!(b_gas(&w),20);
    assert_eq!(targets.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64
    ).sum::<u64>(),834);
    (w,targets,root,new_hash,used)
}
fn advance_to_true_index(w:&mut World){
    let mut found=false;
    for _ in 0..36{
        let x=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(x.code,Code::Denied|Code::InvalidCode));
        if matches!(&w.audit.last().unwrap().action,
            Some(Action::IndexVersionRefs{..})){
            assert_eq!(x.code,Code::Ok);
            found=true;break;
        }
    }
    assert!(found,"active VM must construct a genuinely metered index");
    assert_eq!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap()
        .loop_counters.get("retry_header"),Some(&1));
}
fn true_race_and_risk_one(w:&mut World,targets:&[String]){
    advance_to_true_index(w);
    put(w,"/self/pins/s29-self-retry".into(),
        targets[0].as_bytes().to_vec());
    assert!(w.state.version_ref_index.is_none());
    let mut wrote=false;
    for _ in 0..32{
        let x=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(x.code,Code::Denied|Code::InvalidCode));
        if matches!(&w.audit.last().unwrap().action,
            Some(Action::Write{key,bytes,..})
                if key==S29_RISK_KEY&&bytes==b"1"){
            assert_eq!(x.code,Code::Ok);
            wrote=true;break;
        }
    }
    assert!(wrote,"VM must persist actual Conflict feedback as risk1");
    verify_memory(w,b"1",0);
    assert_eq!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap()
        .loop_counters.get("retry_header"),Some(&1));
}
fn advance_to_true_cooldown(w:&mut World){
    let mut wrote=false;
    for _ in 0..32{
        let x=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(x.code,Code::Denied|Code::InvalidCode));
        if matches!(&w.audit.last().unwrap().action,
            Some(Action::Write{key,bytes,..})
                if key==S29_RISK_KEY&&bytes==b"0"){
            assert_eq!(x.code,Code::Ok);
            wrote=true;break;
        }
    }
    assert!(wrote,"next cycle must skip GC and write risk0");
    verify_memory(w,b"0",1);
    assert_eq!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap()
        .loop_counters.get("retry_header"),Some(&2));
}
fn count_internal_active_switches(w:&World,start:u64)->usize{
    w.audit.iter().filter(|e|e.step>=start&&
        matches!(&e.action,Some(Action::Write{key,..})
            if key=="/self/active")).count()
}
fn count_retries_observed(w:&World,start:u64)->usize{
    w.audit.iter().filter(|e|e.step>=start&&
        matches!(&e.action,Some(Action::Observe{..}))).count()
}
fn assert_self_retry_safety(w:&World,start:u64,targets:&[String],
    expected_gcs:&[Code],expected_scans:usize){
    let (scans,retired,history)=gc_actions_since(w,start);
    assert_eq!(scans,expected_scans);
    assert_eq!(retired,expected_gcs);
    assert!(history.iter().all(|(_,code,gas)|*gas>0 ||
        *code==Code::Conflict));
    assert_eq!(count_internal_active_switches(w,start),0,
        "researcher may only have activated the root ONCE");
    assert!(count_retries_observed(w,start)>=2,
        "retry requires real charged Observe ticks and persisted loop state");
    assert_eq!(b_gas(w),20,"P2 B must not be recharged");
    assert_eq!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap()
        .loop_counters.get("retry_header"),Some(&3));
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    for h in targets{
        if expected_gcs.ends_with(&[Code::Ok,Code::Ok,Code::Ok]){
            assert!(!w.state.objects.contains_key(&version_key(h)));
        }else{
            assert!(w.state.objects.contains_key(&version_key(h)));
        }
    }
}
fn test_single_activation_release(){
    let (mut w,targets,root,new_hash,used)=setup_self_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    advance_to_true_cooldown(&mut w);
    // The environment, NOT the organism, releases the external pin.
    alter(&mut w,"/self/pins/s29-self-retry",vec![b'-';64],0);
    run(&mut w,64);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    verify_memory(&w,b"0",1);
    assert_self_retry_safety(&w,start,&targets,
        &[Code::Conflict,Code::Ok,Code::Ok,Code::Ok],2);
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1-834);
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    let (vm,action)=spend(&w);
    println!("S29_SELF_RETRY RELEASE root={root} \
        one_activation=true attempts=3 paid_observe={} \
        index_count=2 gc=[Conflict,Ok,Ok,Ok] risk=[(1,v0),(0,v1)] \
        reclaimed=834 initial_storage={used} final_storage={} \
        b={} vm_A={vm} action_A={action} step={}",
        count_retries_observed(&w,start),
        w.state.organisms[&ORGANISM_ID].storage_used,b_gas(&w),w.state.step);
}
fn test_single_activation_pin_stays(){
    let (mut w,targets,root,_,used)=setup_self_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    advance_to_true_cooldown(&mut w);
    // Original pin is never removed, so a new valid index MUST
    // conservatively report a live reference and refuse retirement.
    run(&mut w,64);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    assert_self_retry_safety(&w,start,&targets,
        &[Code::Conflict,Code::Conflict],2);
    verify_memory(&w,b"0",1);
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1);
    let writes=gc_actions_since(&w,start).2;
    assert_eq!(writes.len(),3,
        "third conflict attempts predefined CAS None and cannot overwrite v1");
    assert_eq!(writes[2].0,b"1");
    assert_eq!(writes[2].1,Code::Conflict);
    assert_eq!(writes[2].2,0);
    println!("S29_SELF_RETRY PIN_STAYS root={root} \
        one_activation=true bounded_attempts=3 gc=[Conflict,Conflict] \
        third_memory_CAS=Conflict no_delete=true \
        paid_observe={} B={} step={}",
        count_retries_observed(&w,start),b_gas(&w),w.state.step);
}
fn test_single_activation_snapshot_resume(){
    let (mut w,targets,root,_,used)=setup_self_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    let mut copy=World::from_snapshot(&w.snapshot_json()).unwrap();
    assert_eq!(copy.snapshot_json(),w.snapshot_json());
    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash,
        Some(root.clone()));
    // Both copies persist SAME continuation in a non-finished state.
    assert!(!w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap().finished);
    advance_to_true_cooldown(&mut w);
    advance_to_true_cooldown(&mut copy);
    assert_eq!(w.snapshot_json(),copy.snapshot_json());
    alter(&mut w,"/self/pins/s29-self-retry",vec![b'-';64],0);
    alter(&mut copy,"/self/pins/s29-self-retry",vec![b'-';64],0);
    assert_eq!(w.snapshot_json(),copy.snapshot_json());
    run(&mut w,64);
    run(&mut copy,64);
    assert_eq!(w.snapshot_json(),copy.snapshot_json(),
        "deterministic replay preserves pending feedback and bounded counters");
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    assert_self_retry_safety(&w,start,&targets,
        &[Code::Conflict,Code::Ok,Code::Ok,Code::Ok],2);
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1-834);
    println!("S29_SELF_RETRY SNAPSHOT root={root} \
        snapshot_continuation_same=true final_world_and_audit_identical=true \
        loops=3 GC=[Conflict,Ok,Ok,Ok] reclaimed=834 B={} step={}",
        b_gas(&w),w.state.step);
}
#[test]
#[ignore="real native bounded autonomous tick-continuation self retry without reactivation"]
fn s29_self_retry_native(){
    let arm=std::env::var("OCEE_S29_SELF_RETRY_ARM")
        .expect("dedicated CI matrix arm");
    match arm.as_str(){
        "ONE_ACTIVATION_RELEASE"=>test_single_activation_release(),
        "PIN_STAYS"=>test_single_activation_pin_stays(),
        "SNAPSHOT_CONTINUATION"=>test_single_activation_snapshot_resume(),
        other=>panic!("unknown test arm {other}")
    }
}
