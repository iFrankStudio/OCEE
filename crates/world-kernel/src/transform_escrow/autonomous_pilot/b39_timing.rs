use super::*;

// The 10n calibration is frozen. Index by paid orders since the first miss,
// not by a source version, nonce, or an environment-supplied schedule.
fn scores() -> Vec<u8> {
    (0..=23i32)
        .map(|k| {
            let gain = match k {
                0 => -87,
                1 => -88,
                _ => 77 * k - 247,
            };
            (10 + (gain + gain.signum() * 5) / 10) as u8
        })
        .collect()
}

fn timed(policy: Policy, one_bit: bool) -> Program {
    let mut root = trader(policy, 24);
    let blocks = &mut root.functions[0].blocks;
    let i = |id, op| Instruction { id, op };
    let u = |id| Param { id, ty: Type::U32 };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    for q in blocks.iter_mut() {
        // 88 counts settled orders from the first miss, 89 latches a miss.
        if q.id == "start" {
            q.instructions
                .extend([i(88, Op::ConstU32(0)), i(89, Op::ConstU32(0))]);
        } else {
            q.params.splice(0..0, [u(88), u(89)]);
        }
        let mut age = 88;
        if q.id == "book" {
            q.instructions.push(i(90, Op::Add(88, 89)));
            age = 90;
        }
        let verify = q.id == "verify";
        b39_visit_edges(q, |target, args| {
            let seen = if verify && target == "source" { 87 } else { 89 };
            args.splice(0..0, [age, seen]);
        });
        if q.id == "done" {
            if one_bit {
                q.instructions.extend([
                    i(13, Op::ConstU32(4)),
                    i(14, Op::Div(88, 13)),
                    i(15, Op::ConstU32(0)),
                    i(16, Op::EqU32(14, 15)),
                    i(17, Op::ConstU32(1)),
                    i(18, Op::PackByte(88)),
                    i(19, Op::Concat(12, 18)),
                ]);
                q.terminator = Terminator::Branch {
                    condition: 16,
                    if_true: "select".into(),
                    true_args: vec![19, 15],
                    if_false: "select".into(),
                    false_args: vec![19, 17],
                };
                continue;
            }
            q.instructions.push(i(13, literal(b"/self/in")));
            q.terminator = Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![13],
                next: "plan".into(),
                next_args: vec![88, 12],
            };
        }
    }
    if !one_bit {
        blocks.push(Block {
            id: "plan".into(),
            params: vec![u(88), b(3), b(2)],
            instructions: vec![
                i(10, literal(&scores())),
                i(11, Op::ConstU32(1)),
                i(12, Op::ByteAt(2, 11)),
                i(13, Op::ByteAt(10, 12)),
                i(14, Op::ByteAt(10, 88)),
                i(15, Op::Add(13, 14)),
                i(16, Op::ConstU32(21)),
                i(17, Op::Div(15, 16)),
                i(18, Op::ConstU32(0)),
                i(19, Op::EqU32(17, 18)),
                i(20, Op::PackByte(88)),
                i(21, Op::PackByte(12)),
                i(22, Op::Concat(20, 21)),
                i(23, Op::Concat(3, 22)),
            ],
            terminator: Terminator::Branch {
                condition: 19,
                if_true: "select".into(),
                true_args: vec![23, 18],
                if_false: "select".into(),
                false_args: vec![23, 11],
            },
        });
    }
    blocks.push(Block {
        id: "select".into(),
        params: vec![b(3), u(4)],
        instructions: vec![i(10, Op::PackByte(4)), i(11, Op::Concat(3, 10))],
        terminator: Terminator::Return { value: 11 },
    });
    root.validate().unwrap();
    root
}

fn chain(positions: &[u8]) -> (String, i64) {
    sequence(positions, None)
}
fn sequence(positions: &[u8], reference: Option<[[i64; 2]; 2]>) -> (String, i64) {
    let mut history = vec![0; 3];
    let mut choices = String::new();
    let mut net = 0;
    for &position in positions {
        let (memory, profit) = step(position, &history);
        if let Some(table) = reference {
            assert_eq!(
                profit,
                table[usize::from(position == 23)][history[2] as usize]
            );
        }
        net += profit;
        choices.push(if history[2] == 1 { 'R' } else { 'M' });
        history = memory;
    }
    println!("CHAIN choices={choices} net={net}");
    (choices, net)
}

fn orders(position: u8) -> [u8; 24] {
    let mut values = [7; 24];
    if position != 0 {
        values[usize::from(position) - 1..].fill(8);
    }
    values
}

fn step(position: u8, history: &[u8]) -> (Vec<u8>, i64) {
    let policy = match history[2] {
        0 => Policy::Marginal,
        1 => Policy::Recheck,
        _ => panic!("invalid selection"),
    };
    let root = timed(policy, false);
    let values = orders(position);
    let (r, memory) = execute_batch(policy, 64, 8, &values, 120, root, Some(history));
    let k = if position == 0 { 0 } else { 25 - position };
    let estimate = |age: u8| match age {
        0 => -87,
        1 => -88,
        _ => 1524 - 77 * i32::from((25 - age) - 2),
    };
    let score = |age| (f64::from(estimate(age)) / 10.0).round() as i32;
    let buy = score(k) + score(history[0]) > 0;
    assert_eq!(memory, [k, history[0], u8::from(buy)]);
    assert_eq!(r.path.find('M').map_or(0, |j| j + 1), position as usize);
    let profit = 2880 - r.total() as i64;
    println!("TIMED policy={policy:?} position={position} k={k} next={buy} net={profit}");
    (memory, profit)
}

#[test]
fn timing_handoff() {
    let (choices, _) = chain(&[4, 0, 0, 24, 22, 2, 23]);
    assert_eq!(choices, "MRRMMMR");
    assert_eq!(chain(&[23]).0, "M");
}

#[test]
fn timing_reversal() {
    let mut table = [[0; 2]; 2];
    let mut fixed = [0; 2];
    let mut lean = [0; 2];
    for (row, pos) in [4, 23].into_iter().enumerate() {
        for (col, p) in [Policy::Marginal, Policy::Recheck].into_iter().enumerate() {
            let (_, profit) = step(pos, &[0, 0, col as u8]);
            let raw = 2880 - paid_batch(p, 64, 8, &orders(pos), 120).total() as i64;
            table[row][col] = profit;
            fixed[col] += 4 * profit;
            lean[col] += 4 * raw;
            println!("PAIR pos={pos} policy={p:?} timed={profit} raw={raw}");
        }
    }
    let mut tape = [4, 4, 4, 4, 23, 23, 23, 23];
    for expected in ["MRRRRRMM", "MMMMMRRR"] {
        let (path, profit) = sequence(&tape, Some(table));
        assert_eq!(path, expected);
        println!("REVERSAL path={path} net={profit} fixed={fixed:?} lean={lean:?}");
        tape.reverse();
    }
}

fn compact(positions: &[u8], initial: bool) -> (String, i64) {
    let mut enabled = initial;
    let mut path = String::new();
    let mut net = 0;
    for &position in positions {
        let p = if enabled {
            Policy::Recheck
        } else {
            Policy::Marginal
        };
        path.push(if enabled { 'R' } else { 'M' });
        let (batch, result) =
            execute_batch(p, 64, 8, &orders(position), 120, timed(p, true), Some(&[]));
        let k = if position == 0 { 0 } else { 25 - position };
        assert_eq!(result, [k, u8::from((2..=21).contains(&position))]);
        enabled = result[1] == 1;
        let profit = 2880 - batch.total() as i64;
        net += profit;
        println!("BIT pos={position} policy={p:?} net={profit}");
    }
    println!("COMPACT path={path} net={net}");
    (path, net)
}

#[test]
fn timing_bit() {
    assert_eq!(compact(&[4, 4, 4, 4, 23, 23, 23, 23], false).0, "MRRRRMMM");
    assert_eq!(compact(&[23, 23, 23, 23, 4, 4, 4, 4], false).0, "MMMMMRRR");
    assert_eq!(compact(&[4, 4], true).0, "RR");
    assert_eq!(compact(&[23, 23], true).0, "RM");
}

// IDs 0/1 install the original marginal/recheck program. 2/3 additionally
// measure this batch and return a new itinerary. No host-supplied mode labels.
fn planner(policy: Policy, protected: bool) -> Program {
    let mut root = timed(policy, true);
    let blocks = &mut root.functions[0].blocks;
    let done = blocks.iter_mut().find(|q| q.id == "done").unwrap();
    done.instructions.retain(|i| i.id != 17);
    done.instructions.extend([
        Instruction {
            id: 20,
            op: literal(&[0, 0, 0, if protected { 3 } else { 2 }]),
        },
        Instruction {
            id: 21,
            op: literal(&[1, 1, 1, 3]),
        },
    ]);
    if let Terminator::Branch {
        true_args,
        false_args,
        ..
    } = &mut done.terminator
    {
        true_args[1] = 20;
        false_args[1] = 21;
    }
    let select = blocks.iter_mut().find(|q| q.id == "select").unwrap();
    select.params[1].ty = Type::Bytes;
    select.instructions = vec![Instruction {
        id: 11,
        op: Op::Concat(3, 4),
    }];
    root.validate().unwrap();
    root
}

fn transition(id: u8, pos: u8, protected: bool) -> (i64, Vec<u8>) {
    let mut next = Vec::new();
    let policy = match id {
        0 | 2 => Policy::Marginal,
        1 | 3 => Policy::Recheck,
        _ => panic!("unknown program"),
    };
    let batch = if id >= 2 {
        let (batch, out) = execute_batch(
            policy,
            64,
            8,
            &orders(pos),
            120,
            planner(policy, protected),
            Some(&[]),
        );

        let k = if pos == 0 { 0 } else { 25 - pos };
        let choice = u8::from(k >= 4);
        assert_eq!(
            out,
            [
                k,
                choice,
                choice,
                choice,
                if protected { 3 } else { choice + 2 }
            ]
        );
        next.extend(&out[1..]);
        batch
    } else {
        paid_batch(policy, 64, 8, &orders(pos), 120)
    };
    (2880 - batch.total() as i64, next)
}

fn itinerary(positions: &[u8], protected: bool) -> (String, i64) {
    let mut queue = std::collections::VecDeque::from([3u8]);
    let mut net = 0;
    let mut path = String::new();
    for &pos in positions {
        let id = queue.pop_front().unwrap();
        let (profit, next) = transition(id, pos, protected);
        if !next.is_empty() {
            assert!(queue.is_empty());
        }
        queue.extend(next);
        net += profit;
        path.push(char::from(b'0' + id));
    }
    (path, net)
}

#[test]
fn timing_itinerary() {
    for first_early in [10, 1, 5, 6] {
        let positions: Vec<_> = (1..=9)
            .map(|n| if n >= first_early { 4 } else { 23 })
            .collect();
        let (path, net) = itinerary(&positions, false);
        println!("PLAN early={first_early} path={path} net={net} fixed=207");
    }
}

#[test]
fn timing_protected() {
    for first_early in [10, 1, 5, 6, 2, 3, 4] {
        let positions: Vec<_> = (1..=9)
            .map(|n| if n >= first_early { 4 } else { 23 })
            .collect();
        let (path, net) = itinerary(&positions, true);
        assert_eq!(path.bytes().step_by(4).collect::<Vec<_>>(), b"333");
        println!("PROTECTED early={first_early} path={path} net={net} fixed=207");
    }
}

#[test]
fn timing_space() {
    // Finite transition table, no cloned balances or VM states.
    let mut table = std::collections::BTreeMap::new();
    let mut verify = [0; 2];
    for (i, pos) in [23, 4].into_iter().enumerate() {
        verify[i] = 2880 - paid_batch(Policy::BareVerify, 64, 8, &orders(pos), 120).total() as i64;
        for (id, guard) in [(0, false), (1, false), (2, false), (3, false), (3, true)] {
            table.insert((id, pos, guard), transition(id, pos, guard));
        }
    }
    let evaluate = |mask: usize, guard: bool| {
        let mut queue = std::collections::VecDeque::from([3u8]);
        let mut total = [0i64; 4];
        for j in 0..9 {
            let early = (mask >> j) & 1;
            let pos = [23, 4][early];
            let id = queue.pop_front().unwrap();
            let (profit, next) = &table[&(id, pos, guard && id >= 2)];
            if !next.is_empty() {
                assert!(queue.is_empty());
            }
            queue.extend(next);
            total[0] += profit;
            total[1] += table[&(0, pos, false)].0;
            total[2] += table[&(1, pos, false)].0;
            total[3] += verify[early];
        }
        total
    };
    // Frozen native reference totals, including the final unused itinerary.
    for (early, plain, guarded) in [
        (10, Some(607), 411),
        (1, Some(-147), -147),
        (5, Some(-1233), 132),
        (6, Some(-5245), -3978),
        (2, None, -4257),
        (3, None, -2794),
        (4, None, -1331),
    ] {
        let mask = (511usize << (early - 1)) & 511;
        if let Some(net) = plain {
            assert_eq!(evaluate(mask, false)[0], net);
        }
        assert_eq!(evaluate(mask, true)[0], guarded);
    }
    for guard in [false, true] {
        let rows: Vec<_> = (0..512).map(|mask| evaluate(mask, guard)).collect();
        let sums = [0, 1, 2, 3].map(|col| rows.iter().map(|r| r[col]).sum::<i64>());
        let wins = [1, 2, 3].map(|col| rows.iter().filter(|r| r[0] > r[col]).count());
        let lo = rows.iter().map(|r| r[0]).min().unwrap();
        let hi = rows.iter().map(|r| r[0]).max().unwrap();
        println!("SPACE protected={guard} sums={sums:?} wins={wins:?} lo={lo} hi={hi}");
    }
}

// Memory = four observed balance bins (late M/R, early M/R), age, next mode.
// Only the deployed arm gets a new observation. Zero denotes an untried arm.
fn learner(policy: Policy, pooled: bool) -> Program {
    balance_root(policy, pooled, false)
}
fn balance_root(policy: Policy, pooled: bool, freeze: bool) -> Program {
    let mut root = timed(policy, false);
    let blocks = &mut root.functions[0].blocks;
    blocks.retain(|q| q.id != "plan");
    let i = |id, op| Instruction { id, op };
    let u = |id| Param { id, ty: Type::U32 };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let mode = u32::from(policy == Policy::Recheck);
    blocks.push(Block {
        id: "plan".into(),
        params: vec![u(88), b(3), b(2)],
        instructions: vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::ConstU32(4)),
            i(12, Op::Slice(2, 10, 11)),
            i(13, Op::Div(88, 11)),
            i(14, Op::ConstU32(0)),
            i(15, Op::EqU32(13, 14)),
            i(16, Op::ConstU32(if pooled { 0 } else { 2 })),
            i(17, Op::PackByte(88)),
        ],
        terminator: Terminator::Branch {
            condition: 15,
            if_true: "sense".into(),
            true_args: vec![3, 12, 17, 14],
            if_false: "sense".into(),
            false_args: vec![3, 12, 17, 16],
        },
    });
    let state = || vec![b(3), b(4), b(5), u(6)];
    blocks.push(Block {
        id: "sense".into(),
        params: state(),
        instructions: vec![i(10, literal(b"/sys/resource-status"))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![10],
            next: "learn".into(),
            next_args: vec![3, 4, 5, 6],
        },
    });
    let mut params = state();
    params.push(b(2));
    blocks.push(Block {
        id: "learn".into(),
        params,
        instructions: vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::Len(2)),
            i(12, Op::Sub(11, 10)),
            i(13, Op::Slice(2, 10, 12)),
            i(14, literal(b"a_available")),
            i(15, Op::JsonFieldU32(13, 14)),
            i(16, Op::ConstU32(16)),
            i(17, Op::Div(15, 16)),
            i(18, Op::ConstU32(mode)),
            i(19, Op::ConstU32(1 - mode)),
            i(20, Op::Add(6, 18)),
            i(21, Op::Add(6, 19)),
            i(22, Op::ReplaceByte(4, 20, 17)),
            i(23, Op::ByteAt(4, 21)),
            i(24, Op::Concat(3, 22)),
            i(25, Op::Concat(24, 5)),
            i(26, Op::ConstU32(0)),
            i(27, Op::EqU32(23, 26)),
        ],
        terminator: Terminator::Branch {
            condition: 27,
            if_true: "select".into(),
            true_args: vec![25, 19],
            if_false: "better".into(),
            false_args: vec![25, 17, 23, 18, 19],
        },
    });
    blocks.push(Block {
        id: "better".into(),
        params: vec![b(3), u(17), u(23), u(18), u(19)],
        instructions: vec![
            i(10, Op::Div(17, 23)),
            i(11, Op::ConstU32(0)),
            i(12, Op::EqU32(10, 11)),
        ],
        terminator: Terminator::Branch {
            condition: 12,
            if_true: "select".into(),
            true_args: vec![3, 19],
            if_false: "select".into(),
            false_args: vec![3, 18],
        },
    });
    if freeze {
        // Codes 2/3 switch to a lean M/R program. Only "better" has both
        // measured outcomes for the current context.
        let q = blocks.iter_mut().find(|q| q.id == "better").unwrap();
        q.instructions
            .extend([i(20, Op::ConstU32(2 + mode)), i(21, Op::ConstU32(3 - mode))]);
        if let Terminator::Branch {
            true_args,
            false_args,
            ..
        } = &mut q.terminator
        {
            true_args[1] = 21;
            false_args[1] = 20;
        }
    }
    root.validate().unwrap();
    root
}

fn learn_chain(positions: &[u8], pooled: bool) -> (String, i64, Vec<i64>) {
    balance_series(positions, pooled, false)
}

fn balance_series(positions: &[u8], pooled: bool, freeze: bool) -> (String, i64, Vec<i64>) {
    run_series(positions, pooled, freeze, false)
}

fn run_series(
    positions: &[u8],
    pooled: bool,
    freeze: bool,
    guard: bool,
) -> (String, i64, Vec<i64>) {
    let mut profits = Vec::new();
    let mut memory = vec![0u8; 6];
    let mut path = String::new();
    let mut net = 0;
    for &pos in positions {
        let current = memory[5];
        let p = match current {
            0 | 2 => Policy::Marginal,
            1 | 3 => Policy::Recheck,
            _ => panic!("invalid mode"),
        };
        if current >= 2 {
            assert!(freeze);
            let r = if current == 2 && guard {
                let (r, choice) =
                    execute_batch(p, 64, 8, &orders(pos), 120, loss_guard(), Some(&[]));
                let observed = r.measured.unwrap();
                assert_eq!(choice, [if observed < 3000 { 3 } else { 2 }]);
                memory[5] = choice[0];
                println!(
                    "GUARD pos={pos} observed={observed} final={} next={}",
                    5880 - r.total(),
                    choice[0]
                );
                r
            } else {
                paid_batch(p, 64, 8, &orders(pos), 120)
            };
            let profit = 2880 - r.total() as i64;
            path.push(if current == 2 { 'm' } else { 'r' });
            profits.push(profit);
            net += profit;
            continue;
        }
        let (r, out) = execute_batch(
            p,
            64,
            8,
            &orders(pos),
            120,
            balance_root(p, pooled, freeze),
            Some(&memory),
        );
        let balance = r.measured.unwrap();
        let bin = u8::try_from(balance / 16).unwrap();
        assert!(bin > 0);
        let slot = if !pooled && (2..=21).contains(&pos) {
            2
        } else {
            0
        };
        let other = memory[slot + usize::from(1 - current)];
        memory[slot + usize::from(current)] = bin;
        memory[4] = if pos == 0 { 0 } else { 25 - pos };
        memory[5] = if other == 0 || other > bin {
            1 - current
        } else {
            current
        };
        if freeze && other != 0 {
            memory[5] += 2;
        }
        assert_eq!(out, memory);
        memory = out;
        path.push(if current == 0 { 'M' } else { 'R' });
        let profit = 2880 - r.total() as i64;
        net += profit;
        profits.push(profit);
        println!("BALANCE pooled={pooled} pos={pos} mode={p:?} measured={balance} net={profit} memory={memory:?}");
    }
    println!("LEARN freeze={freeze} pooled={pooled} path={path} net={net}");
    (path, net, profits)
}

#[test]
fn timing_balance() {
    for (a, b) in [(4, 23), (23, 4)] {
        let tape = [a, a, a, a, b, b, b, b, a, a];
        for p in [Policy::Marginal, Policy::Recheck] {
            assert_eq!(
                learner(p, false).canonical_bytes().len(),
                learner(p, true).canonical_bytes().len()
            );
        }
        let (path, net, profits) = learn_chain(&tape, false);
        let (mixed, baseline, control) = learn_chain(&tape, true);
        assert_eq!(profits[..4], control[..4]);
        assert_eq!(path, if a == 4 { "MRRRRMMMMR" } else { "MRMMMRRRRM" });
        println!(
            "POOLED first={a} path={path} mixed={mixed} gain={}",
            net - baseline
        );
    }
}

#[test]
fn timing_deploy() {
    for (tape, expected) in [
        ([4; 8], "MRrrrrrr"),
        ([23; 8], "MRmmmmmm"),
        ([23, 23, 4, 4, 4, 4, 4, 4], "MRmmmmmm"),
        ([4, 4, 23, 23, 23, 23, 23, 23], "MRrrrrrr"),
        ([23, 4, 4, 4, 4, 4, 4, 4], "MRMrrrrr"),
    ] {
        let (path, net, profits) = balance_series(&tape, false, true);
        assert_eq!(path, expected);
        println!("DEPLOY tape={tape:?} path={path} net={net} profits={profits:?}");
    }
}

// Sample before final VM cleanup. At most 3000 + 24*120 A can be held,
// so division yields exactly zero (switch) or one (retain).
fn loss_guard() -> Program {
    let mut root = trader(Policy::Marginal, 24);
    let blocks = &mut root.functions[0].blocks;
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let done = blocks.iter_mut().find(|q| q.id == "done").unwrap();
    done.instructions
        .push(i(13, literal(b"/sys/resource-status")));
    done.terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![13],
        next: "guard".into(),
        next_args: vec![12],
    };
    blocks.push(Block {
        id: "guard".into(),
        params: vec![b(3), b(2)],
        instructions: vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::Len(2)),
            i(12, Op::Sub(11, 10)),
            i(13, Op::Slice(2, 10, 12)),
            i(14, literal(b"a_available")),
            i(15, Op::JsonFieldU32(13, 14)),
            i(16, Op::ConstU32(3000)),
            i(17, Op::Div(15, 16)),
            i(18, Op::ConstU32(3)),
            i(19, Op::Sub(18, 17)),
            i(20, Op::PackByte(19)),
            i(21, Op::Concat(3, 20)),
        ],
        terminator: Terminator::Return { value: 21 },
    });
    root.validate().unwrap();
    root
}

#[test]
fn timing_loss_guard() {
    for tape in [
        [23; 8],
        [23, 23, 4, 4, 4, 4, 4, 4],
        [23, 23, 4, 23, 23, 23, 23, 23],
        [23, 23, 23, 23, 23, 23, 23, 4],
    ] {
        let (path, net, profits) = run_series(&tape, false, true, true);
        let plain: i64 = tape[2..]
            .iter()
            .map(|&pos| if pos == 4 { -1347 } else { 116 })
            .sum::<i64>()
            - 420;
        assert_eq!(profits[..2], [-158, -262]);
        println!("EXIT tape={tape:?} path={path} net={net} plain={plain}");
    }
}
#[path = "b39_duration.rs"]
mod duration;
