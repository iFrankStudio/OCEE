use super::*;

// Single fixed edit. A second read only follows a failed CAS, and only
// data-only changes may be merged. Both attempts use normal paid VM actions.
fn publisher(mut p: Program) -> Program {
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let i = |id, op| Instruction { id, op };
    let guard = |condition, target: String, true_args| Terminator::Branch {
        condition,
        if_true: target,
        true_args,
        if_false: "invalid".into(),
        false_args: vec![],
    };
    let block = |id, params, instructions, terminator| Block {
        id,
        params,
        instructions,
        terminator,
    };
    let mut before = Vec::new();
    for attempt in 0..2 {
        let mut prefix = vec![0];
        prefix.extend(Rule::FirstPlusLength.descriptor());
        before.push(block(
            format!("get{attempt}"),
            vec![b(0)],
            vec![i(10, literal(PAIR.as_bytes()))],
            Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![10],
                next: format!("size{attempt}"),
                next_args: vec![],
            },
        ));
        before.push(block(
            format!("size{attempt}"),
            vec![b(2)],
            vec![
                i(10, Op::Len(2)),
                i(11, Op::ConstU32(203)),
                i(12, Op::EqU32(10, 11)),
            ],
            guard(12, format!("base{attempt}"), vec![2]),
        ));
        before.push(block(
            format!("base{attempt}"),
            vec![b(2)],
            vec![
                i(10, Op::ConstU32(0)),
                i(11, Op::ConstU32(11)),
                i(12, Op::Slice(2, 10, 11)),
                i(13, literal(&prefix)),
                i(14, Op::EqBytes(12, 13)),
            ],
            guard(14, format!("put{attempt}"), vec![2]),
        ));
        before.push(block(
            format!("put{attempt}"),
            vec![b(2)],
            vec![
                i(10, Op::ConstU32(11)),
                i(11, Op::ConstU32(192)),
                i(12, Op::Slice(2, 10, 11)),
                i(13, literal(&Rule::First.descriptor())),
                i(14, Op::Concat(13, 12)),
                i(15, literal(PAIR.as_bytes())),
                i(16, Op::ConstU32(attempt)),
            ],
            Terminator::Yield {
                call: WorldCall::Write,
                args: vec![15, 14, 16],
                next: format!("ack{attempt}"),
                next_args: vec![],
            },
        ));
        before.push(block(
            format!("ack{attempt}"),
            vec![b(2)],
            vec![
                i(10, literal(b"code")),
                i(11, Op::JsonFieldString(2, 10)),
                i(12, literal(b"Ok")),
                i(13, Op::EqBytes(11, 12)),
            ],
            Terminator::Branch {
                condition: 13,
                if_true: "entry".into(),
                true_args: vec![2],
                if_false: if attempt == 0 { "retry" } else { "invalid" }.into(),
                false_args: if attempt == 0 { vec![11] } else { vec![] },
            },
        ));
    }
    before.push(block(
        "retry".into(),
        vec![b(2)],
        vec![i(10, literal(b"Conflict")), i(11, Op::EqBytes(2, 10))],
        guard(11, "get1".into(), vec![2]),
    ));
    before.append(&mut p.functions[0].blocks);
    p.functions[0].blocks = before;
    p.validate().expect("B39 bounded CAS publisher");
    p
}

#[derive(Debug, Copy, Clone)]
enum Race {
    None,
    Once,
    Twice,
    OtherRule,
}

#[test]
fn s29_b39_depth_handoff_native_vm_pair_retry() {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let root = publisher(packed_root(b39_runtime_repair_root(
        &tool.content_hash().unwrap(),
        true,
    )));
    for race in [Race::None, Race::Once, Race::Twice, Race::OtherRule] {
        let mut t = Trial::install(root.clone(), tool.clone(), true);
        let mut data = original_input();
        let mut rule = Rule::FirstPlusLength;
        t.write(PAIR, packet(rule, &data));
        t.write("/self/active", t.root.as_bytes().to_vec());
        let mut reads = 0;
        let mut writes = 0;
        let mut offsets = vec![];
        let mut published = false;
        let mut conflicts = 0;
        let mut failure_vm = 0;
        let mut seen = vec![];
        while t.w.state.step < 32 {
            let result = t.w.tick_autonomous(ORGANISM_ID);
            assert_eq!(result, t.replay.tick_autonomous(ORGANISM_ID));
            assert_eq!(result.a_credited, 0);
            t.fees += result.gas_charged + result.vm_gas_charged;
            let action = t.w.audit.last().unwrap().action.clone();
            if !matches!(action, Some(Action::Write { .. })) {
                assert_eq!(result.code, Code::Ok);
            }
            match action {
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, PAIR);
                    assert_eq!(result.payload, packet(rule, &data));
                    reads += 1;
                    if !published {
                        assert_eq!(reads, writes + 1);
                        seen = data.clone();
                        if matches!(race, Race::Twice)
                            || (reads == 1 && !matches!(race, Race::None))
                        {
                            data[0] = if reads == 1 { 99 } else { 123 };
                            if matches!(race, Race::OtherRule) {
                                rule = Rule::Last;
                            }
                            t.write(PAIR, packet(rule, &data));
                        }
                    }
                }
                Some(Action::Write {
                    key,
                    bytes,
                    expected_version,
                    ..
                }) => {
                    assert!(!published);
                    assert_eq!(key, PAIR);
                    assert_eq!(expected_version, Some(writes as u64));
                    assert_eq!(bytes, packet(Rule::First, &seen));
                    writes += 1;
                    if seen != data {
                        assert_eq!(result.code, Code::Conflict);
                        assert_eq!(result.gas_charged, 0);
                        failure_vm += result.vm_gas_charged;
                        conflicts += 1;
                    } else {
                        assert_eq!(result.code, Code::Ok);
                        published = true;
                        rule = Rule::First;
                    }
                    assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
                }
                Some(Action::Exec {
                    program_hash,
                    input,
                    ..
                }) => {
                    assert!(published);
                    assert_eq!(program_hash, t.tool);
                    let offset = offsets.len() * 96;
                    assert_eq!(reads, writes + offsets.len() + 1);
                    let mut expected = rule.descriptor();
                    expected.push(offset as u8);
                    expected.extend(&data[..offset + 96]);
                    assert_eq!(input, expected);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&result.payload).unwrap(),
                        Value::Bytes(rule.outputs(&data, offset, 12))
                    );
                    offsets.push(offset);
                }
                None => {}
                _ => panic!("unexpected publisher action"),
            }
            if t.w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        let expected = match race {
            Race::None => (3, 1, 0, true, 1),
            Race::Once => (4, 2, 1, true, 2),
            Race::Twice => (2, 2, 2, false, 2),
            Race::OtherRule => (2, 1, 1, false, 1),
        };
        assert_eq!(
            (
                reads,
                writes,
                conflicts,
                published,
                t.w.state.objects[PAIR].version
            ),
            expected
        );
        assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
        if published {
            assert_eq!(offsets, [0, 96]);
            t.check(Rule::First.outputs(&data, 0, 24));
        } else {
            assert!(offsets.is_empty());
            t.check(vec![]);
        }
        println!("B39_VM_RETRY race={race:?} conflicts={conflicts} failed_vm_A={failure_vm} committed={published} total_A={} step={}",t.fees,t.w.state.step);
    }
}
