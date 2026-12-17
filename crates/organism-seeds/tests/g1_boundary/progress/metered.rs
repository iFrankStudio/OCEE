// Cursor payload: candidate, sequence, last probe VM cost in units of 4 A,
// then SHA256(input || payload). HELLO scratch ends with sequence and cost.
pub(in super::super) fn metered(blocks: &mut [Block], base: u32) {
    // Seed the cost field to start at a 960 A reserve in both versions.
    assert!(matches!(base, 620 | 660));
    let prior = (960 - base) / 4;
    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    let at = load.instructions.iter().position(|x| x.id == 6).unwrap();
    load.instructions.splice(
        at..=at,
        [
            i(18, Op::ConstU32(3)),
            i(19, Op::Concat(5, 4)),
            i(6, Op::Concat(890, 19)),
        ],
    );
    edit(load, 8, Op::Slice(6, 1, 18));
    edit(load, 13, Op::Slice(6, 7, 7));
    edit(load, 15, Op::Concat(350, 20));
    let at = load.instructions.iter().position(|x| x.id == 15).unwrap();
    load.instructions.insert(
        at,
        i(
            20,
            Op::ConstBytes {
                hex: format!("00{prior:02x}"),
            },
        ),
    );

    let sent = blocks.iter_mut().find(|x| x.id == "query_sent").unwrap();
    let Terminator::Branch { false_args, .. } = &mut sent.terminator else {
        unreachable!()
    };
    let hello = false_args.iter_mut().find(|r| **r == 390).unwrap();
    let feedback = sent.params.last().unwrap().id;
    sent.instructions.extend([
        i(5, literal("vm_gas_charged")),
        i(6, Op::JsonFieldU32(feedback, 5)),
        i(7, Op::ConstU32(4)),
        i(8, Op::Div(6, 7)),
        i(9, Op::Len(*hello)),
        i(10, Op::ConstU32(1)),
        i(11, Op::Sub(9, 10)),
        i(12, Op::ReplaceByte(*hello, 11, 8)),
    ]);
    *hello = 12;

    let store = blocks.iter_mut().find(|x| x.id == "store_cursor").unwrap();
    let at = store.instructions.iter().position(|x| x.id == 6).unwrap();
    store.instructions.splice(
        at..=at,
        [
            i(14, Op::ConstU32(2)),
            i(6, Op::Sub(4, 14)),
            i(15, Op::Sub(4, 3)),
            i(16, Op::Slice(350, 15, 3)),
        ],
    );
    edit(store, 11, Op::Concat4(2, 10, 16, 9600));

    let balance = blocks.iter_mut().find(|x| x.id == "balance").unwrap();
    balance.instructions.truncate(4);
    balance.instructions.extend([
        i(5, literal("{\"a\":")),
        i(6, literal("}")),
        i(7, Op::Concat(5, 4)),
        i(8, Op::Concat(7, 6)),
        i(9, literal("a")),
        i(10, Op::JsonFieldU32(8, 9)),
        i(11, Op::Len(350)),
        i(12, Op::Sub(11, 3)),
        i(13, Op::ByteAt(350, 12)),
        i(14, Op::Add(13, 13)),
        i(15, Op::Add(14, 14)),
        i(16, Op::ConstU32(base)),
        i(17, Op::Add(15, 16)),
        i(18, Op::Div(10, 17)),
        i(19, Op::Len(9600)),
        i(20, Op::Add(18, 19)),
        i(21, Op::ConstU32(0)),
        i(22, Op::EqU32(20, 21)),
    ]);
    let Terminator::Branch { condition, .. } = &mut balance.terminator else {
        unreachable!()
    };
    *condition = 22;
}

fn search_epoch(
    w: &mut World,
    policy: &Policy<'_>,
    permit: &Permit,
) -> (Option<u64>, Vec<(u8, u64)>) {
    let start = w.audit.len();
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    for _ in 0..64 {
        let result = policy.step(w, permit).unwrap();
        assert_eq!(result, policy.step(&mut copy, permit).unwrap());
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            break;
        }
    }
    assert!(*w == copy);
    let tail = &w.audit[start..];
    let balance = tail
        .iter()
        .find(|e| matches!(e.action, Some(Action::Observe { .. })))
        .map(|e| {
            let view: serde_json::Value = serde_json::from_slice(&e.result.payload).unwrap();
            view[1].as_u64().unwrap()
        });
    let sends = tail
        .iter()
        .filter_map(|e| match &e.action {
            Some(Action::Send { bytes, .. }) => {
                assert_eq!(e.result.code, Code::Ok);
                Some((opcode(bytes, None).unwrap(), e.result.vm_gas_charged))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    (balance, sends)
}

fn sustained(strategy: Recovery, initial: u64, grant: u64, progress: bool) {
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, 18002);
    pressure::grant(&mut w, START / 64, initial);
    if initial != grant {
        pressure::grant(&mut w, START / 64 + 1, grant);
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let run_epoch = |w: &mut World| search_epoch(w, &policy, &permit);
    for epoch in 0..if progress { 20 } else { 6 } {
        w = pressure::reset_execution(&w);
        let first = w.state.objects.get(DEFERRED).map_or(16, |o| o.bytes[0]);
        let fork = (progress && initial == grant && matches!(epoch, 1 | 2 | 15)).then(|| w.clone());
        let (balance, sends) = run_epoch(&mut w);
        assert_eq!(
            w.state.nodes[&NodeId::A].gas_per_epoch,
            if epoch == 0 { initial } else { grant }
        );
        println!("meter grant={grant} epoch={epoch} first={first} balance={balance:?} sends={sends:?} ack={}",w.state.objects[P1_ACK].version);
        if let Some(root) = fork {
            let Recovery::Metered(base) = strategy else {
                unreachable!()
            };
            let base = u64::from(base);
            let threshold = base + 4 * u64::from(root.state.objects[DEFERRED].bytes[2]);
            let available = if epoch == 15 {
                vec![threshold - 1, threshold]
            } else {
                vec![base + 266]
            };
            for amount in available {
                let mut branch = root.clone();
                let quota = grant - balance.unwrap() + amount;
                pressure::grant(&mut branch, START / 64 + epoch, quota);
                let (seen, probes) = run_epoch(&mut branch);
                println!(
                    "edge amount={amount} threshold={threshold} probes={probes:?} ack={}",
                    branch.state.objects[P1_ACK].version
                );
                assert_eq!(seen, Some(amount));
                if epoch < 15 {
                    assert_eq!(probes.len(), usize::from(epoch == 1));
                }
                assert_eq!(probes.len(), usize::from(amount >= threshold));
                if amount < threshold {
                    assert_eq!(branch.state.objects[DEFERRED].bytes[0], first);
                    assert_eq!(
                        branch.state.organisms[&ORGANISM_ID].last_return,
                        Some(Value::U32(2))
                    );
                } else if first == 31 {
                    // v1 underestimated the cost of a hit. Keep the failed
                    // evidence and the duplicate lookup as a negative control.
                    assert_eq!(branch.state.objects[P1_ACK].version, u64::from(base == 660));
                    assert_eq!(ledger(&branch), [256, 257]);
                    let mut cold = pressure::reset_execution(&branch);
                    pressure::grant(&mut cold, START / 64 + epoch + 1, grant);
                    run_epoch(&mut cold);
                    if base == 620 {
                        assert_eq!(ledger(&cold), [256, 257, 257]);
                    } else {
                        assert_eq!(ledger(&cold), [256, 257]);
                        assert_eq!(
                            cold.state.organisms[&ORGANISM_ID].last_return,
                            Some(Value::U32(1))
                        );
                        check_publication(&cold, &policy, &permit);
                    }
                }
            }
        }
        if progress && w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            assert_eq!(ledger(&w), [256, 257]);
            check_publication(&w, &policy, &permit);
            return;
        }
        if w.state.objects[P1_ACK].version == 1 {
            assert!(progress && first == 31);
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].0, 31);
            continue;
        }
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(2))
        );
        let cursor = &w.state.objects[DEFERRED];
        assert_eq!(cursor.version, epoch);
        if progress {
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].0, first);
            assert_eq!(cursor.bytes[0], first + 1);
            assert_eq!(u64::from(cursor.bytes[2]), sends[0].1 / 4);
        } else {
            assert!(sends.is_empty());
            assert_eq!(cursor.bytes[0], 16);
            assert_eq!(ledger(&w), [256]);
        }
    }
    assert!(!progress, "did not finish within 20 epochs");
}

#[test]
fn metered_reserve() {
    sustained(Recovery::Metered(620), 1490, 1490, true);
    sustained(Recovery::Metered(660), 1490, 1490, true);
}

#[test]
fn metered_reserve_after_first_sample() {
    sustained(Recovery::Metered(660), 1440, 1440, false);
    sustained(Recovery::Metered(660), 1490, 1440, true);
}

#[test]
fn metered_reserve_stalls() {
    sustained(Recovery::Reserve, 1490, 1490, false);
    sustained(Recovery::Metered(620), 1321, 1321, false);
}

// The next candidate remains 16 only until the first successful probe.
// Only this unsampled prior decays. Preserve measured costs thereafter.
pub(in super::super) fn cold_reserve(blocks: &mut [Block]) {
    metered(blocks, 660);
    let store = blocks.iter_mut().find(|b| b.id == "store_cursor").unwrap();
    let at = store.instructions.iter().position(|x| x.id == 16).unwrap();
    store.instructions.splice(
        at..=at,
        [
            i(17, Op::ByteAt(350, 15)),
            i(18, Op::ConstU32(16)),
            i(19, Op::Div(18, 352)),
            // On the prior path 75 -> 72 -> 69 -> 66, in units of 4 A.
            i(20, Op::ConstU32(69)),
            i(21, Op::Div(17, 20)),
            i(22, Op::And(19, 21)),
            i(23, Op::Add(22, 22)),
            i(24, Op::Add(22, 23)),
            i(25, Op::Sub(17, 24)),
            i(16, Op::PackByte(25)),
        ],
    );
}

fn cold_trial(pack: &Bundle, seed: u64, target: u8, grant: u64) {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, seed);
    pressure::grant(&mut w, START / 64, grant);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let stalled = grant == 1321;
    let mut next = 16;
    for epoch in 0..if stalled { 6 } else { 24 } {
        w = pressure::reset_execution(&w);
        let (balance, sends) = search_epoch(&mut w, &policy, &permit);
        let org = &w.state.organisms[&ORGANISM_ID];
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, grant);
        if stalled || epoch < 3 {
            assert!(sends.is_empty());
            assert_eq!(org.last_return, Some(Value::U32(2)));
            let cursor = &w.state.objects[DEFERRED];
            assert_eq!(cursor.version, epoch);
            assert_eq!(cursor.bytes[0], 16);
            assert_eq!(cursor.bytes[2], [72, 69, 66][epoch.min(2) as usize]);
            assert!(balance.unwrap() < 960 - 12 * epoch.min(3));
            assert_eq!(ledger(&w), [256]);
        } else if next <= target {
            assert_eq!(
                sends.len(),
                1,
                "seed={seed} epoch={epoch} balance={balance:?}"
            );
            assert_eq!(sends[0].0, next);
            if next == target {
                assert_eq!(w.state.objects[P1_ACK].version, 1);
            } else {
                let cursor = &w.state.objects[DEFERRED];
                assert_eq!(cursor.bytes[0], next + 1);
                assert_eq!(u64::from(cursor.bytes[2]), sends[0].1 / 4);
                assert_eq!(org.last_return, Some(Value::U32(2)));
            }
            next += 1;
        } else {
            assert!(sends.is_empty());
        }
        if org.last_return == Some(Value::U32(1)) {
            assert_eq!(next, target + 1);
            assert_eq!(ledger(&w), [256, 257]);
            check_publication(&w, &policy, &permit);
            println!(
                "cold-reserve seed={seed} grant={grant} epochs={} step={}",
                epoch + 1,
                w.state.step
            );
            return;
        }
    }
    assert!(stalled);
}

#[test]
fn cold_reserve_matrix() {
    let pack = sequence(true, true, Recovery::ColdReserve);
    for (seed, target) in [
        (18002, 31),
        (21205, 32),
        (30077, 33),
        (64518, 34),
        (170, 35),
    ] {
        cold_trial(&pack, seed, target, 1440);
    }
}

#[test]
fn cold_reserve_floor() {
    cold_trial(
        &sequence(true, true, Recovery::ColdReserve),
        18002,
        31,
        1321,
    );
}
