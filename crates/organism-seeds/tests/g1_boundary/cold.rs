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
