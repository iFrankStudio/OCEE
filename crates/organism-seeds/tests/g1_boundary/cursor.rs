//! G1q. Parse a bounded five-field message with no TLV VM primitives.
use super::*;
fn jump(name: &str, args: Vec<u32>) -> Terminator {
    Terminator::Jump {
        target: name.into(),
        args,
    }
}
fn branch(c: u32, yes: &str, a: Vec<u32>, no: &str, d: Vec<u32>) -> Terminator {
    Terminator::Branch {
        condition: c,
        if_true: yes.into(),
        true_args: a,
        if_false: no.into(),
        false_args: d,
    }
}
// Check a short field before slicing. Three sentinel bytes make the
// length read total even on a truncated tail. They never enter the data.
// r+10 is the size, r+14 is zero iff high byte=0 and the field fits.
fn guard(code: &mut Vec<Instruction>, raw: u32, r: u32) {
    code.extend([
        i(r, Op::ConstU32(1)),
        i(r + 1, Op::ConstU32(2)),
        i(r + 2, Op::ConstU32(3)),
        i(
            r + 3,
            Op::ConstBytes {
                hex: "000000".into(),
            },
        ),
        i(r + 4, Op::Concat(raw, r + 3)),
        i(r + 5, Op::ByteAt(r + 4, r)),
        i(r + 6, Op::ByteAt(r + 4, r + 1)),
        i(r + 7, Op::Len(raw)),
        i(r + 10, Op::Add(r + 6, r + 2)),
        i(r + 11, Op::Div(r + 7, r + 10)),
        i(r + 12, Op::Add(r + 11, r)),
        i(r + 13, Op::Div(r, r + 12)),
        i(r + 14, Op::Add(r + 5, r + 13)),
    ]);
}
fn read_examples(blocks: &mut Vec<Block>) {
    let get = |name: &str| blocks.iter().position(|x| x.id == name).unwrap();
    let (outer, read, header) = (get("outer_response"), get("classify"), get("stage0"));
    let x = &mut blocks[outer];
    x.instructions.retain(|v| v.id >= 59);
    let Terminator::Branch { true_args, .. } = &mut x.terminator else {
        unreachable!()
    };
    true_args[..2].copy_from_slice(&[50, 51]);
    let params = blocks[read].params.clone();
    let state: Vec<u32> = (1000..1011).collect();
    let Terminator::RepeatBounded { body, done, .. } = &mut blocks[header].terminator else {
        unreachable!()
    };
    *body = "fit_pair".into();
    *done = "pair_end".into();
    let mut code = vec![];
    guard(&mut code, 1000, 1);
    guard(&mut code, 1001, 21);
    code.extend([
        i(40, Op::Add(15, 35)),
        i(41, Op::ConstU32(0)),
        i(42, Op::EqU32(40, 41)),
    ]);
    blocks.push(Block {
        id: "fit_pair".into(),
        params: params.clone(),
        instructions: code,
        terminator: branch(42, "classify", state.clone(), "failed", vec![]),
    });
    let mut carry = state.clone();
    carry.extend([1104, 1107, 1108]);
    carry[0] = 1110;
    carry[1] = 1111;
    let mut full = params.clone();
    full.extend([n(1011), b(1012), b(1013)]);
    let x = &mut blocks[read];
    x.instructions = vec![
        i(1, Op::ConstU32(0)),
        i(2, Op::ConstU32(2)),
        i(3, Op::ConstU32(3)),
        i(4, Op::ByteAt(1000, 2)),
        i(5, Op::ByteAt(1001, 2)),
        i(6, Op::Add(4, 3)),
        i(7, Op::Add(5, 3)),
        i(8, Op::Len(1000)),
        i(9, Op::Len(1001)),
        i(10, Op::Sub(8, 6)),
        i(11, Op::Sub(9, 7)),
        i(1104, Op::ByteAt(1000, 1)),
        i(1105, Op::ByteAt(1001, 1)),
        i(1107, Op::Slice(1000, 3, 4)),
        i(1108, Op::Slice(1001, 3, 5)),
        i(1109, Op::EqU32(1104, 1105)),
        i(1110, Op::Slice(1000, 6, 10)),
        i(1111, Op::Slice(1001, 7, 11)),
    ];
    x.terminator = branch(1109, "unique", carry, "failed", vec![]);
    blocks.push(Block {
        id: "unique".into(),
        params: full,
        instructions: vec![
            i(1, Op::PackByte(1011)),
            i(2, Op::Concat(1010, 1)),
            i(3, Op::Len(1010)),
            i(4, Op::Len(2)),
            i(5, Op::ConstU32(0)),
            i(6, Op::ConstU32(1)),
            i(7, Op::FindByteStrided(2, 5, 6, 4, 1011)),
            i(8, Op::EqU32(7, 3)),
        ],
        terminator: branch(8, "stage0_id", (1000..1014).collect(), "failed", vec![]),
    });
    blocks.push(Block {
        id: "pair_end".into(),
        params,
        instructions: vec![
            i(1, Op::Len(1000)),
            i(2, Op::Len(1001)),
            i(3, Op::Add(1, 2)),
            i(4, Op::ConstU32(0)),
            i(5, Op::EqU32(3, 4)),
        ],
        terminator: branch(5, "verify_checksum", state, "failed", vec![]),
    });
}

fn check_response(blocks: &mut Vec<Block>) {
    let x = blocks.iter_mut().find(|x| x.id == "s22_inner").unwrap();
    let base = vec![600, 601, 602, 603];
    let reject = vec![600, 601, 602];
    // Scope by ACK/RESULT phase and opcode. One pass per reply.
    x.instructions = vec![
        i(1, Op::ConstU32(256)),
        i(2, Op::Div(1, 602)),
        i(3, Op::Add(601, 2)),
        i(4, literal("")),
    ];
    x.terminator = jump("walk", vec![600, 601, 602, 603, 3, 603, 4]);
    let params = || vec![b(600), n(601), n(602), b(603), n(604), b(605), b(606)];
    let args = || (600..607).collect::<Vec<_>>();
    blocks.push(Block {
        id: "walk".into(),
        params: params(),
        instructions: vec![],
        terminator: Terminator::RepeatScoped {
            limit: 5,
            aggregate_limit: 565,
            scope: 604,
            body: "fits".into(),
            body_args: args(),
            done: "end".into(),
            done_args: args(),
        },
    });
    let mut code = vec![];
    guard(&mut code, 605, 1);
    code.extend([i(16, Op::ConstU32(0)), i(17, Op::EqU32(15, 16))]);
    blocks.push(Block {
        id: "fits".into(),
        params: params(),
        instructions: code,
        terminator: branch(17, "peel", args(), "s22_bad_response", reject.clone()),
    });
    blocks.push(Block {
        id: "peel".into(),
        params: params(),
        instructions: vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::ConstU32(2)),
            i(3, Op::ConstU32(3)),
            i(4, Op::ByteAt(605, 1)),
            i(5, Op::PackByte(4)),
            i(6, Op::Concat(606, 5)),
            i(7, Op::ByteAt(605, 2)),
            i(8, Op::Add(7, 3)),
            i(9, Op::Len(605)),
            i(10, Op::Sub(9, 8)),
            i(11, Op::Slice(605, 8, 10)),
        ],
        terminator: jump("walk", vec![600, 601, 602, 603, 604, 11, 6]),
    });
    blocks.push(Block {
        id: "end".into(),
        params: params(),
        instructions: vec![
            i(1, Op::ConstU32(6)),
            i(2, Op::ConstU32(5)),
            i(3, Op::Slice(600, 1, 2)),
            i(4, Op::Concat(606, 605)),
            i(5, Op::EqBytes(3, 4)),
        ],
        terminator: branch(5, "short_fields", base, "s22_bad_response", reject),
    });
}
fn cursor() -> Bundle {
    let mut b = indexed();
    let blocks = &mut b.programs[2].functions[0].blocks;
    read_examples(blocks);
    check_response(blocks);
    for p in &b.programs {
        for block in &p.functions[0].blocks {
            assert!(!block.instructions.iter().any(|x| matches!(
                x.op,
                Op::TlvLookup(..)
                    | Op::TlvReorder(..)
                    | Op::TlvEncode(..)
                    | Op::TlvDecode(..)
                    | Op::TlvMatchesOrder(..)
            )));
        }
    }
    println!(
        "cursor P2 bytes={} blocks={}",
        b.programs[2].canonical_bytes().len(),
        b.programs[2].functions[0].blocks.len()
    );
    relink(&mut b);
    println!("cursor hashes {:?}", b.hashes);
    b
}
#[test]
fn no_tlv_instructions() {
    let b = cursor();
    trial(
        &b,
        Group::C,
        Stage::Bytes(0x52, &[0xaf, 0, 0x19]),
        None,
        false,
    );
    paired(cursor);
}

// Narrow continuation fixture for malformed inner replies. This is
// separate from the fully metered paired worlds above.
#[test]
fn inner_reply_boundaries() {
    use ocee_organism_vm::{Continuation, SliceResult};
    let bundle = cursor();
    let p = &bundle.programs[2];
    let mut initial = Continuation::start(p, vec![]).unwrap();
    initial.block = "s22_inner".into();
    initial.registers.clear();
    initial.registers.insert(
        600,
        Value::Bytes(vec![209, 1, 2, 3, 4, 5, 1, 2, 3, 4, 5, 49, 209]),
    );
    initial.registers.insert(601, Value::U32(33));
    initial.registers.insert(602, Value::U32(1));
    let run = |raw: &[u8]| {
        let mut vm = initial.clone();
        vm.registers.insert(603, Value::Bytes(raw.to_vec()));
        vm.resume(p, None, 12000).unwrap()
    };
    let mut frame = vec![1, 0, 1, 1, 2, 0, 1, 33, 3, 0, 4, 17, 0, 0, 0, 4, 0, 1, 0];
    let check = frame.iter().fold(0, |s, v| s ^ v);
    frame.extend([5, 0, 1, check]);
    assert!(matches!(
        run(&frame),
        SliceResult::Yielded {
            call: WorldCall::Write,
            ..
        }
    ));
    let rejected = |raw: &[u8]| {
        assert!(matches!(
            run(raw),
            SliceResult::Returned {
                output: Value::U32(0),
                ..
            }
        ))
    };
    for cut in [0, 1, 2, 3, frame.len() - 1] {
        rejected(&frame[..cut]);
    }
    let mut tail = frame.clone();
    tail.push(0); // XOR unchanged
    rejected(&tail);
    let mut swapped = frame.clone();
    swapped.swap(0, 4);
    rejected(&swapped);
    for pos in [1, 2, frame.len() - 1] {
        let mut damaged = frame.clone();
        damaged[pos] ^= 1;
        rejected(&damaged);
    }
}

#[path = "reverse.rs"]
mod reverse;
