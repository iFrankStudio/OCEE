use super::*;

const RATES: [f64; 2] = [0.60, 0.95];
const SWITCH: [f64; 8] = [0., 0.001, 0.005, 0.01, 0.02, 0.05, 0.10, 0.50];

fn change([lo, hi]: [f64; 2], h: f64) -> [f64; 2] {
    [lo * (1. - h) + hi * h, hi * (1. - h) + lo * h]
}

// The old policy selects the action. Only the evaluator knows its true payoff.
fn realized(options: &[OptionPay], blind: f64, accuracy: f64) -> [f64; 2] {
    let plans = after_forecast(options, accuracy);
    let gains = plans.map(|(_, n, cut)| {
        if n == 0 {
            return [0.; 2];
        }
        options.iter().find(|x| (x.0, x.1) == (n, cut)).unwrap().2
    });
    RATES.map(|p| {
        let correct = gains[0][0] + gains[1][1];
        let wrong = gains[0][1] + gains[1][0];
        (p * correct + (1. - p) * wrong) / 2. - IMPORT - blind
    })
}

pub(super) fn legacy(
    options: &[OptionPay],
    blind: f64,
    beliefs: &[Vec<(f64, f64)>],
    policy: &[Vec<bool>],
    fee: f64,
    expected: f64,
) {
    let rewards: Vec<Vec<_>> = beliefs
        .iter()
        .map(|row| {
            row.iter()
                .map(|&(p, _)| realized(options, blind, p))
                .collect()
        })
        .collect();
    experiment(options, blind, fee, expected);
    if fee == SHARED_UPDATE {
        price_native(options, blind);
    }
    for h in SWITCH {
        let mut active = vec![[0.5, 0.5]];
        let (mut net, mut checks, mut frozen) = (0., 0., 0.);
        for (n, actions) in policy.iter().rev().enumerate() {
            let mut next = vec![[0.; 2]; n + 2];
            for (k, &learn) in actions.iter().enumerate() {
                let mut mass = active[k];
                let reward = rewards[n][k];
                if learn {
                    for j in 0..2 {
                        net += mass[j] * (reward[j] - fee);
                        checks += mass[j];
                        next[k][j] += mass[j] * (1. - RATES[j]);
                        next[k + 1][j] += mass[j] * RATES[j];
                    }
                } else if beliefs[n][k].1 + fee > 0. {
                    for _ in n..policy.len() {
                        let gain = mass[0] * reward[0] + mass[1] * reward[1];
                        frozen += gain;
                        net += gain;
                        mass = change(mass, h);
                    }
                }
            }
            active = next.into_iter().map(|m| change(m, h)).collect();
        }
        if h == 0. {
            assert!((net - expected).abs() < 1e-7);
        }
        println!("OLD20 fee={fee} h={h} net={net:.5} checks={checks:.4} frozen={frozen:.5}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action20 {
    Wait,
    Buy,
    Verify,
}

struct Model {
    reward: Vec<[f64; 2]>,
}
impl Model {
    fn new(options: &[OptionPay], blind: f64, size: usize) -> Self {
        let reward = (0..=size)
            .map(|i| realized(options, blind, accuracy(i as f64 / size as f64)))
            .collect();
        Self { reward }
    }
    fn size(&self) -> usize {
        self.reward.len() - 1
    }
}

fn accuracy(q: f64) -> f64 {
    RATES[0] * (1. - q) + RATES[1] * q
}
fn predict(q: f64, h: f64) -> f64 {
    h + (1. - 2. * h) * q
}
fn steps(q: f64, h: f64) -> [f64; 3] {
    let p = accuracy(q);
    [q, q * (1. - RATES[1]) / (1. - p), q * RATES[1] / p].map(|v| predict(v, h).clamp(0., 1.))
}
fn interpolate(values: &[f64], q: f64) -> f64 {
    let x = q * (values.len() - 1) as f64;
    let l = x.floor() as usize;
    values[l] + (x - l as f64) * (values[x.ceil() as usize] - values[l])
}

struct Policy20 {
    actions: Vec<Vec<Action20>>,
    upper: f64,
    h: f64,
    fee: f64,
}

fn solve20(model: &Model, h: f64, fee: f64, rounds: usize) -> Policy20 {
    use Action20::*;
    let size = model.size();
    let mut value = vec![0.; size + 1];
    let mut actions = vec![];
    for _ in 0..rounds {
        let mut next = vec![];
        let mut row = vec![];
        for (i, &[lo, hi]) in model.reward.iter().enumerate() {
            let q = i as f64 / size as f64;
            let p = accuracy(q);
            let net = (1. - q) * lo + q * hi;
            let [idle, wrong, right] = steps(q, h).map(|x| interpolate(&value, x));
            let paid = net - fee + (1. - p) * wrong + p * right;
            let passive = net.max(0.) + idle;
            row.push(if paid > passive {
                Verify
            } else if net > 0. {
                Buy
            } else {
                Wait
            });
            next.push(paid.max(passive));
        }
        actions.push(row);
        value = next;
    }
    Policy20 {
        actions,
        upper: value[size / 2],
        h,
        fee,
    }
}

#[derive(Default, Debug)]
struct Score {
    net: f64,
    buys: f64,
    checks: f64,
    restart: f64,
}

fn replay(model: &Model, policy: &Policy20, actual: f64) -> Score {
    use Action20::*;
    let size = model.size();
    // Phase 0: never verified, 1: just verified, 2: paused after verifying.
    let mut mass = vec![[[0.; 2]; 3]; size + 1];
    mass[size / 2][0] = [0.5, 0.5];
    let mut score = Score::default();
    for row in policy.actions.iter().rev() {
        let mut future = vec![[[0.; 2]; 3]; size + 1];
        let mut total = 0.;
        for (i, states) in mass.iter().enumerate() {
            let action = row[i];
            let to =
                steps(i as f64 / size as f64, policy.h).map(|v| (v * size as f64).round() as usize);
            for (phase, pair) in states.iter().enumerate() {
                for (j, &w) in pair.iter().enumerate() {
                    if w == 0. {
                        continue;
                    }
                    total += w;
                    if action != Wait {
                        score.net += w * model.reward[i][j];
                        score.buys += w;
                    }
                    let mut send = |index: usize, mode: usize, prob: f64| {
                        future[index][mode][j] += w * prob * (1. - actual);
                        future[index][mode][1 - j] += w * prob * actual;
                    };
                    if action == Verify {
                        score.net -= w * policy.fee;
                        score.checks += w;
                        if phase == 2 {
                            score.restart += w;
                        }
                        send(to[1], 1, 1. - RATES[j]);
                        send(to[2], 1, RATES[j]);
                    } else {
                        send(to[0], if phase == 0 { 0 } else { 2 }, 1.);
                    }
                }
            }
        }
        assert!((total - 1.).abs() < 1e-8);
        mass = future;
    }
    score
}

fn experiment(options: &[OptionPay], blind: f64, fee: f64, expected: f64) {
    for size in [256, 2048] {
        let model = Model::new(options, blind, size);
        if size == 2048 {
            hidden(&model, fee);
            if fee == SHARED_UPDATE {
                sample_rates(&model);
            }
        }
        for h in SWITCH {
            let policy = solve20(&model, h, fee, 64);
            let score = replay(&model, &policy, h);
            if size == 2048 {
                compare(&model, &policy, &score);
            }
            assert!(score.net <= policy.upper + 1e-7);
            if h == 0. {
                assert!(expected <= policy.upper + 1e-7 && score.net <= expected + 1e-7);
            }
            println!("LIVE20 size={size} fee={fee} h={h} upper={:.5} net={:.5} buy={:.4} checks={:.4} restart={:.4}",policy.upper,score.net,score.buys,score.checks,score.restart);
        }
    }
}

// After the first pause this control can still change its order every round.
fn compare(model: &Model, policy: &Policy20, score: &Score) {
    let size = model.size();
    let (fee, h) = (policy.fee, policy.h);
    let mut active = vec![0.; size + 1];
    let mut closed = active.clone();
    for _ in &policy.actions {
        let mut a = vec![];
        let mut c = vec![];
        for (i, &[lo, hi]) in model.reward.iter().enumerate() {
            let q = i as f64 / size as f64;
            let p = accuracy(q);
            let net = (1. - q) * lo + q * hi;
            let [idle, wrong, right] = steps(q, h);
            let stop = net.max(0.) + interpolate(&closed, idle);
            let verify = net - fee
                + (1. - p) * interpolate(&active, wrong)
                + p * interpolate(&active, right);
            a.push(stop.max(verify));
            c.push(stop);
        }
        active = a;
        closed = c;
    }
    let bound = active[size / 2];
    assert!(bound <= policy.upper + 1e-8);
    assert!(!policy.actions[0].contains(&Action20::Verify));
    println!(
        "RIGHT20 fee={fee} h={h} bound={bound:.5} minimum={:.5}",
        (score.net - bound).max(0.)
    );
    if (fee == 24. && h == 0.02) || (fee == 71. && h == 0.005) {
        for t in [64, 32, 8, 1] {
            let row = &policy.actions[t - 1];
            let starts: Vec<_> = row
                .iter()
                .enumerate()
                .filter(|(i, a)| *i == 0 || row[*i - 1] != **a)
                .map(|(i, a)| (i, a))
                .collect();
            println!("BAND20 fee={fee} h={h} remaining={t} starts={starts:?}");
        }
        let mut i = size / 2;
        let mut checks = vec![];
        for (t, row) in policy.actions.iter().rev().enumerate() {
            let verify = row[i] == Action20::Verify;
            if verify {
                checks.push((t + 1, i));
            }
            let q = steps(i as f64 / size as f64, h)[if verify { 2 } else { 0 }];
            i = (q * size as f64).round() as usize;
        }
        println!("TRACE20 fee={fee} h={h} right={checks:?}");
    }
}

const HAZARDS: [f64; 2] = [0.005, 0.02];

fn hidden(model: &Model, fee: f64) {
    let mut oracle = 0.;
    let mut best = 0_f64;
    for assumed in [HAZARDS[0], (HAZARDS[0] + HAZARDS[1]) / 2., HAZARDS[1]] {
        let policy = solve20(model, assumed, fee, 64);
        if HAZARDS.contains(&assumed) {
            oracle += policy.upper / 2.;
        }
        let nets = HAZARDS.map(|h| replay(model, &policy, h).net);
        let average = (nets[0] + nets[1]) / 2.;
        best = best.max(average);
        println!("MISS20 fee={fee} assumed={assumed} ends={nets:.5?} average={average:.5}");
    }
    assert!(oracle + 1e-7 >= best);
    println!(
        "HEAD20 fee={fee} upper={oracle:.5} best={best:.5} room={:.5}",
        oracle - best
    );
}

fn draw(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Default, Clone, Copy)]
struct Moments {
    sum: f64,
    squares: f64,
}
impl Moments {
    fn add(&mut self, x: f64) {
        self.sum += x;
        self.squares += x * x;
    }
    fn stats(self, n: f64) -> (f64, f64) {
        let mean = self.sum / n;
        (
            mean,
            ((self.squares / n - mean * mean).max(0.) / (n - 1.)).sqrt(),
        )
    }
}

#[derive(Clone, Copy)]
enum Filter {
    Mean,
    Equal,
    Evidence,
    Adaptive,
}

fn trajectory(
    model: &Model,
    policies: &[Policy20],
    mode: Filter,
    h: f64,
    tape: &[f64],
    mut fast: f64,
) -> [f64; 3] {
    let (mut q, mut truth) = ([0.5; 2], 0.5);
    let (mut net, mut count) = (0., 0.);
    let scale = model.size() as f64;
    for (t, &u) in tape.iter().enumerate() {
        let i = (((1. - fast) * q[0] + fast * q[1]) * scale).round() as usize;
        let index = if matches!(mode, Filter::Adaptive) {
            (fast * 8.).round() as usize
        } else {
            4
        };
        let policy = &policies[index];
        let action = policy.actions[tape.len() - 1 - t][i];
        if action != Action20::Wait {
            let [a, b] = model.reward[i];
            net += (1. - truth) * a + truth * b;
        }
        let mut event = 0;
        if action == Action20::Verify {
            net -= policy.fee;
            count += 1.;
            let correct = u < accuracy(truth);
            event = if correct { 2 } else { 1 };
            if matches!(mode, Filter::Evidence | Filter::Adaptive) {
                let likelihood = q.map(|x| {
                    if correct {
                        accuracy(x)
                    } else {
                        1. - accuracy(x)
                    }
                });
                fast = fast * likelihood[1] / ((1. - fast) * likelihood[0] + fast * likelihood[1]);
            }
        }
        // Truth is only used to integrate payoffs and sample the paid observation.
        truth = steps(truth, h)[event];
        if matches!(mode, Filter::Mean) {
            q = [(steps(q[0], policy.h)[event] * scale).round() / scale; 2];
        } else {
            q = [
                steps(q[0], HAZARDS[0])[event],
                steps(q[1], HAZARDS[1])[event],
            ];
        }
    }
    [net, count, fast]
}

fn sample_rates(model: &Model) {
    let policies: Vec<_> = (0..=8)
        .map(|i| {
            solve20(
                model,
                HAZARDS[0] + (HAZARDS[1] - HAZARDS[0]) * i as f64 / 8.,
                SHARED_UPDATE,
                64,
            )
        })
        .collect();
    contracts(model, &policies);
    let mut seed = 20261214;
    let n = 32768;
    for h in HAZARDS {
        let mut totals = [[Moments::default(); 4]; 4];
        for _ in 0..n {
            let tape: [f64; 64] = std::array::from_fn(|_| draw(&mut seed));
            let mut reference = 0.;
            for (index, mode) in [
                Filter::Mean,
                Filter::Equal,
                Filter::Evidence,
                Filter::Adaptive,
            ]
            .into_iter()
            .enumerate()
            {
                let [net, count, fast] = trajectory(model, &policies, mode, h, &tape, 0.5);
                if index == 0 {
                    reference = net;
                }
                for (m, x) in totals[index]
                    .iter_mut()
                    .zip([net, net - reference, count, fast])
                {
                    m.add(x);
                }
            }
        }
        let exact = replay(model, &policies[4], h).net;
        for (i, row) in totals.into_iter().enumerate() {
            let [(net, se), (diff, paired), (checks, _), (weight, _)] =
                row.map(|m| m.stats(n as f64));
            if i == 0 {
                assert!((net - exact).abs() <= 5. * se);
            }
            println!("FILTER20 h={h} i={i} net={net:.4} se={se:.4} diff={diff:.4} paired={paired:.4} checks={checks:.4} fast={weight:.5}");
        }
    }
}

fn contracts(model: &Model, policies: &[Policy20]) {
    let mut seed = 20261215;
    let n = 4096;
    for (j, h) in HAZARDS.into_iter().enumerate() {
        let mut stats = [[Moments::default(); 4]; 32];
        for _ in 0..n {
            let (mut fast, mut vs_mean, mut vs_reset) = (0.5, 0., 0.);
            for (i, row) in stats.iter_mut().enumerate() {
                let tape: [f64; 64] = std::array::from_fn(|_| draw(&mut seed));
                let mean = trajectory(model, policies, Filter::Mean, h, &tape, 0.5)[0];
                let reset = trajectory(model, policies, Filter::Adaptive, h, &tape, 0.5)[0];
                let [net, _, weight] =
                    trajectory(model, policies, Filter::Adaptive, h, &tape, fast);
                if i == 0 {
                    assert_eq!(net, reset);
                }
                fast = weight;
                vs_mean += net - mean;
                vs_reset += net - reset;
                let t = (i + 1) as f64;
                for (m, x) in
                    row.iter_mut()
                        .zip([fast, (fast - j as f64).powi(2), vs_mean / t, vs_reset / t])
                {
                    m.add(x);
                }
            }
        }
        for t in [1, 4, 8, 16, 32] {
            let [(fast, _), (brier, _), mean, reset] = stats[t - 1].map(|m| m.stats(n as f64));
            println!("CHAIN20 h={h} t={t} fast={fast:.5} brier={brier:.5} mean={mean:.4?} reset={reset:.4?}");
        }
    }
}

// The forecast alone is available at purchase. Settlement receives the outcome
// only when the previous state requested verification.
fn settlement(table: &[u8]) -> Program {
    let mut root = feedback(false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    plan.instructions.pop();
    plan.instructions.extend([
        ins(20, Op::ConstU32(3)),
        ins(21, Op::ByteAt(2, 20)),
        ins(22, Op::Add(21, 14)),
        ins(23, literal(table)),
        ins(24, Op::ByteAt(23, 22)),
        ins(25, Op::PackByte(24)),
        ins(26, Op::Concat(15, 25)),
        ins(19, Op::Concat(3, 26)),
    ]);
    root.validate().unwrap();
    root
}

fn unverified() -> Program {
    let mut root = arithmetic(false);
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
        ins(22, Op::Sub(21, 20)),
        ins(23, Op::PackByte(22)),
        ins(24, Op::Concat(18, 23)),
        ins(19, Op::Concat(3, 24)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn history_recheck() {
    let table = [0, 0, 4, 0, 6, 0, 8, 0, 14, 4];
    let settle = settlement(&table);
    let skip = unverified();
    let vm = isolated(settle.clone(), 120);
    let passive = isolated(skip.clone(), 120);
    for f in [0, 1] {
        for s in [2, 4, 6, 8] {
            for actual in [0, 1] {
                let wrong = f ^ actual;
                assert_eq!(
                    isolated_bytes(&vm, &[f, actual, s]),
                    [wrong, table[(s + wrong) as usize]]
                );
            }
        }
        for s in [10, 12, 14] {
            assert_eq!(isolated_bytes(&passive, &[f, s]), [1 - f, s - 2]);
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut state = 2;
    for (t, expected) in [4, 6, 8, 14, 12, 10, 8, 4, 0].into_iter().enumerate() {
        let f = (t % 2) as u8;
        if state > 8 {
            let (out, price) = native(&raw, skip.clone(), 120, &[f, state]);
            assert_eq!(out, [1 - f, expected]);
            state = out[1];
            println!("ROUTE20 t={t} state={state} passive={price}");
        } else {
            assert_ne!(state, 0);
            let (order, import) = native(&raw, arithmetic(false), 120, &[f]);
            assert_eq!(order, [1 - f]);
            let actual = if t < 4 { f } else { 1 - f };
            let (old, base) = native(&raw, feedback(false), 120, &[f, actual]);
            let (out, paid) = native(&raw, settle.clone(), 120, &[f, actual, state]);
            assert_eq!(out, [old[0], expected]);
            state = out[1];
            println!(
                "ROUTE20 t={t} state={state} import={import} base={base} paid={paid} extra={}",
                paid - base
            );
        }
    }
    assert_eq!(state, 0);
}

#[derive(Clone, Copy, Debug)]
enum Pause {
    Fixed(usize),
    Permanent,
    Direction,
    FreePair,
}
#[derive(Clone, Copy, Debug)]
struct Route {
    start: usize,
    pause: Pause,
    fallback: usize,
}

impl Route {
    // Indices are half the VM byte. For permanent use state 5 is absorbing.
    fn visits(self, h: f64) -> Vec<[f64; 2]> {
        let len = 5 + match self.pause {
            Pause::Fixed(n) => n,
            Pause::FreePair => 2,
            _ => 1,
        };
        let mut total = vec![[0.; 2]; len];
        let mut mass = total.clone();
        mass[self.start] = [0.5, 0.5];
        for _ in 0..64 {
            let mut next = vec![[0.; 2]; len];
            for i in 0..len {
                for j in 0..2 {
                    let w = mass[i][j];
                    total[i][j] += w;
                    if i == 5 && matches!(self.pause, Pause::Direction) {
                        next[4][j] += w / 2.;
                        next[5][j] += w / 2.;
                    } else if i == 0 || i > 4 {
                        let to = if i == 0 || matches!(self.pause, Pause::Permanent) {
                            i
                        } else {
                            i - 1
                        };
                        next[to][j] += w;
                    } else {
                        let success = if i == 4 { len - 1 } else { i + 1 };
                        let failure = if i == 4 { self.fallback } else { 0 };
                        next[success][j] += w * RATES[j];
                        next[failure][j] += w * (1. - RATES[j]);
                    }
                }
            }
            mass = next.into_iter().map(|pair| change(pair, h)).collect();
        }
        assert!((total.iter().flatten().sum::<f64>() - 64.).abs() < 1e-7);
        total
    }

    fn evaluate(self, options: &[OptionPay], blind: f64) -> [[f64; 2]; 2] {
        let visits = HAZARDS.map(|h| self.visits(h));
        let mut nets = [[0.; 2]; 2];
        for i in 1..visits[0].len() {
            let good = visits[0][i][1] + visits[1][i][1];
            let mass = good + visits[0][i][0] + visits[1][i][0];
            if mass == 0. {
                continue;
            }
            let reward = realized(options, blind, accuracy(good / mass));
            for (tariff, verify) in [25., 72.].into_iter().enumerate() {
                let extra = if i <= 4 {
                    verify
                } else if matches!(self.pause, Pause::Fixed(_)) {
                    16.
                } else {
                    0.
                };
                for j in 0..2 {
                    for r in 0..2 {
                        nets[tariff][j] += visits[j][i][r] * (reward[r] - extra);
                    }
                }
            }
        }
        nets
    }
}

fn price_native(options: &[OptionPay], blind: f64) {
    direction(options, blind);
    split_route(options, blind);
    robustness(options, blind);
    let original = Route {
        start: 1,
        pause: Pause::Fixed(3),
        fallback: 2,
    };
    println!("RAW20 ends={:.4?}", original.evaluate(options, blind));
    let mut best = [[(f64::NEG_INFINITY, original, [0.; 2]); 2]; 2];
    for start in 1..=4 {
        for fallback in 0..=3 {
            for pause in (0..=32).map(Pause::Fixed).chain([Pause::Permanent]) {
                let route = Route {
                    start,
                    pause,
                    fallback,
                };
                for (tariff, ends) in route.evaluate(options, blind).into_iter().enumerate() {
                    let mean = (ends[0] + ends[1]) / 2.;
                    let record = &mut best[tariff][usize::from(matches!(pause, Pause::Permanent))];
                    if mean > record.0 {
                        *record = (mean, route, ends);
                    }
                }
            }
        }
    }
    for (j, plans) in best.iter().enumerate() {
        for (mean, route, ends) in plans {
            println!(
                "NATIVE20 tariff={j} mean={mean:.5} route={route:?} ends={ends:.4?} chosen={:.5}",
                mean.max(0.)
            );
        }
    }
}

fn direction(options: &[OptionPay], blind: f64) {
    for pause in [Pause::Fixed(2), Pause::FreePair, Pause::Direction] {
        let mut best = [(f64::NEG_INFINITY, 0, 0, [0.; 2]); 2];
        for start in 1..=4 {
            for fallback in 0..=3 {
                let route = Route {
                    start,
                    pause,
                    fallback,
                };
                for (rec, ends) in best.iter_mut().zip(route.evaluate(options, blind)) {
                    let mean = (ends[0] + ends[1]) / 2.;
                    if mean > rec.0 {
                        *rec = (mean, start, fallback, ends);
                    }
                }
            }
        }
        println!("EVENT20 pause={pause:?} best={best:.5?}");
    }
}

#[test]
fn history_recheck_event() {
    // 0 is a recheck, 1 a purchase without verification, 10 exits.
    let settle = settlement(&[1, 10, 4, 10, 6, 10, 8, 10, 1, 10]);
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut state = 2;
    for (t, expected) in [4, 6, 8, 1, 1, 0, 1, 0, 10].into_iter().enumerate() {
        let f = u8::from(matches!(t, 1 | 3 | 5 | 7));
        let (out, price) = native(&raw, arithmetic(false), 120, &[f]);
        assert_eq!(price, 41);
        assert_eq!(out, [1 - f]);
        state = match state {
            1 => out[0],
            0 | 2 | 4 | 6 | 8 => {
                let actual = if t == 8 { 1 - f } else { f };
                let (result, paid) = native(&raw, settle.clone(), 120, &[f, actual, state]);
                assert_eq!(paid, 72);
                assert_eq!(result[0], f ^ actual);
                result[1]
            }
            _ => panic!("unexpected purchase after exit"),
        };
        assert_eq!(state, expected);
        println!("BIT20 t={t} state={state}");
    }
}

fn event_table(entry_error: u8, recheck_error: u8) -> [u8; 10] {
    [1, recheck_error, 4, 10, 6, 10, 8, 10, 1, entry_error]
}

// Use the exact bytecodes seen by the host. State 10 is absorbing.
fn event_outcome(table: &[u8; 10], start: usize, h: f64, rounds: usize) -> ([[f64; 2]; 11], f64) {
    let (total, terminal) = event_distribution(table, start, h, rounds);
    (total, terminal[10].iter().sum())
}
type EventMass = [[f64; 2]; 11];
fn event_distribution(
    table: &[u8; 10],
    start: usize,
    h: f64,
    rounds: usize,
) -> (EventMass, EventMass) {
    let mut mass = [[0.; 2]; 11];
    mass[start] = [0.5, 0.5];
    let mut total = [[0.; 2]; 11];
    for _ in 0..rounds {
        let mut next = [[0.; 2]; 11];
        for i in [0, 1, 2, 4, 6, 8, 10] {
            for (j, p) in RATES.into_iter().enumerate() {
                let w = mass[i][j];
                total[i][j] += w;
                match i {
                    10 => next[10][j] += w,
                    1 => {
                        next[0][j] += w * 0.5;
                        next[1][j] += w * 0.5;
                    }
                    _ => {
                        next[table[i] as usize][j] += w * p;
                        next[table[i + 1] as usize][j] += w * (1. - p);
                    }
                }
            }
        }
        mass = next.map(|m| change(m, h));
    }
    assert!((total.iter().flatten().sum::<f64>() - rounds as f64).abs() < 1e-7);
    (total, mass)
}
fn split_route(options: &[OptionPay], blind: f64) {
    let mut best = [f64::NEG_INFINITY; 2];
    let mut records = [String::new(), String::new()];
    for start in [2, 4, 6, 8] {
        for entry in [10, 2, 4, 6] {
            for retry in [10, 2, 4, 6] {
                let table = event_table(entry, retry);
                let counts = HAZARDS.map(|h| event_outcome(&table, start, h, 64).0);
                for fast in [0., 0.25, 0.5, 0.75, 1.] {
                    let mut nets = [0.; 2];
                    let mut plan = vec![];
                    for i in [0, 1, 2, 4, 6, 8] {
                        let [a, b] =
                            [0, 1].map(|r| counts[0][i][r] * (1. - fast) + counts[1][i][r] * fast);
                        if a + b == 0. {
                            continue;
                        }
                        let p = accuracy(b / (a + b));
                        let actions = after_forecast(options, p);
                        assert_eq!(actions[1].1, 0);
                        plan.push((i, actions[0].1, actions[0].2));
                        let reward = realized(options, blind, p);
                        for j in 0..2 {
                            for r in 0..2 {
                                nets[j] +=
                                    counts[j][i][r] * (reward[r] - if i == 1 { 0. } else { 25. });
                            }
                        }
                    }
                    for (id, score) in [(nets[0] + nets[1]) / 2., nets[0].min(nets[1])]
                        .into_iter()
                        .enumerate()
                    {
                        if score > best[id] {
                            best[id] = score;
                            records[id]=format!("start={start} entry={entry} retry={retry} fast={fast} nets={nets:.5?} plan={plan:?}");
                        }
                    }
                }
            }
        }
    }
    for i in 0..2 {
        println!("SPLIT20 objective={i} value={:.5} {}", best[i], records[i]);
    }
}

#[test]
fn history_recheck_relearn() {
    let root = settlement(&event_table(2, 2));
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut state = 0;
    for (i, expected) in [2, 4, 6, 8, 1].into_iter().enumerate() {
        let f = (i % 2) as u8;
        let (order, price) = native(&raw, arithmetic(false), 120, &[f]);
        assert_eq!((order, price), (vec![1 - f], 41));
        let actual = if i == 0 { 1 - f } else { f };
        let (result, paid) = native(&raw, root.clone(), 120, &[f, actual, state]);
        assert_eq!(paid, 72);
        assert_eq!(result, [f ^ actual, expected]);
        state = result[1];
    }
}

fn robustness(options: &[OptionPay], blind: f64) {
    // The long-forecast branch always skips. No refitting at a new hazard.
    let rewards = [10, 11].map(|cut| {
        let [short, long] = options.iter().find(|o| o.0 == 128 && o.1 == cut).unwrap().2;
        RATES.map(|p| (p * short + (1. - p) * long) / 2. - IMPORT - blind)
    });
    terminal_learning(rewards);
    for retry in [2, 10] {
        let table = event_table(10, retry);
        for rounds in [16, 32, 64, 128, 256] {
            let mut floor = f64::INFINITY;
            let mut last = None;
            let mut loss = None;
            for bp in 0..=500 {
                let counts = event_outcome(&table, 2, bp as f64 / 10000., rounds).0;
                let (mut net, mut buys, mut checks) = (0., 0., 0.);
                for i in [0, 1, 2, 4, 6, 8] {
                    let reward = rewards[usize::from(i == 2 || i == 4)];
                    for (j, w) in counts[i].into_iter().enumerate() {
                        buys += w;
                        net += w * reward[j];
                        if i != 1 {
                            checks += w;
                        }
                    }
                }
                net -= 25. * checks;
                if net > 0. {
                    last = Some(bp);
                } else {
                    loss.get_or_insert(bp);
                }
                if (50..=200).contains(&bp) {
                    floor = floor.min(net);
                }
                if matches!(bp, 50 | 200) {
                    println!("BUDGET20 retry={retry} rounds={rounds} bp={bp} net={net:.5} buys={buys:.4} checks={checks:.4} slack={:.4} independent={:.4}",net/checks,net-47.*checks);
                }
            }
            println!("RANGE20 retry={retry} rounds={rounds} floor={floor:.5} last={last:?} loss={loss:?}");
        }
    }
}

#[test]
fn history_recheck_selected() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let root = settlement(&event_table(10, 2));
    for (state, expected) in [(8, 10), (0, 2)] {
        let (out, cost) = native(&raw, root.clone(), 120, &[0, 1, state]);
        assert_eq!((out, cost), (vec![1, expected], 72));
    }
    // Same archive, different decisions from the two selected cutoffs.
    let tape: Vec<u8> = (0..128)
        .flat_map(|i| [0, if i < 11 { 8 } else { 7 }])
        .collect();
    for cut in [10, 11] {
        let (out, cost) = native(&raw, decision(128, cut, 4), 120, &tape);
        assert_eq!((out, cost), (vec![u8::from(cut == 11)], 1310));
    }
}

#[derive(Clone, Copy)]
struct Contract {
    net: [f64; 2],
    exit: [f64; 2],
}
impl Contract {
    fn posterior(self, q: f64) -> [(f64, f64); 2] {
        [false, true].map(|observed| {
            let [a, b] = self.exit.map(|p| if observed { p } else { 1. - p });
            let weight = (1. - q) * a + q * b;
            (weight, q * b / weight)
        })
    }
}

fn terminal_learning(rewards: [[f64; 2]; 2]) {
    let menus = [2, 10].map(|retry| {
        let mut c = Contract {
            exit: [0.; 2],
            net: [0.; 2],
        };
        for (j, h) in HAZARDS.into_iter().enumerate() {
            let (mass, exit) = event_outcome(&event_table(10, retry), 2, h, 64);
            c.exit[j] = exit;
            for i in [0, 1, 2, 4, 6, 8] {
                let reward = rewards[usize::from(i == 2 || i == 4)];
                for r in 0..2 {
                    c.net[j] += mass[i][r] * (reward[r] - if i == 1 { 0. } else { 25. });
                }
            }
        }
        println!("EXIT20 retry={retry} net={:.5?} exit={:.6?}", c.net, c.exit);
        c
    });
    changing_speed(menus);
    for cost in [0., 1., 5., 36., 80.] {
        transfer(menus, cost);
    }
}

fn transfer(menus: [Contract; 2], cost: f64) {
    let size = 4096;
    let fixed = menus.map(|c| (c.net[0] + c.net[1]) / 2.);
    let base = fixed[0].max(fixed[1]);
    let oracle = (0..2)
        .map(|j| menus[0].net[j].max(menus[1].net[j]) / 2.)
        .sum::<f64>();
    let mut value = vec![0.; size + 1];
    let mut policy = vec![];
    for t in 1..=64 {
        let mut row = vec![];
        let mut next = vec![];
        for i in 0..=size {
            let q = i as f64 / size as f64;
            let mut choice = (f64::NEG_INFINITY, 0, false);
            for (k, &c) in menus.iter().enumerate() {
                let net = (1. - q) * c.net[0] + q * c.net[1];
                let freeze = net * t as f64;
                if freeze > choice.0 {
                    choice = (freeze, k, false);
                }
                if t > 1 {
                    let learn = net - cost
                        + c.posterior(q)
                            .iter()
                            .map(|&(w, p)| w * interpolate(&value, p))
                            .sum::<f64>();
                    if learn > choice.0 + 1e-10 {
                        choice = (learn, k, true);
                    }
                }
            }
            next.push(choice.0);
            row.push((choice.1, choice.2));
        }
        policy.push(row);
        value = next;
        if !matches!(t, 1 | 4 | 8 | 16 | 32 | 64) {
            continue;
        }
        let mut mass = vec![[0.; 2]; size + 1];
        mass[size / 2] = [0.5, 0.5];
        let (mut actual, mut updates, mut done) = (0., 0., 0.);
        for (left, row) in policy.iter().enumerate().rev() {
            let mut future = vec![[0.; 2]; size + 1];
            for (i, pair) in mass.iter().enumerate() {
                if *pair == [0.; 2] {
                    continue;
                }
                let (k, learn) = row[i];
                let c = menus[k];
                let to = c
                    .posterior(i as f64 / size as f64)
                    .map(|(_, q)| (q * size as f64).round() as usize);
                for (j, &w) in pair.iter().enumerate() {
                    if learn {
                        actual += w * (c.net[j] - cost);
                        updates += w;
                        future[to[0]][j] += w * (1. - c.exit[j]);
                        future[to[1]][j] += w * c.exit[j];
                    } else {
                        actual += w * c.net[j] * (left + 1) as f64;
                        done += w;
                    }
                }
            }
            mass = future;
        }
        let upper = value[size / 2] / t as f64;
        let paid = actual / t as f64;
        assert!((done - 1.).abs() < 1e-8);
        assert!(paid <= upper + 1e-6 && upper <= oracle + 1e-6 && upper + 1e-6 >= base);
        println!(
            "TRANSFER20 cost={cost} t={t} extra={:.6} gap={:.6} updates={updates:.4}",
            paid - base,
            upper - paid
        );
    }
}

const EXIT_PROBS: [[f64; 2]; 2] = [[0.729791, 0.852681], [0.885619, 0.942667]];

fn revise(code: u8, exit: bool) -> u8 {
    let [slow, fast] = EXIT_PROBS[usize::from(code >= 48)].map(|p| if exit { p } else { 1. - p });
    let index = code as f64 / 2. + 8. * (fast / slow).ln();
    2 * index.round().clamp(0., 32.) as u8
}

fn end_program(learn: bool) -> Program {
    let mut root = arithmetic(false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ByteAt(2, 10)),
        ins(12, Op::ConstU32(10)),
        ins(13, Op::Div(11, 12)),
        ins(14, Op::PackByte(13)),
    ];
    if learn {
        let table: Vec<_> = (0..=32)
            .flat_map(|i| [revise(2 * i, false), revise(2 * i, true)])
            .collect();
        body.extend([
            ins(20, Op::ConstU32(2)),
            ins(21, Op::ByteAt(2, 20)),
            ins(22, Op::Add(21, 13)),
            ins(23, literal(&table)),
            ins(24, Op::ByteAt(23, 22)),
            ins(25, Op::PackByte(24)),
            ins(26, Op::Concat(14, 25)),
            ins(19, Op::Concat(3, 26)),
        ]);
    } else {
        body.push(ins(19, Op::Concat(3, 14)));
    }
    plan.instructions = body;
    root.validate().unwrap();
    root
}

#[test]
fn history_recheck_transfer() {
    let root = end_program(true);
    let vm = isolated(root.clone(), 120);
    for code in (0..=64).step_by(2) {
        for state in [0, 1, 2, 4, 6, 8, 10] {
            assert_eq!(
                isolated_bytes(&vm, &[state, code]),
                [u8::from(state == 10), revise(code, state == 10)]
            );
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let mut code = 32;
    for t in 1..=9 {
        let state = if t <= 8 { 10 } else { 1 };
        let (flag, base) = native(&raw, end_program(false), 120, &[state]);
        let (out, paid) = native(&raw, root.clone(), 120, &[state, code]);
        assert_eq!(out, [flag[0], revise(code, state == 10)]);
        code = out[1];
        assert_eq!(code >= 48, t == 8);
        println!(
            "END20 t={t} code={code} base={base} paid={paid} extra={}",
            paid - base
        );
    }
}

// A single decision after n complete contracts using the retry table.
fn bulk_rule(n: usize) -> (usize, f64) {
    let mut coefficient = 1.;
    let mut cut = n + 1;
    let mut gain = 0.;
    for k in 0..=n {
        let [slow, fast] = EXIT_PROBS[0]
            .map(|p| coefficient * p.powi(k as i32) * (1. - p).powi((n - k) as i32) / 2.);
        let delta = slow * (213.56798 - 291.07406) + fast * (24.83731 + 6.59937);
        if delta > 0. {
            cut = cut.min(k);
            gain += delta;
        } else {
            assert!(k < cut);
        }
        coefficient *= (n - k) as f64 / (k + 1) as f64;
    }
    (cut, gain)
}

fn bulk_reader(n: usize, cut: usize) -> Program {
    assert!(cut <= n && cut * 2 > n);
    // Reuse the history scan loop with a one-byte stride instead of pairs.
    let mut root = reader(n as u32);
    let blocks = &mut root.functions[0].blocks;
    let ins = |id, op| Instruction { id, op };
    let plan = blocks.iter_mut().find(|b| b.id == "plan").unwrap();
    plan.instructions[0] = ins(10, literal(&[0]));
    plan.instructions[1] = ins(11, Op::ConstU32(10));
    let body = blocks.iter_mut().find(|b| b.id == "pair").unwrap();
    body.instructions = vec![
        ins(20, Op::ByteAt(2, 13)),
        ins(21, Op::Div(20, 11)),
        ins(23, Op::Add(13, 12)),
        ins(27, Op::Add(14, 21)),
    ];
    let done = blocks.iter_mut().find(|b| b.id == "summary").unwrap();
    done.instructions = vec![
        ins(28, Op::ConstU32(cut as u32)),
        ins(29, Op::Div(14, 28)),
        ins(30, Op::PackByte(29)),
        ins(31, Op::Concat(3, 30)),
    ];
    root.validate().unwrap();
    root
}

#[test]
fn history_recheck_bulk() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for n in [8, 16, 24, 32, 48, 64] {
        let (cut, gain) = bulk_rule(n);
        let root = bulk_reader(n, cut);
        let vm = isolated(root.clone(), 120);
        let mut measured = None;
        for k in 0..=n {
            let tape: Vec<u8> = (0..n)
                .map(|i| {
                    if (i * 5) % n < k {
                        10
                    } else {
                        [0, 1, 2, 4, 6, 8][i % 6]
                    }
                })
                .collect();
            let expected = [u8::from(k >= cut)];
            assert_eq!(isolated_bytes(&vm, &tape), expected);
            if k == cut - 1 || k == cut {
                let (out, paid) = native(&raw, root.clone(), 120, &tape);
                assert_eq!(out, expected);
                assert_eq!(*measured.get_or_insert(paid), paid);
            }
        }
        let fee = measured.unwrap() as f64;
        let first = n + (fee / gain).floor() as usize + 1;
        let extra = |t: usize| (t - n) as f64 * gain - fee;
        assert!(extra(first - 1) <= 0. && extra(first) > 0.);
        println!("BULK20 n={n} cut={cut} gain={gain:.6} fee={fee} first={first} net64={:.5} net128={:.5} per_record={:.5}",extra(64),extra(128),extra(128)/n as f64);
    }
}

fn archive_end() -> Program {
    let mut root = end_program(false);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    plan.instructions.pop();
    // Drop the one-byte sampler prefix, preserving the newest state first.
    plan.instructions.extend([
        ins(20, Op::Len(2)),
        ins(21, Op::Sub(20, 10)),
        ins(22, Op::Slice(2, 10, 21)),
        ins(23, Op::Concat(14, 22)),
        ins(19, Op::Concat(3, 23)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn history_recheck_archive() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (flag, base) = native(&raw, end_program(false), 120, &[10]);
    assert_eq!(flag, [1]);
    let root = archive_end();
    let mut archive = vec![];
    let mut cost = 0;
    for n in 1..=32 {
        let state = if matches!(n, 6 | 12 | 18 | 24 | 32) {
            1
        } else {
            10
        };
        let mut input = vec![state];
        input.extend_from_slice(&archive);
        let (out, charge) = native(&raw, root.clone(), 120, &input);
        assert_eq!(out[0], u8::from(state == 10));
        assert_eq!(&out[1..], input);
        archive = out[1..].to_vec();
        cost += charge;
        if n == 24 || n == 32 {
            let (cut, gain) = bulk_rule(n);
            let (choice, read) = native(&raw, bulk_reader(n, cut), 120, &archive);
            assert_eq!(choice, [u8::from(n == 32)]);
            for shared in [false, true] {
                let debit = cost + read - if shared { base * n as i64 } else { 0 };
                let first = n + (debit as f64 / gain).floor() as usize + 1;
                println!("ARCH20 n={n} shared={shared} base={base} cost={cost} read={read} debit={debit} first={first} net128={:.4} net256={:.4}",(128-n) as f64*gain-debit as f64,(256-n) as f64*gain-debit as f64);
            }
        }
    }
}

fn running(cut: Option<usize>) -> Program {
    let mut root = end_program(false);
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
        ins(22, Op::Add(21, 13)),
    ]);
    let result = if let Some(k) = cut {
        plan.instructions
            .extend([ins(23, Op::ConstU32(k as u32)), ins(24, Op::Div(22, 23))]);
        24
    } else {
        22
    };
    plan.instructions.extend([
        ins(25, Op::PackByte(result)),
        ins(26, Op::Concat(14, 25)),
        ins(19, Op::Concat(3, 26)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn history_recheck_counter() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let count = running(None);
    let mut step = None;
    let mut saved = 0;
    for t in 1..24 {
        let state = if t % 7 == 0 { 8 } else { 10 };
        let (out, paid) = native(&raw, count.clone(), 120, &[state, saved]);
        assert_eq!(*step.get_or_insert(paid), paid);
        let flag = u8::from(state == 10);
        assert_eq!(out, [flag, saved + flag]);
        saved = out[1];
    }
    let step = step.unwrap();
    for n in [8, 16, 24, 32, 48, 64] {
        let (cut, gain) = bulk_rule(n);
        let last = running(Some(cut));
        let vm = isolated(last.clone(), 120);
        for old in 0..n {
            for state in [0, 1, 2, 4, 6, 8, 10] {
                let flag = u8::from(state == 10);
                assert_eq!(
                    isolated_bytes(&vm, &[state, old as u8]),
                    [flag, u8::from(old + flag as usize >= cut)]
                );
            }
        }
        let prev = if n == 24 { saved } else { (cut - 1) as u8 };
        assert_eq!(prev as usize, cut - 1);
        let mut final_price = None;
        for state in [1, 10] {
            let (out, paid) = native(&raw, last.clone(), 120, &[state, prev]);
            assert_eq!(*final_price.get_or_insert(paid), paid);
            assert_eq!(out, [u8::from(state == 10); 2]);
        }
        let end = final_price.unwrap();
        assert_eq!((base, step, end), (44, 60, 66));
        for shared in [false, true] {
            let debit = step * (n as i64 - 1) + end - if shared { base * n as i64 } else { 0 };
            let first = n + (debit as f64 / gain).floor() as usize + 1;
            println!("COUNT20 n={n} shared={shared} step={step} end={end} debit={debit} first={first} net128={:.4} net256={:.4}",(128-n) as f64*gain-debit as f64,(256-n) as f64*gain-debit as f64);
        }
    }
}

// Entry i is the joint probability of i exits and the NEXT contract's speed.
// The decision observes only the count.
fn exit_counts(n: usize, switch: f64) -> Vec<[f64; 2]> {
    let mut dist = vec![[0.5, 0.5]];
    for _ in 0..n {
        let mut next = vec![[0.; 2]; dist.len() + 1];
        for (k, pair) in dist.iter().enumerate() {
            for (j, &p) in EXIT_PROBS[0].iter().enumerate() {
                next[k][j] += pair[j] * (1. - p);
                next[k + 1][j] += pair[j] * p;
            }
        }
        dist = next.into_iter().map(|m| change(m, switch)).collect();
    }
    for j in 0..2 {
        assert!((dist.iter().map(|m| m[j]).sum::<f64>() - 0.5).abs() < 1e-8);
    }
    dist
}

fn changing_speed(menus: [Contract; 2]) {
    let values = bookkeeping::VALUES;
    for i in 0..2 {
        for j in 0..2 {
            assert!((menus[i].exit[j] - EXIT_PROBS[i][j]).abs() < 0.000001);
            assert!((menus[i].net[j] - values[i][j]).abs() < 0.00001);
        }
    }
    for horizon in [128, 256] {
        for switch in [0., 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.02, 0.05, 0.5] {
            let mut old = (f64::NEG_INFINITY, 0);
            let mut best = (f64::NEG_INFINITY, 0, 0);
            for n in [8, 16, 24, 32, 48, 64] {
                let (cut, gain) = bulk_rule(n);
                let cost = (n * 16 + 6) as f64;
                let dist = exit_counts(n, switch);
                let mut payoff = [0.; 2];
                let mut delta = [0, 1].map(|j| values[1][j] - values[0][j]);
                for _ in n..horizon {
                    for j in 0..2 {
                        payoff[j] += delta[j];
                    }
                    // The symmetric transition matrix also propagates values.
                    delta = change(delta, switch);
                }
                let mut total = -cost;
                for k in (n / 2 + 1..=n).rev() {
                    total += dist[k][0] * payoff[0] + dist[k][1] * payoff[1];
                    if total > best.0 {
                        best = (total, n, k);
                    }
                    if k == cut {
                        if switch == 0. {
                            assert!((total - ((horizon - n) as f64 * gain - cost)).abs() < 1e-6);
                        }
                        if total > old.0 {
                            old = (total, n);
                        }
                    }
                }
            }
            assert!(best.0 + 1e-7 >= old.0);
            if switch == 0.5 {
                assert!(best.0 < 0.);
            }
            println!("SPEED20 horizon={horizon} switch={switch} old={old:.5?} best={best:.5?} chosen={:.5}",best.0.max(0.));
        }
    }
}

#[path = "b39_bookkeeping.rs"]
mod bookkeeping;
