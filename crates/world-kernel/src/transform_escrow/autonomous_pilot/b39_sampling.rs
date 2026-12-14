use super::*;

// Codes 0 and 1 end calibration, selecting no pairing or pairing.
// Each continuing node needs one initial and six partial-parity states.
struct Plan {
    actions: [[u8; 17]; 17],
    edges: Vec<u8>,
    gain: f64,
}

fn plan(cost: f64, compact: bool) -> Plan {
    optimize(cost, compact, [-194300. / 3., 327500. / 3.])
}

fn optimize(cost: f64, compact: bool, reward: [f64; 2]) -> Plan {
    let mut values = [[0.0; 17]; 17];
    let mut actions = [[0; 17]; 17];
    for n in (0..=16).rev() {
        for j in 0..=n {
            let reset = 1.0 / (1.0 + 2f64.powi(j as i32) * (2.0f64 / 3.0).powi(n as i32));
            let pair = reward[1] * reset + reward[0] * (1.0 - reset);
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
    let mut edges = if compact {
        vec![0, 1]
    } else {
        vec![0, 0, 1, 1]
    };
    for n in 0..16 {
        for j in 0..=n {
            if actions[n][j] != 2 {
                continue;
            }
            if n > 0 && !(j < n && actions[n - 1][j] >= 2 || j > 0 && actions[n - 1][j - 1] >= 2) {
                actions[n][j] = 0;
                continue;
            }
            let stride = if compact { 5 } else { 14 };
            actions[n][j] = u8::try_from(if compact {
                edges.len()
            } else {
                edges.len() / 2
            })
            .unwrap();
            edges.resize(edges.len() + stride, 0);
            // Only the first three sums persist. The final index may be 256.
            assert!(edges.len() <= if compact { 257 } else { 512 });
        }
    }
    for n in 0..16 {
        for j in 0..=n {
            let b = actions[n][j];
            if b < 2 {
                continue;
            }
            if compact {
                for h in 0..5 {
                    edges[usize::from(b) + h] = actions[n + 1][j + usize::from(h % 2 == 0)];
                }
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
        gain: values[0][0] - ((reward[0] + reward[1]) / 2.).max(0.),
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
    let p = plan(1064., false);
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
fn compact_sampler(table: Option<&[u8]>) -> Program {
    let mut p = sampler(table.unwrap_or(&[0]));
    let block = p.functions[0].blocks.last_mut().unwrap();
    let ops = &mut block.instructions;
    ops.retain(|i| i.id != 14);
    ops.iter_mut().find(|i| i.id == 15).unwrap().op = Op::Add(13, 11);
    if table.is_none() {
        ops.retain(|i| i.id != 16 && i.id != 17);
        ops.iter_mut().find(|i| i.id == 18).unwrap().op = Op::PackByte(15);
    }
    p.validate().unwrap();
    p
}

fn check_compact(cost: f64, rounds: usize, tapes: [&str; 2]) -> i64 {
    let p = plan(cost, true);
    let roots = [compact_sampler(None), compact_sampler(Some(&p.edges))];
    let ps = roots
        .each_ref()
        .map(|root| [8, 120].map(|fee| isolated(root.clone(), fee)));
    for n in 0..16 {
        for j in 0..=n {
            let start = p.actions[n][j];
            if start < 2 {
                continue;
            }
            for mask in 0..16usize {
                let mut state = start;
                for i in 0..4 {
                    state = transition(&ps[usize::from(i == 3)], state, (mask >> i) & 1);
                }
                let same = usize::from(mask.count_ones() % 2 == 0);
                assert_eq!(state, p.actions[n + 1][j + same]);
            }
        }
    }
    let mut price = None;
    for (index, tape) in tapes.into_iter().enumerate() {
        let mut state = p.actions[0][0];
        for n in 1..=rounds {
            let mut paid = 0;
            for (i, s) in tape.bytes().enumerate() {
                let x = usize::from(s == b'H');
                let slot = usize::from(i == 3);
                let (r, out) = execute_batch(
                    Policy::Calibrate,
                    64,
                    [8, 120][x],
                    &orders(4),
                    120,
                    roots[slot].clone(),
                    Some(&[state]),
                );
                assert_eq!(out, [transition(&ps[slot], state, x)]);
                state = out[0];
                paid += r.total() as i64 - [2431, 4080][x];
            }
            println!(
                "COMPACT_PAIR tape={tape} n={n} state={state} paid={paid} bytes={} value={}",
                p.edges.len(),
                p.gain
            );
            assert_eq!(*price.get_or_insert(paid), paid);
            if state < 2 {
                break;
            }
        }
        if rounds == 16 {
            assert_eq!(state, u8::from(index == 0));
            deploy(state);
        }
    }
    price.unwrap()
}

#[test]
fn sampling_compact() {
    assert_eq!(check_compact(548., 1, ["CCCH", "CHCH"]), 234);
    let price = check_compact(234., 1, ["CCHC", "HHCC"]);
    assert_eq!(price, 244);
}

fn deploy(state: u8) {
    let mode = match state {
        0 => Pairing::Never,
        1 => Pairing::Always,
        _ => panic!("still sampling"),
    };
    let entry = probes();
    let continuation = [8, 120].map(|fee| isolated(renewal_probe(true, mode), fee));
    let mut counts = [0; 4];
    let mut train = 0;
    for _ in 0..2 {
        let t = market("CH", counts, true, &entry);
        counts = prior(&t);
        train += t.net;
    }
    assert_eq!(counts, [0, 1, 0, 0]);
    for tape in ["CCCCCC", "CHCHCH"] {
        let t = monitored(tape, counts, true, &entry, Some((mode, &continuation)));
        assert_eq!(&t.path[..3], "C-C");
        assert_eq!(t.path.as_bytes()[3] != b'-', state == 1);
        println!(
            "DEPLOY_SAMPLE state={state} training={train} tape={tape} path={} net={}",
            t.path, t.net
        );
    }
}

#[test]
fn sampling_deploy() {
    assert_eq!(plan(244., true).edges, plan(234., true).edges);
    assert_eq!(check_compact(244., 16, ["CCCH", "CHCH"]), 244);
}

// No conditioning on the deployment prefix: measure every effect of installing
// a continuation policy before the third market starts.
#[test]
fn sampling_scope() {
    let ps = probes();
    let audit = [8, 120].map(|fee| isolated(renewal_probe(true, Pairing::Always), fee));
    let mut totals = [[0.0; 9]; 2];
    for mask in 0..128 {
        let bit = |i: i32| if mask & (1 << i) == 0 { 'C' } else { 'H' };
        let a = format!("C{}", bit(0));
        let b = format!("C{}", bit(1));
        let t = format!("C{}{}{}{}{}", bit(2), bit(3), bit(4), bit(5), bit(6));
        let first = market(&a, [0; 4], false, &ps);
        let second = market(&b, prior(&first), false, &ps);
        let train = first.net + second.net;
        let c = prior(&second);
        let plain = market(&t, c, false, &ps);
        let paired = monitored(&t, c, false, &ps, Some((Pairing::Always, &audit)));
        let event = first.path == "CH" && second.path == "C-" && plain.path.starts_with("C-C");
        let d = (paired.net - plain.net) as f64;
        let k = flips(&a) + flips(&b);
        let h = flips(&t);
        let raw = 4490 - 1649 * format!("{a}{b}{t}").matches('H').count() as i64;
        for (j, w) in [weight(k + h, 7), weight(k, 2) * weight(h, 5)]
            .into_iter()
            .enumerate()
        {
            let row = &mut totals[j];
            row[0] += w;
            row[1] += w * d;
            if event {
                row[2] += w * d;
                row[3] += w;
            }
            row[4] += w * (train + plain.net) as f64;
            row[5] += w * raw as f64;
            let meters = |trial: &Trial| trial.path.bytes().filter(|&s| s != b'-').count();
            let training = meters(&first) + meters(&second);
            row[6] += w * (training + meters(&plain)) as f64;
            row[7] += w * (training + meters(&paired)) as f64;
            row[8] += w * (6790 - 2576 * format!("{a}{b}{t}").matches('H').count() as i64) as f64;
        }
    }
    for (j, row) in totals.iter().enumerate() {
        assert!((row[0] - 1.0).abs() < 1e-9);
        assert!((row[3] - 1.0 / 3.0).abs() < 1e-9);
        assert!((row[2] / row[3] - [-194.3, 327.5][j]).abs() < 1e-8);
        println!("SCOPE model={j} summary={row:?}");
        for pair in 0..=1 {
            let net = row[4] + pair as f64 * row[1];
            let refund = (row[5] - net) / row[6 + pair];
            println!(
                "OPT_OUT model={j} pair={pair} refund={refund} free={}",
                net + 266.0 * row[6 + pair]
            );
        }
    }
}
#[test]
fn sampling_outside_option() {
    for fee in [8, 120] {
        let batch = paid_batch(Policy::Calibrate, 64, fee, &orders(4), 120);
        assert_eq!(batch.total(), if fee == 8 { 2431 } else { 4080 });
    }
}
fn priced_market(
    t: &str,
    c: Counts,
    fee: i64,
    entry: &[Program; 2],
    later: &[Program; 2],
) -> Trial {
    let mut memory = boundary(c);
    let mut path = String::new();
    let mut net = 0;
    let mut skip = 0;
    for (i, s) in t.bytes().enumerate() {
        if skip > 0 {
            skip -= 1;
            net -= 777;
            path.push('-');
            continue;
        }
        let x = usize::from(s == b'H');
        let ps = if i == 0 { entry } else { later };
        let mut input = vec![0];
        input.extend(&memory);
        let (Value::Bytes(raw), _) = ocee_organism_vm::run_isolated(&ps[x], input, 10000).unwrap()
        else {
            panic!("receipt")
        };
        memory = raw[4..].to_vec();
        skip = memory[8];
        net += [449, -1200][x] - fee;
        path.push(s as char);
    }
    Trial { path, memory, net }
}

#[test]
fn sampling_reprice() {
    for fee in [0, 10, 47, 137, 266] {
        let [entry, audit] = [false, true].map(|paired| {
            let mut p = probe_root(Some((1226 - fee, 423 + fee, true)));
            if !paired {
                let block = p.functions[0]
                    .blocks
                    .iter_mut()
                    .find(|b| b.id == "count")
                    .unwrap();
                block
                    .instructions
                    .iter_mut()
                    .find(|i| i.id == 69)
                    .unwrap()
                    .op = Op::Div(15, 12);
            }
            [8, 120].map(|f| isolated(p.clone(), f))
        });
        let mut gains = [[0.0; 2]; 2];
        for mask in 0..128 {
            let bit = |i: i32| if mask & (1 << i) == 0 { 'C' } else { 'H' };
            let a = format!("C{}", bit(0));
            let b = format!("C{}", bit(1));
            let t = format!("C{}{}{}{}{}", bit(2), bit(3), bit(4), bit(5), bit(6));
            let run = |t: &str, c, later: &[Program; 2]| {
                priced_market(t, c, i64::from(fee), &entry, later)
            };
            let x = run(&a, [0; 4], &entry);
            let y = run(&b, prior(&x), &entry);
            let raw = 4490 - 1649 * format!("{a}{b}{t}").matches('H').count() as i64;
            let k = flips(&a) + flips(&b);
            let h = flips(&t);
            for (j, arm) in [&entry, &audit].into_iter().enumerate() {
                let delta = (x.net + y.net + run(&t, prior(&y), arm).net - raw) as f64;
                gains[0][j] += weight(k + h, 7) * delta;
                gains[1][j] += weight(k, 2) * weight(h, 5) * delta;
            }
        }
        if fee == 266 {
            for (row, target) in gains
                .iter()
                .zip([[-2358.738095, -2429.12619], [-2701.997222, -2605.883333]])
            {
                for (value, expected) in row.iter().zip(target) {
                    assert!((value - expected).abs() < 1e-5);
                }
            }
        }
        println!("REPRICED fee={fee} vs_raw={gains:?}");
    }
}

// Returns probability-weighted profit and expected number of observations.
// All paths in the slice have identical paid histories at this decision.
fn information(paths: &[(u8, f64)], bit: u8, fee: f64) -> (f64, f64) {
    if bit == 7 {
        return (0., 0.);
    }
    let (cheap, high): (Vec<_>, Vec<_>) = paths
        .iter()
        .copied()
        .partition(|(x, _)| x & (1 << bit) == 0);
    let c = cheap.iter().map(|x| x.1).sum::<f64>();
    let h = high.iter().map(|x| x.1).sum::<f64>();
    let raw = 449. * c - 1200. * h;
    let immediate = raw.max(-777. * (c + h)).max(679. * c - 1897. * h);
    let (future, visits) = information(paths, bit + 1, fee);
    let skip = immediate + future;
    if bit == 6 {
        return (skip, visits);
    }
    let (low_v, low_n) = information(&cheap, bit + 1, fee);
    let (high_v, high_n) = information(&high, bit + 1, fee);
    let take = raw - fee * (c + h) + low_v + high_v;
    if take > skip + 1e-10 {
        (take, c + h + low_n + high_n)
    } else {
        (skip, visits)
    }
}

#[test]
fn sampling_information() {
    for reset in [0., 0.5, 1.] {
        let paths: Vec<_> = (0..128u8)
            .map(|bits| {
                // Bits 0 and 1 each follow a known C. Bits 2..6 form one market.
                let k = (bits & 3).count_ones() as usize;
                let t = bits >> 2;
                let h = (t ^ (t << 1) & 31).count_ones() as usize;
                let w = (1. - reset) * weight(k + h, 7) + reset * weight(k, 2) * weight(h, 5);
                (bits, w)
            })
            .collect();
        assert!((paths.iter().map(|x| x.1).sum::<f64>() - 1.).abs() < 1e-9);
        let base = information(&paths, 0, f64::INFINITY).0;
        let mut lo = -1;
        let mut hi = 5000;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if information(&paths, 0, f64::from(mid)).0 > base + 1e-8 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for fee in [0, 47, 137, 266] {
            let (v, n) = information(&paths, 0, f64::from(fee));
            assert!(v >= base - 1e-8 && n <= 6.0 + 1e-8);
            println!(
                "INFO reset={reset} fee={fee} base={} gain={} n={n} ceiling={lo}",
                base + 3. * 679.,
                v - base
            );
        }
    }
}

fn export_price() -> Program {
    let mut root = trader(Policy::Calibrate, 24);
    for b in &mut root.functions[0].blocks {
        if let Terminator::RepeatBounded { done_args, .. } = &mut b.terminator {
            done_args.push(81);
        }
        if b.id == "done" {
            b.params.push(Param {
                id: 81,
                ty: Type::U32,
            });
            b.instructions.push(Instruction {
                id: 11,
                op: Op::PackByte(81),
            });
            b.instructions.push(Instruction {
                id: 12,
                op: Op::Concat(10, 11),
            });
            b.terminator = Terminator::Return { value: 12 };
        }
    }
    root.validate().unwrap();
    root
}

#[test]
fn sampling_export() {
    let policy = Policy::Calibrate;
    for fee in [8, 120] {
        let raw = paid_batch(policy, 64, fee, &orders(4), 120);
        let (r, receipt) =
            execute_batch(policy, 64, fee, &orders(4), 120, export_price(), Some(&[]));
        assert_eq!(r.path, raw.path);
        assert_eq!(receipt, [fee as u8]);
        println!(
            "EXPORT_ONLY fee={fee} cost={}",
            r.total() as i64 - raw.total() as i64
        );
    }
}
fn select_next(ids: [u8; 2]) -> Program {
    let mut root = export_price();
    let b = root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "done")
        .unwrap();
    let i = |id, op| Instruction { id, op };
    b.instructions.retain(|i| i.id != 11 && i.id != 12);
    b.instructions.extend([
        i(11, Op::ConstU32(120)),
        i(12, Op::Div(81, 11)),
        i(13, literal(&ids)),
        i(14, Op::ByteAt(13, 12)),
        i(15, Op::PackByte(14)),
        i(16, Op::Concat(10, 15)),
    ]);
    b.terminator = Terminator::Return { value: 16 };
    root.validate().unwrap();
    root
}

#[test]
fn sampling_select() {
    for ids in [[1, 2], [2, 1]] {
        for x in 0..2 {
            let (r, out) = execute_batch(
                Policy::Calibrate,
                64,
                [8, 120][x],
                &orders(4),
                120,
                select_next(ids),
                Some(&[]),
            );
            assert_eq!(out, [ids[x]]);
            println!(
                "SELECT_NEXT ids={ids:?} x={x} cost={}",
                r.total() as i64 - [2431, 4080][x]
            );
        }
    }
}

// Fixed actions before the next paid decision. No state advances based
// on prices during these open-loop actions. Empty successors end the chain.
const SEGMENTS: [(&str, Option<[u8; 2]>); 15] = [
    ("", Some([1, 2])),
    ("", Some([3, 4])),
    ("", Some([4, 5])),
    ("", Some([6, 7])),
    ("RRRRR", None),
    ("", Some([7, 8])),
    ("V", Some([9, 10])),
    ("RRRR", None),
    ("", Some([11, 12])),
    ("VV", None),
    ("RR", None),
    ("L", Some([13, 14])),
    ("RRR", None),
    ("L", None),
    ("R", None),
];

fn paid_action(action: u8, x: usize) -> (i64, u8) {
    let fee = [8, 120][x];
    let values = orders(4);
    let base = match action {
        b'R' => Policy::Calibrate,
        b'V' => Policy::BareVerify,
        b'L' => Policy::Lean,
        index => {
            let ids = SEGMENTS[index as usize].1.unwrap();
            let (r, out) = execute_batch(
                Policy::Calibrate,
                64,
                fee,
                &values,
                120,
                select_next(ids),
                Some(&[]),
            );
            assert_eq!(out, [ids[x]]);
            assert_eq!(r.total(), [2431 + 22, 4080 + 22][x]);
            return (2880 - r.total() as i64, out[0]);
        }
    };
    (
        2880 - paid_batch(base, 64, fee, &values, 120).total() as i64,
        0,
    )
}

fn execute_tree(bits: u8, mut step: impl FnMut(u8, usize) -> (i64, u8)) -> (i64, String) {
    let mut id = 0;
    let mut i = 0;
    let mut net = 0;
    let mut trace = String::new();
    loop {
        let (fixed, branch) = SEGMENTS[id as usize];
        for action in fixed.bytes().chain(branch.map(|_| id)) {
            assert!(i < 7);
            if i <= 2 {
                net += step(b'V', 0).0;
                trace.push('V');
            }
            let (gain, next) = step(action, usize::from((bits >> i) & 1));
            net += gain;
            if action < 15 {
                id = next;
                trace.push('M');
            } else {
                trace.push(action as char);
            }
            i += 1;
        }
        if branch.is_none() {
            break;
        }
    }
    assert_eq!(i, 7);
    (net, trace)
}

#[test]
fn sampling_tree() {
    let mut cache = std::collections::BTreeMap::new();
    let mut totals = [[0.; 3]; 2];
    for bits in 0..128u8 {
        let result = execute_tree(bits, |a, x| {
            *cache.entry((a, x)).or_insert_with(|| paid_action(a, x))
        });
        if bits == 0 || bits == 7 {
            assert_eq!(execute_tree(bits, paid_action), result);
            println!("TREE_NATIVE bits={bits} result={result:?}");
        }
        let k = (bits & 3).count_ones() as usize;
        let t = bits >> 2;
        let h = (t ^ ((t << 1) & 31)).count_ones() as usize;
        for (j, w) in [weight(k + h, 7), weight(k, 2) * weight(h, 5)]
            .into_iter()
            .enumerate()
        {
            totals[j][0] += w * result.0 as f64;
            totals[j][1] += w * result.1.matches('M').count() as f64;
            totals[j][2] += w * (3 * 679 + 7 * 449 - 1649 * bits.count_ones() as i64) as f64;
        }
    }
    let paths: Vec<_> = (0..128u8)
        .map(|bits| {
            let k = (bits & 3).count_ones() as usize;
            let t = bits >> 2;
            (
                bits,
                weight(k + (t ^ ((t << 1) & 31)).count_ones() as usize, 7),
            )
        })
        .collect();
    let (value, count) = information(&paths, 0, 22.);
    assert!((totals[0][0] - 3. * 679. - value).abs() < 1e-8);
    assert!((totals[0][1] - count).abs() < 1e-8);
    println!("TREE_TOTAL distinct={} results={totals:?}", cache.len());
}
#[test]
fn sampling_opt_in() {
    let schedule = |n: f64| optimize(244., true, [11.75 * n, -7712. / 90. * n]);
    assert_eq!(schedule(1000.).actions[0][0], 0);
    let p = schedule(10000.);
    assert!((p.gain - 3103.761409).abs() < 1e-5);
    let roots = [compact_sampler(None), compact_sampler(Some(&p.edges))];
    let ps = roots
        .each_ref()
        .map(|root| [8, 120].map(|fee| isolated(root.clone(), fee)));
    for tape in ["CCCH", "CHCH"] {
        let mut state = p.actions[0][0];
        let mut paid = 0;
        let mut n = 0;
        while state >= 2 {
            assert!(n < 16);
            let mut cost = 0;
            for (i, s) in tape.bytes().enumerate() {
                let x = usize::from(s == b'H');
                let slot = usize::from(i == 3);
                let (r, out) = execute_batch(
                    Policy::Calibrate,
                    64,
                    [8, 120][x],
                    &orders(4),
                    120,
                    roots[slot].clone(),
                    Some(&[state]),
                );
                assert_eq!(out, [transition(&ps[slot], state, x)]);
                state = out[0];
                cost += r.total() as i64 - [2431, 4080][x];
            }
            n += 1;
            assert_eq!(state, p.actions[n][if tape == "CCCH" { 0 } else { n }]);
            assert!(cost <= 244);
            paid += cost;
        }
        assert_eq!(state, u8::from(tape == "CHCH"));
        let (net, path) = if state == 1 {
            execute_tree(0, paid_action)
        } else {
            let path = "VRVRVRRRRR";
            (
                path.bytes()
                    .map(|action| paid_action(action, 0).0)
                    .sum::<i64>(),
                path.into(),
            )
        };
        println!("OPT_IN tape={tape} pairs={n} paid={paid} state={state} path={path} net={net} incremental={}",net-5180-paid);
    }
}

#[path = "b39_staleness.rs"]
mod staleness;
