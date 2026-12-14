//! B39f.26: charge changes counted inside the VM.
use super::*;

// Register 9 accumulates the row offset plus flips. Register 10
// remembers the preceding flag only within the current batch.
fn flag_stream(table: &[u8], start: u8) -> Program {
    let mut root = controller25(table, start);
    let blocks = &mut root.functions[0].blocks;
    let read = blocks.iter().find(|b| b.id == "read").unwrap().clone();
    let check = blocks.iter().find(|b| b.id == "check").unwrap().clone();
    blocks.retain(|b| b.id != "read" && b.id != "check");
    let ins = |id, op| Instruction { id, op };
    for i in 0..8 {
        let mut request = read.clone();
        if i > 0 {
            request.id = format!("r{i}");
        }
        let mut step = check.clone();
        step.id = format!("c{i}");
        let Terminator::Yield { next, .. } = &mut request.terminator else {
            unreachable!()
        };
        *next = step.id.clone();
        let mut ops = vec![ins(12, Op::ByteAt(11, 2))];
        let offset = if i == 0 {
            9
        } else {
            ops.push(ins(17, Op::Xor(10, 12)));
            ops.push(ins(13, Op::Add(9, 17)));
            13
        };
        if i < 7 {
            step.terminator = Terminator::Jump {
                target: format!("r{}", i + 1),
                args: vec![1, 2, 3, 4, 5, 6, 7, 8, offset, 12],
            };
        } else {
            ops.extend_from_slice(&check.instructions[2..]);
        }
        step.instructions = ops;
        blocks.extend([request, step]);
    }
    root.validate().unwrap();
    root
}

fn flag_trace(patterns: &[u8]) -> Vec<(u8, u8, Option<u8>)> {
    patterns
        .iter()
        .flat_map(|&x| (0..8).map(move |i| ((x >> i) & 1, 0, Some(0))))
        .collect()
}

fn flips(x: u8) -> u8 {
    ((x ^ (x >> 1)) & 127).count_ones() as u8
}

#[test]
fn cohort_policy_flags26() {
    let lookup: Vec<_> = (248..=255).collect();
    let root = flag_stream(&lookup, 0);
    let mut bill = None;
    for pattern in 0..=255 {
        let trace = flag_trace(&[pattern]);
        let count = trace.windows(2).filter(|v| v[0].0 != v[1].0).count() as u8;
        assert_eq!(count, flips(pattern));
        let price = run_delayed(root.clone(), false, &trace, 248 + count);
        assert_eq!(*bill.get_or_insert(price), price);
    }
    let mut table = lookup;
    table[0] = 0;
    let root = flag_stream(&table, 0);
    let mut bills = vec![];
    for patterns in [&[170][..], &[255, 170], &[255, 0, 170]] {
        let (install, run) = run_delayed(root.clone(), false, &flag_trace(patterns), 255);
        bills.push(run + 24 * patterns.len() as u64);
        assert_eq!(install, bill.unwrap().0);
    }
    assert_eq!(bills[2] - bills[1], bills[1] - bills[0]);
    println!(
        "FLAGS26 single={bill:?} with_writes={bills:?} marginal={}",
        bills[1] - bills[0]
    );
}
