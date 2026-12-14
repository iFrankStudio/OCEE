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
