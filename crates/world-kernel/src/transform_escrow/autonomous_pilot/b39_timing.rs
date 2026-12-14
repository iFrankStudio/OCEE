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
