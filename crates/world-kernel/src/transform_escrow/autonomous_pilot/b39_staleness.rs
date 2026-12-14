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
