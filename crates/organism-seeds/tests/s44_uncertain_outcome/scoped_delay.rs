

// Regression of the earlier genuinely red S44 global C delay=6 case.
// This entire test runs at delay 6: no resetting world delay after ACK.
#[test]
fn s45_global_six_step_delay_validates_real_b_and_result_once(){
    let mut w=boot_s45(6);
    finish(&mut w);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)),
        "global6: b={} outcomes={:?} counters={:?} tail={:?}",
        b_total(&w),outcomes(&w),
        w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().map(|c|&c.loop_counters),
        w.audit.iter().rev().take(8)
            .map(|a|format!("{:?}:{:?}",a.action,a.result.code))
            .collect::<Vec<_>>());
    assert_eq!(b_total(&w),24);
    assert!(w.state.guarded_restarts.is_empty());
    let cont=w.state.organisms[&ORGANISM_ID].vm_continuation
        .as_ref().unwrap();
    let global=cont.loop_counters.get("s45_result_retry").copied().unwrap_or(0);
    assert!(global>0 && global<=896,"global scoped wait must be used");
    assert!(cont.loop_counters.keys()
        .filter(|k|k.starts_with("s45_result_retry:")).count()>1,
        "distinct RESULT opcode hypotheses must have separate budgets");
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let mut remote=Vec::new();
    let mut result=Vec::new();
    for a in &w.audit{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
            else{continue};
        if a.result.code!=Code::Ok{continue;}
        let Ok(frame)=decoder.decode(bytes)else{continue};
        let id=u64::from_le_bytes(a.result.payload[..8].try_into().unwrap());
        match frame.operation{
            Operation::RemoteEval if frame.body.len()==18=>remote.push(id),
            Operation::Result=>result.push(id),
            _=>(),
        }
    }
    assert_eq!(remote.len(),1,"no second B request is allowed");
    assert!(!result.is_empty());
    let confirmed=w.audit.iter().filter_map(|a|match &a.action{
        Some(Action::ConfirmResponseFor{request_id,..})
            if a.result.code==Code::Ok=>Some(*request_id),
        _=>None,
    }).collect::<Vec<_>>();
    assert!(confirmed.contains(&remote[0]));
    assert!(result.iter().any(|id|confirmed.contains(id)));
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}

#[test]
fn s45_baseline_two_step_latency_keeps_correct_result(){
    let mut w=boot_s45(2);
    finish(&mut w);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    assert_eq!(b_total(&w),24);
    assert!(w.state.guarded_restarts.is_empty());
    let actual=u32::from_le_bytes(w.state.objects[
        "/self/results/p2-job0/value_le"].bytes[..4].try_into().unwrap());
    let operands=w.state.objects[REMOTE_VALUES].bytes.chunks_exact(4)
        .map(|x|u32::from_le_bytes(x.try_into().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(actual,fold32(&operands).unwrap());
}

#[test]
fn s45_global_six_step_delay_and_real_task_drop_relearns_exactly_once(){
    let mut w=boot_s45(6);
    let old_id=actual_job_id(&mut w);
    // The initial request is already a genuine C-bound SEND. Change the
    // public task before delayed C execution: it MUST be fenced at B0.
    let task=w.state.objects.get_mut(DEPTH_TASK).expect("public task");
    let mut changed:TransformTask=serde_json::from_slice(&task.bytes).unwrap();
    changed.task_id="s37-changed-rule-v2".into();
    for example in &mut changed.examples{
        example.output=2*example.input.len() as u32;
    }
    task.bytes=serde_json::to_vec(&changed).unwrap();
    task.version+=1;
    finish(&mut w);
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)),
        "global6+drift: B={} drops={:?} restarts={:?} pending={:?}",
        b_total(&w),w.state.fence_drops,w.state.guarded_restarts,
        w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().map(|c|&c.loop_counters));
    assert_eq!(w.state.fence_drops.len(),1);
    assert_eq!(w.state.fence_drops[0].message_id,old_id);
    assert_eq!(w.state.guarded_restarts.get(&ORGANISM_ID),Some(&1));
    assert_eq!(b_total(&w),24);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let remote_sends=w.audit.iter().filter_map(|record|{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&record.action
            else{return None};
        if record.result.code!=Code::Ok{return None}
        let Ok(frame)=decoder.decode(bytes)else{return None};
        if frame.operation!=Operation::RemoteEval || frame.body.len()!=18{
            return None;
        }
        Some(u64::from_le_bytes(record.result.payload[..8]
            .try_into().unwrap()))
    }).collect::<Vec<_>>();
    assert_eq!(remote_sends.len(),2,"old fenced then fresh new job");
    assert_eq!(remote_sends[0],old_id);
    assert_ne!(remote_sends[0],remote_sends[1]);
    let actual_new=remote_sends[1];
    assert!(outcomes(&w).iter().any(|r|r.request_id==old_id &&
        r.state==RequestState::Dropped));
    assert_eq!(w.audit.iter().filter(|a|matches!(&a.action,
        Some(Action::RestartRootFor{request_id,..})
            if *request_id==old_id) && a.result.code==Code::Ok).count(),1);
    assert!(w.audit.iter().any(|a|matches!(&a.action,
        Some(Action::ConfirmResponseFor{request_id,..})
            if *request_id==actual_new) && a.result.code==Code::Ok));
    assert!(!w.audit.iter().any(|a|matches!(&a.action,
        Some(Action::ConfirmResponseFor{request_id,..})
            if *request_id==old_id) && a.result.code==Code::Ok));
    assert_eq!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count(),1);
    let actual=u32::from_le_bytes(w.state.objects[
        "/self/results/p2-job0/value_le"].bytes[..4].try_into().unwrap());
    let operands=w.state.objects[REMOTE_VALUES].bytes.chunks_exact(4)
        .map(|x|u32::from_le_bytes(x.try_into().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(actual,fold32(&operands).unwrap());
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}

#[test]
fn s45_delayed_phase2_forged_reply_fails_closed_after_real_b(){
    let mut w=boot_s45(6);
    let mut result_send_id=None;
    for _ in 0..12_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        let Some(record)=w.audit.last()else{continue};
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&record.action
            else{continue};
        if record.result.code!=Code::Ok{continue}
        let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
        let Ok(frame)=decoder.decode(bytes)else{continue};
        if frame.operation==Operation::Result{
            result_send_id=Some(u64::from_le_bytes(record.result.payload[..8]
                .try_into().unwrap()));
            break;
        }
    }
    let result_send_id=result_send_id.expect("P2 must send a real RESULT opcode candidate");
    assert_eq!(b_total(&w),24,"B completed before RESULT exploration");
    // Researcher-only untrusted injection into the actual phase2 mailbox.
    // Delivery by Receive is NOT evidence of a legitimate service event.
    let forged=ocee_world_kernel::Message{
        id:u64::MAX-8,actor:ORGANISM_ID,
        source:NodeId::C,destination:NodeId::A,
        bytes:vec![0xde,0xad,0xbe,0xef],
        sent_step:w.state.step,deliver_step:w.state.step,
        sequence_no:u64::MAX-8,
    };
    w.state.mailboxes.entry(NodeId::A).or_default().insert(0,forged);
    finish(&mut w);
    assert!(w.audit.iter().any(|a|matches!(&a.action,
        Some(Action::ConfirmResponseFor{request_id,..})
            if *request_id==result_send_id) && a.result.code==Code::Conflict),
        "S43B confirmation must reject unowned reply inside S45");
    assert_eq!(b_total(&w),24);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(!w.state.objects.contains_key(
        "/self/results/p2-job0/value_le"),
        "forged RESULT must not produce a success artifact");
    assert_ne!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}

#[test]
fn s45_eight_step_delay_exploratory_liveness_boundary_and_causal_safety(){
    // Exploratory boundary probe: delay 8 is beyond the previously
    // certified delay-6 positive control. Never turn failure into success.
    let mut w=boot_s45(8);
    finish(&mut w);
    let returned=w.state.organisms[&ORGANISM_ID].last_return.clone();
    let b=b_total(&w);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let remote_ids=w.audit.iter().filter_map(|a|{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
            else{return None};
        if a.result.code!=Code::Ok{return None}
        let Ok(frame)=decoder.decode(bytes)else{return None};
        if frame.operation!=Operation::RemoteEval || frame.body.len()!=18{
            return None;
        }
        Some(u64::from_le_bytes(a.result.payload[..8].try_into().unwrap()))
    }).collect::<Vec<_>>();
    let cont=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
    let result_waits=cont.loop_counters.get("s45_result_retry")
        .copied().unwrap_or(0);
    println!("S45_DELAY_BOUNDARY delay=8 return={returned:?} b={b} remote_ids={remote_ids:?} result_waits={result_waits} restarts={:?}",
        w.state.guarded_restarts);
    assert!(result_waits<=896,"aggregate bounded budget exceeded");
    assert!(remote_ids.len()<=1,"cannot replay a potentially committed B request");
    assert!(b<=24,"B charged more than once");
    assert!(w.state.guarded_restarts.is_empty());
    if returned==Some(Value::U32(1)){
        assert_eq!(b,24,"success must have real paid B");
        assert_eq!(remote_ids.len(),1);
        let actual=u32::from_le_bytes(w.state.objects[
            "/self/results/p2-job0/value_le"].bytes[..4].try_into().unwrap());
        let operands=w.state.objects[REMOTE_VALUES].bytes.chunks_exact(4)
            .map(|x|u32::from_le_bytes(x.try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(actual,fold32(&operands).unwrap());
    }else{
        assert!(!w.state.objects.contains_key(
            "/self/results/p2-job0/value_le"),
            "unsuccessful path cannot write a claimed successful RESULT");
    }
}

#[test]
fn s45_protocol_seed_paired_ablation_at_global_eight_step_delay(){
    // Exploratory, PRE-FIXED paired seeds. Only the privileged P2
    // protocol seed differs, never the world task, VM capabilities,
    // delay, budgets or the service evaluator. Both arms run on each
    // instance; no success is assumed from a green safety-only test.
    for protocol_seed in [17_u64,93_u64]{
        for (arm,p2,root) in [
            ("S44",s44_p2_causal_wait_consumer(),s44_outcome_aware_root()),
            ("S45",s45_p2_scoped_result_wait(),s45_scoped_result_root())
        ]{
            let program_hash=p2.content_hash().expect("exact frozen P2 graph");
            let mut w=boot_with_protocol_seed(8,protocol_seed,p2,root);
            finish(&mut w);
            let last=w.state.organisms[&ORGANISM_ID].last_return.clone();
            let b=b_total(&w);
            let decoder=&w.state.protocol_service.as_ref()
                .expect("P2 service").protocol;
            let remote=w.audit.iter().filter_map(|a|{
                let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
                    else{return None};
                if a.result.code!=Code::Ok{return None;}
                let Ok(frame)=decoder.decode(bytes)else{return None};
                if frame.operation!=Operation::RemoteEval ||
                    frame.body.len()!=18{return None;}
                Some(u64::from_le_bytes(a.result.payload[..8]
                    .try_into().unwrap()))
            }).collect::<Vec<_>>();
            let confirmations=w.audit.iter().filter_map(|a|match &a.action{
                Some(Action::ConfirmResponseFor{request_id,..})
                    if a.result.code==Code::Ok=>Some(*request_id),
                _=>None,
            }).collect::<Vec<_>>();
            let continuation=w.state.organisms[&ORGANISM_ID]
                .vm_continuation.as_ref().unwrap();
            let s23_wait=continuation.loop_counters.get("s23_receive_retry")
                .copied().unwrap_or(0);
            let s45_wait=continuation.loop_counters.get("s45_result_retry")
                .copied().unwrap_or(0);
            let success=last==Some(Value::U32(1));
            println!(
                "S45_PAIRED_ABLATION protocol_seed={protocol_seed} arm={arm} \
                 delay=8 success={success} return={last:?} B={b} \
                 remote_ids={remote:?} confirmed={confirmations:?} \
                 s23_wait={s23_wait} s45_wait={s45_wait} \
                 step={} hash={program_hash} restarts={:?}",
                w.state.step,w.state.guarded_restarts);
            assert!(b<=24,"B cannot be charged twice in any arm");
            assert!(remote.len()<=1,
                "an unconfirmed successful B request must not be resent");
            assert!(w.state.guarded_restarts.is_empty(),
                "no task drift was introduced in this experiment");
            assert!(s23_wait<=128);
            assert!(s45_wait<=896);
            if success{
                assert_eq!(b,24,"success requires true B resources");
                assert_eq!(remote.len(),1,"one real REMOTE_EVAL required");
                assert!(confirmations.contains(&remote[0]),
                    "success requires a C-sourced actual ACK");
                let result=u32::from_le_bytes(w.state.objects[
                    "/self/results/p2-job0/value_le"].bytes[..4]
                    .try_into().unwrap());
                let operands=w.state.objects[REMOTE_VALUES].bytes
                    .chunks_exact(4)
                    .map(|x|u32::from_le_bytes(x.try_into().unwrap()))
                    .collect::<Vec<_>>();
                assert_eq!(result,fold32(&operands).unwrap());
            }else{
                assert!(!w.state.objects.contains_key(
                    "/self/results/p2-job0/value_le"),
                    "a failed arm cannot leave a claimed successful RESULT");
            }
            assert_eq!(w.state_hash(),
                World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
        }
    }
}


#[test]
fn s45_phase0_scoped_wait_restores_two_fixed_protocol_seed_regressions(){
    // Post-failure development regression: seeds 17 and 93 were
    // PREDECLARED in the paired-ablation snapshot 519f9ccb. That
    // frozen S44/S45 comparison genuinely returned 0/4 successes
    // before Phase0 waiting was changed. Never reclassify it.
    for protocol_seed in [17_u64,93_u64]{
        let mut w=boot_with_protocol_seed(8,protocol_seed,
            s45_p2_scoped_result_wait(),s45_scoped_result_root());
        finish(&mut w);
        let ret=w.state.organisms[&ORGANISM_ID].last_return.clone();
        let counters=w.state.organisms[&ORGANISM_ID]
            .vm_continuation.as_ref().unwrap().loop_counters.clone();
        let phase0=counters.get("s45_remote_retry").copied().unwrap_or(0);
        let phase2=counters.get("s45_result_retry").copied().unwrap_or(0);
        let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
        let remote=w.audit.iter().filter_map(|record|{
            let Some(Action::Send{destination:NodeId::C,bytes,..})
                =&record.action else{return None};
            if record.result.code!=Code::Ok{return None};
            let Ok(frame)=decoder.decode(bytes)else{return None};
            if frame.operation!=Operation::RemoteEval ||
                frame.body.len()!=18{return None};
            Some(u64::from_le_bytes(record.result.payload[..8]
                .try_into().unwrap()))
        }).collect::<Vec<_>>();
        let result_ids=w.audit.iter().filter_map(|record|{
            let Some(Action::Send{destination:NodeId::C,bytes,..})
                =&record.action else{return None};
            if record.result.code!=Code::Ok{return None};
            let Ok(frame)=decoder.decode(bytes)else{return None};
            if frame.operation!=Operation::Result{return None};
            Some(u64::from_le_bytes(record.result.payload[..8]
                .try_into().unwrap()))
        }).collect::<Vec<_>>();
        let confirmed=w.audit.iter().filter_map(|record|match &record.action{
            Some(Action::ConfirmResponseFor{request_id,..})
                if record.result.code==Code::Ok=>Some(*request_id),
            _=>None,
        }).collect::<Vec<_>>();
        println!("S45_PHASE0_REGRESSION protocol_seed={protocol_seed} \
            delay=8 return={ret:?} B={} remote_ids={remote:?} \
            phase0_wait={phase0} phase2_wait={phase2} \
            confirmed={confirmed:?} step={}",
            b_total(&w),w.state.step);
        assert!(phase0>0 && phase0<=896,
            "the previously shared Phase0 wait must use scoped budget");
        assert!(phase2<=896);
        assert_eq!(w.state.guarded_restarts.len(),0);
        assert_eq!(b_total(&w),24,
            "one real successful B commit only");
        assert_eq!(ret,Some(Value::U32(1)),
            "the previously failing fixed P2 seed must now succeed");
        assert_eq!(remote.len(),1,"B request cannot be blindly resent");
        assert_eq!(w.state.service_events.iter()
            .filter(|e|e.b_gas_charged>0).count(),1);
        assert!(confirmed.contains(&remote[0]));
        assert!(result_ids.iter().any(|id|confirmed.contains(id)),
            "actual RESULT candidate must have C-backed reply confirmation");
        let actual=u32::from_le_bytes(w.state.objects[
            "/self/results/p2-job0/value_le"].bytes[..4].try_into().unwrap());
        let operands=w.state.objects[REMOTE_VALUES].bytes.chunks_exact(4)
            .map(|x|u32::from_le_bytes(x.try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(actual,fold32(&operands).unwrap());
        assert_eq!(w.state_hash(),
            World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
    }
}
