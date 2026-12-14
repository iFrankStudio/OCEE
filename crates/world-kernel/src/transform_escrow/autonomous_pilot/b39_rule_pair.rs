use super::*;

const PAIR: &str = "/self/b39-rule-input-pair";

fn packet(rule: Rule, input: &[u8]) -> Vec<u8> {
    let mut raw = rule.descriptor();
    raw.extend(input);
    raw
}

// Replace the two independent reads per batch with one fixed-length record.
// Register 93 carries data through initial rule validation. The second read
// supplies both arguments to the existing full-descriptor comparison.
fn packed_root(root: Program) -> Program {
    let mut p = refresh_root(root);
    let blocks = &mut p.functions[0].blocks;
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    blocks.retain(|q| {
        !matches!(
            q.id.as_str(),
            "prod_entry"
                | "prod_first_status"
                | "prod_first_length"
                | "prod_second_status"
                | "prod_second_length"
                | "refresh"
        )
    });
    for q in blocks.iter_mut() {
        match q.id.as_str() {
            "status" | "length" | "validate_fields" => {
                q.params.insert(0, b(93));
                let Terminator::Branch { true_args, .. } = &mut q.terminator else {
                    unreachable!()
                };
                true_args.insert(0, 93);
            }
            "mask" => {
                q.params.insert(0, b(93));
                let Terminator::Jump { target, args } = &mut q.terminator else {
                    unreachable!()
                };
                *target = "prod_first_exec".into();
                args.push(93);
            }
            _ => {}
        }
    }
    for (reader, label) in [("entry", "initial"), ("prod_reread", "revised")] {
        let q = blocks.iter_mut().find(|q| q.id == reader).unwrap();
        let mut context = if reader == "entry" {
            vec![]
        } else {
            q.params.clone()
        };
        let mut args = context.iter().map(|p| p.id).collect::<Vec<_>>();
        let check = format!("{label}_size");
        let split = format!("{label}_split");
        q.instructions = vec![i(10, literal(PAIR.as_bytes()))];
        q.terminator = Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![10],
            next: check.clone(),
            next_args: args.clone(),
        };
        context.push(b(2));
        let mut feedback = args.clone();
        feedback.push(2);
        blocks.push(Block {
            id: check,
            params: context.clone(),
            instructions: vec![
                i(10, Op::Len(2)),
                i(11, Op::ConstU32(203)),
                i(12, Op::EqU32(10, 11)),
            ],
            terminator: Terminator::Branch {
                condition: 12,
                if_true: split.clone(),
                true_args: feedback,
                if_false: "invalid".into(),
                false_args: vec![],
            },
        });
        // Preserve the read status on both slices. The rule path validates
        // that status before either slice can reach a tool call.
        args.extend([17, 13]);
        blocks.push(Block {
            id: split,
            params: context,
            instructions: vec![
                i(10, Op::ConstU32(0)),
                i(11, Op::ConstU32(11)),
                i(12, Op::ConstU32(192)),
                i(13, Op::Slice(2, 10, 11)),
                i(14, Op::Slice(2, 11, 12)),
                i(15, Op::ConstU32(1)),
                i(16, Op::Slice(2, 10, 15)),
                i(17, Op::Concat(16, 14)),
            ],
            terminator: Terminator::Jump {
                target: if reader == "entry" {
                    "status"
                } else {
                    "compare_rule"
                }
                .into(),
                args,
            },
        });
    }
    p.validate().expect("B39 single-object rule and input");
    p
}

fn packed_trial(masked: bool) -> Trial {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let root = b39_runtime_repair_root(&tool.content_hash().unwrap(), masked);
    Trial::install(packed_root(root), tool, true)
}

#[derive(Clone, Copy, Debug)]
enum Timing {
    Before,
    After,
    Formula,
    Irrelevant,
    Conflict,
    Retry,
}

fn measure(t: &mut Trial, masked: bool, timing: Timing) {
    use Rule::*;
    use Timing::*;
    let start = t.w.state.step;
    let original = original_input();
    let mut update = original.clone();
    let (old, new) = match timing {
        Before | After => {
            update[0] = 99;
            (Length, First)
        }
        Conflict | Retry => {
            update[0] = 99;
            (
                FirstPlusLength,
                if matches!(timing, Retry) {
                    First
                } else {
                    FirstPlusLength
                },
            )
        }
        Formula => (First, FirstPlusLength),
        Irrelevant => {
            update[1] ^= 1;
            (First, First)
        }
    };
    let late = matches!(timing, After);
    let initial = packet(old, &original);
    let changed = packet(new, &update);
    let (sampled, data) = if late {
        (old, &original)
    } else {
        (new, &update)
    };
    t.write(PAIR, initial.clone());
    let version = t.w.state.objects[PAIR].version;
    t.write("/self/active", t.root.as_bytes().to_vec());
    let mut reads = 0;
    let mut offsets = vec![];
    while t.w.state.step < start + 32 {
        let (action, payload) = t.advance();
        match action {
            Some(Action::Read { key, .. }) => {
                assert_eq!(key, PAIR);
                assert!(reads < 2);
                assert_eq!(reads, offsets.len());
                assert_eq!(
                    &payload,
                    if reads == 0 || late {
                        &initial
                    } else {
                        &changed
                    }
                );
                reads += 1;
                if reads == 2 && late {
                    t.write(PAIR, changed.clone());
                }
            }
            Some(Action::Exec {
                program_hash,
                input,
                ..
            }) => {
                assert_eq!(program_hash, t.tool);
                let first = offsets.is_empty();
                assert_eq!(reads, if first { 1 } else { 2 });
                let (rule, raw) = if first {
                    (old, &original)
                } else {
                    (sampled, data)
                };
                let offset = usize::from(input[10]);
                assert!(matches!(offset, 0 | 96));
                let mut expected = rule.descriptor();
                expected.push(offset as u8);
                expected.extend(&raw[..offset + 96]);
                assert_eq!(input, expected);
                assert_eq!(
                    serde_json::from_slice::<Value>(&payload).unwrap(),
                    Value::Bytes(rule.outputs(raw, offset, 12))
                );
                offsets.push(offset);
                if first && !late {
                    if matches!(timing, Conflict | Retry) {
                        compete(t, version, &original, &update, matches!(timing, Retry));
                    } else {
                        t.write(PAIR, changed.clone());
                    }
                }
            }
            None => {}
            _ => panic!("unexpected packet action"),
        }
        if t.w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert_eq!(reads, 2);
    assert_eq!(
        t.w.state.objects[PAIR].version,
        version + if matches!(timing, Retry) { 2 } else { 1 }
    );
    assert_eq!(t.w.state.objects[PAIR].bytes, changed);
    let repair = matches!(timing, Before | Formula | Conflict | Retry)
        || (!masked && matches!(timing, Irrelevant));
    assert_eq!(offsets, if repair { vec![0, 0, 96] } else { vec![0, 96] });
    t.check(sampled.outputs(data, 0, 24));
    println!(
        "B39_PACKED masked={masked} timing={timing:?} calls={} cumulative_A={} step={}",
        offsets.len(),
        t.fees,
        t.w.state.step
    );
}

#[test]
fn s29_b39_depth_handoff_native_packed_rule_snapshot() {
    for masked in [false, true] {
        let mut t = packed_trial(masked);
        for timing in [
            Timing::Before,
            Timing::After,
            Timing::Formula,
            Timing::Irrelevant,
        ] {
            measure(&mut t, masked, timing);
        }
    }
}

// Two intents start at the same version. The retry uses the winning receipt
// and a fresh paid read, never the stale writer's copy of the data.
fn compete(t: &mut Trial, version: u64, original: &[u8], update: &[u8], retry: bool) {
    use Rule::{First, FirstPlusLength};
    let mut combinations = std::collections::BTreeSet::new();
    for rule in [First, FirstPlusLength] {
        for data in [original, update] {
            assert!(combinations.insert(rule.outputs(data, 0, 24)));
        }
    }
    let cas = |v, bytes| Action::Write {
        actor: ORGANISM_ID,
        key: PAIR.into(),
        bytes,
        expected_version: Some(v),
    };
    let winner = packet(FirstPlusLength, update);
    let stale = cas(version, packet(First, original));
    let receipt = t.host_action(cas(version, winner.clone()), Code::Ok);
    let current = u64::from_le_bytes(receipt.try_into().unwrap());
    assert_eq!(current, version + 1);
    let before = t.fees;
    t.host_action(stale, Code::Conflict);
    let failed_cost = t.fees - before;
    assert_eq!(t.w.state.objects[PAIR].version, current);
    assert_eq!(t.w.state.objects[PAIR].bytes, winner);
    let before = t.fees;
    if retry {
        let mut merged = t.host_action(
            Action::Read {
                actor: ORGANISM_ID,
                key: PAIR.into(),
            },
            Code::Ok,
        );
        assert_eq!(merged, winner);
        merged[..10].copy_from_slice(&First.descriptor());
        t.host_action(cas(current, merged), Code::Ok);
    }
    println!(
        "B39_CONFLICT retry={retry} failed_A={failed_cost} retry_A={}",
        t.fees - before
    );
}

#[test]
fn s29_b39_depth_handoff_native_conflicting_pair_writes() {
    for masked in [false, true] {
        for timing in [Timing::Conflict, Timing::Retry] {
            measure(&mut packed_trial(masked), masked, timing);
        }
    }
}

#[path = "b39_pair_publisher.rs"]
mod publisher;
