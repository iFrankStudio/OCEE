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
