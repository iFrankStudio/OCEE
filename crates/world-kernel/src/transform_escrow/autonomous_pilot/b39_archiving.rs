use super::*;

struct Tagged {
    old: Vec<u8>,
    table: Vec<u8>,
    code: Vec<u8>,
    cut: u8,
    examples: [Vec<u8>; 2],
}

fn votes(mask: usize) -> Vec<u8> {
    (0..8).map(|i| ((mask >> i) & 1) as u8).collect()
}

fn walk(table: &[u8], input: &[u8]) -> u8 {
    input.iter().fold(0u8, |s, b| table[(s + b) as usize])
}

fn tagged() -> Tagged {
    let e = classifier(&market(256));
    let old = fixed_table(e);
    let (end, _) = advance_table(e, &old, 8, initial_states(&old));
    let support: Vec<bool> = end
        .iter()
        .map(|s| {
            let [a, b] = s.map(|row| row[0] + row[1]);
            a + b > 0. && a >= b
        })
        .collect();
    let (table, code, cut) = relabel_states(&old, &support);
    let (new, _) = advance_table(e, &table, 8, initial_states(&table));
    let expected = classifier(&fixed_run(e, &old, 8).0);
    for h in 0..2 {
        let observed: f64 = new[cut / 2..].iter().map(|s| s[h][0] + s[h][1]).sum();
        assert!((observed - expected[h]).abs() < 1e-10);
    }
    let mut examples = [vec![], vec![]];
    for mask in 0..256 {
        let tape = votes(mask);
        let state = walk(&old, &tape) as usize / 2;
        examples[usize::from(support[state])] = tape;
    }
    assert!(examples.iter().all(|x| x.len() == 8));
    Tagged {
        old,
        table,
        code,
        cut: cut.try_into().unwrap(),
        examples,
    }
}

fn isolated_bytes(vm: &Program, input: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0];
    bytes.extend_from_slice(input);
    let (Value::Bytes(out), _) = ocee_organism_vm::run_isolated(vm, bytes, 100000).unwrap() else {
        panic!("missing byte result")
    };
    out[4..].to_vec()
}

fn native(raw: &Batch, root: Program, fee: u64, input: &[u8]) -> (Vec<u8>, i64) {
    let (batch, out) = execute_batch(
        Policy::Calibrate,
        64,
        fee,
        &orders(4),
        120,
        root,
        Some(input),
    );
    assert_eq!(batch.path, raw.path);
    assert_eq!(batch.costs, raw.costs);
    (out, batch.total() as i64 - raw.total() as i64)
}

#[test]
fn archive_tags() {
    let t = tagged();
    let roots = [&t.old, &t.table].map(|x| batch_program(x, 8, false));
    let vm = roots.each_ref().map(|p| isolated(p.clone(), 8));
    for mask in 0..256 {
        let tape = votes(mask);
        let state = walk(&t.old, &tape);
        assert_eq!(isolated_bytes(&vm[0], &tape), [state]);
        assert_eq!(isolated_bytes(&vm[1], &tape), [t.code[state as usize / 2]]);
    }
    for (bit, tape) in t.examples.iter().enumerate() {
        let fee = [8, 120][bit];
        let raw = paid_batch(Policy::Calibrate, 64, fee, &orders(4), 120);
        let [(a, base), (b, paid)] = roots.each_ref().map(|p| native(&raw, p.clone(), fee, tape));
        assert_eq!(b, [t.code[a[0] as usize / 2]]);
        assert_eq!(usize::from(b[0] >= t.cut), bit);
        assert_eq!(base, paid);
        println!(
            "TAG bit={bit} cut={} old={a:?} new={b:?} base={base} paid={paid}",
            t.cut
        );
    }
}
