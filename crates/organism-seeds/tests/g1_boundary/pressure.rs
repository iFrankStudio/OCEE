//! G1z. Only the schedule enters the world. Decoding is independent audit.
use super::*;
use ocee_protocol_sim::Operation;
use ocee_world_kernel::{AuditRecord, EventKind, ScheduledEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressure {
    Exact,
    Retry,
    Disabled,
}

fn work<'a>(w: &World, e: &'a AuditRecord) -> Option<&'a [u8]> {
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
    (frame.operation == Operation::RemoteEval && frame.body.len() == 18).then_some(bytes)
}

impl Pressure {
    pub(super) fn schedule(self, w: &mut World) {
        let amount = if self == Self::Exact { 12327 } else { 12326 };
        for (period, gas_per_epoch) in [(1, amount), (2, w.state.config.a_gas_per_epoch)] {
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
        if work(w, e).is_none() {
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
        } else {
            assert_eq!(left, 0);
        }
    }

    pub(super) fn audit(self, w: &World) {
        let sends: Vec<_> = w
            .audit
            .iter()
            .filter_map(|e| work(w, e).map(|bytes| (e, bytes)))
            .collect();
        let codes: Vec<_> = sends.iter().map(|(e, _)| e.result.code.clone()).collect();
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
            Self::Disabled => {
                assert_eq!(codes, [Code::Gas]);
                let prev = &w.audit[w.audit.len() - 2];
                assert!(matches!(prev.action, Some(Action::Receive { .. })));
                assert_eq!(prev.result.code, Code::Empty);
                assert!(
                    charged.is_empty()
                        && !w
                            .state
                            .objects
                            .contains_key("/self/results/p1-job0/value_le")
                );
                return;
            }
            Self::Exact => assert_eq!(codes, [Code::Ok]),
            Self::Retry => {
                assert_eq!(codes, [Code::Gas, Code::Ok]);
                assert_eq!(sends[0].1, sends[1].1);
                assert!(sends[0].0.step < 2048 && sends[1].0.step >= 2048);
            }
        }
        let (accepted, bytes) = sends.last().unwrap();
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
