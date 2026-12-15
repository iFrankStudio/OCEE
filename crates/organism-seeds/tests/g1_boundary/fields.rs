//! G1p. Short validated fields, no TLV permutation or lookup instructions.
use super::*;

// Build physical offsets directly from the lengths of the five encoded
// values. Candidate requests contain either zero or eighteen work bytes.
fn arrange(block: &mut Block) {
    let pos = block.instructions.iter().position(|x| x.id == 638).unwrap();
    assert!(matches!(
        block.instructions[pos].op,
        Op::TlvReorder(637, 623)
    ));
    let mut code = vec![i(2000, Op::ConstU32(0)), i(2001, Op::PackByte(2000))];
    let mut at = 2000;
    let mut table = 2001;
    for (j, value) in [625, 627, 629, 630, 636].into_iter().enumerate() {
        let r = 2010 + j as u32 * 4;
        code.extend([
            i(r, Op::Len(value)),
            i(r + 1, Op::Add(at, r)),
            i(r + 2, Op::PackByte(r + 1)),
            i(r + 3, Op::Concat(table, r + 2)),
        ]);
        at = r + 1;
        table = r + 3;
    }
    // First five tag positions after marker are canonical. The next five
    // are the physical order derived by the VM from HELLO.
    let mut out = 0;
    for j in 0..5 {
        let r = 2100 + 10 * j;
        code.extend([
            i(r, Op::ConstU32(j)),
            i(r + 1, Op::ByteAt(623, r)),
            i(r + 2, Op::FindByteStrided(600, 611, 611, 615, r + 1)),
            i(r + 3, Op::Sub(r + 2, 611)),
            i(r + 4, Op::ByteAt(table, r + 3)),
            i(r + 5, Op::ByteAt(table, r + 2)),
            i(r + 6, Op::Sub(r + 5, r + 4)),
            i(r + 7, Op::Slice(637, r + 4, r + 6)),
        ]);
        if j == 0 {
            out = r + 7;
        } else {
            let id = if j == 4 { 638 } else { r + 8 };
            code.push(i(id, Op::Concat(out, r + 7)));
            out = id;
        }
    }
    block.instructions.splice(pos..=pos, code);
}

// TlvMatchesOrder has checked exact coverage and uniqueness. Only after
// validating the total size may we read low length bytes and pack offsets.
fn index_fields(p: &mut Program) {
    let blocks = &mut p.functions[0].blocks;
    for block in blocks.iter_mut() {
        match block.id.as_str() {
            "s22_construct" => arrange(block),
            "s22_inner" => {
                let Terminator::Branch { if_true, .. } = &mut block.terminator else {
                    unreachable!()
                };
                *if_true = "short_fields".into();
            }
            "s22_check" => {
                let code = &mut block.instructions;
                code.extend([
                    i(2000, Op::ConstU32(0)),
                    i(2001, Op::PackByte(2000)),
                    i(2002, Op::ConstU32(2)),
                    i(2003, Op::ConstU32(3)),
                ]);
                let mut at = 2000;
                let mut table = 2001;
                for j in 0..4 {
                    let r = 2010 + 6 * j;
                    code.extend([
                        i(r, Op::Add(at, 2002)),
                        i(r + 1, Op::ByteAt(603, r)),
                        i(r + 2, Op::Add(at, 2003)),
                        i(r + 3, Op::Add(r + 2, r + 1)),
                        i(r + 4, Op::PackByte(r + 3)),
                        i(r + 5, Op::Concat(table, r + 4)),
                    ]);
                    at = r + 3;
                    table = r + 5;
                }
                let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                true_args.push(table);
            }
            "s22_kind" | "s22_opcode" | "s22_id" | "s22_body" => {
                block.params.push(b(2100));
                let code = &mut block.instructions;
                let pos = code
                    .iter()
                    .position(|x| matches!(x.op, Op::TlvLookup(..)))
                    .unwrap();
                let Op::TlvLookup(603, tag) = code[pos].op else {
                    unreachable!()
                };
                let out = code[pos].id;
                code.splice(
                    pos..=pos,
                    [
                        i(2101, Op::ConstU32(6)),
                        i(2102, Op::ConstU32(1)),
                        i(2103, Op::ConstU32(5)),
                        i(2104, Op::FindByteStrided(600, 2101, 2102, 2103, tag)),
                        i(2105, Op::Sub(2104, 2101)),
                        i(2106, Op::ByteAt(2100, 2105)),
                        i(2107, Op::ConstU32(2)),
                        i(2108, Op::Add(2106, 2107)),
                        i(2109, Op::ByteAt(603, 2108)),
                        i(2110, Op::Add(2108, 2102)),
                        i(out, Op::Slice(603, 2110, 2109)),
                    ],
                );
                if block.id != "s22_body" {
                    let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                        unreachable!()
                    };
                    true_args.push(2100);
                }
            }
            _ => (),
        }
    }
    blocks.push(Block {
        id: "short_fields".into(),
        params: vec![b(600), n(601), n(602), b(603)],
        instructions: vec![
            i(1, Op::Len(603)),
            i(2, Op::ConstU32(256)),
            i(3, Op::Div(1, 2)),
            i(4, Op::ConstU32(0)),
            i(5, Op::EqU32(3, 4)),
        ],
        terminator: Terminator::Branch {
            condition: 5,
            if_true: "s22_check".into(),
            true_args: vec![600, 601, 602, 603],
            if_false: "s22_bad_response".into(),
            false_args: vec![600, 601, 602],
        },
    });
}
fn indexed() -> Bundle {
    let mut b = plain();
    index_fields(&mut b.programs[2]);
    for block in &b.programs[2].functions[0].blocks {
        assert!(!block.instructions.iter().any(|x| matches!(
            x.op,
            Op::TlvLookup(..) | Op::TlvReorder(..) | Op::TlvEncode(..)
        )));
    }
    relink(&mut b);
    println!("indexed hashes {:?}", b.hashes);
    b
}
#[test]
fn indexed_fields() {
    let b = indexed();
    trial(
        &b,
        Group::C,
        Stage::Bytes(0x52, &[0xaf, 0, 0x19]),
        None,
        false,
    );
    paired(indexed);
}

#[path = "cursor.rs"]
mod cursor;
