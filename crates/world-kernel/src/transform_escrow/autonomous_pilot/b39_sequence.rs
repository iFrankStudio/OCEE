use super::*;

const RATES: [f64; 2] = [0.1, 0.5];

fn market(pairs: usize) -> Law {
    let (q, d) = best_counter(&receipt_channels(0, Some(pair_error(pairs))));
    let [lo, hi, iid] = [q - d, q + d, q].map(|p| count_law(16384, p));
    (0..iid.len())
        .map(|k| [(lo[k] + hi[k]) / 2., iid[k]])
        .collect()
}

fn classifier(law: &Law) -> [f64; 2] {
    [0, 1].map(|i| law.iter().filter(|x| x[0] >= x[1]).map(|x| x[i]).sum())
}

fn sequence_law([u, v]: [f64; 2], r: f64, n: usize, stride: usize) -> Vec<f64> {
    let emit = [[1. - u, u], [1. - v, v]];
    let mut dist = vec![[[0.; 2]; 2]; stride + 1];
    for h in 0..2 {
        for bit in 0..2 {
            dist[bit * stride][h][bit] = emit[h][bit] / 2.;
        }
    }
    for _ in 0..n {
        let mut next = vec![[[0.; 2]; 2]; dist.len() + 1 + stride];
        for (k, state) in dist.iter().enumerate() {
            for h in 0..2 {
                for prev in 0..2 {
                    let w = (1. - r / 2.) * state[h][prev] + r / 2. * state[1 - h][prev];
                    for bit in 0..2 {
                        next[k + (bit ^ prev) + bit * stride][h][bit] += w * emit[h][bit];
                    }
                }
            }
        }
        dist = next;
    }
    let exact: Vec<f64> = dist.iter().map(|x| x.iter().flatten().sum()).collect();

    exact
}

fn differences([u, v]: [f64; 2], r: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let p = (u + v) / 2.;
    let rate = (1. - r) * (u * (1. - u) + v * (1. - v)) + 2. * r * p * (1. - p);
    let independent = count_law(n, rate);
    let exact = sequence_law([u, v], r, n, 0);
    assert!((exact.iter().sum::<f64>() - 1.).abs() < 1e-9);
    let mean: f64 = exact.iter().enumerate().map(|(i, x)| i as f64 * x).sum();
    assert!((mean - n as f64 * rate).abs() < 1e-9);
    if n == 1 || (u == 1. && v == 0.) {
        assert!(exact
            .iter()
            .zip(&independent)
            .all(|(x, y)| (x - y).abs() < 1e-10));
    }
    (exact, independent)
}

fn training(emission: [f64; 2], n: usize) -> [Law; 2] {
    let [(a, b), (c, d)] = RATES.map(|r| differences(emission, r, n));
    [(a, c), (b, d)].map(|(x, y)| x.into_iter().zip(y).map(|(s, f)| [s, f]).collect())
}

fn calibration(actual: &Law, model: &Law) -> (f64, f64, f64) {
    let (mut brier, mut confident, mut wrong) = (0., 0., 0.);
    for (&[s, f], &[x, y]) in actual.iter().zip(model) {
        let p = x / (x + y);
        brier += 0.5 * (s * (1. - p).powi(2) + f * p * p);
        if p.max(1. - p) >= 0.9 {
            confident += 0.5 * (s + f);
            wrong += 0.5 * if p > 0.5 { f } else { s };
        }
    }
    (
        brier,
        confident,
        if confident > 0. {
            wrong / confident
        } else {
            0.
        },
    )
}

#[test]
fn sequence_confidence() {
    training([1., 0.], 64);
    for pairs in [128, 256] {
        let emission = classifier(&market(pairs));
        for n in [1, 4, 16, 64] {
            let [exact, ind] = training(emission, n);
            let a = calibration(&exact, &exact);
            let b = calibration(&exact, &ind);
            assert!(a.0 <= b.0 + 1e-10 && a.2 <= 0.1 + 1e-10);
            println!("CONF pairs={pairs} n={n} correct={a:.6?} naive={b:.6?}");
        }
    }
}

struct Menu {
    mass: f64,
    payoff: Vec<(usize, [f64; 2])>,
}

fn menus(law: &Law) -> Vec<Menu> {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    let mut menus = vec![];
    for &[s, f] in law {
        let mass = (s + f) / 2.;
        let first = -(a * s + b * f) / 2.;
        let cold = -(a + b) * mass / 2.;
        let mut w = [1.; 2];
        let mut value = [-47. * mass; 2];
        let mut payoff = vec![];
        for length in 1..=32 {
            for h in 0..2 {
                value[h] += cold + w[h] * (first - cold);
                w[h] *= 1. - RATES[h];
            }
            if value[0] > 0. || value[1] > 0. {
                payoff.push((length, value));
            }
        }
        if !payoff.is_empty() {
            menus.push(Menu { mass, payoff });
        }
    }
    menus
}

#[derive(Default, Debug)]
struct Outcome {
    pay: [f64; 2],
    mean: f64,
    sent: f64,
    length: f64,
}

fn evaluate_history(menu: &[Menu], actual: &Law, belief: &Law) -> Outcome {
    assert_eq!(actual.len(), belief.len());
    let mut result = Outcome::default();
    for (truth, model) in actual.iter().zip(belief) {
        for m in menu {
            let mut best = (0., 0, [0.; 2]);
            for &(n, pay) in &m.payoff {
                let score = pay[0] * model[0] + pay[1] * model[1];
                if score > best.0 {
                    best = (score, n, pay);
                }
            }
            if best.1 == 0 {
                continue;
            }
            let mass = m.mass * (truth[0] + truth[1]) / 2.;
            result.sent += mass;
            result.length += mass * best.1 as f64;
            for h in 0..2 {
                result.pay[h] += truth[h] * best.2[h];
            }
        }
    }
    result.mean = result.pay.iter().sum::<f64>() / 2.;
    if result.sent > 0. {
        result.length /= result.sent;
    }
    result
}

#[test]
fn sequence_value() {
    for pairs in [128, 256] {
        let law = market(pairs);
        let menu = menus(&law);
        for n in [4, 16, 64] {
            let [exact, ind] = training(classifier(&law), n);
            let correct = evaluate_history(&menu, &exact, &exact);
            let naive = evaluate_history(&menu, &exact, &ind);
            let old = evaluate_history(&menu, &ind, &ind);
            if n == 64 {
                let expected = if pairs == 128 {
                    0.08917317632936139
                } else {
                    2.1510660766367327
                };
                assert!((old.mean - expected).abs() < 1e-9);
            }
            assert!(correct.mean + 1e-9 >= naive.mean);
            println!(
                "VALUE pairs={pairs} n={n} exact={correct:.6?} naive={naive:.6?} old={:.6}",
                old.mean
            );
        }
    }
}

fn joint_counts(emission: [f64; 2], n: usize) -> (Law, Law) {
    let stride = n + 1;
    let [a, b] = RATES.map(|r| sequence_law(emission, r, n, stride));
    let mut votes = vec![[0.; 2]; n + 2];
    let mut changes = vec![[0.; 2]; stride];
    let mut joint = vec![];
    for (i, (s, f)) in a.into_iter().zip(b).enumerate() {
        if s + f == 0. {
            continue;
        }
        let row = [s, f];
        joint.push(row);
        for h in 0..2 {
            votes[i / stride][h] += row[h];
            changes[i % stride][h] += row[h];
        }
    }
    for (x, y) in changes.iter().zip(&training(emission, n)[0]) {
        for h in 0..2 {
            assert!((x[h] - y[h]).abs() < 1e-10);
        }
    }
    (votes, joint)
}

#[test]
fn sequence_votes() {
    for pairs in [128, 256] {
        let law = market(pairs);
        let menu = menus(&law);
        let e = classifier(&law);
        for n in [4, 16, 64] {
            let (votes, joint) = joint_counts(e, n);
            let [changes, _] = training(e, n);
            let metrics = [&changes, &votes, &joint]
                .map(|x| (evaluate_history(&menu, x, x).mean, calibration(x, x).0));
            for m in &metrics[..2] {
                assert!(metrics[2].0 + 1e-9 >= m.0 && metrics[2].1 <= m.1 + 1e-9);
            }
            println!(
                "VOTES pairs={pairs} n={n} groups={} metrics={metrics:.6?}",
                joint.len()
            );
        }
    }
}

// Rows condition on the redraw rate; columns track the current market class.
type Belief = [[f64; 2]; 2];

fn advance(state: Belief, e: [f64; 2], vote: usize) -> Belief {
    [0, 1].map(|j| {
        [0, 1].map(|h| {
            let flip = RATES[j] / 2.;
            let w = (1. - flip) * state[j][h] + flip * state[j][1 - h];
            w * if vote == 1 { e[h] } else { 1. - e[h] }
        })
    })
}

fn bucket(state: Belief, bins: [usize; 3]) -> usize {
    let [x, y] = state.map(|r| r[0] + r[1]);
    let odds = [x / (x + y), state[0][0] / x, state[1][0] / y];
    let mut key = 0;
    for (p, n) in odds.into_iter().zip(bins) {
        key = key * n + ((p * n as f64) as usize).min(n - 1);
    }
    key
}

fn compressed(e: [f64; 2], markets: usize, bins: Option<[usize; 3]>) -> (Law, usize) {
    let mut states = vec![[[0.5; 2]; 2]];
    let mut peak = 1;
    for _ in 0..markets {
        let mut merged = std::collections::BTreeMap::new();
        for (i, state) in states.into_iter().enumerate() {
            for vote in 0..2 {
                let next = advance(state, e, vote);
                let id = bins.map_or(2 * i + vote, |b| bucket(next, b));
                let dest = merged.entry(id).or_insert([[0.; 2]; 2]);
                for j in 0..2 {
                    for h in 0..2 {
                        dest[j][h] += next[j][h];
                    }
                }
            }
        }
        states = merged.into_values().collect();
        peak = peak.max(states.len());
    }
    let law: Law = states
        .into_iter()
        .map(|x| x.map(|row| row[0] + row[1]))
        .collect();
    for h in 0..2 {
        assert!((law.iter().map(|r| r[h]).sum::<f64>() - 1.).abs() < 1e-9);
    }
    (law, peak)
}

#[test]
fn sequence_memory() {
    for pairs in [128, 256] {
        let law = market(pairs);
        let e = classifier(&law);
        let menu = menus(&law);
        let score = |x: &Law| evaluate_history(&menu, x, x).mean;
        let (full, count) = compressed(e, 5, None);
        assert_eq!(count, 32);
        let ceiling = score(&full);
        for n in [2, 4, 6, 8, 16] {
            let (short, _) = compressed(e, 5, Some([n; 3]));
            assert!(score(&short) <= ceiling + 1e-9);
            let (x, peak) = compressed(e, 65, Some([n; 3]));
            println!(
                "MEM pairs={pairs} n={n} peak={peak} gain={:.6} brier={:.6}",
                score(&x),
                calibration(&x, &x).0
            );
        }
    }
}

fn add_mass(dest: &mut Belief, x: Belief) {
    for j in 0..2 {
        for h in 0..2 {
            dest[j][h] += x[j][h];
        }
    }
}

fn advance_table(
    e: [f64; 2],
    table: &[u8],
    markets: usize,
    mut states: Vec<Belief>,
) -> (Vec<Belief>, Vec<Belief>) {
    let mut totals = states.clone();
    for _ in 0..markets {
        let mut next = vec![[[0.; 2]; 2]; states.len()];
        for (i, &s) in states.iter().enumerate() {
            for v in 0..2 {
                let d = usize::from(table[2 * i + v]) / 2;
                let m = advance(s, e, v);
                add_mass(&mut next[d], m);
                add_mass(&mut totals[d], m);
            }
        }
        states = next;
    }

    (states, totals)
}

fn fixed_run(e: [f64; 2], table: &[u8], markets: usize) -> (Law, Vec<Belief>) {
    let mut states = vec![[[0.; 2]; 2]; table.len() / 2];
    states[0] = [[0.5; 2]; 2];
    let (states, totals) = advance_table(e, table, markets, states);
    let law: Law = states
        .into_iter()
        .map(|s| s.map(|r| r[0] + r[1]))
        .filter(|x| x[0] + x[1] > 0.)
        .collect();
    for h in 0..2 {
        assert!((law.iter().map(|x| x[h]).sum::<f64>() - 1.).abs() < 1e-9);
    }
    (law, totals)
}

fn fixed_table(e: [f64; 2]) -> Vec<u8> {
    let mut best = (1., vec![], [0; 3], 0);
    for bins in [
        [6, 6, 3],
        [8, 5, 3],
        [10, 6, 2],
        [12, 5, 2],
        [14, 4, 2],
        [16, 7, 1],
    ] {
        let mut centers = vec![[[0.5; 2]; 2]];
        for i in 0..bins.iter().product::<usize>() {
            let mut index = i;
            let mut p = [0.; 3];
            for j in (0..3).rev() {
                p[j] = ((index % bins[j]) as f64 + 0.5) / bins[j] as f64;
                index /= bins[j];
            }
            centers.push([0, 1].map(|j| {
                let w = if j == 0 { p[0] } else { 1. - p[0] };
                [w * p[j + 1], w * (1. - p[j + 1])]
            }));
        }
        for step in 0..=12 {
            let mut table = vec![];
            for &s in &centers {
                for v in 0..2 {
                    let dest = 1 + bucket(advance(s, e, v), bins);
                    table.push(u8::try_from(2 * dest).unwrap());
                }
            }
            let (law, totals) = fixed_run(e, &table, 65);
            if [0, 1, 4, 12].contains(&step) {
                let loss = calibration(&law, &law).0;
                if loss < best.0 {
                    best = (loss, table, bins, step);
                }
            }
            for (old, new) in centers.iter_mut().zip(totals).skip(1) {
                if new.iter().flatten().sum::<f64>() > 0. {
                    *old = new;
                }
            }
        }
    }
    println!("FIXED loss={} bins={:?} step={}", best.0, best.2, best.3);
    best.1
}

#[test]
fn sequence_fixed() {
    for pairs in [128, 256] {
        let law = market(pairs);
        let e = classifier(&law);
        let table = fixed_table(e);
        let (x, _) = fixed_run(e, &table, 65);
        let result = evaluate_history(&menus(&law), &x, &x);
        println!(
            "TABLE pairs={pairs} bytes={} used={} result={result:.6?}",
            table.len(),
            x.len()
        );
    }
}

fn vote_program(table: Option<&[u8]>) -> Program {
    let mut p = compact_sampler(table);
    let plan = p.functions[0]
        .blocks
        .iter_mut()
        .find(|x| x.id == "plan")
        .unwrap();
    for i in &mut plan.instructions {
        match i.id {
            10 => i.op = Op::ConstU32(2),
            11 => i.op = Op::ByteAt(2, 10),
            _ => {}
        }
    }
    p.validate().unwrap();
    p
}

#[test]
fn sequence_native() {
    let table = fixed_table(classifier(&market(256)));
    let program = vote_program(Some(&table));
    let vm = isolated(program.clone(), 8);
    for (i, &expected) in table.iter().enumerate() {
        let (Value::Bytes(out), _) =
            ocee_organism_vm::run_isolated(&vm, vec![0, (i & !1) as u8, (i % 2) as u8], 10000)
                .unwrap()
        else {
            panic!("missing output")
        };
        assert_eq!(out, [0, 0, 0, 0, expected]);
        assert!(expected % 2 == 0 && usize::from(expected) + 1 < table.len());
    }
    let mut state = 0;
    for fee in [8, 120] {
        for vote in [0, 1] {
            let orders = orders(4);
            let raw = paid_batch(Policy::Calibrate, 64, fee, &orders, 120);
            let mut cost = [0; 2];
            let input = [state, vote];
            let index = state + vote;
            for (i, root) in [vote_program(None), program.clone()]
                .into_iter()
                .enumerate()
            {
                let (batch, out) =
                    execute_batch(Policy::Calibrate, 64, fee, &orders, 120, root, Some(&input));
                assert_eq!(batch.path, raw.path);
                assert_eq!(batch.costs, raw.costs);
                assert_eq!(out, [if i == 0 { index } else { table[index as usize] }]);
                cost[i] = batch.total() as i64 - raw.total() as i64;
            }
            state = table[index as usize];
            println!(
                "NATIVE input={input:?} fee={fee} state={state} costs={cost:?} lookup={}",
                cost[1] - cost[0]
            );
        }
    }
}

fn batch_program(table: &[u8], n: usize, resume: bool) -> Program {
    let mut p = compact_sampler(Some(table));
    let plan = p.functions[0]
        .blocks
        .iter_mut()
        .find(|x| x.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let mut ops = vec![ins(10, literal(table)), ins(11, Op::ConstU32(0))];
    let mut state = 11;
    if resume {
        ops.push(ins(12, Op::ConstU32(1)));
        ops.push(ins(13, Op::ByteAt(2, 12)));
        state = 13;
    }
    for i in 0..n as u32 {
        let k = 100 + 4 * i;
        ops.extend([
            ins(k, Op::ConstU32(i + 1 + u32::from(resume))),
            ins(k + 1, Op::ByteAt(2, k)),
            ins(k + 2, Op::Add(state, k + 1)),
            ins(k + 3, Op::ByteAt(10, k + 2)),
        ]);
        state = k + 3;
    }
    ops.extend([ins(18, Op::PackByte(state)), ins(19, Op::Concat(3, 18))]);
    plan.instructions = ops;
    p.validate().unwrap();
    p
}

#[test]
fn sequence_batch() {
    let law = market(256);
    let e = classifier(&law);
    let table = fixed_table(e);
    let (x, _) = fixed_run(e, &table, 65);
    let gain = evaluate_history(&menus(&law), &x, &x).mean;
    for fee in [8, 120] {
        let orders = orders(4);
        let raw = paid_batch(Policy::Calibrate, 64, fee, &orders, 120);
        for n in [1, 8, 32, 65] {
            let tape: Vec<u8> = (0..n)
                .map(|i| {
                    if fee == 8 {
                        (i % 2) as u8
                    } else {
                        ((i / 8) % 2) as u8
                    }
                })
                .collect();
            let state = tape.iter().fold(0u8, |s, v| table[(s + v) as usize]);
            let (batch, out) = execute_batch(
                Policy::Calibrate,
                64,
                fee,
                &orders,
                120,
                batch_program(&table, n, false),
                Some(&tape),
            );
            assert_eq!(out, [state]);
            assert_eq!(batch.path, raw.path);
            assert_eq!(batch.costs, raw.costs);
            let cost = batch.total() as i64 - raw.total() as i64;
            println!(
                "BULK fee={fee} n={n} state={state} cost={cost} separate={} targets={}",
                97 * n,
                (cost as f64 / gain).ceil()
            );
        }
    }
}

// Incremental batch debits from sequence_batch. Zero means no read.
const READS: [(usize, f64); 5] = [(0, 0.), (1, 94.), (8, 182.), (32, 484.), (65, 903.)];

#[test]
fn sequence_scale() {
    let law = market(256);
    let e = classifier(&law);
    let table = fixed_table(e);
    let menu = menus(&law);
    let values = READS.map(|(n, cost)| {
        let (x, _) = fixed_run(e, &table, n);
        let result = evaluate_history(&menu, &x, &x);
        if n <= 1 {
            assert!(result.mean.abs() < 1e-9);
        }
        let threshold = if result.mean > 0. {
            (cost / result.mean).ceil() as usize
        } else {
            0
        };
        println!(
            "SCALE n={n} cost={cost} first={threshold} mean={} pay={:?}",
            result.mean, result.pay
        );
        (n, cost, result)
    });
    for targets in [1., 128., 256., 432., 512., 1024.] {
        let mut best = (0, 0., [0.; 2]);
        for (n, cost, result) in &values {
            let net = targets * result.mean - cost;
            if net > best.1 {
                best = (*n, net, result.pay.map(|x| targets * x - cost));
            }
        }
        println!("SCALE targets={targets} best={best:.5?}");
    }
}

fn resume_fee(table: &[u8]) -> f64 {
    let mut measured = None;
    for fee in [8, 120] {
        let tape: Vec<u8> = (0..32)
            .map(|i| {
                if fee == 8 {
                    (i % 2) as u8
                } else {
                    ((i / 8) % 2) as u8
                }
            })
            .collect();
        let run = |votes: &[u8]| votes.iter().fold(0u8, |s, v| table[(s + v) as usize]);
        let mut input = vec![run(&tape[..8])];
        input.extend_from_slice(&tape[8..]);
        let orders = orders(4);
        let raw = paid_batch(Policy::Calibrate, 64, fee, &orders, 120);
        let (batch, out) = execute_batch(
            Policy::Calibrate,
            64,
            fee,
            &orders,
            120,
            batch_program(table, 24, true),
            Some(&input),
        );
        assert_eq!(out, [run(&tape)]);
        assert_eq!(raw.path, batch.path);
        assert_eq!(raw.costs, batch.costs);
        let price = batch.total() as f64 - raw.total() as f64;
        assert_eq!(*measured.get_or_insert(price), price);
    }
    measured.unwrap()
}

fn initial_states(table: &[u8]) -> Vec<Belief> {
    let mut states = vec![[[0.; 2]; 2]; table.len() / 2];
    states[0] = [[0.5; 2]; 2];
    states
}

#[test]
fn sequence_continue() {
    let law = market(256);
    let e = classifier(&law);
    let table = fixed_table(e);
    let fee = resume_fee(&table);
    let menu = menus(&law);
    let initial = initial_states(&table);
    let (prefix, _) = advance_table(e, &table, 8, initial.clone());
    let (full, _) = advance_table(e, &table, 32, initial);
    let mut check = vec![[[0.; 2]; 2]; full.len()];
    let mut branches = vec![];
    let mut renew = vec![false; full.len()];
    let mut pooled = check.clone();
    let mut retained = 0.;
    let mut stopped = vec![];
    for (i, s) in prefix.into_iter().enumerate() {
        let mass = s.iter().flatten().sum::<f64>() / 2.;
        if mass == 0. {
            continue;
        }
        let mut start = vec![[[0.; 2]; 2]; full.len()];
        start[i] = s;
        let (end, _) = advance_table(e, &table, 24, start);
        for (dest, x) in check.iter_mut().zip(&end) {
            add_mass(dest, *x);
        }
        let score = |states: &[Belief]| {
            let x: Law = states.iter().map(|s| s.map(|r| r[0] + r[1])).collect();
            evaluate_history(&menu, &x, &x).mean
        };
        let stop = score(&[s]);
        let read = score(&end);
        assert!(read + 1e-10 >= stop);
        if 256. * (read - stop) > fee * mass {
            renew[i] = true;
            retained += read;
            for (dst, x) in pooled.iter_mut().zip(end) {
                add_mass(dst, x);
            }
        }
        if !renew[i] {
            stopped.push(s.map(|r| r[0] + r[1]));
        }
        branches.push((mass, stop, read));
    }
    for (x, y) in check
        .iter()
        .flatten()
        .flatten()
        .zip(full.iter().flatten().flatten())
    {
        assert!((x - y).abs() < 1e-10);
    }
    for targets in [128., 192., 256., 432., 512., 1024.] {
        let (mut early, mut all, mut optional, mut prob) = (-182., -182., -182., 0.);
        for &(mass, stop, read) in &branches {
            let a = targets * stop;
            let b = targets * read - fee * mass;
            early += a;
            all += b;
            optional += a.max(b);
            if b > a {
                prob += mass;
            }
        }
        assert!(optional + 1e-9 >= early.max(all));
        if targets == 256. {
            let x: Law = pooled.iter().map(|s| s.map(|r| r[0] + r[1])).collect();
            let loss = targets * (retained - evaluate_history(&menu, &x, &x).mean);
            assert!(loss >= -1e-9);
            println!("FORGET loss={loss} net={}", optional - loss);
            verify_signal(&table, &renew, fee);
            let early_pay = evaluate_history(&menu, &stopped, &stopped).pay;
            let late_pay = evaluate_history(&menu, &x, &x).pay;
            let rates = [0, 1].map(|j| x.iter().map(|row| row[j]).sum::<f64>());
            let net = [0, 1].map(|j| {
                let skip = stopped.iter().map(|row| row[j]).sum::<f64>();
                assert!((skip + rates[j] - 1.).abs() < 1e-9);
                targets * (early_pay[j] + late_pay[j]) - 182. - fee * rates[j]
            });
            let mixture = |p: f64| p * net[0] + (1. - p) * net[1];
            assert!((mixture(0.5) - (optional - loss)).abs() < 1e-8);
            let threshold = -net[1] / (net[0] - net[1]);
            println!(
                "STRESS rates={rates:?} net={net:?} threshold={threshold} values={:?}",
                [0.45, 0.49, 0.50, 0.51, 0.55].map(mixture)
            );
        }
        println!("CONT targets={targets} fee={fee} prob={prob:.6} early={early:.5} all={all:.5} optional={optional:.5} chosen={:.5}",optional.max(0.));
    }
}

fn relabel_states(table: &[u8], renew: &[bool]) -> (Vec<u8>, Vec<u8>, usize) {
    let mut order: Vec<_> = (0..renew.len()).collect();
    order.sort_by_key(|&i| renew[i]);
    let cut = 2 * order.iter().take_while(|&&i| !renew[i]).count();
    let mut code = vec![0; renew.len()];
    for (i, &old) in order.iter().enumerate() {
        code[old] = (2 * i) as u8;
    }
    assert_eq!(code[0], 0);
    let remap = |s: u8| code[usize::from(s) / 2];
    let encoded: Vec<_> = order
        .iter()
        .flat_map(|&i| [remap(table[2 * i]), remap(table[2 * i + 1])])
        .collect();
    for (i, &next) in table.iter().enumerate() {
        assert_eq!(encoded[code[i / 2] as usize + i % 2], remap(next));
    }
    (encoded, code, cut)
}
fn verify_signal(table: &[u8], renew: &[bool], fee: f64) {
    let (encoded, code, cut) = relabel_states(table, renew);
    let remap = |s: u8| code[usize::from(s) / 2];
    let root = batch_program(&encoded, 8, false);
    let vm = isolated(root.clone(), 8);
    let mut examples = [vec![], vec![]];
    let mut yes = 0;
    for mask in 0..256 {
        let tape: Vec<u8> = (0..8).map(|i| ((mask >> i) & 1) as u8).collect();
        let old = tape.iter().fold(0u8, |s, v| table[(s + v) as usize]);
        let mut input = vec![0];
        input.extend_from_slice(&tape);
        let (Value::Bytes(out), _) = ocee_organism_vm::run_isolated(&vm, input, 10000).unwrap()
        else {
            panic!("missing signal")
        };
        assert_eq!(out, [0, 0, 0, 0, remap(old)]);
        let send = out[4] as usize >= cut;
        assert_eq!(send, renew[old as usize / 2]);
        yes += usize::from(send);
        examples[usize::from(send)] = tape;
    }
    assert!(yes > 0 && yes < 256);
    let run = |price, root, input: &[u8], cost| {
        let orders = orders(4);
        let raw = paid_batch(Policy::Calibrate, 64, price, &orders, 120);
        let (batch, out) = execute_batch(
            Policy::Calibrate,
            64,
            price,
            &orders,
            120,
            root,
            Some(input),
        );
        assert_eq!(batch.path, raw.path);
        assert_eq!(batch.costs, raw.costs);
        assert_eq!(batch.total() as f64 - raw.total() as f64, cost);
        assert_eq!(out.len(), 1);
        out[0]
    };
    for (send, tape) in examples.iter().enumerate() {
        let state = run(8, root.clone(), tape, 182.);
        let start = tape.iter().fold(0u8, |s, v| table[(s + v) as usize]);
        assert_eq!(state, remap(start));
        assert_eq!(state as usize >= cut, send == 1);
        if send == 1 {
            for bit in [0, 1] {
                let mut input = vec![state];
                input.extend([bit; 24]);
                let end = (0..24).fold(start, |s, _| table[(s + bit) as usize]);
                assert_eq!(
                    run(120, batch_program(&encoded, 24, true), &input, fee),
                    remap(end)
                );
            }
        }
    }
    println!("SIGNAL cut={cut} yes={yes} bytes={}", encoded.len());
}

#[test]
fn sequence_reprice() {
    let law = market(256);
    let e = classifier(&law);
    let table = fixed_table(e);
    let menu = menus(&law);
    let (prefix, _) = advance_table(e, &table, 8, initial_states(&table));
    let mut branches = vec![];
    for (i, s) in prefix.into_iter().enumerate() {
        let weight = s.map(|x| x[0] + x[1]);
        if weight[0] + weight[1] == 0. {
            continue;
        }
        let mut start = vec![[[0.; 2]; 2]; table.len() / 2];
        start[i] = s;
        let (end, _) = advance_table(e, &table, 24, start);
        let joint: Law = end
            .into_iter()
            .map(|x| x.map(|r| r[0] + r[1]))
            .filter(|x| x[0] + x[1] > 0.)
            .collect();
        branches.push((weight, joint));
    }
    let direct = [(32, 484.), (65, 903.)].map(|(n, c)| (fixed_run(e, &table, n).0, c));
    let mut policies = vec![];
    for point in 0..=100 {
        let p = point as f64 / 100.;

        // Select under p, but keep conditional payoffs for off-prior evaluation.
        let score = |history: &Law| {
            let weighted: Law = history
                .iter()
                .map(|x| [p * x[0], (1. - p) * x[1]])
                .collect();
            evaluate_history(&menu, history, &weighted)
                .pay
                .map(|x| 256. * x)
        };
        let skip = score(&vec![[1., 1.]]);
        let base = mix(skip, p);
        let mut buy = [-182.; 2];
        let mut short = -182. - base;
        let mut prob = 0.;
        for &(x, ref joint) in &branches {
            let stop = score(&vec![x]);
            let mut read = score(joint);
            for h in 0..2 {
                read[h] -= 390. * x[h];
            }
            let renew = mix(read, p) > mix(stop, p);
            if renew {
                prob += mix(x, p);
            }
            short += mix(stop, p);
            for h in 0..2 {
                buy[h] += if renew { read[h] } else { stop[h] };
            }
        }
        let net = mix(buy, p) - base;
        let other = direct.each_ref().map(|(x, c)| mix(score(x), p) - c - base);
        if p == 0. || p == 1. {
            assert!((net + 182.).abs() < 1e-7 && prob == 0.);
        }
        if p == 0.5 {
            assert!((net - 8.73076003636).abs() < 1e-7);
        }
        assert!(net + 1e-8 >= short);
        let fixed = short.max(other[0]).max(other[1]).max(0.);
        assert!(net.max(0.) + 1e-8 >= fixed);
        println!(
            "GRID point={point} short={short:.8} staged={net:.8} fixed={fixed:.8} delta={:.8}",
            net - fixed
        );
        println!("REPRICE p={p} base={base:.5} staged={net:.5} direct={other:.5?} renewal={prob:.5} best={:.5}",net.max(fixed));
        policies.push([skip, buy]);
    }
    prior_stress(&policies);
    prior_learning(&policies, classifier(&fixed_run(e, &table, 8).0));
}

type PolicyPair = [[f64; 2]; 2];

fn mix(pay: [f64; 2], p: f64) -> f64 {
    p * pay[0] + (1. - p) * pay[1]
}

fn advantage([skip, buy]: PolicyPair, p: f64) -> f64 {
    mix(buy, p) - mix(skip, p)
}

fn prior_stress(policies: &[PolicyPair]) {
    for (i, row) in policies.iter().enumerate() {
        let p = i as f64 / 100.;
        for alt in policies {
            for k in 0..2 {
                assert!(mix(row[k], p) + 1e-7 >= mix(alt[k], p));
            }
        }
    }
    for radius in [0, 1, 5, 10, 20] {
        let mut accepted = vec![];
        let mut worst = f64::INFINITY;
        let mut regret = 0_f64;
        for (i, &row) in policies.iter().enumerate() {
            if advantage(row, i as f64 / 100.) <= 0. {
                continue;
            }
            let ends = [i.saturating_sub(radius), (i + radius).min(100)];
            let mut floor = f64::INFINITY;
            for j in ends {
                let p = j as f64 / 100.;
                floor = floor.min(advantage(row, p));
                let [a, b] = policies[j].map(|x| mix(x, p));
                regret = regret.max(a.max(b) - mix(row[1], p));
            }
            worst = worst.min(floor);
            if floor > 0. {
                accepted.push(i);
            }
        }
        println!("STRESS17 radius={radius} count={} worst={worst:.4} regret={regret:.4} accepted={accepted:?}",accepted.len());
    }
}

#[derive(Clone, Copy, Default, Debug)]
struct Risk {
    regret: f64,
    buy: f64,
    harmful: f64,
    extra: f64,
}

fn select_policy(rows: &[PolicyPair], p: f64) -> PolicyPair {
    [0, 1].map(|k| {
        rows.iter()
            .map(|r| r[k])
            .max_by(|&x, &y| mix(x, p).total_cmp(&mix(y, p)))
            .unwrap()
    })
}

fn observe(risk: &mut Risk, row: PolicyPair, buy: bool, p: f64, mass: f64, oracle: f64) {
    let regret = oracle - mix(row[usize::from(buy)], p);
    assert!(regret >= -1e-7);
    risk.regret += mass * regret;
    if buy {
        let diff = advantage(row, p);
        risk.buy += mass;
        risk.extra += mass * diff;
        if diff < 0. {
            risk.harmful += mass;
        }
    }
}

fn support_counts(signal: [f64; 2], n: usize) -> Vec<Vec<f64>> {
    (0..=100)
        .map(|i| count_law(n, mix(signal, i as f64 / 100.)))
        .collect()
}

fn prior_learning(rows: &[PolicyPair], signal: [f64; 2]) {
    assert!(signal[0] > signal[1]);
    println!("SUPPORT signal={signal:?}");
    let mut early = vec![];
    let mut baseline = 0.;
    let mut stages = vec![];
    for n in [0, 8, 32, 64, 96, 128, 512] {
        let counts = support_counts(signal, n);
        let mut stats = [Risk::default(); 6];
        let mut learned_rows = vec![];
        let mut candidates = vec![];
        let mut total = 0.;
        for k in 0..=n {
            let norm = counts.iter().map(|x| x[k]).sum::<f64>();
            if norm == 0. {
                continue;
            }
            total += norm / 101.;
            let post = counts
                .iter()
                .enumerate()
                .map(|(i, x)| x[k] * i as f64 / 100.)
                .sum::<f64>()
                / norm;
            let index = if n == 0 {
                50
            } else {
                ((k as f64 / n as f64 - signal[1]) / (signal[0] - signal[1]) * 100.)
                    .round()
                    .clamp(0., 100.) as usize
            };
            let plug = rows[index];
            let learned = select_policy(rows, post);
            learned_rows.push(learned);
            let risk = counts
                .iter()
                .enumerate()
                .filter(|(i, _)| advantage(learned, *i as f64 / 100.) < 0.)
                .map(|(_, x)| x[k])
                .sum::<f64>()
                / norm;
            let worth = advantage(learned, post) > 0.;
            if worth {
                candidates.push(Candidate {
                    k,
                    probability: norm / 101.,
                    harm: risk,
                    gain: advantage(learned, post),
                    policy: learned,
                });
            }
            let decisions = [
                (plug, advantage(plug, index as f64 / 100.) > 0.),
                (
                    plug,
                    [index.saturating_sub(5), (index + 5).min(100)]
                        .iter()
                        .all(|&i| advantage(plug, i as f64 / 100.) > 0.),
                ),
                (learned, worth),
                (
                    learned,
                    worth
                        && [(post - 0.05).max(0.), (post + 0.05).min(1.)]
                            .into_iter()
                            .all(|p| advantage(learned, p) > 0.),
                ),
                (learned, worth && risk <= 0.1),
                (learned, worth && risk <= 0.05),
            ];
            for (i, x) in counts.iter().enumerate() {
                let p = i as f64 / 100.;
                let oracle = rows[i].map(|a| mix(a, p)).into_iter().fold(0., f64::max);
                for (s, (row, buy)) in stats.iter_mut().zip(decisions) {
                    observe(s, row, buy, p, x[k] / 101., oracle);
                }
            }
        }
        assert!((total - 1.).abs() < 1e-9);
        if n == 0 {
            baseline = stats[2].regret;
        }
        let gate = pooled_gate(&counts, candidates.clone(), stats[4]);
        let accepted: f64 = candidates
            .iter()
            .filter(|c| gate.is_some_and(|(l, h)| l <= c.k && c.k <= h))
            .map(|c| c.probability * c.gain)
            .sum();
        let value = baseline - stats[2].regret - stats[2].extra + accepted;
        println!("ARCHIVE n={n} gain={value:.6}");
        if (32..=128).contains(&n) {
            stages.push(archiving::Stage::new(
                learned_rows.clone(),
                gate,
                counts.clone(),
            ));
            if n == 128 {
                archiving::stopping(&stages, rows[50][1]);
            }
        }
        if n == 32 {
            early = learned_rows.clone();
            assert_eq!(gate, Some((17, 17)));
        }
        if n == 128 {
            archive_stages(signal, rows[50][1], &early, &learned_rows);
            assert_eq!(gate, Some((64, 68)));
        }

        for (s, limit) in stats[4..].iter().zip([0.1, 0.05]) {
            assert!(s.harmful <= s.buy * limit + 1e-9);
        }
        for s in &stats {
            assert!(stats[2].regret <= s.regret + 1e-7);
        }
        println!("LEARN17 n={n} risk={:.5?}", &stats[..3]);
        let rates = stats.map(|s| {
            if s.buy > 0. {
                Some(s.harmful / s.buy)
            } else {
                None
            }
        });
        println!(
            "GUARD n={n} buy={:.5?} conditional={:.5?} regret={:.5?}",
            &stats.map(|s| s.buy)[2..],
            &rates[2..],
            &stats.map(|s| s.regret)[2..]
        );
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    k: usize,
    probability: f64,
    harm: f64,
    gain: f64,
    policy: PolicyPair,
}

fn pooled_gate(
    counts: &[Vec<f64>],
    mut choices: Vec<Candidate>,
    strict: Risk,
) -> Option<(usize, usize)> {
    choices.sort_by(|a, b| {
        let efficiency = |x: &Candidate| {
            if x.harm <= 0.1 {
                f64::INFINITY
            } else {
                x.gain / (x.harm - 0.1)
            }
        };
        efficiency(b).total_cmp(&efficiency(a))
    });
    let mut spare = 0.;
    let mut result = [[Risk::default(); 3]; 2];
    for c in &choices {
        let need = c.probability * (c.harm - 0.1);
        let fraction = if need <= spare { 1. } else { spare / need };
        for (j, accept) in [fraction.floor(), fraction].into_iter().enumerate() {
            for (i, row) in counts.iter().enumerate() {
                let p = i as f64 / 100.;
                let delta = advantage(c.policy, p);
                for (s, w) in result[j].iter_mut().zip([1., 2. * (1. - p), 2. * p]) {
                    let mass = w * accept * row[c.k] / 101.;
                    s.buy += mass;
                    s.extra += mass * delta;
                    if delta < 0. {
                        s.harmful += mass;
                    }
                }
            }
        }
        spare -= fraction * need;
        if fraction < 1. {
            break;
        }
    }
    assert!(
        result[0][0].extra + 1e-8 >= strict.extra
            && result[1][0].extra + 1e-8 >= result[0][0].extra
    );
    let gate = interval_gate(counts, &choices, result[1][0].extra);
    for (j, tests) in result.into_iter().enumerate() {
        assert!(tests[0].harmful <= 0.1 * tests[0].buy + 1e-9);
        let metrics = tests.map(|x| {
            (
                x.buy,
                x.extra,
                if x.buy > 0. {
                    Some(x.harmful / x.buy)
                } else {
                    None
                },
            )
        });
        println!(
            "POOL n={} fractional={j} strict={:.4} metrics={metrics:.5?}",
            counts[0].len() - 1,
            strict.extra
        );
    }
    gate
}

fn interval_gate(
    counts: &[Vec<f64>],
    choices: &[Candidate],
    ceiling: f64,
) -> Option<(usize, usize)> {
    let mut best = 0.;
    let mut interval = None;
    let mut selected = [Risk::default(); 2];
    let mut items = choices.to_vec();
    items.sort_by_key(|x| x.k);
    let contributions: Vec<_> = items
        .iter()
        .map(|c| {
            let mut ends = [Risk::default(); 2];
            for (i, row) in counts.iter().enumerate() {
                let p = i as f64 / 100.;
                let delta = advantage(c.policy, p);
                for (s, w) in ends.iter_mut().zip([2. * (1. - p), 2. * p]) {
                    let mass = w * row[c.k] / 101.;
                    s.buy += mass;
                    s.extra += mass * delta;
                    if delta < 0. {
                        s.harmful += mass;
                    }
                }
            }
            ends
        })
        .collect();
    for (i, start) in items.iter().enumerate() {
        let mut ends = [Risk::default(); 2];
        for j in i..items.len() {
            if items[j].k - start.k != j - i {
                break;
            }
            for (s, t) in ends.iter_mut().zip(contributions[j]) {
                s.buy += t.buy;
                s.extra += t.extra;
                s.harmful += t.harmful;
            }
            let score = (ends[0].extra + ends[1].extra) / 2.;
            if score > best && ends.iter().all(|x| x.harmful <= 0.1 * x.buy) {
                best = score;
                interval = Some((start.k, items[j].k));
                selected = ends;
            }
        }
    }
    assert!(best <= ceiling + 1e-8);
    let mut worst = f64::INFINITY;
    let mut check = 0.;
    for (i, row) in counts.iter().enumerate() {
        let mut gain = 0.;
        for c in &items {
            if interval.is_some_and(|(l, h)| l <= c.k && c.k <= h) {
                gain += row[c.k] * advantage(c.policy, i as f64 / 100.);
            }
        }
        check += gain / 101.;
        worst = worst.min(gain);
    }
    assert!((check - best).abs() < 1e-8);
    let rates = selected.map(|s| {
        if s.buy > 0. {
            Some(s.harmful / s.buy)
        } else {
            None
        }
    });
    println!(
        "BAND n={} gate={interval:?} extra={best:.6} rates={rates:.6?} worst={worst:.6}",
        counts[0].len() - 1
    );
    interval
}

fn archive_program(n: usize, low: usize, high: usize, packed: bool) -> Program {
    let table: Vec<u8> = (0..=n)
        .map(|k| u8::from((low..=high).contains(&k)))
        .collect();
    archive_reader(n, packed, false, &table)
}
fn archive_reader(n: usize, packed: bool, resume: bool, table: &[u8]) -> Program {
    let mut p = compact_sampler(Some(table));
    let plan = p.functions[0]
        .blocks
        .iter_mut()
        .find(|x| x.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let mut ops = vec![ins(10, literal(table)), ins(11, Op::ConstU32(0))];
    let mut sum = 11;
    if resume {
        ops[1].op = Op::ConstU32(1);
        ops.push(ins(17, Op::ByteAt(2, 11)));
        sum = 17;
    }

    let len = if packed {
        assert_eq!(n % 8, 0);
        let pop: Vec<_> = (0..=255u8).map(|b| b.count_ones() as u8).collect();
        ops.push(ins(16, literal(&pop)));
        n / 8
    } else {
        n
    };
    for i in 0..len as u32 {
        let k = 100 + 4 * i;
        ops.extend([
            ins(k, Op::ConstU32(i + 1 + u32::from(resume))),
            ins(k + 1, Op::ByteAt(2, k)),
        ]);
        let count = if packed {
            ops.push(ins(k + 2, Op::ByteAt(16, k + 1)));
            k + 2
        } else {
            k + 1
        };
        ops.push(ins(k + 3, Op::Add(sum, count)));
        sum = k + 3;
    }
    ops.extend([
        ins(12, Op::ByteAt(10, sum)),
        ins(13, Op::PackByte(sum)),
        ins(14, Op::PackByte(12)),
        ins(15, Op::Concat(13, 14)),
        ins(19, Op::Concat(3, 15)),
    ]);
    plan.instructions = ops;
    p.validate().unwrap();
    p
}

#[test]
fn sequence_archive() {
    for (n, l, h) in [(32, 17, 17), (128, 64, 68)] {
        for packed in [false, true] {
            let root = archive_program(n, l, h, packed);
            let vm = isolated(root.clone(), 8);

            if packed {
                for b in 0..=255u8 {
                    let mut bytes = vec![0; 1 + n / 8];
                    bytes[1] = b;
                    let (Value::Bytes(out), _) =
                        ocee_organism_vm::run_isolated(&vm, bytes, 100000).unwrap()
                    else {
                        panic!("packed")
                    };
                    assert_eq!(&out[4..], [b.count_ones() as u8, 0]);
                }
            }
            let mut cost = None;
            for k in 0..=n {
                let mut input: Vec<u8> = (0..n).map(|i| u8::from(i < k)).collect();
                if packed {
                    input = input
                        .chunks_exact(8)
                        .map(|chunk| {
                            chunk
                                .iter()
                                .enumerate()
                                .fold(0u8, |byte, (i, x)| byte | (x << i))
                        })
                        .collect();
                }
                let expected = [k as u8, u8::from((l..=h).contains(&k))];
                for _ in 0..2 {
                    let mut bytes = vec![0];
                    bytes.extend_from_slice(&input);
                    let (Value::Bytes(out), _) =
                        ocee_organism_vm::run_isolated(&vm, bytes, 100000).unwrap()
                    else {
                        panic!("archive")
                    };
                    assert_eq!(&out[4..], expected);
                    input.reverse();
                }
                if [l - 1, l, h, h + 1].contains(&k) {
                    let orders = orders(4);
                    let fee = if k % 2 == 0 { 8 } else { 120 };
                    let raw = paid_batch(Policy::Calibrate, 64, fee, &orders, 120);
                    let (batch, out) = execute_batch(
                        Policy::Calibrate,
                        64,
                        fee,
                        &orders,
                        120,
                        root.clone(),
                        Some(&input),
                    );
                    assert_eq!(out, expected);
                    assert_eq!(raw.costs, batch.costs);
                    assert_eq!(raw.path, batch.path);
                    let debit = batch.total() as i64 - raw.total() as i64;
                    assert_eq!(*cost.get_or_insert(debit), debit);
                }
            }
            println!("ARCHIVE n={n} packed={packed} cost={}", cost.unwrap());
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Segment {
    weight: [f64; 2],
    value: [f64; 2],
    mass: f64,
    gain: f64,
    buy: [f64; 2],
    harm: [f64; 2],
}

impl Segment {
    fn record(&mut self, row: PolicyPair, buy: bool, p: f64, mass: f64, base: f64) {
        self.mass += mass;
        let delta = mix(row[usize::from(buy)], p) - base;
        self.gain += mass * delta;
        for (j, w) in [2. * (1. - p), 2. * p].into_iter().enumerate() {
            self.weight[j] += mass * w;
            self.value[j] += mass * w * delta;
        }
        if buy {
            for (j, w) in [2. * (1. - p), 2. * p].into_iter().enumerate() {
                self.buy[j] += mass * w;
                if advantage(row, p) < 0. {
                    self.harm[j] += mass * w;
                }
            }
        }
    }
}

fn archive_stages(signal: [f64; 2], baseline: [f64; 2], early: &[PolicyPair], late: &[PolicyPair]) {
    let [before, after, full] = [32, 96, 128].map(|n| support_counts(signal, n));
    let mut rows = [[Segment::default(); 2]; 33];
    for i in 0..=100 {
        let p = i as f64 / 100.;
        let base = mix(baseline, p);
        let mut check = [0.; 129];
        for (k, branch) in rows.iter_mut().enumerate() {
            let mass = before[i][k] / 101.;
            branch[0].record(early[k], k == 17, p, mass, base);
            for j in 0..=96 {
                let joint = before[i][k] * after[i][j];
                check[k + j] += joint;
                branch[1].record(
                    late[k + j],
                    (64..=68).contains(&(k + j)),
                    p,
                    joint / 101.,
                    base,
                );
            }
        }
        assert!(check
            .iter()
            .zip(&full[i])
            .all(|(a, b)| (a - b).abs() < 1e-10));
    }
    let [short, long] = [0, 1].map(|j| rows.iter().map(|r| r[j].gain).sum::<f64>());
    assert!((short - 245.659156).abs() < 1e-5 && (long - 426.698350).abs() < 1e-5);
    compare_archive_costs(&rows);
    for fee in [168., 326.] {
        let mut net = -158.;
        let mut renew = 0.;
        let mut ids = vec![];
        let mut buy = [0.; 2];
        let mut harm = [0.; 2];
        for (k, [stop, read]) in rows.iter().enumerate() {
            assert!((stop.mass - read.mass).abs() < 1e-10);
            let chosen = if read.gain - stop.gain > stop.mass * fee {
                renew += stop.mass;
                ids.push(k);
                net -= stop.mass * fee;
                read
            } else {
                stop
            };
            net += chosen.gain;
            for j in 0..2 {
                buy[j] += chosen.buy[j];
                harm[j] += chosen.harm[j];
            }
        }
        assert!(net + 1e-8 >= short.max(long - fee) - 158.);
        let rates = [0, 1].map(|j| harm[j] / buy[j]);
        println!("STAGE17 fee={fee} renew={renew:.6} net={net:.6} rates={rates:.6?} ids={ids:?}");
    }
}

fn adaptive_archive() -> Program {
    let mut p = archive_program(128, 64, 68, true);
    let blocks = &mut p.functions[0].blocks;
    let plan = blocks.iter_mut().find(|x| x.id == "plan").unwrap();
    let ins = |id, op| Instruction { id, op };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    // Register 115 holds the sum after the fourth packed byte.
    let split = plan.instructions.iter().position(|x| x.id == 115).unwrap() + 1;
    let mut rest = plan.instructions.split_off(split);
    let mut long_table = plan.instructions.remove(0);
    let outcomes: Vec<u8> = (0..=128)
        .map(|k| 2 + u8::from((64..=68).contains(&k)))
        .collect();
    long_table.op = literal(&outcomes);
    rest.insert(0, long_table);
    let gate: Vec<u8> = (0..=32).map(|k| u8::from((15..=20).contains(&k))).collect();
    plan.instructions.extend([
        ins(20, literal(&gate)),
        ins(21, Op::ByteAt(20, 115)),
        ins(22, Op::EqU32(21, 11)),
    ]);
    plan.terminator = Terminator::Branch {
        condition: 22,
        if_true: "short".into(),
        true_args: vec![3, 115],
        if_false: "extend".into(),
        false_args: vec![2, 3, 16, 115],
    };
    let sum = Param {
        id: 115,
        ty: Type::U32,
    };
    blocks.push(Block {
        id: "extend".into(),
        params: vec![bytes(2), bytes(3), bytes(16), sum.clone()],
        instructions: rest,
        terminator: Terminator::Return { value: 19 },
    });
    // The only short-history purchase count (17) always enters extend.
    blocks.push(Block {
        id: "short".into(),
        params: vec![bytes(3), sum],
        instructions: vec![
            ins(12, Op::PackByte(115)),
            ins(13, literal(&[0])),
            ins(14, Op::Concat(12, 13)),
            ins(19, Op::Concat(3, 14)),
        ],
        terminator: Terminator::Return { value: 19 },
    });
    p.validate().unwrap();
    p
}

#[test]
fn sequence_adaptive() {
    let root = adaptive_archive();
    let vm = isolated(root.clone(), 8);
    let mut costs = [None; 2];
    for k in 0..=32 {
        for j in 0..=96 {
            let mut tape = vec![0u8; 16];
            for b in (0..k).chain(32..32 + j) {
                tape[b / 8] |= 1 << (b % 8);
            }
            let read = (15..=20).contains(&k);
            let expected = if read {
                [(k + j) as u8, 2 + u8::from((64..=68).contains(&(k + j)))]
            } else {
                [k as u8, 0]
            };
            let mut input = vec![0];
            input.extend_from_slice(&tape);
            let (Value::Bytes(out), _) =
                ocee_organism_vm::run_isolated(&vm, input, 100000).unwrap()
            else {
                panic!("adaptive")
            };
            assert_eq!(&out[4..], expected);
            if [(14, 96), (15, 48), (17, 47), (17, 51), (20, 49), (21, 0)].contains(&(k, j)) {
                let fee = if j % 2 == 0 { 8 } else { 120 };
                let orders = orders(4);
                let raw = paid_batch(Policy::Calibrate, 64, fee, &orders, 120);
                let (batch, out) = execute_batch(
                    Policy::Calibrate,
                    64,
                    fee,
                    &orders,
                    120,
                    root.clone(),
                    Some(&tape),
                );
                assert_eq!(out, expected);
                assert_eq!(batch.path, raw.path);
                assert_eq!(batch.costs, raw.costs);
                let cost = batch.total() as i64 - raw.total() as i64;
                println!("BRANCH k={k} j={j} read={read} cost={cost}");
                assert_eq!(*costs[usize::from(read)].get_or_insert(cost), cost);
            }
        }
    }
    println!("ADAPTIVE costs={:?}", costs.map(Option::unwrap));
}

#[test]
fn sequence_split() {
    check_split(false);
    check_split(true);
}

const REPRICED: [usize; 3] = [16, 18, 19];

fn check_split(repriced: bool) {
    let gate: Vec<u8> = (0..=32)
        .map(|k| match k {
            _ if repriced && REPRICED.contains(&k) => 2,
            16 | 18 => 2,
            17 => 1,
            _ => 0,
        })
        .collect();
    let final_gate: Vec<u8> = (0..=128)
        .map(|k| u8::from((64..=68).contains(&k)))
        .collect();
    let programs = [
        archive_reader(32, true, false, &gate),
        archive_reader(96, true, true, &final_gate),
    ];
    let vm = programs.each_ref().map(|p| isolated(p.clone(), 8));
    let mut costs = [None; 2];
    let mut run = |part: usize, input: &[u8], fee: Option<u64>| {
        let mut bytes = vec![0];
        bytes.extend_from_slice(input);
        let (Value::Bytes(out), _) =
            ocee_organism_vm::run_isolated(&vm[part], bytes, 100000).unwrap()
        else {
            panic!("archive")
        };
        let expected = out[4..].to_vec();
        if let Some(f) = fee {
            let orders = orders(4);
            let raw = paid_batch(Policy::Calibrate, 64, f, &orders, 120);
            let (batch, received) = execute_batch(
                Policy::Calibrate,
                64,
                f,
                &orders,
                120,
                programs[part].clone(),
                Some(input),
            );
            assert_eq!(received, expected);
            assert_eq!(batch.path, raw.path);
            assert_eq!(batch.costs, raw.costs);
            let cost = batch.total() as i64 - raw.total() as i64;
            assert_eq!(*costs[part].get_or_insert(cost), cost);
            return received;
        }
        expected
    };
    for k in 0..=32 {
        for j in 0..=96 {
            let mut tape = [0u8; 16];
            for b in (0..k).chain(32..32 + j) {
                tape[b / 8] |= 1 << (b % 8);
            }
            let cases: &[(usize, usize)] = if repriced {
                &[(19, 44), (19, 45), (19, 49), (19, 50), (20, 44)]
            } else {
                &[
                    (15, 96),
                    (16, 47),
                    (16, 48),
                    (17, 0),
                    (17, 96),
                    (18, 50),
                    (18, 51),
                    (19, 0),
                ]
            };
            let fee = cases
                .iter()
                .position(|&pair| pair == (k, j))
                .map(|i| [8, 120][i % 2]);
            let first = run(0, &tape[..4], fee);
            assert_eq!(first, [k as u8, gate[k]]);
            if first[1] == 2 {
                let mut tail = vec![first[0]];
                tail.extend_from_slice(&tape[4..]);
                assert_eq!(run(1, &tail, fee), [(k + j) as u8, final_gate[k + j]]);
            }
        }
    }
    assert_eq!(costs, [Some(158), Some(279)]);
    println!(
        "SPLIT repriced={repriced} costs={:?}",
        costs.map(Option::unwrap)
    );
}

fn compare_archive_costs(rows: &[[Segment; 2]]) {
    let mut direct = [0.; 2];
    let mut frozen = 0.;
    for (name, setup, fee) in [
        ("short", 158., 0.),
        ("full", 326., 0.),
        ("single", 319., 58.),
        ("split", 158., 279.),
        ("repriced", 158., 279.),
    ] {
        let mut net = [-setup; 2];
        let mut renew = [0.; 2];
        let mut buy = [0.; 2];
        let mut harm = [0.; 2];
        let mut ids = vec![];
        for (k, [stop, read]) in rows.iter().enumerate() {
            let extend = match name {
                "short" => false,
                "full" => true,
                "single" => (15..=20).contains(&k),
                "split" => k == 16 || k == 18,
                "repriced" => read.gain - stop.gain > fee * stop.mass,
                _ => unreachable!(),
            };
            let s = if extend {
                ids.push(k);
                read
            } else {
                stop
            };
            for j in 0..2 {
                if extend {
                    renew[j] += s.weight[j];
                }
                net[j] += s.value[j];
                buy[j] += s.buy[j];
                harm[j] += s.harm[j];
            }
        }
        let rates = [0, 1].map(|j| harm[j] / buy[j]);
        for j in 0..2 {
            net[j] -= fee * renew[j];
        }
        let mean = (net[0] + net[1]) / 2.;
        if name == "full" {
            direct = net;
        }
        if name == "split" {
            frozen = mean;
            let limit = [0, 1].map(|j| (net[j] - direct[j]) / renew[j]);
            let average = (net[0] + net[1] - direct[0] - direct[1]) / (renew[0] + renew[1]);
            println!("ROUTE limits={limit:.6?} average={average:.6}");
        }
        if name == "repriced" {
            assert_eq!(ids, REPRICED);
            println!(
                "BREAK17 cost={}",
                (2. * mean - direct[0] - direct[1]) / (renew[0] + renew[1])
            );
            assert!(mean + 1e-8 >= frozen);
        }
        println!("COST17 name={name} mean={mean:.6} ends={net:.6?} renew={renew:.6?} harm={rates:.6?} ids={ids:?}");
    }
}

#[path = "b39_archiving.rs"]
mod archiving;
