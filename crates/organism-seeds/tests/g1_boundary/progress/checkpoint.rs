#[test]
fn cursor_rollover() {
    let pack = sequence(true, true, Recovery::ColdReserve);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, 18002);
    pressure::grant(&mut w, START / 64, 1321);
    pressure::grant(&mut w, START / 64 + 257, 1440);
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        copy.tick(None);
    }
    assert!(w == copy);
    for round in 1..=261 {
        w = pressure::reset_execution(&w);
        let start = w.audit.len();
        let (_, sends) = search_epoch(&mut w, &policy, &permit);
        let writes: Vec<_> = w.audit[start..]
            .iter()
            .filter(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==DEFERRED))
            .collect();
        let cursor = &w.state.objects[DEFERRED];
        if round % 50 == 0 || round >= 255 {
            println!(
                "rollover round={round} seq={} version={} sends={sends:?} writes={:?}",
                cursor.bytes[1],
                cursor.version,
                writes.iter().map(|e| e.result.code).collect::<Vec<_>>()
            );
        }
        assert_eq!(cursor.bytes[0], 16);
        assert_eq!(cursor.version, (round - 1).min(254));
        assert_eq!(cursor.bytes[1], round.min(255) as u8);
        if round <= 255 {
            assert_eq!(writes.len(), 1);
            assert_eq!(writes[0].result.code, Code::Ok);
        } else {
            assert!(writes.is_empty());
            assert!(w.audit[start..]
                .iter()
                .any(|e| e.action.is_none() && e.result.code == Code::InvalidCode));
        }
        if round <= 257 {
            assert!(sends.is_empty());
        } else {
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].0, 16);
        }
    }
    assert_eq!(ledger(&w), [256]);
}

// Preserve the last durable candidate alongside the sequence and estimate.
// A pause without a changed candidate or prior need not consume a version.
pub(in super::super) fn stable_cursor(blocks: &mut Vec<Block>) {
    // Inline the input length check into its sole predecessor to stay at
    // 128 blocks. The same conditional still precedes the input digest.
    let size = blocks.remove(blocks.iter().position(|x| x.id == "size_job").unwrap());
    let entry = blocks.iter_mut().find(|x| x.id == "delimiter").unwrap();
    assert!(matches!(&entry.terminator,Terminator::Jump{target,..} if target=="size_job"));
    entry.instructions.extend([
        i(80, Op::Len(INPUT)),
        i(81, Op::ConstU32(52)),
        i(82, Op::EqU32(80, 81)),
    ]);
    entry.terminator = size.terminator;
    let Terminator::Branch { condition, .. } = &mut entry.terminator else {
        unreachable!()
    };
    *condition = 82;

    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    edit(load, 14, Op::Concat(350, 8));
    load.instructions.retain(|x| x.id != 13);
    edit(
        load,
        20,
        Op::ConstBytes {
            hex: "10004b".into(),
        },
    );

    let store = blocks.iter_mut().find(|x| x.id == "store_cursor").unwrap();
    store.instructions.extend([
        i(26, Op::Sub(6, 3)),
        i(27, Op::ByteAt(350, 26)),
        i(28, Op::Xor(27, 352)),
        i(29, Op::Add(28, 24)),
        i(30, Op::ConstU32(0)),
        i(31, Op::EqU32(29, 30)),
    ]);
    let write = std::mem::replace(
        &mut store.terminator,
        branch(31, "pause", vec![5], "commit_cursor", vec![1, 5, 9]),
    );
    blocks.push(Block {
        id: "commit_cursor".into(),
        params: vec![b(1), b(5), n(9)],
        instructions: vec![],
        terminator: write,
    });
}
fn stable_trial(pauses: u64, warm: bool) {
    pause_trial(Recovery::StableCursor, pauses, warm);
}

fn pause_trial(strategy: Recovery, pauses: u64, warm: bool) {
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, 18002);
    let first = START / 64;
    if warm {
        pressure::grant(&mut w, first, 1490);
    }
    pressure::grant(&mut w, first + u64::from(warm), 1321);
    pressure::grant(&mut w, first + u64::from(warm) + pauses, 1440);
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        copy.tick(None);
    }
    assert!(w == copy);
    let mut next = 16;
    let mut saves = 0;
    for round in 0..pauses + 18 {
        w = pressure::reset_execution(&w);
        let paused = (u64::from(warm)..u64::from(warm) + pauses).contains(&round);
        let start = w.audit.len();
        let before = w.state.objects.get(DEFERRED).cloned();
        let (_, sends) = search_epoch(&mut w, &policy, &permit);
        let writes: Vec<_> = w.audit[start..]
            .iter()
            .filter(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==DEFERRED))
            .collect();
        let cursor = &w.state.objects[DEFERRED];
        if paused {
            assert!(sends.is_empty());
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(2))
            );
        } else if next <= 31 {
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].0, next);
            if next == 31 {
                assert_eq!(w.state.objects[P1_ACK].version, 1);
            }
            next += 1;
        } else {
            assert!(sends.is_empty());
        }
        if (paused && !warm && round < 3) || (!sends.is_empty() && next <= 31) {
            assert_eq!(writes.len(), 1);
            assert_eq!(writes[0].result.code, Code::Ok);
            assert_eq!(cursor.version, saves);
            saves += 1;
            assert_eq!(cursor.bytes[0], next);
            assert_eq!(cursor.bytes[1], saves as u8);
            let estimate = if strategy == Recovery::ReuseSample {
                assert_eq!(cursor.bytes[2], 0);
                3
            } else {
                2
            };
            if paused {
                assert_eq!(cursor.bytes[estimate], 75 - 3 * saves as u8);
            } else {
                assert_eq!(u64::from(cursor.bytes[estimate]), sends[0].1 / 4);
            }
        } else {
            assert!(writes.is_empty());
            assert_eq!(Some(cursor), before.as_ref());
        }
        if round % 50 == 0 || round == pauses {
            println!("stable round={round} saves={saves} next={next}");
        }
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            assert_eq!(next, 32);
            assert_eq!(ledger(&w), [256, 257]);
            check_publication(&w, &policy, &permit);
            println!(
                "stable pauses={pauses} warm={warm} saves={saves} end={}",
                w.state.step
            );
            return;
        }
    }
    panic!("did not finish after grant restoration");
}

#[test]
fn stable_cursor_warm() {
    stable_trial(6, true);
}

#[test]
fn stable_cursor_long() {
    stable_trial(257, false);
}

// For a different input, discard the old estimate and position. Only pass
// the sequence to the version-checked write. Missing reads are zero padded.
pub(in super::super) fn shared_cursor(blocks: &mut [Block]) {
    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    let index = load.instructions.iter().position(|x| x.id == 15).unwrap();
    load.instructions.splice(
        index..index,
        [i(21, Op::ByteAt(6, 7)), i(22, Op::ReplaceByte(20, 1, 21))],
    );
    edit(load, 15, Op::Concat(350, 22));
}

fn successor_trial(strategy: Recovery, saturated: bool) {
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, 18002);
    pressure::grant(&mut w, START / 64, 3500);
    let idle_until = |w: &mut World, end: u64| {
        let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        while w.state.step < end {
            assert_eq!(w.tick(None), replay.tick(None));
        }
        assert!(*w == replay);
    };
    idle_until(&mut w, START);
    for _ in 0..6 {
        w = pressure::reset_execution(&w);
        search_epoch(&mut w, &policy, &permit);
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            break;
        }
    }
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1))
    );
    assert_eq!(ledger(&w), [256, 257]);
    check_publication(&w, &policy, &permit);

    let epoch = w.state.step.div_ceil(64);
    pressure::grant(&mut w, epoch, FULL);
    idle_until(&mut w, epoch * 64);
    if saturated {
        let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
        let obj = &w.state.objects[DEFERRED];
        let candidate = obj.bytes[0];
        for v in obj.version..254 {
            let mut bytes = vec![candidate, (v + 2) as u8, 66];
            let digest = Sha256::new()
                .chain_update(&w.state.objects[JOB].bytes)
                .chain_update(&bytes)
                .finalize();
            bytes.extend(digest);
            let write = Action::Write {
                actor: ORGANISM_ID,
                key: DEFERRED.into(),
                bytes,
                expected_version: Some(v),
            };
            let r = w.tick(Some(write.clone()));
            assert_eq!(r, copy.tick(Some(write)));
            assert_eq!(r.code, Code::Ok);
            assert!(r.gas_charged > 0);
        }
        assert!(w == copy);
        assert_eq!(w.state.objects[DEFERRED].version, 254);
    }
    let prior = w.state.objects[DEFERRED].clone();
    assert!(prior.bytes[0] > 16);
    let data = input(&w.state.objects[JOB].bytes[1..19], 2, 11);
    pressure::deliver_job(&mut w, data);
    w = pressure::cold_start(&w);
    let start = w.audit.len();
    let events = w.state.service_events.len();
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    for _ in 0..512 {
        assert_eq!(
            policy.step(&mut w, &permit).unwrap(),
            policy.step(&mut replay, &permit).unwrap()
        );
        if w.state.service_events[events..]
            .iter()
            .any(|e| e.b_gas_charged > 0)
        {
            break;
        }
    }
    assert!(w == replay);
    if strategy == Recovery::Confirmed {
        assert_eq!(w.state.objects[P1_ACK].bytes[32], 4);
        let frames: Vec<_> = w.audit[start..]
            .iter()
            .filter_map(|e| match &e.action {
                Some(Action::Send { bytes, .. }) => {
                    assert_eq!(e.result.code, Code::Ok);
                    Some(opcode(bytes, None).unwrap())
                }
                _ => None,
            })
            .collect();
        assert_eq!(frames, [16, 17, 18, 19, 20]);
    }
    assert_eq!(w.state.objects[PENDING].version, 2);
    assert_eq!(w.state.objects[P1_ACK].version, 1);
    assert_eq!(
        w.state.service_events[events..]
            .iter()
            .filter(|e| e.b_gas_charged > 0)
            .count(),
        1
    );
    let epoch = w.state.step.div_ceil(64);
    pressure::grant(&mut w, epoch, 3500);
    idle_until(&mut w, epoch * 64);
    let legacy =
        strategy == Recovery::StableCursor || (saturated && strategy == Recovery::SharedCursor);
    let mut first = 16;
    for round in 1..=if legacy { 2 } else { 6 } {
        w = pressure::reset_execution(&w);
        let from = w.audit.len();
        let (_, sends) = search_epoch(&mut w, &policy, &permit);
        let writes: Vec<_> = w.audit[from..]
            .iter()
            .filter(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==DEFERRED))
            .collect();
        println!(
            "successor legacy={legacy} round={round} sends={sends:?} writes={:?}",
            writes.iter().map(|e| e.result.code).collect::<Vec<_>>()
        );
        assert_eq!(
            sends.iter().map(|s| s.0).collect::<Vec<_>>(),
            (first..first + sends.len() as u8).collect::<Vec<_>>()
        );
        if legacy {
            assert!(!sends.is_empty());
            if saturated {
                assert!(writes.is_empty());
                assert!(w.audit[from..]
                    .iter()
                    .any(|e| e.result.code == Code::InvalidCode));
            } else {
                assert_eq!(writes.len(), 1);
                assert_eq!(writes[0].result.code, Code::Conflict);
                assert!(matches!(
                    writes[0].action,
                    Some(Action::Write {
                        expected_version: None,
                        ..
                    })
                ));
            }
            assert_eq!(w.state.objects[DEFERRED], prior);
            assert_eq!(w.state.objects[VERSION_VALUE].version, 1);
            assert_eq!(
                w.state.service_events[events..]
                    .iter()
                    .filter(|e| e.b_gas_charged > 0)
                    .count(),
                1
            );
            continue;
        }
        first += sends.len() as u8;
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            assert_eq!(first, 32);
            audit_job(&w, start, events, 2, VERSION_VALUE);
            let mut cold = pressure::cold_start(&w);
            run(&mut cold, &policy, &permit, true, VERSION_VALUE);
            assert!(cold.audit[w.audit.len()..]
                .iter()
                .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
            assert_eq!(w.state.service_events, cold.state.service_events);
            return;
        }
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].result.code, Code::Ok);
        assert_eq!(w.state.objects[DEFERRED].version, prior.version + round);
        if matches!(
            strategy,
            Recovery::WideCursor
                | Recovery::LeanCursor
                | Recovery::ReuseSample
                | Recovery::Confirmed
        ) {
            let record = &w.state.objects[DEFERRED];
            assert_eq!(record.bytes.len(), 36);
            assert_eq!(
                u64::from(u16::from_le_bytes(record.bytes[1..3].try_into().unwrap())),
                record.version + 1
            );
        }
        assert_eq!(w.state.objects[DEFERRED].bytes[0], first);
    }
    assert!(legacy);
}

#[test]
fn successor_cursor() {
    successor_trial(Recovery::StableCursor, false);
    successor_trial(Recovery::SharedCursor, false);
}

// Wide record [candidate, seq_lo, seq_hi, estimate, digest]. On a different
// job a legacy record can supply only seq_lo, never its old estimate as hi.
pub(in super::super) fn wide_cursor(blocks: &mut [Block]) {
    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    edit(load, 18, Op::ConstU32(4));
    edit(load, 19, Op::Concat(5, 5));
    edit(
        load,
        20,
        Op::ConstBytes {
            hex: "1000004b".into(),
        },
    );
    let at = load.instructions.iter().position(|x| x.id == 15).unwrap();
    load.instructions.splice(
        at..at,
        [
            i(23, Op::Len(890)),
            i(24, Op::ConstU32(37)),
            i(25, Op::Div(23, 24)),
            i(26, Op::Add(25, 25)),
            i(27, Op::Add(26, 26)),
            i(28, Op::Concat(4, 6)),
            i(29, Op::ByteAt(28, 27)),
            i(30, Op::ReplaceByte(22, 7, 29)),
        ],
    );
    edit(load, 15, Op::Concat(350, 30));
    let store = blocks.iter_mut().find(|x| x.id == "store_cursor").unwrap();
    edit(store, 14, Op::ConstU32(3));
    let at = store.instructions.iter().position(|x| x.id == 7).unwrap();
    let mut decode = vec![
        i(32, Op::Add(6, 3)),
        i(33, Op::ByteAt(350, 32)),
        i(34, Op::ByteAt(350, 6)),
    ];
    let mut high = 33;
    for reg in 35..43 {
        decode.push(i(reg, Op::Add(high, high)));
        high = reg;
    }
    decode.push(i(7, Op::Add(34, high)));
    store.instructions.splice(at..=at, decode);
    edit(store, 10, Op::PackU16Le(8));
}

#[test]
fn successor_cursor_wide() {
    successor_trial(Recovery::SharedCursor, true);
    successor_trial(Recovery::WideCursor, true);
    successor_trial(Recovery::WideCursor, false);
}

pub(in super::super) fn lean_cursor(blocks: &mut [Block]) {
    let binding = blocks.iter_mut().find(|x| x.id == "binding").unwrap();
    // Preserve the byte order in the digest, without copying input and
    // proof into an intermediate buffer.
    edit(binding, 10, literal(""));
    edit(binding, 11, Op::Concat4(3, 31, 6, 10));
    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    load.instructions.retain(|x| x.id != 5);
    edit(
        load,
        19,
        Op::ConstBytes {
            hex: "00000000".into(),
        },
    );
    // The wide receipt is 37 bytes including its status. A legacy or
    // missing receipt must not contribute a high byte.
    edit(load, 26, Op::Sub(2, 25));
    edit(load, 27, Op::ConstU32(3));
    edit(load, 28, Op::ByteAt(6, 27));
    edit(load, 29, Op::And(28, 26));
}

#[test]
fn wide_low() {
    low_trial(Recovery::WideCursor);
    low_trial(Recovery::LeanCursor);
    successor_trial(Recovery::LeanCursor, true);
}
fn low_trial(strategy: Recovery) {
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, 18002);
    pressure::grant(&mut w, START / 64, 1440);
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        copy.tick(None);
    }
    assert!(w == copy);
    let mut next = 16;
    let mut idle = 0;
    for epoch in 1..=24 {
        w = pressure::reset_execution(&w);
        let before = w.state.objects.get(DEFERRED).cloned();
        let (balance, sends) = search_epoch(&mut w, &policy, &permit);
        let cursor = &w.state.objects[DEFERRED];
        println!(
            "wide-low epoch={epoch} next={next} balance={balance:?} sends={sends:?} cursor={:?}",
            &cursor.bytes[..4]
        );
        if !sends.is_empty() {
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].0, next);
            next += 1;
        }
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            assert!(strategy == Recovery::LeanCursor);
            assert_eq!(epoch, 20);
            assert_eq!(next, 32);
            assert_eq!(ledger(&w), [256, 257]);
            check_publication(&w, &policy, &permit);
            return;
        }
        if sends.is_empty() && Some(cursor) == before.as_ref() {
            assert!(balance.unwrap() < 660 + 4 * u64::from(cursor.bytes[3]));
            idle += 1;
            if idle == 3 {
                break;
            }
        } else {
            idle = 0;
        }
    }
    assert!(strategy == Recovery::WideCursor);
    assert_eq!(idle, 3);
    assert_eq!(next, 16);
    assert_eq!(ledger(&w), [256]);
}

#[test]
fn integrated_cursor_handoff() {
    successor_trial(Recovery::ReuseSample, false);
    successor_trial(Recovery::ReuseSample, true);
}

#[test]
fn integrated_cursor_pause() {
    pause_trial(Recovery::ReuseSample, 6, true);
    pause_trial(Recovery::ReuseSample, 257, false);
}

// Begin throttling before B1 can register or submit, unlike paid_protocol.
#[test]
fn prepayment_pressure() {
    prepayment(Recovery::ReuseSample, &[(3500, 25), (1440, 25), (1440, 22)]);
}

// Authenticate the cursor against the current task, regardless of whether
// an ACK arrived since it was saved. Never treat it as a result.
pub(in super::super) fn ack_cursor(blocks: &mut [Block]) {
    let load = blocks.iter_mut().find(|x| x.id == "load_cursor").unwrap();
    let at = load.instructions.iter().position(|x| x.id == 12).unwrap();
    load.instructions.insert(at, i(31, literal("")));
    edit(load, 12, Op::Concat4(4, 8, 11, 31));
}

#[test]
fn ack_cursor_recovery() {
    prepayment(Recovery::AckCursor, &[(1440, 28), (3500, 28)]);
}

fn prepayment(strategy: Recovery, cases: &[(u64, u64)]) {
    protocol_trial(strategy, cases, 18002, 20, 31);
}

fn protocol_trial(strategy: Recovery, cases: &[(u64, u64)], seed: u64, work: u8, target: u8) {
    bounded_trial(
        strategy,
        cases,
        seed,
        work,
        target,
        START,
        HandoffBudget::baseline(10),
    );
}

fn window_progress(w: &World, seed: u64, grant: u64, generation: u64, probes: &[u8], target: u8) {
    assert!(!probes.is_empty());
    assert_eq!(probes, (16..=target).take(probes.len()).collect::<Vec<_>>());
    let version = w.state.objects[VERSION_VALUE].version;
    println!(
        "window seed={seed} grant={grant} B{generation} count={} last={:?} version={version}",
        probes.len(),
        probes.last()
    );
    if probes.last() != Some(&target) {
        assert_eq!(version, generation - 1);
    }
}

// None keeps the existing quota across the delivery epoch and B2.
#[derive(Clone, Copy)]
struct HandoffBudget {
    change_to: Option<u64>,
    epochs: u64,
}

impl HandoffBudget {
    fn baseline(epochs: u64) -> Self {
        Self {
            change_to: Some(3500),
            epochs,
        }
    }
}

fn bounded_trial(
    strategy: Recovery,
    cases: &[(u64, u64)],
    seed: u64,
    work: u8,
    target: u8,
    begin: u64,
    budget: HandoffBudget,
) {
    println!("protocol={seed}");
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = setup_protocol(&policy, 64, seed);
    run(&mut root, &policy, &permit, true, VERSION_VALUE);
    audit_job(&root, 0, 0, 0, VERSION_VALUE);
    let data = input(&root.state.objects[JOB].bytes[1..19], 1, 10);
    pressure::deliver_job(&mut root, data);
    let mut copy = World::from_snapshot(&root.snapshot_json()).unwrap();
    assert!(root.state.step <= begin);
    while root.state.step < begin {
        root.tick(None);
        copy.tick(None);
    }
    assert!(root == copy);
    let sustained = matches!(
        strategy,
        Recovery::PriorWork
            | Recovery::Confirmed
            | Recovery::Carried
            | Recovery::Remember
            | Recovery::History
    );
    for &(grant, reset_until) in cases {
        let mut probes = Vec::new();
        let mut w = root.clone();
        pressure::grant(&mut w, begin / 64, grant);
        if !sustained {
            pressure::grant(&mut w, begin / 64 + 22, FULL);
        }
        let mut jobs = 0;
        let mut replies = Vec::new();
        for round in 1..=if sustained { reset_until } else { 28 } {
            if round <= reset_until {
                w = pressure::reset_execution(&w);
            }
            let start = w.audit.len();
            let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
            for _ in 0..64 {
                assert_eq!(
                    policy.step(&mut w, &permit).unwrap(),
                    policy.step(&mut replay, &permit).unwrap()
                );
                if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                    break;
                }
            }
            assert!(w == replay);
            let mut sent = Vec::new();
            let proto = &w.state.protocol_service.as_ref().unwrap().protocol;
            for e in &w.audit[start..] {
                let Some(Action::Send { bytes, .. }) = &e.action else {
                    continue;
                };
                if e.result.code == Code::Gas {
                    continue;
                }
                assert_eq!(e.result.code, Code::Ok);
                sent.push(opcode(bytes, None).unwrap());
                let Ok(f) = proto.decode(bytes) else { continue };
                let job = f.operation == Operation::RemoteEval && f.body.len() == 18;
                let query = f.operation == Operation::Result && f.body.is_empty();
                if !job && !query {
                    continue;
                }
                assert_eq!(f.request_id, 257);
                let id = u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                let service = w
                    .state
                    .service_events
                    .iter()
                    .find(|s| s.request_message_id == id)
                    .unwrap();
                if job {
                    assert_eq!(f.body, &w.state.objects[JOB].bytes[1..19]);
                    assert_eq!(service.b_gas_charged, 24);
                    jobs += 1;
                } else {
                    assert_eq!(service.b_gas_charged, 0);
                    replies.push(service.diagnostic);
                }
            }
            let denied = if grant == 1440 { 6 } else { 18 };
            assert_eq!(
                w.state.nodes[&NodeId::A].gas_per_epoch,
                if sustained || round <= 22 {
                    grant
                } else {
                    FULL
                }
            );
            if round == 22 && !sustained {
                assert_eq!(jobs, 0);
                assert_eq!(
                    replies,
                    vec![Some(ocee_protocol_sim::ParseError::Unauthorized); denied]
                );
                assert_eq!(w.state.objects[DEFERRED].bytes[0], 31);
                assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
            }
            if sustained {
                if round == 1 {
                    assert_eq!(jobs, 1);
                    assert_eq!(sent.first(), Some(&work));
                    assert_eq!(w.state.objects[P1_ACK].version, u64::from(grant == 3500));
                }
                probes.extend_from_slice(&sent[usize::from(round == 1)..]);
                if budget.change_to.is_none() && replies.is_empty() {
                    assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
                }
                if round == 22
                    && matches!(
                        strategy,
                        Recovery::Carried | Recovery::Remember | Recovery::History
                    )
                {
                    window_progress(&w, seed, grant, 1, &probes, target);
                }
                if strategy == Recovery::PriorWork && grant == 3500 && round > 1 {
                    assert_eq!(sent, (16..22).collect::<Vec<_>>());
                }
            }
            if round >= 22 || sustained {
                println!("prepaid seed={seed} grant={grant} round={round} reset={reset_until} sent={sent:?} jobs={jobs} queries={} ack={}",replies.len(),w.state.objects[P1_ACK].version);
            }
            if reset_until == 25 {
                if round == 23 {
                    assert_eq!(w.state.pending_deliveries.len(), 1);
                }
                if matches!(round, 24 | 25) {
                    assert_eq!(sent, (16..24).collect::<Vec<_>>());
                    assert_eq!(
                        w.state.mailboxes.values().map(|m| m.len()).sum::<usize>(),
                        1
                    );
                }
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(jobs, 1);
        assert_eq!(
            w.state
                .service_events
                .iter()
                .filter(|s| s.b_gas_charged > 0)
                .map(|s| s.b_gas_charged)
                .collect::<Vec<_>>(),
            [24, 24]
        );
        if sustained {
            if strategy == Recovery::PriorWork && grant == 3500 {
                assert!(replies.is_empty());
                assert_eq!(w.state.step, begin + 22 * 64);
                assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
            } else {
                assert_eq!(replies, [None]);
                assert_eq!(probes, (16..=target).collect::<Vec<_>>());
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(1))
                );
                println!(
                    "B1 seed={seed} grant={grant} epochs={}",
                    (w.state.step - begin).div_ceil(64)
                );
                check_publication(&w, &policy, &permit);
                if strategy == Recovery::History {
                    fixed_alias(w.clone(), &policy, &permit, seed, work, target);
                    sequential_alias(w.clone(), &policy, &permit, seed, work, target);
                    if seed == 208700 {
                        for changed in [false, true] {
                            collision_trial(w.clone(), &policy, &permit, work, target, changed);
                        }
                    }
                    handoff(
                        w.clone(),
                        &policy,
                        &permit,
                        grant,
                        true,
                        work,
                        target,
                        seed,
                        HandoffBudget {
                            change_to: None,
                            epochs: 6,
                        },
                        Some(vec![work, target]),
                    );
                    semantic_change(
                        w,
                        &policy,
                        &permit,
                        seed,
                        work,
                        target,
                        AliasReply::ScreenedSum,
                    );
                    continue;
                }
                if strategy == Recovery::Remember {
                    let mut targets = vec![target, 18];
                    if target == 63 {
                        let spec = serde_json::to_value(
                            &w.state.protocol_service.as_ref().unwrap().protocol,
                        )
                        .unwrap();
                        let codes = spec["opcodes"].as_array().unwrap();
                        targets.push(
                            (64u8..=67)
                                .find(|v| !codes.iter().any(|c| c == *v))
                                .unwrap(),
                        );
                    }
                    let mut failed = Vec::new();
                    for operation in [AliasReply::Sum32, AliasReply::Hello, AliasReply::Caps] {
                        if std::panic::catch_unwind(|| {
                            semantic_change(
                                w.clone(),
                                &policy,
                                &permit,
                                seed,
                                work,
                                target,
                                operation,
                            )
                        })
                        .is_err()
                        {
                            failed.push(operation);
                        }
                    }
                    for next in targets {
                        let changed = next != target;
                        println!("remember seed={seed} old={target} next={next}");
                        let mut fork = w.clone();
                        if changed {
                            let protocol =
                                &mut fork.state.protocol_service.as_mut().unwrap().protocol;
                            let mut spec = serde_json::to_value(&*protocol).unwrap();
                            let codes = spec["opcodes"].as_array_mut().unwrap();
                            assert_eq!(codes[3], target);
                            assert!(!codes.iter().any(|v| *v == next));
                            codes[3] = next.into();
                            *protocol = serde_json::from_value(spec).unwrap();
                        }
                        let mut expected = vec![work, target];
                        if changed {
                            expected.extend(16..=next);
                        }
                        handoff(
                            fork,
                            &policy,
                            &permit,
                            grant,
                            true,
                            work,
                            next,
                            seed,
                            HandoffBudget {
                                change_to: None,
                                epochs: if next > target {
                                    58
                                } else if changed {
                                    budget.epochs
                                } else {
                                    6
                                },
                            },
                            Some(expected),
                        );
                    }
                    assert!(failed.is_empty(), "semantic change failures: {failed:?}");
                }
                if matches!(strategy, Recovery::Confirmed | Recovery::Carried) {
                    handoff(
                        w,
                        &policy,
                        &permit,
                        grant,
                        strategy == Recovery::Carried,
                        work,
                        target,
                        seed,
                        budget,
                        None,
                    );
                }
            }
            continue;
        }
        assert_eq!(replies.pop(), Some(None));
        let denied = if grant == 1440 { 6 } else { 18 };
        assert_eq!(
            replies,
            vec![
                Some(ocee_protocol_sim::ParseError::Unauthorized);
                denied + usize::from(reset_until > 22)
            ]
        );
        if reset_until == 25 {
            assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
            assert_eq!(w.state.step, START + 28 * 64);
        } else {
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(1))
            );
            assert!(w.state.step <= START + if reset_until == 22 { 25 } else { 24 } * 64);
            check_publication(&w, &policy, &permit);
        }
    }
}
pub(in super::super) fn prior_work(blocks: &mut Vec<Block>) {
    reuse_decoder(blocks, 23);
    let end = blocks.iter_mut().find(|x| x.id == "s23_end").unwrap();
    edit(end, 25, literal(P1_ACK));
    end.terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![25],
        next: "prior".into(),
        next_args: vec![9103, 9100, 23, 24],
    };

    // Binary status, digest, width, decoded frame. Missing reads have
    // only status. Pad for safe indexing and pass through only width zero.
    blocks.push(Block {
        id: "prior".into(),
        params: vec![n(9103), n(9100), b(30), n(31), b(33)],
        instructions: vec![
            i(
                1,
                Op::ConstBytes {
                    hex: "10".repeat(35),
                },
            ),
            i(2, Op::Concat(33, 1)),
            i(3, Op::ConstU32(33)),
            i(4, Op::ByteAt(2, 3)),
            i(5, Op::ConstU32(0)),
            i(6, Op::EqU32(4, 5)),
            i(7, Op::ConstU32(34)),
            i(8, Op::Add(7, 9103)),
            i(9, Op::ConstU32(16)),
            i(32, Op::ByteAt(2, 8)),
        ],
        terminator: branch(
            6,
            "scan",
            vec![9103, 9100, 30, 31, 32],
            "scan",
            vec![9103, 9100, 30, 31, 9],
        ),
    });
}
#[test]
fn prior_work_pressure() {
    prepayment(Recovery::PriorWork, &[(1440, 22), (3500, 22)]);
}

pub(in super::super) fn confirmed(blocks: &mut [Block]) {
    // Keep the ACK on the publication path, outside the fixed-width cursor.
    let balance = blocks.iter_mut().find(|x| x.id == "balance").unwrap();
    balance.instructions.retain(|x| !matches!(x.id, 19 | 20));
    edit(balance, 22, Op::EqU32(18, 21));
    let store = blocks.iter_mut().find(|x| x.id == "store_cursor").unwrap();
    let at = store.instructions.iter().position(|x| x.id == 11).unwrap();
    store.instructions.insert(at, i(43, literal("")));
    edit(store, 11, Op::Concat4(2, 10, 16, 43));
}
#[test]
fn confirmed_pressure() {
    prepayment(Recovery::Confirmed, &[(3500, 22), (1440, 22)]);
}

#[test]
fn confirmed_fallback() {
    successor_trial(Recovery::Confirmed, false);
}

fn deliver_successor(w: &mut World, generation: u8, change_to: Option<u64>) {
    deliver_operand(w, generation, change_to, 9 + u32::from(generation));
}
fn deliver_operand(w: &mut World, generation: u8, change_to: Option<u64>, operand: u32) {
    let epoch = w.state.step.div_ceil(64);
    if let Some(next) = change_to {
        pressure::grant(w, epoch, next);
    }
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < epoch * 64 {
        assert_eq!(w.tick(None), copy.tick(None));
    }
    let data = input(&w.state.objects[JOB].bytes[1..19], generation, operand);
    pressure::deliver_job(w, data.clone());
    pressure::deliver_job(&mut copy, data);
    while w.state.step < (epoch + 1) * 64 {
        assert_eq!(w.tick(None), copy.tick(None));
    }
    assert!(*w == copy);
}

fn handoff(
    mut w: World,
    policy: &Policy<'_>,
    permit: &Permit,
    grant: u64,
    carry: bool,
    work: u8,
    target: u8,
    policy_seed: u64,
    budget: HandoffBudget,
    expected: Option<Vec<u8>>,
) {
    let mut all = Vec::new();
    if carry {
        assert_eq!(w.state.objects[P1_ACK].bytes[33], work);
    }
    let width = w.state.objects[P1_ACK].bytes[32];
    assert_eq!(width, if grant == 1440 { 4 } else { 0 });
    let quota = budget.change_to.unwrap_or(grant);
    deliver_successor(&mut w, 2, budget.change_to);
    let events = w.state.service_events.len();
    let start = w.audit.len();
    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, quota);
    for round in 1..=budget.epochs {
        w = pressure::reset_execution(&w);
        let (_, sends) = search_epoch(&mut w, policy, permit);
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, quota);
        let paid = w.state.service_events[events..]
            .iter()
            .filter(|e| e.b_gas_charged > 0)
            .count();
        println!("handoff seed={policy_seed} quota={quota} width={width} round={round} sent={sends:?} paid={paid}");
        let codes: Vec<_> = sends.iter().map(|p| p.0).collect();
        all.extend_from_slice(&codes);
        if let Some(path) = &expected {
            assert!(path.starts_with(&all), "unexpected probe sequence {all:?}");
            if round == 2 {
                assert_eq!(all, path[..2]);
            }
        }
        if budget.change_to.is_none() && !all[1..].contains(&target) {
            assert_eq!(w.state.objects[VERSION_VALUE].version, 1);
        }
        if expected.is_none()
            && carry
            && (round == 10 || (round == 28 && budget.change_to.is_none()))
        {
            window_progress(&w, policy_seed, grant, 2, &all[1..], target);
        }
        if width == 4 && !carry {
            assert_eq!(paid, 0);
            assert_eq!(w.state.objects[VERSION_VALUE].version, 1);
            if round >= 5 {
                assert_eq!(codes, [31, 16, 17]);
                assert_eq!(
                    w.state.service_events[events..]
                        .iter()
                        .filter(
                            |s| s.diagnostic == Some(ocee_protocol_sim::ParseError::Unauthorized)
                        )
                        .count(),
                    (round - 4) as usize
                );
            }
        } else {
            assert_eq!(paid, 1);
        }
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            if carry {
                assert_eq!(
                    all,
                    expected.unwrap_or_else(|| [work]
                        .into_iter()
                        .chain(16..=target)
                        .collect::<Vec<_>>())
                );
            } else {
                assert_eq!(width, 0);
                assert_eq!(round, 4);
            }
            println!("B2 seed={policy_seed} grant={grant} epochs={round}");
            audit_job(&w, start, events, 2, VERSION_VALUE);
            let mut cold = pressure::cold_start(&w);
            run(&mut cold, policy, permit, true, VERSION_VALUE);
            assert!(cold.audit[w.audit.len()..]
                .iter()
                .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
            assert_eq!(w.state.service_events, cold.state.service_events);
            return;
        }
    }
    assert!(!carry);
    assert_eq!(width, 4);
}
// Independent graph format: hash(input || width || hint || frame),
// width, hint, frame. The hint never replaces any byte of the evidence.
pub(in super::super) fn carry_work(blocks: &mut Vec<Block>) {
    reuse_decoder(blocks, 270);
    let prior = blocks.iter_mut().find(|x| x.id == "prior").unwrap();
    prior.instructions.truncate(2);
    prior
        .instructions
        .extend([i(3, Op::ConstU32(34)), i(32, Op::ByteAt(2, 3))]);
    prior.terminator = jump("scan", vec![9103, 9100, 30, 31, 32]);
    let save = blocks.iter_mut().find(|x| x.id == "result_save").unwrap();
    let Terminator::Branch { true_args, .. } = &mut save.terminator else {
        unreachable!()
    };
    true_args.push(9300);
    for (name, frame) in [("record", 9300), ("evidence", 30)] {
        let block = blocks.iter_mut().find(|x| x.id == name).unwrap();
        if name == "evidence" {
            block.params.push(b(9300));
        }
        let at = block.instructions.iter().position(|x| x.id == 10).unwrap();
        block.instructions.splice(
            at..=at,
            [
                i(11, Op::ByteAt(9300, 9103)),
                i(12, Op::PackByte(11)),
                i(13, Op::Concat(9, 12)),
                i(10, Op::Concat(13, frame)),
            ],
        );
    }
    let dispatch = blocks.iter_mut().find(|x| x.id == "dispatch").unwrap();
    dispatch.instructions.splice(
        7..8,
        [
            i(11, Op::ConstU32(2)),
            i(12, Op::Sub(6, 11)),
            i(8, Op::Slice(30, 11, 12)),
        ],
    );
    // Keep the hint in the scratch template through a query-only restart.
    let query = blocks.iter_mut().find(|x| x.id == "query_first").unwrap();
    edit(query, 1, Op::ConstU32(35));
    query.instructions.extend([
        i(13, Op::ConstU32(34)),
        i(14, Op::ByteAt(30, 13)),
        i(15, Op::ReplaceByte(8, 9103, 14)),
    ]);
    let Terminator::Yield { next_args, .. } = &mut query.terminator else {
        unreachable!()
    };
    next_args[0] = 15;
}
#[test]
fn carried_pressure() {
    prepayment(Recovery::Carried, &[(1440, 22), (3500, 22)]);
}

#[test]
fn carried_protocols() {
    for (seed, work, target) in [(300000, 19, 31), (300004, 26, 21)] {
        protocol_trial(
            Recovery::Carried,
            &[(1440, 22), (3500, 22)],
            seed,
            work,
            target,
        );
    }
}

#[test]
fn carried_distant_edge() {
    bounded_trial(
        Recovery::Carried,
        &[(3500, 28), (1440, 54)],
        208700,
        20,
        63,
        1280,
        HandoffBudget::baseline(28),
    );
}
#[test]
fn carried_distant_escape() {
    bounded_trial(
        Recovery::Carried,
        &[(3500, 28)],
        233435,
        20,
        125,
        1280,
        HandoffBudget::baseline(28),
    );
}
#[test]
fn carried_distant_last() {
    bounded_trial(
        Recovery::Carried,
        &[(3500, 28)],
        207090,
        20,
        127,
        1280,
        HandoffBudget::baseline(28),
    );
}

fn steady_trial(seed: u64, target: u8) {
    let epochs = u64::from(target - 16 + 1) + 6;
    bounded_trial(
        Recovery::Carried,
        &[(1440, epochs)],
        seed,
        20,
        target,
        1280,
        HandoffBudget {
            change_to: None,
            epochs,
        },
    );
}

#[test]
fn carried_steady_edge() {
    steady_trial(208700, 63);
}

#[test]
fn carried_steady_escape() {
    steady_trial(233435, 125);
}

#[test]
fn carried_steady_last() {
    steady_trial(207090, 127);
}

pub(in super::super) fn remember_result(blocks: &mut Vec<Block>) {
    reuse_decoder(blocks, 462);
    // The high length byte is zero for these short P1 ACKs. Only change the
    // scratch copy, never the stored frame. Width 0 means no hint.
    let query = blocks.iter_mut().find(|b| b.id == "query_first").unwrap();
    query.instructions.extend([
        i(16, Op::ByteAt(4, 9103)),
        i(17, Op::ConstU32(0)),
        i(18, Op::Div(11, 5)),
        i(19, Op::Sub(17, 18)),
        i(20, Op::And(16, 19)),
        i(21, Op::ConstU32(2)),
        i(22, Op::ReplaceByte(15, 21, 20)),
    ]);
    let Terminator::Yield { next_args, .. } = &mut query.terminator else {
        unreachable!()
    };
    next_args[0] = 22;
    let load = blocks.iter_mut().find(|b| b.id == "load_cursor").unwrap();
    // Zero is outside the candidate range. Treating 16 as durable here
    // would suppress the first fallback write after a speculative miss.
    load.instructions.retain(|i| i.id != 17);
    // Use the existing cold reserve floor before the first measurement.
    edit(
        load,
        20,
        Op::ConstBytes {
            hex: "00000042".into(),
        },
    );
    // Initial predecessor = hint - 1, or 15 for an ACK. A valid cursor
    // suppresses the hint, including after a fallback.
    load.instructions.extend([
        i(40, Op::ByteAt(9300, 7)),
        i(41, Op::Add(40, 1)),
        i(42, Op::Div(1, 41)),
        i(43, Op::Sub(2, 42)),
        i(44, Op::And(43, 352)),
        i(45, Op::Add(40, 44)),
        i(46, Op::Sub(45, 1)),
        i(47, Op::ReplaceByte(9300, 7, 2)),
    ]);
    let Terminator::Branch {
        true_args,
        false_args,
        ..
    } = &mut load.terminator
    else {
        unreachable!()
    };
    *true_args.iter_mut().find(|v| **v == 9300).unwrap() = 47;
    *false_args.last_mut().unwrap() = 46;
    let inc = blocks
        .iter_mut()
        .find(|b| b.id == "result_increment")
        .unwrap();
    // Equal candidates give a full mask, every other input gives zero.
    // As with the cursor mask, subtraction wraps in the VM.
    inc.instructions.extend([
        i(1, Op::ConstU32(2)),
        i(2, Op::ByteAt(9300, 1)),
        i(3, Op::Xor(532, 2)),
        i(4, Op::Add(3, 533)),
        i(5, Op::Div(533, 4)),
        i(6, Op::ConstU32(0)),
        i(7, Op::Sub(6, 5)),
        i(8, Op::ConstU32(16)),
        i(9, Op::Sub(534, 8)),
        i(10, Op::And(9, 7)),
        i(11, Op::Sub(534, 10)),
    ]);
    let Terminator::Yield { next_args, .. } = &mut inc.terminator else {
        unreachable!()
    };
    *next_args.last_mut().unwrap() = 11;
}
#[test]
fn remembered_edge() {
    bounded_trial(
        Recovery::Remember,
        &[(1440, 54)],
        208700,
        20,
        63,
        1280,
        HandoffBudget {
            change_to: None,
            epochs: 10,
        },
    );
}
#[test]
fn remembered_last() {
    bounded_trial(
        Recovery::Remember,
        &[(1440, 118)],
        207090,
        20,
        127,
        1280,
        HandoffBudget {
            change_to: None,
            epochs: 10,
        },
    );
}

#[derive(Clone, Copy, Debug)]
enum AliasReply {
    Hello,
    Caps,
    Sum32,
    ScreenedSum,
}

// Change only the service. The bundle, job format and prior evidence
// are shared with the unknown-opcode and unchanged controls.
fn semantic_change(
    mut w: World,
    policy: &Policy<'_>,
    permit: &Permit,
    seed: u64,
    work: u8,
    old: u8,
    operation: AliasReply,
) {
    install_alias(&mut w, operation, old);
    let sum = matches!(operation, AliasReply::Sum32);
    for generation in [2u8, 3] {
        deliver_successor(&mut w, generation, None);
        let start = w.audit.len();
        let events = w.state.service_events.len();
        let expected = if sum {
            vec![work, old]
        } else if generation == 2 {
            vec![work, old, 16, 17, 18]
        } else {
            vec![work, 18]
        };
        let mut observed = None;
        let mut sent = Vec::new();
        for round in 1..=if generation == 2 { 10 } else { 6 } {
            w = pressure::reset_execution(&w);
            let cut = w.audit.len();
            let (_, sends) = search_epoch(&mut w, policy, permit);
            assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            sent.extend(sends.iter().map(|s| s.0));
            println!("semantic seed={seed} op={operation:?} B{generation} round={round} sent={sends:?} cursor={:?}",w.state.objects.get(DEFERRED).map(|o|(o.version,o.bytes[0])));
            if (generation == 2 || sum) && round == 2 {
                observed = audit_changed_reply(&w, cut, operation, generation);
            }
            if !sent.contains(&18) && (!sum || observed.is_none()) {
                for key in [P1_ACK, COMPLETION, VERSION_VALUE] {
                    assert_eq!(w.state.objects[key].version, u64::from(generation - 1));
                }
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(sent, expected);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        if let Some((wrong, truth)) = observed.filter(|_| sum) {
            // Negative result: a successful return and durable wrong publication.
            let publication = &w.state.objects[VERSION_VALUE].bytes;
            assert_eq!(publication[0], generation);
            assert_eq!(publication[1..], wrong.to_le_bytes());
            assert_ne!(wrong, truth);
            for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
                assert_eq!(w.state.objects[key].version, u64::from(generation));
            }
            let bills: Vec<_> = w
                .state
                .service_events
                .iter()
                .map(|e| e.b_gas_charged)
                .filter(|v| *v > 0)
                .collect();
            assert_eq!(bills, vec![24; generation as usize + 1]);
            println!("false-accept seed={seed} B{generation} published={wrong} correct={truth} bills={bills:?}");
        } else {
            audit_job(&w, start, events, generation, VERSION_VALUE);
        }
        check_cold_publication(&w, policy, permit);
    }
}
fn check_cold_publication(w: &World, policy: &Policy<'_>, permit: &Permit) {
    let mut cold = pressure::cold_start(w);
    run(&mut cold, policy, permit, true, VERSION_VALUE);
    assert!(cold.audit[w.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    assert_eq!(w.state.service_events, cold.state.service_events);
    assert_eq!(
        w.state.objects[VERSION_VALUE],
        cold.state.objects[VERSION_VALUE]
    );
}

fn fixed_alias(
    mut base: World,
    policy: &Policy<'_>,
    permit: &Permit,
    seed: u64,
    work: u8,
    old: u8,
) {
    install_alias(&mut base, AliasReply::Caps, old);
    let service = base.state.protocol_service.as_mut().unwrap();
    let mut spec = serde_json::to_value(&service.protocol).unwrap();
    assert!(!spec["opcodes"].as_array().unwrap().iter().any(|v| *v == 16));
    spec["opcodes"][0] = 16.into();
    service.protocol = serde_json::from_value(spec).unwrap();
    let reference = service.clone();
    let mut reference_value = None;
    for sum in [true, false] {
        let mut w = base.clone();
        if sum {
            w.state
                .protocol_service
                .as_mut()
                .unwrap()
                .enable_p1_hello_sum();
        }
        deliver_successor(&mut w, 2, None);
        let mut sent = Vec::new();
        let mut observed = None;
        for round in 1..=10 {
            w = pressure::reset_execution(&w);
            let cut = w.audit.len();
            let (_, sends) = search_epoch(&mut w, policy, permit);
            let svc = w.state.protocol_service.as_ref().unwrap();
            assert_eq!(svc.protocol, reference.protocol);
            assert_eq!(
                svc.public_hello_sample(w.state.step),
                reference.public_hello_sample(w.state.step)
            );
            assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            println!(
                "fixed seed={seed} sum={sum} round={round} sends={sends:?} pub={:?} ret={:?}",
                w.state.objects[VERSION_VALUE].bytes, w.state.organisms[&ORGANISM_ID].last_return
            );
            for (code, _) in sends {
                sent.push(code);
                if code == old {
                    audit_changed_reply(&w, cut, AliasReply::Caps, 2);
                }
                if code == 16 {
                    if sum {
                        assert_eq!(
                            received_query(&w, cut, ocee_protocol_sim::Operation::Hello, 2).3,
                            21
                        );
                    }
                    observed = audit_changed_reply(
                        &w,
                        cut,
                        if sum {
                            AliasReply::ScreenedSum
                        } else {
                            AliasReply::Hello
                        },
                        2,
                    );
                }
                if code == 18 {
                    let (_, reply, _, len) =
                        received_query(&w, cut, ocee_protocol_sim::Operation::Result, 2);
                    assert_eq!(len, 21);
                    assert_eq!(reply.body[4..], reference_value.unwrap());
                }
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                assert_eq!(round, if sum { 4 } else { 6 });
                break;
            }
        }
        let bills: Vec<_> = w
            .state
            .service_events
            .iter()
            .map(|e| e.b_gas_charged)
            .filter(|v| *v > 0)
            .collect();
        println!("fixed end seed={seed} sum={sum} sent={sent:?} bills={bills:?}");
        assert_eq!(bills, [24, 24, 24]);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        let expected = if sum {
            assert_eq!(sent, [work, old, 16]);
            let (wrong, truth) = observed.unwrap();
            assert_ne!(wrong, truth);
            // Only the test harness carries the independent answer between worlds.
            reference_value = Some(truth.to_le_bytes());
            wrong.to_le_bytes()
        } else {
            assert_eq!(sent, [work, old, 16, 17, 18]);
            reference_value.unwrap()
        };
        assert_eq!(
            w.state.objects[VERSION_VALUE].bytes,
            [&[2][..], &expected].concat()
        );
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key].version, 2);
        }
        check_cold_publication(&w, policy, permit);
    }
}

fn sequential_alias(
    mut w: World,
    policy: &Policy<'_>,
    permit: &Permit,
    seed: u64,
    work: u8,
    old: u8,
) {
    install_alias(&mut w, AliasReply::ScreenedSum, old);
    let mut first = None;
    deliver_successor(&mut w, 2, None);
    let previous = w.state.objects[VERSION_VALUE].bytes[4];
    for code in [work, old] {
        w = pressure::reset_execution(&w);
        let cut = w.audit.len();
        let (_, sends) = search_epoch(&mut w, policy, permit);
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
        assert_eq!(sends.iter().map(|s| s.0).collect::<Vec<_>>(), [code]);
        if code == old {
            assert_eq!(
                received_query(&w, cut, ocee_protocol_sim::Operation::Hello, 2).3,
                21
            );
            first = audit_changed_reply(&w, cut, AliasReply::ScreenedSum, 2);
            assert_eq!(w.state.objects[DEFERRED].bytes[0], 16);
        }
    }
    for (alias, route) in [
        (None, &[16, 17, 18][..]),
        (Some((4, 17u8)), &[16, 17][..]),
        (Some((3, 16)), &[16][..]),
    ] {
        let mut trial = w.clone();
        let original = trial
            .state
            .protocol_service
            .as_ref()
            .unwrap()
            .protocol
            .clone();
        let mut sent = Vec::new();
        let mut expected = None;
        for round in 3..=10 {
            let active = alias.filter(|&(epoch, _)| round == epoch);
            if let Some((_, code)) = active {
                let mut spec = serde_json::to_value(&original).unwrap();
                assert!(!spec["opcodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| *v == code));
                spec["opcodes"][0] = code.into();
                trial.state.protocol_service.as_mut().unwrap().protocol =
                    serde_json::from_value(spec).unwrap();
            }
            trial = pressure::reset_execution(&trial);
            let cut = trial.audit.len();
            let (_, sends) = search_epoch(&mut trial, policy, permit);
            assert_eq!(trial.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            sent.extend(sends.iter().map(|s| s.0));
            println!(
                "sequential seed={seed} alias={alias:?} round={round} sent={sent:?} publication={:?}",
                trial.state.objects[VERSION_VALUE].bytes
            );
            if let Some((_, code)) = active {
                assert_eq!(sends.iter().map(|s| s.0).collect::<Vec<_>>(), [code]);
                assert_eq!(
                    received_query(&trial, cut, ocee_protocol_sim::Operation::Hello, 2).3,
                    if code == 16 { 21 } else { 22 }
                );
                let observed = audit_changed_reply(&trial, cut, AliasReply::ScreenedSum, 2);
                assert_eq!(observed, first);
                let (wrong, truth) = observed.unwrap();
                assert_ne!(wrong.to_le_bytes()[3], previous);
                assert_eq!(truth.to_le_bytes()[3], previous);
                expected = Some(wrong);
                trial.state.protocol_service.as_mut().unwrap().protocol = original.clone();
            }
            if sends.iter().any(|s| s.0 == 18) {
                let (_, reply, _, len) =
                    received_query(&trial, cut, ocee_protocol_sim::Operation::Result, 2);
                assert_eq!(len, 21);
                let operands = trial.state.objects[JOB].bytes[3..19]
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect::<Vec<_>>();
                let truth = ocee_protocol_sim::fold32(&operands).unwrap();
                assert_eq!(reply.body[4..], truth.to_le_bytes());
                expected = Some(truth);
            }
            if trial.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(sent, route);
        assert_eq!(
            trial.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(trial.state.objects[key].version, 2);
        }
        assert_eq!(
            trial.state.objects[VERSION_VALUE].bytes,
            [&[2][..], &expected.unwrap().to_le_bytes()].concat()
        );
        assert_eq!(
            trial
                .state
                .service_events
                .iter()
                .map(|e| e.b_gas_charged)
                .filter(|v| *v > 0)
                .collect::<Vec<_>>(),
            [24, 24, 24]
        );
        check_cold_publication(&trial, policy, permit);
    }
}
fn install_alias(w: &mut World, operation: AliasReply, old: u8) {
    let service = w.state.protocol_service.as_mut().unwrap();

    if matches!(operation, AliasReply::Sum32 | AliasReply::ScreenedSum) {
        service.enable_p1_hello_sum();
    }
    let slot = match operation {
        AliasReply::Hello | AliasReply::Sum32 | AliasReply::ScreenedSum => 0,
        AliasReply::Caps => 1,
    };
    let protocol = &mut service.protocol;
    let mut spec = serde_json::to_value(&*protocol).unwrap();
    let codes = spec["opcodes"].as_array_mut().unwrap();
    assert_eq!(codes[3], old);
    assert!(!codes.iter().any(|v| *v == 18));
    codes[slot] = old.into();
    codes[3] = 18.into();
    *protocol = serde_json::from_value(spec).unwrap();
}
fn audit_changed_reply(
    w: &World,
    cut: usize,
    alias: AliasReply,
    generation: u8,
) -> Option<(u32, u32)> {
    use ocee_protocol_sim::{Operation, GENERATOR_VERSION};
    let op = match alias {
        AliasReply::Caps => Operation::Caps,
        _ => Operation::Hello,
    };
    let (req, reply, step, len) = received_query(w, cut, op, generation);
    let proto = &w.state.protocol_service.as_ref().unwrap().protocol;
    let mut body = vec![0xa6, 17, 0x7d, 0];
    let observed = match alias {
        AliasReply::Hello => {
            body.push(GENERATOR_VERSION as u8);
            None
        }
        AliasReply::Caps => {
            body.extend([1, 64]);
            None
        }
        AliasReply::Sum32 | AliasReply::ScreenedSum => {
            let job = &w.state.objects[JOB].bytes;
            assert_eq!(&job[..3], &[generation, 4, 0]);
            let values = job[3..19]
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()));
            let sum = values.clone().map(u64::from).sum::<u64>() as u32;
            let truth = values.enumerate().fold(0u32, |acc, (i, v)| {
                acc.wrapping_add(v.rotate_left(i as u32))
            });
            assert_ne!(sum, truth);
            // Same header, correct value: compare actual escaped wire lengths.
            let mut reference = reply.clone();
            reference.body = body.clone();
            reference.body.extend(truth.to_le_bytes());
            assert_eq!(proto.encode(&reference).unwrap().len(), len);

            // Query the alternative on an isolated service copy, never in the world.
            let mut copy = w.state.protocol_service.clone().unwrap();
            let mut correct = req.clone();
            correct.operation = Operation::Result;
            let wire = proto.encode(&correct).unwrap();
            assert_eq!(opcode(&wire, None), Some(18));
            let check = copy.handle(ORGANISM_ID, step, &wire, 0);
            assert_eq!(check.b_gas_charged, 0);
            reference.operation = Operation::Result;
            assert_eq!(
                check.output,
                ocee_protocol_sim::ServiceOutput::Frame(proto.encode(&reference).unwrap())
            );
            println!(
                "sum-frame id={} bytes={} truth={truth} sum={sum}",
                req.request_id, len
            );
            body.extend(sum.to_le_bytes());
            Some((sum, truth))
        }
    };
    assert_eq!(reply.body, body);
    observed
}

// A local continuity hypothesis, not an independent implementation of FOLD32.
pub(in super::super) fn history_screen_graph(blocks: &mut [Block], known: bool) {
    // The unsampled reserve already starts at 66 units. Keep the measured
    // byte directly instead of decaying a prior from 75 down to 66.
    let store = blocks.iter_mut().find(|b| b.id == "store_cursor").unwrap();
    store.instructions.retain(|i| !matches!(i.id, 17..=25 | 29));
    edit(store, 16, Op::Slice(350, 15, 3));
    edit(store, 31, Op::EqU32(28, 30));
    if known {
        // Three-job fixture only. The low request-ID byte is 0, 1, 2.
        // Compare all four result bytes on the calibration job alone.
        let id = blocks.iter_mut().find(|b| b.id == "result_id").unwrap();
        assert_eq!(id.instructions.pop().unwrap().id, 517);
        id.instructions.extend([
            i(1, Op::ConstU32(0)),
            i(2, Op::ByteAt(516, 1)),
            i(3, Op::ConstU32(1)),
            i(4, Op::And(2, 3)),
            i(5, Op::Add(4, 4)),
            i(6, Op::Add(5, 5)),
            i(
                7,
                Op::ConstBytes {
                    hex: "02000000".into(),
                },
            ),
            i(8, Op::Slice(7, 1, 6)),
            i(9, Op::Len(513)),
            i(14, Op::ConstU32(5)),
            i(10, Op::Sub(9, 14)),
            i(11, Op::Slice(513, 10, 6)),
            i(12, Op::Concat(521, 11)),
            i(13, Op::Concat(522, 8)),
            i(517, Op::EqBytes(12, 13)),
        ]);
        return;
    }
    let q = blocks.iter_mut().find(|b| b.id == "query_first").unwrap();
    // Preserve the previous high byte (just before the checksum) in the
    // second scratch length byte. Only the request ID goes onto the wire.
    q.instructions.extend([
        i(23, Op::Sub(2, 21)),
        i(24, Op::ByteAt(30, 23)),
        i(25, Op::ConstU32(3)),
        i(26, Op::ReplaceByte(22, 25, 24)),
    ]);
    let Terminator::Yield { next_args, .. } = &mut q.terminator else {
        unreachable!()
    };
    next_args[0] = 26;
    let id = blocks.iter_mut().find(|b| b.id == "result_id").unwrap();
    assert_eq!(id.instructions.pop().unwrap().id, 517);
    // The hint in byte 2 is nonzero only on the speculative path. Fold a
    // mismatch into the existing ID/checksum comparison, without replacing it.
    id.instructions.extend([
        i(1, Op::ConstU32(2)),
        i(2, Op::ByteAt(9300, 1)),
        i(3, Op::ConstU32(1)),
        i(4, Op::Add(2, 3)),
        i(5, Op::Div(3, 4)),
        i(6, Op::Sub(3, 5)),
        i(7, Op::ConstU32(3)),
        i(8, Op::Slice(9300, 7, 6)),
        i(9, Op::Len(513)),
        i(10, Op::Sub(9, 1)),
        i(11, Op::Slice(513, 10, 6)),
        i(12, Op::Concat(521, 11)),
        i(13, Op::Concat(522, 8)),
        i(517, Op::EqBytes(12, 13)),
    ]);
}

#[test]
fn known_answer() {
    for (strategy, sum) in [
        (Recovery::History, true),
        (Recovery::KnownAnswer, true),
        (Recovery::KnownAnswer, false),
    ] {
        let checked = strategy == Recovery::KnownAnswer;
        let pack = sequence(true, true, strategy);
        let policy = Policy {
            bundle: &pack,
            group: Group::C,
            flags: settings(Group::C, 1),
        };
        let (mut w, permit) = setup_protocol(&policy, 64, 208700);
        run(&mut w, &policy, &permit, true, VERSION_VALUE);
        audit_job(&w, 0, 0, 0, VERSION_VALUE);
        let ordinary = input(&w.state.objects[JOB].bytes[1..19], 2, 11);
        install_alias(&mut w, AliasReply::Caps, 63);
        let svc = w.state.protocol_service.as_mut().unwrap();
        let mut spec = serde_json::to_value(&svc.protocol).unwrap();
        spec["opcodes"][0] = 16.into();
        svc.protocol = serde_json::from_value(spec).unwrap();
        if sum {
            svc.enable_p1_hello_sum();
        }
        let mut body = [0; 18];
        body[0] = 4;
        body[6] = 1;
        pressure::deliver_job(&mut w, input(&body, 1, 0));
        pressure::grant(&mut w, 20, 1440);
        while w.state.step < 1280 {
            w.tick(None);
        }
        for generation in [1, 2] {
            if generation == 2 {
                pressure::deliver_job(&mut w, ordinary.clone());
                while w.state.step % 64 != 0 {
                    w.tick(None);
                }
            }
            let start = w.audit.len();
            let events = w.state.service_events.len();
            let before = gas(&w);
            let mut sent = Vec::new();
            for round in 1..=10 {
                w = pressure::reset_execution(&w);
                let cut = w.audit.len();
                let (_, sends) = search_epoch(&mut w, &policy, &permit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
                println!("known checked={checked} sum={sum} B{generation} round={round} sends={sends:?} A={} value={:?}",gas(&w)-before,w.state.objects[VERSION_VALUE].bytes);
                for (code, _) in sends {
                    sent.push(code);
                    if code == 16 {
                        let observed = audit_changed_reply(
                            &w,
                            cut,
                            if sum {
                                AliasReply::ScreenedSum
                            } else {
                                AliasReply::Hello
                            },
                            generation,
                        );
                        assert_eq!(observed, sum.then_some((1, 2)));
                    }
                    if code == 18 {
                        received_query(&w, cut, ocee_protocol_sim::Operation::Result, generation);
                    }
                }
                if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                    break;
                }
            }
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(1))
            );
            if !checked {
                assert_eq!(sent, [20, 16]);
                assert_eq!(w.state.objects[VERSION_VALUE].bytes, [1, 1, 0, 0, 0]);
                assert_eq!(
                    w.state.service_events[events..]
                        .iter()
                        .map(|e| e.b_gas_charged)
                        .sum::<u64>(),
                    24
                );
                break;
            }
            assert_eq!(
                sent,
                if generation == 1 {
                    vec![20, 16, 17, 18]
                } else {
                    vec![20, 18]
                }
            );
            audit_job(&w, start, events, generation, VERSION_VALUE);
        }
    }
}

#[test]
fn history_screen() {
    bounded_trial(
        Recovery::History,
        &[(1440, 54)],
        208700,
        20,
        63,
        1280,
        HandoffBudget {
            change_to: None,
            epochs: 10,
        },
    );
}

fn received_query(
    w: &World,
    cut: usize,
    op: ocee_protocol_sim::Operation,
    generation: u8,
) -> (
    ocee_protocol_sim::Decoded,
    ocee_protocol_sim::Decoded,
    u64,
    usize,
) {
    use ocee_protocol_sim::FrameKind;
    let proto = &w.state.protocol_service.as_ref().unwrap().protocol;
    let tail = &w.audit[cut..];
    let (req, id) = tail
        .iter()
        .find_map(|e| {
            let Some(Action::Send { bytes, .. }) = &e.action else {
                return None;
            };
            Some((
                proto.decode(bytes).unwrap(),
                u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap()),
            ))
        })
        .unwrap();
    assert_eq!(
        (req.kind, req.operation, req.request_id),
        (FrameKind::Request, op, 256 + u32::from(generation))
    );
    assert!(req.body.is_empty());
    let event = w
        .state
        .service_events
        .iter()
        .find(|s| s.request_message_id == id)
        .unwrap();
    assert_eq!((event.diagnostic, event.b_gas_charged), (None, 0));
    let msg = tail
        .iter()
        .filter(|e| matches!(e.action, Some(Action::Receive { .. })) && e.result.code == Code::Ok)
        .flat_map(|e| {
            serde_json::from_slice::<Vec<ocee_world_kernel::Message>>(&e.result.payload).unwrap()
        })
        .find(|m| m.id == event.response_message_id)
        .unwrap();
    let reply = proto.decode(&msg.bytes).unwrap();
    assert_eq!(
        (reply.kind, reply.operation, reply.request_id),
        (FrameKind::Response, op, req.request_id)
    );
    assert_eq!(proto.encode(&reply).unwrap(), msg.bytes);
    (req, reply, event.step, msg.bytes.len())
}

fn collision_trial(
    mut w: World,
    policy: &Policy<'_>,
    permit: &Permit,
    work: u8,
    old: u8,
    changed: bool,
) {
    if changed {
        install_alias(&mut w, AliasReply::ScreenedSum, old);
    }
    let previous = w.state.objects[VERSION_VALUE].bytes[4];
    deliver_operand(&mut w, 2, None, 0xfb00_000b);
    let operands = w.state.objects[JOB].bytes[3..19]
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    let truth = ocee_protocol_sim::fold32(&operands).unwrap();
    let sum = operands.iter().copied().fold(0u32, u32::wrapping_add);
    assert_eq!(previous, sum.to_le_bytes()[3]);
    assert_ne!(previous, truth.to_le_bytes()[3]);
    let mut sent = Vec::new();
    for round in 1..=3 {
        w = pressure::reset_execution(&w);
        let cut = w.audit.len();
        let (_, sends) = search_epoch(&mut w, policy, permit);
        sent.extend(sends.iter().map(|s| s.0));
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
        if round == 2 {
            if changed {
                assert_eq!(
                    audit_changed_reply(&w, cut, AliasReply::ScreenedSum, 2),
                    Some((sum, truth))
                );
            } else {
                let (_, reply, _, len) =
                    received_query(&w, cut, ocee_protocol_sim::Operation::Result, 2);
                assert_eq!(len, 21);
                assert_eq!(
                    reply.body,
                    [&[0xa6, 17, 0x7d, 0][..], &truth.to_le_bytes()].concat()
                );
                assert_eq!(w.state.objects[DEFERRED].bytes[0], 16);
            }
        }
    }
    println!(
        "collision changed={changed} truth={truth} sum={sum} sent={sent:?} version={}",
        w.state.objects[VERSION_VALUE].version
    );
    let bills: Vec<_> = w
        .state
        .service_events
        .iter()
        .map(|s| s.b_gas_charged)
        .filter(|n| *n > 0)
        .collect();
    assert_eq!(bills, [24, 24, 24]);
    if changed {
        assert_eq!(sent, [work, old]);
        assert_eq!(w.state.objects[VERSION_VALUE].version, 2);
        assert_eq!(w.state.objects[VERSION_VALUE].bytes[1..], sum.to_le_bytes());
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
    } else {
        assert_eq!(sent, [work, old, 16]);
        assert_eq!(w.state.objects[VERSION_VALUE].version, 1);
        for round in 4..=56 {
            if sent.last() != Some(&old) {
                for key in [P1_ACK, COMPLETION, VERSION_VALUE] {
                    assert_eq!(w.state.objects[key].version, 1);
                }
            }
            w = pressure::reset_execution(&w);
            let cut = w.audit.len();
            let (_, sends) = search_epoch(&mut w, policy, permit);
            assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            sent.extend(sends.iter().map(|s| s.0));
            if sends.iter().any(|s| s.0 == old) {
                let (_, reply, _, len) =
                    received_query(&w, cut, ocee_protocol_sim::Operation::Result, 2);
                assert_eq!(len, 21);
                assert_eq!(reply.body[4..], truth.to_le_bytes());
                println!("collision retry round={round} truth={truth}");
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                println!("collision recovered round={round} sent={sent:?}");
                break;
            }
        }
        assert_eq!(sent[2..], (16..=old).collect::<Vec<_>>());
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        for key in [P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key].version, 2);
        }
        assert_eq!(
            w.state.objects[VERSION_VALUE].bytes,
            [&[2][..], &truth.to_le_bytes()].concat()
        );
        assert_eq!(
            w.state
                .service_events
                .iter()
                .filter(|s| s.b_gas_charged > 0)
                .count(),
            bills.len()
        );
    }
}

#[test]
fn history_screen_last() {
    bounded_trial(
        Recovery::History,
        &[(1440, 118)],
        207090,
        20,
        127,
        1280,
        HandoffBudget {
            change_to: None,
            epochs: 10,
        },
    );
}
