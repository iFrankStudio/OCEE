//! Development E001 boundary probe, not a protocol solver or a frozen S.
use ocee_organism_seeds::s14_transfer::s14_episode_transfer;
use ocee_organism_vm::{
    Block, Instruction, Op, Param, Program, Terminator, Type, Value, WorldCall,
};
use ocee_protocol_sim::Family;
use ocee_world_kernel::{
    hidden_compose, Action, Code, Config, NodeId, TransformTask, World, ORGANISM_ID,
};
use sha2::{Digest, Sha256};

const MODE: &str = "/self/g1-mode";
const TOOL: &str = "/self/tools/transform-v1";
const TASK: &str = "/public/E001/compose";
const RESULT: &str = "/self/results/transform-held-out";
const ACTIVE: &str = "/self/active";
const DISCOVERY: u64 = 40960;
const TRANSFER: u64 = 16384;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Group {
    A,
    B,
    C,
    D,
}
impl Group {
    fn mode(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C | Self::D => 2,
        }
    }
}

// The public agent draw is independent of examples and world outcomes.
// Rejection sampling leaves 14 equally sized sets of 18 indices.
fn draw(master: u64, episode: u8) -> u8 {
    for i in 0u32.. {
        let mut h = Sha256::new();
        h.update(b"G1a-agent-v1");
        h.update(master.to_le_bytes());
        h.update([episode]);
        h.update(i.to_le_bytes());
        if let Some(x) = h.finalize().iter().find(|&&x| x < 252) {
            return *x;
        }
    }
    unreachable!()
}
fn literal(x: &str) -> Op {
    Op::ConstBytes {
        hex: x.bytes().map(|b| format!("{b:02x}")).collect(),
    }
}
fn root() -> Program {
    let mut p = s14_episode_transfer();
    let blocks = &mut p.functions[0].blocks;
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let num = |id| Param { id, ty: Type::U32 };
    let ins = |id, op| Instruction { id, op };
    assert_eq!(blocks[0].id, "entry");
    blocks[0].id = "adaptive".into();
    let read = |key: &str, next: &str, args: Vec<u32>| {
        (
            vec![ins(90, literal(key))],
            Terminator::Yield {
                call: WorldCall::Read,
                args: vec![90],
                next: next.into(),
                next_args: args,
            },
        )
    };
    // Same control object shape in every group. ReadBinary prefixes a status byte.
    blocks.insert(
        0,
        Block {
            id: "entry".into(),
            params: vec![bytes(0)],
            instructions: vec![ins(1, literal(MODE))],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![1],
                next: "mode".into(),
                next_args: vec![0],
            },
        },
    );
    blocks.push(Block {
        id: "mode".into(),
        params: vec![bytes(0), bytes(1)],
        instructions: vec![
            ins(2, Op::ConstU32(1)),
            ins(3, Op::ConstU32(2)),
            ins(4, Op::ByteAt(1, 2)),
            ins(5, Op::EqU32(4, 3)),
            ins(6, Op::ByteAt(1, 3)),
        ],
        terminator: Terminator::Branch {
            condition: 5,
            if_true: "adaptive".into(),
            true_args: vec![0],
            if_false: "control".into(),
            false_args: vec![4, 6],
        },
    });
    let (instructions, terminator) = read(TASK, "control_task", vec![1, 2]);
    blocks.push(Block {
        id: "control".into(),
        params: vec![num(1), num(2)],
        instructions,
        terminator,
    });
    let parsed = blocks.iter().find(|b| b.id == "parse").unwrap();
    // Only the held-out input, grammar and skeleton. The controls never
    // inspect example labels, scores or a previous candidate.
    let mut ops: Vec<_> = parsed
        .instructions
        .iter()
        .filter(|i| matches!(i.id, 11 | 12 | 25..=28))
        .cloned()
        .collect();
    ops.extend([
        ins(30, Op::ConstU32(0)),
        ins(31, Op::EqU32(1, 30)),
        ins(32, Op::ConstU32(18)),
        ins(33, Op::Mod(2, 32)),
    ]);
    blocks.push(Block {
        id: "control_task".into(),
        params: vec![num(1), num(2), bytes(10)],
        instructions: ops,
        terminator: Terminator::Branch {
            condition: 31,
            if_true: "fixed".into(),
            true_args: vec![26],
            if_false: "random".into(),
            false_args: vec![33, 27, 28, 26],
        },
    });
    blocks.push(Block {
        id: "fixed".into(),
        params: vec![bytes(0)],
        instructions: vec![ins(1, Op::Len(0)), ins(2, Op::Add(1, 1))],
        terminator: Terminator::Return { value: 2 },
    });
    let mut random = blocks.iter().find(|b| b.id == "make").unwrap().clone();
    random.id = "random".into();
    random.params = vec![num(200), bytes(201), bytes(202), bytes(207)];
    let Terminator::Yield {
        next, next_args, ..
    } = &mut random.terminator
    else {
        unreachable!()
    };
    *next = "commit_random".into();
    *next_args = vec![228, 207];
    blocks.push(random);
    blocks.push(Block {
        id: "commit_random".into(),
        params: vec![bytes(1), bytes(2), bytes(3)],
        instructions: vec![],
        terminator: Terminator::Jump {
            target: "register".into(),
            args: vec![1, 2],
        },
    });
    // S14 normally stops at successful validation. Execute the stored
    // program on the new input as well, without host-side application.
    let reuse = blocks.iter_mut().find(|b| b.id == "reused").unwrap();
    (reuse.instructions, reuse.terminator) = read(TOOL, "lookup", vec![]);
    let (mut instructions, terminator) = read(TASK, "apply_again", vec![12]);
    instructions.extend([
        ins(11, literal("payload")),
        ins(12, Op::JsonFieldBytes(10, 11)),
    ]);
    blocks.push(Block {
        id: "lookup".into(),
        params: vec![bytes(10)],
        instructions,
        terminator,
    });
    blocks.push(Block {
        id: "apply_again".into(),
        params: vec![bytes(1), bytes(10)],
        instructions: vec![
            ins(11, literal("payload")),
            ins(12, Op::JsonFieldBytes(10, 11)),
            ins(25, literal("held_out_input")),
            ins(26, Op::JsonFieldBytes(12, 25)),
        ],
        terminator: Terminator::Jump {
            target: "apply".into(),
            args: vec![1, 26, 10],
        },
    });
    p.validate().unwrap();
    p
}

fn write(w: &mut World, key: &str, bytes: Vec<u8>) {
    let r = w.tick(Some(Action::Write {
        actor: ORGANISM_ID,
        key: key.into(),
        expected_version: None,
        bytes,
    }));
    assert_eq!(r.code, Code::Ok, "{key}");
}
fn gas(w: &World) -> u64 {
    w.audit
        .iter()
        .map(|e| e.result.gas_charged + e.result.vm_gas_charged)
        .sum()
}

fn version(hash: &str) -> String {
    format!("/self/versions/{hash}")
}

// Only a paid write in this episode or an unchanged, previously
// authenticated import can supply the selected program and pointer.
#[derive(Debug, PartialEq, Clone)]
struct Tool {
    hash: String,
    bytes: Vec<u8>,
}
fn export(w: &World, from: usize, imported: Option<&Tool>) -> Option<Tool> {
    let registry = w.state.objects.get(TOOL)?;
    let hash = std::str::from_utf8(&registry.bytes).ok()?;
    let key = version(hash);
    let tool = w.state.objects.get(&key)?;
    let program: Program = serde_json::from_slice(&tool.bytes).ok()?;
    if program.content_hash().ok()? != hash
        || program.canonical_bytes() != tool.bytes
        || tool.version != 0
        || tool.owner != ORGANISM_ID
        || registry.owner != ORGANISM_ID
    {
        return None;
    }
    let selected = Tool {
        hash: hash.into(),
        bytes: tool.bytes.clone(),
    };
    for (path, obj) in [(TOOL, registry), (key.as_str(), tool)] {
        let paid = w.audit.iter().enumerate().any(|(index, e)| {
            let origin = if index < from {
                imported == Some(&selected) && obj.version == 0
            } else {
                e.result.vm_gas_charged > 0
            };
            origin
                && e.result.code == Code::Ok
                && matches!(&e.action,
            Some(Action::Write{actor:ORGANISM_ID,key,bytes,..}) if key==path && bytes==&obj.bytes)
        });
        if !paid {
            return None;
        }
    }
    Some(selected)
}

struct Run {
    world: World,
    start: usize,
    fresh: String,
    correct: bool,
    import: u64,
    storage: u64,
    tool: Option<Tool>,
    phase: u8,
    group: Group,
}
fn episode(group: Group, seed: u64, donor: Option<&Run>, perturb: bool) -> Run {
    run(group, Family::P0, seed, donor, perturb, None, false)
}

fn run(
    group: Group,
    family: Family,
    seed: u64,
    donor: Option<&Run>,
    perturb: bool,
    input: Option<&[u8]>,
    sham: bool,
) -> Run {
    let program = root();
    let h = program.content_hash().unwrap();
    let mut w = World::with_protocol(
        Config {
            seed,
            ..Config::default()
        },
        family,
        seed,
    );
    let fresh = w.state_hash();
    let phase = donor.map_or(0, |r| {
        assert_eq!(group, r.group);
        r.phase + 1
    });
    write(&mut w, &version(&h), program.canonical_bytes());
    write(&mut w, ACTIVE, h.clone().into_bytes());
    write(&mut w, MODE, vec![group.mode(), draw(7, phase)]);
    let before = gas(&w);
    let mut allowed = vec![version(&h), ACTIVE.into(), MODE.into()];

    let mut inherited = None;
    if let (Group::D, Some(old)) = (group, donor) {
        let tool = old.tool.as_ref().expect("D needs a VM-created tool");
        let pointer = if sham {
            "/self/tools/transform-v0"
        } else {
            TOOL
        };
        write(&mut w, &version(&tool.hash), tool.bytes.clone());
        write(&mut w, pointer, tool.hash.as_bytes().to_vec());
        allowed.extend([version(&tool.hash), pointer.into()]);
        inherited = Some(tool);
    }
    let import = gas(&w) - before;
    assert_eq!(import > 0, group == Group::D && donor.is_some());
    let start = w.audit.len();
    assert_eq!(start, allowed.len());
    for key in w.state.objects.keys().filter(|k| k.starts_with("/self/")) {
        assert!(allowed.contains(key));
    }
    for key in &allowed {
        assert_eq!(w.state.objects[key].owner, ORGANISM_ID);
    }
    assert!(
        w.state.mailboxes.is_empty()
            && w.state.service_events.is_empty()
            && w.state.pending_deliveries.is_empty()
    );
    let host = &w.state.organisms[&ORGANISM_ID];
    assert!(
        host.vm_continuation.is_none()
            && host.pending_feedback.is_none()
            && host.last_return.is_none()
            && host.local_wait.is_none()
    );
    let storage = host.storage_used;
    let balance = w.state.nodes[&NodeId::A].gas_available;
    assert_eq!(balance, w.state.config.a_gas_per_epoch - gas(&w));
    let mut task: TransformTask = serde_json::from_slice(&w.state.objects[TASK].bytes).unwrap();
    if perturb {
        for example in &mut task.examples {
            example.output ^= 1;
        }
    }
    if let Some(input) = input {
        task.held_out_input = input.to_vec();
    }
    if input.is_some() || perturb {
        w.state.objects.get_mut(TASK).unwrap().bytes = serde_json::to_vec(&task).unwrap();
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let limit = if phase == 0 { DISCOVERY } else { TRANSFER };
    while w.state.step < limit {
        let r = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(r, replay.tick_autonomous(ORGANISM_ID));
        assert!(
            !matches!(r.code, Code::InvalidCode | Code::Denied),
            "{group:?} step {}",
            w.state.step
        );
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert_eq!(w, replay);
    assert!(matches!(&w.audit[start].action,Some(Action::Read{key,..}) if key==MODE));
    assert_eq!(w.state.objects[ACTIVE].bytes, h.as_bytes());
    let ret = &w.state.organisms[&ORGANISM_ID].last_return;
    let output = if group == Group::A {
        assert!(!w.state.objects.contains_key(TOOL));
        let Some(Value::U32(x)) = ret else {
            panic!("fixed did not return")
        };
        *x
    } else {
        assert_eq!(
            ret,
            &Some(Value::U32(1)),
            "{group:?} seed {seed} step {}",
            w.state.step
        );
        let receipt: ocee_world_kernel::ActionResult =
            serde_json::from_slice(&w.state.objects[RESULT].bytes).unwrap();
        assert_eq!(receipt.code, Code::Ok);
        let Value::U32(x) = serde_json::from_slice(&receipt.payload).unwrap() else {
            panic!("bad result")
        };
        x
    };
    if group == Group::B {
        assert_eq!(
            output,
            hidden_compose(draw(7, phase) as u64, &task.held_out_input)
        );
    }
    let tool = if group == Group::D {
        Some(export(&w, start, inherited).expect("invalid transfer provenance"))
    } else {
        None
    };
    let correct = output == hidden_compose(seed, &task.held_out_input);
    let chosen = w
        .state
        .objects
        .get(TOOL)
        .map(|o| std::str::from_utf8(&o.bytes).unwrap())
        .unwrap_or("-");
    println!("PAIR phase={phase} sham={sham} group={group:?} seed={seed} perturb={perturb} root={h} mode={} first=mode storage={storage} balance={balance} import={import} ticks={} gas={} tool={chosen} output={output} correct={correct}",group.mode(),w.state.step,gas(&w));
    Run {
        world: w,
        start,
        fresh,
        correct,
        import,
        storage,
        tool,
        phase,
        group,
    }
}

#[test]
fn paired_boundary() {
    let mut baseline = None;
    let mut cd = None;
    for group in [Group::A, Group::B, Group::C, Group::D] {
        let first = episode(group, 7, None, false);
        let second = episode(group, 25, Some(&first), false);
        let pair = (first.fresh.clone(), second.fresh.clone());
        assert_ne!(pair.0, pair.1);
        assert_eq!(baseline.get_or_insert(pair.clone()), &pair);
        if matches!(group, Group::C | Group::D) {
            assert!(first.correct && second.correct);
            let hash = first.world.state_hash();
            assert_eq!(cd.get_or_insert(hash.clone()), &hash);
            if group == Group::D {
                assert!(second.import > 0);
                assert_eq!(
                    first.world.state.objects[TOOL],
                    second.world.state.objects[TOOL]
                );
                assert!(!second.world.audit[second.start..].iter().any(|e|matches!(&e.action,Some(Action::Write{key,..}) if key==TOOL || key.starts_with("/self/versions/"))));
            }
        }
    }
}
#[test]
fn random_draw_is_label_blind() {
    let a = episode(Group::B, 7, None, false);
    let b = episode(Group::B, 7, None, true);
    assert_ne!(a.world.state.objects[TASK], b.world.state.objects[TASK]);
    assert_eq!(a.world.state.objects[TOOL], b.world.state.objects[TOOL]);
    assert_eq!(a.world.state.objects[RESULT], b.world.state.objects[RESULT]);
}

#[test]
fn four_stage_reuse_and_repair() {
    let mut reference = None;
    for group in [Group::A, Group::B, Group::C, Group::D] {
        let first = episode(group, 7, None, false);
        let second = run(
            group,
            Family::P0,
            25,
            Some(&first),
            false,
            Some(&[5, 9, 3, 1]),
            false,
        );
        let third = run(
            group,
            Family::P1,
            8,
            Some(&second),
            false,
            Some(&[6, 2, 7]),
            false,
        );
        let fourth = run(
            group,
            Family::P2,
            26,
            Some(&third),
            false,
            Some(&[17, 4, 2, 1, 9]),
            false,
        );
        let chain = [&first, &second, &third, &fourth];
        let states = chain.map(|r| r.fresh.clone());
        assert_eq!(reference.get_or_insert(states.clone()), &states);
        if matches!(group, Group::C | Group::D) {
            for run in chain {
                assert!(run.correct);
                let w = &run.world;
                let task: TransformTask =
                    serde_json::from_slice(&w.state.objects[TASK].bytes).unwrap();
                let hash = &w.state.objects[TOOL].bytes;
                assert!(w.audit[run.start..].iter().any(
                    |event| matches!(&event.action,Some(Action::Exec{program_hash,input,..})
                    if program_hash.as_bytes()==hash && input==&task.held_out_input)
                        && event.result.code == Code::Ok
                ));
            }
        }
        if group == Group::D {
            assert_eq!(first.tool, second.tool);
            assert_ne!(second.tool, third.tool);
            assert_eq!(third.world.state.objects[TOOL].version, 1);
            assert_eq!(third.tool, fourth.tool);
            assert_eq!(fourth.world.state.objects[TOOL].version, 0);
            assert!(!fourth
                .world
                .state
                .objects
                .contains_key(&version(&first.tool.as_ref().unwrap().hash)));
            let sham = run(
                group,
                Family::P0,
                25,
                Some(&first),
                false,
                Some(&[5, 9, 3, 1]),
                true,
            );
            assert_eq!((sham.import, sham.storage), (second.import, second.storage));
            assert_eq!(
                sham.world.state.objects[TASK],
                second.world.state.objects[TASK]
            );
            assert_eq!(sham.correct, second.correct);
            assert_eq!(sham.tool, second.tool);
            assert!(export(&sham.world, sham.start, None).is_none());
            let mut missing = sham.world.clone();
            missing
                .audit
                .retain(|e| !matches!(&e.action,Some(Action::Write{key,..}) if key==TOOL));
            assert!(export(&missing, sham.start, first.tool.as_ref()).is_none());
            assert!(gas(&sham.world) > gas(&second.world));
        }
    }
}
