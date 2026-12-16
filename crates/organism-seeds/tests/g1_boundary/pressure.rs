//! E001 resource pressure. Only the schedule enters the world. Decoding is independent audit.
use super::*;
use ocee_protocol_sim::Operation;
use ocee_world_kernel::{AuditRecord, EventKind, ScheduledEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressure {
    Exact,
    Retry,
    Disabled,
    Receive(Variant),
    Save(Variant),
    StorageFull,
    Burst(usize),
    Cold(u64),
    QueryBurst {
        count: usize,
        cap: usize,
        resume: bool,
    },
    Natural(bool),
    Revisit {
        later: bool,
        amount: u64,
    },
    Choice {
        skip: bool,
        quota: Option<u64>,
    },
    LeanCascade,
    LeanFull,
    Cascade,
    Baseline,
    QueryOld,
    QueryExact,
    QueryRetry,
    QueryDisabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Variant {
    Old,
    Exact,
    Retry,
    Disabled,
}

fn request<'a>(w: &World, e: &'a AuditRecord, query: bool) -> Option<(&'a [u8], u32)> {
    let Some(Action::Send { bytes, .. }) = &e.action else {
        return None;
    };
    let frame = w
        .state
        .protocol_service
        .as_ref()
        .unwrap()
        .protocol
        .decode(bytes)
        .ok()?;
    let valid = if query {
        frame.operation == Operation::Result && frame.body.is_empty()
    } else {
        frame.operation == Operation::RemoteEval && frame.body.len() == 18
    };
    valid.then_some((bytes, frame.request_id))
}

impl Pressure {
    pub(super) fn expects_fault(self) -> bool {
        matches!(
            self,
            Self::Disabled
                | Self::QueryOld
                | Self::QueryDisabled
                | Self::Receive(Variant::Old | Variant::Disabled)
        )
    }

    fn query(self) -> bool {
        matches!(
            self,
            Self::Cold(_)
                | Self::QueryBurst { .. }
                | Self::QueryOld
                | Self::QueryExact
                | Self::QueryRetry
                | Self::QueryDisabled
                | Self::Receive(_)
                | Self::Save(_)
                | Self::StorageFull
                | Self::LeanFull
        )
    }

    pub(super) fn schedule(self, w: &mut World) {
        let (period, amount) = match self {
            Self::Cold(quota) => {
                grant(w, 2, quota);
                if quota != 40000 {
                    grant(w, 3, 15);
                    grant(w, 4, 15);
                    grant(w, 5, 12000);
                } else {
                    grant(w, 3, 12000);
                }
                return;
            }
            Self::Burst(count) | Self::QueryBurst { count, .. } => {
                let (start, quota) = match self {
                    Self::QueryBurst { resume: true, .. } => (2, 20498),
                    Self::QueryBurst { .. } => (2, 20301),
                    Self::Burst(_) => (1, 12326),
                    _ => unreachable!(),
                };
                grant(w, start, quota);
                let recovery = start + count as u64;
                for period in start + 1..recovery {
                    let reserve = matches!(self,Self::QueryBurst{cap,resume:true,..} if period==start+cap as u64+1);
                    grant(w, period, if reserve { 29 } else { 15 });
                }
                grant(w, recovery, 12000);
                return;
            }
            Self::Choice { quota: None, .. } | Self::Natural(_) => return,
            Self::Revisit { amount, .. }
            | Self::Choice {
                quota: Some(amount),
                ..
            } => {
                grant(w, 1, amount);
                grant(w, 2, 40000);
                grant(w, 3, 12000);
                return;
            }
            Self::Save(Variant::Old) => (2, 25011),
            Self::Save(Variant::Exact) | Self::StorageFull => (2, 25118),
            Self::Save(_) => (2, 25117),
            Self::Receive(v) => (
                2,
                match v {
                    Variant::Old => 20323,
                    Variant::Exact => 24484,
                    _ => 24483,
                },
            ),
            Self::Baseline | Self::LeanFull => (1, 40000),
            Self::Cascade | Self::LeanCascade => {
                let grants = if self == Self::LeanCascade {
                    [12601, 20125, 37, 509, 12000]
                } else {
                    [12588, 23978, 37, 543, 12000]
                };
                for (index, amount) in grants.into_iter().enumerate() {
                    grant(w, index as u64 + 1, amount);
                }
                return;
            }
            Self::Exact => (1, 12327),
            Self::Retry | Self::Disabled => (1, 12326),
            Self::QueryOld => (2, 19465 - 1),
            Self::QueryExact => (2, 20302),
            Self::QueryRetry | Self::QueryDisabled => (2, 20302 - 1),
        };
        for (period, gas_per_epoch) in [
            (period, amount),
            (period + 1, w.state.config.a_gas_per_epoch),
        ] {
            grant(w, period, gas_per_epoch);
        }
    }

    pub(super) fn observe(self, w: &World) {
        let e = w.audit.last().unwrap();
        if self == Self::Baseline
            && matches!(&e.action,Some(Action::Send{bytes,..}) if matches!(opcode(bytes,None),Some(34|35|36)))
        {
            println!(
                "probe tick={} left={} {:?}",
                w.state.step,
                w.state.nodes[&NodeId::A].gas_available,
                e.action
            );
        }
        if matches!(
            self,
            Self::Natural(_) | Self::Choice { .. } | Self::Revisit { .. }
        ) {
            return;
        }
        if matches!(self, Self::Cascade | Self::LeanCascade | Self::Baseline) {
            if self == Self::LeanCascade && e.action.is_some() && w.state.step >= 4097 {
                println!(
                    "tail tick={} left={} {:?} {:?}",
                    w.state.step,
                    w.state.nodes[&NodeId::A].gas_available,
                    e.result.code,
                    e.action
                );
            }
            if e.action.is_some() && e.result.code == Code::Gas {
                println!(
                    "refused tick={} left={} {:?}",
                    w.state.step,
                    w.state.nodes[&NodeId::A].gas_available,
                    e.action
                );
                assert_eq!((e.result.gas_charged, e.result.bandwidth_charged), (0, 0));
                if matches!(e.action, Some(Action::Receive { .. })) {
                    assert_eq!(
                        w.state.mailboxes[&NodeId::A][0].id,
                        w.state.service_events.last().unwrap().response_message_id
                    );
                }
            }
            return;
        }
        if matches!(self, Self::Save(_) | Self::StorageFull | Self::LeanFull) {
            if matches!(&e.action,Some(Action::Write{key,..}) if key==RESULT_KEY) {
                println!(
                    "write {self:?} tick={} {:?} A={} left={} used={}",
                    w.state.step,
                    e.result.code,
                    e.result.gas_charged,
                    w.state.nodes[&NodeId::A].gas_available,
                    w.state.organisms[&ORGANISM_ID].storage_used
                );
                if e.result.code != Code::Ok {
                    assert_eq!(e.result.gas_charged, 0);
                    assert!(!w.state.objects.contains_key(RESULT_KEY));
                }
            }
            return;
        }
        if let Self::Receive(_) = self {
            if matches!(e.action, Some(Action::Receive { .. })) && e.result.code == Code::Gas {
                assert_eq!(e.result.gas_charged, 0);
                let mailbox = &w.state.mailboxes[&NodeId::A];
                assert_eq!(mailbox.len(), 1);
                assert_eq!(
                    mailbox[0].id,
                    w.state.service_events.last().unwrap().response_message_id
                );
                println!(
                    "refused {self:?} tick={} queued={}",
                    w.state.step, mailbox[0].id
                );
            }
            return;
        }
        if request(w, e, self.query()).is_none() {
            return;
        }
        let r = &e.result;
        let left = w.state.nodes[&NodeId::A].gas_available;
        println!(
            "pressure {self:?} tick={} {:?} left={left} VM={} SEND={} bandwidth={}",
            w.state.step, r.code, r.vm_gas_charged, r.gas_charged, r.bandwidth_charged
        );
        if r.code == Code::Gas {
            assert_eq!(left, 2);
            assert!(r.payload.is_empty() && w.state.pending_deliveries.is_empty());
            assert_eq!((r.gas_charged, r.bandwidth_charged), (0, 0));
        } else if matches!(self, Self::Retry | Self::Burst(_)) {
            duplicate(w, e);
        } else if !matches!(
            self,
            Self::Cold(_) | Self::QueryRetry | Self::QueryBurst { .. }
        ) {
            assert_eq!(left, 0);
        }
    }

    pub(super) fn audit(self, w: &World) {
        let sends: Vec<_> = w
            .audit
            .iter()
            .filter_map(|e| request(w, e, self.query()).map(|(bytes, id)| (e, bytes, id)))
            .collect();
        let codes: Vec<_> = sends
            .iter()
            .map(|(e, _, _)| e.result.code.clone())
            .collect();
        let charged: Vec<_> = w
            .state
            .service_events
            .iter()
            .filter(|s| s.b_gas_charged > 0)
            .collect();
        println!(
            "audit {self:?} ticks={} A={} codes={codes:?} charged={charged:?}",
            w.state.step,
            gas(w)
        );
        match self {
            Self::Cold(quota) if quota != 40000 => {
                assert_eq!(codes, [Code::Gas, Code::Gas, Code::Gas]);
                for (k, (event, bytes, id)) in sends.iter().enumerate() {
                    assert_eq!(event.step / w.state.config.epoch_length, 2 + k as u64);
                    assert_eq!((*bytes, *id), (sends[0].1, sends[0].2));
                }
                assert_eq!(charged.len(), 1);
                assert_eq!(charged[0].b_gas_charged, 24);
                assert!(charged[0].step < sends[0].0.step);
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(0))
                );
                assert!(!w.state.objects.contains_key(RESULT_KEY));
                let saved = w
                    .audit
                    .iter()
                    .find(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==PENDING))
                    .unwrap();
                assert_eq!(saved.result.code, Code::Ok);
                assert!(saved.step > sends[2].0.step);
                assert!(!w.state.objects[PENDING]
                    .bytes
                    .windows(sends[0].1.len())
                    .any(|x| x == sends[0].1));
                return;
            }
            Self::Revisit { later, amount } => {
                audit_natural(w, false, later);
                return audit_revisit(w, later, amount);
            }
            Self::Natural(disabled) => return audit_natural(w, disabled, false),
            Self::Choice { skip, quota } => {
                let expected = match quota {
                    None => 70,
                    Some(11900) => 35,
                    Some(12601) => 36,
                    _ => unreachable!(),
                };
                let rejected = w.audit.iter().find_map(|e| match &e.action {
                    Some(Action::Send { bytes, .. }) if e.result.code == Code::Gas => {
                        opcode(bytes, None)
                    }
                    _ => None,
                });
                assert_eq!(rejected, Some(expected));
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(u32::from(!(skip && expected == 36))))
                );
                return audit_natural(w, false, skip);
            }
            Self::Cascade | Self::LeanCascade | Self::Baseline => {
                return audit_chain(w, self != Self::Baseline)
            }
            Self::Save(_) | Self::StorageFull | Self::LeanFull | Self::Receive(_) => {
                assert_eq!(codes, [Code::Ok])
            }
            Self::Disabled | Self::QueryOld | Self::QueryDisabled => {
                assert_eq!(codes, [Code::Gas]);
                let prev = &w.audit[w.audit.len() - 2];
                assert!(matches!(prev.action, Some(Action::Receive { .. })));
                assert_eq!(prev.result.code, Code::Empty);
                assert!(!w
                    .state
                    .objects
                    .contains_key("/self/results/p1-job0/value_le"));
                if !self.query() {
                    assert!(charged.is_empty());
                    return;
                }
            }
            Self::Burst(count) | Self::QueryBurst { count, .. } => {
                assert_eq!(sends.len(), count + usize::from(!self.missing_result()));
                for (index, (event, bytes, _)) in sends.iter().enumerate() {
                    assert_eq!(*bytes, sends[0].1);
                    assert_eq!(
                        event.step / w.state.config.epoch_length,
                        index as u64 + 1 + u64::from(self.query())
                    );
                    assert_eq!(
                        event.result.code,
                        if index < count { Code::Gas } else { Code::Ok }
                    );
                }
            }
            Self::Cold(_) | Self::Exact | Self::QueryExact => assert_eq!(codes, [Code::Ok]),
            Self::Retry | Self::QueryRetry => {
                assert_eq!(codes, [Code::Gas, Code::Ok]);
                assert_eq!(sends[0].1, sends[1].1);
                let grant = if self.query() { 3072 } else { 2048 };
                assert!(sends[0].0.step < grant && sends[1].0.step >= grant);
            }
        }
        let (accepted, bytes) = if self.query() {
            // Count all work attempts, including any unbilled duplicate.
            let mut jobs = w
                .audit
                .iter()
                .filter_map(|e| request(w, e, false).map(|(bytes, id)| (e, bytes, id)));
            let (job, body, id) = jobs.next().unwrap();
            assert!(jobs.next().is_none());
            assert_eq!(job.result.code, Code::Ok);
            assert!(w
                .state
                .objects
                .contains_key("/self/results/p1-remote-eval-ack"));
            assert!(charged[0].step < sends[0].0.step);
            assert!(sends.iter().all(|s| s.2 == id));
            if let Self::QueryBurst {
                cap, resume: true, ..
            } = self
            {
                let reads: Vec<_> = w
                    .audit
                    .iter()
                    .filter(|e| matches!(&e.action,Some(Action::Read{key,..}) if key==P1_ACK))
                    .collect();
                assert_eq!(reads.len(), usize::from(sends.len() > cap + 1));
                if let Some(read) = reads.first() {
                    assert_eq!(read.result.code, Code::Ok);
                    assert_eq!(read.result.payload, w.state.objects[P1_ACK].bytes);
                    assert!(sends[cap].0.step < read.step && read.step < sends[cap + 1].0.step);
                    println!(
                        "resume tick={} read={} fee={}",
                        sends[cap + 1].0.step + 1,
                        read.step + 1,
                        read.result.gas_charged
                    );
                }
            }
            if self.missing_result() && matches!(self, Self::QueryBurst { .. }) {
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(0))
                );
                assert!(!w.state.objects.contains_key(RESULT_KEY));
                if matches!(self, Self::QueryBurst { resume: false, .. }) {
                    delayed_resend(w, job, sends[0].0, id);
                }
            } else if !matches!(self, Self::QueryOld | Self::QueryDisabled) {
                let (poll, frame, _) = sends.last().unwrap();
                assert_eq!(
                    (poll.result.gas_charged, poll.result.bandwidth_charged),
                    (3, frame.len() as u64)
                );
                let msg = u64::from_le_bytes(poll.result.payload.as_slice().try_into().unwrap());
                let service = w
                    .state
                    .service_events
                    .iter()
                    .find(|s| s.request_message_id == msg)
                    .unwrap();
                assert!(service.b_gas_charged == 0 && service.diagnostic.is_none());
                if matches!(self, Self::Save(_) | Self::StorageFull | Self::LeanFull) {
                    audit_receive(w, poll.step, service.response_message_id, Variant::Exact);
                    self.audit_write(w);
                }
                if let Self::Receive(v) = self {
                    audit_receive(w, poll.step, service.response_message_id, v);
                }
            }
            (job, body)
        } else {
            let (e, bytes, _) = *sends.last().unwrap();
            (e, bytes)
        };
        let r = &accepted.result;
        assert_eq!(
            (r.gas_charged, r.bandwidth_charged),
            (3, bytes.len() as u64)
        );
        assert_eq!(charged.len(), 1);
        assert_eq!(charged[0].b_gas_charged, 24);
        assert_eq!(
            charged[0].request_message_id.to_le_bytes().as_slice(),
            r.payload
        );
    }
}

// Host-only duplicate on a fork. The live VM never sees this second ACK.
fn duplicate(w: &World, e: &AuditRecord) {
    let mut fork = World::from_snapshot(&w.snapshot_json()).unwrap();
    let start = fork.state.service_events.len();
    let before = fork.state.nodes[&NodeId::B].gas_available;
    let r = fork.tick(e.action.clone());
    assert_eq!(r.code, Code::Ok);
    assert_eq!(
        (r.gas_charged, r.bandwidth_charged),
        (3, e.result.bandwidth_charged)
    );
    assert_ne!(r.payload, e.result.payload);
    for _ in 0..fork.state.config.message_delay {
        fork.tick(None);
    }
    let events = &fork.state.service_events[start..];
    assert_eq!(events.len(), 2);
    for (event, id) in events.iter().zip([&e.result.payload, &r.payload]) {
        assert_eq!(event.request_message_id.to_le_bytes().as_slice(), id);
        assert!(event.diagnostic.is_none());
    }
    assert_eq!([events[0].b_gas_charged, events[1].b_gas_charged], [24, 0]);
    assert_eq!(before - fork.state.nodes[&NodeId::B].gas_available, 24);
    let ack = |id| {
        &fork
            .state
            .pending_deliveries
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .bytes
    };
    assert_eq!(
        ack(events[0].response_message_id),
        ack(events[1].response_message_id)
    );
    println!(
        "duplicate ids={}/{} B=24+0 extra A={} bytes={}",
        events[0].request_message_id,
        events[1].request_message_id,
        r.gas_charged,
        r.bandwidth_charged
    );
}

fn audit_receive(w: &World, after: u64, id: u64, v: Variant) {
    let reads: Vec<_> = w
        .audit
        .iter()
        .filter(|e| e.step > after && matches!(e.action, Some(Action::Receive { .. })))
        .collect();
    let codes: Vec<_> = reads.iter().map(|e| e.result.code.clone()).collect();
    println!(
        "receive {v:?} response={id} codes={codes:?} ticks={:?}",
        reads.iter().map(|r| r.step + 1).collect::<Vec<_>>()
    );
    match v {
        Variant::Old | Variant::Disabled => {
            assert_eq!(codes, [Code::Gas]);
            assert_eq!(w.state.mailboxes[&NodeId::A][0].id, id);
            assert!(!w
                .state
                .objects
                .contains_key("/self/results/p1-job0/value_le"));
            return;
        }
        Variant::Retry => {
            assert_eq!(codes, [Code::Gas, Code::Ok]);
            assert!(reads[0].step < 3072 && reads[1].step >= 3072);
        }
        Variant::Exact => assert_eq!(codes, [Code::Ok]),
    }
    let r = &reads.last().unwrap().result;
    assert_eq!(r.gas_charged, 1);
    let messages: Vec<ocee_world_kernel::Message> = serde_json::from_slice(&r.payload).unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, id);
    assert!(w.state.mailboxes[&NodeId::A].is_empty());
}

impl Pressure {
    pub(super) fn missing_result(self) -> bool {
        if let Self::QueryBurst { count, cap, resume } = self {
            return count > cap + usize::from(resume);
        }
        matches!(
            self,
            Self::Save(Variant::Old | Variant::Disabled) | Self::StorageFull | Self::LeanFull
        )
    }

    fn audit_write(self, w: &World) {
        let writes: Vec<_> = w
            .audit
            .iter()
            .filter(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==RESULT_KEY))
            .collect();
        let codes: Vec<_> = writes.iter().map(|e| e.result.code.clone()).collect();
        let ret = &w.state.organisms[&ORGANISM_ID].last_return;
        println!(
            "saved {self:?} codes={codes:?} ret={ret:?} exists={}",
            w.state.objects.contains_key(RESULT_KEY)
        );
        match self {
            Self::Save(Variant::Old | Variant::Disabled) => assert_eq!(codes, [Code::Gas]),
            Self::StorageFull | Self::LeanFull => assert_eq!(codes, [Code::Quota]),
            Self::Save(Variant::Exact) => assert_eq!(codes, [Code::Ok]),
            Self::Save(Variant::Retry) => {
                assert_eq!(codes, [Code::Gas, Code::Ok]);
                assert_eq!(writes[0].action, writes[1].action);
                assert!(writes[0].step < 3072 && writes[1].step >= 3072);
            }
            _ => unreachable!(),
        }
        assert!(
            matches!(&writes[0].action,Some(Action::Write{expected_version:None,bytes,..}) if bytes.len()==4)
        );
        if self.missing_result() {
            assert!(!w.state.objects.contains_key(RESULT_KEY));
            // Preserve the old graph's false positive as a negative control.
            assert_eq!(
                ret,
                &Some(Value::U32(u32::from(self == Self::Save(Variant::Old))))
            );
        } else {
            assert_eq!(w.state.objects[RESULT_KEY].version, 0);
            assert_eq!(writes.last().unwrap().result.gas_charged, 3);
            assert_eq!(ret, &Some(Value::U32(1)));
        }
    }
}

pub(super) fn grant(w: &mut World, period: u64, gas_per_epoch: u64) {
    w.schedule_event(ScheduledEvent {
        due_step: period * w.state.config.epoch_length,
        priority: 0,
        sequence_no: period,
        kind: EventKind::ResourceChange {
            node: NodeId::A,
            gas_per_epoch,
        },
    });
}

fn audit_chain(w: &World, stress: bool) {
    let mut sequence = vec![];
    let mut job = None;
    let mut response = None;
    for e in &w.audit {
        let Some(action) = &e.action else { continue };
        if let Some((_, id)) = request(w, e, false) {
            if e.result.code == Code::Ok {
                assert!(job.replace(id).is_none());
                let msg = u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                let billed: Vec<_> = w
                    .state
                    .service_events
                    .iter()
                    .filter(|s| s.b_gas_charged > 0)
                    .collect();
                assert_eq!(billed.len(), 1);
                assert_eq!(
                    (billed[0].request_message_id, billed[0].b_gas_charged),
                    (msg, 24)
                );
            }
        } else if let Some((_, id)) = request(w, e, true) {
            assert_eq!(Some(id), job);
            if e.result.code == Code::Ok {
                let msg = u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                let event = w
                    .state
                    .service_events
                    .iter()
                    .find(|s| s.request_message_id == msg)
                    .unwrap();
                assert_eq!(event.b_gas_charged, 0);
                assert!(response.replace(event.response_message_id).is_none());
            }
        } else if response.is_some() && matches!(action, Action::Receive { .. }) {
            if e.result.code == Code::Ok {
                let messages: Vec<ocee_world_kernel::Message> =
                    serde_json::from_slice(&e.result.payload).unwrap();
                assert_eq!(messages.len(), 1);
                assert_eq!(Some(messages[0].id), response);
            }
        } else if !matches!(action,Action::Write{key,..} if key==RESULT_KEY) {
            assert_ne!(e.result.code, Code::Gas);
            continue;
        }
        sequence.push(e);
    }
    println!(
        "chain stress={stress} ticks={:?} response={response:?}",
        sequence.iter().map(|e| e.step + 1).collect::<Vec<_>>()
    );
    if !stress {
        for e in &sequence {
            let spent: u64 = w
                .audit
                .iter()
                .filter(|x| x.step >= w.state.config.epoch_length && x.step <= e.step)
                .map(|x| x.result.gas_charged + x.result.vm_gas_charged)
                .sum();
            println!(
                "boundary storage={} tick={} spent={spent}",
                w.state.organisms[&ORGANISM_ID].storage_used,
                e.step + 1
            );
        }
    }
    let width = if stress { 2 } else { 1 };
    assert_eq!(sequence.len(), 4 * width);
    for (i, pair) in sequence.chunks(width).enumerate() {
        let accepted = pair.last().unwrap();
        assert_eq!(accepted.result.code, Code::Ok);
        assert_eq!(accepted.result.gas_charged, [3, 3, 1, 3][i]);
        if stress {
            assert_eq!(pair[0].result.code, Code::Gas);
            assert_eq!(pair[0].action, accepted.action);
            let period = w.state.config.epoch_length;
            assert_eq!(pair[0].step / period, i as u64 + 1);
            assert_eq!(accepted.step / period, i as u64 + 2);
        }
    }
    assert!(response.is_some());
    assert!(matches!(
        sequence[2 * width].action,
        Some(Action::Receive { .. })
    ));
    assert!(matches!(&sequence[3*width].action,Some(Action::Write{key,..}) if key==RESULT_KEY));
    assert_eq!(w.state.objects[RESULT_KEY].version, 0);
}

fn audit_natural(w: &World, disabled: bool, skip: bool) {
    let mut sends = w
        .audit
        .iter()
        .filter(|e| matches!(e.action, Some(Action::Send { .. })));
    let mut prefix = Sha256::new();
    let refused = sends
        .find(|e| {
            prefix.update(serde_json::to_vec(&(e.step, &e.action, &e.result)).unwrap());
            e.result.code == Code::Gas
        })
        .unwrap();
    let Some(Action::Send { bytes, .. }) = &refused.action else {
        unreachable!()
    };
    let decoded = w
        .state
        .protocol_service
        .as_ref()
        .unwrap()
        .protocol
        .decode(bytes);
    let spent: u64 = w
        .audit
        .iter()
        .take_while(|e| e.step <= refused.step)
        .map(|e| e.result.gas_charged + e.result.vm_gas_charged)
        .sum();
    let next = sends.next();
    let bills: Vec<_> = w
        .state
        .service_events
        .iter()
        .filter(|e| e.b_gas_charged > 0)
        .map(|e| (e.step, e.b_gas_charged))
        .collect();
    println!("candidate disabled={disabled} skip={skip} digest={:x} step={} spent={spent} frame={bytes:?} decoded={decoded:?} next={:?} bills={bills:?} ret={:?} end={:?}",prefix.finalize(),refused.step+1,next.map(|e|e.step+1),w.state.organisms[&ORGANISM_ID].last_return,w.audit.last().unwrap().result.code);
    assert_eq!(
        (refused.result.gas_charged, refused.result.bandwidth_charged),
        (0, 0)
    );
    if skip {
        let candidate = next.unwrap();
        assert!(sends.all(|e| e.result.code == Code::Ok));
        assert_eq!(candidate.result.code, Code::Ok);
        let Some(Action::Send {
            bytes: following, ..
        }) = &candidate.action
        else {
            unreachable!()
        };
        assert_eq!(
            opcode(following, None),
            opcode(bytes, None).map(|op| op + 1)
        );
        println!(
            "skip next={following:?} sends={}",
            w.audit
                .iter()
                .filter(
                    |e| matches!(e.action, Some(Action::Send { .. })) && e.result.code == Code::Ok
                )
                .count()
        );
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(0)) {
            assert!(bills.is_empty() && !w.state.objects.contains_key(RESULT_KEY));
        }
    } else if disabled {
        assert!(next.is_none());
        assert!(!w.state.objects.contains_key(RESULT_KEY));
        assert!(w
            .audit
            .iter()
            .skip_while(|e| e.step <= refused.step)
            .any(|e| matches!(e.action, Some(Action::Receive { .. }))
                && e.result.code == Code::Empty));
    } else {
        let retry = next.unwrap();
        assert_eq!(refused.action, retry.action);
        assert_eq!(retry.result.code, Code::Ok);
        assert!(sends.all(|e| e.result.code == Code::Ok));
    }
}

fn audit_revisit(w: &World, later: bool, amount: u64) {
    let rejected = w
        .audit
        .iter()
        .find(|e| matches!(e.action, Some(Action::Send { .. })) && e.result.code == Code::Gas)
        .unwrap();
    let Some(Action::Send { bytes, .. }) = &rejected.action else {
        unreachable!()
    };
    let op = opcode(bytes, None).unwrap();
    println!(
        "revisit later={later} quota={amount} op={op} A={} ticks={}",
        gas(w),
        w.state.step
    );
    assert_eq!(
        op,
        match amount {
            11613 => 34,
            12045 | 12322 => 35,
            12746 | 13031 => 36,
            _ => unreachable!(),
        }
    );
    if later && matches!(amount, 11613 | 12322 | 13031) {
        let ops: Vec<_> = w
            .audit
            .iter()
            .filter(|e| e.step > rejected.step)
            .filter_map(|e| match &e.action {
                Some(Action::Send { bytes, .. }) if bytes.len() > 20 => opcode(bytes, None),
                _ => None,
            })
            .collect();
        let expected: &[u8] = match op {
            34 => &[35, 34, 36],
            35 => &[36],
            36 => &[37, 36],
            _ => unreachable!(),
        };
        assert_eq!(ops, expected);
    }
    let writes: Vec<_> = w
        .audit
        .iter()
        .filter(|e| matches!(&e.action,Some(Action::Write{key,..}) if key==DEFERRED))
        .collect();
    let reads: Vec<_> = w
        .audit
        .iter()
        .filter(|e| matches!(&e.action,Some(Action::Read{key,..}) if key==DEFERRED))
        .collect();
    assert_eq!(writes.len(), usize::from(later));
    assert_eq!(reads.len(), usize::from(later && op != 35));
    if later {
        assert_eq!(w.state.objects[DEFERRED].bytes, [op]);
        assert_eq!(writes[0].result.code, Code::Ok);
        assert!(writes[0].step > rejected.step);
        println!(
            "remember tick={} fee={}",
            writes[0].step + 1,
            writes[0].result.gas_charged
        );
    }
    let repeats: Vec<_> = w
        .audit
        .iter()
        .filter(|e| e.step > rejected.step && e.action == rejected.action)
        .collect();
    assert_eq!(repeats.len(), usize::from(!later || op != 35));
    if let Some(read) = reads.first() {
        assert_eq!(read.result.code, Code::Ok);
        assert!(writes[0].step < read.step && read.step < repeats[0].step);
        println!(
            "recall tick={} fee={} repeat={}",
            read.step + 1,
            read.result.gas_charged,
            repeats[0].step + 1
        );
    }
}

// Restore the same exhausted Prefix snapshot for both host-only alternatives.
fn delayed_resend(w: &World, job: &AuditRecord, poll: &AuditRecord, id: u32) {
    let snapshot = w.snapshot_json();
    for (original, operation, bandwidth) in [
        (job, Operation::RemoteEval, 30),
        (poll, Operation::Result, 12),
    ] {
        let mut fork = World::from_snapshot(&snapshot).unwrap();
        let before = fork.state.nodes[&NodeId::B].gas_available;
        let start = fork.state.service_events.len();
        let receipt = fork.tick(original.action.clone());
        assert_eq!(receipt.code, Code::Ok);
        assert_eq!(
            (receipt.gas_charged, receipt.bandwidth_charged),
            (3, bandwidth)
        );
        for _ in 0..fork.state.config.message_delay {
            fork.tick(None);
        }
        let [event] = &fork.state.service_events[start..] else {
            panic!("expected one service event")
        };
        assert_eq!(
            event.request_message_id.to_le_bytes().as_slice(),
            receipt.payload
        );
        assert!(event.diagnostic.is_none());
        assert_eq!(event.b_gas_charged, 0);
        assert_eq!(fork.state.nodes[&NodeId::B].gas_available, before);
        let response = fork
            .state
            .pending_deliveries
            .iter()
            .find(|m| m.id == event.response_message_id)
            .unwrap();
        let frame = fork
            .state
            .protocol_service
            .as_ref()
            .unwrap()
            .protocol
            .decode(&response.bytes)
            .unwrap();
        assert_eq!(frame.kind, ocee_protocol_sim::FrameKind::Response);
        assert_eq!(frame.operation, operation);
        assert_eq!(frame.request_id, id);
        let mut expected = vec![0xa6, 17, 0x7d, 0];
        if operation == Operation::Result {
            expected.extend(1504606835u32.to_le_bytes());
        }
        assert_eq!(frame.body, expected);
        println!(
            "delayed {operation:?} tick={} event={event:?} bytes={bandwidth}",
            w.state.step + 1
        );
    }
}

pub(super) fn reset_execution(w: &World) -> World {
    let mut fork = World::from_snapshot(&w.snapshot_json()).unwrap();
    let org = fork.state.organisms.get_mut(&ORGANISM_ID).unwrap();
    assert!(org.active_program_hash.is_some() && org.local_wait.is_none());
    org.vm_continuation = None;
    org.pending_feedback = None;
    org.last_return = None;
    fork
}

pub(super) fn cold_start(w: &World) -> World {
    let fork = reset_execution(w);
    assert!(fork.state.pending_deliveries.is_empty());
    assert!(fork.state.mailboxes.values().all(|m| m.is_empty()));
    fork
}

pub(super) fn cold_baseline(w: &World, policy: &Policy<'_>, permit: &Permit) {
    let mut fork = cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    let job = w
        .audit
        .iter()
        .find(|e| request(w, e, false).is_some())
        .unwrap();
    let mut submitted = None;
    for _ in 0..4096 {
        let result = policy.step(&mut fork, permit).unwrap();
        assert_eq!(result, policy.step(&mut replay, permit).unwrap());
        let e = fork.audit.last().unwrap();
        assert!(request(&fork, e, true).is_none());
        if request(&fork, e, false).is_some() {
            assert_eq!(e.action, job.action);
            assert_eq!(result.code, Code::Ok);
            submitted = Some(result.payload);
        }
        if let Some(id) = &submitted {
            if let Some(event) = fork
                .state
                .service_events
                .iter()
                .find(|event| event.request_message_id.to_le_bytes().as_slice() == id)
            {
                println!(
                    "cold baseline start={} end={} A={} event={event:?}",
                    w.state.step,
                    fork.state.step,
                    gas(&fork) - gas(w)
                );
                assert!(event.diagnostic.is_none() && event.b_gas_charged == 0);
                assert_eq!(
                    fork.state
                        .service_events
                        .iter()
                        .map(|e| e.b_gas_charged)
                        .sum::<u64>(),
                    24
                );
                assert!(fork == replay);
                return;
            }
        }
    }
    panic!("no repeated submission within cold budget");
}

pub(super) fn cold_rebuild(w: &World, policy: &Policy<'_>, permit: &Permit) {
    let mut fork = cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    let start = fork.audit.len();
    let events = fork.state.service_events.len();
    let job = w
        .audit
        .iter()
        .find(|e| request(w, e, false).is_some())
        .unwrap();
    let query = w
        .audit
        .iter()
        .find(|e| request(w, e, true).is_some())
        .unwrap();
    assert_eq!(
        request(w, job, false).unwrap().1,
        request(w, query, true).unwrap().1
    );
    for _ in 0..64 {
        let result = policy.step(&mut fork, permit).unwrap();
        assert_eq!(result, policy.step(&mut replay, permit).unwrap());
        assert_eq!(
            result.code,
            if matches!(&fork.audit.last().unwrap().action,Some(Action::Read{key,..}) if key==COMPLETION || key==RESULT_KEY)
            {
                Code::NotFound
            } else {
                Code::Ok
            },
            "{:?}",
            fork.audit.last().unwrap().action
        );
        if matches!(&fork.audit.last().unwrap().action,Some(Action::Write{key,..}) if key==COMPLETION)
        {
            publication_boundary(&fork, policy, permit);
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
    println!(
        "cold rebuild bytes={} start={} end={} A={} actions={:?}",
        w.state.objects[PENDING].bytes.len(),
        w.state.step,
        fork.state.step,
        gas(&fork) - gas(w),
        tail.iter()
            .filter_map(|e| e.action.as_ref())
            .collect::<Vec<_>>()
    );
    let reads: Vec<_> = tail
        .iter()
        .filter_map(|e| match &e.action {
            Some(Action::Read { key, .. }) => Some(key.as_str()),
            _ => None,
        })
        .collect();
    let mut expected = vec!["/self/discoveries/framing-family", PENDING, P1_ACK];
    if policy.completion_enabled(&w.state.objects[ACTIVE].bytes) {
        expected.extend([COMPLETION, RESULT_KEY, JOB]);
    }
    assert_eq!(reads, expected);
    let sends: Vec<_> = tail
        .iter()
        .filter(|e| matches!(e.action, Some(Action::Send { .. })))
        .collect();
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].action, query.action);
    let [event] = &fork.state.service_events[events..] else {
        panic!("expected single service response")
    };
    assert_eq!(
        event.request_message_id.to_le_bytes().as_slice(),
        sends[0].result.payload
    );
    assert!(event.diagnostic.is_none() && event.b_gas_charged == 0);
    assert_eq!(
        fork.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1))
    );
    verify_family(&fork, RESULT_KEY);
    check_saved(&fork, policy, permit);
}

pub(super) fn cold_boundary(before: &World, after: &World, policy: &Policy<'_>, permit: &Permit) {
    assert_eq!(before.state.step + 1, after.state.step);
    assert!(!before.state.objects.contains_key(PENDING));
    assert!(before.state.objects.contains_key(P1_ACK));
    assert!(after.state.objects.contains_key(PENDING));
    let org = &after.state.organisms[&ORGANISM_ID];
    assert!(org.pending_feedback.is_some() && !org.vm_continuation.as_ref().unwrap().finished);
    cold_stop(before, policy, permit);
    cold_rebuild(after, policy, permit);
}

pub(super) fn cold_damage(w: &World, policy: &Policy<'_>, permit: &Permit) {
    for (key, index) in [(PENDING, None), (PENDING, Some(32)), (P1_ACK, Some(1))] {
        let mut branch = w.clone();
        let object = &w.state.objects[key];
        let mut bytes = object.bytes.clone();
        if let Some(at) = index {
            bytes[at] ^= 1;
        }
        let result = branch.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key: key.into(),
            expected_version: Some(object.version),
            bytes,
        }));
        assert_eq!(result.code, Code::Ok);
        println!(
            "cold CAS key={key} index={index:?} fee={}",
            result.gas_charged
        );
        if index.is_none() {
            cold_rebuild(&branch, policy, permit);
        } else {
            cold_stop(&branch, policy, permit);
        }
    }
}

fn cold_stop(w: &World, policy: &Policy<'_>, permit: &Permit) {
    let mut fork = cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    for _ in 0..64 {
        let result = policy.step(&mut fork, permit).unwrap();
        assert_eq!(result, policy.step(&mut replay, permit).unwrap());
        assert!(matches!(result.code, Code::Ok | Code::NotFound));
        assert!(matches!(
            fork.audit.last().unwrap().action,
            Some(Action::Read { .. }) | None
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
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    assert_eq!(org.last_return, Some(Value::U32(0)));
    assert!(!fork.state.objects.contains_key(RESULT_KEY));
    assert_eq!(fork.state.service_events, w.state.service_events);
    assert_eq!(
        fork.state
            .service_events
            .iter()
            .map(|e| e.b_gas_charged)
            .sum::<u64>(),
        24
    );
    println!(
        "cold stop start={} end={} A={}",
        w.state.step,
        fork.state.step,
        gas(&fork) - gas(w)
    );
}

fn reboot_saved(w: &World, policy: &Policy<'_>, permit: &Permit) -> World {
    let mut fork = cold_start(w);
    let mut replay = World::from_snapshot(&fork.snapshot_json()).unwrap();
    for _ in 0..64 {
        let result = policy.step(&mut fork, permit).unwrap();
        assert_eq!(result, policy.step(&mut replay, permit).unwrap());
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
    assert!(org.vm_continuation.as_ref().unwrap().finished);
    let tail = &fork.audit[w.audit.len()..];
    println!(
        "saved pending={} ticks={} A={} ret={:?} actions={:?}",
        w.state.objects.contains_key(PENDING),
        tail.len(),
        gas(&fork) - gas(w),
        org.last_return,
        tail.iter()
            .filter_map(|e| e.action.as_ref().map(|a| (a, &e.result.code)))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        fork.state
            .service_events
            .iter()
            .map(|e| e.b_gas_charged)
            .sum::<u64>(),
        24
    );
    fork
}

pub(super) fn check_saved(w: &World, policy: &Policy<'_>, permit: &Permit) {
    if policy.completion_enabled(&w.state.objects[ACTIVE].bytes) {
        check_stale(w, policy, permit);
        if !w.state.objects.contains_key(PENDING) {
            replacement_baseline(w, policy, permit);
        }
        let mut previous = w.clone();
        for _ in 0..2 {
            previous = read_only_boot(&previous, policy, permit, true);
        }
        return;
    }
    let fork = reboot_saved(w, policy, permit);
    let pending = w.state.objects.contains_key(PENDING);
    let tail = &fork.audit[w.audit.len()..];
    let sends: Vec<_> = tail
        .iter()
        .filter(|e| matches!(e.action, Some(Action::Send { .. })))
        .collect();
    assert_eq!(sends.len(), usize::from(pending));
    if pending {
        assert!(request(&fork, sends[0], true).is_some());
    }
    assert_eq!(
        fork.state.service_events.len(),
        w.state.service_events.len() + sends.len()
    );
    assert_eq!(
        fork.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(u32::from(pending)))
    );
    assert_eq!(
        fork.state.objects[RESULT_KEY].bytes,
        w.state.objects[RESULT_KEY].bytes
    );
}

// Fork at the commit of the 36-byte record, before the 4-byte result is visible.
pub(super) fn publication_boundary(w: &World, policy: &Policy<'_>, permit: &Permit) {
    assert!(!w.state.objects.contains_key(RESULT_KEY));
    assert_eq!(w.state.objects[COMPLETION].bytes.len(), 36);
    let repaired = reboot_saved(w, policy, permit);
    let writes: Vec<_> = repaired.audit[w.audit.len()..]
        .iter()
        .filter(|e| matches!(e.action, Some(Action::Write { .. })))
        .collect();
    assert_eq!(writes.len(), 1);
    assert!(matches!(&writes[0].action,Some(Action::Write{key,..}) if key==RESULT_KEY));
    assert_eq!(writes[0].result.code, Code::Ok);
    assert_eq!(
        repaired.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1))
    );
    assert_eq!(repaired.state.service_events, w.state.service_events);
    assert!(!repaired.audit[w.audit.len()..]
        .iter()
        .any(|e| matches!(e.action, Some(Action::Send { .. }))));
    verify_family(&repaired, RESULT_KEY);
    read_only_boot(&repaired, policy, permit, true);

    // A competing writer wins creation before the original VM publishes.
    let mut race = w.clone();
    let mut wrong = repaired.state.objects[RESULT_KEY].bytes.clone();
    wrong[0] ^= 1;
    write(&mut race, RESULT_KEY, wrong.clone());
    let mut replay = World::from_snapshot(&race.snapshot_json()).unwrap();
    for expected in [Code::Conflict, Code::Ok] {
        let r = policy.step(&mut race, permit).unwrap();
        assert_eq!(r, policy.step(&mut replay, permit).unwrap());
        assert_eq!(r.code, expected);
    }
    assert!(race == replay);
    assert_eq!(
        race.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(0))
    );
    assert_eq!(race.state.objects[RESULT_KEY].bytes, wrong);
    assert_eq!(race.state.service_events, w.state.service_events);
    read_only_boot(&race, policy, permit, false);
}

fn read_only_boot(w: &World, policy: &Policy<'_>, permit: &Permit, success: bool) -> World {
    let next = reboot_saved(w, policy, permit);
    assert_eq!(
        next.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(u32::from(success)))
    );
    assert_eq!(next.state.objects, w.state.objects);
    assert_eq!(next.state.service_events, w.state.service_events);
    assert!(next.audit[w.audit.len()..]
        .iter()
        .all(|e| matches!(e.action, None | Some(Action::Read { .. }))));
    next
}

fn check_stale(w: &World, policy: &Policy<'_>, permit: &Permit) {
    for (key, index) in [(JOB, 2), (P1_ACK, 1), (COMPLETION, 0), (RESULT_KEY, 0)] {
        let mut branch = w.clone();
        let obj = &w.state.objects[key];
        let mut bytes = obj.bytes.clone();
        bytes[index] ^= 1;
        let r = branch.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key: key.into(),
            expected_version: Some(obj.version),
            bytes,
        }));
        assert_eq!(r.code, Code::Ok);
        read_only_boot(&branch, policy, permit, false);
    }
}

pub(super) fn deliver_job(w: &mut World, bytes: Vec<u8>) {
    let version = w.state.objects[JOB].version;
    let receipt = w.tick(Some(Action::Write {
        actor: ORGANISM_ID,
        key: JOB.into(),
        expected_version: Some(version),
        bytes,
    }));
    assert_eq!(receipt.code, Code::Ok);
}

fn replacement_baseline(w: &World, policy: &Policy<'_>, permit: &Permit) {
    let mut branch = w.clone();
    for operand in [9u32, 10, 9] {
        let mut bytes = w.state.objects[JOB].bytes.clone();
        bytes[14..].copy_from_slice(&operand.to_le_bytes());
        let same = bytes == w.state.objects[JOB].bytes;
        assert_eq!(same, operand == 9);
        deliver_job(&mut branch, bytes);
        branch = read_only_boot(&branch, policy, permit, same);
        println!(
            "replacement operand={operand} returned={:?}",
            branch.state.organisms[&ORGANISM_ID].last_return
        );
    }
}
