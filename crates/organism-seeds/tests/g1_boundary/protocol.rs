//! Protocol comparison for the development bundle, not a frozen initial S.
use super::*;
#[path = "observed.rs"]
mod observed;
#[path = "pressure.rs"]
mod pressure;
const COMPLETION: &str = "/self/results/p1-job0/completion";
const VERSION_VALUE: &str = "/self/results/p1-job0/generation-value";
const RESULT_KEY: &str = "/self/results/p1-job0/value_le";
const PENDING: &str = "/self/results/p1-job0/pending";
const P1_ACK: &str = "/self/results/p1-remote-eval-ack";
use ocee_organism_seeds::{
    s18_p1_vm::s18_p1_discover_and_invoke, s26_dispatch::s26_shared_bundle_router,
};
use pressure::{Pressure, Variant};

fn settings(group: Group, phase: u8) -> Vec<u8> {
    let mut flags = vec![group.mode(), draw(7, phase)];
    if group != Group::B {
        flags.extend([16, 17]);
        return flags;
    }
    for counter in 0u32.. {
        let mut h = Sha256::new();
        h.update(b"G1e-protocol-agent-v1");
        h.update(7u64.to_le_bytes());
        h.update([phase]);
        h.update(counter.to_le_bytes());
        for x in h.finalize() {
            let op = 16 + x % 112;
            if x < 224 && !flags[2..].contains(&op) {
                flags.push(op);
            }
            if flags.len() == 4 {
                return flags;
            }
        }
    }
    unreachable!()
}

// Replace each scan entry with a metered policy read. Original bounded
// loops still cap both searches. Only adaptive arms may use an increment.
fn gate(p: &mut Program, scan: &str, index: u32, failed: &str) {
    let blocks = &mut p.functions[0].blocks;
    let old = blocks.iter_mut().find(|b| b.id == scan).unwrap();
    let params = old.params.clone();
    let args: Vec<_> = params.iter().map(|p| p.id).collect();
    let run = format!("{scan}_allowed");
    old.id = run.clone();
    let check = format!("{scan}_check");
    let fixed = format!("{scan}_precommitted");
    let ins = |id, op| Instruction { id, op };
    blocks.push(Block {
        id: scan.into(),
        params: params.clone(),
        instructions: vec![ins(8000, literal(MODE))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![8000],
            next: check.clone(),
            next_args: args.clone(),
        },
    });
    let mut incoming = params.clone();
    incoming.push(Param {
        id: 8000,
        ty: Type::Bytes,
    });
    let mut selected = args.clone();
    let candidate = selected.last_mut().unwrap();
    let cursor = *candidate;
    *candidate = 8007;
    let mut carry = args.clone();
    carry.push(8000);
    blocks.push(Block {
        id: check,
        params: incoming.clone(),
        instructions: vec![
            ins(8001, Op::ConstU32(1)),
            ins(8002, Op::ByteAt(8000, 8001)),
            ins(8003, Op::ConstU32(2)),
            ins(8004, Op::EqU32(8002, 8003)),
        ],
        terminator: Terminator::Branch {
            condition: 8004,
            if_true: run.clone(),
            true_args: args,
            if_false: fixed.clone(),
            false_args: carry,
        },
    });
    blocks.push(Block {
        id: fixed,
        params: incoming,
        instructions: vec![
            ins(8005, Op::ConstU32(16)),
            ins(8006, Op::EqU32(cursor, 8005)),
            ins(8008, Op::ConstU32(index)),
            ins(8007, Op::ByteAt(8000, 8008)),
        ],
        terminator: Terminator::Branch {
            condition: 8006,
            if_true: run,
            true_args: selected,
            if_false: failed.into(),
            false_args: vec![],
        },
    });
}

struct Bundle {
    programs: [Program; 3],
    hashes: [String; 3],
}
impl Bundle {
    fn new() -> Self {
        let mut p1 = s18_p1_discover_and_invoke();
        for block in &mut p1.functions[0].blocks {
            if block.id == "read_job" {
                block.instructions[0].op = literal(JOB);
            }
            if block.id == "build_eval" {
                block.instructions.retain(|i| !matches!(i.id, 166..=169));
                for i in &mut block.instructions {
                    match i.id {
                        175 => i.op = Op::ConstU32(22),
                        180 => i.op = Op::Concat(179, 165),
                        _ => (),
                    }
                }
            }
        }
        gate(&mut p1, "scan", 3, "failure");
        gate(&mut p1, "result_scan", 4, "failure");
        // Split G1d at the prepared job boundary. S26 chooses only between
        // the two immutable, equally charged entry points.
        let mut root = remote_root();
        let mut p2 = root.clone();
        let blocks = &mut root.functions[0].blocks;
        let cut = blocks.iter().position(|b| b.id == "sent").unwrap();
        let mut specialist = blocks.split_off(cut);
        let entry = specialist.iter().position(|b| b.id == "remote").unwrap();
        specialist.swap(0, entry);
        p2.functions[0].blocks = specialist;
        gate(&mut p2, "s22_remote_scan", 3, "failed");
        gate(&mut p2, "s22_result_scan", 4, "failed");
        let mut router =
            s26_shared_bundle_router(&p1.content_hash().unwrap(), &p2.content_hash().unwrap());
        let entry = &mut router.functions[0].blocks[0];
        entry.id = "remote".into();
        blocks.append(&mut router.functions[0].blocks);
        let programs = [root, p1, p2];
        let hashes = programs.each_ref().map(|p| p.content_hash().unwrap());
        Self { programs, hashes }
    }
}
// Parse only public framing for the candidate guard. Never consult the
// service decoder, private tag assignments or correctness to grant a send.
fn opcode(wire: &[u8], roles: Option<&[u8]>) -> Option<u8> {
    if let Some(tags) = roles {
        let offset = if tags.len() == 11 {
            6
        } else {
            tags.len().checked_sub(7)?
        };
        let mut tail = wire.get(offset..)?;
        while !tail.is_empty() {
            let n = u16::from_be_bytes(tail.get(1..3)?.try_into().ok()?) as usize;
            if tail[0] == *tags.get(2)? && n == 1 {
                return tail.get(3).copied();
            }
            tail = tail.get(3 + n..)?;
        }
        None
    } else {
        if wire.len() < 4 || wire.first() != wire.last() {
            return None;
        }
        // Neither position is privileged. A request has one zero kind
        // and one nonzero candidate. Only decode the two header bytes.
        let mut data = wire[1..wire.len() - 1].iter().copied();
        let mut field = || match data.next()? {
            0x7d => {
                let value = data.next()? ^ 0x20;
                (value == wire[0] || value == 0x7d).then_some(value)
            }
            value => (value != wire[0]).then_some(value),
        };
        match (field()?, field()?) {
            (0, op) | (op, 0) if op != 0 => Some(op),
            _ => None,
        }
    }
}

const ROLES: &str = "/self/discoveries/p2-tlv-roles";
// Host-side authorization is bound to the episode's paid boot record.
// No secret, seed or audit hash enters the organism. An exact snapshot
// replay deliberately retains the same authority.
struct Permit {
    group: Group,
    position: usize,
    record: String,
}
impl Permit {
    fn issue(w: &World, group: Group) -> Self {
        let position = w.audit.len() - 1;
        Self {
            group,
            position,
            record: w.audit[position].record_hash.clone(),
        }
    }
    fn accepts(&self, w: &World, group: Group) -> bool {
        self.group == group
            && w.audit
                .get(self.position)
                .is_some_and(|r| r.record_hash == self.record)
    }
}

const DEFERRED: &str = "/self/discoveries/p1-operation-candidate";

struct Policy<'a> {
    bundle: &'a Bundle,
    group: Group,
    flags: Vec<u8>,
}
impl Policy<'_> {
    fn completion_enabled(&self, active: &[u8]) -> bool {
        self.group.mode() == 2
            && active == self.bundle.hashes[1].as_bytes()
            && self.bundle.programs[1].functions[0]
                .blocks
                .iter()
                .any(|b| b.id == "read_completion")
    }
    fn allows(
        &self,
        active: &[u8],
        roles: Option<&[u8]>,
        tool: Option<&[u8]>,
        versions: usize,
        ack: bool,
        a: &Action,
    ) -> bool {
        let initial = active == self.bundle.hashes[0].as_bytes();
        let p2 = active == self.bundle.hashes[2].as_bytes();
        if !initial && !p2 && active != self.bundle.hashes[1].as_bytes() {
            return false;
        }
        match a {
            Action::Read { key, .. } | Action::Write { key, .. } if key == VERSION_VALUE => {
                self.completion_enabled(active)
                    && self.bundle.programs[1].functions[0]
                        .blocks
                        .iter()
                        .any(|b| b.id == "repair_value")
            }
            Action::Read { key, .. } if key == RESULT_KEY => self.completion_enabled(active),
            Action::Read { key, .. } | Action::Write { key, .. } if key == COMPLETION => {
                self.completion_enabled(active)
            }
            Action::Read { key, .. } | Action::Write { key, .. } if key == PENDING => {
                !initial
                    && !p2
                    && self.group.mode() == 2
                    && self.bundle.programs[1].functions[0]
                        .blocks
                        .iter()
                        .any(|b| b.id == "save_pending")
            }
            Action::Read { key, .. } if key == P1_ACK => {
                !initial
                    && !p2
                    && self.group.mode() == 2
                    && self.bundle.programs[1].functions[0]
                        .blocks
                        .iter()
                        .any(|b| b.id == "read_ack")
            }
            Action::Read { key, .. } if key == DEFERRED => {
                !initial && !p2 && self.group.mode() == 2
            }
            Action::Read { key, .. } => matches!(
                key.as_str(),
                MODE | TASK
                    | TOOL
                    | JOB
                    | "/self/discoveries/framing-family"
                    | "/public/C/hello"
                    | "/public/E001/job0"
            ),
            Action::Observe { .. } | Action::Receive { .. } => !initial,
            Action::Send {
                destination: NodeId::C,
                bytes,
                ..
            } if !initial => {
                if self.group.mode() == 2 {
                    return true;
                }
                let roles = if p2 {
                    if roles.is_none() {
                        return false;
                    }
                    roles
                } else {
                    None
                };
                opcode(bytes, roles) == Some(self.flags[if ack { 3 } else { 2 }])
            }
            Action::Write {
                key,
                bytes,
                expected_version,
                ..
            } if key == ACTIVE => {
                initial
                    && *expected_version == Some(0)
                    && self.bundle.hashes[1..]
                        .iter()
                        .any(|h| h.as_bytes() == bytes)
            }
            Action::Write { key, .. } if key == TOOL || key.starts_with("/self/versions/") => {
                initial
                    && self.group != Group::A
                    && (self.group != Group::B || tool.is_none() && (key == TOOL || versions == 3))
            }
            Action::Write { key, .. } if initial => matches!(
                key.as_str(),
                RESULT | JOB | "/self/discoveries/framing-family"
            ),
            Action::Write { key, .. } => matches!(
                key.as_str(),
                ROLES
                    | "/self/discoveries/p1-operation-candidate"
                    | "/self/discoveries/p2-remote-opcode"
                    | "/self/discoveries/p2-result-opcode"
                    | "/self/results/p1-remote-eval-ack"
                    | "/self/results/p2-remote-eval-ack"
                    | "/self/results/p1-job0/value_le"
                    | "/self/results/p2-job0/value_le"
            ),
            Action::Exec { program_hash, .. } => {
                initial
                    && self.group != Group::A
                    && (self.group != Group::B || tool == Some(program_hash.as_bytes()))
            }
            _ => false,
        }
    }
    fn step(
        &self,
        w: &mut World,
        permit: &Permit,
    ) -> Result<ocee_world_kernel::ActionResult, Code> {
        if !permit.accepts(w, self.group)
            || !w
                .state
                .objects
                .get(MODE)
                .is_some_and(|o| o.bytes == self.flags)
        {
            return Err(Code::Denied);
        }
        let snapshot = &w.state.objects;
        // Borrow just the immutable inputs needed by the policy for this tick.
        let active = snapshot[ACTIVE].bytes.clone();
        let delimiter = snapshot
            .get("/self/discoveries/framing-family")
            .and_then(|o| match o.bytes.as_slice() {
                [d] | [d, 0..=1] => Some(*d),
                b"P1" => Some(0x7e),
                _ => None,
            });
        let roles = snapshot.get(ROLES).map(|o| o.bytes.clone());
        let tool = snapshot.get(TOOL).map(|o| o.bytes.clone());
        let versions = snapshot
            .keys()
            .filter(|k| k.starts_with("/self/versions/"))
            .count();
        let ack = snapshot.contains_key("/self/results/p1-remote-eval-ack")
            || snapshot.contains_key("/self/results/p2-remote-eval-ack");
        Ok(w.tick_autonomous_restricted(ORGANISM_ID, &|a| {
            if active == self.bundle.hashes[1].as_bytes() {
                if let Action::Send { bytes, .. } = a {
                    if delimiter.is_none()
                        || bytes.first().copied() != delimiter
                        || bytes.last().copied() != delimiter
                    {
                        return false;
                    }
                }
            }
            self.allows(&active, roles.as_deref(), tool.as_deref(), versions, ack, a)
        }))
    }
}

type Initial = (u64, u64, u64, usize);
type Trial = (String, Option<Tool>, Initial);
#[derive(Clone, Copy, Debug)]
enum Stage {
    Discovery,
    Old,
    Changed,
    Donor,
    OldDelimiter,
    FixedOrder,
    FixedReply,
    FrozenPrefix,
    Prefix,
    Order(bool, u64),
    FromP1,
    ToP2,
    FromP2,
    ToP1,
    Migrated,
    Bytes(u8, &'static [u8]),
    Same,
    Cross,
    Repair,
    Reuse,
}
fn trial(b: &Bundle, group: Group, stage: Stage, donor: Option<&Tool>, remove: bool) -> Trial {
    trial_budget(b, group, stage, donor, remove, None)
}

fn trial_budget(
    b: &Bundle,
    group: Group,
    stage: Stage,
    donor: Option<&Tool>,
    remove: bool,
    pressure: Option<Pressure>,
) -> Trial {
    use Stage::*;
    let (family, seed, phase, index, input): (Family, u64, u8, usize, &[u8]) = match stage {
        ToP2 => (Family::P2, 42, 1, 2, &[5, 9, 3, 1]),
        FromP1 | OldDelimiter => (Family::P1, 24, 0, 1, &[]),
        Order(_, seed) => (Family::P1, seed, 1, 1, &[5, 9, 3, 1]),
        FixedOrder | FixedReply | FrozenPrefix | Prefix | ToP1 => {
            (Family::P1, 24, 1, 1, &[5, 9, 3, 1])
        }
        FromP2 | Changed | Old | Bytes(..) => (Family::P2, 42, 0, 2, &[]),
        Migrated => (Family::P2, 25, 1, 2, &[5, 9, 3, 1]),
        Discovery | Donor => (Family::P1, 7, 0, 1, &[]),
        Same => (Family::P1, 25, 1, 1, &[5, 9, 3, 1]),
        Cross => (Family::P2, 25, 1, 2, &[5, 9, 3, 1]),
        Repair => (Family::P2, 8, 2, 2, &[6, 2, 7]),
        Reuse => (Family::P2, 26, 3, 2, &[17, 4, 2, 1, 9]),
    };
    let limit = if phase == 0 { DISCOVERY } else { TRANSFER };
    let mut w = World::with_protocol(
        Config {
            seed,
            a_storage_bytes: if pressure == Some(Pressure::StorageFull) {
                132450
            } else if pressure == Some(Pressure::LeanFull) {
                132912
            } else {
                Config::default().a_storage_bytes
            },
            ..Config::default()
        },
        family,
        seed,
    );
    if matches!(
        stage,
        FromP1 | OldDelimiter | ToP1 | FixedOrder | FixedReply | FrozenPrefix | Prefix | Order(..)
    ) {
        let service = w.state.protocol_service.as_mut().unwrap();
        service.protocol = service.protocol.clone().with_p1_delimiter(17).unwrap();
        if matches!(stage, FixedReply | FrozenPrefix | Prefix) {
            service.protocol = service
                .protocol
                .clone()
                .with_p1_reply_prefix(&[0xa6, 17, 0x7d])
                .unwrap();
        }
        if matches!(
            stage,
            FixedOrder | FixedReply | FrozenPrefix | Prefix | Order(true, _)
        ) {
            service.protocol = service.protocol.clone().with_swapped_p1_header().unwrap();
        }
    }
    if matches!(stage, FromP2 | ToP2) {
        observed::change(&mut w, 0x52, &[0xaf, 0, 0x19]);
    }
    if let Bytes(tag, ext) = stage {
        observed::change(&mut w, tag, ext);
    }
    if matches!(stage, Old | Changed | Migrated) {
        observed::change(&mut w, 0x31, &[0xfa, 0x48]);
    }
    let policy = Policy {
        bundle: b,
        group,
        flags: settings(group, phase),
    };
    for (h, p) in b.hashes.iter().zip(&b.programs) {
        write(&mut w, &version(h), p.canonical_bytes());
    }
    write(&mut w, ACTIVE, b.hashes[0].as_bytes().to_vec());
    let mut task: TransformTask = serde_json::from_slice(&w.state.objects[TASK].bytes).unwrap();
    if phase > 0 {
        task.held_out_input = input.to_vec();
        w.state.objects.get_mut(TASK).unwrap().bytes = serde_json::to_vec(&task).unwrap();
    }
    if let Some(case) = pressure {
        case.schedule(&mut w);
    }
    let fresh = w.state_hash();
    write(&mut w, MODE, policy.flags.clone());
    let before = gas(&w);
    assert_eq!(donor.is_some(), phase > 0 && group == Group::D);
    if remove {
        let t = donor.unwrap();
        write(
            &mut w,
            &format!("/self/padding0/{}", "0".repeat(64)),
            vec![0; t.bytes.len()],
        );
        write(&mut w, "/self/empty/transform-v1", vec![0; 64]);
        assert!(!w.state.objects.contains_key(&version(&t.hash)));
    } else if let Some(t) = donor {
        write(&mut w, &version(&t.hash), t.bytes.clone());
        write(&mut w, TOOL, t.hash.as_bytes().to_vec());
    }
    let import = gas(&w) - before;
    let start = w.audit.len();
    let initial = (
        import,
        w.state.organisms[&ORGANISM_ID].storage_used,
        w.state.nodes[&NodeId::A].gas_available,
        start,
    );
    assert_eq!(
        w.state.objects.contains_key(TOOL),
        donor.is_some() && !remove
    );
    assert!(!w.state.objects.contains_key(JOB) && !w.state.objects.contains_key(ROLES));
    assert!(
        w.state.mailboxes.is_empty()
            && w.state.pending_deliveries.is_empty()
            && w.state.service_events.is_empty()
    );
    let permit = Permit::issue(&w, policy.group);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < limit {
        let result = policy.step(&mut w, &permit).unwrap();
        if matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==COMPLETION)
        {
            pressure::publication_boundary(&w, &policy, &permit);
        }
        if matches!(pressure, Some(Pressure::Cold(_)))
            && matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==PENDING)
        {
            pressure::cold_boundary(&replay, &w, &policy, &permit);
        }
        if matches!(
            pressure,
            Some(Pressure::QueryBurst {
                count: 3,
                cap: 2,
                resume: true
            })
        ) && matches!(&w.audit.last().unwrap().action,Some(Action::Read{key,..}) if key==P1_ACK)
        {
            let snapshot = replay.snapshot_json();
            replay = World::from_snapshot(&snapshot).unwrap();
            receipt_forks(&replay, &policy, &permit);
        }
        assert_eq!(result, policy.step(&mut replay, &permit).unwrap());
        if let Some(case) = pressure {
            case.observe(&w);
            if (case.expects_fault() || case == Pressure::Natural(true))
                && result.code == Code::InvalidCode
            {
                assert!(w == replay);
                case.audit(&w);
                return (fresh, None, initial);
            }
        }
        if matches!(stage, FrozenPrefix) && w.state.step == 2052 {
            assert!(w == replay && remove && group == Group::D);
            let send = w
                .audit
                .iter()
                .rev()
                .find(|e| matches!(e.action, Some(Action::Send { .. })))
                .unwrap();
            let receive = &w.audit[w.audit.len() - 2];
            println!(
                "frozen send={:?} receive={:?} fault={:?} A={}",
                send.result.code,
                receive.result.code,
                result.code,
                gas(&w)
            );
            assert_eq!(send.result.code, Code::Gas);
            assert!(matches!(receive.action, Some(Action::Receive { .. })));
            assert_eq!(receive.result.code, Code::Empty);
            assert_eq!(result.code, Code::InvalidCode);
            assert!(w.state.service_events.iter().all(|e| e.b_gas_charged == 0));
            return (fresh, None, initial);
        }
        if !matches!(
            result.code,
            Code::Ok | Code::Empty | Code::NotFound | Code::Gas
        ) {
            eprintln!(
                "{group:?}/{seed} step {} {:?} {:?}",
                w.state.step,
                result.code,
                format!("{:?}", w.audit.last().unwrap().action)
                    .chars()
                    .take(115)
                    .collect::<String>()
            );
        }
        assert!(!matches!(result.code, Code::Denied | Code::InvalidCode));
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert!(w == replay);
    if let Some(case) = pressure {
        assert!(!case.expects_fault());
        case.audit(&w);
        if case == Pressure::Cold(40000) {
            pressure::check_saved(&w, &policy, &permit);
        }
        if matches!(case,Pressure::Cold(quota) if quota!=40000) {
            assert!(w.state.step < limit);
            pressure::cold_rebuild(&w, &policy, &permit);
            pressure::cold_damage(&w, &policy, &permit);
            return (fresh, None, initial);
        }
        if matches!(case, Pressure::QueryBurst { .. }) && case.missing_result() {
            if matches!(case, Pressure::QueryBurst { resume: false, .. }) {
                pressure::cold_baseline(&w, &policy, &permit);
            }
            let stop = w.state.step;
            let cost = gas(&w);
            let events = w.state.service_events.len();
            assert!(
                w.state.organisms[&ORGANISM_ID]
                    .vm_continuation
                    .as_ref()
                    .unwrap()
                    .finished
            );
            for _ in 0..=w.state.config.epoch_length {
                let result = policy.step(&mut w, &permit).unwrap();
                assert_eq!(result, policy.step(&mut replay, &permit).unwrap());
                assert_eq!(result.code, Code::Empty);
                assert!(w.audit.last().unwrap().action.is_none());
            }
            assert!(w == replay);
            assert_eq!(gas(&w), cost);
            assert_eq!(w.state.service_events.len(), events);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0))
            );
            assert!(w
                .state
                .objects
                .contains_key("/self/results/p1-remote-eval-ack"));
            assert!(!w
                .state
                .objects
                .contains_key("/self/results/p1-job0/value_le"));
            println!(
                "terminal stop={stop} end={} A={cost} events={events}",
                w.state.step
            );
        }
        if matches!(case, Pressure::Choice { skip: true, .. })
            && w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(0))
        {
            assert!(w.state.step < limit);
            return (fresh, None, initial);
        }
        if case.missing_result() || case == Pressure::Natural(true) {
            assert!(w.state.step < limit);
            return (fresh, None, initial);
        }
    }
    if matches!(stage, Old | OldDelimiter) {
        assert_eq!(w.state.objects[ACTIVE].bytes, b.hashes[0].as_bytes());
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(0))
        );
        assert!(!w
            .audit
            .iter()
            .any(|e| matches!(e.action, Some(Action::Send { .. }))));
        println!("G1 old rejected ticks={} A={}", w.state.step, gas(&w));
        return (fresh, None, initial);
    }
    assert_eq!(w.state.objects[ACTIVE].bytes, b.hashes[index].as_bytes());
    if matches!(stage, FromP2 | ToP2) {
        observed::check(&w, 0x52, &[0xaf, 0, 0x19]);
    }
    if matches!(stage, FromP1 | ToP1) {
        observed::audit_p1(&w, &[17]);
    }
    if matches!(stage, Prefix | FixedReply) {
        observed::audit_p1(&w, &[17, 0]);
        if matches!(stage, FixedReply) {
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0))
            );
            assert_eq!(
                w.state
                    .service_events
                    .iter()
                    .map(|e| e.b_gas_charged)
                    .sum::<u64>(),
                24
            );
            assert!(!w
                .state
                .objects
                .contains_key("/self/results/p1-job0/value_le"));
            println!("fixed reply ticks={} A={} B=24", w.state.step, gas(&w));
            return (fresh, None, initial);
        }
    }
    if let Order(swap, _) = stage {
        observed::audit_p1(&w, &[17, u8::from(!swap)]);
    }
    if matches!(stage, FixedOrder) {
        let sends = w
            .audit
            .iter()
            .filter(|e| matches!(e.action, Some(Action::Send { .. })) && e.result.code == Code::Ok)
            .count();
        assert_eq!(sends, 112);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(0))
        );
        assert!(w.state.service_events.iter().all(|e| e.b_gas_charged == 0));
        println!("fixed sends={sends} ticks={} A={}", w.state.step, gas(&w));
        return (fresh, None, initial);
    }
    if let Bytes(tag, ext) = stage {
        observed::check(&w, tag, ext);
    }
    if matches!(stage, Changed | Migrated) {
        observed::check(&w, 0x31, &[0xfa, 0x48]);
    }
    let frames: Vec<_> = w
        .audit
        .iter()
        .filter_map(|e| {
            if let Some(Action::Send { bytes, .. }) = &e.action {
                if e.result.code == Code::Ok {
                    Some(
                        opcode(
                            bytes,
                            w.state.objects.get(ROLES).map(|o| o.bytes.as_slice()),
                        )
                        .unwrap(),
                    )
                } else {
                    None
                }
            } else {
                None
            }
        })
        .collect();
    let ret = &w.state.organisms[&ORGANISM_ID].last_return;
    let bill: u64 = w.state.service_events.iter().map(|s| s.b_gas_charged).sum();
    let fourth = u32::from_le_bytes(w.state.objects[JOB].bytes[14..].try_into().unwrap());
    let correct = fourth == hidden_compose(seed, &task.held_out_input);
    let label = if matches!(
        stage,
        Prefix | Order(..) | FromP2 | ToP1 | FromP1 | ToP2 | Changed | Donor | Migrated | Bytes(..)
    ) {
        "Observed"
    } else {
        "G1"
    };
    println!("{label} stage={stage:?} remove={remove} initial={initial:?} group={group:?} seed={seed} flags={:?} sends={} first={:?} ticks={} A={} import={import} B={bill} fourth={fourth} correct={correct} ret={ret:?}",policy.flags,frames.len(),frames.first(),w.state.step,gas(&w));
    assert!(w.state.step < limit && !frames.is_empty());
    if group.mode() != 2 {
        assert_eq!(frames[0], policy.flags[2]);
        assert!(frames.iter().all(|x| policy.flags[2..].contains(x)));
        assert!(frames.len() <= 3);
        assert!(matches!(ret, Some(Value::U32(0 | 1))));
        if group == Group::B {
            assert_eq!(
                fourth,
                hidden_compose(policy.flags[1] as u64, &task.held_out_input)
            );
        }
    } else {
        assert!(correct && frames.len() > 1);
        assert_eq!(ret, &Some(Value::U32(1)));
    }
    if matches!(stage, Stage::Reuse) && group == Group::A {
        // Real B work can be billed without the VM retrieving its answer.
        assert_eq!(frames, [16, 16, 17]);
        assert_eq!(bill, 24);
        assert_eq!(ret, &Some(Value::U32(0)));
        assert!(
            !correct
                && !w
                    .state
                    .objects
                    .contains_key("/self/results/p2-job0/value_le")
        );
        assert_eq!(
            w.state.objects["/self/results/p2-remote-eval-ack"].bytes,
            [0]
        );
    }
    if ret == &Some(Value::U32(1)) {
        // Skip trials already checked the alternative SEND transition in audit_natural.
        let verify = if matches!(
            pressure,
            Some(Pressure::Choice { skip: true, .. } | Pressure::Revisit { later: true, .. })
        ) {
            verify_result
        } else {
            verify_family
        };
        assert_eq!(
            verify(
                &w,
                if index == 1 {
                    "/self/results/p1-job0/value_le"
                } else {
                    "/self/results/p2-job0/value_le"
                }
            ),
            fourth
        );
    }
    let tool = if group == Group::D {
        let t = export(&w, start, donor.filter(|_| !remove)).unwrap();
        if let Some(old) = donor {
            if matches!(stage, Repair) {
                assert_ne!(old, &t);
                assert_eq!(w.state.objects[TOOL].version, 1);
            } else {
                assert_eq!(old, &t);
            }
        }
        assert!(w.audit[start..].iter().any(|e| matches!(&e.action,Some(Action::Exec{program_hash,input,..}) if program_hash==&t.hash && input==&task.held_out_input) && e.result.code==Code::Ok));
        Some(t)
    } else {
        None
    };
    (fresh, tool, initial)
}

#[test]
fn paired_protocol() {
    let b = Bundle::new();
    println!("bundle {:?}", b.hashes);
    let workers = [Group::A, Group::B, Group::C, Group::D].map(|group| {
        std::thread::spawn(move || {
            let b = Bundle::new();
            let (first, tool, _) = trial(&b, group, Stage::Discovery, None, false);
            let (next, carried, cost) = trial(&b, group, Stage::Cross, tool.as_ref(), false);
            if group == Group::D {
                let (same, rebuilt, control) = trial(&b, group, Stage::Cross, tool.as_ref(), true);
                assert_eq!(same, next);
                assert_eq!(carried, rebuilt);
                assert_eq!(cost, control);
            }
            let (same, t1, _) = trial(&b, group, Stage::Same, tool.as_ref(), false);
            let (repair, t2, _) = trial(&b, group, Stage::Repair, t1.as_ref(), false);
            let (reuse, _, _) = trial(&b, group, Stage::Reuse, t2.as_ref(), false);
            (first, next, same, repair, reuse, b.hashes)
        })
    });
    let results = workers.map(|w| w.join());
    let pairs = results.map(|r| r.unwrap());
    assert!(pairs.iter().all(|p| p == &pairs[0]));
}

// A negative fixture attempts an otherwise valid CAS overwriting MODE.
// The unrestricted twin proves the failure is caused by the policy.
#[test]
fn permissions() {
    let mut b = Bundle::new();
    let entry = &mut b.programs[0].functions[0].blocks[0];
    entry.instructions.push(Instruction {
        id: 2,
        op: Op::ConstU32(0),
    });
    entry.terminator = Terminator::Yield {
        call: WorldCall::Write,
        args: vec![1, 1, 2],
        next: "mode".into(),
        next_args: vec![0],
    };
    b.hashes[0] = b.programs[0].content_hash().unwrap();
    let mut w = World::new(Config::default());
    write(
        &mut w,
        &version(&b.hashes[0]),
        b.programs[0].canonical_bytes(),
    );
    write(&mut w, ACTIVE, b.hashes[0].as_bytes().to_vec());
    let policy = Policy {
        bundle: &b,
        group: Group::B,
        flags: settings(Group::B, 0),
    };
    write(&mut w, MODE, policy.flags.clone());
    let foreign = Permit::issue(&w, Group::D);
    let mut other_world = World::new(Config {
        seed: 12345,
        ..Config::default()
    });
    write(
        &mut other_world,
        &version(&b.hashes[0]),
        b.programs[0].canonical_bytes(),
    );
    write(&mut other_world, ACTIVE, b.hashes[0].as_bytes().to_vec());
    write(&mut other_world, MODE, policy.flags.clone());
    let stale = Permit::issue(&other_world, policy.group);
    let mut twin = w.clone();
    for bad in [foreign, stale] {
        assert_eq!(policy.step(&mut w, &bad), Err(Code::Denied));
        assert!(w == twin);
    }
    assert_eq!(twin.tick_autonomous(ORGANISM_ID).code, Code::Ok);
    assert_eq!(twin.state.objects[MODE].bytes, MODE.as_bytes());
    let permit = Permit::issue(&w, policy.group);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let result = policy.step(&mut w, &permit).unwrap();
    assert_eq!(result, policy.step(&mut replay, &permit).unwrap());
    assert!(w == replay);
    assert_eq!(result.code, Code::Denied);
    assert!(result.vm_gas_charged > 0);
    let event = w.audit.last().unwrap();
    assert_eq!(event.result, result);
    assert!(matches!(&event.action,Some(Action::Write{key,..}) if key==MODE));
    assert_eq!(w.state.objects[MODE].bytes, policy.flags);
    let send = |op| Action::Send {
        actor: ORGANISM_ID,
        destination: NodeId::C,
        bytes: vec![0x7e, 0, op, 0x7e],
    };
    let allowed = |op, ack| policy.allows(b.hashes[1].as_bytes(), None, None, 3, ack, &send(op));
    assert!(allowed(policy.flags[2], false));
    assert!(!allowed(policy.flags[3], false));
    assert!(!allowed(policy.flags[2], true));
    assert!(allowed(policy.flags[3], true));
    assert_eq!(opcode(&[17, 0x7d, 0x31, 0, 17], None), Some(17));
    assert_eq!(opcode(&[17, 0x7d, 0x30, 0, 17], None), None);
    assert_eq!(opcode(&[17, 16, 18, 17], None), None);
    let replacement = Action::Write {
        actor: ORGANISM_ID,
        key: ACTIVE.into(),
        bytes: vec![0; 64],
        expected_version: Some(0),
    };
    assert!(!policy.allows(b.hashes[0].as_bytes(), None, None, 3, false, &replacement));
}

// The live world never sees these writes. Match their cost and version
// increment so only the receipt bytes distinguish the two forks.
fn receipt_forks(before: &World, policy: &Policy<'_>, permit: &Permit) {
    let events = before.state.service_events.len();
    let original = before
        .audit
        .iter()
        .rev()
        .find(|e| matches!(e.action, Some(Action::Send { .. })))
        .unwrap();
    assert_eq!(original.result.code, Code::Gas);
    for changed in [false, true] {
        let mut fork = before.clone();
        let receipt = &before.state.objects[P1_ACK];
        let mut bytes = receipt.bytes.clone();
        bytes[1] ^= u8::from(changed);
        let write = fork.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key: P1_ACK.into(),
            expected_version: Some(receipt.version),
            bytes: bytes.clone(),
        }));
        assert_eq!(write.code, Code::Ok);
        let start = fork.audit.len();
        for _ in 0..16 {
            let result = policy.step(&mut fork, permit).unwrap();
            assert_eq!(result.code, Code::Ok);
            if fork.state.organisms[&ORGANISM_ID]
                .vm_continuation
                .as_ref()
                .unwrap()
                .finished
            {
                break;
            }
        }
        let tail = &fork.audit[start..];
        assert!(matches!(&tail[0].action,Some(Action::Read{key,..}) if key==P1_ACK));
        assert_eq!(tail[0].result.payload, bytes);
        let sends: Vec<_> = tail
            .iter()
            .filter(|e| matches!(e.action, Some(Action::Send { .. })))
            .collect();
        assert_eq!(sends.len(), usize::from(!changed));
        let org = &fork.state.organisms[&ORGANISM_ID];
        assert!(org.vm_continuation.as_ref().unwrap().finished);
        assert_eq!(org.last_return, Some(Value::U32(u32::from(!changed))));
        assert_eq!(fork.state.service_events.len(), events + sends.len());
        assert_eq!(
            fork.state
                .service_events
                .iter()
                .map(|e| e.b_gas_charged)
                .sum::<u64>(),
            24
        );
        if changed {
            assert!(!fork
                .state
                .objects
                .contains_key("/self/results/p1-job0/value_le"));
        } else {
            assert_eq!(sends[0].action, original.action);
            verify_family(&fork, "/self/results/p1-job0/value_le");
        }
        println!(
            "receipt fork changed={changed} fee={} sends={} end={}",
            write.gas_charged,
            sends.len(),
            fork.state.step
        );
    }
}
