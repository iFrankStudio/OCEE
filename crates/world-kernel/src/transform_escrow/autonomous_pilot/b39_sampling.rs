use super::*;

// Codes 0 and 1 end calibration, selecting no pairing or pairing.
// Each continuing node needs one initial and six partial-parity states.
struct Plan {
    actions: [[u8; 17]; 17],
    edges: Vec<u8>,
    gain: f64,
}

fn plan(cost: f64) -> Plan {
    let mut values = [[0.0; 17]; 17];
    let mut actions = [[0; 17]; 17];
    for n in (0..=16).rev() {
        for j in 0..=n {
            let reset = 1.0 / (1.0 + 2f64.powi(j as i32) * (2.0f64 / 3.0).powi(n as i32));
            let pair = 1000.0 / 3.0 * (327.5 * reset - 194.3 * (1.0 - reset));
            actions[n][j] = u8::from(pair > 0.0);
            values[n][j] = pair.max(0.0);
            if n < 16 {
                let same = reset * 0.5 + (1.0 - reset) * 2.0 / 3.0;
                let buy = same * values[n + 1][j + 1] + (1.0 - same) * values[n + 1][j] - cost;
                if buy > values[n][j] {
                    values[n][j] = buy;
                    actions[n][j] = 2;
                }
            }
        }
    }
    let mut edges = vec![0, 0, 1, 1];
    for n in 0..16 {
        for j in 0..=n {
            if actions[n][j] != 2 {
                continue;
            }
            if n > 0 && !(j < n && actions[n - 1][j] >= 2 || j > 0 && actions[n - 1][j - 1] >= 2) {
                actions[n][j] = 0;
                continue;
            }
            actions[n][j] = u8::try_from(edges.len() / 2).unwrap();
            edges.extend([0; 14]);
        }
    }
    for n in 0..16 {
        for j in 0..=n {
            let b = actions[n][j];
            if b < 2 {
                continue;
            }
            let transitions = [
                b + 1,
                b + 2,
                b + 3,
                b + 4,
                b + 4,
                b + 3,
                b + 5,
                b + 6,
                b + 6,
                b + 5,
                actions[n + 1][j + 1],
                actions[n + 1][j],
                actions[n + 1][j],
                actions[n + 1][j + 1],
            ];
            let start = 2 * usize::from(b);
            edges[start..start + 14].copy_from_slice(&transitions);
        }
    }
    Plan {
        actions,
        edges,
        gain: values[0][0] - 22200.0,
    }
}

fn sampler(edges: &[u8]) -> Program {
    let mut root = probe_root(None);
    let blocks = &mut root.functions[0].blocks;
    let index = blocks.iter().position(|b| b.id == "plan").unwrap();
    blocks.truncate(index + 1);
    let i = |id, op| Instruction { id, op };
    blocks[index].instructions = vec![
        i(10, Op::ConstU32(120)),
        i(11, Op::Div(88, 10)),
        i(12, Op::ConstU32(1)),
        i(13, Op::ByteAt(2, 12)),
        i(14, Op::Add(13, 13)),
        i(15, Op::Add(14, 11)),
        i(16, literal(edges)),
        i(17, Op::ByteAt(16, 15)),
        i(18, Op::PackByte(17)),
        i(19, Op::Concat(3, 18)),
    ];
    blocks[index].terminator = Terminator::Return { value: 19 };
    root.validate().unwrap();
    root
}

fn transition(ps: &[Program; 2], state: u8, high: usize) -> u8 {
    let (Value::Bytes(out), _) =
        ocee_organism_vm::run_isolated(&ps[high], vec![0, state], 10000).unwrap()
    else {
        panic!("missing output")
    };
    assert_eq!(out.len(), 5);
    out[4]
}

#[test]
fn sampling_stop() {
    let p = plan(1064.);
    assert!((p.gain - 2354.859699).abs() < 1e-5);
    let root = sampler(&p.edges);
    let ps = [8, 120].map(|fee| isolated(root.clone(), fee));
    for n in 0..16 {
        for j in 0..=n {
            let start = p.actions[n][j];
            if start < 2 {
                continue;
            }
            for mask in 0..16usize {
                let x = |i: usize| (mask >> i) & 1;
                let same = (x(0) != x(1)) == (x(2) != x(3));
                let mut state = start;
                for i in 0..4 {
                    state = transition(&ps, state, x(i));
                }
                assert_eq!(state, p.actions[n + 1][j + usize::from(same)]);
            }
        }
    }
    for tape in ["CCCH", "CHCH"] {
        let mut state = p.actions[0][0];
        for n in 1..=16 {
            let mut cost = 0;
            for s in tape.bytes() {
                let x = usize::from(s == b'H');
                let (r, out) = execute_batch(
                    Policy::Calibrate,
                    64,
                    [8, 120][x],
                    &orders(4),
                    120,
                    root.clone(),
                    Some(&[state]),
                );
                assert_eq!(out, [transition(&ps, state, x)]);
                state = out[0];
                cost += r.total() as i64 - [2431, 4080][x];
            }
            println!(
                "SAMPLE tape={tape} pairs={n} state={state} cost={cost} bytes={}",
                p.edges.len()
            );
            if state < 2 {
                break;
            }
        }
        assert_eq!(state, u8::from(tape == "CCCH"));
    }
}
