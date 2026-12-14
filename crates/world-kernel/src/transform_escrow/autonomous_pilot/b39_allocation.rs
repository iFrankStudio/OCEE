use super::*;

#[derive(Clone, Copy)]
struct Decision {
    value: f64,
    id: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Before,
    After,
}

struct Node {
    phase: Phase,
    next: [usize; 2],
}

fn choose(
    nodes: &mut Vec<Node>,
    phase: Phase,
    p: f64,
    fee: f64,
    stop: Decision,
    children: [Decision; 2],
) -> Decision {
    let same = 2. / 3. - p / 6.;
    let value = (1. - same) * children[0].value + same * children[1].value - fee;
    if value <= stop.value {
        return stop;
    }
    nodes.push(Node {
        phase,
        next: children.map(|d| d.id),
    });
    Decision {
        value,
        id: nodes.len() + 1,
    }
}

fn allocate(fee: f64) -> (Decision, Vec<Node>) {
    plan_risk(fee, 0.05)
}

fn plan_risk(fee: f64, risk: f64) -> (Decision, Vec<Node>) {
    let empty = Decision { value: 0., id: 0 };
    let mut pre = [[empty; 17]; 17];
    let mut nodes = Vec::new();
    for n in (0..=16).rev() {
        for k in 0..=n {
            let old = 1. / (1. + 2f64.powi(k as i32) * (2f64 / 3.).powi(n as i32));
            let prior = old + (1. - 2. * old) * risk;
            let cap = (16 - n).min(4);
            let mut post = [[empty; 5]; 5];
            for i in (0..=cap).rev() {
                for j in 0..=i {
                    let p = prior
                        / (prior + (1. - prior) * 2f64.powi(j as i32) * (2f64 / 3.).powi(i as i32));
                    let v = 117500. * (1. - p) - 77120000. / 90. * p;
                    let stop = Decision {
                        value: v.max(0.),
                        id: usize::from(v > 0.),
                    };
                    post[i][j] = if i == cap {
                        stop
                    } else {
                        choose(
                            &mut nodes,
                            Phase::After,
                            p,
                            fee,
                            stop,
                            [post[i + 1][j], post[i + 1][j + 1]],
                        )
                    };
                }
            }
            let wait = post[0][0];
            pre[n][k] = if n == 16 {
                wait
            } else {
                choose(
                    &mut nodes,
                    Phase::Before,
                    old,
                    fee,
                    wait,
                    [pre[n + 1][k], pre[n + 1][k + 1]],
                )
            };
        }
    }
    (pre[0][0], nodes)
}

struct Schedule {
    table: Vec<u8>,
    phases: Vec<Phase>,
}
impl Schedule {
    fn encode(&mut self, nodes: &[Node], id: usize) -> u8 {
        if id < 2 {
            return id as u8;
        }
        let node = &nodes[id - 2];
        let [diff, same] = node.next.map(|child| self.encode(nodes, child));
        for (i, &phase) in self.phases.iter().enumerate() {
            let at = 2 + 5 * i;
            if phase == node.phase && self.table[at..at + 2] == [same, diff] {
                return at as u8;
            }
        }
        let code = self.table.len();
        self.table.extend([same, diff, same, diff, same]);
        self.phases.push(node.phase);
        assert!(self.table.len() <= 257);
        code as u8
    }
}

fn measure(fee: i64, full: bool) -> i64 {
    let (initial, nodes) = allocate(fee as f64);
    let mut schedule = Schedule {
        table: vec![0, 1],
        phases: vec![],
    };
    let start = schedule.encode(&nodes, initial.id);
    let roots = [
        compact_sampler(None),
        compact_sampler(Some(&schedule.table)),
    ];
    let ps = roots
        .each_ref()
        .map(|r| [8, 120].map(|x| isolated(r.clone(), x)));
    for id in (2..schedule.table.len()).step_by(5) {
        for mask in 0..16usize {
            let mut state = id as u8;
            for i in 0..4 {
                state = transition(&ps[usize::from(i == 3)], state, (mask >> i) & 1);
            }
            assert_eq!(state, schedule.table[id + (mask.count_ones() as usize) % 2]);
        }
    }
    let mut cost = None;
    for scenario in 0..if full { 3 } else { 1 } {
        let (mut state, mut id) = (start, initial.id);
        let (mut before, mut after) = (0, 0);
        while state >= 2 {
            let phase = schedule.phases[(usize::from(state) - 2) / 5];
            let node = &nodes[id - 2];
            assert!(phase == node.phase);
            let same = if phase == Phase::Before {
                assert_eq!(after, 0);
                before += 1;
                scenario != 1
            } else {
                after += 1;
                scenario == 2
            };
            assert!(before + after <= 16 && after <= 4);
            let mut paid = 0;
            for (i, x) in [0, usize::from(same), 0, 1].into_iter().enumerate() {
                let slot = usize::from(i == 3);
                let (out, delta) = charge(roots[slot].clone(), state, x);
                assert_eq!(out, transition(&ps[slot], state, x));
                paid += delta;
                state = out;
            }
            assert_eq!(*cost.get_or_insert(paid), paid);
            id = node.next[usize::from(same)];
            if !full {
                break;
            }
        }
        if full {
            assert_eq!(id, state as usize);
            assert_eq!(state, u8::from(scenario == 2));
            assert_eq!(after > 0, scenario != 1);
        }
        println!("ALLOC fee={fee} real={} nodes={} value={} scenario={scenario} before={before} after={after} state={state}",cost.unwrap(),schedule.phases.len(),initial.value);
    }
    cost.unwrap()
}

#[test]
fn allocation_price() {
    assert!((allocate(204.).0.value - 1416.81780064).abs() < 1e-6);
    let mut fee = 204;
    for _ in 0..5 {
        let actual = measure(fee, false);
        if fee == actual {
            return;
        }
        fee = actual;
    }
    panic!("no self-consistent price");
}

#[test]
fn allocation_native() {
    assert!((allocate(235.).0.value - 1199.08689634131).abs() < 1e-6);
    assert_eq!(measure(235, true), 235);
}
// Propagate identical observed paths under all four latent type pairs.
// Posterior learning sees the receipts only, never the two latent bits.
#[derive(Clone, Copy)]
struct Path {
    prob: [f64; 4],
    before: usize,
    after: usize,
}

fn forward(nodes: &[Node], id: usize, path: Path, report: &mut Report) {
    if id < 2 {
        report.add(path, id == 1);
        return;
    }
    let node = &nodes[id - 2];
    let mut next = path;
    if node.phase == Phase::Before {
        assert_eq!(path.after, 0);
        next.before += 1;
    } else {
        next.after += 1;
    }
    assert!(next.before + next.after <= 16 && next.after <= 4);
    for same in 0..2 {
        for hidden in 0..4 {
            let reset = if node.phase == Phase::Before {
                hidden / 2
            } else {
                hidden % 2
            };
            let q = if reset == 0 { 2. / 3. } else { 0.5 };
            next.prob[hidden] = path.prob[hidden] * if same == 1 { q } else { 1. - q };
        }
        forward(nodes, node.next[same], next, report);
    }
}

#[derive(Default)]
struct Report {
    mass: [f64; 4],
    value: [f64; 4],
    purchases: [f64; 4],
    enable: [f64; 4],
    paths: usize,
    records: Vec<(Path, bool)>,
}
impl Report {
    fn add(&mut self, path: Path, on: bool) {
        self.paths += 1;
        self.records.push((path, on));
        for (i, w) in path.prob.into_iter().enumerate() {
            let pairs = (path.before + path.after) as f64;
            let reward = if on {
                self.enable[i] += w;
                [117500., -77120000. / 90.][i % 2]
            } else {
                0.
            };
            self.mass[i] += w;
            self.purchases[i] += w * pairs;
            self.value[i] += w * (reward - 235. * pairs);
        }
    }
}

fn mixture(v: [f64; 4], risk: f64) -> f64 {
    ((1. - risk) * (v[0] + v[3]) + risk * (v[1] + v[2])) / 2.
}

#[test]
fn allocation_exposure() {
    let (initial, nodes) = allocate(235.);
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
    for m in report.mass {
        assert!((m - 1.).abs() < 1e-9);
    }
    assert!((mixture(report.value, 0.05) - initial.value).abs() < 1e-6);
    println!(
        "ALLOCATION_PATHS n={} payoffs={:?}",
        report.paths, report.value
    );
    for e in [0., 0.05, 0.1, 0.2, 0.5] {
        let payoff = mixture(report.value, e);
        let best = plan_risk(235., e).0.value;
        assert!(best + 1e-6 >= payoff && best >= 0.);
        println!(
            "EXPOSURE14 risk={e} net={payoff} pairs={} on={} known={best}",
            mixture(report.purchases, e),
            mixture(report.enable, e)
        );
    }
}

fn reuse(prob: [f64; 4], baseline: f64) -> (f64, f64, f64) {
    let mass = mixture(prob, 0.05);
    if mass == 0. {
        return (0., 0.05, 0.);
    }
    let risk = 0.05 * mixture(prob, 0.1) / mass;
    let optimized = plan_risk(235., risk).0.value;
    (mass, risk, mass * (optimized - baseline))
}

#[test]
fn allocation_reuse() {
    let (initial, nodes) = allocate(235.);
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
    let mut enabled = [[0.; 4]; 2];
    let mut counts = [[0.; 4]; 5];
    let (mut full, mut mean, mut stale) = (0., 0., 0.);
    let (mut low, mut high) = (1f64, 0f64);
    for (path, on) in report.records {
        let (mass, risk, value) = reuse(path.prob, initial.value);
        if path.after == 0 {
            assert!((risk - 0.05).abs() < 1e-10);
            stale += mass;
        }
        low = low.min(risk);
        high = high.max(risk);
        mean += mass * risk;
        full += value;
        for (i, x) in path.prob.into_iter().enumerate() {
            enabled[usize::from(on)][i] += x;
            counts[path.after][i] += x;
        }
    }
    assert!((mean - 0.05).abs() < 1e-9);
    let compressed = |groups: &[[f64; 4]]| {
        groups
            .iter()
            .map(|g| reuse(*g, initial.value).2)
            .sum::<f64>()
    };
    let choice = compressed(&enabled);
    let duration = compressed(&counts);
    let perfect = (plan_risk(235., 0.).0.value + plan_risk(235., 0.1).0.value) / 2. - initial.value;
    assert!(
        choice >= -1e-7
            && duration >= -1e-7
            && full + 1e-7 >= choice.max(duration)
            && full <= perfect + 1e-7
    );
    println!("REUSE stale={stale} range={low}..{high} choice={choice} duration={duration} full={full} perfect={perfect}");
}

// The value above the frozen action is convex in the likelihood ratio,
// zero at one. Bound it on each rounding interval using its endpoints.
fn history_bounds(
    groups: &[[f64; 4]],
    values: &mut std::collections::BTreeMap<i32, f64>,
) -> Vec<(f64, f64)> {
    let step = 0.00025;
    let mut kernel = std::collections::BTreeMap::new();
    for &p in groups {
        let a = mixture(p, 0.);
        if a == 0. {
            continue;
        }
        let key = ((mixture(p, 0.1) / a).ln() / step).round() as i32;
        *kernel.entry(key).or_insert(0.) += a;
    }
    let lo = *kernel.keys().next().unwrap();
    let width = (*kernel.keys().last().unwrap() - lo) as usize;
    let mut dist = vec![1.];
    let mut result = vec![];
    for n in 1..=64 {
        let mut next = vec![0.; dist.len() + width];
        for (key, w) in &kernel {
            for (x, p) in next[(*key - lo) as usize..].iter_mut().zip(&dist) {
                *x += w * p;
            }
        }
        dist = next;
        if !matches!(n, 1 | 4 | 16 | 64) {
            continue;
        }
        assert!((dist.iter().sum::<f64>() - 1.).abs() < 1e-9);
        let mut lower = 0.;
        let mut upper = 0.;
        for (i, &p) in dist.iter().enumerate() {
            if p == 0. {
                continue;
            }
            let center = n * lo + i as i32;
            // Round the bounds outwards to a coarser memoization grid.
            let a = (center - (n + 1) / 2).div_euclid(8);
            let b = (center + (n + 1) / 2 + 7).div_euclid(8);
            let [l, h] = [a, b].map(|index| {
                *values.entry(index).or_insert_with(|| {
                    let ratio = (8. * step * f64::from(index)).exp();
                    let risk = 0.1 * ratio / (1. + ratio);
                    let frozen = 2758.9372852154065 - 31197.0077774833 * risk;
                    (plan_risk(235., risk).0.value - frozen).max(0.) * (1. + ratio) / 2.
                })
            });
            if a > 0 || b < 0 {
                lower += p * l.min(h);
            }
            upper += p * l.max(h);
        }
        result.push((lower, upper));
    }
    result
}

#[test]
fn allocation_histories() {
    let (initial, nodes) = allocate(235.);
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
    let mut full = Vec::new();
    let mut action = [[0.; 4]; 2];
    let mut flag = [[0.; 4]; 2];
    let mut duration = [[0.; 4]; 5];
    for (path, on) in report.records {
        let p = path.prob;
        let high = mixture(p, 0.1) > mixture(p, 0.) + 1e-15;
        full.push(p);
        for i in 0..4 {
            action[usize::from(on)][i] += p[i];
            flag[usize::from(high)][i] += p[i];
            duration[path.after][i] += p[i];
        }
    }
    let mut memo = std::collections::BTreeMap::new();
    for (label, groups) in [
        ("all", full.as_slice()),
        ("action", &action[..]),
        ("flag", &flag[..]),
        ("duration", &duration[..]),
    ] {
        let bounds = history_bounds(groups, &mut memo);
        if label == "all" {
            assert!(bounds[0].0 <= 0.01288031 && bounds[0].1 >= 0.01288030);
        }
        println!("HISTORIES {label} {bounds:?}");
    }
}

// Enumerate the same stopped paths with the actual VM edge outputs.
// The low-frequency terminal symbols occupy codes above all live states.
fn tagged_paths(
    edges: &[[u8; 2]],
    start: u8,
    prob: [f64; 4],
    schedule: &Schedule,
    groups: &mut [[f64; 4]],
) -> usize {
    let index = usize::from(start - 2) / 5;
    let mut leaves = 0;
    for same in 0..2 {
        let next = edges[index][same];
        let mut child = prob;
        for (i, w) in child.iter_mut().enumerate() {
            let kind = if schedule.phases[index] == Phase::Before {
                i / 2
            } else {
                i % 2
            };
            let m = if kind == 0 { 2. / 3. } else { 0.5 };
            *w *= if same == 1 { m } else { 1. - m };
        }
        if usize::from(next) >= schedule.table.len() {
            for (v, w) in groups[usize::from(next) - schedule.table.len()]
                .iter_mut()
                .zip(child)
            {
                *v += w;
            }
            leaves += 1;
        } else {
            leaves += tagged_paths(edges, next, child, schedule, groups);
        }
    }
    leaves
}

fn terminal_table() -> (Schedule, u8, Vec<u8>, Vec<u8>) {
    terminal_table_for(0.05)
}

fn terminal_table_for(risk: f64) -> (Schedule, u8, Vec<u8>, Vec<u8>) {
    let (initial, nodes) = plan_risk(235., risk);
    terminal_edges(initial, &nodes)
}

fn terminal_edges(initial: Decision, nodes: &[Node]) -> (Schedule, u8, Vec<u8>, Vec<u8>) {
    let mut schedule = Schedule {
        table: vec![0, 1],
        phases: vec![],
    };
    let start = schedule.encode(nodes, initial.id);
    let mut tagged = schedule.table.clone();
    let mut terminals = Vec::new();
    for base in (2..tagged.len()).step_by(5) {
        for parity in 0..2 {
            let action = tagged[base + parity];
            if action >= 2 {
                continue;
            }
            let code = u8::try_from(tagged.len() + terminals.len()).unwrap();
            terminals.push(action);
            for h in (parity..5).step_by(2) {
                tagged[base + h] = code;
            }
        }
    }
    (schedule, start, tagged, terminals)
}

#[test]
fn allocation_tags() {
    let (schedule, start, tagged, terminals) = terminal_table();
    let (initial, nodes) = allocate(235.);
    let old = compact_sampler(Some(&schedule.table));
    let new = compact_sampler(Some(&tagged));
    let ps = [8, 120].map(|fee| isolated(new.clone(), fee));
    let mut measured = [false; 2];
    let mut edges = vec![[0; 2]; schedule.phases.len()];
    for base in (2..tagged.len()).step_by(5) {
        for h in 0..=4 {
            let x = usize::from(h == 4);
            let input = (base + h - x) as u8;
            let out = transition(&ps, input, x);
            let action = schedule.table[base + h];
            if action >= 2 {
                assert_eq!(out, action);
            } else {
                assert_eq!(terminals[usize::from(out) - tagged.len()], action);
                if !measured[action as usize] {
                    let (a, price) = charge(old.clone(), input, x);
                    let (b, updated) = charge(new.clone(), input, x);
                    assert_eq!((a, b, price), (action, out, updated));
                    measured[action as usize] = true;
                    println!("TAG_PRICE action={a} symbol={b} fee={price}");
                }
            }
            let dest = &mut edges[(base - 2) / 5][usize::from(h % 2 == 0)];
            if h > 1 {
                assert_eq!(*dest, out);
            }
            *dest = out;
        }
    }
    assert_eq!(measured, [true, true]);
    let mut groups = vec![[0.; 4]; terminals.len()];
    let count = tagged_paths(&edges, start, [1.; 4], &schedule, &mut groups);
    let mut aggregate = [[0.; 4]; 2];
    for (g, &act) in groups.iter().zip(&terminals) {
        for i in 0..4 {
            aggregate[act as usize][i] += g[i];
        }
    }
    let mut check = Report::default();
    forward(
        &nodes,
        initial.id,
        Path {
            prob: [1.; 4],
            before: 0,
            after: 0,
        },
        &mut check,
    );
    assert_eq!(count, check.paths);
    for i in 0..4 {
        assert!((check.enable[i] - aggregate[1][i]).abs() < 1e-9);
    }
    let bounds = history_bounds(&groups, &mut std::collections::BTreeMap::new());
    println!(
        "TAGGED leaves={count} symbols={} bounds={bounds:?}",
        groups.len()
    );
}

#[path = "b39_retention.rs"]
mod retention;
