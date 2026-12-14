use super::*;

const STRIDE: u8 = 9;
const HISTORY: u8 = 16;

fn evidence_table() -> Vec<u8> {
    (0..HISTORY * STRIDE)
        .map(|x| STRIDE * (x / STRIDE + x % STRIDE % 2))
        .collect()
}

fn charge(root: Program, state: u8, x: usize) -> (u8, i64) {
    let (r, out) = execute_batch(
        Policy::Calibrate,
        64,
        [8, 120][x],
        &orders(4),
        120,
        root,
        Some(&[state]),
    );
    assert_eq!(out.len(), 1);
    (out[0], r.total() as i64 - [2431, 4080][x])
}

#[test]
fn staleness_receipts() {
    let roots = [
        compact_sampler(None),
        compact_sampler(Some(&evidence_table())),
    ];
    let ps = roots
        .each_ref()
        .map(|r| [8, 120].map(|f| isolated(r.clone(), f)));
    // Cache only identical VM calls, including the input byte and paid price.
    let mut cache = std::collections::BTreeMap::new();
    for j in 0..HISTORY {
        for mask in 0..256u16 {
            let mut state = STRIDE * j;
            for i in 0..8 {
                let slot = usize::from(i == 7);
                let x = usize::from((mask >> i) & 1);
                state = *cache
                    .entry((slot, state, x))
                    .or_insert_with(|| transition(&ps[slot], state, x));
            }
            let before = (mask & 15).count_ones() % 2;
            let after = (mask >> 4).count_ones() % 2;
            assert_eq!(state, STRIDE * (j + u8::from(before != after)));
        }
    }
    let mut state = 0;
    for tape in ["CHCHCCCH", "CCCHCHCC"] {
        let mut cost = 0;
        for (i, s) in tape.bytes().enumerate() {
            let slot = usize::from(i == 7);
            let x = usize::from(s == b'H');
            let (next, fee) = charge(roots[slot].clone(), state, x);
            assert_eq!(next, transition(&ps[slot], state, x));
            state = next;
            cost += fee;
        }
        assert_eq!(state, STRIDE);
        println!(
            "STALE tape={tape} count={} cost={cost} unique={}",
            state / STRIDE,
            cache.len()
        );
    }
}

// At a pair boundary, state = 30*(2*disagreements + first_class)
// + 5*agreements. The low digit accumulates four paid price bits.
// Four disagreements cannot recover. Reserve 240..244 for that case.
const EXIT: u8 = 240;

fn risk(j: u8) -> f64 {
    let [q, r] = [0.42305796593485423f64, 0.4373515944480599];
    let odds = (q / r).powi(j.into()) * ((1. - q) / (1. - r)).powi(16 - i32::from(j));
    0.1 / (1. + odds)
}

fn enable(j: u8) -> bool {
    3148.228492110646 - 70907.2514936544 * risk(j) > 0.
}

fn segment_table(stage: usize) -> Vec<u8> {
    (0..EXIT + 5)
        .map(|x| {
            if x >= EXIT {
                return if stage == 4 { 0 } else { EXIT };
            }
            let periods = x / 30;
            let votes = (x % 30 / 5 + u8::from(x % 5 % 2 == 0)).min(5);
            if stage == 1 {
                return 30 * periods + 5 * votes;
            }
            let shared = u8::from(votes == 5);
            if stage == 2 {
                return (periods / 2 * 2 + shared) * 30;
            }
            let mismatch = periods / 2 + u8::from(periods % 2 != shared);
            if stage == 3 {
                60 * mismatch
            } else {
                u8::from(enable(mismatch))
            }
        })
        .collect()
}

fn stage_at(i: usize) -> usize {
    if i % 4 != 3 {
        0
    } else if i % 32 != 31 {
        1
    } else if i % 64 != 63 {
        2
    } else if i == 1023 {
        4
    } else {
        3
    }
}

#[test]
fn staleness_decision() {
    let roots: Vec<_> = (0..5)
        .map(|stage| {
            if stage == 0 {
                compact_sampler(None)
            } else {
                compact_sampler(Some(&segment_table(stage)))
            }
        })
        .collect();
    let ps: Vec<_> = roots
        .iter()
        .map(|p| [8, 120].map(|f| isolated(p.clone(), f)))
        .collect();
    let mut prices = [0; 5];
    for slot in 0..5 {
        for x in 0..2 {
            let seed = if slot == 0 { 0 } else { 110 };
            let (observed, cost) = charge(roots[slot].clone(), seed, x);
            assert_eq!(observed, transition(&ps[slot], seed, x));
            if x == 0 {
                prices[slot] = cost;
            } else {
                assert_eq!(cost, prices[slot]);
            }
        }
    }
    let mut cache = std::collections::BTreeMap::new();
    for disagreements in [0, 3, 4, 16] {
        let mut state = 0;
        let mut total = 0;
        for i in 0..1024 {
            let segment = i / 64;
            let phase = i / 32 % 2;
            let pair = i / 4 % 8;
            let agree = pair
                < if phase == 1 && segment < disagreements {
                    4
                } else {
                    5
                };
            let x = if agree { [0, 1, 0, 1] } else { [0, 0, 0, 1] }[i % 4];
            let slot = stage_at(i);
            state = *cache
                .entry((slot, state, x))
                .or_insert_with(|| transition(&ps[slot], state, x));
            total += prices[slot];
            if slot == 3 {
                assert_eq!(state, 60 * (segment + 1).min(disagreements).min(4) as u8);
            }
        }
        assert_eq!(state, u8::from(disagreements <= 3));
        println!("RISK_DECISION disagreements={disagreements} posterior={} on={state} rates={prices:?} cost={total}",risk(disagreements as u8));
    }
}
// Each coordinate counts how often the two markets agreed on flipping.
// Integrate over the unknown initial type rather than treating it as observed.
fn evidence_law() -> Vec<(f64, f64)> {
    let choose = [1., 8., 28., 56., 70., 56., 28., 8., 1.];
    let mut law = vec![];
    for i in 0..=8 {
        for j in 0..=8 {
            let s = |k: usize| 2f64.powi(k as i32) / 3f64.powi(8);
            let r = 0.5f64.powi(8);
            let steady = (s(i) * s(j) + r * r) * 0.5;
            let changed = (s(i) + s(j)) * r * 0.5;
            law.push((
                steady * choose[i] * choose[j],
                (0.9 + 0.1 * changed / steady).ln(),
            ));
        }
    }
    law
}

#[test]
fn staleness_information() {
    let law = evidence_law();
    assert!((law.iter().map(|(w, l)| w * l.exp()).sum::<f64>() - 1.).abs() < 1e-10);
    let step = 0.0001;
    let grid: Vec<_> = law
        .iter()
        .map(|&(w, l)| (w, (l / step).floor() as i32))
        .collect();
    let min = grid.iter().map(|p| p.1).min().unwrap();
    let width = (grid.iter().map(|p| p.1).max().unwrap() - min) as usize;
    let mut dist = vec![1.0];
    for n in 1..=16 {
        let mut next = vec![0.; dist.len() + width];
        for &(w, key) in &grid {
            let offset = (key - min) as usize;
            for (to, from) in next[offset..].iter_mut().zip(&dist) {
                *to += w * from;
            }
        }
        dist = next;
        assert!((dist.iter().sum::<f64>() - 1.).abs() < 1e-10);
        let value = |error: i32| {
            dist.iter()
                .enumerate()
                .map(|(i, w)| {
                    let log_lr = step * f64::from(i as i32 + n * min + error);
                    0.5 * w * (3148.228492110646 - 3942.4966572547933 * log_lr.exp()).max(0.)
                })
                .sum::<f64>()
        };
        let (lower, upper) = (value(n), value(0));
        assert!(upper >= lower && upper <= 1574.12);
        if n == 16 {
            assert!(lower >= 1.48768);
        }
        println!("FULL_EVIDENCE n={n} lower={lower} upper={upper}");
    }
}

// Posterior over the current type after observing n matching pairs
// before the possible shift, and i fresh pairs of which s matched.
fn refresh(n: i32, j: u8) -> (f64, Vec<u8>) {
    priced_refresh(n, j, 244.)
}

fn priced_refresh(n: i32, j: u8, fee: f64) -> (f64, Vec<u8>) {
    let old = 1. / (1. + (4f64 / 3.).powi(n));
    let prior = old + (1. - 2. * old) * risk(j);
    let mut v = [[0.; 5]; 5];
    let mut state = [[0u8; 5]; 5];
    let mut table = vec![0, 1];
    for i in (0..=4).rev() {
        for s in 0..=i {
            let p =
                prior / (prior + (1. - prior) * 2f64.powi(s as i32) * (2f64 / 3.).powi(i as i32));
            let deploy = (1. - p) * 117500. - p * 77120000. / 90.;
            v[i][s] = deploy.max(0.);
            state[i][s] = u8::from(deploy > 0.);
            if i == 4 {
                continue;
            }
            let m = 2. / 3. - p / 6.;
            let buy = m * v[i + 1][s + 1] + (1. - m) * v[i + 1][s] - fee;
            if buy > v[i][s] {
                state[i][s] = table.len() as u8;
                for h in 0..5 {
                    table.push(state[i + 1][s + usize::from(h % 2 == 0)]);
                }
                v[i][s] = buy;
            }
        }
    }
    table[0] = state[0][0];
    (v[0][0], table)
}

fn replay_refresh(table: &[u8]) -> Vec<(usize, u8)> {
    let ps = [compact_sampler(None), compact_sampler(Some(table))]
        .map(|p| [8, 120].map(|x| isolated(p.clone(), x)));
    for start in (2..table.len()).step_by(5) {
        for mask in 0..16usize {
            let mut state = start as u8;
            for i in 0..4 {
                state = transition(&ps[usize::from(i == 3)], state, (mask >> i) & 1);
            }
            assert_eq!(state, table[start + (mask.count_ones() as usize) % 2]);
        }
    }
    (0..16)
        .map(|mask| {
            let mut state = table[0];
            let mut pairs = 0;
            while state >= 2 {
                assert!(pairs < 4);
                let matches = mask & (1 << pairs) != 0;
                for (i, x) in [0, usize::from(matches), 0, 1].into_iter().enumerate() {
                    state = transition(&ps[usize::from(i == 3)], state, x);
                }
                pairs += 1;
            }
            (pairs, state)
        })
        .collect()
}

#[test]
fn staleness_refresh() {
    let baseline = replay_refresh(&refresh(9, 0).1);
    for j in [0, 8, 16] {
        let (value, table) = refresh(9, j);
        assert_eq!(replay_refresh(&table), baseline);
        println!("REFRESH j={j} value={value} policy={baseline:?}");
    }
    for n in 0..=16 {
        let a = replay_refresh(&refresh(n, 0).1);
        let b = replay_refresh(&refresh(n, 16).1);
        let changes = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        if changes > 0 {
            println!("SENSITIVE n={n} changes={changes}");
        }
    }
}
// Merge equivalent reachable subtrees. The four-receipt parity is
// evaluated in the VM, never by the host during execution.
fn intern(src: &[u8], node: u8, dst: &mut Vec<u8>) -> u8 {
    if node < 2 {
        return node;
    }
    let a = intern(src, src[node as usize], dst);
    let b = intern(src, src[node as usize + 1], dst);
    for i in (2..dst.len()).step_by(5) {
        if dst[i] == a && dst[i + 1] == b {
            return i as u8;
        }
    }
    let id = dst.len();
    dst.extend([a, b, a, b, a]);
    assert!(dst.len() <= 256);
    id as u8
}

fn run_link(n: usize, limit: u8, quote: f64, example: u8, matches: usize) {
    let mut end = segment_table(3);
    for code in &mut end {
        *code = 2 + 5 * (*code / 60).min(limit);
    }
    let mut pre = vec![0, 1];
    let mut repeat = vec![0, 1];
    let mut joint = vec![0, 1];
    let mut starts = vec![];
    for j in 0..=limit {
        let (_, single) = priced_refresh(n as i32, j, quote);
        let id = if n == 6 {
            // Reproduce the original 14i program size and measured fee.
            let offset = joint.len() as u8 - 2;
            let shift = |x: u8| if x >= 2 { x + offset } else { x };
            joint.extend(single[2..].iter().copied().map(shift));
            shift(single[0])
        } else {
            intern(&single, single[0], &mut joint)
        };
        starts.push(id);
        for h in 0..5 {
            repeat.push(if h % 2 == 0 { 2 + 5 * j } else { 0 });
            pre.push(if h % 2 == 0 { id } else { 0 });
        }
    }
    let mut policies = Vec::new();
    for id in starts {
        joint[0] = id;
        policies.push(replay_refresh(&joint));
    }
    joint[0] = 0;
    let tables = [
        None,
        Some(segment_table(1)),
        Some(segment_table(2)),
        Some(segment_table(3)),
        Some(end),
        Some(repeat.to_vec()),
        Some(pre),
        Some(joint),
    ];
    let roots = tables.map(|table| compact_sampler(table.as_deref()));
    let ps = roots
        .each_ref()
        .map(|p| [8, 120].map(|fee| isolated(p.clone(), fee)));
    let mut cache = std::collections::BTreeMap::new();
    let mut price = None;
    for j in [0, example] {
        let mut state = 0;
        for i in 0..1024 + 4 * n {
            let (slot, x) = if i < 1024 {
                let votes = if i / 64 < usize::from(j) && i % 64 >= 32 {
                    4
                } else {
                    5
                };
                let same = i / 4 % 8 < votes;
                (stage_at(i), [0, usize::from(same), 0, 1][i % 4])
            } else {
                (
                    if i == 1023 + 4 * n {
                        6
                    } else if i % 4 == 3 {
                        5
                    } else {
                        0
                    },
                    i % 2,
                )
            };
            let next = *cache
                .entry((slot, state, x))
                .or_insert_with(|| transition(&ps[slot], state, x));
            if i == 1023 {
                assert_eq!(charge(roots[slot].clone(), state, x).0, next);
            }
            state = next;
        }
        let mut pairs = 0;
        while state >= 2 {
            assert!(pairs < 4);
            let mut cost = 0;
            for (i, x) in [0, usize::from(pairs < matches), 0, 1]
                .into_iter()
                .enumerate()
            {
                let slot = if i == 3 { 7 } else { 0 };
                let (out, fee) = charge(roots[slot].clone(), state, x);
                assert_eq!(out, transition(&ps[slot], state, x));
                cost += fee;
                state = out;
            }
            assert_eq!(*price.get_or_insert(cost), cost);
            pairs += 1;
        }
        assert_eq!((pairs, state), if j == 0 { (matches, 1) } else { (4, 0) });
        let fee = price.unwrap();
        let repriced =
            replay_refresh(&priced_refresh(n as i32, j, fee as f64).1)[(1 << matches) - 1];
        if n == 15 {
            assert_eq!(repriced, (pairs, state));
        };
        println!("LINK n={n} j={j} pairs={pairs} state={state} fee={fee} repriced={repriced:?}");
    }

    let mut changed = 0;
    for j in 0..=16 {
        let planned = &policies[usize::from(j.min(limit))];
        assert_eq!(
            &replay_refresh(&priced_refresh(n as i32, j, quote).1),
            planned
        );
        let actual = replay_refresh(&priced_refresh(n as i32, j, price.unwrap() as f64).1);
        changed += actual.iter().zip(planned).filter(|(a, b)| a != b).count();
    }
    println!("LINK_CHECK n={n} changed={changed}");
}

#[test]
fn staleness_link() {
    run_link(6, 1, 244., 1, 3);
    run_link(15, 2, 202., 3, 1);
}

#[path = "b39_allocation.rs"]
mod allocation;
