fn s41_slow_s40_boot(seed:u64)->(World,String){
    // Exact same world seed, task, P1 specialist and initial quotas.
    // Only the P2 failure detector differs: S40 waits 128 polls.
    let p1=s40_p1_consumer();
    let p2=s40_p2_recovery_consumer();
    let root=s40_dropped_recovery_root();
    let hash=root.content_hash().unwrap();
    let mut w=World::with_protocol(Config{
        seed,a_gas_per_epoch:100_000,..Config::default()
    },Family::P2,42);
    install_public_fixtures(&mut w,seed);
    for p in [p1,p2,root]{
        put(&mut w,format!("/self/versions/{}",
            p.content_hash().unwrap()),p.canonical_bytes());
    }
    put(&mut w,"/self/active".into(),hash.clone().into_bytes());
    (w,hash)
}
fn wait_delta(w:&World)->u64{
    let drop=w.state.fence_drops.first().expect("real S39 dropped request");
    let restart_records=restart_actions(w);
    let reboot=restart_records.first().expect("VM-requested root restart");
    assert!(reboot.step>drop.step);
    reboot.step-drop.step
}
fn paid_statuses(w:&World)->Vec<&ocee_world_kernel::AuditRecord>{
    let out=inspect_actions(w);
    assert!(!out.is_empty(),"P2 genuinely inspected kernel failure status");
    for a in &out{
        assert!(matches!(a.result.code,Code::Empty|Code::Ok));
        assert_eq!(a.result.gas_charged,1,
            "even negative drop-status queries have visible A cost");
    }
    out
}
fn accepted_once(w:&World,old_id:u64){
    assert_eq!(w.state.guarded_restarts.get(&ORGANISM_ID),Some(&1));
    assert_eq!(w.state.fence_drops.len(),1);
    assert_eq!(w.state.fence_drops[0].message_id,old_id);
    assert_eq!(w.state.fence_drops[0].actor,ORGANISM_ID);
    assert_eq!(restart_actions(w).len(),1);
    assert_eq!(restart_actions(w)[0].result.code,Code::Ok);
    assert_eq!(restart_actions(w)[0].result.gas_charged,8);
    assert!(paid_statuses(w).iter().any(|a|a.result.code==Code::Ok));
    assert_eq!(w.state.probe_count,2);
    assert_eq!(w.state.objects[EVIDENCE].version,1);
    assert_eq!(w.state.probe_record.as_ref().unwrap().receipt,
        w.state.objects[EVIDENCE].bytes);
    assert_eq!(w.state.task_fences[&ORGANISM_ID],
        w.state.probe_record.as_ref().unwrap().task_hash);
    assert_eq!(fourth(w),10);
    assert_eq!(b_gas(w),24);
    assert!(w.state.guarded_sends.is_empty());
    let sent=actual_remote_sends(w);
    assert_eq!(sent.len(),2);
    assert_eq!(sent[0].0,old_id);
    assert_ne!(sent[0].0,sent[1].0);
    assert_eq!(u32::from_le_bytes(sent[0].1[14..18].try_into().unwrap()),48);
    assert_eq!(u32::from_le_bytes(sent[1].1[14..18].try_into().unwrap()),10);
    assert!(!w.state.service_events.iter().any(|e|
        e.request_message_id==old_id && e.b_gas_charged>0));
    assert_eq!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count(),1);
    assert!(w.state.service_events.iter().any(|e|
        e.request_message_id==sent[1].0 && e.b_gas_charged==24));
    assert!(w.audit.iter().any(|a|a.result.code==Code::Ok &&
        matches!(&a.action,Some(Action::Write{key,expected_version:Some(0),..})
            if key==EVIDENCE)));
    assert!(w.audit.iter().any(|a|a.result.code==Code::Ok &&
        matches!(&a.action,Some(Action::Write{key,expected_version:Some(0),..})
            if key==REGISTRY)));
    assert_eq!(w.state.objects["/self/active"].version,3);
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}

#[test]
fn s41_p2_first_empty_detects_real_drop_faster_than_s40_timeout_and_keeps_b_once(){
    let (mut fast,root)=boot(Family::P2,55,true,true);
    let (mut slow,_)=s41_slow_s40_boot(55);
    // Unknown names invented for this experiment are NOT in S40's
    // five-entry hard-coded cleanup list; S41 must expire these by
    // namespace while preserving unrelated durable records.
    let transient=[
        ("/self/results/s41-new-prediction",vec![1,7,1]),
        ("/self/work/s41-new-temp",vec![9,9,9,9]),
        ("/self/discoveries/s41-new-kind",vec![8,8]),
    ];
    for (key,value) in &transient {
        put(&mut fast,(*key).into(),value.clone());
    }
    let durable=[
        ("/self/notes/s41-remember",vec![5,6,7]),
        ("/self/evidence/s41-independent",vec![3,1,4]),
        ("/self/workbench/s41-prefix-not-match",vec![2,7]),
    ];
    for (key,value) in &durable{
        put(&mut fast,(*key).into(),value.clone());
    }
    let old_id=real_job_send_id(&mut fast);
    let control_id=real_job_send_id(&mut slow);
    assert_eq!(b_gas(&fast),0);
    assert_eq!(b_gas(&slow),0);
    change_world_task_rule(&mut fast);
    change_world_task_rule(&mut slow);
    recover_to_completed_b(&mut fast);
    recover_to_completed_b(&mut slow);
    accepted_once(&fast,old_id);
    accepted_once(&slow,control_id);
    real_b(&fast,Family::P2);
    real_b(&slow,Family::P2);
    let fast_latency=wait_delta(&fast);
    let slow_latency=wait_delta(&slow);
    assert!(fast_latency+40<slow_latency,
        "S41 early poll must beat S40 128-Receive wait: early={fast_latency} slow={slow_latency}");
    for (key,_) in &transient{
        assert!(!fast.state.objects.contains_key(*key),
            "new, unlisted ephemeral state must be invalidated");
    }
    for (key,value) in &durable{
        assert_eq!(&fast.state.objects[*key].bytes,value,
            "non-ephemeral durable self data must survive restart");
    }
    assert_eq!(fast.state.objects[REGISTRY].version,1);
    assert_eq!(fast.state.objects[EVIDENCE].version,1);
    let persisted=fast.state.objects.iter()
        .filter(|(_,o)|o.owner==ORGANISM_ID)
        .map(|(_,o)|o.bytes.len() as u64).sum::<u64>();
    assert_eq!(fast.state.organisms[&ORGANISM_ID].storage_used,persisted);
    let denied=fast.tick(Some(Action::RestartRoot{actor:ORGANISM_ID}));
    assert_eq!(denied.code,Code::Quota);
    check_no_duplicate_after(&mut fast);
    println!("S41 early real drop→RestartRoot: {} ticks vs S40 {} ticks; P2 early total A={} ticks={} vs slow A={} ticks={}; oldB0/newB24; root={}",
        fast_latency,slow_latency,a_gas(&fast),fast.state.step,
        a_gas(&slow),slow.state.step,root);
}

#[test]
fn s41_p1_donor_preserved_and_p2_early_repair_imported_v1_code(){
    let (mut donor,root)=boot(Family::P1,1,true,true);
    run_until_switch_or_end(&mut donor);
    let (hash,program)=stored(&donor);
    let (mut target,root2)=boot(Family::P2,55,true,true);
    assert_eq!(root,root2,"same frozen initial root for P1/P2");
    let import_cost=import(&mut target,&hash,&program,REGISTRY);
    let old_id=real_job_send_id(&mut target);
    assert_eq!(stored(&target).0,hash);
    change_world_task_rule(&mut target);
    recover_to_completed_b(&mut target);
    accepted_once(&target,old_id);
    assert_ne!(stored(&target).0,hash);
    assert_eq!(target.state.objects[REGISTRY].version,1);
    finish(&mut donor);real_b(&donor,Family::P1);
    real_b(&target,Family::P2);
    assert!(wait_delta(&target)<40,
        "early detector must not need a 128-poll timeout");
    println!("S41 imported P1 v1 tool restored via early P2 signal: import_A={} target_A={} target_ticks={} donor_A={} B_each24",
        import_cost,a_gas(&target),target.state.step,a_gas(&donor));
}

#[test]
fn s41_no_drop_status_charged_but_no_spurious_restart_or_loss(){
    let (mut w,_)=boot(Family::P2,55,true,true);
    let probe=w.tick(Some(Action::FenceStatus{actor:ORGANISM_ID}));
    assert_eq!(probe.code,Code::Empty);
    assert_eq!(probe.gas_charged,1);
    let denied=w.tick(Some(Action::RestartRoot{actor:ORGANISM_ID}));
    assert_eq!(denied.code,Code::Denied);
    run_until_switch_or_end(&mut w);finish(&mut w);
    real_b(&w,Family::P2);
    assert!(w.state.fence_drops.is_empty());
    assert!(w.state.guarded_restarts.is_empty());
    assert_eq!(restart_actions(&w).len(),1,
        "only explicit denied research preflight, no active VM restart");
    assert_eq!(restart_actions(&w)[0].result.code,Code::Denied);
    assert_eq!(w.state.objects["/self/active"].version,1);
    assert_eq!(b_gas(&w),24);
    println!("S41 healthy world A={} B24, charged negative query, never restarts",
        a_gas(&w));
}

#[test]
fn s41_reverted_task_stale_drop_does_not_authorize_replay(){
    let (mut w,_)=boot(Family::P2,55,true,true);
    let id=real_job_send_id(&mut w);
    let original=w.state.objects[DEPTH_TASK].clone();
    change_world_task_rule(&mut w);
    for _ in 0..40 {
        w.tick_autonomous(ORGANISM_ID);
        if w.state.fence_drops.iter().any(|e|e.message_id==id){break;}
    }
    assert_eq!(w.state.fence_drops.len(),1);
    w.state.objects.insert(DEPTH_TASK.into(),original);
    let denial=w.tick(Some(Action::RestartRoot{actor:ORGANISM_ID}));
    assert_eq!(denial.code,Code::Denied);
    // On VM's own early fault check, it may see the recorded drop
    // but the kernel must still refuse an unjustified restart.
    drive_bounded(&mut w,800);
    assert_eq!(b_gas(&w),0);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(!restart_actions(&w).iter()
        .any(|a|a.result.code==Code::Ok));
    assert_eq!(w.state.probe_count,1);
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}


#[test]
fn s42b_vm_carries_real_u64_send_receipt_through_recovery_and_b_once(){
    use ocee_organism_seeds::s42b_request_receipt::{
        s42b_explicit_request_root,s42b_p2_explicit_request_consumer,
        PENDING_REMOTE_ID,
    };
    let p1=s40_p1_consumer();
    let p2=s42b_p2_explicit_request_consumer();
    let root=s42b_explicit_request_root();
    let root_hash=root.content_hash().unwrap();
    let mut w=World::with_protocol(Config{
        seed:55,a_gas_per_epoch:100_000,..Config::default()
    },Family::P2,42);
    install_public_fixtures(&mut w,55);
    // Ensure the VM's Bytes ABI preserves all 64 bits of the real ID.
    w.state.next_sequence=(u32::MAX as u64)+100;
    for program in [p1,p2,root]{
        put(&mut w,format!("/self/versions/{}",
            program.content_hash().unwrap()),program.canonical_bytes());
    }
    put(&mut w,"/self/active".into(),root_hash.into_bytes());
    let old_id=real_job_send_id(&mut w);
    assert!(old_id>u32::MAX as u64);
    change_world_task_rule(&mut w);
    recover_to_completed_b(&mut w);
    assert_eq!(b_gas(&w),24);
    assert_eq!(w.state.guarded_restarts.get(&ORGANISM_ID),Some(&1));
    let statuses=w.audit.iter().filter_map(|a|match &a.action{
        Some(Action::FenceStatusFor{request_id,..})=>Some((a,*request_id)),
        _=>None,
    }).collect::<Vec<_>>();
    assert!(!statuses.is_empty(),"active VM must use explicit ID status");
    assert!(statuses.iter().all(|(a,id)|*id==old_id &&
        a.result.gas_charged==1));
    assert!(statuses.iter().any(|(a,_)|a.result.code==Code::Ok));
    let restarts=w.audit.iter().filter_map(|a|match &a.action{
        Some(Action::RestartRootFor{request_id,..})=>Some((a,*request_id)),
        _=>None,
    }).collect::<Vec<_>>();
    assert_eq!(restarts.len(),1);
    assert_eq!(restarts[0].1,old_id);
    assert_eq!(restarts[0].0.result.code,Code::Ok);
    assert_eq!(restarts[0].0.result.gas_charged,8);
    assert!(!w.audit.iter().any(|a|matches!(&a.action,
        Some(Action::FenceStatus{..}|Action::RestartRoot{..}))),
        "S42B specialist must never fall back to actor-level recovery");
    assert_eq!(w.state.fence_drops.len(),1);
    assert_eq!(w.state.fence_drops[0].message_id,old_id);
    let sent=actual_remote_sends(&w);
    let persisted=&w.state.objects[PENDING_REMOTE_ID].bytes;
    assert_eq!(persisted.len(),8);
    assert_eq!(u64::from_le_bytes(persisted.as_slice().try_into().unwrap()),
        sent[1].0,"new attempt replaces the expired old request ID");
    assert_eq!(sent.len(),2);
    assert_eq!(sent[0].0,old_id);
    assert_ne!(sent[1].0,old_id);
    assert!(!w.state.service_events.iter().any(|e|
        e.request_message_id==old_id && e.b_gas_charged>0));
    assert_eq!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count(),1);
    assert_eq!(w.state.objects["/self/active"].version,3);
    real_b(&w,Family::P2);
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}


