

/// Fixed finite researcher-authored maintenance program, not an organism-
/// invented policy. Its four actual VM WorldCalls pay one certificate build
/// plus three independently metered indexed retirement actions.
fn indexed_maintenance(targets:&[String])->Program{
    assert_eq!(targets.len(),3);
    let mut blocks=Vec::<Block>::new();
    blocks.push(Block{
        id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
        instructions:vec![],
        terminator:Terminator::Yield{
            call:WorldCall::IndexVersionRefs,args:vec![],
            next:"certified".into(),next_args:vec![]
        }
    });
    let code_ok=|register:u32|vec![
        Instruction{id:3,op:lit(b"code")},
        Instruction{id:4,op:Op::JsonFieldString(register,3)},
        Instruction{id:5,op:lit(b"Ok")},
        Instruction{id:6,op:Op::EqBytes(4,5)}
    ];
    blocks.push(Block{
        id:"certified".into(),params:vec![Param{id:2,ty:Type::Bytes}],
        instructions:code_ok(2),
        terminator:Terminator::Branch{
            condition:6,if_true:"delete0".into(),true_args:vec![],
            if_false:"failed".into(),false_args:vec![]
        }
    });
    for (i,target) in targets.iter().enumerate(){
        blocks.push(Block{
            id:format!("delete{i}"),params:vec![],
            instructions:vec![Instruction{id:1,op:lit(target.as_bytes())}],
            terminator:Terminator::Yield{
                call:WorldCall::ReclaimIndexedVersion,args:vec![1],
                next:format!("reply{i}"),next_args:vec![]
            }
        });
        blocks.push(Block{
            id:format!("reply{i}"),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:code_ok(2),
            terminator:Terminator::Branch{
                condition:6,
                if_true:if i+1==targets.len(){
                    "done".into()
                }else{format!("delete{}",i+1)},
                true_args:vec![],
                if_false:"failed".into(),false_args:vec![]
            }
        });
    }
    for (name,value,reg) in [("done",1,7),("failed",0,8)]{
        blocks.push(Block{
            id:name.into(),params:vec![],
            instructions:vec![Instruction{
                id:reg,op:Op::ConstU32(value)
            }],
            terminator:Terminator::Return{value:reg}
        });
    }
    let p=Program{
        format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],
            returns:Type::U32,blocks
        }]
    };
    p.validate().expect("bounded typed indexed maintenance root");
    p
}
fn version_key(hash:&str)->String{format!("/self/versions/{hash}")}
fn extra_unreferenced_tools()->Vec<Program>{
    let mut p0=s29_template();
    p0.functions[0].blocks[0].instructions[1].op=Op::XorFold(0);
    let mut p1=s29_template();
    // ByteAt requires U32 index register 1; instruction 1 is ConstU32(0).
    p1.functions[0].blocks[0].instructions[1].op=Op::ByteAt(0,1);
    for p in [&p0,&p1]{p.validate().unwrap();}
    assert_ne!(p0.content_hash().unwrap(),p1.content_hash().unwrap());
    vec![p0,p1]
}
fn test_amortized_indexed_reclaim(){
    let (mut w,old_hash,new_hash,previous_root)=boot_repaired();
    let mut targets=vec![old_hash.clone()];
    for program in extra_unreferenced_tools(){
        let hash=program.content_hash().unwrap();
        assert!(!w.state.objects.contains_key(&version_key(&hash)));
        put(&mut w,version_key(&hash),program.canonical_bytes());
        targets.push(hash);
    }
    assert_eq!(targets.len(),3);
    assert!(targets.iter().all(|hash|hash!=&previous_root &&
        hash!=&new_hash));
    let root=indexed_maintenance(&targets);
    let root_hash=root.content_hash().unwrap();
    put(&mut w,version_key(&root_hash),root.canonical_bytes());
    // Same paid, monotonic active-version discovery and real CAS as the
    // previous S29 GC study; no stale test-fixture assumption about v0.
    let read=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(read.code,Code::Ok);
    let version:serde_json::Value=
        serde_json::from_slice(&read.payload).unwrap();
    alter(&mut w,"/self/active",root_hash.as_bytes().to_vec(),
        version["version"].as_u64().unwrap());
    let mut legacy=World::from_snapshot(&w.snapshot_json()).unwrap();
    assert_eq!(legacy.state_hash(),w.state_hash(),
        "paired GC fee comparison must start from identical world state");
    let lengths=targets.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64
    ).collect::<Vec<_>>();
    let expected_freed=lengths.iter().sum::<u64>();
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    let b_before=b_gas(&w);
    let after_start=w.state.step;
    run(&mut w,48);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    let actions=w.audit.iter().filter(|r|r.step>=after_start &&
        matches!(&r.action,
            Some(Action::IndexVersionRefs{..})|
            Some(Action::ReclaimIndexedVersion{..})))
        .collect::<Vec<_>>();
    assert_eq!(actions.len(),4,
        "real activity must build one certificate then collect 3");
    assert!(actions.iter().all(|r|r.result.code==Code::Ok));
    assert!(matches!(&actions[0].action,Some(Action::IndexVersionRefs{..})));
    let fast_action_a=actions.iter().map(|r|r.result.gas_charged).sum::<u64>();
    let scan_a=actions[0].result.gas_charged;
    let indexed_fees=actions[1..].iter().map(|r|r.result.gas_charged)
        .collect::<Vec<_>>();
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used-expected_freed);
    assert!(targets.iter().all(|h|
        !w.state.objects.contains_key(&version_key(h))));
    assert!(w.state.version_ref_index.is_some(),
        "removing a target alone cannot create a new reference");
    assert_eq!(b_gas(&w),b_before);
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());

    let mut legacy_fees=Vec::new();
    for hash in &targets{
        let outcome=legacy.tick(Some(Action::ReclaimVersion{
            actor:ORGANISM_ID,program_hash:hash.clone()
        }));
        assert_eq!(outcome.code,Code::Ok,
            "matched full-scan baseline must delete same actual versions");
        legacy_fees.push(outcome.gas_charged);
    }
    let baseline_a=legacy_fees.iter().sum::<u64>();
    assert!(baseline_a>fast_action_a,
        "no claim of improvement without charged A saving on matched world");
    assert_eq!(legacy.state.organisms[&ORGANISM_ID].storage_used,
        w.state.organisms[&ORGANISM_ID].storage_used);
    assert!(targets.iter().all(|h|
        !legacy.state.objects.contains_key(&version_key(h))));
    assert_eq!(b_gas(&legacy),b_before);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    assert_eq!(legacy.state_hash(),World::from_snapshot(
        &legacy.snapshot_json()).unwrap().state_hash());
    let (vm_a,action_a)=spend(&w);
    println!("S29_INDEX AMORTIZED root={root_hash} \
        old={old_hash} new={new_hash} targets={targets:?} \
        lengths={lengths:?} freed={expected_freed} \
        index_scan_bytes={} build_A={scan_a} \
        fast_gc_A={indexed_fees:?} fast_total_A={fast_action_a} \
        old_full_gc_A={legacy_fees:?} old_total_A={baseline_a} \
        saved_A={} B={} run_VM_A={vm_a} run_action_A={action_a} \
        world_step={}",
        w.state.version_ref_index.as_ref().unwrap().scanned_bytes,
        baseline_a-fast_action_a,b_gas(&w),w.state.step);
}
fn tiny_unregistered()->(World,String){
    let tool=s29_template();
    let hash=tool.content_hash().unwrap();
    let mut w=World::new(Config::default());
    put(&mut w,version_key(&hash),tool.canonical_bytes());
    (w,hash)
}
fn index_refs(w:&mut World)->ocee_world_kernel::ActionResult{
    w.tick(Some(Action::IndexVersionRefs{actor:ORGANISM_ID}))
}
fn fast_reclaim(w:&mut World,hash:&str)->ocee_world_kernel::ActionResult{
    w.tick(Some(Action::ReclaimIndexedVersion{
        actor:ORGANISM_ID,program_hash:hash.into()
    }))
}
fn test_stale_object_index(){
    let (mut w,hash)=tiny_unregistered();
    // A fake self-owned purported "index" cannot become trusted metadata.
    put(&mut w,"/self/index".into(),b"{\"safe\":true}".to_vec());
    let cert=index_refs(&mut w);
    assert_eq!(cert.code,Code::Ok);
    let before=w.state.organisms[&ORGANISM_ID].storage_used;
    assert!(w.state.version_ref_index.is_some());
    put(&mut w,"/self/pins/later".into(),hash.as_bytes().to_vec());
    assert!(w.state.version_ref_index.is_none(),
        "real object WRITE must invalidate certificate before fast GC");
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    assert!(used>before);
    assert_eq!(fast_reclaim(&mut w,&hash).code,Code::Conflict);
    assert_eq!(reclaim(&mut w,&hash).code,Code::Conflict,
        "old full scan agrees there is a newly introduced live ref");
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,used);
    assert!(w.state.objects.contains_key(&version_key(&hash)));
    let result=index_refs(&mut w);
    assert_eq!(result.code,Code::Ok);
    assert!(w.state.version_ref_index.as_ref().unwrap()
        .referenced.contains(&hash));
    assert_eq!(fast_reclaim(&mut w,&hash).code,Code::Conflict,
        "fresh index must also block known live reference");
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    println!("S29_INDEX STALE_WRITE stale=Conflict old_full=Conflict \
        rebuilding_refs=detected forged_self_index=ignored no_delete=true");
}
fn test_stale_message_index(){
    let (mut w,hash)=tiny_unregistered();
    assert_eq!(index_refs(&mut w).code,Code::Ok);
    assert!(w.state.version_ref_index.is_some());
    let sent=w.tick(Some(Action::Send{
        actor:ORGANISM_ID,destination:NodeId::C,
        bytes:format!("future_exec:{hash}").into_bytes()
    }));
    assert_eq!(sent.code,Code::Ok);
    assert!(w.state.version_ref_index.is_none(),
        "successful SEND must invalidate index");
    let original_used=w.state.organisms[&ORGANISM_ID].storage_used;
    assert_eq!(fast_reclaim(&mut w,&hash).code,Code::Conflict);
    assert_eq!(reclaim(&mut w,&hash).code,Code::Conflict,
        "pending transport actually protects the raw hash");
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,original_used);
    assert!(w.state.objects.contains_key(&version_key(&hash)));
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    println!("S29_INDEX STALE_MESSAGE successful_SEND=true \
        index_invalidated=true fast=Conflict full=Conflict");
}
fn test_index_guards(){
    let (mut w,hash)=tiny_unregistered();
    put(&mut w,"/self/active".into(),hash.as_bytes().to_vec());
    assert_eq!(index_refs(&mut w).code,Code::Ok);
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    assert_eq!(fast_reclaim(&mut w,&hash).code,Code::Conflict,
        "active root protected even if own bytes exempt from indexing");
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,used);
    assert_eq!(fast_reclaim(&mut w,"not hex").code,Code::InvalidCode);
    assert_eq!(fast_reclaim(&mut w,&"d".repeat(64)).code,Code::NotFound);
    // Active root switches invalidate any old root exemption even if
    // the candidate program remains installed under a valid hash.
    let mut second=s29_template();
    second.functions[0].blocks[0].instructions[1].op=Op::Len(0);
    let other=second.content_hash().unwrap();
    put(&mut w,version_key(&other),second.canonical_bytes());
    assert!(w.state.version_ref_index.is_none());
    alter(&mut w,"/self/active",other.as_bytes().to_vec(),0);
    assert_eq!(index_refs(&mut w).code,Code::Ok);
    assert_eq!(fast_reclaim(&mut w,&hash).code,Code::Conflict,
        "initial recovery root protected after active switch");
    let mut clean=tiny_unregistered().0;
    let candidate=s29_template().content_hash().unwrap();
    assert_eq!(index_refs(&mut clean).code,Code::Ok);
    clean.state.nodes.get_mut(&NodeId::A).unwrap().gas_available=0;
    let before=clean.state.organisms[&ORGANISM_ID].storage_used;
    assert_eq!(fast_reclaim(&mut clean,&candidate).code,Code::Gas);
    assert!(clean.state.objects.contains_key(&version_key(&candidate)));
    assert_eq!(before,clean.state.organisms[&ORGANISM_ID].storage_used);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    assert_eq!(clean.state_hash(),World::from_snapshot(
        &clean.snapshot_json()).unwrap().state_hash());
    println!("S29_INDEX GUARDS active=Conflict initial=Conflict \
        stale_on_root_change=true malformed=InvalidCode missing=NotFound \
        low_Gas=Gas no_partial=true");
}

#[test]
#[ignore="charged native paired reference-certificate GC and stale-index controls"]
fn s29_indexed_gc_native(){
    let arm=std::env::var("OCEE_S29_INDEX_ARM").expect("scoped CI matrix");
    match arm.as_str(){
        "AMORTIZED"=>test_amortized_indexed_reclaim(),
        "STALE_WRITE"=>test_stale_object_index(),
        "STALE_MESSAGE"=>test_stale_message_index(),
        "GUARDS"=>test_index_guards(),
        x=>panic!("unknown arm {x}")
    }
}


/// The researcher's *fixed* typed policy graph decides at runtime using
/// the kernel's actual charged own-resource observation. The researcher
/// supplied the candidate hashes and thresholds; only this bounded
/// resource-conditional branch is an endogenous VM action.
fn pressure_gc_policy(targets:&[String])->Program{
    let mut root=indexed_maintenance(targets);
    let f=&mut root.functions[0];
    let entry=f.blocks.iter_mut().find(|b|b.id=="entry")
        .expect("existing indexed maintenance entry");
    entry.instructions=vec![
        Instruction{id:40,op:lit(b"/sys/resource-status")}
    ];
    entry.terminator=Terminator::Yield{
        call:WorldCall::Read,args:vec![40],
        next:"policy_sensor_reply".into(),next_args:vec![]
    };
    // Existing "certified" and "delete0/1/2" follow real paid
    // IndexVersionRefs unchanged, with all failure paths returning U32(0).
    f.blocks.extend([
        Block{
            id:"policy_sensor_reply".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:3,op:lit(b"code")},
                Instruction{id:4,op:Op::JsonFieldString(2,3)},
                Instruction{id:5,op:lit(b"Ok")},
                Instruction{id:6,op:Op::EqBytes(4,5)}
            ],
            terminator:Terminator::Branch{
                condition:6,if_true:"policy_resources".into(),
                true_args:vec![2],if_false:"failed".into(),
                false_args:vec![]
            }
        },
        Block{
            id:"policy_resources".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:lit(b"used")},
                Instruction{id:13,op:Op::JsonFieldU32(11,12)},
                Instruction{id:14,op:lit(b"capacity")},
                Instruction{id:15,op:Op::JsonFieldU32(11,14)},
                Instruction{id:16,op:lit(b"a_available")},
                Instruction{id:17,op:Op::JsonFieldU32(11,16)},
                Instruction{id:18,op:Op::ConstU32(4)},
                Instruction{id:19,op:Op::Div(15,18)},
                Instruction{id:20,op:Op::Sub(15,13)},
                Instruction{id:21,op:Op::Div(20,19)},
                Instruction{id:22,op:Op::ConstU32(0)},
                Instruction{id:23,op:Op::EqU32(21,22)}
            ],
            terminator:Terminator::Branch{
                condition:23,if_true:"policy_budget".into(),
                true_args:vec![17],if_false:"failed".into(),
                false_args:vec![]
            }
        },
        Block{
            id:"policy_budget".into(),
            params:vec![Param{id:17,ty:Type::U32}],
            instructions:vec![
                Instruction{id:24,op:Op::ConstU32(2200)},
                Instruction{id:25,op:Op::Div(17,24)},
                Instruction{id:26,op:Op::ConstU32(0)},
                Instruction{id:27,op:Op::EqU32(25,26)}
            ],
            terminator:Terminator::Branch{
                condition:27,if_true:"failed".into(),true_args:vec![],
                if_false:"policy_begin_index".into(),false_args:vec![]
            }
        },
        Block{
            id:"policy_begin_index".into(),params:vec![],
            instructions:vec![],
            terminator:Terminator::Yield{
                call:WorldCall::IndexVersionRefs,args:vec![],
                next:"certified".into(),next_args:vec![]
            }
        }
    ]);
    root.validate().expect("resource policy must be static, typed, bounded");
    root
}

/// Preparation is identical for the four experimental arms until the
/// researcher-controlled resource environment differs. No hidden task
/// label is ever passed into the policy VM.
fn prepare_pressure_policy()->(World,Vec<String>,String,String,u64){
    let (mut w,old_hash,new_hash,_previous_root)=boot_repaired();
    let mut targets=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let hash=p.content_hash().unwrap();
        put(&mut w,version_key(&hash),p.canonical_bytes());
        targets.push(hash);
    }
    let root=pressure_gc_policy(&targets);
    let policy_hash=root.content_hash().unwrap();
    put(&mut w,version_key(&policy_hash),root.canonical_bytes());
    let meta=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(meta.code,Code::Ok);
    let reply:serde_json::Value=
        serde_json::from_slice(&meta.payload).unwrap();
    alter(&mut w,"/self/active",policy_hash.as_bytes().to_vec(),
        reply["version"].as_u64().unwrap());
    assert!(targets.iter().all(|h|w.state.objects.contains_key(
        &version_key(h))));
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    let reclaimable_bytes=targets.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64
    ).sum::<u64>();
    assert_eq!(reclaimable_bytes,834);
    (w,targets,policy_hash,new_hash,reclaimable_bytes)
}
fn policy_actions(w:&World,from:u64)->(Vec<&ocee_world_kernel::AuditRecord>,
    Vec<&ocee_world_kernel::AuditRecord>,
    Vec<&ocee_world_kernel::AuditRecord>){
    let mut sensor=Vec::new();let mut index=Vec::new();let mut collect=Vec::new();
    for r in &w.audit {
        if r.step<from{continue;}
        match &r.action{
            Some(Action::Read{key,..}) if key=="/sys/resource-status"=>
                sensor.push(r),
            Some(Action::IndexVersionRefs{..})=>index.push(r),
            Some(Action::ReclaimIndexedVersion{..})=>collect.push(r),
            _=>{}
        }
    }
    (sensor,index,collect)
}
fn policy_status(r:&ocee_world_kernel::AuditRecord)
    ->(u64,u64,u64){
    assert_eq!(r.result.code,Code::Ok);
    assert_eq!(r.result.gas_charged,2);
    let v:serde_json::Value=serde_json::from_slice(&r.result.payload).unwrap();
    (v["used"].as_u64().unwrap(),
     v["capacity"].as_u64().unwrap(),
     v["a_available"].as_u64().unwrap())
}
fn run_pressure_arm(arm:&str){
    let (mut w,targets,root,new_hash,bytes)=prepare_pressure_policy();
    let before_used=w.state.organisms[&ORGANISM_ID].storage_used;
    let a=&mut w.state.nodes.get_mut(&NodeId::A).unwrap();
    match arm {
        "PRESSURE"|"INVALIDATED"|"LOW_GAS"=>{
            a.storage_capacity=before_used+256;
        },
        "RELAXED"=>{a.storage_capacity=before_used*2;},
        _=>unreachable!()
    }
    if arm=="LOW_GAS"{a.gas_available=1500;}
    let pre_b=b_gas(&w);
    let start=w.state.step;
    let first_hash=&targets[0];
    if arm=="INVALIDATED" {
        let mut saw_index=false;
        for _ in 0..24 {
            let tick=w.tick_autonomous(ORGANISM_ID);
            assert!(!matches!(tick.code,Code::Denied|Code::InvalidCode));
            if matches!(&w.audit.last().unwrap().action,
                Some(Action::IndexVersionRefs{..})){
                assert_eq!(tick.code,Code::Ok);
                saw_index=true;break;
            }
        }
        assert!(saw_index,"pressure branch must actually certify index");
        assert!(w.state.version_ref_index.is_some());
        put(&mut w,"/self/pins/policy-race".into(),
            first_hash.as_bytes().to_vec());
        assert!(w.state.version_ref_index.is_none(),
            "legitimate competing WRITE must invalidate index before GC");
    }
    run(&mut w,64);
    let (sensor,index,gc)=policy_actions(&w,start);
    assert_eq!(sensor.len(),1,"one actual metered resource observation");
    let (used,cap,available)=policy_status(sensor[0]);
    assert_eq!(used,before_used);
    assert_eq!(cap,w.state.nodes[&NodeId::A].storage_capacity);
    let pressure=cap-used<cap/4;
    let budget=available>=2200;
    let expected=(arm=="PRESSURE"||arm=="INVALIDATED");
    assert_eq!(pressure&&budget,expected,
        "real observed resource fields drive this fixed VM branch");
    assert_eq!(b_gas(&w),pre_b,
        "maintenance must not redo P2 B computation");
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    let issued_gc=gc.iter().map(|r|(r.result.code,r.result.gas_charged))
        .collect::<Vec<_>>();
    match arm{
        "PRESSURE"=>{
            assert_eq!(index.len(),1);
            assert_eq!(index[0].result.code,Code::Ok);
            assert_eq!(gc.len(),3);
            assert!(gc.iter().all(|r|r.result.code==Code::Ok));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(1)));
            assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
                before_used-bytes);
            assert!(targets.iter().all(|h|!w.state.objects.contains_key(
                &version_key(h))));
        },
        "RELAXED"|"LOW_GAS"=>{
            assert!(index.is_empty()&&gc.is_empty(),
                "unnecessary maintenance should never pay the scan");
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0)));
            assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,before_used);
            assert!(targets.iter().all(|h|w.state.objects.contains_key(
                &version_key(h))));
        },
        "INVALIDATED"=>{
            assert_eq!(index.len(),1);
            assert_eq!(index[0].result.code,Code::Ok);
            assert_eq!(gc.len(),1);
            assert_eq!(gc[0].result.code,Code::Conflict);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0)));
            assert!(targets.iter().all(|h|w.state.objects.contains_key(
                &version_key(h))));
            assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
                before_used+64,"only researcher-supplied pin adds storage");
        },
        _=>unreachable!()
    }
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    let (vm,action)=spend(&w);
    println!("S29_POLICY arm={arm} root={root} \
        observed_used={used} observed_capacity={cap} \
        observed_A={available} pressure={pressure} budget={budget} \
        initial_storage={before_used} last_storage={} \
        reclaimable_bytes={bytes} index_count={} gc={issued_gc:?} \
        index_A={} B={} VM_A={vm} world_action_A={action} \
        return={:?} step={}",
        w.state.organisms[&ORGANISM_ID].storage_used,
        index.len(),index.iter().map(|x|x.result.gas_charged).sum::<u64>(),
        b_gas(&w),w.state.organisms[&ORGANISM_ID].last_return,w.state.step);
    // After the audit references have been consumed, this is an ordinary
    // true paid EXEC against the currently installed repaired Len program.
    let new_exec=w.tick(Some(Action::Exec{
        actor:ORGANISM_ID,program_hash:new_hash.clone(),
        input:vec![18,2,7,4]
    }));
    assert_eq!(new_exec.code,Code::Ok);
    assert_eq!(serde_json::from_slice::<Value>(&new_exec.payload).unwrap(),
        Value::U32(4));
}
#[test]
#[ignore="charged VM own-resource pressure maintenance policy with real race control"]
fn s29_resource_policy_native(){
    let arm=std::env::var("OCEE_S29_POLICY_ARM")
        .expect("scoped experimental arm");
    assert!(["PRESSURE","RELAXED","LOW_GAS","INVALIDATED"]
        .contains(&arm.as_str()));
    run_pressure_arm(&arm);
}
