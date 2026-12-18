use super::*;

// Only register indices change. Preserve literal values, bounds and edge order.
pub(super) fn compact(block: &mut Block, share_constants: bool) {
    // Only the history variant shares identical u32 literals within a block.
    let mut aliases = Vec::new();
    if share_constants {
        let mut first = std::collections::BTreeMap::new();
        block.instructions.retain(|inst| {
            if let Op::ConstU32(value) = inst.op {
                let original = *first.entry(value).or_insert(inst.id);
                if original != inst.id {
                    aliases.push((inst.id, original));
                    return false;
                }
            }
            true
        });
    }
    let mut ids = std::collections::BTreeMap::new();
    for id in block
        .params
        .iter_mut()
        .map(|p| &mut p.id)
        .chain(block.instructions.iter_mut().map(|i| &mut i.id))
    {
        let new = ids.len() as u32;
        assert!(ids.insert(*id, new).is_none());
        *id = new;
    }
    for (duplicate, original) in aliases {
        ids.insert(duplicate, ids[&original]);
    }
    let reg = |v: &mut u32| *v = ids[&*v];
    use Op::*;
    for inst in &mut block.instructions {
        match &mut inst.op {
            ConstU32(_) | ConstBytes { .. } | ConstBool(_) => (),
            Len(a) | Sha256(a) | PackByte(a) | PackU16Le(a) | XorFold(a) | HexEncode(a)
            | PackU16Be(a) => reg(a),
            Add(a, b)
            | Sub(a, b)
            | Xor(a, b)
            | And(a, b)
            | Mod(a, b)
            | Div(a, b)
            | EqU32(a, b)
            | EqBytes(a, b)
            | ByteAt(a, b)
            | Concat(a, b)
            | JsonFieldBytes(a, b)
            | JsonFieldString(a, b)
            | JsonFieldU32(a, b)
            | JsonFieldJson(a, b)
            | JsonIndex(a, b) => {
                reg(a);
                reg(b);
            }
            Slice(a, b, c) | ReplaceByte(a, b, c) => {
                reg(a);
                reg(b);
                reg(c);
            }
            FindByteStrided(a, b, c, d, e) => {
                reg(a);
                reg(b);
                reg(c);
                reg(d);
                reg(e);
            }
            Concat4(a, b, c, d) => {
                reg(a);
                reg(b);
                reg(c);
                reg(d);
            }
            op => panic!("unmapped {op:?}"),
        }
    }
    let list = |args: &mut Vec<u32>| args.iter_mut().for_each(reg);
    match &mut block.terminator {
        Terminator::Jump { args, .. } => list(args),
        Terminator::Return { value } => reg(value),
        Terminator::Branch {
            condition,
            true_args,
            false_args,
            ..
        } => {
            reg(condition);
            list(true_args);
            list(false_args);
        }
        Terminator::RepeatBounded {
            body_args,
            done_args,
            ..
        } => {
            list(body_args);
            list(done_args);
        }
        Terminator::RepeatScoped {
            scope,
            body_args,
            done_args,
            ..
        } => {
            reg(scope);
            list(body_args);
            list(done_args);
        }
        Terminator::Yield {
            args, next_args, ..
        } => {
            list(args);
            list(next_args);
        }
    }
}

pub(super) fn extend(blocks: &mut Vec<Block>) {
    let base = vec![9103, 9100];
    let check = |cond, id: &str, args| branch(cond, id, args, "failure", base.clone());
    let claim = blocks.iter_mut().find(|x| x.id == "claimed").unwrap();
    claim.terminator = branch(4, "fresh", base.clone(), "resolve", vec![9103, 9100, 2]);
    let decode = blocks.iter_mut().find(|x| x.id == "result_decode").unwrap();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut decode.terminator
    else {
        unreachable!()
    };
    assert_eq!(if_false, "result_increment");
    let inc = false_args.clone();
    *if_false = "diagnostic".into();
    false_args.push(439);
    let params = decode.params.clone();
    let save = blocks.iter_mut().find(|x| x.id == "result_save").unwrap();
    save.instructions.extend([
        i(1, Op::Len(9600)),
        i(2, Op::ConstU32(0)),
        i(3, Op::EqU32(1, 2)),
    ]);
    save.terminator = branch(
        3,
        "evidence",
        vec![9103, 9100, 520, 523],
        "seal",
        vec![9103, 9100, 9600, 523],
    );
    blocks.push(Block {
        id: "diagnostic".into(),
        params,
        instructions: vec![
            i(1, literal("code")),
            i(2, Op::JsonFieldString(433, 1)),
            i(3, literal("Unauthorized")),
            i(5, Op::Concat(2, 9600)),
            i(4, Op::EqBytes(5, 3)),
        ],
        terminator: branch(4, "fresh", base.clone(), "result_increment", inc),
    });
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
    add(
        "resolve",
        1,
        vec![i(1, literal(PENDING))],
        Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "same".into(),
            next_args: vec![9103, 9100, 30],
        },
    );
    // Binary success tag is zero. Generation zero has no previous receipt:
    // 1/(generation+1) yields a deliberately nonmatching tag for that case.
    add(
        "same",
        2,
        vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::ByteAt(INPUT, 1)),
            i(3, Op::Add(2, 1)),
            i(4, Op::Div(1, 3)),
            i(5, Op::PackByte(4)),
            i(6, literal("Conflict")),
            i(7, Op::Concat(6, 5)),
            i(8, Op::Concat(7, INPUT)),
            i(9, Op::Concat(30, 31)),
            i(10, Op::EqBytes(8, 9)),
        ],
        check(10, "previous", base.clone()),
    );
    add(
        "previous",
        0,
        vec![i(1, literal(P1_ACK))],
        Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "query_first".into(),
            next_args: base.clone(),
        },
    );
    add(
        "query_first",
        1,
        vec![
            i(1, Op::ConstU32(33)),
            i(2, Op::Len(30)),
            i(3, Op::Sub(2, 1)),
            i(4, Op::Slice(30, 1, 3)),
            i(5, Op::ConstU32(4)),
            i(6, Op::ConstU32(1)),
            i(7, Op::ByteAt(INPUT, 6)),
            i(8, Op::ReplaceByte(4, 5, 7)),
            i(9, literal("")),
        ],
        // Exclusive stream: drain one outstanding response before probing.
        // Neither an empty mailbox nor the discarded bytes authorize a send.
        Terminator::Yield {
            call: WorldCall::Receive,
            args: vec![],
            next: "result_read".into(),
            next_args: vec![8, 9, 9103, 9100],
        },
    );
    add(
        "evidence",
        2,
        vec![
            i(1, literal(P1_ACK)),
            i(2, Op::ConstU32(1)),
            i(3, Op::ByteAt(INPUT, 2)),
            i(4, Op::Sub(3, 2)),
            i(5, Op::Concat(INPUT, 30)),
            i(6, Op::Sha256(5)),
            i(7, Op::Concat(6, 30)),
        ],
        Terminator::Yield {
            call: WorldCall::Write,
            args: vec![1, 7, 4],
            next: "confirmed".into(),
            next_args: vec![9103, 9100, 7, 31],
        },
    );
    add(
        "confirmed",
        3,
        vec![
            i(1, literal("code")),
            i(2, Op::JsonFieldString(32, 1)),
            i(3, literal("Ok")),
            i(4, Op::EqBytes(2, 3)),
        ],
        check(4, "seal", vec![9103, 9100, 30, 31]),
    );
}

pub(super) fn recover(w: &World, policy: &Policy<'_>, permit: &Permit, key: &str) {
    let mut fork = if matches!(key, "in_flight" | "restored") {
        pressure::reset_execution(w)
    } else {
        pressure::cold_start(w)
    };
    let start = w
        .audit
        .iter()
        .rposition(|e| {
            e.result.code == Code::Ok
                && matches!(&e.action,Some(Action::Write{key,..}) if key==PENDING)
        })
        .unwrap();
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    let mut evidence = None;
    for _ in 0..2048 {
        let r = policy.step(&mut fork, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert!(
            matches!(
                r.code,
                Code::Ok | Code::Conflict | Code::Empty | Code::NotFound | Code::Gas
            ),
            "{:?}",
            r.code
        );
        if matches!(key, "in_flight" | "restored")
            && matches!(&fork.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==P1_ACK)
        {
            assert_eq!(r.code, Code::Ok);
            assert!(evidence.replace(fork.clone()).is_none());
        }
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
    let org = &fork.state.organisms[&ORGANISM_ID];
    println!(
        "recover {key} ticks={} return={:?} events={}",
        fork.audit.len() - w.audit.len(),
        org.last_return,
        fork.state.service_events.len()
    );
    assert_eq!(org.last_return, Some(Value::U32(1)));
    if matches!(key, "in_flight" | "restored") {
        let cut = evidence.unwrap();
        if policy.bundle.programs[1].functions[0]
            .blocks
            .iter()
            .any(|b| b.id == "dispatch")
        {
            let sealed = local_restart(&cut, &fork, policy, permit, false).unwrap();
            let published = publish_again(&sealed, &fork, policy, permit);
            if key == "in_flight" {
                successor_cuts(published, policy, permit);
            }
            assert!(local_restart(&cut, &fork, policy, permit, true).is_none());
        } else {
            restart_evidence(&cut, policy, permit);
        }
        let first = fork.audit[w.audit.len()..]
            .iter()
            .find(|e| matches!(e.action, Some(Action::Send { .. } | Action::Receive { .. })))
            .unwrap();
        assert!(matches!(first.action, Some(Action::Receive { .. })));
        assert_eq!(first.result.code, Code::Ok);
        assert_ne!(
            &fork.state.objects[VERSION_VALUE].bytes[1..],
            &w.state.objects[VERSION_VALUE].bytes[1..]
        );
    }
    audit_frames(
        &fork,
        start,
        0,
        w.state.objects[JOB].bytes[0],
        VERSION_VALUE,
        key == PENDING,
    );
    let mut second = pressure::cold_start(&fork);
    run(&mut second, policy, permit, true, VERSION_VALUE);
    assert!(second.state.objects == fork.state.objects);
    assert_eq!(second.state.service_events, fork.state.service_events);
    assert!(second.audit[fork.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
}

// Lose VM state on the exact service debit tick, before ACK delivery.
#[test]
fn task_in_flight() {
    flight(Recovery::Probe);
}

#[test]
fn task_evidence() {
    flight(Recovery::Tagged);
}

fn flight(recovery: Recovery) {
    let pack = sequence(true, true, recovery);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = setup(&policy);
    run(&mut w, &policy, &permit, true, VERSION_VALUE);
    audit_job(&w, 0, 0, 0, VERSION_VALUE);
    let data = input(&w.state.objects[JOB].bytes[1..19], 1, 10);
    pressure::deliver_job(&mut w, data);
    w = pressure::cold_start(&w);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut checked = false;
    for _ in 0..1024 {
        let events = w.state.service_events.len();
        assert_eq!(
            policy.step(&mut w, &permit).unwrap(),
            policy.step(&mut replay, &permit).unwrap()
        );
        if matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==PENDING) {
            assert!(w == replay);
            replaced(&w, &policy, &permit, false);
            checked = true;
        }
        if w.state.service_events[events..]
            .iter()
            .any(|s| s.b_gas_charged > 0)
        {
            assert!(w == replay);
            assert_eq!(w.state.pending_deliveries.len(), 1);
            assert_eq!(w.state.objects[PENDING].version, 1);
            assert_eq!(w.state.objects[P1_ACK].version, 0);
            assert!(checked);
            replaced(&w, &policy, &permit, true);
            recover(&w, &policy, &permit, "in_flight");
            return;
        }
    }
    panic!("no B1 debit");
}

// A valid digest alone must not authorize reuse of an occupied generation.
fn replaced(w: &World, policy: &Policy<'_>, permit: &Permit, paid: bool) {
    let mut fork = pressure::reset_execution(w);
    let original = w.state.objects[JOB].bytes.clone();
    let replacement = input(&original[1..19], 1, 11);
    assert_ne!(original, replacement);
    pressure::deliver_job(&mut fork, replacement);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    let start = fork.audit.len();
    for _ in 0..32 {
        let r = policy.step(&mut fork, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert!(matches!(r.code, Code::Ok | Code::Conflict));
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
    let tail = &fork.audit[start..];
    assert_eq!(
        fork.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0))
    );
    assert!(tail
        .iter()
        .any(|e| matches!(&e.action,Some(Action::Read{key,..}) if key==PENDING)));
    assert!(tail.iter().all(|e| match &e.action {
        None | Some(Action::Read { .. }) => true,
        Some(Action::Write { key, .. }) => key == PENDING && e.result.code == Code::Conflict,
        _ => false,
    }));
    assert_eq!(fork.state.service_events, w.state.service_events);
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(fork.state.objects[key], w.state.objects[key]);
    }
    println!("replacement paid={paid} stopped after {} ticks", tail.len());
    if paid {
        pressure::deliver_job(&mut fork, original);
        recover(&fork, policy, permit, "restored");
    }
}

fn restart_evidence(w: &World, policy: &Policy<'_>, permit: &Permit) {
    use ocee_protocol_sim::Operation;
    assert_eq!(w.state.objects[P1_ACK].version, 1);
    assert_eq!(w.state.objects[COMPLETION].version, 0);
    assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
    let mut fork = pressure::cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    for _ in 0..1024 {
        let r = policy.step(&mut fork, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert!(matches!(
            r.code,
            Code::Ok | Code::Empty | Code::Gas | Code::NotFound
        ));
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
    let org = &fork.state.organisms[&ORGANISM_ID];
    let tail = &fork.audit[w.audit.len()..];
    let mut queries = 0;
    let proto = &w.state.protocol_service.as_ref().unwrap().protocol;
    for event in tail {
        if let Some(Action::Send { bytes, .. }) = &event.action {
            if let Ok(frame) = proto.decode(bytes) {
                assert!(!(frame.operation == Operation::RemoteEval && frame.body.len() == 18));
                if frame.operation == Operation::Result && frame.body.is_empty() {
                    assert_eq!(frame.request_id, 257);
                    queries += 1;
                }
            }
        }
    }
    println!(
        "evidence ticks={} queries={queries} return={:?} events={} bytes={}",
        tail.len(),
        org.last_return,
        fork.state.service_events.len() - w.state.service_events.len(),
        w.state.objects[P1_ACK].bytes.len()
    );
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    assert_eq!(
        fork.state
            .service_events
            .iter()
            .map(|s| s.b_gas_charged)
            .sum::<u64>(),
        48
    );
    assert_eq!(org.last_return, Some(Value::U32(0)));
    assert_eq!(queries, 1);
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(fork.state.objects[key], w.state.objects[key]);
    }
}

// A tagged record binds the current input, the result width and the entire
// decoded response. Width 0 means ACK, width 4 means a verified FOLD32 reply.
pub(super) fn tagged(blocks: &mut Vec<Block>) {
    // Fuse two fixed-width checks to stay inside the 128-block budget.
    blocks.retain(|b| b.id != "check_count");
    let job = blocks.iter_mut().find(|b| b.id == "check_job").unwrap();
    job.instructions.pop();
    job.instructions.extend([
        i(8, Op::ConstU32(2)),
        i(9, Op::Slice(INPUT, 8, 8)),
        i(10, Op::ConstU32(4)),
        i(11, Op::PackU16Le(10)),
        i(12, Op::Concat(4, 11)),
        i(13, Op::Concat(7, 9)),
        i(14, Op::EqBytes(12, 13)),
    ]);
    job.terminator = branch(
        14,
        "read_completion",
        vec![9103, 9100],
        "failure",
        vec![9103, 9100],
    );
    for (id, width, frame) in [("record", 0, 9300), ("evidence", 4, 30)] {
        let write = blocks.iter_mut().find(|b| b.id == id).unwrap();
        write.instructions.truncate(4);
        write.instructions.extend([
            i(8, Op::ConstU32(width)),
            i(9, Op::PackByte(8)),
            i(10, Op::Concat(9, frame)),
            i(5, Op::Concat(INPUT, 10)),
            i(6, Op::Sha256(5)),
            i(7, Op::Concat(6, 10)),
        ]);
    }
    let resume = blocks.iter_mut().find(|b| b.id == "resume_ack").unwrap();
    resume.terminator = branch(
        10,
        "dispatch",
        vec![9103, 9100, 7, 11],
        "failure",
        vec![9103, 9100],
    );
    // Both frames end with a one-byte checksum. Only the result has a
    // four-byte value immediately before it. ACKs are long enough to slice
    // but the value is never used on that edge.
    blocks.push(Block {
        id: "dispatch".into(),
        params: vec![n(9103), n(9100), b(30), b(31)],
        instructions: vec![
            i(1, Op::ConstU32(0)),
            i(2, Op::ByteAt(30, 1)),
            i(3, Op::ConstU32(4)),
            i(4, Op::EqU32(2, 3)),
            i(5, Op::ConstU32(1)),
            i(6, Op::Len(30)),
            i(7, Op::Sub(6, 5)),
            i(8, Op::Slice(30, 5, 7)),
            i(9, Op::Sub(7, 3)),
            i(10, Op::Slice(30, 9, 3)),
        ],
        terminator: branch(
            4,
            "seal",
            vec![9103, 9100, 31, 10],
            "result_read",
            vec![8, 31, 9103, 9100, 30],
        ),
    });
    // Subsequent recovery only uses the preceding ID, status and ACK length.
    // Exclude the tag and result width from the template's length.
    let query = blocks.iter_mut().find(|b| b.id == "query_first").unwrap();
    edit(query, 1, Op::ConstU32(34));
    query.instructions.splice(
        3..4,
        [
            i(10, Op::ConstU32(33)),
            i(11, Op::ByteAt(30, 10)),
            i(12, Op::Sub(3, 11)),
            i(4, Op::Slice(30, 1, 12)),
        ],
    );
}

fn local_restart(
    w: &World,
    normal: &World,
    policy: &Policy<'_>,
    permit: &Permit,
    damage: bool,
) -> Option<World> {
    assert_eq!(w.state.objects[COMPLETION].version, 0);
    assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
    let mut fork = pressure::cold_start(w);
    let record = &w.state.objects[P1_ACK];
    assert_eq!(record.version, 1);
    assert_eq!(record.bytes[32], 4);
    if damage {
        let mut bytes = record.bytes.clone();
        bytes[32] ^= 4;
        assert_eq!(
            fork.tick(Some(Action::Write {
                actor: ORGANISM_ID,
                key: P1_ACK.into(),
                bytes,
                expected_version: Some(record.version)
            }))
            .code,
            Code::Ok
        );
    }
    let start = fork.audit.len();
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    let mut sealed = None;
    for _ in 0..32 {
        let r = policy.step(&mut fork, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert_eq!(r.code, Code::Ok);
        if matches!(&fork.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==COMPLETION)
        {
            sealed = Some(fork.clone());
        }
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
    let tail = &fork.audit[start..];
    let org = &fork.state.organisms[&ORGANISM_ID];
    println!(
        "local evidence damage={damage} ticks={} return={:?}",
        tail.len(),
        org.last_return
    );
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    assert_eq!(org.last_return, Some(Value::U32(u32::from(!damage))));
    assert_eq!(fork.state.service_events, w.state.service_events);
    let mut writes = Vec::new();
    for e in tail {
        match &e.action {
            None | Some(Action::Read { .. }) => (),
            Some(Action::Write { key, .. }) => writes.push(key.as_str()),
            _ => panic!("unexpected action during local completion"),
        }
    }
    if damage {
        assert!(writes.is_empty());
        return None;
    }
    assert_eq!(writes, [COMPLETION, VERSION_VALUE]);
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(fork.state.objects[key], normal.state.objects[key]);
    }
    let mut second = pressure::cold_start(&fork);
    run(&mut second, policy, permit, true, VERSION_VALUE);
    assert_eq!(second.state.service_events, fork.state.service_events);
    assert!(second.audit[fork.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    sealed
}

fn publish_again(w: &World, normal: &World, policy: &Policy<'_>, permit: &Permit) -> World {
    assert_eq!(w.state.objects[COMPLETION].version, 1);
    assert_eq!(w.state.objects[VERSION_VALUE].version, 0);
    let mut fork = pressure::cold_start(w);
    run(&mut fork, policy, permit, true, VERSION_VALUE);
    let tail = &fork.audit[w.audit.len()..];
    println!("third restart ticks={}", tail.len());
    assert!(tail.len() <= 32);
    assert_eq!(w.state.service_events, fork.state.service_events);
    let mut writes = Vec::new();
    for e in tail {
        match &e.action {
            None | Some(Action::Read { .. }) => (),
            Some(Action::Write { key, .. }) => writes.push(key.as_str()),
            _ => panic!("unexpected action during publication"),
        }
    }
    assert_eq!(writes, [VERSION_VALUE]);
    for key in [PENDING, P1_ACK, COMPLETION, VERSION_VALUE] {
        assert_eq!(fork.state.objects[key], normal.state.objects[key]);
    }
    fork
}

fn successor_cuts(mut w: World, policy: &Policy<'_>, permit: &Permit) {
    let data = input(&w.state.objects[JOB].bytes[1..19], 2, 11);
    pressure::deliver_job(&mut w, data);
    w = pressure::cold_start(&w);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut registered = None;
    for _ in 0..1024 {
        let r = policy.step(&mut w, permit).unwrap();
        if let Some(Action::Write { key, .. }) = &w.audit.last().unwrap().action {
            assert_eq!(r.code, Code::Ok);
            if key == PENDING {
                assert!(registered.replace(w.clone()).is_none());
            } else if key == P1_ACK {
                let received = replay.clone();
                assert_eq!(r, policy.step(&mut replay, permit).unwrap());
                assert!(w == replay);
                assert!(matches!(
                    received.audit.last().unwrap().action,
                    Some(Action::Receive { .. })
                ));
                let mut idle = registered.unwrap();
                while idle.state.step < received.state.step {
                    idle.tick(None);
                }
                assert!(idle.state.objects == received.state.objects);
                assert_eq!(idle.state.objects[P1_ACK].bytes[32], 4);
                assert_eq!(idle.state.objects[PENDING].version, 2);
                assert_eq!(idle.state.objects[JOB].bytes[0], 2);
                println!("C2 paired cuts step={}", received.state.step);
                recover(&idle, policy, permit, PENDING);
                recover(&received, policy, permit, "received");
                return;
            }
        }
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
    }
    panic!("no C2 receipt");
}
