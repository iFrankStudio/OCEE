use super::*;

type Counts = [u8; 4];
fn boundary(counts: Counts) -> Vec<u8> {
    let mut m = COLD.to_vec();
    m[..4].copy_from_slice(&counts);
    m
}

fn prior(t: &Trial) -> Counts {
    t.memory[..4].try_into().unwrap()
}

fn market(tape: &str, counts: Counts, native: bool, programs: &[Program; 2]) -> Trial {
    monitored(tape, counts, native, programs, None)
}

fn monitored(
    tape: &str,
    mut counts: Counts,
    native: bool,
    programs: &[Program; 2],
    audit: Option<(Pairing, &[Program; 2])>,
) -> Trial {
    assert!(counts.iter().map(|&n| n as usize).sum::<usize>() + tape.len() <= 24);
    let mut memory = boundary(counts);
    let mut path = String::new();
    let mut net = 0;
    let mut skip = 0;
    let mut prev: Option<usize> = None;
    let mut charges = Vec::new();
    for state in tape.bytes() {
        let x = match state {
            b'C' => 0,
            b'H' => 1,
            _ => panic!("price"),
        };
        let fee = [8, 120][x];
        if skip > 0 {
            if native {
                assert_eq!(
                    paid_batch(Policy::Lean, 64, fee, &orders(4), 120).total(),
                    3657
                );
            }
            path.push('-');
            net -= 777;
            skip -= 1;
            prev = None;
            continue;
        }
        // Entry and continuation programs are fixed before observing any receipt.
        let resume = if path.is_empty() { None } else { audit };
        let (mode, current) = resume.unwrap_or((Pairing::Never, programs));
        let mut input = vec![0];
        input.extend(&memory);
        let (Value::Bytes(raw), _) =
            ocee_organism_vm::run_isolated(&current[x], input, 10000).unwrap()
        else {
            panic!("missing decision")
        };
        let out = raw[4..].to_vec();
        if native {
            let (r, actual) = execute_batch(
                Policy::Calibrate,
                64,
                fee,
                &orders(4),
                120,
                renewal_probe(true, mode),
                Some(&memory),
            );
            assert_eq!(actual, out);
            assert_eq!(r.total(), [2697, 4346][x]);
            charges.push(r.total());
        }
        if let Some(last) = prev {
            counts[2 * last + x] += 1;
        }
        let [cc, ch, hc, hh] = counts;
        let dc = (cc + ch + 2) / (ch + 1);
        let dh = (hh + hc + 2) / (hc + 1);
        let buy = (prev.is_none()
            && (mode == Pairing::Always || (mode == Pairing::Evidence && counts[2 * x + 1] <= 1)))
            || 960 * (1 + i32::from(counts[2 * x])) > 689 * (1 + i32::from(counts[2 * x + 1]));
        let wait = if buy {
            0
        } else if x == 1 {
            (dh - 1).clamp(1, 3)
        } else {
            1
        };
        assert_eq!(
            out,
            [
                cc,
                ch,
                hc,
                hh,
                if buy { x as u8 } else { 2 },
                dc,
                dh,
                x as u8,
                wait
            ]
        );
        memory = out;
        skip = memory[8];
        prev = Some(x);
        path.push(state as char);
        net += [183, -1466][x];
    }
    if native {
        println!(
            "TRANSFER tape={tape} path={path} net={net} memory={memory:?} charges={charges:?}"
        );
    }
    Trial { memory, path, net }
}

fn probes() -> [Program; 2] {
    [8, 120].map(|fee| isolated(renewal_probe(true, Pairing::Never), fee))
}

#[test]
fn transfer_receipts() {
    let ps = probes();
    for (training, expected, first) in [
        (["HH", "CC"], [1, 0, 0, 1], (3, 2)),
        (["HC", "CH"], [0, 1, 1, 0], (1, 0)),
        (["", ""], [0; 4], (2, 0)),
    ] {
        let mut c = [0; 4];
        let mut cost = 0;
        for tape in training.into_iter().filter(|s| !s.is_empty()) {
            let t = market(tape, c, true, &ps);
            c = prior(&t);
            cost += t.net;
        }
        assert_eq!(c, expected);
        let m = market("H", c, false, &ps).memory;
        assert_eq!((m[6], m[8]), first);
        println!(
            "PRIOR counts={c:?} training_net={cost} dh={} pause={}",
            m[6], m[8]
        );
        for tape in ["HHH", "HCC"] {
            market(tape, c, true, &ps);
        }
    }
}

fn score(tape: &str, c: Counts) -> f64 {
    let row = 2 * usize::from(tape.starts_with('H'));
    let p = f64::from(c[row] + 1) / f64::from(c[row] + c[row + 1] + 2);
    (p - f64::from(u8::from(tape.as_bytes()[1] == b'C'))).powi(2)
}

fn flips(t: &str) -> usize {
    t.as_bytes().windows(2).filter(|w| w[0] != w[1]).count()
}

#[test]
fn transfer_space() {
    let ps = probes();
    let mut sums = [[[0.0; 11]; 3]; 3];
    for mask in 0..128 {
        let tape: String = (0..7)
            .map(|i| if mask & (1 << i) == 0 { 'C' } else { 'H' })
            .collect();
        let (a, b, t) = (&tape[..2], &tape[2..4], &tape[4..]);
        let first = market(a, [0; 4], false, &ps);
        let second = market(b, prior(&first), false, &ps);
        let fresh = market(b, [0; 4], false, &ps);
        let row = &mut sums[flips(a) + flips(b)][flips(t)];
        row[0] += 1.0;
        for (j, (c, train)) in [
            (prior(&second), second.net),
            ([0; 4], fresh.net),
            (prior(&fresh), fresh.net),
        ]
        .into_iter()
        .enumerate()
        {
            let deploy = market(t, c, false, &ps);
            row[1 + j] += score(t, c);
            row[4 + j] += deploy.net as f64;
            row[7 + j] += (first.net + train + deploy.net) as f64;
            println!(
                "HOLD tape={tape} arm={j} counts={c:?} path={} net={} full={}",
                deploy.path,
                deploy.net,
                first.net + train + deploy.net
            );
        }
        row[10] += (7 * 449 - 1649 * tape.matches('H').count() as i64) as f64;
    }
    for q in [0.0f64, 0.1, 0.5, 0.9, 1.0] {
        for r in [q, 1.0 - q] {
            let mut v = [0.0; 11];
            for (i, group) in sums.iter().enumerate() {
                for (j, row) in group.iter().enumerate() {
                    let w = |p: f64, k: usize| p.powi(k as i32) * (1.0 - p).powi(2 - k as i32);
                    for (x, y) in v.iter_mut().zip(row) {
                        *x += w(q, i) * w(r, j) * y / 8.0;
                    }
                }
            }
            assert!((v[0] - 1.0).abs() < 1e-9);
            println!("WEIGHT q={q:.1} r={r:.1} values={v:.4?}");
        }
    }
}
fn chain(tape: &str, keep: bool, native: bool, ps: &[Program; 2]) -> (String, i64) {
    let mut c = [0; 4];
    let mut net = 0;
    let mut path = String::new();
    for t in [&tape[..2], &tape[2..4], &tape[4..]] {
        let r = market(t, c, native, ps);
        if keep {
            c = prior(&r);
        }
        path.push_str(&r.path);
        net += r.net;
    }
    (path, net)
}

#[test]
fn transfer_horizon() {
    let ps = probes();
    for n in 8..=10 {
        let mut wins = 0;
        for mask in 0..(1 << n) {
            let tape: String = (0..n)
                .map(|i| if mask & (1 << i) == 0 { 'C' } else { 'H' })
                .collect();
            let (path, net) = chain(&tape, true, false, &ps);
            let h = tape.matches('H').count() as i64;
            let raw = 449 * n - 1649 * h;
            let lean = -777 * n;
            let verify = 679 * n - 2576 * h;
            if net > raw.max(lean) {
                wins += 1;
                println!(
                    "WIN tape={tape} path={path} net={net} raw={raw} lean={lean} verify={verify}"
                );
            }
        }
        println!("LENGTH n={n} wins={wins}");
    }
}

#[test]
fn transfer_phase() {
    let ps = probes();
    for tape in ["CHCHCHCHCH", "CHCHHCHCHC"] {
        for keep in [true, false] {
            let actual = chain(tape, keep, true, &ps);
            assert_eq!(actual, chain(tape, keep, false, &ps));
            println!("PHASE tape={tape} keep={keep} result={actual:?}");
        }
    }
}
#[test]
fn transfer_blind_spot() {
    let ps = probes();
    let audit = [8, 120].map(|fee| isolated(renewal_probe(true, Pairing::Always), fee));
    let train = market("CH", [0; 4], false, &ps);
    let c = prior(&market("CH", prior(&train), false, &ps));
    let mut seen = None;
    let mut sum = 0;
    for mask in 0..8 {
        let mut tape = String::new();
        for bit in 0..3 {
            tape.push('C');
            tape.push(if mask & (1 << bit) == 0 { 'C' } else { 'H' });
        }
        let native = mask == 0 || mask == 7;
        let base = market(&tape, c, native, &ps);
        let paired = monitored(&tape, c, native, &ps, Some((Pairing::Always, &audit)));
        let observation = (base.path, base.net, base.memory);
        assert_eq!(seen.get_or_insert(observation.clone()), &observation);
        sum += paired.net - base.net;
        println!(
            "BLIND tape={tape} path={} net={} paired={} delta={}",
            observation.0,
            base.net,
            paired.path,
            paired.net - base.net
        );
    }
    println!("BLIND_SUM delta={sum}");
}
// Uniform symmetric flip probability integrated over complete latent paths.
fn weight(flips: usize, total: usize) -> f64 {
    let fact = |n: usize| (1..=n).product::<usize>() as f64;
    fact(flips) * fact(total - flips) / fact(total + 1)
}

#[test]
fn transfer_reacquire() {
    let ps = probes();
    let modes = [Pairing::Never, Pairing::Always, Pairing::Evidence];
    let cont = modes.map(|mode| [8, 120].map(|fee| isolated(renewal_probe(true, mode), fee)));
    let train = market("CH", [0; 4], true, &ps);
    for k in 1..=2 {
        let t = if k == 1 { "CH" } else { "CHCH" };
        let learned = monitored(t, prior(&train), true, &ps, Some((modes[2], &cont[2])));
        assert_eq!(learned.path, if k == 1 { "C-" } else { "C-CH" });
        let c = prior(&learned);
        assert_eq!(c, [0, k as u8, 0, 0]);
        let mut mass = 0.0;
        let mut cheap = 0.0;
        let mut nets = [0.0; 3];
        for mask in 0..16 {
            let bit = |i: i32| if mask & (1 << i) == 0 { 'C' } else { 'H' };
            let tape = format!("C{}C{}{}{}", bit(0), bit(1), bit(2), bit(3));
            let mut w = 0.0;
            for hidden in ['C', 'H'] {
                let second = if k == 1 {
                    format!("C{hidden}")
                } else {
                    format!("C{hidden}CH")
                };
                w += weight(1 + flips(&second) + flips(&tape), t.len() + 5);
            }
            mass += w;
            if bit(1) == 'C' {
                cheap += w;
            }
            for j in 0..3 {
                let native = j == 2 && (mask == 0 || mask == 15);
                let run = monitored(&tape, c, native, &ps, Some((modes[j], &cont[j])));
                assert_eq!(&run.path[..3], "C-C");
                if j == 2 {
                    assert_eq!(run.path.as_bytes()[3] == b'-', k == 2);
                }
                // Prefix C-C earns 183 - 777 + 183 = -411.
                nets[j] += w * (run.net + 411) as f64;
                println!(
                    "FUTURE k={k} tape={tape} arm={j} path={} net={} w={w}",
                    run.path, run.net
                );
            }
        }
        assert!((mass - if k == 1 { 1.0 / 3.0 } else { 6.0 / 35.0 }).abs() < 1e-9);
        println!(
            "REACQUIRE k={k} cheap={} nets={:?}",
            cheap / mass,
            nets.map(|v| v / mass)
        );
    }
}

#[path = "b39_sampling.rs"]
mod sampling;
