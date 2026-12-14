use super::*;

pub(super) const VALUES: [[f64; 2]; 2] = [[291.07406, -6.59937], [213.56798, 24.83731]];
const GRID: usize = 2048;
const SPEEDS: [f64; 8] = [0., 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.05, 0.5];

fn advantage(rule: usize, j: usize) -> f64 {
    VALUES[rule][j] - VALUES[0][j]
}

#[derive(Clone, Copy, Debug, Default)]
struct Pick {
    rule: usize,
    record: bool,
}

#[derive(Clone, Copy)]
struct Move {
    lo: usize,
    hi: usize,
    frac: f64,
}
impl Move {
    fn new(q: f64, n: usize) -> Self {
        let x = q.clamp(0., 1.) * n as f64;
        Self {
            lo: x.floor() as usize,
            hi: x.ceil() as usize,
            frac: x - x.floor(),
        }
    }
    fn value(self, v: &[f64]) -> f64 {
        v[self.lo] + self.frac * (v[self.hi] - v[self.lo])
    }
    fn index(self) -> usize {
        if self.frac < 0.5 {
            self.lo
        } else {
            self.hi
        }
    }
}

struct Node {
    idle: Move,
    observed: [[(f64, Move); 2]; 2],
    gains: [f64; 2],
}

fn nodes(h: f64, n: usize) -> Vec<Node> {
    (0..=n)
        .map(|i| {
            let q = i as f64 / n as f64;
            let prediction = |p| Move::new(predict(p, h), n);
            let observed = [0, 1].map(|r| {
                Contract {
                    net: VALUES[r],
                    exit: EXIT_PROBS[r],
                }
                .posterior(q)
                .map(|(w, p)| (w, prediction(p)))
            });
            let gains = [0, 1].map(|r| (1. - q) * advantage(r, 0) + q * advantage(r, 1));
            Node {
                idle: prediction(q),
                observed,
                gains,
            }
        })
        .collect()
}

struct Plan {
    rows: Vec<Vec<Pick>>,
    bounds: Vec<f64>,
}

fn plan21(graph: &[Node], fee: f64, horizon: usize) -> Plan {
    let mut prev = vec![0.; graph.len()];
    let mut rows = Vec::new();
    let mut bounds = Vec::new();
    for _ in 0..horizon {
        let mut next = Vec::with_capacity(graph.len());
        let mut row = Vec::with_capacity(graph.len());
        for node in graph {
            let r = usize::from(node.gains[1] > 0.);
            let mut value = node.gains[r] + node.idle.value(&prev);
            let mut pick = Pick {
                rule: r,
                record: false,
            };
            for rule in 0..2 {
                let [(a, x), (b, y)] = node.observed[rule];
                let paid = node.gains[rule] - fee + a * x.value(&prev) + b * y.value(&prev);
                if paid > value + 1e-10 {
                    value = paid;
                    pick = Pick { rule, record: true };
                }
            }
            row.push(pick);
            next.push(value);
        }
        bounds.push(next[graph.len() / 2]);
        rows.push(row);
        prev = next;
    }
    Plan { rows, bounds }
}

#[derive(Default)]
struct Ledger {
    net: f64,
    records: f64,
    flips: f64,
    resumes: f64,
    cautious: f64,
    stops: f64,
}

// Last rule and recording phase are evaluation tags only, never policy inputs.
// Phase 0 is untouched, 1 just recorded, 2 paused after a record.
fn replay21(plan: &Plan, graph: &[Node], h: f64, fee: f64, t: usize) -> Ledger {
    let mut mass = vec![[[0.; 2]; 6]; graph.len()];
    mass[graph.len() / 2][0] = [0.5, 0.5];
    let mut stats = Ledger::default();
    let mut next = mass.clone();
    for (round, row) in plan.rows[..t].iter().rev().enumerate() {
        next.fill([[0.; 2]; 6]);
        let mut total = 0.;
        for (i, states) in mass.iter().enumerate() {
            let Pick { rule, record } = row[i];
            for (tag, &[a, b]) in states.iter().enumerate() {
                let w = a + b;
                if w == 0. {
                    continue;
                }
                total += w;
                let phase = tag % 3;
                stats.net += a * advantage(rule, 0) + b * advantage(rule, 1);
                if rule == 1 {
                    stats.cautious += w;
                }
                if round > 0 && tag / 3 != rule {
                    stats.flips += w;
                }
                let mut send = |to: Move, p: usize, weights| {
                    let out = &mut next[to.index()][3 * rule + p];
                    let [lo, hi] = change(weights, h);
                    out[0] += lo;
                    out[1] += hi;
                };
                if record {
                    stats.net -= fee * w;
                    stats.records += w;
                    if phase == 2 {
                        stats.resumes += w;
                    }
                    let [x, y] = EXIT_PROBS[rule];
                    send(
                        graph[i].observed[rule][0].1,
                        1,
                        [a * (1. - x), b * (1. - y)],
                    );
                    send(graph[i].observed[rule][1].1, 1, [a * x, b * y]);
                } else {
                    if phase == 1 {
                        stats.stops += w;
                    }
                    send(graph[i].idle, if phase == 0 { 0 } else { 2 }, [a, b]);
                }
            }
        }
        assert!((total - 1.).abs() < 1e-8);
        std::mem::swap(&mut mass, &mut next);
    }
    assert!(stats.net <= plan.bounds[t - 1] + 1e-6);
    stats
}

#[test]
fn contract_policy() {
    ablations();
    for h in SPEEDS {
        let graph = nodes(h, GRID);
        for fee in [16., 36., 80.] {
            let plan = plan21(&graph, fee, 256);
            assert!(plan.rows[0].iter().all(|a| !a.record));
            for t in [128, 256] {
                let upper = plan.bounds[t - 1];
                assert!(upper >= 0. && upper <= t as f64 * advantage(1, 1) / 2. + 1e-7);
                let s = replay21(&plan, &graph, h, fee, t);
                if h == 0.5 {
                    assert_eq!(s.records, 0.);
                }
                println!("BOOK21 h={h} fee={fee} t={t} upper={upper:.5} net={:.5} records={:.4} flips={:.4} resume={:.4} stops={:.4} cautious={:.4}",s.net,s.records,s.flips,s.resumes,s.stops,s.cautious);
            }
        }
    }
}

// Columns are: paid retry only, either paid rule, either rule after stopping.
fn irrevocable(graph: &[Node], h: f64, fee: f64) -> Vec<[f64; 3]> {
    let size = graph.len() - 1;
    let mut prev = vec![vec![0.; size + 1]; 4];
    let mut next = prev.clone();
    let mut bounds = vec![];
    let mut frozen = [0.; 2];
    for _ in 1..=256 {
        frozen = change(frozen, h);
        for j in 0..2 {
            frozen[j] += advantage(1, j);
        }
        for (i, node) in graph.iter().enumerate() {
            let q = i as f64 / size as f64;
            let locked = ((1. - q) * frozen[0] + q * frozen[1]).max(0.);
            let idle = node.gains[1].max(0.) + node.idle.value(&prev[3]);
            next[3][i] = idle;
            for j in 0..3 {
                let mut best = if j == 2 { idle } else { locked };
                for r in 0..=usize::from(j > 0) {
                    let [(a, x), (b, y)] = node.observed[r];
                    best = best
                        .max(node.gains[r] - fee + a * x.value(&prev[j]) + b * y.value(&prev[j]));
                }
                next[j][i] = best;
            }
        }
        bounds.push([0, 1, 2].map(|j| next[j][size / 2]));
        std::mem::swap(&mut prev, &mut next);
    }
    bounds
}

fn ablations() {
    for size in [GRID, 8192] {
        for (h, fee) in [(0.001, 16.), (0.001, 36.), (0.0025, 16.)] {
            let graph = nodes(h, size);
            let plan = plan21(&graph, fee, 256);
            let bounds = irrevocable(&graph, h, fee);
            for t in [128, 256] {
                let [a, b, c] = bounds[t - 1];
                let d = plan.bounds[t - 1];
                let s = replay21(&plan, &graph, h, fee, t);
                assert!(a <= b + 1e-7 && b <= c + 1e-7 && c <= d + 1e-7);
                println!("ABL21 grid={size} h={h} fee={fee} t={t} bounds={:.4?} net={:.4} restart_value={:.4} resumes={:.4}",[a,b,c,d],s.net,(s.net-c).max(0.),s.resumes);
            }
            if size == GRID {
                for remaining in [256, 128, 64, 16, 1] {
                    let mut last = None;
                    let mut edges = vec![];
                    for (i, pick) in plan.rows[remaining - 1].iter().enumerate() {
                        let code = 2 * pick.rule + usize::from(pick.record);
                        if last != Some(code) {
                            edges.push((i, code));
                            last = Some(code);
                        }
                    }
                    println!("EDGE21 h={h} fee={fee} left={remaining} starts={edges:?}");
                }
            }
        }
    }
}
