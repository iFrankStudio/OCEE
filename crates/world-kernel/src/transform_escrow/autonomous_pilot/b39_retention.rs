use super::*;

#[test]
fn retention_io() {
    let (schedule, _, tags, actions) = terminal_table();
    let base = tags
        .iter()
        .position(|&id| usize::from(id) == schedule.table.len())
        .unwrap();
    let (tag, _) = charge(compact_sampler(Some(&tags)), base as u8, 0);
    assert_eq!(tag as usize, schedule.table.len());
    assert_eq!(actions[0], schedule.table[base]);
    for fee in [8, 120] {
        let policy = Policy::Calibrate;
        let values = orders(4);
        let raw = paid_batch(policy, 64, fee, &values, 120);
        for len in [1, 16, 64] {
            let input = vec![tag; len];
            let (read, next) = execute_batch(
                policy,
                64,
                fee,
                &values,
                120,
                compact_sampler(None),
                Some(&input),
            );
            assert_eq!(next, [tag + u8::from(fee == 120)]);

            assert_eq!(read.path, raw.path);
            assert_eq!(read.costs, raw.costs);
            println!(
                "CARRY tag={tag} fee={fee} len={len} setup={} tail={} total={}",
                read.setup - raw.setup,
                read.tail - raw.tail,
                read.total() - raw.total()
            );
        }
    }
}

type Law = Vec<[f64; 2]>;

fn symbol_law() -> Law {
    let (schedule, start, tagged, actions) = terminal_table();
    let mut groups = vec![[0.; 4]; actions.len()];
    let edges: Vec<_> = (2..tagged.len())
        .step_by(5)
        .map(|i| [tagged[i + 1], tagged[i]])
        .collect();
    assert_eq!(
        tagged_paths(&edges, start, [1.; 4], &schedule, &mut groups),
        1639
    );
    let law: Law = groups
        .into_iter()
        .map(|g| [mixture(g, 0.), mixture(g, 0.1)])
        .collect();
    for k in 0..2 {
        assert!((law.iter().map(|r| r[k]).sum::<f64>() - 1.).abs() < 1e-9);
    }
    law
}

fn payoff(p: f64) -> [f64; 2] {
    let (initial, nodes) = plan_risk(235., p * 0.1);
    let mut report = Report::default();
    forward(
        &nodes,
        initial.id,
        Path {
            prob: [1.; 4],
            before: 0,
            after: 0,
        },
        &mut report,
    );
    let v = [mixture(report.value, 0.), mixture(report.value, 0.1)];
    assert!(((1. - p) * v[0] + p * v[1] - initial.value).abs() < 1e-6);
    v
}

fn posterior(p: f64, obs: [f64; 2], hazard: f64) -> f64 {
    let q = p * obs[1] / ((1. - p) * obs[0] + p * obs[1]);
    hazard + (1. - 2. * hazard) * q
}

fn propagate(law: &Law, states: usize, assumed: f64, actual: f64, rounds: usize) -> Law {
    let mut dist = vec![[0.; 2]; states + 1];
    dist[states / 2] = [0.5; 2];
    for _ in 0..rounds {
        let mut next = vec![[0.; 2]; states + 1];
        for (i, &mass) in dist.iter().enumerate() {
            if mass == [0.; 2] {
                continue;
            }
            for &obs in law {
                let at = posterior(i as f64 / states as f64, obs, assumed) * states as f64;
                let left = (at as usize).min(states - 1);
                let frac = at - left as f64;
                for k in 0..2 {
                    let v = mass[k] * obs[k] * (1. - actual) + mass[1 - k] * obs[1 - k] * actual;
                    next[left][k] += v * (1. - frac);
                    next[left + 1][k] += v * frac;
                }
            }
        }
        dist = next;
    }
    for k in 0..2 {
        assert!((dist.iter().map(|r| r[k]).sum::<f64>() - 0.5).abs() < 1e-9);
    }
    dist
}

fn evaluate(dist: &Law, rewards: &Law) -> f64 {
    let cold = rewards[rewards.len() / 2];
    dist.iter()
        .zip(rewards)
        .map(|(m, r)| m[0] * (r[0] - cold[0]) + m[1] * (r[1] - cold[1]))
        .sum()
}

#[test]
fn retention_decay() {
    let law = symbol_law();
    for steps in [256, 1024] {
        let rewards: Law = (0..=steps)
            .map(|i| payoff(i as f64 / steps as f64))
            .collect();
        for h in [0., 0.02, 0.1, 0.5] {
            let gains =
                [0., 0.02, 0.1, 0.5].map(|a| evaluate(&propagate(&law, steps, a, h, 64), &rewards));
            assert!(gains[3].abs() < 1e-9);
            if h == 0.5 {
                assert!(gains.iter().all(|v| *v < 1e-8));
            }
            if h == 0. && steps == 1024 {
                assert!((1.50..2.02).contains(&gains[0]));
            }
            println!("DECAY steps={steps} h={h} gains={gains:?}");
        }
    }
}

// E_Q[L_a L_b] for likelihood ratios against iid terminal observations.
// By symmetry the pair of hidden chains collapses to equal vs unequal.
fn overlap(law: &Law, a: f64, b: f64, n: usize) -> f64 {
    let d = law
        .iter()
        .map(|p| (p[0] - p[1]).powi(2) / (2. * (p[0] + p[1])))
        .sum::<f64>();
    let flip = a * (1. - b) + (1. - a) * b;
    let (mut equal, mut different) = (0.5, 0.5);
    for _ in 0..n {
        let u = equal * (1. + d);
        let v = different * (1. - d);
        equal = u * (1. - flip) + v * flip;
        different = v * (1. - flip) + u * flip;
    }
    equal + different
}

#[test]
fn retention_identification() {
    let law = symbol_law();
    for n in [1, 16, 64, 256, 1024] {
        for (a, b) in [(0., 0.5), (0.02, 0.5), (0.1, 0.5), (0., 0.02), (0., 0.1)] {
            let cross = overlap(&law, a, b, n);
            if n == 1 || b == 0.5 {
                assert!((cross - 1.).abs() < 1e-10);
            }
            let l2 = overlap(&law, a, a, n) + overlap(&law, b, b, n) - 2. * cross;
            assert!(l2 >= -1e-10);
            let bound = (0.5 + 0.25 * l2.max(0.).sqrt()).min(1.);
            println!("IDENTIFY n={n} a={a} b={b} upper={bound}");
        }
    }
}
