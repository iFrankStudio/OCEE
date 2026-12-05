//! Opt-in single-shot development contract. A finite environment endowment,
//! not an unlimited reward oracle or an inter-epoch fitness measure.
use super::*;

const OFFER:&str="/public/E001/transform";
const OUTCOME:&str="/self/outcomes/s29-offer-";
const DECLINE:&str="/self/declines/s29-offer-";
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TransformEscrow{
    pub initial_a:u64,
    pub remaining_a:u64,
    pub price_a:u64,
    pub offer:Vec<u8>,
    pub outcome_key:String,
    pub paid_at:Option<u64>,
    pub paid_a:u64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub sequence:Option<TransformSequence>,
    /// Opt-in development quote fee. Absent in legacy snapshots.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub price_query_fee:Option<u64>,
    /// Opt-in earned portion of A's total spendable balance. None = legacy quota reset.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub earned_a:Option<u64>,
    /// Opt-in redundant fee total in autonomous feedback; no new information.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub fee_total_feedback:Option<bool>,
    /// Opt-in metered compact current-offer summary, independent of price quote.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub offer_summary_fee:Option<u64>,
}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TransformSequence{
    pending:Vec<TransformTerms>,
    settled:Vec<TransformSettlement>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    max_offers:Option<u32>,
    /// None preserves the old mandatory-settlement sequence.
    #[serde(default,skip_serializing_if="Option::is_none")]
    declined:Option<Vec<TransformDecline>>,
}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
struct TransformTerms{offer:Vec<u8>,outcome_key:String,price_a:u64}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
struct TransformSettlement{outcome_key:String,offer_version:u64,step:u64,price_a:u64}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
struct TransformDecline{outcome_key:String,offer_version:u64,step:u64}
impl World{
    /// Trusted environment construction only; no corresponding VM call.
    /// The explicitly allocated payer endowment is independent of epoch grants.
    pub fn with_transform_escrow(config:Config,task:TransformTask,endowment:u64,price:u64)->Result<Self,Code>{
        Self::with_capped_transform_escrow(config,task,endowment,price,4096)
    }

    fn with_capped_transform_escrow(config:Config,task:TransformTask,endowment:u64,price:u64,cap:u64)->Result<Self,Code>{
        let id=task.task_id.as_bytes();
        if id.len()!=1 || !id[0].is_ascii_lowercase() ||
            task.held_out_input.is_empty() || task.held_out_input.len()>255 ||
            !task.examples.is_empty() || endowment>cap || price==0 || price>endowment{
            return Err(Code::BadRequest);
        }
        let outcome_key=format!("{OUTCOME}{:02x}",id[0]);
        let offer=serde_json::to_vec(&task).map_err(|_|Code::BadRequest)?;
        let mut w=Self::new(config);
        w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:offer.clone()});
        w.state.transform_escrow=Some(TransformEscrow{
            initial_a:endowment,remaining_a:endowment,price_a:price,offer,
            outcome_key,paid_at:None,paid_a:0,sequence:None,price_query_fee:None,earned_a:None,fee_total_feedback:None,offer_summary_fee:None
        });
        Ok(w)
    }

    /// Bounded, trusted sequential demand; not a live second organism.
    pub fn with_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,endowment:u64)->Result<Self,Code>{
        Self::with_bounded_transform_sequence(config,tasks,endowment,None)
    }

    fn with_bounded_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64,max_offers:Option<u32>)->Result<Self,Code>{
        let max=max_offers.unwrap_or(3) as usize;
        if !matches!(max,3|12|24){return Err(Code::BadRequest);}
        let cap=if max==24{8192}else{4096};
        if !(2..=max).contains(&tasks.len()){return Err(Code::BadRequest);}
        let mut keys=std::collections::BTreeSet::new();
        let mut total=0u64;
        let mut terms=Vec::new();
        // Reuse exactly the single-offer validator, not a weaker path.
        for (task,price) in &tasks{
            let checked=Self::with_capped_transform_escrow(config.clone(),task.clone(),endowment,*price,cap)?;
            let e=checked.state.transform_escrow.unwrap();
            if !keys.insert(e.outcome_key.clone()){return Err(Code::BadRequest);}
            total=total.checked_add(*price).ok_or(Code::BadRequest)?;
            terms.push(TransformTerms{offer:e.offer,outcome_key:e.outcome_key,price_a:*price});
        }
        if total>endowment{return Err(Code::BadRequest);}
        let mut w=Self::with_capped_transform_escrow(config,tasks[0].0.clone(),endowment,tasks[0].1,cap)?;
        terms.remove(0);
        w.state.transform_escrow.as_mut().unwrap().sequence=Some(TransformSequence{
            pending:terms,settled:vec![],max_offers,declined:None
        });
        Ok(w)
    }

    /// Trusted environment opt-in; never enabled by an organism.
    pub fn with_priced_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        if !(1..=128).contains(&fee){return Err(Code::BadRequest);}
        let mut w=Self::with_transform_sequence(config,tasks,endowment)?;
        w.state.transform_escrow.as_mut().unwrap().price_query_fee=Some(fee);
        Ok(w)
    }

    /// Trusted finite sequence opt-in, preserving the existing escrow limits.
    pub fn with_persistent_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64)->Result<Self,Code>{
        let mut w=Self::with_transform_sequence(config,tasks,endowment)?;
        w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
        Ok(w)
    }

    /// Separate, trusted 12-offer pilot; no new funding or VM operation.
    pub fn with_long_persistent_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64)->Result<Self,Code>{
        let mut w=Self::with_bounded_transform_sequence(config,tasks,endowment,Some(12))?;
        w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
        Ok(w)
    }

    /// Trusted finite choice pilot: permit declining nonterminal offers by a
    /// paid ordinary create-only write, without payment or replenishment.
    pub fn with_declining_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64)->Result<Self,Code>{
        let mut w=Self::with_persistent_transform_sequence(config,tasks,endowment)?;
        w.state.transform_escrow.as_mut().unwrap().sequence.as_mut().unwrap().declined=Some(vec![]);
        Ok(w)
    }

    /// Trusted three-slot choice pilot with a paid current-offer summary.
    pub fn with_summarized_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        if !(1..=128).contains(&fee){return Err(Code::BadRequest);}
        let mut w=Self::with_declining_transform_sequence(config,tasks,endowment)?;
        w.state.transform_escrow.as_mut().unwrap().offer_summary_fee=Some(fee);
        Ok(w)
    }

    /// Trusted finite 12-slot choice pilot, same endowment cap and no refill.
    pub fn with_long_summarized_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        if !(1..=128).contains(&fee){return Err(Code::BadRequest);}
        let mut w=Self::with_long_persistent_transform_sequence(config,tasks,endowment)?;
        let e=w.state.transform_escrow.as_mut().unwrap();
        e.sequence.as_mut().unwrap().declined=Some(vec![]);
        e.offer_summary_fee=Some(fee);
        Ok(w)
    }

    /// Separate development-only finite sustained-service fixture.
    /// The payer commits all funds at construction; no refill or new grant.
    pub fn with_sustained_summarized_transform_sequence(config:Config,tasks:Vec<(TransformTask,u64)>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        if !(1..=128).contains(&fee){return Err(Code::BadRequest);}
        let mut w=Self::with_bounded_transform_sequence(config,tasks,endowment,Some(24))?;
        let e=w.state.transform_escrow.as_mut().unwrap();
        e.earned_a=Some(0);e.sequence.as_mut().unwrap().declined=Some(vec![]);
        e.offer_summary_fee=Some(fee);Ok(w)
    }

    /// Trusted opt-in single-offer accounting pilot; no VM enable action.
    pub fn with_persistent_transform_escrow(config:Config,task:TransformTask,
        endowment:u64,price:u64)->Result<Self,Code>{
        let mut w=Self::with_transform_escrow(config,task,endowment,price)?;
        w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
        Ok(w)
    }

    /// A metered read of only the current, unsettled offer. Explicit task/version
    /// prevents treating an old quote as the price of a new offer.
    pub(super) fn read_transform_price(&mut self,actor:u64,suffix:&str,compact:bool)->ActionResult{
        let Some(fee)=self.state.transform_escrow.as_ref().and_then(|e|e.price_query_fee)
            else{return ActionResult::fail(Code::NotFound);};
        if actor!=ORGANISM_ID{return ActionResult::fail(Code::Denied);}
        if !(1..=128).contains(&fee){return ActionResult::fail(Code::BadRequest);}
        // Pay before any quote-dependent response, including stale requests.
        if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
        let payload=(||{
            let e=self.state.transform_escrow.as_ref()?;
            let seq=e.sequence.as_ref()?;
            let o=self.state.objects.get(OFFER)?;
            let version=(seq.settled.len()+seq.declined.as_ref().map_or(0,Vec::len)) as u64;
            let paid=seq.settled.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price_a))?;
            if e.paid_at.is_some() || e.paid_a!=0 || e.price_a==0 ||
                e.price_a>e.remaining_a || e.initial_a.checked_sub(paid)!=Some(e.remaining_a) ||
                o.owner!=0 || o.version!=version || o.bytes!=e.offer{return None;}
            let task:TransformTask=serde_json::from_slice(&e.offer).ok()?;
            if suffix!=format!("{}/{}",task.task_id,version){return None;}
            if compact{
                // Same paid bound synchronous quote; no extra information.
                Some(u16::try_from(e.price_a).ok()?.to_le_bytes().to_vec())
            }else{
                serde_json::to_vec(&serde_json::json!({
                    "task_id":task.task_id,"offer_version":version,"price_a":e.price_a
                })).ok()
            }
        })();
        match payload{
            Some(bytes)=>ActionResult::ok(bytes,fee,0),
            None=>ActionResult{gas_charged:fee,..ActionResult::fail(Code::NotFound)}
        }
    }

    /// Six bytes: ASCII id, version u16 LE, input length u8, price u16 LE.
    /// A summary is information only: no reservation, payout or future offer.
    pub(super) fn read_transform_summary(&mut self,actor:u64,suffix:&str)->ActionResult{
        let Some(fee)=self.state.transform_escrow.as_ref().and_then(|e|e.offer_summary_fee)
            else{return ActionResult::fail(Code::NotFound);};
        if actor!=ORGANISM_ID{return ActionResult::fail(Code::Denied);}
        if !(1..=128).contains(&fee){return ActionResult::fail(Code::BadRequest);}
        if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
        let payload=(||{
            let e=self.state.transform_escrow.as_ref()?;
            let seq=e.sequence.as_ref()?;
            let declined=seq.declined.as_ref()?;
            let o=self.state.objects.get(OFFER)?;
            let resolved=seq.settled.len().checked_add(declined.len())?;
            let version=u16::try_from(resolved).ok()?;
            let paid=seq.settled.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price_a))?;
            let max=seq.max_offers.unwrap_or(3) as usize;
            if !matches!(max,3|12|24) || resolved>=max || resolved.checked_add(seq.pending.len())?>=max ||
                e.paid_at.is_some() || e.paid_a!=0 || e.price_a==0 || e.price_a>e.remaining_a ||
                e.initial_a>(if max==24{8192}else{4096}) || e.initial_a.checked_sub(paid)!=Some(e.remaining_a) ||
                o.owner!=0 || o.version!=u64::from(version) || o.bytes!=e.offer ||
                suffix!=version.to_string() ||
                seq.settled.iter().any(|r|r.outcome_key==e.outcome_key) ||
                declined.iter().any(|r|r.outcome_key==e.outcome_key){return None;}
            let task:TransformTask=serde_json::from_slice(&e.offer).ok()?;
            let id=task.task_id.as_bytes();
            if id.len()!=1 || !id[0].is_ascii_lowercase() || !task.examples.is_empty() ||
                task.held_out_input.is_empty() || e.outcome_key!=format!("{OUTCOME}{:02x}",id[0]){return None;}
            let len=u8::try_from(task.held_out_input.len()).ok()?;
            let price=u16::try_from(e.price_a).ok()?;
            let mut bytes=vec![id[0]];
            bytes.extend_from_slice(&version.to_le_bytes());
            bytes.push(len);bytes.extend_from_slice(&price.to_le_bytes());
            Some(bytes)
        })();
        match payload{
            Some(bytes)=>ActionResult::ok(bytes,fee,0),
            None=>ActionResult{gas_charged:fee,..ActionResult::fail(Code::NotFound)}
        }
    }

    // Called solely after a successful ordinary create-only Write in tick_mode.
    // No validation result is exposed except a genuine resource transfer.
    pub(super) fn settle_transform_write(&mut self,actor:u64,key:&str,step:u64)->u64{
        let Some(escrow)=self.state.transform_escrow.as_ref() else{return 0;};
        if actor!=ORGANISM_ID || escrow.paid_at.is_some() || escrow.paid_a!=0 ||
            escrow.price_a==0 || escrow.price_a>escrow.remaining_a ||
            key!=escrow.outcome_key{return 0;}
        let (version,already_paid)=if let Some(seq)=&escrow.sequence{
            let max=seq.max_offers.unwrap_or(3) as usize;
            let resolved=seq.settled.len()+seq.declined.as_ref().map_or(0,Vec::len);
            if !matches!(max,3|12|24) || resolved>=max ||
                seq.pending.len()+resolved>=max ||
                seq.settled.iter().any(|r|r.outcome_key==key) ||
                seq.declined.as_ref().is_some_and(|rs|rs.iter().any(|r|r.outcome_key==key)){return 0;}
            let Some(sum)=seq.settled.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price_a)) else{return 0;};
            (resolved as u64,sum)
        }else{(0,0)};
        if escrow.initial_a.checked_sub(already_paid)!=Some(escrow.remaining_a){return 0;}
        let Some(offer)=self.state.objects.get(OFFER) else{return 0;};
        if offer.owner!=0 || offer.version!=version || offer.bytes!=escrow.offer{return 0;}
        let Ok(task)=serde_json::from_slice::<TransformTask>(&escrow.offer) else{return 0;};
        let Some(receipt)=self.state.objects.get(key) else{return 0;};
        if receipt.owner!=actor || receipt.version!=0 || receipt.bytes.len()!=280{return 0;}
        let digest=Sha256::digest(&task.held_out_input);
        let answer=hidden_transform(self.state.config.seed,&task.held_out_input);
        if u32::from(receipt.bytes[0])!=answer ||
            &receipt.bytes[1..33]!=digest.as_slice() ||
            !receipt.bytes[33..].iter().all(|b|*b==0x55){return 0;}
        let price=escrow.price_a;
        let Some(balance)=self.state.nodes[&NodeId::A].gas_available.checked_add(price) else{return 0;};
        let Some(remaining)=escrow.remaining_a.checked_sub(price) else{return 0;};
        let earned=if let Some(old)=escrow.earned_a{
            let Some(new)=old.checked_add(price) else{return 0;};
            if old>self.state.nodes[&NodeId::A].gas_available ||
                old>already_paid || new>escrow.initial_a-remaining{return 0;}
            Some(new)
        }else{None};
        // All checks before mutating either account.
        self.state.nodes.get_mut(&NodeId::A).unwrap().gas_available=balance;
        let e=self.state.transform_escrow.as_mut().unwrap();
        e.earned_a=earned;
        e.remaining_a=remaining;e.paid_at=Some(step);e.paid_a=price;
        let next=if let Some(seq)=e.sequence.as_mut(){
            seq.settled.push(TransformSettlement{outcome_key:key.into(),offer_version:version,step,price_a:price});
            if seq.pending.is_empty(){None}else{Some(seq.pending.remove(0))}
        }else{None};
        if let Some(next)=next{
            e.offer=next.offer.clone();e.outcome_key=next.outcome_key;e.price_a=next.price_a;
            e.paid_at=None;e.paid_a=0;
            self.state.objects.insert(OFFER.into(),Object{owner:0,version:version+1,bytes:next.offer});
            self.state.version_ref_index=None;
        }
        price
    }

    // Only after a successful create-only ordinary Write. A wrong/stale
    // marker is ordinary owned data, not an acknowledgement or free advance.
    pub(super) fn decline_transform_write(&mut self,actor:u64,key:&str,step:u64){
        if actor!=ORGANISM_ID{return;}
        let Some(e)=self.state.transform_escrow.as_ref() else{return;};
        let Some(seq)=e.sequence.as_ref() else{return;};
        let Some(declined)=seq.declined.as_ref() else{return;};
        let resolved=seq.settled.len()+declined.len();
        let max=seq.max_offers.unwrap_or(3) as usize;
        if !matches!(max,3|12|24) || seq.pending.is_empty() || resolved+seq.pending.len()>=max ||
            e.paid_at.is_some() || e.paid_a!=0 || e.price_a==0 || e.price_a>e.remaining_a ||
            seq.settled.iter().any(|r|r.outcome_key==e.outcome_key) ||
            declined.iter().any(|r|r.outcome_key==e.outcome_key){return;}
        let Some(suffix)=e.outcome_key.strip_prefix(OUTCOME) else{return;};
        if key!=format!("{DECLINE}{suffix}"){return;}
        let Some(offer)=self.state.objects.get(OFFER) else{return;};
        let Some(marker)=self.state.objects.get(key) else{return;};
        let version=resolved as u64;
        if offer.owner!=0 || offer.version!=version || offer.bytes!=e.offer ||
            marker.owner!=actor || marker.version!=0 || marker.bytes.as_slice()!=version.to_le_bytes().as_slice(){return;}
        let Some(paid)=seq.settled.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price_a)) else{return;};
        if e.initial_a.checked_sub(paid)!=Some(e.remaining_a) ||
            e.earned_a.is_none_or(|earned|earned>paid||earned>self.state.nodes[&NodeId::A].gas_available){return;}
        let e=self.state.transform_escrow.as_mut().unwrap();
        let seq=e.sequence.as_mut().unwrap();
        seq.declined.as_mut().unwrap().push(TransformDecline{outcome_key:e.outcome_key.clone(),offer_version:version,step});
        let next=seq.pending.remove(0);
        e.offer=next.offer.clone();e.outcome_key=next.outcome_key;e.price_a=next.price_a;
        self.state.objects.insert(OFFER.into(),Object{owner:0,version:version+1,bytes:next.offer});
        self.state.version_ref_index=None;
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod autonomous_pilot;
