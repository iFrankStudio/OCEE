//! G1r. Reverse the transfer direction and infer the delimiter in the VM.
use super::*;

fn infer(root: &mut Program, p1: &str) {
    for block in &mut root.functions[0].blocks {
        match block.id.as_str() {
            "classify_start" => {
                block.instructions = vec![
                    i(105, Op::ConstU32(0)),
                    i(106, Op::ByteAt(100, 105)),
                    i(107, Op::Len(100)),
                    i(108, Op::ConstU32(1)),
                    i(109, Op::Sub(107, 108)),
                    i(110, Op::ByteAt(100, 109)),
                    i(111, Op::EqU32(106, 110)),
                ];
                block.terminator = branch(
                    111,
                    "p1_response_start",
                    vec![100, 101],
                    "p2_request_size",
                    vec![100, 101],
                );
            }
            "p1_response_start" | "p1_request_end" | "p1_response_end" => {
                block.instructions.insert(0, i(9100, Op::ConstU32(0)));
                for x in &mut block.instructions {
                    if matches!(x.op, Op::ConstU32(0x7e)) {
                        x.op = Op::ByteAt(100, 9100);
                    }
                }
                let Terminator::Branch {
                    if_true,
                    true_args,
                    if_false,
                    false_args,
                    ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                *if_false = "p2_request_size".into();
                *false_args = vec![100, 101];
                if if_true == "store_p1" {
                    *true_args = vec![134];
                }
            }
            "store_p1" => {
                block.params.push(n(9101));
                edit(block, 201, Op::PackByte(9101));
                edit(block, 205, literal(p1));
            }
            _ => (),
        }
    }
}

// Carry the observed byte as the first parameter on every edge after
// the entry read. Yield feedback remains the final parameter.
fn carry(p: &mut Program) {
    let blocks = &mut p.functions[0].blocks;
    let mut start = blocks[0].clone();
    blocks[0].instructions = vec![i(1, literal(SHAPE))];
    blocks[0].terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![1],
        next: "delimiter".into(),
        next_args: vec![0],
    };
    start.id = "delimiter".into();
    start.params.push(b(2));
    start
        .instructions
        .extend([i(3, Op::ConstU32(1)), i(9100, Op::ByteAt(2, 3))]);
    blocks.push(start);
    for block in blocks.iter_mut().skip(1) {
        if block.id != "delimiter" {
            block.params.insert(0, n(9100));
        }
        for x in &mut block.instructions {
            match &x.op {
                Op::ConstU32(0x7e) => x.op = Op::Mod(9100, 9102),
                Op::ConstBytes { hex } if hex == "7e" => x.op = Op::PackByte(9100),
                _ => (),
            }
        }
        if block
            .instructions
            .iter()
            .any(|x| matches!(x.op, Op::Mod(9100, 9102)))
        {
            block.instructions.insert(0, i(9102, Op::ConstU32(256)));
        }
        match &mut block.terminator {
            Terminator::Jump { args, .. } => args.insert(0, 9100),
            Terminator::Branch {
                true_args,
                false_args,
                ..
            } => {
                true_args.insert(0, 9100);
                false_args.insert(0, 9100);
            }
            Terminator::RepeatBounded {
                body_args,
                done_args,
                ..
            } => {
                body_args.insert(0, 9100);
                done_args.insert(0, 9100);
            }
            Terminator::Yield { next_args, .. } => next_args.insert(0, 9100),
            Terminator::Return { .. } => (),
            _ => unreachable!(),
        }
    }
}
fn reverse() -> Bundle {
    let mut b = cursor();
    carry(&mut b.programs[1]);
    b.hashes[1] = b.programs[1].content_hash().unwrap();
    infer(&mut b.programs[0], &b.hashes[1]);
    b.hashes[0] = b.programs[0].content_hash().unwrap();
    println!("reverse hashes {:?}", b.hashes);
    b
}
#[test]
fn reverse_delimiter() {
    trial(&cursor(), Group::C, Stage::OldDelimiter, None, false);
    paired_direction(reverse, Stage::FromP2, Stage::ToP1);
}

#[test]
fn forward_delimiter() {
    paired_direction(reverse, Stage::FromP1, Stage::ToP2);
}
#[path = "stream.rs"]
mod stream;
