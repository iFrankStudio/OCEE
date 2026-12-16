//! Cold boot from the organism's own objects, without a saved SEND frame.
use super::*;

fn durable() -> Bundle {
    let mut pack = carry_reply(true);
    guard_io(&mut pack, "s188_end", "ack_wait1", "eval");
    guard_io(&mut pack, "s377_end", "result_wait1", "query");
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let fail = vec![9103, 9100];
    let base = || vec![n(9103), n(9100)];
    let read = |next: &str, next_args| Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![1],
        next: next.into(),
        next_args,
    };
    let guard = blocks.iter_mut().find(|x| x.id == "query_limit").unwrap();
    let params = guard.params.clone();
    let Terminator::RepeatBounded {
        limit,
        done,
        done_args,
        ..
    } = &mut guard.terminator
    else {
        unreachable!()
    };
    *limit = 2;
    *done = "save_pending".into();
    *done_args = params.iter().map(|p| p.id).collect();
    // The request id comes from the decoded receipt on both paths.
    let probe = blocks.iter_mut().find(|x| x.id == "result_probe").unwrap();
    edit(probe, 368, Op::Slice(9300, 364, 364));
    blocks.push(Block {
        id: "save_pending".into(),
        params,
        instructions: vec![
            i(1, literal(PENDING)),
            i(2, Op::PackByte(392)),
            i(3, Op::PackByte(391)),
            i(4, Op::Concat(2, 3)),
            i(5, Op::ConstU32(0)),
            i(6, Op::ConstU32(4)),
            i(7, Op::Slice(390, 5, 6)),
            i(8, Op::Concat(4, 7)),
            i(9, Op::Concat(8, 9300)),
            i(10, Op::Concat(9600, 9)),
            i(11, Op::Sha256(10)),
            i(12, Op::Concat(11, 9)),
            i(13, Op::ConstU32(u32::MAX)),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Write,
            args: vec![1, 12, 13],
            next: "park".into(),
            next_args: fail.clone(),
        },
    });
    blocks.push(Block {
        id: "park".into(),
        params: vec![n(9103), n(9100), b(30)],
        instructions: vec![],
        terminator: jump("failure", fail.clone()),
    });

    let entry = blocks.iter_mut().find(|x| x.id == "delimiter").unwrap();
    let fresh = std::mem::replace(&mut entry.terminator, read("read_ack", fail.clone()));
    edit(entry, 1, literal(PENDING));
    blocks.push(Block {
        id: "new_job".into(),
        params: base(),
        instructions: vec![i(1, literal("/public/C/hello"))],
        terminator: fresh,
    });
    blocks.push(Block {
        id: "read_ack".into(),
        params: vec![n(9103), n(9100), b(30)],
        instructions: vec![i(1, literal(P1_ACK))],
        terminator: read("boot_choice", vec![9103, 9100, 30]),
    });
    let both = || vec![n(9103), n(9100), b(30), b(31)];
    let args = vec![9103, 9100, 30, 31];
    blocks.push(Block {
        id: "boot_choice".into(),
        params: both(),
        instructions: vec![
            i(1, Op::ConstU32(2)),
            i(2, Op::PackByte(1)),
            i(3, Op::Concat(2, 2)),
            i(4, Op::Concat(30, 31)),
            i(5, Op::EqBytes(3, 4)),
        ],
        terminator: branch(5, "new_job", fail.clone(), "boot_check", args.clone()),
    });
    // The binary READ adds one status byte. Require two successful reads
    // and at least 32 digest + 6 header + 10 decoded ACK bytes.
    blocks.push(Block {
        id: "boot_check".into(),
        params: both(),
        instructions: vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::ByteAt(30, 1)),
            i(3, Op::ByteAt(31, 1)),
            i(4, Op::Add(2, 3)),
            i(5, Op::Len(30)),
            i(6, Op::ConstU32(49)),
            i(7, Op::Div(6, 5)),
            i(8, Op::Add(4, 7)),
            i(9, Op::EqU32(8, 1)),
        ],
        terminator: branch(9, "boot_verify", args, "failure", fail.clone()),
    });
    blocks.push(Block {
        id: "boot_verify".into(),
        params: both(),
        instructions: vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ConstU32(32)),
            i(3, Op::Slice(30, 1, 2)),
            i(4, Op::ConstU32(33)),
            i(5, Op::Len(30)),
            i(6, Op::Sub(5, 4)),
            i(7, Op::Slice(30, 4, 6)),
            i(8, Op::Len(31)),
            i(9, Op::Sub(8, 1)),
            i(10, Op::Slice(31, 1, 9)),
            i(11, Op::Concat(10, 7)),
            i(12, Op::Sha256(11)),
            i(13, Op::EqBytes(3, 12)),
            i(14, Op::ConstU32(0)),
            i(15, Op::ByteAt(7, 14)),
            i(16, Op::ByteAt(7, 1)),
            i(17, Op::ConstU32(2)),
            i(18, Op::ConstU32(4)),
            i(19, Op::Slice(7, 17, 18)),
            i(20, Op::ConstU32(6)),
            i(21, Op::Sub(6, 20)),
            i(22, Op::Slice(7, 20, 21)),
        ],
        terminator: branch(
            13,
            "result_probe",
            vec![22, 10, 9103, 9100, 19, 16, 15],
            "failure",
            fail,
        ),
    });
    link(&mut pack);
    pack
}

#[test]
fn cold_probe() {
    trial_budget(
        &durable(),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Cold(40000)),
    );
}

#[test]
fn cold_rebuild() {
    trial_budget(
        &durable(),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Cold(20640)),
    );
}

// Store the answer before publishing it. A restart can finish a missing
// publication locally, but never replaces a conflicting value.
fn completed() -> Bundle {
    let mut pack = durable();
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let save = blocks.iter_mut().find(|b| b.id == "result_save").unwrap();
    save.instructions.retain(|i| !matches!(i.id, 524 | 525));
    save.instructions.push(i(524, literal(JOB)));
    save.terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![524],
        next: "bind_answer".into(),
        next_args: vec![9103, 9100, 9600, 523],
    };
    let ack = blocks.iter_mut().find(|b| b.id == "read_ack").unwrap();
    let Terminator::Yield { next, .. } = &mut ack.terminator else {
        unreachable!()
    };
    *next = "read_completion".into();
    let base = vec![9103, 9100];
    let mut add = |id: &str, count: u32, instructions, terminator| {
        let mut params = vec![n(9103), n(9100)];
        params.extend((30..30 + count).map(b));
        blocks.push(Block {
            id: id.into(),
            params,
            instructions,
            terminator,
        });
    };
    let check = |cond, target: &str, args| branch(cond, target, args, "failure", base.clone());
    let read = |next: &str, next_args| Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![1],
        next: next.into(),
        next_args,
    };
    let put = |next: &str, bytes, next_args| Terminator::Yield {
        call: WorldCall::Write,
        args: vec![1, bytes, 2],
        next: next.into(),
        next_args,
    };
    let ok = |reg| {
        vec![
            i(1, literal("code")),
            i(2, Op::JsonFieldString(reg, 1)),
            i(3, literal("Ok")),
            i(4, Op::EqBytes(2, 3)),
        ]
    };
    // JOB is a fixed 18 byte work item, preceded by the binary read tag.
    add(
        "bind_answer",
        3,
        vec![
            i(1, Op::Len(32)),
            i(2, Op::ConstU32(19)),
            i(3, Op::EqU32(1, 2)),
        ],
        check(3, "seal", vec![9103, 9100, 30, 31, 32]),
    );
    add(
        "seal",
        3,
        vec![
            i(1, literal(COMPLETION)),
            i(2, Op::ConstU32(u32::MAX)),
            i(3, Op::ConstU32(0)),
            i(4, Op::PackByte(3)),
            i(5, Op::Concat4(32, 4, 30, 31)),
            i(6, Op::Sha256(5)),
            i(7, Op::Concat(6, 31)),
        ],
        put("sealed", 7, vec![9103, 9100, 31]),
    );
    add(
        "sealed",
        2,
        ok(31),
        check(4, "publish", vec![9103, 9100, 30]),
    );
    add(
        "publish",
        1,
        vec![i(1, literal(RESULT_KEY)), i(2, Op::ConstU32(u32::MAX))],
        put("published", 30, base.clone()),
    );
    add("published", 1, ok(30), check(4, "complete", base.clone()));
    add(
        "complete",
        0,
        vec![i(1, Op::ConstU32(1))],
        Terminator::Return { value: 1 },
    );
    add(
        "read_completion",
        2,
        vec![i(1, literal(COMPLETION))],
        read("read_value", vec![9103, 9100, 30, 31]),
    );
    add(
        "read_value",
        3,
        vec![i(1, literal(RESULT_KEY))],
        read("decide", vec![9103, 9100, 30, 31, 32]),
    );
    add(
        "decide",
        4,
        vec![
            i(1, Op::ConstU32(2)),
            i(2, Op::PackByte(1)),
            i(3, Op::Concat(2, 2)),
            i(4, Op::Concat(32, 33)),
            i(5, Op::EqBytes(3, 4)),
        ],
        branch(
            5,
            "boot_choice",
            vec![9103, 9100, 30, 31],
            "size_check",
            vec![9103, 9100, 31, 32, 33],
        ),
    );
    add(
        "size_check",
        3,
        vec![
            i(1, Op::Len(31)),
            i(2, Op::ConstU32(37)),
            i(3, Op::EqU32(1, 2)),
        ],
        check(3, "read_subject", vec![9103, 9100, 30, 31, 32]),
    );
    add(
        "read_subject",
        3,
        vec![i(1, literal(JOB))],
        read("verify_subject", vec![9103, 9100, 30, 31, 32]),
    );
    add(
        "verify_subject",
        4,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ConstU32(32)),
            i(3, Op::Slice(31, 1, 2)),
            i(4, Op::ConstU32(33)),
            i(5, Op::ConstU32(4)),
            i(6, Op::Slice(31, 4, 5)),
            i(7, Op::Concat(33, 30)),
            i(8, Op::Concat(7, 6)),
            i(9, Op::Sha256(8)),
            i(10, Op::EqBytes(3, 9)),
        ],
        check(10, "compare_value", vec![9103, 9100, 32, 6]),
    );
    add(
        "compare_value",
        2,
        vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::PackByte(1)),
            i(3, Op::Concat(2, 31)),
            i(4, Op::EqBytes(3, 30)),
        ],
        branch(
            4,
            "complete",
            base.clone(),
            "missing_value",
            vec![9103, 9100, 30, 31],
        ),
    );
    add(
        "missing_value",
        2,
        vec![
            i(1, Op::ConstU32(2)),
            i(2, Op::PackByte(1)),
            i(3, Op::EqBytes(2, 30)),
        ],
        check(3, "publish", vec![9103, 9100, 31]),
    );
    link(&mut pack);
    pack
}

#[test]
fn saved_direct() {
    trial_budget(
        &completed(),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Cold(40000)),
    );
}

#[test]
fn saved_recovered() {
    trial_budget(
        &completed(),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Cold(21007)),
    );
}
