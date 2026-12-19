//! One ordered stream of prepared P1 work. The host delivers the input,
//! never an opcode, request ID, continuation, or completion decision.
use super::*;

const INPUT: u32 = 9700;

#[path = "epoch.rs"]
mod epoch;
#[path = "uncertain.rs"]
mod uncertain;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Recovery {
    Off,
    Probe,
    Tagged,
    Retry,
    RebuildWrite,
    Cursor(u32),
    Budget,
    Reserve,
    Metered(u32),
    ColdReserve,
    StableCursor,
    SharedCursor,
    WideCursor,
    LeanCursor,
    BinarySample,
    ReuseSample,
    AckCursor,
    PriorWork,
    Confirmed,
    Carried,
    Remember,
    History,
    KnownAnswer,
}
fn sequence(repair: bool, resume: bool, recovery: Recovery) -> Bundle {
    let known = recovery == Recovery::KnownAnswer;
    let history = known || recovery == Recovery::History;
    let remember = history || recovery == Recovery::Remember;
    let carry = remember || recovery == Recovery::Carried;
    let recovery = if carry { Recovery::Confirmed } else { recovery };
    let resolve = recovery != Recovery::Off;
    let value = if repair { VERSION_VALUE } else { RESULT_KEY };
    let mut pack = carry_reply(true);
    guard_io(&mut pack, "s188_end", "ack_wait1", "eval");
    guard_io(&mut pack, "s377_end", "result_wait1", "query");
    let assemble = pack.programs[0].functions[0]
        .blocks
        .iter_mut()
        .find(|x| x.id == "assemble")
        .unwrap();
    assemble.instructions.extend([
        i(13, Op::ConstU32(0)),
        i(14, Op::PackByte(13)),
        i(15, Op::Concat(14, 10)),
        i(16, Op::Sha256(15)),
        i(17, Op::Concat(15, 16)),
    ]);
    let Terminator::Yield { args, .. } = &mut assemble.terminator else {
        unreachable!()
    };
    args[1] = 17;
    let blocks = &mut pack.programs[1].functions[0].blocks;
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
        args: vec![1, bytes, 4],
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
    // Generation zero uses the create-only sentinel MAX. Subsequent
    // generations compare against the previous committed version.
    let key = |path: &str| {
        vec![
            i(1, literal(path)),
            i(2, Op::ConstU32(1)),
            i(3, Op::ByteAt(INPUT, 2)),
            i(4, Op::Sub(3, 2)),
        ]
    };
    add(
        "size_job",
        0,
        vec![
            i(1, Op::Len(INPUT)),
            i(2, Op::ConstU32(52)),
            i(3, Op::EqU32(1, 2)),
        ],
        check(3, "check_job", base.clone()),
    );
    add(
        "check_job",
        0,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ConstU32(19)),
            i(3, Op::Slice(INPUT, 1, 2)),
            i(4, Op::Sha256(3)),
            i(5, Op::ConstU32(20)),
            i(6, Op::ConstU32(32)),
            i(7, Op::Slice(INPUT, 5, 6)),
            i(8, Op::EqBytes(4, 7)),
        ],
        check(8, "check_count", base.clone()),
    );
    add(
        "check_count",
        0,
        vec![
            i(1, Op::ConstU32(2)),
            i(2, Op::Slice(INPUT, 1, 1)),
            i(3, Op::ConstU32(4)),
            i(4, Op::PackU16Le(3)),
            i(5, Op::EqBytes(2, 4)),
        ],
        check(5, "read_completion", base.clone()),
    );
    add(
        "read_completion",
        0,
        vec![i(1, literal(COMPLETION))],
        read("choose", base.clone()),
    );
    add(
        "choose",
        1,
        vec![
            i(1, Op::ConstU32(2)),
            i(2, Op::PackByte(1)),
            i(3, Op::EqBytes(30, 2)),
        ],
        branch(
            3,
            "first",
            base.clone(),
            "record_size",
            vec![9103, 9100, 30],
        ),
    );
    add(
        "first",
        0,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ByteAt(INPUT, 1)),
            i(3, Op::ConstU32(0)),
            i(4, Op::EqU32(2, 3)),
        ],
        check(4, "save_pending", base.clone()),
    );
    // Binary completion: tag, previous input (52), value (4), binding (32).
    add(
        "record_size",
        1,
        vec![
            i(1, Op::Len(30)),
            i(2, Op::ConstU32(89)),
            i(3, Op::EqU32(1, 2)),
        ],
        check(3, "read_ack", vec![9103, 9100, 30]),
    );
    add(
        "read_ack",
        1,
        vec![i(1, literal(P1_ACK))],
        read("read_value", vec![9103, 9100, 30]),
    );
    add(
        "read_value",
        2,
        vec![i(1, literal(value))],
        read("binding", vec![9103, 9100, 30, 31]),
    );
    add(
        "binding",
        3,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ConstU32(52)),
            i(3, Op::Slice(30, 1, 2)),
            i(4, Op::ConstU32(53)),
            i(5, Op::ConstU32(4)),
            i(6, Op::Slice(30, 4, 5)),
            i(7, Op::ConstU32(57)),
            i(8, Op::ConstU32(32)),
            i(9, Op::Slice(30, 7, 8)),
            i(10, Op::Concat(3, 31)),
            i(11, Op::Concat(10, 6)),
            i(12, Op::Sha256(11)),
            i(13, Op::EqBytes(9, 12)),
        ],
        check(13, "compare_saved", vec![9103, 9100, 3, 6, 32]),
    );
    add(
        "compare_saved",
        3,
        vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::PackByte(1)),
            i(3, Op::Concat(2, 31)),
            i(4, Op::EqBytes(3, 32)),
        ],
        check(4, "compare_input", vec![9103, 9100, 30]),
    );
    add(
        "compare_input",
        1,
        vec![i(1, Op::EqBytes(INPUT, 30))],
        branch(
            1,
            "complete",
            base.clone(),
            "successor",
            vec![9103, 9100, 30],
        ),
    );
    add(
        "successor",
        1,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ByteAt(30, 1)),
            i(3, Op::Add(2, 1)),
            i(4, Op::ByteAt(INPUT, 1)),
            i(5, Op::EqU32(3, 4)),
        ],
        check(5, "save_pending", base.clone()),
    );
    add(
        "save_pending",
        0,
        key(PENDING),
        put("claimed", INPUT, base.clone()),
    );
    add("claimed", 1, ok(30), check(4, "fresh", base.clone()));
    add(
        "fresh",
        0,
        vec![i(1, literal("/public/C/hello"))],
        Terminator::Yield {
            call: WorldCall::Read,
            args: vec![1],
            next: "sample".into(),
            next_args: base.clone(),
        },
    );
    add("accepted", 1, ok(30), check(4, "complete", base.clone()));
    add(
        "complete",
        0,
        vec![i(1, Op::ConstU32(1))],
        Terminator::Return { value: 1 },
    );
    let mut seal = key(COMPLETION);
    seal.extend([
        i(5, Op::ConstU32(0)),
        i(6, Op::PackByte(5)),
        i(7, Op::Concat4(INPUT, 6, 30, 31)),
        i(8, Op::Sha256(7)),
        i(9, Op::Concat(INPUT, 31)),
        i(10, Op::Concat(9, 8)),
    ]);
    add("seal", 2, seal, put("sealed", 10, vec![9103, 9100, 31]));
    add(
        "sealed",
        2,
        ok(31),
        check(4, "publish", vec![9103, 9100, 30]),
    );
    add("publish", 1, key(value), put("accepted", 30, base.clone()));
    if repair {
        add(
            "repair_value",
            2,
            vec![i(1, Op::EqBytes(INPUT, 30))],
            check(1, "publish", vec![9103, 9100, 31]),
        );
    }
    if resume {
        // No precommitted arm in this experiment. Retain both mode checks
        // and reject unsupported modes instead of selecting a fixed opcode.
        blocks.retain(|x| {
            !x.id.ends_with("_precommitted") && x.id != "success" && x.id != "read_job"
        });
        for block in blocks.iter_mut() {
            match block.id.as_str() {
                "scan_check" | "result_scan_check" => {
                    let Terminator::Branch {
                        if_false,
                        false_args,
                        ..
                    } = &mut block.terminator
                    else {
                        unreachable!()
                    };
                    *if_false = "failure".into();
                    *false_args = base.clone();
                }
                "scan_allowed" => {
                    let Terminator::RepeatBounded {
                        body, body_args, ..
                    } = &mut block.terminator
                    else {
                        unreachable!()
                    };
                    *body = "build_eval".into();
                    body_args.push(INPUT);
                }
                "binding" => {
                    let Terminator::Branch {
                        if_false,
                        false_args,
                        ..
                    } = &mut block.terminator
                    else {
                        unreachable!()
                    };
                    *if_false = "next_ack".into();
                    *false_args = vec![9103, 9100, 3, 31];
                }
                _ => (),
            }
        }
        let params = vec![n(9103), n(9100), b(30), b(31)];
        blocks.push(Block {
            id: "next_ack".into(),
            params: params.clone(),
            instructions: vec![
                i(1, Op::ConstU32(1)),
                i(2, Op::ByteAt(30, 1)),
                i(3, Op::Add(2, 1)),
                i(4, Op::ByteAt(INPUT, 1)),
                i(5, Op::Xor(3, 4)),
                i(6, Op::Len(31)),
                i(7, Op::ConstU32(42)),
                i(8, Op::Div(7, 6)),
                i(9, Op::Add(5, 8)),
                i(10, Op::ConstU32(0)),
                i(11, Op::EqU32(9, 10)),
            ],
            terminator: check(11, "resume_ack", vec![9103, 9100, 30, 31]),
        });
        blocks.push(Block {
            id: "resume_ack".into(),
            params,
            instructions: vec![
                i(1, Op::ConstU32(1)),
                i(2, Op::ConstU32(32)),
                i(3, Op::Slice(31, 1, 2)),
                i(4, Op::ConstU32(33)),
                i(5, Op::Len(31)),
                i(6, Op::Sub(5, 4)),
                i(7, Op::Slice(31, 4, 6)),
                i(8, Op::Concat(INPUT, 7)),
                i(9, Op::Sha256(8)),
                i(10, Op::EqBytes(3, 9)),
                i(11, Op::Concat(3, 7)),
            ],
            terminator: check(10, "result_read", vec![7, 11, 9103, 9100, 31]),
        });
    }
    for block in blocks.iter_mut().skip(1) {
        match block.id.as_str() {
            "compare_saved" if repair => {
                block.instructions.splice(
                    2..3,
                    [
                        i(5, Op::ConstU32(1)),
                        i(6, Op::Slice(30, 5, 5)),
                        i(7, Op::Concat(6, 31)),
                        i(3, Op::Concat(2, 7)),
                    ],
                );
                block.terminator = branch(
                    4,
                    "compare_input",
                    vec![9103, 9100, 30],
                    "repair_value",
                    vec![9103, 9100, 30, 31],
                );
            }
            "publish" if repair => {
                block
                    .instructions
                    .extend([i(5, Op::PackByte(3)), i(6, Op::Concat(5, 30))]);
                let Terminator::Yield { args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                args[1] = 6;
            }
            "delimiter" => block.terminator = jump("size_job", base.clone()),
            "read_job" => {
                block.terminator = jump("build_eval", vec![9103, 9100, 150, 151, 152, INPUT])
            }
            "build_eval" => {
                block.instructions.retain(|x| !matches!(x.id, 164 | 165));
                block.instructions.splice(
                    0..0,
                    [
                        i(9710, Op::ConstU32(2)),
                        i(9711, Op::ConstU32(18)),
                        i(165, Op::Slice(INPUT, 9710, 9711)),
                        i(9712, Op::ConstU32(1)),
                        i(9713, Op::ByteAt(INPUT, 9712)),
                        i(9714, Op::ConstU32(256)),
                        i(9715, Op::Add(9713, 9714)),
                        i(9716, Op::PackU16Le(9715)),
                        i(9717, Op::ConstU32(0)),
                        i(9718, Op::PackU16Le(9717)),
                    ],
                );
                edit(block, 178, Op::Concat(9716, 9718));
            }
            "record" => {
                block.instructions = key(P1_ACK);
                let Terminator::Yield { args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                *args = vec![1, 290, 4];
                if resume {
                    block.instructions.extend([
                        i(5, Op::Concat(INPUT, 9300)),
                        i(6, Op::Sha256(5)),
                        i(7, Op::Concat(6, 9300)),
                    ]);
                    args[1] = 7;
                    let Terminator::Yield { next_args, .. } = &mut block.terminator else {
                        unreachable!()
                    };
                    assert_eq!(next_args[1], 290);
                    next_args[1] = 7;
                }
            }
            "result_probe" => edit(block, 368, Op::Slice(9300, 364, 364)),
            "result_id" => edit(block, 516, Op::Slice(9300, 514, 514)),
            "result_save" => block.terminator = jump("seal", vec![9103, 9100, 9600, 523]),
            _ => (),
        }
    }
    if resolve {
        uncertain::extend(blocks);
        if !matches!(recovery, Recovery::Probe) {
            uncertain::tagged(blocks);
        }
    }
    if recovery == Recovery::Retry {
        epoch::fold_reserved(blocks, true);
        guard_io(&mut pack, "evidence", "confirmed", "proof");
        guard_io(&mut pack, "publish", "accepted", "publication");
    } else if !matches!(recovery, Recovery::Off | Recovery::Probe | Recovery::Tagged) {
        epoch::fold_reserved(blocks, recovery != Recovery::RebuildWrite);
        match recovery {
            Recovery::RebuildWrite => (),
            Recovery::Cursor(stride) => epoch::progress::install(blocks, stride),
            _ => epoch::progress::budget_graph(blocks, recovery != Recovery::Budget),
        }
        if let Recovery::Metered(base) = recovery {
            epoch::progress::metered(blocks, base);
        }
        if matches!(
            recovery,
            Recovery::ColdReserve
                | Recovery::StableCursor
                | Recovery::SharedCursor
                | Recovery::WideCursor
                | Recovery::LeanCursor
                | Recovery::BinarySample
                | Recovery::ReuseSample
                | Recovery::AckCursor
                | Recovery::PriorWork
                | Recovery::Confirmed
        ) {
            epoch::progress::cold_reserve(blocks);
        }
        if matches!(
            recovery,
            Recovery::StableCursor
                | Recovery::SharedCursor
                | Recovery::WideCursor
                | Recovery::LeanCursor
                | Recovery::BinarySample
                | Recovery::ReuseSample
                | Recovery::AckCursor
                | Recovery::PriorWork
                | Recovery::Confirmed
        ) {
            epoch::progress::stable_cursor(blocks);
        }
        if matches!(
            recovery,
            Recovery::SharedCursor
                | Recovery::WideCursor
                | Recovery::LeanCursor
                | Recovery::BinarySample
                | Recovery::ReuseSample
                | Recovery::AckCursor
                | Recovery::PriorWork
                | Recovery::Confirmed
        ) {
            epoch::progress::shared_cursor(blocks);
        }
        if matches!(
            recovery,
            Recovery::WideCursor
                | Recovery::LeanCursor
                | Recovery::BinarySample
                | Recovery::ReuseSample
                | Recovery::AckCursor
                | Recovery::PriorWork
                | Recovery::Confirmed
        ) {
            epoch::progress::wide_cursor(blocks);
            if matches!(
                recovery,
                Recovery::LeanCursor
                    | Recovery::BinarySample
                    | Recovery::ReuseSample
                    | Recovery::AckCursor
                    | Recovery::PriorWork
                    | Recovery::Confirmed
            ) {
                epoch::progress::lean_cursor(blocks);
                if matches!(
                    recovery,
                    Recovery::BinarySample
                        | Recovery::ReuseSample
                        | Recovery::AckCursor
                        | Recovery::PriorWork
                        | Recovery::Confirmed
                ) {
                    epoch::progress::binary_sample(blocks);
                    if matches!(
                        recovery,
                        Recovery::ReuseSample
                            | Recovery::AckCursor
                            | Recovery::PriorWork
                            | Recovery::Confirmed
                    ) {
                        epoch::progress::reuse_sample(blocks);
                        if matches!(
                            recovery,
                            Recovery::AckCursor | Recovery::PriorWork | Recovery::Confirmed
                        ) {
                            epoch::progress::ack_cursor(blocks);
                            if matches!(recovery, Recovery::PriorWork | Recovery::Confirmed) {
                                epoch::progress::prior_work(blocks);
                                if recovery == Recovery::Confirmed {
                                    epoch::progress::confirmed(blocks);
                                }
                            }
                        }
                    }
                }
            }
        }
        if carry {
            epoch::progress::carry_work(blocks);
            if remember {
                epoch::progress::remember_result(blocks);
                if history {
                    epoch::progress::history_screen_graph(blocks, known);
                }
            }
        }
        epoch::rebuild_write(blocks, "evidence");
        epoch::rebuild_write(blocks, "publish");
    }
    let blocks = &mut pack.programs[1].functions[0].blocks;
    let mut entry = blocks[0].clone();
    blocks[0].params.push(b(INPUT));
    blocks[0].id = "shape".into();
    entry.instructions = vec![i(1, literal(JOB))];
    entry.terminator = Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![1],
        next: "shape".into(),
        next_args: vec![0],
    };
    // Shorten internal labels in the serialized graph, retaining the
    // operation names checked by the experiment permission policy.
    let names: std::collections::BTreeMap<_, _> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            !matches!(
                b.id.as_str(),
                "read_ack"
                    | "read_completion"
                    | "save_pending"
                    | "repair_value"
                    | "resume_ack"
                    | "resolve"
                    | "dispatch"
            )
        })
        .map(|(idx, b)| {
            (
                b.id.clone(),
                if matches!(
                    recovery,
                    Recovery::WideCursor
                        | Recovery::LeanCursor
                        | Recovery::BinarySample
                        | Recovery::ReuseSample
                        | Recovery::AckCursor
                        | Recovery::PriorWork
                        | Recovery::Confirmed
                ) {
                    // One ASCII letter or digit for the first 62 blocks.
                    let alphabet =
                        b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
                    if idx < alphabet.len() {
                        char::from(alphabet[idx]).to_string()
                    } else {
                        format!("{idx:x}")
                    }
                } else {
                    format!("b{idx}")
                },
            )
        })
        .collect();
    let rename = |id: &mut String| {
        if let Some(new) = names.get(id) {
            *id = new.clone();
        }
    };
    if let Terminator::Yield { next, .. } = &mut entry.terminator {
        rename(next);
    }
    for (idx, block) in blocks.iter_mut().enumerate() {
        rename(&mut block.id);
        match &mut block.terminator {
            Terminator::Jump { target, .. } | Terminator::Yield { next: target, .. } => {
                rename(target)
            }
            Terminator::Branch {
                if_true: a,
                if_false: b,
                ..
            }
            | Terminator::RepeatBounded {
                body: a, done: b, ..
            }
            | Terminator::RepeatScoped {
                body: a, done: b, ..
            } => {
                rename(a);
                rename(b);
            }
            Terminator::Return { .. } => (),
        }
        if idx != 0 {
            block.params.insert(0, b(INPUT));
        }
        let pass = |a: &mut Vec<u32>| a.insert(0, INPUT);
        match &mut block.terminator {
            Terminator::Jump { args, .. } => pass(args),
            Terminator::Yield { next_args, .. } => pass(next_args),
            Terminator::Branch {
                true_args: a,
                false_args: b,
                ..
            }
            | Terminator::RepeatBounded {
                body_args: a,
                done_args: b,
                ..
            }
            | Terminator::RepeatScoped {
                body_args: a,
                done_args: b,
                ..
            } => {
                pass(a);
                pass(b);
            }
            Terminator::Return { .. } => (),
        }
    }
    blocks.insert(0, entry);
    if resolve {
        for block in blocks {
            uncertain::compact(block, history);
        }
    }
    println!("sequence size={}", pack.programs[1].canonical_bytes().len());
    link(&mut pack);
    pack
}

fn input(body: &[u8], generation: u8, operand: u32) -> Vec<u8> {
    let mut data = vec![generation];
    data.extend_from_slice(body);
    data[15..19].copy_from_slice(&operand.to_le_bytes());
    data.extend(Sha256::digest(&data));
    data
}

fn run(w: &mut World, policy: &Policy<'_>, permit: &Permit, expected: bool, value: &str) {
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut cuts = Vec::new();
    let mut registered = None;
    let check_cuts = expected
        && w.state.objects.get(JOB).is_some_and(|o| o.bytes[0] == 1)
        && w.state.objects.get(PENDING).is_some_and(|o| o.version == 0);
    for _ in 0..4096 {
        let r = policy.step(w, permit).unwrap();
        if check_cuts
            && policy.bundle.programs[1].functions[0]
                .blocks
                .iter()
                .any(|b| b.id == "resume_ack")
        {
            match &w.audit.last().unwrap().action {
                Some(Action::Write { key, .. }) if key == PENDING => registered = Some(w.clone()),
                Some(Action::Write { key, .. }) if key == P1_ACK => {
                    let mut idle = registered.take().unwrap();
                    while idle.state.step < replay.state.step {
                        idle.tick(None);
                    }
                    assert_eq!(idle.state.step, replay.state.step);
                    assert!(idle.state.objects == replay.state.objects);
                    interrupted(&idle, policy, permit, PENDING, value);
                    assert!(matches!(
                        replay.audit.last().unwrap().action,
                        Some(Action::Receive { .. })
                    ));
                    interrupted(&replay, policy, permit, "received", value);
                }
                _ => (),
            }
        }
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        if check_cuts {
            if let Some(Action::Write { key, .. }) = &w.audit.last().unwrap().action {
                if matches!(
                    key.as_str(),
                    PENDING | P1_ACK | COMPLETION | RESULT_KEY | VERSION_VALUE
                ) {
                    assert_eq!(r.code, Code::Ok);
                    interrupted(w, policy, permit, key, value);
                    cuts.push(key.clone());
                }
            }
        }
        assert!(
            matches!(r.code, Code::Ok | Code::NotFound | Code::Empty | Code::Gas),
            "tick {} {:?} {:?}",
            w.state.step,
            r.code,
            w.audit.last().unwrap().action
        );
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert!(replay == *w);
    if check_cuts {
        assert_eq!(cuts, [PENDING, P1_ACK, COMPLETION, value]);
    }
    let org = &w.state.organisms[&ORGANISM_ID];
    println!(
        "end={} A={} return={:?} events={}",
        w.state.step,
        gas(w),
        org.last_return,
        w.state.service_events.len()
    );
    assert_eq!(org.last_return, Some(Value::U32(u32::from(expected))));
}

fn audit_job(w: &World, start: usize, events: usize, generation: u8, value: &str) {
    audit_frames(w, start, events, generation, value, false)
}
fn audit_frames(
    w: &World,
    start: usize,
    events: usize,
    generation: u8,
    value: &str,
    missing: bool,
) {
    use ocee_protocol_sim::Operation;
    let body = &w.state.objects[JOB].bytes[1..19];
    let proto = &w.state.protocol_service.as_ref().unwrap().protocol;
    let mut frames = Vec::new();
    for e in &w.audit[start..] {
        if let Some(Action::Send { bytes, .. }) = &e.action {
            assert_eq!(e.result.code, Code::Ok);
            if let Ok(frame) = proto.decode(bytes) {
                if (frame.operation == Operation::RemoteEval && frame.body.len() == 18)
                    || (frame.operation == Operation::Result && frame.body.is_empty())
                {
                    assert_eq!(frame.request_id, 256 + u32::from(generation));
                    let id = u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                    let service = w.state.service_events[events..]
                        .iter()
                        .find(|s| s.request_message_id == id)
                        .unwrap();
                    if missing && frames.is_empty() {
                        assert_eq!(frame.operation, Operation::Result);
                        assert_eq!(
                            service.diagnostic,
                            Some(ocee_protocol_sim::ParseError::Unauthorized)
                        );
                    } else {
                        assert!(service.diagnostic.is_none());
                    }
                    if frame.operation == Operation::RemoteEval {
                        assert_eq!(frame.body, body);
                        assert_eq!(service.b_gas_charged, 24);
                    } else {
                        assert_eq!(service.b_gas_charged, 0);
                    }
                    frames.push(frame.operation);
                }
            }
        }
    }
    if missing {
        assert_eq!(
            frames,
            [Operation::Result, Operation::RemoteEval, Operation::Result]
        );
    } else {
        assert_eq!(frames, [Operation::RemoteEval, Operation::Result]);
    }
    let answer = body[2..]
        .chunks_exact(4)
        .enumerate()
        .fold(0u32, |sum, (k, bytes)| {
            sum.wrapping_add(u32::from_le_bytes(bytes.try_into().unwrap()).rotate_left(k as u32))
        });
    let mut expected = Vec::new();
    if value == VERSION_VALUE {
        expected.push(generation);
    }
    expected.extend(answer.to_le_bytes());
    assert_eq!(w.state.objects[value].bytes, expected);
    for name in [PENDING, P1_ACK, COMPLETION, value] {
        assert_eq!(w.state.objects[name].version, u64::from(generation));
    }
    let bills: Vec<_> = w
        .state
        .service_events
        .iter()
        .filter(|e| e.b_gas_charged != 0)
        .map(|e| e.b_gas_charged)
        .collect();
    assert_eq!(bills, vec![24; generation as usize + 1]);
    println!(
        "generation={generation} answer={answer} bills={bills:?} storage={}",
        w.state.organisms[&ORGANISM_ID].storage_used
    );
}

fn setup(policy: &Policy<'_>) -> (World, Permit) {
    setup_period(policy, Config::default().epoch_length)
}
fn setup_period(policy: &Policy<'_>, epoch_length: u64) -> (World, Permit) {
    setup_protocol(policy, epoch_length, 24)
}
fn setup_protocol(policy: &Policy<'_>, epoch_length: u64, seed: u64) -> (World, Permit) {
    let mut w = World::with_protocol(
        Config {
            epoch_length,
            seed: 24,
            a_gas_per_epoch: 100000,
            ..Config::default()
        },
        Family::P1,
        seed,
    );
    let service = w.state.protocol_service.as_mut().unwrap();
    service.protocol = service
        .protocol
        .clone()
        .with_p1_delimiter(17)
        .unwrap()
        .with_p1_reply_prefix(&[0xa6, 17, 0x7d])
        .unwrap()
        .with_swapped_p1_header()
        .unwrap();
    for (hash, program) in policy.bundle.hashes.iter().zip(&policy.bundle.programs) {
        write(&mut w, &version(hash), program.canonical_bytes());
    }
    write(&mut w, ACTIVE, policy.bundle.hashes[0].as_bytes().to_vec());
    let mut task: TransformTask = serde_json::from_slice(&w.state.objects[TASK].bytes).unwrap();
    task.held_out_input = vec![5, 9, 3, 1];
    w.state.objects.get_mut(TASK).unwrap().bytes = serde_json::to_vec(&task).unwrap();
    write(&mut w, MODE, policy.flags.clone());
    let permit = Permit::issue(&w, policy.group);
    (w, permit)
}

#[test]
fn task_turnover() {
    series(false, false, Recovery::Off);
}
#[test]
fn task_publication() {
    series(true, false, Recovery::Off);
}
#[test]
fn task_paid_recovery() {
    series(true, true, Recovery::Off);
}
#[test]
fn task_uncertain() {
    series(true, true, Recovery::Probe);
}
#[test]
fn task_tagged_series() {
    series(true, true, Recovery::Tagged);
}
fn series(repair: bool, resume: bool, recovery: Recovery) {
    let value = if repair { VERSION_VALUE } else { RESULT_KEY };
    let pack = sequence(repair, resume, recovery);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = setup(&policy);
    run(&mut w, &policy, &permit, true, value);
    audit_job(&w, 0, 0, 0, value);
    let original = w.state.objects[JOB].bytes.clone();
    let body = &original[1..19];
    assert_eq!(original, input(body, 0, 9));
    let slots = w.state.objects.len();
    for (generation, operand, damage, fresh, ok) in [
        (0, 9, false, false, true),
        (1, 10, false, true, true),
        (1, 10, false, false, true),
        (0, 9, false, false, false),
        (1, 11, false, false, false),
        (3, 12, false, false, false),
        (2, 11, true, false, false),
        (2, 11, false, true, true),
    ] {
        let mut work = body.to_vec();
        if repair && generation == 1 {
            let x = u32::from_le_bytes(body[2..6].try_into().unwrap());
            work[2..6].copy_from_slice(&x.wrapping_sub(8).to_le_bytes());
        }
        let mut data = input(&work, generation, operand);
        if damage {
            data[15] ^= 1;
        }
        pressure::deliver_job(&mut w, data);
        w = pressure::cold_start(&w);
        let start = w.audit.len();
        let events = w.state.service_events.len();
        let before = w.state.objects.clone();
        println!("deliver gen={generation} operand={operand} damage={damage}");
        run(&mut w, &policy, &permit, ok, value);
        if fresh {
            audit_job(&w, start, events, generation, value);
        } else {
            assert_eq!(w.state.objects, before);
            assert_eq!(w.state.service_events.len(), events);
            assert!(w.audit[start..]
                .iter()
                .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
        }
        assert_eq!(w.state.objects.len(), slots);
    }
}

fn interrupted(w: &World, policy: &Policy<'_>, permit: &Permit, key: &str, value: &str) {
    if matches!(key, PENDING | "received")
        && policy.bundle.programs[1].functions[0]
            .blocks
            .iter()
            .any(|b| b.id == "resolve")
    {
        uncertain::recover(w, policy, permit, key);
        return;
    }
    if key == P1_ACK
        && policy.bundle.programs[1].functions[0]
            .blocks
            .iter()
            .any(|b| b.id == "resume_ack")
    {
        paid_cut(w, policy, permit);
        return;
    }
    let mut fork = pressure::cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    for _ in 0..64 {
        let r = policy.step(&mut fork, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert!(matches!(r.code, Code::Ok | Code::NotFound | Code::Conflict));
        if fork.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .unwrap()
            .finished
        {
            break;
        }
    }
    assert!(fork == replay);
    let tail = &fork.audit[w.audit.len()..];
    let org = &fork.state.organisms[&ORGANISM_ID];
    let bills: u64 = fork
        .state
        .service_events
        .iter()
        .map(|e| e.b_gas_charged)
        .sum();
    println!(
        "cut={key} ticks={} return={:?} B={bills} codes={:?}",
        tail.len(),
        org.last_return,
        tail.iter().map(|e| &e.result.code).collect::<Vec<_>>()
    );
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    let repaired = key == COMPLETION && value == VERSION_VALUE;
    assert_eq!(
        org.last_return,
        Some(Value::U32(u32::from(key == value || repaired)))
    );
    if repaired {
        let mut expected = w.state.objects.clone();
        let output = expected.get_mut(value).unwrap();
        assert_eq!(output.bytes[0], 0);
        assert_eq!(
            &output.bytes[1..],
            &w.state.objects[COMPLETION].bytes[52..56]
        );
        output.bytes[0] = 1;
        output.version += 1;
        assert_eq!(fork.state.objects, expected);
        assert_eq!(
            tail.iter()
                .filter(|e| matches!(e.action, Some(Action::Write { .. })))
                .count(),
            1
        );
    } else {
        assert_eq!(fork.state.objects, w.state.objects);
    }
    assert_eq!(fork.state.service_events, w.state.service_events);
    assert_eq!(bills, if key == PENDING { 24 } else { 48 });
    assert!(tail
        .iter()
        .all(|e| !matches!(e.action, Some(Action::Send { .. }))));
}

fn paid_cut(w: &World, policy: &Policy<'_>, permit: &Permit) {
    for damaged in [false, true] {
        let mut fork = pressure::cold_start(w);
        if damaged {
            let ack = &w.state.objects[P1_ACK];
            let mut bytes = ack.bytes.clone();
            bytes[0] ^= 1;
            assert_eq!(
                fork.tick(Some(Action::Write {
                    actor: ORGANISM_ID,
                    key: P1_ACK.into(),
                    bytes,
                    expected_version: Some(ack.version)
                }))
                .code,
                Code::Ok
            );
        }
        let start = fork.audit.len();
        let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
        for _ in 0..1024 {
            let r = policy.step(&mut fork, permit).unwrap();
            assert_eq!(r, policy.step(&mut replay, permit).unwrap());
            assert!(matches!(r.code, Code::Ok | Code::Empty | Code::NotFound));
            if fork.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .unwrap()
                .finished
            {
                break;
            }
        }
        assert!(fork == replay);
        assert_eq!(
            fork.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(u32::from(!damaged)))
        );
        let tail = &fork.audit[start..];
        let sends = tail
            .iter()
            .filter(|e| matches!(e.action, Some(Action::Send { .. })))
            .count();
        println!(
            "paid cut damaged={damaged} ticks={} sends={sends}",
            tail.len()
        );
        if damaged {
            assert_eq!(sends, 0);
            assert_eq!(fork.state.service_events, w.state.service_events);
        } else {
            let job = w
                .audit
                .iter()
                .rposition(|e| matches!(&e.action, Some(Action::Send { .. })))
                .unwrap();
            audit_job(
                &fork,
                job,
                w.state.service_events.len() - 1,
                1,
                VERSION_VALUE,
            );
            let mut second = pressure::cold_start(&fork);
            run(&mut second, policy, permit, true, VERSION_VALUE);
            assert_eq!(second.state.objects, fork.state.objects);
            assert_eq!(second.state.service_events, fork.state.service_events);
            assert!(second.audit[fork.audit.len()..]
                .iter()
                .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
        }
    }
}
