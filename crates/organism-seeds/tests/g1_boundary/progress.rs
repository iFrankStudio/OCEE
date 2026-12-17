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
    let pack = sequence(true, true, Recovery::StableCursor);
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
            if paused {
                assert_eq!(cursor.bytes[2], 75 - 3 * saves as u8);
            } else {
                assert_eq!(u64::from(cursor.bytes[2]), sends[0].1 / 4);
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
        if matches!(strategy, Recovery::WideCursor | Recovery::LeanCursor) {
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

pub(in super::super) fn binary_sample(blocks: &mut [Block]) {
    let read = blocks.iter_mut().find(|x| x.id == "result_read").unwrap();
    let Terminator::Yield { call, .. } = &mut read.terminator else {
        unreachable!()
    };
    assert_eq!(*call, WorldCall::Read);
    *call = WorldCall::ReadBinary;
    // A binary receipt has one status byte. Only success carries a body.
    let sample = blocks.iter_mut().find(|x| x.id == "result_sample").unwrap();
    let at = sample
        .instructions
        .iter()
        .position(|x| x.id == 331)
        .unwrap();
    assert_eq!(sample.instructions[at + 1].id, 332);
    sample.instructions.splice(
        at..at + 2,
        [
            i(331, Op::ConstU32(1)),
            i(810, Op::Len(330)),
            i(811, Op::Sub(810, 331)),
            i(332, Op::Slice(330, 331, 811)),
        ],
    );
}

#[test]
fn early_reserve() {
    for strategy in [Recovery::BinarySample, Recovery::LeanCursor] {
        let pack = sequence(true, true, strategy);
        for (seed, target) in [(114017, 16), (113381, 17), (118618, 18)] {
            early_trial(&pack, seed, target, strategy);
        }
    }
}

fn early_trial(pack: &Bundle, seed: u64, target: u8, strategy: Recovery) {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, seed);
    pressure::grant(&mut w, START / 64, 1440);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let finish = |mut w: World| {
        if w.state.organisms[&ORGANISM_ID].last_return != Some(Value::U32(1)) {
            w = pressure::cold_start(&w);
            let (_, sends) = search_epoch(&mut w, &policy, &permit);
            assert!(sends.is_empty());
        }
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    };
    let legacy = strategy == Recovery::LeanCursor;
    let stalled = legacy && target == 18;
    let mut candidate = 16;
    for round in 0..if stalled { 6 } else { 8 } {
        w = pressure::reset_execution(&w);
        let prefix = w.clone();
        let threshold = prefix
            .state
            .objects
            .get(DEFERRED)
            .map_or(960, |o| 660 + 4 * u64::from(o.bytes[3]));
        let (balance, sends) = search_epoch(&mut w, &policy, &permit);
        println!(
            "early seed={seed} round={round} balance={balance:?} sends={sends:?} ack={}",
            w.state.objects[P1_ACK].version
        );
        assert_eq!(sends.len(), usize::from(balance.unwrap() >= threshold));
        if legacy && (round < 3 || stalled) {
            assert!(sends.is_empty());
        }
        if sends.is_empty() {
            assert_eq!(w.state.objects[DEFERRED].bytes[0], candidate);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(2))
            );
            continue;
        }
        assert_eq!(sends[0].0, candidate);
        if candidate != target {
            candidate += 1;
            continue;
        }
        assert_eq!(w.state.objects[P1_ACK].version, 1);
        for amount in [threshold - 1, threshold] {
            let mut fork = prefix.clone();
            let period = START / 64 + round;
            pressure::grant(&mut fork, period, 1440 - balance.unwrap() + amount);
            pressure::grant(&mut fork, period + 1, 1440);
            let (seen, probes) = search_epoch(&mut fork, &policy, &permit);
            println!(
                "early seed={seed} threshold={threshold} seen={seen:?} probes={probes:?} ack={}",
                fork.state.objects[P1_ACK].version
            );
            assert_eq!(seen, Some(amount));
            if amount < threshold {
                assert!(probes.is_empty());
                assert_eq!(fork.state.objects[DEFERRED].bytes[0], target);
                assert_eq!(
                    fork.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(2))
                );
                assert_eq!(fork.state.objects[P1_ACK].version, 0);
                fork = pressure::cold_start(&fork);
                let (_, retried) = search_epoch(&mut fork, &policy, &permit);
                assert_eq!(retried, sends);
            } else {
                assert_eq!(probes, sends);
            }
            assert_eq!(fork.state.objects[P1_ACK].version, 1);
            finish(fork);
        }
        assert!(!stalled);
        finish(w);
        return;
    }
    assert!(stalled);
    assert_eq!(ledger(&w), [256]);
}

#[test]
fn sample_phase() {
    let pack = sequence(true, true, Recovery::BinarySample);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = paid_protocol(&policy, 64, 118618);
    let mut replay = World::from_snapshot(&root.snapshot_json()).unwrap();
    for phase in [15, 16] {
        while root.state.step < phase * 256 {
            assert_eq!(root.tick(None), replay.tick(None));
        }
        assert!(root == replay);
        let mut w = root.clone();
        pressure::grant(&mut w, phase * 4, 1440);
        let mut candidate = 16;
        let mut pauses = 0;
        for round in 0..12 {
            w = pressure::reset_execution(&w);
            let before = w.state.objects.get(DEFERRED).cloned();
            let (balance, sends) = search_epoch(&mut w, &policy, &permit);
            let hello: ocee_world_kernel::HelloSample =
                serde_json::from_slice(&w.state.objects["/public/C/hello"].bytes).unwrap();
            let req = w
                .state
                .protocol_service
                .as_ref()
                .unwrap()
                .protocol
                .decode(&hello.request)
                .unwrap();
            assert_eq!(req.operation, Operation::Hello);
            assert_eq!(u64::from(req.request_id), phase + round / 4);
            assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            println!(
                "phase {phase} round={round} id={} len={} balance={balance:?} sends={sends:?}",
                req.request_id,
                hello.request.len()
            );
            if req.request_id == 17 {
                assert_eq!(hello.request.len(), 13);
                assert!(sends.is_empty());
                assert_eq!(candidate, 17);
                assert_eq!(w.state.objects.get(DEFERRED), before.as_ref());
                assert!(balance.unwrap() < 924);
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(2))
                );
                pauses += 1;
            } else if round < 3 || candidate == 19 {
                assert!(sends.is_empty());
            } else {
                assert_eq!(hello.request.len(), 12);
                assert_eq!(sends.len(), 1);
                assert_eq!(sends[0].0, candidate);
                if candidate == 18 {
                    assert_eq!(w.state.objects[P1_ACK].version, 1);
                }
                candidate += 1;
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(candidate, 19);
        assert_eq!(pauses, if phase == 16 { 4 } else { 0 });
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    }
}

// Read each plain byte once. Preserve the invalid-marker edge and the
// original bounded loop. Only validated escaped bytes reach the pair block.
pub(in super::super) fn reuse_sample(blocks: &mut Vec<Block>) {
    let plain = blocks.remove(blocks.iter().position(|x| x.id == "s343_copy").unwrap());
    let read = blocks.iter_mut().find(|x| x.id == "s343_read").unwrap();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut read.terminator
    else {
        unreachable!()
    };
    assert_eq!(if_false, "s343_marker");
    false_args.push(801);
    let marker = blocks.iter_mut().find(|x| x.id == "s343_marker").unwrap();
    assert_eq!(marker.params, plain.params);
    marker.params.push(n(810));
    let Op::EqU32(801, delimiter) = marker.instructions[1].op else {
        unreachable!()
    };
    marker.instructions = vec![
        i(811, Op::EqU32(810, delimiter)),
        i(801, Op::ConstU32(1)),
        i(802, Op::Add(800, 801)),
        i(803, Op::PackByte(810)),
        i(804, Op::Concat(343, 803)),
    ];
    let Terminator::Branch {
        condition,
        if_false,
        false_args,
        ..
    } = &mut marker.terminator
    else {
        unreachable!()
    };
    let Terminator::Jump { target, args } = plain.terminator else {
        unreachable!()
    };
    *condition = 811;
    *if_false = target;
    *false_args = args;
    let unmask = blocks.iter_mut().find(|x| x.id == "s343_unmask").unwrap();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut unmask.terminator
    else {
        unreachable!()
    };
    assert_eq!(if_false, "s343_pair");
    false_args.extend([801, 802, 804]);
    let pair = blocks.iter_mut().find(|x| x.id == "s343_pair").unwrap();
    pair.params.extend([n(801), n(802), n(804)]);
    pair.instructions.drain(..4);
}

#[test]
fn reuse_sample_phase() {
    let pack = sequence(true, true, Recovery::ReuseSample);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = paid_protocol(&policy, 64, 118618);
    let mut replay = World::from_snapshot(&root.snapshot_json()).unwrap();
    let mut escaped = 0;
    for epoch in [64, 67, 68] {
        while root.state.step < epoch * 64 {
            assert_eq!(root.tick(None), replay.tick(None));
        }
        assert!(root == replay);
        let mut w = root.clone();
        pressure::grant(&mut w, epoch, 1440);
        let mut candidate = 16;
        for round in 0..8 {
            w = pressure::reset_execution(&w);
            let threshold = w
                .state
                .objects
                .get(DEFERRED)
                .map_or(960, |o| 660 + 4 * u64::from(o.bytes[3]));
            let (balance, sends) = search_epoch(&mut w, &policy, &permit);
            let hello: ocee_world_kernel::HelloSample =
                serde_json::from_slice(&w.state.objects["/public/C/hello"].bytes).unwrap();
            let req = w
                .state
                .protocol_service
                .as_ref()
                .unwrap()
                .protocol
                .decode(&hello.request)
                .unwrap();
            assert_eq!(u64::from(req.request_id), (epoch + round) / 4);
            println!("phase epoch={epoch} round={round} id={} threshold={threshold} balance={balance:?} sends={sends:?}",req.request_id);
            if candidate <= 18 {
                assert_eq!(sends.len(), usize::from(balance.unwrap() >= threshold));
                if candidate > 16 {
                    assert_eq!(sends.len(), 1);
                }
                if !sends.is_empty() {
                    if req.request_id == 17 {
                        escaped += 1;
                    }
                    assert_eq!(sends[0].0, candidate);
                    if candidate == 18 {
                        assert_eq!(w.state.objects[P1_ACK].version, 1);
                    }
                    candidate += 1;
                }
            } else {
                assert!(sends.is_empty());
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(candidate, 19);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    }
    assert!(escaped > 0);
}

// Local VM check only. The fixture changes the receipt in a cloned
// continuation, never the world or the native comparison runs.
#[test]
fn reuse_sample_rejects_bad_escapes() {
    use ocee_organism_vm::SliceResult;
    for strategy in [Recovery::BinarySample, Recovery::ReuseSample] {
        let pack = sequence(true, true, strategy);
        let policy = Policy {
            bundle: &pack,
            group: Group::C,
            flags: settings(Group::C, 1),
        };
        let (mut w, permit) = paid_protocol(&policy, 64, 118618);
        while w.state.step < START {
            w.tick(None);
        }
        w = pressure::reset_execution(&w);
        for _ in 0..64 {
            policy.step(&mut w, &permit).unwrap();
            if matches!(&w.audit.last().unwrap().action,Some(Action::Read{key,..}) if key=="/public/C/hello")
            {
                break;
            }
        }
        let org = &w.state.organisms[&ORGANISM_ID];
        let feedback = org.pending_feedback.as_ref().unwrap();
        assert_eq!(feedback[0], 0);
        let hello: ocee_world_kernel::HelloSample = serde_json::from_slice(&feedback[1..]).unwrap();
        let check = |request: Vec<u8>| {
            let mut sample = hello.clone();
            sample.request = request;
            let mut bytes = vec![0];
            bytes.extend(serde_json::to_vec(&sample).unwrap());
            let mut vm = org.vm_continuation.clone().unwrap();
            vm.resume(&pack.programs[1], Some(bytes), 12000).unwrap()
        };
        let wire = hello.request.clone();
        assert!(matches!(
            check(wire.clone()),
            SliceResult::Yielded {
                call: WorldCall::ReadBinary,
                ..
            }
        ));
        for malformed in [vec![17], vec![125, 0], vec![125]] {
            let mut bad = wire.clone();
            bad.splice(bad.len() - 2..bad.len() - 1, malformed);
            assert!(matches!(
                check(bad),
                SliceResult::Returned {
                    output: Value::U32(0),
                    ..
                }
            ));
        }
    }
}
