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
    verify_flags26(flag_stream, flag_trace, 24);
}

type Trace26 = fn(&[u8]) -> Vec<(u8, u8, Option<u8>)>;
type Build26 = fn(&[u8], u8) -> Program;
fn verify_flags26(build: Build26, encode: Trace26, writes: u64) {
    let lookup: Vec<_> = (248..=255).collect();
    let root = build(&lookup, 0);
    let mut bill = None;
    for pattern in 0..=255 {
        let trace = encode(&[pattern]);
        let count = flag_trace(&[pattern])
            .windows(2)
            .filter(|v| v[0].0 != v[1].0)
            .count() as u8;
        assert_eq!(count, flips(pattern));
        let price = run_delayed(root.clone(), false, &trace, 248 + count);
        assert_eq!(*bill.get_or_insert(price), price);
    }
    let mut table = lookup;
    table[0] = 0;
    let root = build(&table, 0);
    let mut bills = vec![];
    for patterns in [&[170][..], &[255, 170], &[255, 0, 170]] {
        let (install, run) = run_delayed(root.clone(), false, &encode(patterns), 255);
        bills.push(run + writes * patterns.len() as u64);
        assert_eq!(install, bill.unwrap().0);
    }
    assert_eq!(bills[2] - bills[1], bills[1] - bills[0]);
    println!(
        "FLAGS26 writes={writes} single={bill:?} with_writes={bills:?} marginal={}",
        bills[1] - bills[0]
    );
}

fn packed_flags(table: &[u8], start: u8) -> Program {
    let mut root = controller25(table, start);
    let counts: Vec<_> = (0..=255).map(flips).collect();
    for block in &mut root.functions[0].blocks {
        match block.id.as_str() {
            "entry" => block.instructions[3].op = literal(&counts),
            "head" | "read" | "check" => {
                block.params[3].ty = Type::Bytes;
                if block.id == "check" {
                    block.instructions[1].op = Op::Add(9, 17);
                    block.instructions.insert(
                        1,
                        Instruction {
                            id: 17,
                            op: Op::ByteAt(4, 12),
                        },
                    );
                }
            }
            "end" | "off" => (),
            _ => unreachable!(),
        }
    }
    root.validate().unwrap();
    root
}

fn packed_trace(patterns: &[u8]) -> Vec<(u8, u8, Option<u8>)> {
    patterns.iter().map(|&x| (x, 0, Some(0))).collect()
}

#[test]
fn cohort_policy_packed26() {
    verify_flags26(packed_flags, packed_trace, 3);
}
