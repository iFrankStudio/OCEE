//! G1z and G1aa. Only the schedule enters the world. Decoding is independent audit.
use super::*;
use ocee_protocol_sim::Operation;
use ocee_world_kernel::{AuditRecord, EventKind, ScheduledEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressure {
    Exact,
    Retry,
    Disabled,
    QueryOld,
    QueryExact,
    QueryRetry,
    QueryDisabled,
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
        matches!(self, Self::Disabled | Self::QueryOld | Self::QueryDisabled)
    }

    fn query(self) -> bool {
        matches!(
            self,
            Self::QueryOld | Self::QueryExact | Self::QueryRetry | Self::QueryDisabled
        )
    }

    pub(super) fn schedule(self, w: &mut World) {
        let (period, amount) = match self {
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
    }

    pub(super) fn observe(self, w: &World) {
        let e = w.audit.last().unwrap();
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
        } else if self == Self::Retry {
            duplicate(w, e);
        } else if self != Self::QueryRetry {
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
            Self::Exact | Self::QueryExact => assert_eq!(codes, [Code::Ok]),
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
            if !self.expects_fault() {
                let (poll, frame, _) = sends.last().unwrap();
                assert_eq!(
                    (poll.result.gas_charged, poll.result.bandwidth_charged),
                    (3, frame.len() as u64)
                );
                let msg = u64::from_le_bytes(poll.result.payload.as_slice().try_into().unwrap());
                assert!(w
                    .state
                    .service_events
                    .iter()
                    .any(|s| s.request_message_id == msg
                        && s.b_gas_charged == 0
                        && s.diagnostic.is_none()));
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
