//! Native epoch grants only. The organism sees ordinary action receipts.
use super::*;
use ocee_protocol_sim::Operation;

const FULL: u64 = 100000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    Query,
    Evidence,
    Publish,
}
use Site::*;

fn site(w: &World, action: &Action) -> Option<Site> {
    match action {
        Action::Send { bytes, .. } => {
            let f = w
                .state
                .protocol_service
                .as_ref()
                .unwrap()
                .protocol
                .decode(bytes)
                .ok()?;
            if f.operation == Operation::Result && f.body.is_empty() {
                assert_eq!(f.request_id, 257);
                Some(Query)
            } else {
                None
            }
        }
        Action::Write { key, .. } if key == P1_ACK => Some(Evidence),
        Action::Write { key, .. } if key == VERSION_VALUE => Some(Publish),
        _ => None,
    }
}

// Lose execution immediately after B1 is charged, leaving its ACK in transit.
fn paid(policy: &Policy<'_>) -> (World, Permit) {
    paid_period(policy, Config::default().epoch_length)
}
fn paid_period(policy: &Policy<'_>, period: u64) -> (World, Permit) {
    paid_protocol(policy, period, 24)
}
fn paid_protocol(policy: &Policy<'_>, period: u64, seed: u64) -> (World, Permit) {
    paid_before(policy, period, seed, 1024)
}

fn paid_before(policy: &Policy<'_>, period: u64, seed: u64, deadline: u64) -> (World, Permit) {
    let (mut w, permit) = setup_protocol(policy, period, seed);
    run(&mut w, policy, &permit, true, VERSION_VALUE);
    audit_job(&w, 0, 0, 0, VERSION_VALUE);
    let data = input(&w.state.objects[JOB].bytes[1..19], 1, 10);
    pressure::deliver_job(&mut w, data);
    w = pressure::cold_start(&w);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    for _ in 0..1024 {
        let events = w.state.service_events.len();
        let r = policy.step(&mut w, &permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, &permit).unwrap());
        if w.state.service_events[events..]
            .iter()
            .any(|s| s.b_gas_charged > 0)
        {
            assert!(w == replay);
            assert_eq!(w.state.pending_deliveries.len(), 1);
            assert_eq!(w.state.objects[PENDING].version, 1);
            assert_eq!(w.state.objects[P1_ACK].version, 0);
            assert!(w.state.step < deadline);
            return (pressure::reset_execution(&w), permit);
        }
    }
    panic!("no B1 charge");
}

fn trial(
    root: &World,
    policy: &Policy<'_>,
    permit: &Permit,
    grants: &[u64],
    denials: &[Site],
    success: bool,
) -> Vec<(Site, u64)> {
    exercise(
        root,
        policy,
        permit,
        grants,
        denials,
        if success { Check::Retry } else { Check::Stop },
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Retry,
    Stop,
    Cold,
    Low,
}

fn exercise(
    root: &World,
    policy: &Policy<'_>,
    permit: &Permit,
    grants: &[u64],
    denials: &[Site],
    check: Check,
) -> Vec<(Site, u64)> {
    let low = check == Check::Low;
    let cold = low || check == Check::Cold;
    let mut stalled = [0usize; 2];
    let success = check != Check::Stop;
    let mut w = root.clone();
    for (k, &amount) in grants.iter().enumerate() {
        pressure::grant(&mut w, k as u64 + 1, amount);
    }
    pressure::grant(&mut w, grants.len() as u64 + 1, FULL);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    // Delay only the first boot. From here on even empty-budget ticks go through the VM.
    while w.state.step < 1680 {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let mut costs = vec![];
    let mut rejected = vec![];
    let mut completed = vec![];
    let mut pending = None;
    let mut cuts = 0;
    let mut read_binding = false;
    for _ in 0..4096 {
        let r = policy.step(&mut w, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        let event = w.audit.last().unwrap();
        assert!(
            matches!(
                r.code,
                Code::Gas | Code::Conflict | Code::Ok | Code::Empty | Code::NotFound
            ),
            "{:?}",
            r.code
        );
        if low
            && (2048..4096).contains(&event.step)
            && r.code == Code::Gas
            && event.action.is_none()
        {
            stalled[(event.step / 1024 - 2) as usize] += 1;
        }
        if let Some(action) = &event.action {
            if let Some((previous, _)) = &pending {
                if cold {
                    if matches!(action,Action::Read{key,..} if key==PENDING && r.code==Code::Ok) {
                        read_binding = true;
                    }
                    match action {
                        Action::Send { .. } | Action::Receive { .. } => {
                            assert_ne!(site(&w, previous), Some(Publish));
                            assert!(read_binding);
                        }
                        _ => (),
                    }
                } else {
                    assert_eq!(previous, action);
                }
            }
            let target = site(&w, action);
            let epoch = event.step / w.state.config.epoch_length;
            let node = &w.state.nodes[&NodeId::A];
            let used = node.gas_per_epoch - node.gas_available;
            if r.code == Code::Gas || target.is_some() {
                println!("target={target:?} status={:?} step={} epoch={epoch} used={used} left={} vm={} action={}",r.code,event.step,node.gas_available,r.vm_gas_charged,r.gas_charged);
            }
            if r.code == Code::Gas {
                if target.is_none() {
                    println!("other refusal {:?} grants={grants:?}", action);
                }
                let t = target.expect("unexpected refusal");
                assert_eq!((r.gas_charged, r.bandwidth_charged), (0, 0));
                assert_eq!(epoch, rejected.len() as u64 + 1);
                assert_eq!(
                    w.state.objects[match t {
                        Query | Evidence => P1_ACK,
                        Publish => VERSION_VALUE,
                    }]
                    .version,
                    0
                );
                assert!(pending.replace((action.clone(), epoch)).is_none());
                rejected.push(t);
                if cold {
                    assert!(w == replay);
                    let org = &w.state.organisms[&ORGANISM_ID];
                    assert!(!org.vm_continuation.as_ref().unwrap().finished);
                    assert_eq!(
                        org.pending_feedback.as_ref().unwrap(),
                        &serde_json::to_vec(&r).unwrap()
                    );
                    let restart = pressure::cold_start(&w);
                    let fresh = &restart.state.organisms[&ORGANISM_ID];
                    assert!(
                        fresh.vm_continuation.is_none()
                            && fresh.pending_feedback.is_none()
                            && fresh.last_return.is_none()
                    );
                    assert!(w.state.objects == restart.state.objects);
                    println!("lost {t:?} at {} grants={grants:?}", event.step);
                    read_binding = false;
                    w = restart;
                    replay = World::from_snapshot(&w.snapshot_json()).unwrap();
                    continue;
                }
            } else if let Some(t) = target {
                assert_eq!(r.code, Code::Ok);
                let refetch = cold
                    && t == Query
                    && pending
                        .as_ref()
                        .is_some_and(|(a, _)| site(&w, a) == Some(Evidence));
                let extra = if low && denials != [Publish] { 2 } else { 0 };
                if refetch {
                    assert_eq!(epoch, pending.as_ref().unwrap().1 + 1 + extra);
                } else if let Some((previous, period)) = pending.take() {
                    assert_eq!(&previous, action);
                    assert_eq!(epoch, period + 1 + extra);
                }
                costs.push((t, used));
                completed.push(t);
            }
            if r.code == Code::Ok
                && matches!(action,Action::Write{key,..} if key==P1_ACK||key==COMPLETION)
            {
                assert!(w == replay);
                w = pressure::cold_start(&w);
                replay = World::from_snapshot(&w.snapshot_json()).unwrap();
                cuts += 1;
                continue;
            }
        }
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert!(w == replay);
    let org = &w.state.organisms[&ORGANISM_ID];
    println!(
        "grants={grants:?} refused={rejected:?} ok={completed:?} cuts={cuts} end={} return={:?}",
        w.state.step, org.last_return
    );
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    if low {
        println!("low {denials:?} VM stalls={stalled:?}");
        if denials != [Publish] {
            assert!(stalled.iter().all(|n| *n > 0));
        }
    }
    assert_eq!(rejected, denials);
    assert_eq!(org.last_return, Some(Value::U32(u32::from(success))));
    let queries = ledger(&w);
    let refetched = cold && denials.contains(&Evidence);
    if refetched {
        assert_eq!(queries, [256, 257, 257]);
    } else {
        assert_eq!(queries, [256, 257]);
    }
    if success {
        assert_eq!(w.state.objects[VERSION_VALUE].bytes[0], 1);
        if refetched {
            assert_eq!(completed, [Query, Query, Evidence, Publish]);
        } else {
            assert_eq!(completed, [Query, Evidence, Publish]);
        }
        assert!(pending.is_none());
        assert_eq!(cuts, 2);
        assert_eq!(
            &w.state.objects[VERSION_VALUE].bytes[1..],
            &1504606843u32.to_le_bytes()
        );
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key].version, 1);
        }
        let mut second = pressure::cold_start(&w);
        run(&mut second, policy, permit, true, VERSION_VALUE);
        assert_eq!(second.state.service_events, w.state.service_events);
        assert!(second.audit[w.audit.len()..]
            .iter()
            .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    } else {
        assert!(pending.is_some());
        assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
        if denials == [Evidence] {
            assert_eq!(completed, [Query]);
            assert_eq!(cuts, 0);
        } else {
            assert_eq!(completed, [Query, Evidence]);
            assert_eq!(cuts, 2);
        }
    }
    costs
}

#[test]
fn epoch_baseline() {
    let pack = sequence(true, true, Recovery::Tagged);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    let costs = trial(&root, &policy, &permit, &[FULL], &[], true);
    for (t, cost) in costs {
        trial(&root, &policy, &permit, &[cost - 1], &[t], t == Query);
    }
}

// Each original pair tests x==mark and x==escape, in either order.
// Preserve both exits, including rejection of an invalid escaped byte.
pub(super) fn fold_reserved(blocks: &mut Vec<Block>, include_encoders: bool) {
    for (prefix, encode) in [
        (23, false),
        (188, true),
        (270, false),
        (343, false),
        (377, true),
        (462, false),
    ] {
        if encode && !include_encoders {
            continue;
        }
        let id = |suffix: &str| format!("s{prefix}_{suffix}");
        let (first, second) = if encode {
            (id("read"), id("marker"))
        } else {
            (id("unmask"), id("validate"))
        };
        let other = blocks.remove(blocks.iter().position(|b| b.id == second).unwrap());
        let block = blocks.iter_mut().find(|b| b.id == first).unwrap();
        assert_eq!(block.params, other.params);
        let Op::EqU32(byte, a) = block.instructions.pop().unwrap().op else {
            unreachable!()
        };
        let Op::EqU32(same, b) = other.instructions.last().unwrap().op else {
            unreachable!()
        };
        assert_eq!(byte, same);
        let Terminator::Branch {
            if_true,
            true_args,
            if_false,
            ..
        } = &block.terminator
        else {
            unreachable!()
        };
        assert_eq!(if_false, &second);
        let Terminator::Branch {
            if_true: other_true,
            true_args: other_args,
            if_false: miss,
            false_args,
            ..
        } = other.terminator
        else {
            unreachable!()
        };
        assert_eq!(if_true, &other_true);
        assert_eq!(true_args, &other_args);
        block.instructions.extend([
            i(850, Op::PackByte(a)),
            i(851, Op::PackByte(b)),
            i(852, Op::Concat(850, 851)),
            i(853, Op::ConstU32(0)),
            i(854, Op::ConstU32(1)),
            i(855, Op::ConstU32(2)),
            i(856, Op::FindByteStrided(852, 853, 854, 855, byte)),
            i(857, Op::ConstU32(u32::MAX)),
            i(858, Op::EqU32(856, 857)),
        ]);
        block.terminator = branch(858, &miss, false_args, &other_true, other_args);
    }
}

#[test]
fn epoch_retry() {
    let pack = sequence(true, true, Recovery::Retry);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    let costs = trial(&root, &policy, &permit, &[FULL], &[], true);
    for (t, cost) in costs {
        trial(&root, &policy, &permit, &[cost - 1], &[t], true);
    }
}

#[test]
fn epoch_chain() {
    let pack = sequence(true, true, Recovery::Retry);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    // Fixed in advance from independent one-refusal controls.
    trial(
        &root,
        &policy,
        &permit,
        &[24261, 563, 440],
        &[Query, Evidence, Publish],
        true,
    );
}

// Re-enter only the pure construction of this write. Do not re-execute
// the previous read, send or receive. Preserve the original success edge.
pub(super) fn rebuild_write(blocks: &mut Vec<Block>, site: &str) {
    let sent = format!("{site}_receipt");
    let limit = format!("{site}_budget");
    let write = blocks.iter_mut().find(|b| b.id == site).unwrap();
    let Terminator::Yield {
        call: WorldCall::Write,
        next,
        next_args,
        ..
    } = &mut write.terminator
    else {
        unreachable!()
    };
    let destination = std::mem::replace(next, sent.clone());
    let original = write.params.clone();
    // The first two parameters (protocol bytes) already travel on both edges.
    assert_eq!(&next_args[..2], &[9103, 9100]);
    next_args.extend(original[2..].iter().map(|p| p.id));
    let mut receipt = blocks
        .iter()
        .find(|b| b.id == destination)
        .unwrap()
        .params
        .clone();
    let feedback = receipt.pop().unwrap();
    let mut accepted: Vec<_> = receipt.iter().map(|p| p.id).collect();
    accepted.push(feedback.id);
    let mut retry = vec![9103, 9100];
    for p in &original[2..] {
        let mut saved = p.clone();
        saved.id += 9800;
        retry.push(saved.id);
        receipt.push(saved);
    }
    let instructions = vec![
        i(1, literal("code")),
        i(2, Op::JsonFieldString(feedback.id, 1)),
        i(3, literal("Gas")),
        i(4, Op::EqBytes(2, 3)),
    ];
    receipt.push(feedback);
    blocks.push(Block {
        id: sent,
        params: receipt,
        instructions,
        terminator: branch(4, &limit, retry, &destination, accepted),
    });
    let body_args = original.iter().map(|p| p.id).collect();
    blocks.push(Block {
        id: limit,
        params: original,
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 16,
            body: site.into(),
            body_args,
            done: "failure".into(),
            done_args: vec![9103, 9100],
        },
    });
}

#[test]
fn epoch_rebuild() {
    let pack = sequence(true, true, Recovery::RebuildWrite);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    let control = trial(&root, &policy, &permit, &[FULL], &[], true);
    assert!(control[2].1 < 25232);
    // Choose each budget from a separate trajectory where this action succeeded.
    let mut grants = vec![control[0].1 - 1];
    for (t, cost) in control {
        let measured = trial(&root, &policy, &permit, &[cost - 1], &[t], true);
        if let Some(next) = match t {
            Query => Some(Evidence),
            Evidence => Some(Publish),
            Publish => None,
        } {
            let (_, used) = measured.into_iter().find(|(s, _)| *s == next).unwrap();
            grants.push(used - 1);
        }
    }
    trial(
        &root,
        &policy,
        &permit,
        &grants,
        &[Query, Evidence, Publish],
        true,
    );
}

#[test]
fn epoch_lost_feedback() {
    let pack = sequence(true, true, Recovery::RebuildWrite);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    std::thread::scope(|scope| {
        for (target, grant) in [(Query, 20298), (Evidence, 20846), (Publish, 21268)] {
            let (w, p, a) = (&root, &policy, &permit);
            scope.spawn(move || {
                exercise(w, p, a, &[grant], &[target], Check::Cold);
            });
        }
    });
}

#[test]
fn epoch_cold_chain() {
    let pack = sequence(true, true, Recovery::RebuildWrite);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    // Freeze the schedule before boot. No grant depends on a live VM decision.
    exercise(
        &root,
        &policy,
        &permit,
        &[20298, 20843, 21262],
        &[Query, Evidence, Publish],
        Check::Cold,
    );
}

#[test]
fn epoch_low_feedback() {
    let pack = sequence(true, true, Recovery::RebuildWrite);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid(&policy);
    std::thread::scope(|scope| {
        for (target, grant) in [(Query, 20298), (Evidence, 20846), (Publish, 21268)] {
            let (w, p, a) = (&root, &policy, &permit);
            scope.spawn(move || {
                exercise(w, p, a, &[grant, 563, 477], &[target], Check::Low);
            });
        }
    });
}

fn ledger(w: &World) -> Vec<u32> {
    let bills: Vec<_> = w
        .state
        .service_events
        .iter()
        .filter(|s| s.b_gas_charged != 0)
        .map(|s| s.b_gas_charged)
        .collect();
    assert_eq!(bills, [24, 24]);
    let protocol = &w.state.protocol_service.as_ref().unwrap().protocol;
    let mut jobs = Vec::new();
    let mut queries = Vec::new();
    for e in &w.audit {
        if let Some(Action::Send { bytes, .. }) = &e.action {
            if let Ok(f) = protocol.decode(bytes) {
                let job = f.operation == Operation::RemoteEval && f.body.len() == 18;
                let query = f.operation == Operation::Result && f.body.is_empty();
                if !job && !query {
                    continue;
                }
                if query && e.result.code == Code::Gas {
                    assert_eq!(f.request_id, 257);
                    assert!(e.result.payload.is_empty());
                    continue;
                }
                assert_eq!(e.result.code, Code::Ok);
                let id = u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                let service = w
                    .state
                    .service_events
                    .iter()
                    .find(|s| s.request_message_id == id)
                    .unwrap();
                assert!(service.diagnostic.is_none());
                if job {
                    jobs.push(f.request_id);
                    assert_eq!(service.b_gas_charged, 24);
                    if f.request_id == 257 {
                        assert_eq!(f.body, &w.state.objects[JOB].bytes[1..19]);
                    }
                } else {
                    queries.push(f.request_id);
                    assert_eq!(service.b_gas_charged, 0);
                }
            }
        }
    }
    assert_eq!(jobs, [256, 257]);

    queries
}

#[path = "progress.rs"]
pub(super) mod progress;
