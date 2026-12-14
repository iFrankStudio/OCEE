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

fn market(tape: &str, mut counts: Counts, native: bool, programs: &[Program; 2]) -> Trial {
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
        let mut input = vec![0];
        input.extend(&memory);
        let (Value::Bytes(raw), _) =
            ocee_organism_vm::run_isolated(&programs[x], input, 10000).unwrap()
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
                renewal_probe(true, Pairing::Never),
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
        let buy = 960 * (1 + i32::from(counts[2 * x])) > 689 * (1 + i32::from(counts[2 * x + 1]));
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
