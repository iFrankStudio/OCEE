use super::*;

// Memory: LL, LE, EL, EE, previous state (2 = gap), estimated L/E lengths,
// observed state and number of unmonitored batches requested.
const COLD: [u8; 9] = [0, 0, 0, 0, 2, 2, 2, 1, 0];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    Track,
    Value,
    Priced,
    Minimum,
}

// For each E duration, how long can L persist before a renewal costs
// at least as much as the next decision it can change?
fn limits(rule: Rule) -> Vec<u8> {
    if rule == Rule::Minimum {
        return vec![0; 26];
    }
    let cost = if rule == Rule::Value { 300 } else { 306 };
    (0..=25i32)
        .map(|e| (1..=25).filter(|&l| 1370 * e > 1463 + cost * l * e).count() as u8)
        .collect()
}

fn monitor(policy: Policy, rule: Rule) -> Program {
    let mut root = timed(policy, false);
    let blocks = &mut root.functions[0].blocks;
    blocks.retain(|q| q.id != "plan" && q.id != "select");
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    // The original paid clock and read survive. Remove the 10n payoff table.
    blocks.push(Block {
        id: "plan".into(),
        params: vec![u(88), b(3), b(2)],
        instructions: vec![
            i(10, Op::ConstU32(4)),
            i(11, Op::Div(88, 10)),
            i(12, Op::ConstU32(0)),
            i(13, Op::EqU32(11, 12)),
            i(14, Op::ConstU32(1)),
        ],
        terminator: Terminator::Branch {
            condition: 13,
            if_true: "count".into(),
            true_args: vec![3, 2, 12],
            if_false: "count".into(),
            false_args: vec![3, 2, 14],
        },
    });
    // Offset zero is the read status. Index 1+2*previous+current selects a
    // transition. For unknown previous state the update lands outside the
    // four counters and is discarded by the slice.
    let mut count = vec![
        i(10, Op::ConstU32(1)),
        i(11, Op::ConstU32(2)),
        i(12, Op::ConstU32(3)),
        i(13, Op::ConstU32(4)),
        i(14, Op::ConstU32(5)),
        i(15, Op::ByteAt(2, 14)),
        i(16, Op::Add(15, 15)),
        i(17, Op::Add(16, 4)),
        i(18, Op::Add(17, 10)),
        i(19, Op::ByteAt(2, 18)),
        i(20, Op::Add(19, 10)),
        i(21, Op::ReplaceByte(2, 18, 20)),
        i(22, Op::Slice(21, 10, 13)),
    ];
    for (base, stay, exit) in [(30, 10, 11), (40, 13, 12)] {
        count.extend([
            i(base, Op::ByteAt(21, stay)),
            i(base + 1, Op::ByteAt(21, exit)),
            i(base + 2, Op::Add(base, base + 1)),
            i(base + 3, Op::Add(base + 2, 11)),
            i(base + 4, Op::Add(base + 1, 10)),
            i(base + 5, Op::Div(base + 3, base + 4)),
        ]);
    }
    let end = if rule == Rule::Track {
        count.extend([
            i(50, Op::ConstU32(0)),
            i(51, Op::PackByte(4)),
            i(52, Op::PackByte(35)),
            i(53, Op::PackByte(45)),
            i(54, Op::PackByte(50)),
            i(55, Op::Concat4(3, 22, 51, 52)),
            i(56, Op::Concat4(55, 53, 51, 54)),
        ]);
        Terminator::Return { value: 56 }
    } else {
        // Add one to the continue score after a gap, to get a pair.
        count.extend([
            i(60, literal(&limits(rule))),
            i(61, Op::ByteAt(60, 45)),
            i(62, Op::Div(61, 35)),
            i(63, Op::Sub(10, 4)),
            i(64, Op::Div(15, 11)),
            i(65, Op::ConstU32(0)),
            i(66, Op::EqU32(63, 65)),
        ]);
        blocks.push(Block {
            id: "value".into(),
            params: vec![b(3), b(22), u(4), u(35), u(45), u(70), u(64)],
            instructions: vec![
                i(71, Op::Add(70, 64)),
                i(72, Op::ConstU32(0)),
                i(73, Op::EqU32(71, 72)),
                i(74, Op::ConstU32(2)),
                i(75, Op::ConstU32(1)),
            ],
            terminator: Terminator::Branch {
                condition: 73,
                if_true: "save".into(),
                true_args: vec![3, 22, 4, 35, 45, 74, 75],
                if_false: "save".into(),
                false_args: vec![3, 22, 4, 35, 45, 4, 72],
            },
        });
        blocks.push(Block {
            id: "save".into(),
            params: vec![b(3), b(22), u(4), u(35), u(45), u(76), u(77)],
            instructions: vec![
                i(50, Op::PackByte(76)),
                i(51, Op::PackByte(4)),
                i(52, Op::PackByte(35)),
                i(53, Op::PackByte(45)),
                i(54, Op::PackByte(77)),
                i(55, Op::Concat4(3, 22, 50, 52)),
                i(56, Op::Concat4(55, 53, 51, 54)),
            ],
            terminator: Terminator::Return { value: 56 },
        });
        Terminator::Branch {
            condition: 66,
            if_true: "value".into(),
            true_args: vec![3, 22, 4, 35, 45, 65, 64],
            if_false: "value".into(),
            false_args: vec![3, 22, 4, 35, 45, 62, 64],
        }
    };
    blocks.push(Block {
        id: "count".into(),
        params: vec![b(3), b(2), u(4)],
        instructions: count,
        terminator: end,
    });
    root.validate().unwrap();
    root
}

struct Trial {
    memory: Vec<u8>,
    path: String,
    net: i64,
}
fn duration(tape: &str, rule: Rule) -> Trial {
    let mut memory = COLD.to_vec();
    let mut counts = [0u8; 4];
    let mut previous = None;
    assert!(tape.len() <= 24);
    let mut skip = false;
    let mut path = String::new();
    let mut net = 0;
    for (index, state) in tape.bytes().enumerate() {
        let policy = if memory[7] == 1 {
            Policy::Recheck
        } else {
            Policy::Marginal
        };
        let early = match state {
            b'E' => 1u8,
            b'L' => 0,
            _ => panic!("invalid state"),
        };
        let values = orders(if early == 1 { 4 } else { 23 });
        if skip {
            assert_eq!(memory[4], 2);
            let r = paid_batch(policy, 64, 8, &values, 120);
            net += 2880 - r.total() as i64;
            path.push('-');
            previous = None;
            skip = false;
            continue;
        }
        path.push(state as char);
        let (batch, out) = execute_batch(
            policy,
            64,
            8,
            &values,
            120,
            monitor(policy, rule),
            Some(&memory),
        );
        let forced = previous.is_none();
        if let Some(last) = previous {
            counts[(2 * last + early) as usize] += 1;
        }
        previous = Some(early);
        let [ll, le, el, ee] = counts;
        let dl = (ll + le + 2) / (le + 1);
        let de = (ee + el + 2) / (el + 1);
        let fee = if rule == Rule::Value { 300.0 } else { 306.0 };
        let worth = rule != Rule::Minimum
            && early == 0
            && 1370.0 - 1463.0 / f64::from(de) > fee * f64::from(dl);
        let pause = rule != Rule::Track && !forced && !worth;
        assert_eq!(
            out,
            [
                ll,
                le,
                el,
                ee,
                if pause { 2 } else { early },
                dl,
                de,
                early,
                u8::from(pause)
            ]
        );
        skip = out[8] == 1;
        let profit = 2880 - batch.total() as i64;
        let raw = match (policy, early) {
            (Policy::Recheck, _) => 23,
            (_, 1) => -1347,
            _ => 116,
        };
        if matches!(rule, Rule::Priced | Rule::Minimum) {
            assert_eq!(
                raw - profit,
                if policy == Policy::Marginal { 306 } else { 310 }
            );
        }
        net += profit;
        println!("DURATION step={index} state={} policy={policy:?} dl={dl} de={de} net={profit} overhead={}",state as char,raw-profit);
        memory = out;
    }
    println!("RUN rule={rule:?} path={path} tape={tape} net={net} memory={memory:?}");
    Trial { memory, path, net }
}

#[test]
fn duration_counts() {
    let alternating = duration("LELELELE", Rule::Track);
    let sustained = duration("LLLLEEEE", Rule::Track);
    assert_eq!(&alternating.memory[5..7], &[1, 1]);
    assert_eq!(&sustained.memory[5..7], &[3, 5]);
}

#[test]
fn duration_renewal() {
    for tape in ["LELELELE", "LLLLEEEE", "LLLLLLLL", "EEELLLLE"] {
        duration(tape, Rule::Value);
    }
}

#[test]
fn duration_value() {
    for policy in [Policy::Marginal, Policy::Recheck] {
        assert_eq!(
            monitor(policy, Rule::Priced).canonical_bytes().len(),
            monitor(policy, Rule::Minimum).canonical_bytes().len()
        );
    }
    for tape in ["EEEELEEE", "ELEELEEE", "EEEELELL"] {
        let paid = duration(tape, Rule::Priced);
        let base = duration(tape, Rule::Minimum);
        assert_eq!(paid.path.as_bytes()[5] != b'-', tape.starts_with("EE"));
        assert_eq!(base.path.as_bytes()[5], b'-');
        println!("VALUE tape={tape} extra={}", paid.net - base.net);
    }
}

// Replay only the actual post-read VM blocks. The four journal bytes
// are carried through unchanged and never used in a decision.
fn suffix(rule: Rule, age: u32) -> Program {
    isolated(monitor(Policy::Marginal, rule), age)
}
fn isolated(mut p: Program, signal: u32) -> Program {
    let blocks = &mut p.functions[0].blocks;
    let start = blocks.iter().position(|q| q.id == "plan").unwrap();
    blocks.drain(..start);
    blocks.insert(
        0,
        Block {
            id: "start".into(),
            params: vec![Param {
                id: 0,
                ty: Type::Bytes,
            }],
            instructions: vec![
                Instruction {
                    id: 1,
                    op: Op::ConstU32(signal),
                },
                Instruction {
                    id: 2,
                    op: literal(&[0; 4]),
                },
            ],
            terminator: Terminator::Jump {
                target: "plan".into(),
                args: vec![1, 2, 0],
            },
        },
    );
    p.validate().unwrap();
    p
}

fn project(tape: &str, programs: &[Program; 2]) -> Trial {
    replay_decisions(tape, programs, [353, -2223])
}
fn replay_decisions(tape: &str, programs: &[Program; 2], payoff: [i64; 2]) -> Trial {
    let mut memory = COLD.to_vec();
    let mut net = 0;
    let mut skip = 0;
    let mut path = String::new();
    for state in tape.bytes() {
        let high = match state {
            b'C' | b'H' => {
                net += if skip > 0 {
                    -777
                } else {
                    payoff[usize::from(state == b'H')]
                };
                state == b'H'
            }
            b'L' | b'E' => {
                let recovery = memory[7] == 1;
                net += if recovery {
                    23
                } else if state == b'E' {
                    -1347
                } else {
                    116
                };
                if skip == 0 {
                    net -= if recovery { 310 } else { 306 };
                }
                state == b'E'
            }
            _ => panic!("invalid sequence"),
        };
        if skip > 0 {
            path.push('-');
            skip -= 1;
            continue;
        }
        path.push(state as char);
        let mut input = vec![0];
        input.extend(&memory);
        let (Value::Bytes(output), _) =
            ocee_organism_vm::run_isolated(&programs[usize::from(high)], input, 10000).unwrap()
        else {
            panic!("expected bytes")
        };
        memory = output[4..].to_vec();
        skip = memory[8];
    }
    Trial { memory, path, net }
}

#[test]
fn duration_space() {
    let [priced, minimum] = [Rule::Priced, Rule::Minimum].map(|r| [suffix(r, 2), suffix(r, 21)]);
    for (tape, p, m) in [
        (
            "EEEELEEE",
            ("EE-ELE-E", -3042, [0, 1, 1, 1, 1, 1, 2, 1, 0]),
            ("EE-EL-EE", -4412, [0, 0, 1, 2, 2, 2, 2, 1, 1]),
        ),
        (
            "ELEELEEE",
            ("EL-EL-EE", -7148, [0, 0, 2, 1, 2, 2, 1, 1, 1]),
            ("EL-EL-EE", -7148, [0, 0, 2, 1, 2, 2, 1, 1, 1]),
        ),
        (
            "EEEELELL",
            ("EE-ELE-L", -3042, [0, 1, 1, 1, 0, 1, 2, 0, 0]),
            ("EE-EL-LL", -2852, [1, 0, 1, 1, 2, 3, 2, 0, 1]),
        ),
    ] {
        for (programs, (path, net, bytes)) in [(&priced, p), (&minimum, m)] {
            let t = project(tape, programs);
            assert_eq!(
                (t.path.as_str(), t.net, t.memory.as_slice()),
                (path, net, bytes.as_slice())
            );
        }
    }
    let mut totals = [[0i64; 4]; 8];
    let mut wins = [0usize; 3];
    for mask in 0..256 {
        let tape: String = (0..8)
            .map(|bit| if mask & (1 << bit) == 0 { 'L' } else { 'E' })
            .collect();
        let p = project(&tape, &priced);
        let m = project(&tape, &minimum);
        let switches = tape.as_bytes().windows(2).filter(|v| v[0] != v[1]).count();
        let row = &mut totals[switches];
        row[0] += 1;
        row[1] += p.net;
        row[2] += m.net;
        row[3] += i64::from(p.net > 8 * 23);
        wins[(1 + (p.net - m.net).signum()) as usize] += 1;
        println!(
            "SEQUENCE tape={tape} switches={switches} path={} net={} baseline={}",
            p.path, p.net, m.net
        );
    }
    println!(
        "SPACE losses_ties_wins={wins:?} beats_r={}",
        totals.iter().map(|r| r[3]).sum::<i64>()
    );
    for q in [0.0f64, 0.1, 0.25, 0.5, 0.75, 1.0] {
        let mut mass = 0.0;
        let mut gain = 0.0;
        for (s, row) in totals.iter().enumerate() {
            let w = 0.5 * q.powi(s as i32) * (1.0 - q).powi(7 - s as i32);
            mass += w * row[0] as f64;
            gain += w * (row[1] - row[2]) as f64;
        }
        assert!((mass - 1.0).abs() < 1e-9);
        println!("WEIGHT q={q} gain={gain:.3}");
    }
}

// An optimistic bound: one reading, then free perfect action selection.
// Use native charges, including the final return, rather than a fee label.
#[test]
fn duration_bound() {
    let mut best = 0i64;
    let mut cheapest = i64::MAX;
    for pos in [4, 23] {
        let values = orders(pos);
        let [m, r, bare] = [Policy::Marginal, Policy::Recheck, Policy::BareVerify]
            .map(|p| 2880 - paid_batch(p, 64, 8, &values, 120).total() as i64);
        let [cm, cr] = [Policy::Marginal, Policy::Recheck].map(|p| {
            let (run, _) = execute_batch(
                p,
                64,
                8,
                &values,
                120,
                monitor(p, Rule::Priced),
                Some(&COLD),
            );
            run.total() as i64 - 2880 + if p == Policy::Marginal { m } else { r }
        });
        assert_eq!(
            (m, r, cm, cr),
            (if pos == 4 { -1347 } else { 116 }, 23, 306, 310)
        );
        best = best.max(m - r);
        cheapest = cheapest.min(cm.min(cr));
        println!("BOUND position={pos} m={m} r={r} bare={bare} cm={cm} cr={cr}");
    }
    let break_even = (cheapest + best - 1) / best;
    println!("LIMIT best={best} cost={cheapest} batches={break_even}");
}

// Record the price from an actual inspection. Deliver the last receipt
// through both hit and fallback paths, then use the same transition estimator.
fn price_root(plan: Option<(i32, bool)>) -> Program {
    let mut p = trader(Policy::BareVerify, 24);
    let blocks = &mut p.functions[0].blocks;
    let i = |id, op| Instruction { id, op };
    for q in blocks.iter_mut() {
        match q.id.as_str() {
            "start" => {
                q.instructions.push(i(88, Op::ConstU32(0)));
                b39_visit_edges(q, |_, a| a.insert(1, 88));
            }
            "round" => {
                q.params.insert(
                    1,
                    Param {
                        id: 88,
                        ty: Type::U32,
                    },
                );
                if let Terminator::RepeatBounded { done_args, .. } = &mut q.terminator {
                    done_args.push(88);
                }
            }
            "choose" => b39_visit_edges(q, |target, a| {
                if target == "source" {
                    a.insert(0, 15)
                }
            }),
            "inspect" => {
                if let Terminator::Yield { call, .. } = &mut q.terminator {
                    *call = WorldCall::ReadMetered;
                }
            }
            "verify" => {
                q.instructions.iter_mut().find(|i| i.id == 13).unwrap().op = Op::ConstU32(49);
                q.instructions
                    .extend([i(17, Op::ConstU32(1)), i(88, Op::ByteAt(2, 17))]);
                b39_visit_edges(q, |_, a| a.insert(0, 88));
            }
            "source" | "lookup" | "emit" => {
                q.params.insert(
                    0,
                    Param {
                        id: 88,
                        ty: Type::U32,
                    },
                );
                b39_visit_edges(q, |target, a| a.insert(usize::from(target == "round"), 88));
            }
            "done" => {
                q.params.push(Param {
                    id: 88,
                    ty: Type::U32,
                });
                q.instructions.push(i(11, literal(b"/self/in")));
                q.terminator = Terminator::Yield {
                    call: WorldCall::ReadBinary,
                    args: vec![11],
                    next: "plan".into(),
                    next_args: vec![88, 10],
                };
            }
            _ => {}
        }
    }
    attach_estimator(
        p,
        plan.map(|(fee, adaptive)| (1456 - fee, 1120 + fee, adaptive)),
    )
}

fn attach_estimator(mut p: Program, plan: Option<(i32, i32, bool)>) -> Program {
    let i = |id, op| Instruction { id, op };
    let blocks = &mut p.functions[0].blocks;
    let mut estimator = monitor(
        Policy::Marginal,
        if plan.is_some() {
            Rule::Priced
        } else {
            Rule::Track
        },
    );
    let tail = &mut estimator.functions[0].blocks;
    let start = tail.iter().position(|q| q.id == "plan").unwrap();
    tail[start].instructions[0].op = Op::ConstU32(16);
    if let Some((saving, loss, adaptive)) = plan {
        // Largest affordable high-price weight per observed cheap count.
        // The second weight includes its +1 prior. A zero limit cannot buy.
        let budget: Vec<u8> = (0..=24)
            .map(|c| ((saving * (c + 1) - 1) / loss) as u8)
            .collect();
        let wait: Vec<u8> = (0..=25i32)
            .map(|d| {
                if adaptive {
                    (d - 1).clamp(1, 3) as u8
                } else {
                    1
                }
            })
            .collect();
        let q = tail.iter_mut().find(|q| q.id == "count").unwrap();
        q.instructions.retain(|i| i.id < 50);
        q.instructions.extend([
            i(60, Op::Add(4, 4)),
            i(61, Op::Add(60, 10)),
            i(62, Op::Add(60, 11)),
            i(63, Op::ByteAt(21, 61)),
            i(64, Op::ByteAt(21, 62)),
            i(65, Op::Add(64, 10)),
            i(66, literal(&budget)),
            i(67, Op::ByteAt(66, 63)),
            i(68, Op::Div(67, 65)),
            i(69, Op::Div(15, 11)),
            i(70, literal(&wait)),
            i(71, Op::ByteAt(70, 45)),
            i(72, Op::EqU32(4, 10)),
        ]);
        q.terminator = Terminator::Branch {
            condition: 72,
            if_true: "value".into(),
            true_args: vec![3, 22, 4, 35, 45, 68, 69, 71],
            if_false: "value".into(),
            false_args: vec![3, 22, 4, 35, 45, 68, 69, 10],
        };
        let value = tail.iter_mut().find(|q| q.id == "value").unwrap();
        value.params.push(Param {
            id: 78,
            ty: Type::U32,
        });
        if let Terminator::Branch { true_args, .. } = &mut value.terminator {
            true_args[6] = 78;
        }
    }
    blocks.extend(tail.drain(start..));
    p.validate().unwrap();
    p
}

#[test]
fn duration_price() {
    let root = price_root(None);
    let mut memory = COLD.to_vec();
    let mut raw = [0; 2];
    for (k, fee) in [8, 120].into_iter().enumerate() {
        let orders = orders(4);
        let lean = paid_batch(Policy::Lean, 64, fee, &orders, 120).total();
        raw[k] = paid_batch(Policy::BareVerify, 64, fee, &orders, 120).total();
        println!("QUOTE fee={fee} lean={lean} verify={}", raw[k]);
    }
    for (n, &fee) in [8, 8, 8, 120, 120, 120, 120, 8, 120].iter().enumerate() {
        let pos = if n == 8 { 24 } else { 4 };
        let (r, out) = execute_batch(
            Policy::BareVerify,
            64,
            fee,
            &orders(pos),
            120,
            root.clone(),
            Some(&memory),
        );
        let high = usize::from(fee == 120);
        assert_eq!(out[7] as usize, high);
        if n == 7 {
            assert_eq!(out, [2, 1, 1, 3, 0, 2, 3, 0, 0]);
        }
        println!(
            "SENSE fee={fee} pos={pos} net={} overhead={} memory={out:?}",
            2880 - r.total() as i64,
            r.total() - raw[high]
        );
        memory = out;
    }
}

fn prices(tape: &str, fee: i32, adaptive: bool) -> Trial {
    price_trial(tape, Some(fee), adaptive)
}

fn price_trial(tape: &str, fee: Option<i32>, adaptive: bool) -> Trial {
    run_prices(tape, fee, adaptive, Pairing::Always)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pairing {
    Always,
    Never,
    Evidence,
}

fn run_prices(tape: &str, fee: Option<i32>, adaptive: bool, pair: Pairing) -> Trial {
    let (program, policy, charges) = match fee {
        Some(f) => (
            price_root(Some((f, adaptive))),
            Policy::BareVerify,
            [2527, 5103],
        ),
        None => (
            renewal_probe(adaptive, pair),
            Policy::Calibrate,
            [2697, 4346],
        ),
    };
    let mut counts = [[0u8; 2]; 2];
    let mut memory = COLD.to_vec();
    let mut last: Option<usize> = None;
    let mut skip = 0;
    let mut path = String::new();
    let mut net = 0;
    assert!(tape.len() <= 24);
    for state in tape.bytes() {
        let high = match state {
            b'H' => 1,
            b'C' => 0,
            _ => panic!("unknown price"),
        };
        let price = [8, 120][high];
        if skip != 0 {
            let r = paid_batch(Policy::Lean, 64, price, &orders(4), 120);
            assert_eq!(r.total(), 3657);
            net += 2880 - r.total() as i64;
            path.push('-');
            skip -= 1;
            last = None;
            continue;
        }
        let (r, out) = execute_batch(
            policy,
            64,
            price,
            &orders(4),
            120,
            program.clone(),
            Some(&memory),
        );
        if let Some(previous) = last {
            counts[previous][high] += 1;
        }
        let [[cc, ch], [hc, hh]] = counts;
        let dc = (cc + ch + 2) / (ch + 1);
        let dh = (hh + hc + 2) / (hc + 1);
        let [cheap, expensive] = counts[high].map(|n| i32::from(n) + 1);
        let bonus = match pair {
            Pairing::Always => true,
            Pairing::Never => false,
            Pairing::Evidence => expensive <= 2,
        };
        let renew = (bonus && last.is_none())
            || match fee {
                Some(f) => 1456 * cheap - 1120 * expensive > f * (cheap + expensive),
                None => 1649 * cheap > 689 * (cheap + expensive),
            };
        let pause = if renew {
            0
        } else if adaptive && high == 1 {
            dh.saturating_sub(1).clamp(1, 3)
        } else {
            1
        };
        assert_eq!(
            out,
            [
                cc,
                ch,
                hc,
                hh,
                if renew { high as u8 } else { 2 },
                dc,
                dh,
                high as u8,
                pause
            ]
        );
        skip = out[8];
        memory = out;
        path.push(state as char);
        net += 2880 - r.total() as i64;
        last = Some(high);
        assert_eq!(r.total(), charges[high]);
        println!(
            "PRICE_STATE state={} dc={dc} dh={dh} pause={pause} cost={}",
            state as char,
            r.total()
        );
    }
    println!("PRICE_RUN policy={policy:?} tape={tape} adaptive={adaptive} pair={pair:?} path={path} net={net}");
    Trial { path, net, memory }
}

#[test]
fn duration_pause() {
    for tape in ["HHHHCCCC", "CCCCCCCC", "HHHHHHHH"] {
        prices(tape, 300, true);
        prices(tape, 300, false);
    }
}

fn price_programs(fee: i32, adaptive: bool) -> [Program; 2] {
    [8, 120].map(|price| isolated(price_root(Some((fee, adaptive))), price))
}

#[test]
fn duration_calibrated() {
    let tape = "CCCHCHCCHCCHCH";
    let old = prices(tape, 300, true);
    let new = prices(tape, 326, true);
    assert_eq!(old.path, "CCCH-HCCHCCHCH");
    assert_eq!(new.path, "CCCH-HCCHCCHC-");
    assert_eq!(&new.memory[..4], &[4, 3, 3, 0]);
    assert_eq!(&old.memory[..4], &[4, 4, 3, 0]);
    assert_eq!(new.net - old.net, 1446);
    for adaptive in [true, false] {
        let native = prices("HHHHCCCC", 326, adaptive);
        let replay = project("HHHHCCCC", &price_programs(326, adaptive));
        assert_eq!(
            (native.path, native.net, native.memory),
            (replay.path, replay.net, replay.memory)
        );
    }
}

#[test]
fn duration_price_space() {
    let [adaptive, single] = [true, false].map(|a| price_programs(326, a));
    let mut stats = [[0; 3]; 3];
    let mut totals = [[0i64; 5]; 8];
    for mask in 0..256 {
        let tape: String = (0..8)
            .map(|bit| if mask & (1 << bit) == 0 { 'C' } else { 'H' })
            .collect();
        let switches = tape.as_bytes().windows(2).filter(|v| v[0] != v[1]).count();
        let a = project(&tape, &adaptive);
        let s = project(&tape, &single);
        let bare = tape
            .bytes()
            .map(|v| if v == b'C' { 679 } else { -1897 })
            .sum::<i64>();
        let row = &mut totals[switches];
        row[0] += 1;
        row[1] += a.net;
        for (j, base) in [s.net, -777 * 8, bare].into_iter().enumerate() {
            stats[j][(1 + (a.net - base).signum()) as usize] += 1;
            row[j + 2] += base;
        }
        println!(
            "PRICE_PATH tape={tape} switches={switches} path={} net={} single={} bare={bare}",
            a.path, a.net, s.net
        );
    }
    println!("PRICE_SPACE losses_ties_wins={stats:?}");
    for q in [0.0f64, 0.1, 0.25, 0.5, 0.75, 1.0] {
        let weighted = [0, 1, 2, 3, 4].map(|j| {
            totals
                .iter()
                .enumerate()
                .map(|(k, row)| {
                    0.5 * q.powi(k as i32) * (1.0 - q).powi(7 - k as i32) * row[j] as f64
                })
                .sum::<f64>()
        });
        assert!((weighted[0] - 1.0).abs() < 1e-9);
        println!("PRICE_WEIGHT q={q} nets={:.2?}", &weighted[1..]);
    }
}

// The existing calibration trader keeps the last paid verification price
// in register 81 even after it stops buying. Export only on loop exit.
fn probe_root(plan: Option<(i32, i32, bool)>) -> Program {
    let mut p = trader(Policy::Calibrate, 24);
    for q in &mut p.functions[0].blocks {
        if let Terminator::RepeatBounded { done_args, .. } = &mut q.terminator {
            done_args.push(81);
        }
        if q.id == "done" {
            q.params.push(Param {
                id: 81,
                ty: Type::U32,
            });
            q.instructions.push(Instruction {
                id: 11,
                op: literal(b"/self/in"),
            });
            q.terminator = Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![11],
                next: "plan".into(),
                next_args: vec![81, 10],
            };
        }
    }
    attach_estimator(p, plan)
}

#[test]
fn duration_probe() {
    for fee in [8, 120] {
        let values = orders(4);
        let policy = Policy::Calibrate;
        let raw = paid_batch(policy, 64, fee, &values, 120);
        for plan in [None, Some((1130, 1446, true))] {
            let (r, out) =
                execute_batch(policy, 64, fee, &values, 120, probe_root(plan), Some(&COLD));
            assert_eq!(r.path, raw.path);
            assert_eq!(
                r.path.bytes().filter(|&b| b != b'S').count(),
                if fee == 8 { 23 } else { 1 }
            );
            assert_eq!(out[7], u8::from(fee == 120));
            println!(
                "PROBE fee={fee} plan={plan:?} raw={} total={} net={}",
                raw.total(),
                r.total(),
                2880 - r.total() as i64
            );
        }
    }
}

#[test]
fn duration_exposure() {
    let [adaptive, fixed] = [true, false]
        .map(|pause| [8, 120].map(|price| isolated(probe_root(Some((960, 689, pause))), price)));
    let mut stats = [[0; 3]; 4];
    let mut sums = [0i64; 5];
    let mut worst = [i64::MAX; 5];
    for mask in 0..256 {
        let tape: String = (0..8)
            .map(|bit| if mask & (1 << bit) == 0 { 'C' } else { 'H' })
            .collect();
        let a = replay_decisions(&tape, &adaptive, [183, -1466]);
        let f = replay_decisions(&tape, &fixed, [183, -1466]);
        if matches!(tape.as_str(), "HHHHCCCC" | "CHHCCCHH") {
            for (pause, result) in [(true, &a), (false, &f)] {
                let native = price_trial(&tape, None, pause);
                assert_eq!(
                    (&native.path, native.net, &native.memory),
                    (&result.path, result.net, &result.memory)
                );
            }
        }
        let high = tape.bytes().filter(|&v| v == b'H').count() as i64;
        let nets = [
            a.net,
            f.net,
            -777 * 8,
            679 * 8 - 2576 * high,
            449 * 8 - 1649 * high,
        ];
        for (j, &v) in nets.iter().enumerate() {
            sums[j] += v;
            worst[j] = worst[j].min(v);
            if j > 0 {
                stats[j - 1][(1 + (a.net - v).signum()) as usize] += 1;
            }
        }
        println!("EXPOSURE tape={tape} path={} nets={nets:?}", a.path);
    }
    println!("RISK sums={sums:?} worst={worst:?} losses_ties_wins={stats:?}");
}

// Keep identical opcode counts. The previous state is 0, 1, or 2 (gap).
// Dividing by 3 instead of 2 removes the compulsory renewal after a gap.
fn renewal_probe(adaptive: bool, pair: Pairing) -> Program {
    let mut p = probe_root(Some((960, 689, adaptive)));
    if pair != Pairing::Always {
        let count = p.functions[0]
            .blocks
            .iter_mut()
            .find(|b| b.id == "count")
            .unwrap();
        let bonus = &mut count
            .instructions
            .iter_mut()
            .find(|i| i.id == 69)
            .unwrap()
            .op;
        assert!(matches!(*bonus, Op::Div(15, 11)));
        // Register 65 holds 1 + observed transitions to high in this row.
        *bonus = Op::Div(15, if pair == Pairing::Evidence { 65 } else { 12 });
        p.validate().unwrap();
    }
    p
}

#[test]
fn duration_optional() {
    let modes = [Pairing::Always, Pairing::Never];
    let programs = modes.map(|pair| [8, 120].map(|fee| isolated(renewal_probe(true, pair), fee)));
    let mut stats = [0; 3];
    let mut sum = 0;
    let mut transitions = [0u32; 2];
    for mask in 0..256 {
        let tape: String = (0..8)
            .map(|bit| if mask & (1 << bit) == 0 { 'C' } else { 'H' })
            .collect();
        let [forced, free] = [0, 1].map(|j| replay_decisions(&tape, &programs[j], [183, -1466]));
        let diff = free.net - forced.net;
        stats[(1 + diff.signum()) as usize] += 1;
        sum += diff;
        for (j, r) in [&forced, &free].into_iter().enumerate() {
            transitions[j] += r.memory[..4].iter().map(|&v| u32::from(v)).sum::<u32>();
            if matches!(tape.as_str(), "HHHHHHHH" | "HHHHHCCC") {
                let native = run_prices(&tape, None, true, modes[j]);
                assert_eq!(
                    (&native.path, native.net, &native.memory),
                    (&r.path, r.net, &r.memory)
                );
            }
        }
        println!(
            "PAIR tape={tape} forced={} free={} delta={diff}",
            forced.path, free.path
        );
    }
    println!("PAIR_SUM losses_ties_wins={stats:?} delta={sum} transitions={transitions:?}");
}

#[test]
fn duration_phase() {
    // Same endpoints, frequency and transition counts, different phase.
    for (tape, delta) in [("HHCCHHCC", -3569), ("HHCHHCCC", 1649)] {
        let [adaptive, fixed] = [true, false].map(|pause| price_trial(tape, None, pause));
        assert_eq!(adaptive.net - fixed.net, delta);
    }
}

#[test]
fn duration_evidence() {
    let modes = [Pairing::Always, Pairing::Evidence];
    let programs = modes.map(|pair| [8, 120].map(|fee| isolated(renewal_probe(true, pair), fee)));
    for mask in 0..8 {
        let suffix: String = (0..3)
            .map(|i| if mask & (1 << i) == 0 { 'C' } else { 'H' })
            .collect();
        let tape = format!("HHHHHHHHHH{suffix}");
        let [a, b] = [0, 1].map(|j| replay_decisions(&tape, &programs[j], [183, -1466]));
        assert_eq!(&a.path[..10], "HH--HH---H");
        assert_eq!(b.path, "HH--HH---H---");
        if mask == 0 || mask == 7 {
            for (j, r) in [&a, &b].into_iter().enumerate() {
                let native = run_prices(&tape, None, true, modes[j]);
                assert_eq!(
                    (&native.path, native.net, &native.memory),
                    (&r.path, r.net, &r.memory)
                );
            }
        }
        println!(
            "EVIDENCE suffix={suffix} forced={} gated={} delta={}",
            a.path,
            b.path,
            b.net - a.net
        );
    }
}

#[path = "b39_transfer.rs"]
mod transfer;
