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
        }
        x
    }
}

struct Trial {
    w: World,
    replay: World,
    fees: u64,
    tool: String,
    root: String,
}

impl Trial {
    fn install(root: Program, tool: Program) -> Self {
        let w = World::new(Config {
            seed: 129,
            epoch_length: 256,
            a_gas_per_epoch: 30000,
            ..Config::default()
        });
        let replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut t = Self {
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
        let t = self.w.tick(Some(a.clone()));
        assert_eq!(t, self.replay.tick(Some(a)));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.a_credited, 0);
        self.fees += t.gas_charged + t.vm_gas_charged;
    }

    fn check(&self, expected: Vec<u8>) {
        let host = &self.w.state.organisms[&ORGANISM_ID];
        assert!(host.vm_continuation.as_ref().is_some_and(|c| c.finished));
        assert_eq!(host.last_return, Some(Value::Bytes(expected)));
        assert_eq!(host.active_program_hash.as_ref(), Some(&self.root));
        assert!(self.w.state.step < 256);
        assert_eq!(
            self.w.state.nodes[&NodeId::A].gas_available,
            30000 - self.fees
        );
        assert_eq!(self.w.snapshot_json(), self.replay.snapshot_json());
        assert_eq!(self.w.audit, self.replay.audit);
    }

    fn round(&mut self, rule: Rule, change: Change, repair: bool) {
        let start = self.w.state.step;
        let original = (0..192usize)
            .map(|k| ((k * 31 + 17 + k / 10) % 256) as u8)
            .collect::<Vec<_>>();
        let update = change.apply(&original);
        self.write(B39_EXPANDED_RULE, rule.descriptor());
        self.write(B39_RUNTIME_PRODUCTION_INPUT, original.clone());
        self.write("/self/active", self.root.as_bytes().to_vec());
        let mut rules = 0;
        let mut reads = 0;
        let mut offsets = vec![];
        while self.w.state.step < start + 32 {
            let t = self.w.tick_autonomous(ORGANISM_ID);
            assert_eq!(t, self.replay.tick_autonomous(ORGANISM_ID));
            assert_eq!(t.code, Code::Ok);
            assert_eq!(t.a_credited, 0);
            self.fees += t.gas_charged + t.vm_gas_charged;
            match self.w.audit.last().unwrap().action.clone() {
                Some(Action::Read { key, .. }) if key == B39_EXPANDED_RULE => {
                    assert_eq!((rules, reads), (0, 0));
                    assert_eq!(t.payload, rule.descriptor());
                    rules += 1;
                }
                Some(Action::Read { key, .. }) => {
                    assert_eq!(key, B39_RUNTIME_PRODUCTION_INPUT);
                    assert_eq!(rules, 1);
                    assert_eq!(reads, offsets.len());
                    assert!(reads < 2);
                    assert_eq!(&t.payload, if reads == 0 { &original } else { &update });
                    reads += 1;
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
                    let mut expected = rule.descriptor();
                    expected.push(offset as u8);
                    expected.extend(&data[..offset + 96]);
                    assert_eq!(input, expected);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&t.payload).unwrap(),
                        Value::Bytes(rule.outputs(data, offset, 12))
                    );
                    offsets.push(offset);
                    if first {
                        self.write(B39_RUNTIME_PRODUCTION_INPUT, update.clone());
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
        assert_eq!((rules, reads), (1, 2));
        assert_eq!(offsets, if repair { vec![0, 0, 96] } else { vec![0, 96] });
        self.check(rule.outputs(&update, 0, 24));
    }
}

fn trial(masked: bool) -> Trial {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let root = b39_runtime_repair_root(&tool.content_hash().unwrap(), masked);
    Trial::install(root, tool)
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
    let original = (0..192usize)
        .map(|k| ((k * 31 + 17 + k / 10) % 256) as u8)
        .collect::<Vec<_>>();
    for masked in [false, true] {
        let mut t = trial(masked);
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
            t.round(rule, change, repair);
            assert_eq!(t.w.state.objects[B39_EXPANDED_RULE].version, round as u64);
            println!("B39_SWITCH masked={masked} round={round} rule={rule:?} change={change:?} repair={repair} cumulative_A={} step={}",t.fees,t.w.state.step);
        }
        assert_eq!((missed, extra), (3, 3));
    }
}
