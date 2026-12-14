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
    law_for(0.5)
}
fn law_for(p: f64) -> Law {
    distribution(terminal_table_for(0.1 * p), &forecast(p).1, p == 0.5)
}

fn distribution(parts: (Schedule, u8, Vec<u8>, Vec<u8>), report: &Report, baseline: bool) -> Law {
    let (schedule, start, tagged, actions) = parts;
    let mut groups = vec![[0.; 4]; actions.len()];
    let edges: Vec<_> = (2..tagged.len())
        .step_by(5)
        .map(|i| [tagged[i + 1], tagged[i]])
        .collect();

    let paths = tagged_paths(&edges, start, [1.; 4], &schedule, &mut groups);
    assert_eq!(paths, report.paths);
    if baseline {
        assert_eq!(paths, 1639);
    }
    for i in 0..4 {
        let on: f64 = groups
            .iter()
            .zip(&actions)
            .filter(|(_, a)| **a == 1)
            .map(|(g, _)| g[i])
            .sum();
        assert!((on - report.enable[i]).abs() < 1e-9);
    }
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
const HAZARDS: [f64; 4] = [0., 0.02, 0.1, 0.5];

fn counts(hit: [f64; 2], h: f64, n: usize) -> Law {
    let mut v = vec![[0.5; 2]];
    for _ in 0..n {
        let mut w = vec![[0.; 2]; v.len() + 1];
        for (j, m) in v.iter().enumerate() {
            for k in 0..2 {
                for b in 0..2 {
                    let p = m[k] * if b == 0 { 1. - hit[k] } else { hit[k] };
                    w[j + b][k] += p * (1. - h);
                    w[j + b][1 - k] += p * h;
                }
            }
        }
        v = w;
    }
    for k in 0..2 {
        assert!((v.iter().map(|p| p[k]).sum::<f64>() - 0.5).abs() < 1e-10);
    }
    v
}

fn readout(dist: &Law) -> Law {
    dist.iter()
        .map(|p| {
            payoff(if p[0] + p[1] > 0. {
                p[1] / (p[0] + p[1])
            } else {
                0.5
            })
        })
        .collect()
}

fn benefit(dist: &Law, actions: &Law, cold: [f64; 2]) -> f64 {
    dist.iter()
        .zip(actions)
        .map(|(m, r)| m[0] * (r[0] - cold[0]) + m[1] * (r[1] - cold[1]))
        .sum()
}

fn average(laws: &[Law; 4]) -> Law {
    (0..laws[0].len())
        .map(|i| [0, 1].map(|k| laws.iter().map(|l| l[i][k]).sum::<f64>() / 4.))
        .collect()
}

#[test]
fn retention_unknown() {
    let law = symbol_law();
    let cold = payoff(0.5);
    let mut order: Vec<_> = (0..law.len()).collect();
    let ratio = |i: usize| law[i][1] / law[i][0];
    order.sort_by(|&a, &b| ratio(b).total_cmp(&ratio(a)));
    let mut hit = [0.; 2];
    let mut best = 0.;
    for cut in 1..order.len() {
        for k in 0..2 {
            hit[k] += law[order[cut - 1]][k];
        }
        if (ratio(order[cut - 1]) - ratio(order[cut])).abs() < 1e-12 {
            continue;
        }
        let laws = HAZARDS.map(|h| counts(hit, h, 64));
        let mix = average(&laws);
        let pooled = readout(&mix);
        let static_rule = readout(&laws[0]);
        let score = benefit(&mix, &pooled, cold);
        let aware = laws.each_ref().map(|d| benefit(d, &readout(d), cold));
        let gains = laws.each_ref().map(|d| benefit(d, &pooled, cold));
        let frozen = laws.each_ref().map(|d| benefit(d, &static_rule, cold));
        assert!(score >= -1e-7 && score + 1e-7 >= benefit(&mix, &static_rule, cold));
        for i in 0..4 {
            assert!(aware[i] + 1e-7 >= gains[i].max(frozen[i]));
        }
        if score > best {
            best = score;
            println!("COUNT_BEST ids={:?} hit={hit:?} score={score} mixed={gains:?} static={frozen:?} known={aware:?}",&order[..cut]);
        }
    }
}
fn paid_sampler(table: Option<&[u8]>) -> f64 {
    let root = compact_sampler(table);
    let fees = [0, 1].map(|x| charge(root.clone(), 2, x).1);
    assert_eq!(fees[0], fees[1]);
    fees[0] as f64
}

fn forecast(p: f64) -> (Schedule, Report) {
    let (initial, nodes) = plan_risk(235., p * 0.1);
    let mut schedule = Schedule {
        table: vec![0, 1],
        phases: vec![],
    };
    schedule.encode(&nodes, initial.id);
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
    (schedule, report)
}

fn count_laws() -> [Law; 4] {
    let law = symbol_law();
    let hit = [0, 1].map(|i| law[2..5].iter().map(|x| x[i]).sum());
    HAZARDS.map(|h| counts(hit, h, 64))
}

fn reprice(report: &Report, fee: f64) -> [f64; 2] {
    [0., 0.1].map(|e| mixture(report.value, e) + (235. - fee) * mixture(report.purchases, e))
}

#[test]
fn retention_prices() {
    let dist = average(&count_laws());
    let base = paid_sampler(None);
    let mut fees = std::collections::BTreeMap::new();
    let mut candidates = Vec::new();
    for (k, p) in dist.iter().chain(std::iter::once(&[0.5, 0.5])).enumerate() {
        let belief = p[1] / (p[0] + p[1]);
        let (sched, report) = forecast(belief);
        let size = sched.phases.len();
        let fee = *fees
            .entry(size)
            .or_insert_with(|| 3. * base + paid_sampler(Some(&sched.table)));
        let v = reprice(&report, fee);
        println!("CAND k={k} p={belief} nodes={size} fee={fee} v={v:?}");
        candidates.push(v);
    }
    let cold = candidates.pop().unwrap();
    let raw = benefit(&dist, &candidates, cold);
    candidates.push(cold);
    let best = |m: [f64; 2]| {
        candidates
            .iter()
            .map(|v| m[0] * v[0] + m[1] * v[1])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let no_memory = best([0.5, 0.5]);
    let personalized = dist.iter().copied().map(best).sum::<f64>();
    assert!(personalized + 1e-7 >= no_memory);
    println!(
        "PAID_HISTORY fees={fees:?} direct={raw} base={} constant={no_memory} marginal={}",
        (cold[0] + cold[1]) / 2.,
        personalized - no_memory
    );
}
fn alternative_belief() -> f64 {
    let dist = average(&count_laws());
    dist[14][1] / (dist[14][0] + dist[14][1])
}
fn alternatives() -> [[f64; 2]; 2] {
    let p = alternative_belief();
    [(0.5, 42, 235.), (p, 41, 234.)].map(|(belief, size, fee)| {
        let (s, r) = forecast(belief);
        assert_eq!(s.phases.len(), size);
        reprice(&r, fee)
    })
}

fn selection(laws: &[Law; 4], v: [[f64; 2]; 2]) -> (Vec<usize>, [f64; 4]) {
    let diff = [0, 1].map(|k| v[1][k] - v[0][k]);
    let delta = |m: [f64; 2]| m[0] * diff[0] + m[1] * diff[1];
    let switch: Vec<_> = average(laws)
        .into_iter()
        .enumerate()
        .filter_map(|(i, m)| (delta(m) > 0.).then_some(i))
        .collect();
    let gains = laws
        .each_ref()
        .map(|l| switch.iter().map(|&i| delta(l[i])).sum());
    (switch, gains)
}

fn latest(law: &Law) -> [Law; 4] {
    HAZARDS.map(|h| {
        law.iter()
            .map(|p| [0, 1].map(|k| 0.5 * ((1. - h) * p[k] + h * p[1 - k])))
            .collect()
    })
}

#[test]
fn retention_window() {
    let law = symbol_law();
    let v = alternatives();
    let (ids, gains) = selection(&latest(&law), v);
    println!(
        "LATEST ids={ids:?} gains={gains:?} mean={}",
        gains.iter().sum::<f64>() / 4.
    );
    let hit = [0, 1].map(|i| law[2..5].iter().map(|x| x[i]).sum());
    let mut best = 0.;
    for n in 1..=64 {
        let (switch, gain) = selection(&HAZARDS.map(|h| counts(hit, h, n)), v);
        let mean = gain.iter().sum::<f64>() / 4.;
        if mean > best || n == 64 || n == 1 {
            best = best.max(mean);
            println!(
                "WINDOW n={n} first={:?} gains={gain:?} mean={mean} best={best}",
                switch.first()
            );
        }
    }
}
// Joint law of risk state and installed sampler. An edge selects the
// next sampler before the environment transitions to its next state.
fn feedback(h: f64, v: [[f64; 2]; 2], switch: [[f64; 2]; 2], n: usize) -> (f64, f64, f64) {
    feedback_start(h, v, switch, n, 0)
}

fn feedback_start(
    h: f64,
    v: [[f64; 2]; 2],
    switch: [[f64; 2]; 2],
    n: usize,
    first: usize,
) -> (f64, f64, f64) {
    let mut mass = [[0.; 2]; 2];
    mass[first] = [0.5; 2];
    let mut gain = 0.;
    let mut used = 0.;
    let mut changes = 0.;
    for round in 0..n {
        let mut next = [[0.; 2]; 2];
        for a in 0..2 {
            for k in 0..2 {
                gain += mass[a][k] * (v[a][k] - v[0][k]);
                if a == 1 {
                    used += mass[a][k];
                }
                for b in 0..2 {
                    let w = mass[a][k]
                        * if b == 1 {
                            switch[a][k]
                        } else {
                            1. - switch[a][k]
                        };
                    if a != b && round + 1 < n {
                        changes += w;
                    }
                    next[b][k] += w * (1. - h);
                    next[b][1 - k] += w * h;
                }
            }
        }
        mass = next;
        for k in 0..2 {
            assert!((mass[0][k] + mass[1][k] - 0.5).abs() < 1e-9);
        }
    }
    (gain, used, changes)
}

fn retained_ids(p: f64) -> Vec<usize> {
    if p == 0.5 {
        vec![3]
    } else {
        vec![3, 4, 2, 1, 12, 5, 6, 7, 8, 10, 11, 13, 15]
    }
}

fn signal_program(p: f64, v: [[f64; 2]; 2], retain: bool) -> (Schedule, u8, Vec<u8>, [f64; 2]) {
    let (schedule, start, mut tags, actions) = terminal_table_for(p * 0.1);
    let edges: Vec<_> = (2..tags.len())
        .step_by(5)
        .map(|i| [tags[i + 1], tags[i]])
        .collect();
    let mut groups = vec![[0.; 4]; actions.len()];
    tagged_paths(&edges, start, [1.; 4], &schedule, &mut groups);
    let law: Law = groups
        .iter()
        .map(|&g| [mixture(g, 0.), mixture(g, 0.1)])
        .collect();
    let ids = if !retain {
        selection(&latest(&law), v).0
    } else {
        retained_ids(p)
    };
    let switch = [0, 1].map(|k| ids.iter().map(|&i| law[i][k]).sum());
    let size = tags.len();
    assert!(size <= 240);
    for code in &mut tags {
        if usize::from(*code) >= size {
            let i = usize::from(*code) - size;
            *code = 240 + 2 * u8::from(ids.contains(&i)) + actions[i];
        }
    }
    println!("SIGNAL start={start} ids={ids:?} switch={switch:?}");
    (schedule, start, tags, switch)
}

fn check_handoff(retain: bool) -> [[f64; 2]; 2] {
    let v = alternatives();
    let programs = [0.5, alternative_belief()].map(|p| signal_program(p, v, retain));
    let switch = programs.each_ref().map(|p| p.3);
    for (a, (s, _, tags, _)) in programs.iter().enumerate() {
        let root = compact_sampler(Some(tags));
        let ps = [8, 120].map(|fee| isolated(root.clone(), fee));
        let mut seen = [false; 2];
        for i in 2..tags.len() {
            let x = usize::from((i - 2) % 5 == 4);
            let input = (i - x) as u8;
            let code = transition(&ps, input, x);
            assert_eq!(code, tags[i]);
            if s.table[i] >= 2 {
                assert_eq!(code, s.table[i]);
                continue;
            }
            assert!(code >= 240 && code <= 243);
            assert_eq!(code % 2, s.table[i]);
            let dest = usize::from((code - 240) / 2);
            if !seen[dest] {
                let (old, cost) = charge(compact_sampler(Some(&s.table)), input, x);
                let (out, new_cost) = charge(root.clone(), input, x);
                assert_eq!((old, cost), (out % 2, new_cost));
                assert_eq!(new_cost, [94, 93][a]);
                let selected = &programs[usize::from((out - 240) / 2)];
                let (state, fee) = charge(compact_sampler(None), selected.1, 1);
                assert_eq!((state, fee), (selected.1 + 1, 47));
                println!(
                    "HANDOFF from={a} code={out} next={dest} initial={} cost={new_cost}",
                    selected.1
                );
                seen[dest] = true;
            }
        }
        assert_eq!(seen, [true, true]);
    }
    switch
}

#[test]
fn retention_feedback() {
    let v = alternatives();
    let switch = check_handoff(false);
    for h in HAZARDS {
        let (gain, used, changes) = feedback(h, v, switch, 64);
        let fixed = 32. * (v[1][0] + v[1][1] - v[0][0] - v[0][1]);
        println!("FEEDBACK h={h} gain={gain} used={used} changes={changes} fixed={fixed}");
    }
}
fn thresholds(law: &Law) -> Vec<(Vec<usize>, [f64; 2])> {
    let mut order: Vec<_> = (0..law.len()).collect();
    let ratio = |i: usize| law[i][1] / law[i][0];
    order.sort_by(|&a, &b| ratio(b).total_cmp(&ratio(a)));
    let mut result = vec![(vec![], [0.; 2])];
    let mut hit = [0.; 2];
    for (i, &id) in order.iter().enumerate() {
        for k in 0..2 {
            hit[k] += law[id][k];
        }
        if i + 1 == order.len() {
            hit = [1.; 2];
        } else if (ratio(id) - ratio(order[i + 1])).abs() < 1e-12 {
            continue;
        }
        result.push((order[..=i].to_vec(), hit));
    }
    result
}

#[test]
fn retention_switching() {
    let v = alternatives();
    let a = thresholds(&symbol_law());
    let b = thresholds(&law_for(alternative_belief()));
    let mut frontier = Vec::new();
    let mut cap = 0f64;
    for (ids, x) in &a {
        for (keep, y) in &b {
            let r = HAZARDS.map(|h| feedback(h, v, [*x, *y], 64));
            let gains = r.map(|p| p.0);
            let mean = gains.iter().sum::<f64>() / 4.;
            let switches = r.iter().map(|p| p.2).sum::<f64>() / 4.;
            if switches > 0. {
                cap = cap.max(mean / switches);
            }
            frontier.push((ids, keep, mean, switches, gains));
        }
    }
    println!("FRONTIER policies={} cap={cap}", frontier.len());
    for fee in [0., 0.25, 1.] {
        let score = |i: usize| frontier[i].2 - fee * frontier[i].3;
        let best = (0..frontier.len())
            .max_by(|&i, &j| score(i).total_cmp(&score(j)))
            .unwrap();
        println!(
            "SWITCH fee={fee} net={} rule={:?}",
            score(best),
            frontier[best]
        );
    }
}
#[test]
fn retention_shift() {
    let v = alternatives();
    let switch = check_handoff(true);
    for n in [8, 16, 64, 256] {
        let pay = HAZARDS.map(|h| feedback(h, v, switch, n).0);
        println!(
            "SHIFT n={n} pay={pay:?} mean={}",
            pay.iter().sum::<f64>() / 4.
        );
        if n == 64 {
            assert!((pay.iter().sum::<f64>() / 4. - 12.67862087781).abs() < 1e-6);
        }
    }
    let mut prev = feedback(0., v, switch, 64).0;
    for i in 1..=5000 {
        let h = i as f64 / 10000.;
        let current = feedback(h, v, switch, 64).0;
        if prev * current <= 0. {
            println!("CROSS h={h} prior={prev} now={current}");
        }
        prev = current;
    }
    for (_, x) in thresholds(&symbol_law()) {
        for (_, y) in thresholds(&law_for(alternative_belief())) {
            assert!(feedback(0.5, v, [x, y], 64).0 <= 1e-8);
        }
    }
}

#[test]
fn retention_benchmark() {
    let mut fees = std::collections::BTreeMap::new();
    let mut best = f64::NEG_INFINITY;
    let mut seen = std::collections::BTreeSet::new();
    let ordinary = paid_sampler(None);
    let v = alternatives();
    let reference = (v[0][0] + v[0][1]) / 2.;
    for quote in 204..=280 {
        let (initial, nodes) = allocate(quote as f64);
        let mut schedule = Schedule {
            table: vec![0, 1],
            phases: vec![],
        };
        let start = schedule.encode(&nodes, initial.id);
        let phases: Vec<_> = schedule
            .phases
            .iter()
            .map(|p| *p == Phase::Before)
            .collect();
        if !seen.insert((start, schedule.table.clone(), phases)) {
            continue;
        }
        let fee = *fees
            .entry(schedule.phases.len())
            .or_insert_with(|| 3. * ordinary + paid_sampler(Some(&schedule.table)));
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
        let scores = reprice(&report, fee);
        let diff = 64. * ((scores[0] + scores[1]) / 2. - reference);
        best = best.max(diff);
        println!(
            "BENCH quote={quote} nodes={} real={fee} diff={diff} scores={scores:?}",
            schedule.phases.len()
        );
    }
    assert!(best >= -1e-7);
    println!("BENCH_FULL trees={} fees={fees:?} best={best}", seen.len());
}
#[test]
fn retention_pairs() {
    let mut scores = [[0.; 2]; 3];
    let rules = [204., 235., 250.].map(|quote| {
        let (initial, nodes) = allocate(quote);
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
        let parts = terminal_edges(initial, &nodes);
        let i = 43 - parts.0.phases.len();
        scores[i] = reprice(&report, 236. - i as f64);
        thresholds(&distribution(parts, &report, i == 1))
    });
    assert_eq!([scores[1], scores[2]], alternatives());
    for fee in [0., 1.] {
        let mut rows = vec![];
        let mut oracle = [0f64; 4];
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            let v = [scores[i], scores[j]];
            let correction = 32. * (v[0][0] + v[0][1] - scores[1][0] - scores[1][1]);
            for first in 0..=1 {
                for (ids, x) in &rules[i] {
                    for (keep, y) in &rules[j] {
                        let gains = HAZARDS.map(|h| {
                            let (delta, _, changes) = feedback_start(h, v, [*x, *y], 64, first);
                            delta + correction - fee * changes
                        });
                        for k in 0..4 {
                            oracle[k] = oracle[k].max(gains[k]);
                        }
                        rows.push((
                            (43 - i, 43 - j, first, ids, keep),
                            gains,
                            gains.iter().sum::<f64>() / 4.,
                        ));
                    }
                }
            }
        }
        let regret = |g: [f64; 4]| (0..4).map(|i| oracle[i] - g[i]).fold(0., f64::max);
        let best = rows.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let safe = rows
            .iter()
            .min_by(|a, b| regret(a.1).total_cmp(&regret(b.1)))
            .unwrap();
        println!("PAIRS fee={fee} n={} oracle={oracle:?} best={best:?} worst_regret={} robust={safe:?} robust_regret={}",rows.len(),regret(best.1),regret(safe.1));
    }
}
type Channels = [Vec<(usize, [f64; 2])>; 2];

fn observation_channels(detail: usize) -> Channels {
    [0.5, alternative_belief()].map(|p| {
        let ids = retained_ids(p);
        let law = law_for(p);
        let actions = terminal_table_for(0.1 * p).3;
        let mut groups = std::collections::BTreeMap::new();
        for (i, obs) in law.iter().enumerate() {
            let dest = usize::from(ids.contains(&i));
            let label = match detail {
                0 => 0,
                1 => usize::from(actions[i]),
                _ => i,
            };
            let g = groups.entry((dest, label)).or_insert([0.; 2]);
            for k in 0..2 {
                g[k] += obs[k];
            }
        }
        groups.into_iter().map(|((dest, _), g)| (dest, g)).collect()
    })
}

#[derive(Clone, Copy)]
enum Process {
    Rate(f64),
    Block(usize),
}
impl Process {
    fn prob(self, t: usize, current: usize, next: usize) -> f64 {
        match self {
            Self::Rate(_) if t == 0 => 0.5,
            Self::Rate(h) => {
                if current == next {
                    1. - h
                } else {
                    h
                }
            }
            Self::Block(start) => f64::from(u8::from(next == (start + t / 32) % 2)),
        }
    }
}

fn inner(obs: &Channels, a: Process, b: Process, n: usize) -> f64 {
    let mut mass = [[0.; 4]; 2];
    mass[0][0] = 1.;
    for t in 0..n {
        let mut next = [[0.; 4]; 2];
        for program in 0..2 {
            for i in 0..4 {
                let w: f64 = (0..4)
                    .map(|k| mass[program][k] * a.prob(t, k / 2, i / 2) * b.prob(t, k % 2, i % 2))
                    .sum();
                for &(dest, p) in &obs[program] {
                    next[dest][i] += w * p[i / 2] * p[i % 2] * 2. / (p[0] + p[1]);
                }
            }
        }
        mass = next;
    }
    mass.iter().flatten().sum()
}

#[test]
fn retention_observability() {
    use Process::*;
    for d in 0..3 {
        let obs = observation_channels(d);
        for (label, a, b) in [
            ("fast", Rate(0.), Rate(0.1)),
            ("iid", Rate(0.), Rate(0.5)),
            ("order", Block(0), Block(1)),
        ] {
            assert!((inner(&obs, a, Rate(0.5), 64) - 1.).abs() < 1e-9);
            let l2 = inner(&obs, a, a, 64) + inner(&obs, b, b, 64) - 2. * inner(&obs, a, b, 64);
            assert!(l2 >= -1e-9);
            println!(
                "OBSERVE detail={d} case={label} upper={}",
                (0.5 + 0.25 * l2.max(0.).sqrt()).min(1.)
            );
        }
    }
}

// Center the randomized binary readout under the reference mixture.
fn binary_offset(channel: &[(usize, [f64; 2])], q: f64) -> f64 {
    let mut rows = channel.to_vec();
    rows.sort_by(|(_, a), (_, b)| (b[1] * a[0]).total_cmp(&(a[1] * b[0])));
    let mut remaining = q;
    let mut offset = 0.;
    for (_, [lo, hi]) in rows {
        let mass = (lo + hi) / 2.;
        let take = remaining.min(mass);
        offset += take * (hi - lo) / (hi + lo);
        remaining -= take;
    }
    assert!(remaining.abs() < 1e-12 && offset >= 0.);
    offset
}

fn count_law(n: usize, p: f64) -> Vec<f64> {
    // Start at the mode to avoid underflow for long histories.
    let mode = ((n + 1) as f64 * p).floor() as usize;
    let mut law = vec![0.; n + 1];
    law[mode] = 1.;
    for i in mode..n {
        law[i + 1] = law[i] * (n - i) as f64 * p / ((i + 1) as f64 * (1. - p));
    }
    for i in (1..=mode).rev() {
        law[i - 1] = law[i] * i as f64 * (1. - p) / ((n + 1 - i) as f64 * p);
    }
    let norm = law.iter().sum::<f64>();
    for x in &mut law {
        *x /= norm;
    }
    law
}

fn count_accuracy(n: usize, delta: f64) -> f64 {
    let tilted = count_law(n, 0.5 + delta);
    count_law(n, 0.5)
        .iter()
        .enumerate()
        .map(|(i, q)| 0.5 * q.max((tilted[i] + tilted[n - i]) / 2.))
        .sum()
}

#[test]
fn retention_horizon() {
    let stable = Process::Rate(0.);
    assert!((count_accuracy(64, 0.) - 0.5).abs() < 1e-12);
    for d in 0..3 {
        let obs = observation_channels(d);
        let delta = binary_offset(&obs[0], 0.5).min(binary_offset(&obs[1], 0.5));
        let mut last = (0.5, 0.5);
        for n in [64, 1024, 4096, 16384, 65536, 262144] {
            let lower = count_accuracy(n, delta);
            let chi = inner(&obs, stable, stable, n) - 1.;
            let upper = (0.5 + 0.25 * chi.sqrt()).min(1.);
            assert!(lower <= upper + 1e-9 && lower >= last.0 && upper >= last.1);
            println!("HORIZON d={d} n={n} delta={delta:.8} lower={lower:.6} upper={upper:.6}");
            last = (lower, upper);
        }
    }
}

fn asymmetric_accuracy(n: usize, q: f64, delta: f64) -> f64 {
    let lo = count_law(n, q - delta);
    let hi = count_law(n, q + delta);
    count_law(n, q)
        .iter()
        .enumerate()
        .map(|(i, x)| 0.5 * x.max((lo[i] + hi[i]) / 2.))
        .sum()
}

fn best_counter(obs: &Channels) -> (f64, f64) {
    let offset = |q| binary_offset(&obs[0], q).min(binary_offset(&obs[1], q));
    let (_, q, delta) = (1..1000)
        .map(|i| {
            let q = i as f64 / 1000.;
            let a = offset(q);
            (a * a / (q * (1. - q)), q, a)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();

    (q, delta)
}

#[test]
fn retention_rare() {
    for d in 0..3 {
        let obs = observation_channels(d);
        let offset = |q| binary_offset(&obs[0], q).min(binary_offset(&obs[1], q));
        let (q, delta) = best_counter(&obs);
        let score = |n| asymmetric_accuracy(n, q, delta);
        for n in [64, 4096, 16384, 65536, 262144] {
            let base = count_accuracy(n, offset(0.5));
            assert!((base - asymmetric_accuracy(n, 0.5, offset(0.5))).abs() < 1e-10);
            println!(
                "RARE d={d} n={n} q={q} delta={delta:.8} base={base:.6} score={:.6}",
                score(n)
            );
        }
        if score(262144) >= 0.6 {
            let (mut low, mut high) = (0, 262144);
            while high - low > 1 {
                let mid = (low + high) / 2;
                if score(mid) >= 0.6 {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            assert!(score(low) < 0.6 && score(high) >= 0.6);
            println!("FIRST d={d} n={high}");
        }
    }
}

fn transfer_gain(n: usize, q: f64, shift: f64, a: f64, b: f64) -> f64 {
    let prior = (0.5 * (a + b)).max(0.);
    let lo = count_law(n, q - shift);
    let hi = count_law(n, q + shift);
    let expected = count_law(n, q)
        .iter()
        .enumerate()
        .map(|(i, iid)| (0.25 * (lo[i] + hi[i]) * a + 0.5 * iid * b).max(0.))
        .sum::<f64>();

    expected - prior
}

#[test]
fn retention_transfer_value() {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    assert!(a > 0. && b < 0.);
    let prior = (0.5 * (a + b)).max(0.);
    let ceiling = 0.5 * a - prior;
    let obs = observation_channels(1);
    let q = 0.94;
    let delta = binary_offset(&obs[0], q).min(binary_offset(&obs[1], q));
    let value = |n, shift| transfer_gain(n, q, shift, a, b);
    assert!(value(64, 0.).abs() < 1e-9);
    println!("TRANSFER stable={a} iid={b} prior={prior} ceiling={ceiling}");
    assert!(a + b > 0.);
    let min_ratio = |n: usize| {
        let log_ratio = |k: usize| {
            let term =
                |p: f64| k as f64 * (p / q).ln() + (n - k) as f64 * ((1. - p) / (1. - q)).ln();
            let (x, y) = (term(q - delta), term(q + delta));
            x.max(y) + (-(x - y).abs()).exp().ln_1p() - 2_f64.ln()
        };
        let (mut l, mut r) = (0, n);
        while l < r {
            let m = (l + r) / 2;
            if log_ratio(m) <= log_ratio(m + 1) {
                r = m;
            } else {
                l = m + 1;
            }
        }
        log_ratio(l).exp()
    };
    let first = |condition: &dyn Fn(usize) -> bool| {
        let (mut l, mut r) = (0, 262144);
        while r - l > 1 {
            let m = (l + r) / 2;
            if condition(m) {
                r = m;
            } else {
                l = m;
            }
        }
        assert!(!condition(l) && condition(r));
        r
    };
    let change = first(&|n| min_ratio(n) < -b / a);
    let paid = first(&|n| value(n, delta) >= 3.);
    assert!(value(change - 1, delta).abs() < 1e-9 && value(change, delta) > 1e-9);
    println!("BOUND ratio={} threshold={} change={change} before={} after={} gain={} paid={paid} prev={} now={}", min_ratio(35381), -b/a, min_ratio(change-1), min_ratio(change), value(change,delta), value(paid-1,delta), value(paid,delta));
    let mut last = 0.;
    for n in [64, 4096, 16384, 35381, 65536, 262144] {
        let gain = value(n, delta);
        assert!(gain >= last - 1e-9 && gain <= ceiling + 1e-9);
        println!(
            "TRANSFER n={n} gain={gain:.8} after_write={:.6} per_round={:.10}",
            gain - 3.,
            gain / n as f64
        );
        last = gain;
    }
}

// forward visits different then same. Replay that order on the tagged table
// to recover the program selected by each individual purchase history.
fn receipt_channels(detail: usize, noise: Option<[f64; 2]>) -> Channels {
    fn visit(tags: &[u8], state: u8, leaves: &mut Vec<usize>) {
        let index = usize::from(state);
        if index >= tags.len() {
            leaves.push(index - tags.len());
        } else {
            visit(tags, tags[index + 1], leaves);
            visit(tags, tags[index], leaves);
        }
    }
    [0.5, alternative_belief()].map(|p| {
        let (_, start, tags, actions) = terminal_table_for(p * 0.1);
        let mut leaves = vec![];
        visit(&tags, start, &mut leaves);
        let (_, report) = forecast(p);
        assert_eq!(leaves.len(), report.records.len());
        let mut check = vec![[0.; 2]; actions.len()];
        let ids = retained_ids(p);
        let mut groups = std::collections::BTreeMap::new();
        for (i, (id, (path, on))) in leaves.into_iter().zip(report.records).enumerate() {
            assert_eq!(actions[id], u8::from(on));
            let dest = usize::from(ids.contains(&id));
            let key = match detail {
                0 => 0,
                1 => (path.before + path.after) as usize,
                _ => i,
            };

            let split = on && noise.is_some();
            for bit in 0..=usize::from(split) {
                let mut prob = path.prob;
                if let Some(e) = noise.filter(|_| on) {
                    for (h, w) in prob.iter_mut().enumerate() {
                        *w *= if h % 2 == bit {
                            1. - e[h % 2]
                        } else {
                            e[h % 2]
                        };
                    }
                }
                let row = groups.entry((dest, on, (key, bit))).or_insert([0.; 2]);
                for k in 0..2 {
                    let w = mixture(prob, k as f64 * 0.1);
                    row[k] += w;
                    check[id][k] += w;
                }
            }
        }
        for (a, b) in check.iter().zip(law_for(p)) {
            for k in 0..2 {
                assert!((a[k] - b[k]).abs() < 1e-10);
            }
        }
        groups
            .into_iter()
            .map(|((dest, _, _), law)| (dest, law))
            .collect()
    })
}

#[test]
fn retention_receipts() {
    let stable = Process::Rate(0.);
    let mut previous = [0.5; 2];
    for d in 0..3 {
        let obs = receipt_channels(d, None);
        for (j, n) in [64, 4096].into_iter().enumerate() {
            let upper = 0.5 + 0.25 * (inner(&obs, stable, stable, n) - 1.).sqrt();
            assert!(upper + 1e-9 >= previous[j]);
            previous[j] = upper;
            println!(
                "RECEIPTS d={d} groups={:?} n={n} upper={upper:.8}",
                obs.each_ref().map(Vec::len)
            );
        }
    }
}

fn stable_variance(obs: &Channels) -> impl Fn(usize) -> f64 {
    let mut kernel = [[[0.; 2]; 2]; 4];
    for (i, matrix) in kernel.iter_mut().enumerate() {
        for (src, rows) in obs.iter().enumerate() {
            for &(dst, p) in rows {
                matrix[src][dst] += 2. * p[i / 2] * p[i % 2] / (p[0] + p[1]);
            }
        }
    }
    move |n| {
        let mut moment = 0.;
        for m in &kernel {
            let mut w = [0.25, 0.];
            for _ in 0..n {
                w = [0, 1].map(|d| w[0] * m[0][d] + w[1] * m[1][d]);
            }
            moment += w[0] + w[1];
        }
        moment - 1.
    }
}

#[test]
fn retention_receipt_price() {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    let mean = a + b;
    assert!(mean > 0. && b < 0.);
    for d in 0..3 {
        let obs = receipt_channels(d, None);
        let var = stable_variance(&obs);
        let s = Process::Rate(0.);
        assert!((var(64) + 1. - inner(&obs, s, s, 64)).abs() < 1e-9);
        let cap = |n| (((mean * mean + a * a * var(n)).sqrt() - mean) / 4.).min(-b / 2.);
        let (mut lo, mut hi) = (0, 65536);
        while hi - lo > 1 {
            let mid = (hi + lo) / 2;
            if cap(mid) < 3. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        assert!(cap(lo) < 3. && cap(hi) >= 3.);
        println!(
            "CAP d={d} values={:?} first={hi} prev={} now={}",
            [64, 4096, 16384, 65536].map(cap),
            cap(lo),
            cap(hi)
        );
    }
}

#[test]
fn retention_receipt_settlement() {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    let mean = a + b;
    let base = stable_variance(&observation_channels(1));
    for e in [0., 0.1, 0.25, 0.5] {
        let obs = receipt_channels(0, Some([e; 2]));
        let (q, delta) = best_counter(&obs);
        let var = stable_variance(&obs);
        for n in [64, 1024, 4096, 16384] {
            if e == 0.5 {
                assert!((base(n) - var(n)).abs() < 1e-8);
            }
            let upper = (((mean * mean + a * a * var(n)).sqrt() - mean) / 4.).min(-b / 2.);
            let lower = transfer_gain(n, q, delta, a, b);
            assert!(lower >= -1e-9 && lower <= upper + 1e-9);
            println!("SETTLE e={e} n={n} q={q} lower={lower:.6} upper={upper:.6}");
        }
    }
}

fn pair_error(pairs: usize) -> [f64; 2] {
    let shared = count_law(pairs, 2. / 3.);
    let reset = count_law(pairs, 0.5);
    let mut error = [0.; 2];
    for (&s, &r) in shared.iter().zip(&reset) {
        if s >= r {
            error[1] += r;
        } else {
            error[0] += s;
        }
    }

    error
}
#[test]
fn retention_receipt_pairs() {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    for high in 0..=1 {
        let mut state = 0;
        let mut cost = 0;
        for i in 0..4 {
            let table = [0, 1, 0, 1, 0];
            let root = compact_sampler(if i == 3 { Some(&table) } else { None });
            let (out, price) = charge(root, state, if i == 1 { high } else { 0 });
            state = out;
            cost += price;
        }
        assert_eq!(state as usize, high);
        println!("PARITY high={high} cost={cost} ceiling={}", -b / 2.);
    }
    for pairs in [1, 16, 64, 128, 256] {
        let error = pair_error(pairs);
        if pairs == 1 {
            assert!((error[0] - 1. / 3.).abs() < 1e-10 && (error[1] - 0.5).abs() < 1e-10);
        }
        let obs = receipt_channels(0, Some(error));
        let (q, delta) = best_counter(&obs);
        let gain = transfer_gain(16384, q, delta, a, b);
        assert!(gain >= -1e-9 && gain <= -b / 2. + 1e-9);
        println!(
            "PAIR_VALUE pairs={pairs} error={error:?} q={q} gain={gain:.6} after={:.6}",
            gain - 3.
        );
    }
}

#[test]
fn retention_receipt_optional() {
    let v = alternatives();
    let switch = observation_channels(0).map(|rows| rows.into_iter().find(|r| r.0 == 1).unwrap().1);
    let [a, b] = [0., 0.5].map(|h| feedback(h, v, switch, 64).0);
    assert!(a + b > 0.);
    for pairs in [0, 64, 128, 256] {
        let n = if pairs == 0 { 65536 } else { 16384 };
        let noise = (pairs > 0).then(|| pair_error(pairs));
        let (q, delta) = best_counter(&receipt_channels(0, noise));
        let free = transfer_gain(n, q, delta, a, b);
        let lo = count_law(n, q - delta);
        let hi = count_law(n, q + delta);
        let iid = count_law(n, q);
        let optional = |a: f64, b: f64, fee: f64| {
            let mut sent = 0.;
            let mut net = 0.;
            for k in 0..iid.len() {
                let stable = 0.25 * (lo[k] + hi[k]);
                let redraw = 0.5 * iid[k];
                let mass = stable + redraw;
                let saving = -a * stable - b * redraw - fee * mass;
                if saving > 0. {
                    sent += mass;
                    net += saving;
                }
            }

            (sent, net)
        };
        let mut last = 1.;
        for fee in [0., 3., 47.] {
            let (sent, net) = optional(a, b, fee);
            assert!(sent <= last + 1e-9 && net + 1e-9 >= free - fee && net <= free + 1e-9);
            if fee == 0. {
                assert!((free - net).abs() < 1e-9);
            }
            if fee > -b {
                assert_eq!(sent, 0.);
            }
            last = sent;
            println!(
                "OPTIONAL pairs={pairs} fee={fee} sent={sent:.6} net={net:.6} always={:.6}",
                free - fee
            );
        }
        if pairs >= 128 {
            let fixed = duration_values(&lo, &hi, &iid, a, b);
            println!("DURATION pairs={pairs} fixed={fixed:?}");
        }
        for redraw in [0., 0.1, 0.5] {
            let mut weight = 1.;
            let mut total = 0.;
            let mut best = (0, 0., 0.);
            let mut first = None;
            for m in 1..=32 {
                total += weight;
                weight *= 1. - redraw;
                let mean = (m as f64 - total) * (a + b) / 2.;
                let x = total * a + mean;
                let y = total * b + mean;
                assert_eq!(optional(x, y, 47. * m as f64).0, 0.);
                let (sent, net) = optional(x, y, 47.);
                if redraw == 0. {
                    assert!((net - m as f64 * optional(a, b, 47. / m as f64).1).abs() < 1e-8);
                }
                if net > 1e-9 && net > best.2 {
                    first.get_or_insert(m);
                    best = (m, sent, net);
                }
            }
            println!("REUSE pairs={pairs} redraw={redraw} first={first:?} best={best:?}");
        }
    }
}

fn duration_values(lo: &[f64], hi: &[f64], iid: &[f64], a: f64, b: f64) -> f64 {
    let mut u = 0.;
    let mut v = 0.;
    for k in 0..iid.len() {
        let stable = (lo[k] + hi[k]) / 2.;
        if stable >= iid[k] {
            u += stable;
            v += iid[k];
        }
    }
    let p = (u + v) / 2.;
    let disagreement =
        [0.1, 0.5].map(|r| (1. - r) * (u * (1. - u) + v * (1. - v)) + 2. * r * p * (1. - p));
    let samples = [0, 4, 16, 64];
    let mut histories = vec![];
    for (j, n) in samples.into_iter().enumerate() {
        let [slow, fast] = disagreement.map(|d| count_law(n, d));
        for k in 0..=n {
            histories.push((j, [slow[k], fast[k]]));
        }
    }
    let mut learned = [[0.; 2]; 4];
    let mut fixed = [0.; 32];
    let mut realized = [[0.; 2]; 3];
    let mut sent = [0.; 3];
    let mut periods = [0.; 3];
    for k in 0..iid.len() {
        let stable = 0.25 * (lo[k] + hi[k]);
        let redraw = 0.5 * iid[k];
        let mass = stable + redraw;
        if mass == 0. {
            continue;
        }
        let first = -a * stable - b * redraw;
        let cold = -(a + b) * mass / 2.;
        let mut w = [1.; 2];
        let mut value = [-47. * mass; 2];
        let mut choices = [[0.; 2]; 32];
        let mut best = [(0., 0, [0.; 2]); 3];
        for (i, total) in fixed.iter_mut().enumerate() {
            for j in 0..2 {
                value[j] += cold + w[j] * (first - cold);
                w[j] *= [0.9, 0.5][j];
            }
            choices[i] = value;
            *total += value[0].max(0.);
            for (j, score) in [value[0], value[1], (value[0] + value[1]) / 2.]
                .into_iter()
                .enumerate()
            {
                if score > best[j].0 {
                    best[j] = (score, i + 1, value);
                }
            }
        }

        // Joint masses avoid dividing by a tiny history probability.
        for &(j, prob) in &histories {
            let mut selected = [0.; 2];
            for pay in &choices {
                let joint = [pay[0] * prob[0], pay[1] * prob[1]];
                if joint[0] + joint[1] > selected[0] + selected[1] {
                    selected = joint;
                }
            }
            for h in 0..2 {
                learned[j][h] += selected[h];
            }
        }
        for (j, (_, n, pay)) in best.into_iter().enumerate() {
            if n > 0 {
                sent[j] += mass;
                periods[j] += mass * n as f64;
                for h in 0..2 {
                    realized[j][h] += pay[h];
                }
            }
        }
    }
    let base = fixed.into_iter().fold(0., f64::max);
    assert!(realized[0][0] + 1e-9 >= base);
    for j in 0..3 {
        assert!(realized[2].iter().sum::<f64>() + 1e-9 >= realized[j].iter().sum::<f64>());
        let length = if sent[j] > 0. {
            periods[j] / sent[j]
        } else {
            0.
        };
        println!(
            "LENGTH model={j} sent={} length={length} pay={:?}",
            sent[j], realized[j]
        );
    }
    let oracle = (realized[0][0] + realized[1][1]) / 2.;
    let prior = (realized[2][0] + realized[2][1]) / 2.;
    let mut last = prior;
    for (n, pay) in samples.into_iter().zip(learned) {
        let mean = (pay[0] + pay[1]) / 2.;
        if n == 0 {
            assert!((mean - prior).abs() < 1e-9);
        }
        assert!(mean + 1e-9 >= last && mean <= oracle + 1e-9);
        println!(
            "LEARN n={n} disagreement={disagreement:?} pay={pay:?} mean={mean} oracle={oracle}"
        );
        last = mean;
    }
    base
}

#[path = "b39_sequence.rs"]
mod sequence;
