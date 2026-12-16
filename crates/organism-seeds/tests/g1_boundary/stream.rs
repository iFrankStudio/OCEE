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

// G1u: in a paired example the direction changes 0 -> 1, while
// the operation is invariant. XOR of the first wire bytes is the
// position of that invariant field, even when the opcode is escaped.
fn order() -> Bundle {
    let mut pack = stream();
    for block in &mut pack.programs[0].functions[0].blocks {
        match block.id.as_str() {
            "p1_response_end" => {
                block.instructions.extend([
                    i(136, Op::ByteAt(100, 131)),
                    i(137, Op::ByteAt(101, 131)),
                    i(138, Op::Xor(136, 137)),
                ]);
                let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                true_args.push(138);
            }
            "store_p1" => {
                block.params.push(n(9103));
                block.instructions.splice(
                    1..2,
                    [
                        i(206, Op::PackByte(9101)),
                        i(207, Op::PackByte(9103)),
                        i(201, Op::Concat(206, 207)),
                    ],
                );
            }
            _ => (),
        }
    }
    for block in pack.programs[1].functions[0].blocks.iter_mut().skip(1) {
        if block.id == "delimiter" {
            block
                .instructions
                .extend([i(9104, Op::ConstU32(2)), i(9103, Op::ByteAt(2, 9104))]);
        } else {
            block.params.insert(0, n(9103));
        }
        match &mut block.terminator {
            Terminator::Jump { args, .. } => args.insert(0, 9103),
            Terminator::Branch {
                true_args,
                false_args,
                ..
            } => {
                true_args.insert(0, 9103);
                false_args.insert(0, 9103);
            }
            Terminator::RepeatScoped {
                body_args,
                done_args,
                ..
            }
            | Terminator::RepeatBounded {
                body_args,
                done_args,
                ..
            } => {
                body_args.insert(0, 9103);
                done_args.insert(0, 9103);
            }
            Terminator::Yield { next_args, .. } => next_args.insert(0, 9103),
            Terminator::Return { .. } => (),
        }
        match block.id.as_str() {
            "probe" => edit(block, 46, Op::ReplaceByte(40, 9103, 42)),
            "build_eval" => {
                edit(block, 174, Op::ReplaceByte(172, 9103, 162));
                block.instructions.splice(0..0, [i(9105, Op::ConstU32(4))]);
                let pos = block.instructions.iter().position(|x| x.id == 175).unwrap();
                block.instructions.splice(
                    pos..=pos,
                    [i(9106, Op::Len(165)), i(175, Op::Add(9106, 9105))],
                );
            }
            "result_probe" => edit(block, 367, Op::ReplaceByte(365, 9103, 362)),
            "s270_end" => edit(block, 271, Op::ByteAt(270, 9103)),
            "result_kind" => {
                block.instructions.insert(0, i(9105, Op::ConstU32(1)));
                edit(block, 474, Op::Xor(9105, 9103));
            }
            "result_opcode" => edit(block, 485, Op::ByteAt(483, 9103)),
            _ => (),
        }
    }
    link(&mut pack);
    pack
}
#[test]
fn paired_positions() {
    let pack = order();
    std::thread::scope(|s| {
        s.spawn(|| trial(&stream(), Group::C, Stage::FixedOrder, None, false));
        for swap in [true, false] {
            let bundle = &pack;
            s.spawn(move || trial(bundle, Group::C, Stage::Order(swap, 24), None, false));
        }
    });
}

// G1v. Try the job itself, observing whether the service accepts it.
// The original bounded scan and mode gate still own the candidate budget.
fn acceptance() -> Bundle {
    let mut pack = order();
    let blocks = &mut pack.programs[1].functions[0].blocks;
    blocks.retain(|x| {
        !x.id.starts_with("s56_")
            && !matches!(
                x.id.as_str(),
                "probe"
                    | "wait1"
                    | "wait2"
                    | "wait3"
                    | "receive"
                    | "decode"
                    | "diagnostic"
                    | "found"
            )
    });
    for block in blocks {
        match block.id.as_str() {
            "scan_allowed" => {
                let Terminator::RepeatBounded { body, .. } = &mut block.terminator else {
                    unreachable!()
                };
                *body = "read_job".into();
            }
            "read_job" => {
                assert_eq!(block.params.pop().unwrap().id, 153);
            }
            "s188_end" => {
                let Terminator::Yield { next_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                next_args.splice(0..0, [160, 161]);
            }
            "ack_wait1" | "ack_wait2" | "ack_wait3" | "ack_recv" | "ack_decode" => {
                block.params.splice(0..0, [b(9200), n(9201)]);
                match &mut block.terminator {
                    Terminator::Yield { next_args, .. } => {
                        next_args.splice(0..0, [9200, 9201]);
                    }
                    Terminator::Branch {
                        if_false,
                        false_args,
                        ..
                    } => {
                        *if_false = "increment".into();
                        *false_args = vec![9103, 9100, 9200, 9201, 240];
                    }
                    _ => unreachable!(),
                }
            }
            _ => (),
        }
        assert!(!block
            .instructions
            .iter()
            .any(|x| x.op == literal("BadBody")));
    }
    link(&mut pack);
    pack
}
#[test]
fn acceptance_only() {
    let pack = acceptance();
    std::thread::scope(|s| {
        for (swap, seed) in [(true, 24), (true, 73), (false, 91)] {
            let bundle = &pack;
            s.spawn(move || trial(bundle, Group::C, Stage::Order(swap, seed), None, false));
        }
    });
}

// G1w: carry the decoded ACK through result search, keeping the stored
// wire receipt intact. A successful result extends the ACK by one u32.
fn learned_reply() -> Bundle {
    carry_reply(false)
}

fn carry_reply(wire: bool) -> Bundle {
    let mut pack = acceptance();
    for block in &mut pack.programs[1].functions[0].blocks {
        let id = block.id.as_str();
        if id == "ack_status" {
            block.instructions = vec![
                i(286, Op::Len(281)),
                i(287, Op::ConstU32(2)),
                i(282, Op::Sub(286, 287)),
                i(283, Op::ByteAt(281, 282)),
                i(284, Op::ConstU32(0)),
                i(285, Op::EqU32(283, 284)),
            ];
            let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                unreachable!()
            };
            true_args.insert(0, 281);
            continue;
        }
        if !(id == "record"
            || ["result_", "s343_", "s377_", "s462_"]
                .iter()
                .any(|s| id.starts_with(s)))
        {
            continue;
        }
        if wire && id != "record" {
            block.params.insert(0, b(9600));
        }
        block.params.insert(0, b(9300));
        let carry = |target: &str, args: &mut Vec<u32>| {
            if !matches!(target, "failure" | "success") {
                if wire {
                    args.insert(0, if id == "record" { 290 } else { 9600 });
                }
                args.insert(0, 9300)
            }
        };
        match &mut block.terminator {
            Terminator::Yield {
                next, next_args, ..
            } => carry(next, next_args),
            Terminator::Jump { target, args } => carry(target, args),
            Terminator::Branch {
                if_true,
                true_args,
                if_false,
                false_args,
                ..
            } => {
                carry(if_true, true_args);
                carry(if_false, false_args);
            }
            Terminator::RepeatScoped {
                body,
                body_args,
                done,
                done_args,
                ..
            }
            | Terminator::RepeatBounded {
                body,
                body_args,
                done,
                done_args,
                ..
            } => {
                carry(body, body_args);
                carry(done, done_args);
            }
            _ => unreachable!(),
        }
        match id {
            "s462_end" => {
                block.instructions = vec![
                    i(463, Op::Len(462)),
                    i(466, Op::Len(9300)),
                    i(467, Op::ConstU32(4)),
                    i(464, Op::Add(466, 467)),
                    i(465, Op::EqU32(463, 464)),
                ]
            }
            "result_status" => {
                block.instructions = vec![
                    // Match the complete ACK body, including status, before saving.
                    i(494, Op::ConstU32(8)),
                    i(495, Op::Len(9300)),
                    i(496, Op::ConstU32(9)),
                    i(498, Op::Sub(495, 496)),
                    i(499, Op::Slice(9300, 494, 498)),
                    i(500, Op::Slice(493, 494, 498)),
                    i(497, Op::EqBytes(499, 500)),
                ]
            }
            "result_save" => {
                block.instructions.splice(
                    0..1,
                    [
                        i(526, Op::Len(9300)),
                        i(527, Op::ConstU32(1)),
                        i(521, Op::Sub(526, 527)),
                    ],
                );
            }
            _ => (),
        }
    }
    link(&mut pack);
    pack
}
#[test]
fn receipt_boundaries() {
    let pack = learned_reply();
    std::thread::scope(|s| {
        s.spawn(|| trial(&acceptance(), Group::C, Stage::FixedReply, None, false));
        s.spawn(|| trial(&pack, Group::C, Stage::Order(true, 24), None, false));
        s.spawn(|| trial(&pack, Group::C, Stage::Prefix, None, false));
    });
}

#[test]
fn combined_transfer() {
    paired_direction(retry_eval, Stage::FromP2, Stage::Prefix);
}

#[test]
fn frozen_transfer_fault() {
    let pack = learned_reply();
    let (_, donor, _) = trial(&pack, Group::D, Stage::FromP2, None, false);
    trial(&pack, Group::D, Stage::FrozenPrefix, donor.as_ref(), true);
}

fn retry_eval() -> Bundle {
    let mut pack = learned_reply();
    guard_io(&mut pack, "s188_end", "ack_wait1", "eval");
    link(&mut pack);
    pack
}

fn guard_io(pack: &mut Bundle, site: &str, wait: &str, prefix: &str) {
    let sent = format!("{prefix}_sent");
    let limit = format!("{prefix}_limit");
    let retry = format!("{prefix}_retry");
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let mut params = blocks.iter().find(|x| x.id == wait).unwrap().params.clone();
    let feedback = params.pop().unwrap();
    let mut carry: Vec<_> = params.iter().map(|x| x.id).collect();
    let mut accepted = carry.clone();
    accepted.push(feedback.id);
    let send = blocks.iter_mut().find(|x| x.id == site).unwrap();
    let Terminator::Yield {
        call,
        args,
        next,
        next_args,
    } = &mut send.terminator
    else {
        unreachable!()
    };
    *next = sent.clone();
    let call = *call;
    let retry_args = match call {
        WorldCall::Send => {
            next_args.push(args[0]);
            params.push(b(9400));
            carry.push(9400);
            vec![9400]
        }
        WorldCall::Receive => vec![],
        WorldCall::Write => {
            next_args.extend_from_slice(args);
            params.extend([b(9400), b(9401), n(9402)]);
            carry.extend([9400, 9401, 9402]);
            vec![9400, 9401, 9402]
        }
        _ => unreachable!(),
    };
    let mut receipt = params.clone();
    receipt.push(feedback.clone());
    blocks.push(Block {
        id: sent.clone(),
        params: receipt,
        instructions: vec![
            i(1, literal("code")),
            i(2, Op::JsonFieldString(feedback.id, 1)),
            i(3, literal("Gas")),
            i(4, Op::EqBytes(2, 3)),
        ],
        terminator: branch(4, &limit, carry.clone(), wait, accepted),
    });
    blocks.push(Block {
        id: limit,
        params: params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 16,
            body: retry.clone(),
            body_args: carry.clone(),
            done: "failure".into(),
            done_args: vec![9103, 9100],
        },
    });
    blocks.push(Block {
        id: retry,
        params,
        instructions: vec![],
        terminator: Terminator::Yield {
            call,
            args: retry_args,
            next: sent,
            next_args: carry,
        },
    });
}

fn retry_query() -> Bundle {
    let mut pack = retry_eval();
    guard_io(&mut pack, "s377_end", "result_wait1", "query");
    link(&mut pack);
    pack
}

#[test]
fn rejected_send_p1() {
    let [_, p1, _] = retry_eval().programs;
    check_send_retries(
        p1,
        "eval_sent",
        vec![
            Value::Bytes(vec![]),
            Value::U32(0),
            Value::U32(0),
            Value::U32(17),
            Value::U32(36),
        ],
    );
}

#[test]
fn resource_pressure() {
    std::thread::scope(|scope| {
        for case in [Pressure::Exact, Pressure::Retry, Pressure::Disabled] {
            scope.spawn(move || {
                let mut pack = retry_eval();
                if case == Pressure::Disabled {
                    // Preserve program size and comparison cost through the failed SEND.
                    let block = pack.programs[1].functions[0]
                        .blocks
                        .iter_mut()
                        .find(|x| x.id == "eval_sent")
                        .unwrap();
                    edit(block, 3, literal("Off"));
                    link(&mut pack);
                }
                trial_budget(&pack, Group::C, Stage::Prefix, None, false, Some(case));
            });
        }
    });
}

#[test]
fn query_pressure() {
    std::thread::scope(|s| {
        for case in [
            Pressure::QueryOld,
            Pressure::QueryExact,
            Pressure::QueryRetry,
            Pressure::QueryDisabled,
        ] {
            s.spawn(move || {
                let mut pack = if case == Pressure::QueryOld {
                    retry_eval()
                } else {
                    retry_query()
                };
                if case == Pressure::QueryDisabled {
                    let block = pack.programs[1].functions[0]
                        .blocks
                        .iter_mut()
                        .find(|x| x.id == "query_sent")
                        .unwrap();
                    edit(block, 3, literal("Off"));
                    link(&mut pack);
                }
                trial_budget(&pack, Group::C, Stage::Prefix, None, false, Some(case));
            });
        }
    });
}

fn retry_receive() -> Bundle {
    let mut pack = retry_query();
    guard_io(&mut pack, "result_receive", "result_decode", "recv");
    link(&mut pack);
    pack
}

#[test]
fn receive_pressure() {
    run_boundary(retry_query, retry_receive, "recv_sent", Pressure::Receive);
}

fn run_boundary(
    old: fn() -> Bundle,
    new: fn() -> Bundle,
    check: &str,
    case: fn(Variant) -> Pressure,
) {
    std::thread::scope(|scope| {
        for v in [
            Variant::Old,
            Variant::Exact,
            Variant::Retry,
            Variant::Disabled,
        ] {
            scope.spawn(move || {
                let mut pack = if v == Variant::Old { old() } else { new() };
                if v == Variant::Disabled {
                    let block = pack.programs[1].functions[0]
                        .blocks
                        .iter_mut()
                        .find(|x| x.id == check)
                        .unwrap();
                    edit(block, 3, literal("Off"));
                    link(&mut pack);
                }
                trial_budget(&pack, Group::C, Stage::Prefix, None, false, Some(case(v)));
            });
        }
    });
}

fn retry_write() -> Bundle {
    let mut pack = retry_receive();
    guard_io(&mut pack, "result_save", "success", "save");
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let success = blocks.iter_mut().find(|x| x.id == "success").unwrap();
    success.instructions = vec![
        i(1, literal("code")),
        i(2, Op::JsonFieldString(300, 1)),
        i(3, literal("Ok")),
        i(4, Op::EqBytes(2, 3)),
    ];
    success.terminator = branch(4, "stored", vec![], "failure", vec![9103, 9100]);
    blocks.push(Block {
        id: "stored".into(),
        params: vec![],
        instructions: vec![i(301, Op::ConstU32(1))],
        terminator: Terminator::Return { value: 301 },
    });
    link(&mut pack);
    pack
}

#[test]
fn write_pressure() {
    run_boundary(retry_receive, retry_write, "save_sent", Pressure::Save);
}

#[test]
fn write_storage_full() {
    trial_budget(
        &retry_write(),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::StorageFull),
    );
}

#[test]
fn cascade_pressure() {
    let pack = retry_write();
    std::thread::scope(|scope| {
        for case in [Pressure::Baseline, Pressure::Cascade] {
            let pack = &pack;
            scope.spawn(move || {
                trial_budget(pack, Group::C, Stage::Prefix, None, false, Some(case))
            });
        }
    });
}

#[test]
fn guarded_transfer() {
    paired_direction(retry_write, Stage::FromP2, Stage::Prefix);
}

// Native RECEIVE returns a nonempty serialized message list on success.
// Extract payload once. Only empty receipts need a second field lookup.
fn reuse_payload() -> Bundle {
    let mut pack = retry_write();
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let recv = blocks.iter_mut().find(|x| x.id == "recv_sent").unwrap();
    let args: Vec<_> = recv.params.iter().map(|x| x.id).collect();
    assert_eq!(args.last(), Some(&433));
    let mut decoded = args.clone();
    *decoded.last_mut().unwrap() = 435;
    let mut empty = recv.clone();
    empty.id = "recv_empty".into();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut empty.terminator
    else {
        unreachable!()
    };
    *if_false = "failure".into();
    *false_args = vec![9103, 9100];
    recv.instructions = vec![
        i(434, literal("payload")),
        i(435, Op::JsonFieldBytes(433, 434)),
        i(436, Op::ConstU32(0)),
        i(437, Op::Len(435)),
        i(438, Op::EqU32(437, 436)),
    ];
    recv.terminator = branch(438, "recv_empty", args, "result_decode", decoded);
    blocks.push(empty);
    let decoder = blocks.iter_mut().find(|x| x.id == "result_decode").unwrap();
    decoder
        .instructions
        .retain(|inst| !matches!(inst.id, 434 | 435));
    edit(decoder, 437, Op::JsonIndex(433, 436));
    link(&mut pack);
    pack
}

#[test]
fn payload_cost() {
    std::thread::scope(|scope| {
        for build in [retry_write, reuse_payload] {
            scope.spawn(move || {
                trial_budget(
                    &build(),
                    Group::C,
                    Stage::Prefix,
                    None,
                    false,
                    Some(Pressure::Baseline),
                )
            });
        }
    });
}

#[test]
fn payload_recovery() {
    let pack = reuse_payload();
    std::thread::scope(|scope| {
        for case in [Pressure::LeanCascade, Pressure::LeanFull] {
            let pack = &pack;
            scope.spawn(move || {
                trial_budget(pack, Group::C, Stage::Prefix, None, false, Some(case))
            });
        }
    });
}

#[test]
fn payload_transfer() {
    std::thread::scope(|scope| {
        scope.spawn(|| paired_direction(reuse_payload, Stage::FromP2, Stage::Prefix));
        for stage in [Stage::Order(true, 73), Stage::Order(false, 91)] {
            scope.spawn(move || trial(&reuse_payload(), Group::C, stage, None, false));
        }
    });
}

#[test]
fn natural_retry() {
    std::thread::scope(|scope| {
        for disabled in [false, true] {
            scope.spawn(move || {
                let mut pack = reuse_payload();
                if disabled {
                    for name in ["eval_sent", "query_sent"] {
                        let block = pack.programs[1].functions[0]
                            .blocks
                            .iter_mut()
                            .find(|b| b.id == name)
                            .unwrap();
                        edit(block, 3, literal("Off"));
                    }
                    link(&mut pack);
                }
                trial_budget(
                    &pack,
                    Group::C,
                    Stage::Order(false, 91),
                    None,
                    false,
                    Some(Pressure::Natural(disabled)),
                );
            });
        }
    });
}

// Only the Gas edge changes. Keep the unused retry blocks installed and
// compensate for the shorter edge in the name of the now unused block.
fn skip_candidate() -> Bundle {
    let mut pack = reuse_payload();
    let size = pack.programs[1].canonical_bytes().len();
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let sent = blocks.iter_mut().find(|b| b.id == "eval_sent").unwrap();
    let Terminator::Branch {
        if_true, true_args, ..
    } = &mut sent.terminator
    else {
        unreachable!()
    };
    *if_true = "increment".into();
    *true_args = vec![9103, 9100, 9200, 9201, 200];
    blocks.iter_mut().find(|b| b.id == "eval_limit").unwrap().id = "eval_limit_spare".into();
    assert_eq!(pack.programs[1].canonical_bytes().len(), size);
    link(&mut pack);
    pack
}

#[test]
fn candidate_choice() {
    compare_choices(&[None, Some(12601)]);
}

#[test]
fn adjacent_choice() {
    compare_choices(&[Some(11900)]);
}

fn compare_choices(quotas: &[Option<u64>]) {
    std::thread::scope(|scope| {
        for skip in [false, true] {
            for &quota in quotas {
                scope.spawn(move || {
                    let pack = if skip {
                        skip_candidate()
                    } else {
                        reuse_payload()
                    };
                    let stage = if quota.is_none() {
                        Stage::Order(false, 91)
                    } else {
                        Stage::Prefix
                    };
                    trial_budget(
                        &pack,
                        Group::C,
                        stage,
                        None,
                        false,
                        Some(Pressure::Choice { skip, quota }),
                    );
                });
            }
        }
    });
}

fn revisit(later: bool) -> Bundle {
    let mut pack = reuse_payload();
    let blocks = &mut pack.programs[1].functions[0].blocks;

    let limit = blocks
        .iter()
        .find(|x| x.id == "eval_limit")
        .unwrap()
        .params
        .clone();
    let save = vec![9103, 9100, 9200, 9201, 200];
    if later {
        let sent = blocks.iter_mut().find(|x| x.id == "eval_sent").unwrap();
        let Terminator::Branch { if_true, .. } = &mut sent.terminator else {
            unreachable!()
        };
        *if_true = "defer_work".into();
    }
    let scan = blocks.iter_mut().find(|x| x.id == "scan_allowed").unwrap();
    let Terminator::RepeatBounded {
        done, done_args, ..
    } = &mut scan.terminator
    else {
        unreachable!()
    };
    *done = "recall".into();
    *done_args = vec![9103, 9100, 30, 31];
    let base = vec![n(9103), n(9100), b(30), n(31)];
    let args = vec![9103, 9100, 30, 31];
    let fail = vec![9103, 9100];
    blocks.push(Block {
        id: "defer_work".into(),
        params: limit,
        instructions: vec![
            i(1, literal(DEFERRED)),
            i(2, Op::PackByte(200)),
            i(3, Op::ConstU32(u32::MAX)),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Write,
            args: vec![1, 2, 3],
            next: "saved_candidate".into(),
            next_args: save,
        },
    });
    let mut saved = base.clone();
    saved.extend([n(32), b(33)]);
    blocks.push(Block {
        id: "saved_candidate".into(),
        params: saved,
        instructions: vec![
            i(1, literal("code")),
            i(2, Op::JsonFieldString(33, 1)),
            i(3, literal("Ok")),
            i(4, Op::EqBytes(2, 3)),
        ],
        terminator: branch(
            4,
            "increment",
            vec![9103, 9100, 30, 31, 32],
            "failure",
            fail.clone(),
        ),
    });
    blocks.push(Block {
        id: "recall".into(),
        params: base.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 1,
            body: "read_saved".into(),
            body_args: args.clone(),
            done: "failure".into(),
            done_args: fail.clone(),
        },
    });
    blocks.push(Block {
        id: "read_saved".into(),
        params: base.clone(),
        instructions: vec![i(1, literal(DEFERRED))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "check_saved".into(),
            next_args: args,
        },
    });
    let mut checked = base;
    checked.push(b(33));
    blocks.push(Block {
        id: "check_saved".into(),
        params: checked,
        instructions: vec![
            i(1, Op::Len(33)),
            i(2, Op::ConstU32(2)),
            i(3, Op::EqU32(1, 2)),
        ],
        terminator: branch(3, "restore", vec![9103, 9100, 30, 31, 33], "failure", fail),
    });
    blocks.push(Block {
        id: "restore".into(),
        params: vec![n(9103), n(9100), b(30), n(31), b(33)],
        instructions: vec![i(1, Op::ConstU32(1)), i(2, Op::ByteAt(33, 1))],
        terminator: jump("read_job", vec![9103, 9100, 30, 31, 2]),
    });
    link(&mut pack);
    pack
}

#[test]
fn revisit_probe() {
    trial_budget(
        &revisit(false),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Baseline),
    );
}

#[test]
fn revisit_pair() {
    std::thread::scope(|scope| {
        for later in [false, true] {
            for amount in [12045, 12746] {
                scope.spawn(move || {
                    trial_budget(
                        &revisit(later),
                        Group::C,
                        Stage::Prefix,
                        None,
                        false,
                        Some(Pressure::Revisit { later, amount }),
                    );
                });
            }
        }
    });
}

// Carry a phase only between assembling a request and rejecting its ACK.
// 0 scans normally, 1 tries the successor, 2 revisits the saved candidate.
fn window(later: bool) -> Bundle {
    let mut pack = revisit(later);
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let carries = |id: &str| {
        id.starts_with("s188_")
            || id.starts_with("eval_")
            || matches!(
                id,
                "read_job"
                    | "build_eval"
                    | "ack_wait1"
                    | "ack_wait2"
                    | "ack_wait3"
                    | "ack_recv"
                    | "ack_decode"
            )
    };
    for block in blocks.iter_mut() {
        let id = block.id.as_str();
        if id == "increment" {
            block.instructions.extend([
                i(135, Op::ConstU32(128)),
                i(136, Op::Div(134, 135)),
                i(137, Op::ConstU32(0)),
                i(138, Op::EqU32(136, 137)),
            ]);
            let Terminator::Jump { args, .. } = &block.terminator else {
                unreachable!()
            };
            block.terminator = branch(138, "scan", args.clone(), "failure", vec![9103, 9100]);
        } else if id == "scan_allowed" {
            block.instructions.push(i(9500, Op::ConstU32(0)));
            let Terminator::RepeatBounded {
                body_args,
                done,
                done_args,
                ..
            } = &mut block.terminator
            else {
                unreachable!()
            };
            body_args.insert(0, 9500);
            *done = "failure".into();
            *done_args = vec![9103, 9100];
        } else if id == "saved_candidate" {
            let Terminator::Branch { if_true, .. } = &mut block.terminator else {
                unreachable!()
            };
            *if_true = "look".into();
        } else if id == "restore" {
            block.instructions.push(i(9500, Op::ConstU32(2)));
            let Terminator::Jump { args, .. } = &mut block.terminator else {
                unreachable!()
            };
            args.insert(0, 9500);
        } else if carries(id) {
            block.params.insert(0, n(9500));
            let pass = |target: &str, args: &mut Vec<u32>| {
                if carries(target) {
                    args.insert(0, 9500)
                }
            };
            match &mut block.terminator {
                Terminator::Jump { target, args } => pass(target, args),
                Terminator::Yield {
                    next, next_args, ..
                } => pass(next, next_args),
                Terminator::Branch {
                    if_true,
                    true_args,
                    if_false,
                    false_args,
                    ..
                } => {
                    pass(if_true, true_args);
                    pass(if_false, false_args);
                    if id == "ack_decode" {
                        *if_false = "miss".into();
                        false_args.insert(0, 9500);
                    }
                }
                Terminator::RepeatBounded {
                    body, body_args, ..
                }
                | Terminator::RepeatScoped {
                    body, body_args, ..
                } => pass(body, body_args),
                _ => unreachable!(),
            }
        }
    }
    let cursor = vec![n(9103), n(9100), b(30), n(31), n(32)];
    let common = vec![9103, 9100, 30, 31];
    blocks.push(Block {
        id: "look".into(),
        params: cursor.clone(),
        instructions: vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::Add(32, 1)),
            i(3, Op::ConstU32(127)),
            i(4, Op::EqU32(32, 3)),
        ],
        terminator: branch(
            4,
            "recall",
            common.clone(),
            "read_job",
            vec![1, 9103, 9100, 30, 31, 2],
        ),
    });
    let mut phase = cursor.clone();
    phase.insert(0, n(9500));
    blocks.push(Block {
        id: "miss".into(),
        params: phase,
        instructions: vec![i(1, Op::ConstU32(0)), i(2, Op::EqU32(9500, 1))],
        terminator: branch(
            2,
            "increment",
            vec![9103, 9100, 30, 31, 32],
            "after_miss",
            vec![9103, 9100, 30, 31, 32, 9500],
        ),
    });
    let mut after = cursor;
    after.push(n(9500));
    blocks.push(Block {
        id: "after_miss".into(),
        params: after,
        instructions: vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::EqU32(9500, 1)),
            i(3, Op::Add(32, 1)),
        ],
        terminator: branch(
            2,
            "recall",
            common,
            "increment",
            vec![9103, 9100, 30, 31, 3],
        ),
    });
    link(&mut pack);
    pack
}

#[test]
fn window_probe() {
    trial_budget(
        &window(false),
        Group::C,
        Stage::Prefix,
        None,
        false,
        Some(Pressure::Baseline),
    );
}

#[test]
fn window_pair() {
    std::thread::scope(|scope| {
        for later in [false, true] {
            for amount in [11613, 12322, 13031] {
                scope.spawn(move || {
                    trial_budget(
                        &window(later),
                        Group::C,
                        Stage::Prefix,
                        None,
                        false,
                        Some(Pressure::Revisit { later, amount }),
                    );
                });
            }
        }
    });
}

// Synthetic entry points leave loop counters empty so the cursor guard
// must work independently of the ordinary scan budget.
#[test]
fn window_end() {
    use ocee_organism_vm::{Continuation, SliceResult};
    let pack = window(true);
    let program = &pack.programs[1];
    let step = |block: &str, phase, cursor| {
        let mut vm = Continuation::start(program, vec![]).unwrap();
        vm.block = block.into();
        vm.registers = [
            (9103, Value::U32(0)),
            (9100, Value::U32(17)),
            (30, Value::Bytes(vec![])),
            (31, Value::U32(85)),
            (32, Value::U32(cursor)),
            (9500, Value::U32(phase)),
        ]
        .into_iter()
        .collect();
        match vm.resume(program, None, 1000).unwrap() {
            SliceResult::Returned {
                output: Value::U32(0),
                ..
            } => None,
            SliceResult::Yielded {
                call: WorldCall::ReadBinary | WorldCall::Read,
                ..
            } => {
                let next = vm.awaiting.unwrap();
                let cursor = if next.next == "check_saved" {
                    None
                } else {
                    Some(next.forwarded.last().unwrap().clone())
                };
                Some((next.next, cursor))
            }
            result => panic!("{block} phase={phase} cursor={cursor}: {result:?}"),
        }
    };
    let recall = Some(("check_saved".into(), None));
    assert_eq!(
        step("look", 0, 126),
        Some(("build_eval".into(), Some(Value::U32(127))))
    );
    assert_eq!(step("look", 0, 127), recall);
    assert_eq!(step("miss", 1, 127), recall);
    assert_eq!(step("miss", 0, 127), None);
    assert_eq!(
        step("miss", 2, 125),
        Some(("scan_check".into(), Some(Value::U32(127))))
    );
    for cursor in [126, 127] {
        assert_eq!(step("miss", 2, cursor), None);
    }
}

#[test]
fn consecutive_pressure() {
    std::thread::scope(|scope| {
        for count in 1..=3 {
            scope.spawn(move || {
                trial_budget(
                    &retry_eval(),
                    Group::C,
                    Stage::Prefix,
                    None,
                    false,
                    Some(Pressure::Burst(count)),
                );
            });
        }
    });
}

#[test]
fn consecutive_queries() {
    std::thread::scope(|scope| {
        for (count, cap) in [(2, 2), (3, 2), (3, 3)] {
            scope.spawn(move || {
                let mut pack = retry_query();
                let guard = pack.programs[1].functions[0]
                    .blocks
                    .iter_mut()
                    .find(|b| b.id == "query_limit")
                    .unwrap();
                let Terminator::RepeatBounded { limit, .. } = &mut guard.terminator else {
                    unreachable!()
                };
                *limit = cap as u32;
                link(&mut pack);
                trial_budget(
                    &pack,
                    Group::C,
                    Stage::Prefix,
                    None,
                    false,
                    Some(Pressure::QueryBurst {
                        count,
                        cap,
                        resume: false,
                    }),
                );
            });
        }
    });
}

// Keep the original wire ACK in the continuation. A single reserve send
// requires an exact match with the organism's own persisted receipt.
fn resume_query(cap: u32) -> Bundle {
    let mut pack = carry_reply(true);
    guard_io(&mut pack, "s188_end", "ack_wait1", "eval");
    guard_io(&mut pack, "s377_end", "result_wait1", "query");
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let guard = blocks.iter_mut().find(|x| x.id == "query_limit").unwrap();
    let params = guard.params.clone();
    let args: Vec<_> = params.iter().map(|p| p.id).collect();
    let Terminator::RepeatBounded {
        limit,
        done,
        done_args,
        ..
    } = &mut guard.terminator
    else {
        unreachable!()
    };
    *limit = cap;
    *done = "reserve".into();
    *done_args = args.clone();
    let fail = vec![9103, 9100];
    blocks.push(Block {
        id: "reserve".into(),
        params: params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 1,
            body: "read_ack".into(),
            body_args: args.clone(),
            done: "failure".into(),
            done_args: fail.clone(),
        },
    });
    blocks.push(Block {
        id: "read_ack".into(),
        params: params.clone(),
        instructions: vec![i(1, literal(P1_ACK))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "match_ack".into(),
            next_args: args.clone(),
        },
    });
    let mut checked = params;
    checked.push(b(9601));
    blocks.push(Block {
        id: "match_ack".into(),
        params: checked,
        instructions: vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::PackByte(1)),
            i(3, Op::Concat(2, 9600)),
            i(4, Op::EqBytes(3, 9601)),
        ],
        terminator: branch(4, "query_retry", args, "failure", fail),
    });
    link(&mut pack);
    pack
}

#[test]
fn receipt_recovery() {
    std::thread::scope(|scope| {
        for (count, cap) in [(3, 2), (3, 3), (4, 2)] {
            scope.spawn(move || {
                trial_budget(
                    &resume_query(cap as u32),
                    Group::C,
                    Stage::Prefix,
                    None,
                    false,
                    Some(Pressure::QueryBurst {
                        count,
                        cap,
                        resume: true,
                    }),
                );
            });
        }
    });
}

#[path = "cold.rs"]
mod cold;

#[path = "turnover.rs"]
mod turnover;
