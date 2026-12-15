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
    run::<false>(group, Family::P0, seed, donor, perturb, None, false)
}

fn run<const REMOTE: bool>(
    group: Group,
    family: Family,
    seed: u64,
    donor: Option<&Run>,
    perturb: bool,
    input: Option<&[u8]>,
    sham: bool,
) -> Run {
    let program = if REMOTE { remote_root() } else { root() };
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
        if REMOTE {
            verify_remote(&w)
        } else {
            *x
        }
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
    if REMOTE {
        assert_eq!(ret, &Some(Value::U32(1)));
        if group != Group::A {
            assert_eq!(output, verify_remote(&w));
        }
    }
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
        let second = run::<false>(
            group,
            Family::P0,
            25,
            Some(&first),
            false,
            Some(&[5, 9, 3, 1]),
            false,
        );
        let third = run::<false>(
            group,
            Family::P1,
            8,
            Some(&second),
            false,
            Some(&[6, 2, 7]),
            false,
        );
        let fourth = run::<false>(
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
            let sham = run::<false>(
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

// S22 only receives the job assembled by the active VM. In particular,
// the evaluator never writes an operand or supplies a protocol answer.
const JOB: &str = "/self/g1-fold";
fn remote_root() -> Program {
    use ocee_organism_seeds::s22_p2_remote::s22_p2_discover_and_execute;
    let mut p = root();
    let blocks = &mut p.functions[0].blocks;
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let n = |id| Param { id, ty: Type::U32 };
    let op = |id, op| Instruction { id, op };
    for block in blocks.iter_mut() {
        match block.id.as_str() {
            "fixed" => {
                block.terminator = Terminator::Jump {
                    target: "pack".into(),
                    args: vec![2],
                }
            }
            "save" => {
                block.instructions.extend([
                    op(1203, literal("payload")),
                    op(1204, Op::JsonFieldBytes(1200, 1203)),
                    op(1205, literal("U32")),
                    op(1206, Op::JsonFieldU32(1204, 1205)),
                ]);
                let Terminator::Yield { next_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                next_args.push(1206);
            }
            "done" => {
                block.params.insert(0, n(1));
                block.instructions.clear();
                block.terminator = Terminator::Jump {
                    target: "pack".into(),
                    args: vec![1],
                };
            }
            _ => (),
        }
    }
    blocks.push(Block {
        id: "pack".into(),
        params: vec![n(1)],
        instructions: vec![
            op(2, Op::PackU16Le(1)),
            op(3, Op::ConstU32(65536)),
            op(4, Op::Div(1, 3)),
            op(5, Op::PackU16Le(4)),
            op(6, Op::Concat(2, 5)),
            op(7, literal("/public/E001/job0")),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Read,
            args: vec![7],
            next: "assemble".into(),
            next_args: vec![6],
        },
    });
    blocks.push(Block {
        id: "assemble".into(),
        params: vec![b(1), b(2)],
        instructions: vec![
            op(3, literal("payload")),
            op(4, Op::JsonFieldBytes(2, 3)),
            op(5, literal("values_le")),
            op(6, Op::JsonFieldBytes(4, 5)),
            op(7, Op::Concat(6, 1)),
            op(8, Op::ConstU32(4)),
            op(9, Op::PackU16Le(8)),
            op(10, Op::Concat(9, 7)),
            op(11, literal(JOB)),
            op(12, Op::ConstU32(u32::MAX)),
        ],
        terminator: Terminator::Yield {
            call: WorldCall::Write,
            args: vec![11, 10, 12],
            next: "remote".into(),
            next_args: vec![],
        },
    });
    // Carry the exact frame until SEND is accepted. A rejected Gas
    // attempt has not enqueued anything. Never retry accepted work.
    let frame = || vec![b(600), n(601), n(602), b(645)];
    let carry = || vec![600, 601, 602, 645];
    blocks.push(Block {
        id: "sent".into(),
        params: vec![b(600), n(601), n(602), b(645), b(603)],
        instructions: vec![
            op(1, literal("code")),
            op(2, Op::JsonFieldString(603, 1)),
            op(3, literal("Gas")),
            op(4, Op::EqBytes(2, 3)),
        ],
        terminator: Terminator::Branch {
            condition: 4,
            if_true: "resend".into(),
            true_args: carry(),
            if_false: "s22_wait1".into(),
            false_args: vec![600, 601, 602, 603],
        },
    });
    blocks.push(Block {
        id: "resend".into(),
        params: frame(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 16,
            body: "retry_frame".into(),
            body_args: carry(),
            done: "failed".into(),
            done_args: vec![],
        },
    });
    blocks.push(Block {
        id: "retry_frame".into(),
        params: frame(),
        instructions: vec![],
        terminator: Terminator::Yield {
            call: WorldCall::Send,
            args: vec![645],
            next: "sent".into(),
            next_args: carry(),
        },
    });
    let mut remote = s22_p2_discover_and_execute();
    // S21 unrolls five identical classifiers. Its accumulated physical
    // order has exactly one byte per processed tag, hence the next index.
    let classifier = remote.functions[0]
        .blocks
        .iter()
        .find(|b| b.id == "stage0")
        .unwrap();
    let regs: Vec<_> = classifier.params.iter().map(|p| p.id).collect();
    blocks.push(Block {
        id: "stage0".into(),
        params: classifier.params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 5,
            body: "classify".into(),
            body_args: regs.clone(),
            done: "verify_checksum".into(),
            done_args: regs,
        },
    });
    for mut block in remote.functions[0].blocks.drain(..) {
        if block.id.starts_with("stage") && !block.id.starts_with("stage0") {
            continue;
        }
        if block.id == "stage0" {
            block.id = "classify".into();
            block.instructions[0].op = Op::Len(1010);
        }
        if block.id.starts_with("stage0_store_") {
            let Terminator::Jump { target, .. } = &mut block.terminator else {
                unreachable!()
            };
            assert_eq!(target, "stage1");
            *target = "stage0".into();
        }
        if let Terminator::Yield {
            call: WorldCall::Send,
            next,
            next_args,
            ..
        } = &mut block.terminator
        {
            assert_eq!(next, "s22_wait1");
            *next = "sent".into();
            *next_args = carry();
        }
        match block.id.as_str() {
            "entry" => block.id = "remote".into(),
            "s22_read_job" => block.instructions[0].op = literal(JOB),
            "s22_job_send" => {
                block
                    .instructions
                    .retain(|i| matches!(i.id, 671 | 672 | 677));
                let Terminator::Jump { args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                assert_eq!(args[3], 676);
                args[3] = 672;
            }
            _ => (),
        }
        blocks.push(block);
    }
    p.validate().unwrap();
    p
}

fn verify_remote(w: &World) -> u32 {
    verify_family(w,"/self/results/p2-job0/value_le")
}
fn verify_family(w: &World, key: &str) -> u32 {
    let mut pending = None;
    let mut retries = 0;
    for e in &w.audit {
        if let Some(Action::Send { bytes, .. }) = &e.action {
            if let Some(old) = pending.take() {
                assert_eq!(bytes, old);
            }
            if e.result.code == Code::Gas {
                pending = Some(bytes);
                retries += 1;
            }
        }
    }
    assert!(pending.is_none() && retries <= 16);
    println!("SEND retries={retries}");
    verify_result(w, key)
}

fn verify_result(w: &World, key: &str) -> u32 {
    use ocee_protocol_sim::{FrameKind, Operation};
    let job: ocee_world_kernel::WorkItem =
        serde_json::from_slice(&w.state.objects["/public/E001/job0"].bytes).unwrap();
    let service = w.state.protocol_service.as_ref().unwrap();
    let requests: Vec<_> = w
        .audit
        .iter()
        .filter_map(|event| {
            if let Some(Action::Send {
                bytes,
                destination: NodeId::C,
                ..
            }) = &event.action
            {
                if event.result.code == Code::Gas {
                    return None;
                }
                assert_eq!(event.result.code, Code::Ok);
                service.protocol.decode(bytes).ok()
            } else {
                None
            }
        })
        .filter(|d| {
            d.kind == FrameKind::Request
                && d.operation == Operation::RemoteEval
                && d.body.len() == 18
        })
        .collect();
    assert_eq!(requests.len(), 1);
    let body = &requests[0].body;
    assert_eq!(body, &w.state.objects[JOB].bytes);
    assert_eq!(body[..2], [4, 0]);
    assert_eq!(body[2..14], job.values_le);
    let operand = u32::from_le_bytes(body[14..].try_into().unwrap());
    let expected = job
        .values
        .iter()
        .copied()
        .chain([operand])
        .enumerate()
        .fold(0u32, |s, (i, v)| s.wrapping_add(v.rotate_left(i as u32)));
    let answer = &w.state.objects[key].bytes;
    assert_eq!(answer, &expected.to_le_bytes());
    let billed: u64 = w.state.service_events.iter().map(|e| e.b_gas_charged).sum();
    assert_eq!(billed, 24);
    println!(
        "REMOTE seed={} fourth={operand} answer={expected} B={billed}",
        w.state.config.seed
    );
    operand
}

#[test]
fn remote_pair() {
    let workers = [Group::D, Group::C, Group::B, Group::A].map(|group| {
        std::thread::spawn(move || {
            let first = run::<true>(group, Family::P2, 7, None, false, None, false);
            let next = run::<true>(
                group,
                Family::P2,
                25,
                Some(&first),
                false,
                Some(&[5, 9, 3, 1]),
                false,
            );
            let pair = (first.fresh.clone(), next.fresh.clone());

            if matches!(group, Group::C | Group::D) {
                assert!(first.correct && next.correct);
            }
            if group == Group::D {
                assert_eq!(first.tool, next.tool);
                let sham = run::<true>(group,Family::P2,25,Some(&first),false,Some(&[5,9,3,1]),true);
                assert_eq!((sham.import,sham.storage),(next.import,next.storage));
                assert_eq!(sham.fresh,next.fresh);
                assert_eq!(sham.world.state.objects[TASK],next.world.state.objects[TASK]);
                assert_eq!(sham.tool,next.tool);
                assert!(sham.correct);
                for r in [&first,&next,&sham] {
                    let task:TransformTask=serde_json::from_slice(&r.world.state.objects[TASK].bytes).unwrap();
                    let hash=&r.tool.as_ref().unwrap().hash;
                    assert!(r.world.audit[r.start..].iter().any(|e|matches!(&e.action,Some(Action::Exec{program_hash,input,..}) if program_hash==hash && input==&task.held_out_input) && e.result.code==Code::Ok));
                }
            }
            pair
        })
    });
    let pairs = workers.map(|w| w.join());
    let pairs = pairs.map(|r| r.unwrap());
    assert!(pairs.iter().all(|p| p == &pairs[0]));
}

// Synthetic continuation, real SEND receipts. Separate from the paired worlds.
#[test]
fn rejected_send_retries_exact_bytes_until_accepted_or_capped() {
    check_send_retries(
        remote_root(),
        "sent",
        vec![Value::Bytes(vec![]), Value::U32(16), Value::U32(2)],
    );
}

fn check_send_retries(p: Program, next: &str, mut forwarded: Vec<Value>) {
    use ocee_organism_vm::{AwaitFeedback, Continuation, SliceResult};
    let frame = Value::Bytes(vec![0, 255, 7]);
    let mut vm = Continuation::start(&p, vec![]).unwrap();
    forwarded.push(frame.clone());
    vm.awaiting = Some(AwaitFeedback {
        next: next.into(),
        forwarded,
    });
    for epoch_length in [17, 18] {
        let mut w = World::new(Config {
            epoch_length,
            a_gas_per_epoch: 3,
            ..Config::default()
        });
        let mut state = vm.clone();
        let send = |w: &mut World, bytes| {
            w.tick(Some(Action::Send {
                actor: ORGANISM_ID,
                destination: NodeId::C,
                bytes,
            }))
        };
        assert_eq!(send(&mut w, vec![1]).code, Code::Ok);
        let mut next = frame.clone();
        for step in 1..=17 {
            assert_eq!(next, frame);
            let Value::Bytes(bytes) = next.clone() else {
                unreachable!()
            };
            let receipt = send(&mut w, bytes);
            assert_eq!(
                receipt.code,
                if step == epoch_length {
                    Code::Ok
                } else {
                    Code::Gas
                }
            );
            let result = state
                .resume(&p, Some(serde_json::to_vec(&receipt).unwrap()), 1000)
                .unwrap();
            if step < 17 {
                let SliceResult::Yielded {
                    call: WorldCall::Send,
                    args,
                    ..
                } = result
                else {
                    panic!("expected retry")
                };
                assert_eq!(args.len(), 1);
                next = args[0].clone();
            } else if step == epoch_length {
                assert!(matches!(
                    result,
                    SliceResult::Yielded {
                        call: WorldCall::Observe,
                        ..
                    }
                ));
            } else {
                assert!(matches!(
                    result,
                    SliceResult::Returned {
                        output: Value::U32(0),
                        ..
                    }
                ));
            }
        }
    }
}

#[path = "g1_boundary/protocol.rs"]
mod protocol;

#[path = "g1_boundary/priors.rs"]
mod priors;
