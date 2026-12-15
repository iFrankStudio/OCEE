//! G1m. All fitted envelope bytes originate inside the active VM.
use super::*;
const SHAPE: &str = "/self/discoveries/framing-family";
fn i(id: u32, op: Op) -> Instruction {
    Instruction { id, op }
}
fn b(id: u32) -> Param {
    Param {
        id,
        ty: Type::Bytes,
    }
}
fn n(id: u32) -> Param {
    Param { id, ty: Type::U32 }
}
fn edit(block: &mut Block, id: u32, op: Op) {
    block
        .instructions
        .iter_mut()
        .find(|x| x.id == id)
        .unwrap()
        .op = op;
}
fn learn(root: &mut Program, hash: &str) {
    let blocks = &mut root.functions[0].blocks;
    blocks.retain(|x| !x.id.starts_with("p2_"));
    let mut search = super::super::priors::loop_offset();
    for mut block in search.functions[0].blocks.drain(..) {
        if !block.id.starts_with("p2_")
            && !matches!(block.id.as_str(), "advance" | "offsets" | "try_offset")
        {
            continue;
        }
        if block.id == "offsets" {
            // At least a one-byte marker and two length bytes.
            edit(
                blocks
                    .iter_mut()
                    .find(|x| x.id == "p2_request_size")
                    .unwrap(),
                901,
                Op::ConstU32(3),
            );
            let Terminator::RepeatBounded { limit, .. } = &mut block.terminator else {
                unreachable!()
            };
            *limit = 4;
        }
        if block.id == "p2_response_check" {
            let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                unreachable!()
            };
            *true_args = vec![100, 901];
        }
        if block.id == "advance" {
            block.id = "offset_next".into();
        }
        if let Terminator::Branch { if_false, .. } = &mut block.terminator {
            if if_false == "advance" {
                *if_false = "offset_next".into();
            }
        }
        blocks.push(block);
    }
    let store = blocks.iter_mut().find(|x| x.id == "store_p2").unwrap();
    store.params = vec![b(100), n(901)];
    store.instructions = vec![
        i(210, literal(SHAPE)),
        i(212, Op::ConstU32(u32::MAX)),
        i(215, literal(hash)),
        i(216, Op::ConstU32(2)),
        i(217, Op::Sub(901, 216)),
        i(218, Op::ConstU32(0)),
        i(219, Op::Slice(100, 218, 217)),
        i(220, Op::ByteAt(100, 901)),
        i(221, Op::PackByte(220)),
        i(211, Op::Concat(221, 219)),
    ];
}

// Preserve the eleven-byte S21 role record, append [outer tag, prefix...].
fn consume(p: &mut Program) {
    let blocks = &mut p.functions[0].blocks;
    for block in blocks.iter_mut() {
        match block.id.as_str() {
            "sample" => {
                let Terminator::Branch { if_true, .. } = &mut block.terminator else {
                    unreachable!()
                };
                *if_true = "load_shape".into();
            }
            "outer" => {
                block.params.push(b(850));
                // Binary read = status, outer tag, prefix. Size equals header length.
                edit(block, 24, Op::Len(850));
                block.instructions.insert(0, i(851, Op::ConstU32(1)));
                edit(block, 39, Op::ByteAt(850, 851));
            }
            "save_roles" => {
                block.instructions.push(i(850, literal(SHAPE)));
                block.terminator = Terminator::Yield {
                    call: WorldCall::Read,
                    args: vec![850],
                    next: "append_shape".into(),
                    next_args: vec![1231, 1232, 1233],
                };
            }
            "s22_construct" => {
                block.instructions.splice(
                    0..0,
                    [
                        i(850, Op::ConstU32(11)),
                        i(851, Op::ConstU32(12)),
                        i(852, Op::Len(600)),
                        i(853, Op::Sub(852, 851)),
                    ],
                );
                edit(block, 639, Op::ByteAt(600, 850));
                edit(block, 643, Op::Slice(600, 851, 853));
            }
            "s22_envelope" => {
                block.instructions = vec![
                    i(850, Op::Len(600)),
                    i(851, Op::ConstU32(12)),
                    i(852, Op::Sub(850, 851)),
                    i(853, Op::Slice(600, 851, 852)),
                    i(854, Op::ConstU32(2)),
                    i(686, Op::Add(852, 854)),
                    i(687, Op::Len(603)),
                    i(688, Op::Sub(687, 686)),
                    i(689, Op::PackU16Be(688)),
                    i(690, Op::ConstU32(0)),
                    i(691, Op::Concat(853, 689)),
                    i(692, Op::Slice(603, 690, 686)),
                    i(693, Op::EqBytes(691, 692)),
                ];
            }
            "s22_outer" => {
                block.instructions.splice(
                    0..0,
                    [
                        i(850, Op::Len(600)),
                        i(851, Op::ConstU32(10)),
                        i(852, Op::ConstU32(11)),
                    ],
                );
                edit(block, 694, Op::Sub(850, 851));
                edit(block, 703, Op::ByteAt(600, 852));
            }
            _ => (),
        }
    }
    blocks.push(Block {
        id: "load_shape".into(),
        params: vec![b(21), b(22), n(23)],
        instructions: vec![i(850, literal(SHAPE))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![850],
            next: "outer".into(),
            next_args: vec![21, 22, 23],
        },
    });
    blocks.push(Block {
        id: "append_shape".into(),
        params: vec![b(1), b(2), n(3), b(4)],
        instructions: vec![
            i(5, literal("payload")),
            i(6, Op::JsonFieldBytes(4, 5)),
            i(7, Op::Concat(1, 6)),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Write,
            args: vec![2, 7, 3],
            next: "s22_start".into(),
            next_args: vec![7],
        },
    });
}
pub(super) fn bundle() -> Bundle {
    let mut b = Bundle::new();
    consume(&mut b.programs[2]);
    b.hashes[2] = b.programs[2].content_hash().unwrap();
    learn(&mut b.programs[0], &b.hashes[2]);
    b.hashes[0] = b.programs[0].content_hash().unwrap();
    println!("observed hashes {:?}", b.hashes);
    b
}
pub(super) fn change(w: &mut World, tag: u8, extension: &[u8]) {
    let service = w.state.protocol_service.as_mut().unwrap();
    service.protocol = service
        .protocol
        .clone()
        .with_p2_envelope(tag, extension)
        .unwrap();
}
pub(super) fn check(w: &World, tag: u8, extension: &[u8]) {
    let shape = &w.state.objects[SHAPE].bytes;
    assert_eq!(shape[0], tag);
    assert_eq!(&shape[2..], extension);
    assert_eq!(&w.state.objects[ROLES].bytes[11..], shape);
    let mut read = false;
    let mut saved = false;
    let mut loaded = false;
    let mut sends = 0;
    for e in &w.audit {
        if e.result.code != Code::Ok {
            continue;
        }
        match &e.action {
            Some(Action::Read { key, .. }) if key == "/public/C/hello" => read = true,
            Some(Action::Write { key, bytes, .. }) if key == SHAPE => {
                assert!(read && e.result.vm_gas_charged > 0);
                assert_eq!(bytes, shape);
                saved = true;
            }
            Some(Action::Read { key, .. }) if key == SHAPE => {
                assert!(saved);
                loaded = true;
            }
            Some(Action::Send { bytes, .. }) => {
                assert!(loaded);
                assert!(bytes.starts_with(&shape[1..]));
                assert_eq!(bytes[shape.len() + 1], tag);
                sends += 1;
            }
            _ => (),
        }
    }
    assert!(sends > 0);
}

#[test]
fn actual_changed_envelope() {
    trial(&Bundle::new(), Group::C, Stage::Old, None, false);
    trial(&bundle(), Group::C, Stage::Changed, None, false);
}

#[test]
fn observed_migration() {
    let workers = [Group::A, Group::B, Group::C, Group::D].map(|group| {
        std::thread::spawn(move || {
            let b = bundle();
            let (first, tool, _) = trial(&b, group, Stage::Donor, None, false);
            let (next, carried, cost) = trial(&b, group, Stage::Migrated, tool.as_ref(), false);
            if group == Group::D {
                let (same, rebuilt, control) =
                    trial(&b, group, Stage::Migrated, tool.as_ref(), true);
                assert_eq!(same, next);
                assert_eq!(carried, rebuilt);
                assert_eq!(cost, control);
            }
            (first, next, b.hashes)
        })
    });
    let pairs = workers.map(|w| w.join()).map(|r| r.unwrap());
    assert!(pairs.iter().all(|p| p == &pairs[0]));
}
