use super::*;

const PERIOD: u64 = 256;
const START: u64 = 3 * PERIOD;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Expect {
    Stalled,
    Once,
    Refetch,
}

fn repeat(
    root: &World,
    policy: &Policy<'_>,
    permit: &Permit,
    budget: u64,
    reset: bool,
    spacing: Option<u32>,
    expected: Expect,
) {
    let success = expected != Expect::Stalled;
    let mut w = root.clone();
    assert!(w.state.step < START);
    let period = w.state.config.epoch_length;
    assert_eq!(START % period, 0);
    let rounds = if period == 64 { 16usize } else { 4 };
    pressure::grant(&mut w, START / period, budget);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let mut prefixes = Vec::new();
    for k in 0..rounds {
        if reset && k > 0 {
            w = pressure::reset_execution(&w);
            replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        }
        let saved = w.state.objects.get(DEFERRED).map(|o| o.bytes[0]);
        let start = w.audit.len();
        for _ in 0..period {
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
            "period spacing={spacing:?} budget={budget} reset={reset} k={k} step={} sends={} progress={:?} return={:?}",
            w.state.step,
            sends.len(),
            w.state.objects.get(DEFERRED).map(|o| o.version),
            org.last_return
        );
        if success && reset && sends.is_empty() {
            assert_eq!(w.state.objects[P1_ACK].version, 1);
            assert_eq!(org.last_return, Some(Value::U32(1)));
        } else if success && reset {
            let first = opcode(&sends[0], None).unwrap();
            assert_eq!(first, saved.unwrap_or(16));
            let obj = &w.state.objects[DEFERRED];
            let next = obj.bytes[0];
            let observed: Vec<_> = sends.iter().map(|f| opcode(f, None).unwrap()).collect();
            let stride = u64::from(spacing.unwrap());
            if period == 64 {
                let last = *observed.last().unwrap();
                assert_eq!(observed, (first..=last).collect::<Vec<_>>());
                assert!(next <= last + 1);
                if org.last_return.is_some() {
                    assert_eq!(last, 70);
                }
            } else {
                let (lo, hi, resume) = [(16u8, 45u8, 40u8), (40, 69, 64), (64, 70, 64)][k];
                assert_eq!(observed, (lo..=hi).collect::<Vec<_>>());
                assert_eq!(next, resume);
                if org.last_return.is_some() {
                    assert_eq!(k, 2);
                }
            }
            if org.last_return.is_none() {
                assert!(next > first);
            }
            let mut data = vec![0];
            data.extend_from_slice(&w.state.objects[JOB].bytes);
            data.push(next);
            assert_eq!(obj.bytes[1..], Sha256::digest(data)[..]);
            assert_eq!(u64::from(next), 16 + stride * (obj.version + 1));
            println!(
                "cursor first={first} next={next} last={:?}",
                opcode(sends.last().unwrap(), None)
            );
        }
        if expected == Expect::Refetch && k == 12 {
            assert_eq!(ledger(&w), [256, 257]);
            assert_eq!(w.state.objects[P1_ACK].version, 0);
            assert_eq!(w.state.objects[COMPLETION].version, 0);
            assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
        }
        prefixes.push(sends);
        if org.vm_continuation.as_ref().unwrap().finished {
            break;
        }
    }
    let queries = ledger(&w);
    if success {
        if expected == Expect::Refetch {
            assert_eq!(prefixes.len(), 14);
            assert_eq!(queries, [256, 257, 257]);
        } else {
            assert_eq!(queries, [256, 257]);
        }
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
        assert_eq!(w.state.step, START + rounds as u64 * period);
        assert!(w.state.organisms[&ORGANISM_ID].last_return.is_none());
        for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key], root.state.objects[key]);
        }
        assert!(!w.state.objects.contains_key(DEFERRED));
        assert!(prefixes.windows(2).all(|pair| pair[0] == pair[1]));
        if budget != 563 {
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
            scope.spawn(move || {
                repeat(
                    w,
                    p,
                    a,
                    budget,
                    reset,
                    None,
                    if reset { Expect::Stalled } else { Expect::Once },
                )
            });
        }
    });
}

// The cursor is a hint, never a receipt. Only empty evidence marks an
// unresolved claim. The input is automatically threaded by sequence().
pub(in super::super) fn install(blocks: &mut Vec<Block>, stride: u32) {
    assert!(matches!(stride, 4 | 5 | 8));
    let scan = blocks.iter_mut().find(|b| b.id == "result_scan").unwrap();
    let params = scan.params.clone();
    // The spare byte vector accepts a write receipt, or a dummy on a direct
    // edge. Failed checkpoint writes cannot advance the durable position.
    scan.params.push(b(890));
    let mut direct: Vec<_> = params.iter().map(|p| p.id).collect();
    let index = direct.len() - 1;
    direct.push(9600);
    let mut restored = direct.clone();
    restored[index] = 3;
    let mut incoming = params.clone();
    incoming.push(b(890));
    let end = blocks.iter_mut().find(|b| b.id == "s343_end").unwrap();
    let Terminator::Jump { target, args } = &end.terminator else {
        unreachable!()
    };
    assert_eq!(target, "result_scan");
    end.instructions.push(i(890, literal(DEFERRED)));
    end.terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![890],
        next: "load_cursor".into(),
        next_args: args.clone(),
    };
    // Binary reads always have a tag, even for a missing object. Exact
    // comparison rejects wrong length, stale input, or a nonempty receipt.
    blocks.push(Block {
        id: "load_cursor".into(),
        params: incoming,
        instructions: vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ConstU32(0)),
            i(4, Op::PackByte(2)),
            i(5, Op::Concat(890, 4)),
            i(3, Op::ByteAt(5, 1)),
            i(6, Op::PackByte(3)),
            i(7, Op::Concat(INPUT, 6)),
            i(8, Op::Sha256(7)),
            i(9, Op::Concat4(4, 6, 8, 9600)),
            i(10, Op::EqBytes(9, 890)),
        ],
        terminator: branch(10, "result_scan", restored, "result_scan", direct),
    });
    let inc = blocks
        .iter_mut()
        .find(|b| b.id == "result_increment")
        .unwrap();
    let Terminator::Jump { target, args } = &inc.terminator else {
        unreachable!()
    };
    assert_eq!(target, "result_scan");
    assert_eq!(args.last(), Some(&534));
    let mut skip = args.clone();
    skip.push(9600);
    // For a non-divisor of the first candidate, subtract the phase
    // before testing the boundary. Floor division still counts groups.
    let position = if 16 % stride == 0 {
        534
    } else {
        inc.instructions
            .extend([i(7, Op::ConstU32(16 % stride)), i(8, Op::Sub(534, 7))]);
        8
    };
    inc.instructions.extend([
        i(1, Op::ConstU32(stride)),
        i(2, Op::Mod(position, 1)),
        i(3, Op::Len(9600)),
        i(4, Op::Add(2, 3)),
        i(5, Op::ConstU32(0)),
        i(6, Op::EqU32(4, 5)),
    ]);
    inc.terminator = branch(6, "store_cursor", args.clone(), "result_scan", skip);
    let carry: Vec<_> = params.iter().map(|p| p.id).collect();
    let next = carry[index];
    // The first checkpoint uses create-only MAX. Each following group of
    // candidates compares against the preceding checkpoint's object version.
    blocks.push(Block {
        id: "store_cursor".into(),
        params,
        instructions: vec![
            i(1, literal(DEFERRED)),
            i(2, Op::PackByte(next)),
            i(3, Op::Concat(INPUT, 2)),
            i(4, Op::Sha256(3)),
            i(5, Op::Concat(2, 4)),
            i(6, Op::ConstU32(stride)),
            i(7, Op::Div(next, 6)),
            i(8, Op::ConstU32(16 / stride + 2)),
            i(9, Op::Sub(7, 8)),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Write,
            args: vec![1, 5, 9],
            next: "result_scan".into(),
            next_args: carry,
        },
    });
}

#[test]
fn repeated_epoch_cursor() {
    let pack = sequence(true, true, Recovery::Cursor(8));
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (root, permit) = paid_period(&policy, PERIOD);
    std::thread::scope(|scope| {
        for (budget, reset) in [(563, true), (14000, true), (14000, false)] {
            let (w, p, a) = (&root, &policy, &permit);
            scope.spawn(move || {
                repeat(
                    w,
                    p,
                    a,
                    budget,
                    reset,
                    Some(8),
                    if budget == 14000 {
                        Expect::Once
                    } else {
                        Expect::Stalled
                    },
                )
            });
        }
    });
}

#[test]
fn repeated_epoch_spacing() {
    std::thread::scope(|scope| {
        for stride in [4, 5, 8] {
            scope.spawn(move || {
                let pack = sequence(true, true, Recovery::Cursor(stride));
                let policy = Policy {
                    bundle: &pack,
                    group: Group::C,
                    flags: settings(Group::C, 1),
                };
                let (root, permit) = paid_period(&policy, 64);
                repeat(
                    &root,
                    &policy,
                    &permit,
                    3500,
                    true,
                    Some(stride),
                    if stride == 5 {
                        Expect::Once
                    } else if stride == 4 {
                        Expect::Refetch
                    } else {
                        Expect::Stalled
                    },
                );
            });
        }
    });
}

// Protocol seed and expected target are fixture and audit inputs only.
fn position(
    pack: &Bundle,
    seed: u64,
    target: u8,
    budget: u64,
    adaptive: bool,
    outage: Option<(usize, u64)>,
) -> (usize, usize) {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, seed);
    assert!(w.state.step < START);
    let fault = outage.map(|(index, _)| index);
    pressure::grant(
        &mut w,
        START / 64,
        outage.filter(|x| x.0 == 0).map_or(budget, |x| x.1),
    );
    if let Some((index, low)) = outage {
        let epoch = START / 64 + index as u64;
        if index > 0 {
            pressure::grant(&mut w, epoch, low);
        }
        pressure::grant(&mut w, epoch + 1, budget);
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    let mut ranges = vec![];
    for epoch in 0..8 {
        let failed = fault == Some(epoch);
        let before = w.state.objects.get(DEFERRED).cloned();
        assert!(w == replay);
        w = pressure::reset_execution(&w);
        replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        let start = w.audit.len();
        let first = w.state.objects.get(DEFERRED).map_or(16, |o| o.bytes[0]);
        for _ in 0..64 {
            let r = policy.step(&mut w, &permit).unwrap();
            assert_eq!(r, policy.step(&mut replay, &permit).unwrap());
            assert!(matches!(
                r.code,
                Code::Ok | Code::Conflict | Code::Empty | Code::NotFound | Code::Gas
            ));
            if matches!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0 | 1))
            ) {
                break;
            }
        }
        assert!(w == replay);
        assert_eq!(
            w.state.nodes[&NodeId::A].gas_per_epoch,
            if failed { outage.unwrap().1 } else { budget }
        );
        let frames: Vec<_> = w.audit[start..]
            .iter()
            .filter_map(|e| match &e.action {
                Some(Action::Send { bytes, .. }) if e.result.code == Code::Ok => {
                    Some(opcode(bytes, None).unwrap())
                }
                _ => None,
            })
            .collect();
        let next = w.state.objects.get(DEFERRED).map_or(16, |o| o.bytes[0]);
        ranges.push((first, frames.len(), next));
        if failed || (adaptive && !frames.contains(&target) && w.state.objects[P1_ACK].version == 0)
        {
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(2))
            );
            let tail = &w.audit[start..];
            let writes: Vec<_> = tail
                .iter()
                .enumerate()
                .filter(|(_, e)| matches!(&e.action,Some(Action::Write{key,..}) if key==DEFERRED))
                .collect();
            assert_eq!(writes.len(), 1);
            let (at, e) = writes[0];
            assert!(matches!(tail[at - 1].action, Some(Action::Observe { .. })));
            let view: serde_json::Value =
                serde_json::from_slice(&tail[at - 1].result.payload).unwrap();
            assert!(view[1].as_u64().unwrap() < 1000);
            assert!(tail[at + 1..].iter().all(|e| e.action.is_none()));
            if failed {
                // A pause is not a receipt. The VM paid for the request but
                // only two gas units remained for the five-unit write.
                assert_eq!(frames, [first]);
                assert_eq!(before.is_some(), epoch > 0);
                assert_eq!(e.result.code, Code::Gas);
                assert_eq!(e.result.gas_charged, 0);
                assert_eq!(view[1].as_u64().unwrap(), e.result.vm_gas_charged + 2);
                assert!(
                    matches!(&e.action, Some(Action::Write {bytes,expected_version,..})
                    if bytes[0] == first + 1 && *expected_version == before.as_ref().map(|o|o.version))
                );
                assert_eq!(w.state.objects.get(DEFERRED), before.as_ref());
                assert_eq!(w.state.objects[P1_ACK].version, 0);
                assert_eq!(w.state.step, START + 64 * (epoch as u64 + 1));
                continue;
            }
            assert_eq!(e.result.code, Code::Ok);
            assert_eq!(next, first + frames.len() as u8);
            assert_eq!(
                w.state.objects[DEFERRED].version + 1,
                (ranges.len() - usize::from(fault.is_some_and(|i| i < epoch))) as u64
            );
        }
        if let Some(&last) = frames.last() {
            assert_eq!(frames, (first..=last).collect::<Vec<_>>());
            assert!(last <= target && next <= last + 1);
        }
        if matches!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(0 | 1))
        ) {
            break;
        }
        assert!(
            next > first || w.state.objects[P1_ACK].version == 1,
            "seed={seed} {ranges:?}"
        );
    }
    let queries = ledger(&w);
    println!("matrix seed={seed} target={target} budget={budget} ranges={ranges:?} queries={queries:?} end={}",w.state.step);
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1))
    );
    assert_eq!(queries[0], 256);
    assert!(queries.len() > 1 && queries[1..].iter().all(|&id| id == 257));
    assert!(ranges
        .iter()
        .any(|&(first, len, _)| first as usize + len == target as usize + 1));
    check_publication(&w, &policy, &permit);
    if adaptive {
        assert_eq!(
            ranges.iter().map(|r| r.1).sum::<usize>(),
            usize::from(target) - 15 + usize::from(outage.is_some())
        );
    }
    (queries.len() - 1, ranges[0].1)
}

fn check_publication(w: &World, policy: &Policy<'_>, permit: &Permit) {
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(w.state.objects[key].version, 1);
    }
    assert_eq!(
        &w.state.objects[VERSION_VALUE].bytes[1..],
        &1504606843u32.to_le_bytes()
    );
    let mut second = pressure::cold_start(w);
    run(&mut second, policy, permit, true, VERSION_VALUE);
    assert!(second.audit[w.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    assert_eq!(second.state.service_events, w.state.service_events);
}

fn positions(pack: &Bundle, budget: u64, adaptive: bool) -> Vec<usize> {
    std::thread::scope(|scope| {
        [18002, 21205, 30077, 64518, 170]
            .into_iter()
            .enumerate()
            .map(|(k, seed)| {
                scope.spawn(move || position(pack, seed, 31 + k as u8, budget, adaptive, None).0)
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    })
}

#[test]
fn cursor_positions() {
    let pack = sequence(true, true, Recovery::Cursor(5));
    let counts = positions(&pack, 3500, false);
    assert_eq!(counts, [2, 2, 1, 1, 1]);
}

// Use the VM's public Observe payload. Only checkpoint when the pending
// result search has no durable receipt. Never use a cursor as an answer.
pub(in super::super) fn budget_graph(blocks: &mut Vec<Block>, reserve: bool) {
    install(blocks, 8);
    // Fold two adjacent pairs of checks without changing either failure edge.
    blocks.retain(|b| !matches!(b.id.as_str(), "result_opcode" | "result_check"));
    let kind = blocks.iter_mut().find(|b| b.id == "result_kind").unwrap();
    kind.instructions.pop();
    kind.instructions.extend([
        i(478, Op::ByteAt(473, 9103)),
        i(479, Op::Xor(478, 472)),
        i(480, Op::Xor(475, 476)),
        i(481, Op::Add(479, 480)),
        i(482, Op::ConstU32(0)),
        i(477, Op::EqU32(481, 482)),
    ]);
    for (from, to) in [
        ("result_kind", "result_status"),
        ("result_status", "result_id"),
    ] {
        let block = blocks.iter_mut().find(|b| b.id == from).unwrap();
        let Terminator::Branch { if_true, .. } = &mut block.terminator else {
            unreachable!()
        };
        *if_true = to.into();
    }
    let id = blocks.iter_mut().find(|b| b.id == "result_id").unwrap();
    id.instructions.pop();
    id.instructions.extend([
        i(518, Op::XorFold(513)),
        i(519, Op::PackByte(518)),
        i(520, Op::PackByte(511)),
        i(521, Op::Concat(515, 519)),
        i(522, Op::Concat(516, 520)),
        i(517, Op::EqBytes(521, 522)),
    ]);

    // Append the sequence number to the scratch copy of HELLO after its
    // checksum has already been measured. Probes use only its first 4 bytes.
    let load = blocks.iter_mut().find(|b| b.id == "load_cursor").unwrap();
    load.instructions = vec![
        i(1, Op::ConstU32(1)),
        i(2, Op::ConstU32(0)),
        i(4, Op::PackByte(2)),
        i(5, Op::Concat(4, 4)),
        i(6, Op::Concat(890, 5)),
        i(3, Op::ByteAt(6, 1)),
        i(7, Op::ConstU32(2)),
        i(8, Op::Slice(6, 1, 7)),
        i(9, Op::Concat(INPUT, 8)),
        i(11, Op::Sha256(9)),
        i(12, Op::Concat4(4, 8, 11, 9600)),
        i(10, Op::EqBytes(12, 890)),
        i(13, Op::Slice(6, 7, 1)),
        i(14, Op::Concat(350, 13)),
        i(15, Op::Concat(350, 4)),
    ];
    let Terminator::Branch {
        true_args,
        false_args,
        ..
    } = &mut load.terminator
    else {
        unreachable!()
    };
    for (args, reg) in [(true_args, 14), (false_args, 15)] {
        *args.iter_mut().find(|r| **r == 350).unwrap() = reg;
    }
    if reserve {
        // Reuse the post-miss Observe before the first probe too. Feed the
        // predecessor so result_increment checks the original candidate.
        let Terminator::Branch {
            if_true,
            true_args,
            if_false,
            false_args,
            ..
        } = &mut load.terminator
        else {
            unreachable!()
        };
        for (edge, args, reg) in [(if_true, true_args, 16), (if_false, false_args, 17)] {
            assert_eq!(edge, "result_scan");
            *edge = "result_increment".into();
            assert_eq!(args.pop(), Some(9600));
            let candidate = args.last_mut().unwrap();
            load.instructions.push(i(reg, Op::Sub(*candidate, 1)));
            *candidate = reg;
        }
    }
    let inc = blocks
        .iter_mut()
        .find(|b| b.id == "result_increment")
        .unwrap();
    inc.instructions.truncate(2);
    let Terminator::Branch { true_args, .. } = &inc.terminator else {
        unreachable!()
    };
    inc.terminator = Terminator::Yield {
        call: WorldCall::Observe,
        args: vec![],
        next: "balance".into(),
        next_args: true_args.clone(),
    };
    let store = blocks.iter_mut().find(|b| b.id == "store_cursor").unwrap();
    let mut params = store.params.clone();
    let args: Vec<_> = params.iter().map(|p| p.id).collect();
    let mut skip = args.clone();
    skip.push(9600);
    params.push(b(890));
    store.instructions = vec![
        i(1, literal(DEFERRED)),
        i(2, Op::PackByte(352)),
        i(3, Op::ConstU32(1)),
        i(4, Op::Len(350)),
        i(6, Op::Sub(4, 3)),
        i(7, Op::ByteAt(350, 6)),
        i(9, Op::Sub(7, 3)),
        i(8, Op::Add(7, 3)),
        i(10, Op::PackByte(8)),
        i(11, Op::Concat(2, 10)),
        i(12, Op::Concat(INPUT, 11)),
        i(13, Op::Sha256(12)),
        i(5, Op::Concat(11, 13)),
    ];
    store.terminator = Terminator::Yield {
        call: WorldCall::Write,
        args: vec![1, 5, 9],
        next: "pause".into(),
        next_args: vec![],
    };
    blocks.push(Block {
        id: "pause".into(),
        params: vec![b(30)],
        instructions: vec![i(1, Op::ConstU32(2))],
        terminator: Terminator::Return { value: 1 },
    });
    blocks.push(Block {
        id: "balance".into(),
        params,
        instructions: vec![
            i(1, literal("payload")),
            i(2, Op::JsonFieldBytes(890, 1)),
            i(3, Op::ConstU32(1)),
            i(4, Op::JsonIndex(2, 3)),
            i(5, Op::Len(4)),
            // One to three decimal digits all require the same pause.
            i(6, Op::ConstU32(4)),
            i(7, Op::Div(5, 6)),
            i(8, Op::Len(9600)),
            i(9, Op::Add(7, 8)),
            i(11, Op::ConstU32(0)),
            i(10, Op::EqU32(9, 11)),
        ],
        terminator: branch(10, "store_cursor", args, "result_scan", skip),
    });
}

#[test]
fn balance_positions() {
    let pack = sequence(true, true, Recovery::Budget);
    let counts = positions(&pack, 3500, true);
    assert_eq!(counts, [1; 5]);
}

#[test]
fn balance_quota_response() {
    let pack = sequence(true, true, Recovery::Budget);
    let low = position(&pack, 170, 35, 3000, true, None);
    let high = position(&pack, 170, 35, 4000, true, None);
    assert_eq!((low.0, high.0), (1, 1));
    assert!(low.1 < 5 && high.1 > 5);
}

#[test]
fn balance_failed_save() {
    let pack = sequence(true, true, Recovery::Budget);
    // First failed candidate costs 926 A without a cursor, 929 with one.
    // Add 67 for VM execution and 2 for the pause after rejection.
    for fault in [(0, 995), (1, 998)] {
        assert_eq!(position(&pack, 170, 35, 3500, true, Some(fault)).0, 1);
    }
}

#[test]
fn balance_evidence_loss() {
    evidence_recovery(Recovery::Budget);
}

#[test]
fn reserve_before_query() {
    evidence_recovery(Recovery::Reserve);
}

fn evidence_recovery(strategy: Recovery) {
    let pack = sequence(true, true, strategy);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = paid_protocol(&policy, 64, 18002);
    pressure::grant(&mut root, START / 64, 3500);
    let mut replay = World::from_snapshot(&root.snapshot_json()).unwrap();
    while root.state.step < START {
        root.tick(None);
        replay.tick(None);
    }
    let step = |w: &mut World, copy: &mut World| {
        let r = policy.step(w, &permit).unwrap();
        assert_eq!(r, policy.step(copy, &permit).unwrap());
    };
    for next in [21, 26, 31] {
        assert!(root == replay);
        root = pressure::reset_execution(&root);
        replay = World::from_snapshot(&root.snapshot_json()).unwrap();
        for _ in 0..64 {
            step(&mut root, &mut replay);
        }
        assert_eq!(root.state.objects[DEFERRED].bytes[0], next);
    }
    assert!(root == replay);
    assert_eq!(ledger(&root), [256]);
    let epoch = root.state.step / 64;
    let start = root.audit.len();
    let finish = |mut w: World, name: &str, expected: &[u32], proof: &Action| {
        let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
        while w.state.step < START + 6 * 64 && w.state.organisms[&ORGANISM_ID].last_return.is_none()
        {
            step(&mut w, &mut copy);
        }
        assert!(w == copy);
        let queries = ledger(&w);
        println!(
            "evidence-case {name} queries={queries:?} end={}",
            w.state.step
        );
        assert_eq!(queries, expected);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        let writes: Vec<_> = w.audit[start..]
            .iter()
            .filter(|e| {
                e.result.code == Code::Ok
                    && matches!(&e.action,Some(Action::Write{key,..}) if key==P1_ACK)
            })
            .collect();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].action.as_ref(), Some(proof));
        check_publication(&w, &policy, &permit);
    };

    let mut control = pressure::reset_execution(&root);
    replay = World::from_snapshot(&control.snapshot_json()).unwrap();
    while control.state.objects[P1_ACK].version == 0 && control.state.step < (epoch + 1) * 64 {
        step(&mut control, &mut replay);
    }
    assert!(control == replay);
    assert_eq!(control.state.objects[P1_ACK].version, 1);
    let proof = control.audit.last().unwrap().action.clone().unwrap();
    assert_eq!(site(&control, &proof), Some(Evidence));
    let low = 3500 - control.state.nodes[&NodeId::A].gas_available - 1;
    println!(
        "evidence-case grant={low} cost={}",
        control.audit.last().unwrap().result.gas_charged
    );
    finish(control, "control", &[256, 257], &proof);

    let fourth_epoch = |grant| {
        let mut w = pressure::reset_execution(&root);
        pressure::grant(&mut w, epoch, grant);
        pressure::grant(&mut w, epoch + 1, 3500);
        let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
        while w.state.step < (epoch + 1) * 64 {
            step(&mut w, &mut copy);
        }
        assert!(w == copy);
        w
    };

    if strategy == Recovery::Reserve {
        for (grant, balance) in [(1321, 819), (1322, 820), (1501, 999), (1502, 1000)] {
            let w = fourth_epoch(grant);
            let tail = &w.audit[start..];
            let observed = tail
                .iter()
                .find(|e| matches!(e.action, Some(Action::Observe { .. })))
                .unwrap();
            let view: serde_json::Value = serde_json::from_slice(&observed.result.payload).unwrap();
            println!("reserve grant={grant} view={view}");
            assert_eq!(view[1].as_u64(), Some(balance));
            if balance == 1000 {
                let query = tail
                    .iter()
                    .find(|e| matches!(e.action, Some(Action::Send { .. })))
                    .unwrap();
                assert!(observed.step < query.step);
                assert_eq!(site(&w, query.action.as_ref().unwrap()), Some(Query));
                assert_eq!(ledger(&w), [256, 257]);
                assert_eq!(w.state.objects[P1_ACK].version, 1);
                assert_eq!(w.state.objects[DEFERRED], root.state.objects[DEFERRED]);
                assert!(tail
                    .iter()
                    .any(|e| e.action.as_ref() == Some(&proof) && e.result.code == Code::Ok));
            } else {
                assert!(tail
                    .iter()
                    .all(|e| !matches!(e.action, Some(Action::Send { .. }))));
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(2))
                );
                assert_eq!(w.state.objects[DEFERRED].bytes[0], 31);
                assert_eq!(
                    w.state.objects[DEFERRED].version,
                    root.state.objects[DEFERRED].version + 1
                );
                for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
                    assert_eq!(w.state.objects[key], root.state.objects[key]);
                }
            }
            finish(
                pressure::cold_start(&w),
                "reserved-cold",
                &[256, 257],
                &proof,
            );
        }
        return;
    }
    let boundary = |grant, status| {
        let w = fourth_epoch(grant);
        assert_eq!(ledger(&w), [256, 257]);
        let actions: Vec<_> = w.audit[start..]
            .iter()
            .filter_map(|e| site(&w, e.action.as_ref()?).map(|s| (s, e.result.code)))
            .collect();
        assert_eq!(actions, [(Query, Code::Ok), (Evidence, status)]);
        for key in [DEFERRED, PENDING, COMPLETION, VERSION_VALUE] {
            assert_eq!(w.state.objects[key], root.state.objects[key]);
        }
        w
    };
    let saved = boundary(low + 1, Code::Ok);
    assert_eq!(saved.state.objects[P1_ACK].version, 1);
    finish(
        pressure::cold_start(&saved),
        "saved-cold",
        &[256, 257],
        &proof,
    );

    let failed = boundary(low, Code::Gas);
    assert_eq!(failed.state.objects[P1_ACK], root.state.objects[P1_ACK]);
    let rejected = failed.audit[start..]
        .iter()
        .find(|e| e.action.as_ref() == Some(&proof))
        .unwrap();
    assert_eq!(rejected.result.gas_charged, 0);

    let cold = pressure::cold_start(&failed);
    finish(failed, "warm", &[256, 257], &proof);
    finish(cold, "cold", &[256, 257, 257], &proof);
}

#[test]
fn reserve_positions() {
    let pack = sequence(true, true, Recovery::Reserve);
    assert_eq!(positions(&pack, 3500, true), [1; 5]);
}
