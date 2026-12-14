use super::*;

// Single fixed edit. A second read only follows a failed CAS, and only
// data-only changes may be merged. Both attempts use normal paid VM actions.
const META: &str = "/sys/self-object/b39-rule-input-pair";

fn publisher(mut p: Program, metadata: bool) -> Program {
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
        let source = if metadata { META } else { PAIR };
        before.push(block(
            format!("get{attempt}"),
            vec![b(0)],
            vec![i(10, literal(source.as_bytes()))],
            Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![10],
                next: if metadata {
                    format!("status{attempt}")
                } else {
                    format!("size{attempt}")
                },
                next_args: vec![],
            },
        ));
        if metadata {
            before.push(block(
                format!("status{attempt}"),
                vec![b(2)],
                vec![
                    i(10, Op::ConstU32(0)),
                    i(11, Op::ByteAt(2, 10)),
                    i(12, Op::EqU32(10, 11)),
                ],
                guard(12, format!("decode{attempt}"), vec![2]),
            ));
            before.push(block(
                format!("decode{attempt}"),
                vec![b(2)],
                vec![
                    i(10, Op::ConstU32(1)),
                    i(11, Op::Len(2)),
                    i(12, Op::Sub(11, 10)),
                    i(13, Op::Slice(2, 10, 12)),
                    i(14, literal(b"version")),
                    i(15, Op::JsonFieldU32(13, 14)),
                    i(16, literal(b"bytes")),
                    i(17, Op::JsonFieldBytes(13, 16)),
                    i(18, literal(&[0])),
                    i(19, Op::Concat(18, 17)),
                    i(20, Op::ConstU32(u32::MAX)),
                    i(21, Op::EqU32(15, 20)),
                ],
                // MAX is reserved for create-if-absent and cannot express an existing version.
                Terminator::Branch {
                    condition: 21,
                    if_true: "invalid".into(),
                    true_args: vec![],
                    if_false: format!("size{attempt}"),
                    false_args: vec![19, 15],
                },
            ));
        }
        let input = || {
            if metadata {
                vec![
                    b(2),
                    Param {
                        id: 16,
                        ty: Type::U32,
                    },
                ]
            } else {
                vec![b(2)]
            }
        };
        let forward = || if metadata { vec![2, 16] } else { vec![2] };
        before.push(block(
            format!("size{attempt}"),
            input(),
            vec![
                i(10, Op::Len(2)),
                i(11, Op::ConstU32(203)),
                i(12, Op::EqU32(10, 11)),
            ],
            guard(12, format!("base{attempt}"), forward()),
        ));
        before.push(block(
            format!("base{attempt}"),
            input(),
            vec![
                i(10, Op::ConstU32(0)),
                i(11, Op::ConstU32(11)),
                i(12, Op::Slice(2, 10, 11)),
                i(13, literal(&prefix)),
                i(14, Op::EqBytes(12, 13)),
            ],
            guard(14, format!("put{attempt}"), forward()),
        ));
        let mut merge = vec![
            i(10, Op::ConstU32(11)),
            i(11, Op::ConstU32(192)),
            i(12, Op::Slice(2, 10, 11)),
            i(13, literal(&Rule::First.descriptor())),
            i(14, Op::Concat(13, 12)),
            i(15, literal(PAIR.as_bytes())),
        ];
        if !metadata {
            merge.push(i(16, Op::ConstU32(attempt)));
        }
        before.push(block(
            format!("put{attempt}"),
            input(),
            merge,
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
    Burst,
    Aba,
    SameBytes,
    ReplaceRule,
    ReplaceData,
}

#[test]
fn s29_b39_depth_handoff_native_vm_pair_retry() {
    measure_publisher(
        Mode::Guess,
        &[
            (0, Race::None),
            (0, Race::Once),
            (0, Race::Twice),
            (0, Race::OtherRule),
        ],
    );
}

#[test]
fn s29_b39_depth_handoff_native_versioned_pair_retry() {
    measure_publisher(
        Mode::Live,
        &[
            (0, Race::None),
            (0, Race::Burst),
            (3, Race::None),
            (3, Race::Burst),
            (7, Race::None),
            (7, Race::Burst),
            (7, Race::OtherRule),
            (7, Race::Twice),
        ],
    );
}

#[test]
fn s29_b39_depth_handoff_native_pair_version_aba() {
    measure_publisher(Mode::Guess, &[(0, Race::Aba)]);
    measure_publisher(Mode::Live, &[(0, Race::Aba), (7, Race::SameBytes)]);
}

#[test]
fn s29_b39_depth_handoff_native_superseded_publication() {
    measure_publisher(
        Mode::Live,
        &[(0, Race::ReplaceRule), (0, Race::ReplaceData)],
    );
}

// Bind the actual write operand to the success branch. A conflict drops it;
// only the acknowledgement of a successful attempt can start the batch.
fn committed_root(mut p: Program) -> Program {
    let blocks = &mut p.functions[0].blocks;
    for q in blocks.iter_mut() {
        match q.id.as_str() {
            "put0" | "put1" => {
                let Terminator::Yield {
                    args, next_args, ..
                } = &mut q.terminator
                else {
                    unreachable!()
                };
                next_args.push(args[1]);
            }
            "ack0" | "ack1" => {
                q.params.insert(
                    0,
                    Param {
                        id: 93,
                        ty: Type::Bytes,
                    },
                );
                let Terminator::Branch { true_args, .. } = &mut q.terminator else {
                    unreachable!()
                };
                *true_args = vec![93];
            }
            "entry" => {
                // The first split expects a success status followed by the record.
                q.instructions = vec![
                    Instruction {
                        id: 10,
                        op: literal(&[0]),
                    },
                    Instruction {
                        id: 11,
                        op: Op::Concat(10, 0),
                    },
                ];
                q.terminator = Terminator::Jump {
                    target: "initial_size".into(),
                    args: vec![11],
                };
            }
            "prod_first_decode" => {
                let Terminator::Branch { if_true, .. } = &mut q.terminator else {
                    unreachable!()
                };
                assert_eq!(if_true, "prod_reread");
                *if_true = "prod_second_exec".into();
            }
            _ => {}
        }
    }
    // Prune the obsolete reread/repair path from the installed program.
    let mut pending = vec![blocks[0].id.clone()];
    let mut live = std::collections::BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !live.insert(id.clone()) {
            continue;
        }
        let q = blocks.iter().find(|q| q.id == id).unwrap();
        match &q.terminator {
            Terminator::Jump { target, .. } => pending.push(target.clone()),
            Terminator::Yield { next, .. } => pending.push(next.clone()),
            Terminator::Branch {
                if_true, if_false, ..
            } => pending.extend([if_true.clone(), if_false.clone()]),
            Terminator::Return { .. } => {}
            _ => unreachable!("committed execution has no loops"),
        }
    }
    blocks.retain(|q| live.contains(&q.id));
    p.validate().expect("B39 committed pair production");
    p
}

enum Mode {
    Guess,
    Live,
    Committed,
}

#[test]
fn s29_b39_depth_handoff_native_committed_pair() {
    measure_publisher(
        Mode::Committed,
        &[
            (0, Race::None),
            (0, Race::Once),
            (7, Race::Burst),
            (7, Race::OtherRule),
            (7, Race::Twice),
            (0, Race::ReplaceRule),
            (0, Race::ReplaceData),
        ],
    );
}

fn measure_publisher(mode: Mode, cases: &[(u64, Race)]) {
    let metadata = !matches!(mode, Mode::Guess);
    let bound = matches!(mode, Mode::Committed);
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let root = publisher(
        packed_root(b39_runtime_repair_root(&tool.content_hash().unwrap(), true)),
        metadata,
    );
    let root = if bound { committed_root(root) } else { root };
    for &(base, race) in cases {
        let mut t = Trial::install(root.clone(), tool.clone(), true);
        let mut data = original_input();
        let mut rule = Rule::FirstPlusLength;
        t.write(PAIR, packet(rule, &data));
        let history_start = t.fees;
        for _ in 0..base {
            t.write(PAIR, packet(rule, &data));
        }
        let history = t.fees - history_start;
        assert_eq!(t.w.state.objects[PAIR].version, base);
        t.write("/self/active", t.root.as_bytes().to_vec());
        let mut reads = 0;
        let mut writes = 0;
        let mut offsets = vec![];
        let mut published = false;
        let mut conflicts = 0;
        let mut failure_vm = 0;
        let mut seen = vec![];
        let mut observed = base;
        while t.w.state.step < 32 {
            let before = t.w.state.objects[PAIR].version;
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
                    assert!(!bound || !published);
                    if metadata && !published {
                        assert_eq!(key, META);
                        observed = t.w.state.objects[PAIR].version;
                        assert_eq!(
                            serde_json::from_slice::<serde_json::Value>(&result.payload).unwrap(),
                            serde_json::json!({"version":observed,"bytes":packet(rule,&data)})
                        );
                    } else {
                        assert_eq!(key, PAIR);
                        assert_eq!(result.payload, packet(rule, &data));
                    }
                    reads += 1;
                    if !published {
                        assert_eq!(reads, writes + 1);
                        seen = data.clone();
                        if matches!(race, Race::Twice)
                            || (reads == 1
                                && !matches!(
                                    race,
                                    Race::None | Race::ReplaceRule | Race::ReplaceData
                                ))
                        {
                            if !matches!(race, Race::SameBytes) {
                                data[0] = if reads == 1 { 99 } else { 123 };
                            }
                            if matches!(race, Race::OtherRule) {
                                rule = Rule::Last;
                            }
                            t.write(PAIR, packet(rule, &data));
                            if matches!(race, Race::Burst | Race::Aba) {
                                data[0] = if matches!(race, Race::Aba) {
                                    seen[0]
                                } else {
                                    137
                                };
                                t.write(PAIR, packet(rule, &data));
                            }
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
                    assert_eq!(
                        expected_version,
                        Some(if metadata { observed } else { writes as u64 })
                    );
                    assert_eq!(bytes, packet(Rule::First, &seen));
                    writes += 1;
                    if expected_version != Some(before) {
                        if matches!(race, Race::Aba | Race::SameBytes) {
                            assert_eq!(packet(rule, &seen), t.w.state.objects[PAIR].bytes);
                        }
                        assert_eq!(t.w.state.objects[PAIR].version, before);
                        assert_eq!(result.code, Code::Conflict);
                        assert_eq!(result.gas_charged, 0);
                        failure_vm += result.vm_gas_charged;
                        conflicts += 1;
                    } else {
                        assert_eq!(result.code, Code::Ok);
                        assert_eq!(t.w.state.objects[PAIR].version, before + 1);
                        published = true;
                        rule = Rule::First;
                    }
                    assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
                    if published && matches!(race, Race::ReplaceRule | Race::ReplaceData) {
                        if matches!(race, Race::ReplaceRule) {
                            rule = Rule::Last;
                        } else {
                            data[0] = 99;
                        }
                        t.write(PAIR, packet(rule, &data));
                    }
                }
                Some(Action::Exec {
                    program_hash,
                    input,
                    ..
                }) => {
                    assert!(published);
                    assert_eq!(program_hash, t.tool);
                    let offset = offsets.len() * 96;
                    assert_eq!(
                        reads,
                        if bound {
                            writes
                        } else {
                            writes + offsets.len() + 1
                        }
                    );
                    let (rule, data) = if bound {
                        (Rule::First, &seen)
                    } else {
                        (rule, &data)
                    };
                    let mut expected = rule.descriptor();
                    expected.push(offset as u8);
                    expected.extend(&data[..offset + 96]);
                    assert_eq!(input, expected);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&result.payload).unwrap(),
                        Value::Bytes(rule.outputs(data, offset, 12))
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
            Race::ReplaceRule | Race::ReplaceData => (3, 1, 0, true, 2),
            Race::Once | Race::SameBytes => (4, 2, 1, true, 2),
            Race::Twice => (2, 2, 2, false, 2),
            Race::OtherRule => (2, 1, 1, false, 1),
            Race::Aba if !metadata => (2, 2, 2, false, 2),
            Race::Burst | Race::Aba => (4, 2, 1, true, 3),
        };
        let production_reads_saved = if published && bound { 2 } else { 0 };
        assert_eq!(
            (
                reads + production_reads_saved,
                writes,
                conflicts,
                published,
                t.w.state.objects[PAIR].version - base
            ),
            expected
        );
        assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
        if published {
            assert_eq!(offsets, [0, 96]);
            let latest = rule.outputs(&data, 0, 24);
            let intended = Rule::First.outputs(&seen, 0, 24);
            let mismatches = latest
                .chunks_exact(2)
                .zip(intended.chunks_exact(2))
                .filter(|(a, b)| a != b)
                .count();
            if matches!(race, Race::ReplaceRule | Race::ReplaceData) {
                assert_eq!(mismatches, 24);
                println!("B39_SUPERSEDED bound={bound} race={race:?} mismatches={mismatches}");
            } else {
                assert_eq!(mismatches, 0);
            }
            t.check(if bound { intended } else { latest });
        } else {
            assert!(offsets.is_empty());
            t.check(vec![]);
        }
        println!("B39_VM_RETRY bound={bound} metadata={metadata} base={base} history_A={history} race={race:?} conflicts={conflicts} failed_vm_A={failure_vm} committed={published} total_A={} step={}",t.fees,t.w.state.step);
    }
}

#[path = "b39_publication_loop.rs"]
mod cycles;

#[path = "b39_budget.rs"]
mod budget;
