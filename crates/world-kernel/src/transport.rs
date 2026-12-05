//! Scheduled event delivery and bounded protocol-service processing.
use super::*;

impl World {
    pub(super) fn deliver_events(&mut self) {
        let k = self.state.step;
        let mut events = std::mem::take(&mut self.state.events);
        events.sort_by_key(|e| (e.due_step, e.priority, e.sequence_no));
        for ev in events {
            if ev.due_step <= k {
                match ev.kind {
                    EventKind::ResourceChange { node, gas_per_epoch } => {
                        if let Some(n) = self.state.nodes.get_mut(&node) {
                            n.gas_per_epoch = gas_per_epoch;
                        }
                    }
                }
            } else {
                self.state.events.push(ev);
            }
        }
        if self.state.pending_deliveries.iter().any(|m|m.deliver_step<=k){
            self.state.version_ref_index=None;
        }
        let mut pending = std::mem::take(&mut self.state.pending_deliveries);
        pending.sort_by_key(|m| (m.deliver_step, m.sequence_no));
        for m in pending {
            if m.deliver_step <= k {
                self.state.mailboxes.entry(m.destination).or_default().push(m);
            } else {
                self.state.pending_deliveries.push(m);
            }
        }
    }

    pub(super) fn process_service_inbox(&mut self) {
        if self.state.protocol_service.is_none() {return;}
        if self.state.mailboxes.get(&NodeId::C)
            .is_some_and(|m|!m.is_empty()){
            self.state.version_ref_index=None;
        }
        let mut queue:VecDeque<Message>=self.state.mailboxes.remove(&NodeId::C)
            .unwrap_or_default().into();
        let mut deferred=Vec::<Message>::new();
        for _ in 0..8 {
            let Some(message)=queue.pop_front() else {break;};
            // One more integrity check at ACTUAL B-service consumption.
            // The task can change after a perfectly valid SEND, while the
            // message waits in the network queue. A stale guarded request
            // is never given to the protocol service or charged B gas.
            if let Some(expected)=self.state.guarded_sends.get(&message.id).cloned(){
                let observed=self.state.objects.get("/public/E001/compose-depth")
                    .map(|obj|hash_bytes(&obj.bytes));
                if observed.as_deref()!=Some(expected.as_str()) {
                    self.state.guarded_sends.remove(&message.id);
                    self.state.fence_drops.push(TaskFenceDrop{
                        message_id:message.id,actor:message.actor,
                        step:self.state.step,
                        expected_hash:expected,observed_hash:observed,
                    });
                    continue;
                }
            }
            let available_b=self.state.nodes.get(&NodeId::B).expect("node B").gas_available;
            let mut trial=self.state.protocol_service.as_ref().expect("service").clone();
            let processed=trial.handle(message.actor,self.state.step,&message.bytes,available_b);
            let (payload,diagnostic)=match processed.output {
                ServiceOutput::Frame(bytes)=>(bytes,None),
                ServiceOutput::Diagnostic(code)=>(
                    serde_json::to_vec(&TransportDiagnostic{
                        in_reply_to_message_id:message.id,code,
                    }).expect("diagnostic"),Some(code)),
            };
            let bandwidth=payload.len() as u64;
            let left=self.state.nodes.get(&NodeId::C).expect("node C").bandwidth_available;
            if bandwidth>left || payload.len()>self.state.config.max_message_bytes {
                deferred.push(message);
                break;
            }
            // Consume the fence on the same successful service commit; keep
            // it intact when a request is deferred by bandwidth.
            self.state.guarded_sends.remove(&message.id);
            // Commit service state, B gas, link budget and outbound message together.
            self.state.protocol_service=Some(trial);
            self.state.nodes.get_mut(&NodeId::B).expect("node B").gas_available -=
                processed.b_gas_charged;
            self.state.nodes.get_mut(&NodeId::C).expect("node C").bandwidth_available -= bandwidth;
            let id=self.state.next_sequence;
            self.state.next_sequence+=1;
            let response=Message{
                id,actor:message.actor,source:NodeId::C,destination:NodeId::A,
                bytes:payload,sent_step:self.state.step,
                deliver_step:self.state.step.saturating_add(self.state.config.message_delay),
                sequence_no:id,
            };
            let response_message_hash=hash_bytes(&serde_json::to_vec(&response)
                .expect("kernel-created message hash"));
            self.state.pending_deliveries.push(response);
            self.state.service_events.push(ServiceEvent{
                step:self.state.step,request_message_id:message.id,
                response_message_id:id,b_gas_charged:processed.b_gas_charged,
                diagnostic,response_message_hash:Some(response_message_hash),
            });
        }
        deferred.extend(queue);
        if !deferred.is_empty(){self.state.mailboxes.insert(NodeId::C,deferred);}
    }
}
