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
fn position(pack: &Bundle, seed: u64, target: u8, budget: u64) -> usize {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, seed);
    assert!(w.state.step < START);
    pressure::grant(&mut w, START / 64, budget);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    let mut ranges = vec![];
    for _ in 0..8 {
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
            if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
                break;
            }
        }
        assert!(w == replay);
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, budget);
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
        if let Some(&last) = frames.last() {
            assert_eq!(frames, (first..=last).collect::<Vec<_>>());
            assert!(last <= target && next <= last + 1);
        }
        if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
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
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(w.state.objects[key].version, 1);
    }
    assert_eq!(
        &w.state.objects[VERSION_VALUE].bytes[1..],
        &1504606843u32.to_le_bytes()
    );
    let mut second = pressure::cold_start(&w);
    run(&mut second, &policy, &permit, true, VERSION_VALUE);
    assert!(second.audit[w.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    assert_eq!(second.state.service_events, w.state.service_events);
    queries.len() - 1
}

fn positions(pack: &Bundle, budget: u64) -> Vec<usize> {
    std::thread::scope(|scope| {
        [18002, 21205, 30077, 64518, 170]
            .into_iter()
            .enumerate()
            .map(|(k, seed)| scope.spawn(move || position(pack, seed, 31 + k as u8, budget)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    })
}

#[test]
fn cursor_positions() {
    let pack = sequence(true, true, Recovery::Cursor(5));
    let counts = positions(&pack, 3500);
    assert_eq!(counts, [2, 2, 1, 1, 1]);
}
