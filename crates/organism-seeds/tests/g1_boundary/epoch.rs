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
    let (mut w, permit) = setup(policy);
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
            assert!(w.state.step < 1024);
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
        if let Some(action) = &event.action {
            let target = site(&w, action);
            let epoch = event.step / w.state.config.epoch_length;
            let node = &w.state.nodes[&NodeId::A];
            let used = node.gas_per_epoch - node.gas_available;
            if r.code == Code::Gas || target.is_some() {
                println!("target={target:?} status={:?} step={} epoch={epoch} used={used} left={} vm={} action={}",r.code,event.step,node.gas_available,r.vm_gas_charged,r.gas_charged);
            }
            if r.code == Code::Gas {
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
            } else if let Some(t) = target {
                assert_eq!(r.code, Code::Ok);
                if let Some((previous, period)) = pending.take() {
                    assert_eq!(&previous, action);
                    assert_eq!(epoch, period + 1);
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
    assert_eq!(rejected, denials);
    assert_eq!(org.last_return, Some(Value::U32(u32::from(success))));
    let bills: Vec<_> = w
        .state
        .service_events
        .iter()
        .filter(|s| s.b_gas_charged != 0)
        .map(|s| s.b_gas_charged)
        .collect();
    assert_eq!(bills, [24, 24]);
    let protocol = &w.state.protocol_service.as_ref().unwrap().protocol;
    let mut jobs = 0;
    for e in &w.audit {
        if let Some(Action::Send { bytes, .. }) = &e.action {
            if let Ok(f) = protocol.decode(bytes) {
                if f.operation == Operation::RemoteEval && f.body.len() == 18 && f.request_id != 256
                {
                    assert_eq!(f.request_id, 257);
                    assert_eq!(f.body, &w.state.objects[JOB].bytes[1..19]);
                    assert_eq!(e.result.code, Code::Ok);
                    jobs += 1;
                }
            }
        }
    }
    assert_eq!(jobs, 1);
    if success {
        assert_eq!(completed, [Query, Evidence, Publish]);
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
