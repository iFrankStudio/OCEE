use super::*;

// Input byte zero is the sampler signal. The remaining bytes are count pairs.
fn reader(limit: u32) -> Program {
    scan(limit, 1)
}
fn scan(limit: u32, width: u32) -> Program {
    assert!(width > 0 && limit % width == 0);
    let mut program = batch_program(&[0], 1, false);
    let blocks = &mut program.functions[0].blocks;
    let plan = blocks.iter_mut().find(|b| b.id == "plan").unwrap();
    let ins = |id, op| Instruction { id, op };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let num = |id| Param { id, ty: Type::U32 };
    let gap: Vec<_> = (0u8..=64).map(|x| u8::from(x.abs_diff(32) >= 8)).collect();
    plan.instructions = vec![
        ins(10, literal(&gap)),
        ins(11, Op::ConstU32(32)),
        ins(12, Op::ConstU32(1)),
        ins(13, Op::ConstU32(1)),
        ins(14, Op::ConstU32(0)),
    ];
    let params = vec![
        bytes(2),
        bytes(3),
        bytes(10),
        num(11),
        num(12),
        num(13),
        num(14),
    ];
    let args = vec![2, 3, 10, 11, 12, 13, 14];
    let jump = |args| Terminator::Jump {
        target: "scan".into(),
        args,
    };
    plan.terminator = jump(args.clone());
    blocks.push(Block {
        id: "scan".into(),
        params: params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: limit / width,
            body: "pair".into(),
            body_args: args,
            done: "summary".into(),
            done_args: vec![3, 14],
        },
    });
    let mut body = vec![];
    let (mut pos, mut count) = (13, 14);
    for i in 0..width {
        let r = 20 + 8 * i;
        body.extend([
            ins(r, Op::ByteAt(2, pos)),
            ins(r + 1, Op::Add(pos, 12)),
            ins(r + 2, Op::ByteAt(2, r + 1)),
            ins(r + 3, Op::Add(r + 1, 12)),
            ins(r + 4, Op::Add(r, 11)),
            ins(r + 5, Op::Sub(r + 4, r + 2)),
            ins(r + 6, Op::ByteAt(10, r + 5)),
            ins(r + 7, Op::Add(count, r + 6)),
        ]);
        pos = r + 3;
        count = r + 7;
    }
    blocks.push(Block {
        id: "pair".into(),
        params,
        instructions: body,
        terminator: jump(vec![2, 3, 10, 11, 12, pos, count]),
    });
    blocks.push(Block {
        id: "summary".into(),
        params: vec![bytes(3), num(14)],
        instructions: vec![ins(30, Op::PackByte(14)), ins(31, Op::Concat(3, 30))],
        terminator: Terminator::Return { value: 31 },
    });
    program.validate().unwrap();
    program
}

#[test]
fn history_meter() {
    let vm = isolated(reader(1), 8);
    for a in 0u8..=32 {
        for b in 0..=32 {
            assert_eq!(isolated_bytes(&vm, &[a, b]), [u8::from(a.abs_diff(b) >= 8)]);
        }
    }
    let tape: Vec<u8> = (0..128usize)
        .flat_map(|i| [(i % 33) as u8, ((17 * i + 7) % 33) as u8])
        .collect();
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for n in [0, 1, 2, 4, 8, 16, 32, 64, 128] {
        let prefix = &tape[..2 * n];
        let expected = prefix
            .chunks_exact(2)
            .filter(|p| p[0].abs_diff(p[1]) >= 8)
            .count();
        for input in [tape.as_slice(), prefix] {
            if input.is_empty() {
                continue;
            }
            let (batch, out) = execute_batch(
                Policy::Calibrate,
                64,
                120,
                &orders(4),
                120,
                reader(n as u32),
                Some(input),
            );
            assert_eq!(batch.path, raw.path);
            assert_eq!(batch.costs, raw.costs);
            assert_eq!(out, [expected as u8]);
            println!(
                "METER19 n={n} len={} hits={expected} setup={} run={} total={}",
                input.len(),
                batch.setup as i64 - raw.setup as i64,
                batch.tail as i64 - raw.tail as i64,
                batch.total() as i64 - raw.total() as i64
            );
            if n == 128 {
                break;
            }
        }
    }
}

// Total incremental charges over Calibrate from history_meter, prefix only.
const PREFIX_FEES: [(usize, f64); 8] = [
    (1, 134.),
    (2, 144.),
    (4, 164.),
    (8, 204.),
    (16, 285.),
    (32, 447.),
    (64, 772.),
    (128, 1423.),
];

pub(super) fn reuse(signal: [f64; 2], payoff: [f64; 2], fixed: &[f64]) {
    for (n, cut) in GATES {
        lifetime(n, cut, signal, payoff, fixed);
        for k in 0..=n {
            let [a, b] = signal.map(|s| s.powi(k as i32) * (1. - s).powi((n - k) as i32));
            assert_eq!(k <= cut, a * payoff[0] + b * payoff[1] > 0.);
        }
    }
    frontier(signal, payoff, fixed[0]);
    priced_clock(signal, payoff, fixed[0]);
    let mut last = [0.; 2];
    for tasks in 1usize..=256 {
        let t = tasks as f64;
        let mut best = (0., 0);
        for (n, cost) in PREFIX_FEES {
            let gain = fixed[n] - fixed[0] - cost / t;
            if gain > best.0 {
                best = (gain, n);
            }
        }
        let (_, (value, reads)) = priced(signal, payoff, fixed, 10. / t);
        let dynamic = (value - fixed[0] - 143. / t).max(0.);
        let gains = [best.0, dynamic];
        let mut first = false;
        for j in 0..2 {
            assert!(gains[j] + 1e-8 >= last[j]);
            first |= last[j] == 0. && gains[j] > 0.;
        }
        if first || tasks.is_power_of_two() {
            println!(
                "REUSE19 tasks={tasks} prefix={best:.5?} dynamic={dynamic:.5} reads={:.4}",
                if dynamic > 0. { reads } else { 0. }
            );
        }
        last = gains;
    }
}

const GATES: [(usize, usize); 2] = [(64, 5), (128, 10)];

fn choose(n: usize, cut: usize) -> Program {
    decision(n, cut, 1)
}
fn decision(n: usize, cut: usize, width: u32) -> Program {
    encoded(n, cut, width, [0, 1])
}
fn encoded(n: usize, cut: usize, width: u32, codes: [u8; 2]) -> Program {
    let mut root = scan(n as u32, width);
    let summary = root.functions[0].blocks.last_mut().unwrap();
    let table: Vec<u8> = (0..=n).map(|i| codes[usize::from(i <= cut)]).collect();
    let ins = |id, op| Instruction { id, op };
    summary.instructions = vec![
        ins(28, literal(&table)),
        ins(29, Op::ByteAt(28, 14)),
        ins(30, Op::PackByte(29)),
        ins(31, Op::Concat(3, 30)),
    ];
    root.validate().unwrap();
    root
}

fn attached() -> Program {
    let mut root = batch_program(&[0, 1], 1, false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    plan.instructions.pop();
    plan.instructions.extend([
        ins(20, Op::ConstU32(2)),
        ins(21, Op::ByteAt(2, 20)),
        ins(22, Op::PackByte(21)),
        ins(23, Op::Concat(18, 22)),
        ins(19, Op::Concat(3, 23)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn history_cache() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let base = batch_program(&[0, 1], 1, false);
    for (n, cut) in GATES {
        for k in [cut, cut + 1] {
            let tape: Vec<u8> = (0..n)
                .flat_map(|i| [0, if i < k { 8 } else { 7 }])
                .collect();
            let (bit, first) = native(&raw, choose(n, cut), 120, &tape);
            assert_eq!(bit, [u8::from(k <= cut)]);
            let (single, alone) = native(&raw, base.clone(), 120, &bit);
            assert_eq!(single, bit);
            let daily = 1 - bit[0];
            let (old, regular) = native(&raw, base.clone(), 120, &[daily]);
            let (both, combined) = native(&raw, attached(), 120, &[daily, bit[0]]);
            assert_eq!(old, [daily]);
            assert_eq!(both, [old[0], bit[0]]);
            println!("CACHE19 n={n} k={k} bit={bit:?} first={first} alone={alone} regular={regular} attached={}",combined-regular);
        }
    }
}

#[test]
fn history_packed() {
    let plain = batch_program(&[1, 0], 1, false);
    let packed = batch_program(&[2, 3, 0, 1], 1, false);
    let vm = isolated(packed.clone(), 120);
    for s in 0..4 {
        assert_eq!(isolated_bytes(&vm, &[s]), [s ^ 2]);
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut price = None;
    for (cut, k) in [(10, 10), (10, 11), (11, 11), (11, 12)] {
        let tape: Vec<u8> = (0..128)
            .flat_map(|i| [0, if i < k { 8 } else { 7 }])
            .collect();
        let (mut state, first) = native(&raw, choose(128, cut), 120, &tape);
        let bit = u8::from(k <= cut);
        assert_eq!(state, [bit]);
        let mut daily = vec![0];
        for step in 1..=2 {
            let (new, regular) = native(&raw, plain.clone(), 120, &daily);
            let (both, combined) = native(&raw, packed.clone(), 120, &state);
            assert_eq!(new, [daily[0] ^ 1]);
            assert_eq!(both, [new[0] * 2 + bit]);
            let extra = combined - regular;
            assert_eq!(*price.get_or_insert(extra), extra);
            println!("PACK19 cut={cut} k={k} step={step} state={both:?} first={first} regular={regular} combined={combined} extra={extra}");
            daily = new;
            state = both;
        }
    }
}

// If the type was redrawn, refusing a task forgoes its unconditional payoff.
fn lifetime(n: usize, cut: usize, signal: [f64; 2], payoff: [f64; 2], fixed: &[f64]) {
    let tails = tails_for(n, signal);
    let skip = tails[cut];
    let fresh = -(skip[0] * payoff[0] + skip[1] * payoff[1]);
    let stale = -(skip[0] + skip[1]) * fixed[0];
    assert!((fresh - (fixed[n] - fixed[0])).abs() < 1e-8);
    let initial = match n {
        64 => 792.,
        128 => 1454.,
        _ => unreachable!(),
    };
    for hazard in [0., 0.001, 0.0025, 0.005, 0.01, 0.02, 0.05, 1.] {
        let mut retained = 1.;
        let mut total = -initial;
        let mut best = (0., 0);
        let mut first = None;
        for t in 1..=256 {
            total += retained * fresh + (1. - retained) * stale - f64::from(u8::from(t > 1));
            if total > best.0 {
                best = (total, t);
                first.get_or_insert(t);
            }
            retained *= 1. - hazard;
        }
        let exposure = if hazard == 0. {
            256.
        } else {
            (1. - retained) / hazard
        };
        let mut retuned = (f64::NEG_INFINITY, 0);
        for (k, &[a, b]) in tails.iter().enumerate() {
            let value = -exposure * (a * payoff[0] + b * payoff[1])
                - (256. - exposure) * (a + b) * fixed[0]
                - initial
                - 255.;
            if k == cut {
                assert!((value - total).abs() < 1e-7);
            }
            if value > retuned.0 {
                retuned = (value, k);
            }
        }
        println!(
            "TUNE19 n={n} hazard={hazard} best={retuned:.5?} chosen={:.5}",
            retuned.0.max(0.)
        );
        if hazard == 0. {
            assert_eq!(retuned.1, cut);
            assert_eq!(first, Some(if n == 64 { 70 } else { 75 }));
            assert_eq!(best.1, 256);
        }
        if hazard == 1. {
            assert!((total - (fresh - initial + 255. * (stale - 1.))).abs() < 1e-8);
        }
        println!("DRIFT19 n={n} hazard={hazard} first={first:?} best={best:.4?} full={total:.4} skip={skip:.5?}");
    }
}

#[test]
fn history_unroll() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for (n, cut) in [(32, 3), (64, 5), (96, 8), (128, 11)] {
        let mut cheapest = u64::MAX;
        for width in [1, 2, 4, 8] {
            let root = decision(n, cut, width);
            let vm = isolated(root.clone(), 120);
            for k in 0..=n {
                let tape: Vec<u8> = (0..n)
                    .flat_map(|i| {
                        let gap = if (i * 37) % n < k { 8 } else { 7 };
                        if i % 2 == 0 {
                            [gap, 0]
                        } else {
                            [0, gap]
                        }
                    })
                    .collect();
                let expected = [u8::from(k <= cut)];
                assert_eq!(isolated_bytes(&vm, &tape), expected);
                if k == cut || k == cut + 1 {
                    let (batch, out) = execute_batch(
                        Policy::Calibrate,
                        64,
                        120,
                        &orders(4),
                        120,
                        root.clone(),
                        Some(&tape),
                    );
                    assert_eq!(batch.path, raw.path);
                    assert_eq!(batch.costs, raw.costs);
                    assert_eq!(out, expected);
                    cheapest = cheapest.min(batch.total() - raw.total());
                    println!(
                        "WIDTH19 n={n} width={width} k={k} setup={} tail={} total={}",
                        batch.setup - raw.setup,
                        batch.tail - raw.tail,
                        batch.total() - raw.total()
                    );
                }
            }
        }
        assert!(PRICES.contains(&(n, cheapest as f64)));
    }
}
const PRICES: [(usize, f64); 4] = [(32, 445.), (64, 744.), (96, 1027.), (128, 1310.)];
fn tails_for(n: usize, signal: [f64; 2]) -> Vec<[f64; 2]> {
    let mut tails = vec![[0.; 2]; n + 1];
    let mut combinations = 1.;
    for k in 0..=n {
        for (j, p) in signal.iter().enumerate() {
            let mass = combinations * p.powi(k as i32) * (1. - p).powi((n - k) as i32) / 2.;

            tails[k][j] = mass;
        }
        combinations *= (n - k) as f64 / (k + 1) as f64;
    }
    // tails[k] holds joint refusal probabilities for an entry cutoff k.
    let mut sum = [0.; 2];
    for row in tails.iter_mut().rev() {
        let mass = *row;
        *row = sum;
        for j in 0..2 {
            sum[j] += mass[j];
        }
    }
    assert!(sum.iter().all(|w| (w - 0.5).abs() < 1e-8));
    tails
}
// Return the first profitable length of reuse and the best plan for up to 256 tasks.
// Tuple fields are total gain, pairs, entry cutoff and number of uses.
fn frontier(signal: [f64; 2], payoff: [f64; 2], prior: f64) {
    let plans = PRICES.map(|(n, fee)| (n, fee, tails_for(n, signal)));
    let solve = |hazard: f64| {
        let mut best = (0., 0, 0, 0);
        let mut first = None;
        let mut survival = 1.;
        let mut exposure = 0.;
        for t in 1..=256 {
            exposure += survival;
            survival *= 1. - hazard;
            for (n, fee, tails) in &plans {
                for (cut, &[a, b]) in tails.iter().enumerate() {
                    let fresh = -(a * payoff[0] + b * payoff[1]);
                    let stale = -(a + b) * prior;
                    let gain =
                        exposure * fresh + (t as f64 - exposure) * stale - fee - (t - 1) as f64;
                    if gain > best.0 {
                        best = (gain, *n, cut, t);
                        first.get_or_insert((t, *n, cut));
                    }
                }
            }
        }
        (first, best)
    };
    let mut previous = f64::INFINITY;
    for hazard in [0., 0.001, 0.0025, 0.005, 0.006, 0.01, 1.] {
        let (first, best) = solve(hazard);
        assert!(best.0 <= previous + 1e-8);
        previous = best.0;
        if hazard == 0. {
            assert_eq!(best.3, 256);
        }
        if hazard == 1. {
            assert!(first.is_none());
        }
        println!("JOINT19 hazard={hazard} first={first:?} best={best:.6?}");
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..32 {
        let mid = (lo + hi) / 2.;
        if solve(mid).0.is_some() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!(solve(lo).0.is_some() && solve(hi).0.is_none());
    println!("LIMIT19 lo={lo:.10} hi={hi:.10} best={:.8?}", solve(lo).1);
}

#[test]
fn history_clock() {
    let start = encoded(128, 10, 4, [176, 0]);
    let table: Vec<u8> = (0..=176).map(|x| if x == 0 { 1 } else { x - 1 }).collect();
    let timer = batch_program(&table, 1, false);
    let vm = isolated(timer.clone(), 120);
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for k in [10, 11] {
        let tape: Vec<u8> = (0..128)
            .flat_map(|i| [0, if i < k { 8 } else { 7 }])
            .collect();
        let (mut state, first) = native(&raw, start.clone(), 120, &tape);
        assert_eq!(state, [if k == 11 { 176 } else { 0 }]);
        println!("CLOCK19 k={k} first={first} state={state:?}");
        for t in 1..=512 {
            assert_eq!(state[0] % 2, ((t - 1) % 2) as u8);
            assert_eq!(state[0] >= 2, k == 11 && t <= 175);
            state = isolated_bytes(&vm, &state);
        }
    }
    let mut price = None;
    for x in [176, 2, 1, 0] {
        let (old, regular) = native(&raw, batch_program(&[1, 0], 1, false), 120, &[x % 2]);
        let (next, cost) = native(&raw, timer.clone(), 120, &[x]);
        assert_eq!(next, isolated_bytes(&vm, &[x]));
        assert_eq!(old, [next[0] % 2]);
        let extra = cost - regular;
        assert_eq!(*price.get_or_insert(extra), extra);
        println!("CLOCK19 x={x} next={next:?} regular={regular} cost={cost} extra={extra}");
    }
}

// In both encodings the daily phase is the low bit. State >= 2 means refuse.
fn arithmetic(expire: bool) -> Program {
    let mut root = batch_program(&[0, 1], 1, false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let mut body = vec![ins(10, Op::ConstU32(1)), ins(11, Op::ByteAt(2, 10))];
    if expire {
        // Wrapping decrement maps zero to MAX, reduced to one by this modulus.
        body.extend([
            ins(12, Op::Sub(11, 10)),
            ins(13, Op::ConstU32(u32::MAX - 1)),
            ins(14, Op::Mod(12, 13)),
        ]);
    } else {
        body.push(ins(14, Op::Xor(11, 10)));
    }
    body.extend([ins(18, Op::PackByte(14)), ins(19, Op::Concat(3, 18))]);
    plan.instructions = body;
    root.validate().unwrap();
    root
}

#[test]
fn history_arithmetic() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let plain = arithmetic(false);
    for forecast in [0, 1] {
        let (action, price) = native(&raw, plain.clone(), 120, &[forecast]);
        assert_eq!(action, [1 - forecast]);
        assert_eq!(price as f64, IMPORT);
        println!("IMPORT19 forecast={forecast} action={action:?} price={price}");
    }
    let timer = arithmetic(true);
    let vm = isolated(timer.clone(), 120);
    for x in 0..=176 {
        assert_eq!(isolated_bytes(&vm, &[x]), [if x == 0 { 1 } else { x - 1 }]);
    }
    for k in [11, 12] {
        let tape: Vec<u8> = (0..128)
            .flat_map(|i| [0, if i < k { 8 } else { 7 }])
            .collect();
        let (mut state, first) = native(&raw, encoded(128, 11, 4, [2, 0]), 120, &tape);
        assert_eq!(state, [if k == 11 { 0 } else { 2 }]);
        for step in 1..=2 {
            let (daily, regular) = native(&raw, plain.clone(), 120, &[state[0] % 2]);
            let (next, paid) = native(&raw, plain.clone(), 120, &state);
            assert_eq!(daily, [step % 2]);
            assert_eq!(next, [daily[0] + if k == 11 { 0 } else { 2 }]);
            assert_eq!(regular, paid);
            println!("ARITH19 k={k} first={first} state={next:?} regular={regular} paid={paid}");
            state = next;
        }
    }
    for x in [176, 2, 1, 0] {
        let (daily, regular) = native(&raw, plain.clone(), 120, &[x % 2]);
        let (next, paid) = native(&raw, timer.clone(), 120, &[x]);
        assert_eq!(next, isolated_bytes(&vm, &[x]));
        assert_eq!(daily, [next[0] % 2]);
        println!(
            "TIMER19 x={x} regular={regular} paid={paid} extra={}",
            paid - regular
        );
    }
}

// A timer still has to maintain the daily phase after it stops refusing tasks.
fn priced_clock(signal: [f64; 2], payoff: [f64; 2], prior: f64) {
    for hazard in [0., 0.001, 0.0025, 0.005, 0.006, 0.01, 1.] {
        let mut first = 257;
        let mut plain = (f64::NEG_INFINITY, 0, 0);
        let mut timed = (f64::NEG_INFINITY, 0, 0, 0);
        for (n, fee) in PRICES {
            for (cut, [a, b]) in tails_for(n, signal).into_iter().enumerate() {
                let fresh = -(a * payoff[0] + b * payoff[1]);
                let stale = -(a + b) * prior;
                let mut net = -fee;
                let mut survival = 1.;
                for t in 1..=256 {
                    net += survival * fresh + (1. - survival) * stale;
                    survival *= 1. - hazard;
                    if net > 0. {
                        first = first.min(t);
                    }
                    if t % 2 == 1 && t <= 253 {
                        let gain = net - 255. * 6.;
                        if gain > timed.0 {
                            timed = (gain, n, cut, t);
                        }
                    }
                }
                if net > plain.0 {
                    plain = (net, n, cut);
                }
            }
        }
        let chosen = plain.0.max(timed.0).max(0.);
        let earliest = (first <= 256).then_some(first);
        println!("PLAN19 hazard={hazard} first={earliest:?} plain={plain:.5?} timed={timed:.5?} chosen={chosen:.5}");
        if hazard == 0.005 {
            uncertain_horizon(signal, payoff, prior, plain, hazard);
            let (target, n, cut) = plain;
            let [a, b] = tails_for(n, signal)[cut];
            let initial = PRICES.iter().find(|p| p.0 == n).unwrap().1;
            let mut interval = None;
            let mut end = 0;
            for t in 1..=512 {
                let exposure = (1. - (1. - hazard).powi(t)) / hazard;
                let gain = -exposure * (a * payoff[0] + b * payoff[1])
                    - (t as f64 - exposure) * (a + b) * prior
                    - initial;
                if gain > 0. {
                    if interval.is_some() {
                        assert_eq!(end + 1, t);
                    }
                    interval.get_or_insert(t);
                    end = t;
                }
                if t == 256 {
                    assert!((gain - target).abs() < 1e-7);
                }
                if matches!(t, 64 | 128 | 256 | 384 | 512) {
                    println!("LENGTH19 tasks={t} gain={gain:.5}");
                }
            }
            println!("WINDOW19 first={interval:?} last={end}");
        }
    }
}

fn uncertain_horizon(
    signal: [f64; 2],
    payoff: [f64; 2],
    prior: f64,
    plain: (f64, usize, usize),
    hazard: f64,
) {
    let menus = PRICES.map(|(n, fee)| (n, fee, tails_for(n, signal)));
    let mut lost = [None; 2];
    for d in 0..=255 {
        let lengths = [256 - d, 256 + d];
        let exposures = lengths.map(|t| (1. - (1. - hazard).powi(t)) / hazard);
        let mut options = vec![];
        let mut frozen = None;
        let mut blind = (0., 0, 0);
        let mut informed = [0_f64; 2];
        for (n, fee, tails) in &menus {
            for (cut, &[a, b]) in tails.iter().enumerate() {
                let gains = [0, 1].map(|j| {
                    let live = exposures[j];
                    -live * (a * payoff[0] + b * payoff[1])
                        - (lengths[j] as f64 - live) * (a + b) * prior
                        - fee
                });
                if d == 128 {
                    options.push((*n, cut, gains));
                }
                let mean = (gains[0] + gains[1]) / 2.;
                if (*n, cut) == (plain.1, plain.2) {
                    frozen = Some(mean);
                }
                if mean > blind.0 {
                    blind = (mean, *n, cut);
                }
                for j in 0..2 {
                    informed[j] = informed[j].max(gains[j]);
                }
            }
        }
        if d == 128 {
            forecast_price(&options, blind.0, (informed[0] + informed[1]) / 2.);
        }
        let frozen = frozen.unwrap();
        let informed_mean = (informed[0] + informed[1]) / 2.;
        assert!(frozen <= blind.0 + 1e-8 && blind.0 <= informed_mean + 1e-8);
        if d == 0 {
            assert!((frozen - plain.0).abs() < 1e-8 && (informed_mean - frozen).abs() < 1e-8);
        }
        for (i, gain) in [frozen, blind.0].into_iter().enumerate() {
            if gain <= 0. {
                lost[i].get_or_insert(d);
            } else {
                assert!(lost[i].is_none());
            }
        }
        if matches!(d, 0 | 64 | 96 | 112 | 120 | 128 | 160 | 192 | 255) {
            println!("SPREAD19 d={d} frozen={frozen:.5} blind={blind:.5?} informed={informed:.5?} price={:.5}",informed_mean-blind.0);
        }
    }
    println!("LOSS19 first={lost:?}");
}

const IMPORT: f64 = 41.;
type OptionPay = (usize, usize, [f64; 2]);

fn after_forecast(options: &[OptionPay], accuracy: f64) -> [(f64, usize, usize); 2] {
    [accuracy, 1. - accuracy].map(|p_short| {
        let mut best = (0., 0, 0);
        for &(n, cut, [short, long]) in options {
            let gain = p_short * short + (1. - p_short) * long;
            if gain > best.0 {
                best = (gain, n, cut);
            }
        }
        best
    })
}

fn forecast_price(options: &[OptionPay], blind: f64, perfect: f64) {
    for update in [0., SHARED_UPDATE, STANDALONE_UPDATE] {
        learn_quality(options, blind, update);
    }
    let incremental = |accuracy: f64| {
        let [short, long] = after_forecast(options, accuracy);
        (short.0 + long.0) / 2. - blind - IMPORT
    };
    assert!((incremental(0.5) + IMPORT).abs() < 1e-8);
    assert!((incremental(1.) + IMPORT + blind - perfect).abs() < 1e-8);
    for accuracy in [0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 1.] {
        let plans = after_forecast(options, accuracy);
        let net = incremental(accuracy);
        if net > 0. {
            assert!(plans[0].0 > 0. && plans[1].0 == 0.);
        }
        println!("FORECAST19 accuracy={accuracy} plans={plans:.5?} net={net:.5}");
    }
    let (mut lo, mut hi) = (0.5, 1.);
    for _ in 0..32 {
        let mid = (lo + hi) / 2.;
        if incremental(mid) > 0. {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    assert!(incremental(lo) <= 0. && incremental(hi) > 0.);
    println!("QUALITY19 lo={lo:.10} hi={hi:.10}");
}

// The horizon counts independent contracts with the same forecaster.
// One purchased forecast supplies one correctness observation after settlement.
fn learn_quality(options: &[OptionPay], blind: f64, update: f64) {
    let reward = |p| {
        let [a, b] = after_forecast(options, p);
        (a.0 + b.0) / 2. - blind - IMPORT - update
    };
    let rates = [0.6_f64, 0.95];
    let oracle = rates.map(|p| reward(p).max(0.) / 2.).iter().sum::<f64>();
    let immediate = reward((rates[0] + rates[1]) / 2.);
    let mut beliefs = vec![];
    for n in 0..64 {
        let mut row = vec![];
        for k in 0..=n {
            let w = rates.map(|p| p.powi(k) * (1. - p).powi(n - k));
            let p = (w[0] * rates[0] + w[1] * rates[1]) / (w[0] + w[1]);
            row.push((p, reward(p)));
        }
        beliefs.push(row);
    }
    let mut first = None;
    let mut previous = 0.;
    let mut first_optional = None;
    let ceiling = oracle_without_updates(options, blind, rates);
    for horizon in 1usize..=64 {
        let mut next = vec![(0., 0.); horizon + 1];
        for row in beliefs[..horizon].iter().rev() {
            // Ascending k keeps both next-period successors intact.
            for (k, &(p, now)) in row.iter().enumerate() {
                let net = now + p * next[k + 1].0 + (1. - p) * next[k].0;
                let reads = 1. + p * next[k + 1].1 + (1. - p) * next[k].1;
                next[k] = if net > 0. { (net, reads) } else { (0., 0.) };
            }
        }
        let (net, reads) = next[0];
        let (opt, buys, updates) = optional(&beliefs[..horizon], update, options, blind);
        assert!(opt + 1e-8 >= net && opt <= ceiling * horizon as f64 + 1e-8);
        if update == 0. {
            assert!((opt - net).abs() < 1e-8);
        }
        if opt > 0. {
            first_optional.get_or_insert(horizon);
        }
        if horizon.is_power_of_two() || first_optional == Some(horizon) {
            println!("OPT19 update={update} horizon={horizon} opt={opt:.5} buys={buys:.5} updates={updates:.5}");
        }
        let upper = oracle * horizon as f64;
        assert!(net >= previous - 1e-8 && net <= upper + 1e-8 && reads <= horizon as f64 + 1e-8);
        if horizon == 1 {
            assert!((net - immediate.max(0.)).abs() < 1e-8);
        }
        previous = net;
        if net > 0. {
            first.get_or_insert(horizon);
        }
        if horizon.is_power_of_two() || first == Some(horizon) {
            println!("TRIAL19 update={update} horizon={horizon} immediate={immediate:.5} net={net:.5} reads={reads:.5} oracle={upper:.5}");
        }
    }
    println!("OPTIONAL19 update={update} first={first_optional:?}");
    println!("FIRST19 update={update} trial={first:?}");
}

const SHARED_UPDATE: f64 = 24.;
const STANDALONE_UPDATE: f64 = 71.;
fn feedback(remember: bool) -> Program {
    let mut root = arithmetic(false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ConstU32(2)),
        ins(12, Op::ByteAt(2, 10)),
        ins(13, Op::ByteAt(2, 11)),
        ins(14, Op::Xor(12, 13)),
        ins(15, Op::PackByte(14)),
    ];
    if remember {
        body.extend([
            ins(20, Op::ConstU32(3)),
            ins(21, Op::ConstU32(4)),
            ins(22, Op::ByteAt(2, 20)),
            ins(23, Op::ByteAt(2, 21)),
            ins(24, Op::Add(22, 14)),
            ins(25, Op::Add(23, 10)),
            ins(26, Op::PackByte(24)),
            ins(27, Op::PackByte(25)),
            ins(19, Op::Concat4(3, 15, 26, 27)),
        ]);
    } else {
        body.push(ins(19, Op::Concat(3, 15)));
    }
    plan.instructions = body;
    root.validate().unwrap();
    root
}

#[test]
fn history_feedback() {
    let root = feedback(true);
    let vm = isolated(root.clone(), 120);
    for n in 0..64 {
        for errors in 0..=n {
            for actual in [0, 1] {
                assert_eq!(
                    isolated_bytes(&vm, &[0, actual, errors, n]),
                    [actual, errors + actual, n + 1]
                );
            }
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut memory = [0, 0];
    for (guess, actual) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let (old, base) = native(&raw, feedback(false), 120, &[guess, actual]);
        let (out, paid) = native(
            &raw,
            root.clone(),
            120,
            &[guess, actual, memory[0], memory[1]],
        );
        assert_eq!(old, [guess ^ actual]);
        assert_eq!(out, [old[0], memory[0] + old[0], memory[1] + 1]);
        assert_eq!(paid as f64, STANDALONE_UPDATE);
        assert_eq!((paid - base) as f64, SHARED_UPDATE);
        memory.copy_from_slice(&out[1..]);
        println!("FEEDBACK19 guess={guess} actual={actual} state={memory:?} base={base} paid={paid} extra={}",paid-base);
    }
    assert_eq!(memory, [2, 4]);
}

fn oracle_without_updates(options: &[OptionPay], blind: f64, rates: [f64; 2]) -> f64 {
    rates
        .into_iter()
        .map(|p| {
            let [a, b] = after_forecast(options, p);
            ((a.0 + b.0) / 2. - blind - IMPORT).max(0.) / 2.
        })
        .sum()
}

// Outcomes are expected gain, forecast purchases and paid feedback updates.
fn optional(
    beliefs: &[Vec<(f64, f64)>],
    fee: f64,
    options: &[OptionPay],
    blind: f64,
) -> (f64, f64, f64) {
    let horizon = beliefs.len();
    let mut next = vec![(0., 0., 0.); horizon + 1];
    let mut policy = Vec::new();
    for (n, row) in beliefs.iter().enumerate().rev() {
        let remaining = (horizon - n) as f64;
        let mut learn = vec![];
        for (k, &(p, now)) in row.iter().enumerate() {
            let (yes, no) = (next[k + 1], next[k]);
            let gain = now + p * yes.0 + (1. - p) * no.0;
            let frozen = (now + fee) * remaining;
            let update = gain > frozen.max(0.);
            learn.push(update);
            next[k] = if update {
                (
                    gain,
                    1. + p * yes.1 + (1. - p) * no.1,
                    1. + p * yes.2 + (1. - p) * no.2,
                )
            } else if frozen > 0. {
                (frozen, remaining, 0.)
            } else {
                (0., 0., 0.)
            };
        }
        policy.push(learn);
    }
    let (net, buys, updates) = next[0];
    assert!(updates <= buys + 1e-8 && buys <= horizon as f64 + 1e-8);
    if horizon == 64 {
        if fee > 0. {
            recheck::legacy(options, blind, beliefs, &policy, fee, net);
        }
        let mut mass = vec![1.];
        let (mut value, mut orders, mut records) = (0., 0., 0.);
        for (n, learn) in policy.iter().rev().enumerate() {
            let mut future = vec![0.; mass.len() + 1];
            for (k, &w) in mass.iter().enumerate() {
                let (p, now) = beliefs[n][k];
                if learn[k] {
                    value += w * now;
                    orders += w;
                    records += w;
                    future[k] += w * (1. - p);
                    future[k + 1] += w * p;
                } else if now + fee > 0. {
                    let count = w * (horizon - n) as f64;
                    orders += count;
                    value += count * (now + fee);
                }
            }
            mass = future;
        }
        assert!(
            (value - net).abs() < 1e-8
                && (orders - buys).abs() < 1e-8
                && (records - updates).abs() < 1e-8
        );
    }
    (net, buys, updates)
}

#[path = "b39_recheck.rs"]
mod recheck;
