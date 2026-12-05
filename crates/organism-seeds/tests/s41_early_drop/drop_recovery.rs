fn old_boot(family:Family,seed:u64)->(World,String){
    // Real pre-S40 reference: S39 HAS task fences but NO dropped-message
    // recovery. An unfenced S38 reference would legitimately B24 with
    // stale semantics and is the wrong negative control for this claim.
    let p1=s32_p1_composite_consumer();
    let p2=s32_p2_composite_consumer();
    let root=s39_task_fenced_remote_root(
        &p1.content_hash().unwrap(),&p2.content_hash().unwrap());
    let hash=root.content_hash().unwrap();
    let mut w=World::with_protocol(Config{
        seed,a_gas_per_epoch:100_000,..Config::default()
    },family,42);
    install_public_fixtures(&mut w,seed);
    for program in [p1,p2,root]{
        put(&mut w,format!("/self/versions/{}",
            program.content_hash().unwrap()),program.canonical_bytes());
    }
    put(&mut w,"/self/active".into(),hash.clone().into_bytes());
    (w,hash)
}
fn arm_count(w:&World)->usize {
    w.audit.iter().filter(|r|matches!(&r.action,
        Some(Action::ArmTaskFence{..}))).count()
}
fn wait_until_armed(w:&mut World){
    for _ in 0..12_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        if w.state.task_fences.contains_key(&ORGANISM_ID){
            let latest=w.audit.last().unwrap();
            assert!(matches!(&latest.action,Some(Action::ArmTaskFence{..})));
            assert_eq!(latest.result.code,Code::Ok);
            assert_eq!(latest.result.gas_charged,3);
            assert_eq!(arm_count(w),1);
            assert_eq!(w.state.task_fences[&ORGANISM_ID],
                w.state.probe_record.as_ref().unwrap().task_hash);
            return
        }
    }
    panic!("active VM never armed a task-version fence");
}
fn until_remote_values(w:&mut World){
    for _ in 0..12_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        if w.state.objects.contains_key(REMOTE_VALUES){return;}
    }
    panic!("candidate never generated actual B operand");
}
fn real_job_send_id(w:&mut World)->u64{
    for _ in 0..12_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode),
            "trap during specialist step={} {:?}",w.state.step,r.code);
        if let Some(a)=w.audit.last(){
            if a.result.code!=Code::Ok{continue;}
            let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
                else{continue;};
            let p=&w.state.protocol_service.as_ref().unwrap().protocol;
            if let Ok(frame)=p.decode(bytes){
                if frame.operation==Operation::RemoteEval &&
                    frame.body.len()==18 &&
                    u16::from_le_bytes(frame.body[0..2].try_into().unwrap())==4{
                    assert_eq!(a.result.payload.len(),8);
                    return u64::from_le_bytes(a.result.payload[..8].try_into().unwrap());
                }
            }
        }
    }
    panic!("no real C remote FOLD32 SEND from active specialist");
}
fn drive_bounded(w:&mut World,n:usize){
    for _ in 0..n{
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode),
            "unexpected VM trap at tick {} {:?}",w.state.step,r.code);
    }
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
}


fn recovery_diagnostics(w:&World)->String{
    let last=w.audit.iter().rev().take(16)
        .map(|a|format!("{}:{:?}:{:?}",
            a.step,
            a.action.as_ref().map(|x|match x{
                Action::Read{key,..}=>format!("Read({key})"),
                Action::Write{key,..}=>format!("Write({key})"),
                Action::Send{..}=>"Send".into(),
                Action::Exec{..}=>"Exec".into(),
                Action::Probe{..}=>"Probe".into(),
                Action::VerifyProbe{..}=>"Verify".into(),
                Action::RenewProbe{..}=>"Renew".into(),
                Action::ArmTaskFence{..}=>"Arm".into(),
                Action::FenceStatus{..}=>"Status".into(),
                Action::RestartRoot{..}=>"Restart".into(),
                _=>"Other".into(),
            }),a.result.code)).collect::<Vec<_>>();
    format!("step={} active_v={} restarts={:?} drop={} probe_count={} reg_v={:?} evidence_v={:?} next_B={} cont={:?} last_return={:?} last_actions={last:?}",
        w.state.step,w.state.objects["/self/active"].version,
        w.state.guarded_restarts,w.state.fence_drops.len(),
        w.state.probe_count,w.state.objects.get(REGISTRY).map(|x|x.version),
        w.state.objects.get(EVIDENCE).map(|x|x.version),
        b_gas(w),
        w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref()
            .map(|c|(&c.block,c.pc,c.finished)),
        w.state.organisms[&ORGANISM_ID].last_return)
}

fn recover_to_completed_b(w:&mut World){
    // A bounded P2 timeout (128 polls) and one complete relearning fit
    // within 1200 further steps. Fail immediately if the VM terminates
    // without B, retaining actual audited stage/codes for diagnosis.
    for _ in 0..1_200 {
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode),
            "bad VM recovery step {} {:?} active_v={} cont={:?}",
            w.state.step,r.code,
            w.state.objects["/self/active"].version,
            w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref()
                .map(|c|(&c.block,c.pc)));
        if b_gas(w)==24 &&
            w.state.objects["/self/active"].version==3 &&
            w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref()
                .is_some_and(|c|c.finished){break;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref()
            .is_some_and(|c|c.finished) {
            panic!("S40 terminated without new B: {}",
                recovery_diagnostics(w));
        }
    }
    assert_eq!(b_gas(w),24,"S40 recovery did not complete: {}",
        recovery_diagnostics(w));
    assert_eq!(w.state.objects["/self/active"].version,3);
    assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref()
        .is_some_and(|c|c.finished));
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}
fn actual_remote_sends(w:&World)->Vec<(u64,Vec<u8>)>{
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    w.audit.iter().filter_map(|a|{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
            else{return None};
        if a.result.code!=Code::Ok{return None}
        let Ok(frame)=decoder.decode(bytes) else{return None};
        if frame.operation!=Operation::RemoteEval ||
            frame.body.len()!=18 ||
            u16::from_le_bytes(frame.body[..2].try_into().ok()?)!=4{
            return None;
        }
        let id=u64::from_le_bytes(a.result.payload[..8].try_into().ok()?);
        Some((id,frame.body))
    }).collect()
}
fn restart_actions(w:&World)->Vec<&ocee_world_kernel::AuditRecord>{
    w.audit.iter().filter(|a|matches!(&a.action,
        Some(Action::RestartRoot{..}))).collect()
}
fn inspect_actions(w:&World)->Vec<&ocee_world_kernel::AuditRecord>{
    w.audit.iter().filter(|a|matches!(&a.action,
        Some(Action::FenceStatus{..}))).collect()
}
fn check_no_duplicate_after(w:&mut World){
    let old=w.state.service_events.iter().map(|e|e.b_gas_charged).sum::<u64>();
    assert_eq!(old,24);
    for _ in 0..300 {
        w.tick_autonomous(ORGANISM_ID);
    }
    assert_eq!(b_gas(w),24);
    assert_eq!(w.state.guarded_restarts.get(&ORGANISM_ID),Some(&1));
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}
fn ensure_drop_recovery(w:&World,old_id:u64){
    assert_eq!(w.state.guarded_restarts.get(&ORGANISM_ID),Some(&1));
    assert_eq!(w.state.fence_drops.len(),1);
    assert_eq!(w.state.fence_drops[0].message_id,old_id);
    assert_eq!(w.state.fence_drops[0].actor,ORGANISM_ID);
    assert_eq!(restart_actions(w).len(),1);
    assert_eq!(restart_actions(w)[0].result.code,Code::Ok);
    assert_eq!(restart_actions(w)[0].result.gas_charged,8);
    assert_eq!(inspect_actions(w).len(),1);
    assert_eq!(inspect_actions(w)[0].result.code,Code::Ok);
    assert_eq!(w.state.probe_count,2);
    assert_eq!(w.state.objects[EVIDENCE].version,1);
    assert_eq!(w.state.probe_record.as_ref().unwrap().receipt,
        w.state.objects[EVIDENCE].bytes);
    assert_eq!(w.state.probe_renewed_for.as_ref(),
        Some(&w.state.probe_record.as_ref().unwrap().task_hash));
    assert_eq!(w.state.task_fences[&ORGANISM_ID],
        w.state.probe_record.as_ref().unwrap().task_hash);
    assert_eq!(fourth(w),10);
    assert!(w.state.guarded_sends.is_empty());
    let sends=actual_remote_sends(w);
    assert_eq!(sends.len(),2,"one old, one newly synthesized job");
    assert_eq!(sends[0].0,old_id);
    assert_ne!(sends[1].0,old_id);
    assert_eq!(u32::from_le_bytes(sends[0].1[14..18].try_into().unwrap()),48);
    assert_eq!(u32::from_le_bytes(sends[1].1[14..18].try_into().unwrap()),10);
    assert_eq!(w.state.service_events.iter().filter(|e|e.b_gas_charged>0).count(),1);
    assert!(!w.state.service_events.iter().any(|e|
        e.request_message_id==old_id && e.b_gas_charged>0));
    assert!(w.state.service_events.iter().any(|e|
        e.request_message_id==sends[1].0 && e.b_gas_charged==24));
    assert!(w.audit.iter().any(|a|
        a.result.code==Code::Ok &&
        matches!(&a.action,Some(Action::Write{key,expected_version:Some(0),..})
            if key==REGISTRY)));
    assert!(w.audit.iter().any(|a|
        a.result.code==Code::Ok &&
        matches!(&a.action,Some(Action::Write{key,expected_version:Some(0),..})
            if key==EVIDENCE)));
    assert!(w.state.objects["/self/active"].version==3);
}


