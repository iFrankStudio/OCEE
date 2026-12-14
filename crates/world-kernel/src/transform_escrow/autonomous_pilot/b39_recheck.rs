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
