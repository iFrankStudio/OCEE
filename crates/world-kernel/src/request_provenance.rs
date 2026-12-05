//! Bounded request provenance, response authentication and recovery gates.
use super::*;

impl World {
    /// Conservative S42A gate: a real drop must correspond to the LAST
    /// successfully sent guarded request, under the still-current task.
    /// The VM does not yet explicitly carry the request ID (S42B work).
    pub(super) fn has_latest_recoverable_drop(&self,actor:u64)->bool{
        let Some(&latest)=self.state.last_guarded_send.get(&actor)
            else{return false;};
        // A missing task is not a valid new task revision. In particular,
        // None == None must never authorize a root restart.
        let Some(current)=self.state.objects.get("/public/E001/compose-depth")
            .map(|o|hash_bytes(&o.bytes)) else{return false;};
        self.state.fence_drops.iter().any(|d|
            d.actor==actor && d.message_id==latest &&
            d.observed_hash.as_deref()==Some(current.as_str()) &&
            current!=d.expected_hash)
    }

    /// S42B: a concrete dropped C request must match the VM's request ID.
    /// Never authorize recovery while *other* guarded requests from this
    /// actor are pending. Any B computation already committed anywhere in
    /// the single-actor E001 world conservatively blocks replay.
    pub(super) fn has_explicit_recoverable_drop(&self,actor:u64,request_id:u64)->bool{
        let Some(current)=self.state.objects.get("/public/E001/compose-depth")
            .map(|o|hash_bytes(&o.bytes)) else{return false;};
        if !self.state.fence_drops.iter().any(|d|
            d.actor==actor && d.message_id==request_id &&
            d.observed_hash.as_deref()==Some(current.as_str()) &&
            d.expected_hash!=current){return false;}
        let other_pending=self.state.pending_deliveries.iter()
            .chain(self.state.mailboxes.get(&NodeId::C).into_iter().flatten())
            .any(|m|m.actor==actor && m.id!=request_id &&
                self.state.guarded_sends.contains_key(&m.id));
        if other_pending {return false;}
        !self.state.service_events.iter().any(|e|e.b_gas_charged>0)
    }


    /// Bound the provenance lookup so audit growth cannot make a single
    /// organism query unmetered in host CPU. Older evidence degrades to
    /// Unknown/Conflict, never to fabricated success or safe retry.
    const REQUEST_PROVENANCE_WINDOW:usize=4096;

    fn recently_sent_by(&self,actor:u64,request_id:u64)->bool{
        let receipt=request_id.to_le_bytes();
        self.audit.iter().rev().take(Self::REQUEST_PROVENANCE_WINDOW).any(|a|
            a.result.code==Code::Ok &&
            a.result.payload.as_slice()==receipt.as_slice() &&
            matches!(&a.action,Some(Action::Send{
                actor:sender,destination:NodeId::C,..}) if *sender==actor))
    }

    pub(super) fn request_outcome(&self,actor:u64,request_id:u64)->RequestOutcome{
        let mut out=RequestOutcome{request_id,state:RequestState::Unknown,
            response_message_id:None,b_gas_charged:None,reply_location:None};
        if !self.recently_sent_by(actor,request_id){return out;}
        if let Some(e)=self.state.service_events.iter()
            .rev().take(Self::REQUEST_PROVENANCE_WINDOW)
            .find(|e|e.request_message_id==request_id){
            out.state=if e.b_gas_charged>0{
                RequestState::CommittedB
            }else{RequestState::HandledNoB};
            out.response_message_id=Some(e.response_message_id);
            out.b_gas_charged=Some(e.b_gas_charged);
            out.reply_location=Some(
                if self.state.pending_deliveries.iter().any(|m|
                    m.id==e.response_message_id && m.actor==actor &&
                    m.source==NodeId::C && m.destination==NodeId::A){
                    ReplyLocation::InTransit
                }else if self.state.mailboxes.get(&NodeId::A)
                    .into_iter().flatten().any(|m|
                        m.id==e.response_message_id && m.actor==actor &&
                        m.source==NodeId::C && m.destination==NodeId::A){
                    ReplyLocation::Mailbox
                }else{ReplyLocation::NotQueued}
            );
        }else if self.state.fence_drops.iter()
            .rev().take(Self::REQUEST_PROVENANCE_WINDOW)
            .any(|d|d.actor==actor && d.message_id==request_id){
            out.state=RequestState::Dropped;
        }else if self.state.pending_deliveries.iter()
            .chain(self.state.mailboxes.get(&NodeId::C).into_iter().flatten())
            .any(|m|m.actor==actor && m.id==request_id &&
                m.destination==NodeId::C){
            out.state=RequestState::InFlight;
        }
        out
    }

    /// A service event alone is insufficient: the message must actually
    /// have appeared in an authenticated RECEIVE result for this actor.
    pub(super) fn confirmed_response(&self,actor:u64,request_id:u64,reply:&[u8])
        ->Option<ConfirmedReply>{
        if !self.recently_sent_by(actor,request_id){return None;}
        let message=serde_json::from_slice::<Message>(reply).ok()?;
        if message.actor!=actor || message.source!=NodeId::C ||
            message.destination!=NodeId::A {return None;}
        let event=self.state.service_events.iter()
            .rev().take(Self::REQUEST_PROVENANCE_WINDOW)
            .find(|e|e.request_message_id==request_id &&
                e.response_message_id==message.id)?;
        // Requiring both an actual audited RECEIVE and the C-authored
        // complete message fingerprint closes the same-ID/different-body
        // spoof: a forged mailbox entry is not a service-authored reply.
        if message.deliver_step>self.state.step {return None;}
        let actual_hash=hash_bytes(&serde_json::to_vec(&message).ok()?);
        if event.response_message_hash.as_deref()!=Some(actual_hash.as_str()){
            return None;
        }
        let observed=self.audit.iter().rev()
            .take(Self::REQUEST_PROVENANCE_WINDOW).any(|a|{
                if a.result.code!=Code::Ok ||
                    !matches!(&a.action,Some(Action::Receive{
                        actor:receiver,..}) if *receiver==actor){
                    return false;
                }
                serde_json::from_slice::<Vec<Message>>(&a.result.payload)
                    .is_ok_and(|items|items.iter().any(|m|m==&message))
            });
        if !observed{return None;}
        Some(ConfirmedReply{request_id,
            response_message_id:message.id,b_gas_charged:event.b_gas_charged})
    }
}
