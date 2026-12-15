//! G1t: lower each codec site into bounded, metered byte operations.
use super::*;

fn lower(site: &mut Block, extra: &mut Vec<Block>) {
    let Some(pos) = site
        .instructions
        .iter()
        .position(|x| matches!(x.op, Op::ByteStuffEncode(..) | Op::ByteStuffDecode(..)))
    else {
        return;
    };
    let rest = site.instructions.split_off(pos + 1);
    let inst = site.instructions.pop().unwrap();
    let (src, mark, esc, mask, encode) = match inst.op {
        Op::ByteStuffEncode(a, b, c, d) => (a, b, c, d, true),
        Op::ByteStuffDecode(a, b, c, d) => (a, b, c, d, false),
        _ => unreachable!(),
    };
    let out = inst.id;
    let name = |suffix: &str| format!("s{out}_{suffix}");
    // Carry the original live parameters and the four codec operands.
    let mut params = site.params.clone();
    params.extend([b(src), n(mark), n(esc), n(mask), n(800), b(out)]);
    let args: Vec<_> = params.iter().map(|x| x.id).collect();
    site.instructions
        .extend([i(800, Op::ConstU32(0)), i(out, literal(""))]);
    let tail = std::mem::replace(&mut site.terminator, jump(&name("loop"), args.clone()));
    let mut emit = |suffix: &str, instructions, terminator| {
        extra.push(Block {
            id: name(suffix),
            params: params.clone(),
            instructions,
            terminator,
        })
    };
    let edge = |c, t: &str, f: &str| branch(c, &name(t), args.clone(), &name(f), args.clone());
    let advance = |count, bytes| {
        let mut a = args.clone();
        let len = a.len();
        a[len - 2] = count;
        a[len - 1] = bytes;
        jump(&name("loop"), a)
    };
    emit(
        "loop",
        vec![],
        Terminator::RepeatScoped {
            scope: 800,
            limit: 256,
            aggregate_limit: 4096,
            body: name("check"),
            body_args: args.clone(),
            done: "failure".into(),
            done_args: vec![9100],
        },
    );
    emit(
        "check",
        vec![i(801, Op::Len(src)), i(802, Op::EqU32(800, 801))],
        edge(802, "end", "read"),
    );
    emit(
        "read",
        vec![i(801, Op::ByteAt(src, 800)), i(802, Op::EqU32(801, esc))],
        edge(802, "escape", "marker"),
    );
    let bad = |cond, ok: &str| branch(cond, "failure", vec![9100], &name(ok), args.clone());
    emit(
        "marker",
        vec![i(801, Op::ByteAt(src, 800)), i(802, Op::EqU32(801, mark))],
        if encode {
            edge(802, "escape", "copy")
        } else {
            bad(802, "copy")
        },
    );
    emit(
        "copy",
        vec![
            i(801, Op::ConstU32(1)),
            i(802, Op::Add(800, 801)),
            i(803, Op::Slice(src, 800, 801)),
            i(804, Op::Concat(out, 803)),
        ],
        advance(802, 804),
    );
    if encode {
        emit(
            "escape",
            vec![
                i(801, Op::ConstU32(1)),
                i(802, Op::Add(800, 801)),
                i(803, Op::ByteAt(src, 800)),
                i(804, Op::Xor(803, mask)),
                i(805, Op::PackByte(esc)),
                i(806, Op::PackByte(804)),
                i(807, Op::Concat(out, 805)),
                i(808, Op::Concat(807, 806)),
            ],
            advance(802, 808),
        );
    } else {
        emit(
            "escape",
            vec![
                i(801, Op::ConstU32(1)),
                i(802, Op::Add(800, 801)),
                i(803, Op::Len(src)),
                i(804, Op::EqU32(802, 803)),
            ],
            bad(804, "unmask"),
        );
        let unmask = || {
            vec![
                i(801, Op::ConstU32(1)),
                i(802, Op::Add(800, 801)),
                i(803, Op::ByteAt(src, 802)),
                i(804, Op::Xor(803, mask)),
            ]
        };
        let mut check = unmask();
        check.push(i(805, Op::EqU32(804, mark)));
        emit("unmask", check, edge(805, "pair", "validate"));
        let mut validate = unmask();
        validate.push(i(805, Op::EqU32(804, esc)));
        emit(
            "validate",
            validate,
            branch(805, &name("pair"), args.clone(), "failure", vec![9100]),
        );
        let mut pair = unmask();
        pair.extend([
            i(805, Op::PackByte(804)),
            i(806, Op::Concat(out, 805)),
            i(807, Op::Add(802, 801)),
        ]);
        emit("pair", pair, advance(807, 806));
    }
    let mut suffix = rest;
    if out == 270 {
        suffix.insert(0, i(265, Op::ConstU32(1)));
    }
    emit("end", suffix, tail);
}

fn stream() -> Bundle {
    let mut pack = reverse();
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let mut extra = vec![];
    for site in blocks.iter_mut() {
        lower(site, &mut extra);
    }
    blocks.extend(extra);
    for p in &pack.programs {
        for site in &p.functions[0].blocks {
            assert!(!site
                .instructions
                .iter()
                .any(|x| matches!(x.op, Op::ByteStuffEncode(..) | Op::ByteStuffDecode(..))));
        }
    }
    link(&mut pack);
    pack
}
fn link(pack: &mut Bundle) {
    pack.hashes[1] = pack.programs[1].content_hash().unwrap();
    let store = pack.programs[0].functions[0]
        .blocks
        .iter_mut()
        .find(|x| x.id == "store_p1")
        .unwrap();
    edit(store, 205, literal(&pack.hashes[1]));
    pack.hashes[0] = pack.programs[0].content_hash().unwrap();
    println!("stream {:?}", pack.hashes);
}
#[test]
fn stream_transfer() {
    paired_direction(stream, Stage::FromP2, Stage::ToP1);
}
