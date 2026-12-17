use super::*;

const PERIOD: u64 = 256;
const START: u64 = 3 * PERIOD;

fn repeat(
    root: &World,
    policy: &Policy<'_>,
    permit: &Permit,
    budget: u64,
    reset: bool,
    success: bool,
) {
    let mut w = root.clone();
    assert!(w.state.step < START);
    pressure::grant(&mut w, 3, budget);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let mut prefixes = Vec::new();
    for k in 0..4 {
        if reset && k > 0 {
            w = pressure::reset_execution(&w);
            replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        }
        let start = w.audit.len();
        for _ in 0..PERIOD {
            let r = policy.step(&mut w, permit).unwrap();
            assert_eq!(r, policy.step(&mut replay, permit).unwrap());
            assert!(
                matches!(
                    r.code,
                    Code::Ok | Code::Conflict | Code::Empty | Code::NotFound | Code::Gas
                ),
                "{:?}",
                r.code
            );
            if w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        assert!(w == replay);
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, budget);
        let sends: Vec<_> = w.audit[start..]
            .iter()
            .filter_map(|e| match &e.action {
                Some(Action::Send { bytes, .. }) if e.result.code == Code::Ok => {
                    Some(bytes.clone())
                }
                _ => None,
            })
            .collect();
        let org = &w.state.organisms[&ORGANISM_ID];
        println!(
            "period budget={budget} reset={reset} k={k} step={} sends={} progress={:?} return={:?}",
            w.state.step,
            sends.len(),
            w.state.objects.get(DEFERRED).map(|o| o.version),
            org.last_return
        );
        prefixes.push(sends);
        if org.vm_continuation.as_ref().unwrap().finished {
            break;
        }
    }
    let queries = ledger(&w);
    if success {
        assert_eq!(queries, [256, 257]);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(
            &w.state.objects[VERSION_VALUE].bytes[1..],
            &1504606843u32.to_le_bytes()
        );
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key].version, 1);
        }
        let mut second = pressure::cold_start(&w);
        run(&mut second, policy, permit, true, VERSION_VALUE);
        assert!(second.audit[w.audit.len()..]
            .iter()
            .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
        assert_eq!(second.state.service_events, w.state.service_events);
    } else {
        assert_eq!(queries, [256]);
        assert_eq!(w.state.step, START + 4 * PERIOD);
        assert!(w.state.organisms[&ORGANISM_ID].last_return.is_none());
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key], root.state.objects[key]);
        }
        assert!(!w.state.objects.contains_key(DEFERRED));
        assert!(prefixes.windows(2).all(|pair| pair[0] == pair[1]));
        if budget == 14000 {
            assert!(!prefixes[0].is_empty());
        }
    }
}

#[test]
fn repeated_epoch_baseline() {
    let pack = sequence(true, true, Recovery::RebuildWrite);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid_period(&policy, PERIOD);
    std::thread::scope(|scope| {
        for (budget, reset) in [(563, true), (14000, true), (14000, false)] {
            let (w, p, a) = (&root, &policy, &permit);
            scope.spawn(move || repeat(w, p, a, budget, reset, !reset));
        }
    });
}
