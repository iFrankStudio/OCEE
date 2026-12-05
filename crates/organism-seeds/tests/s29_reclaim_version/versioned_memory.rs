

const S29_OWN_META:&str="/sys/self-object/maintenance/risk-s29";

/// A fixed, verifier-bounded single-activation policy. Unlike the old
/// hard-coded None/0 CAS, every existing-object write uses the actual
/// version from a charged atomic, actor-owned kernel observation.
fn versioned_block<'a>(f:&'a mut Function,name:&str)->&'a mut Block{
    f.blocks.iter_mut().find(|b|b.id==name)
        .expect("preexisting resource feedback block")
}
fn versioned_self_retry_root(targets:&[String])->Program{
    let mut root=self_retry_maintenance_root(targets);
    let f=&mut root.functions[0];
    {
        let b=versioned_block(f,"retry_body");
        b.instructions=vec![Instruction{
            id:50,op:lit(S29_OWN_META.as_bytes())
        }];
        assert!(matches!(&b.terminator,Terminator::Yield{
            call:WorldCall::Read,..}));
    }
    {
        let b=versioned_block(f,"risk_parse");
        b.instructions=vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:lit(b"1")},
            Instruction{id:14,op:lit(b"bytes")},
            Instruction{id:15,op:Op::JsonFieldBytes(11,14)},
            Instruction{id:16,op:lit(b"version")},
            Instruction{id:17,op:Op::JsonFieldU32(11,16)},
            Instruction{id:13,op:Op::EqBytes(15,12)}
        ];
        b.terminator=Terminator::Branch{
            condition:13,if_true:"risk_cooldown".into(),
            true_args:vec![17],if_false:"risk_zero".into(),
            false_args:vec![15]
        };
    }
    {
        let b=versioned_block(f,"risk_cooldown");
        b.params=vec![Param{id:30,ty:Type::U32}];
        b.instructions=vec![
            Instruction{id:10,op:lit(S29_RISK_KEY.as_bytes())},
            Instruction{id:11,op:lit(b"0")}
        ];
        b.terminator=Terminator::Yield{
            call:WorldCall::Write,args:vec![10,11,30],
            next:"risk_written_cooldown".into(),next_args:vec![]
        };
    }
    {
        let b=versioned_block(f,"risk_written_cooldown");
        b.instructions=vec![
            Instruction{id:3,op:lit(b"code")},
            Instruction{id:4,op:Op::JsonFieldString(2,3)},
            Instruction{id:5,op:lit(b"Ok")},
            Instruction{id:6,op:Op::EqBytes(4,5)}
        ];
        b.terminator=Terminator::Branch{
            condition:6,if_true:"failed".into(),true_args:vec![],
            if_false:"halt_cas".into(),false_args:vec![]
        };
    }
    {
        let b=versioned_block(f,"risk_set");
        b.instructions=vec![Instruction{
            id:40,op:lit(S29_OWN_META.as_bytes())
        }];
        b.terminator=Terminator::Yield{
            call:WorldCall::Read,args:vec![40],
            next:"risk_set_meta".into(),next_args:vec![]
        };
    }
    {
        let b=versioned_block(f,"risk_written_failure");
        b.instructions=vec![
            Instruction{id:3,op:lit(b"code")},
            Instruction{id:4,op:Op::JsonFieldString(2,3)},
            Instruction{id:5,op:lit(b"Ok")},
            Instruction{id:6,op:Op::EqBytes(4,5)}
        ];
        b.terminator=Terminator::Branch{
            condition:6,if_true:"failed".into(),true_args:vec![],
            if_false:"halt_cas".into(),false_args:vec![]
        };
    }
    let params=|id:u32|vec![Param{id,ty:Type::Bytes}];
    f.blocks.extend([
        Block{
            id:"risk_set_meta".into(),params:params(2),
            instructions:vec![
                Instruction{id:3,op:lit(b"code")},
                Instruction{id:4,op:Op::JsonFieldString(2,3)},
                Instruction{id:5,op:lit(b"Ok")},
                Instruction{id:6,op:Op::EqBytes(4,5)}
            ],
            terminator:Terminator::Branch{
                condition:6,if_true:"risk_set_existing".into(),
                true_args:vec![2],if_false:"risk_set_missing".into(),
                false_args:vec![2]
            }
        },
        Block{
            id:"risk_set_missing".into(),params:params(2),
            instructions:vec![
                Instruction{id:3,op:lit(b"code")},
                Instruction{id:4,op:Op::JsonFieldString(2,3)},
                Instruction{id:5,op:lit(b"NotFound")},
                Instruction{id:6,op:Op::EqBytes(4,5)}
            ],
            terminator:Terminator::Branch{
                condition:6,if_true:"risk_set_create".into(),
                true_args:vec![],if_false:"halt_cas".into(),
                false_args:vec![]
            }
        },
        Block{
            id:"risk_set_existing".into(),params:params(2),
            instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:lit(b"bytes")},
                Instruction{id:13,op:Op::JsonFieldBytes(11,12)},
                Instruction{id:14,op:lit(b"version")},
                Instruction{id:15,op:Op::JsonFieldU32(11,14)},
                Instruction{id:16,op:lit(b"0")},
                Instruction{id:17,op:Op::EqBytes(13,16)}
            ],
            terminator:Terminator::Branch{
                condition:17,if_true:"risk_set_write_existing".into(),
                true_args:vec![15],if_false:"risk_set_check_one".into(),
                false_args:vec![13,15]
            }
        },
        Block{
            id:"risk_set_check_one".into(),params:vec![
                Param{id:13,ty:Type::Bytes},
                Param{id:15,ty:Type::U32}
            ],
            instructions:vec![
                Instruction{id:16,op:lit(b"1")},
                Instruction{id:17,op:Op::EqBytes(13,16)}
            ],
            terminator:Terminator::Branch{
                condition:17,if_true:"risk_set_write_existing".into(),
                true_args:vec![15],if_false:"halt_cas".into(),
                false_args:vec![]
            }
        },
        Block{
            id:"risk_set_write_existing".into(),
            params:vec![Param{id:30,ty:Type::U32}],
            instructions:vec![
                Instruction{id:10,op:lit(S29_RISK_KEY.as_bytes())},
                Instruction{id:11,op:lit(b"1")}
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Write,args:vec![10,11,30],
                next:"risk_written_failure".into(),next_args:vec![]
            }
        },
        Block{
            id:"risk_set_create".into(),params:vec![],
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
            id:"halt_cas".into(),params:vec![],
            instructions:vec![Instruction{
                id:1,op:Op::ConstU32(0)
            }],
            terminator:Terminator::Return{value:1}
        }
    ]);
    root.validate().expect("real CAS versioned maintenance graph valid");
    root
}

fn setup_versioned_retry_world()->(World,Vec<String>,String,String,u64){
    let (mut w,old_hash,new_hash,_)=boot_repaired();
    let mut targets=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let hash=p.content_hash().unwrap();
        put(&mut w,version_key(&hash),p.canonical_bytes());
        targets.push(hash);
    }
    let p=versioned_self_retry_root(&targets);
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


fn versioned_meta_reads(w:&World,start:u64)->Vec<(Code,Option<(u64,Vec<u8>)>,u64)>{
    w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::Read{key,..})
            if key==S29_OWN_META))
    .map(|e|{
        let value=if e.result.code==Code::Ok{
            let v:serde_json::Value=
                serde_json::from_slice(&e.result.payload).unwrap();
            let version=v["version"].as_u64().unwrap();
            let bytes=v["bytes"].as_array().unwrap().iter()
                .map(|n|n.as_u64().unwrap() as u8)
                .collect::<Vec<_>>();
            Some((version,bytes))
        }else{None};
        (e.result.code,value,e.result.gas_charged)
    }).collect()
}
fn test_versioned_repeat_conflict(){
    let (mut w,targets,root,new_hash,used)=setup_versioned_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    advance_to_true_cooldown(&mut w);
    run(&mut w,80);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    verify_memory(&w,b"1",2);
    let (indexes,gc,writes)=gc_actions_since(&w,start);
    assert_eq!(indexes,2);
    assert_eq!(gc,vec![Code::Conflict,Code::Conflict]);
    assert_eq!(writes.len(),3);
    assert_eq!(writes.iter().map(|x|x.0.clone()).collect::<Vec<_>>(),
        vec![b"1".to_vec(),b"0".to_vec(),b"1".to_vec()]);
    assert!(writes.iter().all(|x|x.1==Code::Ok&&x.2>0));
    let observed=versioned_meta_reads(&w,start);
    assert!(observed.iter().filter(|x|
        x.1.as_ref().is_some_and(|y|
            y.0==1&&y.1==b"0")).count()>=2);
    assert!(observed.iter().filter(|x|
        x.1.as_ref().is_some_and(|y|
            y.0==0&&y.1==b"1")).count()>=1);
    assert!(observed.iter().filter(|x|x.0==Code::Ok)
        .all(|x|x.2>=3));
    assert_eq!(count_internal_active_switches(&w,start),0);
    assert_eq!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap()
        .loop_counters.get("retry_header"),Some(&3));
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1);
    assert!(targets.iter().all(|x|w.state.objects.contains_key(
        &version_key(x))));
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    let (vm,action)=spend(&w);
    println!("S29_VERSIONED REPEAT_CONFLICT root={root} \
        indexes={indexes} gc={gc:?} memory_writes={writes:?} \
        meta_reads={observed:?} risk=1v2 no_delete=true \
        storage={} B={} VM_A={vm} Action_A={action} step={}",
        w.state.organisms[&ORGANISM_ID].storage_used,b_gas(&w),
        w.state.step);
}
fn test_versioned_stale_cas(){
    let (mut w,targets,root,new_hash,_)=setup_versioned_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    advance_to_true_cooldown(&mut w);
    let mut third_meta=false;
    for _ in 0..64{
        let tick=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(tick.code,Code::Denied|Code::InvalidCode));
        let e=w.audit.last().unwrap();
        if matches!(&e.action,Some(Action::Read{key,..})
            if key==S29_OWN_META) && e.result.code==Code::Ok {
            let v:serde_json::Value=
                serde_json::from_slice(&e.result.payload).unwrap();
            if v["version"].as_u64()==Some(1) &&
                gc_actions_since(&w,start).1.len()==2{
                assert_eq!(v["bytes"],serde_json::json!([48]));
                third_meta=true;break;
            }
        }
    }
    assert!(third_meta,
        "must pause immediately after VM reads current v1 on third failure");
    verify_memory(&w,b"0",1);
    // This is a real, paid concurrent actor CAS between the VM's
    // atomic own-object observation and the next VM write.
    alter(&mut w,S29_RISK_KEY,b"1".to_vec(),1);
    verify_memory(&w,b"1",2);
    let attempted=w.tick_autonomous(ORGANISM_ID);
    assert_eq!(attempted.code,Code::Conflict,
        "kernel must reject VM's now-stale expected version=1");
    let last=w.audit.last().unwrap();
    assert!(matches!(&last.action,Some(Action::Write{
        key,bytes,expected_version:Some(1),..
    }) if key==S29_RISK_KEY&&bytes==b"1"));
    run(&mut w,24);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0)));
    verify_memory(&w,b"1",2);
    assert_eq!(count_internal_active_switches(&w,start),0);
    let (indexes,gc,writes)=gc_actions_since(&w,start);
    assert_eq!(indexes,2);
    assert_eq!(gc,vec![Code::Conflict,Code::Conflict]);
    assert_eq!(writes.len(),4,
        "three VM risk writes plus one competing real actor write");
    assert_eq!(writes.last().unwrap().1,Code::Conflict);
    assert_eq!(writes.last().unwrap().2,0);
    assert!(targets.iter().all(|x|w.state.objects.contains_key(
        &version_key(x))));
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    println!("S29_VERSIONED STALE_CAS root={root} \
        observed_v1_then_external_real_CAS_v2=true \
        rejected_VM_expected_v1=true no_false_memory_success=true \
        gc={gc:?} no_delete=true risk1v2=true B={} step={}",
        b_gas(&w),w.state.step);
}
fn test_versioned_release_replay(){
    let (mut w,targets,root,new_hash,used)=setup_versioned_retry_world();
    let start=w.state.step;
    true_race_and_risk_one(&mut w,&targets);
    let mut copy=World::from_snapshot(&w.snapshot_json()).unwrap();
    assert_eq!(w.snapshot_json(),copy.snapshot_json());
    advance_to_true_cooldown(&mut w);
    advance_to_true_cooldown(&mut copy);
    assert_eq!(w.snapshot_json(),copy.snapshot_json());
    alter(&mut w,"/self/pins/s29-self-retry",vec![b'-';64],0);
    alter(&mut copy,"/self/pins/s29-self-retry",vec![b'-';64],0);
    assert_eq!(w.snapshot_json(),copy.snapshot_json());
    run(&mut w,64);
    run(&mut copy,64);
    assert_eq!(w.snapshot_json(),copy.snapshot_json(),
        "snapshotted pending feedback+CAS version must replay exactly");
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    verify_memory(&w,b"0",1);
    let (indexes,gc,writes)=gc_actions_since(&w,start);
    assert_eq!(indexes,2);
    assert_eq!(gc,vec![Code::Conflict,Code::Ok,Code::Ok,Code::Ok]);
    assert_eq!(writes.len(),2);
    assert!(writes.iter().all(|x|x.1==Code::Ok&&x.2>0));
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+64+1-834);
    assert!(targets.iter().all(|x|!w.state.objects.contains_key(
        &version_key(x))));
    assert_eq!(count_internal_active_switches(&w,start),0);
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(b_gas(&w),20);
    let (vm,action)=spend(&w);
    println!("S29_VERSIONED RELEASE_REPLAY root={root} \
        index_count={indexes} gc={gc:?} freed=834 \
        same_continuation_snapshot_and_audit=true no_reactivation=true \
        final_storage={} B={} VM_A={vm} Action_A={action} step={}",
        w.state.organisms[&ORGANISM_ID].storage_used,
        b_gas(&w),w.state.step);
}
fn test_versioned_metadata_guards(){
    let mut w=World::new(Config::default());
    put(&mut w,S29_RISK_KEY.into(),b"1".to_vec());
    let lookup=|w:&mut World,key:&str|w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:key.into()
    }));
    let result=lookup(&mut w,S29_OWN_META);
    assert_eq!(result.code,Code::Ok);
    assert_eq!(result.gas_charged,3);
    let obj:serde_json::Value=
        serde_json::from_slice(&result.payload).unwrap();
    assert_eq!(obj["bytes"],serde_json::json!([49]));
    assert_eq!(obj["version"],serde_json::json!(0));
    let raw=lookup(&mut w,S29_RISK_KEY);
    assert_eq!(raw.code,Code::Ok);
    assert_eq!(raw.payload,b"1");
    for bad in [
        "/sys/self-object/","/sys/self-object/../public/C/hello",
        "/sys/self-object/maintenance//risk-s29",
        "/sys/self-object/maintenance/./risk-s29"
    ]{
        assert_eq!(lookup(&mut w,bad).code,Code::BadRequest);
    }
    assert_eq!(lookup(&mut w,
        "/sys/self-object/maintenance/absent").code,Code::NotFound);
    // Trusted research fixtures only: the actor did not synthesize these
    // malicious ownership/overflow records via ordinary paid actions.
    w.state.objects.get_mut(S29_RISK_KEY).unwrap().owner=999;
    assert_eq!(lookup(&mut w,S29_OWN_META).code,Code::Denied);
    {
        let o=w.state.objects.get_mut(S29_RISK_KEY).unwrap();
        o.owner=ORGANISM_ID;
        o.version=(u32::MAX as u64)+1;
    }
    assert_eq!(lookup(&mut w,S29_OWN_META).code,Code::Quota);
    w.state.objects.get_mut(S29_RISK_KEY).unwrap().version=0;
    assert_eq!(lookup(&mut w,S29_OWN_META).code,Code::Ok);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    println!("S29_VERSIONED METADATA_GUARDS paid_3A=true \
        raw_read_unchanged=true malformed_path_denied=true \
        foreign_owner_denied=true version_overflow_quota=true \
        no_kernel_privilege_bypass=true");
}
#[test]
#[ignore="paid owned-object CAS metadata and repeated memory transitions"]
fn s29_versioned_memory_native(){
    let arm=std::env::var("OCEE_S29_VERSIONED_ARM")
        .expect("scoped frozen native experiment");
    match arm.as_str(){
        "REPEAT_CONFLICT"=>test_versioned_repeat_conflict(),
        "STALE_CAS"=>test_versioned_stale_cas(),
        "RELEASE_AND_REPLAY"=>test_versioned_release_replay(),
        "METADATA_GUARDS"=>test_versioned_metadata_guards(),
        other=>panic!("unknown versioned metadata arm {other}")
    }
}


/// Frozen S29 follow-up: an unrelated one-byte own-object write is compared
/// before and after a real paid reference-index build. No hash pin, new
/// world/VM capability, reference-index mutation, or artificial CAS state.
fn test_benign_churn_arm(arm:&str){
    let (mut w,targets,root,new_hash,used)=setup_versioned_retry_world();
    let start=w.state.step;
    let (vm_before,action_before)=spend(&w);
    let noise="/self/noise/s29-churn";
    let mut branch_replay=false;
    if arm=="BEFORE_INDEX"{
        put(&mut w,noise.into(),b"x".to_vec());
    }
    if matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"){
        // Pause only after the VM's actual charged kernel Index action.
        advance_to_true_index(&mut w);
        assert!(w.state.version_ref_index.is_some());
        put(&mut w,noise.into(),b"x".to_vec());
        assert!(w.state.version_ref_index.is_none(),
            "unrelated paid own-object write should invalidate index");
        let mut memory_persisted=false;
        for _ in 0..40{
            let outcome=w.tick_autonomous(ORGANISM_ID);
            assert!(!matches!(outcome.code,Code::Denied|Code::InvalidCode));
            if matches!(&w.audit.last().unwrap().action,
                Some(Action::Write{key,bytes,..})
                    if key==S29_RISK_KEY&&bytes==b"1"){
                assert_eq!(outcome.code,Code::Ok);
                memory_persisted=true;break;
            }
        }
        assert!(memory_persisted,
            "real stale certificate must cause Conflict and paid risk1 CAS");
        verify_memory(&w,b"1",0);
        assert_eq!(gc_actions_since(&w,start).1,vec![Code::Conflict]);
        if arm=="EPOCH_GAP"{
            let old_epoch=w.state.step/w.state.config.epoch_length;
            let continuation_before=serde_json::to_string(
                &w.state.organisms[&ORGANISM_ID].vm_continuation).unwrap();
            // The world keeps turning without this organism acting.
            // One extra tick makes the next epoch's grant real.
            while w.state.step/w.state.config.epoch_length==old_epoch{
                w.tick(None);
            }
            w.tick(None);
            assert!(w.state.step/w.state.config.epoch_length>old_epoch);
            assert_eq!(serde_json::to_string(
                &w.state.organisms[&ORGANISM_ID].vm_continuation).unwrap(),
                continuation_before,
                "the host's no-actor ticks cannot advance the VM");
            verify_memory(&w,b"1",0);
            let mut copy=World::from_snapshot(&w.snapshot_json()).unwrap();
            run(&mut w,96);
            run(&mut copy,96);
            assert_eq!(w.snapshot_json(),copy.snapshot_json(),
                "post-epoch live continuation/audit must replay exactly");
            branch_replay=true;
        }
    }
    if !branch_replay{
        run(&mut w,96);
    }
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)),"same bounded VM must reclaim all three");
    let (indexes,gc,risk_writes)=gc_actions_since(&w,start);
    let expected_gc=if matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"){
        vec![Code::Conflict,Code::Ok,Code::Ok,Code::Ok]
    }else{vec![Code::Ok,Code::Ok,Code::Ok]};
    assert_eq!(gc,expected_gc);
    assert_eq!(indexes,
        if matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"){2}else{1});
    if matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"){
        verify_memory(&w,b"0",1);
        assert_eq!(risk_writes.len(),2);
        assert_eq!(
            risk_writes.iter().map(|(bytes,code,_)|(bytes.clone(),*code))
                .collect::<Vec<_>>(),
            vec![(b"1".to_vec(),Code::Ok),(b"0".to_vec(),Code::Ok)]);
        assert!(risk_writes.iter().all(|(_,_,cost)|*cost>0));
    }else{
        assert!(!w.state.objects.contains_key(S29_RISK_KEY));
        assert!(risk_writes.is_empty());
    }
    for hash in &targets{
        assert!(!w.state.objects.contains_key(&version_key(hash)));
    }
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(w.state.objects["/self/active"].bytes,root.as_bytes());
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used+u64::from(arm!="QUIET")
            +u64::from(matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"))-834);
    assert_eq!(count_internal_active_switches(&w,start),0);
    assert_eq!(b_gas(&w),20,"original P2 service may not run twice");
    let mut index_gas=Vec::new();
    let mut gc_gas=Vec::new();
    let mut environment_gas=Vec::new();
    for event in w.audit.iter().filter(|e|e.step>=start){
        match &event.action{
            Some(Action::IndexVersionRefs{..})=>
                index_gas.push(event.result.gas_charged),
            Some(Action::ReclaimIndexedVersion{..})=>
                gc_gas.push((event.result.code,event.result.gas_charged)),
            Some(Action::Write{key,..}) if key==noise=>
                environment_gas.push(event.result.gas_charged),
            _=>{}
        }
    }
    assert_eq!(index_gas.len(),indexes);
    assert!(index_gas.iter().all(|cost|*cost>0));
    assert_eq!(environment_gas.len(),if arm=="QUIET"{0}else{1});
    if arm!="QUIET"{assert!(environment_gas[0]>0);}
    assert_eq!(gc_gas.iter().map(|x|x.0).collect::<Vec<_>>(),gc);
    assert!(gc_gas.iter().filter(|x|x.0==Code::Ok).all(|x|x.1>0));
    if matches!(arm,"AFTER_INDEX"|"EPOCH_GAP"){
        let ix=w.audit.iter().find(|e|e.step>=start&&
            matches!(e.action,Some(Action::IndexVersionRefs{..})))
            .unwrap().step;
        let write=w.audit.iter().find(|e|e.step>=start&&
            matches!(&e.action,Some(Action::Write{key,..})
                if key==noise)).unwrap().step;
        let conflict=w.audit.iter().find(|e|e.step>=start&&
            matches!(e.action,Some(Action::ReclaimIndexedVersion{..})))
            .unwrap().step;
        assert!(ix<write&&write<conflict,
            "researcher mutation must follow paid index before real GC");
    }
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    let (vm_after,action_after)=spend(&w);
    println!("S29_CHURN {arm} root={root} indexes={indexes} \
        index_A={index_gas:?} gc={gc:?} gc_A={gc_gas:?} \
        researcher_noise_A={environment_gas:?} \
        maintenance_plus_environment_VM_A={} \
        maintenance_plus_environment_Action_A={} \
        storage_delta={} B={} final_step={} final_epoch={} replay={} \
        all_834B_reclaimed=true",
        vm_after-vm_before,action_after-action_before,
        (w.state.organisms[&ORGANISM_ID].storage_used as i64)-(used as i64),
        b_gas(&w),w.state.step,
        w.state.step/w.state.config.epoch_length,branch_replay);
}
#[test]
#[ignore="paid S29 unrelated write timing and cross-epoch continuation"]
fn s29_benign_churn_native(){
    let arm=std::env::var("OCEE_S29_CHURN_ARM")
        .expect("frozen benign index churn arm");
    match arm.as_str(){
        "QUIET"|"BEFORE_INDEX"|"AFTER_INDEX"|"EPOCH_GAP"=>
            test_benign_churn_arm(&arm),
        _=>panic!("unknown benign churn arm {arm}")
    }
}
