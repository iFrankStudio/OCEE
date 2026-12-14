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

const KEEP: u8 = 254;
const SWITCH_RULE: u8 = 255;
const LIMITS: [(i16, i16); 4] = [(4, 8), (4, 12), (8, 12), (8, 16)];

fn code(score: i16, l: i16, u: i16) -> u8 {
    if score <= -l {
        KEEP
    } else if score >= u {
        SWITCH_RULE
    } else {
        ((score + l - 1) * 2).try_into().unwrap()
    }
}

fn decision_vm(table: &[u8]) -> Program {
    let mut root = end_program(true);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    plan.instructions
        .iter_mut()
        .find(|x| x.id == 23)
        .unwrap()
        .op = literal(table);
    root.validate().unwrap();
    root
}

fn stop_table(l: i16, u: i16) -> Vec<u8> {
    weighted(l, u, 4)
}
fn weighted(l: i16, u: i16, penalty: i16) -> Vec<u8> {
    (-l + 1..u)
        .flat_map(|s| [code(s - penalty, l, u), code(s + 1, l, u)])
        .collect()
}

#[test]
fn contract_policy_meter() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (flag, base) = native(&raw, end_program(false), 120, &[10]);
    assert_eq!(flag, [1]);
    for ((l, u), tariff) in LIMITS.into_iter().zip(TARIFFS) {
        let table = stop_table(l, u);
        let root = decision_vm(&table);
        let vm = isolated(root.clone(), 120);
        for s in -l + 1..u {
            for x in [0, 1, 2, 4, 6, 8, 10] {
                let next = s + if x == 10 { 1 } else { -4 };
                let out = isolated_bytes(&vm, &[x, code(s, l, u)]);
                assert_eq!(out[0], u8::from(x == 10));
                match out[1] {
                    KEEP => assert!(next <= -l),
                    SWITCH_RULE => assert!(next >= u),
                    id => assert_eq!(i16::from(id) / 2 - l + 1, next),
                }
            }
        }
        let mut price = None;
        for (s, x, end) in [(u - 1, 10, SWITCH_RULE), (1 - l, 8, KEEP)] {
            let (out, paid) = native(&raw, root.clone(), 120, &[x, code(s, l, u)]);
            assert_eq!(out, [u8::from(x == 10), end]);
            assert_eq!(*price.get_or_insert(paid), paid);
        }
        if (l, u) == LIMITS[0] {
            for (terminal, expected) in [(10, SWITCH_RULE), (0, KEEP)] {
                let mut state = code(0, l, u);
                for _ in 0..u {
                    let (out, paid) = native(&raw, root.clone(), 120, &[terminal, state]);
                    assert_eq!(Some(paid), price);
                    state = out[1];
                    if state >= KEEP {
                        break;
                    }
                }
                assert_eq!(state, expected);
            }
        }
        let paid = price.unwrap();
        assert_eq!((paid, base), (tariff, 44));
        println!(
            "METER21 l={l} u={u} bytes={} base={base} paid={paid} extra={}",
            table.len(),
            paid - base
        );
    }
}

const TARIFFS: [i64; 4] = [71, 72, 74, 75];

#[derive(Default, Clone, Copy, Debug)]
struct Outcome {
    switched_last_exit: f64,
    gross: f64,
    records: f64,
    switched: f64,
}
impl Outcome {
    fn net(self, price: i64) -> f64 {
        self.gross - price as f64 * self.records
    }
}

// Active byte codes index the same transition table executed by the VM.
fn stopped(table: &[u8], initial: u8, h: f64) -> [Outcome; 2] {
    let keep = table.len() / 2;
    let switch = keep + 1;
    let mut mass = vec![[0.; 2]; keep + 2];
    let mut next = mass.clone();
    mass[initial as usize / 2] = [0.5, 0.5];
    let mut result = [Outcome::default(); 2];
    let mut score = Outcome::default();
    for t in 1..=256 {
        next.fill([0.; 2]);
        for (i, w) in mass.iter().enumerate() {
            if i >= keep {
                for j in 0..2 {
                    if i == switch {
                        score.gross += w[j] * advantage(1, j);
                    }
                    next[i][j] += w[j];
                }
            } else {
                score.records += w[0] + w[1];
                for flag in 0..=1 {
                    let dest = match table[2 * i + flag] {
                        KEEP => keep,
                        SWITCH_RULE => switch,
                        id => id as usize / 2,
                    };
                    for j in 0..2 {
                        let p = EXIT_PROBS[0][j];
                        next[dest][j] += w[j] * if flag == 1 { p } else { 1. - p };
                    }
                }
            }
        }
        for pair in &mut next {
            *pair = change(*pair, h);
        }
        std::mem::swap(&mut mass, &mut next);
        if t == 128 || t == 256 {
            assert!((mass.iter().flatten().sum::<f64>() - 1.).abs() < 1e-8);
            score.switched_last_exit = (0..2).map(|j| next[switch][j] * EXIT_PROBS[1][j]).sum();
            score.switched = mass[switch].iter().sum();
            result[t / 128 - 1] = score;
        }
    }
    result
}

#[test]
fn contract_policy_native_value() {
    for h in SPEEDS {
        let mut best = [[(f64::NEG_INFINITY, (0, 0, 0), Outcome::default()); 2]; 2];
        let mut original = [[f64::NEG_INFINITY; 2]; 2];
        for ((lo, up), price) in LIMITS.into_iter().zip(TARIFFS) {
            for l in 1..lo + up {
                let u = lo + up - l;
                for penalty in 2..=7 {
                    let results = stopped(&weighted(l, u, penalty), code(0, l, u), h);
                    for (j, out) in results.into_iter().enumerate() {
                        for (k, cost) in [price - 44, price].into_iter().enumerate() {
                            let net = out.net(cost);
                            if (lo, up, 4) == (l, u, penalty) {
                                original[j][k] = original[j][k].max(net);
                            }
                            if net > best[j][k].0 {
                                best[j][k] = (net, (l, u, penalty), out);
                            }
                        }
                    }
                }
            }
        }
        for (j, row) in best.iter().enumerate() {
            for (k, (net, rule, out)) in row.iter().enumerate() {
                assert!(*net >= original[j][k]);
                println!("STOP21 h={h} t={} tariff={k} original={:.4} best={net:.4} rule={rule:?} reads={:.4} switch={:.5} chosen={:.4}",128*(j+1),original[j][k],out.records,out.switched,net.max(0.));
            }
        }
    }
}

fn first_stop(l: i16, u: i16, h: f64, t: usize) -> [[f64; 2]; 2] {
    // Rows are decisions, columns are the true type of the following contract.
    let mut decided = [[0.; 2]; 2];
    let mut mass = vec![[0.; 2]; (l + u - 1) as usize];
    mass[(l - 1) as usize] = [0.5, 0.5];
    for _ in 1..t {
        let mut next = vec![[0.; 2]; mass.len()];
        for (i, pair) in mass.iter().enumerate() {
            for (shift, exit) in [(-4, false), (1, true)] {
                let signal = [0, 1].map(|j| {
                    let p = EXIT_PROBS[0][j];
                    pair[j] * if exit { p } else { 1. - p }
                });
                let after = change(signal, h);
                let dest = i as i16 + shift;
                let target = if dest < 0 {
                    &mut decided[0]
                } else if dest >= mass.len() as i16 {
                    &mut decided[1]
                } else {
                    &mut next[dest as usize]
                };
                for j in 0..2 {
                    target[j] += after[j];
                }
            }
        }
        mass = next;
    }
    let remaining = mass.iter().flatten().sum::<f64>();
    assert!((decided.iter().flatten().sum::<f64>() + remaining - 1.).abs() < 1e-8);
    decided
}

#[test]
fn contract_policy_link() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for (l, u, t, fee) in [(2, 14, 128, 28), (5, 15, 256, 30)] {
        let table = weighted(l, u, 4);
        let root = decision_vm(&table);
        for (x, target) in [(10, SWITCH_RULE), (1, KEEP)] {
            let mut id = code(0, l, u);
            let mut rounds = 0;
            while id < KEEP {
                let (out, paid) = native(&raw, root.clone(), 120, &[x, id]);
                assert_eq!(paid, 44 + fee);
                assert_eq!(out[0], u8::from(x == 10));
                id = out[1];
                rounds += 1;
                assert!(rounds <= u);
            }
            assert_eq!(id, target);
            assert_eq!(rounds, if x == 10 { u } else { (l + 3) / 4 });
            let retry = match id {
                KEEP => 2,
                SWITCH_RULE => 10,
                _ => unreachable!(),
            };
            let (decision, debit) =
                native(&raw, settlement(&event_table(10, retry)), 120, &[0, 1, 0]);
            assert_eq!(debit, 72);
            assert_eq!(decision, [1, if x == 10 { 10 } else { 2 }]);
            println!("LINK21 t={t} x={x} rounds={rounds} id={id} failed={decision:?}");
        }
        let counts = first_stop(l, u, 0.001, t);
        let switched = counts[1].iter().sum::<f64>();
        let score = stopped(&table, code(0, l, u), 0.001)[t / 128 - 1];
        let pending = 1. - counts.iter().flatten().sum::<f64>();
        assert!(switched <= score.switched + 1e-9 && score.switched <= switched + pending + 1e-9);
        println!(
            "ERROR21 t={t} joint={counts:.6?} precision={:.6} pending={pending:.6} slack={:.5}",
            counts[1][1] / switched,
            score.net(fee) / score.records
        );
    }
}

fn timer_vm() -> Program {
    let mut root = running(None);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    // Register 10 is constant one. Do not use the exit flag in register 13.
    plan.instructions
        .iter_mut()
        .find(|x| x.id == 22)
        .unwrap()
        .op = Op::Sub(21, 10);
    root.validate().unwrap();
    root
}

#[test]
fn contract_policy_clock() {
    let timer = timer_vm();
    let vm = isolated(timer.clone(), 120);
    for ticks in 1..=255 {
        for x in [0, 1, 2, 4, 6, 8, 10] {
            assert_eq!(
                isolated_bytes(&vm, &[x, ticks]),
                [u8::from(x == 10), ticks - 1]
            );
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let mut remaining = 3;
    for x in [10, 1, 10] {
        assert!(remaining > 0);
        let (out, paid) = native(&raw, timer.clone(), 120, &[x, remaining]);
        assert_eq!(out, [u8::from(x == 10), remaining - 1]);
        assert_eq!((base, paid), (44, 60));
        remaining = out[1];
        println!(
            "CLOCK21 remaining={remaining} base={base} paid={paid} extra={}",
            paid - base
        );
    }
    assert_eq!(remaining, 0);
    let (out, price) = native(
        &raw,
        decision_vm(&weighted(2, 14, 4)),
        120,
        &[10, code(0, 2, 14)],
    );
    assert_eq!(out, [1, code(1, 2, 14)]);
    assert_eq!(price, 72);
}

// A permanently frozen rule needs no clock. A pause keeps the option to act.
fn delayed(graph: &[Node], h: f64, fee: f64, clock: f64, horizon: usize) -> Vec<f64> {
    let size = graph.len() - 1;
    let mut prev = vec![0.; size + 1];
    let mut next = prev.clone();
    let mut locked = [0.; 2];
    let mut bounds = Vec::new();
    for _ in 0..horizon {
        locked = change(locked, h);
        for j in 0..2 {
            locked[j] += advantage(1, j);
        }
        for (i, node) in graph.iter().enumerate() {
            let q = i as f64 / size as f64;
            let freeze = ((1. - q) * locked[0] + q * locked[1]).max(0.);
            let pause = node.gains[1].max(0.) + node.idle.value(&prev) - clock;
            let mut best = freeze.max(pause);
            for r in 0..2 {
                let [(a, x), (b, y)] = node.observed[r];
                best = best.max(node.gains[r] - fee + a * x.value(&prev) + b * y.value(&prev));
            }
            next[i] = best;
        }
        bounds.push(next[size / 2]);
        std::mem::swap(&mut next, &mut prev);
    }
    bounds
}

#[test]
fn contract_policy_delay() {
    for h in [0.0005, 0.001, 0.0025, 0.005] {
        let graph = nodes(h, 4096);
        let fee = 28.;
        let prices = [0., 1., 4., 16., f64::INFINITY];
        let series = prices.map(|price| delayed(&graph, h, fee, price, 512));
        let free = plan21(&graph, fee, 512);
        for t in 1..=512 {
            assert!((series[0][t - 1] - free.bounds[t - 1]).abs() < 1e-6);
            assert!(series
                .windows(2)
                .all(|pair| pair[0][t - 1] + 1e-7 >= pair[1][t - 1]));
            if matches!(t, 128 | 256 | 512) {
                let values = series.each_ref().map(|s| s[t - 1]);
                println!("PAUSE21 h={h} t={t} upper={values:.5?}");
            }
        }
    }
}

fn signals(rule: usize) -> Vec<[f64; 2]> {
    let table = event_table(10, [2, 10][rule]);
    let masses = HAZARDS.map(|h| event_distribution(&table, 2, h, 64).1);
    let rows: Vec<_> = [0, 1, 2, 4, 6, 8, 10]
        .into_iter()
        .map(|code| [0, 1].map(|j| masses[j][code].iter().sum::<f64>()))
        .collect();
    for j in 0..2 {
        assert!((rows.iter().map(|pair| pair[j]).sum::<f64>() - 1.).abs() < 1e-8);
        assert!((rows[6][j] - EXIT_PROBS[rule][j]).abs() < 1e-6);
    }
    rows
}

fn signal_bound(h: f64, dist: &[Vec<[f64; 2]>; 2], fee: f64) -> [f64; 2] {
    let mut locked = [0.; 2];
    let mut prev = vec![0.; GRID + 1];
    let mut next = prev.clone();
    let mut bounds = [0.; 2];
    let transitions: Vec<_> = (0..=GRID)
        .map(|i| {
            let q = i as f64 / GRID as f64;
            [0, 1].map(|rule| {
                dist[rule]
                    .iter()
                    .filter_map(|&[a, b]| {
                        let w = (1. - q) * a + q * b;
                        (w > 0.).then(|| (w, Move::new(predict(q * b / w, h), GRID)))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for t in 1..=256 {
        locked = change(locked, h);
        for j in 0..2 {
            locked[j] += advantage(1, j);
        }
        for (i, row) in transitions.iter().enumerate() {
            let q = i as f64 / GRID as f64;
            let mut value = ((1. - q) * locked[0] + q * locked[1]).max(0.);
            for (r, outcomes) in row.iter().enumerate() {
                let now = (1. - q) * advantage(r, 0) + q * advantage(r, 1);
                let future = outcomes
                    .iter()
                    .map(|(w, d)| w * d.value(&prev))
                    .sum::<f64>();
                value = value.max(now - fee + future);
            }
            next[i] = value;
        }
        std::mem::swap(&mut prev, &mut next);
        if t % 128 == 0 {
            bounds[t / 128 - 1] = prev[GRID / 2];
        }
    }
    bounds
}

#[test]
fn contract_policy_signal() {
    let full = [0, 1].map(signals);
    let binary = full
        .each_ref()
        .map(|rows| vec![rows[6].map(|x| 1. - x), rows[6]]);
    println!("SIGNAL21 distributions={full:.7?}");
    for h in [0., 0.0005, 0.001, 0.0025] {
        let coarse = signal_bound(h, &binary, 28.);
        let fine = signal_bound(h, &full, 28.);
        for j in 0..2 {
            assert!(fine[j] + 1e-6 >= coarse[j]);
            println!(
                "INFO21 h={h} t={} binary={:.5} full={:.5} delta={:.5}",
                128 * (j + 1),
                coarse[j],
                fine[j],
                fine[j] - coarse[j]
            );
        }
    }
}

// Value from the next contract onward, conditional on the next speed.
fn lock_values(t: usize, h: f64) -> Vec<[f64; 2]> {
    let mut v = vec![[0.; 2]; t + 1];
    for k in 1..=t {
        let future = change(v[k - 1], h);
        v[k] = [0, 1].map(|j| advantage(1, j) + future[j]);
    }
    v
}

#[test]
fn contract_policy_cap() {
    let h = 0.001;
    for (t, l, u, fee) in [(128, 2, 14, 28), (256, 5, 15, 30)] {
        let v = lock_values(t, h);
        let reference = stopped(&weighted(l, u, 4), code(0, l, u), h)[t / 128 - 1];
        let mut active = vec![[0.; 2]; (l + u - 1) as usize];
        active[(l - 1) as usize] = [0.5; 2];
        let mut paid = 0.;
        let mut gross = 0.;
        let mut quantiles = [0; 3];
        for d in 1..=t {
            let tail = active.iter().flatten().sum::<f64>();
            paid += tail;
            for (q, cut) in quantiles.iter_mut().zip([0.5, 0.05, 0.01]) {
                if tail > cut {
                    *q = d;
                }
            }
            let mut next = vec![[0.; 2]; active.len()];
            let value = |w: [f64; 2]| w[0] * v[t - d][0] + w[1] * v[t - d][1];
            for (i, w) in active.iter().enumerate() {
                for step in [-4, 1] {
                    let after = change(
                        [0, 1].map(|j| {
                            let p = EXIT_PROBS[0][j];
                            w[j] * if step == 1 { p } else { 1. - p }
                        }),
                        h,
                    );
                    let dest = i as i16 + step;
                    if dest >= next.len() as i16 {
                        gross += value(after);
                    } else if dest >= 0 {
                        for j in 0..2 {
                            next[dest as usize][j] += after[j];
                        }
                    }
                }
            }
            active = next;
            let keep = gross - paid * fee as f64;
            if [4, 8, 12, 16, 24, 32, 48, 64, t].contains(&d) {
                let mut candidate = keep;
                let mut best = (keep, u);
                for (i, w) in active.iter().enumerate().rev() {
                    candidate += value(*w);
                    if candidate > best.0 {
                        best = (candidate, i as i16 - l + 1);
                    }
                }
                println!(
                    "CAP21 t={t} limit={d} mean={paid:.3} keep={keep:.3} best={:.3} threshold={}",
                    best.0, best.1
                );
            }
            if d == t {
                assert!((reference.records - paid).abs() < 1e-8);
                assert!((reference.net(fee) - keep).abs() < 1e-7);
                println!("TAIL21 t={t} quantiles={quantiles:?}");
            }
        }
    }
}

fn final_table(l: i16, u: i16, threshold: i16) -> Vec<u8> {
    weighted(l, u, 4)
        .into_iter()
        .map(|id| match id {
            KEEP | SWITCH_RULE => id,
            _ if i16::from(id) / 2 - l + 1 >= threshold => SWITCH_RULE,
            _ => KEEP,
        })
        .collect()
}

#[test]
fn contract_policy_budget() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for (l, u, fee, net) in [(2, 14, 28, 41.420), (5, 15, 30, 126.869)] {
        let program = decision_vm(&final_table(l, u, 9));
        let vm = isolated(program.clone(), 120);
        for s in 1 - l..u {
            for x in [0, 1, 2, 4, 6, 8, 10] {
                let out = isolated_bytes(&vm, &[x, code(s, l, u)]);
                let score = s + if x == 10 { 1 } else { -4 };
                assert_eq!(
                    out,
                    [
                        u8::from(x == 10),
                        if score >= 9 { SWITCH_RULE } else { KEEP }
                    ]
                );
            }
        }
        let early = isolated(decision_vm(&weighted(l, u, 4)), 120);
        let mut id = code(0, l, u);
        for i in 1..=23 {
            let x = if [5, 10, 15].contains(&i) { 1 } else { 10 };
            id = isolated_bytes(&early, &[x, id])[1];
            assert!(id < KEEP);
        }
        assert_eq!(id, code(8, l, u));
        for (x, target) in [(10, SWITCH_RULE), (1, KEEP)] {
            let (out, debit) = native(&raw, program.clone(), 120, &[x, id]);
            assert_eq!(out, [u8::from(x == 10), target]);
            assert_eq!(debit, 44 + fee);
        }
        let reach = 1. - first_stop(l, u, 0.001, 24).iter().flatten().sum::<f64>();
        println!(
            "BUDGET21 fee={fee} reach={reach:.6} slack={:.3}",
            net / reach
        );
    }
}

// Evaluate all last-record thresholds on the same observations at every possible cap.
fn limited_values(
    table: &[u8],
    initial: u8,
    h: f64,
    v: &[[f64; 2]],
    fee: i64,
    gap: usize,
    clock: i64,
    cap: usize,
) -> Vec<Vec<f64>> {
    let mut active = vec![[0.; 2]; table.len() / 2];
    active[initial as usize / 2] = [0.5; 2];
    let mut next = active.clone();
    let mut retained = 0.;
    let mut values = Vec::with_capacity(cap);
    for d in 1..=cap {
        let future = v[v.len() - 2 - (d - 1) * gap];
        if d > 1 {
            for pair in &mut active {
                retained -= (gap - 1) as f64 * clock as f64 * (pair[0] + pair[1]);
                for _ in 1..gap {
                    *pair = change(*pair, h);
                }
            }
        }
        let value = |w: [f64; 2]| w[0] * future[0] + w[1] * future[1];
        next.fill([0.; 2]);
        for (i, w) in active.iter().enumerate() {
            retained -= fee as f64 * (w[0] + w[1]);
            for flag in 0..2 {
                let after = change(
                    [0, 1].map(|j| {
                        let p = EXIT_PROBS[0][j];
                        w[j] * if flag == 1 { p } else { 1. - p }
                    }),
                    h,
                );
                match table[2 * i + flag] {
                    KEEP => (),
                    SWITCH_RULE => retained += value(after),
                    id => {
                        for j in 0..2 {
                            next[id as usize / 2][j] += after[j];
                        }
                    }
                }
            }
        }
        {
            let mut scores = vec![retained; next.len() + 1];
            for i in (0..next.len()).rev() {
                scores[i] = scores[i + 1] + value(next[i]);
            }
            values.push(scores);
        }
        std::mem::swap(&mut active, &mut next);
    }
    values
}

#[test]
fn contract_policy_prior() {
    let rates = [0.0005, 0.0025];
    for (t, base, expected) in [(128, (2, 14, 4), 41.420), (256, (5, 15, 4), 126.869)] {
        for gap in [1, 2, 5, 11] {
            if gap * 23 + 1 > t {
                continue;
            }
            let mut free = f64::INFINITY;
            for clock in [0, 16] {
                let v = rates.map(|h| lock_values(t, h));
                let mut options = vec![((0, 0, 0, 0), [0.; 2])];
                for ((a, b), tariff) in LIMITS.into_iter().zip(TARIFFS) {
                    for l in 1..a + b {
                        let u = a + b - l;
                        for penalty in 2..=7 {
                            let table = weighted(l, u, penalty);
                            let score = |h, v: &[[f64; 2]]| {
                                limited_values(
                                    &table,
                                    code(0, l, u),
                                    h,
                                    v,
                                    tariff - 44,
                                    gap,
                                    clock,
                                    24,
                                )
                                .pop()
                                .unwrap()
                            };
                            let [low, high] = [0, 1].map(|j| score(rates[j], &v[j]));
                            if gap == 1 && clock == 0 && (l, u, penalty) == base {
                                let check = score(0.001, &lock_values(t, 0.001));
                                assert!((check[(9 + l - 1) as usize] - expected).abs() < 0.001);
                                println!(
                                    "FIX21 t={t} low={:.3} high={:.3}",
                                    low[(9 + l - 1) as usize],
                                    high[(9 + l - 1) as usize]
                                );
                            }
                            for (i, (x, y)) in low.into_iter().zip(high).enumerate() {
                                options.push(((l, u, penalty, i as i16 - l + 1), [x, y]));
                            }
                        }
                    }
                }
                let net = options
                    .iter()
                    .skip(1)
                    .map(|(_, w)| (w[0] + w[1]) / 2.)
                    .fold(f64::NEG_INFINITY, f64::max);
                if gap == 1 {
                    let reference = if t == 128 { 14.908 } else { 72.540 };
                    assert!((net - reference).abs() < 0.001);
                }
                if clock == 0 {
                    free = net;
                }
                assert!(net <= free + 1e-8);
                println!(
                    "GAP21 t={t} gap={gap} clock={clock} forced={net:.3} optional={:.3}",
                    net.max(0.)
                );
                if gap != 1 || clock != 0 {
                    continue;
                }
                let known = [0, 1].map(|j| options.iter().map(|(_, w)| w[j]).fold(0., f64::max));
                let robust = options
                    .iter()
                    .map(|(_, w)| w[0].min(w[1]))
                    .fold(0., f64::max);
                for p in [0.25, 0.5, 0.75] {
                    let mean = |w: [f64; 2]| p * w[0] + (1. - p) * w[1];
                    let (rule, w) = options
                        .iter()
                        .max_by(|a, b| mean(a.1).total_cmp(&mean(b.1)))
                        .unwrap();
                    assert!(mean(*w) >= robust - 1e-8 && mean(*w) <= mean(known) + 1e-8);
                    println!("PRIOR21 t={t} p={p} rule={rule:?} outcomes={w:.3?} net={:.3} known={:.3} robust={robust:.3}",mean(*w),mean(known));
                }
            }
        }
    }
}

// Return total probability under each hypothesis and sum of winning likelihoods.
fn evidence(m: [[f64; 2]; 2], rates: [f64; 2], left: u8, table: &[u8], id: u8) -> [f64; 3] {
    if left == 0 || id >= KEEP {
        let a = m[0][0] + m[0][1];
        let b = m[1][0] + m[1][1];
        return [a, b, a.max(b)];
    }
    let mut sum = [0.; 3];
    for flag in 0..2 {
        let mut next = m;
        for k in 0..2 {
            for j in 0..2 {
                let p = EXIT_PROBS[0][j];
                next[k][j] *= if flag == 1 { p } else { 1. - p };
            }
            next[k] = change(next[k], rates[k]);
        }
        let part = evidence(next, rates, left - 1, table, table[id as usize + flag]);
        for k in 0..3 {
            sum[k] += part[k];
        }
    }
    sum
}

#[test]
fn contract_policy_identify() {
    for gap in [1, 5, 11] {
        let rates = [0.0005_f64, 0.0025].map(|h| (1. - (1. - 2. * h).powi(gap)) / 2.);
        let mut counts = [[0.; 2]; 24];
        counts[0] = [1.; 2];
        for d in 1..24 {
            for n in (0..=d).rev() {
                for k in 0..2 {
                    counts[n][k] *= 1. - rates[k];
                    if n > 0 {
                        counts[n][k] += counts[n - 1][k] * rates[k];
                    }
                }
            }
        }
        let oracle = counts.iter().map(|w| w[0].max(w[1])).sum::<f64>() / 2.;
        let accuracy = |table: &[u8], id| {
            let [a, b, best] = evidence([[0.5; 2]; 2], rates, 24, table, id);
            assert!((a - 1.).abs() < 1e-9 && (b - 1.).abs() < 1e-9);
            best / 2.
        };
        let full = accuracy(&[0, 0], 0);
        assert!(full <= oracle + 1e-9);
        let prefix = [(1, 11), (2, 14)].map(|(l, u)| accuracy(&weighted(l, u, 5), code(0, l, u)));
        assert!(prefix.iter().all(|&p| p >= 0.5 - 1e-9 && p <= full + 1e-9));
        println!("IDENT21 gap={gap} prefix={prefix:.7?} full={full:.7} oracle={oracle:.7}");
    }
}

#[test]
fn contract_policy_prior_balance() {
    let rates = [0.0005, 0.0025];
    for t in [128, 256] {
        let v = rates.map(|h| lock_values(t, h));
        for credit in [44, 0] {
            // Index by maximum possible debit, even if most paths stop much earlier.
            let mut frontier = vec![(0., (0, 0, 0, 0, 0)); 1801];
            for ((a, b), tariff) in LIMITS.into_iter().zip(TARIFFS) {
                let fee = tariff - credit;
                let cap = 64.min(1800 / fee as usize);
                for l in 1..a + b {
                    let u = a + b - l;
                    for penalty in 2..=7 {
                        let table = weighted(l, u, penalty);
                        let [low, high] = [0, 1].map(|j| {
                            limited_values(&table, code(0, l, u), rates[j], &v[j], fee, 1, 0, cap)
                        });
                        for (d, (xs, ys)) in low.into_iter().zip(high).enumerate() {
                            let best = &mut frontier[(d + 1) * fee as usize];
                            for (i, (x, y)) in xs.into_iter().zip(ys).enumerate() {
                                let net = (x + y) / 2.;
                                if net > best.0 {
                                    *best = (net, (l, u, penalty, i as i16 - l + 1, d + 1));
                                }
                            }
                        }
                    }
                }
            }
            let first = frontier.iter().position(|x| x.0 > 0.);
            println!("FIRST21 t={t} credit={credit} first={first:?}");
            let mut best = frontier[0];
            let mut reserve = 0;
            for (balance, item) in frontier.into_iter().enumerate() {
                if item.0 > best.0 {
                    best = item;
                    reserve = balance;
                }
                assert!(reserve <= balance);
                if balance == 720 && credit == 44 {
                    let reference = if t == 128 { 14.908 } else { 72.540 };
                    assert!(best.0 >= reference - 0.001);
                }
                if [300, 450, 600, 720, 900, 1200, 1800].contains(&balance) {
                    println!("BAL21 t={t} credit={credit} balance={balance} reserve={reserve} net={:.4} plan={:?}",best.0,best.1);
                }
            }
        }
    }
}

// Compile only reachable (records already bought, score) pairs.
fn timed_table(u: i16, penalty: i16, cut: i16, cap: usize) -> (Vec<u8>, Vec<(usize, i16)>) {
    let mut states = vec![(0, 0)];
    let mut table = vec![];
    let mut i = 0;
    while i < states.len() {
        let (d, s) = states[i];
        for score in [s - penalty, s + 1] {
            let id = if score < 0 {
                KEEP
            } else if score >= u {
                SWITCH_RULE
            } else if d + 1 == cap {
                if score >= cut {
                    SWITCH_RULE
                } else {
                    KEEP
                }
            } else {
                let key = (d + 1, score);
                let j = states.iter().position(|x| *x == key).unwrap_or_else(|| {
                    states.push(key);
                    states.len() - 1
                });
                assert!(j < 127);
                (2 * j) as u8
            };
            table.push(id);
        }
        i += 1;
    }
    (table, states)
}

#[test]
fn contract_policy_internal() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for (j, u, penalty, cut, base, expected) in
        [(0, 11, 5, 2, 27, 15.823), (1, 15, 4, 6, 28, 83.2612)]
    {
        let (table, states) = timed_table(u, penalty, cut, 25);
        let root = decision_vm(&table);
        let vm = isolated(root.clone(), 120);
        let mut fee = None;
        for (i, &(d, s)) in states.iter().enumerate() {
            for x in [0, 1, 2, 4, 6, 8, 10] {
                let input = [x, (2 * i) as u8];
                let out = isolated_bytes(&vm, &input);
                let score = s + if x == 10 { 1 } else { -penalty };
                assert_eq!(out[0], u8::from(x == 10));
                if d == 24 || !(0..u).contains(&score) {
                    let boundary = if d == 24 { cut } else { u };
                    assert_eq!(out[1], if score >= boundary { SWITCH_RULE } else { KEEP });
                } else {
                    assert!(out[1] < KEEP && out[1] % 2 == 0);
                    assert_eq!(states[out[1] as usize / 2], (d + 1, score));
                }
                if (i == 0 || i == states.len() - 1) && (x == 1 || x == 10) {
                    let (actual, cost) = native(&raw, root.clone(), 120, &input);
                    assert_eq!(actual, out);
                    assert_eq!(*fee.get_or_insert(cost - 44), cost - 44);
                }
            }
        }
        let price = fee.unwrap();
        let outcomes = [0.0005, 0.0025].map(|h| stopped(&table, 0, h)[j]);
        let mean = |cost| (outcomes[0].net(cost) + outcomes[1].net(cost)) / 2.;
        assert!((mean(base) - expected).abs() < 0.001);
        println!(
            "INTERNAL21 t={} bytes={} fee={price} reserve={} mean={:.4} net={:.4}",
            128 * (j + 1),
            table.len(),
            25 * price,
            (outcomes[0].records + outcomes[1].records) / 2.,
            mean(price)
        );
    }
}

// Children precede parents in the compact graph. Only terminal agreement
// permits skipping a purchase, since an extra contract changes the type.
fn compact(table: &[u8]) -> (Vec<u8>, usize) {
    let mut ids = vec![0; table.len() / 2];
    let mut pairs: Vec<[u8; 2]> = vec![];
    let mut depth = vec![];
    for (i, row) in table.chunks_exact(2).enumerate().rev() {
        let pair = [row[0], row[1]].map(|id| {
            if id >= KEEP {
                id
            } else {
                assert!(id as usize / 2 > i);
                ids[id as usize / 2]
            }
        });
        ids[i] = if pair[0] >= KEEP && pair[0] == pair[1] {
            pair[0]
        } else if let Some(j) = pairs.iter().position(|p| *p == pair) {
            (2 * j) as u8
        } else {
            let d = pair.map(|id| {
                if id >= KEEP {
                    0
                } else {
                    depth[id as usize / 2]
                }
            });
            depth.push(1 + d[0].max(d[1]));
            pairs.push(pair);
            (pairs.len() * 2 - 2) as u8
        };
    }
    if ids[0] >= KEEP {
        return (vec![], 0);
    }
    assert_eq!(ids[0] as usize + 2, 2 * pairs.len());
    (
        pairs.into_iter().flatten().collect(),
        *depth.last().unwrap(),
    )
}

#[test]
fn contract_policy_compact() {
    let rates = [0.0005, 0.0025];
    let locks = rates.map(|h| lock_values(256, h));
    let mut best = [
        (f64::NEG_INFINITY, vec![], 0, 0, 0, (0, 0, 0, 0)),
        (f64::NEG_INFINITY, vec![], 0, 0, 0, (0, 0, 0, 0)),
    ];
    let mut seen = std::collections::BTreeSet::new();
    for u in 8..=16 {
        for penalty in 3..=8 {
            for cut in 1..=u {
                for cap in 8..=25 {
                    let (mut table, depth) = compact(&timed_table(u, penalty, cut, cap).0);
                    if depth == 0 || table.len() > 46 || !seen.insert(table.clone()) {
                        continue;
                    }
                    let start = (table.len() - 2) as u8;
                    let (size, tariff) = [11, 15, 19, 23]
                        .into_iter()
                        .zip(TARIFFS)
                        .find(|(n, _)| 2 * n >= table.len())
                        .unwrap();
                    let fee = tariff - 44;
                    if fee * depth as i64 > 720 {
                        continue;
                    }
                    table.resize(2 * size, KEEP);
                    for (j, t) in [128, 256].into_iter().enumerate() {
                        let mut net = 0.;
                        for k in 0..2 {
                            net += limited_values(
                                &table,
                                start,
                                rates[k],
                                &locks[k][..=t],
                                fee,
                                1,
                                0,
                                depth,
                            )
                            .last()
                            .unwrap()
                            .last()
                            .unwrap()
                                / 2.;
                        }
                        if net > best[j].0 {
                            best[j] = (
                                net,
                                table.clone(),
                                start,
                                depth,
                                fee,
                                (u, penalty, cut, cap),
                            );
                        }
                    }
                }
            }
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for (j, (net, table, start, depth, fee, rule)) in best.into_iter().enumerate() {
        let outcomes = rates.map(|h| stopped(&table, start, h)[j].net(fee));
        assert!((net - (outcomes[0] + outcomes[1]) / 2.).abs() < 1e-7);
        let root = decision_vm(&table);
        let vm = isolated(root.clone(), 120);
        for id in (0..=start).step_by(2) {
            for x in [0, 1, 2, 4, 6, 8, 10] {
                let flag = u8::from(x == 10);
                let out = isolated_bytes(&vm, &[x, id]);
                assert_eq!(out, [flag, table[(id + flag) as usize]]);
                if id == start && (x == 1 || x == 10) {
                    let (actual, cost) = native(&raw, root.clone(), 120, &[x, id]);
                    assert_eq!(actual, out);
                    assert_eq!(cost, fee + 44);
                }
            }
        }
        println!("COMPACT21 t={} rule={rule:?} nodes={} depth={depth} fee={fee} reserve={} net={net:.4} endpoints={outcomes:.4?} table={table:?}",128*(j+1),start/2+1,fee*depth as i64);
    }
}

#[test]
fn contract_policy_longest() {
    let (table, depth) = compact(&timed_table(14, 7, 2, 17).0);
    let start = (table.len() - 2) as u8;
    assert_eq!((depth, start), (17, 44));
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let root = decision_vm(&table);
    let mut id = start;
    let mut left = 527;
    for d in 1..17 {
        let x = if d == 8 { 1 } else { 10 };
        let (out, cost) = native(&raw, root.clone(), 120, &[x, id]);
        assert_eq!(cost, 75);
        left -= cost - 44;
        id = out[1];
        assert!(id < KEEP && left >= 31);
    }
    for (x, target, retry) in [(1, KEEP, 2), (10, SWITCH_RULE, 10)] {
        let (out, cost) = native(&raw, root.clone(), 120, &[x, id]);
        assert_eq!(out[1], target);
        assert_eq!(left - (cost - 44), 0);
        let action = if out[1] == KEEP { 2 } else { 10 };
        let (result, debit) = native(&raw, settlement(&event_table(10, action)), 120, &[0, 1, 0]);
        assert_eq!(result, [1, retry]);
        assert_eq!(debit, 72);
    }
    let [low, high] = [0.0005, 0.0025].map(|h| stopped(&table, start, h)[1]);
    let prior = -high.net(31) / (low.net(31) - high.net(31));
    let records = (low.records + high.records) / 2.;
    let net = |fee| (low.net(fee) + high.net(fee)) / 2.;
    assert!(net(31) > 0. && net(75) < 0.);
    println!("LONG21 prior={prior:.6} mean={records:.6} cost={:.5} margin={:.6} independent={:.5} switch={:.6}",31.*records,net(31)/records,net(75),(low.switched+high.switched)/2.);
}

// Groups start independently given the common change probability.
fn cohort_inputs() -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (table, depth) = compact(&timed_table(14, 7, 2, 17).0);
    assert!(depth < 256);
    let out = [0.0005, 0.0025].map(|h| stopped(&table, 44, h)[1]);
    (
        out.map(|x| x.net(31)),
        out.map(|x| x.switched),
        out.map(|x| x.switched_last_exit / x.switched),
    )
}

fn counts22(p: [f64; 2], n: usize) -> Vec<[f64; 2]> {
    let mut dist = vec![[0.; 2]; n + 1];
    dist[0] = [1.; 2];
    for d in 1..=n {
        for i in (0..=d).rev() {
            for j in 0..2 {
                dist[i][j] *= 1. - p[j];
                if i > 0 {
                    dist[i][j] += dist[i - 1][j] * p[j];
                }
            }
        }
    }
    for j in 0..2 {
        assert!((dist.iter().map(|w| w[j]).sum::<f64>() - 1.).abs() < 1e-9);
    }
    dist
}

#[test]
fn cohort_policy_signal() {
    let (pay, sw, last) = cohort_inputs();
    println!("COHORT22 pay={pay:.7?} switch={sw:.7?} last={last:.7?}");
    let base = (pay[0] + pay[1]) / 2.;
    for (name, p) in [("switch", sw), ("last", last)] {
        let mut previous = base;
        for n in [1, 4, 16, 64, 128, 256] {
            let dist = counts22(p, n);
            let mut correct = 0.;
            let mut value = 0.;
            let mut reset = 0.;
            for [a, b] in dist {
                correct += a.max(b) / 2.;
                value += (pay[0] * a + pay[1] * b).max(0.) / 2.;
                reset += (a + b) * base.max(0.) / 2.;
            }
            assert!((reset - base).abs() < 1e-8);
            assert!(value >= previous - 1e-8 && value <= pay[0] / 2. + 1e-8);
            previous = value;
            println!(
                "COHORT22 {name} n={n} correct={correct:.6} gain={:.6}",
                value - base
            );
        }
    }
}

// For each sample target n, sum P(at least n switches before group g).
// This counts only future groups, never the group supplying the final bit.
fn opportunities(p: f64, horizon: usize) -> Vec<[(f64, f64); 129]> {
    let mut dist = [0.; 129];
    dist[0] = 1.;
    let mut history = vec![[(0., 0.); 129]];
    for g in 1..=horizon {
        let mut row = history[g - 1];
        dist[128] += p * dist[127];
        for i in (1..128).rev() {
            dist[i] = (1. - p) * dist[i] + p * dist[i - 1];
        }
        dist[0] *= 1. - p;
        let mut tail = 0.;
        for n in (1..=128).rev() {
            tail += dist[n];
            row[n] = (row[n].0 + row[n].1, tail);
            let paid = (g as f64 - row[n].0) * p;
            assert!(paid <= n as f64 + 1e-8 && paid >= tail * n as f64 - 1e-8);
        }
        history.push(row);
    }
    history
}

#[test]
fn cohort_policy_horizon() {
    let (pay, sw, last) = cohort_inputs();
    let histories = sw.map(|p| opportunities(p, 2048));
    let mut candidates = vec![];
    for n in 2..=128 {
        let mut skip = [0.; 2];
        for (k, w) in counts22(last, n).into_iter().enumerate() {
            // Integer division in the VM must output a single bit.
            if k > n / 2 {
                candidates.push((n, k, skip));
            }
            for j in 0..2 {
                skip[j] += w[j];
            }
        }
    }
    for price in [16., 60.] {
        let mut first = true;
        for g in 1..=2048 {
            let mut best = (f64::NEG_INFINITY, 0, 0, 0., 0.);
            for &(n, k, skip) in &candidates {
                let mut gross = 0.;
                let mut cost = 0.;
                for j in 0..2 {
                    let (remaining, finished) = histories[j][g][n];
                    gross -= remaining * pay[j] * skip[j] / 2.;
                    cost += ((g as f64 - remaining) * sw[j] * price + 6. * finished) / 2.;
                }
                if gross - cost > best.0 {
                    best = (gross - cost, n, k, gross, cost);
                }
            }
            if (first && best.0 > 0.) || [64, 128, 256, 512, 1024, 2048].contains(&g) {
                println!(
                    "LIFE22 price={price} g={g} net={:.4} n={} cut={} gross={:.4} cost={:.4}",
                    best.0, best.1, best.2, best.3, best.4
                );
                if best.0 > 0. {
                    first = false;
                }
            }
        }
    }
}

// An unfinished group counter stores (sample count, exit count).
// Terminal actions stop collecting. Only the skip action forgoes group pay.
fn group_history(
    n: usize,
    cut: usize,
    flip: f64,
    step: f64,
    last_fee: f64,
    g: usize,
) -> (f64, f64, f64) {
    group_flow(n, cut, flip, step, last_fee, g, |_, _, _| {})
}

fn group_flow(
    n: usize,
    cut: usize,
    flip: f64,
    step: f64,
    last_fee: f64,
    g: usize,
    mut finish: impl FnMut(usize, usize, [f64; 2]),
) -> (f64, f64, f64) {
    let (pay, sw, last) = cohort_inputs();
    let idx = |d: usize, k: usize| d * (d + 1) / 2 + k;
    let skip = idx(n, 0);
    let mut mass = vec![[0.; 2]; skip + 2];
    mass[0] = [0.5; 2];
    let mut next = mass.clone();
    let mut gross = 0.;
    let mut cost = 0.;
    for remaining in (0..g).rev() {
        next.fill([0.; 2]);
        for j in 0..2 {
            gross -= mass[skip][j] * pay[j];
            for i in skip..=skip + 1 {
                next[i][j] += mass[i][j];
            }
            for d in 0..n {
                for k in 0..=d {
                    let i = idx(d, k);
                    let w = mass[i][j];
                    next[i][j] += w * (1. - sw[j]);
                    cost += w * sw[j] * if d + 1 == n { last_fee } else { step };
                    for flag in 0..=1 {
                        let dest = if d + 1 == n {
                            skip + usize::from(k + flag >= cut)
                        } else {
                            idx(d + 1, k + flag)
                        };
                        let joint = w * sw[j] * if flag == 1 { last[j] } else { 1. - last[j] };
                        next[dest][j] += joint;
                        if d + 1 == n {
                            let mut pair = [0.; 2];
                            pair[j] = joint;
                            finish(remaining, k + flag, change(pair, flip));
                        }
                    }
                }
            }
        }
        for w in &mut next {
            *w = change(*w, flip);
        }
        std::mem::swap(&mut mass, &mut next);
    }
    assert!((mass.iter().flatten().sum::<f64>() - 1.).abs() < 1e-8);
    (gross - cost, cost, mass[skip].iter().sum())
}

#[test]
fn cohort_policy_drift() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let mut saved = 0;
    for i in 0..17 {
        let x = if i < 2 { 1 } else { 10 };
        let (out, price) = native(&raw, running(None), 120, &[x, saved]);
        assert_eq!(price - base, 16);
        assert_eq!(out, [u8::from(x == 10), saved + u8::from(x == 10)]);
        saved = out[1];
    }
    for x in [1, 10] {
        let (out, price) = native(&raw, running(Some(16)), 120, &[x, saved]);
        assert_eq!(price - base, 22);
        assert_eq!(out, [u8::from(x == 10); 2]);
    }
    for flip in [0., 0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.01, 0.5] {
        let (net, cost, skip) = group_history(18, 16, flip, 16., 22., 512);
        if flip == 0. {
            assert!((net - 205.1857).abs() < 0.001);
        }
        if flip == 0.5 {
            assert!(net < -cost);
        }
        println!("DRIFT22 flip={flip} net={net:.5} cost={cost:.5} skip={skip:.6}");
    }
}

#[test]
fn cohort_policy_expiry() {
    let (pay, _, _) = cohort_inputs();
    for flip in [0., 0.00025, 0.0005, 0.001, 0.0025, 0.01, 0.5] {
        let mut ends = vec![[[0.; 2]; 19]; 512];
        let (reference, cost, _) = group_flow(18, 16, flip, 16., 22., 512, |r, k, p| {
            for j in 0..2 {
                ends[r][k][j] += p[j];
            }
        });
        let mut loss = vec![[0.; 2]; 513];
        for d in 1..=512 {
            let later = change(loss[d - 1], flip);
            loss[d] = [0, 1].map(|j| pay[j] + later[j]);
        }
        let mut fixed = (f64::NEG_INFINITY, 0);
        let mut free = (f64::NEG_INFINITY, 0, 0);
        let mut timed = free;
        for cut in 10..=18 {
            let mut gains = vec![(-cost, 0.); 257];
            for (r, row) in ends.iter().enumerate() {
                let w = [0, 1].map(|j| row[..cut].iter().map(|x| x[j]).sum::<f64>());
                for (d, (value, wait)) in gains.iter_mut().enumerate().skip(1) {
                    let length = if d == 256 { r } else { d.min(r) };
                    *value -= w[0] * loss[length][0] + w[1] * loss[length][1];
                    *wait += (w[0] + w[1]) * length as f64;
                }
            }
            if cut == 16 {
                assert!((reference - gains[256].0).abs() < 1e-6);
            }
            if gains[256].0 > fixed.0 {
                fixed = (gains[256].0, cut);
            }
            for (d, (net, wait)) in gains.into_iter().enumerate().take(256).skip(1) {
                if net > free.0 {
                    free = (net, cut, d);
                }
                if net - 16. * wait > timed.0 {
                    timed = (net - 16. * wait, cut, d);
                }
            }
        }
        println!("EXP22 flip={flip} original={reference:.3} fixed={fixed:.3?} free={free:.3?} timed={timed:.3?}");
    }
}

// Probabilities below are for one ordered prefix, not all permutations.
// When h stays fixed, ordering carries no further information at given d,k.
fn sampling_plan(
    g: usize,
    cap: usize,
    fee: f64,
    carry: f64,
    arrivals: &[[(f64, f64); 129]; 2],
) -> (f64, Vec<u8>) {
    let (pay, _, p) = cohort_inputs();
    let mut values = vec![0.; cap + 2];
    let mut ids = vec![usize::MAX; cap + 2];
    let mut rows = vec![];
    let run = usize::MAX;
    let stop = run - 1;
    for d in (0..=cap).rev() {
        for k in 0..=d {
            let mut abandon = 0.;
            let mut price = 0.;
            for j in 0..2 {
                let likelihood = p[j].powi(k as i32) * (1. - p[j]).powi((d - k) as i32) / 2.;
                let remaining = if d == 0 { g as f64 } else { arrivals[j][d].0 };
                abandon -= likelihood * pay[j] * remaining;
                let (later, reached) = arrivals[j][d + 1];
                let idle = if d == 0 {
                    0.
                } else {
                    remaining - later - reached
                };
                assert!(idle >= -1e-8);
                price += likelihood * (fee * reached + carry * idle);
            }
            let buy = values[k] + values[k + 1] - price;
            if d < cap && buy > abandon.max(0.) {
                values[k] = buy;
                let pair = [ids[k], ids[k + 1]];
                ids[k] = rows.len();
                rows.push(pair);
            } else {
                values[k] = abandon.max(0.);
                ids[k] = if abandon > 0. { stop } else { run };
            }
        }
    }
    // Drop unreachable subtrees before counting program bytes.
    let mut used = vec![false; rows.len()];
    if ids[0] >= stop {
        return (values[0], vec![]);
    }
    used[ids[0]] = true;
    for i in (0..rows.len()).rev() {
        if used[i] {
            for id in rows[i] {
                if id < stop {
                    used[id] = true;
                }
            }
        }
    }
    let mut codes = vec![0; rows.len()];
    let mut pairs = vec![];
    for (i, row) in rows.into_iter().enumerate() {
        if !used[i] {
            continue;
        }
        let pair = row.map(|x| {
            if x == run {
                KEEP
            } else if x == stop {
                SWITCH_RULE
            } else {
                codes[x]
            }
        });
        let index = pairs.iter().position(|x| *x == pair).unwrap_or_else(|| {
            pairs.push(pair);
            pairs.len() - 1
        });
        if index >= 127 {
            return (values[0], vec![]);
        }
        codes[i] = (2 * index) as u8;
    }
    assert_eq!(codes[ids[0]] as usize + 2, pairs.len() * 2);
    (values[0], pairs.into_iter().flatten().collect())
}

fn replay_groups(table: &[u8], g: usize, fee: f64, flip: f64) -> (f64, f64, f64) {
    group_stops(table, g, fee, flip, |_, _| {})
}
fn group_stops(
    table: &[u8],
    g: usize,
    fee: f64,
    flip: f64,
    mut stop: impl FnMut(usize, [f64; 2]),
) -> (f64, f64, f64) {
    let (pay, sw, last) = cohort_inputs();
    let n = table.len() / 2;
    let mut mass = vec![[0.; 2]; n + 2];
    mass[n - 1] = [0.5; 2];
    let mut next = mass.clone();
    let mut idle = 0.;
    let mut records = 0.;
    let mut gross = 0.;
    for remaining in (0..g).rev() {
        next.fill([0.; 2]);
        for j in 0..2 {
            gross -= pay[j] * mass[n + 1][j];
            next[n][j] = mass[n][j];
            next[n + 1][j] = mass[n + 1][j];
            for i in 0..n {
                let w = mass[i][j];
                next[i][j] += w * (1. - sw[j]);
                records += w * sw[j];
                if i + 1 < n {
                    idle += w * (1. - sw[j]);
                }
                for flag in 0..2 {
                    let dest = match table[2 * i + flag] {
                        KEEP => n,
                        SWITCH_RULE => n + 1,
                        id => id as usize / 2,
                    };
                    next[dest][j] += w * sw[j] * if flag == 1 { last[j] } else { 1. - last[j] };
                }
            }
        }
        stop(
            remaining,
            change([0, 1].map(|j| next[n + 1][j] - mass[n + 1][j]), flip),
        );
        for w in &mut next {
            *w = change(*w, flip);
        }
        std::mem::swap(&mut mass, &mut next);
    }
    assert!((mass.iter().flatten().sum::<f64>() - 1.).abs() < 1e-8);
    (gross - fee * records, records, idle)
}

#[test]
fn cohort_policy_adaptive() {
    let (_, sw, _) = cohort_inputs();
    let mut pool = std::collections::BTreeMap::new();
    let mut selected = vec![];
    for carry in [0., 13.] {
        for g in [128, 256, 325, 512, 1024, 2048] {
            let arrivals = sw.map(|p| opportunities(p, g)[g]);
            let ideal =
                sampling_plan(g, 48, if carry == 0. { 16. } else { 25. }, carry, &arrivals).0;
            let mut best = (0., 0, 0, vec![]);
            for (size, price) in [(7, 69)]
                .into_iter()
                .chain([11, 15, 19, 23].into_iter().zip(TARIFFS))
            {
                if carry == 0. && size == 7 {
                    continue;
                }
                for cap in 1..=48 {
                    let (net, table) = sampling_plan(g, cap, (price - 44) as f64, carry, &arrivals);
                    if carry > 0. && !table.is_empty() && table.len() <= 2 * size {
                        pool.entry(table.clone()).or_insert((g, cap, price - 44));
                    }
                    if !table.is_empty() && table.len() <= 2 * size && net > best.0 {
                        best = (net, cap, price - 44, table);
                    }
                }
            }
            let (net, cap, fee, table) = best;
            assert!(net <= ideal + 1e-7);
            if net > 0. {
                let (actual, records, idle) = replay_groups(&table, g, fee as f64, 0.);
                let (drift, _, drift_idle) = replay_groups(&table, g, fee as f64, 0.0005);
                let adjusted = drift - carry * drift_idle;
                assert!((actual - carry * idle - net).abs() < 1e-6);
                if carry > 0. {
                    selected.push((g, table.clone(), fee));
                }
                println!("AUTO22 carry={carry} g={g} ideal={ideal:.4} net={net:.4} cap={cap} fee={fee} records={records:.4} idle={idle:.5} drift={adjusted:.4} table={table:?}");
            } else {
                println!("AUTO22 carry={carry} g={g} ideal={ideal:.4} net=0");
            }
        }
    }
    for (g, table, fee) in selected {
        uncertain_groups(g, &table, fee as f64, &pool);
    }
}
#[derive(Clone, Copy, Debug)]
struct Stage {
    size: usize,
    cut: usize,
    below: [f64; 2],
}
fn stages(p: [f64; 2]) -> Vec<Stage> {
    let mut rules = vec![];
    for size in 1..=48 {
        let mut below = [0.; 2];
        for (cut, w) in counts22(p, size).into_iter().enumerate() {
            if cut > size / 2 {
                rules.push(Stage { size, cut, below });
            }
            for j in 0..2 {
                below[j] += w[j];
            }
        }
    }
    rules
}

#[test]
fn cohort_policy_stage() {
    let (pay, sw, last) = cohort_inputs();
    let rules = stages(last);
    for g in [128, 256, 325, 512, 1024] {
        let arrivals = sw.map(|p| opportunities(p, g)[g]);
        for quit_early in [false, true] {
            let mut best = (f64::NEG_INFINITY, [0; 4], 0., 0.);
            for a in rules.iter().filter(|a| a.size <= 24) {
                for b in &rules {
                    let n = a.size + b.size;
                    let mut gross = 0.;
                    let mut cost = 0.;
                    for j in 0..2 {
                        let (r1, c1) = arrivals[j][a.size];
                        let (r2, c2) = arrivals[j][n];
                        let fail = a.below[j];
                        let (skip, more) = if quit_early {
                            (fail, 1. - fail)
                        } else {
                            (0., fail)
                        };
                        gross -= pay[j] * (skip * r1 + more * b.below[j] * r2) / 2.;
                        let count = (g as f64 - r1 + more * (r1 - r2)) * sw[j];
                        cost += (16. * count + 6. * (c1 + more * c2)) / 2.;
                        assert!(count <= n as f64 + 1e-8);
                    }
                    if gross - cost > best.0 {
                        best = (gross - cost, [a.size, a.cut, b.size, b.cut], gross, cost);
                    }
                }
            }
            println!(
                "STAGE22 g={g} quit={quit_early} net={:.4} plan={:?} gross={:.4} cost={:.4}",
                best.0, best.1, best.2, best.3
            );
        }
    }
}

#[test]
fn cohort_policy_native() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    for a in [1u8, 2] {
        let table = screen_table(a);
        let root = decision_vm(&table);
        let vm = isolated(root.clone(), 120);
        for d in 0..5 + a {
            for x in [0, 1, 2, 4, 6, 8, 10] {
                let out = isolated_bytes(&vm, &[x, 2 * d]);
                if x == 10 {
                    if d == 5 || d == 0 {
                        assert_eq!(out, [1, KEEP]);
                    } else {
                        assert_eq!(out, [1, 2 * d - 2]);
                    }
                } else {
                    assert_eq!(out, [0, if d >= 5 { 8 } else { SWITCH_RULE }]);
                }
            }
        }
        let mut id = 2 * (4 + a);
        let mut fee = None;
        for i in 1..a + 5 {
            let x = if i == a { 1 } else { 10 };
            let (out, debit) = native(&raw, root.clone(), 120, &[x, id]);
            assert_eq!(*fee.get_or_insert(debit - base), debit - base);
            id = out[1];
            assert!(id < KEEP);
        }
        assert_eq!(id, 0);
        let fee = fee.unwrap() as f64;
        for (x, target) in [(1, SWITCH_RULE), (10, KEEP)] {
            let (out, debit) = native(&raw, root.clone(), 120, &[x, id]);
            assert_eq!(out[1], target);
            assert_eq!((debit - base) as f64, fee);
        }
        for g in [256, 325, 512] {
            let (net, records, _) = replay_groups(&table, g, fee, 0.);
            let drift = replay_groups(&table, g, fee, 0.0005).0;
            let reset = replay_groups(&table, g, fee, 0.5).0;
            assert!(records <= (5 + a) as f64 && reset < 0.);
            println!("NATIVE22 a={a} g={g} fee={fee} records={records:.6} net={net:.6} drift={drift:.6} reset={reset:.6} break_even={:.5}",fee+net/records);
        }
    }
}
fn screen_table(a: u8) -> Vec<u8> {
    two_screens(a, 5)
}
fn two_screens(a: u8, b: u8) -> Vec<u8> {
    // Row i in 0..b needs i+1 consecutive exits to keep the policy.
    // Rows b and above implement the initial screen.
    let mut table = vec![];
    for i in 0..b + a {
        let miss = if i < b { SWITCH_RULE } else { 2 * (b - 1) };
        let exit = if i == 0 || i == b { KEEP } else { 2 * (i - 1) };
        table.extend([miss, exit]);
    }
    table
}
fn carry_program() -> Program {
    let mut root = running(None);
    let plan = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    plan.instructions.retain(|x| x.id != 22);
    plan.instructions
        .iter_mut()
        .find(|x| x.id == 25)
        .unwrap()
        .op = Op::PackByte(21);
    root.validate().unwrap();
    root
}
#[test]
fn cohort_policy_carry() {
    let root = carry_program();
    let vm = isolated(root.clone(), 120);
    for id in 0..=255 {
        for x in [0, 1, 2, 4, 6, 8, 10] {
            assert_eq!(isolated_bytes(&vm, &[x, id]), [u8::from(x == 10), id]);
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let mut cost = None;
    for (x, id) in [(10, 0), (1, 8), (10, 12), (0, 255)] {
        let (out, debit) = native(&raw, root.clone(), 120, &[x, id]);
        assert_eq!(out, [u8::from(x == 10), id]);
        assert_eq!(*cost.get_or_insert(debit - base), debit - base);
    }
    let fee = cost.unwrap() as f64;
    let (_, sw, _) = cohort_inputs();
    for a in [1, 2] {
        for g in [256, 325, 512] {
            let (net, records, idle) = replay_groups(&screen_table(a), g, 25., 0.);
            assert!(idle > 0. && idle + records <= g as f64);
            println!(
                "CARRY22 a={a} g={g} fee={fee} idle={idle:.5} free={net:.5} paid={:.5} limit={:.5}",
                net - fee * idle,
                net / idle
            );
        }
    }
    for (g, n, cut) in [(512, 18, 16), (1024, 44, 40), (2048, 85, 78)] {
        let (net, _, _) = group_history(n, cut, 0., 16., 22., g);
        let idle = sw
            .into_iter()
            .map(|p| {
                let row = opportunities(p, g)[g];
                (row[1].0 - row[n].0) * (1. - p) / 2.
            })
            .sum::<f64>();
        println!(
            "CARRY22 fixed={n} g={g} idle={idle:.4} free={net:.4} paid={:.4} limit={:.4}",
            net - fee * idle,
            net / idle
        );
    }
}

// The choice is made before the drift regime is drawn. A=(0,0) denotes
// no learning, B=0 with A>0 denotes the stationary adaptive plan.
type Pool22 = std::collections::BTreeMap<Vec<u8>, (usize, usize, i64)>;
fn uncertain_groups(g: usize, adaptive: &[u8], price: f64, pool: &Pool22) {
    let tariff = |n: usize| match n {
        1..=7 => 25.,
        8..=11 => 27.,
        12..=15 => 28.,
        16..=19 => 30.,
        _ => 31.,
    };
    let evaluate = |table: &[u8], fee: f64| {
        [0., 0.0005].map(|flip| {
            let (net, _, idle) = replay_groups(table, g, fee, flip);
            net - 13. * idle
        })
    };
    let mut options = vec![
        ((0, 0), [0.; 2]),
        ((adaptive.len() as u8 / 2, 0), evaluate(adaptive, price)),
    ];
    for size in 2..=23 {
        let fee = tariff(size as usize);
        for a in 1..size {
            let b = size - a;
            let table = two_screens(a, b);
            let scores = evaluate(&table, fee);
            if g == 512 && b == 5 && a <= 2 {
                let target = if a == 1 { 4.74326 } else { -104.38013 };
                assert!((scores[0] - target).abs() < 0.001);
            }
            options.push(((a, b), scores));
        }
    }
    let previous = options.len();
    for (table, origin) in pool {
        let fee = tariff(table.len() / 2);
        assert!(fee <= origin.2 as f64);
        options.push(((table.len() as u8 / 2, 0), evaluate(table, fee)));
    }
    let mut floor = 1_f64;
    for (_, w) in &options {
        if w[1] > 0. {
            floor = 0.;
        } else if w[0] > 0. {
            floor = floor.min(-w[1] / (w[0] - w[1]));
        }
    }
    for p in [0., 0.25, 0.5, 0.75, 0.95, 1.] {
        let mean = |w: [f64; 2]| p * w[0] + (1. - p) * w[1];
        let (rule, w) = options
            .iter()
            .max_by(|a, b| mean(a.1).total_cmp(&mean(b.1)))
            .unwrap();
        let baseline = options[..previous]
            .iter()
            .map(|x| mean(x.1))
            .fold(0., f64::max);
        assert!(mean(*w) >= baseline);
        if p == 0.5 || p == 0.75 {
            let index = options.iter().rposition(|x| x.1 == *w).unwrap();
            if index >= previous {
                let (table, origin) = pool.iter().nth(index - previous).unwrap();
                println!("POOL22 g={g} p={p} candidates={} baseline={baseline:.4} source={origin:?} table={table:?}",pool.len());
            }
        }
        if p < floor {
            assert_eq!(mean(*w), 0.);
        }
        println!(
            "RISK22 g={g} floor={floor:.6} p={p} rule={rule:?} net={:.4} ends={w:.4?}",
            mean(*w)
        );
    }
}

#[test]
fn cohort_policy_transfer() {
    let (_, sw, _) = cohort_inputs();
    let arrivals = sw.map(|p| opportunities(p, 1024)[1024]);
    let (_, table) = sampling_plan(1024, 14, 31., 13., &arrivals);
    assert_eq!(table.len(), 42);
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let program = decision_vm(&table);
    let vm = isolated(program.clone(), 120);
    let mut fee = None;
    for id in (0..42).step_by(2) {
        for x in [0, 1, 2, 4, 6, 8, 10] {
            let flag = u8::from(x == 10);
            let out = isolated_bytes(&vm, &[x, id]);
            assert_eq!(out, [flag, table[(id + flag) as usize]]);
            assert!(out[1] >= KEEP || (out[1] < id && out[1] % 2 == 0));
            if (id == 40 || id == 0) && (x == 10 || x == 1) {
                let (actual, cost) = native(&raw, program.clone(), 120, &[x, id]);
                assert_eq!(out, actual);
                assert_eq!(*fee.get_or_insert(cost - base), cost - base);
            }
        }
    }
    let price = fee.unwrap() as f64;
    let mut stable = 0.;
    for flip in [0., 0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.5] {
        let (value, records, idle) = replay_groups(&table, 2048, price, flip);
        let net = value - 13. * idle;
        let old = net + (price - 31.) * records;
        if flip == 0. {
            stable = net;
            assert!((old - 347.412).abs() < 0.001);
        }
        if flip == 0.0005 {
            assert!((old + 298.928).abs() < 0.001);
        }
        println!("TRANSFER22 flip={flip} price={price} records={records:.5} idle={idle:.5} net={net:.5} mix={:.5}",(stable+net)/2.);
    }
}

fn transferred_screen() -> Vec<u8> {
    let (_, sw, _) = cohort_inputs();
    let arrivals = sw.map(|p| opportunities(p, 1024)[1024]);
    sampling_plan(1024, 14, 31., 13., &arrivals).1
}

// Integrate out the unknown gaps between paid observations. Each row is
// the distribution of h at the next purchase given h at the current group.
fn purchase_kernel(sw: [f64; 2], flip: f64) -> [[f64; 2]; 2] {
    [0, 1].map(|initial| {
        let mut w = [0.; 2];
        w[initial] = 1.;
        let mut bought = [0.; 2];
        for _ in 0..512 {
            for j in 0..2 {
                bought[j] += w[j] * sw[j];
                w[j] *= 1. - sw[j];
            }
            w = change(w, flip);
        }
        assert!((bought[0] + bought[1] - 1.).abs() < 1e-12);
        bought
    })
}

#[test]
fn cohort_policy_evidence() {
    let table = transferred_screen();
    let (_, sw, last) = cohort_inputs();
    let mut incomplete = [0.; 14];
    incomplete[0] = 1.;
    let min = sw[0].min(sw[1]);
    for _ in 0..2048 {
        for i in (1..14).rev() {
            incomplete[i] = incomplete[i] * (1. - min) + incomplete[i - 1] * min;
        }
        incomplete[0] *= 1. - min;
    }
    let bound = incomplete.iter().sum::<f64>();
    for flip in [0.0005, 0.001, 0.01, 0.5] {
        let rates = [0., flip];
        let kernels = rates.map(|r| purchase_kernel(sw, r));
        let mut stack = vec![(40u8, [[0.5_f64; 2]; 2], 0)];
        let mut terminal = [[0.; 2]; 2];
        let mut correct = 0.;
        let mut range = [1_f64, 0_f64];
        let mut leaves = 0;
        while let Some((id, m, d)) = stack.pop() {
            assert!(d <= 14);
            if id >= KEEP {
                let [a, b] = m.map(|w| w[0] + w[1]);
                let row = &mut terminal[(id - KEEP) as usize];
                row[0] += a;
                row[1] += b;
                correct += a.max(b) / 2.;
                range = [range[0].min(a / (a + b)), range[1].max(a / (a + b))];
                leaves += 1;
                continue;
            }
            for flag in 0..2 {
                let next = [0, 1].map(|r| {
                    let w = [0, 1].map(|j| {
                        let at = m[r][0] * kernels[r][0][j] + m[r][1] * kernels[r][1][j];
                        at * if flag == 1 { last[j] } else { 1. - last[j] }
                    });
                    change(w, rates[r])
                });
                stack.push((table[id as usize + flag], next, d + 1));
            }
        }
        for j in 0..2 {
            assert!((terminal[0][j] + terminal[1][j] - 1.).abs() < 1e-10);
        }
        let bit = terminal.iter().map(|w| w[0].max(w[1]) / 2.).sum::<f64>();
        assert!(correct >= bit - 1e-10);
        println!("EVID23 flip={flip} leaves={leaves} full={correct:.9} bit={bit:.9} posterior={range:.7?} skip={:.7?} censor={bound:.3e}",terminal[1]);
    }
}

struct Pause {
    flip: f64,
    stop: Vec<[f64; 2]>,
    future: Vec<[f64; 2]>,
    net: f64,
}
impl Pause {
    fn new(flip: f64) -> Self {
        let (pay, _, _) = cohort_inputs();
        let mut stop = vec![[0.; 2]; 2048];
        let (net, records, idle) =
            group_stops(&transferred_screen(), 2048, 31., flip, |r, w| stop[r] = w);
        let mut future = vec![[0.; 2]; 2049];
        for r in 1..=2048 {
            let later = change(future[r - 1], flip);
            future[r] = [0, 1].map(|j| pay[j] + later[j]);
        }
        let restored = stop
            .iter()
            .zip(&future)
            .map(|(w, v)| w[0] * v[0] + w[1] * v[1])
            .sum::<f64>();
        assert!((net + restored + 31. * records).abs() < 1e-7);
        Self {
            flip,
            stop,
            future,
            net: net - 13. * idle,
        }
    }
    fn after(&self, w: [f64; 2], delay: usize) -> [f64; 2] {
        change(w, (1. - (1. - 2. * self.flip).powi(delay as i32)) / 2.)
    }
}

#[test]
fn cohort_policy_probe() {
    let (pay, sw, last) = cohort_inputs();
    let stable = Pause::new(0.);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        println!(
            "BASE23 flip={flip} net={:.5}",
            (stable.net + moving.net) / 2.
        );
        for delay in [0, 8, 32, 128, 255, 512, 1024, 1536] {
            let mut trial = 0.;
            let mut waiting = 0.;
            let mut fee = 0.;
            let mut branch = [0.; 3];
            for env in [&stable, &moving] {
                for (r, &start) in env.stop.iter().enumerate() {
                    waiting += (start[0] + start[1]) * r.min(delay) as f64 / 2.;
                    if r <= delay {
                        continue;
                    }
                    let at = env.after(start, delay);
                    let later = change(env.future[r - delay - 1], env.flip);
                    for j in 0..2 {
                        let p = at[j] / 2.;
                        trial += p * pay[j];
                        fee += 31. * p * sw[j];
                        branch[0] += p * (1. - sw[j]) * later[j];
                        branch[1] += p * sw[j] * (1. - last[j]) * later[j];
                        branch[2] += p * sw[j] * last[j] * later[j];
                    }
                }
            }
            let direct = trial + branch.iter().sum::<f64>();
            let bit = trial + branch[0].max(0.) + (branch[1] + branch[2]).max(0.);
            let audit = trial - fee + branch.iter().map(|x| x.max(0.)).sum::<f64>();
            assert!(bit >= direct - 1e-8 && audit + fee >= bit - 1e-8);
            println!("PROBE23 flip={flip} d={delay} direct={direct:.4} bit={bit:.4} paid={audit:.4} edge={:.4} clock={:.4} branch={branch:.3?}",audit-bit.max(0.),audit-16.*waiting);
        }
    }
}

fn bookends(h: f64) -> [f64; 4] {
    let p = EXIT_PROBS[0];
    let mean = (p[0] + p[1]) / 2.;
    let both = mean * mean + (p[0] - p[1]).powi(2) * (1. - 2. * h).powi(255) / 4.;
    let joint = [1. - 2. * mean + both, mean - both, mean - both, both];
    assert!((joint.iter().sum::<f64>() - 1.).abs() < 1e-10);
    assert!((joint[1] + joint[3] - mean).abs() < 1e-10);
    joint
}

// Aggregate first-stop dates before decoding the count. The decision
// sees neither the calendar date nor the group-level switching rate.
fn count_rewards(env: &Pause, n: usize, signals: [f64; 2]) -> Vec<f64> {
    let mut rewards = vec![0.; n + 1];
    for initial in 0..2 {
        let mut mass = vec![[0.; 2]; n + 1];
        mass[0][initial] = 1.;
        for t in 0..n {
            for k in (0..=t + 1).rev() {
                mass[k] = change(
                    [0, 1].map(|j| {
                        let hit = if k > 0 {
                            mass[k - 1][j] * signals[j]
                        } else {
                            0.
                        };
                        hit + mass[k][j] * (1. - signals[j])
                    }),
                    env.flip,
                );
            }
        }
        assert!((mass.iter().flatten().sum::<f64>() - 1.).abs() < 1e-9);
        for j in 0..2 {
            let weight = env
                .stop
                .iter()
                .enumerate()
                .skip(n)
                .map(|(r, w)| w[initial] * env.future[r - n][j])
                .sum::<f64>();
            for k in 0..=n {
                rewards[k] += mass[k][j] * weight;
            }
        }
    }
    rewards
}

#[test]
fn cohort_policy_passive() {
    let dist = [0.0005, 0.0025].map(bookends);
    println!("ENDS23 dist={dist:.8?}");
    let stable = Pause::new(0.);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let envs = [&stable, &moving];
        let gain = |n, p| {
            let mut a = count_rewards(&stable, n, p);
            let b = count_rewards(&moving, n, p);
            for (x, y) in a.iter_mut().zip(b) {
                *x = (*x + y) / 2.;
            }
            a
        };
        let raw = (0..4)
            .map(|i| gain(1, dist.map(|p| p[i]))[1].max(0.))
            .sum::<f64>();
        for (label, signal, fee) in [
            (
                "miss",
                dist.map(|p| p[0]),
                13. + 16. * (dist[0][0] + dist[0][1]),
            ),
            ("same", dist.map(|p| p[0] + p[3]), 29.),
        ] {
            let mut best = (f64::NEG_INFINITY, 0, 0.);
            let mut info = 0_f64;
            let mut all = f64::NEG_INFINITY;
            for n in [1, 2, 4, 8, 16, 32, 64, 128] {
                let values = gain(n, signal);
                let groups = envs
                    .iter()
                    .map(|env| {
                        env.stop
                            .iter()
                            .enumerate()
                            .map(|(r, w)| r.min(n) as f64 * (w[0] + w[1]))
                            .sum::<f64>()
                            / 2.
                    })
                    .sum::<f64>();
                let oracle = values.iter().map(|x| x.max(0.)).sum::<f64>();
                let direct = values.iter().sum::<f64>().max(0.);
                if n == 1 {
                    assert!(oracle <= raw + 1e-8);
                }
                info = info.max(oracle - direct);
                all = all.max(values[n] - groups * fee);
                if oracle - groups * fee > best.0 {
                    best = (oracle - groups * fee, n, direct);
                }
            }
            println!("ENDS23 flip={flip} label={label} full_one={raw:.5} best={best:.5?} all={all:.5} max_info={info:.5}");
        }
    }
}

fn miss_program(finish: bool) -> Program {
    let mut root = running(finish.then_some(128));
    let body = &mut root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap()
        .instructions;
    let pos = body.iter().position(|x| x.id == 22).unwrap();
    body[pos].op = Op::Add(21, 27);
    body.insert(
        pos,
        Instruction {
            id: 27,
            op: Op::Sub(10, 13),
        },
    );
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_counter() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let [carry, add, finish] = [carry_program(), miss_program(false), miss_program(true)]
        .into_iter()
        .enumerate()
        .map(|(mode, root)| {
            let vm = isolated(root.clone(), 120);
            let mut fee = None;
            for old in 0..=254u8 {
                for x in [0, 1, 2, 4, 6, 8, 10] {
                    let count = old + u8::from(x != 10);
                    let result = match mode {
                        0 => old,
                        1 => count,
                        _ => count / 128,
                    };
                    let out = isolated_bytes(&vm, &[x, old]);
                    assert_eq!(out, [u8::from(x == 10), result]);
                    if old == 127 && (x == 1 || x == 10) {
                        let (actual, cost) = native(&raw, root.clone(), 120, &[x, old]);
                        assert_eq!(actual, out);
                        assert_eq!(*fee.get_or_insert(cost - base), cost - base);
                    }
                }
            }
            fee.unwrap() as f64
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or_else(|_| unreachable!());
    let first_miss = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let p = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    println!("COUNT23 carry={carry} add={add} finish={finish}");
    let stable = Pause::new(0.);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let mut best = (f64::NEG_INFINITY, 0, 0, 0., 0.);
        for n in 1..=128 {
            let mut gross = vec![0.; n + 1];
            let mut cost = 0.;
            for env in [&stable, &moving] {
                let rewards = count_rewards(env, n, p);
                for k in 0..=n {
                    gross[k] += rewards[k] / 2.;
                }
                for (r, w) in env.stop.iter().enumerate() {
                    let paid = carry * r.min(n) as f64
                        + first_miss * add * r.min(n - 1) as f64
                        + if r >= n { finish } else { 0. };
                    cost += (w[0] + w[1]) * paid / 2.;
                }
            }
            let mut value = 0.;
            for cut in (1..=n).rev() {
                value += gross[cut];
                if value - cost > best.0 {
                    best = (value - cost, n, cut, value, cost);
                }
            }
        }
        println!(
            "COUNT23 flip={flip} best={best:.6?} combined={:.6}",
            best.0 + (stable.net + moving.net) / 2.
        );
    }
}

// Each layer contains first arrivals after d valid observations. Paths with
// no valid observation move down the calendar within the current layer.
struct Valid {
    exposure: Vec<f64>,
    cross: Vec<f64>,
    gross: Vec<f64>,
    cost: f64,
    groups: f64,
    finished: f64,
}
fn valid_samples(env: &Pause, limit: usize) -> Vec<Valid> {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let len = env.stop.len();
    let mut layer = env.stop.clone();
    let mut history = vec![];
    let mut groups = 0.;
    let mut samples = 0.;
    for n in 1..=limit {
        let mut next = vec![[0.; 2]; (n + 1) * len];
        let mut exposure = vec![0.; n];
        let mut cross = vec![0.; n + 1];
        let before = layer.iter().flatten().sum::<f64>();
        for r in (1..len).rev() {
            for k in 0..n {
                let w = layer[k * len + r];
                let at = w[0] + w[1];
                exposure[k] += at;
                groups += at;
                samples += first * at;
                for event in 0..3 {
                    let after = change(
                        [0, 1].map(|j| {
                            w[j] * match event {
                                0 => 1. - first,
                                1 => first - both[j],
                                _ => both[j],
                            }
                        }),
                        env.flip,
                    );
                    if event == 2 {
                        let v = env.future[r - 1];
                        cross[k + 1] += after[0] * v[0] + after[1] * v[1];
                    }
                    let dest = match event {
                        0 => &mut layer[k * len + r - 1],
                        1 => &mut next[k * len + r - 1],
                        _ => &mut next[(k + 1) * len + r - 1],
                    };
                    for j in 0..2 {
                        dest[j] += after[j];
                    }
                }
            }
        }
        let expired = (0..n)
            .map(|k| layer[k * len].iter().sum::<f64>())
            .sum::<f64>();
        let finished = next.iter().flatten().sum::<f64>();
        assert!((before - expired - finished).abs() < 1e-10);
        if n == 1 {
            let expected = env
                .stop
                .iter()
                .enumerate()
                .map(|(r, w)| (w[0] + w[1]) * (1. - (1. - first).powi(r as i32)))
                .sum::<f64>();
            assert!((expected - finished).abs() < 1e-10);
        }
        let gross = next
            .chunks_exact(len)
            .map(|row| {
                row.iter()
                    .zip(&env.future)
                    .map(|(w, v)| w[0] * v[0] + w[1] * v[1])
                    .sum::<f64>()
            })
            .collect();
        let cost = 13. * groups + 19. * samples + 6. * finished;
        assert!((cost - (13. + 19. * first) * groups - 6. * finished).abs() < 1e-7);
        history.push(Valid {
            exposure,
            cross,
            gross,
            cost,
            groups,
            finished,
        });
        layer = next;
    }
    history
}

#[test]
fn cohort_policy_valid() {
    let stable = Pause::new(0.);
    let fixed = valid_samples(&stable, 48);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let other = valid_samples(&moving, 48);
        let mut internal = (f64::NEG_INFINITY, 0, 0, 0, 0., 0., 0.);
        let mut best = (f64::NEG_INFINITY, 0, 0, 0., 0., 0.);
        for (i, (a, b)) in fixed.iter().zip(&other).enumerate() {
            let cost = (a.cost + b.cost) / 2.;
            let mut gain = 0.;
            for cut in (1..=i + 1).rev() {
                gain += (a.gross[cut] + b.gross[cut]) / 2.;
                let n = i + 1;
                let nodes = cut * (n + 1 - cut);
                if let Some((_, price)) = [
                    (7, 25),
                    (11, 27),
                    (15, 28),
                    (19, 30),
                    (23, 31),
                    (41, 39),
                    (60, 46),
                ]
                .into_iter()
                .find(|(size, _)| nodes <= *size)
                {
                    let (ga, ea) = early_value(&fixed, n, cut);
                    let (gb, eb) = early_value(&other, n, cut);
                    let gross = (ga + gb) / 2.;
                    let active = (ea + eb) / 2.;
                    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
                    let net = gross - active * (13. + first * price as f64);
                    assert!(active <= (a.groups + b.groups) / 2. + 1e-9);
                    if net > internal.0 {
                        internal = (
                            net,
                            n,
                            cut,
                            price,
                            gross,
                            active,
                            net + (stable.net + moving.net) / 2.,
                        );
                    }
                }
                if gain - cost > best.0 {
                    best = (
                        gain - cost,
                        i + 1,
                        cut,
                        cost,
                        (a.groups + b.groups) / 2.,
                        (a.finished + b.finished) / 2.,
                    );
                }
            }
        }
        println!(
            "VALID23 internal={internal:.6?} flip={flip} best={best:.7?} slack={:.6} conditional_groups={:.3} total={:.6}",
            best.0 / best.4,
            best.4 / best.5,
            best.0 + (stable.net + moving.net) / 2.
        );
    }
}

// Before observation d+1, the prefix is still live iff neither boundary
// has been crossed. Both counts are monotone, including with changing h.
fn early_value(history: &[Valid], n: usize, cut: usize) -> (f64, f64) {
    let mut gross = 0.;
    let mut active = 0.;
    for (d, item) in history[..n].iter().enumerate() {
        if d + 1 >= cut {
            gross += item.cross[cut];
        }
        for (k, w) in item.exposure.iter().enumerate() {
            if k < cut && d - k <= n - cut {
                active += w;
            }
        }
    }
    (gross, active)
}

// Backward value of observing from a live state, relative to remaining off.
// KEEP ends observation; SWITCH_RULE resumes the entire 21q policy.
fn recovery_value(env: &Pause, table: &[u8], carry: f64, fee: f64) -> f64 {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut next = vec![[0.; 2]; table.len() / 2];
    let mut now = next.clone();
    let mut value = 0.;
    for r in 1..env.stop.len() {
        for i in 0..next.len() {
            let continuing = change(next[i], env.flip);
            let [hit, miss] = [table[2 * i], table[2 * i + 1]].map(|id| {
                let later = match id {
                    KEEP => [0.; 2],
                    SWITCH_RULE => env.future[r - 1],
                    _ => next[id as usize / 2],
                };
                change(later, env.flip)
            });
            for j in 0..2 {
                now[i][j] =
                    (1. - first) * continuing[j] + both[j] * hit[j] + (first - both[j]) * miss[j]
                        - carry
                        - first * fee;
            }
        }
        value += now[0][0] * env.stop[r][0] + now[0][1] * env.stop[r][1];
        std::mem::swap(&mut now, &mut next);
    }
    value
}

#[test]
fn cohort_policy_recover() {
    let table = recovery_table();
    let root = decision_vm(&table);
    let vm = isolated(root.clone(), 120);
    for id in (0..64).step_by(2) {
        for x in [0, 1, 2, 4, 6, 8, 10] {
            let out = isolated_bytes(&vm, &[x, id]);
            assert_eq!(out[0], u8::from(x == 10));
            let h = id / 16 + u8::from(x != 10);
            let m = id % 16 / 2 + u8::from(x == 10);
            match out[1] {
                KEEP => assert_eq!(m, 8),
                SWITCH_RULE => assert_eq!(h, 4),
                y => assert_eq!((y / 16, y % 16 / 2), (h, m)),
            }
        }
    }
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let mut fee = None;
    let mut id = 0;
    for d in 0..12 {
        let x = if d == 0 { 10 } else { 1 };
        let (saved, cost) = native(&raw, carry_program(), 120, &[x, id]);
        assert_eq!(cost - base, 13);
        assert_eq!(saved, [u8::from(d == 0), id]);
        if saved[0] == 1 {
            continue;
        }
        if d == 11 {
            for (last, action) in [(1, SWITCH_RULE), (10, KEEP)] {
                let (result, paid) = native(&raw, root.clone(), 120, &[last, saved[1]]);
                assert_eq!(result[1], action);
                assert_eq!(Some(paid - base), fee);
            }
        } else {
            let last = if d <= 3 { 1 } else { 10 };
            let (out, paid) = native(&raw, root.clone(), 120, &[last, saved[1]]);
            assert_eq!(*fee.get_or_insert(paid - base), paid - base);
            id = out[1];
            assert!(id < KEEP);
        }
    }
    assert_eq!(id, 62);
    let price = fee.unwrap() as f64;
    let stable = Pause::new(0.);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let gain = |carry, p| {
            [&stable, &moving]
                .iter()
                .map(|e| recovery_value(e, &table, carry, p) / 2.)
                .sum::<f64>()
        };
        if flip == 0.0005 {
            assert!((gain(13., 39.) - 2.426592).abs() < 1e-5);
        }
        let net = gain(13., price);
        let groups = net - gain(14., price);
        let combined = (stable.net + moving.net) / 2. + net;
        println!("RECOVER23 flip={flip} price={price} gain={net:.6} groups={groups:.6} extra={:.5} combined={combined:.6}",net/groups);
    }
}
fn recovery_table() -> Vec<u8> {
    let mut table = vec![];
    for hit in 0..4 {
        for miss in 0..8 {
            let id = 2 * (8 * hit + miss);
            table.push(if hit == 3 { SWITCH_RULE } else { id + 16 });
            table.push(if miss == 7 { KEEP } else { id + 2 });
        }
    }
    table
}

// At each age, keep the joint probability of first resuming and the next h.
// The twin follows exactly the same h process independently of any signal.
#[derive(Default, Clone, Copy)]
struct Matched {
    resume: [f64; 2],
    twin: [f64; 2],
}
fn restart_law(flip: f64, both: [f64; 2], initial: usize) -> Vec<Matched> {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let mut w = [[0.; 2]; 32];
    w[0][initial] = 1.;
    let mut twin = w[0];
    let mut law = vec![Matched::default(); 2048];
    for age in 1..2048 {
        let mut next = [[0.; 2]; 32];
        let mut resume = [0.; 2];
        for i in 0..32 {
            for j in 0..2 {
                let x = w[i][j];
                next[i][j] += x * (1. - first);
                if i < 24 {
                    next[i + 8][j] += x * both[j];
                } else {
                    resume[j] += x * both[j];
                }
                if i % 8 < 7 {
                    next[i + 1][j] += x * (first - both[j]);
                }
            }
        }
        w = next.map(|x| change(x, flip));
        twin = change(twin, flip);
        law[age] = Matched {
            resume: change(resume, flip),
            twin,
        };
    }
    law
}

#[test]
fn cohort_policy_matched() {
    let stable = Pause::new(0.);
    let signal = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let table = recovery_table();
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let envs = [&stable, &moving];
        let gross = envs
            .map(|e| recovery_value(e, &table, 0., 0.))
            .iter()
            .sum::<f64>()
            / 2.;
        let net = envs
            .map(|e| recovery_value(e, &table, 13., 35.))
            .iter()
            .sum::<f64>()
            / 2.;
        for null in [false, true] {
            let both = if null {
                [(signal[0] + signal[1]) / 2.; 2]
            } else {
                signal
            };
            let law = envs.map(|e| [0, 1].map(|j| restart_law(e.flip, both, j)));
            let mut real = 0.;
            let mut random = 0.;
            let mut stops = 0.;
            let mut restarts = 0.;
            for r in 1..2048 {
                let population = envs
                    .iter()
                    .map(|e| e.stop[r].iter().sum::<f64>())
                    .sum::<f64>()
                    / 2.;
                if population <= 0. {
                    continue;
                }
                stops += population;
                let mut matched = 0.;
                for age in 1..=r.min(law[0][0].len() - 1) {
                    let mut resumed = 0.;
                    let mut unselected = 0.;
                    for z in 0..2 {
                        let reward = envs[z].future[r - age];
                        for j in 0..2 {
                            let w = envs[z].stop[r][j] / 2.;
                            let pair = law[z][j][age];
                            for k in 0..2 {
                                resumed += w * pair.resume[k];
                                real += w * pair.resume[k] * reward[k];
                                unselected += w * pair.twin[k] * reward[k];
                            }
                        }
                    }
                    let chance = resumed / population;
                    matched += chance;
                    restarts += resumed;
                    random += chance * unselected;
                }
                assert!(matched <= 1. + 1e-9);
            }
            if null {
                assert!((real - random).abs() < 1e-7);
            } else {
                assert!((real - gross).abs() < 1e-6);
            }
            println!("MATCH23 flip={flip} null={null} rate={:.7} real={real:.6} random={random:.6} selection={:.6} cost={:.6}",restarts/stops,real-random,gross-net);
        }
    }
}

// Preserve the mandatory exit flag and emit a separate scheduling byte.
// The launcher still has to execute the requested skip and retain the state.
fn route_program(slice: bool, absolute: bool) -> Program {
    let mut root = carry_program();
    let body = &mut root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap()
        .instructions;
    if slice {
        body.retain(|x| x.id != 21);
        body.iter_mut().find(|x| x.id == 25).unwrap().op = Op::Slice(2, 20, 10);
    }
    body.pop();
    let ins = |id, op| Instruction { id, op };
    if absolute {
        body.extend([
            ins(27, Op::ConstU32(254)),
            ins(28, Op::Add(27, 13)),
            ins(29, Op::PackByte(28)),
        ]);
    }
    body.extend([
        ins(30, Op::Concat(26, if absolute { 29 } else { 14 })),
        ins(19, Op::Concat(3, 30)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_route() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let envs = [0., 0.0005].map(Pause::new);
    let table = recovery_table();
    for slice in [false, true] {
        for absolute in [false, true] {
            let root = route_program(slice, absolute);
            let vm = isolated(root.clone(), 120);
            let mut fee = None;
            for id in (0..64).step_by(2) {
                for x in [0, 1, 2, 4, 6, 8, 10] {
                    let flag = u8::from(x == 10);
                    let out = isolated_bytes(&vm, &[x, id]);
                    assert_eq!(out, [flag, id, if absolute { 254 + flag } else { flag }]);
                    let skip = u16::from(out[2]) + if absolute { 0 } else { 254 };
                    assert_eq!(skip + 1, if x == 10 { 256 } else { 255 });
                    if id == 62 && (x == 10 || x == 1) {
                        let (actual, paid) = native(&raw, root.clone(), 120, &[x, id]);
                        assert_eq!(actual, out);
                        assert_eq!(*fee.get_or_insert(paid - base), paid - base);
                    }
                }
            }
            let price = fee.unwrap() as f64;
            let gain = envs
                .iter()
                .map(|e| recovery_value(e, &table, price, 35.))
                .sum::<f64>()
                / 2.;
            println!("ROUTE24 slice={slice} absolute={absolute} price={price} gain={gain:.6}");
        }
    }
}

fn routing_world(local_wait: bool) -> World {
    let cfg = Config {
        epoch_length: 128,
        a_gas_per_epoch: 3000,
        ..Config::default()
    };
    let source = TableSource {
        version: 7,
        bytes: (0..16u8)
            .flat_map(|tag| {
                let mut row = vec![tag, 0, 29];
                row.extend(0..29u8);
                row
            })
            .collect(),
    };
    let order = TableDemand {
        nonce: [1; 16],
        version: 7,
        tag: 3,
        price: 100,
    };
    if local_wait {
        World::with_local_wait_table_escrow(cfg, vec![source], vec![order], 100, vec![300]).unwrap()
    } else {
        World::with_committed_table_escrow(cfg, vec![source], vec![order], 100, 120).unwrap()
    }
}

#[test]
fn cohort_policy_store() {
    let envs = [0., 0.0005].map(Pause::new);
    let table = recovery_table();
    for (delay, funded) in [(255, false), (0, true), (64, true), (255, true)] {
        let mut costs = vec![];
        for (name, data) in [
            ("/self/in", vec![10]),
            ("/self/in", vec![10, 62]),
            ("/self/route", vec![62]),
        ] {
            let mut world = routing_world(false);
            if funded {
                let mut bytes = vec![1; 16];
                bytes.extend(0..29u8);
                let delivery = Action::Write {
                    actor: ORGANISM_ID,
                    key: format!("/self/artifact-result/{}", "01".repeat(16)),
                    bytes,
                    expected_version: None,
                };
                let mut replay = World::from_snapshot(&world.snapshot_json()).unwrap();
                let t = world.tick(Some(delivery.clone()));
                assert_eq!(t, replay.tick(Some(delivery)));
                assert_eq!(t.code, Code::Ok);
                assert_eq!(t.a_credited, 100);
                println!("FUND24 credit={} gas={}", t.a_credited, t.gas_charged);
            }
            let write = world.tick(Some(Action::Write {
                actor: ORGANISM_ID,
                key: name.into(),
                bytes: data.clone(),
                expected_version: None,
            }));
            assert_eq!(write.code, Code::Ok);
            let mut replay = World::from_snapshot(&world.snapshot_json()).unwrap();
            let mut idle = 0;
            for d in 0..delay {
                if d == delay / 2 {
                    replay = World::from_snapshot(&world.snapshot_json()).unwrap();
                }
                let tick = world.tick(None);
                assert_eq!(tick, replay.tick(None));
                assert_eq!(tick.code, Code::Ok);
                idle += tick.gas_charged + tick.vm_gas_charged;
            }
            let read = Action::Read {
                actor: ORGANISM_ID,
                key: name.into(),
            };
            let out = world.tick(Some(read.clone()));
            assert_eq!(out, replay.tick(Some(read)));
            if !funded {
                assert_eq!(out.code, Code::Gas);
                assert_eq!(world.state.nodes[&NodeId::A].gas_available, 0);
                assert_eq!(world.state.objects[name].bytes, data);
                assert_eq!(world.snapshot_json(), replay.snapshot_json());
                continue;
            }
            assert_eq!(out.code, Code::Ok);
            assert_eq!(out.payload, data);
            assert_eq!(world.snapshot_json(), replay.snapshot_json());
            let total = write.gas_charged + idle + out.gas_charged;
            costs.push(total);
            println!(
                "STORE24 key={name} bytes={} delay={delay} write={} idle={idle} read={}",
                data.len(),
                write.gas_charged,
                out.gas_charged
            );
        }
        if !funded {
            continue;
        }
        let extra = costs[2] as f64;
        let separate = envs
            .iter()
            .map(|e| recovery_value(e, &table, 15. + extra, 35.))
            .sum::<f64>()
            / 2.;
        println!(
            "STORE24 delay={delay} bundled_delta={} separate={separate:.6}",
            costs[1] as i64 - costs[0] as i64
        );
    }
}

fn wait_screen(delay: u32) -> Program {
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    let mut blocks = vec![Block {
        id: "entry".into(),
        params: vec![bytes(0)],
        instructions: vec![ins(1, literal(b"/self/in"))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "route".into(),
            next_args: vec![],
        },
    }];
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ByteAt(2, 10)),
        ins(12, Op::ConstU32(10)),
        ins(13, Op::Div(11, 12)),
        ins(14, Op::PackByte(13)),
        ins(20, Op::ConstU32(2)),
        ins(25, Op::Slice(2, 20, 10)),
        ins(26, Op::Concat(14, 25)),
    ];
    let terminator = if delay == 0 {
        Terminator::Return { value: 26 }
    } else {
        body.extend([
            ins(27, Op::ConstU32(0)),
            ins(28, literal(&[])),
            ins(29, Op::ConstU32(delay)),
            ins(30, Op::Add(29, 13)),
        ]);
        Terminator::Yield {
            call: WorldCall::WaitLocal,
            args: vec![27, 28, 30],
            next: "awake".into(),
            next_args: vec![26],
        }
    };
    blocks.push(Block {
        id: "route".into(),
        params: vec![bytes(2)],
        instructions: body,
        terminator,
    });
    if delay > 0 {
        blocks.push(Block {
            id: "awake".into(),
            params: vec![bytes(31), bytes(32)],
            instructions: vec![],
            terminator: Terminator::Return { value: 31 },
        });
    }
    let program = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    program.validate().unwrap();
    program
}

#[test]
fn cohort_policy_wait() {
    for x in [1, 10] {
        let mut baseline = 0;
        for delay in [0, 1, 15, 63] {
            let root = wait_screen(delay);
            let mut w = routing_world(true);
            let hash = root.content_hash().unwrap();
            let mut setup = 0;
            for (key, bytes) in [
                ("/self/in".to_string(), vec![x, 62]),
                (format!("/self/versions/{hash}"), root.canonical_bytes()),
                ("/self/active".to_string(), hash.into_bytes()),
            ] {
                let t = w.tick(Some(Action::Write {
                    actor: ORGANISM_ID,
                    key,
                    bytes,
                    expected_version: None,
                }));
                assert_eq!(t.code, Code::Ok);
                setup += t.gas_charged + t.vm_gas_charged;
            }
            let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut runtime = 0;
            let mut waiting = 0;
            let flag = u8::from(x == 10);
            let duration = if delay == 0 {
                0
            } else {
                delay + u32::from(flag)
            };
            for step in 0..70 {
                if step == 2 + duration / 2 {
                    replay = World::from_snapshot(&w.snapshot_json()).unwrap();
                }
                let asleep = w.state.organisms[&ORGANISM_ID].local_wait.is_some();
                let t = w.tick_autonomous(ORGANISM_ID);
                assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code, Code::Ok);
                runtime += t.gas_charged + t.vm_gas_charged;
                if asleep {
                    waiting += 1;
                    assert_eq!(t.payload, [if waiting == duration { 0 } else { 2 }]);
                }
                if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
                    break;
                }
            }
            assert_eq!(waiting, duration);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::Bytes(vec![flag, 62]))
            );
            assert_eq!(w.snapshot_json(), replay.snapshot_json());
            assert_eq!(
                w.state.nodes[&NodeId::A].gas_available,
                3000 - setup - runtime
            );
            if delay == 0 {
                baseline = runtime;
            }
            println!(
                "WAIT24 x={x} d={duration} setup={setup} runtime={runtime} extra={}",
                runtime - baseline
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lookup24 {
    Base,
    Always,
    Conditional,
}

fn lookup_program(mode: Lookup24) -> Program {
    let mut root = wait_screen(0);
    let blocks = &mut root.functions[0].blocks;
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    if mode == Lookup24::Base {
        blocks[1].instructions.retain(|x| x.id <= 14);
        blocks[1].terminator = Terminator::Return { value: 14 };
        root.validate().unwrap();
        return root;
    }
    let route = &mut blocks[1];
    route.instructions.push(ins(27, Op::EqU32(13, 10)));
    let branch = |skip, read| Terminator::Branch {
        condition: 27,
        if_true: "skip".into(),
        true_args: vec![skip],
        if_false: read,
        false_args: vec![26],
    };
    if mode == Lookup24::Conditional {
        route.terminator = branch(26, "read".into());
        blocks.push(Block {
            id: "read".into(),
            params: vec![bytes(26)],
            instructions: vec![ins(28, literal(b"/self/last"))],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![28],
                next: "check".into(),
                next_args: vec![26],
            },
        });
    } else {
        route.instructions.push(ins(28, literal(b"/self/last")));
        route.terminator = Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![28],
            next: "choose".into(),
            next_args: vec![26, 27],
        };
        blocks.push(Block {
            id: "choose".into(),
            params: vec![
                bytes(26),
                Param {
                    id: 27,
                    ty: Type::Bool,
                },
                bytes(29),
            ],
            instructions: vec![],
            terminator: Terminator::Branch {
                condition: 27,
                if_true: "skip".into(),
                true_args: vec![26],
                if_false: "check".into(),
                false_args: vec![26, 29],
            },
        });
    }
    blocks.push(Block {
        id: "skip".into(),
        params: vec![bytes(26)],
        instructions: vec![],
        terminator: Terminator::Return { value: 26 },
    });
    blocks.push(Block {
        id: "check".into(),
        params: vec![bytes(26), bytes(29)],
        instructions: vec![
            ins(30, Op::ConstU32(0)),
            ins(31, Op::ByteAt(29, 30)),
            ins(32, Op::EqU32(30, 31)),
        ],
        terminator: Terminator::Branch {
            condition: 32,
            if_true: "update".into(),
            true_args: vec![26, 29],
            if_false: "skip".into(),
            false_args: vec![26],
        },
    });
    blocks.push(Block {
        id: "update".into(),
        params: vec![bytes(26), bytes(29)],
        instructions: vec![
            ins(10, Op::ConstU32(1)),
            ins(11, Op::ByteAt(29, 10)),
            ins(12, Op::ConstU32(10)),
            ins(13, Op::Div(11, 12)),
            ins(20, Op::ByteAt(26, 10)),
            ins(21, Op::Add(20, 13)),
            ins(22, literal(&recovery_table())),
            ins(23, Op::Slice(22, 21, 10)),
            ins(24, Op::ConstU32(0)),
            ins(25, Op::PackByte(24)),
            ins(33, Op::Concat(25, 23)),
        ],
        terminator: Terminator::Return { value: 33 },
    });
    root.validate().unwrap();
    root
}

fn lookup_cost(mode: Lookup24, x: u8, id: u8, last: Option<u8>) -> (i64, i64) {
    let root = lookup_program(mode);
    let mut w = routing_world(false);
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    let mut data = 0;
    let mut writes = vec![
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
        ("/self/in".into(), vec![x, id]),
    ];
    if let Some(y) = last {
        writes.push(("/self/last".into(), vec![y]));
    }
    for (key, bytes) in writes {
        let input = key == "/self/in" || key == "/self/last";
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        if input {
            assert_eq!(t.gas_charged, 3);
            data += t.gas_charged;
        } else {
            setup += t.gas_charged;
        }
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut reads = vec![];
    let mut runtime = 0;
    for _ in 0..4 {
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        if let Some(Action::Read { key, .. }) = &w.audit.last().unwrap().action {
            reads.push(key.clone());
            if key == "/self/last" && last.is_none() {
                assert_eq!(t.code, Code::NotFound);
            } else {
                assert_eq!(t.code, Code::Ok);
            }
        }
        runtime += t.vm_gas_charged + t.gas_charged;
        if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
            break;
        }
    }
    let mut expected = vec![u8::from(x == 10)];
    if mode != Lookup24::Base {
        expected.push(match last {
            Some(y) if x != 10 => recovery_table()[id as usize + usize::from(y == 10)],
            _ => id,
        });
    }
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(expected))
    );
    if mode == Lookup24::Always || (mode == Lookup24::Conditional && x != 10) {
        assert_eq!(reads, ["/self/in", "/self/last"]);
    } else {
        assert_eq!(reads, ["/self/in"]);
    }
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - data - runtime
    );
    (setup as i64, runtime as i64)
}

#[test]
fn cohort_policy_lookup() {
    let mut measured = vec![];
    for mode in [Lookup24::Base, Lookup24::Always, Lookup24::Conditional] {
        let mut price = None;
        for id in [0, 62] {
            let [skip, hit, miss] =
                [(10, 1), (1, 1), (1, 10)].map(|(x, y)| lookup_cost(mode, x, id, Some(y)));
            assert_eq!(hit, miss);
            let row = (skip.0, skip.1, hit.1);
            assert_eq!(*price.get_or_insert(row), row);
        }
        measured.push(price.unwrap());
    }
    lookup_cost(Lookup24::Conditional, 1, 62, None);
    let (install, base, _) = measured[0];
    let envs = [0., 0.0005].map(Pause::new);
    println!("LOOK24 base_setup={install} base_run={base}");
    for (setup, skip, hit) in measured.into_iter().skip(1) {
        let gain = |extra| {
            envs.iter()
                .map(|e| {
                    recovery_value(
                        e,
                        &recovery_table(),
                        (skip - base) as f64 + extra,
                        (hit - skip) as f64,
                    )
                })
                .sum::<f64>()
                / 2.
        };
        println!(
            "LOOK24 install={setup} extra={} skip={skip} hit={hit} shared={:.6} dedicated={:.6}",
            setup - install,
            gain(0.),
            gain(3.)
        );
    }
}

// One input version per group. The state and tally are forwarded solely
// through the VM continuation. Both arms compute the same mandatory tally.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamMode {
    Tally,
    Shared,
    Standalone,
}
fn stream_program(limit: u32, mode: StreamMode) -> Program {
    let active = mode != StreamMode::Tally;
    let solo = mode == StreamMode::Standalone;
    let state = |sum, id| if solo { vec![id] } else { vec![sum, id] };
    let u = |id| Param { id, ty: Type::U32 };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    let args = if active { state(80, 81) } else { vec![80] };
    let ctx = || args.iter().copied().map(u).collect::<Vec<_>>();
    let jump = |target: &str, args| Terminator::Jump {
        target: target.into(),
        args,
    };
    let mut fb = ctx();
    fb.push(bytes(2));
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ByteAt(2, 10)),
        ins(12, Op::ConstU32(10)),
        ins(13, Op::Div(11, 12)),
        ins(14, Op::Add(80, 13)),
    ];
    let mut output = vec![ins(15, Op::PackByte(80))];
    if active {
        body.push(ins(16, Op::EqU32(13, 10)));
        output.extend([ins(17, Op::PackByte(81)), ins(18, Op::Concat(15, 17))]);
    }
    if solo {
        body.truncate(3);
        body.push(ins(16, Op::EqU32(11, 12)));
        output = vec![ins(17, Op::PackByte(81))];
    }
    let mut blocks = vec![
        Block {
            id: "entry".into(),
            params: vec![bytes(0)],
            instructions: vec![ins(5, Op::ConstU32(0))],
            terminator: jump("head", vec![5; args.len()]),
        },
        Block {
            id: "head".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::RepeatBounded {
                limit,
                body: "read".into(),
                body_args: args.clone(),
                done: "end".into(),
                done_args: args.clone(),
            },
        },
        Block {
            id: "read".into(),
            params: ctx(),
            instructions: vec![ins(1, literal(b"/self/in"))],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![1],
                next: "first".into(),
                next_args: args.clone(),
            },
        },
        Block {
            id: "first".into(),
            params: fb,
            instructions: body,
            terminator: if active {
                Terminator::Branch {
                    condition: 16,
                    if_true: "head".into(),
                    true_args: state(14, 81),
                    if_false: "last".into(),
                    false_args: if solo { vec![81, 2] } else { vec![14, 81, 2] },
                }
            } else {
                jump("head", vec![14])
            },
        },
        Block {
            id: "end".into(),
            params: ctx(),
            instructions: output,
            terminator: Terminator::Return {
                value: if solo {
                    17
                } else if active {
                    18
                } else {
                    15
                },
            },
        },
    ];
    if active {
        blocks.push(Block {
            id: "last".into(),
            params: if solo {
                vec![u(81), bytes(2)]
            } else {
                vec![u(80), u(81), bytes(2)]
            },
            instructions: vec![
                ins(20, Op::ConstU32(2)),
                ins(21, Op::ByteAt(2, 20)),
                ins(22, Op::ConstU32(10)),
                ins(23, Op::Div(21, 22)),
                ins(24, Op::Add(81, 23)),
                ins(25, literal(&recovery_table())),
                ins(26, Op::ByteAt(25, 24)),
                ins(27, Op::ConstU32(254)),
                ins(28, Op::Div(26, 27)),
                ins(29, Op::ConstU32(0)),
                ins(30, Op::EqU32(28, 29)),
            ],
            terminator: Terminator::Branch {
                condition: 30,
                if_true: "head".into(),
                true_args: state(80, 26),
                if_false: "end".into(),
                false_args: state(80, 26),
            },
        });
    }
    let program = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    program.validate().unwrap();
    program
}

fn stream_bill(trace: &[[u8; 2]], mode: StreamMode, limit: u32) -> (i64, i64) {
    stream_with(trace, mode, limit, None)
}
fn stream_with(
    trace: &[[u8; 2]],
    mode: StreamMode,
    limit: u32,
    expiry: Option<&[u8]>,
) -> (i64, i64) {
    let mut w = routing_world(false);
    let mut root = stream_program(limit, mode);
    if let Some(actions) = expiry {
        let blocks = &mut root.functions[0].blocks;
        let Terminator::RepeatBounded { done, .. } = &mut blocks[1].terminator else {
            unreachable!()
        };
        *done = "expire".into();
        let ins = |id, op| Instruction { id, op };
        let (instructions, value) = if actions.is_empty() {
            (vec![ins(10, literal(&[KEEP]))], 10)
        } else {
            (
                vec![
                    ins(10, literal(actions)),
                    ins(11, Op::ConstU32(1)),
                    ins(12, Op::Slice(10, 81, 11)),
                ],
                12,
            )
        };
        blocks.push(Block {
            id: "expire".into(),
            params: vec![Param {
                id: 81,
                ty: Type::U32,
            }],
            instructions,
            terminator: Terminator::Return { value },
        });
        root.validate().unwrap();
    }
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    for (key, bytes) in [
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ] {
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        setup += t.gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut runtime = 0;
    let mut id = 0;
    let mut exits = 0;
    let table = recovery_table();
    for (i, &[first, last]) in trace.iter().enumerate() {
        let write = Action::Write {
            actor: ORGANISM_ID,
            key: "/self/in".into(),
            bytes: vec![first, last],
            expected_version: (i as u64).checked_sub(1),
        };
        let t = w.tick(Some(write.clone()));
        assert_eq!(t, replay.tick(Some(write)));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.gas_charged, 3);
        let read = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(read, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(read.code, Code::Ok);
        assert_eq!(read.payload, [first, last]);
        runtime += read.gas_charged + read.vm_gas_charged;
        if i == trace.len() / 2 {
            replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        }
        if first == 10 {
            exits += 1;
        } else {
            id = table[id as usize + usize::from(last == 10)];
        }
    }
    let t = w.tick_autonomous(ORGANISM_ID);
    assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
    assert_eq!(t.code, Code::Ok);
    runtime += t.gas_charged + t.vm_gas_charged;
    if let Some(actions) = expiry {
        if id < KEEP {
            id = if actions.is_empty() {
                KEEP
            } else {
                actions[id as usize]
            };
        }
    }
    let expected = if mode == StreamMode::Standalone {
        vec![id]
    } else if mode == StreamMode::Shared {
        vec![exits, id]
    } else {
        vec![exits]
    };
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(expected))
    );
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - runtime - 3 * trace.len() as u64
    );
    (setup as i64, runtime as i64)
}

#[test]
fn cohort_policy_stream() {
    for (skip, hit, miss) in [
        (1, 0, 0),
        (2, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 4, 0),
        (0, 0, 8),
        (49, 3, 8),
        (60, 0, 0),
    ] {
        let mut trace = vec![[10, 1]; skip];
        trace.extend(vec![[1, 1]; hit]);
        trace.extend(vec![[1, 10]; miss]);
        let n = trace.len() as u32;
        let terminal = hit == 4 || miss == 8;
        let (base, normal) = stream_bill(&trace, StreamMode::Tally, n);
        let (install, run) = stream_bill(&trace, StreamMode::Shared, if terminal { 60 } else { n });
        assert_eq!(install - base, 60);
        assert_eq!(normal, 5 + 12 * n as i64);
        assert_eq!(
            run - normal,
            3 + n as i64 + 16 * (hit + miss) as i64 - i64::from(terminal)
        );
        println!("STREAM24 skip={skip} hit={hit} miss={miss} base={base} setup={} normal={normal} extra={}",install-base,run-normal);
    }
}

#[derive(Default, Clone, Copy)]
struct Flow24 {
    gross: f64,
    entered: f64,
    groups: f64,
    finished: f64,
    resumed: f64,
}
impl Flow24 {
    fn net(self, shared: bool) -> f64 {
        let valid = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
        // Includes installation only upon entry; the dedicated arm also
        // pays for producing the input file, three A per version.
        let (setup, step) = if shared {
            (60. + 3., 1.)
        } else {
            (135. + 8., 16.)
        };
        self.gross - self.entered * setup - self.groups * (step + 16. * valid) + self.finished
    }
}

fn stream_flow(env: &Pause) -> Vec<Flow24> {
    stream_deadline(env).0
}
fn stream_deadline(env: &Pause) -> (Vec<Flow24>, [f64; 32], f64) {
    let mut gains = [0.; 32];
    let mut expired = 0.;
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut out = vec![Flow24::default(); 60];
    for initial in 0..2 {
        let mut w = [[0.; 2]; 32];
        w[0][initial] = 1.;
        let mut totals = Flow24::default();
        totals.entered = env.stop[1..].iter().map(|x| x[initial]).sum();
        for age in 1..=60 {
            let mut next = [[0.; 2]; 32];
            let mut yes = [0.; 2];
            let mut no = 0.;
            let active = w.iter().flatten().sum::<f64>();
            for i in 0..32 {
                for j in 0..2 {
                    let x = w[i][j];
                    next[i][j] += x * (1. - first);
                    if i < 24 {
                        next[i + 8][j] += x * both[j];
                    } else {
                        yes[j] += x * both[j];
                    }
                    if i % 8 < 7 {
                        next[i + 1][j] += x * (first - both[j]);
                    } else {
                        no += x * (first - both[j]);
                    }
                }
            }
            let resume = change(yes, env.flip);
            let done = no + yes[0] + yes[1];
            w = next.map(|x| change(x, env.flip));
            assert!((active - done - w.iter().flatten().sum::<f64>()).abs() < 1e-9);
            for r in age..env.stop.len() {
                let p = env.stop[r][initial];
                let v = env.future[r - age];
                if age == 60 {
                    for (i, x) in w.iter().enumerate() {
                        gains[i] += p * (v[0] * x[0] + v[1] * x[1]);
                        expired += p * (x[0] + x[1]);
                    }
                }
                totals.gross += p * (v[0] * resume[0] + v[1] * resume[1]);
                totals.groups += p * active;
                totals.finished += p * done;
                totals.resumed += p * (yes[0] + yes[1]);
            }
            let row = &mut out[age - 1];
            row.gross += totals.gross;
            row.entered += totals.entered;
            row.groups += totals.groups;
            row.finished += totals.finished;
            row.resumed += totals.resumed;
        }
    }
    (out, gains, expired)
}

#[test]
fn cohort_policy_stream_value() {
    let mut trace = vec![[10, 1]; 60];
    for d in [1, 4, 7, 19, 25, 43, 50] {
        trace[d] = [1, 10];
    }
    for d in [3, 18, 27] {
        trace[d] = [1, 1];
    }
    let (_, normal) = stream_bill(&trace, StreamMode::Tally, 60);
    let (_, run) = stream_bill(&trace, StreamMode::Shared, 60);
    assert_eq!(run - normal, 223);
    let stable = Pause::new(0.);
    let s = stream_flow(&stable);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let m = stream_flow(&moving);
        for shared in [false, true] {
            let net = |i: usize| (s[i].net(shared) + m[i].net(shared)) / 2.;
            let best = (0..60).max_by(|&a, &b| net(a).total_cmp(&net(b))).unwrap();
            let entry = s[best].entered + m[best].entered;
            println!("FLOW24 flip={flip} shared={shared} cap={} gain={:.6} total={:.6} at60={:.6} groups={:.5} unresolved={:.5} resume={:.5}",best+1,net(best),net(best)+(stable.net+moving.net)/2.,net(59),(s[best].groups+m[best].groups)/entry,1.-(s[best].finished+m[best].finished)/entry,(s[best].resumed+m[best].resumed)/entry);
        }
    }
}

#[test]
fn cohort_policy_stream_solo() {
    let check = |trace: &[[u8; 2]], limit| stream_bill(trace, StreamMode::Standalone, limit);
    let (small, single) = check(&[[10, 1]], 1);
    let step = check(&[[10, 1]; 2], 2).1 - single;
    let valid = check(&[[1, 1]], 1).1 - single;
    let startup = single - step;
    let (install, four) = check(&[[1, 1]; 4], 60);
    let rebate = startup + 4 * (step + valid) - four;
    for limit in [2, 9, 10] {
        let (setup, runtime) = check(&vec![[10, 1]; limit], limit as u32);
        assert_eq!(setup, if limit < 10 { small } else { install });
        assert_eq!(runtime, startup + step * limit as i64);
    }
    assert_eq!((small, install), (119, 120));
    for (skip, hit, miss) in [(0, 0, 8), (49, 3, 8), (60, 0, 0), (50, 3, 7), (44, 4, 6)] {
        let mut trace = vec![[10, 1]; skip];
        trace.extend(vec![[1, 10]; miss.min(7)]);
        trace.extend(vec![[1, 1]; hit]);
        if miss == 8 {
            trace.push([1, 10]);
        }
        let (setup, run) = check(&trace, 60);
        assert_eq!(setup, install);
        let terminal = hit == 4 || miss == 8;
        assert_eq!(
            run,
            startup + step * trace.len() as i64 + valid * (hit + miss) as i64
                - rebate * i64::from(terminal)
        );
    }
    println!(
        "SOLO24 install={install} startup={startup} step={step} valid={valid} rebate={rebate}"
    );
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let net = |f: Flow24, i: usize| {
        let install = if i < 9 { small } else { install };
        f.gross
            - f.entered * (install + startup) as f64
            - f.groups * ((step + 3) as f64 + first * valid as f64)
            + f.finished * rebate as f64
    };
    let stable = Pause::new(0.);
    let s = stream_flow(&stable);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let m = stream_flow(&moving);
        let gain = |i: usize| (net(s[i], i) + net(m[i], i)) / 2.;
        let best = (0..60)
            .max_by(|&a, &b| gain(a).total_cmp(&gain(b)))
            .unwrap();
        println!(
            "SOLO24 flip={flip} cap={} net={:.6} total={:.6} slack={:.6}",
            best + 1,
            gain(best),
            gain(best) + (stable.net + moving.net) / 2.,
            2. * gain(best) / (s[best].groups + m[best].groups)
        );
    }
}

#[test]
fn cohort_policy_stream_deadline() {
    let stable = Pause::new(0.);
    let (base, s, sp) = stream_deadline(&stable);
    let (_, m, _) = stream_deadline(&Pause::new(0.0005));
    let mut table = [KEEP; 64];
    for i in 0..32 {
        if s[i] + m[i] > 0. {
            table[2 * i] = SWITCH_RULE;
        }
    }
    for actions in [&[][..], &table[..]] {
        let run = |trace: &[[u8; 2]]| stream_with(trace, StreamMode::Standalone, 60, Some(actions));
        let (install, early) = run(&[[1, 1]; 4]);
        assert_eq!(early, 5 + 27 * 4 - 1);
        let (setup, full) = run(&[[10, 1]; 60]);
        assert_eq!(setup, install);
        let expiry_fee = full - 5 - 11 * 60;
        // Reach each distinct decision on a complete, nonterminal prefix.
        for action in [KEEP, SWITCH_RULE] {
            let Some(index) = actions.iter().step_by(2).position(|&x| x == action) else {
                continue;
            };
            let hit = index / 8;
            let miss = index % 8;
            let mut trace = vec![[10, 1]; 60 - hit - miss];
            trace.extend(vec![[1, 1]; hit]);
            trace.extend(vec![[1, 10]; miss]);
            assert_eq!(run(&trace), (install, full + 16 * (hit + miss) as i64));
        }
        let net = |f: Flow24, gains: [f64; 32], p: f64| {
            let gain = actions
                .iter()
                .step_by(2)
                .enumerate()
                .filter(|(_, x)| **x == SWITCH_RULE)
                .map(|(i, _)| gains[i])
                .sum::<f64>();
            let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
            f.gross + gain - f.entered * (install + 5) as f64 - f.groups * (14. + first * 16.)
                + f.finished
                - p * expiry_fee as f64
        };
        let codes = actions
            .iter()
            .step_by(2)
            .enumerate()
            .filter(|(_, x)| **x == SWITCH_RULE)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        println!("END24 install={install} fee={expiry_fee} resume={codes:?}");
        for flip in [0.0005, 0.001, 0.0025] {
            let moving = Pause::new(flip);
            let (other, y, yp) = stream_deadline(&moving);
            let value = (net(base[59], s, sp) + net(other[59], y, yp)) / 2.;
            println!(
                "END24 flip={flip} active={} net={value:.6} total={:.6}",
                !actions.is_empty(),
                value + (stable.net + moving.net) / 2.
            );
        }
    }
}

// The source writes [first, last, group index]. Only a contiguous prefix
// is admissible; a dropped publication must not count twice.
fn checked_stream() -> Program {
    let mut root = stream_program(60, StreamMode::Standalone);
    let blocks = &mut root.functions[0].blocks;
    let u = |id| Param { id, ty: Type::U32 };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    for block in blocks.iter_mut() {
        match block.id.as_str() {
            "entry" => {
                let Terminator::Jump { args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                args.push(5);
            }
            "head" => {
                block.params.push(u(82));
                let Terminator::RepeatBounded {
                    body_args,
                    done,
                    done_args,
                    ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                body_args.push(82);
                *done = "off".into();
                done_args.clear();
            }
            "read" => {
                block.params.push(u(82));
                let Terminator::Yield {
                    next, next_args, ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                *next = "check".into();
                next_args.push(82);
            }
            "first" => {
                block.params.push(u(82));
                let Terminator::Branch {
                    true_args,
                    false_args,
                    ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                true_args.push(82);
                false_args.push(82);
            }
            "last" => {
                block.params.push(u(82));
                let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                true_args.push(82);
            }
            "end" => (),
            _ => unreachable!(),
        }
    }
    blocks.push(Block {
        id: "check".into(),
        params: vec![u(81), u(82), b(2)],
        instructions: vec![
            ins(10, Op::ConstU32(3)),
            ins(11, Op::ByteAt(2, 10)),
            ins(12, Op::EqU32(11, 82)),
            ins(13, Op::ConstU32(1)),
            ins(14, Op::Add(82, 13)),
        ],
        terminator: Terminator::Branch {
            condition: 12,
            if_true: "first".into(),
            true_args: vec![81, 2, 14],
            if_false: "off".into(),
            false_args: vec![],
        },
    });
    blocks.push(Block {
        id: "off".into(),
        params: vec![],
        instructions: vec![ins(1, literal(&[KEEP]))],
        terminator: Terminator::Return { value: 1 },
    });
    root.validate().unwrap();
    root
}

fn delayed_stream(checked: bool, trace: &[(u8, u8, Option<u8>)], expected: u8) -> (u64, u64) {
    let root = if checked {
        checked_stream()
    } else {
        stream_program(60, StreamMode::Standalone)
    };
    run_delayed(root, checked, trace, expected)
}
fn run_delayed(
    root: Program,
    checked: bool,
    trace: &[(u8, u8, Option<u8>)],
    expected: u8,
) -> (u64, u64) {
    let mut w = routing_world(false);
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    for (key, bytes) in [
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ] {
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        setup += t.gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut run = 0;
    let mut version = None;
    let mut writes = 0;
    for &(first, last, index) in trace {
        if let Some(seq) = index {
            let mut bytes = vec![first, last];
            if checked {
                bytes.push(seq);
            }
            let a = Action::Write {
                actor: ORGANISM_ID,
                key: "/self/in".into(),
                bytes,
                expected_version: version,
            };
            let t = w.tick(Some(a.clone()));
            assert_eq!(t, replay.tick(Some(a)));
            assert_eq!(t.code, Code::Ok);
            assert_eq!(t.gas_charged, 3);
            writes += 3;
            version = Some(version.map_or(0, |v| v + 1));
        }
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.payload[..2], [first, last]);
        if run == 0 {
            println!(
                "SIZE24 bytes={}",
                crate::local_wait::logical_payload(&w.state.organisms[&ORGANISM_ID])
            );
        }
        run += t.gas_charged + t.vm_gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let t = w.tick_autonomous(ORGANISM_ID);
    assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
    assert_eq!(t.code, Code::Ok);
    run += t.gas_charged + t.vm_gas_charged;
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(vec![expected]))
    );
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - writes - run
    );
    (setup, run)
}

#[test]
fn cohort_policy_fresh() {
    let first = (1, 1, Some(0));
    let stale = (1, 1, None);
    let old = delayed_stream(false, &[first, stale, stale, stale], SWITCH_RULE);
    let guarded = delayed_stream(true, &[first, stale], KEEP);
    delayed_stream(true, &[first, (1, 1, Some(2))], KEEP);
    delayed_stream(true, &[first, (1, 1, Some(0))], KEEP);
    println!("STALE24 old={old:?} guarded={guarded:?}");
    for (skip, hit, miss) in [
        (0, 4, 0),
        (1, 4, 0),
        (0, 0, 8),
        (49, 3, 8),
        (60, 0, 0),
        (50, 3, 7),
    ] {
        let trace = (0..skip + hit + miss)
            .map(|i| {
                (
                    if i < skip { 10 } else { 1 },
                    if i < skip + hit { 1 } else { 10 },
                    Some(i),
                )
            })
            .collect::<Vec<_>>();
        let (setup, run) = delayed_stream(true, &trace, if hit == 4 { SWITCH_RULE } else { KEEP });
        println!("FRESH24 skip={skip} hit={hit} miss={miss} setup={setup} run={run}");
    }
}

fn boundary_screen(hit: usize, miss: usize) -> Vec<u8> {
    assert!(hit > 0 && miss > 0 && hit * miss <= 32);
    let mut table = vec![KEEP; 64];
    for i in 0..hit * miss {
        if i + miss >= hit * miss {
            table[2 * i] = SWITCH_RULE;
        } else {
            table[2 * i] = (2 * (i + miss)) as u8;
        }
        if (i + 1) % miss != 0 {
            table[2 * i + 1] = (2 * (i + 1)) as u8;
        }
    }
    table
}

// Backward evaluation for exactly 60 publications at most. Outcomes after
// the last available group have no value. An unresolved run pays the
// timeout charge even if the overall deployment ends first.
fn guarded_net(env: &Pause, table: &[u8]) -> f64 {
    priced_guard(env, table, [161., 20., 16., 2.])
}
fn priced_guard(env: &Pause, table: &[u8], [entry, step, valid, timeout]: [f64; 4]) -> f64 {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut value = 0.;
    for initial in 0..2 {
        let mut next = [[-2.; 2]; 32];
        let mut now = next;
        let mut stops = 0.;
        let mut rewards = [0.; 2];
        for age in (1..=60).rev() {
            if age == 60 {
                stops = env.stop[age..].iter().map(|w| w[initial]).sum();
                next = [[-timeout * stops; 2]; 32];
            } else {
                let end = env.stop[age][initial];
                stops += end;
                for row in &mut next {
                    for x in row {
                        *x -= timeout * end;
                    }
                }
            }
            rewards.fill(0.);
            for r in age..env.stop.len() {
                for j in 0..2 {
                    rewards[j] += env.stop[r][initial] * env.future[r - age][j];
                }
            }
            let resume = change(rewards, env.flip);
            for i in 0..32 {
                let wait = change(next[i], env.flip);
                let [yes, no] = [table[2 * i], table[2 * i + 1]].map(|id| match id {
                    KEEP => [0.; 2],
                    SWITCH_RULE => resume,
                    _ => change(next[id as usize / 2], env.flip),
                });
                for j in 0..2 {
                    now[i][j] =
                        (1. - first) * wait[j] + both[j] * yes[j] + (first - both[j]) * no[j]
                            - stops * (step + valid * first);
                }
            }
            std::mem::swap(&mut now, &mut next);
        }
        value += next[0][initial] - entry * stops;
    }
    value
}

#[test]
fn cohort_policy_threshold() {
    let stable = Pause::new(0.);
    let moving = Pause::new(0.0005);
    let old = recovery_table();
    assert_eq!(old, boundary_screen(4, 8));
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    for env in [&stable, &moving] {
        let f = stream_flow(env)[59];
        let check = f.gross
            - 161. * f.entered
            - f.groups * (20. + 16. * first)
            - 2. * (f.entered - f.finished);
        assert!((guarded_net(env, &old) - check).abs() < 1e-7);
    }
    let score = |table: &[u8]| (guarded_net(&stable, table) + guarded_net(&moving, table)) / 2.;
    let mut best = (f64::NEG_INFINITY, 0, 0);
    for hit in 1..=32 {
        for miss in 1..=32 / hit {
            let net = score(&boundary_screen(hit, miss));
            if net > best.0 {
                best = (net, hit, miss);
            }
        }
    }
    println!("GUARD24 original={:.6} best={best:.6?}", score(&old));
    let chosen = boundary_screen(best.1, best.2);
    let low = guarded_net(&stable, &chosen);
    for flip in [0.0005, 0.001, 0.0025] {
        let env = Pause::new(flip);
        let high = guarded_net(&env, &chosen);
        let gain = (low + high) / 2.;
        println!(
            "GUARD24 flip={flip} low={low:.5} high={high:.5} gain={gain:.6} total={:.6}",
            gain + (stable.net + env.net) / 2.
        );
    }
}

// Registers 1..8 hold immutable values. Registers 9 and 10 are the
// recovery state and expected group number. No fixture-provided progress.
fn resident_screen(table: &[u8]) -> Program {
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    let ins = |id, op| Instruction { id, op };
    let ctx = || vec![u(1), u(2), u(3), u(4), u(5), u(6), b(7), b(8), u(9), u(10)];
    let args = |state, index| vec![1, 2, 3, 4, 5, 6, 7, 8, state, index];
    let fb = || {
        let mut p = ctx();
        p.push(b(11));
        p
    };
    let data = || {
        let mut a = args(9, 10);
        a.push(11);
        a
    };
    let blocks = vec![
        Block {
            id: "entry".into(),
            params: vec![b(0)],
            instructions: vec![
                ins(1, Op::ConstU32(0)),
                ins(2, Op::ConstU32(1)),
                ins(3, Op::ConstU32(2)),
                ins(4, Op::ConstU32(3)),
                ins(5, Op::ConstU32(10)),
                ins(6, Op::ConstU32(254)),
                ins(7, literal(b"/self/in")),
                ins(8, literal(table)),
            ],
            terminator: Terminator::Jump {
                target: "head".into(),
                args: args(1, 1),
            },
        },
        Block {
            id: "head".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::RepeatBounded {
                limit: 60,
                body: "read".into(),
                body_args: args(9, 10),
                done: "off".into(),
                done_args: vec![],
            },
        },
        Block {
            id: "read".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![7],
                next: "check".into(),
                next_args: args(9, 10),
            },
        },
        Block {
            id: "check".into(),
            params: fb(),
            instructions: vec![ins(12, Op::ByteAt(11, 4)), ins(13, Op::EqU32(12, 10))],
            terminator: Terminator::Branch {
                condition: 13,
                if_true: "first".into(),
                true_args: data(),
                if_false: "off".into(),
                false_args: vec![],
            },
        },
        Block {
            id: "first".into(),
            params: fb(),
            instructions: vec![
                ins(12, Op::ByteAt(11, 2)),
                ins(13, Op::EqU32(12, 5)),
                ins(14, Op::Add(10, 2)),
            ],
            terminator: Terminator::Branch {
                condition: 13,
                if_true: "head".into(),
                true_args: args(9, 14),
                if_false: "last".into(),
                false_args: {
                    let mut a = args(9, 14);
                    a.push(11);
                    a
                },
            },
        },
        Block {
            id: "last".into(),
            params: fb(),
            instructions: vec![
                ins(12, Op::ByteAt(11, 3)),
                ins(13, Op::Div(12, 5)),
                ins(14, Op::Add(9, 13)),
                ins(15, Op::ByteAt(8, 14)),
                ins(16, Op::Div(15, 6)),
                ins(17, Op::EqU32(16, 1)),
            ],
            terminator: Terminator::Branch {
                condition: 17,
                if_true: "head".into(),
                true_args: args(15, 10),
                if_false: "end".into(),
                false_args: vec![15],
            },
        },
        Block {
            id: "off".into(),
            params: vec![],
            instructions: vec![ins(1, literal(&[KEEP]))],
            terminator: Terminator::Return { value: 1 },
        },
        Block {
            id: "end".into(),
            params: vec![u(1)],
            instructions: vec![ins(2, Op::PackByte(1))],
            terminator: Terminator::Return { value: 2 },
        },
    ];
    let root = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_fresh_resident() {
    let root = resident_screen(&recovery_table());
    let first = (1, 1, Some(0));
    for index in [None, Some(0), Some(2)] {
        run_delayed(root.clone(), true, &[first, (1, 1, index)], KEEP);
    }
    let price = |skip: u8, hit: u8, miss: u8| {
        let trace = (0..skip + hit + miss)
            .map(|i| {
                (
                    if i < skip { 10 } else { 1 },
                    if i < skip + hit { 1 } else { 10 },
                    Some(i),
                )
            })
            .collect::<Vec<_>>();
        let (setup, run) = run_delayed(
            root.clone(),
            true,
            &trace,
            if hit == 4 { SWITCH_RULE } else { KEEP },
        );
        (setup as f64, run as f64)
    };
    let (setup, four) = price(0, 4, 0);
    let step = price(1, 4, 0).1 - four;
    let valid = (price(0, 0, 8).1 - four) / 4. - step;
    let startup = four - 4. * (step + valid);
    let timeout = price(60, 0, 0).1 - startup - 60. * step;
    assert_eq!(price(49, 3, 8), (setup, startup + 60. * step + 11. * valid));
    assert_eq!(
        price(50, 3, 7),
        (setup, startup + 60. * step + 10. * valid + timeout)
    );
    let fees = [setup + startup, step + 3., valid, timeout];
    let stable = Pause::new(0.);
    let moving = Pause::new(0.0005);
    let net = |t: &[u8]| (priced_guard(&stable, t, fees) + priced_guard(&moving, t, fees)) / 2.;
    let mut best = (f64::NEG_INFINITY, 0, 0);
    for h in 1..=32 {
        for m in 1..=32 / h {
            let v = net(&boundary_screen(h, m));
            if v > best.0 {
                best = (v, h, m);
            }
        }
    }
    println!("RESIDENT24 setup={setup} startup={startup} step={step} valid={valid} timeout={timeout} old={:.6} best={best:.6?}",net(&recovery_table()));
}

// Delay is a failed read attempt, not another hidden group transition.
// All attempts consume the same 60-slot budget.
fn delay_screen(retry: bool) -> Program {
    let mut root = resident_screen(&recovery_table());
    if retry {
        let check = root.functions[0]
            .blocks
            .iter_mut()
            .find(|x| x.id == "check")
            .unwrap();
        let Terminator::Branch {
            if_false,
            false_args,
            ..
        } = &mut check.terminator
        else {
            unreachable!()
        };
        *if_false = "head".into();
        *false_args = (1..=10).collect();
    }
    root.validate().unwrap();
    root
}

fn delayed_value(rows: &[Flow24], retry: bool, p: f64, setup: f64, stale: f64) -> f64 {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let arrivals = counts22([1. - p; 2], 59);
    let mut value = 0.;
    let mut total = 0.;
    for (i, row) in rows.iter().enumerate() {
        let probability = if retry {
            arrivals[i][0]
        } else {
            (1. - p).powi(i as i32) * if i == 59 { 1. } else { p }
        };
        // After the first successful publication, every attempted read has
        // the same failure probability conditional on reaching that attempt.
        let repeats = (row.groups - row.entered) * p / (1. - p);
        let net = row.gross
            - (setup + 16.) * row.entered
            - (14. + 7. * first) * row.groups
            - 2. * (row.entered - row.finished)
            - stale * repeats;
        value += probability * net;
        total += probability;
    }
    assert!((total - 1.).abs() < 1e-9);
    value
}

#[test]
fn cohort_policy_delays() {
    let stable = stream_flow(&Pause::new(0.));
    let moving = stream_flow(&Pause::new(0.0005));
    for retry in [false, true] {
        let root = delay_screen(retry);
        let bill = |trace: &[(u8, u8, Option<u8>)], expected| {
            run_delayed(root.clone(), true, trace, expected)
        };
        let first = (1, 1, Some(0));
        let old = (1, 1, None);
        let clean = [first, (1, 1, Some(1)), (1, 1, Some(2)), (1, 1, Some(3))];
        let (setup, paid) = bill(&clean, SWITCH_RULE);
        assert_eq!(paid, 16 + 4 * 18);
        let stale = if retry {
            let (_, once) = bill(&[first, old, clean[1], clean[2], clean[3]], SWITCH_RULE);
            let charge = once - paid;
            let (_, twice) = bill(
                &[first, old, old, clean[1], clean[2], clean[3]],
                SWITCH_RULE,
            );
            assert_eq!(twice, paid + 2 * charge);
            let mut expired = vec![old; 60];
            expired[0] = first;
            assert_eq!(bill(&expired, KEEP).1, 16 + 18 + 59 * charge + 2);
            expired[1] = (1, 1, Some(2));
            assert_eq!(bill(&expired, KEEP).1, 16 + 18 + 59 * charge + 2);
            charge
        } else {
            let (_, once) = bill(&[first, old], KEEP);
            once - 16 - 18 - 2
        };
        for p in [0., 0.001, 0.005, 0.01, 0.02, 0.05, 0.1, 0.25] {
            let gain = |rows: &[Flow24]| delayed_value(rows, retry, p, setup as f64, stale as f64);
            let net = (gain(&stable) + gain(&moving)) / 2.;
            if !retry && p == 0. {
                assert!((net - 1.568873).abs() < 1e-5);
            }
            println!("DELAY24 retry={retry} setup={setup} stale={stale} p={p} net={net:.6}");
        }
    }
}

// Distinguish repeated reads from deliveries. After the first publication,
// a stationary two-state process controls all 59 remaining attempts.
fn burst_value(rows: &[Flow24], p: f64, rho: f64, retry: bool) -> f64 {
    let mut live = [[0.; 2]; 61];
    live[1] = [1. - p, p];
    let mut done = [0.; 61];
    let mut repeats = 0.;
    for _ in 1..60 {
        let mut next = [[0.; 2]; 61];
        for n in 1..60 {
            let [ok, late] = live[n];
            let eligible = rows[n].groups - rows[n - 1].groups;
            repeats += late * eligible;
            let fail = p * (1. - rho);
            let persist = fail + rho;
            next[n + 1][0] += ok * (1. - fail);
            next[n + 1][1] += ok * fail;
            if retry {
                next[n][0] += late * (1. - persist);
                next[n][1] += late * persist;
            } else {
                done[n] += late;
            }
        }
        live = next;
    }
    for n in 1..=60 {
        done[n] += live[n][0] + live[n][1];
    }
    assert!((done.iter().sum::<f64>() - 1.).abs() < 1e-9);
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let (fixed, stale) = if retry { (225., 7.) } else { (224., 6.) };
    let mut gain = -repeats * stale;
    for (i, row) in rows.iter().enumerate() {
        gain += done[i + 1]
            * (row.gross
                - fixed * row.entered
                - (14. + 7. * first) * row.groups
                - 2. * (row.entered - row.finished));
    }
    gain
}

#[test]
fn cohort_policy_burst() {
    let samples = [0., 0.0005].map(|f| stream_flow(&Pause::new(f)));
    let value = |p, rho, retry| {
        samples
            .iter()
            .map(|rows| {
                let net = burst_value(rows, p, rho, retry);
                if rho == 0. {
                    let (setup, fee) = if retry { (209., 7.) } else { (208., 6.) };
                    let reference = delayed_value(rows, retry, p, setup, fee);
                    assert!((net - reference).abs() < 1e-7);
                }
                net / 2.
            })
            .sum::<f64>()
    };
    for rho in [0., 0.5, 0.9, 0.99] {
        for p in [0.001, 0.005, 0.01, 0.05, 0.1] {
            let stop = value(p, rho, false);
            let retry = value(p, rho, true);
            println!(
                "BURST24 rho={rho} p={p} stop={stop:.6} retry={retry:.6} best={:.6}",
                stop.max(retry).max(0.)
            );
        }
    }
}

fn streak_screen(cap: u32) -> Program {
    let mut root = delay_screen(true);
    let blocks = &mut root.functions[0].blocks;
    let counter = || Param {
        id: 40,
        ty: Type::U32,
    };
    for block in blocks.iter_mut() {
        match (&*block.id, &mut block.terminator) {
            ("entry", Terminator::Jump { args, .. }) => args.push(1),
            ("head", Terminator::RepeatBounded { body_args, .. }) => {
                block.params.push(counter());
                body_args.push(40);
            }
            ("read", Terminator::Yield { next_args, .. }) => {
                block.params.push(counter());
                next_args.push(40);
            }
            (
                "check",
                Terminator::Branch {
                    if_false,
                    false_args,
                    ..
                },
            ) => {
                block.params.insert(10, counter());
                *if_false = "late".into();
                false_args.push(40);
            }
            ("first" | "last", Terminator::Branch { true_args, .. }) => true_args.push(1),
            ("end" | "off", _) => (),
            _ => unreachable!(),
        }
    }
    let params = blocks
        .iter()
        .find(|b| b.id == "head")
        .unwrap()
        .params
        .clone();
    let mut forward: Vec<_> = (1..=10).collect();
    forward.push(41);
    blocks.push(Block {
        id: "late".into(),
        params,
        instructions: vec![
            Instruction {
                id: 41,
                op: Op::Add(40, 2),
            },
            Instruction {
                id: 42,
                op: Op::ConstU32(cap),
            },
            Instruction {
                id: 43,
                op: Op::EqU32(41, 42),
            },
        ],
        terminator: Terminator::Branch {
            condition: 43,
            if_true: "off".into(),
            true_args: vec![],
            if_false: "head".into(),
            false_args: forward,
        },
    });
    root.validate().unwrap();
    root
}

// n successful publications, k consecutive misses. Terminal misses
// branch directly to off, saving one trip through the loop header.
fn streak_value(rows: &[Flow24], p: f64, rho: f64, cap: usize, setup: f64, price: f64) -> f64 {
    let mut live = vec![vec![0.; cap]; 61];
    live[1][0] = 1.;
    let mut next = live.clone();
    let mut done = [0.; 61];
    let mut cost = 0.;
    for attempt in 1..60 {
        for row in &mut next {
            row.fill(0.);
        }
        for n in 1..=attempt {
            let eligible = rows[n].groups - rows[n - 1].groups;
            for k in 0..cap {
                let w = live[n][k];
                let late = if attempt == 1 {
                    p
                } else {
                    p * (1. - rho) + if k > 0 { rho } else { 0. }
                };
                next[n + 1][0] += w * (1. - late);
                if k + 1 == cap {
                    done[n] += w * late;
                    cost += w * late * eligible * (price - 1.);
                } else {
                    next[n][k + 1] += w * late;
                    cost += w * late * eligible * price;
                }
            }
        }
        std::mem::swap(&mut live, &mut next);
    }
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    for n in 1..=60 {
        done[n] += live[n].iter().sum::<f64>();
        let row = rows[n - 1];
        cost += done[n]
            * ((setup + 16.) * row.entered
                + (14. + 7. * first) * row.groups
                + 2. * (row.entered - row.finished)
                - row.gross);
    }
    assert!((done.iter().sum::<f64>() - 1.).abs() < 1e-9);
    -cost
}

#[test]
fn cohort_policy_streak() {
    let rows = [0., 0.0005].map(|f| stream_flow(&Pause::new(f)));
    let cases = [0.01, 0.05, 0.1];
    let mut best = [(f64::NEG_INFINITY, 0); 3];
    let mut free = best;
    for cap in [1, 2, 3, 4, 5, 8, 60] {
        let (setup, price) = match cap {
            1 => (208., 7.),
            60 => (209., 7.),
            _ => {
                let root = streak_screen(cap as u32);
                let bill = |trace: &[(u8, u8, Option<u8>)], out| {
                    run_delayed(root.clone(), true, trace, out)
                };
                let mut trace = vec![(1, 1, Some(0))];
                let old = (1, 1, None);
                trace.extend(vec![old; cap]);
                let (setup, quit) = bill(&trace, KEEP);
                let price = (quit + 1 - 16 - 18 - 2) / cap as u64;
                assert_eq!(quit, 16 + 18 + cap as u64 * price - 1 + 2);
                trace.pop();
                trace.push((1, 1, Some(1)));
                trace.extend(vec![old; cap - 1]);
                trace.extend([(1, 1, Some(2)), (1, 1, Some(3))]);
                assert_eq!(
                    bill(&trace, SWITCH_RULE),
                    (setup, 16 + 4 * 18 + 2 * (cap as u64 - 1) * price)
                );
                let mut full = (0..59).map(|i| (10, 1, Some(i))).collect::<Vec<_>>();
                full.push((10, 1, None));
                assert_eq!(bill(&full, KEEP), (setup, 16 + 59 * 11 + price + 2));
                (setup as f64, price as f64)
            }
        };
        for (i, p) in cases.into_iter().enumerate() {
            let mut net = 0.;
            let mut ideal = 0.;
            for env in &rows {
                for rho in [0., 0.99] {
                    let value = streak_value(env, p, rho, cap, setup, price);
                    if cap == 1 || cap == 60 {
                        assert!((value - burst_value(env, p, rho, cap == 60)).abs() < 1e-7);
                    }
                    net += value / 4.;
                    ideal +=
                        streak_value(env, p, rho, cap, if cap == 1 { 208. } else { 209. }, 7.) / 4.;
                }
            }
            if net > best[i].0 {
                best[i] = (net, cap);
            }
            if ideal > free[i].0 {
                free[i] = (ideal, cap);
            }
            println!("STREAK24 cap={cap} setup={setup} price={price} p={p} net={net:.6} ideal={ideal:.6}");
        }
    }
    println!("CHOICE24 best={best:.6?} free={free:.6?}");
}
