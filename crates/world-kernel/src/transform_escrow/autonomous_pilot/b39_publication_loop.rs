use super::*;

// The loop carries its expected base, its intended replacement, and the
// completed answers. Only the end of the second batch advances the round.
pub(super) fn cycling_root(mut p: Program) -> Program {
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let i = |id, op| Instruction { id, op };
    let blocks = &mut p.functions[0].blocks;
    let context = || vec![b(400), b(401), b(402)];
    for q in blocks.iter_mut() {
        if q.id == "get0" {
            q.params.clear();
        }
        q.params.splice(0..0, context());
        b39_visit_edges(q, |_, args| {
            args.splice(0..0, [400, 401, 402]);
        });
        match q.id.as_str() {
            "base0" | "base1" => {
                // Include the binary success status in the expected prefix.
                q.instructions.insert(0, i(30, literal(&[0])));
                q.instructions.iter_mut().find(|v| v.id == 13).unwrap().op = Op::Concat(30, 400);
            }
            "put0" | "put1" => {
                q.instructions.retain(|v| v.id != 13);
                q.instructions.iter_mut().find(|v| v.id == 14).unwrap().op = Op::Concat(401, 12);
            }
            "prod_done" => {
                let Terminator::Return { value } = q.terminator else {
                    unreachable!()
                };
                q.instructions.push(i(403, Op::Concat(402, value)));
                q.terminator = Terminator::Jump {
                    target: "round".into(),
                    args: vec![401, 400, 403],
                };
            }
            "invalid" | "prod_invalid" => {
                q.instructions.clear();
                q.terminator = Terminator::Return { value: 402 };
            }
            _ => {}
        }
    }
    blocks.insert(
        0,
        Block {
            id: "start".into(),
            params: vec![b(0)],
            instructions: vec![
                i(1, literal(&Rule::FirstPlusLength.descriptor())),
                i(2, literal(&Rule::First.descriptor())),
                i(3, literal(b"")),
            ],
            terminator: Terminator::Jump {
                target: "round".into(),
                args: vec![1, 2, 3],
            },
        },
    );
    blocks.push(Block {
        id: "round".into(),
        params: context(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 4,
            body: "get0".into(),
            body_args: vec![400, 401, 402],
            done: "finish".into(),
            done_args: vec![402],
        },
    });
    blocks.push(Block {
        id: "finish".into(),
        params: vec![b(402)],
        instructions: vec![],
        terminator: Terminator::Return { value: 402 },
    });
    p.validate().expect("B39 four-round publication loop");
    p
}

#[derive(Debug, Copy, Clone, PartialEq)]
enum Schedule {
    Quiet,
    Data,
    Preempt,
}

// Only the experimental world is restored. Its control runs without restart.
fn restore(t: &mut Trial) {
    let host = &t.w.state.organisms[&ORGANISM_ID];
    assert!(host.pending_feedback.is_some());
    assert!(host.vm_continuation.as_ref().unwrap().awaiting.is_some());
    let bytes = t.w.snapshot_json();
    t.w = World::from_snapshot(&bytes).unwrap();
    assert_eq!(t.w.snapshot_json(), t.replay.snapshot_json());
}

#[test]
fn s29_b39_depth_handoff_native_four_round_vm() {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let p = packed_root(b39_runtime_repair_root(&tool.content_hash().unwrap(), true));
    let root = cycling_root(committed_root(publisher(p, true)));
    for schedule in [Schedule::Quiet, Schedule::Data, Schedule::Preempt] {
        let mut t = Trial::install(root.clone(), tool.clone(), true);
        let mut data = original_input();
        let mut rule = Rule::FirstPlusLength;
        t.write(PAIR, packet(rule, &data));
        t.write("/self/active", t.root.as_bytes().to_vec());
        let setup = t.fees;
        let mut submitted = None;
        let mut pending = None;
        let mut results = vec![];
        let mut reads = 0;
        let mut conflicts = 0;
        let mut offsets = vec![];
        let mut heads = vec![];
        let mut injected = 0;
        let mut restored = 0;
        while t.w.state.step < 32 {
            let before = t.w.state.objects[PAIR].version;
            let step = t.w.tick_autonomous(ORGANISM_ID);
            assert_eq!(step, t.replay.tick_autonomous(ORGANISM_ID));
            assert_eq!(step.a_credited, 0);
            t.fees += step.gas_charged + step.vm_gas_charged;
            let action = t.w.audit.last().unwrap().action.clone();
            if action.is_some() {
                restore(&mut t);
                restored += 1;
            }
            if !matches!(action, Some(Action::Write { .. })) {
                assert_eq!(step.code, Code::Ok);
            }
            match action {
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, META);
                    assert!(submitted.is_none() && pending.is_none());
                    let v = t.w.state.objects[PAIR].version;
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(&step.payload).unwrap(),
                        serde_json::json!({"version":v,"bytes":packet(rule,&data)})
                    );
                    reads += 1;
                    pending = Some((v, data.clone()));
                    if schedule != Schedule::Quiet && reads == 2 {
                        data[0] = 99;
                        let prior = t.fees;
                        t.write(PAIR, packet(rule, &data));
                        injected += t.fees - prior;
                        restore(&mut t);
                        restored += 1;
                    }
                }
                Some(Action::Write {
                    key,
                    bytes,
                    expected_version,
                    ..
                }) => {
                    let (v, sampled) = pending.take().unwrap();
                    assert_eq!(key, PAIR);
                    assert_eq!(expected_version, Some(v));
                    let next = match rule {
                        Rule::First => Rule::FirstPlusLength,
                        Rule::FirstPlusLength => Rule::First,
                        _ => panic!("unexpected overwrite of a foreign rule"),
                    };
                    assert_eq!(bytes, packet(next, &sampled));
                    if v != before {
                        assert_ne!(sampled, data);
                        assert_eq!(step.code, Code::Conflict);
                        assert_eq!(t.w.state.objects[PAIR].version, v + 1);
                        conflicts += 1;
                        continue;
                    }
                    assert_eq!(step.code, Code::Ok);
                    assert_eq!(sampled, data);
                    assert_eq!(t.w.state.objects[PAIR].version, v + 1);
                    assert_eq!(t.w.state.objects[PAIR].bytes, bytes);
                    rule = next;
                    heads.push(sampled[0]);
                    submitted = Some((rule, sampled));
                    if schedule != Schedule::Quiet && heads.len() == 3 {
                        data[0] = 123;
                        if schedule == Schedule::Preempt {
                            rule = Rule::Last;
                        }
                        let prior = t.fees;
                        t.write(PAIR, packet(rule, &data));
                        injected += t.fees - prior;
                        restore(&mut t);
                        restored += 1;
                    }
                }
                Some(Action::Exec {
                    program_hash,
                    input,
                    ..
                }) => {
                    let (r, x) = submitted.as_ref().unwrap();
                    assert_eq!(program_hash, t.tool);
                    let offset = 96 * (offsets.len() % 2);
                    let mut expected = r.descriptor();
                    expected.push(offset as u8);
                    expected.extend(&x[..offset + 96]);
                    assert_eq!(input, expected);
                    let batch = r.outputs(x, offset, 12);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&step.payload).unwrap(),
                        Value::Bytes(batch.clone())
                    );
                    results.extend(batch);
                    offsets.push(offset);
                    if offset == 96 {
                        submitted = None;
                    }
                }
                None => {}
                _ => panic!("unexpected cycle action"),
            }
            if t.w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        let (expected, version) = match schedule {
            Schedule::Quiet => (vec![17, 17, 17, 17], 4),
            Schedule::Data => (vec![17, 99, 99, 123], 6),
            Schedule::Preempt => (vec![17, 99, 99], 5),
        };
        assert_eq!(heads, expected);
        assert_eq!(
            restored,
            reads + conflicts + heads.len() * 3 + if schedule == Schedule::Quiet { 0 } else { 2 }
        );
        assert_eq!(conflicts, usize::from(schedule != Schedule::Quiet));
        assert_eq!(reads, 4 + conflicts);
        assert_eq!(offsets.len(), 2 * heads.len());
        assert_eq!(results.len(), 48 * heads.len());
        assert_eq!(t.w.state.objects[PAIR].version, version);
        assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
        assert_eq!(t.w.state.objects["/self/active"].version, 0);
        t.check(results);
        println!("B39_LOOP schedule={schedule:?} heads={heads:?} restored={restored} reads={reads} conflicts={conflicts} setup_A={setup} injected_A={injected} total_A={} step={}",t.fees,t.w.state.step);
    }
}
