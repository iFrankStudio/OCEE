use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    Length,
    First,
    Last,
    Xor,
    FirstPlusLength,
}

impl Rule {
    fn descriptor(self) -> Vec<u8> {
        let feature = match self {
            Self::Length => 0,
            Self::First | Self::FirstPlusLength => 2,
            Self::Last => 3,
            Self::Xor => 1,
        };
        vec![
            0,
            0,
            0,
            u8::from(self == Self::FirstPlusLength),
            0,
            0,
            0,
            0,
            0,
            feature,
        ]
    }

    // Direct arithmetic oracle for this experiment's five expressions.
    fn outputs(self, data: &[u8], start: usize, count: usize) -> Vec<u8> {
        (1..=count)
            .flat_map(|n| {
                let x = &data[..start + n * 8];
                let len = x.len() as u16;
                let extra = match self {
                    Self::Length => len,
                    Self::First => x[0] as u16,
                    Self::FirstPlusLength => len + x[0] as u16,
                    Self::Last => x[len as usize - 1] as u16,
                    Self::Xor => x.iter().fold(0u8, |a, b| a ^ b) as u16,
                };
                (4 * len + extra).to_le_bytes()
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
enum Change {
    FirstSwap,
    Boundary,
    InteriorBit,
    Same,
}

impl Change {
    fn apply(self, original: &[u8]) -> Vec<u8> {
        let mut x = original.to_vec();
        match self {
            Self::FirstSwap => x.swap(0, 1),
            Self::Boundary => {
                x[6] ^= 1;
                x[7] ^= 1;
            }
            Self::InteriorBit => x[1] ^= 1,
            Self::Same => {}
        }
        x
    }
}

#[derive(Clone, Copy)]
enum Publication {
    Fixed,
    AfterBatch(Rule),
    BetweenReads(Rule),
}

struct Trial {
    refresh: bool,
    w: World,
    replay: World,
    fees: u64,
    tool: String,
    root: String,
}

impl Trial {
    fn install(root: Program, tool: Program, refresh: bool) -> Self {
        Self::with_budget(root, tool, refresh, 30000)
    }
    fn with_budget(root: Program, tool: Program, refresh: bool, budget: u64) -> Self {
        let w = World::new(Config {
            seed: 129,
            epoch_length: 256,
            a_gas_per_epoch: budget,
            ..Config::default()
        });
        let replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut t = Self {
            refresh,
            w,
            replay,
            fees: 0,
            tool: tool.content_hash().unwrap(),
            root: root.content_hash().unwrap(),
        };
        t.write(
            &format!("/self/versions/{}", t.tool),
            tool.canonical_bytes(),
        );
        t.write(
            &format!("/self/versions/{}", t.root),
            root.canonical_bytes(),
        );
        t
    }

    fn write(&mut self, key: &str, bytes: Vec<u8>) {
        let expected_version = self.w.state.objects.get(key).map(|o| o.version);
        let a = Action::Write {
            actor: ORGANISM_ID,
            key: key.into(),
            bytes,
            expected_version,
        };
        self.host_action(a, Code::Ok);
    }

    fn host_action(&mut self, a: Action, expected: Code) -> Vec<u8> {
        let t = self.w.tick(Some(a.clone()));
        assert_eq!(t, self.replay.tick(Some(a)));
        assert_eq!(t.code, expected);
        assert_eq!(t.a_credited, 0);
        self.fees += t.gas_charged + t.vm_gas_charged;
        t.payload
    }

    fn advance(&mut self) -> (Option<Action>, Vec<u8>) {
        let t = self.w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, self.replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.a_credited, 0);
        self.fees += t.gas_charged + t.vm_gas_charged;
        (self.w.audit.last().unwrap().action.clone(), t.payload)
    }

    fn check(&self, expected: Vec<u8>) {
        let host = &self.w.state.organisms[&ORGANISM_ID];
        assert!(host.vm_continuation.as_ref().is_some_and(|c| c.finished));
        assert_eq!(host.last_return, Some(Value::Bytes(expected)));
        assert_eq!(host.active_program_hash.as_ref(), Some(&self.root));
        assert!(self.w.state.step < 256);
        assert_eq!(
            self.w.state.nodes[&NodeId::A].gas_available,
            self.w.state.config.a_gas_per_epoch - self.fees
        );
        assert_eq!(self.w.snapshot_json(), self.replay.snapshot_json());
        assert_eq!(self.w.audit, self.replay.audit);
    }

    fn round(&mut self, rule: Rule, change: Change, repair: bool, publish: Publication) -> usize {
        let start = self.w.state.step;
        let latest = match publish {
            Publication::Fixed => rule,
            Publication::AfterBatch(r) | Publication::BetweenReads(r) => r,
        };
        let effective = if self.refresh { latest } else { rule };
        let expected_reads = if self.refresh { 2 } else { 1 };
        let original = original_input();
        let update = change.apply(&original);
        self.write(B39_EXPANDED_RULE, rule.descriptor());
        self.write(B39_RUNTIME_PRODUCTION_INPUT, original.clone());
        self.write("/self/active", self.root.as_bytes().to_vec());
        let mut rules = 0;
        let mut reads = 0;
        let mut offsets = vec![];
        while self.w.state.step < start + 32 {
            let (action, payload) = self.advance();
            match action {
                Some(Action::Read { key, .. }) if key == B39_EXPANDED_RULE => {
                    if rules == 0 {
                        assert_eq!(reads, 0);
                        assert_eq!(payload, rule.descriptor());
                    } else {
                        assert!(self.refresh);
                        assert_eq!((rules, reads, offsets.len()), (1, 2, 1));
                        assert_eq!(payload, latest.descriptor());
                    }
                    rules += 1;
                }
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, B39_RUNTIME_PRODUCTION_INPUT);
                    assert_eq!(rules, 1);
                    assert_eq!(reads, offsets.len());
                    assert!(reads < 2);
                    assert_eq!(&payload, if reads == 0 { &original } else { &update });
                    reads += 1;
                    if reads == 2 {
                        if let Publication::BetweenReads(next) = publish {
                            let mut newer = update.clone();
                            newer[0] = 99;
                            self.write(B39_RUNTIME_PRODUCTION_INPUT, newer);
                            self.write(B39_EXPANDED_RULE, next.descriptor());
                        }
                    }
                }
                Some(Action::Exec {
                    program_hash,
                    input,
                    ..
                }) => {
                    assert_eq!(program_hash, self.tool);
                    let first = offsets.is_empty();
                    assert_eq!(reads, if first { 1 } else { 2 });
                    let data = if first { &original } else { &update };
                    let offset = usize::from(input[10]);
                    assert!(matches!(offset, 0 | 96));
                    assert_eq!(rules, if first { 1 } else { expected_reads });
                    let active = if first { rule } else { effective };
                    let mut expected = active.descriptor();
                    expected.push(offset as u8);
                    expected.extend(&data[..offset + 96]);
                    assert_eq!(input, expected);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&payload).unwrap(),
                        Value::Bytes(active.outputs(data, offset, 12))
                    );
                    offsets.push(offset);
                    if first {
                        if let Publication::AfterBatch(next) = publish {
                            self.write(B39_EXPANDED_RULE, next.descriptor());
                        }
                        if !matches!(publish, Publication::BetweenReads(_)) {
                            self.write(B39_RUNTIME_PRODUCTION_INPUT, update.clone());
                        }
                    }
                }
                None => {}
                _ => panic!("unexpected rule-switch action"),
            }
            if self.w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        assert_eq!((rules, reads), (expected_reads, 2));
        assert_eq!(offsets, if repair { vec![0, 0, 96] } else { vec![0, 96] });
        self.check(effective.outputs(&update, 0, 24));
        assert_eq!(
            self.w.state.objects[B39_EXPANDED_RULE].bytes,
            latest.descriptor()
        );
        let Some(Value::Bytes(bytes)) = &self.w.state.organisms[&ORGANISM_ID].last_return else {
            unreachable!()
        };
        bytes
            .chunks_exact(2)
            .zip(latest.outputs(&update, 0, 24).chunks_exact(2))
            .filter(|(a, b)| a != b)
            .count()
    }
}

fn trial(masked: bool, refresh: bool) -> Trial {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let root = b39_runtime_repair_root(&tool.content_hash().unwrap(), masked);
    let root = if refresh { refresh_root(root) } else { root };
    Trial::install(root, tool, refresh)
}

#[test]
fn s29_b39_depth_handoff_native_cross_round_rules() {
    use Change::*;
    use Rule::*;
    let schedule = [
        (Length, FirstSwap),
        (First, FirstSwap),
        (Length, FirstSwap),
        (Last, Boundary),
        (First, Boundary),
        (Xor, InteriorBit),
        (First, InteriorBit),
        (FirstPlusLength, FirstSwap),
    ];
    let original = original_input();
    for masked in [false, true] {
        let mut t = trial(masked, false);
        let mut missed = 0;
        let mut extra = 0;
        for (round, (rule, change)) in schedule.into_iter().enumerate() {
            let update = change.apply(&original);
            let differs = |r: Rule| r.outputs(&original, 0, 12) != r.outputs(&update, 0, 12);
            if round > 0 {
                let stale = differs(schedule[round - 1].0);
                missed += usize::from(!stale && differs(rule));
                extra += usize::from(stale && !differs(rule));
            }
            let repair = !masked || differs(rule);
            assert_eq!(t.round(rule, change, repair, Publication::Fixed), 0);
            assert_eq!(t.w.state.objects[B39_EXPANDED_RULE].version, round as u64);
            println!("B39_SWITCH masked={masked} round={round} rule={rule:?} change={change:?} repair={repair} cumulative_A={} step={}",t.fees,t.w.state.step);
        }
        assert_eq!((missed, extra), (3, 3));
    }
}

fn original_input() -> Vec<u8> {
    (0..192usize)
        .map(|k| ((k * 31 + 17 + k / 10) % 256) as u8)
        .collect()
}

const MID_ROUND: [(Rule, Rule, Change); 4] = [
    (Rule::Length, Rule::First, Change::FirstSwap),
    (Rule::First, Rule::Length, Change::FirstSwap),
    (Rule::First, Rule::FirstPlusLength, Change::Same),
    (Rule::First, Rule::First, Change::Same),
];

#[test]
fn s29_b39_depth_handoff_native_mid_round_frozen_rules() {
    for masked in [false, true] {
        let mut t = trial(masked, false);
        for (rule, next, change) in MID_ROUND {
            let repair = matches!(change, Change::FirstSwap) && (!masked || rule == Rule::First);
            let stale = t.round(rule, change, repair, Publication::AfterBatch(next));
            // After swapping the first pair, first == 48 == the sixth prefix length.
            let expected = match (rule, next) {
                (Rule::Length, Rule::First) | (Rule::First, Rule::Length) => 23,
                (Rule::First, Rule::FirstPlusLength) => 24,
                (Rule::First, Rule::First) => 0,
                _ => unreachable!(),
            };
            assert_eq!(stale, expected);
            println!("B39_FROZEN masked={masked} rule={rule:?} published={next:?} stale={stale} cumulative_A={} step={}",t.fees,t.w.state.step);
        }
    }
}

// B39f.7u. Recheck the descriptor after sampling the second data buffer.
// The new descriptor is never used for Exec until it passes the original grammar.
fn refresh_root(mut root: Program) -> Program {
    let blocks = &mut root.functions[0].blocks;
    let q = blocks
        .iter_mut()
        .find(|q| q.id == "prod_second_length")
        .unwrap();
    let Terminator::Branch {
        if_true, true_args, ..
    } = &mut q.terminator
    else {
        unreachable!()
    };
    assert_eq!(if_true, "prod_decide");
    let args = true_args.clone();
    *if_true = "refresh".into();
    let params = q.params.clone();
    assert_eq!(args, params.iter().map(|p| p.id).collect::<Vec<_>>());
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let i = |id, op| Instruction { id, op };
    blocks.push(Block {
        id: "refresh".into(),
        params: params.clone(),
        instructions: vec![i(10, literal(B39_EXPANDED_RULE.as_bytes()))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![10],
            next: "compare_rule".into(),
            next_args: args.clone(),
        },
    });
    let mut compare = params;
    compare.push(bytes(92));
    blocks.push(Block {
        id: "compare_rule".into(),
        params: compare,
        instructions: vec![
            i(10, literal(&[0])),
            i(11, Op::Concat(10, 98)),
            i(12, Op::EqBytes(11, 92)),
        ],
        terminator: Terminator::Branch {
            condition: 12,
            if_true: "prod_decide".into(),
            true_args: args.clone(),
            if_false: "new_status".into(),
            false_args: vec![2, 92],
        },
    });

    // Keep only the new data and rule feedback on the changed path.
    // No previous output or mask participates in the two unconditional calls.
    for name in ["status", "length", "validate_fields"] {
        let mut q = blocks.iter().find(|q| q.id == name).unwrap().clone();
        q.id = format!("new_{name}");
        q.params.insert(0, bytes(92));
        let Terminator::Branch {
            if_true, true_args, ..
        } = &mut q.terminator
        else {
            unreachable!()
        };
        if name == "validate_fields" {
            q.instructions.extend([
                i(300, Op::ConstU32(1)),
                i(301, Op::ConstU32(10)),
                i(302, Op::Slice(2, 300, 301)),
            ]);
            *if_true = "prod_repair_exec".into();
            *true_args = vec![302, 92];
            // The masked ABI still has an unused leading U32 after the decision.
            if args.contains(&99) {
                q.instructions.push(i(303, Op::ConstU32(0)));
                true_args.insert(0, 303);
            }
        } else {
            *if_true = format!("new_{if_true}");
            true_args.insert(0, 92);
        }
        blocks.push(q);
    }
    root.validate().expect("B39 rule refresh graph");
    root
}

#[test]
fn s29_b39_depth_handoff_native_mid_round_refresh() {
    for masked in [false, true] {
        let mut t = trial(masked, true);
        for (rule, next, change) in MID_ROUND {
            let stale = t.round(rule, change, rule != next, Publication::AfterBatch(next));
            assert_eq!(stale, 0);
            println!("B39_REFRESH masked={masked} rule={rule:?} published={next:?} stale={stale} cumulative_A={} step={}",t.fees,t.w.state.step);
        }
    }
}

impl Trial {
    fn reject_update(&mut self, invalid: Vec<u8>) {
        let original = original_input();
        let first = Rule::First;
        let start = self.w.state.step;
        self.write(B39_EXPANDED_RULE, first.descriptor());
        self.write(B39_RUNTIME_PRODUCTION_INPUT, original.clone());
        self.write("/self/active", self.root.as_bytes().to_vec());
        let mut events = Vec::new();
        while self.w.state.step < start + 32 {
            let (action, payload) = self.advance();
            match action {
                Some(Action::Read { key, .. }) if key == B39_EXPANDED_RULE => {
                    assert_eq!(
                        payload,
                        if events.is_empty() {
                            first.descriptor()
                        } else {
                            invalid.clone()
                        }
                    );
                    events.push("rule");
                }
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, B39_RUNTIME_PRODUCTION_INPUT);
                    assert_eq!(payload, original);
                    events.push("data");
                }
                Some(Action::Exec {
                    program_hash,
                    input,
                    ..
                }) => {
                    assert_eq!(events, ["rule", "data"]);
                    assert_eq!(program_hash, self.tool);
                    let mut expected = first.descriptor();
                    expected.push(0);
                    expected.extend(&original[..96]);
                    assert_eq!(input, expected);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&payload).unwrap(),
                        Value::Bytes(first.outputs(&original, 0, 12))
                    );
                    events.push("exec");
                    self.write(B39_EXPANDED_RULE, invalid.clone());
                }
                None => {}
                _ => panic!("unexpected invalid update action"),
            }
            if self.w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        assert_eq!(events, ["rule", "data", "exec", "data", "rule"]);
        self.check(vec![]);

        // A second activation must not fall back to the previously valid descriptor.
        let start = self.w.state.step;
        self.write("/self/active", self.root.as_bytes().to_vec());
        let mut reads = 0;
        while self.w.state.step < start + 32 {
            let (action, payload) = self.advance();
            match action {
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, B39_EXPANDED_RULE);
                    assert_eq!(payload, invalid);
                    reads += 1;
                }
                None => {}
                _ => panic!("invalid rule at entry must block execution"),
            }
            if self.w.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .is_some_and(|c| c.finished)
            {
                break;
            }
        }
        assert_eq!(reads, 1);
        self.check(vec![]);
    }
}

#[test]
fn s29_b39_depth_handoff_native_reject_and_restore_rules() {
    let mut short = Rule::First.descriptor();
    short.pop();
    let mut illegal = Rule::First.descriptor();
    illegal[9] = 4;
    for masked in [false, true] {
        let mut t = trial(masked, true);
        for invalid in [short.clone(), illegal.clone()] {
            let len = invalid.len();
            t.reject_update(invalid);
            let stale = t.round(
                Rule::First,
                Change::InteriorBit,
                !masked,
                Publication::AfterBatch(Rule::First),
            );
            assert_eq!(stale, 0);
            println!(
                "B39_RESTORE masked={masked} invalid_len={len} cumulative_A={} step={}",
                t.fees, t.w.state.step
            );
        }
    }
}

#[test]
fn s29_b39_depth_handoff_native_torn_rule_snapshot() {
    use Rule::{First, Length};
    for masked in [false, true] {
        let mut t = trial(masked, true);
        t.round(Length, Change::Same, true, Publication::BetweenReads(First));
        let original = original_input();
        let final_input = &t.w.state.objects[B39_RUNTIME_PRODUCTION_INPUT];
        assert_eq!(final_input.version, 1);
        assert_eq!(final_input.bytes[0], 99);
        assert_eq!(t.w.state.objects[B39_EXPANDED_RULE].version, 1);
        let Some(Value::Bytes(result)) = &t.w.state.organisms[&ORGANISM_ID].last_return else {
            unreachable!()
        };
        assert_eq!(*result, First.outputs(&original, 0, 24));
        for (rule, data) in [
            (Length, &original),
            (Length, &final_input.bytes),
            (First, &final_input.bytes),
        ] {
            assert_ne!(*result, rule.outputs(data, 0, 24));
        }
        println!(
            "B39_TORN masked={masked} observed=17 final=99 total_A={} step={}",
            t.fees, t.w.state.step
        );
    }
}

#[path = "b39_rule_pair.rs"]
mod pair;
