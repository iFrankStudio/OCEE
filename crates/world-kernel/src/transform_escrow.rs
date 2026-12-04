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
mod tests{
    use super::*;
    const KEY:&str="/self/outcomes/s29-offer-61";
    fn task()->TransformTask{
        TransformTask{task_id:"a".into(),examples:vec![],held_out_input:vec![44,7,2]}
    }
    fn receipt()->Vec<u8>{
        let mut b=vec![3]; // seed129 => length; independently known expected output
        b.extend_from_slice(Sha256::digest(&task().held_out_input).as_slice());
        b.extend_from_slice(&[0x55;247]);b
    }
    fn world(gas:u64,storage:u64)->World{
        World::with_transform_escrow(Config{seed:129,a_gas_per_epoch:gas,
            a_storage_bytes:storage,epoch_length:16,..Config::default()},task(),150,100).unwrap()
    }
    fn write(actor:u64,key:&str,bytes:Vec<u8>,version:Option<u64>)->Action{
        Action::Write{actor,key:key.into(),bytes,expected_version:version}
    }
    fn a(w:&World)->u64{w.state.nodes[&NodeId::A].gas_available}
    fn escrow(w:&World)->&TransformEscrow{w.state.transform_escrow.as_ref().unwrap()}


    #[test]
    fn s29_offer_summary_contract_native(){
        let cfg=Config{seed:129,a_gas_per_epoch:500,epoch_length:64,..Config::default()};
        let mut b=task();b.task_id="b".into();b.held_out_input=vec![255;96];
        let mut c=task();c.task_id="c".into();c.held_out_input=vec![7;255];
        let tasks=vec![(task(),100),(b,1),(c,600)];
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-summary/{suffix}")};
        let mut legacy=World::with_declining_transform_sequence(cfg.clone(),tasks.clone(),701).unwrap();
        legacy.tick(None);
        assert_eq!(legacy.tick(Some(read("0"))),ActionResult::fail(Code::NotFound));
        assert_eq!(a(&legacy),500);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("offer_summary_fee"));
        for fee in [0u64,129]{
            assert!(matches!(World::with_summarized_transform_sequence(cfg.clone(),tasks.clone(),701,fee),Err(Code::BadRequest)));
        }
        for fee in [2u64,8,32]{
            let mut w=World::with_summarized_transform_sequence(cfg.clone(),tasks.clone(),701,fee).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;
            let mut last=vec![255];
            last.extend_from_slice(Sha256::digest(&tasks[2].0.held_out_input).as_slice());
            last.extend_from_slice(&[0x55;247]);
            let acts=[
                read("0"),read("1"),read("00"),
                write(ORGANISM_ID,KEY,receipt(),None),
                read("0"),read("1"),
                write(ORGANISM_ID,&format!("{DECLINE}62"),1u64.to_le_bytes().to_vec(),None),
                read("1"),read("2"),
                write(ORGANISM_ID,&format!("{OUTCOME}63"),last,None),
                read("2")
            ];
            for (i,act) in acts.into_iter().enumerate(){
                let r=w.tick(Some(act.clone()));assert_eq!(r,replay.tick(Some(act)));
                fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(a(&w),500+credit-fees);
                assert_eq!(escrow(&w).remaining_a,701-credit);
                assert_eq!(escrow(&w).earned_a,Some(credit));
                let expected=match i{
                    0=>Some(vec![b'a',0,0,3,100,0]),
                    5=>Some(vec![b'b',1,0,96,1,0]),
                    8=>Some(vec![b'c',2,0,255,88,2]),
                    _=>None
                };
                if let Some(bytes)=expected{
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,fee);
                    assert_eq!(r.payload,bytes);assert_eq!(r.a_credited,0);
                }else if matches!(i,1|2|4|7|10){
                    assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,fee);
                    assert!(r.payload.is_empty());assert_eq!(r.a_credited,0);
                }else{
                    assert_eq!(r.code,Code::Ok);
                    assert_eq!(r.a_credited,match i{3=>100,9=>600,_=>0});
                }
            }
            assert_eq!(credit,700);assert_eq!(escrow(&w).remaining_a,1);
            let seq=escrow(&w).sequence.as_ref().unwrap();
            assert_eq!(seq.settled.len(),2);assert_eq!(seq.declined.as_ref().unwrap().len(),1);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_SUMMARY_CONTRACT fee={fee} fees={fees} credit={credit} final_A={} payer_A={} settled=2 declined=1 stale=true future=true terminal=true replay=true",a(&w),escrow(&w).remaining_a);
        }
        let mut poor=World::with_summarized_transform_sequence(Config{a_gas_per_epoch:7,..cfg},tasks,701,8).unwrap();
        poor.tick(None);
        assert_eq!(poor.tick(Some(read("0"))),ActionResult::fail(Code::Gas));
        assert_eq!(a(&poor),7);assert_eq!(escrow(&poor).remaining_a,701);
    }

    #[test]
    fn s29_decline_offer_contract_native(){
        let cfg=Config{seed:129,a_gas_per_epoch:500,epoch_length:64,..Config::default()};
        let mut b=task();b.task_id="b".into();
        let mut c=task();c.task_id="c".into();
        let tasks=vec![(task(),100),(b.clone(),1),(c.clone(),100)];
        let make=|enabled:bool|{
            let mut w=if enabled{World::with_declining_transform_sequence(cfg.clone(),tasks.clone(),201)}
                else{World::with_persistent_transform_sequence(cfg.clone(),tasks.clone(),201)}.unwrap();
            w.state.transform_escrow.as_mut().unwrap().price_query_fee=Some(8);
            w.tick(None);w
        };
        let decline=|id:&str,version:u64|write(ORGANISM_ID,&format!("{DECLINE}{id}"),version.to_le_bytes().to_vec(),None);
        let quote=|id:&str,version:u64|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price-u16/{id}/{version}")};
        let mut legacy=make(false);
        let r=legacy.tick(Some(decline("61",0)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(legacy.state.objects[OFFER].version,0);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("\"declined\""));
        let mut invalid=make(true);
        let r=invalid.tick(Some(decline("61",1)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(invalid.state.objects[OFFER].version,0);
        assert!(escrow(&invalid).sequence.as_ref().unwrap().declined.as_ref().unwrap().is_empty());
        let mut w=make(true);
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut fees=0u64;let mut credit=0u64;
        let acts=[
            write(ORGANISM_ID,KEY,receipt(),None), // a: settle
            decline("62",1),                      // b: decline
            quote("b",1),                         // stale, paid NotFound
            quote("c",2),                         // current, paid price
            write(ORGANISM_ID,"/self/outcomes/s29-offer-62",receipt(),None), // declined: no credit
            decline("63",2),                      // final: no advance
            write(ORGANISM_ID,"/self/outcomes/s29-offer-63",receipt(),None), // c: settle
            decline("62",1),                      // repeated marker: rejected
        ];
        for (i,act) in acts.into_iter().enumerate(){
            let r=w.tick(Some(act.clone()));assert_eq!(r,replay.tick(Some(act)));
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            assert_eq!(a(&w),500+credit-fees);
            assert_eq!(escrow(&w).remaining_a,201-credit);
            assert_eq!(escrow(&w).earned_a,Some(credit)); // initial quota covers all fees
            match i{
                0|6=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);}
                1=>{assert_eq!(r.code,Code::Ok);assert!(fee>0);assert_eq!(r.a_credited,0);
                    assert_eq!(w.state.objects[OFFER].version,2);
                    assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),c);}
                2=>{assert_eq!(r.code,Code::NotFound);assert_eq!(fee,8);}
                3=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,100u16.to_le_bytes().to_vec());assert_eq!(fee,8);}
                4|5=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(w.state.objects[OFFER].version,2);}
                7=>{assert_ne!(r.code,Code::Ok);assert_eq!(r.a_credited,0);}
                _=>unreachable!()
            }
        }
        let seq=escrow(&w).sequence.as_ref().unwrap();
        assert_eq!(seq.settled.iter().map(|r|r.offer_version).collect::<Vec<_>>(),vec![0,2]);
        assert_eq!(seq.declined.as_ref().unwrap().as_slice(),&[TransformDecline{outcome_key:"/self/outcomes/s29-offer-62".into(),offer_version:1,step:2}]);
        assert!(seq.pending.is_empty());assert_eq!(credit,200);assert_eq!(escrow(&w).remaining_a,1);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_DECLINE_CONTRACT fees={fees} credit={credit} final_A={} payer_A={} settled=2 declined=1 version=2 legacy=true stale=true final_rejected=true replay=true",a(&w),escrow(&w).remaining_a);
    }

    #[test]
    fn s29_paid_price_contract_native(){
        let config=Config{seed:129,a_gas_per_epoch:200,epoch_length:16,..Config::default()};
        let second=TransformTask{task_id:"b".into(),examples:vec![],held_out_input:vec![7;8]};
        let tasks=vec![(task(),100),(second,40)];
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price/{suffix}")};
        let mut legacy=World::with_transform_sequence(config.clone(),tasks.clone(),150).unwrap();
        legacy.tick(None);
        let before=a(&legacy);
        let r=legacy.tick(Some(read("a/0")));
        assert_eq!(r,ActionResult::fail(Code::NotFound));assert_eq!(a(&legacy),before);
        assert!(!std::str::from_utf8(&legacy.snapshot_json()).unwrap().contains("price_query_fee"));
        for fee in [8u64,32,96]{
            let mut w=World::with_priced_transform_sequence(config.clone(),tasks.clone(),150,fee).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            // First query and settlement fit even at the largest fee. Stale
            // and current queries must be charged independently.
            let actions=[read("a/0"),write(ORGANISM_ID,KEY,receipt(),None),
                read("a/0"),read("b/1")];
            let mut results=Vec::new();
            for act in actions{
                let before=a(&w);let payer=escrow(&w).remaining_a;
                let r=w.tick(Some(act.clone()));
                assert_eq!(r,replay.tick(Some(act)));
                assert_eq!(a(&w),before-r.gas_charged-r.vm_gas_charged+r.a_credited);
                assert_eq!(escrow(&w).remaining_a,payer-r.a_credited);
                results.push(r);
            }
            let quote=|r:&ActionResult,id:&str,version:u64,price:u64|{
                assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,fee);
                assert_eq!(r.a_credited,0);
                let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                assert_eq!(v,serde_json::json!({"task_id":id,"offer_version":version,"price_a":price}));
            };
            quote(&results[0],"a",0,100);
            assert_eq!(results[1].a_credited,100);assert_eq!(results[1].gas_charged,20);
            assert_eq!(results[2].code,Code::NotFound);assert!(results[2].payload.is_empty());
            assert_eq!(results[2].gas_charged,fee);
            if fee==96{
                assert_eq!(results[3],ActionResult::fail(Code::Gas));
            }else{quote(&results[3],"b",1,40);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PAID_QUOTE fee={fee} final_A={} payer_A={} last={:?} replay=true",a(&w),escrow(&w).remaining_a,results[3].code);
        }
        let mut poor=World::with_priced_transform_sequence(Config{a_gas_per_epoch:7,..config},tasks,150,8).unwrap();
        poor.tick(None);
        let r=poor.tick(Some(read("a/0")));
        assert_eq!(r,ActionResult::fail(Code::Gas));assert_eq!(a(&poor),7);
        assert_eq!(escrow(&poor).remaining_a,150);
    }


    #[test]
    fn s29_compact_quote_contract_native(){
        let config=Config{seed:129,a_gas_per_epoch:200,epoch_length:16,..Config::default()};
        let second=TransformTask{task_id:"b".into(),examples:vec![],held_out_input:vec![7;8]};
        let read=|suffix:&str|Action::Read{actor:ORGANISM_ID,key:format!("/sys/transform-price-u16/{suffix}")};
        for price in [1u64,158,159,255,256,400,4095]{
            let tasks=vec![(task(),price),(second.clone(),1)];
            let mut w=World::with_priced_transform_sequence(config.clone(),tasks,4096,8).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            for (suffix,expected) in [("a/0",Some(price)),("a/1",None),("b/0",None)]{
                let before=a(&w);let payer=escrow(&w).remaining_a;
                let r=w.tick(Some(read(suffix)));
                assert_eq!(r,replay.tick(Some(read(suffix))));
                assert_eq!(r.gas_charged,8);assert_eq!(r.a_credited,0);
                assert_eq!(a(&w),before-8);assert_eq!(escrow(&w).remaining_a,payer);
                match expected{
                    Some(p)=>{assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,(p as u16).to_le_bytes().to_vec());},
                    None=>{assert_eq!(r.code,Code::NotFound);assert!(r.payload.is_empty());}
                }
            }
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        }
        let tasks=vec![(task(),100),(second,40)];
        let mut legacy=World::with_transform_sequence(config.clone(),tasks.clone(),150).unwrap();
        legacy.tick(None);assert_eq!(legacy.tick(Some(read("a/0"))),ActionResult::fail(Code::NotFound));
        let mut poor=World::with_priced_transform_sequence(Config{a_gas_per_epoch:7,..config},tasks,150,8).unwrap();
        poor.tick(None);assert_eq!(poor.tick(Some(read("a/0"))),ActionResult::fail(Code::Gas));assert_eq!(a(&poor),7);
        println!("S29_COMPACT_CONTRACT seven_prices=true stale=true legacy=true gas=true replay=true");
    }


    #[test]
    fn s29_earned_resource_epoch_boundary_native(){
        // No new mechanism: directly test legacy grant reset against real
        // escrow earnings. Scripted actions isolate the accounting boundary.
        for price in [1u64,100]{
            let mut w=World::with_transform_escrow(Config{seed:129,a_gas_per_epoch:25,
                epoch_length:4,..Config::default()},task(),150,price).unwrap();
            w.tick(None);assert_eq!(a(&w),25);
            let paid=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.gas_charged,20);
            assert_eq!(paid.a_credited,price);assert_eq!(a(&w),5+price);
            assert_eq!(escrow(&w).remaining_a,150-price);
            w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            let snapshot=w.snapshot_json();
            for delayed in [false,true]{
                let mut branch=World::from_snapshot(&snapshot).unwrap();
                let mut replay=World::from_snapshot(&snapshot).unwrap();
                let work="/self/epoch-boundary-work";
                let mut fee=0u64;let mut expired=0u64;let mut work_code=None;
                for step in 2..6{
                    assert_eq!(branch.state.step,step);
                    let before=a(&branch);
                    let action=if step==if delayed{4}else{3}{
                        Some(write(ORGANISM_ID,work,vec![0x37;280],None))
                    }else{None};
                    let attempted=action.is_some();
                    let r=branch.tick(action.clone());assert_eq!(r,replay.tick(action));
                    assert_eq!(r.a_credited,0);
                    assert_eq!(escrow(&branch).remaining_a,150-price);
                    if step==4{
                        expired=before;
                        assert_eq!(branch.state.nodes[&NodeId::A].gas_per_epoch,0);
                        assert_eq!(a(&branch),0);assert_eq!(r.gas_charged,0);
                    }else{assert_eq!(a(&branch),before-r.gas_charged-r.vm_gas_charged);}
                    fee+=r.gas_charged+r.vm_gas_charged;
                    if attempted{work_code=Some(r.code);}
                }
                let success=price==100 && !delayed;
                assert_eq!(work_code,Some(if success{Code::Ok}else{Code::Gas}));
                assert_eq!(branch.state.objects.contains_key(work),success);
                assert_eq!(fee,if success{20}else{0});
                assert_eq!(expired,5+price-fee);
                assert_eq!(a(&branch),0);assert_eq!(branch.state.objects[KEY].bytes,receipt());
                assert_eq!(escrow(&branch).paid_a,price);
                assert_eq!(branch.snapshot_json(),replay.snapshot_json());assert_eq!(branch.audit,replay.audit);
                println!("S29_EARNED_EPOCH price={price} delayed={delayed} initial_A=25 settlement_fee=20 credit={price} work_fee={fee} expired_A={expired} final_A=0 payer_A={} work={work_code:?} replay=true",escrow(&branch).remaining_a);
            }
        }
    }


    #[test]
    fn s29_persistent_earned_account_native(){
        for persistent in [false,true]{
        for price in [1u64,100]{
            let config=Config{seed:129,a_gas_per_epoch:25,epoch_length:4,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_escrow(config,task(),150,price)}
                else{World::with_transform_escrow(config,task(),150,price)}.unwrap();
            w.tick(None);
            let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);assert_eq!(r.a_credited,price);
            assert_eq!(a(&w),5+price);assert_eq!(escrow(&w).earned_a,persistent.then_some(price));
            w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0;
            for step in 2..10{
                assert_eq!(w.state.step,step);
                let before=a(&w);
                let earned=escrow(&w).earned_a;
                let action=match step{
                    3=>Some(write(ORGANISM_ID,"/self/early-work",vec![7;280],None)),
                    4=>Some(write(ORGANISM_ID,"/self/late-work",vec![8;280],None)),
                    8=>Some(write(ORGANISM_ID,"/self/second-late-work",vec![9;280],None)),
                    _=>None
                };
                let r=w.tick(action.clone());assert_eq!(r,replay.tick(action));
                assert_eq!(r.a_credited,0);assert_eq!(escrow(&w).remaining_a,150-price);
                let fresh=if step==4||step==8{earned.unwrap_or(0)}else{before};
                assert_eq!(a(&w),fresh-r.gas_charged-r.vm_gas_charged);
                if persistent{
                    let earned=earned.unwrap();
                    let quota=fresh-earned;
                    assert_eq!(escrow(&w).earned_a,Some(earned-r.gas_charged.saturating_sub(quota)));
                }else{assert_eq!(escrow(&w).earned_a,None);}
                if [3,4,8].contains(&step){
                    let ok=price==100 && (step==3||persistent);
                    assert_eq!(r.code,if ok{Code::Ok}else{Code::Gas});
                    assert_eq!(r.gas_charged,if ok{20}else{0});
                }
                fees+=r.gas_charged;
            }
            let expected=if persistent{if price==100{45}else{1}}else{0};
            assert_eq!(a(&w),expected);assert_eq!(escrow(&w).earned_a,persistent.then_some(expected));
            assert_eq!(fees,if price==100{if persistent{60}else{20}}else{0});
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PERSISTENT_EARNED persistent={persistent} price={price} work_fees={fees} final_A={} earned={:?} payer_A={} replay=true",a(&w),escrow(&w).earned_a,escrow(&w).remaining_a);
        }
        }
        // Arithmetic edge: initial grant clipped only when a later epoch
        // combines u64::MAX configured quota and actual earned resources.
        let mut w=World::with_persistent_transform_escrow(Config{seed:129,a_gas_per_epoch:25,
            epoch_length:4,..Config::default()},task(),150,100).unwrap();
        w.tick(None);assert_eq!(w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None))).a_credited,100);
        w.schedule_event(ScheduledEvent{due_step:4,priority:0,sequence_no:0,
            kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:u64::MAX}});
        while w.state.step<=4{w.tick(None);}
        assert_eq!(a(&w),u64::MAX);assert_eq!(escrow(&w).earned_a,Some(100));
        assert_eq!(w.spend_a_gas(u64::MAX),Ok(()));assert_eq!(a(&w),0);
        assert_eq!(escrow(&w).earned_a,Some(0));
        assert_eq!(w.spend_a_gas(1),Err(Code::Gas));
        assert_eq!(escrow(&w).earned_a,Some(0));
        println!("S29_PERSISTENT_EARNED overflow_clip=true atomic_rejection=true");
    }

    #[test]
    fn finite_escrow_settles_real_spendable_a_and_replays(){
        let mut w=world(25,1024);w.tick(None);
        let initial=w.snapshot_json();let mut replay=World::from_snapshot(&initial).unwrap();
        let before=a(&w)+escrow(&w).remaining_a;
        let submit=write(ORGANISM_ID,KEY,receipt(),None);
        let r=w.tick(Some(submit.clone()));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);assert_eq!(r.a_credited,100);
        assert_eq!(r,replay.tick(Some(submit)));
        assert_eq!(a(&w),105);assert_eq!(escrow(&w).remaining_a,50);
        assert_eq!(a(&w)+escrow(&w).remaining_a,before-r.gas_charged);
        assert_eq!(escrow(&w).paid_at,Some(1));assert_eq!(escrow(&w).paid_a,100);
        assert_eq!(w.state.objects[KEY].version,0);
        let actions=[
            Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()},
            write(ORGANISM_ID,"/self/use-earned",vec![7;96],None),
            write(ORGANISM_ID,KEY,receipt(),None),
            write(ORGANISM_ID,KEY,receipt(),Some(0))
        ];
        for (i,action) in actions.into_iter().enumerate(){
            let balance=a(&w);let result=w.tick(Some(action.clone()));
            assert_eq!(result,replay.tick(Some(action)));assert_eq!(result.a_credited,0);
            assert_eq!(a(&w),balance-result.gas_charged);
            assert_eq!(escrow(&w).remaining_a,50);
            if i==0{
                assert_eq!(result.code,Code::Ok);
                let value:serde_json::Value=serde_json::from_slice(&result.payload).unwrap();
                assert_eq!(value["a_available"].as_u64(),Some(a(&w)));
            }else if i==2{assert_eq!(result.code,Code::Conflict);}
            else{assert_eq!(result.code,Code::Ok);}
            if i==1{assert!(result.gas_charged>5);}
        }
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        assert_eq!(w.audit.iter().map(|e|e.result.a_credited).sum::<u64>(),100);
        while w.state.step<17{w.tick(None);replay.tick(None);}
        assert_eq!(a(&w),25);assert_eq!(escrow(&w).remaining_a,50);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_ESCROW_SETTLED credit=100 fee=20 remaining=50 post_credit_A=105 replay=true epoch_reset_A=25");
    }

    #[test]
    fn finite_escrow_no_credit_on_invalid_or_failed_submission(){
        for mode in ["wrong_answer","wrong_digest","wrong_padding","wrong_path","stale_offer","gas","quota","actor","overflow"]{
            let mut w=match mode{
                "gas"=>world(19,1024),"quota"=>world(25,279),
                "overflow"=>world(u64::MAX,1024),_=>world(25,1024)
            };
            w.tick(None);
            let mut bytes=receipt();let mut key=KEY;let mut actor=ORGANISM_ID;
            match mode{
                "wrong_answer"=>bytes[0]^=1,"wrong_digest"=>bytes[1]^=1,
                "wrong_padding"=>bytes[33]^=1,"wrong_path"=>key="/self/unrelated",
                "stale_offer"=>w.state.objects.get_mut(OFFER).unwrap().version=1,
                "actor"=>actor=99,_=>{}
            }
            let balance=a(&w);let r=w.tick(Some(write(actor,key,bytes,None)));
            assert_eq!(r.a_credited,0,"{mode}");
            assert_eq!(a(&w),balance-r.gas_charged);
            assert_eq!(escrow(&w).remaining_a,150);assert_eq!(escrow(&w).paid_at,None);
            assert_eq!(r.code,match mode{"gas"=>Code::Gas,"quota"=>Code::Quota,"actor"=>Code::Denied,_=>Code::Ok});
            if matches!(mode,"gas"|"quota"|"actor"){assert!(!w.state.objects.contains_key(key));}
        }
        let mut w=World::new(Config{seed:129,..Config::default()});
        let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert!(w.state.transform_escrow.is_none());
        assert!(!serde_json::to_string(&r).unwrap().contains("a_credited"));
        assert!(!serde_json::to_string(&w.state).unwrap().contains("transform_escrow"));
        let mut w=world(25,1024);
        while w.state.step<17{w.tick(None);}
        assert_eq!(escrow(&w).remaining_a,150);
        let r=w.tick(Some(write(ORGANISM_ID,KEY,receipt(),None)));
        assert_eq!(r.a_credited,100);assert_eq!(escrow(&w).paid_at,Some(17));
        println!("S29_ESCROW_NEGATIVE wrong_or_failed=9 disabled=true unspent_epoch_persistent=true");
    }
}


#[cfg(test)]
mod autonomous_pilot{
    use super::*;
    use ocee_organism_vm::{Block,Function,Instruction,Op,Param,Program,Terminator,Type,Value,WorldCall};
    fn literal(bytes:&[u8])->Op{
        Op::ConstBytes{hex:bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()}
    }
    fn root()->Program{
        let i=|id,op|Instruction{id,op};
        let feedback=||vec![Param{id:2,ty:Type::Bytes}];
        let blocks=vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"offer".into(),next_args:vec![]}},
            Block{id:"offer".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compute".into(),true_args:vec![2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"compute".into(),params:feedback(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"task_id")),i(13,Op::JsonFieldString(11,12)),i(14,Op::HexEncode(13)),
                i(15,literal(OUTCOME.as_bytes())),i(16,Op::Concat(15,14)),
                i(17,literal(b"held_out_input")),i(18,Op::JsonFieldBytes(11,17)),
                i(19,Op::Len(18)),i(20,Op::PackByte(19)),i(21,Op::Sha256(18)),
                i(22,Op::Concat(20,21)),i(23,literal(&[0x55;247])),i(24,Op::Concat(22,23)),
                i(25,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,24,25],next:"submitted".into(),next_args:vec![]}},
            Block{id:"submitted".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"workspace".into(),true_args:vec![],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"workspace".into(),params:vec![],instructions:vec![
                i(10,literal(b"/self/earned-workspace")),i(11,literal(&[0x37;2048])),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"worked".into(),next_args:vec![]}},
            Block{id:"worked".into(),params:feedback(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"done".into(),true_args:vec![],if_false:"failed".into(),false_args:vec![]}},
            Block{id:"done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(1))],terminator:Terminator::Return{value:10}},
            Block{id:"failed".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(0))],terminator:Terminator::Return{value:10}}
        ];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("typed earn-spend root");p
    }
    // Isolate representation costs before another code replacement experiment.
    fn binary_read_probe_root(binary:bool,key:&str,expected:&[u8])->Program{
        let mut p=root();
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let fb=vec![Param{id:2,ty:Type::Bytes}];
        let workspace=f.blocks.iter_mut().find(|b|b.id=="workspace").unwrap();
        workspace.instructions=vec![i(10,literal(key.as_bytes()))];
        workspace.terminator=Terminator::Yield{call:if binary{WorldCall::ReadBinary}else{WorldCall::Read},
            args:vec![10],next:"worked".into(),next_args:vec![]};
        let worked=f.blocks.iter_mut().find(|b|b.id=="worked").unwrap();
        worked.instructions=if binary{vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))]}
            else{vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(13,literal(b"Ok")),i(12,Op::EqBytes(11,13))]};
        worked.terminator=Terminator::Branch{condition:12,if_true:"probe_digest".into(),true_args:vec![2],
            if_false:"failed".into(),false_args:vec![]};
        let mut instructions=if binary{vec![
            i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(14,Op::Slice(2,11,12))
        ]}else{vec![i(10,literal(b"payload")),i(14,Op::JsonFieldBytes(2,10))]};
        instructions.extend([i(15,Op::Sha256(14)),i(16,literal(expected)),i(17,Op::EqBytes(15,16))]);
        f.blocks.push(Block{id:"probe_digest".into(),params:fb,instructions,
            terminator:Terminator::Branch{condition:17,if_true:"done".into(),true_args:vec![],
                if_false:"failed".into(),false_args:vec![]}});
        p.validate().unwrap();p
    }

    #[test]
    fn s29_binary_read_feedback_native(){
        // Same read and earned budget in each pair. No additional production
        // after the first receipt; no candidate synthesis or activation.
        for (size,price,foreign) in [(256usize,650u64,false),(1024,650,false),(3281,650,false),
            (3281,1000,false),(3281,32,false),(256,650,true)]{
            let bytes=(0..size).map(|j|(j%256) as u8).collect::<Vec<_>>();
            let expected=Sha256::digest(&bytes);
            let key=if foreign{"/self/binary-foreign"}else{"/self/binary-source"};
            let mut read_pair=None;
            for binary in [false,true]{
                let p=binary_read_probe_root(binary,key,expected.as_slice());
                let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let task=chain_tasks(price)[0].0.clone();
                let mut w=World::with_persistent_transform_escrow(cfg,task,4096,price).unwrap();
                for (key,data) in [(format!("/self/versions/{hash}"),raw.clone()),
                    ("/self/active".into(),hash.as_bytes().to_vec()),("/self/binary-source".into(),bytes.clone())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes:data,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                if foreign{
                    w.state.objects.insert(key.into(),Object{owner:0,version:0,bytes:bytes.clone()});
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,4096u64);
                let (mut fees,mut expired,mut post_fees,mut gas)=(0u64,0u64,0u64,0u64);
                let mut observed=None;let mut feedback_b=0usize;let mut read_step=None;let mut decode_fees=0u64;
                for step in 30..56{
                    if step==32||step==48{expired+=balance-earned;balance=earned;}
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;
                    if step>=32{post_fees+=fee;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if read_step.is_some(){decode_fees+=fee;}
                    if r.code==Code::Gas{gas+=1;}
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let e=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(payer,e.remaining_a);assert_eq!(e.earned_a,Some(earned));
                    assert_eq!(balance+payer,4352-fees-expired);
                    if r.a_credited>0{assert_eq!(step,31);assert_eq!(r.a_credited,price);}
                    if matches!(&w.audit.last().unwrap().action,Some(Action::Read{key:k,..}) if k==key){
                        assert!(observed.is_none());assert!(step>=32);assert_eq!(r.a_credited,0);
                        let expected_code=if foreign{Code::Denied}else if price==32{Code::Gas}else{Code::Ok};
                        assert_eq!(r.code,expected_code);
                        if r.code==Code::Ok{assert_eq!(r.payload,bytes);assert_eq!(r.gas_charged,1+(size as u64).div_ceil(64));}
                        else{assert!(r.payload.is_empty());assert_eq!(r.gas_charged,0);}
                        let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();
                        if binary{
                            let tag=match expected_code{Code::Ok=>0,Code::Denied=>1,Code::Gas=>5,_=>unreachable!()};
                            assert_eq!(feedback[0],tag);assert_eq!(&feedback[1..],r.payload.as_slice());
                        }else{assert_eq!(serde_json::from_slice::<ActionResult>(feedback).unwrap(),r);}
                        feedback_b=feedback.len();read_step=Some(step);
                        observed=Some((r.code,r.gas_charged,r.payload.clone()));
                    }
                }
                assert_eq!(payer,4096-price);
                assert!(observed.is_some());
                if !binary{read_pair=observed.clone();}else{assert_eq!(observed,read_pair);}
                let returned=&w.state.organisms[&ORGANISM_ID].last_return;
                if binary&&!foreign&&price>=650{assert_eq!(*returned,Some(Value::U32(1)));}
                if foreign||price==32{assert_ne!(*returned,Some(Value::U32(1)));}
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_BINARY_READ binary={binary} size={size} price={price} foreign={foreign} root_B={} setup_A={setup} read_step={read_step:?} code={:?} feedback_B={feedback_b} decode_A={decode_fees} post_A={post_fees} final_A={balance} gas={gas} return={returned:?} replay=true",
                    raw.len(),observed.as_ref().map(|v|v.0));
            }
        }
    }

    #[test]
    fn finite_escrow_autonomous_earn_spend(){
        let p=root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        for (id,input) in [("a",vec![44,7,2]),("b",vec![13,9,4,8,2])]{
            let task=TransformTask{task_id:id.into(),examples:vec![],held_out_input:input.clone()};
            let key=format!("{OUTCOME}{:02x}",id.as_bytes()[0]);
            let mut setup_cost=None;
            for price in [1,1000]{
                let config=Config{seed:129,a_gas_per_epoch:12_000,epoch_length:16,..Config::default()};
                let mut w=World::with_transform_escrow(config,task.clone(),1000,price).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                if let Some(previous)=setup_cost{assert_eq!(paid,previous);}else{setup_cost=Some(paid);}
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                while w.state.step<16{w.tick(None);}
                assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=256u64;let mut remaining=1000u64;let mut fees=0;let mut after_fees=0;
                let mut received=0;let mut submitted_at=None;let mut workspace_ok=false;let mut gas=0;
                for _ in 0..12{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    if submitted_at.is_some(){after_fees+=fee;}
                    balance=balance.checked_sub(fee).expect("fees before credit").checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();fees+=fee;received+=r.a_credited;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(remaining,w.state.transform_escrow.as_ref().unwrap().remaining_a);
                    assert_eq!(balance+remaining,1256-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if r.a_credited>0{
                        assert_eq!(r.a_credited,price);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged,20);assert!(submitted_at.is_none());
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        submitted_at=Some(e.step);
                    }
                    if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/earned-workspace")&&r.code==Code::Ok{
                        assert!(submitted_at.is_some());workspace_ok=true;
                    }
                }
                println!("S29_AUTONOMOUS_ESCROW id={id} price={price} root={hash} root_B={} install_A={paid} submitted_at={submitted_at:?} received={received} fees={fees} after_fees={after_fees} final_A={balance} escrow_A={remaining} workspace={workspace_ok} gas={gas} return={:?} storage_B={} replay=true",
                    raw.len(),w.state.organisms[&ORGANISM_ID].last_return,w.state.organisms[&ORGANISM_ID].storage_used);
                assert_eq!(received,price);assert!(submitted_at.is_some());
                let receipt=&w.state.objects[&key];
                assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);assert_eq!(receipt.bytes.len(),280);
                assert_eq!(receipt.bytes[0],input.len() as u8);
                assert_eq!(&receipt.bytes[1..33],Sha256::digest(&input).as_slice());
                assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                assert_eq!(w.state.transform_escrow.as_ref().unwrap().paid_at,submitted_at);
                assert_eq!(w.state.transform_escrow.as_ref().unwrap().paid_a,price);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(w.audit.iter().filter(|e|matches!(&e.action,Some(Action::Write{key:k,..}) if k==&key)).count(),1);
                if price==1000{
                    assert!(workspace_ok);assert_eq!(w.state.objects["/self/earned-workspace"].bytes,vec![0x37;2048]);
                    assert_eq!(w.state.objects["/self/earned-workspace"].version,0);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
                    assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap().finished);
                    assert_eq!(gas,0);assert!(fees>257);
                }else{
                    assert!(!workspace_ok);assert!(!w.state.objects.contains_key("/self/earned-workspace"));assert!(gas>0);
                }
            }
        }
    }


    #[test]
    fn s29_autonomous_persistent_earned_native(){
        let p=root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        for (id,input) in [("a",vec![44,7,2]),("b",vec![13,9,4,8,2])]{
        for price in [1u64,1000]{
        for persistent in [false,true]{
            let task=TransformTask{task_id:id.into(),examples:vec![],held_out_input:input.clone()};
            let key=format!("{OUTCOME}{:02x}",id.as_bytes()[0]);
            let config=Config{seed:129,a_gas_per_epoch:12000,epoch_length:16,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_escrow(config,task,1000,price)}
                else{World::with_transform_escrow(config,task,1000,price)}.unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            // Begin two ticks before boundary. The unchanged root reads then
            // submits, and its next autonomous action occurs at/after step32.
            while w.state.step<30{w.tick(None);}
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=1000u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut submitted_at=None;let mut worked_at=None;let mut post_fees=0u64;let mut gas=0;
            for step in 30..44{
                assert_eq!(w.state.step,step);
                if step==32{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);
                assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,1256-fees-expired);
                let e=w.audit.last().unwrap();
                if r.a_credited>0{
                    assert_eq!(r.a_credited,price);assert!(submitted_at.is_none());
                    assert_eq!(step,31);assert_eq!(r.code,Code::Ok);
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    submitted_at=Some(step);
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/earned-workspace")&&r.code==Code::Ok{
                    assert!(step>=32);assert!(worked_at.is_none());worked_at=Some(step);
                }
            }
            assert_eq!(credit,price);assert_eq!(submitted_at,Some(31));
            let receipt=&w.state.objects[&key];assert_eq!(receipt.owner,ORGANISM_ID);
            assert_eq!(receipt.version,0);assert_eq!(receipt.bytes.len(),280);
            assert_eq!(receipt.bytes[0],input.len() as u8);
            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&input).as_slice());
            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
            let success=persistent&&price==1000;
            assert_eq!(worked_at.is_some(),success);
            assert_eq!(w.state.objects.contains_key("/self/earned-workspace"),success);
            if success{
                assert_eq!(w.state.objects["/self/earned-workspace"].bytes,vec![0x37;2048]);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
                assert!(post_fees>0);assert_eq!(gas,0);
            }
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_AUTONOMOUS_PERSISTENT id={id} persistent={persistent} price={price} root={hash} root_B={} install_A={install} credit={credit} fees={fees} expired_A={expired} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} submitted_at={submitted_at:?} worked_at={worked_at:?} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
        }
    }

    fn chain_root()->Program{
        let mut p=root();let f=&mut p.functions[0];
        f.blocks.retain(|b|!matches!(b.id.as_str(),"workspace"|"worked"|"done"));
        let ctx=vec![Param{id:90,ty:Type::U32}];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions=vec![Instruction{id:90,op:Op::ConstU32(0)}];
                b.terminator=Terminator::Jump{target:"chain_header".into(),args:vec![90]};
            }else{
                b.params.insert(0,ctx[0].clone());
                match &mut b.terminator{
                    Terminator::Branch{true_args,false_args,..}=>{true_args.insert(0,90);false_args.insert(0,90);},
                    Terminator::Yield{next_args,..}=>next_args.insert(0,90),
                    Terminator::Return{value}=>{*value=90;b.instructions.clear();},
                    _=>panic!("unexpected root structure")
                }
            }
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="submitted").unwrap();
        b.terminator=Terminator::Branch{condition:13,if_true:"chain_credit".into(),true_args:vec![90,2],
            if_false:"failed".into(),false_args:vec![90]};
        // Missing credit is omitted by ActionResult serialization, so use
        // the actual JSON object field via a total string/bytes test? The
        // contracted paid sequence emits a positive U32 field on every Ok
        // receipt. For no-credit Ok, use a generic field extraction guard
        // in the existing VM; see the explicit failure path below.
        let mut feedback=ctx.clone();feedback.push(Param{id:2,ty:Type::Bytes});
        f.blocks.extend([
            Block{id:"chain_header".into(),params:ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:3,body:"chain_read".into(),body_args:vec![90],
                    done:"failed".into(),done_args:vec![90]}},
            Block{id:"chain_read".into(),params:ctx.clone(),instructions:vec![Instruction{id:10,op:literal(OFFER.as_bytes())}],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"offer".into(),next_args:vec![90]}},
            Block{id:"chain_credit".into(),params:feedback,instructions:vec![
                Instruction{id:10,op:literal(b"a_credited")},Instruction{id:11,op:Op::JsonFieldU32(2,10)},
                Instruction{id:12,op:Op::ConstU32(0)},Instruction{id:13,op:Op::EqU32(11,12)}
            ],terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![90],
                if_false:"chain_advance".into(),false_args:vec![90]}},
            Block{id:"chain_advance".into(),params:ctx,instructions:vec![
                Instruction{id:10,op:Op::ConstU32(1)},Instruction{id:11,op:Op::Add(90,10)}
            ],terminator:Terminator::Jump{target:"chain_header".into(),args:vec![11]}}
        ]);
        p.validate().expect("bounded sequential productive root");p
    }
    fn chain_tasks(first:u64)->Vec<(TransformTask,u64)>{
        [("a",vec![44,7,2],first),("b",vec![13,9,4,8,2],200),
            ("c",vec![27,2,1,4,8,6],200)].into_iter().map(|(id,input,price)|
                (TransformTask{task_id:id.into(),examples:vec![],held_out_input:input},price)).collect()
    }

    #[test]
    fn s29_zero_grant_productive_chain_native(){
        let p=chain_root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [1u64,200,1000]{
        for persistent in [false,true]{
            let tasks=chain_tasks(first);
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_sequence(config,tasks.clone(),1400)}
                else{World::with_transform_sequence(config,tasks.clone(),1400)}.unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=1400u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..54{
                assert_eq!(w.state.step,step);
                if step==32||step==48{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else{at48=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;post_credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,1656-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if !persistent||first==1{assert_eq!(settlements.len(),1);assert_eq!(post_credit,0);}
            if persistent&&first==1000{
                assert_eq!(settlements.len(),3);assert_eq!(post_credit,400);
                assert_eq!(gas,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert_eq!(at48,balance);
            }
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_ZERO_GRANT_CHAIN first={first} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }

    #[test]
    fn s29_productive_break_even_native(){
        let p=chain_root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [200u64,1000]{
        for later in [150u64,200,203,204,250]{
            let persistent=true;
            let mut tasks=chain_tasks(first);tasks[1].1=later;tasks[2].1=later;
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=if persistent{World::with_persistent_transform_sequence(config,tasks.clone(),1600)}
                else{World::with_transform_sequence(config,tasks.clone(),1600)}.unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=1600u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..54{
                assert_eq!(w.state.step,step);
                if step==32||step==48{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else{at48=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;post_credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,1856-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if first==1000||later>=200{
                assert_eq!(settlements.len(),3);assert_eq!(post_credit,2*later);
                assert_eq!(gas,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert_eq!(at48,balance);
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_BREAK_EVEN first={first} later={later} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }

    #[test]
    fn s29_long_finite_production_native(){
        let mut p=chain_root();
        let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{assert_eq!(*limit,3);*limit=12;}
        else{panic!("expected bounded loop");}
        p.validate().expect("typed 12-slot root");
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [200u64,1000]{
        for later in [150u64,204,250]{
            let persistent=true;
            let templates=chain_tasks(first);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{later})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;post_credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,11*later);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,later);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                if first==1000&&later==250{assert_eq!(payer,0);}
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_LONG_PRODUCTION first={first} later={later} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }

    #[test]
    fn s29_price_order_liquidity_native(){
        let mut p=chain_root();
        let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{assert_eq!(*limit,3);*limit=12;}
        else{panic!("expected bounded loop");}
        p.validate().expect("typed 12-slot root");
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [200u64,1000]{
        for tape in ["FLAT","LOW_FIRST","HIGH_FIRST","INTERLEAVED"]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PRICE_ORDER first={first} tape={tape} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }

    #[test]
    fn s29_prefix_capital_boundary_native(){
        let mut p=chain_root();
        let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{assert_eq!(*limit,3);*limit=12;}
        else{panic!("expected bounded loop");}
        p.validate().expect("typed 12-slot root");
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for (tape,predicted) in [("FLAT",186u64),("LOW_FIRST",327),("HIGH_FIRST",186),("INTERLEAVED",222)]{
        for first in [predicted-1,predicted,predicted+1]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{post_fees+=fee;post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PREFIX_CAPITAL first={first} tape={tape} predicted={predicted} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }


    // A paid history learner, not a predictor of unseen future opportunities.
    // 90=settled count, 91=observed cumulative post-bootstrap fees,
    // 92=observed subsequent credit, 93=maximum pre-credit deficit.
    fn reserve_history_root()->Program{
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=(90..=93).map(|id|Param{id,ty:Type::U32}).collect::<Vec<_>>();
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90,91,92,93];
        let fba=vec![90,91,92,93,2];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(91,Op::ConstU32(0)),i(92,Op::ConstU32(0)),i(93,Op::ConstU32(0))]);
            }else{
                b.params.splice(1..1,ctx[1..].iter().cloned());
            }
            let extend=|a:&mut Vec<u32>|{a.splice(1..1,[91,92,93]);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>extend(args),
                Terminator::Branch{true_args,false_args,..}=>{extend(true_args);extend(false_args);},
                Terminator::Yield{next_args,..}=>extend(next_args),
                Terminator::RepeatBounded{limit,body_args,done_args,..}=>{
                    *limit=12;extend(body_args);extend(done_args);
                },
                Terminator::Return{..}=>{},
                _=>panic!("unexpected chain graph")
            }
        }
        let offer=f.blocks.iter_mut().find(|b|b.id=="offer").unwrap();
        if let Terminator::Branch{if_true,..}=&mut offer.terminator{*if_true="measure_read_slot".into();}
        else{panic!("offer branch");}
        let paid=f.blocks.iter_mut().find(|b|b.id=="chain_credit").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut paid.terminator{
            *if_false="measure_paid_slot".into();false_args.extend([2,11]);
        }else{panic!("credit branch");}
        let done=f.blocks.iter_mut().find(|b|b.id=="failed").unwrap();
        done.instructions=vec![i(10,Op::ConstU32(12)),i(11,Op::EqU32(90,10))];
        done.terminator=Terminator::Branch{condition:11,if_true:"save_history".into(),true_args:args.clone(),
            if_false:"return_count".into(),false_args:args.clone()};
        let mut paid_params=fb.clone();paid_params.push(Param{id:3,ty:Type::U32});
        let paid_args=vec![90,91,92,93,2,3];
        let mut update_params=ctx.clone();update_params.push(Param{id:3,ty:Type::U32});
        // All quantities bounded by the finite <=4096 payer + 256 bootstrap,
        // and actual fees; no underflow in the deficit branch.
        f.blocks.extend([
            Block{id:"measure_read_slot".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"compute".into(),true_args:fba.clone(),
                    if_false:"measure_read".into(),false_args:fba.clone()}},
            Block{id:"measure_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"gas_charged")),i(11,Op::JsonFieldU32(2,10)),
                i(12,literal(b"vm_gas_charged")),i(13,Op::JsonFieldU32(2,12)),
                i(14,Op::Add(11,13)),i(15,Op::Add(91,14))],
                terminator:Terminator::Jump{target:"compute".into(),args:vec![90,15,92,93,2]}},
            Block{id:"measure_paid_slot".into(),params:paid_params.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"chain_advance".into(),true_args:args.clone(),
                    if_false:"measure_paid".into(),false_args:paid_args}},
            Block{id:"measure_paid".into(),params:paid_params,instructions:vec![
                i(10,literal(b"gas_charged")),i(11,Op::JsonFieldU32(2,10)),
                i(12,literal(b"vm_gas_charged")),i(13,Op::JsonFieldU32(2,12)),
                i(14,Op::Add(11,13)),i(15,Op::Add(91,14)),
                i(16,Op::Add(92,93)),i(17,Op::ConstU32(1)),i(18,Op::Add(16,17)),
                i(19,Op::Div(15,18)),i(20,Op::ConstU32(0)),i(21,Op::EqU32(19,20))],
                terminator:Terminator::Branch{condition:21,if_true:"keep_reserve".into(),true_args:vec![90,15,92,93,3],
                    if_false:"raise_reserve".into(),false_args:vec![90,15,92,93,3]}},
            Block{id:"keep_reserve".into(),params:update_params.clone(),instructions:vec![i(10,Op::Add(92,3))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90,91,10,93]}},
            Block{id:"raise_reserve".into(),params:update_params,instructions:vec![
                i(10,Op::Sub(91,92)),i(11,Op::Add(92,3))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90,91,11,10]}},
            Block{id:"save_history".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::PackU16Le(93)),i(11,Op::PackU16Le(91)),i(12,Op::PackU16Le(92)),
                i(13,Op::Concat(10,11)),i(14,Op::Concat(13,12)),
                i(15,literal(b"/self/learned/production-reserve-le")),i(16,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![15,14,16],next:"history_saved".into(),next_args:args.clone()}},
            Block{id:"history_saved".into(),params:fb,instructions:vec![],terminator:Terminator::Return{value:90}},
            Block{id:"return_count".into(),params:ctx,instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("typed reserve history root");p
    }

    #[test]
    fn s29_reserve_history_native(){
        let p=reserve_history_root();
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for tape in ["FLAT","LOW_FIRST","HIGH_FIRST","INTERLEAVED"]{
        for first in [1000u64,1500]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut observed_deficit=0u64;let mut expected_history=None;
            let mut saved_at=None;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{
                    post_fees+=fee;
                    observed_deficit=observed_deficit.max(post_fees.saturating_sub(post_credit));
                    post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/learned/production-reserve-le") && r.code==Code::Ok{
                    assert!(expected_history.is_some());assert!(saved_at.is_none());saved_at=Some(step);
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                    if slot==11{expected_history=Some([observed_deficit,post_fees,post_credit]);}
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let learned=w.state.objects.get("/self/learned/production-reserve-le");
            if let Some(object)=learned{
                let expected=expected_history.expect("complete history before save");
                assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                let bytes=expected.iter().flat_map(|n|u16::try_from(*n).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(object.bytes,bytes);assert!(saved_at.is_some());
            }else{assert!(saved_at.is_none());}
            if first==1500{assert_eq!(settlements.len(),12);assert!(learned.is_some());}
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RESERVE_HISTORY first={first} tape={tape} saved_at={saved_at:?} expected_history={expected_history:?} learned={} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",learned.is_some(),raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }

    fn reserve_total_fee_root()->Program{
        let mut p=reserve_history_root();
        for id in ["measure_read","measure_paid"]{
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id==id).unwrap();
            assert_eq!(b.instructions[0].id,10);
            assert_eq!(b.instructions[4].id,14);
            b.instructions.splice(0..5,[
                Instruction{id:10,op:literal(b"f")},
                Instruction{id:14,op:Op::JsonFieldU32(2,10)}
            ]);
        }
        p.validate().expect("typed total fee history root");p
    }

    #[test]
    fn s29_reserve_fee_representation_native(){
        for mode in 0..4{
        let p=if mode<2{
            let mut p=chain_root();
            let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
            else{panic!("expected bounded loop");}
            p
        }else if mode==2{reserve_history_root()}else{reserve_total_fee_root()};
        p.validate().unwrap();
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        let first=1000u64;
        for tape in ["FLAT","LOW_FIRST","HIGH_FIRST","INTERLEAVED"]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            if mode==1||mode==3{w.state.transform_escrow.as_mut().unwrap().fee_total_feedback=Some(true);}
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut observed_deficit=0u64;let mut expected_history=None;
            let mut saved_at=None;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{
                    post_fees+=fee;
                    observed_deficit=observed_deficit.max(post_fees.saturating_sub(post_credit));
                    post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/learned/production-reserve-le") && r.code==Code::Ok{
                    assert!(expected_history.is_some());assert!(saved_at.is_none());saved_at=Some(step);
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                    if slot==11{expected_history=Some([observed_deficit,post_fees,post_credit]);}
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let learned=w.state.objects.get("/self/learned/production-reserve-le");
            if let Some(object)=learned{
                let expected=expected_history.expect("complete history before save");
                assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                let bytes=expected.iter().flat_map(|n|u16::try_from(*n).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(object.bytes,bytes);assert!(saved_at.is_some());
            }else{assert!(saved_at.is_none());}
            if mode<2{assert!(learned.is_none());}
            if mode==2{assert_eq!(settlements.len(),12);assert!(learned.is_some());}
            if mode==3&&settlements.len()==12{assert!(learned.is_some());}
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RESERVE_FEE_REP mode={mode} first={first} tape={tape} saved_at={saved_at:?} expected_history={expected_history:?} learned={} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",learned.is_some(),raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }


    // One exact sample, not a full-history estimator. No new feedback field.
    fn selective_cost_sample_root(slot:u32)->Program{
        assert!((1..12).contains(&slot));
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=(90..=92).map(|id|Param{id,ty:Type::U32}).collect::<Vec<_>>();
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90,91,92];let fba=vec![90,91,92,2];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(91,Op::ConstU32(0)),i(92,Op::ConstU32(0))]);
            }else{b.params.splice(1..1,ctx[1..].iter().cloned());}
            let extend=|a:&mut Vec<u32>|{a.splice(1..1,[91,92]);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>extend(args),
                Terminator::Branch{true_args,false_args,..}=>{extend(true_args);extend(false_args);},
                Terminator::Yield{next_args,..}=>extend(next_args),
                Terminator::RepeatBounded{limit,body_args,done_args,..}=>{
                    *limit=12;extend(body_args);extend(done_args);
                },
                Terminator::Return{..}=>{},
                _=>panic!("unexpected chain graph")
            }
        }
        let offer=f.blocks.iter_mut().find(|b|b.id=="offer").unwrap();
        if let Terminator::Branch{if_true,..}=&mut offer.terminator{*if_true="sample_read_slot".into();}
        else{panic!("offer branch");}
        let paid=f.blocks.iter_mut().find(|b|b.id=="chain_credit").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut paid.terminator{
            *if_false="sample_paid_slot".into();false_args.extend([2,11]);
        }else{panic!("credit branch");}
        let done=f.blocks.iter_mut().find(|b|b.id=="failed").unwrap();
        done.instructions=vec![i(10,Op::ConstU32(12)),i(11,Op::EqU32(90,10))];
        done.terminator=Terminator::Branch{condition:11,if_true:"save_sample".into(),true_args:args.clone(),
            if_false:"return_count".into(),false_args:args.clone()};
        let mut paid_params=fb.clone();paid_params.push(Param{id:3,ty:Type::U32});
        f.blocks.extend([
            Block{id:"sample_read_slot".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(slot)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"sample_read".into(),true_args:fba.clone(),
                    if_false:"compute".into(),false_args:fba.clone()}},
            Block{id:"sample_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"gas_charged")),i(11,Op::JsonFieldU32(2,10)),
                i(12,literal(b"vm_gas_charged")),i(13,Op::JsonFieldU32(2,12)),
                i(14,Op::Add(11,13))],
                terminator:Terminator::Jump{target:"compute".into(),args:vec![90,14,92,2]}},
            Block{id:"sample_paid_slot".into(),params:paid_params.clone(),instructions:vec![
                i(10,Op::ConstU32(slot)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"sample_paid".into(),true_args:vec![90,91,92,2,3],
                    if_false:"chain_advance".into(),false_args:args.clone()}},
            Block{id:"sample_paid".into(),params:paid_params,instructions:vec![
                i(10,literal(b"gas_charged")),i(11,Op::JsonFieldU32(2,10)),
                i(12,literal(b"vm_gas_charged")),i(13,Op::JsonFieldU32(2,12)),
                i(14,Op::Add(11,13)),i(15,Op::Add(91,14))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90,15,3]}},
            Block{id:"save_sample".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(slot)),i(11,Op::PackU16Le(10)),i(12,Op::PackU16Le(91)),
                i(13,Op::PackU16Le(92)),i(14,Op::Concat(11,12)),i(15,Op::Concat(14,13)),
                i(16,literal(b"/self/learned/production-sample-le")),i(17,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,15,17],next:"sample_saved".into(),next_args:args.clone()}},
            Block{id:"sample_saved".into(),params:fb,instructions:vec![],terminator:Terminator::Return{value:90}},
            Block{id:"return_count".into(),params:ctx,instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("typed selective cost sample");p
    }

    #[test]
    fn s29_selective_cost_sample_native(){
        for sample_slot in [0u32,1,11]{
        let p=if sample_slot==0{
            let mut p=chain_root();
            let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
            else{panic!("expected bounded loop");}
            p
        }else{selective_cost_sample_root(sample_slot)};
        p.validate().unwrap();
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        let first=1000u64;
        for tape in ["FLAT","LOW_FIRST","HIGH_FIRST","INTERLEAVED"]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut expected_history=None;let mut sample_read_fee=None;
            let mut saved_at=None;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{
                    post_fees+=fee;
                    post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                    if sample_slot!=0 && slot==sample_slot as usize{assert!(sample_read_fee.is_none());sample_read_fee=Some(fee);}
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/learned/production-sample-le") && r.code==Code::Ok{
                    assert!(expected_history.is_some());assert!(saved_at.is_none());saved_at=Some(step);
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                    if sample_slot!=0 && slot==sample_slot as usize{
                        expected_history=Some([sample_slot as u64,sample_read_fee.expect("sample read")+fee,r.a_credited]);
                    }
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let learned=w.state.objects.get("/self/learned/production-sample-le");
            if let Some(object)=learned{
                let expected=expected_history.expect("complete history before save");
                assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                let bytes=expected.iter().flat_map(|n|u16::try_from(*n).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(object.bytes,bytes);assert!(saved_at.is_some());
            }else{assert!(saved_at.is_none());}
            if sample_slot==0{assert_eq!(settlements.len(),12);assert!(learned.is_none());}
            else if settlements.len()==12{assert!(learned.is_some());}
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_SELECTIVE_SAMPLE sample_slot={sample_slot} first={first} tape={tape} saved_at={saved_at:?} expected_history={expected_history:?} learned={} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",learned.is_some(),raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
    }


    // Once-only, in-episode use of the observed cost; no future price input.
    // The sham pays identical observation and decision arithmetic, but continues.
    fn sample_liquidity_gate_root(use_sample:bool)->Program{
        let mut p=selective_cost_sample_root(1);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=(90..=92).map(|id|Param{id,ty:Type::U32}).collect::<Vec<_>>();
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90,91,92];let fba=vec![90,91,92,2];
        let sampled=f.blocks.iter_mut().find(|b|b.id=="sample_paid").unwrap();
        if let Terminator::Jump{target,..}=&mut sampled.terminator{*target="sample_gate_read".into();}
        else{panic!("sample paid jump");}
        f.blocks.extend([
            Block{id:"sample_gate_read".into(),params:ctx.clone(),
                instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"sample_gate_reply".into(),next_args:args.clone()}},
            Block{id:"sample_gate_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"sample_gate_decide".into(),true_args:fba,
                    if_false:"sample_gate_stop".into(),false_args:args.clone()}},
            Block{id:"sample_gate_decide".into(),params:fb,instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::Div(13,91)),i(15,Op::ConstU32(0)),i(16,Op::EqU32(14,15))],
                terminator:Terminator::Branch{condition:16,if_true:if use_sample{"sample_gate_stop".into()}else{"chain_advance".into()},
                    true_args:args.clone(),if_false:"chain_advance".into(),false_args:args.clone()}},
            Block{id:"sample_gate_stop".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(90,10))],
                terminator:Terminator::Return{value:11}}
        ]);
        p.validate().expect("typed sampled liquidity decision");p
    }

    #[test]
    fn s29_sample_liquidity_gate_native(){
        for mode in 0..4{
        let sample_slot=if mode==0{0u32}else{1};
        let p=if mode==0{
            let mut p=chain_root();
            let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
            else{panic!("expected bounded loop");}
            p
        }else if mode==1{selective_cost_sample_root(1)}else{sample_liquidity_gate_root(mode==3)};
        p.validate().unwrap();
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [250u64,350,1000]{
        for tape in ["FLAT","LOW_FIRST","HIGH_FIRST","INTERLEAVED"]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Same sum (2244A) across all 11 later offers; the mixed
            // tapes use exactly the same multiset, changing only order.
            let prices:[u64;11]=match tape{
                "FLAT"=>[204;11],
                "LOW_FIRST"=>[150,150,150,150,204,204,204,258,258,258,258],
                "HIGH_FIRST"=>[258,258,258,258,204,204,204,150,150,150,150],
                _=>[150,258,150,258,204,150,258,204,150,258,204]
            };
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut expected_history=None;let mut sample_read_fee=None;
            let mut saved_at=None;let mut gate_status=None;let mut gate_step=None;let mut after_gate_read=false;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{
                    post_fees+=fee;
                    post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                    if sample_slot!=0 && slot==sample_slot as usize{assert!(sample_read_fee.is_none());sample_read_fee=Some(fee);}
                }
                if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                    assert!(mode>=2);assert!(gate_status.is_none());assert_eq!(settlements.len(),2);
                    let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                    assert_eq!(v["a_available"].as_u64(),Some(balance));
                    gate_status=Some(balance);gate_step=Some(step);
                }
                if gate_step.is_some_and(|s|step>s)&&matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER){
                    after_gate_read=true;
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/learned/production-sample-le") && r.code==Code::Ok{
                    assert!(expected_history.is_some());assert!(saved_at.is_none());saved_at=Some(step);
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                    if sample_slot!=0 && slot==sample_slot as usize{
                        expected_history=Some([sample_slot as u64,sample_read_fee.expect("sample read")+fee,r.a_credited]);
                    }
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let learned=w.state.objects.get("/self/learned/production-sample-le");
            if let Some(object)=learned{
                let expected=expected_history.expect("complete history before save");
                assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                let bytes=expected.iter().flat_map(|n|u16::try_from(*n).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(object.bytes,bytes);assert!(saved_at.is_some());
            }else{assert!(saved_at.is_none());}
            if sample_slot==0{assert!(learned.is_none());}
            else if settlements.len()==12{assert!(learned.is_some());}
            if first==1000{assert_eq!(settlements.len(),12);}
            if let (Some(status),Some(sample))=(gate_status,expected_history){
                if mode==3&&status<sample[1]{
                    assert!(!after_gate_read);assert_eq!(settlements.len(),2);
                }
                if first==1000{assert!(after_gate_read);assert!(status>=sample[1]);}
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_SAMPLE_GATE mode={mode} sample_slot={sample_slot} first={first} gate_status={gate_status:?} gate_step={gate_step:?} after_gate_read={after_gate_read} tape={tape} saved_at={saved_at:?} expected_history={expected_history:?} learned={} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",learned.is_some(),raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
        }
    }


    // Matched arithmetic, differing only in whether the divisor is the
    // measured cost, a frozen calibrated constant, or ignored for sham.
    fn sample_transfer_gate_root(mode:u32)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=sample_liquidity_gate_root(mode!=1);
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="sample_gate_decide").unwrap();
        let pos=b.instructions.iter().position(|i|i.id==14).unwrap();
        assert_eq!(b.instructions[pos].op,Op::Div(13,91));
        b.instructions.insert(pos,Instruction{id:17,op:Op::ConstU32(239)});
        if mode==2{b.instructions[pos+1].op=Op::Div(13,17);}
        p.validate().expect("matched cost transfer gate");p
    }

    #[test]
    fn s29_sample_threshold_transfer_native(){
        for mode in 0..4{
        let sample_slot=if mode==0{0u32}else{1};
        let p=if mode==0{
            let mut p=chain_root();
            let header=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
            else{panic!("expected bounded loop");}
            p
        }else{sample_transfer_gate_root(mode)};
        p.validate().unwrap();
        let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [350u64,450,550,1000]{
        for tape in ["SHORT_SHORT","LONG_LONG","SHORT_LONG","LONG_SHORT"]{
            let persistent=true;
            let templates=chain_tasks(first);
            // Freeze the old flat price and change only input cost at
            // sampled slot1 and decision-target slot2. No future observation.
            let prices=[204u64;11];
            assert_eq!(prices.iter().sum::<u64>(),2244);
            let tasks=(0..12usize).map(|slot|{
                let mut task=templates[slot%3].0.clone();
                task.task_id=char::from(b'a'+slot as u8).to_string();
                if (slot==1&&matches!(tape,"LONG_LONG"|"LONG_SHORT")) ||
                    (slot==2&&matches!(tape,"LONG_LONG"|"SHORT_LONG")){
                    task.held_out_input=vec![255;96];
                }
                (task,if slot==0{first}else{prices[slot-1]})
            }).collect::<Vec<_>>();
            let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            assert!(matches!(World::with_transform_sequence(config.clone(),tasks.clone(),3750),Err(Code::BadRequest)));
            let mut duplicate=tasks.clone();duplicate[11].0.task_id=duplicate[0].0.task_id.clone();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),duplicate,3750),Err(Code::BadRequest)));
            let mut too_long=tasks.clone();let mut extra=tasks[0].clone();extra.0.task_id="m".into();too_long.push(extra);
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),too_long,3750),Err(Code::BadRequest)));
            let required=tasks.iter().map(|(_,p)|*p).sum::<u64>();
            assert!(matches!(World::with_long_persistent_transform_sequence(config.clone(),tasks.clone(),required-1),Err(Code::BadRequest)));
            let mut w=World::with_long_persistent_transform_sequence(config,tasks.clone(),3750).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(previous)=install{assert_eq!(paid,previous);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut earned=0u64;let mut payer=3750u64;
            let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut post_fees=0u64;let mut post_credit=0u64;let mut gas=0;
            let mut at32=0u64;let mut at48=0u64;let mut at64=0u64;
            let mut min_post=u64::MAX;
            let mut expected_history=None;let mut sample_read_fee=None;
            let mut saved_at=None;let mut gate_status=None;let mut gate_step=None;let mut after_gate_read=false;
            let mut settlements=Vec::new();let mut reads=Vec::new();
            for step in 30..70{
                assert_eq!(w.state.step,step);
                if step==32||step==48||step==64{
                    let kept=if persistent{earned}else{0};
                    expired+=balance-kept;balance=kept;
                    if step==32{at32=kept;}else if step==48{at48=kept;}else{at64=kept;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                if persistent{
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                }
                balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                if step>=32{
                    post_fees+=fee;
                    post_credit+=r.a_credited;
                    min_post=min_post.min(balance);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                if r.code==Code::Gas{gas+=1;}
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,persistent.then_some(earned));
                assert_eq!(balance+payer,4006-fees-expired);
                let e=w.audit.last().unwrap();
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                    if sample_slot!=0 && slot==sample_slot as usize{assert!(sample_read_fee.is_none());sample_read_fee=Some(fee);}
                }
                if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                    assert!(mode>=1);assert!(gate_status.is_none());assert_eq!(settlements.len(),2);
                    let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                    assert_eq!(v["a_available"].as_u64(),Some(balance));
                    gate_status=Some(balance);gate_step=Some(step);
                }
                if gate_step.is_some_and(|s|step>s)&&matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER){
                    after_gate_read=true;
                }
                if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/learned/production-sample-le") && r.code==Code::Ok{
                    assert!(expected_history.is_some());assert!(saved_at.is_none());saved_at=Some(step);
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                    settlements.push((step,slot,*price,balance));
                    if sample_slot!=0 && slot==sample_slot as usize{
                        expected_history=Some([sample_slot as u64,sample_read_fee.expect("sample read")+fee,r.a_credited]);
                    }
                }
            }
            assert_eq!(settlements[0].0,31);assert_eq!(settlements[0].2,first);
            assert_eq!(credit,tasks.iter().take(settlements.len()).map(|(_,p)|*p).sum::<u64>());
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<settlements.len());
                if slot<settlements.len(){
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if settlements.len()==12{
                assert_eq!(post_credit,2244);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                assert!(settlements.iter().skip(1).all(|(s,_,_,_)|*s>=32));
                assert!(settlements.last().unwrap().0>=48);
                assert_eq!(at64,balance);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert!(escrow.sequence.as_ref().unwrap().pending.is_empty());
                assert_eq!(escrow.paid_a,prices[10]);
                assert_eq!(escrow.sequence.as_ref().unwrap().settled.len(),12);
                assert_eq!(payer,3750-first-2244);
            }
            let learned=w.state.objects.get("/self/learned/production-sample-le");
            if let Some(object)=learned{
                let expected=expected_history.expect("complete history before save");
                assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                let bytes=expected.iter().flat_map(|n|u16::try_from(*n).unwrap().to_le_bytes()).collect::<Vec<_>>();
                assert_eq!(object.bytes,bytes);assert!(saved_at.is_some());
            }else{assert!(saved_at.is_none());}
            if sample_slot==0{assert!(learned.is_none());}
            else if settlements.len()==12{assert!(learned.is_some());}
            if let (Some(status),Some(sample))=(gate_status,expected_history){
                let threshold=if mode==2{239}else{sample[1]};
                if mode>=2&&status<threshold{
                    assert!(!after_gate_read);assert_eq!(settlements.len(),2);
                }
            }
            let net=post_credit as i64-post_fees as i64;
            assert_eq!(balance as i64-at32 as i64,net);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_SAMPLE_TRANSFER mode={mode} sample_slot={sample_slot} first={first} gate_status={gate_status:?} gate_step={gate_step:?} after_gate_read={after_gate_read} tape={tape} saved_at={saved_at:?} expected_history={expected_history:?} learned={} min_post_A={min_post} net={net} persistent={persistent} root={hash} root_B={} install_A={paid} settled={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?}",learned.is_some(),raw.len(),settlements.len(),w.state.organisms[&ORGANISM_ID].last_return);
        }
        }
        }
    }


    // Fixed policies only: no oracle price, no learning or changing the world.
    // Count is resolved slots (paid or declined), not the receipt count.
    fn decline_choice_root(mode:u32)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut work=ctx.clone();
        for id in [14,16,18]{work.push(Param{id,ty:Type::Bytes});}
        work.push(Param{id:19,ty:Type::U32});
        let args=vec![90,14,16,18,19];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        let pos=compute.instructions.iter().position(|i|i.id==20).unwrap();
        let tail=compute.instructions.split_off(pos);
        let submit=compute.terminator.clone();
        compute.instructions.extend([i(26,Op::ConstU32(1)),i(27,Op::EqU32(90,26))]);
        compute.terminator=Terminator::Branch{condition:27,if_true:"middle_decision".into(),true_args:args.clone(),
            if_false:"produce_receipt".into(),false_args:args.clone()};
        let yes=if mode==2{"decline_middle"}else{"produce_receipt"};
        let no=if mode==1{"produce_receipt"}else{"decline_middle"};
        f.blocks.extend([
            Block{id:"middle_decision".into(),params:work.clone(),instructions:vec![
                i(26,Op::ConstU32(32)),i(27,Op::Div(19,26)),i(28,Op::ConstU32(0)),i(29,Op::EqU32(27,28))],
                terminator:Terminator::Branch{condition:29,if_true:yes.into(),true_args:args.clone(),
                    if_false:no.into(),false_args:args.clone()}},
            Block{id:"produce_receipt".into(),params:work.clone(),instructions:tail,terminator:submit},
            Block{id:"decline_middle".into(),params:work,instructions:vec![
                i(10,literal(DECLINE.as_bytes())),i(11,Op::Concat(10,14)),
                i(12,Op::PackByte(90)),i(13,literal(&[0;7])),i(15,Op::Concat(12,13)),
                i(17,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![11,15,17],next:"decline_written".into(),next_args:vec![90]}},
            Block{id:"decline_written".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"chain_advance".into(),true_args:vec![90],
                    if_false:"failed".into(),false_args:vec![90]}}
        ]);
        p.validate().expect("typed finite choice root");p
    }

    #[test]
    fn s29_autonomous_decline_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else{decline_choice_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
            for long in [false,true]{
            for middle_price in [1u64,600]{
                let mut tasks=chain_tasks(first);
                if long{tasks[1].0.held_out_input=vec![255;96];}
                tasks[1].1=middle_price;tasks[2].1=400;
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_declining_transform_sequence(config,tasks.clone(),2200).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,2200u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut gas)=(0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                for step in 30..54{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else{at48=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,2456-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                    }
                    if r.a_credited>0{
                        assert!(slot<3);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert_eq!(slot,1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        let key=format!("{DECLINE}62");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,1u64.to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}62"),offer_version:1,step});
                        assert_eq!(w.state.objects[OFFER].version,2);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[2].0);
                        assert!(mode==2||(mode==3&&long));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode<=1||(mode==3&&!long){assert!(declines.is_empty());}
                if settlements.len()+declines.len()==3{
                    assert!(settlements.iter().any(|s|s.1==2));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_DECLINE_CHOICE mode={mode} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }


    // Paid compact discovery before acquiring the expensive middle payload.
    // Fixed policy ablation, not a learned cost estimate.
    fn summary_choice_root(mode:u32)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=chain_root();let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90];let fba=vec![90,2];
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="summary_dispatch".into();}
        else{panic!("bounded chain");}
        let mut decode=vec![
            i(10,Op::ConstU32(3)),i(11,Op::ByteAt(2,10)),
            i(12,Op::ConstU32(4)),i(13,Op::ByteAt(2,12)),
            i(14,Op::ConstU32(5)),i(15,Op::ByteAt(2,14)),
            i(16,Op::Add(15,15))
        ];
        // Eight doublings decode the high byte of the LE price.
        for id in 17..=23{decode.push(i(id,Op::Add(id-1,id-1)));}
        decode.extend([
            i(24,Op::Add(13,23)),i(25,Op::ConstU32(200)),
            i(26,Op::Add(11,11)),i(27,Op::Add(25,26)),
            i(28,Op::Div(24,27)),i(29,Op::ConstU32(0)),i(30,Op::EqU32(28,29))
        ]);
        let reject=if mode==1{"chain_read"}else{"summary_decline"};
        let accept=if mode==2{"summary_decline"}else{"chain_read"};
        // Keep the same branch arity in all modes using an adapter.
        let reject=if reject=="chain_read"{"summary_accept"}else{reject};
        let accept=if accept=="chain_read"{"summary_accept"}else{accept};
        f.blocks.extend([
            Block{id:"summary_dispatch".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"summary_read".into(),true_args:args.clone(),
                    if_false:"chain_read".into(),false_args:args.clone()}},
            Block{id:"summary_read".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/transform-summary/1"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_reply".into(),next_args:args.clone()}},
            Block{id:"summary_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_shape".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_shape".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::Len(11)),
                i(13,Op::ConstU32(6)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"summary_version".into(),true_args:vec![90,11],
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_version".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(2)),i(12,Op::Slice(2,10,11)),
                i(13,literal(&[1,0])),i(14,Op::EqBytes(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"summary_decide".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_decide".into(),params:fb.clone(),instructions:decode,
                terminator:Terminator::Branch{condition:30,if_true:reject.into(),true_args:fba.clone(),
                    if_false:accept.into(),false_args:fba.clone()}},
            Block{id:"summary_accept".into(),params:fb.clone(),instructions:vec![],
                terminator:Terminator::Jump{target:"chain_read".into(),args:args.clone()}},
            Block{id:"summary_decline".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),i(12,Op::Slice(2,10,11)),
                i(13,Op::HexEncode(12)),i(14,literal(DECLINE.as_bytes())),i(15,Op::Concat(14,13)),
                i(16,Op::PackByte(90)),i(17,literal(&[0;7])),i(18,Op::Concat(16,17)),
                i(19,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![15,18,19],next:"summary_declined".into(),next_args:args.clone()}},
            Block{id:"summary_declined".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"chain_advance".into(),true_args:args.clone(),
                    if_false:"failed".into(),false_args:args}}
        ]);
        p.validate().expect("typed summary choice root");p
    }

    #[test]
    fn s29_summary_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else{summary_choice_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
            for long in [false,true]{
            for middle_price in [1u64,250,600]{
            for summary_fee in [2u64,32]{
                let mut tasks=chain_tasks(first);
                if long{tasks[1].0.held_out_input=vec![255;96];}
                tasks[1].1=middle_price;tasks[2].1=400;
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_summarized_transform_sequence(config,tasks.clone(),2200,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,2200u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut gas)=(0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summary_at=None;let mut middle_reads=0u64;
                let want_decline=mode==2||(mode==3&&middle_price<200+2*tasks[1].0.held_out_input.len() as u64);
                for step in 30..54{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else{at48=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,2456-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/transform-summary/1")&&r.code==Code::Ok{
                        assert_eq!(slot,1);assert!(mode>0);assert!(summary_at.is_none());
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![b'b',1,0,tasks[1].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(middle_price as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summary_at=Some(step);
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot==1{middle_reads+=1;if mode>0{assert!(summary_at.is_some());assert!(!want_decline);}}
                    }
                    if r.a_credited>0{
                        assert!(slot<3);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert_eq!(slot,1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summary_at.is_some_and(|s|s<step));assert_eq!(middle_reads,0);
                        let key=format!("{DECLINE}62");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,1u64.to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}62"),offer_version:1,step});
                        assert_eq!(w.state.objects[OFFER].version,2);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[2].0);
                        assert!(want_decline);
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if !want_decline{assert!(declines.is_empty());}
                if mode==0{assert!(summary_at.is_none());}
                if summary_at.is_some()&&want_decline{assert_eq!(middle_reads,0);}
                if settlements.len()+declines.len()==3{
                    assert!(settlements.iter().any(|s|s.1==2));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_SUMMARY_CHOICE mode={mode} summary_fee={summary_fee} summary_at={summary_at:?} middle_reads={middle_reads} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
            }
        }
    }



    // Four reuse occasions in one finite world. No reset or reinstall.
    fn repeated_summary_choice_root(mode:u32)->Program{
        let mut p=if mode==0{chain_root()}else{summary_choice_root(mode)};
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12;}
        else{panic!("bounded chain");}
        if mode==0{p.validate().unwrap();return p;}
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        dispatch.instructions=vec![i(10,Op::ConstU32(3)),i(11,Op::Mod(90,10)),
            i(12,Op::ConstU32(1)),i(13,Op::EqU32(11,12))];
        if let Terminator::Branch{condition,..}=&mut dispatch.terminator{*condition=13;}
        else{panic!("dispatch branch");}
        let read=f.blocks.iter_mut().find(|b|b.id=="summary_read").unwrap();
        read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::EqU32(90,10))];
        read.terminator=Terminator::Branch{condition:11,if_true:"summary_read_ten".into(),
            true_args:vec![90],if_false:"summary_read_digit".into(),false_args:vec![90]};
        let version=f.blocks.iter_mut().find(|b|b.id=="summary_version").unwrap();
        version.instructions[3].op=Op::PackU16Le(90);
        f.blocks.extend([
            Block{id:"summary_read_ten".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/transform-summary/10"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_reply".into(),next_args:vec![90]}},
            Block{id:"summary_read_digit".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(48)),i(11,Op::Add(90,10)),i(12,Op::PackByte(11)),
                i(13,literal(b"/sys/transform-summary/")),i(14,Op::Concat(13,12))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![14],next:"summary_reply".into(),next_args:vec![90]}}
        ]);
        p.validate().expect("typed repeated summary choice");p
    }

    #[test]
    fn s29_repeated_summary_choice_native(){
        for mode in 0..4{
            let p=repeated_summary_choice_root(mode);
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,650,1000]{
            for tape in ["LOW_FIRST","HIGH_FIRST","INTERLEAVED","REVERSE"]{
            for summary_fee in [2u64,32]{
                // Equal opportunity multiset, different ordering.
                let choices:[(bool,u64);4]=match tape{
                    "LOW_FIRST"=>[(false,1),(true,250),(false,250),(true,600)],
                    "HIGH_FIRST"=>[(true,600),(false,250),(true,250),(false,1)],
                    "INTERLEAVED"=>[(false,250),(true,600),(false,1),(true,250)],
                    _=>[(true,250),(false,1),(true,600),(false,250)]
                };
                let templates=chain_tasks(first);
                let tasks=(0..12usize).map(|slot|{
                    let mut task=templates[slot%3].0.clone();
                    task.task_id=char::from(b'a'+slot as u8).to_string();
                    let price=if slot==0{first}else if slot%3==1{
                        let (long,price)=choices[slot/3];
                        if long{task.held_out_input=vec![255;96];}price
                    }else{250};
                    (task,price)
                }).collect::<Vec<_>>();
                assert_eq!(tasks.iter().map(|(_,p)|*p).sum::<u64>(),first+2851);
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_long_summarized_transform_sequence(config,tasks.clone(),4096,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,4096u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut at64,mut gas)=(0u64,0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summaries=Vec::new();
                let want_decline=|slot:usize|slot%3==1&&(mode==2||(mode==3&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64));
                let mut milestones=Vec::new();
                for step in 30..78{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48||step==64{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else if step==48{at48=balance;}else{at64=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,4352-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<12&&slot%3==1&&mode>0);
                        assert!(!summaries.iter().any(|(_,i)|*i==slot));
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![tasks[slot].0.task_id.as_bytes()[0],slot as u8,0,tasks[slot].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(tasks[slot].1 as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summaries.push((step,slot));
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<12);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot%3==1&&mode>0{assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot));}
                    }
                    if r.a_credited>0{
                        assert!(slot<12);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert!(slot<12&&slot%3==1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!reads.iter().any(|(_,i)|*i==slot));
                        let id=tasks[slot].0.task_id.as_bytes()[0];let key=format!("{DECLINE}{id:02x}");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,(slot as u64).to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}{id:02x}"),offer_version:slot as u64,step});
                        assert_eq!(w.state.objects[OFFER].version,slot as u64+1);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[slot+1].0);
                        assert!(want_decline(slot));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                    let resolved=settlements.len()+declines.len();
                    if resolved>0&&resolved%3==0&&milestones.len()<resolved/3{milestones.push((step,resolved,balance,post_fees,post_credit));}
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode<=1{assert!(declines.is_empty());}
                if mode==0{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==12{
                    assert!(settlements.iter().any(|s|s.1==11));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                    assert_eq!(milestones.len(),4);
                    if mode>0{assert_eq!(summaries.len(),4);}
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_REPEATED_CHOICE mode={mode} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }



    // A real paid code replacement, not a policy flag. Candidate is supplied
    // by the researcher as a literal, never preinstalled by the host.
    fn six_slot_continuation()->Program{
        let mut p=chain_root();
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}
        else{panic!("bounded continuation");}
        p.validate().unwrap();p
    }

    fn earned_upgrade_root(activate:bool)->Program{
        let mut p=repeated_summary_choice_root(3);
        let candidate=six_slot_continuation();
        let hash=candidate.content_hash().unwrap();
        let bytes=candidate.canonical_bytes();
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="upgrade_dispatch".into();}
        else{panic!("bounded root");}
        f.blocks.extend([
            Block{id:"upgrade_dispatch".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"upgrade_install".into(),true_args:vec![90],
                    if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"upgrade_install".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(format!("/self/versions/{hash}").as_bytes())),i(11,literal(&bytes)),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"upgrade_installed".into(),next_args:vec![90]}},
            Block{id:"upgrade_installed".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"upgrade_activate".into(),true_args:vec![90],
                    if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"upgrade_activate".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/active")),i(11,literal(hash.as_bytes())),i(12,Op::ConstU32(0))],
                terminator:if activate{
                    Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"upgrade_failed".into(),next_args:vec![90]}
                }else{
                    Terminator::Jump{target:"summary_dispatch".into(),args:vec![90]}
                }},
            // Successful active CAS invalidates this continuation; any reply
            // delivered here means activation did not switch to the candidate.
            Block{id:"upgrade_failed".into(),params:fb,instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        // The non-activating control does not need a dangling unreachable block.
        if !activate{f.blocks.retain(|b|b.id!="upgrade_failed");}
        p.validate().expect("typed earned-funded replacement");p
    }

    // The source is the actually installed active root. The researcher
    // supplies only a compact splice recipe, not the full candidate.
    fn compact_earned_upgrade_root(activate:bool,range:bool,binary:bool,fused:bool)->Program{
        let mut p=earned_upgrade_root(activate);
        let candidate=six_slot_continuation();
        let target=candidate.canonical_bytes();
        let hash=candidate.content_hash().unwrap();
        let canonical_block=|b:&Block|serde_json::to_vec(&serde_json::to_value(b).unwrap()).unwrap();
        let find=|hay:&[u8],needle:&[u8]|hay.windows(needle.len()).position(|w|w==needle).unwrap();
        let cb=&candidate.functions[0].blocks;
        let header=canonical_block(cb.iter().find(|b|b.id=="chain_header").unwrap());
        let read=canonical_block(cb.iter().find(|b|b.id=="chain_read").unwrap());
        let last=canonical_block(cb.last().unwrap());
        let prefix=find(&target,&header);
        let start=find(&target,&read);
        let end=find(&target,&last)+last.len();
        let middle=target[prefix..start].to_vec();
        let tail=target[end..].to_vec();
        let source=p.canonical_bytes();
        let source_start=find(&source,&read);
        let source_end=find(&source,&last)+last.len();
        assert_eq!(&source[..prefix],&target[..prefix]);
        assert_eq!(&source[source_start..source_end],&target[start..end]);
        assert!(middle.len()+tail.len()<target.len()/4);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let install=f.blocks.iter_mut().find(|b|b.id=="upgrade_install").unwrap();
        install.instructions=vec![i(10,literal(b"/self/active"))];
        install.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"compact_active".into(),next_args:vec![90]};
        f.blocks.extend([
            Block{id:"compact_active".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compact_read".into(),true_args:vec![90,2],if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"compact_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"/self/versions/")),i(13,Op::Concat(12,11))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![13],next:"compact_source".into(),next_args:vec![90]}},
            Block{id:"compact_source".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"compact_build".into(),true_args:vec![90,2],if_false:"failed".into(),false_args:vec![90]}},
            Block{id:"compact_build".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,Op::ConstU32(0)),i(13,Op::ConstU32(prefix as u32)),i(14,Op::Slice(11,12,13)),
                i(15,literal(&middle)),i(16,Op::Concat(14,15)),
                i(17,Op::ConstU32(source_start as u32)),i(18,Op::ConstU32((source_end-source_start) as u32)),
                i(19,Op::Slice(11,17,18)),i(20,Op::Concat(16,19)),
                i(21,literal(&tail)),i(22,Op::Concat(20,21)),
                i(23,literal(format!("/self/versions/{hash}").as_bytes())),i(24,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,22,24],next:"upgrade_installed".into(),next_args:vec![90]}}
        ]);
        if range{
            assert!((1..=4096).contains(&prefix));
            assert!((1..=4096).contains(&(source_end-source_start)));
            f.blocks.retain(|b|!matches!(b.id.as_str(),"compact_read"|"compact_source"|"compact_build"));
            let hash_ctx=vec![ctx[0].clone(),Param{id:91,ty:Type::Bytes}];
            let mut first_fb=hash_ctx.clone();first_fb.push(Param{id:2,ty:Type::Bytes});
            let mut prefix_ctx=hash_ctx.clone();prefix_ctx.push(Param{id:92,ty:Type::Bytes});
            let mut second_fb=prefix_ctx.clone();second_fb.push(Param{id:2,ty:Type::Bytes});
            f.blocks.extend([
                Block{id:"compact_read".into(),params:vec![ctx[0].clone(),Param{id:2,ty:Type::Bytes}],
                    instructions:vec![
                        i(10,literal(b"payload")),i(91,Op::JsonFieldBytes(2,10)),
                        i(11,literal(format!("/sys/self-range/0/{prefix}/versions/").as_bytes())),
                        i(12,Op::Concat(11,91))],
                    terminator:Terminator::Yield{call:WorldCall::Read,args:vec![12],next:"range_first".into(),next_args:vec![90,91]}},
                Block{id:"range_first".into(),params:first_fb,instructions:vec![
                    // Decode once; errors have empty payload, never the exact positive length.
                    i(10,literal(b"payload")),i(92,Op::JsonFieldBytes(2,10)),i(11,Op::Len(92)),
                    i(12,Op::ConstU32(prefix as u32)),i(13,Op::EqU32(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"range_second_read".into(),true_args:vec![90,91,92],
                        if_false:"failed".into(),false_args:vec![90]}},
                Block{id:"range_second_read".into(),params:prefix_ctx,instructions:vec![
                    i(10,literal(format!("/sys/self-range/{source_start}/{}/versions/",source_end-source_start).as_bytes())),
                    i(11,Op::Concat(10,91))],
                    terminator:Terminator::Yield{call:WorldCall::Read,args:vec![11],next:"range_second".into(),next_args:vec![90,91,92]}},
                Block{id:"range_second".into(),params:second_fb,instructions:vec![
                    i(10,literal(b"payload")),i(93,Op::JsonFieldBytes(2,10)),i(11,Op::Len(93)),
                    i(12,Op::ConstU32((source_end-source_start) as u32)),i(13,Op::EqU32(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"range_build".into(),true_args:vec![90,92,93],
                        if_false:"failed".into(),false_args:vec![90]}},
                Block{id:"range_build".into(),params:vec![ctx[0].clone(),Param{id:92,ty:Type::Bytes},Param{id:93,ty:Type::Bytes}],
                    instructions:vec![
                        i(10,literal(&middle)),i(11,Op::Concat(92,10)),
                        i(12,literal(&tail)),i(13,Op::Concat(93,12)),i(14,Op::Concat(11,13)),
                        i(15,literal(format!("/self/versions/{hash}").as_bytes())),i(16,Op::ConstU32(u32::MAX))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![15,14,16],next:"upgrade_installed".into(),next_args:vec![90]}}
            ]);
        }
        if binary{
            assert!(range);
            for name in ["compact_read","range_second_read"]{
                let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
                if let Terminator::Yield{call,..}=&mut b.terminator{*call=WorldCall::ReadBinary;}
                else{panic!("range read");}
            }
            // Decode the exact same two ranges using the compact status + bytes
            // view. Length and status are independently checked before slicing.
            for (name,reg,count,ok,args) in [
                ("range_first",92,prefix,"range_first_decode",vec![90,91,2]),
                ("range_second",93,source_end-source_start,"range_second_decode",vec![90,91,92,2])
            ]{
                let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
                let params=b.params.clone();
                let old_terminator=b.terminator.clone();
                b.instructions=vec![
                    i(10,Op::Len(2)),i(11,Op::ConstU32((count+1) as u32)),i(12,Op::EqU32(10,11))];
                b.terminator=Terminator::Branch{condition:12,if_true:ok.into(),true_args:args,
                    if_false:"failed".into(),false_args:vec![90]};
                let (status_target,status_args)=if reg==92{("range_first_payload",vec![90,91,2])}
                    else{("range_second_payload",vec![90,91,92,2])};
                f.blocks.push(Block{id:ok.into(),params:params.clone(),instructions:vec![
                    i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))],
                    terminator:Terminator::Branch{condition:12,if_true:status_target.into(),true_args:status_args,
                        if_false:"failed".into(),false_args:vec![90]}});
                let (next,next_args)=match old_terminator{
                    Terminator::Branch{if_true,true_args,..}=>(if_true,true_args),
                    _=>panic!("range decode branch")
                };
                f.blocks.push(Block{id:status_target.into(),params,instructions:vec![
                    i(10,Op::ConstU32(1)),i(11,Op::ConstU32(count as u32)),i(reg,Op::Slice(2,10,11))],
                    terminator:Terminator::Jump{target:next,args:next_args}});
            }
        }
        if fused{
            assert!(binary);
            let b=f.blocks.iter_mut().find(|b|b.id=="range_build").unwrap();
            b.instructions=vec![
                i(10,literal(&middle)),i(12,literal(&tail)),i(14,Op::Concat4(92,10,93,12)),
                i(15,literal(format!("/self/versions/{hash}").as_bytes())),i(16,Op::ConstU32(u32::MAX))];
        }
        p.validate().expect("typed compact splice root");
        // The recipe offsets are deliberately frozen against the actual
        // resulting root. Appended blocks must not shift shared sections.
        let actual=p.canonical_bytes();
        assert_eq!(&actual[..prefix],&target[..prefix]);
        assert_eq!(&actual[source_start..source_end],&target[start..end]);
        assert!(!actual.windows(target.len()).any(|v|v==target.as_slice()));
        assert!(actual.len()<source.len());
        p
    }

    // Prior native cost: fused construction 865A + activation 29A.
    // Reserve 200A for the first short productive task, plus 64A for
    // paid observation/decision overhead. A one-step liquidity test,
    // not a prediction of future profits or of the full task tape.
    const UPGRADE_RESERVE_GATE:u32=865+29+200+64;
    fn reserve_earned_upgrade_root(enforce:bool)->Program{
        let mut p=compact_earned_upgrade_root(true,true,true,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let d=f.blocks.iter_mut().find(|b|b.id=="upgrade_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="reserve_read".into();}
        else{panic!("upgrade dispatch");}
        f.blocks.extend([
            Block{id:"reserve_read".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"reserve_reply".into(),next_args:vec![90]}},
            Block{id:"reserve_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"reserve_decide".into(),true_args:vec![90,2],
                    if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"reserve_decide".into(),params:fb,instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(UPGRADE_RESERVE_GATE)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if enforce{"summary_dispatch".into()}else{"upgrade_install".into()},
                    true_args:vec![90],if_false:"upgrade_install".into(),false_args:vec![90]}}
        ]);
        p.validate().unwrap();p
    }

    // Favorable counterfactual: the identical candidate is already
    // installed and paid for during setup in BOTH arms. Only the decision
    // to keep the old root or CAS to the candidate differs at slot six.
    // Researcher-proposed productive candidate: preserve the original
    // absolute-slot choice rule, remove redundant outer JSON decoding.
    // Same offered task bytes, SHA256 receipt, prices and ordinary writes.
    fn efficient_value_tail(start:u32)->Program{
        assert!(start==0||start==3||start==6);
        let mut p=repeated_summary_choice_root(3);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(90,Op::ConstU32(start))];
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=12-start;}
        else{panic!("tail bound");}
        let read=f.blocks.iter_mut().find(|b|b.id=="chain_read").unwrap();
        if let Terminator::Yield{call,..}=&mut read.terminator{*call=WorldCall::ReadBinary;}
        else{panic!("offer read");}
        let offer=f.blocks.iter_mut().find(|b|b.id=="offer").unwrap();
        offer.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        assert_eq!(compute.instructions[1].op,Op::JsonFieldBytes(2,10));
        compute.instructions.splice(0..2,[
            i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),i(11,Op::Slice(2,31,32))]);
        // The summary itself already is a six-byte wire record.
        for name in ["summary_read_ten","summary_read_digit"]{
            let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
            if let Terminator::Yield{call,..}=&mut b.terminator{*call=WorldCall::ReadBinary;}
            else{panic!("summary read");}
        }
        let reply=f.blocks.iter_mut().find(|b|b.id=="summary_reply").unwrap();
        reply.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))];
        let shape=f.blocks.iter_mut().find(|b|b.id=="summary_shape").unwrap();
        shape.instructions=vec![i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),
            i(11,Op::Slice(2,31,32)),i(12,Op::Len(11)),i(13,Op::ConstU32(6)),i(14,Op::EqU32(12,13))];
        p.validate().unwrap();p
    }

    // Small persistent policy record; both executable branches are already
    // present in the initial root. This is reconfiguration, not code invention.
    fn local_policy_root(fast:bool)->Program{
        let mut p=repeated_summary_choice_root(3);
        let tail=efficient_value_tail(3);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="policy_dispatch".into();}
        else{panic!("bounded root");}
        f.blocks.extend([
            Block{id:"policy_dispatch".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(3)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"policy_write".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"policy_write".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/production-policy")),i(11,literal(&[u8::from(fast)])),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"policy_written".into(),next_args:vec![90]}},
            Block{id:"policy_written".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"policy_read".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}},
            Block{id:"policy_read".into(),params:ctx.clone(),instructions:vec![i(10,literal(b"/self/production-policy"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"policy_choose".into(),next_args:vec![90]}},
            Block{id:"policy_choose".into(),params:fb,instructions:vec![i(10,literal(&[0,1])),i(11,Op::EqBytes(2,10))],
                terminator:Terminator::Branch{condition:11,if_true:"fast_chain_header".into(),true_args:vec![90],if_false:"summary_dispatch".into(),false_args:vec![90]}}
        ]);
        let rename=|s:&mut String|{*s=format!("fast_{s}");};
        for mut b in tail.functions[0].blocks.iter().filter(|b|b.id!="entry").cloned(){
            rename(&mut b.id);
            match &mut b.terminator{
                Terminator::Jump{target,..}=>rename(target),
                Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                Terminator::RepeatBounded{body,done,..}|Terminator::RepeatScoped{body,done,..}=>{rename(body);rename(done);},
                Terminator::Yield{next,..}=>rename(next),
                Terminator::Return{..}=>{}
            }
            f.blocks.push(b);
        }
        p.validate().unwrap();p
    }

    // Share all task processing, choice, output, receipt and loop blocks.
    // Only wire adapters differ; the persistent policy selects the adapter.
    fn shared_policy_root(fast:bool)->Program{
        let mut p=local_policy_root(fast);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        f.blocks.retain(|b|!b.id.starts_with("fast_"));
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut key_ctx=ctx.clone();key_ctx.push(Param{id:14,ty:Type::Bytes});
        let find=|blocks:&[Block],name:&str|blocks.iter().position(|b|b.id==name).unwrap();
        let n=find(&f.blocks,"policy_choose");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="policy_fast".into();}
        else{panic!("policy choice");}
        let n=find(&f.blocks,"chain_read");
        f.blocks[n].instructions.clear();
        f.blocks[n].terminator=Terminator::Branch{condition:91,if_true:"offer_read_binary".into(),true_args:vec![90],
            if_false:"offer_read_json".into(),false_args:vec![90]};
        let n=find(&f.blocks,"offer");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="offer_payload_json".into();}
        else{panic!("offer status");}
        let n=find(&f.blocks,"compute");
        assert_eq!(f.blocks[n].instructions[1].op,Op::JsonFieldBytes(2,10));
        f.blocks[n].instructions.drain(0..2);
        f.blocks[n].params[1].id=11;
        for (name,key) in [("summary_read_ten",10),("summary_read_digit",14)]{
            let n=find(&f.blocks,name);
            f.blocks[n].terminator=Terminator::Jump{target:"summary_wire".into(),args:vec![90,key]};
        }
        let n=find(&f.blocks,"summary_reply");
        if let Terminator::Branch{if_true,..}=&mut f.blocks[n].terminator{*if_true="summary_payload_json".into();}
        else{panic!("summary status");}
        let n=find(&f.blocks,"summary_shape");
        f.blocks[n].instructions.drain(0..2);
        f.blocks[n].params[1].id=11;
        f.blocks.push(Block{id:"policy_fast".into(),params:ctx.clone(),instructions:vec![i(92,Op::ConstBool(true))],
            terminator:Terminator::Jump{target:"summary_dispatch".into(),args:vec![90]}});
        for (name,call,next) in [
            ("offer_read_json",WorldCall::Read,"offer"),("offer_read_binary",WorldCall::ReadBinary,"offer_binary")
        ]{
            f.blocks.push(Block{id:name.into(),params:ctx.clone(),instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call,args:vec![10],next:next.into(),next_args:vec![90]}});
        }
        f.blocks.push(Block{id:"summary_wire".into(),params:key_ctx.clone(),instructions:vec![],
            terminator:Terminator::Branch{condition:91,if_true:"summary_wire_binary".into(),true_args:vec![90,14],
                if_false:"summary_wire_json".into(),false_args:vec![90,14]}});
        for (name,call,next) in [
            ("summary_wire_json",WorldCall::Read,"summary_reply"),
            ("summary_wire_binary",WorldCall::ReadBinary,"summary_binary")
        ]{
            f.blocks.push(Block{id:name.into(),params:key_ctx.clone(),instructions:vec![],
                terminator:Terminator::Yield{call,args:vec![14],next:next.into(),next_args:vec![90]}});
        }
        for (prefix,target) in [("offer","compute"),("summary","summary_shape")]{
            f.blocks.push(Block{id:format!("{prefix}_binary"),params:fb.clone(),
                instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(13,Op::EqU32(11,10))],
                terminator:Terminator::Branch{condition:13,if_true:format!("{prefix}_payload_binary"),true_args:vec![90,2],
                    if_false:"failed".into(),false_args:vec![90]}});
            f.blocks.push(Block{id:format!("{prefix}_payload_binary"),params:fb.clone(),
                instructions:vec![i(30,Op::Len(2)),i(31,Op::ConstU32(1)),i(32,Op::Sub(30,31)),i(11,Op::Slice(2,31,32))],
                terminator:Terminator::Jump{target:target.into(),args:vec![90,11]}});
            f.blocks.push(Block{id:format!("{prefix}_payload_json"),params:fb.clone(),
                instructions:vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10))],
                terminator:Terminator::Jump{target:target.into(),args:vec![90,11]}});
        }
        // Thread one Bool through the existing continuation. The only
        // transition false->true is the branch on the actual policy read.
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstBool(false)));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bool});}
            let policy=if b.id=="policy_fast"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,policy);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("shared typed production policy");
        assert!(p.canonical_bytes().len()<local_policy_root(fast).canonical_bytes().len());
        p
    }


    // Independent capability-value screen: repeated content digest, bound
    // to a distinct request nonce. No escrow or reward in this cost probe.
    // mode 0 direct, 1 matched compare-and-recompute sham, 2 reuse.
    fn artifact_digest_root(mode:u32)->Program{
        assert!(mode<=2);
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut req=ctx.clone();req.extend([Param{id:40,ty:Type::Bytes},Param{id:41,ty:Type::Bytes}]);
        let mut emit=req.clone();emit.push(Param{id:42,ty:Type::Bytes});
        let mut blocks=vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(90,Op::ConstU32(0))],terminator:Terminator::Jump{target:"header".into(),args:vec![90]}},
            Block{id:"header".into(),params:ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:8,body:"read".into(),body_args:vec![90],done:"end".into(),done_args:vec![90]}},
            Block{id:"read".into(),params:ctx.clone(),instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"status".into(),next_args:vec![90]}},
            Block{id:"status".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10))],
                terminator:Terminator::Branch{condition:12,if_true:"split".into(),true_args:vec![90,2],if_false:"end".into(),false_args:vec![90]}},
            Block{id:"split".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(40,Op::Slice(2,10,11)),
                i(12,Op::ConstU32(17)),i(13,Op::Len(2)),i(14,Op::Sub(13,12)),i(41,Op::Slice(2,12,14))],
                terminator:Terminator::Jump{target:if mode==0{"hash".into()}else{"compare".into()},args:vec![90,40,41]}},
            Block{id:"hash".into(),params:req.clone(),instructions:vec![i(42,Op::Sha256(41))],
                terminator:Terminator::Jump{target:"emit".into(),args:vec![90,40,41,42]}},
            Block{id:"emit".into(),params:emit,instructions:vec![
                i(10,literal(b"/self/artifact-result/")),i(11,Op::HexEncode(40)),i(12,Op::Concat(10,11)),
                i(13,Op::Concat(40,42)),i(14,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![12,13,14],next:"written".into(),next_args:vec![90]}},
            Block{id:"written".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"advance".into(),true_args:vec![90],if_false:"end".into(),false_args:vec![90]}},
            Block{id:"advance".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::Add(90,10))],
                terminator:Terminator::Jump{target:"header".into(),args:vec![11]}},
            Block{id:"end".into(),params:ctx,instructions:vec![],terminator:Terminator::Return{value:90}}
        ];
        if mode!=0{
            blocks.push(Block{id:"compare".into(),params:req.clone(),instructions:vec![i(10,Op::EqBytes(41,91))],
                terminator:Terminator::Branch{condition:10,if_true:if mode==2{"reuse".into()}else{"hash".into()},
                    true_args:vec![90,40,41],if_false:"hash".into(),false_args:vec![90,40,41]}});
            if mode==2{
                blocks.push(Block{id:"reuse".into(),params:req,instructions:vec![],
                    terminator:Terminator::Jump{target:"emit".into(),args:vec![90,40,41,92]}});
            }
            for b in &mut blocks{
                if b.id=="entry"{b.instructions.extend([i(91,literal(b"")),i(92,literal(b""))]);}
                else{b.params.splice(0..0,[Param{id:91,ty:Type::Bytes},Param{id:92,ty:Type::Bytes}]);}
                // The new cache is the exact input and actual digest passed
                // to emit; other blocks preserve prior cache.
                let state=if b.id=="emit"{[41,42]}else{[91,92]};
                let add=|args:&mut Vec<u32>|{args.splice(0..0,state);};
                match &mut b.terminator{
                    Terminator::Jump{args,..}=>add(args),
                    Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                    Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                    Terminator::Yield{next_args,..}=>add(next_args),
                    _=>{}
                }
            }
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("typed digest capability");p
    }

    #[test]
    fn s29_artifact_digest_value_native(){
        for size in [256usize,4096]{
        for tape in ["REPEAT","PAIRS","ALTERNATE","UNIQUE"]{
            let requests=(0..8u8).map(|j|{
                let id=match tape{"REPEAT"=>0,"PAIRS"=>j/2,"ALTERNATE"=>j%2,_=>j};
                let blob=(0..size).map(|k|((k*31+id as usize*17)%256) as u8).collect::<Vec<_>>();
                let nonce=vec![j+1;16];
                let mut request=nonce.clone();request.extend_from_slice(&blob);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend_from_slice(Sha256::digest(&blob).as_slice());
                (request,key,expected)
            }).collect::<Vec<_>>();
            let mut results=Vec::new();
            for mode in 0..3{
                let p=artifact_digest_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::new(cfg);
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut compare_shadow=0u64;let mut slot=0usize;let mut read=false;
                for _ in 0..32{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    if finished{break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    fees+=r.gas_charged+r.vm_gas_charged;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..})=>{
                            assert!(!read&&slot<8);assert_eq!(key,OFFER);assert_eq!(r.payload,requests[slot].0);
                            if mode!=0&&slot>0{compare_shadow+=(size as u64).div_ceil(16);}
                            read=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<8);assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            if mode!=0{
                                let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                                let f=&c.awaiting.as_ref().unwrap().forwarded;
                                assert_eq!(f.first(),Some(&Value::Bytes(requests[slot].0[16..].to_vec())));
                                assert_eq!(f.get(1),Some(&Value::Bytes(requests[slot].2[16..].to_vec())));
                            }
                            slot+=1;read=false;
                            if slot<8{
                                // Explicit trusted demand publication, replayed
                                // at the same resolved-request boundary.
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected action")
                    }
                }
                assert_eq!(slot,8);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(8)));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let hits=(1..8).filter(|&j|requests[j].0[16..]==requests[j-1].0[16..]).count();
                println!("S29_ARTIFACT_DIGEST mode={mode} size={size} tape={tape} hits={hits} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} compare_shadow_A={compare_shadow} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
                results.push((setup,fees));
            }
            // Same actual output and demands; no assumed positive gain.
            assert_eq!(results.len(),3);
        }
        }
    }


    // Independent immutable-table lookup service: all arms read the
    // same table once, retain one same-sized value and serve fresh queries.
    // The fixture guarantees dense tags and fixed 29-byte record values.
    fn artifact_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2&&matches!(rows,16|64)&&matches!(queries,1|8|24));
        let mut p=artifact_digest_root(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions.push(i(10,literal(b"/public/E001/compose")));
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"table_status".into(),next_args:vec![90]};
        let header=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=queries;}
        else{panic!("query bound");}
        let h=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        h.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10))];
        if mode==2{
            // 32-byte records; 5 doublings, then skip 3-byte TLV header.
            h.instructions.extend([i(12,Op::Add(11,11)),i(13,Op::Add(12,12)),
                i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),i(16,Op::Add(15,15)),
                i(17,Op::ConstU32(3)),i(18,Op::Add(16,17)),i(19,Op::ConstU32(29)),
                i(42,Op::Slice(91,18,19))]);
        }else{h.instructions.push(i(42,Op::TlvLookup(91,11)));}
        for b in &mut f.blocks{
            if b.id=="entry"{continue;}
            b.params.insert(0,Param{id:91,ty:Type::Bytes});
            let add=|args:&mut Vec<u32>|args.insert(0,91);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{},
                _=>panic!("unexpected table root")
            }
        }
        let fb=vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}];
        let mut prepare=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(rows*32)),i(12,Op::Slice(2,10,11))];
        if mode!=0{
            prepare.push(i(13,literal(&(0..rows as u8).collect::<Vec<_>>())));
            prepare.push(i(14,Op::TlvReorder(12,13)));
        }
        f.blocks.extend([
            Block{id:"table_status".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(11,10)),
                i(13,Op::Len(2)),i(14,Op::ConstU32(rows*32+1)),i(15,Op::EqU32(13,14))],
                terminator:Terminator::Branch{condition:12,if_true:"table_length".into(),true_args:vec![90,2,15],
                    if_false:"table_failed".into(),false_args:vec![90]}},
            Block{id:"table_length".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes},Param{id:15,ty:Type::Bool}],
                instructions:vec![],terminator:Terminator::Branch{condition:15,if_true:"table_prepare".into(),true_args:vec![90,2],
                    if_false:"table_failed".into(),false_args:vec![90]}},
            Block{id:"table_prepare".into(),params:fb,instructions:prepare,
                terminator:Terminator::Jump{target:"header".into(),args:vec![if mode==2{14}else{12},90]}},
            Block{id:"table_failed".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],
                terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("typed immutable table service");p
    }

    #[test]
    fn s29_artifact_table_value_native(){
        for rows in [16u32,64]{
        for queries in [1u32,8,24]{
        for order in ["REVERSE","PERMUTED"]{
            let value=|tag:u8| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31))).collect::<Vec<_>>();
            let record=|tag:u8|{
                let mut v=vec![tag,0,29];v.extend(value(tag));v
            };
            let canonical=(0..rows as u8).flat_map(record).collect::<Vec<_>>();
            let source=(0..rows).flat_map(|j|record(if order=="REVERSE"{(rows-1-j) as u8}else{((j*5+3)%rows) as u8})).collect::<Vec<_>>();
            assert_ne!(source,canonical);
            let requests=(0..queries).map(|j|{
                // Distinct tags even at n=1,8; at n=24 with 16 rows,
                // repeated queries must still produce distinct nonce results.
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag));(input,key,expected)
            }).collect::<Vec<_>>();
            for mode in 0..3{
                let p=artifact_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:0,bytes:source.clone()});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;let mut source_reads=0;let mut first_query_cost=None;
                for _ in 0..(2*queries+8){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    assert_eq!(w.state.objects["/public/E001/compose"].bytes,source);
                    assert_eq!(w.state.objects["/public/E001/compose"].version,0);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(source_reads,0);assert_eq!(slot,0);assert_eq!(r.payload,source);source_reads+=1;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded.first(),Some(&Value::Bytes(if mode==2{canonical.clone()}else{source.clone()})));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;if slot==1{first_query_cost=Some(fees);}
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected table action")
                    }
                }
                assert_eq!(source_reads,1);assert_eq!(slot,queries as usize);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_ARTIFACT_TABLE mode={mode} rows={rows} queries={queries} order={order} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} first_query_A={} table_B={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,first_query_cost.unwrap(),source.len(),w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }


    const TABLE_VERSION:&str="/sys/public-compose-version";
    const TABLE_ARTIFACT:&str="/self/table-artifact";
    fn durable_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2);
        let mut p=artifact_table_root(if mode==2{2}else{0},rows,queries);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let bound=Param{id:93,ty:Type::Bytes};
        for b in &mut f.blocks{
            if b.id=="entry"{continue;}
            b.params.insert(0,bound.clone());
            let add=|args:&mut Vec<u32>|args.insert(0,93);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{},
                _=>panic!("unexpected table root")
            }
        }
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions=vec![i(90,Op::ConstU32(0)),i(10,literal(TABLE_VERSION.as_bytes()))];
        entry.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"bind_version".into(),next_args:vec![90]};
        let ctx=vec![bound.clone(),Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        b.instructions=vec![i(10,literal(TABLE_VERSION.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"check_version".into(),next_args:vec![93,91,90]};
        f.blocks.extend([
            Block{id:"bind_version".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"source_start".into(),true_args:vec![2,90],
                    if_false:"unbound_fail".into(),false_args:vec![90]}},
            Block{id:"unbound_fail".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],
                terminator:Terminator::Return{value:90}},
            Block{id:"source_start".into(),params:vec![bound.clone(),Param{id:90,ty:Type::U32}],
                instructions:vec![i(10,literal(b"/public/E001/compose"))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
                    next:"table_status".into(),next_args:vec![93,90]}},
            Block{id:"check_version".into(),params:fb,instructions:vec![i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"read_query".into(),true_args:vec![93,91,90],
                    if_false:"end".into(),false_args:vec![93,91,90]}},
            Block{id:"read_query".into(),params:ctx,instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"status".into(),
                    next_args:vec![93,91,90]}}
        ]);
        if mode!=0{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.instructions.extend([i(20,literal(TABLE_ARTIFACT.as_bytes())),
                i(21,Op::Concat(93,if mode==2{14}else{12})),i(22,Op::ConstU32(u32::MAX))]);
            // No table forwarded across persistence: use only actual readback.
            b.terminator=Terminator::Yield{call:WorldCall::Write,args:vec![20,21,22],
                next:"artifact_written".into(),next_args:vec![93,90]};
            let bc=vec![bound.clone(),Param{id:90,ty:Type::U32}];
            let mut bf=bc.clone();bf.push(Param{id:2,ty:Type::Bytes});
            f.blocks.extend([
                Block{id:"artifact_written".into(),params:bf.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"artifact_read".into(),true_args:vec![93,90],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_read".into(),params:bc.clone(),instructions:vec![i(10,literal(TABLE_ARTIFACT.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"artifact_shape".into(),next_args:vec![93,90]}},
                Block{id:"artifact_shape".into(),params:bf.clone(),instructions:vec![
                    i(10,Op::Len(2)),i(11,Op::ConstU32(rows*32+10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"artifact_binding".into(),true_args:vec![93,90,2],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_binding".into(),params:bf.clone(),instructions:vec![
                    i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93))],
                    terminator:Terminator::Branch{condition:13,if_true:"artifact_load".into(),true_args:vec![93,90,2],
                        if_false:"table_failed".into(),false_args:vec![93,90]}},
                Block{id:"artifact_load".into(),params:bf,instructions:vec![
                    i(10,Op::ConstU32(10)),i(11,Op::ConstU32(rows*32)),i(91,Op::Slice(2,10,11))],
                    terminator:Terminator::Jump{target:"header".into(),args:vec![93,91,90]}}
            ]);
        }
        p.validate().expect("typed durable version-bound table");p
    }

    #[test]
    fn s29_durable_table_binding_native(){
        // One narrow sensor contract check: absence, real version, ownership
        // and insufficient budget use the ordinary action/accounting path.
        let cfg=Config{epoch_length:128,a_gas_per_epoch:2,..Config::default()};
        let mut sensor=World::new(cfg);sensor.tick(None);
        let read=||Action::Read{actor:ORGANISM_ID,key:TABLE_VERSION.into()};
        assert_eq!(sensor.tick(Some(read())).code,Code::NotFound);
        sensor.state.objects.insert("/public/E001/compose".into(),Object{owner:ORGANISM_ID,version:7,bytes:vec![0]});
        assert_eq!(sensor.tick(Some(read())).code,Code::Denied);
        sensor.state.objects.get_mut("/public/E001/compose").unwrap().owner=0;
        let r=sensor.tick(Some(read()));assert_eq!(r.code,Code::Ok);
        assert_eq!(r.payload,7u64.to_le_bytes());assert_eq!(r.gas_charged,2);
        assert_eq!(sensor.tick(Some(read())).code,Code::Gas);
        for rows in [16u32,64]{
        for queries in [8u32,24]{
        for changed in [false,true]{
            let value=|tag:u8| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31))).collect::<Vec<_>>();
            let record=|tag:u8|{let mut v=vec![tag,0,29];v.extend(value(tag));v};
            let canonical=(0..rows as u8).flat_map(record).collect::<Vec<_>>();
            let source=(0..rows).flat_map(|j|record(((j*5+3)%rows) as u8)).collect::<Vec<_>>();
            let mut changed_source=source.clone();changed_source[3]^=1;
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag));(input,key,expected)
            }).collect::<Vec<_>>();
            for mode in 0..3{
                let p=durable_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:7,bytes:source.clone()});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut binding=vec![0];binding.extend_from_slice(&7u64.to_le_bytes());
                let mut artifact=binding.clone();artifact.extend_from_slice(if mode==2{&canonical}else{&source});
                let mut fees=0u64;let mut slot=0usize;let mut read=false;let mut source_reads=0;
                let mut version_reads=0;let mut artifact_writes=0;let mut artifact_reads=0;let mut artifact_fees=0u64;
                let stop=if changed{queries as usize/2}else{queries as usize};
                for _ in 0..(3*queries+12){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            let current=if changed&&slot==stop{8u64}else{7u64};
                            assert_eq!(r.payload,current.to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(source_reads,0);assert_eq!(version_reads,1);
                            assert_eq!(r.payload,source);source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==TABLE_ARTIFACT=>{
                            assert!(mode!=0&&slot==0);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(0)]);
                        },
                        Some(Action::Read{key,..}) if key==TABLE_ARTIFACT=>{
                            assert_eq!(artifact_writes,1);assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,1);assert!(!read&&slot<stop);assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+2);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));
                            assert_eq!(f.get(1),Some(&Value::Bytes(if mode==2{canonical.clone()}else{source.clone()})));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<stop);assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                            }
                            if changed&&slot==stop{
                                // Trusted demand-side publication, not organism input
                                // beyond the actual paid version response.
                                let o=Object{owner:0,version:8,bytes:changed_source.clone()};
                                w.state.objects.insert("/public/E001/compose".into(),o.clone());
                                replay.state.objects.insert("/public/E001/compose".into(),o);
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected durable table action")
                    }
                }
                assert_eq!(source_reads,1);assert_eq!(slot,stop);
                assert_eq!(version_reads,1+stop+usize::from(changed));
                assert_eq!(artifact_writes,usize::from(mode!=0));assert_eq!(artifact_reads,usize::from(mode!=0));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(stop as u32)));
                for req in &requests[stop..]{assert!(!w.state.objects.contains_key(&req.1));}
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_DURABLE_TABLE mode={mode} rows={rows} queries={queries} changed={changed} completed={slot} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }


    // Refresh uses the actual paid version reply, never the fixture tape.
    // A distinct immutable artifact key per observed generation avoids a
    // guessed CAS counter; superseded objects remain charged storage.
    fn refreshing_table_root(mode:u32,rows:u32,queries:u32)->Program{
        assert!(mode<=2);
        let mut p=durable_table_root(mode,rows,queries);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        b.instructions=vec![i(90,Op::ConstU32(0)),i(93,literal(b"")),i(91,literal(b""))];
        b.terminator=Terminator::Jump{target:"header".into(),args:vec![93,91,90]};
        let b=f.blocks.iter_mut().find(|b|b.id=="check_version").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
            *if_false="bind_version".into();*false_args=vec![90,2];
        }else{panic!("version check");}
        // Both initial construction and refresh are within the bounded
        // query body; do not consume a second iteration or skip a query.
        if mode==0{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,12,90]};
        }else{
            let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
            b.instructions.retain(|ins|ins.id!=20);
            b.instructions.extend([i(23,literal(b"/self/table-artifact/")),i(24,Op::HexEncode(93)),i(20,Op::Concat(23,24))]);
            let b=f.blocks.iter_mut().find(|b|b.id=="artifact_read").unwrap();
            b.instructions=vec![i(23,literal(b"/self/table-artifact/")),i(24,Op::HexEncode(93)),i(10,Op::Concat(23,24))];
            let b=f.blocks.iter_mut().find(|b|b.id=="artifact_load").unwrap();
            b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,91,90]};
        }
        p.validate().expect("bounded version-triggered table reconstruction");p
    }

    #[test]
    fn s29_table_reconstruction_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [8u32,24]{
        for tape in ["STABLE","HALF","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for mode in 0..3{
                let p=refreshing_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                w.state.objects.insert("/public/E001/compose".into(),Object{owner:0,version:7,bytes:table(0,false)});
                w.state.objects.insert(OFFER.into(),Object{owner:0,version:0,bytes:requests[0].0.clone()});
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);assert_eq!(r.a_credited,0);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial-fees);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let retained=table(g,mode==2);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode!=0);assert_eq!(artifact_writes,g);assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(artifact_writes,g+1);assert_eq!(artifact_reads,g);
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot<requests.len(){
                                let o=Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()};
                                w.state.objects.insert(OFFER.into(),o.clone());replay.state.objects.insert(OFFER.into(),o);
                                let next=generation(slot);
                                if next!=g{
                                    let o=Object{owner:0,version:7+next,bytes:table(next,false)};
                                    w.state.objects.insert("/public/E001/compose".into(),o.clone());
                                    replay.state.objects.insert("/public/E001/compose".into(),o);
                                }
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    assert_eq!(artifact_writes,if mode==0{0}else{generations});assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if mode!=0&&g<artifact_writes{
                        let mut expected=binding.clone();expected.extend(table(g,mode==2));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_TABLE_REFRESH mode={mode} rows={rows} queries={queries} tape={tape} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
        }
        }
        }
    }

    #[test]
    fn s29_paid_table_economy_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in 0..3{
                let p=refreshing_table_root(mode,rows,queries);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let retained=table(g,mode==2);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode!=0);assert_eq!(artifact_writes,g);assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(artifact_writes,g+1);assert_eq!(artifact_reads,g);
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    assert_eq!(artifact_writes,if mode==0{0}else{generations});assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if mode!=0&&g<artifact_writes{
                        let mut expected=binding.clone();expected.extend(table(g,mode==2));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_PAID_TABLE mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Staged investment: the same graph in both staged arms, differing
    // only in the frozen cutoff (4 versus 24, never reached during work).
    // No new resources or host synthesis; convert the actual retained table.
    fn staged_table_root(rows:u32,cutoff:u32)->Program{
        let mut p=refreshing_table_root(2,rows,24);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
        let mut construct=b.clone();
        construct.id="stage_construct".into();construct.params=ctx.clone();
        construct.instructions.drain(0..3);
        for ins in &mut construct.instructions{
            if ins.id==14{ins.op=Op::TlvReorder(91,13);}
        }
        b.instructions.truncate(3);
        b.instructions.extend([i(25,Op::ConstU32(cutoff)),i(26,Op::Div(90,25)),i(27,Op::ConstU32(0)),i(28,Op::EqU32(26,27))]);
        b.terminator=Terminator::Branch{condition:28,if_true:"read_query".into(),true_args:vec![93,12,90],
            if_false:"stage_construct".into(),false_args:vec![93,12,90]};
        let b=f.blocks.iter_mut().find(|b|b.id=="check_version").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="stage_gate".into();}else{panic!("check version");}
        let gate=Block{id:"stage_gate".into(),params:ctx.clone(),instructions:vec![i(25,Op::ConstU32(cutoff)),i(26,Op::EqU32(90,25))],
            terminator:Terminator::Branch{condition:26,if_true:"stage_construct".into(),true_args:vec![93,91,90],
                if_false:"read_query".into(),false_args:vec![93,91,90]}};
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let mut ordered=b.clone();ordered.id="stage_ordered".into();
        let mut direct=b.clone();direct.id="stage_direct".into();
        direct.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),i(42,Op::TlvLookup(91,11))];
        b.instructions=vec![i(25,Op::ConstU32(cutoff)),i(26,Op::Div(90,25)),i(27,Op::ConstU32(0)),i(28,Op::EqU32(26,27))];
        b.terminator=Terminator::Branch{condition:28,if_true:"stage_direct".into(),true_args:vec![93,91,90,40,41],
            if_false:"stage_ordered".into(),false_args:vec![93,91,90,40,41]};
        f.blocks.extend([construct,gate,direct,ordered]);
        p.validate().expect("staged table investment");p
    }

    #[test]
    fn s29_staged_table_investment_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in [0u32,2,3,4]{
                let p=if mode<3{refreshing_table_root(mode,rows,queries)}else{staged_table_root(rows,if mode==4{4}else{24})};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                let mut artifact_writes=0u64;let mut artifact_reads=0u64;let mut artifact_fees=0u64;
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                let mut built=std::collections::BTreeSet::new();let mut loaded=std::collections::BTreeSet::new();
                let mut first_investment=None;let mut first_investment_paid=0u64;let mut investment_cost=0u64;
                let mut boundary_balance=None;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let ordered=mode==2||(mode==4&&slot>=4);
                    let retained=table(g,ordered);
                    let mut artifact=binding.clone();artifact.extend_from_slice(&retained);
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(ordered);assert!(built.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);artifact_writes+=1;artifact_fees+=fee;
                            if first_investment.is_none(){first_investment=Some(slot);first_investment_paid=credit;investment_cost+=fee;}
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(ordered&&built.contains(&g));assert!(loaded.insert(g));
                            assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,artifact);artifact_reads+=1;artifact_fees+=fee;
                            if first_investment==Some(slot){investment_cost+=fee;}
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot==4{boundary_balance=Some(w.state.nodes[&NodeId::A].gas_available);}
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    let expected_generations=if mode==2{generations}else if mode==4{generations-generation(4)}else{0};
                    assert_eq!(artifact_writes,expected_generations);assert_eq!(artifact_reads,artifact_writes);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    assert!(artifact_reads<=artifact_writes&&artifact_writes<=source_reads);
                    if mode==0||mode==3{assert_eq!(artifact_writes,0);}
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if built.contains(&g){
                        let mut expected=binding.clone();expected.extend(table(g,true));
                        let o=&w.state.objects[&key_for(&binding)];assert_eq!(o.bytes,expected);assert_eq!(o.version,0);
                    }else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                if mode==4&&first_investment.is_some(){assert_eq!(first_investment,Some(4));assert_eq!(first_investment_paid,4*price);}
                assert_eq!(artifact_writes,built.len() as u64);assert_eq!(artifact_reads,loaded.len() as u64);
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_STAGED_TABLE first_investment={first_investment:?} prior_credit_A={first_investment_paid} first_investment_A={investment_cost} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} artifact_writes={artifact_writes} artifact_reads={artifact_reads} artifact_A={artifact_fees} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Durability ablation: retain the actual ordered bytes in continuation,
    // rather than writing and reading the version-bound owned object.
    fn volatile_table_root(rows:u32,cutoff:Option<u32>)->Program{
        let i=|id,op|Instruction{id,op};
        let mut p=if let Some(c)=cutoff{staged_table_root(rows,c)}else{refreshing_table_root(2,rows,24)};
        let f=&mut p.functions[0];
        let name=if cutoff.is_some(){"stage_construct"}else{"table_prepare"};
        let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
        let pos=b.instructions.iter().position(|x|x.id==14).unwrap();
        b.instructions.truncate(pos+1);
        b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,14,90]};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"artifact_written"|"artifact_read"|"artifact_shape"|"artifact_binding"|"artifact_load"));
        p.validate().expect("volatile ordered table");p
    }


    // A paid readiness probe precedes each ordinary lookup. Absence is a
    // normal invocation return; no future arrival schedule is an input.
    fn timed_poll_table_root(rows:u32,ordered:bool)->Program{
        let mut p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        let mut version=b.clone();version.id="poll_version".into();
        let ctx=b.params.clone();
        b.instructions=vec![i(10,literal(OFFER.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"poll_status".into(),next_args:vec![93,91,90]};
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        f.blocks.extend([version,Block{id:"poll_status".into(),params:fb,
            instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
            terminator:Terminator::Branch{condition:12,if_true:"poll_version".into(),true_args:vec![93,91,90],
                if_false:"end".into(),false_args:vec![93,91,90]}}]);
        p.validate().expect("paid readiness polling");p
    }


    // B21b: the absent branch only. Both wait arms share identical graph
    // structure; only the three literal arguments differ. The old end
    // returns the count and discards binding/table, so only count is live.
    fn bounded_wait_table_root(rows:u32,ordered:bool,arm:u32)->Program{
        assert!(matches!(arm,1|2|3|4));
        let mut p=timed_poll_table_root(rows,ordered);
        let f=&mut p.functions[0];
        let b=f.blocks.iter_mut().find(|b|b.id=="poll_status").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
            *if_false="poll_wait".into();*false_args=if arm>=3{vec![93,91,90]}else{vec![90]};
        }else{panic!("poll status");}
        let (mode,key,duration)=if arm==1{(0,b"".as_slice(),8)}else{(1,OFFER.as_bytes(),if arm==4{16}else{64})};
        // B22 retains binding and table while waiting, then rechecks
        // readiness and actual version via the existing bounded header.
        // The retry consumes a loop entry, not a paid-query count.
        let ctx=if arm>=3{
            let h=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut h.terminator{*limit=256;}
            else{panic!("bounded retry header");}
            vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}]
        }else{vec![Param{id:90,ty:Type::U32}]};
        let forwarded=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        let mut resumed=ctx.clone();resumed.push(Param{id:2,ty:Type::Bytes});
        f.blocks.extend([
            Block{id:"poll_wait".into(),params:ctx,
                instructions:vec![Instruction{id:10,op:Op::ConstU32(mode)},
                    Instruction{id:11,op:literal(key)},Instruction{id:12,op:Op::ConstU32(duration)}],
                terminator:Terminator::Yield{call:WorldCall::WaitLocal,args:vec![10,11,12],
                    next:"poll_wait_return".into(),next_args:forwarded.clone()}},
            Block{id:"poll_wait_return".into(),params:resumed,
                instructions:if arm==4{vec![
                    Instruction{id:10,op:literal(b"payload")},
                    Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                    Instruction{id:12,op:literal(&[1])},
                    Instruction{id:13,op:Op::EqBytes(11,12)}
                ]}else{vec![]},terminator:if arm==4{
                    Terminator::Branch{condition:13,if_true:"header".into(),true_args:forwarded,
                        if_false:"poll_wait_cold".into(),false_args:vec![90]}
                }else if arm==3{
                    Terminator::Jump{target:"header".into(),args:forwarded}
                }else{Terminator::Return{value:90}}}
        ]);
        // B23: only an actual timeout discards the cached data. A second
        // bounded conditional wait retains just the count, then returns.
        if arm==4{
            f.blocks.extend([
                Block{id:"poll_wait_cold".into(),params:vec![Param{id:90,ty:Type::U32}],
                    instructions:vec![Instruction{id:10,op:Op::ConstU32(1)},
                        Instruction{id:11,op:literal(OFFER.as_bytes())},
                        Instruction{id:12,op:Op::ConstU32(64)}],
                    terminator:Terminator::Yield{call:WorldCall::WaitLocal,args:vec![10,11,12],
                        next:"poll_wait_cold_return".into(),next_args:vec![90]}},
                Block{id:"poll_wait_cold_return".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
                    instructions:vec![],terminator:Terminator::Return{value:90}}
            ]);
        }
        p.validate().expect("bounded wait absent branch");p
    }


    // B25: reuse the actual binary readiness response, not a guessed nonce
    // or a version oracle. Carry it through the normal paid version/source
    // path. The timed buyer leaves its head unchanged until settlement or
    // deadline; final write validation is still the ordinary kernel contract.
    fn fused_offer_wait_root(rows:u32,ordered:bool)->Program{
        let mut p=bounded_wait_table_root(rows,ordered,3);
        let f=&mut p.functions[0];
        let carries=|id:&str|matches!(id,"poll_version"|"check_version"|"bind_version"|
            "source_start"|"table_status"|"table_length"|"table_prepare"|"read_query");
        for b in &mut f.blocks{
            let carry=carries(&b.id);
            if carry{b.params.insert(0,Param{id:96,ty:Type::Bytes});}
            if b.id=="read_query"{
                b.instructions.clear();
                b.terminator=Terminator::Jump{target:"status".into(),args:vec![93,91,90,96]};
                continue;
            }
            let source=if carry{96}else if b.id=="poll_status"{2}else{u32::MAX};
            let forward=|target:&str,args:&mut Vec<u32>|{
                if carries(target){
                    assert_ne!(source,u32::MAX,"unbound actual offer edge");
                    args.insert(0,source);
                }
            };
            match &mut b.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);
                },
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    forward(body,body_args);forward(done,done_args);
                },
                Terminator::Return{..}=>{},
                _=>panic!("unexpected fixed root terminator")
            }
        }
        p.validate().expect("actual readiness response forwarded through version validation");p
    }


    // B27b: no reorder or fixture permutation inference. The contract
    // supplies fixed 32-byte rows, 29-byte values and unique tags. A
    // missing search returns MAX; slicing the whole row at that offset
    // fails deterministically rather than wrapping an offset into a hit.
    fn strided_offer_wait_root(rows:u32)->Program{
        let mut p=fused_offer_wait_root(rows,false);
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let i=|id,op|Instruction{id,op};
        b.instructions=vec![
            i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),
            i(12,Op::ConstU32(32)),i(13,Op::ConstU32(rows)),
            i(14,Op::FindByteStrided(91,10,12,13,11)),
            i(15,Op::Slice(91,14,12)),i(16,Op::ConstU32(3)),i(17,Op::ConstU32(29)),
            i(42,Op::Slice(15,16,17))
        ];
        p.validate().expect("bounded fixed-width byte search");p
    }


    // B28: version-local paid-query count, not an arrival prediction.
    // Mode 7 promotes on the fifth actual request of the same version;
    // mode 8 is a same-graph never-promote sham (cutoff 25 > all demand).
    fn staged_strided_wait_root(rows:u32,cutoff:u32)->Program{
        let mut p=strided_offer_wait_root(rows);
        let ordered=fused_offer_wait_root(rows,true);
        let ordered_ops=ordered.functions[0].blocks.iter().find(|b|b.id=="hash").unwrap().instructions.clone();
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(97,Op::ConstU32(0)),i(98,Op::ConstBool(false))]);
            }else{
                b.params.splice(0..0,[Param{id:97,ty:Type::U32},Param{id:98,ty:Type::Bool}]);
            }
            let state=if b.id=="bind_version"{
                b.instructions.extend([i(99,Op::ConstU32(0)),i(100,Op::ConstBool(false))]);[99,100]
            }else if b.id=="advance"{
                b.instructions.extend([i(99,Op::ConstU32(1)),i(100,Op::Add(97,99))]);[100,98]
            }else{[97,98]};
            let forward=|args:&mut Vec<u32>|{args.splice(0..0,state);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>forward(args),
                Terminator::Branch{true_args,false_args,..}=>{forward(true_args);forward(false_args);},
                Terminator::Yield{next_args,..}=>forward(next_args),
                Terminator::RepeatBounded{body_args,done_args,..}=>{forward(body_args);forward(done_args);},
                Terminator::Return{..}=>{},
                _=>panic!("unexpected fixed root")
            }
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let mut raw=b.clone();raw.id="stage_raw".into();
        let mut sorted=b.clone();sorted.id="stage_ordered".into();sorted.instructions=ordered_ops;
        let ctx=b.params.clone();let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        b.instructions.clear();
        b.terminator=Terminator::Branch{condition:98,if_true:"stage_ordered".into(),true_args:args.clone(),
            if_false:"stage_count".into(),false_args:args.clone()};
        let mut promoted=args.clone();
        *promoted.iter_mut().find(|v|**v==98).unwrap()=101;
        *promoted.iter_mut().find(|v|**v==91).unwrap()=102;
        f.blocks.extend([raw,sorted,
            Block{id:"stage_count".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(cutoff)),i(11,Op::EqU32(97,10))],
                terminator:Terminator::Branch{condition:11,if_true:"stage_promote".into(),true_args:args.clone(),
                    if_false:"stage_raw".into(),false_args:args}},
            Block{id:"stage_promote".into(),params:ctx,instructions:vec![
                i(10,literal(&(0..rows as u8).collect::<Vec<_>>())),
                i(102,Op::TlvReorder(91,10)),i(101,Op::ConstBool(true))],
                terminator:Terminator::Jump{target:"stage_ordered".into(),args:promoted}}
        ]);
        p.validate().expect("version-local staged representation");p
    }

    // B30b: same paid menu/parse/compare graph, only the selection
    // literal differs. The FIFO strong control has no menu overhead.
    fn menu_choice_wait_root(rows:u32,mode:u32)->Program{
        assert!(matches!(mode,1|2));
        let mut p=fused_offer_wait_root(rows,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        b.instructions=vec![i(10,literal(b"/sys/table-ready-menu"))];
        let b=f.blocks.iter_mut().find(|b|b.id=="poll_status").unwrap();
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        b.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(48)),i(12,Op::EqU32(10,11))];
        b.terminator=Terminator::Branch{condition:12,if_true:"menu_compare".into(),true_args:vec![93,91,90,2],
            if_false:"menu_single_check".into(),false_args:vec![93,91,90,2]};
        f.blocks.extend([
            Block{id:"menu_single_check".into(),params:fb.clone(),
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(29)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"menu_first".into(),true_args:vec![93,91,90,2],
                    if_false:"poll_wait".into(),false_args:vec![93,91,90]}},
            Block{id:"menu_compare".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(27)),i(11,Op::ByteAt(2,10)),
                i(12,Op::ConstU32(28)),i(13,Op::ByteAt(2,12)),
                i(14,Op::ConstU32(46)),i(15,Op::ByteAt(2,14)),
                i(16,Op::ConstU32(47)),i(17,Op::ByteAt(2,16)),
                // Unsigned comparison of u16 prices: sign of wrapping
                // subtraction, safe since both are at most 65535.
                i(18,Op::ConstU32(256)),i(19,Op::ConstU32(0)),
                i(20,Op::Sub(19,13)),i(21,Op::Sub(19,17)),
                // Form high-byte*256 using eight doublings.
                i(22,Op::Add(13,13)),i(23,Op::Add(22,22)),i(24,Op::Add(23,23)),i(25,Op::Add(24,24)),
                i(26,Op::Add(25,25)),i(27,Op::Add(26,26)),i(28,Op::Add(27,27)),i(29,Op::Add(28,28)),
                i(30,Op::Add(17,17)),i(31,Op::Add(30,30)),i(32,Op::Add(31,31)),i(33,Op::Add(32,32)),
                i(34,Op::Add(33,33)),i(35,Op::Add(34,34)),i(36,Op::Add(35,35)),i(37,Op::Add(36,36)),
                i(38,Op::Add(11,29)),i(39,Op::Add(15,37)),i(40,Op::Sub(38,39)),
                i(43,Op::ConstU32(2147483648)),i(44,Op::Div(40,43)),
                i(45,Op::ConstU32(if mode==2{1}else{2})),i(46,Op::EqU32(44,45))],
                terminator:Terminator::Branch{condition:46,if_true:"menu_second".into(),true_args:vec![93,91,90,2],
                    if_false:"menu_first".into(),false_args:vec![93,91,90,2]}}
        ]);
        for (name,offset) in [("menu_first",10),("menu_second",29)]{
            f.blocks.push(Block{id:name.into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(offset)),i(11,Op::ConstU32(17)),i(12,Op::Slice(2,10,11)),
                i(13,literal(&[0])),i(96,Op::Concat(13,12))],
                terminator:Terminator::Jump{target:"poll_version".into(),args:vec![96,93,91,90]}});
        }
        // The unused constants above are deliberately not charged for
        // either graph; retain only work required for the comparison.
        let b=f.blocks.iter_mut().find(|b|b.id=="menu_compare").unwrap();
        b.instructions.retain(|ins|!matches!(ins.id,18|19|20|21));
        p.validate().expect("paid current menu decision");p
    }

    #[test]
    fn s29_ready_choice_production_native(){
        ready_choice_matrix(&["JITTER","CLUSTER"],&[160,200],&[1500],&["ALTERNATING"]);
    }

    // B31 mechanism challenge: only the first simultaneous pair differs.
    // Extreme payment contrast and lower startup are explicit external
    // counterfactuals; no new root, fee, grant renewal or parameter sweep.
    #[test]
    fn s29_ready_choice_liquidity_cliff_native(){
        ready_choice_matrix(&["CLUSTER"],&[200],&[1200,1500],&["FIRST_LOW","FIRST_HIGH"]);
    }

    fn ready_choice_matrix(arrivals:&[&str],means:&[u64],grants:&[u64],price_orders:&[&str]){
        const MENU:&str="/sys/table-ready-menu";
        for rows in [16u32,64]{
        for tape in ["STABLE","IRREGULAR"]{
        for &arrival in arrivals{
        for &mean in means{
        for &grant in grants{
        for &price_order in price_orders{
        for mode in 0..3u32{
            let generation=|j:usize|if tape=="STABLE"{0}else{[3usize,8,14,19,22].iter().filter(|&&cut|j>=cut).count() as u64};
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let releases=if arrival=="JITTER"{vec![7,15,48,53,80,99,111,146,151,174,208,219,236,270,273,310,328,341,374,392,407,436,455,487]}
                else{vec![11,11,11,31,31,75,75,75,75,149,149,149,170,170,238,238,238,307,307,307,360,430,430,480]};
            let payment=(0..24usize).map(|j|match price_order{
                "ALTERNATING"=>if j%2==0{mean-80}else{mean+80},
                "FIRST_LOW"=>match j{0=>1,1=>2*mean-1,_=>mean},
                "FIRST_HIGH"=>match j{0=>2*mean-1,1=>1,_=>mean},
                _=>panic!("unfrozen payment order")
            }).collect::<Vec<_>>();
            let tag=|j:usize|((j as u32*7+11)%rows) as u8;
            let offer=|j:usize|{let mut b=vec![(j+1) as u8;16];b.push(tag(j));b};
            let key_for=|j:usize|format!("/self/artifact-result/{}",format!("{:02x}",j+1).repeat(16));
            let output=|j:usize|{let mut b=vec![(j+1) as u8;16];b.extend(value(tag(j),generation(j)));b};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24usize).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:tag(j),version:7+generation(j),price:payment[j]}).collect();
            let endowment=24*mean;assert_eq!(payment.iter().sum::<u64>(),endowment);
            let p=if mode==0{fused_offer_wait_root(rows,true)}else{menu_choice_wait_root(rows,mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();let root_b=raw.len();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_choice_table_escrow(cfg,sources,demands,endowment,releases.clone()).unwrap();
            assert_eq!(w.tick(None).code,Code::Ok);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut quota=grant-setup;let mut earned=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut paid=vec![false;24];let mut sequence=vec![];let mut selected:Option<usize>=None;let mut cached_generation=None;
            let mut first_pair_trace=vec![];let mut first_pair_min=quota+earned;
            let mut settle_before=vec![];let mut settle_after=vec![];let mut settlement_steps=vec![];
            let mut epoch_min=[u64::MAX;4];epoch_min[0]=quota+earned;
            let mut gas_stop=false;let mut fail_block=String::from("none");let mut fail_pc=0;let mut fail_before=0;
            let mut menu_reads=0u64;let mut menu_fees=0u64;let mut two=0u64;let mut opportunities=0u64;let mut selections=0u64;let mut second_paid=0u64;
            let mut source_reads=0u64;let mut version_reads=0u64;let mut latency=0u64;let mut absent=0u64;
            let mut wait:Option<(u64,u64)>=None;let mut wait_ticks=0u64;let mut registrations=0u64;let mut rent_paid=0u64;let mut remainder=0u64;let mut residency=0u64;
            let mut epoch_fees=[0u64;4];epoch_fees[0]=setup;let mut epoch_credit=[0u64;4];let mut epoch_earned=[0u64;4];let mut epoch_count=[0usize;4];
            while w.state.step<512{
                let k=w.state.step;let ep=(k/128) as usize;if k==128{expired=quota;quota=0;}let before=quota+earned;
                // Independent menu oracle based only on actual settlements
                // and the frozen external arrival/version tapes.
                let eligible=if let Some(head)=paid.iter().position(|v|!*v){
                    (head..24).take_while(|&j|generation(j)==generation(head)).filter(|&j|!paid[j]&&k>=releases[j]).take(2).collect::<Vec<_>>()
                }else{vec![]};
                let pre=&w.state.organisms[&ORGANISM_ID];
                assert_eq!(pre.local_wait.is_some(),wait.is_some());
                let footprint=if wait.is_some(){
                    let c=pre.vm_continuation.as_ref().unwrap();assert!(c.registers.is_empty()&&pre.pending_feedback.is_none()&&pre.last_return.is_none());
                    let (binding,bytes)=if let Some(g)=cached_generation{let mut b=vec![0];b.extend_from_slice(&(7+g as u64).to_le_bytes());(b,table(g,true))}else{(vec![],vec![])};
                    let n=(binding.len()+bytes.len()) as u64+4+52+OFFER.len() as u64;
                    assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding),Value::Bytes(bytes),Value::U32(sequence.len() as u32)]);
                    n
                }else{0};
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;epoch_fees[ep]+=fee;epoch_credit[ep]+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.table_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);assert_eq!(grant+credit,fees+expired+quota+earned);
                if wait.is_some()&&r.code==Code::Ok{
                    let units=footprint*64+remainder;let rent=units/(1024*128);remainder=units%(1024*128);rent_paid+=rent;residency+=footprint;wait_ticks+=1;
                    assert_eq!(r.gas_charged,1+rent);assert_eq!(r.vm_gas_charged,0);
                }
                assert_eq!(e.idle_rent.unwrap().paid_a,rent_paid);assert_eq!(e.idle_rent.unwrap().remainder,remainder);
                epoch_earned[ep]=earned;
                epoch_min[ep]=epoch_min[ep].min(before).min(quota+earned);
                if sequence.len()<2{first_pair_min=first_pair_min.min(before).min(quota+earned);}
                let h=&w.state.organisms[&ORGANISM_ID];
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==MENU){menu_reads+=1;menu_fees+=fee;}
                if r.code==Code::Gas{
                    assert_eq!(r.a_credited,0);gas_stop=true;fail_before=before;
                    if let Some(c)=&h.vm_continuation{fail_block=c.block.clone();fail_pc=c.pc;}
                    epoch_count[ep]=sequence.len();break;
                }
                match action{
                    Some(Action::Read{key,..}) if key==OFFER||key==MENU=>{
                        assert!(selected.is_none()&&wait.is_none());assert_eq!(r.a_credited,0);
                        assert_eq!(key==MENU,mode!=0);
                        if key==MENU{assert_eq!(r.gas_charged,2);}
                        if eligible.is_empty(){assert_eq!(r.code,Code::NotFound);assert!(!w.state.objects.contains_key(OFFER));absent+=1;}
                        else{
                            assert_eq!(r.code,Code::Ok);
                            let j=eligible[0];
                            if mode==0{assert_eq!(r.payload,offer(j));}
                            else{
                                let mut expected=(7+generation(j)).to_le_bytes().to_vec();expected.push(eligible.len() as u8);
                                for &n in &eligible{expected.extend(offer(n));expected.extend_from_slice(&(payment[n] as u16).to_le_bytes());}
                                assert_eq!(r.payload,expected);
                            }
                            assert_eq!(h.pending_feedback.as_ref().unwrap(),&r.binary_read_feedback());
                            if eligible.len()==2{two+=1;if payment[eligible[1]]>payment[j]{opportunities+=1;}}
                            let n=if mode==2&&eligible.len()==2&&payment[eligible[1]]>payment[j]{selections+=1;eligible[1]}else{j};
                            selected=Some(n);
                        }
                    },
                    Some(Action::Read{key,..}) if key==TABLE_VERSION||key=="/public/E001/compose"=>{
                        let j=selected.expect("observed request");assert!(eligible.contains(&j));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        let mut b=vec![0];b.extend(offer(j));
                        assert_eq!(h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded.first(),Some(&Value::Bytes(b)));
                        if key==TABLE_VERSION{assert_eq!(r.payload,(7+generation(j)).to_le_bytes());version_reads+=1;}
                        else{assert_eq!(r.payload,table(generation(j),false));source_reads+=1;}
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        let j=selected.take().expect("real observed request");assert!(eligible.contains(&j)&&!paid[j]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(key,&key_for(j));assert_eq!(bytes,&output(j));assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,*bytes);assert_eq!(r.a_credited,payment[j]);
                        assert!(!w.state.objects.contains_key(OFFER));if j!=eligible[0]{second_paid+=1;}
                        if sequence.len()<2{first_pair_trace.push(format!("{j}:{k}:{before}:{}:{}",payment[j],quota+earned));}
                        settle_before.push(before);settle_after.push(quota+earned);settlement_steps.push(k);
                        cached_generation=Some(generation(j));paid[j]=true;sequence.push(j);latency+=k-releases[j];
                    },
                    Some(Action::WaitLocal{mode,key,duration,..})=>{
                        assert!(selected.is_none()&&wait.is_none());assert_eq!((*mode,key.as_str(),*duration),(1,OFFER,64));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        assert!(h.local_wait.is_some());wait=Some((k,k+64));registrations+=1;
                    },
                    None if wait.is_some()=>{
                        let (start,expires)=wait.unwrap();assert!(k>start);
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(w.state.objects.contains_key(OFFER),!eligible.is_empty());
                        let reason=if !eligible.is_empty(){1}else if k>=expires{0}else{2};assert_eq!(r.payload,vec![reason]);
                        if reason!=2{wait=None;assert!(h.local_wait.is_none());}
                        else{assert!(h.local_wait.is_some());}
                    },
                    _=>panic!("unexpected choice root action")
                }
                epoch_count[ep]=sequence.len();
            }
            assert_eq!(credit,sequence.iter().map(|&j|payment[j]).sum::<u64>());
            assert_eq!(paid.iter().filter(|&&v|v).count(),sequence.len());
            if mode!=2{assert_eq!(sequence,(0..sequence.len()).collect::<Vec<_>>());assert_eq!(second_paid,0);}
            assert!(second_paid<=selections);assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            for j in 0..24{if paid[j]{assert_eq!(w.state.objects[&key_for(j)].bytes,output(j));}
                else{assert!(!w.state.objects.contains_key(&key_for(j)));}}
            let csv=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_READY_CHOICE mode={mode} grant={grant} price_order={price_order} rows={rows} tape={tape} arrival={arrival} mean={mean} root_hash={hash} root_B={root_b} completed={} step={} gas_stop={gas_stop} fail_block={fail_block} fail_pc={fail_pc} fail_before_A={fail_before} sequence={} menu_reads={menu_reads} menu_fees_A={menu_fees} two={two} opportunities={opportunities} selections={selections} second_paid={second_paid} source_reads={source_reads} version_reads={version_reads} absent={absent} registrations={registrations} wait_ticks={wait_ticks} residency_Bticks={residency} rent_A={rent_paid} latency_ticks={latency} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} payer_A={} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_completed={} epoch_min_A={} first_pair_min_A={first_pair_min} first_pair_trace={} settle_before_A={} settle_after_A={} settlement_steps={} replay=true",
                sequence.len(),w.state.step,sequence.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),endowment-credit,csv(epoch_fees),csv(epoch_credit),csv(epoch_earned),epoch_count.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                epoch_min.iter().map(|x|if *x==u64::MAX{"NA".into()}else{x.to_string()}).collect::<Vec<_>>().join(","),
                first_pair_trace.join(","),settle_before.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                settle_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                settlement_steps.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","));
        }
        }
        }
        }
        }
        }
        }
    }

    // B32a: small deliberately redundant pure tool. The new version
    // reuses a digest already computed, rather than hashing twice.
    fn earned_digest_tool(revised:bool)->Program{
        let i=|id,op|Instruction{id,op};
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![i(2,Op::Sha256(0)),i(3,Op::ConstU32(0)),i(4,Op::ConstU32(32)),
                    i(5,if revised{Op::Slice(2,3,4)}else{Op::Sha256(0)})],
                terminator:Terminator::Return{value:5}}]}]};
        p.validate().unwrap();p
    }

    fn earned_revision_root(old_hash:&str,revise:bool)->Program{
        let mut p=root();let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"workspace"|"worked"|"done"));
        let b=f.blocks.iter_mut().find(|b|b.id=="submitted").unwrap();
        b.terminator=Terminator::Branch{condition:13,if_true:"revision_gate".into(),true_args:vec![],
            if_false:"failed".into(),false_args:vec![]};
        let hash=Param{id:80,ty:Type::Bytes};let fb=Param{id:2,ty:Type::Bytes};
        let target=Param{id:81,ty:Type::Bytes};let input=Param{id:82,ty:Type::Bytes};
        let digest=Param{id:83,ty:Type::Bytes};
        let success=|yes:&str,args:Vec<u32>|Terminator::Branch{condition:13,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        f.blocks.extend([
            Block{id:"revision_gate".into(),params:vec![],instructions:vec![
                i(80,literal(old_hash.as_bytes())),i(10,Op::ConstBool(revise))],
                terminator:Terminator::Branch{condition:10,if_true:"read_old_tool".into(),true_args:vec![80],
                    if_false:"read_second".into(),false_args:vec![80]}},
            Block{id:"read_old_tool".into(),params:vec![hash.clone()],instructions:vec![
                i(10,literal(b"/self/versions/")),i(11,Op::Concat(10,80))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![11],next:"rewrite_tool".into(),next_args:vec![]}},
            Block{id:"rewrite_tool".into(),params:vec![fb.clone()],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(14,Op::Slice(2,10,12)),
                i(15,literal(b"entry")),i(16,Op::ConstU32(5)),
                i(17,literal(&serde_json::to_vec(&Op::Slice(2,3,4)).unwrap())),
                i(18,Op::RewriteOp(14,15,16,17)),i(19,literal(b"OCEE-PROGRAM-V1\0")),
                i(20,Op::Concat(19,18)),i(21,Op::Sha256(20)),i(80,Op::HexEncode(21)),
                i(22,literal(b"/self/versions/")),i(23,Op::Concat(22,80)),i(24,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,18,24],next:"tool_written".into(),next_args:vec![80]}},
            Block{id:"tool_written".into(),params:vec![hash.clone(),fb.clone()],instructions:ok(),
                terminator:success("read_second",vec![80])},
            Block{id:"read_second".into(),params:vec![hash.clone()],instructions:vec![i(10,literal(OFFER.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"second_input".into(),next_args:vec![80]}},
            Block{id:"second_input".into(),params:vec![hash.clone(),fb.clone()],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"task_id")),
                i(13,Op::JsonFieldString(11,12)),i(14,Op::HexEncode(13)),i(15,literal(OUTCOME.as_bytes())),i(81,Op::Concat(15,14)),
                i(17,literal(b"held_out_input")),i(82,Op::JsonFieldBytes(11,17))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![80,82],next:"exec_checked".into(),next_args:vec![80,81,82]}},
            Block{id:"exec_checked".into(),params:vec![hash.clone(),target.clone(),input.clone(),fb.clone()],instructions:ok(),
                terminator:success("verify_digest",vec![80,81,82,2])},
            Block{id:"verify_digest".into(),params:vec![hash.clone(),target.clone(),input.clone(),fb.clone()],instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(83,Op::JsonFieldBytes(11,12)),
                i(14,Op::Sha256(82)),i(13,Op::EqBytes(83,14))],
                terminator:success("adopt_gate",vec![80,81,82,83])},
            Block{id:"adopt_gate".into(),params:vec![hash.clone(),target.clone(),input.clone(),digest.clone()],
                instructions:vec![i(10,Op::ConstBool(revise))],
                terminator:Terminator::Branch{condition:10,if_true:"adopt_tool".into(),true_args:vec![80,81,82,83],
                    if_false:"second_emit".into(),false_args:vec![81,82,83]}},
            Block{id:"adopt_tool".into(),params:vec![hash.clone(),target.clone(),input.clone(),digest.clone()],
                instructions:vec![i(10,literal(b"/self/tools/production-digest")),i(11,Op::ConstU32(0))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,80,11],next:"adopted".into(),next_args:vec![81,82,83]}},
            Block{id:"adopted".into(),params:vec![target.clone(),input.clone(),digest.clone(),fb.clone()],instructions:ok(),
                terminator:success("second_emit",vec![81,82,83])},
            Block{id:"second_emit".into(),params:vec![target,input,digest],instructions:vec![
                i(19,Op::Len(82)),i(20,Op::PackByte(19)),i(22,Op::Concat(20,83)),i(23,literal(&[0x55;247])),
                i(24,Op::Concat(22,23)),i(25,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![81,24,25],next:"second_written".into(),next_args:vec![]}},
            Block{id:"second_written".into(),params:vec![fb],instructions:ok(),terminator:success("second_done",vec![])},
            Block{id:"second_done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(2))],terminator:Terminator::Return{value:10}}
        ]);
        p.validate().expect("earned executable tool revision");p
    }

    #[test]
    fn s29_earned_tool_revision_native(){
        let old=earned_digest_tool(false);let new=earned_digest_tool(true);
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        assert_ne!(old_hash,new_hash);
        for first in [200u64,1000]{
        for size in [16usize,255]{
        for revise in [false,true]{
            let p=earned_revision_root(&old_hash,revise);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let input=(0..size).map(|j|((j*31+17)%256) as u8).collect::<Vec<_>>();
            let tasks=vec![(TransformTask{task_id:"a".into(),examples:vec![],held_out_input:vec![44,7,2]},first),
                (TransformTask{task_id:"b".into(),examples:vec![],held_out_input:input.clone()},200)];
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_persistent_transform_sequence(cfg,tasks.clone(),1400).unwrap();
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(REG.into(),old_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut first_paid=false;let mut second_paid=false;let mut old_read=false;
            let mut installed=false;let mut adopted=false;let mut exec_fee=0u64;let mut edit_fees=0u64;
            let mut fail_block=String::from("none");let mut at32=0u64;
            while w.state.step<64{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,1400-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(quota,0);assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Read{key,..}) if key==&old_key=>{
                        assert!(revise&&first_paid&&k>=32&&!old_read);assert_eq!(r.payload,old.canonical_bytes());old_read=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&old_read&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,*bytes);assert_eq!(r.a_credited,0);installed=true;
                    },
                    Some(Action::Exec{program_hash,input:actual,..})=>{
                        assert!(first_paid&&k>=32);assert_eq!(actual,&input);assert_eq!(program_hash,if revise{&new_hash}else{&old_hash});
                        if revise{assert!(installed);}
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(Sha256::digest(&input).to_vec()));
                        exec_fee=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&exec_fee>0&&k>=32&&!adopted);assert_eq!(bytes,new_hash.as_bytes());
                        assert_eq!(*expected_version,Some(0));assert_eq!(w.state.objects[key].version,1);adopted=true;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let j=usize::from(first_paid);let task=&tasks[j].0;
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));assert_eq!(bytes,&expected);
                        assert_eq!(r.a_credited,tasks[j].1);
                        if j==0{assert_eq!(k,31);first_paid=true;}else{assert!(exec_fee>0&&(!revise||adopted));second_paid=true;}
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(first_paid);assert_eq!(at32,first);
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&new_key),installed);
            assert_eq!(w.state.objects[REG].bytes,if adopted{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_EARNED_REVISION first={first} size={size} revise={revise} root_hash={hash} root_B={} install_A={install} old_B={} new_B={} step={} first_paid={first_paid} second_paid={second_paid} old_read={old_read} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} edit_action_slice_A={edit_fees} exec_A={exec_fee} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} replay=true",
                raw.len(),old.canonical_bytes().len(),new.canonical_bytes().len(),w.state.step);
        }
        }
        }
    }

    // B32b: after the B32a path, read the actual registry again and
    // execute its selected immutable tool for a further 22 distinct jobs.
    fn earned_revision_reuse_root(old_hash:&str,revise:bool)->Program{
        let mut p=earned_revision_root(old_hash,revise);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let mut blocks=vec![];
        // Reuse the existing paid offer/EXEC/validation/output path.
        // Bypass only the one-time adoption gate on subsequent invocations.
        let names=["read_second","second_input","exec_checked","verify_digest","second_emit","second_written"];
        let rename=|s:&str|if names.contains(&s){format!("reuse_{s}")}else{s.to_string()};
        for name in names{
            let mut b=f.blocks.iter().find(|b|b.id==name).unwrap().clone();
            b.id=rename(&b.id);
            b.params.insert(0,Param{id:99,ty:Type::Bytes});
            let forward=|target:&mut String,args:&mut Vec<u32>|{
                if target=="adopt_gate"{*target="reuse_emit_bridge".into();}
                else if target=="second_done"{*target="reuse_header".into();}
                else{*target=rename(target);}
                if target!="failed"{args.insert(0,99);}
            };
            match &mut b.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                _=>panic!("unexpected reuse block")
            }
            blocks.push(b);
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="second_done").unwrap();
        b.instructions=vec![i(10,literal(b"/self/tools/production-digest"))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"reuse_registry".into(),next_args:vec![]};
        blocks.extend([
            Block{id:"reuse_registry".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(65)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"reuse_registry_hash".into(),true_args:vec![2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"reuse_registry_hash".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::ConstU32(64)),i(99,Op::Slice(2,10,11))],
                terminator:Terminator::Jump{target:"reuse_header".into(),args:vec![99]}},
            Block{id:"reuse_header".into(),params:vec![Param{id:99,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::RepeatBounded{limit:22,body:"reuse_read_second".into(),body_args:vec![99,99],
                    done:"reuse_done".into(),done_args:vec![]}},
            Block{id:"reuse_emit_bridge".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:80,ty:Type::Bytes},
                Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes},Param{id:83,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Jump{target:"reuse_second_emit".into(),args:vec![99,81,82,83]}},
            Block{id:"reuse_done".into(),params:vec![],instructions:vec![i(10,Op::ConstU32(24))],
                terminator:Terminator::Return{value:10}}
        ]);
        f.blocks.extend(blocks);p.validate().expect("bounded paid registry reuse");p
    }

    #[test]
    fn s29_earned_revision_amortization_native(){
        earned_revision_verification_matrix(&[0,1],&[true]);
    }

    #[test]
    fn s29_earned_revision_verification_native(){
        earned_revision_verification_matrix(&[0,1,2],&[true,false]);
    }

    fn earned_revision_verification_matrix(modes:&[u32],verification:&[bool]){
        let old=earned_digest_tool(false);let new=earned_digest_tool(true);
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        for size in [64usize,128]{
        for &mode in modes{
        for &verify_each in verification{
            assert!(mode<=2);
            let revise=mode==1;let efficient_genesis=mode==2;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            if !verify_each{
                // Keep first candidate verification unchanged. For later
                // jobs retain EXEC success checks and actual digest parsing;
                // the independent buyer still verifies every result.
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                assert!(matches!(b.instructions.iter().find(|i|i.id==14).unwrap().op,Op::Sha256(82)));
                b.instructions.retain(|i|i.id!=14);
                b.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstBool(true);
                p.validate().expect("one-time validation ablation");
            }
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{1000u64}else{300})
            }).collect::<Vec<_>>();
            let endowment=7900u64;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&execs==1&&!adopted);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);assert_eq!(execs,paid-1);
                        assert_eq!(program_hash,if revise||efficient_genesis{&new_hash}else{&old_hash});
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(Sha256::digest(input).to_vec()));
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));assert_eq!(bytes,&expected);
                        assert_eq!(r.a_credited,*price);if paid==0{assert_eq!(k,31);}else{assert_eq!(execs,paid);}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,1000);
            assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if adopted||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_EARNED_AMORTIZE size={size} mode={mode} verify_each={verify_each} revise={revise} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
        }
    }

    #[test]
    fn s29_earned_revision_fault_native(){
        // Same old executable in all four arms. Register 6 holds a deliberately
        // stale digest from the first validation sample, not a learned feature.
        let size=64usize;
        let sample=|j:usize| (0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect::<Vec<_>>();
        let stale=Sha256::digest(sample(1)).to_vec();
        assert_ne!(stale,Sha256::digest(sample(2)).to_vec());
        let mut old=earned_digest_tool(false);
        old.functions[0].blocks[0].instructions.insert(3,Instruction{id:6,op:literal(&stale)});
        old.validate().unwrap();
        for faulty in [false,true]{
        let replacement=if faulty{Op::Slice(6,3,4)}else{Op::Slice(2,3,4)};
        let mut new=old.clone();
        new.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=replacement.clone();
        new.validate().unwrap();
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        // Independent isolated execution preflight: the same actual candidate
        // is correct on sample 1 and either correct or stale on sample 2.
        let mut pre=World::with_bounded_transform_sequence(Config{seed:129,a_gas_per_epoch:12000,..Config::default()},
            vec![(TransformTask{task_id:"p".into(),examples:vec![],held_out_input:sample(1)},300),
                (TransformTask{task_id:"q".into(),examples:vec![],held_out_input:sample(2)},300)],600,Some(24)).unwrap();
        assert_eq!(pre.tick(Some(Action::Write{actor:ORGANISM_ID,key:new_key.clone(),bytes:new.canonical_bytes(),expected_version:None})).code,Code::Ok);
        for j in [1usize,2]{
            let input=sample(j);
            let res=pre.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:new_hash.clone(),input:input.clone()}));
            assert_eq!(res.code,Code::Ok);
            let expected=if faulty{stale.clone()}else{Sha256::digest(&input).to_vec()};
            assert_eq!(serde_json::from_slice::<Value>(&res.payload).unwrap(),Value::Bytes(expected));
        }
        for verify_each in [true,false]{
            let revise=true;let efficient_genesis=false;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="rewrite_tool").unwrap();
            b.instructions.iter_mut().find(|i|i.id==17).unwrap().op=literal(&serde_json::to_vec(&replacement).unwrap());
            p.validate().unwrap();
            if !verify_each{
                // Keep first candidate verification unchanged. For later
                // jobs retain EXEC success checks and actual digest parsing;
                // the independent buyer still verifies every result.
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                assert!(matches!(b.instructions.iter().find(|i|i.id==14).unwrap().op,Op::Sha256(82)));
                b.instructions.retain(|i|i.id!=14);
                b.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstBool(true);
                p.validate().expect("one-time validation ablation");
            }
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{1000u64}else{300})
            }).collect::<Vec<_>>();
            let endowment=7900u64;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut first_mismatch=None;let mut wrong_writes=0usize;let mut conflict_at=None;let mut wrong_key=None;
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                if r.code==Code::Conflict{
                    assert!(faulty&&!verify_each&&wrong_writes==1);assert_eq!(r.a_credited,0);
                    assert!(matches!(action,Some(Action::Write{key,..}) if Some(key)==wrong_key.as_ref()));
                    conflict_at=Some(k);
                    // Continue through the controller's actual failed return.
                    continue;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        assert!(revise&&installed&&execs==1&&!adopted);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);
                        if wrong_writes==0{assert_eq!(execs,paid-1);}
                        assert_eq!(program_hash,if revise||efficient_genesis{&new_hash}else{&old_hash});
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        let truth=Sha256::digest(input).to_vec();
                        let actual=if faulty{stale.clone()}else{truth.clone()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(actual.clone()));
                        if actual!=truth&&first_mismatch.is_none(){first_mismatch=Some(k);assert_eq!(paid,2);}
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));
                        if bytes!=&expected{
                            assert!(faulty&&!verify_each&&paid==2&&wrong_writes==0);
                            assert_eq!(&bytes[1..33],stale.as_slice());assert_eq!(r.a_credited,0);
                            assert_eq!(w.state.objects[key].bytes,*bytes);
                            wrong_writes+=1;wrong_key=Some(key.clone());
                        }else{
                        assert_eq!(r.a_credited,*price);if paid==0{assert_eq!(k,31);}else{assert_eq!(execs,paid);}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                        }
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,1000);
            assert!(installed&&adopted);assert_eq!(registry_reads,1);
            if faulty{
                assert_eq!(paid,2);assert!(first_mismatch.is_some());assert!(!gas_stop);
                assert_eq!(wrong_writes,usize::from(!verify_each));
                assert_eq!(conflict_at.is_some(),!verify_each);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                let third_key=format!("{OUTCOME}{:02x}",tasks[2].0.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&third_key),!verify_each);
            }else{
                assert_eq!(paid,24);assert!(first_mismatch.is_none());assert_eq!(wrong_writes,0);
                assert!(!gas_stop);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));
            }
            assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
            assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if adopted||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,u64::from(adopted));
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_EARNED_FAULT size={size} faulty={faulty} verify_each={verify_each} mismatch={first_mismatch:?} wrong_writes={wrong_writes} conflict_at={conflict_at:?} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
    }

    // B33a: independent table buyer, candidate-producing executable and
    // non-generative commitment predicate. This is a host-driven native
    // boundary preflight, not an autonomous controller or earned repair.
    #[test]
    fn s29_commitment_verifier_boundary_native(){
        let i=|id,op|Instruction{id,op};
        let program=|returns,instructions,ret|Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions,terminator:Terminator::Return{value:ret}}]}]};
        // Receipt bytes (nonce16 + row29) followed by committed digest32.
        let verifier=program(Type::Bool,vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(45)),
            i(3,Op::Slice(0,1,2)),i(4,Op::Sha256(3)),i(5,Op::ConstU32(32)),
            i(6,Op::Slice(0,2,5)),i(7,Op::EqBytes(4,6))],7);
        let verifier_hash=verifier.content_hash().unwrap();
        let mut source=vec![];
        // Artificial deterministic rows, no external credentials or data.
        for j in 0..16u8{
            let tag=(j*5)%16;source.extend([tag,0,29]);
            source.extend(&Sha256::digest([129,tag,91])[..29]);
        }
        for tag in [0u8,7]{
        for faulty in [false,true]{
            // input: demanded tag followed by complete public source.
            let mut ops=vec![i(1,Op::ConstU32(0)),i(2,Op::ByteAt(0,1)),
                i(3,Op::ConstU32(1)),i(4,Op::ConstU32(32)),i(5,Op::ConstU32(16))];
            ops.push(i(6,if faulty{Op::ConstU32(1)}else{Op::FindByteStrided(0,3,4,5,2)}));
            ops.extend([i(7,Op::ConstU32(3)),i(8,Op::Add(6,7)),i(9,Op::ConstU32(29)),i(10,Op::Slice(0,8,9))]);
            let producer=program(Type::Bytes,ops,10);let ph=producer.content_hash().unwrap();
            let nonce=[tag+1;16];
            let truth=source.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..].to_vec();
            let mut expected=nonce.to_vec();expected.extend(&truth);
            // Independent environment precommitment, passed by the host in
            // this preflight; not yet a live metered commitment publication.
            let committed=Sha256::digest(&expected).to_vec();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:source.clone()}],
                vec![TableDemand{nonce,tag,version:7,price:300}],300).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut tick=|action:Action|{
                let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));r
            };
            for (hash,p) in [(&ph,&producer),(&verifier_hash,&verifier)]{
                assert_eq!(tick(Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),
                    bytes:p.canonical_bytes(),expected_version:None}).code,Code::Ok);
            }
            let offered=tick(Action::Read{actor:ORGANISM_ID,key:OFFER.into()});
            assert_eq!(offered.code,Code::Ok);assert_eq!(offered.payload[..16],nonce);assert_eq!(offered.payload[16],tag);
            let read=tick(Action::Read{actor:ORGANISM_ID,key:"/public/E001/compose".into()});
            assert_eq!(read.code,Code::Ok);assert_eq!(read.payload,source);
            let mut input=vec![offered.payload[16]];input.extend(&read.payload);
            let generated=tick(Action::Exec{actor:ORGANISM_ID,program_hash:ph.clone(),input});
            assert_eq!(generated.code,Code::Ok);
            let Value::Bytes(candidate)=serde_json::from_slice::<Value>(&generated.payload).unwrap() else{panic!("producer bytes");};
            assert_eq!(candidate.len(),29);
            let mut receipt=nonce.to_vec();receipt.extend(&candidate);
            let mut verify_input=receipt.clone();verify_input.extend(&committed);
            let checked=tick(Action::Exec{actor:ORGANISM_ID,program_hash:verifier_hash.clone(),input:verify_input});
            assert_eq!(checked.code,Code::Ok);
            let correct=!faulty||tag==0;
            assert_eq!(serde_json::from_slice::<Value>(&checked.payload).unwrap(),Value::Bool(correct));
            assert_eq!(receipt==expected,correct);
            // Intentional diagnostic submission even when rejected by the
            // predicate: independent buyer must also reject, with zero credit.
            let key=format!("/self/artifact-result/{}",nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let paid=tick(Action::Write{actor:ORGANISM_ID,key,bytes:receipt,expected_version:None});
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.a_credited,if correct{300}else{0});
            drop(tick);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,300-paid.a_credited);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_COMMITMENT_BOUNDARY tag={tag} faulty={faulty} accepted={correct} producer_A={} verifier_A={} buyer_credit_A={} producer_hash={ph} verifier_hash={verifier_hash} replay=true",
                generated.gas_charged,checked.gas_charged,paid.a_credited);
        }
        }
    }

    // B33c: all post-install actions are generated by the bounded controller.
    // Commitment supplies a predicate, not the row. Direct source search is
    // a matched productive control, not artificially prohibited.
    #[test]
    fn s29_committed_production_native(){
        committed_production_matrix(false,false,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_source_reuse_native(){
        committed_production_matrix(true,false,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_amortization_native(){
        committed_production_matrix(false,true,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_turnover_native(){
        committed_production_matrix(false,false,true,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_break_even_native(){
        committed_production_matrix(false,false,true,true,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_semantic_native(){
        committed_production_matrix(false,false,true,false,true,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_refresh_native(){
        committed_production_matrix(false,false,true,false,true,true,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_write_boundary_native(){
        committed_production_matrix(false,false,true,false,true,true,true,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_cas_repair_native(){
        for &repair in &[false,true]{
            committed_production_matrix(false,false,true,false,true,true,true,Some(repair),false,None,false,false,false);
        }
    }

    #[test]
    fn s29_commitment_value_boundary_native(){
        committed_production_matrix(false,false,true,false,true,false,false,None,true,None,false,false,false);
    }

    #[test]
    fn s29_plain_reuse_source_scale_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),false,false,false);
        }
    }

    #[test]
    fn s29_plain_reuse_copy_elimination_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,false,false);
        }
    }

    #[test]
    fn s29_plain_reuse_observed_size_policy_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,true,false);
        }
    }

    fn measured_observation_root(transfer:Option<u32>)->Program{
        // Narrow diagnostic: actual charged alternatives on the SAME
        // still-unpaid demand, with a cold cache already acquired.
        // No payment or epoch boundary inside the measurement windows.
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let read=|key:&[u8]|vec![i(10,literal(key))];
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:next.into(),next_args:args};
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        let mut root=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                block("entry",vec![b(0)],read(OFFER.as_bytes()),y("offer",vec![])),
                block("offer",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"bind",vec![2])),
                block("bind",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/public-compose-version"))],
                    Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"bound".into(),next_args:vec![81,85]}),
                block("bound",vec![b(81),b(85),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                    guard(12,"cold_read",vec![81,85,2])),
                block("cold_read",vec![b(81),b(85),b(84)],read(b"/public/E001/compose"),y("cold_reply",vec![81,85,84])),
                block("cold_reply",vec![b(81),b(85),b(84),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                    Terminator::Branch{condition:12,if_true:"start".into(),true_args:vec![81,85,84,2],
                        if_false:"cold_large".into(),false_args:vec![81,85,84,2]}),
                block("cold_large",vec![b(81),b(85),b(84),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"start",vec![81,85,84,2])),
                block("start",vec![b(81),b(85),b(84),b(101)],read(b"/sys/resource-status"),y("direct_read",vec![81,85,84,101])),
                block("direct_read",vec![b(81),b(85),b(84),b(101),b(2)],{
                    let mut v=balance(90);v.push(i(20,literal(b"/public/E001/compose")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"direct_candidate".into(),next_args:vec![81,85,84,101,90]}),
                block("direct_candidate",vec![b(81),b(85),b(84),b(101),u(90),b(2)],{
                    let mut v=lookup(2,83);v.push(i(20,literal(b"/sys/resource-status")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"cache_version".into(),next_args:vec![81,85,84,101,90,83]}),
                block("cache_version",vec![b(81),b(85),b(84),b(101),u(90),b(83),b(2)],{
                    let mut v=balance(91);v.push(i(20,literal(b"/sys/public-compose-version")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"cache_check".into(),next_args:vec![81,85,84,101,90,91,83]}),
                block("cache_check",vec![b(81),b(85),b(84),b(101),u(90),u(91),b(83),b(2)],
                    vec![i(10,Op::EqBytes(84,2))],guard(10,"cache_candidate",vec![81,85,101,90,91,83])),
                block("cache_candidate",vec![b(81),b(85),b(101),u(90),u(91),b(83)],{
                    let mut v=lookup(101,82);v.push(i(20,literal(b"/sys/resource-status")));v
                },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"compare".into(),next_args:vec![81,90,91,83,82]}),
                block("compare",vec![b(81),u(90),u(91),b(83),b(82),b(2)],{
                    let mut v=balance(92);v.extend([i(93,Op::Sub(90,91)),i(94,Op::Sub(91,92)),
                        i(95,Op::EqBytes(83,82))]);v
                },guard(95,"choose",vec![81,83,82,93,94])),
                block("choose",vec![b(81),b(83),b(82),u(93),u(94)],
                    vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                        i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1))],
                    Terminator::Branch{condition:14,if_true:"emit".into(),true_args:vec![81,82,93,94,15],
                        if_false:"emit".into(),false_args:vec![81,83,93,94,13]}),
                block("emit",vec![b(81),b(83),u(93),u(94),u(95)],
                    vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),
                        i(13,Op::ConstU32(u32::MAX)),i(14,Op::PackU16Le(93)),i(15,Op::PackU16Le(94)),
                        i(16,Op::PackByte(95)),i(17,Op::Concat(14,15)),i(18,Op::Concat(17,16))],
                    Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"credited".into(),next_args:vec![18]}),
                block("credited",vec![b(18),b(2)],vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"done".into(),false_args:vec![18]}),
                block("done",vec![b(18)],vec![],Terminator::Return{value:18}),
                block("failed",vec![],vec![i(10,literal(b""))],Terminator::Return{value:10})
            ]}]};
        if let Some(mode)=transfer{
            let blocks=&mut root.functions[0].blocks;
            // Keep the actual sample, report and selected policy across
            // subsequent tasks. Fixed baselines use the identical future
            // production loop but skip the experiment entirely.
            if mode==0{
                let bl=blocks.iter_mut().find(|b|b.id=="cache_check").unwrap();
                bl.terminator=guard(10,"cache_candidate",vec![81,85,101,90,91,83,84]);
                let bl=blocks.iter_mut().find(|b|b.id=="cache_candidate").unwrap();
                bl.params.push(b(84));
                if let Terminator::Yield{next_args,..}=&mut bl.terminator{next_args.extend([84,101]);}
                let bl=blocks.iter_mut().find(|b|b.id=="compare").unwrap();
                bl.params.splice(bl.params.len()-1..bl.params.len()-1,[b(84),b(101)]);
                bl.terminator=guard(95,"choose",vec![81,83,82,93,94,84,101]);
                let bl=blocks.iter_mut().find(|b|b.id=="choose").unwrap();
                bl.params.extend([b(84),b(101)]);
                if let Terminator::Branch{true_args,false_args,..}=&mut bl.terminator{
                    true_args.extend([84,101]);false_args.extend([84,101]);
                }
                let bl=blocks.iter_mut().find(|b|b.id=="emit").unwrap();
                bl.params.extend([b(84),b(101)]);
                if let Terminator::Yield{next_args,..}=&mut bl.terminator{next_args.extend([84,101,95]);}
                let bl=blocks.iter_mut().find(|b|b.id=="credited").unwrap();
                bl.params.splice(1..1,[b(84),b(101),u(95)]);
                bl.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                    if_false:"sample_done".into(),false_args:vec![18,84,101,95]};
                blocks.push(block("sample_done",vec![b(18),b(84),b(101),u(95)],vec![i(90,Op::ConstU32(1))],
                    jump("future_header",vec![18,84,101,95,90])));
            }else{
                // No sampling blocks installed or executed in the fixed arms.
                blocks.retain(|b|matches!(b.id.as_str(),"entry"|"done"|"failed"));
                let entry=blocks.iter_mut().find(|b|b.id=="entry").unwrap();
                entry.instructions=vec![i(18,literal(b"")),i(90,Op::ConstU32(0)),i(95,Op::ConstU32(u32::from(mode==2)))];
                if mode==1{
                    entry.instructions.extend([i(84,literal(b"")),i(101,literal(b""))]);
                    entry.terminator=jump("future_header",vec![18,84,101,95,90]);
                }else{
                    entry.instructions.push(i(10,literal(b"/sys/public-compose-version")));
                    entry.terminator=y("fixed_bound",vec![18,95,90]);
                    blocks.extend([
                        block("fixed_bound",vec![b(18),u(95),u(90),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                            guard(12,"fixed_source",vec![18,95,90,2])),
                        block("fixed_source",vec![b(18),u(95),u(90),b(84)],read(b"/public/E001/compose"),
                            y("fixed_cached",vec![18,95,90,84])),
                        block("fixed_cached",vec![b(18),u(95),u(90),b(84),b(2)],vec![],
                            jump("future_header",vec![18,84,2,95,90]))
                    ]);
                }
            }
            let state=||vec![b(18),b(84),b(101),u(95),u(90)];
            let args=||vec![18,84,101,95,90];
            let mut offer_params=state();offer_params.push(b(2));
            let mut lookup_params=state();lookup_params.extend([b(81),b(85)]);
            let mut feedback=lookup_params.clone();feedback.push(b(2));
            let mut result_params=state();result_params.extend([b(81),b(83)]);
            let mut paid_params=state();paid_params.push(b(2));
            // The source and version feedback are actual world observations.
            // This initial transfer test is deliberately one fixed version:
            // a changed version fails closed instead of silently using stale data.
            blocks.extend([
                block("future_header",state(),vec![],
                    Terminator::RepeatBounded{limit:if mode==0{11}else{12},body:"future_offer".into(),body_args:args(),
                        done:"done".into(),done_args:vec![18]}),
                block("future_offer",state(),read(OFFER.as_bytes()),y("future_offer_reply",args())),
                block("future_offer_reply",offer_params.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"future_bind",vec![18,84,101,95,90,2])),
                block("future_bind",offer_params,vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(13,Op::ConstU32(1)),i(14,Op::EqU32(95,13))],
                    Terminator::Branch{condition:14,if_true:"future_version".into(),true_args:vec![18,84,101,95,90,81,85],
                        if_false:"future_source".into(),false_args:vec![18,84,101,95,90,81,85]}),
                block("future_version",lookup_params.clone(),read(b"/sys/public-compose-version"),y("future_version_reply",vec![18,84,101,95,90,81,85])),
                block("future_version_reply",feedback.clone(),vec![i(10,Op::EqBytes(84,2))],
                    guard(10,"future_lookup",vec![18,84,101,95,90,81,85,101])),
                block("future_source",lookup_params,read(b"/public/E001/compose"),y("future_lookup",vec![18,84,101,95,90,81,85])),
                block("future_lookup",feedback.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                    Terminator::Branch{condition:12,if_true:"future_produce".into(),true_args:vec![18,84,101,95,90,81,85,2],
                        if_false:"future_large".into(),false_args:vec![18,84,101,95,90,81,85,2]}),
                block("future_large",feedback.clone(),vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"future_produce",vec![18,84,101,95,90,81,85,2])),
                // Rename the sample lookup's local registers so that 18
                // (the measured report) survives in this continuation.
                block("future_produce",feedback,{
                    let mut v=lookup(2,83);
                    for inst in &mut v{
                        if inst.id==18{inst.id=118;}
                        if inst.id==19{inst.op=Op::Slice(2,17,118);}
                    }
                    v
                },jump("future_emit",vec![18,84,101,95,90,81,83])),
                block("future_emit",result_params,vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),
                    i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],
                    Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"future_paid".into(),next_args:args()}),
                block("future_paid",paid_params,vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),i(14,Op::ConstU32(1)),i(91,Op::Add(90,14))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"future_header".into(),
                        false_args:vec![18,84,101,95,91]})
            ]);
            // Prune provably unreachable strategy blocks from fixed roots
            // (their future_bind chooses the single configured path).
            if mode!=0{
                let bind=blocks.iter_mut().find(|b|b.id=="future_bind").unwrap();
                bind.instructions.truncate(5); // nonce/tag decoding only
                bind.terminator=jump(if mode==1{"future_source"}else{"future_version"},vec![18,84,101,95,90,81,85]);
                blocks.retain(|b|if mode==1{!matches!(b.id.as_str(),"future_version"|"future_version_reply")}else{b.id!="future_source"});
            }
        }
        root
    }

    #[test]
    fn s29_measured_observation_choice_native(){
        let root=measured_observation_root(None);
        let hash=root.content_hash().expect("measurement graph");
        for &rows in &[16usize,64]{
        for &tag in &[7u8,11]{
            let bytes=(0..rows as u8).map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).flatten().collect::<Vec<u8>>();
            let demand=TableDemand{nonce:[tag;16],tag,version:7,price:1000};
            let mut receipt=demand.nonce.to_vec();receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..]);
            let key=format!("/self/artifact-result/{}",demand.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],vec![demand],1000,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            // Entire trial before startup expiry; no settlement between samples.
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut statuses=vec![];let mut reads=0usize;let mut versions=0usize;let mut writes=0usize;
            while w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-install-fees+credit);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(credit,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,w.state.nodes[&NodeId::A].gas_available);
                        statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);reads+=1;},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());versions+=1;},
                    Some(Action::Write{key:k,bytes,expected_version,..})=>{
                        assert_eq!(k,&key);assert_eq!(bytes,&receipt);assert_eq!(*expected_version,None);
                        assert_eq!(r.a_credited,1000);writes+=1;
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),3);assert_eq!((reads,versions,writes,credit),(2,2,1,1000));
            let direct=statuses[0].0-statuses[1].0;let cached=statuses[1].0-statuses[2].0;
            assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cached,statuses[2].1-statuses[1].1);
            assert!(direct<65536&&cached<65536);
            let choice=u8::from(cached<=direct);
            let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cached as u16).to_le_bytes());report.push(choice);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(1000));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_MEASURED_CHOICE rows={rows} tag={tag} direct_A={direct} cache_A={cached} choice={choice} install_A={install} total_runtime_A={fees} credit_A={credit} root_hash={hash} replay=true");
        }
        }
    }

    #[test]
    fn s29_measured_cache_payback_native(){
        // Preserve B34f's actual matched-path evaluation. Add an observed
        // pre-acquisition balance and compute the break-even count inside
        // the VM; there is no input about the future workload.
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let branch=|condition,yes:&str,ya,no:&str,na|Terminator::Branch{condition,if_true:yes.into(),true_args:ya,if_false:no.into(),false_args:na};
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let mut root=measured_observation_root(None);
        let blocks=&mut root.functions[0].blocks;
        let bind=blocks.iter_mut().find(|b|b.id=="bind").unwrap();
        bind.instructions.last_mut().unwrap().op=literal(b"/sys/resource-status");
        bind.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"acquisition_start".into(),next_args:vec![81,85]};
        blocks.push(block("acquisition_start",vec![b(81),b(85),b(2)],{
            let mut v=balance(89);v.push(i(20,literal(b"/sys/public-compose-version")));v
        },Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:"bound".into(),next_args:vec![89,81,85]}));
        // A single carried scalar, not an injected cost or a future hint.
        for bl in blocks.iter_mut().filter(|b|matches!(b.id.as_str(),"bound"|"cold_read"|"cold_reply"|"cold_large"|"start"|"direct_read"|"direct_candidate"|"cache_version"|"cache_check"|"cache_candidate"|"compare")){
            bl.params.insert(0,u(89));
            let forward=|target:&str,args:&mut Vec<u32>|if target!="failed"&&target!="choose"{args.insert(0,89);};
            match &mut bl.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                _=>panic!("unexpected sample block")
            }
        }
        let compare=blocks.iter_mut().find(|b|b.id=="compare").unwrap();
        compare.instructions.push(i(96,Op::Sub(89,90)));
        compare.terminator=branch(95,"payback",vec![81,83,82,96,93,94],"failed",vec![]);
        // Strict amortization: C + n*H < n*D. D <= H has no finite
        // threshold. U32 subtraction sign test is valid in this finite
        // 12000A envelope. Zero is the no-payback sentinel.
        blocks.extend([
            block("payback",vec![b(81),b(83),b(82),u(96),u(93),u(94)],
                vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                    i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                branch(14,"payback_positive",vec![81,83,82,96,93,94,10],"payback_none",vec![81,83,96,93,94])),
            block("payback_positive",vec![b(81),b(83),b(82),u(96),u(93),u(94),u(97)],
                vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(97,10))],
                branch(11,"payback_none",vec![81,83,96,93,94],"payback_count",vec![81,82,96,93,94,97])),
            block("payback_count",vec![b(81),b(83),u(96),u(93),u(94),u(97)],
                vec![i(10,Op::Div(96,97)),i(11,Op::ConstU32(1)),i(98,Op::Add(10,11))],
                jump("payback_emit",vec![81,83,96,93,94,98])),
            block("payback_none",vec![b(81),b(83),u(96),u(93),u(94)],vec![i(98,Op::ConstU32(0))],
                jump("payback_emit",vec![81,83,96,93,94,98])),
            block("payback_emit",vec![b(81),b(83),u(96),u(93),u(94),u(98)],
                vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),
                    i(13,Op::ConstU32(u32::MAX)),i(14,Op::PackU16Le(96)),i(15,Op::PackU16Le(93)),
                    i(16,Op::PackU16Le(94)),i(17,Op::PackU16Le(98)),i(18,Op::Concat4(14,15,16,17))],
                Terminator::Yield{call:WorldCall::Write,args:vec![12,83,13],next:"credited".into(),next_args:vec![18]})
        ]);
        blocks.retain(|b|b.id!="choose"&&b.id!="emit");
        let hash=root.content_hash().expect("payback graph");
        for &rows in &[16usize,64]{
        for &tag in &[7u8,11]{
            let bytes=(0..rows as u8).flat_map(|j|{
                let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
            }).collect::<Vec<u8>>();
            let demand=TableDemand{nonce:[tag;16],tag,version:7,price:1000};
            let mut receipt=demand.nonce.to_vec();receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..]);
            let key=format!("/self/artifact-result/{}",demand.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],vec![demand],1000,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut statuses=vec![];let mut reads=0usize;let mut versions=0usize;let mut writes=0usize;
            while w.state.step<128{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-install-fees+credit);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(credit,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,w.state.nodes[&NodeId::A].gas_available);
                        statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);reads+=1;},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());versions+=1;},
                    Some(Action::Write{key:k,bytes,expected_version,..})=>{
                        assert_eq!(k,&key);assert_eq!(bytes,&receipt);assert_eq!(*expected_version,None);
                        assert_eq!(r.a_credited,1000);writes+=1;
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),4);assert_eq!((reads,versions,writes,credit),(2,2,1,1000));
            let costs=(0..3).map(|j|{
                let delta=statuses[j].0-statuses[j+1].0;
                assert_eq!(delta,statuses[j+1].1-statuses[j].1);delta
            }).collect::<Vec<_>>();
            let (cold,direct,hit)=(costs[0],costs[1],costs[2]);
            let count=if direct>hit{cold/(direct-hit)+1}else{0};
            if count>0{
                assert!(cold+count*hit<count*direct);
                assert!(cold+(count-1)*hit>=(count-1)*direct);
            }
            let mut report=vec![];for x in [cold,direct,hit,count]{assert!(x<65536);report.extend((x as u16).to_le_bytes());}
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(1000));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_CACHE_PAYBACK rows={rows} tag={tag} cold_A={cold} direct_A={direct} hit_A={hit} strict_count={count} install_A={install} runtime_A={fees} credit_A={credit} root_hash={hash} replay=true");
        }
        }
    }

    #[test]
    fn s29_measured_choice_transfer_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;3]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;3];
        for mode in 0..=2u32{
            let root=measured_observation_root(Some(mode));
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert_eq!(mode,0);assert_eq!(paid,0);assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_MEASURED_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        // Matched prefixes are observed immediately after the nth real paid
        // write in the SAME 12-offer tape; exclude later exit overhead here.
        // Terminal totals below include it. No future count is given to VM.
        let matched=prefixes.iter().map(Vec::len).min().unwrap();
        let model_count=if rows==16{10usize}else{3usize}; // prior B34h evidence, observer only
        let mut first_cache_win=None;let mut first_sample_win=None;
        for n in 1..=matched{
            let [sample,direct,cache]=std::array::from_fn(|m|prefixes[m][n-1]);
            if cache<direct && first_cache_win.is_none(){first_cache_win=Some(n);}
            if sample<direct.min(cache) && first_sample_win.is_none(){first_sample_win=Some(n);}
            println!("S29_PAYBACK_PREFIX rows={rows} paid={n} measured_full_A={sample} direct_full_A={direct} cached_full_A={cache} cache_delta_A={} sample_delta_vs_best_A={}",direct as i64-cache as i64,direct.min(cache) as i64-sample as i64);
        }
        println!("S29_PAYBACK_PREFIX_SUMMARY rows={rows} matched={matched} prior_marginal_count={model_count} first_fixed_cache_win={first_cache_win:?} first_measured_win={first_sample_win:?} terminal_full_A={terminals:?}");
        }
    }


    // B34j: sample two actual paying jobs, never execute a discarded
    // competing candidate on either job. Bind the source before the first
    // productive read and carry that same read into the second job.
    fn productive_observation_root()->Program{
        let mut root=measured_observation_root(Some(0));
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:next.into(),next_args:args};
        let read=|key:&[u8]|vec![i(20,literal(key))];
        let balance=|reg|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
            i(13,Op::Slice(2,11,12)),i(14,literal(b"a_available")),i(reg,Op::JsonFieldU32(13,14))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        blocks.retain(|bl|matches!(bl.id.as_str(),"entry"|"offer"|"bind"|"bound"|"choose"|"emit"|"credited"|"sample_done"|"done"|"failed")||bl.id.starts_with("future_"));
        blocks.iter_mut().find(|bl|bl.id=="bound").unwrap().terminator=guard(12,"productive_start",vec![81,85,2]);
        blocks.iter_mut().find(|bl|bl.id=="sample_done").unwrap().instructions[0].op=Op::ConstU32(2);
        if let Terminator::RepeatBounded{limit,..}=&mut blocks.iter_mut().find(|bl|bl.id=="future_header").unwrap().terminator{*limit=10;}else{panic!("loop");}
        blocks.extend([
            block("productive_start",vec![b(81),b(85),b(84)],read(b"/sys/resource-status"),y("productive_direct",vec![81,85,84])),
            block("productive_direct",vec![b(81),b(85),b(84),b(2)],{
                let mut v=balance(90);v.extend(read(b"/public/E001/compose"));v
            },y("productive_source",vec![81,85,84,90])),
            block("productive_source",vec![b(81),b(85),b(84),u(90),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))],
                Terminator::Branch{condition:12,if_true:"productive_lookup".into(),true_args:vec![81,85,84,90,2],
                    if_false:"productive_large".into(),false_args:vec![81,85,84,90,2]}),
            block("productive_large",vec![b(81),b(85),b(84),u(90),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                guard(12,"productive_lookup",vec![81,85,84,90,2])),
            block("productive_lookup",vec![b(81),b(85),b(84),u(90),b(101)],{
                let mut v=lookup(101,83);v.extend(read(b"/sys/resource-status"));v
            },y("productive_direct_end",vec![81,84,101,90,83])),
            block("productive_direct_end",vec![b(81),b(84),b(101),u(90),b(83),b(2)],{
                let mut v=balance(91);v.extend([i(93,Op::Sub(90,91)),i(20,Op::HexEncode(81)),i(21,literal(b"/self/artifact-result/")),
                    i(22,Op::Concat(21,20)),i(23,Op::ConstU32(u32::MAX))]);v
            },Terminator::Yield{call:WorldCall::Write,args:vec![22,83,23],next:"productive_paid".into(),next_args:vec![84,101,93]}),
            block("productive_paid",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"productive_offer".into(),false_args:vec![84,101,93]}),
            block("productive_offer",vec![b(84),b(101),u(93)],read(OFFER.as_bytes()),y("productive_offer_reply",vec![84,101,93])),
            block("productive_offer_reply",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                guard(12,"productive_bind",vec![84,101,93,2])),
            block("productive_bind",vec![b(84),b(101),u(93),b(2)],
                vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/resource-status"))],
                y("productive_hit_start",vec![84,101,93,81,85])),
            block("productive_hit_start",vec![b(84),b(101),u(93),b(81),b(85),b(2)],{
                let mut v=balance(90);v.extend(read(b"/sys/public-compose-version"));v
            },y("productive_hit_check",vec![84,101,93,81,85,90])),
            block("productive_hit_check",vec![b(84),b(101),u(93),b(81),b(85),u(90),b(2)],
                vec![i(10,Op::EqBytes(84,2))],guard(10,"productive_hit",vec![84,101,93,81,85,90])),
            block("productive_hit",vec![b(84),b(101),u(93),b(81),b(85),u(90)],{
                let mut v=lookup(101,82);v.extend(read(b"/sys/resource-status"));v
            },y("productive_hit_end",vec![84,101,93,81,90,82])),
            block("productive_hit_end",vec![b(84),b(101),u(93),b(81),u(90),b(82),b(2)],{
                let mut v=balance(91);v.extend([i(94,Op::Sub(90,91))]);v
            },Terminator::Jump{target:"choose".into(),args:vec![81,82,82,93,94,84,101]})
        ]);
        root.validate().expect("typed productive measurement");root
    }


    #[test]
    fn s29_productive_observation_native(){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;4]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;4];
        for mode in 0..=3u32{
            let root=if mode==3{productive_observation_root()}else{measured_observation_root(Some(mode))};
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert!(mode==0||mode==3);assert_eq!(paid,if mode==3{statuses.len()/2}else{0});assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else if mode==3{4}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==3{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[2].0-statuses[3].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[3].1-statuses[2].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_PRODUCTIVE_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        let matched=prefixes.iter().map(Vec::len).min().unwrap();
        for n in 1..=matched{
            let [sample,direct,cache,productive]=std::array::from_fn(|m|prefixes[m][n-1]);
            println!("S29_PRODUCTIVE_PREFIX rows={rows} paid={n} sample_A={sample} direct_A={direct} cache_A={cache} productive_A={productive} delta_vs_sample_A={} delta_vs_best_fixed_A={}",sample as i64-productive as i64,direct.min(cache) as i64-productive as i64);
        }
        println!("S29_PRODUCTIVE_SUMMARY rows={rows} matched={matched} terminal_full_A={terminals:?}");
        }
    }


    // B34k: use existing full action feedback, not a new meter or oracle.
    // Compare the two actual read+write slices; their VM fees include the
    // different JSON decoding/production paths and local pre-read work.
    fn receipt_observation_root()->Program{
        let mut root=productive_observation_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let y=|next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![20],next:next.into(),next_args:args};
        let read=|next:&str,args|Terminator::Yield{call:WorldCall::Read,args:vec![20],next:next.into(),next_args:args};
        let fee=|out|vec![i(30,literal(b"gas_charged")),i(31,Op::JsonFieldU32(2,30)),
            i(32,literal(b"vm_gas_charged")),i(33,Op::JsonFieldU32(2,32)),i(out,Op::Add(31,33))];
        let ok=||vec![i(34,literal(b"code")),i(35,Op::JsonFieldString(2,34)),i(36,literal(b"Ok")),i(37,Op::EqBytes(35,36))];
        let payload=||vec![i(40,literal(b"payload")),i(41,Op::JsonFieldBytes(2,40)),i(42,literal(&[0])),i(43,Op::Concat(42,41))];
        let lookup=|source,out|vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(85,10)),i(12,Op::ConstU32(1)),
            i(13,Op::ConstU32(32)),i(21,Op::Len(source)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13)),
            i(15,Op::FindByteStrided(source,12,13,14,11)),i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),
            i(18,Op::ConstU32(29)),i(19,Op::Slice(source,17,18)),i(out,Op::Concat(81,19))];
        let emit=||vec![i(50,Op::HexEncode(81)),i(51,literal(b"/self/artifact-result/")),i(52,Op::Concat(51,50)),i(53,Op::ConstU32(u32::MAX))];
        let credited=||vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))];
        blocks.retain(|bl|matches!(bl.id.as_str(),"entry"|"offer"|"bind"|"bound"|"done"|"failed"|"sample_done"|"productive_offer"|"productive_offer_reply")||bl.id.starts_with("future_"));
        blocks.iter_mut().find(|bl|bl.id=="bound").unwrap().terminator=guard(12,"receipt_direct",vec![81,85,2]);
        blocks.iter_mut().find(|bl|bl.id=="productive_offer_reply").unwrap().terminator=guard(12,"receipt_bind",vec![84,101,93,2]);
        blocks.extend([
            block("receipt_direct",vec![b(81),b(85),b(84)],vec![i(20,literal(b"/public/E001/compose"))],read("receipt_source",vec![81,85,84])),
            block("receipt_source",vec![b(81),b(85),b(84),b(2)],{
                let mut v=ok();v.extend(fee(90));v.extend(payload());v
            },guard(37,"receipt_produce",vec![81,85,84,90,43])),
            block("receipt_produce",vec![b(81),b(85),b(84),u(90),b(101)],{
                let mut v=lookup(101,83);v.extend(emit());v
            },Terminator::Yield{call:WorldCall::Write,args:vec![52,83,53],next:"receipt_direct_paid".into(),next_args:vec![84,101,90]}),
            block("receipt_direct_paid",vec![b(84),b(101),u(90),b(2)],{
                let mut v=credited();v.extend(fee(91));v.push(i(93,Op::Add(90,91)));v
            },Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"productive_offer".into(),false_args:vec![84,101,93]}),
            block("receipt_bind",vec![b(84),b(101),u(93),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                i(12,Op::ConstU32(17)),i(85,Op::Slice(2,12,10)),i(20,literal(b"/sys/public-compose-version"))],
                read("receipt_version",vec![84,101,93,81,85])),
            block("receipt_version",vec![b(84),b(101),u(93),b(81),b(85),b(2)],{
                let mut v=ok();v.extend(fee(90));v.extend(payload());v
            },guard(37,"receipt_check",vec![84,101,93,81,85,90,43])),
            block("receipt_check",vec![b(84),b(101),u(93),b(81),b(85),u(90),b(43)],
                vec![i(10,Op::EqBytes(84,43))],guard(10,"receipt_hit",vec![84,101,93,81,85,90])),
            block("receipt_hit",vec![b(84),b(101),u(93),b(81),b(85),u(90)],{
                let mut v=lookup(101,82);v.extend(emit());v
            },Terminator::Yield{call:WorldCall::Write,args:vec![52,82,53],next:"receipt_hit_paid".into(),next_args:vec![84,101,93,90]}),
            block("receipt_hit_paid",vec![b(84),b(101),u(93),u(90),b(2)],{
                let mut v=credited();v.extend(fee(91));v.push(i(94,Op::Add(90,91)));v
            },Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"receipt_choose".into(),false_args:vec![84,101,93,94]}),
            block("receipt_choose",vec![b(84),b(101),u(93),u(94)],vec![i(10,Op::Sub(93,94)),i(11,Op::ConstU32(0x80000000)),i(12,Op::And(10,11)),
                i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13)),i(15,Op::ConstU32(1))],
                Terminator::Branch{condition:14,if_true:"receipt_report".into(),true_args:vec![84,101,93,94,15],
                    if_false:"receipt_report".into(),false_args:vec![84,101,93,94,13]}),
            block("receipt_report",vec![b(84),b(101),u(93),u(94),u(95)],vec![i(14,Op::PackU16Le(93)),i(15,Op::PackU16Le(94)),i(16,Op::PackByte(95)),
                i(17,Op::Concat(14,15)),i(18,Op::Concat(17,16))],jump("sample_done",vec![18,84,101,95]))
        ]);
        root.validate().expect("typed receipt observation");root
    }



    // B34m: identical productive receipt policy, but use the opt-in
    // metered read format for the two actual sample reads. Write feedback
    // stays JSON. Preserve the legacy binary cache representation.
    fn metered_observation_root()->Program{
        let mut root=receipt_observation_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        for id in ["receipt_direct","receipt_bind"]{
            let bl=blocks.iter_mut().find(|b|b.id==id).unwrap();
            if let Terminator::Yield{call,..}=&mut bl.terminator{
                assert_eq!(*call,WorldCall::Read);*call=WorldCall::ReadMetered;
            }else{panic!("expected sample read");}
        }
        for id in ["receipt_source","receipt_version"]{
            let bl=blocks.iter_mut().find(|b|b.id==id).unwrap();
            // Header: status at 0, world u64 at 1, VM u64 at 9.
            // This bounded experiment only accepts u16-sized fees.
            // Reject nonzero upper 6 bytes instead of truncating u64.
            bl.instructions=vec![
                i(30,Op::ConstU32(0)),i(31,Op::ByteAt(2,30)),i(32,Op::EqU32(31,30)),
                i(33,Op::ConstU32(3)),i(34,Op::ConstU32(6)),i(35,Op::Slice(2,33,34)),
             ];
            // Booleans are not U32. Check each via a separate branch,
            // carrying the original bytes until all checks succeed.
            let original=bl.terminator.clone();
            let (next,args)=match original{Terminator::Branch{if_true,true_args,..}=>(if_true,true_args),_=>panic!("sample guard")};
            let carry=bl.params.iter().map(|p|p.id).collect::<Vec<_>>();
            let params=bl.params.clone();
            let upper=format!("{id}_upper");let decode=format!("{id}_decode");
            // Check status and both upper portions in one EqBytes:
            // the concatenated high-byte regions must be all zero.
            bl.instructions.extend([i(36,Op::ConstU32(11)),i(38,Op::Slice(2,36,34)),
                i(39,Op::Concat(35,38)),i(40,literal(&[0;12])),i(41,Op::EqBytes(39,40))]);
            bl.terminator=Terminator::Branch{condition:32,if_true:upper.clone(),true_args:{let mut c=carry.clone();c.push(41);c},if_false:"failed".into(),false_args:vec![]};
            let mut upper_params=params.clone();upper_params.push(Param{id:41,ty:Type::Bool});
            let upper_block=Block{id:upper,params:upper_params,instructions:vec![],
                terminator:Terminator::Branch{condition:41,if_true:decode.clone(),true_args:carry,if_false:"failed".into(),false_args:vec![]}};
            let decode_block=Block{id:decode,params,instructions:vec![
                i(30,Op::ConstU32(1)),i(31,Op::ConstU32(2)),i(32,Op::ConstU32(9)),i(33,Op::ConstU32(10)),
                i(35,Op::ByteAt(2,30)),i(36,Op::ByteAt(2,31)),
                i(37,Op::ByteAt(2,32)),i(38,Op::ByteAt(2,33)),
                // Sum the high bytes and multiply by 256 using eight doublings.
                i(44,Op::Add(36,38)),i(45,Op::Add(44,44)),i(46,Op::Add(45,45)),
                i(47,Op::Add(46,46)),i(48,Op::Add(47,47)),i(49,Op::Add(48,48)),
                i(54,Op::Add(49,49)),i(55,Op::Add(54,54)),i(56,Op::Add(55,55)),
                i(57,Op::Add(35,37)),i(90,Op::Add(57,56)),
                i(58,Op::Len(2)),i(59,Op::ConstU32(17)),i(60,Op::Sub(58,59)),
                i(61,Op::Slice(2,59,60)),i(62,literal(&[0])),i(43,Op::Concat(62,61)),
            ],terminator:Terminator::Jump{target:next,args}};
            blocks.extend([upper_block,decode_block]);
        }
        root.validate().expect("typed metered observation");root
    }

    #[test]
    fn s29_receipt_observation_native(){receipt_observation_matrix(false);}

    #[test]
    fn s29_metered_observation_native(){receipt_observation_matrix(true);}

    fn receipt_observation_matrix(metered:bool){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;6]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;6];
        for mode in 0..=if metered{5u32}else{4u32}{
            let root=if mode==5{metered_observation_root()}else if mode>=4{receipt_observation_root()}else if mode==3{productive_observation_root()}else{measured_observation_root(Some(mode))};
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;let mut receipt_fees=[0u64;2];
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                // Only the two actual JSON read+write action slices.
                if mode>=4 && paid<2 && matches!(&w.audit.last().unwrap().action,
                    Some(Action::Read{key,..}) if (paid==0&&key=="/public/E001/compose")||(paid==1&&key=="/sys/public-compose-version")){
                    receipt_fees[paid]+=fee;
                }
                if mode>=4 && paid<2 && matches!(&w.audit.last().unwrap().action,Some(Action::Write{..})){receipt_fees[paid]+=fee;}
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert!(mode==0||mode==3);assert_eq!(paid,if mode==3{statuses.len()/2}else{0});assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else if mode==3{4}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==3{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[2].0-statuses[3].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[3].1-statuses[2].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode>=4 && paid>=2{
                let [direct,cache]=receipt_fees;
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==4{
                assert!(gas_stop); // incomplete observations cannot establish a policy
                println!("S29_RECEIPT_INCOMPLETE rows={rows} paid={paid} partial_receipt_fees={receipt_fees:?}");
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RECEIPT_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        let matched=prefixes[..if metered{6}else{5}].iter().map(Vec::len).min().unwrap();
        for n in 1..=matched{
            let [sample,direct,cache,productive,receipt]=std::array::from_fn(|m|prefixes[m][n-1]);
            println!("S29_RECEIPT_PREFIX rows={rows} paid={n} sample_A={sample} direct_A={direct} cache_A={cache} productive_A={productive} receipt_A={receipt} delta_vs_productive_A={} delta_vs_best_fixed_A={}",productive as i64-receipt as i64,direct.min(cache) as i64-receipt as i64);
        }
        if metered{
            // JSON may truncate at zero; do not hide the complete compact
            // comparison with the four productive baselines.
            let matched=[0usize,1,2,3,5].iter().map(|&m|prefixes[m].len()).min().unwrap();
            for n in 1..=matched{
                let compact=prefixes[5][n-1];let direct=prefixes[1][n-1];let cache=prefixes[2][n-1];
                println!("S29_METERED_PREFIX rows={rows} paid={n} compact_A={compact} direct_A={direct} cache_A={cache} delta_vs_productive_A={} delta_vs_best_fixed_A={}",prefixes[3][n-1] as i64-compact as i64,direct.min(cache) as i64-compact as i64);
            }
            println!("S29_METERED_SUMMARY rows={rows} matched={matched} terminal_full_A={terminals:?}");
        }else{
            println!("S29_RECEIPT_SUMMARY rows={rows} matched={matched} terminal_full_A={:?}",&terminals[..5]);
        }
        }
    }

    #[test]
    fn s29_plain_reuse_mixed_size_policy_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,true,true);
        }
    }

    fn committed_production_matrix(cache_matrix:bool,amortization:bool,turnover:bool,boundary:bool,semantic:bool,refresh:bool,write_boundary:bool,repair_contract:Option<bool>,verification:bool,scale_rows:Option<usize>,copy_elimination:bool,size_policy:bool,mixed_size:bool){
        let rows=scale_rows.unwrap_or(16);
        let source_len=(rows*32) as u32;
        let i=|id,op|Instruction{id,op};
        let p=|id,ty|Param{id,ty};
        let u=|id|p(id,Type::U32);let b=|id|p(id,Type::Bytes);
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let yield_to=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let program=|returns,blocks|Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns,blocks}]};
        let lookup=|faulty|vec![i(1,Op::ConstU32(0)),i(2,Op::ByteAt(0,1)),i(3,Op::ConstU32(1)),
            i(4,Op::ConstU32(32)),i(5,Op::ConstU32(if mixed_size{16}else{rows} as u32)),
            i(6,if faulty{Op::ConstU32(1)}else{Op::FindByteStrided(0,3,4,5,2)}),
            i(7,Op::ConstU32(3)),i(8,Op::Add(6,7)),i(9,Op::ConstU32(29)),i(10,Op::Slice(0,8,9))];
        let make_source=|generation:u8,size:usize|TableSource{version:7+u64::from(generation),bytes:(0..size as u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,generation,tag,91])[..29]);row
        }).collect()};
        let base_sources=vec![make_source(0,rows),make_source(1,rows)];
        // Nested deterministic prefixes per generation. The six-offer
        // fixture is exactly B33c/d; longer tapes extend each generation.
        let tags=[[0u8,7,3,11,5,15,2,8,6,10,12,4],
                  [9u8,0,14,1,12,6,8,4,10,5,3,15]];
        for &changed in if scale_rows.is_some(){&[true][..]}else if semantic{&[false,true][..]}else{&[false][..]}{
        for &per_version in if scale_rows.is_some(){&[4usize,12][..]}else if semantic{&[4usize][..]}else if boundary{&[1usize,2,3][..]}else if turnover{&[4usize,6,12][..]}else if amortization{&[3usize,6,12][..]}else{&[3usize][..]}{
        // Fixed total workload for turnover: only generation boundaries
        // vary. Same payload per slot across schedules; version labels
        // change independently, so no buyer price or output shift.
        let work=if boundary{6*per_version}else if turnover{24}else{2*per_version};
        let sources=if turnover{(0..work/per_version).map(|g|{
            let size=if mixed_size&&g%2==1{80-rows}else{rows};
            let mut src=make_source(if changed{g as u8}else{0},size);src.version=7+g as u64;src
        }).collect::<Vec<_>>()}else{base_sources.clone()};
        let demands=(0..work).map(|j|TableDemand{
            nonce:[(j+1) as u8;16],tag:if turnover{tags[j/12][j%12]}else{tags[j/per_version][j%per_version]},
            version:7+(j/per_version) as u64,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let n=demands.len();let endowment=demands.iter().map(|d|d.price).sum::<u64>();
        for &mode in if size_policy{&[13u32,14,15][..]}else if copy_elimination{&[10u32,11,13,14][..]}else if scale_rows.is_some(){&[5u32,10,11][..]}else if verification{&[0u32,5,6,10,11,12][..]}else if repair_contract.is_some(){&[5u32,7,9][..]}else if write_boundary{&[0u32,5,7,8][..]}else if refresh{&[0u32,5,6,7][..]}else if semantic{&[0u32,4,5,6][..]}else if turnover||amortization{&[0u32,4,5][..]}else if cache_matrix{&[4u32,5][..]}else{&[0u32,1,2,3][..]}{
            let unverified=mode>=10;
            let adaptive=mode==15;
            let raw_lookup=mode==13||mode==14||adaptive;
            let cache_matrix=mode>=4&&mode!=10&&mode!=13;
            let reuse=mode==5||mode==6||mode==7||mode==8||mode==9||mode==11||mode==12||mode==14||adaptive;
            let stale=mode==6||mode==7||mode==8||mode==9||mode==12;
            let recover=mode==7||mode==8||mode==9;
            let late=mode==8||mode==9;
            let cas=mode==9;
            let faulty=mode==2||mode==3;
            let producer=program(Type::Bytes,vec![block("entry",vec![b(0)],lookup(faulty),Terminator::Return{value:10})]);
            let ph=producer.content_hash().unwrap();
            let ctx=||vec![u(90),b(81),b(82),b(0)];
            let mut direct_ops=lookup(false);
            direct_ops.push(i(83,Op::Concat(81,10)));
            let mut blocks=vec![
                block("entry",vec![b(0)],vec![i(90,Op::ConstU32(0))],jump("header",vec![90])),
                block("header",vec![u(90)],vec![],Terminator::RepeatBounded{limit:n as u32,body:"offer".into(),body_args:vec![90],
                    done:"done".into(),done_args:vec![90]}),
                block("offer",vec![u(90)],vec![i(10,literal(OFFER.as_bytes()))],
                    yield_to(WorldCall::ReadBinary,vec![10],"offer_reply",vec![90])),
                block("offer_reply",vec![u(90),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                    guard(12,"commit",vec![90,2])),
                block("commit",vec![u(90),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(83,Op::Slice(2,12,10)),i(13,literal(b"/sys/table-commitment"))],
                    yield_to(WorldCall::ReadBinary,vec![13],"commit_reply",vec![90,81,83])),
                block("commit_reply",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(65)),i(12,Op::EqU32(10,11))],
                    guard(12,"bind_nonce",vec![90,81,83,2])),
                block("bind_nonce",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),
                    i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,81))],guard(13,"bind_index",vec![90,81,83,2])),
                block("bind_index",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(25)),i(11,Op::ConstU32(8)),
                    i(12,Op::Slice(2,10,11)),i(13,Op::PackByte(90)),i(14,literal(&[0;7])),i(15,Op::Concat(13,14)),
                    i(16,Op::EqBytes(12,15))],guard(16,"version",vec![90,81,83,2])),
                block("version",vec![u(90),b(81),b(83),b(2)],vec![i(10,Op::ConstU32(17)),i(11,Op::ConstU32(8)),
                    i(84,Op::Slice(2,10,11)),i(12,Op::ConstU32(33)),i(13,Op::ConstU32(32)),i(82,Op::Slice(2,12,13)),
                    i(14,literal(b"/sys/public-compose-version"))],
                    yield_to(WorldCall::ReadBinary,vec![14],"version_reply",vec![90,81,83,82,84])),
                block("version_reply",vec![u(90),b(81),b(83),b(82),b(84),b(2)],vec![i(10,literal(&[0])),
                    i(11,Op::Concat(10,84)),i(12,Op::EqBytes(11,2))],guard(12,"source",vec![90,81,83,82])),
                block("source",vec![u(90),b(81),b(83),b(82)],vec![i(10,literal(b"/public/E001/compose"))],
                    yield_to(WorldCall::ReadBinary,vec![10],"source_reply",vec![90,81,83,82])),
                block("source_reply",vec![u(90),b(81),b(83),b(82),b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(source_len+1)),i(12,Op::EqU32(10,11))],
                    guard(12,"produce",vec![90,81,83,82,2])),
                block("produce",vec![u(90),b(81),b(83),b(82),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),
                    i(12,Op::Slice(2,10,11)),i(0,Op::Concat(83,12)),i(13,Op::ConstBool(mode==0||cache_matrix))],
                    Terminator::Branch{condition:13,if_true:"direct".into(),true_args:vec![90,81,82,0],if_false:"tool".into(),false_args:vec![90,81,82,0]}),
                block("tool",ctx(),vec![i(80,literal(ph.as_bytes()))],yield_to(WorldCall::Exec,vec![80,0],"tool_reply",vec![90,81,82,0])),
                block("tool_reply",vec![u(90),b(81),b(82),b(0),b(2)],vec![i(10,literal(b"code")),
                    i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],guard(13,"candidate",vec![90,81,82,0,2])),
                block("candidate",vec![u(90),b(81),b(82),b(0),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                    i(12,literal(b"Bytes")),i(13,Op::JsonFieldBytes(11,12)),i(83,Op::Concat(81,13)),i(14,Op::Sha256(83)),
                    i(15,Op::EqBytes(14,82))],Terminator::Branch{condition:15,if_true:"emit".into(),true_args:vec![90,81,83],
                    if_false:if mode==3{"direct".into()}else{"failed".into()},false_args:if mode==3{vec![90,81,82,0]}else{vec![]}}),
                block("direct",ctx(),direct_ops,jump("direct_check",vec![90,81,82,83])),
                block("direct_check",vec![u(90),b(81),b(82),b(83)],vec![i(10,Op::Sha256(83)),i(11,Op::EqBytes(10,82))],guard(11,"emit",vec![90,81,83])),
                block("emit",vec![u(90),b(81),b(83)],vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),
                    i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],yield_to(WorldCall::Write,vec![12,83,13],"credited",vec![90])),
                block("credited",vec![u(90),b(2)],vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                    i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12)),i(14,Op::ConstU32(1)),i(15,Op::Add(90,14))],
                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"header".into(),false_args:vec![15]}),
                block("done",vec![u(90)],vec![],Terminator::Return{value:90}),
                block("failed",vec![],vec![i(10,Op::ConstU32(0))],Terminator::Return{value:10})
            ];
            if cache_matrix{
                // Carry only observed version and source bytes. Both arms
                // have identical state shape; mode4 always re-reads.
                // Keep the live version check and commitment for EVERY job.
                for bl in &mut blocks{
                    if bl.id=="entry"{
                        bl.instructions.extend([i(100,literal(b"")),i(101,literal(b""))]);
                    }else if bl.id!="failed"{
                        bl.params.insert(0,b(101));bl.params.insert(0,b(100));
                    }
                    let forward=|target:&str,args:&mut Vec<u32>|{
                        if target!="failed"{args.splice(0..0,[100,101]);}
                    };
                    match &mut bl.terminator{
                        Terminator::Jump{target,args}=>forward(target,args),
                        Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                            forward(if_true,true_args);forward(if_false,false_args);
                        },
                        Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                        Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                            forward(body,body_args);forward(done,done_args);
                        },
                        _=>{}
                    }
                }
                let v=blocks.iter_mut().find(|bl|bl.id=="version_reply").unwrap();
                v.terminator=guard(12,"cache_check",vec![100,101,90,81,83,82,84]);
                let source=blocks.iter_mut().find(|bl|bl.id=="source").unwrap();
                source.params.push(b(84));
                if let Terminator::Yield{next_args,..}=&mut source.terminator{next_args.push(84);}
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                reply.params.insert(reply.params.len()-1,b(84));
                // Preserve binary feedback including success prefix. Cache
                // exactly what the normal length-checked path consumed.
                reply.terminator=guard(12,"produce",vec![84,2,90,81,83,82,2]);
                blocks.extend([
                    block("cache_check",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(84)],
                        if stale{vec![i(12,Op::Len(101)),i(13,Op::ConstU32(source_len+1)),i(10,Op::EqU32(12,13)),i(11,Op::ConstBool(reuse))]}else{vec![i(10,Op::EqBytes(100,84)),i(11,Op::ConstBool(reuse))]},
                        Terminator::Branch{condition:10,if_true:"cache_gate".into(),true_args:vec![100,101,90,81,83,82,84,11],
                            if_false:"source".into(),false_args:vec![100,101,90,81,83,82,84]}),
                    block("cache_gate",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(84),p(11,Type::Bool)],vec![],
                        Terminator::Branch{condition:11,if_true:if recover{"spec_prepare".into()}else{"produce".into()},
                            true_args:if recover{vec![100,101,90,81,83,82,84]}else{vec![100,101,90,81,83,82,101]},
                            if_false:"source".into(),false_args:vec![100,101,90,81,83,82,84]})
                ]);
                if recover{
                    // Try the observed cached source. A rejected commitment
                    // leads once to the ordinary fresh-read path, whose own
                    // independent candidate check still fails closed.
                    let mut spec_ops=lookup(false);
                    spec_ops.extend([i(83,Op::Concat(81,10)),i(14,Op::Sha256(83)),i(15,Op::EqBytes(14,82))]);
                    // tag is kept under register 85 to avoid the receipt ID.
                    blocks.extend([
                        block("spec_prepare",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84)],
                            vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),i(12,Op::Slice(101,10,11)),i(0,Op::Concat(85,12))],
                            jump("spec_check",vec![100,101,90,81,85,82,84,0])),
                        block("spec_check",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(0)],spec_ops,
                            Terminator::Branch{condition:15,if_true:"emit".into(),true_args:vec![100,101,90,81,83],
                                if_false:if late{"spec_emit".into()}else{"source".into()},
                                false_args:if late{vec![100,101,90,81,85,82,84,83]}else{vec![100,101,90,81,85,82,84]}})
                    ]);
                    if late{
                        // Deliberately commit despite the rejected digest.
                        // On actual successful write feedback, refresh:
                        // a_credited is omitted on zero in the JSON ABI.
                        // The observer independently checks zero payment.
                        blocks.extend([
                            block("spec_emit",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(83)],
                                vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),i(13,Op::ConstU32(u32::MAX))],
                                yield_to(WorldCall::Write,vec![12,83,13],"spec_credit",vec![100,101,90,81,85,82,84])),
                            block("spec_credit",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                                guard(13,if cas{"repair_version"}else{"source"},if cas{vec![100,101,90,81,85,82,84,2]}else{vec![100,101,90,81,85,82,84]}))
                        ]);
                        if cas{
                            let mut repair_ops=lookup(false);
                            repair_ops.extend([i(83,Op::Concat(81,10)),i(14,Op::Sha256(83)),i(15,Op::EqBytes(14,82))]);
                            blocks.extend([
                                // Verify the actual create-only success payload (version 0).
                                block("repair_version",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                    vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(&[0;8])),i(13,Op::EqBytes(11,12))],
                                    guard(13,"repair_read",vec![100,101,90,81,85,82,84])),
                                block("repair_read",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84)],
                                    vec![i(10,literal(b"/public/E001/compose"))],
                                    yield_to(WorldCall::ReadBinary,vec![10],"repair_reply",vec![100,101,90,81,85,82,84])),
                                block("repair_reply",vec![b(100),b(101),u(90),b(81),b(85),b(82),b(84),b(2)],
                                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(source_len+1)),i(12,Op::EqU32(10,11))],
                                    guard(12,"repair_prepare",vec![84,2,90,81,85,82])),
                                block("repair_prepare",vec![b(100),b(101),u(90),b(81),b(85),b(82)],
                                    vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(source_len)),i(12,Op::Slice(101,10,11)),i(0,Op::Concat(85,12))],
                                    jump("repair_check",vec![100,101,90,81,82,0])),
                                block("repair_check",vec![b(100),b(101),u(90),b(81),b(82),b(0)],repair_ops,
                                    guard(15,"repair_emit",vec![100,101,90,81,83])),
                                block("repair_emit",vec![b(100),b(101),u(90),b(81),b(83)],
                                    vec![i(10,Op::HexEncode(81)),i(11,literal(b"/self/artifact-result/")),i(12,Op::Concat(11,10)),i(13,Op::ConstU32(0))],
                                    yield_to(WorldCall::Write,vec![12,83,13],"repair_written",vec![100,101,90,81])),
                                block("repair_written",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                                    guard(13,"repair_confirm",vec![100,101,90,81])),
                                // The unchanged legacy ABI omits zero credit. Read
                                // the actual FIFO offer instead; no direct policy
                                // flag is visible to the organism.
                                block("repair_confirm",vec![b(100),b(101),u(90),b(81)],
                                    vec![i(10,literal(OFFER.as_bytes()))],
                                    yield_to(WorldCall::ReadBinary,vec![10],"repair_offer",vec![100,101,90,81])),
                                block("repair_offer",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
                                    guard(12,"repair_advance",vec![100,101,90,81,2])),
                                block("repair_advance",vec![b(100),b(101),u(90),b(81),b(2)],
                                    vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,81)),i(14,Op::Add(90,10))],
                                    Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],if_false:"header".into(),false_args:vec![100,101,14]})
                            ]);
                        }
                    }
                }
            }
            if unverified{
                // No commitment observation, no digest, no hidden answer.
                // Direct arm does not need a version read. Cache arms still
                // obtain the actual current version via the paid public read.
                let offer_reply=blocks.iter_mut().find(|bl|bl.id=="offer_reply").unwrap();
                offer_reply.terminator=guard(12,"plain_offer",if cache_matrix{vec![100,101,90,2]}else{vec![90,2]});
                let offer_ops=vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(16)),i(81,Op::Slice(2,10,11)),
                    i(12,Op::ConstU32(17)),i(83,Op::Slice(2,12,10)),i(82,literal(b""))];
                if cache_matrix{
                    let mut ops=offer_ops;
                    ops.push(i(14,literal(b"/sys/public-compose-version")));
                    blocks.extend([
                        block("plain_offer",vec![b(100),b(101),u(90),b(2)],ops,
                            yield_to(WorldCall::ReadBinary,vec![14],"plain_version",vec![100,101,90,81,83,82])),
                        block("plain_version",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(2)],
                            vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                            guard(12,"plain_bind",vec![100,101,90,81,83,82,2])),
                        block("plain_bind",vec![b(100),b(101),u(90),b(81),b(83),b(82),b(2)],
                            vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11)),
                                i(13,Op::ConstU32(1)),i(14,Op::ConstU32(8)),i(84,Op::Slice(2,13,14))],
                            guard(12,"cache_check",vec![100,101,90,81,83,82,84]))
                    ]);
                }else{
                    blocks.push(block("plain_offer",vec![u(90),b(2)],offer_ops,jump("source",vec![90,81,83,82])));
                }
                let check=blocks.iter_mut().find(|bl|bl.id=="direct_check").unwrap();
                check.instructions.clear();
                check.terminator=jump("emit",if cache_matrix{vec![100,101,90,81,83]}else{vec![90,81,83]});
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.terminator=jump("direct",if cache_matrix{vec![100,101,90,81,82,0]}else{vec![90,81,82,0]});
                blocks.retain(|bl|!matches!(bl.id.as_str(),"commit"|"commit_reply"|"bind_nonce"|"bind_index"|"version"|"version_reply"|"tool"|"tool_reply"|"candidate"));
            }
            if raw_lookup{
                // The already observed binary reply is status byte + full
                // source. Query tag remains separate; search from offset 1.
                // No full-source Slice or Concat; only the 29-byte payload
                // is sliced. The full scan and actual source reads remain
                // metered, no changes to the VM or world contract.
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(83,10)),i(12,Op::ConstU32(1)),
                    i(13,Op::ConstU32(32)),i(14,Op::ConstU32(rows as u32)),i(15,Op::FindByteStrided(2,12,13,14,11)),
                    i(16,Op::ConstU32(3)),i(17,Op::Add(15,16)),i(18,Op::ConstU32(29)),i(19,Op::Slice(2,17,18)),
                    i(20,Op::Concat(81,19))];
                prod.terminator=jump("emit",if cache_matrix{vec![100,101,90,81,20]}else{vec![90,81,20]});
                blocks.retain(|bl|!matches!(bl.id.as_str(),"direct"|"direct_check"));
            }
            if adaptive{
                // Same root for both actual source sizes: no host-side size
                // constant enters its executable blocks. Use the last
                // observed source length to choose the next observation path.
                let offer=blocks.iter_mut().find(|bl|bl.id=="plain_offer").unwrap();
                offer.instructions.pop(); // old version-read literal
                offer.instructions.extend([i(14,Op::Len(101)),i(15,Op::ConstU32(2049)),i(16,Op::EqU32(14,15))]);
                offer.terminator=Terminator::Branch{condition:16,if_true:"size_version".into(),
                    true_args:vec![100,101,90,81,83,82],if_false:"source".into(),
                    false_args:vec![100,101,90,81,83,82,82]};
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                reply.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))];
                reply.terminator=Terminator::Branch{condition:12,if_true:"produce".into(),
                    true_args:vec![82,2,90,81,83,82,2],if_false:"size_large".into(),false_args:vec![90,81,83,82,84,2]};
                // Count rows from the received binary reply, not the fixture.
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions.splice(4..5,[i(21,Op::Len(2)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13))]);
                blocks.extend([
                    block("size_version",vec![b(100),b(101),u(90),b(81),b(83),b(82)],
                        vec![i(14,literal(b"/sys/public-compose-version"))],
                        yield_to(WorldCall::ReadBinary,vec![14],"plain_version",vec![100,101,90,81,83,82])),
                    block("size_large",vec![u(90),b(81),b(83),b(82),b(84),b(2)],
                        vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                        guard(12,"size_bound",vec![90,81,83,82,84,2])),
                    block("size_bound",vec![u(90),b(81),b(83),b(82),b(84),b(2)],
                        vec![i(10,Op::Len(84)),i(11,Op::ConstU32(8)),i(12,Op::EqU32(10,11))],
                        Terminator::Branch{condition:12,if_true:"produce".into(),true_args:vec![84,2,90,81,83,82,2],
                            if_false:"size_bind_read".into(),false_args:vec![90,81,83,82,2]}),
                    // Cold or previously small: bind a newly observed large
                    // source before any result write. FIFO cannot advance
                    // between this source read and this paid version read.
                    block("size_bind_read",vec![u(90),b(81),b(83),b(82),b(101)],
                        vec![i(14,literal(b"/sys/public-compose-version"))],
                        yield_to(WorldCall::ReadBinary,vec![14],"size_bind_reply",vec![90,81,83,82,101])),
                    block("size_bind_reply",vec![u(90),b(81),b(83),b(82),b(101),b(2)],
                        vec![i(10,Op::Len(2)),i(11,Op::ConstU32(9)),i(12,Op::EqU32(10,11))],
                        guard(12,"size_bind_ok",vec![90,81,83,82,101,2])),
                    block("size_bind_ok",vec![u(90),b(81),b(83),b(82),b(101),b(2)],
                        vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11)),
                            i(13,Op::ConstU32(1)),i(14,Op::ConstU32(8)),i(84,Op::Slice(2,13,14))],
                        guard(12,"produce",vec![84,101,90,81,83,82,101]))
                ]);
            }
            if mixed_size&&!adaptive{
                // Strong fixed-policy controls accept either observed shape.
                // Only their caching decisions stay fixed. No size label is
                // passed into the root; count rows from actual bytes.
                let reply=blocks.iter_mut().find(|bl|bl.id=="source_reply").unwrap();
                let ok_args=if cache_matrix{vec![84,2,90,81,83,82,2]}else{vec![90,81,83,82,2]};
                let params=reply.params.clone();
                let forwarded:Vec<u32>=params.iter().map(|p|p.id).collect();
                reply.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(513)),i(12,Op::EqU32(10,11))];
                reply.terminator=Terminator::Branch{condition:12,if_true:"produce".into(),true_args:ok_args.clone(),
                    if_false:"fixed_large".into(),false_args:forwarded};
                blocks.push(block("fixed_large",params,
                    vec![i(10,Op::Len(2)),i(11,Op::ConstU32(2049)),i(12,Op::EqU32(10,11))],
                    guard(12,"produce",ok_args)));
                let prod=blocks.iter_mut().find(|bl|bl.id=="produce").unwrap();
                prod.instructions.splice(4..5,[i(21,Op::Len(2)),i(22,Op::Sub(21,12)),i(14,Op::Div(22,13))]);
            }
            // Static false branches are still valid and accounted installation.
            let root=program(Type::U32,std::mem::take(&mut blocks));
            let hash=root.content_hash().expect("committed production graph");
            if mixed_size&&adaptive{
                assert_eq!(hash,"d0528661708c253d31fc6f044276ae2ad15230c36d0c32281f1480e14392e13b");
            }
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
            let mut w=if repair_contract==Some(true){World::with_repairable_committed_table_escrow(cfg,sources.clone(),demands.clone(),endowment,8)}
                else{World::with_committed_table_escrow(cfg,sources.clone(),demands.clone(),endowment,8)}.unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{ph}"),producer.canonical_bytes()),
                (format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            while w.state.step<118{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut paid=0usize;let mut execs=0usize;let mut commits=0usize;let mut mismatches=0usize;
            let mut first_paid=None;let mut gas_stop=false;let mut poison_writes=0usize;let mut cas_writes=0usize;let mut cas_paid=0usize;let mut conflict_stop=false;let mut source_reads=0usize;let mut version_reads=0usize;let mut version_at=vec![];let mut source_at=vec![];let mut prefix_earned=vec![];
            while w.state.step<if turnover||amortization{400}else{220}{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                if late&&r.code==Code::Conflict{
                    assert_eq!(poison_writes,1);assert_eq!(r.a_credited,0);
                    let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                    let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                    let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                    let expected_key=format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
                    match &w.audit.last().unwrap().action{
                        Some(Action::Write{key,bytes,..})=>{assert_eq!(key,&expected_key);assert_eq!(bytes,&receipt);}
                        _=>panic!("expected corrected create-only write")
                    }
                    let poisoned=&w.state.objects[&expected_key];
                    assert_eq!(poisoned.version,0);assert_ne!(poisoned.bytes,receipt);
                    conflict_stop=true;break;
                }
                assert_eq!(r.code,Code::Ok);
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/table-commitment"=>{
                        let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                        let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                        let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                        assert_eq!(r.gas_charged,8);assert_eq!(&r.payload[..16],&d.nonce);
                        assert_eq!(&r.payload[16..24],&d.version.to_le_bytes());assert_eq!(&r.payload[24..32],&(paid as u64).to_le_bytes());
                        assert_eq!(&r.payload[32..],Sha256::digest(&receipt).as_slice());commits+=1;
                    },
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                        let d=&demands[paid];assert_eq!(r.payload,d.version.to_le_bytes());assert_eq!(r.a_credited,0);
                        version_reads+=1;version_at.push(paid);
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                        let d=&demands[paid];assert_eq!(r.payload,sources[(d.version-7) as usize].bytes);
                        source_reads+=1;source_at.push(paid);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(program_hash,&ph);assert_eq!(input[0],demands[paid].tag);
                        let source=&sources[(demands[paid].version-7) as usize].bytes;
                        assert_eq!(&input[1..],source.as_slice());
                        let row=if faulty{&source[..32]}else{source.chunks_exact(32).find(|r|r[0]==input[0]).unwrap()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(row[3..].to_vec()));
                        if row[0]!=input[0]{mismatches+=1;}execs+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        let d=&demands[paid];let source=&sources[(d.version-7) as usize].bytes;
                        let row=source.chunks_exact(32).find(|r|r[0]==d.tag).unwrap();
                        let mut receipt=d.nonce.to_vec();receipt.extend(&row[3..]);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        if (late||unverified)&&bytes!=&receipt{
                            assert_eq!(r.a_credited,0);assert_eq!(w.state.objects[key].bytes,*bytes);
                            poison_writes+=1;assert_eq!(*expected_version,None);
                            assert_eq!(poison_writes,cas_writes+1);
                            if unverified{assert_eq!(mode,12);assert!(changed);break;}
                        }else{
                            assert_eq!(bytes,&receipt);
                            if cas&&*expected_version==Some(0){
                                cas_writes+=1;assert_eq!(poison_writes,cas_writes);
                                assert_eq!(w.state.objects[key].version,1);
                                assert_eq!(w.state.objects[key].bytes,receipt);
                                assert_eq!(r.a_credited,if repair_contract==Some(true){d.price}else{0});
                                if r.a_credited>0{cas_paid+=1;paid+=1;prefix_earned.push(earned);}
                            }else{
                                assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                if paid==0{first_paid=Some(k);}paid+=1;prefix_earned.push(earned);
                            }
                        }
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(first_paid.is_some_and(|k|k<128));
            if mode==2{assert_eq!(paid,1);assert_eq!(mismatches,1);assert_eq!(execs,2);assert!(!gas_stop);}
            else if unverified&&stale&&changed{assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,0);assert_eq!(poison_writes,1);}
            else if cas&&changed&&repair_contract==Some(false){assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);assert_eq!(cas_writes,1);assert_eq!(cas_paid,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            else if late&&!cas&&changed{assert!(!gas_stop);assert!(conflict_stop);assert_eq!(poison_writes,1);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);}
            else if stale&&!recover&&changed{assert!(!gas_stop);assert_eq!(paid,per_version);assert_eq!(commits,paid+1);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            else if !gas_stop{assert_eq!(paid,n);assert_eq!(commits,if unverified{0}else{n});assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(n as u32)));}
            if mode==0||cache_matrix||unverified{assert_eq!(execs,0);}
            if !gas_stop&&mixed_size{
                let expected_source=(0..n).filter(|&j|mode==13||j%per_version==0||(adaptive&&sources[j/per_version].bytes.len()==512)).collect::<Vec<_>>();
                let expected_version=(0..n).filter(|&j|mode==14||(adaptive&&(sources[j/per_version].bytes.len()==2048||(j>0&&sources[(j-1)/per_version].bytes.len()==2048)))).collect::<Vec<_>>();
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
            }else if !gas_stop&&mode!=2{assert_eq!(source_at,if late&&changed&&(!cas||repair_contract==Some(false)){vec![0,per_version]}else if recover{if changed{(0..n).step_by(per_version).collect::<Vec<_>>()}else{vec![0]}}else if stale{vec![0]}else if reuse&&(!adaptive||rows==64){(0..n).step_by(per_version).collect::<Vec<_>>()}else{(0..n).collect::<Vec<_>>()});}
            if let Some(repair)=repair_contract{
                if !gas_stop&&cas&&changed&&repair{assert_eq!(cas_writes,5);assert_eq!(cas_paid,5);assert_eq!(poison_writes,5);}
                if !cas||!changed{assert_eq!(cas_writes,0);assert_eq!(cas_paid,0);}
                println!("S29_CAS_REPAIR_AUDIT repair={repair} changed={changed} mode={mode} poison_writes={poison_writes} cas_writes={cas_writes} cas_paid={cas_paid} conflict_stop={conflict_stop}");
            }else if write_boundary{println!("S29_WRITE_BOUNDARY_AUDIT changed={changed} mode={mode} poison_writes={poison_writes} conflict_stop={conflict_stop}");}
            if (!late&&!unverified)||!changed||mode==10||mode==11{assert_eq!(poison_writes,0);assert!(!conflict_stop);}
            if mixed_size{
                if !gas_stop{assert_eq!(paid,n);assert_eq!(poison_writes,0);}
                println!("S29_MIXED_SIZE_AUDIT first_rows={rows} per_version={per_version} mode={mode} version_reads={version_reads} version_at={version_at:?} poison_writes={poison_writes}");
            }else if size_policy{
                if !gas_stop{
                    assert_eq!(paid,n);assert_eq!(poison_writes,0);
                    assert_eq!(version_reads,if mode==14||(adaptive&&rows==64){n}else{0});
                }
                println!("S29_SIZE_POLICY_AUDIT rows={rows} per_version={per_version} mode={mode} version_reads={version_reads} poison_writes={poison_writes}");
            }else if let Some(rows)=scale_rows{if copy_elimination{println!("S29_COPY_ELIMINATION_AUDIT rows={rows} per_version={per_version} mode={mode} poison_writes={poison_writes}");}else{println!("S29_SOURCE_SCALE_AUDIT rows={rows} per_version={per_version} mode={mode} poison_writes={poison_writes}");}}
            else if verification{println!("S29_VERIFICATION_AUDIT changed={changed} mode={mode} poison_writes={poison_writes}");}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("{} per_version={per_version} mode={mode} reuse={reuse} source_reads={source_reads} source_at={source_at:?} prefix_earned={prefix_earned:?} paid={paid} commits={commits} execs={execs} mismatches={mismatches} first_paid={first_paid:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true",if mixed_size{"S29_MIXED_SIZE"}else if size_policy{"S29_SIZE_POLICY"}else if copy_elimination{"S29_COPY_ELIMINATION"}else if scale_rows.is_some(){ "S29_SOURCE_SCALE" }else if verification{if changed{"S29_VERIFICATION_VALUE_CHANGED"}else{"S29_VERIFICATION_VALUE_IDENTICAL"}}else if repair_contract.is_some(){if changed{"S29_COMMITTED_CAS_REPAIR_CHANGED"}else{"S29_COMMITTED_CAS_REPAIR_IDENTICAL"}}else if write_boundary{if changed{"S29_COMMITTED_WRITE_BOUNDARY_CHANGED"}else{"S29_COMMITTED_WRITE_BOUNDARY_IDENTICAL"}}else if refresh{if changed{"S29_COMMITTED_REUSE_REFRESH_CHANGED"}else{"S29_COMMITTED_REUSE_REFRESH_IDENTICAL"}}else if semantic{if changed{"S29_COMMITTED_REUSE_SEMANTIC_CHANGED"}else{"S29_COMMITTED_REUSE_SEMANTIC_IDENTICAL"}}else if boundary{"S29_COMMITTED_REUSE_BREAK_EVEN"}else if turnover{"S29_COMMITTED_REUSE_TURNOVER"}else if amortization{"S29_COMMITTED_REUSE_AMORTIZATION"}else if cache_matrix{"S29_COMMITTED_SOURCE_REUSE"}else{"S29_COMMITTED_PRODUCTION"});
        }
        }
        }
    }

    #[test]
    fn s29_earned_revision_rollback_native(){
        earned_revision_recovery_matrix(false,false,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_verification_native(){
        earned_revision_recovery_matrix(true,false,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_candidate_repair_native(){
        earned_revision_recovery_matrix(false,true,false,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_reserve_native(){
        earned_revision_recovery_matrix(false,true,true,false,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_version_loss_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,false,false,false);
    }

    #[test]
    fn s29_earned_recovery_failover_native(){
        earned_revision_recovery_matrix(false,true,false,true,true,false,false,false);
    }

    #[test]
    fn s29_earned_structural_repair_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,false,false);
    }

    #[test]
    fn s29_earned_repair_financing_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,true,false);
    }

    #[test]
    fn s29_earned_direct_fallback_native(){
        earned_revision_recovery_matrix(false,true,false,true,false,true,true,true);
    }

    fn earned_revision_recovery_matrix(selective_matrix:bool,repair_matrix:bool,reserve_matrix:bool,loss_matrix:bool,failover_matrix:bool,structural_matrix:bool,finance_matrix:bool,direct_matrix:bool){
        const REPAIR_GATE:u32=700;
        // Same old executable in all four arms. Register 6 holds a deliberately
        // stale digest from the first validation sample, not a learned feature.
        let size=64usize;
        let sample=|j:usize| (0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect::<Vec<_>>();
        let stale=Sha256::digest(sample(1)).to_vec();
        assert_ne!(stale,Sha256::digest(sample(2)).to_vec());
        for &digest_reg in if structural_matrix{&[2u32,7][..]}else{&[2u32][..]}{
        let mut old=earned_digest_tool(false);
        old.functions[0].blocks[0].instructions.insert(3,Instruction{id:6,op:literal(&stale)});
        if structural_matrix{
            let ins=&mut old.functions[0].blocks[0].instructions;
            ins[0].id=digest_reg;
            ins.insert(1,Instruction{id:if digest_reg==2{7}else{2},op:literal(&stale)});
        }
        old.validate().unwrap();
        for &faulty in if loss_matrix{&[true][..]}else{&[false,true][..]}{
        let replacement=if faulty{Op::Slice(6,3,4)}else{Op::Slice(2,3,4)};
        let mut new=old.clone();
        new.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=replacement.clone();
        new.validate().unwrap();
        let old_hash=old.content_hash().unwrap();let new_hash=new.content_hash().unwrap();
        let old_key=format!("/self/versions/{old_hash}");let new_key=format!("/self/versions/{new_hash}");
        const REG:&str="/self/tools/production-digest";
        // Independent isolated execution preflight: the same actual candidate
        // is correct on sample 1 and either correct or stale on sample 2.
        let mut pre=World::with_bounded_transform_sequence(Config{seed:129,a_gas_per_epoch:12000,..Config::default()},
            vec![(TransformTask{task_id:"p".into(),examples:vec![],held_out_input:sample(1)},300),
                (TransformTask{task_id:"q".into(),examples:vec![],held_out_input:sample(2)},300)],600,Some(24)).unwrap();
        assert_eq!(pre.tick(Some(Action::Write{actor:ORGANISM_ID,key:new_key.clone(),bytes:new.canonical_bytes(),expected_version:None})).code,Code::Ok);
        for j in [1usize,2]{
            let input=sample(j);
            let res=pre.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:new_hash.clone(),input:input.clone()}));
            assert_eq!(res.code,Code::Ok);
            let expected=if faulty{stale.clone()}else{Sha256::digest(&input).to_vec()};
            assert_eq!(serde_json::from_slice::<Value>(&res.payload).unwrap(),Value::Bytes(expected));
        }
        for &first in if loss_matrix{&[1280u64][..]}else if reserve_matrix{&[1000u64,1280][..]}else{&[1000u64][..]}{
        for &isolate_old in if structural_matrix{&[true][..]}else if loss_matrix{&[false,true][..]}else{&[false][..]}{
        for mode in (if direct_matrix{3}else if finance_matrix{2}else if structural_matrix{1}else{0})..if direct_matrix{6}else if finance_matrix{5}else if reserve_matrix||failover_matrix||structural_matrix{3}else{2}{
            let direct=direct_matrix&&mode==5;
            let deferred=finance_matrix&&mode==3;
            let reference_only=finance_matrix&&(mode==4||direct);
            let repair_slot=if deferred{3}else{2};
            let arm=mode==1;
            let structural=structural_matrix&&mode>=2;
            let proposed_source=if structural{digest_reg}else{2};
            let repair_valid=!structural_matrix||proposed_source==digest_reg;
            // Observer-only expected program. Never inject proposed_source into
            // the structural controller's patch construction.
            let mut repaired=old.clone();
            repaired.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::Slice(proposed_source,3,4);
            repaired.validate().unwrap();
            let repaired_hash=repaired.content_hash().unwrap();
            let repaired_key=format!("/self/versions/{repaired_hash}");
            let recovery=selective_matrix||repair_matrix||arm;
            let mut repair=repair_matrix&&(arm||structural)&&!reference_only;
            let skip_old_verification=selective_matrix&&arm;
            // B32e: both always verify, toggle rollback. B32f: both recover,
            // toggle redundant verification only for the known immutable old hash.
            let revise=true;let efficient_genesis=false;
            let (initial,initial_hash,initial_key)=if efficient_genesis{(&new,&new_hash,&new_key)}else{(&old,&old_hash,&old_key)};
            let mut p=earned_revision_reuse_root(initial_hash,revise);
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="rewrite_tool").unwrap();
            b.instructions.iter_mut().find(|i|i.id==17).unwrap().op=literal(&serde_json::to_vec(&replacement).unwrap());
            p.validate().unwrap();
            // On a real observed mismatch, optionally execute the retained old
            // immutable tool on the same input, verify, CAS registry1->2, then
            // emit the repaired task and carry the restored hash into the loop.
            let i=|id,op|Instruction{id,op};
            let bs=&mut p.functions[0].blocks;
            let b=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
            if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
                *if_false="rollback_gate".into();*false_args=vec![99,81,82];
            }else{panic!("expected verification branch");}
            let hp=Param{id:99,ty:Type::Bytes};let tp=Param{id:81,ty:Type::Bytes};
            let ip=Param{id:82,ty:Type::Bytes};let dp=Param{id:83,ty:Type::Bytes};
            let fb=Param{id:2,ty:Type::Bytes};
            let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
            let branch=|yes:&str,args:Vec<u32>|Terminator::Branch{condition:13,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
            bs.extend([
                Block{id:"rollback_gate".into(),params:vec![hp.clone(),tp.clone(),ip.clone()],instructions:vec![i(10,Op::ConstBool(recovery))],
                    terminator:Terminator::Branch{condition:10,if_true:"rollback_exec".into(),true_args:vec![81,82],if_false:"failed".into(),false_args:vec![]}},
                Block{id:"rollback_exec".into(),params:vec![tp.clone(),ip.clone()],instructions:vec![i(99,literal(old_hash.as_bytes()))],
                    terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![99,82],next:"rollback_exec_ok".into(),next_args:vec![99,81,82]}},
                Block{id:"rollback_exec_ok".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),fb.clone()],instructions:ok(),
                    terminator:branch("rollback_verify",vec![99,81,82,2])},
                Block{id:"rollback_verify".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),fb.clone()],instructions:vec![
                    i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(83,Op::JsonFieldBytes(11,12)),
                    i(14,Op::Sha256(82)),i(13,Op::EqBytes(83,14))],
                    terminator:branch("rollback_cas",vec![99,81,82,83])},
                Block{id:"rollback_cas".into(),params:vec![hp.clone(),tp.clone(),ip.clone(),dp.clone()],
                    instructions:vec![i(10,literal(REG.as_bytes())),i(11,Op::ConstU32(1))],
                    terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,99,11],next:"rollback_cas_ok".into(),next_args:vec![99,81,82,83]}},
                Block{id:"rollback_cas_ok".into(),params:vec![hp,tp,ip,dp,fb],instructions:ok(),
                    terminator:branch("reuse_second_emit",vec![99,81,82,83])}
            ]);
            if repair_matrix{
                // Same graph, differing only in the repair/rollback choice.
                // Re-read the actual failing version and pay for a fresh
                // single-op rewrite; never inject the expected repaired hash.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions=vec![i(10,Op::ConstBool(repair))];
                gate.terminator=Terminator::Branch{condition:10,if_true:"repair_read".into(),true_args:vec![99,81,82],
                    if_false:"rollback_exec".into(),false_args:vec![81,82]};
                let h=Param{id:99,ty:Type::Bytes};let t=Param{id:81,ty:Type::Bytes};
                let inp=Param{id:82,ty:Type::Bytes};let feedback=Param{id:2,ty:Type::Bytes};
                bs.extend([
                    Block{id:"repair_read".into(),params:vec![h.clone(),t.clone(),inp.clone()],
                        instructions:vec![i(10,literal(b"/self/versions/")),i(11,Op::Concat(10,99))],
                        terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![11],next:"repair_rewrite".into(),next_args:vec![81,82]}},
                    Block{id:"repair_rewrite".into(),params:vec![t.clone(),inp.clone(),feedback.clone()],instructions:vec![
                        i(10,Op::ConstU32(1)),i(11,Op::Len(2)),i(12,Op::Sub(11,10)),i(14,Op::Slice(2,10,12)),
                        i(15,literal(b"entry")),i(16,Op::ConstU32(5)),
                        i(17,literal(&serde_json::to_vec(&Op::Slice(2,3,4)).unwrap())),
                        i(18,Op::RewriteOp(14,15,16,17)),i(19,literal(b"OCEE-PROGRAM-V1\0")),
                        i(20,Op::Concat(19,18)),i(21,Op::Sha256(20)),i(99,Op::HexEncode(21)),
                        i(22,literal(b"/self/versions/")),i(23,Op::Concat(22,99)),i(24,Op::ConstU32(u32::MAX))],
                        terminator:Terminator::Yield{call:WorldCall::Write,args:vec![23,18,24],next:"repair_written".into(),next_args:vec![99,81,82]}},
                    Block{id:"repair_written".into(),params:vec![h.clone(),t.clone(),inp.clone(),feedback],instructions:ok(),
                        terminator:branch("repair_exec",vec![99,81,82])},
                    Block{id:"repair_exec".into(),params:vec![h,t,inp],instructions:vec![],
                        terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![99,82],next:"rollback_exec_ok".into(),next_args:vec![99,81,82]}}
                ]);
            }
            if structural{
                // Read the canonical graph actually returned by ReadBinary.
                // Narrow template: main/first block/first instruction is the
                // digest producer, one-digit register IDs, fixed Slice shape.
                // Construct the serialized operand from the observed id.
                let b=bs.iter_mut().find(|b|b.id=="repair_rewrite").unwrap();
                let pos=b.instructions.iter().position(|i|i.id==17).unwrap();
                b.instructions.splice(pos..pos+1,[
                    i(30,literal(b"functions")),i(31,Op::JsonFieldJson(14,30)),
                    i(32,Op::ConstU32(0)),i(33,Op::JsonIndex(31,32)),
                    i(34,literal(b"blocks")),i(35,Op::JsonFieldJson(33,34)),
                    i(36,Op::JsonIndex(35,32)),i(37,literal(b"instructions")),
                    i(38,Op::JsonFieldJson(36,37)),i(39,Op::JsonIndex(38,32)),
                    i(40,literal(b"id")),i(41,Op::JsonFieldU32(39,40)),
                    i(42,Op::ConstU32(48)),i(43,Op::Add(41,42)),
                    i(44,Op::PackByte(43)),i(45,literal(b"{\"Slice\":[")),
                    i(46,literal(b",3,4]}")),i(47,Op::Concat(45,44)),i(17,Op::Concat(47,46))
                ]);
            }
            if finance_matrix{
                // The reference digest has already been computed by the
                // ordinary verifier. Reuse it as actual production output.
                // Mode3 pays one real receipt before attempting a repair on
                // the next real offer; mode4 never repairs, testing the
                // dependency on this redundant tool in the fixture.
                if deferred||reference_only{
                    let v=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                    if let Terminator::Branch{if_false,false_args,..}=&mut v.terminator{
                        *if_false=if deferred{"finance_emit".into()}else if direct{"direct_emit".into()}else{"reuse_second_emit".into()};
                        *false_args=vec![99,81,82,14];
                    }else{panic!("expected mismatch branch");}
                }
                if direct{
                    // A verified mismatch triggers a bounded direct-output
                    // path. No future use of the defective tool, no repair.
                    let mut emit=bs.iter().find(|b|b.id=="reuse_second_emit").unwrap().clone();
                    emit.id="direct_emit".into();
                    if let Terminator::Yield{next,..}=&mut emit.terminator{*next="direct_written".into();}else{panic!("emit");}
                    let mut read=bs.iter().find(|b|b.id=="reuse_read_second").unwrap().clone();
                    read.id="direct_read".into();
                    if let Terminator::Yield{next,..}=&mut read.terminator{*next="direct_input".into();}else{panic!("read");}
                    let mut input=bs.iter().find(|b|b.id=="reuse_second_input").unwrap().clone();
                    input.id="direct_input".into();
                    input.instructions.push(i(83,Op::Sha256(82)));
                    input.terminator=Terminator::Jump{target:"direct_emit".into(),args:vec![99,81,82,83]};
                    bs.extend([emit,read,input,
                        Block{id:"direct_written".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:ok(),terminator:branch("direct_credit",vec![99,2])},
                        Block{id:"direct_credit".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                                i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                            terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                                if_false:"direct_header".into(),false_args:vec![99]}},
                        Block{id:"direct_header".into(),params:vec![Param{id:99,ty:Type::Bytes}],instructions:vec![],
                            terminator:Terminator::RepeatBounded{limit:21,body:"direct_read".into(),body_args:vec![99,99],
                                done:"reuse_done".into(),done_args:vec![]}}
                    ]);
                }
                if deferred{
                    let mut emit=bs.iter().find(|b|b.id=="reuse_second_emit").unwrap().clone();
                    emit.id="finance_emit".into();
                    if let Terminator::Yield{next,..}=&mut emit.terminator{*next="finance_written".into();}else{panic!("emit");}
                    let mut read=bs.iter().find(|b|b.id=="reuse_read_second").unwrap().clone();
                    read.id="finance_read".into();
                    if let Terminator::Yield{next,..}=&mut read.terminator{*next="finance_input".into();}else{panic!("read");}
                    let mut input=bs.iter().find(|b|b.id=="reuse_second_input").unwrap().clone();
                    input.id="finance_input".into();
                    input.terminator=Terminator::Jump{target:"repair_read".into(),args:vec![99,81,82]};
                    let header=bs.iter_mut().find(|b|b.id=="reuse_header").unwrap();
                    if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=21;}else{panic!("reuse bound");}
                    bs.extend([emit,read,input,
                        Block{id:"finance_written".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:ok(),terminator:branch("finance_credit",vec![99,2])},
                        Block{id:"finance_credit".into(),params:vec![Param{id:99,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}],
                            instructions:vec![i(10,literal(b"a_credited")),i(11,Op::JsonFieldU32(2,10)),
                                i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                            terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![],
                                if_false:"finance_read".into(),false_args:vec![99,99]}}
                    ]);
                }
            }
            if failover_matrix&&mode==2{
                // The decision is made inside the controller from actual EXEC
                // feedback. Preserve the failing candidate hash across the probe.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions.clear();
                gate.terminator=Terminator::Jump{target:"failover_probe".into(),args:vec![99,81,82]};
                let candidate=Param{id:99,ty:Type::Bytes};let previous=Param{id:98,ty:Type::Bytes};
                let target=Param{id:81,ty:Type::Bytes};let input=Param{id:82,ty:Type::Bytes};
                let reply=Param{id:2,ty:Type::Bytes};
                bs.extend([
                    Block{id:"failover_probe".into(),params:vec![candidate.clone(),target.clone(),input.clone()],
                        instructions:vec![i(98,literal(old_hash.as_bytes()))],
                        terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![98,82],next:"failover_reply".into(),
                            next_args:vec![99,98,81,82]}},
                    Block{id:"failover_reply".into(),params:vec![candidate.clone(),previous,target.clone(),input.clone(),reply.clone()],
                        instructions:ok(),
                        terminator:Terminator::Branch{condition:13,if_true:"rollback_verify".into(),true_args:vec![98,81,82,2],
                            if_false:"failover_missing".into(),false_args:vec![99,81,82,2]}},
                    Block{id:"failover_missing".into(),params:vec![candidate,target,input,reply],instructions:vec![
                        i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"NotFound")),i(13,Op::EqBytes(11,12))],
                        terminator:branch("repair_read",vec![99,81,82])}
                ]);
            }
            if reserve_matrix{
                // All three policies pay for the identical status observation.
                // Mode0 always rollback; mode1 always repair; mode2 uses
                // a frozen conservative reserve threshold, not future income.
                let gate=bs.iter_mut().find(|b|b.id=="rollback_gate").unwrap();
                gate.instructions=vec![i(10,literal(b"/sys/resource-status"))];
                gate.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],
                    next:"recovery_reserve_reply".into(),next_args:vec![99,81,82]};
                let ctx=vec![Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes}];
                let mut reply=ctx.clone();reply.push(Param{id:2,ty:Type::Bytes});
                bs.extend([
                    Block{id:"recovery_reserve_reply".into(),params:reply.clone(),instructions:ok(),
                        terminator:branch("recovery_reserve_decide",vec![99,81,82,2])},
                    Block{id:"recovery_reserve_decide".into(),params:reply,instructions:vec![
                        i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                        i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                        i(14,Op::ConstU32(REPAIR_GATE)),i(15,Op::Div(13,14)),
                        i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16)),i(18,Op::ConstU32(mode)),
                        i(19,Op::EqU32(18,16)),i(20,Op::ConstU32(1)),i(21,Op::EqU32(18,20))],
                        terminator:Terminator::Branch{condition:19,if_true:"rollback_exec".into(),true_args:vec![81,82],
                            if_false:"recovery_reserve_policy".into(),false_args:vec![99,81,82,17,21]}},
                    Block{id:"recovery_reserve_policy".into(),params:vec![ctx[0].clone(),ctx[1].clone(),ctx[2].clone(),
                        Param{id:17,ty:Type::Bool},Param{id:21,ty:Type::Bool}],instructions:vec![],
                        terminator:Terminator::Branch{condition:21,if_true:"repair_read".into(),true_args:vec![99,81,82],
                            if_false:"recovery_reserve_threshold".into(),false_args:vec![99,81,82,17]}},
                    Block{id:"recovery_reserve_threshold".into(),params:vec![ctx[0].clone(),ctx[1].clone(),ctx[2].clone(),
                        Param{id:17,ty:Type::Bool}],instructions:vec![],
                        terminator:Terminator::Branch{condition:17,if_true:"rollback_exec".into(),true_args:vec![81,82],
                            if_false:"repair_read".into(),false_args:vec![99,81,82]}}
                ]);
            }
            if selective_matrix{
                // The original first candidate verification and rollback_verify
                // are untouched. Only subsequent reuse of the known old tool
                // may bypass the duplicate reference. Both arms pay the same
                // hash-comparison and branching overhead.
                let b=bs.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
                let mut check=b.clone();check.id="reuse_reference_check".into();
                check.params=vec![Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},
                    Param{id:82,ty:Type::Bytes},Param{id:83,ty:Type::Bytes}];
                check.instructions.retain(|i|matches!(i.id,14|13));
                // Existing verification success forwards both copies of the
                // program hash; preserve that bridge interface.
                check.terminator=Terminator::Branch{condition:13,if_true:"reuse_second_emit".into(),
                    true_args:vec![99,81,82,83],if_false:"rollback_gate".into(),false_args:vec![99,81,82]};
                b.instructions.retain(|i|!matches!(i.id,14|13));
                b.instructions.extend([i(20,literal(old_hash.as_bytes())),i(21,Op::EqBytes(99,20)),
                    i(22,Op::ConstBool(skip_old_verification))]);
                b.terminator=Terminator::Branch{condition:21,if_true:"reuse_known_old_gate".into(),true_args:vec![99,81,82,83,22],
                    if_false:"reuse_reference_check".into(),false_args:vec![99,81,82,83]};
                bs.extend([check,Block{id:"reuse_known_old_gate".into(),params:vec![
                    Param{id:99,ty:Type::Bytes},Param{id:81,ty:Type::Bytes},Param{id:82,ty:Type::Bytes},
                    Param{id:83,ty:Type::Bytes},Param{id:22,ty:Type::Bool}],instructions:vec![],
                    terminator:Terminator::Branch{condition:22,if_true:"reuse_second_emit".into(),true_args:vec![99,81,82,83],
                        if_false:"reuse_reference_check".into(),false_args:vec![99,81,82,83]}}]);
            }
            p.validate().expect("paid rollback graph");
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            let tasks=(0..24usize).map(|j|{
                let input=if j==0{vec![44,7,2]}else{(0..size).map(|k|((k*7+j*3+k/10)%10) as u8).collect()};
                (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                    if j==0{first}else{300})
            }).collect::<Vec<_>>();
            let endowment=first+6900;assert_eq!(tasks.iter().map(|x|x.1).sum::<u64>(),endowment);
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(initial_key.clone(),initial.canonical_bytes()),(REG.into(),initial_hash.as_bytes().to_vec()),
                (format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut gas_stop=false;let mut paid=0usize;let mut execs=0usize;let mut installed=false;let mut adopted=false;let mut registry_reads=0usize;
            let mut exec_fees=0u64;let mut edit_fees=0u64;let mut at32=0u64;let mut fail_block=String::from("none");
            let mut first_mismatch=None;let mut rollback_at=None;let mut fallback_execs=0usize;let mut wrong_writes=0usize;
            let mut repair_reads=0usize;let mut repair_written=false;let mut gate_balance=None;
            let mut moved_at=None;let mut unavailable_at=None;let mut pre_repair_paid=0usize;
            const QUARANTINE:&str="/self/research-isolated-old-version";
            let mut prefix_fees=vec![];let mut prefix_earned=vec![];let mut prefix_steps=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                // External causal availability intervention, identical in replay.
                // Preserve owned bytes, charged space, funds and active root.
                if isolate_old&&paid==2&&moved_at.is_none(){
                    for world in [&mut w,&mut replay]{
                        let before=world.state.nodes[&NodeId::A].gas_available;
                        let space=world.state.organisms[&ORGANISM_ID].storage_used;
                        let payer=world.state.transform_escrow.as_ref().unwrap().remaining_a;
                        assert_eq!(world.state.objects[REG].bytes,new_hash.as_bytes());
                        let obj=world.state.objects.remove(&old_key).expect("retained old tool");
                        assert_eq!(obj.bytes,old.canonical_bytes());assert_eq!(obj.owner,ORGANISM_ID);
                        assert!(world.state.objects.insert(QUARANTINE.into(),obj).is_none());
                        world.state.version_ref_index=None;
                        assert_eq!(world.state.nodes[&NodeId::A].gas_available,before);
                        assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                        assert_eq!(world.state.transform_escrow.as_ref().unwrap().remaining_a,payer);
                    }
                    moved_at=Some(k);assert_eq!(w.snapshot_json(),replay.snapshot_json());
                }
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==&old_key)||
                    matches!(action,Some(Action::Write{key,..}) if key==&new_key||key==REG){edit_fees+=fee;}
                if r.code==Code::Gas{
                    gas_stop=true;assert_eq!(r.a_credited,0);
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{fail_block=c.block.clone();}
                    break;
                }
                if loss_matrix&&r.code==Code::NotFound{
                    assert!(isolate_old&&!repair&&first_mismatch.is_some());
                    assert!(matches!(action,Some(Action::Exec{program_hash,..}) if program_hash==&old_hash));
                    assert_eq!(r.a_credited,0);assert!(unavailable_at.is_none());unavailable_at=Some(k);
                    if failover_matrix&&mode==2{repair=true;}
                    continue;
                }
                assert_eq!(r.code,Code::Ok);
                match action{
                    Some(Action::Read{key,..}) if reserve_matrix&&key=="/sys/resource-status"=>{
                        assert!(faulty&&paid==2&&first_mismatch.is_some());assert!(gate_balance.is_none());
                        let payload:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=payload["a_available"].as_u64().unwrap();
                        assert_eq!(observed,earned);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        gate_balance=Some(observed);
                        repair=mode==1||(mode==2&&observed>=u64::from(REPAIR_GATE));
                    },
                    Some(Action::Read{key,..}) if repair&&faulty&&key==&new_key=>{
                        assert_eq!(paid,repair_slot);assert!(first_mismatch.is_some());assert_eq!(repair_reads,0);
                        assert_eq!(r.payload,new.canonical_bytes());repair_reads+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if repair&&faulty&&key==&repaired_key=>{
                        assert_eq!(paid,repair_slot);assert_eq!(repair_reads,1);assert!(!repair_written);
                        assert_eq!(bytes,&repaired.canonical_bytes());assert_eq!(*expected_version,None);repair_written=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==&new_key=>{
                        assert!(revise&&paid==1&&k>=32&&!installed);assert_eq!(bytes,&new.canonical_bytes());assert_eq!(*expected_version,None);installed=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==REG=>{
                        if !adopted{
                            assert!(revise&&installed&&execs==1);assert_eq!(bytes,new_hash.as_bytes());assert_eq!(*expected_version,Some(0));adopted=true;
                        }else{
                            assert!(faulty&&recovery&&first_mismatch.is_some()&&fallback_execs==1&&paid==repair_slot);
                            assert_eq!(bytes,if repair{repaired_hash.as_bytes()}else{old_hash.as_bytes()});
                            if repair{assert!(repair_written);}
                            assert_eq!(*expected_version,Some(1));assert!(rollback_at.is_none());rollback_at=Some(k);
                        }
                    },
                    Some(Action::Read{key,..}) if key==REG=>{
                        assert_eq!(paid,2);assert_eq!(registry_reads,0);assert_eq!(r.payload,if revise||efficient_genesis{new_hash.as_bytes()}else{old_hash.as_bytes()});registry_reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert!(paid>=1&&paid<24&&k>=32);
                        let fallback=program_hash==&old_hash||(repair&&faulty&&program_hash==&repaired_hash);
                        if repair&&fallback{assert_eq!(program_hash,&repaired_hash);assert!(repair_written);}
                        if fallback{
                            assert!(faulty&&recovery&&first_mismatch.is_some());
                            if rollback_at.is_none(){assert_eq!(paid,repair_slot);assert_eq!(fallback_execs,0);}
                            fallback_execs+=1;
                        }else{assert_eq!(program_hash,&new_hash);assert!(rollback_at.is_none());}
                        if paid>=2{assert_eq!(registry_reads,1);assert_eq!(adopted,revise);}
                        assert_eq!(input,&tasks[paid].0.held_out_input);
                        let truth=Sha256::digest(input).to_vec();
                        let actual=if faulty&&(!fallback||(structural_matrix&&repair&&!repair_valid)){stale.clone()}else{truth.clone()};
                        assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(actual.clone()));
                        if actual!=truth&&first_mismatch.is_none(){first_mismatch=Some(k);assert_eq!(paid,2);}
                        execs+=1;exec_fees+=r.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];
                        let mut expected=vec![task.held_out_input.len() as u8];expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));
                        if bytes!=&expected{wrong_writes+=1;}
                        assert_eq!(bytes,&expected);assert_eq!(r.a_credited,*price);
                        if paid==0{assert_eq!(k,31);}
                        if finance_matrix&&paid>=2&&rollback_at.is_none(){pre_repair_paid+=1;}
                        paid+=1;prefix_fees.push(fees);prefix_earned.push(earned);prefix_steps.push(k);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(paid>0);assert_eq!(at32,first);
            assert!(installed&&adopted);assert_eq!(registry_reads,1);
            assert_eq!(wrong_writes,0);
            if reserve_matrix{assert_eq!(gate_balance.is_some(),faulty);}
            if faulty{
                assert!(first_mismatch.is_some());
                if !recovery{
                    assert_eq!(paid,2);assert!(!gas_stop);assert!(rollback_at.is_none());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                }else{
                    // Preserve genuine resource censorship if the fallback is unaffordable.
                    if rollback_at.is_none(){assert!(reference_only||gas_stop||unavailable_at.is_some()||(structural_matrix&&!repair_valid&&repair_written&&fallback_execs==1));}
                    if paid>repair_slot&&!reference_only{assert!(rollback_at.is_some());}
                }
            }else{
                assert_eq!(paid,24);assert!(first_mismatch.is_none());assert!(rollback_at.is_none());
                assert!(!gas_stop);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));
            }
            if isolate_old{
                assert!(moved_at.is_some());assert_eq!(w.state.objects[QUARANTINE].bytes,initial.canonical_bytes());
                assert!(!w.state.objects.contains_key(initial_key));
                if reference_only{
                    assert!(unavailable_at.is_none());assert_eq!(repair_reads,0);assert!(!repair_written);assert!(rollback_at.is_none());
                }else if !repair{
                    assert!(unavailable_at.is_some());assert_eq!(paid,2);assert!(rollback_at.is_none());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));
                }else if failover_matrix&&mode==2{
                    assert!(unavailable_at.is_some());assert!(repair_reads<=1);
                }else{assert!(unavailable_at.is_none());}
            }else{
                assert_eq!(w.state.objects[initial_key].bytes,initial.canonical_bytes());
                assert_eq!(w.state.objects.contains_key(&old_key),!efficient_genesis);
                assert!(!w.state.objects.contains_key(QUARANTINE));
            }
            assert_eq!(w.state.objects.contains_key(&new_key),installed||efficient_genesis);
            assert_eq!(w.state.objects[REG].bytes,if rollback_at.is_some(){if repair{repaired_hash.as_bytes()}else{old_hash.as_bytes()}}else{new_hash.as_bytes()});
            assert_eq!(w.state.objects[REG].version,if rollback_at.is_some(){2}else{1});
            if structural_matrix&&!repair_valid{
                assert_eq!(paid,2);assert!(rollback_at.is_none());
                if !gas_stop{assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(0)));}
            }
            if finance_matrix{
                if deferred{assert!(pre_repair_paid<=1);if repair_reads>0{assert_eq!(pre_repair_paid,1);}}
                else if reference_only{assert_eq!(pre_repair_paid,paid-2);}
                else{assert_eq!(pre_repair_paid,0);}
            }
            if direct{
                assert_eq!(execs,2);assert_eq!(fallback_execs,0);assert_eq!(repair_reads,0);
                if !gas_stop{assert_eq!(paid,24);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(24)));}
            }
            if repair&&faulty{
                assert_eq!(w.state.objects.contains_key(&repaired_key),repair_written);
                if repair_written{assert_eq!(w.state.objects[&repaired_key].bytes,repaired.canonical_bytes());}
            }
            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&hash));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("{} size={size} first={first} mode={mode} structural={structural} direct={direct} deferred={deferred} reference_only={reference_only} pre_repair_paid={pre_repair_paid} digest_reg={digest_reg} repair_valid={repair_valid} isolate_old={isolate_old} moved_at={moved_at:?} unavailable_at={unavailable_at:?} gate_balance={gate_balance:?} faulty={faulty} recovery={recovery} skip_old_verification={skip_old_verification} repair={repair} repair_reads={repair_reads} repair_written={repair_written} mismatch={first_mismatch:?} wrong_writes={wrong_writes} rollback_at={rollback_at:?} fallback_execs={fallback_execs} root_hash={hash} install_A={install} root_B={} paid={paid} step={} execs={execs} registry_reads={registry_reads} installed={installed} adopted={adopted} gas_stop={gas_stop} fail_block={fail_block} at32_A={at32} exec_A={exec_fees} edit_action_slice_A={edit_fees} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} prefix_fees_A={} prefix_earned_A={} prefix_steps={} replay=true",
                if direct_matrix{"S29_EARNED_DIRECT_FALLBACK"}else if finance_matrix{"S29_EARNED_REPAIR_FINANCING"}else if structural_matrix{"S29_EARNED_STRUCTURAL_REPAIR"}else if failover_matrix{"S29_EARNED_RECOVERY_FAILOVER"}else if loss_matrix{"S29_EARNED_RECOVERY_VERSION_LOSS"}else if reserve_matrix{"S29_EARNED_RECOVERY_RESERVE"}else if repair_matrix{"S29_EARNED_CANDIDATE_REPAIR"}else if selective_matrix{"S29_EARNED_RECOVERY_VERIFY"}else{"S29_EARNED_ROLLBACK"},raw.len(),w.state.step,csv(&prefix_fees),csv(&prefix_earned),csv(&prefix_steps));
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_timed_polling_native(){timed_wait_matrix(&[0]);}

    #[test]
    fn s29_bounded_wait_matrix_native(){timed_wait_matrix(&[0,1,2]);}

    #[test]
    fn s29_retained_wait_matrix_native(){timed_wait_matrix(&[2,3]);}

    #[test]
    fn s29_two_stage_wait_matrix_native(){timed_wait_matrix(&[2,3,4]);}

    // B24 freezes two unseen deterministic arrival tapes, crossed with
    // stable or independently irregular version boundaries. Both unchanged
    // B22 policies are evaluated; no root sees these fixture labels or times.
    #[test]
    fn s29_fresh_wait_matrix_native(){
        wait_matrix(&[2,3],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"]);
    }

    #[test]
    fn s29_fused_offer_matrix_native(){
        wait_matrix(&[3,5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"]);
    }

    fn timed_wait_matrix(arms:&[u32]){
        wait_matrix(arms,&["STABLE","EVERY6"],&["BURST","SPARSE"]);
    }

    // B26 changes only exogenous finite capital and payment price.
    // Fixed B25 ordered root, no knowledge of the price grid or grants.
    #[test]
    fn s29_wait_liquidity_boundary_native(){
        wait_matrix_grid(&[5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[80,120,160,200],&[true],&[1500,3000]);
    }

    #[test]
    fn s29_strided_production_matrix_native(){
        wait_matrix_grid(&[5,6],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[80,120,160,200],&[false,true],&[1500]);
    }

    #[test]
    fn s29_staged_strided_matrix_native(){
        wait_matrix_grid(&[5,6,7,8],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[160,200],&[false,true],&[1500]);
    }

    fn wait_matrix(arms:&[u32],tapes:&[&str],arrivals:&[&str]){
        wait_matrix_grid(arms,tapes,arrivals,&[80,200],&[false,true],&[1500]);
    }

    #[test]
    fn s29_timed_price_order_native(){
        wait_matrix_price_order(&[5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[160,200],&[true],&[1500],&["FLAT","HIGH_FIRST","LOW_FIRST","ALTERNATING"]);
    }

    fn wait_matrix_grid(arms:&[u32],tapes:&[&str],arrivals:&[&str],prices:&[u64],representations:&[bool],grants:&[u64]){
        wait_matrix_price_order(arms,tapes,arrivals,prices,representations,grants,&["FLAT"]);
    }

    fn wait_matrix_price_order(arms:&[u32],tapes:&[&str],arrivals:&[&str],prices:&[u64],representations:&[bool],grants:&[u64],price_orders:&[&str]){
        for rows in [16u32,64]{
        for &tape in tapes{
        for &arrival in arrivals{
        for &price in prices{
        for &ordered in representations{
        for &arm in arms{
        for &grant in grants{
        for &price_order in price_orders{
            if (arm>=6&&ordered)||(arms.contains(&7)&&arm==5&&!ordered){continue;}
            let rate=64u64;
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{
                "STABLE"=>0,
                "EVERY6"=>(slot/6) as u64,
                "IRREGULAR"=>[3usize,8,14,19,22].iter().filter(|&&cut|slot>=cut).count() as u64,
                _=>panic!("unfrozen version tape")
            };
            let releases=match arrival{
                "BURST"=>(0..24u64).map(|j|4+128*(j/6)).collect::<Vec<_>>(),
                "SPARSE"=>(0..24u64).map(|j|4+20*j).collect::<Vec<_>>(),
                "JITTER"=>vec![7,15,48,53,80,99,111,146,151,174,208,219,236,270,273,310,328,341,374,392,407,436,455,487],
                "CLUSTER"=>vec![11,11,11,31,31,75,75,75,75,149,149,149,170,170,238,238,238,307,307,307,360,430,430,480],
                _=>panic!("unfrozen arrival tape")
            };
            assert_eq!(releases.len(),24);
            assert!(releases.windows(2).all(|w|w[0]<=w[1])&&releases[23]<512);
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            // All non-flat arms have exactly twelve high and twelve low
            // payments, differing only in their order. No root sees the tape.
            let payment=(0..24usize).map(|j|match price_order{
                "FLAT"=>price,
                "HIGH_FIRST"=>if j<12{price+80}else{price-80},
                "LOW_FIRST"=>if j<12{price-80}else{price+80},
                "ALTERNATING"=>if j%2==0{price+80}else{price-80},
                _=>panic!("unfrozen price order")
            }).collect::<Vec<_>>();
            let endowment=24*price;
            assert_eq!(payment.iter().sum::<u64>(),endowment);
            assert!(payment.iter().all(|p|*p>0));
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price:payment[j as usize]}).collect();
            let p=if arm==0{timed_poll_table_root(rows,ordered)}else if arm==5{fused_offer_wait_root(rows,ordered)}else if arm==6{strided_offer_wait_root(rows)}else if matches!(arm,7|8){staged_strided_wait_root(rows,if arm==7{4}else{25})}else{bounded_wait_table_root(rows,ordered,arm)};let hash=p.content_hash().unwrap();
            let raw=p.canonical_bytes();let root_bytes=raw.len();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=if arm==0{World::with_timed_table_escrow(cfg,sources,demands,endowment,rate,releases.clone())}
                else{World::with_local_wait_table_escrow(cfg,sources,demands,endowment,releases.clone())}.unwrap();
            assert_eq!(w.tick(None).code,Code::Ok);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut quota=grant-setup;let mut earned=0u64;let mut expired=0u64;
            let mut slot=0usize;let mut gas_stop=false;let mut failed_fee=0u64;
            let mut absent=0u64;let mut ready=0u64;let mut source_reads=0u64;let mut version_reads=0u64;
            let mut absent_fees=0u64;let mut return_fees=0u64;let mut returns=0u64;
            let mut post_complete=0u64;let mut first=None;let mut last=None;let mut latency=0u64;
            let mut invocation_start=0usize;let mut read=false;let mut promotions=0u64;
            let mut offer_reads=0u64;let mut offer_read_fees=0u64;let mut source_fees=0u64;let mut version_fees=0u64;let mut output_fees=0u64;
            let mut failure_block=String::from("none");let mut failure_pc=0usize;
            let mut failure_before=0u64;let mut failure_after=0u64;
            let mut failure_epoch=0usize;let mut failure_action=String::from("none");
            let mut epoch_start=[0u64;4];epoch_start[0]=grant;
            let mut epoch_min=[u64::MAX;4];epoch_min[0]=grant-setup;
            let mut wait:Option<(u64,u64,usize,bool)>=None;
            let mut cold_next=false;let mut cold_regs=0u64;let mut short_timeouts=0u64;
            let mut registrations=0u64;let mut register_fees=0u64;let mut wait_ticks=0u64;
            let mut wake_ready=0u64;let mut wake_timeout=0u64;let mut wait_fees=0u64;
            let mut rent_paid=0u64;let mut rent_remainder=0u64;let mut residency=0u64;
            let mut failed_kind="none";
            let mut epoch_credit=[0u64;4];let mut epoch_fees=[0u64;4];let mut epoch_end=[0u64;4];let mut epoch_completed=[0usize;4];
            epoch_fees[0]=setup;
            while w.state.step<512{
                let k=w.state.step;let epoch=(k/128) as usize;
                if k==128{expired=quota;quota=0;}
                let balance_before=quota+earned;
                if k%128==0{epoch_start[epoch]=balance_before;}
                let already_complete=slot==24;
                let waiting=wait.is_some();
                let pre_host=&w.state.organisms[&ORGANISM_ID];
                assert_eq!(pre_host.local_wait.is_some(),waiting);
                // Independent footprint: B21 waits forward only count.
                // B22 additionally forwards the actual live binding/table;
                // check bytes against the last settled generation, not the
                // future tape, and charge every retained logical copy.
                let footprint=if let Some((_,_,key_len,retain))=wait{
                    let c=pre_host.vm_continuation.as_ref().unwrap();
                    assert!(c.registers.is_empty());assert!(pre_host.pending_feedback.is_none());
                    let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                    let mut expected=vec![];
                    let mut retained=0u64;
                    if retain{
                        let prior_count=if slot==0{0}else{(0..slot).rev().take_while(|&j|generation(j)==generation(slot-1)).count() as u32};
                        let promoted=arm==7&&prior_count>=5;
                        if arm>=7{
                            expected.push(Value::U32(prior_count));
                            expected.push(Value::Bool(promoted));
                            retained+=5;
                        }
                        let (binding,bytes)=if slot==invocation_start{(vec![],vec![])}else{
                            let g=generation(slot-1);
                            let mut b=vec![0];b.extend_from_slice(&(7+g).to_le_bytes());
                            (b,table(g,ordered||promoted))
                        };
                        retained+=(binding.len()+bytes.len()) as u64;
                        expected.push(Value::Bytes(binding));expected.push(Value::Bytes(bytes));
                    }
                    expected.push(Value::U32((slot-invocation_start) as u32));
                    assert_eq!(forwarded,&expected);
                    assert!(pre_host.last_return.is_none());
                    retained+4+52+key_len as u64
                }else{0};
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;
                fees+=fee;credit+=r.a_credited;epoch_fees[epoch]+=fee;epoch_credit[epoch]+=r.a_credited;
                if already_complete{post_complete+=fee;}
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                // Disjoint fee attribution by actual yielded action. VM
                // microsteps preceding the action belong to the same slice,
                // not a claim of exact individual opcode attribution.
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key==OFFER=>{offer_read_fees+=fee;offer_reads+=1;},
                    Some(Action::Read{key,..}) if key==TABLE_VERSION=>version_fees+=fee,
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>source_fees+=fee,
                    Some(Action::Write{..})=>output_fees+=fee,
                    _=>{}
                }
                let e=w.state.table_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                let rent=e.idle_rent.unwrap();
                if waiting && r.code==Code::Ok{
                    let units=footprint*rate+rent_remainder;
                    let debit=units/(1024*128);rent_remainder=units%(1024*128);rent_paid+=debit;
                    assert_eq!(r.gas_charged,1+debit);assert_eq!(r.vm_gas_charged,0);
                    residency+=footprint;wait_ticks+=1;wait_fees+=fee;
                }
                assert_eq!(rent.paid_a,rent_paid);assert_eq!(rent.remainder,rent_remainder);
                assert_eq!(grant+credit,fees+expired+quota+earned);
                epoch_end[epoch]=earned;
                epoch_min[epoch]=epoch_min[epoch].min(balance_before).min(quota+earned);
                if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;
                    failed_kind=if waiting{"wait"}else if matches!(&w.audit.last().unwrap().action,Some(Action::WaitLocal{..})){"register"}else{"production_or_poll"};
                    failure_before=balance_before;failure_after=quota+earned;failure_epoch=epoch;
                    failure_action=match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==OFFER=>"offer",
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>"version",
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>"source",
                        Some(Action::Write{..})=>"write",
                        Some(Action::WaitLocal{..})=>"register",
                        None if waiting=>"wait",
                        None=>"vm",
                        _=>"other"
                    }.into();
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{
                        failure_block=c.block.clone();failure_pc=c.pc;
                    }
                    epoch_completed[epoch]=slot;break;}
                let h=&w.state.organisms[&ORGANISM_ID];
                let action=&w.audit.last().unwrap().action;
                match action{
                    Some(Action::Read{key,..}) if key==OFFER=>{
                        assert_eq!(r.a_credited,0);
                        let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                        if slot==24||k<releases[slot]{
                            assert_eq!(next,"poll_status");assert_eq!(r.code,Code::NotFound);
                            assert!(!w.state.objects.contains_key(OFFER));assert!(!read);
                            absent+=1;absent_fees+=fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);
                            let mut offer=vec![(slot+1) as u8;16];offer.push(((slot as u32*7+11)%rows) as u8);
                            assert_eq!(r.payload,offer);
                            if next=="poll_status"{
                                ready+=1;assert!(!read);
                                if matches!(arm,5|6|7|8){
                                    // First actual read is the only request
                                    // read. Its full binary feedback is then
                                    // forwarded, never observer-injected.
                                    assert_eq!(h.pending_feedback.as_ref().unwrap(),&r.binary_read_feedback());
                                    read=true;
                                }
                            }
                            else{
                                assert!(!matches!(arm,5|6|7|8));
                                assert_eq!(next,"status");assert!(!read);
                                let mut binding=vec![0];binding.extend_from_slice(&(7+generation(slot)).to_le_bytes());
                                let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                                assert_eq!(forwarded.first(),Some(&Value::Bytes(binding)));
                                assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(generation(slot),ordered))));
                                read=true;
                            }
                        }
                    },
                    Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                        assert!(slot<24&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.payload,(7+generation(slot)).to_le_bytes());assert_eq!(r.a_credited,0);version_reads+=1;
                        if matches!(arm,5|6|7|8){
                            assert!(read);
                            let mut offer=vec![0];offer.extend(w.state.objects[OFFER].bytes.clone());
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.get(if arm>=7{2}else{0}),Some(&Value::Bytes(offer)));
                        }
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                        assert!(slot<24&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.payload,table(generation(slot),false));assert_eq!(r.a_credited,0);source_reads+=1;
                        if matches!(arm,5|6|7|8){
                            assert!(read);
                            let mut offer=vec![0];offer.extend(w.state.objects[OFFER].bytes.clone());
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.get(if arm>=7{2}else{0}),Some(&Value::Bytes(offer)));
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert!(slot<24&&read&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        let nonce=vec![(slot+1) as u8;16];
                        let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                        let mut out=nonce;out.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                        assert_eq!(key,&expected_key);assert_eq!(bytes,&out);assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,out);assert_eq!(r.a_credited,payment[slot]);
                        if arm>=7{
                            let prior=(0..slot).rev().take_while(|&j|generation(j)==generation(slot)).count() as u32;
                            let promoted=arm==7&&prior>=4;
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::U32(prior)));
                            assert_eq!(forwarded.get(1),Some(&Value::Bool(promoted)));
                            assert_eq!(forwarded.get(3),Some(&Value::Bytes(table(generation(slot),promoted))));
                            if promoted&&prior==4{promotions+=1;}
                        }
                        assert!(!w.state.objects.contains_key(OFFER));
                        latency+=k-releases[slot];if first.is_none(){first=Some(k);}last=Some(k);
                        slot+=1;read=false;
                    },
                    Some(Action::WaitLocal{mode,key,duration,..})=>{
                        assert!(arm>0&&!waiting&&!read);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        assert!(h.local_wait.is_some()&&h.pending_feedback.is_none());
                        // An offer may arrive between the missing poll and the request.
                        let retain=matches!(arm,3|5|6|7|8)||(arm==4&&!cold_next);
                        let expected=if arm==1{(0,"",8)}else if arm==4&&!cold_next{(1,OFFER,16)}else{(1,OFFER,64)};
                        assert_eq!((*mode,key.as_str(),*duration),expected);
                        if arm==4&&cold_next{cold_regs+=1;cold_next=false;}
                        wait=Some((k,k+u64::from(*duration),key.len(),retain));registrations+=1;register_fees+=fee;
                    },
                    None if waiting=>{
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert!(!read);
                        let (requested,expires,_,retain)=wait.unwrap();assert!(k>requested);
                        let actual_ready=slot<24&&k>=releases[slot];
                        assert_eq!(w.state.objects.contains_key(OFFER),actual_ready);
                        let reason=if arm>=2&&actual_ready{1}else if k>=expires{0}else{2};
                        assert_eq!(r.payload,vec![reason]);
                        if reason==2{assert!(h.local_wait.is_some()&&h.pending_feedback.is_none());}
                        else{
                            assert!(h.local_wait.is_none());
                            let fb:ActionResult=serde_json::from_slice(h.pending_feedback.as_ref().unwrap()).unwrap();
                            assert_eq!(fb.payload,vec![reason]);assert_eq!(fb.gas_charged,2);
                            wait=None;if reason==1{wake_ready+=1;}else{wake_timeout+=1;
                                if arm==4&&retain{cold_next=true;short_timeouts+=1;}
                            }
                        }
                    },
                    None=>{
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert!(!read);
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert_eq!(h.last_return,Some(Value::U32((slot-invocation_start) as u32)));
                        invocation_start=slot;returns+=1;return_fees+=fee;
                    },
                    _=>panic!("unexpected timed polling action")
                }
                epoch_completed[epoch]=slot;
            }
            assert_eq!(credit,payment[..slot].iter().sum::<u64>());assert!(ready>=slot as u64);
            assert_eq!(registrations,wake_ready+wake_timeout+u64::from(wait.is_some()));
            assert_eq!(wait_fees,wait_ticks+rent_paid);
            if matches!(arm,3|5|6|7|8){assert_eq!(returns,0,"retry bound must not truncate this horizon");}
            if matches!(arm,5|6|7|8){assert!(offer_reads<=absent+ready+1);}
            let attributed=offer_read_fees+source_fees+version_fees+output_fees;
            assert!(attributed<=fees);let other_fees=fees-attributed;
            if arm==4{assert_eq!(short_timeouts,cold_regs+u64::from(cold_next));assert!(returns<=cold_regs);}
            assert!(absent_fees+return_fees+register_fees+wait_fees<=fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut out=nonce;out.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,out);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            let csv=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let completed_csv=epoch_completed.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            if arms.len()>1||arms==[5]{
                println!("S29_BOUNDED_WAIT arm={arm} grant={grant} rows={rows} tape={tape} arrival={arrival} price={price} price_order={price_order} endowment_A={endowment} ordered={ordered} root_hash={hash} root_B={root_bytes} completed={slot} step={} gas_stop={gas_stop} failed_kind={failed_kind} failure_block={failure_block} failure_pc={failure_pc} failure_epoch={failure_epoch} failure_action={failure_action} failure_before_A={failure_before} failure_after_A={failure_after} failed_fee_A={failed_fee} offer_reads={offer_reads} offer_read_fees_A={offer_read_fees} version_fees_A={version_fees} source_fees_A={source_fees} output_fees_A={output_fees} other_fees_A={other_fees} first={first:?} last={last:?} latency_ticks={latency} absent={absent} absent_fees_A={absent_fees} ready={ready} returns={returns} return_fees_A={return_fees} registrations={registrations} cold_regs={cold_regs} promotions={promotions} short_timeouts={short_timeouts} register_fees_A={register_fees} wait_ticks={wait_ticks} wake_ready={wake_ready} wake_timeout={wake_timeout} wait_fees_A={wait_fees} rent_paid_A={rent_paid} residency_Bticks={residency} rent_remainder={rent_remainder} source_reads={source_reads} version_reads={version_reads} post_complete_A={post_complete} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_start_A={} epoch_min_A={} epoch_completed={completed_csv} replay=true",
                    w.state.step,csv(epoch_fees),csv(epoch_credit),csv(epoch_end),csv(epoch_start),
                    epoch_min.iter().map(|x|if *x==u64::MAX{"NA".into()}else{x.to_string()}).collect::<Vec<String>>().join(","));
            }else{
            println!("S29_TIMED_POLL rows={rows} tape={tape} arrival={arrival} price={price} ordered={ordered} root_hash={hash} completed={slot} step={} gas_stop={gas_stop} failed_fee_A={failed_fee} first={first:?} last={last:?} latency_ticks={latency} absent={absent} absent_fees_A={absent_fees} ready={ready} returns={returns} return_fees_A={return_fees} source_reads={source_reads} version_reads={version_reads} post_complete_A={post_complete} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_completed={completed_csv} replay=true",
                w.state.step,csv(epoch_fees),csv(epoch_credit),csv(epoch_end));
            }
        }
        }
        }
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_table_durability_ablation_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in [0u32,5,6,7]{
                let p=match mode{0=>refreshing_table_root(0,rows,queries),5=>volatile_table_root(rows,None),6=>volatile_table_root(rows,Some(24)),7=>volatile_table_root(rows,Some(4)),_=>unreachable!()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                
                let mut first_ordered=None;let mut first_ordered_paid=0u64;
                let mut boundary_balance=None;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let ordered=mode==5||(mode==7&&slot>=4);
                    let retained=table(g,ordered);
                    
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile arm wrote artifact"),
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile arm read artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                            if ordered&&first_ordered.is_none(){first_ordered=Some(slot);first_ordered_paid=credit;}
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot==4{boundary_balance=Some(w.state.nodes[&NodeId::A].gas_available);}
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    if mode==5{assert_eq!(first_ordered,Some(0));}else if mode==7{assert_eq!(first_ordered,Some(4));}else{assert_eq!(first_ordered,None);}
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    assert!(!w.state.objects.contains_key(&key_for(&binding)));
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                if mode==7&&first_ordered.is_some(){assert_eq!(first_ordered,Some(4));assert_eq!(first_ordered_paid,4*price);}
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_VOLATILE_TABLE first_ordered={first_ordered:?} prior_credit_A={first_ordered_paid} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Build a compact tag -> physical row index from actual source bytes.
    // Source remains in continuation; only the version-bound index is durable.
    fn compact_table_index_root(rows:u32,durable:bool)->Program{
        let mut p=refreshing_table_root(2,rows,24);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut loop_ctx=ctx.clone();loop_ctx.extend([Param{id:94,ty:Type::Bytes},Param{id:95,ty:Type::U32}]);
        let mut idx_ctx=ctx.clone();idx_ctx.push(Param{id:94,ty:Type::Bytes});
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="table_prepare").unwrap();
        b.instructions.truncate(3);
        b.instructions.extend([i(94,literal(&vec![0;rows as usize])),i(95,Op::ConstU32(0))]);
        b.terminator=Terminator::Jump{target:"index_loop".into(),args:vec![93,12,90,94,95]};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"artifact_written"|"artifact_read"|"artifact_shape"|"artifact_binding"|"artifact_load"));
        f.blocks.extend([
            Block{id:"index_loop".into(),params:loop_ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatScoped{limit:rows,aggregate_limit:rows*6,scope:90,body:"index_row".into(),body_args:vec![93,91,90,94,95],done:"index_done".into(),done_args:vec![93,91,90,94]}},
            Block{id:"index_row".into(),params:loop_ctx,instructions:vec![
                i(10,Op::Add(95,95)),i(11,Op::Add(10,10)),i(12,Op::Add(11,11)),i(13,Op::Add(12,12)),i(14,Op::Add(13,13)),
                i(15,Op::ByteAt(91,14)),i(16,Op::ReplaceByte(94,15,95)),i(17,Op::ConstU32(1)),i(18,Op::Add(95,17))],
                terminator:Terminator::Jump{target:"index_loop".into(),args:vec![93,91,90,16,18]}},
            Block{id:"index_done".into(),params:idx_ctx.clone(),instructions:if durable{vec![
                i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21)),i(23,Op::Concat(93,94)),i(24,Op::ConstU32(u32::MAX))
            ]}else{vec![i(25,Op::Concat(91,94))]},
                terminator:if durable{Terminator::Yield{call:WorldCall::Write,args:vec![22,23,24],next:"index_written".into(),next_args:vec![93,91,90]}}
                else{Terminator::Jump{target:"read_query".into(),args:vec![93,25,90]}}}
        ]);
        if durable{
            f.blocks.extend([
                Block{id:"index_written".into(),params:fb.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                    terminator:Terminator::Branch{condition:13,if_true:"index_read".into(),true_args:vec![93,91,90],if_false:"end".into(),false_args:vec![93,91,90]}},
                Block{id:"index_read".into(),params:ctx.clone(),instructions:vec![i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21))],
                    terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"index_shape".into(),next_args:vec![93,91,90]}},
                Block{id:"index_shape".into(),params:fb.clone(),instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(rows+10)),i(12,Op::EqU32(10,11))],
                    terminator:Terminator::Branch{condition:12,if_true:"index_binding".into(),true_args:vec![93,91,90,2],if_false:"end".into(),false_args:vec![93,91,90]}},
                Block{id:"index_binding".into(),params:fb.clone(),instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93)),i(14,Op::ConstU32(10)),i(15,Op::ConstU32(rows)),i(16,Op::Slice(2,14,15)),i(17,Op::Concat(91,16))],
                    terminator:Terminator::Branch{condition:13,if_true:"read_query".into(),true_args:vec![93,17,90],if_false:"end".into(),false_args:vec![93,91,90]}}
            ]);
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        b.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),i(20,Op::ConstU32(rows*32)),i(21,Op::Add(20,11)),i(22,Op::ByteAt(91,21)),
            i(12,Op::Add(22,22)),i(13,Op::Add(12,12)),i(14,Op::Add(13,13)),i(15,Op::Add(14,14)),i(16,Op::Add(15,15)),i(17,Op::ConstU32(3)),i(18,Op::Add(16,17)),i(19,Op::ConstU32(29)),i(42,Op::Slice(91,18,19))];
        p.validate().expect("compact physical row index");p
    }

    #[test]
    fn s29_compact_table_index_native(){
        let key_for=|binding:&[u8]|format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
        for rows in [16u32,64]{
        for queries in [24u32]{
        for tape in ["STABLE","EVERY4"]{
            let generation=|slot:usize|->u64{match tape{"STABLE"=>0,"HALF"=>u64::from(slot>=queries as usize/2),_=>slot as u64/4}};
            let value=|tag:u8,g:u64| (0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool| (0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let requests=(0..queries).map(|j|{
                let tag=((j*7+11)%rows) as u8;
                let nonce=vec![(j+1) as u8;16];let mut input=nonce.clone();input.push(tag);
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                let mut expected=nonce;expected.extend(value(tag,generation(j as usize)));(input,key,expected)
            }).collect::<Vec<_>>();
            let generations=generation(queries as usize-1)+1;
            for grant in [1500u64,12000]{
            for price in [80u64,200,320]{
            for mode in [0u32,5,8,9]{
                let p=match mode{0=>refreshing_table_root(0,rows,queries),5=>volatile_table_root(rows,None),8=>compact_table_index_root(rows,false),9=>compact_table_index_root(rows,true),_=>unreachable!()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let sources=(0..generations).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
                let demands=(0..queries).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
                let endowment=price*queries as u64;
                let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));assert_eq!(r.code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                let initial=w.state.nodes[&NodeId::A].gas_available;
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;let mut slot=0usize;let mut read=false;
                let mut source_reads=0u64;let mut version_reads=0usize;
                
                let mut gas_stop=false;let mut failed_fee=0u64;let mut credit=0u64;
                
                let mut first_ordered=None;let mut first_ordered_paid=0u64;let mut built=std::collections::BTreeSet::new();let mut loaded=std::collections::BTreeSet::new();let mut index_fees=0u64;
                let mut boundary_balance=None;
                assert_eq!(initial+setup,grant);
                for _ in 0..(3*queries+3*generations as u32+4){
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);let rr=replay.tick_autonomous(ORGANISM_ID);
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,initial+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    // First real resource refusal is a censored observation, not success.
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;break;}
                    assert_eq!(r.code,Code::Ok);
                    let g=generation(slot.min(queries as usize-1));
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let ordered=mode!=0;
                    let raw_table=table(g,false);
                    let mut index=vec![0;rows as usize];for (physical,rec) in raw_table.chunks_exact(32).enumerate(){index[rec[0] as usize]=physical as u8;}
                    let mut retained=table(g,mode==5);if mode>=8{retained.extend_from_slice(&index);}
                    let mut index_artifact=binding.clone();index_artifact.extend_from_slice(&index);
                    
                    let paid_action=matches!(&w.audit.last().unwrap().action,Some(Action::Write{key,..}) if key.starts_with("/self/artifact-result/"));
                    assert_eq!(r.a_credited,if paid_action{price}else{0});
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(version_reads,slot);assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);version_reads+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(version_reads,slot+1);assert_eq!(source_reads,g);
                            assert_eq!(r.payload,table(g,false));source_reads+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,9);assert!(built.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(bytes,&index_artifact);assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,index_artifact);index_fees+=fee;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding.clone()),Value::Bytes(raw_table.clone()),Value::U32(slot as u32)]);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,9);assert!(built.contains(&g));assert!(loaded.insert(g));assert_eq!(key,&key_for(&binding));assert_eq!(r.payload,index_artifact);index_fees+=fee;
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(source_reads,g+1);assert!(!read&&slot<requests.len());assert_eq!(key,OFFER);
                            assert_eq!(version_reads,slot+1);assert_eq!(r.payload,requests[slot].0);read=true;
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let f=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(f.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(f.get(1),Some(&Value::Bytes(retained)));
                            if ordered&&first_ordered.is_none(){first_ordered=Some(slot);first_ordered_paid=credit;}
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<requests.len());assert_eq!(key,&requests[slot].1);assert_eq!(bytes,&requests[slot].2);
                            assert_eq!(*expected_version,None);assert_eq!(w.state.objects[key].bytes,requests[slot].2);
                            slot+=1;read=false;
                            if slot==4{boundary_balance=Some(w.state.nodes[&NodeId::A].gas_available);}
                            if slot<requests.len(){
                                let next=generation(slot);
                                assert_eq!(w.state.objects[OFFER],Object{owner:0,version:slot as u64,bytes:requests[slot].0.clone()});
                                assert_eq!(w.state.objects["/public/E001/compose"],Object{owner:0,version:7+next,bytes:table(next,false)});
                            }
                        },
                        None=>{},
                        _=>panic!("unexpected refresh action")
                    }
                }
                if !gas_stop{
                    assert_eq!(slot,queries as usize);assert_eq!(source_reads,generations);assert_eq!(version_reads,slot);
                    if mode!=0{assert_eq!(first_ordered,Some(0));}else{assert_eq!(first_ordered,None);}
                    assert_eq!(built.len(),if mode==9{generations as usize}else{0});assert_eq!(built,loaded);
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(queries)));
                }else{
                    assert!(slot<=queries as usize);assert!(source_reads<=generations);
                    assert!(version_reads>=slot&&version_reads<=slot+1);
                    
                }
                for (j,req) in requests.iter().enumerate(){
                    if j<slot{assert_eq!(w.state.objects[&req.1].bytes,req.2);}
                    else{assert!(!w.state.objects.contains_key(&req.1));}
                }
                for g in 0..generations{
                    let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    if built.contains(&g){let mut expected=binding.clone();let mut index=vec![0;rows as usize];for (physical,rec) in table(g,false).chunks_exact(32).enumerate(){index[rec[0] as usize]=physical as u8;}expected.extend(index);assert_eq!(w.state.objects[&key_for(&binding)].bytes,expected);}else{assert!(!w.state.objects.contains_key(&key_for(&binding)));}
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                assert_eq!(credit,price*slot as u64);
                assert!(loaded.is_subset(&built));assert_eq!(first_ordered_paid,0);
                // Credits are fungible in this single-epoch contract; coverage
                // does not prove exclusive spending of earned units.
                let net=credit as i64-(setup+fees) as i64;
                let payer=endowment-credit;
                println!("S29_COMPACT_TABLE_INDEX index_writes={} index_reads={} index_A={index_fees} first_ordered={first_ordered:?} prior_credit_A={first_ordered_paid} boundary_A={boundary_balance:?} mode={mode} rows={rows} queries={queries} tape={tape} grant={grant} price={price} credit_A={credit} payer_A={payer} net_A={net} generations={generations} completed={slot} gas_stop={gas_stop} failed_fee_A={failed_fee} source_reads={source_reads} version_reads={version_reads} root_B={} setup_A={setup} fees_A={fees} lifecycle_A={} final_A={} storage_B={} replay=true",
                    built.len(),loaded.len(),raw.len(),setup+fees,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
            }
            }
            }
        }
        }
        }
    }

    // Produce twelve results before optional durability. Both matched arms
    // probe the same actual version-keyed cache; only the save flag differs.
    fn deferred_table_checkpoint_root(rows:u32,save:bool)->Program{
        let mut p=volatile_table_root(rows,None);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let bc=vec![Param{id:93,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut bf=bc.clone();bf.push(Param{id:2,ty:Type::Bytes});
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let key_ops=||vec![i(20,literal(b"/self/table-artifact/")),i(21,Op::HexEncode(93)),i(22,Op::Concat(20,21))];
        let b=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=12;}else{panic!("bound");}
        let b=f.blocks.iter_mut().find(|b|b.id=="bind_version").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="checkpoint_probe".into();}else{panic!("bind");}
        let b=f.blocks.iter_mut().find(|b|b.id=="end").unwrap();
        b.instructions=vec![i(10,Op::ConstU32(12)),i(11,Op::EqU32(90,10))];
        b.terminator=Terminator::Branch{condition:11,if_true:"checkpoint_save_probe".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]};
        f.blocks.extend([
            Block{id:"checkpoint_probe".into(),params:bc.clone(),instructions:key_ops(),
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"checkpoint_status".into(),next_args:vec![93,90]}},
            Block{id:"checkpoint_status".into(),params:bf.clone(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(2)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"source_start".into(),true_args:vec![93,90],if_false:"checkpoint_shape".into(),false_args:vec![93,90,2]}},
            Block{id:"checkpoint_shape".into(),params:bf.clone(),instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(rows*32+10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_bind".into(),true_args:vec![93,90,2],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_bind".into(),params:bf,instructions:vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(9)),i(12,Op::Slice(2,10,11)),i(13,Op::EqBytes(12,93)),i(14,Op::ConstU32(10)),i(15,Op::ConstU32(rows*32)),i(16,Op::Slice(2,14,15))],
                terminator:Terminator::Branch{condition:13,if_true:"read_query".into(),true_args:vec![93,16,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save_probe".into(),params:ctx.clone(),instructions:key_ops(),
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![22],next:"checkpoint_save_check".into(),next_args:vec![93,91,90]}},
            Block{id:"checkpoint_save_check".into(),params:fb.clone(),instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::ConstU32(2)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"checkpoint_save_gate".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save_gate".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstBool(save))],
                terminator:Terminator::Branch{condition:10,if_true:"checkpoint_save".into(),true_args:vec![93,91,90],if_false:"checkpoint_return".into(),false_args:vec![90]}},
            Block{id:"checkpoint_save".into(),params:ctx,instructions:{
                let mut v=key_ops();v.extend([i(23,Op::Concat(93,91)),i(24,Op::ConstU32(u32::MAX))]);v},
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![22,23,24],next:"checkpoint_saved".into(),next_args:vec![90]}},
            Block{id:"checkpoint_saved".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],instructions:vec![],
                terminator:Terminator::Return{value:90}},
            Block{id:"checkpoint_return".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],terminator:Terminator::Return{value:90}}
        ]);
        p.validate().expect("deferred table checkpoint");p
    }

    #[test]
    fn s29_deferred_table_checkpoint_native(){
        for rows in [16u32,64]{
        for changed in [false,true]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|u64::from(changed&&slot>=12);
            let sources=(0..=u64::from(changed)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            if mode==0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=12;}else{panic!("bound");}
                p.validate().unwrap();
            }
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;2];
            let mut sources_read=[0u32;2];let mut cache_hits=[0u32;2];let mut writes=[0u32;2];let mut failed=false;
            let mut reset=false;let mut boundary=None;let mut paid_before_save=[0u64;2];
            let mut built=std::collections::BTreeSet::new();
            for phase in 0..2{
                if phase==1{
                    assert_eq!(slot,12);
                    boundary=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    reset=true;
                }
                let mut read=false;
                for _ in 0..48{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;break;}
                    let g=u64::from(changed&&phase==1);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<12*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,12*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==12*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,12*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,12*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<12*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<12*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,12*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                let expect_hit=phase==1&&mode==2&&!changed;
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode==2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_DEFERRED_CHECKPOINT mode={mode} rows={rows} changed={changed} grant={grant} price={price} completed={slot} gas_stop={failed} reset={reset} boundary_A={boundary:?} source_reads0={} source_reads1={} cache_hits0={} cache_hits1={} writes0={} writes1={} prior_credit0={} prior_credit1={} setup_A={setup} phase0_A={} phase1_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                sources_read[0],sources_read[1],cache_hits[0],cache_hits[1],writes[0],writes[1],paid_before_save[0],paid_before_save[1],phase_fees[0],phase_fees[1],credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_repeated_table_recovery_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    boundaries[phase-1]=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode==2&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode==2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            println!("S29_REPEATED_RECOVERY mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_earned_only_table_epochs_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode==2)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    }
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_eq!(mode,2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode==2&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode==2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_EARNED_EPOCHS expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_continuation_carry_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    }
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);
                    // At the exact same settled prefix, retain or clear
                    // continuation and pending receipt. Neither arm is
                    // allowed to undo the already committed payment.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_CONTINUATION_CARRY clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_continuation_footprint_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    }
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            println!("S29_CONTINUATION_FOOTPRINT idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_idle_residency_rent_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        for mode in [2u32,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical root within each raw/ordered pair.
            let ordered=mode>=2;let clear=mode%2==1;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_rented_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if clear{assert_eq!(rent_paid,0);}
            println!("S29_IDLE_RENT rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_compact_awaiting_rent_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        let mut reference=None::<Vec<(Option<Action>,ActionResult)>>;
        for mode in [2u32,4,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            // Same canonical ordered root across all three representations.
            let ordered=true;let clear=mode==3;let compact=mode==4;
            let p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=if compact{World::with_compacted_rented_table_escrow(cfg,sources,demands,endowment,rate)}
                else{World::with_rented_table_escrow(cfg,sources,demands,endowment,rate)}.unwrap();
            let mut active_trace=Vec::<(Option<Action>,ActionResult)>::new();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // Idle via ordinary world ticks through the next grant
                    // boundary, never editing balances or epoch metadata.
                    // Clear before the idle interval in the clear arm.
                    // The previously committed payment is unchanged.
                    if clear{
                        for world in [&mut w,&mut replay]{
                            let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                            h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                        }
                        resets+=1;
                    }else{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        if clear{assert_eq!((logical,serialized),(0,0));}
                        else{assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;
                for _ in 0..30{
                    if slot==6*(phase+1){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    active_trace.push((action.clone(),r.clone()));
                    if compact{
                        let h=&w.state.organisms[&ORGANISM_ID];
                        if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                            assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        }
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>panic!("unexpected early return"),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                // The common measurement endpoint is the settled write,
                // before return/next-query bookkeeping in either arm.
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||clear||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                assert!(h.pending_feedback.is_some());
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(paused_payload[phase]>=rows as u64*32);
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if clear{assert_eq!(rent_paid,0);}
            let mut matched=0usize;
            if mode==2{reference=Some(active_trace.clone());}
            if compact{
                let baseline=reference.as_ref().unwrap();
                matched=baseline.len().min(active_trace.len());
                assert_eq!(&baseline[..matched],&active_trace[..matched]);
                assert!(matched>0);
            }
            println!("S29_COMPACT_AWAITING compact={compact} matched_active={matched} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} clear={clear} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_return_release_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        for mode in [0u32,1]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let ordered=true;let release=mode==1;
            let mut p=volatile_table_root(rows,None);
            if release{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
                p.validate().unwrap();
            }
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_reentrant_rented_table_escrow(cfg,sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // No intervention in organism state: both arms pause
                    // scheduling, release arm has itself returned.
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if release{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert_eq!(h.last_return,Some(Value::U32(6)));
                    }else{
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));
                        if release{assert_eq!(logical,4);}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;let mut returned=false;
                for _ in 0..32{
                    if slot==6*(phase+1)&&(!release||returned){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                        assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        assert!(h.last_return.is_none());
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(slot,6*phase+version_reads[phase] as usize);assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);version_reads[phase]+=1;
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>{
                            assert!(release&&slot==6*(phase+1)&&!returned&&!read);
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32(6)));
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            returned=true;returns+=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||release||tape=="EVERY_PHASE"));
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                if release{
                    assert!(returned);assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                    assert_eq!(paused_payload[phase],4);
                }else{
                    assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                    assert!(h.pending_feedback.is_some());
                    assert!(paused_payload[phase]>=rows as u64*32);
                }
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            if !failed{assert_eq!(returns,if release{4}else{0});}
            println!("S29_RETURN_RELEASE release={release} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    // Six-result decision opportunity, independent of source generation.
    // All policies share the same sensor/branch graph and ordinary VM calls.
    fn version_release_root(rows:u32,policy:u32)->Program{
        assert!(policy<=2);
        let mut p=volatile_table_root(rows,None);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="advance").unwrap();
        b.instructions.extend([i(12,Op::ConstU32(6)),i(13,Op::Mod(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))]);
        b.terminator=Terminator::Branch{condition:15,if_true:"release_probe".into(),true_args:vec![93,91,11],if_false:"header".into(),false_args:vec![93,91,11]};
        f.blocks.extend([
            Block{id:"release_probe".into(),params:ctx.clone(),instructions:vec![i(10,literal(TABLE_VERSION.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"release_decide".into(),next_args:vec![93,91,90]}},
            Block{id:"release_decide".into(),params:fb.clone(),instructions:vec![i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"release_fresh".into(),true_args:vec![93,91,90],if_false:"release_stale".into(),false_args:vec![93,91,90]}},
            Block{id:"release_fresh".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"release_return".into(),true_args:vec![90],if_false:"release_pause".into(),false_args:vec![93,91,90]}},
            Block{id:"release_stale".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"release_pause".into(),true_args:vec![93,91,90],if_false:"release_return".into(),false_args:vec![90]}},
            Block{id:"release_return".into(),params:vec![Param{id:90,ty:Type::U32}],instructions:vec![],terminator:Terminator::Return{value:90}},
            // A second ordinary paid read provides a schedulable yield after
            // the decision. Its response is NOT used as future knowledge.
            Block{id:"release_pause".into(),params:ctx,instructions:vec![i(10,literal(TABLE_VERSION.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"release_resume".into(),next_args:vec![93,91,90]}},
            Block{id:"release_resume".into(),params:fb,instructions:vec![],terminator:Terminator::Jump{target:"header".into(),args:vec![93,91,90]}}
        ]);
        p.validate().expect("version-conditioned release");p
    }

    #[test]
    fn s29_version_release_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [80u64,200]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let ordered=true;
            let p=version_release_root(rows,mode);
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_reentrant_rented_table_escrow(cfg,sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];
            let mut released=[0u32;4];let mut probes=[0u32;4];let mut stale=[0u32;4];let mut pause_reads=[0u32;4];let mut last_release_slot=0usize;let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // No intervention in organism state: both arms pause
                    // scheduling, release arm has itself returned.
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if released[phase-1]==1{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert!(matches!(h.last_return,Some(Value::U32(_))));
                    }else{
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));
                        if released[phase-1]==1{assert_eq!(logical,4);}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;let mut decided=false;
                let next_g=generation((6*(phase+1)).min(23));
                let changed=next_g!=generation(6*phase);
                let expect_release=mode==1||(mode==2&&changed);
                for _ in 0..34{
                    if slot==6*(phase+1)&&decided{break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                        assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        assert!(h.last_return.is_none());
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                            if slot==6*(phase+1){
                                assert_eq!(r.payload,(7+next_g).to_le_bytes());
                                let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                                if next=="release_decide"{
                                    assert_eq!(probes[phase],0);probes[phase]=1;stale[phase]=u32::from(changed);
                                }else{
                                    assert_eq!(next,"release_resume");assert_eq!(probes[phase],1);assert!(!expect_release);
                                    assert_eq!(pause_reads[phase],0);pause_reads[phase]=1;decided=true;
                                }
                            }else{
                                assert_eq!(slot,6*phase+version_reads[phase] as usize);
                                assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());version_reads[phase]+=1;
                            }
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>{
                            assert!(expect_release&&slot==6*(phase+1)&&!decided&&!read);assert_eq!(probes[phase],1);
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32((slot-last_release_slot) as u32)));last_release_slot=slot;
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            decided=true;returns+=1;released[phase]=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                assert_eq!(sources_read[phase],u32::from(phase==0||released[phase-1]==1||generation(6*(phase-1))!=generation(6*phase)));
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(decided);assert_eq!(probes[phase],1);assert_eq!(released[phase],u32::from(expect_release));
                assert_eq!(pause_reads[phase],u32::from(!expect_release));
                if expect_release{
                    assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                    assert_eq!(paused_payload[phase],4);
                }else{
                    assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                    assert!(h.pending_feedback.is_some());
                    assert!(paused_payload[phase]>=rows as u64*32);
                }
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            assert_eq!(returns,released.iter().sum::<u32>());
            println!("S29_VERSION_RELEASE released={} probes={} stale={} pause_reads={} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(released),csv32(probes),csv32(stale),csv32(pause_reads),csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    #[test]
    fn s29_shifted_release_native(){
        for rows in [16u32,64]{
        for tape in ["PAIRS","EARLY","LATE"]{
        for grant in [1500u64]{
        for rate in [64u64,128]{
        for price in [200u64]{
        for mode in [0u32,1,2]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"PAIRS"=>u64::from(slot>=12),"EARLY"=>u64::from(slot>=5)+u64::from(slot>=17),_=>u64::from(slot>=7)+u64::from(slot>=19)};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let ordered=true;
            let mut p=if mode==2{version_release_root(rows,2)}else{volatile_table_root(rows,None)};
            if mode==1{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
                p.validate().unwrap();
            }
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_reentrant_rented_table_escrow(cfg,sources,demands,endowment,rate).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut version_reads=[0u32;4];let mut failed=false;
            let mut returns=0u32;let mut return_fees=0u64;let mut boundaries=[None;3];
            let mut released=[0u32;4];let mut probes=[0u32;4];let mut stale=[0u32;4];let mut pause_reads=[0u32;4];let mut last_release_slot=0usize;let mut failed_fee=0u64;
            let mut quota=grant.checked_sub(setup).unwrap();let mut earned=0u64;let mut expired=0u64;
            let mut earned_after=[0u64;4];let mut earned_before=[0u64;4];let mut completed_after=[0usize;4];
            // Count actual payload copies, not estimated physical heap size.
            // Serialization includes the continuation metadata separately.
            let footprint=|world:&World|{
                let h=&world.state.organisms[&ORGANISM_ID];
                let value_bytes=|v:&Value|->u64{match v{
                    Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64
                }};
                let mut logical=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
                let mut serialized=h.pending_feedback.as_ref().map_or(0,|b|serde_json::to_vec(b).unwrap().len() as u64);
                if let Some(c)=&h.vm_continuation{
                    logical+=c.registers.values().map(&value_bytes).sum::<u64>();
                    if let Some(a)=&c.awaiting{logical+=a.forwarded.iter().map(&value_bytes).sum::<u64>();}
                    serialized+=serde_json::to_vec(c).unwrap().len() as u64;
                }
                if let Some(v)=&h.last_return{logical+=value_bytes(v);serialized+=serde_json::to_vec(v).unwrap().len() as u64;}
                (logical,serialized)
            };
            let mut rent_paid=0u64;let mut remainder=0u64;let mut rent_phase=[0u64;4];let mut rent_stop=false;let mut refused_rent=0u64;
            let mut idle_ticks=[0u64;4];let mut idle_payload_bt=[0u64;4];let mut idle_serial_bt=[0u64;4];
            let mut active_payload_bt=[0u64;4];let mut active_serial_bt=[0u64;4];
            let mut paused_payload=[0u64;4];let mut paused_serial=[0u64;4];let mut peak_payload=0u64;let mut peak_serial=0u64;
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(0));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota);
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    // No intervention in organism state: both arms pause
                    // scheduling, release arm has itself returned.
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if released[phase-1]==1{
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert!(matches!(h.last_return,Some(Value::U32(_))));
                    }else{
                        assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                        assert!(h.pending_feedback.is_some());
                    }
                    let target=128*phase as u64;
                    assert!(w.state.step<=target);
                    while w.state.step<=target{
                        let crossing=w.state.step==target;
                        let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                        assert_eq!((logical,serialized),(paused_payload[phase-1],paused_serial[phase-1]));
                        if released[phase-1]==1{assert_eq!(logical,4);}
                        let units=logical*rate+remainder;let expected_fee=units/(1024*128);
                        let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.vm_gas_charged+r.a_credited,0);
                        if crossing{expired+=quota;quota=0;}
                        if expected_fee>quota+earned{
                            assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                            failed=true;rent_stop=true;refused_rent=expected_fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,expected_fee);
                            idle_ticks[phase]+=1;idle_payload_bt[phase]+=logical;idle_serial_bt[phase]+=serialized;
                            remainder=units%(1024*128);rent_paid+=expected_fee;rent_phase[phase]+=expected_fee;
                            fees+=expected_fee;phase_fees[phase]+=expected_fee;
                            let debit=expected_fee.min(quota);quota-=debit;earned-=expected_fee-debit;
                        }
                        let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                        assert_eq!((rent.rate,rent.remainder,rent.paid_a),(rate,remainder,rent_paid));
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                        assert_eq!(grant+credit,fees+expired+quota+earned);
                        if failed{break;}
                    }
                    if failed{earned_after[phase]=earned;completed_after[phase]=slot;break;}
                    assert_eq!(quota,0);assert_eq!(w.state.last_granted_epoch,Some(phase as u64));
                    boundaries[phase-1]=Some(earned);

                }
                earned_before[phase]=earned;
                let mut read=false;let mut decided=false;
                let next_g=generation((6*(phase+1)).min(23));
                let changed=next_g!=generation(6*(phase+1)-1);
                let expect_release=mode==1||(mode==2&&changed);
                for _ in 0..34{
                    if slot==6*(phase+1)&&(mode==0||decided){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let rent=w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap();
                    assert_eq!((rent.remainder,rent.paid_a),(remainder,rent_paid));
                    let (logical,serialized)=footprint(&w);assert_eq!((logical,serialized),footprint(&replay));
                    active_payload_bt[phase]+=logical;active_serial_bt[phase]+=serialized;
                    peak_payload=peak_payload.max(logical);peak_serial=peak_serial.max(serialized);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;
                    earned=earned.checked_sub(fee-debit).expect("paid fee must be affordable")+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees-expired);
                    assert!(earned<=credit);
                    if phase>0{assert_eq!(quota,0);}
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<=128*(phase as u64+1));
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(slot.min(23));let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let action=&w.audit.last().unwrap().action;
                    assert_eq!(r.code,Code::Ok);
                    let h=&w.state.organisms[&ORGANISM_ID];
                    if h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some()){
                        assert!(h.vm_continuation.as_ref().unwrap().registers.is_empty());
                        assert!(h.last_return.is_none());
                    }
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                            if slot==6*(phase+1){
                                assert_eq!(mode,2);assert_eq!(r.payload,(7+next_g).to_le_bytes());
                                let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                                if next=="release_decide"{
                                    assert_eq!(probes[phase],0);probes[phase]=1;stale[phase]=u32::from(changed);
                                }else{
                                    assert_eq!(next,"release_resume");assert_eq!(probes[phase],1);assert!(!expect_release);
                                    assert_eq!(pause_reads[phase],0);pause_reads[phase]=1;decided=true;
                                }
                            }else{
                                assert_eq!(slot,6*phase+version_reads[phase] as usize);
                                assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());version_reads[phase]+=1;
                            }
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})|Some(Action::Write{key,..}) if key.starts_with("/self/table-artifact/")=>panic!("volatile root accessed durable artifact"),
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,ordered))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>{
                            assert!(expect_release&&slot==6*(phase+1)&&!decided&&!read);assert_eq!(probes[phase],u32::from(mode==2));
                            assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                            assert_eq!(h.last_return,Some(Value::U32((slot-last_release_slot) as u32)));last_release_slot=slot;
                            assert_eq!(r.a_credited,0);assert_eq!(r.gas_charged,0);
                            assert!(r.vm_gas_charged>0);return_fees+=r.vm_gas_charged;
                            decided=true;returns+=1;released[phase]=1;
                        },
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                earned_after[phase]=earned;completed_after[phase]=slot;
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(version_reads[phase],6);
                let first=6*phase;
                let expected_sources=u32::from(phase==0||released[phase-1]==1||generation(first-1)!=generation(first))
                    +(first+1..first+6).filter(|&j|generation(j-1)!=generation(j)).count() as u32;
                assert_eq!(sources_read[phase],expected_sources);
                let h=&w.state.organisms[&ORGANISM_ID];
                (paused_payload[phase],paused_serial[phase])=footprint(&w);
                assert!(mode==0||decided);assert_eq!(probes[phase],u32::from(mode==2));assert_eq!(released[phase],u32::from(expect_release));
                assert_eq!(pause_reads[phase],u32::from(mode==2&&!expect_release));
                if expect_release{
                    assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                    assert_eq!(paused_payload[phase],4);
                }else{
                    assert!(h.vm_continuation.as_ref().unwrap().awaiting.is_some());
                    assert!(h.pending_feedback.is_some());
                    assert!(paused_payload[phase]>=rows as u64*32);
                }
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            let completed_csv=completed_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            assert_eq!(grant+credit,fees+expired+quota+earned);
            assert_eq!(idle_payload_bt.iter().sum::<u64>()*rate,rent_paid*1024*128+remainder);
            assert_eq!(returns,released.iter().sum::<u32>());
            println!("S29_SHIFTED_RELEASE released={} probes={} stale={} pause_reads={} returns={returns} return_fees_A={return_fees} rate={rate} rent_A={rent_paid} remainder={remainder} rent_stop={rent_stop} refused_rent_A={refused_rent} rent_phase_A={} idle_ticks={} idle_payload_Btick={} idle_serial_Btick={} active_payload_Btick={} active_serial_Btick={} paused_payload_B={} paused_serial_B={} peak_payload_B={peak_payload} peak_serial_B={peak_serial} ordered={ordered} root_hash={hash} expired_A={expired} earned_before={} earned_after={} completed_after={completed_csv} final_earned_A={earned} final_quota_A={quota} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} boundary_A={boundary} source_reads={} version_reads={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(released),csv32(probes),csv32(stale),csv32(pause_reads),csv64(rent_phase),csv64(idle_ticks),csv64(idle_payload_bt),csv64(idle_serial_bt),csv64(active_payload_bt),csv64(active_serial_bt),csv64(paused_payload),csv64(paused_serial),csv64(earned_before),csv64(earned_after),csv32(sources_read),csv32(version_reads),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }        }
    }

    // Paid contemporaneous version observation, not a future-use oracle.
    // All policy arms share the same graph; only the policy literal differs.
    fn version_conditioned_checkpoint_root(rows:u32,policy:u32)->Program{
        assert!(policy<=2);
        let mut p=deferred_table_checkpoint_root(rows,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let b=f.blocks.iter_mut().find(|b|b.id=="checkpoint_save_gate").unwrap();
        b.instructions=vec![i(10,literal(TABLE_VERSION.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"checkpoint_current".into(),next_args:vec![93,91,90]};
        f.blocks.extend([
            Block{id:"checkpoint_current".into(),params:fb,instructions:vec![
                i(10,Op::EqBytes(93,2))],
                terminator:Terminator::Branch{condition:10,if_true:"checkpoint_match".into(),true_args:vec![93,91,90],
                    if_false:"checkpoint_stale".into(),false_args:vec![93,91,90]}},
            Block{id:"checkpoint_match".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_return".into(),true_args:vec![90],
                    if_false:"checkpoint_save".into(),false_args:vec![93,91,90]}},
            Block{id:"checkpoint_stale".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(policy)),i(11,Op::ConstU32(1)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"checkpoint_save".into(),true_args:vec![93,91,90],
                    if_false:"checkpoint_return".into(),false_args:vec![90]}}
        ]);
        p.validate().expect("current-version checkpoint policy");p
    }

    #[test]
    fn s29_version_conditioned_checkpoint_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS","EVERY_PHASE"]{
        for grant in [1500u64,12000]{
        for price in [80u64,200,320]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{version_conditioned_checkpoint_root(rows,mode-1)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();let mut save_observations=[0u32;4];let mut stale_observations=[0u32;4];
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    boundaries[phase-1]=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Explicit loss intervention: only ephemeral VM state.
                    // No root write, object mutation, extra grant or payer reset.
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                let expect_hit=mode>=2&&built.contains(&generation(6*phase));
                let current_at_end=generation((6*(phase+1)).min(23));
                let stale_at_end=current_at_end!=generation(6*phase);
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            if slot==6*(phase+1){
                                assert_ne!(mode,0);assert_eq!(r.payload,(7+current_at_end).to_le_bytes());
                                save_observations[phase]+=1;stale_observations[phase]+=u32::from(stale_at_end);
                            }else{assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());}
                            assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode>=2);assert!(mode==2||!stale_at_end);assert_eq!(save_observations[phase],1);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*7+11)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(save_observations[phase],u32::from(mode!=0&&!expect_hit));
                assert_eq!(stale_observations[phase],u32::from(mode!=0&&!expect_hit&&stale_at_end));
                assert_eq!(writes[phase],u32::from(!expect_hit&&(mode==2||(mode==3&&!stale_at_end))));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            println!("S29_VERSION_CHECKPOINT save_observations={} stale_observations={} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(save_observations),csv32(stale_observations),csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    #[test]
    fn s29_table_asset_causality_native(){
        for rows in [16u32,64]{
        for tape in ["STABLE","PAIRS"]{
        for grant in [1500u64,12000]{
        for price in [200u64]{
        for mode in [0u32,1,2,3]{
            let value=|tag:u8,g:u64|{
                let mut input=b"OCEE-S29-B8-value".to_vec();input.extend_from_slice(&g.to_le_bytes());input.push(tag);
                Sha256::digest(&input)[..29].to_vec()
            };
            let table=|g:u64,ordered:bool|{
                let mut tags=(0..rows as u8).collect::<Vec<_>>();
                if !ordered{tags.sort_by_key(|&tag|{
                    let mut input=b"OCEE-S29-B8-order".to_vec();input.extend_from_slice(&g.to_le_bytes());input.push(tag);
                    let digest:[u8;32]=Sha256::digest(&input).into();digest
                });}
                tags.into_iter().flat_map(|tag|{
                    let mut v=vec![tag,0,29];v.extend(value(tag,g));v
                }).collect::<Vec<_>>()
            };
            let generation=|slot:usize|match tape{"STABLE"=>0,"PAIRS"=>(slot/12) as u64,_=>(slot/6) as u64};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*11+9)%rows) as u8,version:7+generation(j as usize),price}).collect();
            let endowment=price*24;
            let mut p=if mode==0{volatile_table_root(rows,None)}else{deferred_table_checkpoint_root(rows,mode>=2)};
            let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut b.terminator{*limit=6;}else{panic!("bound");}
            if mode!=0{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="end").unwrap();
                assert_eq!(b.instructions[0].op,Op::ConstU32(12));b.instructions[0].op=Op::ConstU32(6);
            }
            p.validate().unwrap();
            let raw=p.canonical_bytes();let hash=p.content_hash().unwrap();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()},sources,demands,endowment).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut slot=0usize;let mut phase_fees=[0u64;4];
            let mut sources_read=[0u32;4];let mut cache_hits=[0u32;4];let mut writes=[0u32;4];let mut failed=false;
            let mut resets=0u32;let mut boundaries=[None;3];let mut paid_before_save=[0u64;4];let mut failed_fee=0u64;
            let mut built=std::collections::BTreeSet::new();let mut moved_bytes=0usize;
            const QUARANTINE:&str="/self/experiment-quarantined-artifact";
            for phase in 0..4{
                if phase>0{
                    assert_eq!(slot,6*phase);
                    boundaries[phase-1]=Some(w.state.nodes[&NodeId::A].gas_available);
                    // Same ephemeral loss in all arms. In mode3 only,
                    // move the first saved object to an unreferenced owned
                    // key, preserving every byte and storage occupation.
                    if mode==3&&phase==1{
                        let g=generation(0);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                        let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                        let mut expected=binding;expected.extend(table(g,true));
                        for world in [&mut w,&mut replay]{
                            let before=world.state.nodes[&NodeId::A].gas_available;
                            let space=world.state.organisms[&ORGANISM_ID].storage_used;
                            let payer=world.state.table_escrow.as_ref().unwrap().remaining_a;
                            let obj=world.state.objects.remove(&k).expect("successful phase0 save");
                            assert_eq!(obj.bytes,expected);assert_eq!(obj.owner,ORGANISM_ID);
                            assert!(world.state.objects.insert(QUARANTINE.into(),obj).is_none());
                            world.state.version_ref_index=None;
                            assert_eq!(world.state.nodes[&NodeId::A].gas_available,before);
                            assert_eq!(world.state.organisms[&ORGANISM_ID].storage_used,space);
                            assert_eq!(world.state.table_escrow.as_ref().unwrap().remaining_a,payer);
                        }
                        moved_bytes=expected.len();assert!(built.remove(&g));
                        assert_eq!(w.snapshot_json(),replay.snapshot_json());
                    }
                    for world in [&mut w,&mut replay]{
                        let h=world.state.organisms.get_mut(&ORGANISM_ID).unwrap();
                        h.vm_continuation=None;h.pending_feedback=None;h.last_return=None;
                    }
                    resets+=1;
                }
                let mut read=false;
                for _ in 0..30{
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;phase_fees[phase]+=fee;credit+=r.a_credited;
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,grant+credit-fees);
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert!(w.state.step<128);
                    if r.code==Code::Gas{assert_eq!(r.a_credited,0);failed=true;failed_fee=fee;break;}
                    let g=generation(6*phase);let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                    let key_for=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                    let mut artifact=binding.clone();artifact.extend(table(g,true));
                    let action=&w.audit.last().unwrap().action;
                    if r.code==Code::NotFound{
                        assert!(matches!(action,Some(Action::Read{key,..}) if key==&key_for));
                        assert_eq!(r.a_credited,0);continue;
                    }
                    assert_eq!(r.code,Code::Ok);
                    match action{
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                            assert!(slot<6*(phase+1));assert_eq!(r.payload,(7+g).to_le_bytes());assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(slot,6*phase);assert_eq!(r.payload,table(g,false));sources_read[phase]+=1;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert_ne!(mode,0);assert_eq!(key,&key_for);assert_eq!(r.payload,artifact);assert_eq!(r.a_credited,0);
                            if slot==6*phase{cache_hits[phase]+=1;}else{assert_eq!(slot,6*(phase+1));}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/table-artifact/")=>{
                            assert!(mode>=2);assert_eq!(slot,6*(phase+1));assert_eq!(key,&key_for);assert_eq!(bytes,&artifact);assert_eq!(*expected_version,None);
                            assert_eq!(w.state.objects[key].bytes,artifact);assert!(built.insert(g));writes[phase]+=1;paid_before_save[phase]=credit;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Read{key,..})=>{
                            assert_eq!(key,OFFER);assert!(!read&&slot<6*(phase+1));
                            let tag=((slot as u32*11+9)%rows) as u8;let mut input=vec![(slot+1) as u8;16];input.push(tag);assert_eq!(r.payload,input);
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::Bytes(binding.clone())));assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(g,true))));
                            read=true;assert_eq!(r.a_credited,0);
                        },
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            assert!(read&&slot<6*(phase+1));let nonce=vec![(slot+1) as u8;16];
                            let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                            let mut expected=nonce;expected.extend(value(((slot as u32*11+9)%rows) as u8,generation(slot)));
                            assert_eq!(key,&expected_key);assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);slot+=1;read=false;
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected checkpoint action")
                    }
                }
                if failed{break;}
                assert_eq!(slot,6*(phase+1));
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(6)));
                let expect_hit=phase>0&&mode>=2&&!(mode==3&&phase==1)&&generation(6*(phase-1))==generation(6*phase);
                assert_eq!(cache_hits[phase],u32::from(expect_hit));assert_eq!(sources_read[phase],u32::from(!expect_hit));
                assert_eq!(writes[phase],u32::from(mode>=2&&!expect_hit));
            }
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut expected=nonce;expected.extend(value(((j as u32*11+9)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,expected);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            assert_eq!(credit,price*slot as u64);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            // All completed generations are actual paid durable objects, no hidden grants.
            for g in 0..=generation(23){
                let mut binding=vec![0];binding.extend_from_slice(&(7+g).to_le_bytes());
                let k=format!("/self/table-artifact/{}",binding.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if built.contains(&g){let mut v=binding;v.extend(table(g,true));assert_eq!(w.state.objects[&k].bytes,v);}
                else{assert!(!w.state.objects.contains_key(&k));}
            }
            if moved_bytes>0{
                assert_eq!(mode,3);let mut v=vec![0];v.extend_from_slice(&7u64.to_le_bytes());v.extend(table(0,true));
                assert_eq!(w.state.objects[QUARANTINE].bytes,v);assert_eq!(moved_bytes,v.len());
            }else{assert!(!w.state.objects.contains_key(QUARANTINE));}
            let occupied=w.state.objects.values().filter(|o|o.owner==ORGANISM_ID).map(|o|o.bytes.len() as u64).sum::<u64>();
            assert_eq!(occupied,w.state.organisms[&ORGANISM_ID].storage_used);
            let csv32=|a:[u32;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let csv64=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let boundary=boundaries.iter().map(|x|x.map_or("NA".into(),|a|a.to_string())).collect::<Vec<_>>().join(",");
            println!("S29_ASSET_CAUSALITY moved_B={moved_bytes} mode={mode} rows={rows} tape={tape} grant={grant} price={price} completed={slot} gas_stop={failed} failed_fee_A={failed_fee} resets={resets} boundary_A={boundary} source_reads={} cache_hits={} writes={} prior_credit_A={} setup_A={setup} phase_A={} lifecycle_A={fees} credit_A={credit} net_A={} final_A={} storage_B={} replay=true",
                csv32(sources_read),csv32(cache_hits),csv32(writes),csv64(paid_before_save),csv64(phase_fees),credit as i64-fees as i64,w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].storage_used);
        }
        }
        }
        }
        }
    }

    fn blind_binary_root()->Program{
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];
        f.blocks.retain(|b|!b.id.starts_with("summary_"));
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{body,..}=&mut header.terminator{*body="chain_read".into();}
        else{panic!("bounded production");}
        p.validate().expect("fixed blind binary production");p
    }

    // Same paid first two samples in all three arms. The adaptive arm
    // subsequently buys information only if both observed decisions declined.
    // No tape label or future prices are read by this program.
    fn sampled_information_root(mode:u32)->Program{
        assert!((27..=29).contains(&mode));
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="sample_gate".into();}
        else{panic!("summary dispatch");}
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="sample_record".into();}
        else{panic!("decline receipt");}
        f.blocks.extend([
            Block{id:"sample_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(6)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"sample_tail".into(),false_args:vec![90]}},
            Block{id:"sample_tail".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(2)),i(11,Op::Div(91,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,
                    if_true:if mode==28{"summary_read".into()}else{"chain_read".into()},
                    true_args:vec![90],if_false:if mode==27{"chain_read".into()}else{"summary_read".into()},
                    false_args:vec![90]}},
            Block{id:"sample_record".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(1)),i(92,Op::Add(91,10))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstU32(0)));}
            else{b.params.insert(0,Param{id:91,ty:Type::U32});}
            let count=if b.id=="sample_record"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,count);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("sampled information policy");p
    }

    // Reversible latest-receipt policy. A paid decline marks an observed
    // unprofitable opportunity; a paid production receipt below 200A
    // also marks a low-return opportunity. Only uncertain slots update.
    // The fixed controls have exactly the same state and receipt handling.
    fn rolling_information_root(mode:u32)->Program{
        assert!((30..=32).contains(&mode));
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut receipt=ctx.clone();receipt.push(Param{id:11,ty:Type::U32});
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="rolling_gate".into();}
        else{panic!("summary dispatch");}
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="rolling_decline".into();}
        else{panic!("decline receipt");}
        let d=f.blocks.iter_mut().find(|b|b.id=="chain_credit").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut d.terminator{
            *if_false="rolling_receipt".into();*false_args=vec![90,11];
        }else{panic!("credit receipt");}
        f.blocks.extend([
            Block{id:"rolling_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"rolling_choose".into(),false_args:vec![90]}},
            Block{id:"rolling_choose".into(),params:ctx.clone(),instructions:vec![],
                terminator:Terminator::Branch{condition:91,
                    if_true:if mode==31{"chain_read".into()}else{"summary_read".into()},
                    true_args:vec![90],if_false:if mode==32{"summary_read".into()}else{"chain_read".into()},
                    false_args:vec![90]}},
            Block{id:"rolling_receipt".into(),params:receipt.clone(),instructions:vec![
                i(10,Op::ConstU32(3)),i(12,Op::Mod(90,10)),i(13,Op::ConstU32(1)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"rolling_classify".into(),true_args:vec![90,11],
                    if_false:"chain_advance".into(),false_args:vec![90]}},
            Block{id:"rolling_classify".into(),params:receipt,instructions:vec![
                i(10,Op::ConstU32(200)),i(12,Op::Div(11,10)),i(13,Op::ConstU32(0)),i(92,Op::EqU32(12,13))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}},
            Block{id:"rolling_decline".into(),params:ctx,instructions:vec![i(92,Op::ConstBool(true))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,Op::ConstBool(false)));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bool});}
            let state=if matches!(b.id.as_str(),"rolling_classify"|"rolling_decline"){92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,state);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("reversible receipt-driven information policy");p
    }

    // Exhaustive fixed schedules, NOT a deployable oracle. The auditor
    // may select the best observed schedule after all runs finish.
    fn information_schedule_root(mask:u32)->Program{
        assert!(mask<16);
        let mut p=efficient_value_tail(0);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let d=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut d.terminator{*if_true="schedule_gate_0".into();}
        else{panic!("summary dispatch");}
        for j in 0..4{
            let target=if mask&(1<<j)!=0{"summary_read"}else{"chain_read"};
            let next=if j==3{"failed".into()}else{format!("schedule_gate_{}",j+1)};
            f.blocks.push(Block{id:format!("schedule_gate_{j}"),params:ctx.clone(),
                instructions:vec![i(10,Op::ConstU32(1+3*j)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:target.into(),true_args:vec![90],
                    if_false:next,false_args:vec![90]}});
        }
        p.validate().expect("typed fixed information schedule");p
    }

    fn sustained_service_root(selective:bool)->Program{
        let mut p=if selective{efficient_value_tail(0)}else{blind_binary_root()};
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let header=f.blocks.iter_mut().find(|b|b.id=="chain_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=24;}
        else{panic!("service bound");}
        if selective{
            let read=f.blocks.iter_mut().find(|b|b.id=="summary_read").unwrap();
            read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))];
            read.terminator=Terminator::Branch{condition:13,if_true:"summary_read_digit".into(),true_args:vec![90],
                if_false:"summary_read_ten".into(),false_args:vec![90]};
            let read=f.blocks.iter_mut().find(|b|b.id=="summary_read_ten").unwrap();
            read.instructions=vec![i(10,Op::ConstU32(10)),i(11,Op::Div(90,10)),i(12,Op::Mod(90,10)),
                i(13,Op::ConstU32(48)),i(14,Op::Add(11,13)),i(15,Op::PackByte(14)),i(16,Op::Add(12,13)),
                i(17,Op::PackByte(16)),i(18,literal(b"/sys/transform-summary/")),i(19,Op::Concat(18,15)),i(20,Op::Concat(19,17))];
            if let Terminator::Yield{args,..}=&mut read.terminator{*args=vec![20];}else{panic!("summary yield");}
        }
        p.validate().expect("bounded sustained service");p
    }

    // A four-byte local memory indexed by the opportunity's phase.
    // First cycle samples; second cycle reuses successful decline receipts.
    // Controls pay identical sample and memory costs, differing only in
    // the second-cycle decision targets.
    fn service_phase_memory_root(mode:u32)->Program{
        assert!((51..=53).contains(&mode));
        let mut p=sustained_service_root(true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let b=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="phase_gate".into();}
        else{panic!("dispatch");}
        let b=f.blocks.iter_mut().find(|b|b.id=="summary_declined").unwrap();
        if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="phase_record".into();}
        else{panic!("receipt");}
        f.blocks.extend([
            Block{id:"phase_gate".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(12)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_read".into(),true_args:vec![90],
                    if_false:"phase_recall".into(),false_args:vec![90]}},
            Block{id:"phase_recall".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(3)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(4)),i(13,Op::Mod(11,12)),
                i(14,Op::ByteAt(91,13)),i(15,Op::ConstU32(1)),i(16,Op::EqU32(14,15))],
                terminator:Terminator::Branch{condition:16,
                    if_true:if mode==51{"chain_read".into()}else{"summary_read".into()},true_args:vec![90],
                    if_false:if mode==52{"summary_read".into()}else{"chain_read".into()},false_args:vec![90]}},
            Block{id:"phase_record".into(),params:ctx,instructions:vec![
                i(10,Op::ConstU32(3)),i(11,Op::Div(90,10)),i(12,Op::ConstU32(4)),i(13,Op::Mod(11,12)),
                i(14,Op::ConstU32(1)),i(92,Op::ReplaceByte(91,13,14))],
                terminator:Terminator::Jump{target:"chain_advance".into(),args:vec![90]}}
        ]);
        for b in &mut f.blocks{
            if b.id=="entry"{b.instructions.push(i(91,literal(&[0;4])));}
            else{b.params.insert(0,Param{id:91,ty:Type::Bytes});}
            let memory=if b.id=="phase_record"{92}else{91};
            let add=|args:&mut Vec<u32>|args.insert(0,memory);
            match &mut b.terminator{
                Terminator::Jump{args,..}=>add(args),
                Terminator::Branch{true_args,false_args,..}=>{add(true_args);add(false_args);},
                Terminator::RepeatBounded{body_args,done_args,..}|Terminator::RepeatScoped{body_args,done_args,..}=>{add(body_args);add(done_args);},
                Terminator::Yield{next_args,..}=>add(next_args),
                Terminator::Return{..}=>{}
            }
        }
        p.validate().expect("typed service phase memory");p
    }

    #[test]
    fn s29_service_phase_memory_causal_native(){
        // Same active root, no difference in initial setup or prefix.
        // 53 identity; 54 erase; 55 invert, at one trusted test boundary.
        run_earned_code_replacement_cells(53..56,&[650],true);
    }

    #[test]
    fn s29_service_phase_transfer_native(){
        run_earned_code_replacement_cells(49..54,&[650],true);
    }

    #[test]
    fn s29_sustained_service_native(){
        // Old cap remains rejected, new trusted constructor bounded.
        let cfg=Config{seed:129,..Config::default()};
        let tasks=(0..24u8).map(|j|(TransformTask{task_id:char::from(b'a'+j).to_string(),examples:vec![],
            held_out_input:vec![7]},250)).collect::<Vec<_>>();
        assert!(World::with_long_summarized_transform_sequence(cfg.clone(),tasks.clone(),8192,2).is_err());
        assert!(World::with_sustained_summarized_transform_sequence(cfg.clone(),tasks.clone(),8193,2).is_err());
        assert!(World::with_sustained_summarized_transform_sequence(cfg.clone(),tasks.clone(),5999,2).is_err());
        let mut duplicate=tasks.clone();duplicate[23]=duplicate[0].clone();
        assert!(World::with_sustained_summarized_transform_sequence(cfg,duplicate,8192,2).is_err());
        run_earned_code_replacement_first([49,50],&[650]);
    }

    #[test]
    fn s29_information_schedule_envelope_native(){
        // Six tapes x two fees x one first receipt x 17 arms.
        // Include compact fixed blind root as a separate lifecycle anchor.
        run_earned_code_replacement_first(std::iter::once(25).chain(33..49),&[650]);
    }

    #[test]
    fn s29_rolling_information_native(){
        run_earned_code_replacement([25,26,30,31,32]);
    }

    #[test]
    fn s29_sampled_information_transfer_native(){
        run_earned_code_replacement([25,26,27,28,29]);
    }

    #[test]
    fn s29_information_value_crossover_native(){
        // Fixed policies only: establish an actual environmental crossover
        // before asking the organism to learn which action is valuable.
        run_earned_code_replacement([25,26]);
    }

    #[test]
    fn s29_fixed_binary_dominance_native(){
        // Strong fixed-policy baseline, no policy record or switching.
        // Same actual task tapes and fixed resource budget.
        run_earned_code_replacement([1,24]);
    }

    #[test]
    fn s29_shared_policy_value_native(){
        run_earned_code_replacement([1,22,23]);
    }

    #[test]
    fn s29_local_policy_value_native(){
        run_earned_code_replacement([1,20,21]);
    }

    fn preinstalled_value_root(activate:bool,efficient:bool,start:u32)->Program{
        let mut p=earned_upgrade_root(true);
        let f=&mut p.functions[0];
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="upgrade_dispatch").unwrap();
        dispatch.instructions[0].op=Op::ConstU32(start);
        let b=f.blocks.iter_mut().find(|b|b.id=="upgrade_install").unwrap();
        b.instructions.clear();
        b.terminator=Terminator::Jump{target:if activate{"upgrade_activate".into()}
            else{"summary_dispatch".into()},args:vec![90]};
        // The unreachable literal-install feedback path must not remain.
        f.blocks.retain(|b|b.id!="upgrade_installed"&&
            (activate||!matches!(b.id.as_str(),"upgrade_activate"|"upgrade_failed")));
        if activate&&efficient{
            let hash=efficient_value_tail(start).content_hash().unwrap();
            let b=f.blocks.iter_mut().find(|b|b.id=="upgrade_activate").unwrap();
            b.instructions[1].op=literal(hash.as_bytes());
        }
        p.validate().unwrap();p
    }

    #[test]
    fn s29_early_candidate_value_native(){
        // Fixed earlier decision point, same finite opportunities and grants.
        run_earned_code_replacement([18,19]);
    }

    #[test]
    fn s29_efficient_candidate_value_native(){
        run_earned_code_replacement([16,17]);
    }

    #[test]
    fn s29_preinstalled_investment_value_native(){
        run_earned_code_replacement([1,14,15]);
    }

    #[test]
    fn s29_reserve_earned_replacement_native(){
        // No investment, ungated, paid observation-only sham, enforced reserve.
        run_earned_code_replacement([1,11,12,13]);
    }

    #[test]
    fn s29_earned_code_replacement_native(){
        run_earned_code_replacement(0..4);
    }

    #[test]
    fn s29_compact_earned_code_replacement_native(){
        run_earned_code_replacement(0..6);
    }

    #[test]
    fn s29_range_earned_code_replacement_native(){
        run_earned_code_replacement(0..8);
    }

    #[test]
    fn s29_binary_range_replacement_native(){
        // Same matched JSON-range controls and binary range arms only.
        run_earned_code_replacement(6..10);
    }

    #[test]
    fn s29_fused_range_replacement_native(){
        run_earned_code_replacement(8..12);
    }

    fn run_earned_code_replacement(modes:impl IntoIterator<Item=u32>){
        run_earned_code_replacement_first(modes,&[650,1000]);
    }

    fn run_earned_code_replacement_first(modes:impl IntoIterator<Item=u32>,firsts:&[u64]){
        run_earned_code_replacement_cells(modes,firsts,false);
    }

    fn run_earned_code_replacement_cells(modes:impl IntoIterator<Item=u32>,firsts:&[u64],phase_probe:bool){
        for mode in modes{
            let switch_slot=if phase_probe{12usize}else if (18..24).contains(&mode){3usize}else{6usize};
            let p=if mode==0{repeated_summary_choice_root(0)}else if mode==1{repeated_summary_choice_root(3)}else if mode<4{earned_upgrade_root(mode==3)}else if mode<12{compact_earned_upgrade_root(mode==5||mode==7||mode==9||mode==11,mode>=6,mode>=8,mode>=10)}else if mode<14{reserve_earned_upgrade_root(mode==13)}else if mode<20{preinstalled_value_root(mode==15||mode==17||mode==19,mode>=16,switch_slot as u32)}else if mode<22{local_policy_root((mode==21||mode==23))}else if mode<24{shared_policy_root(mode==23)}else if mode==25{blind_binary_root()}else if mode>=51{assert!(mode<=55);service_phase_memory_root(mode.min(53))}else if mode>=49{sustained_service_root(mode==50)}else if mode>=33{information_schedule_root(mode-33)}else if mode>=30{rolling_information_root(mode)}else if mode>=27{sampled_information_root(mode)}else{assert!(mode==24||mode==26);efficient_value_tail(0)};
            let candidate=if mode>=16{efficient_value_tail(if phase_probe{6}else{switch_slot as u32})}else{six_slot_continuation()};let candidate_hash=candidate.content_hash().unwrap();
            let candidate_key=format!("/self/versions/{candidate_hash}");
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for &first in firsts{
            for &tape in if phase_probe{&["LOSS_RICH","GAIN_RICH","MIXED_LOSS_FIRST","MIXED_GAIN_FIRST","ALTERNATING_LOSS_FIRST","ALTERNATING_GAIN_FIRST","SHIFT_MIXED","SHIFT_ALTERNATING"][..]}else if mode>=25{&["LOSS_RICH","GAIN_RICH","MIXED_LOSS_FIRST","MIXED_GAIN_FIRST",
                "ALTERNATING_LOSS_FIRST","ALTERNATING_GAIN_FIRST"][..]}
                else{&["LOW_FIRST","HIGH_FIRST","INTERLEAVED","REVERSE"][..]}{
            for summary_fee in [2u64,32]{
                // Equal opportunity multiset, different ordering.
                let choices:[(bool,u64);4]=match tape{
                    "LOW_FIRST"=>[(false,1),(true,250),(false,250),(true,600)],
                    "HIGH_FIRST"=>[(true,600),(false,250),(true,250),(false,1)],
                    "INTERLEAVED"=>[(false,250),(true,600),(false,1),(true,250)],
                    "LOSS_RICH"=>[(false,1),(true,1),(false,1),(true,1)],
                    "GAIN_RICH"=>[(false,250),(false,250),(false,250),(false,250)],
                    "MIXED_LOSS_FIRST"|"SHIFT_MIXED"=>[(true,1),(true,1),(false,250),(false,250)],
                    "MIXED_GAIN_FIRST"=>[(false,250),(false,250),(true,1),(true,1)],
                    "ALTERNATING_LOSS_FIRST"|"SHIFT_ALTERNATING"=>[(true,1),(false,250),(true,1),(false,250)],
                    "ALTERNATING_GAIN_FIRST"=>[(false,250),(true,1),(false,250),(true,1)],
                    _=>[(true,250),(false,1),(true,600),(false,250)]
                };
                let templates=chain_tasks(first);
                let count=if mode>=49{24usize}else{12usize};
                let endowment=if mode>=49{8192u64}else{4096u64};
                let tasks=(0..count).map(|slot|{
                    let mut task=templates[slot%3].0.clone();
                    task.task_id=char::from(b'a'+slot as u8).to_string();
                    let price=if slot==0{first}else if slot%3==1{
                        let shift=if slot>=12{match tape{"SHIFT_MIXED"=>2,"SHIFT_ALTERNATING"=>1,_=>0}}else{0};
                        let (long,price)=choices[(slot/3+shift)%4];
                        if long{task.held_out_input=vec![255;96];}price
                    }else{250};
                    (task,price)
                }).collect::<Vec<_>>();
                let expected_total=first+(count-count/3-1) as u64*250+(count/12) as u64*choices.iter().map(|(_,p)|*p).sum::<u64>();
                assert_eq!(tasks.iter().map(|(_,p)|*p).sum::<u64>(),expected_total);assert!(expected_total<=endowment);
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=if mode>=49{World::with_sustained_summarized_transform_sequence(config,tasks.clone(),endowment,summary_fee)}else{World::with_long_summarized_transform_sequence(config,tasks.clone(),endowment,summary_fee)}.unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let preinstalled=(14..20).contains(&mode);
                let mut candidate_setup_fee=0u64;
                if preinstalled{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key:candidate_key.clone(),
                        bytes:candidate.canonical_bytes(),expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    candidate_setup_fee=r.gas_charged;
                    assert!(candidate_setup_fee>=2+(candidate.canonical_bytes().len() as u64).div_ceil(16));
                    assert_eq!(w.state.objects[&candidate_key].bytes,candidate.canonical_bytes());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(hash.as_str()));
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,endowment);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut at64,mut gas)=(0u64,0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summaries=Vec::new();
                let mut installed_at=None;let mut switched_at=None;let mut invest_fees=0u64;
                let activate=mode==3||mode==5||mode==7||mode==9||(11..=13).contains(&mode)||mode==15||mode==17||mode==19;
                let mut gate_balance=None;let mut gate_path=None;let mut gate_fees=0u64;let mut gate_at=None;let mut switch_balance=None;
                let mut range_reads=0u64;let mut range_bytes=0usize;let mut max_feedback=0usize;
                let mut construction_fees=0u64;let mut source_reads=0u64;let mut active_reads=0u64;
                // Audit prediction only; the VM never receives this tape or oracle.
                let sampled_losses=[1usize,4].iter().filter(|&&j|tasks[j].1<200+2*tasks[j].0.held_out_input.len() as u64).count();
                let use_value=|slot:usize,switched:bool|if mode>=51{
                    slot<12||mode==52||((mode==53||mode==55)&&{
                        let old_loss=tasks[slot-12].1<200+2*tasks[slot-12].0.held_out_input.len() as u64;
                        if mode==55{!old_loss}else{old_loss}
                    })
                }else if mode>=49{mode==50}else if mode>=33{
                    slot%3==1&&((mode-33)&(1u32<<(slot/3)))!=0
                }else if mode>=30{
                    // For these frozen tapes, declined tasks and receipts
                    // below 200A identify the same low-return class.
                    // Audit-only expectation; VM obtains actual feedback.
                    slot==1||mode==32||(mode==30&&slot>=4&&tasks[slot-3].1<200)
                }else if mode>=27{
                    slot<6||mode==28||(mode==29&&sampled_losses==2)
                }else{mode>0&&mode!=25&&!(mode<16&&activate&&switched&&slot>=6)};
                let want_decline=|slot:usize,switched:bool|slot%3==1&&use_value(slot,switched)&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64;
                assert_eq!(w.state.objects.contains_key(&candidate_key),preinstalled);
                let mut phase_memory=None;let mut effective_phase_memory=None;
                let mut policy_write_at=None;let mut policy_read_at=None;let mut policy_fees=0u64;
                let mut tail_start=None;let mut tail_fees=0u64;let mut tail_credit=0u64;let mut tail_min=None;
                let mut milestones=Vec::new();
                for step in 30..if mode>=49{126}else{78}{
                    assert_eq!(w.state.step,step);
                    if step>=32&&step%16==0{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else if step==48{at48=balance;}else if step==64{at64=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,endowment+256-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if (4..14).contains(&mode)&&slot==6&&installed_at.is_none(){construction_fees+=fee;}
                    if tail_start.is_some(){tail_fees+=fee;tail_credit+=r.a_credited;tail_min=Some(tail_min.unwrap_or(balance).min(balance));}
                    if (12..14).contains(&mode)&&slot==6&&gate_path.is_none(){
                        gate_fees+=fee;
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status"){
                            assert!(gate_at.is_none());assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);
                            let payload:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                            assert_eq!(payload["a_available"].as_u64(),Some(balance));assert_eq!(r.a_credited,0);
                            gate_balance=Some(balance);gate_at=Some(step);
                        }
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"||key==OFFER){
                            let allowed=mode==12||gate_balance.unwrap()>=u64::from(UPGRADE_RESERVE_GATE);
                            let invest=matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active");
                            assert_eq!(allowed,invest);gate_path=Some(invest);
                        }
                    }
                    if (20..24).contains(&mode){
                        if matches!(&a.action,Some(Action::Write{key,..}) if key=="/self/production-policy"){
                            assert_eq!(slot,3);assert!(step>=32);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                            assert!(policy_write_at.is_none());assert_eq!(r.gas_charged,3);
                            let object=&w.state.objects["/self/production-policy"];
                            assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                            assert_eq!(object.bytes,vec![u8::from((mode==21||mode==23))]);policy_write_at=Some(step);policy_fees+=fee;
                        }
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/production-policy"){
                            assert_eq!(slot,3);assert!(policy_write_at.is_some_and(|n|n<step));assert!(policy_read_at.is_none());
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(r.payload,vec![u8::from((mode==21||mode==23))]);
                            assert_eq!(w.state.organisms[&ORGANISM_ID].pending_feedback.as_deref(),Some([0,u8::from((mode==21||mode==23))].as_slice()));
                            policy_read_at=Some(step);policy_fees+=fee;
                        }
                    }
                    if let Some(Action::Read{key,..})=&a.action{
                        if let Some(rest)=key.strip_prefix("/sys/self-range/"){
                            assert!(mode>=6&&slot==6&&step>=32);assert_eq!(r.a_credited,0);
                            let mut fields=rest.splitn(3,'/');let offset=fields.next().unwrap().parse::<usize>().unwrap();
                            let count=fields.next().unwrap().parse::<usize>().unwrap();assert_eq!(fields.next().unwrap(),format!("versions/{hash}"));
                            if r.code==Code::Ok{assert_eq!(r.payload,raw[offset..offset+count]);assert_eq!(r.gas_charged,2+(count as u64).div_ceil(64));
                                range_reads+=1;range_bytes+=count;let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();
                                if mode>=8{assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                                else{assert_eq!(serde_json::from_slice::<ActionResult>(feedback).unwrap(),r);}
                                max_feedback=max_feedback.max(feedback.len());}
                        }
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"||key==&format!("/self/versions/{hash}")){
                        assert!(mode>=4&&slot==6&&step>=32);assert_eq!(r.a_credited,0);
                        if r.code==Code::Ok{if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"){
                            active_reads+=1;assert_eq!(r.payload,hash.as_bytes());
                        }else{source_reads+=1;assert_eq!(r.payload,raw);max_feedback=max_feedback.max(serde_json::to_vec(&r).unwrap().len());}}
                    }
                    if matches!(&a.action,Some(Action::Write{key,..}) if key==&candidate_key||key=="/self/active"){
                        assert!(mode>=2&&slot==switch_slot&&step>=32);invest_fees+=fee;
                        if r.code==Code::Ok{
                            assert_eq!(r.a_credited,0);assert!(fee>0);
                            if matches!(&a.action,Some(Action::Write{key,..}) if key==&candidate_key){
                                assert!(installed_at.is_none());if mode>=4{assert_eq!(active_reads,1);if mode>=6{assert_eq!(source_reads,0);assert_eq!(range_reads,2);}else{assert_eq!(source_reads,1);}}let o=&w.state.objects[&candidate_key];
                                assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);assert_eq!(o.bytes,candidate.canonical_bytes());installed_at=Some(step);
                            }else{
                                assert!(activate);assert!(preinstalled||installed_at.is_some_and(|t|t<step));assert!(switched_at.is_none());
                                assert_eq!(w.state.objects["/self/active"].version,1);
                                assert_eq!(w.state.objects["/self/active"].bytes,candidate_hash.as_bytes());
                                assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(candidate_hash.as_str()));
                                assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());switched_at=Some(step);switch_balance=Some(balance);
                            }
                        }
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<count&&slot%3==1&&use_value(slot,switched_at.is_some()));
                        assert!(!summaries.iter().any(|(_,i)|*i==slot));
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![tasks[slot].0.task_id.as_bytes()[0],slot as u8,0,tasks[slot].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(tasks[slot].1 as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);
                        if mode>=24||(mode>=16&&switched_at.is_some())||((mode==21||mode==23)&&slot>=3){let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                        summaries.push((step,slot));
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<count);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        if phase_probe&&mode>=51&&slot==12{
                            assert!(phase_memory.is_none());
                            let mut expected=vec![0u8;4];
                            for &(_,j,_) in &declines{
                                assert!(j<12&&j%3==1);
                                expected[j/3]=1;
                            }
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let awaiting=c.awaiting.as_ref().expect("phase boundary offer feedback");
                            assert_eq!(awaiting.next,"offer");
                            assert_eq!(awaiting.forwarded.first(),Some(&Value::Bytes(expected.clone())));
                            assert_eq!(awaiting.forwarded.get(1),Some(&Value::U32(12)));
                            phase_memory=Some(expected.clone());
                            let effective=match mode{
                                54=>vec![0u8;4],
                                55=>expected.iter().map(|&v|1-v).collect::<Vec<u8>>(),
                                _=>expected.clone()
                            };
                            // Trusted causal intervention only. No world action,
                            // credit, timing, program or other state is changed.
                            // Apply the same explicit intervention to the replay.
                            if mode>=54{
                                for organisms in [&mut w.state.organisms,&mut replay.state.organisms]{
                                    let c=organisms.get_mut(&ORGANISM_ID).unwrap().vm_continuation.as_mut().unwrap();
                                    let awaiting=c.awaiting.as_mut().unwrap();
                                    assert_eq!(awaiting.forwarded[0],Value::Bytes(expected.clone()));
                                    awaiting.forwarded[0]=Value::Bytes(effective.clone());
                                }
                            }
                            effective_phase_memory=Some(effective);
                        }
                        if mode>=24||(mode>=16&&switched_at.is_some())||((mode==21||mode==23)&&slot>=3){let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                        reads.push((step,slot));
                        if slot%3==1&&use_value(slot,switched_at.is_some()){assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot,switched_at.is_some()));}
                    }
                    if r.a_credited>0{
                        assert!(slot<count);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert!(slot<count&&slot%3==1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!reads.iter().any(|(_,i)|*i==slot));
                        let id=tasks[slot].0.task_id.as_bytes()[0];let key=format!("{DECLINE}{id:02x}");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,(slot as u64).to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}{id:02x}"),offer_version:slot as u64,step});
                        assert_eq!(w.state.objects[OFFER].version,slot as u64+1);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[slot+1].0);
                        assert!(want_decline(slot,switched_at.is_some()));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                    let resolved=settlements.len()+declines.len();
                    if resolved==switch_slot&&tail_start.is_none(){tail_start=Some(balance);tail_min=Some(balance);}
                    if resolved>0&&resolved%3==0&&milestones.len()<resolved/3{milestones.push((step,resolved,balance,post_fees,post_credit));}
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode==0||mode==25||mode==49{assert!(declines.is_empty());}
                assert_eq!(w.state.objects.contains_key(&candidate_key),preinstalled||installed_at.is_some());
                if preinstalled{assert!(installed_at.is_none());assert_eq!(active_reads,0);assert_eq!(range_reads,0);assert_eq!(source_reads,0);}
                if !activate{assert!(switched_at.is_none());}
                if (20..24).contains(&mode){assert!(policy_write_at.is_some());assert!(policy_read_at.is_some());assert!(installed_at.is_none());assert!(switched_at.is_none());assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(hash.as_str()));}
                if (12..14).contains(&mode){assert!(gate_at.is_some());assert!(gate_path.is_some());if gate_path==Some(false){assert_eq!(active_reads,0);assert_eq!(range_reads,0);assert!(installed_at.is_none());assert!(switched_at.is_none());}}
                if switched_at.is_some(){assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(candidate_hash.as_str()));}
                if mode==0||mode==25||mode==49{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==count{
                    if phase_probe&&mode>=51{assert!(phase_memory.is_some());}
                    assert!(settlements.iter().any(|s|s.1==count-1));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if switched_at.is_some()&&mode<16{6}else{count as u32})));
                    assert_eq!(milestones.len(),count/3);
                    if mode>0&&mode!=25&&mode!=49{
                        assert_eq!(summaries.len(),(1..count).step_by(3).filter(|&j|use_value(j,switched_at.is_some())).count());
                    }
                }
                if let Some(start)=tail_start{assert_eq!(balance as i64-start as i64,tail_credit as i64-tail_fees as i64);}
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_EARNED_REPLACE mode={mode} count={count} endowment={endowment} installed_at={installed_at:?} switched_at={switched_at:?} invest_fees={invest_fees} construction_fees={construction_fees} active_reads={active_reads} source_reads={source_reads} range_reads={range_reads} range_bytes={range_bytes} max_feedback={max_feedback} binary_range={} fused={} preinstalled={preinstalled} switch_slot={switch_slot} candidate_B={} candidate_setup_A={candidate_setup_fee} policy_write_at={policy_write_at:?} policy_read_at={policy_read_at:?} policy_fees={policy_fees} tail_start={tail_start:?} tail_fees={tail_fees} tail_credit={tail_credit} tail_min={tail_min:?} gate_at={gate_at:?} gate_balance={gate_balance:?} gate_path={gate_path:?} gate_fees={gate_fees} switch_balance={switch_balance:?} phase_memory={phase_memory:?} effective_phase_memory={effective_phase_memory:?} sampled_losses={sampled_losses} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",(8..14).contains(&mode),(10..14).contains(&mode),candidate.canonical_bytes().len(),summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }

    // Two real paid trials, then a bounded policy-state revision.
    // Modes 2/3/4 share exploration and arithmetic; only selection differs.
    // 91=start observation, 92=middle observation, 93=chosen policy
    // (0=accept without summary, 1=existing value gate).
    fn trial_policy_root(mode:u32)->Program{
        assert!((2..=4).contains(&mode));
        let mut p=repeated_summary_choice_root(3);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=(90..=93).map(|id|Param{id,ty:Type::U32}).collect::<Vec<_>>();
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let args=vec![90,91,92,93];let fba=vec![90,91,92,93,2];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(91,Op::ConstU32(0)),i(92,Op::ConstU32(0)),i(93,Op::ConstU32(0))]);
            }else{b.params.splice(1..1,ctx[1..].iter().cloned());}
            let extend=|a:&mut Vec<u32>|{a.splice(1..1,[91,92,93]);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>extend(args),
                Terminator::Branch{true_args,false_args,..}=>{extend(true_args);extend(false_args);},
                Terminator::Yield{next_args,..}=>extend(next_args),
                Terminator::RepeatBounded{body_args,done_args,..}=>{extend(body_args);extend(done_args);},
                Terminator::Return{..}=>{},
                _=>panic!("unexpected repeated graph")
            }
        }
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="summary_dispatch").unwrap();
        if let Terminator::Branch{if_true,..}=&mut dispatch.terminator{*if_true="trial_slot".into();}
        else{panic!("dispatch");}
        f.blocks.extend([
            Block{id:"trial_slot".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(10)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"trial_route".into(),true_args:args.clone(),
                    if_false:"trial_status".into(),false_args:args.clone()}},
            Block{id:"trial_status".into(),params:ctx.clone(),instructions:vec![i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"trial_reply".into(),next_args:args.clone()}},
            Block{id:"trial_reply".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"trial_measure".into(),true_args:fba.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"trial_measure".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(1)),i(15,Op::EqU32(90,14))],
                terminator:Terminator::Branch{condition:15,if_true:"trial_first".into(),true_args:vec![90,13,92,93],
                    if_false:"trial_middle_or_end".into(),false_args:vec![90,91,92,93,13]}},
            Block{id:"trial_first".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"trial_route".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_middle_or_end".into(),params:{
                let mut ps=ctx.clone();ps.push(Param{id:3,ty:Type::U32});ps
            },instructions:vec![i(10,Op::ConstU32(4)),i(11,Op::EqU32(90,10))],
                terminator:Terminator::Branch{condition:11,if_true:"trial_second".into(),true_args:vec![90,91,3,93],
                    if_false:"trial_compare".into(),false_args:vec![90,91,92,93,3]}},
            Block{id:"trial_second".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"trial_route".into(),args:vec![90,91,92,10]}},
            // Compare signed gains without underflow: accept iff 2*middle >= start+end.
            // +1 on both sides makes the divisor nonzero.
            Block{id:"trial_compare".into(),params:{
                let mut ps=ctx.clone();ps.push(Param{id:3,ty:Type::U32});ps
            },instructions:vec![
                i(10,Op::Add(92,92)),i(11,Op::Add(91,3)),i(12,Op::ConstU32(1)),
                i(13,Op::Add(10,12)),i(14,Op::Add(11,12)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if mode==3{"trial_choose_accept".into()}else{"trial_choose_value".into()},
                    true_args:args.clone(),
                    if_false:if mode==4{"trial_choose_value".into()}else{"trial_choose_accept".into()},
                    false_args:args.clone()}},
            Block{id:"trial_choose_accept".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(0))],
                terminator:Terminator::Jump{target:"trial_save".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_choose_value".into(),params:ctx.clone(),instructions:vec![i(10,Op::ConstU32(1))],
                terminator:Terminator::Jump{target:"trial_save".into(),args:vec![90,91,92,10]}},
            Block{id:"trial_save".into(),params:ctx.clone(),instructions:vec![
                i(10,literal(b"/self/learned/production-policy")),i(11,Op::PackByte(93)),i(12,Op::ConstU32(u32::MAX))],
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],next:"trial_saved".into(),next_args:args.clone()}},
            Block{id:"trial_saved".into(),params:fb,instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"trial_route".into(),true_args:args.clone(),
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"trial_route".into(),params:ctx,instructions:vec![i(10,Op::ConstU32(0)),i(11,Op::EqU32(93,10))],
                terminator:Terminator::Branch{condition:11,if_true:"chain_read".into(),true_args:args.clone(),
                    if_false:"summary_read".into(),false_args:args}}
        ]);
        p.validate().expect("typed paid trial policy");p
    }

    #[test]
    fn s29_trial_policy_revision_native(){
        for mode in 0..5{
            let p=if mode==0{repeated_summary_choice_root(0)}else if mode==1{repeated_summary_choice_root(3)}else{trial_policy_root(mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [650u64,1000]{
            for tape in ["LOW_FIRST","HIGH_FIRST","INTERLEAVED","REVERSE"]{
            for summary_fee in [2u64,32]{
                // Equal opportunity multiset, different ordering.
                let choices:[(bool,u64);4]=match tape{
                    "LOW_FIRST"=>[(false,1),(true,250),(false,250),(true,600)],
                    "HIGH_FIRST"=>[(true,600),(false,250),(true,250),(false,1)],
                    "INTERLEAVED"=>[(false,250),(true,600),(false,1),(true,250)],
                    _=>[(true,250),(false,1),(true,600),(false,250)]
                };
                let templates=chain_tasks(first);
                let tasks=(0..12usize).map(|slot|{
                    let mut task=templates[slot%3].0.clone();
                    task.task_id=char::from(b'a'+slot as u8).to_string();
                    let price=if slot==0{first}else if slot%3==1{
                        let (long,price)=choices[slot/3];
                        if long{task.held_out_input=vec![255;96];}price
                    }else{250};
                    (task,price)
                }).collect::<Vec<_>>();
                assert_eq!(tasks.iter().map(|(_,p)|*p).sum::<u64>(),first+2851);
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_long_summarized_transform_sequence(config,tasks.clone(),4096,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,4096u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut at64,mut gas)=(0u64,0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summaries=Vec::new();
                let mut observations=Vec::<(usize,u64)>::new();
                let mut selected=None;
                let use_value=|slot:usize,selected:Option<u8>|mode==1||(mode>=2&&(slot==4||(slot>=7&&selected==Some(1))));
                let want_decline=|slot:usize,selected:Option<u8>|slot%3==1&&use_value(slot,selected)&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64;
                let mut milestones=Vec::new();
                for step in 30..78{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48||step==64{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else if step==48{at48=balance;}else{at64=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,4352-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert!(mode>=2);assert_eq!(slot,[1,4,7][observations.len()]);
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        observations.push((slot,balance));
                    }
                    if matches!(&a.action,Some(Action::Write{key,..}) if key=="/self/learned/production-policy")&&r.code==Code::Ok{
                        assert!(mode>=2&&slot==7);assert_eq!(observations.len(),3);assert!(selected.is_none());
                        assert_eq!(r.a_credited,0);assert!(fee>0);
                        let chosen=if mode==3{0}else if mode==4{1}else{
                            u8::from(2*observations[1].1<observations[0].1+observations[2].1)
                        };
                        let object=&w.state.objects["/self/learned/production-policy"];
                        assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                        assert_eq!(object.bytes,vec![chosen]);selected=Some(chosen);
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<12&&slot%3==1&&use_value(slot,selected));
                        assert!(!summaries.iter().any(|(_,i)|*i==slot));
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![tasks[slot].0.task_id.as_bytes()[0],slot as u8,0,tasks[slot].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(tasks[slot].1 as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summaries.push((step,slot));
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<12);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot%3==1&&use_value(slot,selected){assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot,selected));}
                        if mode>=2&&slot>=7{assert!(selected.is_some());}
                    }
                    if r.a_credited>0{
                        assert!(slot<12);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert!(slot<12&&slot%3==1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!reads.iter().any(|(_,i)|*i==slot));
                        let id=tasks[slot].0.task_id.as_bytes()[0];let key=format!("{DECLINE}{id:02x}");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,(slot as u64).to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}{id:02x}"),offer_version:slot as u64,step});
                        assert_eq!(w.state.objects[OFFER].version,slot as u64+1);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[slot+1].0);
                        assert!(want_decline(slot,selected));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                    let resolved=settlements.len()+declines.len();
                    if resolved>0&&resolved%3==0&&milestones.len()<resolved/3{milestones.push((step,resolved,balance,post_fees,post_credit));}
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode==0{assert!(declines.is_empty());}
                assert_eq!(w.state.objects.contains_key("/self/learned/production-policy"),selected.is_some());
                if mode==0{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==12{
                    assert!(settlements.iter().any(|s|s.1==11));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(12)));
                    assert_eq!(milestones.len(),4);
                    if mode==1{assert_eq!(summaries.len(),4);}
                    if mode>=2{assert_eq!(observations.len(),3);assert_eq!(summaries.len(),if selected==Some(1){3}else{1});}
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_TRIAL_POLICY mode={mode} selected={selected:?} observations={observations:?} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }

    // A second gate only on long, nominally profitable offers.
    // Both arms pay the same status observation and comparison cost.
    fn summary_liquidity_choice_root(use_gate:bool)->Program{
        let mut p=summary_choice_root(3);let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let ctx=vec![Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        let mut reply=fb.clone();reply.push(Param{id:3,ty:Type::Bytes});
        let args=vec![90];let fba=vec![90,2];let rep=vec![90,2,3];
        let accept=f.blocks.iter_mut().find(|b|b.id=="summary_accept").unwrap();
        accept.instructions=vec![
            i(10,Op::ConstU32(3)),i(11,Op::ByteAt(2,10)),
            i(12,Op::ConstU32(32)),i(13,Op::Div(11,12)),
            i(14,Op::ConstU32(0)),i(15,Op::EqU32(13,14))];
        accept.terminator=Terminator::Branch{condition:15,if_true:"chain_read".into(),true_args:args.clone(),
            if_false:"summary_cash_read".into(),false_args:fba.clone()};
        f.blocks.extend([
            Block{id:"summary_cash_read".into(),params:fb.clone(),instructions:vec![
                i(10,literal(b"/sys/resource-status"))],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"summary_cash_reply".into(),next_args:fba.clone()}},
            Block{id:"summary_cash_reply".into(),params:reply.clone(),instructions:vec![
                i(10,literal(b"code")),i(11,Op::JsonFieldString(3,10)),
                i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"summary_cash_decide".into(),true_args:rep,
                    if_false:"failed".into(),false_args:args.clone()}},
            Block{id:"summary_cash_decide".into(),params:reply,instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(3,10)),
                i(12,literal(b"a_available")),i(13,Op::JsonFieldU32(11,12)),
                i(14,Op::ConstU32(500)),i(15,Op::Div(13,14)),
                i(16,Op::ConstU32(0)),i(17,Op::EqU32(15,16))],
                terminator:Terminator::Branch{condition:17,
                    if_true:if use_gate{"summary_decline".into()}else{"summary_cash_continue".into()},
                    true_args:fba.clone(),if_false:"summary_cash_continue".into(),false_args:fba}},
            Block{id:"summary_cash_continue".into(),params:fb,instructions:vec![],
                terminator:Terminator::Jump{target:"chain_read".into(),args}}
        ]);
        p.validate().expect("typed long-offer cash gate");p
    }

    #[test]
    fn s29_summary_liquidity_choice_native(){
        for mode in 0..4{
            let p=if mode==0{chain_root()}else if mode==1{summary_choice_root(3)}else{summary_liquidity_choice_root(mode==3)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for first in [350u64,450,550,650,1000]{
            for long in [false,true]{
            for middle_price in [250u64,600]{
            for summary_fee in [2u64,32]{
                let mut tasks=chain_tasks(first);
                if long{tasks[1].0.held_out_input=vec![255;96];}
                tasks[1].1=middle_price;tasks[2].1=400;
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=World::with_summarized_transform_sequence(config,tasks.clone(),2200,summary_fee).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,2200u64);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut gas)=(0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summary_at=None;let mut middle_reads=0u64;
                let mut want_decline=mode>0&&middle_price<200+2*tasks[1].0.held_out_input.len() as u64;
                let mut cash_at=None;let mut cash_available=None;
                for step in 30..54{
                    assert_eq!(w.state.step,step);
                    if step==32||step==48{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else{at48=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,2456-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/transform-summary/1")&&r.code==Code::Ok{
                        assert_eq!(slot,1);assert!(mode>0);assert!(summary_at.is_none());
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![b'b',1,0,tasks[1].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(middle_price as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);summary_at=Some(step);
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert!(mode>=2&&long&&!want_decline);assert_eq!(slot,1);
                        assert!(summary_at.is_some_and(|s|s<step));assert!(cash_at.is_none());
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        cash_at=Some(step);cash_available=Some(balance);
                        if mode==3&&balance<500{want_decline=true;}
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<3);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((step,slot));
                        if slot==1{middle_reads+=1;if mode>0{assert!(summary_at.is_some());assert!(!want_decline);}
                            if mode>=2&&long{assert!(cash_at.is_some());}}
                    }
                    if r.a_credited>0{
                        assert!(slot<3);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert_eq!(slot,1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summary_at.is_some_and(|s|s<step));assert_eq!(middle_reads,0);
                        let key=format!("{DECLINE}62");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,1u64.to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}62"),offer_version:1,step});
                        assert_eq!(w.state.objects[OFFER].version,2);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[2].0);
                        assert!(want_decline);
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if !want_decline{assert!(declines.is_empty());}
                if mode==0{assert!(summary_at.is_none());}
                if summary_at.is_some()&&want_decline{assert_eq!(middle_reads,0);}
                if settlements.len()+declines.len()==3{
                    assert!(settlements.iter().any(|s|s.1==2));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                }
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_SUMMARY_LIQUIDITY mode={mode} cash_at={cash_at:?} cash_available={cash_available:?} summary_fee={summary_fee} summary_at={summary_at:?} middle_reads={middle_reads} first={first} long={long} middle_price={middle_price} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?}",raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
            }
        }
    }

    #[test]
    fn finite_escrow_productive_chain_native(){
        let p=chain_root();let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
        let mut install=None;
        for first in [1,1000]{
            let tasks=chain_tasks(first);
            let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            }
            let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            if let Some(v)=install{assert_eq!(paid,v);}else{install=Some(paid);}
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            while w.state.step<16{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut balance=256u64;let mut remaining=1400u64;let mut fees=0u64;
            let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
            for _ in 0..12{
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                assert_eq!(r,rr);
                let fee=r.gas_charged+r.vm_gas_charged;
                balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                remaining=remaining.checked_sub(r.a_credited).unwrap();
                received+=r.a_credited;fees+=fee;
                assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                let escrow=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,1656-fees);
                let e=w.audit.last().unwrap();
                if r.code==Code::Gas{gas+=1;}
                if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                    let slot=settlements.len();
                    assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                    reads.push((e.step,slot));
                }
                if r.a_credited>0{
                    let slot=settlements.len();let (task,price)=&tasks[slot];
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                    assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                    assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                    settlements.push((e.step,slot,*price));
                    let ledger=&escrow.sequence.as_ref().unwrap().settled;
                    assert_eq!(ledger.len(),slot+1);
                    assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    let public=&w.state.objects[OFFER];
                    let next=(slot+1).min(2);
                    assert_eq!(public.version,next as u64);
                    assert_eq!(serde_json::from_slice::<TransformTask>(&public.bytes).unwrap(),tasks[next].0);
                }
            }
            println!("S29_PRODUCTIVE_CHAIN first={first} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let expected=if first==1000{3}else{1};
            assert_eq!(settlements.len(),expected);
            assert_eq!(received,if first==1000{1400}else{1});
            for (slot,(task,_)) in tasks.iter().enumerate(){
                let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                if slot<expected{
                    let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                    assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                    assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                    assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                }
            }
            if first==1000{
                assert_eq!(gas,0);assert!(fees>257);assert_eq!(remaining,0);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
            }else{assert!(gas>0);assert_eq!(remaining,1399);}
        }
    }
    #[test]
    fn finite_escrow_productive_chain_negative(){
        let cfg=Config{seed:129,a_gas_per_epoch:256,epoch_length:16,..Config::default()};
        let mut duplicate=chain_tasks(1000);duplicate[1].0.task_id="a".into();
        assert!(matches!(World::with_transform_sequence(cfg.clone(),duplicate,1400),Err(Code::BadRequest)));
        assert!(matches!(World::with_transform_sequence(cfg.clone(),chain_tasks(1000),1399),Err(Code::BadRequest)));
        let tasks=chain_tasks(1000);
        let write=|task:&TransformTask,wrong:bool|{
            let mut bytes=vec![task.held_out_input.len() as u8^u8::from(wrong)];
            bytes.extend_from_slice(Sha256::digest(&task.held_out_input).as_slice());bytes.extend_from_slice(&[0x55;247]);
            Action::Write{actor:ORGANISM_ID,key:format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]),bytes,expected_version:None}
        };
        let mut bad=World::with_transform_sequence(cfg.clone(),tasks.clone(),1400).unwrap();
        assert_eq!(bad.tick(Some(write(&tasks[0].0,true))).a_credited,0);
        assert_eq!(bad.state.objects[OFFER].version,0);
        assert_eq!(bad.state.transform_escrow.as_ref().unwrap().remaining_a,1400);
        let mut w=World::with_transform_sequence(cfg,tasks.clone(),1400).unwrap();
        assert_eq!(w.tick(Some(write(&tasks[0].0,false))).a_credited,1000);
        let r=w.tick(Some(write(&tasks[0].0,false)));
        assert_eq!(r.code,Code::Conflict);assert_eq!(r.a_credited,0);
        assert_eq!(w.state.objects[OFFER].version,1);
        while w.state.step<17{w.tick(None);}
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
        assert_eq!(w.state.transform_escrow.as_ref().unwrap().remaining_a,400);
        assert_eq!(w.tick(Some(write(&tasks[1].0,false))).a_credited,200);
        assert_eq!(w.tick(Some(write(&tasks[2].0,false))).a_credited,200);
        assert_eq!(w.state.transform_escrow.as_ref().unwrap().remaining_a,0);
        assert_eq!(w.state.objects[OFFER].version,2);
        println!("S29_CHAIN_NEGATIVE duplicate=true overcommitted=true wrong_no_advance=true stale_no_credit=true epoch_preserved=true");
    }

    fn liquidity_root(estimate:bool)->Program{
        let mut p=chain_root();let f=&mut p.functions[0];
        let yields=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.push(Instruction{id:91,op:Op::ConstU32(0)});
            }else{
                let at=if yields.contains(&b.id){b.params.len()-1}else{b.params.len()};
                b.params.insert(at,Param{id:91,ty:Type::U32});
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.push(91),
                Terminator::Branch{true_args,false_args,..}=>{true_args.push(91);false_args.push(91);},
                Terminator::Yield{next_args,..}=>next_args.push(91),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.push(91);done_args.push(91);},
                Terminator::Return{..}=>{}
            }
        }
        let ctx=vec![Param{id:90,ty:Type::U32},Param{id:91,ty:Type::U32}];
        let mut initial_reply=ctx.clone();initial_reply.push(Param{id:2,ty:Type::Bytes});
        let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
        entry.instructions.push(Instruction{id:10,op:literal(b"/sys/resource-status")});
        entry.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"liquidity_initial".into(),next_args:vec![90,91]};
        let credit=f.blocks.iter_mut().find(|b|b.id=="chain_credit").unwrap();
        credit.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![90,91],
            if_false:"liquidity_read".into(),false_args:vec![90,91,11]};
        // The old increment is replaced by a measured-interval decision.
        f.blocks.retain(|b|b.id!="chain_advance");
        let mut cost_ctx=ctx.clone();cost_ctx.push(Param{id:92,ty:Type::U32});
        let mut cost_reply=cost_ctx.clone();cost_reply.push(Param{id:2,ty:Type::Bytes});
        let measured=|id:u32|vec![
            Instruction{id:10,op:literal(b"payload")},Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:literal(b"a_available")},Instruction{id,op:Op::JsonFieldU32(11,12)}
        ];
        let mut measure=measured(13);
        measure.extend([
            Instruction{id:14,op:Op::Add(91,92)},Instruction{id:15,op:Op::Sub(14,13)},
            Instruction{id:16,op:Op::ConstU32(0)},Instruction{id:17,op:Op::EqU32(15,16)},
            Instruction{id:18,op:Op::ConstU32(1)},Instruction{id:19,op:Op::Add(90,18)}
        ]);
        let mut compare_ctx=ctx.clone();compare_ctx.push(Param{id:92,ty:Type::U32});
        f.blocks.extend([
            Block{id:"liquidity_initial".into(),params:initial_reply,instructions:measured(13),
                terminator:Terminator::Jump{target:"chain_header".into(),args:vec![90,13]}},
            Block{id:"liquidity_read".into(),params:cost_ctx,instructions:vec![Instruction{id:10,op:literal(b"/sys/resource-status")}],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"liquidity_measure".into(),next_args:vec![90,91,92]}},
            Block{id:"liquidity_measure".into(),params:cost_reply,instructions:measure,
                terminator:Terminator::Branch{condition:17,if_true:"failed".into(),true_args:vec![19,13],
                    if_false:"liquidity_compare".into(),false_args:vec![19,13,15]}},
            Block{id:"liquidity_compare".into(),params:compare_ctx,instructions:vec![
                Instruction{id:10,op:Op::Div(91,92)},Instruction{id:11,op:Op::ConstU32(0)},
                Instruction{id:12,op:Op::EqU32(10,11)}
            ],terminator:if estimate{Terminator::Branch{condition:12,if_true:"failed".into(),true_args:vec![90,91],
                if_false:"chain_header".into(),false_args:vec![90,91]}}
                else{Terminator::Jump{target:"chain_header".into(),args:vec![90,91]}}}
        ]);
        p.validate().expect("typed measured liquidity");p
    }
    #[test]
    fn s29_measured_liquidity_native(){
        for first in [1,1000]{
            let mut totals=Vec::new();
            for estimate in [false,true]{
                let p=liquidity_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let tasks=chain_tasks(first);
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:384}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=384u64;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..12{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,1784-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_LIQUIDITY first={first} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=if first==1000{3}else{1};
                assert_eq!(settlements.len(),expected);assert_eq!(sensors.len(),expected+1);
                assert_eq!(received,if first==1000{1400}else{1});
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if first==1000{
                    assert_eq!(gas,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
                    assert!(intervals.iter().all(|x|x.2>0));
                }else{
                    assert_eq!(intervals[0].2,0);
                    if estimate{
                        assert_eq!(gas,0);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(1)));
                        assert_eq!(reads.len(),1);
                    }else{assert!(gas>0);}
                }
                totals.push((balance,fees,paid));
            }
            if first==1{assert!(totals[1].0>totals[0].0);}
        }
    }
    #[test]
    fn s29_measured_liquidity_limits_native(){
        let mut false_affordable=Vec::new();let mut false_unaffordable=Vec::new();
        for tape in ["INCREASE","DECREASE"]{
        for grant in [384u64,512,640,768,896,1024,1280]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=liquidity_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                if tape=="INCREASE"{tasks[1].0.held_out_input=vec![7;255];}
                else{tasks[0].0.held_out_input=vec![7;128];}
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..12{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_LIQUIDITY_LIMIT tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                let first_interval=intervals.first().copied();
                let read_second=reads.iter().any(|(_,slot)|*slot==1);
                let normal_one=w.state.organisms[&ORGANISM_ID].last_return==Some(Value::U32(1));
                outcomes.push((expected,first_interval,read_second,gas,normal_one));
            }
            let (count_c,interval_c,_,_,_)=outcomes[0];
            let (count_e,interval_e,read_e,gas_e,normal_e)=outcomes[1];
            assert_eq!(interval_c,interval_e,"identical pre-decision measurement");
            if let Some((cost,available,q))=interval_e{
                if tape=="INCREASE"&&q>=1&&count_e==1&&read_e&&gas_e>0{
                    false_affordable.push((grant,cost,available));
                }
                if tape=="DECREASE"&&q==0&&count_e==1&&normal_e&&gas_e==0&&count_c>=2{
                    false_unaffordable.push((grant,cost,available));
                }
            }
        }
        }
        println!("S29_LIQUIDITY_COUNTEREXAMPLES false_affordable={false_affordable:?} false_unaffordable={false_unaffordable:?}");
        assert!(!false_affordable.is_empty());
        assert!(!false_unaffordable.is_empty());
    }


    // Paid next-offer inspection in both arms; finite 9-bit multiplication
    // implements the exact ratio without adding a VM primitive.
    fn size_conditioned_root(scale:bool)->Program{
        let mut p=liquidity_root(false);let f=&mut p.functions[0];
        let ys=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        let u=|id|Param{id,ty:Type::U32};
        let bts=|id|Param{id,ty:Type::Bytes};
        let ctx=vec![u(90),u(91),u(93),u(94)];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([Instruction{id:93,op:Op::ConstU32(0)},Instruction{id:94,op:Op::ConstU32(0)}]);
            }else{
                let at=if ys.contains(&b.id){b.params.len()-1}else{b.params.len()};
                b.params.insert(at,u(93));b.params.insert(at+1,u(94));
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.extend([93,94]),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([93,94]);false_args.extend([93,94]);},
                Terminator::Yield{next_args,..}=>next_args.extend([93,94]),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend([93,94]);done_args.extend([93,94]);},
                Terminator::Return{..}=>{}
            }
        }
        let m=f.blocks.iter_mut().find(|b|b.id=="liquidity_measure").unwrap();
        m.terminator=Terminator::Branch{condition:17,if_true:"failed".into(),true_args:vec![19,13,93,15],
            if_false:"chain_header".into(),false_args:vec![19,13,93,15]};
        f.blocks.retain(|b|b.id!="liquidity_compare");
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        assert_eq!(compute.params.iter().map(|p|p.id).collect::<Vec<_>>(),vec![90,2,91,93,94]);
        let tail=compute.instructions.split_off(compute.instructions.iter().position(|i|i.id==20).unwrap());
        compute.instructions.extend([Instruction{id:30,op:Op::ConstU32(0)},Instruction{id:31,op:Op::EqU32(90,30)}]);
        let args=vec![90,91,93,94,16,18,19];
        let mut offer_ctx=ctx.clone();offer_ctx.extend([bts(16),bts(18),u(19)]);
        compute.terminator=Terminator::Branch{condition:31,if_true:"size_submit".into(),
            true_args:args.clone(),if_false:"size_model_start".into(),false_args:args.clone()};
        let mut mul_ctx=offer_ctx.clone();mul_ctx.extend([u(95),u(96),u(97)]);
        let mut mul_args=args.clone();mul_args.extend([95,96,97]);
        f.blocks.extend([
            Block{id:"size_submit".into(),params:offer_ctx.clone(),instructions:tail,
                terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,24,25],next:"submitted".into(),next_args:vec![90,91,19,94]}},
            Block{id:"size_model_start".into(),params:offer_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::ConstU32(128)},Instruction{id:11,op:Op::Add(19,10)},
                Instruction{id:12,op:Op::ConstU32(0)}
            ],terminator:Terminator::Jump{target:"size_mul_header".into(),
                args:{let mut a=args.clone();a.extend([12,94,11]);a}}},
            Block{id:"size_mul_header".into(),params:mul_ctx.clone(),instructions:vec![],
                terminator:Terminator::RepeatScoped{limit:9,aggregate_limit:18,scope:90,
                    body:"size_mul_step".into(),body_args:mul_args.clone(),done:"size_compare".into(),done_args:mul_args.clone()}},
            Block{id:"size_mul_step".into(),params:mul_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::ConstU32(2)},Instruction{id:11,op:Op::Mod(97,10)},
                Instruction{id:12,op:Op::ConstU32(0)},Instruction{id:13,op:Op::Sub(12,11)},
                Instruction{id:14,op:Op::And(96,13)},Instruction{id:15,op:Op::Add(95,14)},
                Instruction{id:20,op:Op::Add(96,96)},Instruction{id:21,op:Op::Div(97,10)}
            ],terminator:Terminator::Jump{target:"size_mul_header".into(),
                args:{let mut a=args.clone();a.extend([15,20,21]);a}}},
            Block{id:"size_compare".into(),params:mul_ctx,instructions:vec![
                Instruction{id:10,op:Op::ConstU32(128)},Instruction{id:11,op:Op::Add(93,10)},
                Instruction{id:12,op:Op::Div(95,11)},Instruction{id:13,op:Op::ConstU32(0)},
                Instruction{id:14,op:Op::EqU32(if scale{12}else{94},13)}
            ],terminator:Terminator::Branch{condition:14,if_true:"failed".into(),true_args:vec![90,91,93,94],
                if_false:"size_gate".into(),false_args:{let mut a=args.clone();a.push(if scale{12}else{94});a}}},
            Block{id:"size_gate".into(),params:{let mut c=offer_ctx;c.push(u(92));c},instructions:vec![
                Instruction{id:10,op:Op::Div(91,92)},Instruction{id:11,op:Op::ConstU32(0)},
                Instruction{id:12,op:Op::EqU32(10,11)}
            ],terminator:Terminator::Branch{condition:12,if_true:"failed".into(),true_args:vec![90,91,93,94],
                if_false:"size_submit".into(),false_args:args}}
        ]);
        p.validate().expect("typed size conditioned liquidity");p
    }

    #[test]
    fn s29_size_conditioned_liquidity_native(){
        let mut avoided=Vec::new();let mut recovered=Vec::new();let mut lost=Vec::new();
        for tape in ["INCREASE","DECREASE"]{
        for grant in [384u64,512,640,768,896,1024,1280]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=size_conditioned_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                if tape=="INCREASE"{tasks[1].0.held_out_input=vec![7;255];}
                else{tasks[0].0.held_out_input=vec![7;128];}
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_SIZE_LIQUIDITY tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                let first_interval=intervals.first().copied();
                let read_second=reads.iter().any(|(_,slot)|*slot==1);
                let normal_one=w.state.organisms[&ORGANISM_ID].last_return==Some(Value::U32(1));
                outcomes.push((expected,first_interval,read_second,gas,normal_one));
            }
            let (count_c,interval_c,read_c,gas_c,_)=outcomes[0];
            let (count_e,interval_e,_,gas_e,normal_e)=outcomes[1];
            assert_eq!(interval_c,interval_e,"identical first-task measurement");
            if tape=="INCREASE"&&count_c==1&&read_c&&gas_c>0&&count_e==1&&normal_e&&gas_e==0{
                avoided.push(grant);
            }
            if tape=="DECREASE"&&count_e>count_c&&gas_e==0{recovered.push(grant);}
            if count_e<count_c{lost.push((tape,grant,count_c,count_e));}
        }
        }
        println!("S29_SIZE_COUNTEREXAMPLES avoided={avoided:?} recovered={recovered:?} lost={lost:?}");
        assert!(!avoided.is_empty());
        assert!(!recovered.is_empty());
    }


    // Same paid inspection, much cheaper additive size prior. All quantities
    // bounded by the fixture; division by L is safe after a paid nonempty task.
    fn additive_liquidity_root(add:bool)->Program{
        let mut p=size_conditioned_root(false);let f=&mut p.functions[0];
        f.blocks.retain(|b|!matches!(b.id.as_str(),"size_mul_header"|"size_mul_step"|"size_compare"));
        let start=f.blocks.iter_mut().find(|b|b.id=="size_model_start").unwrap();
        let args=vec![90,91,93,94,16,18,19];
        let ctx=start.params.clone();
        assert_eq!(ctx.iter().map(|p|p.id).collect::<Vec<_>>(),args);
        start.instructions=vec![
            Instruction{id:10,op:Op::Add(94,19)},
            Instruction{id:11,op:Op::Div(10,93)},
            Instruction{id:12,op:Op::ConstU32(0)},
            Instruction{id:13,op:Op::EqU32(11,12)}
        ];
        start.terminator=Terminator::Branch{condition:13,if_true:"failed".into(),
            true_args:vec![90,91,93,94],if_false:"additive_compare".into(),false_args:args.clone()};
        f.blocks.push(Block{id:"additive_compare".into(),params:ctx,instructions:vec![
            Instruction{id:10,op:Op::Add(94,19)},Instruction{id:11,op:Op::Sub(10,93)},
            Instruction{id:12,op:Op::ConstU32(0)},Instruction{id:13,op:Op::EqU32(11,12)}
        ],terminator:Terminator::Branch{condition:13,if_true:"failed".into(),true_args:vec![90,91,93,94],
            if_false:"size_gate".into(),false_args:{let mut a=args;a.push(if add{11}else{94});a}}});
        p.validate().expect("typed bounded additive liquidity");p
    }

    #[test]
    fn s29_additive_liquidity_native(){
        let mut avoided=Vec::new();let mut recovered=Vec::new();let mut lost=Vec::new();
        for tape in ["INCREASE","DECREASE"]{
        for grant in [384u64,512,640,768,896,1024,1280]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=additive_liquidity_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                if tape=="INCREASE"{tasks[1].0.held_out_input=vec![7;255];}
                else{tasks[0].0.held_out_input=vec![7;128];}
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_ADDITIVE_LIQUIDITY tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                let first_interval=intervals.first().copied();
                let read_second=reads.iter().any(|(_,slot)|*slot==1);
                let normal_one=w.state.organisms[&ORGANISM_ID].last_return==Some(Value::U32(1));
                outcomes.push((expected,first_interval,read_second,gas,normal_one));
            }
            let (count_c,interval_c,read_c,gas_c,_)=outcomes[0];
            let (count_e,interval_e,_,gas_e,normal_e)=outcomes[1];
            assert_eq!(interval_c,interval_e,"identical first-task measurement");
            if tape=="INCREASE"&&count_c==1&&read_c&&gas_c>0&&count_e==1&&normal_e&&gas_e==0{
                avoided.push(grant);
            }
            if tape=="DECREASE"&&count_e>count_c&&gas_e==0{recovered.push(grant);}
            if count_e<count_c{lost.push((tape,grant,count_c,count_e));}
        }
        }
        println!("S29_ADDITIVE_COUNTEREXAMPLES avoided={avoided:?} recovered={recovered:?} lost={lost:?}");
        assert!(!avoided.is_empty());
        assert!(!recovered.is_empty());
    }


    // Same fitting computation in both arms; only the prediction slope differs.
    fn two_sample_fit_root(use_fit:bool)->Program{
        let mut p=additive_liquidity_root(true);let f=&mut p.functions[0];
        let ys=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        let u=|id|Param{id,ty:Type::U32};
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([Instruction{id:95,op:Op::ConstU32(0)},Instruction{id:96,op:Op::ConstU32(1)}]);
            }else{
                let at=if ys.contains(&b.id){b.params.len()-1}else{b.params.len()};
                b.params.insert(at,u(95));b.params.insert(at+1,u(96));
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.extend([95,96]),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend([95,96]);false_args.extend([95,96]);},
                Terminator::Yield{next_args,..}=>next_args.extend([95,96]),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend([95,96]);done_args.extend([95,96]);},
                Terminator::Return{..}=>{}
            }
        }
        let submit=f.blocks.iter_mut().find(|b|b.id=="size_submit").unwrap();
        if let Terminator::Yield{next_args,..}=&mut submit.terminator{
            *next_args=vec![90,91,19,94,93,96];
        }else{panic!("submission must yield");}
        let m=f.blocks.iter_mut().find(|b|b.id=="liquidity_measure").unwrap();
        m.instructions.extend([Instruction{id:20,op:Op::ConstU32(1)},Instruction{id:21,op:Op::EqU32(90,20)}]);
        m.terminator=Terminator::Branch{condition:21,if_true:"fit_second".into(),
            true_args:vec![19,13,93,15,95,96,94],if_false:"chain_header".into(),
            false_args:vec![19,13,93,15,95,96]};
        let base=vec![u(90),u(91),u(93),u(94),u(95),u(96)];
        let mut fit_ctx=base.clone();fit_ctx.push(u(97));
        f.blocks.extend([
            Block{id:"fit_second".into(),params:fit_ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::Div(95,93)},Instruction{id:11,op:Op::ConstU32(0)},Instruction{id:12,op:Op::EqU32(10,11)}
            ],terminator:Terminator::Branch{condition:12,if_true:"fit_increasing".into(),true_args:vec![90,91,93,94,95,96,97],
                if_false:"chain_header".into(),false_args:vec![90,91,93,94,95,96]}},
            Block{id:"fit_increasing".into(),params:fit_ctx,instructions:vec![
                Instruction{id:10,op:Op::Sub(93,95)},Instruction{id:11,op:Op::ConstU32(2)},
                Instruction{id:12,op:Op::Div(10,11)},Instruction{id:13,op:Op::Add(97,10)},
                Instruction{id:14,op:Op::Add(13,12)},Instruction{id:15,op:Op::Div(94,14)},
                Instruction{id:16,op:Op::ConstU32(0)},Instruction{id:17,op:Op::EqU32(15,16)}
            ],terminator:Terminator::Branch{condition:17,if_true:"chain_header".into(),true_args:vec![90,91,93,94,95,96],
                if_false:"chain_header".into(),false_args:vec![90,91,93,94,95,11]}}
        ]);
        // Reuse two-block checked additive prediction, computing both candidate
        // weighted lengths before selecting the actual operands for the gate.
        for id in ["size_model_start","additive_compare"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            let mut prefix=vec![
                Instruction{id:30,op:Op::ConstU32(1)},Instruction{id:31,op:Op::Sub(96,30)},
                Instruction{id:32,op:Op::ConstU32(0)},Instruction{id:33,op:Op::Sub(32,31)},
                Instruction{id:34,op:Op::And(19,33)},Instruction{id:35,op:Op::And(93,33)},
                Instruction{id:36,op:Op::Add(19,34)},Instruction{id:37,op:Op::Add(93,35)}
            ];
            for i in &mut b.instructions{
                if i.id==10{i.op=Op::Add(94,if use_fit{36}else{19});}
                if i.id==11{i.op=if id=="size_model_start"{Op::Div(10,if use_fit{37}else{93})}
                    else{Op::Sub(10,if use_fit{37}else{93})};}
            }
            prefix.append(&mut b.instructions);b.instructions=prefix;
        }
        p.validate().expect("typed two-sample fitting root");p
    }

    #[test]
    fn s29_two_sample_cost_fit_native(){
        let mut observed=std::collections::BTreeSet::new();let mut paired=Vec::new();
        for tape in ["DENSE_BYTES","SPARSE_BYTES"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=two_sample_fit_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_BYTES"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![byte;255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut fitted=None;let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        if slot==2{
                            assert_eq!(intervals.len(),2);
                            let delta=125u64;
                            let coefficient=if intervals[1].0>=intervals[0].0+delta+delta/2{2}else{1};
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&96),Some(&Value::U32(coefficient)));
                            observed.insert(coefficient);fitted=Some(coefficient);
                        }
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_TWO_SAMPLE_FIT tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} fitted={fitted:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.into_iter().take(2).collect::<Vec<_>>(),fitted,gas,balance,fees,paid));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical pre-fit measurements");
            assert_eq!(outcomes[0].2,outcomes[1].2,"same actual coefficient at third offer");
            paired.push((tape,grant,outcomes[0].0,outcomes[1].0,outcomes[0].3,outcomes[1].3,outcomes[0].4,outcomes[1].4));
        }
        }
        println!("S29_FIT_RESULTS observed={observed:?} pairs={paired:?}");
        assert!(observed.contains(&1));assert!(observed.contains(&2));
    }


    #[test]
    fn s29_cost_fit_transfer_limits_native(){
        let mut observed=std::collections::BTreeSet::new();let mut paired=Vec::new();
        let mut negative=Vec::new();let mut insufficient=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=two_sample_fit_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_TO_SPARSE"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![if byte==255{7}else{255};255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut fitted=None;let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        if slot==2{
                            assert_eq!(intervals.len(),2);
                            let delta=125u64;
                            let coefficient=if intervals[1].0>=intervals[0].0+delta+delta/2{2}else{1};
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&96),Some(&Value::U32(coefficient)));
                            observed.insert(coefficient);fitted=Some(coefficient);
                        }
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_FIT_TRANSFER tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} fitted={fitted:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.into_iter().take(2).collect::<Vec<_>>(),fitted,gas,balance,fees,paid,w.state.organisms[&ORGANISM_ID].last_return.clone()));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical pre-fit measurements");
            assert_eq!(outcomes[0].2,outcomes[1].2,"same actual coefficient at third offer");
            let (fixed,fit)=(&outcomes[0],&outcomes[1]);
            if tape=="DENSE_TO_SPARSE"&&fit.2==Some(2)&&fit.0==2&&fit.3==0&&fit.7==Some(Value::U32(2))&&fixed.0==3&&fixed.3==0{
                negative.push(grant);
            }
            if tape=="SPARSE_TO_DENSE"&&fit.2==Some(1)&&fit.0==2&&fit.3>0&&fit.1.len()==2&&fit.1[1].1>=fit.1[1].0+127{
                insufficient.push(grant);
            }
            paired.push((tape,grant,fixed.0,fit.0,fixed.3,fit.3,fixed.4,fit.4));
        }
        }
        println!("S29_FIT_TRANSFER_RESULTS observed={observed:?} negative={negative:?} insufficient={insufficient:?} pairs={paired:?}");
        assert!(observed.contains(&1));assert!(observed.contains(&2));
        assert!(!negative.is_empty());assert!(!insufficient.is_empty());
    }

    // Equal feature calculation, different selected feature. No new sensor.
    fn encoded_feature_root(encoded:bool)->Program{
        let mut p=additive_liquidity_root(true);let f=&mut p.functions[0];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        compute.instructions.extend([
            Instruction{id:32,op:Op::Len(11)},Instruction{id:33,op:Op::Add(32,19)},
            Instruction{id:34,op:Op::ConstU32(2)},Instruction{id:35,op:Op::Div(33,34)}
        ]);
        if let Terminator::Branch{true_args,false_args,..}=&mut compute.terminator{
            let feature=if encoded{35}else{19};
            true_args.push(feature);false_args.push(feature);
        }else{panic!("expected compute branch");}
        for id in ["size_model_start","additive_compare","size_gate","size_submit"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            b.params.push(Param{id:98,ty:Type::U32});
            if matches!(id,"size_model_start"|"additive_compare"){
                b.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::Add(94,98);
            }
            match &mut b.terminator{
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    if if_true!="failed"{true_args.push(98);}
                    if if_false!="failed"{false_args.push(98);}
                },
                Terminator::Yield{next_args,..}=>{
                    assert_eq!(next_args[2],19);next_args[2]=98;
                },
                _=>panic!("unexpected feature control")
            }
        }
        p.validate().expect("typed encoded feature root");p
    }

    #[test]
    fn s29_encoded_cost_feature_native(){
        let mut checked=std::collections::BTreeSet::new();let mut paired=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=encoded_feature_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_TO_SPARSE"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![if byte==255{7}else{255};255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut features=Vec::new();let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        let raw_len=tasks[slot].0.held_out_input.len() as u32;
                        let json_len=r.payload.len() as u32;
                        let feature=if estimate{(raw_len+json_len)/2}else{raw_len};
                        if slot>0{
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&93),Some(&Value::U32(features[slot-1])));
                        }
                        assert_eq!(features.len(),slot);features.push(feature);
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                        assert_eq!(c.registers.get(&98),Some(&Value::U32(features[slot])));
                        if slot>0{checked.insert((tape,estimate));}
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_ENCODED_FEATURE tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} features={features:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.first().copied(),gas,balance,fees,paid));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical first interval");
            let (raw,encoded)=(&outcomes[0],&outcomes[1]);
            paired.push((tape,grant,raw.0,encoded.0,raw.2,encoded.2,raw.3,encoded.3,raw.4,encoded.4));
        }
        }
        println!("S29_ENCODED_FEATURE_RESULTS checked={checked:?} pairs={paired:?}");
        assert_eq!(checked.len(),4);
    }


    // Both histories and the learned feature flag are carried in the actual VM.
    fn online_feature_selection_root(select:bool)->Program{
        let mut p=encoded_feature_root(false);let f=&mut p.functions[0];
        let ys=f.blocks.iter().filter_map(|b|match &b.terminator{
            Terminator::Yield{next,..}=>Some(next.clone()),_=>None
        }).collect::<std::collections::BTreeSet<_>>();
        let u=|id|Param{id,ty:Type::U32};
        let history=[95,96,97,89];
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend(history.iter().map(|id|Instruction{id:*id,op:Op::ConstU32(0)}));
            }else{
                let at=if ys.contains(&b.id){b.params.len()-1}else{b.params.len()};
                for (offset,id) in history.iter().enumerate(){b.params.insert(at+offset,u(*id));}
            }
            match &mut b.terminator{
                Terminator::Jump{args,..}=>args.extend(history),
                Terminator::Branch{true_args,false_args,..}=>{true_args.extend(history);false_args.extend(history);},
                Terminator::Yield{next_args,..}=>next_args.extend(history),
                Terminator::RepeatBounded{body_args,done_args,..}|
                Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend(history);done_args.extend(history);},
                Terminator::Return{..}=>{}
            }
        }
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        if let Terminator::Branch{true_args,false_args,..}=&mut compute.terminator{
            true_args.push(35);false_args.push(35);
        }else{panic!("compute branch");}
        for id in ["size_model_start","additive_compare","size_gate","size_submit"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            b.params.push(u(88));
            if matches!(id,"size_model_start"|"additive_compare"){
                // Compute both features with a binary selection mask.
                let mut prefix=vec![
                    Instruction{id:40,op:Op::ConstU32(0)},
                    Instruction{id:41,op:Op::Sub(40,if select{89}else{40})},
                    Instruction{id:42,op:Op::Sub(95,93)},
                    Instruction{id:43,op:Op::And(42,41)},
                    Instruction{id:44,op:Op::Add(93,43)},
                    Instruction{id:45,op:Op::Sub(88,98)},
                    Instruction{id:46,op:Op::And(45,41)},
                    Instruction{id:47,op:Op::Add(98,46)}
                ];
                for i in &mut b.instructions{
                    if i.id==10{i.op=Op::Add(94,47);}
                    if i.id==11{i.op=if id=="size_model_start"{Op::Div(10,44)}else{Op::Sub(10,44)};}
                }
                prefix.append(&mut b.instructions);b.instructions=prefix;
            }
            match &mut b.terminator{
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    if if_true!="failed"{true_args.push(88);}
                    if if_false!="failed"{false_args.push(88);}
                },
                Terminator::Yield{next_args,..}=>{
                    // submitted: count, sensor A, current raw, previous C,
                    // current encoded, previous raw, previous encoded, flag.
                    *next_args=vec![90,91,98,94,88,93,95,89];
                },
                _=>panic!("feature flow")
            }
        }
        let m=f.blocks.iter_mut().find(|b|b.id=="liquidity_measure").unwrap();
        m.instructions.extend([Instruction{id:20,op:Op::ConstU32(1)},Instruction{id:21,op:Op::EqU32(90,20)}]);
        m.terminator=Terminator::Branch{condition:21,if_true:"feature_fit".into(),
            true_args:vec![19,13,93,15,95,96,97,89,94],
            if_false:"chain_header".into(),false_args:vec![19,13,93,15,95,96,97,89]};
        // Training fixtures have increasing N and E, with deltaE >= deltaN.
        let ctx=vec![u(90),u(91),u(93),u(94),u(95),u(96),u(97),u(89),u(87)];
        f.blocks.push(Block{id:"feature_fit".into(),params:ctx,instructions:vec![
            Instruction{id:10,op:Op::Sub(93,96)},Instruction{id:11,op:Op::Sub(95,97)},
            Instruction{id:12,op:Op::Sub(11,10)},Instruction{id:13,op:Op::ConstU32(2)},
            Instruction{id:14,op:Op::Div(12,13)},Instruction{id:15,op:Op::Add(87,10)},
            Instruction{id:16,op:Op::Add(15,14)},Instruction{id:17,op:Op::ConstU32(32)},
            Instruction{id:18,op:Op::Add(16,17)},Instruction{id:19,op:Op::Div(94,18)},
            Instruction{id:20,op:Op::ConstU32(0)},Instruction{id:21,op:Op::EqU32(19,20)},
            Instruction{id:22,op:Op::ConstU32(1)}
        ],terminator:Terminator::Branch{condition:21,
            if_true:"chain_header".into(),true_args:vec![90,91,93,94,95,96,97,20],
            if_false:"chain_header".into(),false_args:vec![90,91,93,94,95,96,97,22]}});
        p.validate().expect("typed online feature selection");p
    }

    #[test]
    fn s29_online_feature_selection_native(){
        let mut checked=std::collections::BTreeSet::new();let mut choices=std::collections::BTreeSet::new();let mut paired=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE"]{
        for grant in [768u64,896,1024,1152,1280,1408,1536,1664,1792]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=online_feature_selection_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                let byte=if tape=="DENSE_TO_SPARSE"{255}else{7};
                tasks[1].0.held_out_input=vec![byte;128];tasks[2].0.held_out_input=vec![if byte==255{7}else{255};255];
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut features:Vec<(u32,u32)>=Vec::new();let mut choice=None;let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        let raw_len=tasks[slot].0.held_out_input.len() as u32;
                        let json_len=r.payload.len() as u32;
                        let feature=(raw_len,(raw_len+json_len)/2);
                        if slot>0{
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&93),Some(&Value::U32(features[slot-1].0)));
                            assert_eq!(c.registers.get(&95),Some(&Value::U32(features[slot-1].1)));
                            if slot==2{
                                assert_eq!(intervals.len(),2);
                                let dn=u64::from(features[1].0-features[0].0);
                                let de=u64::from(features[1].1-features[0].1);
                                let threshold=intervals[0].0+dn+(de-dn)/2+32;
                                let selected=u32::from(intervals[1].0>=threshold);
                                assert_eq!(c.registers.get(&89),Some(&Value::U32(selected)));
                                choice=Some(selected);choices.insert(selected);
                            }
                        }
                        assert_eq!(features.len(),slot);features.push(feature);
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                        assert_eq!(c.registers.get(&98),Some(&Value::U32(features[slot].0)));
                        assert_eq!(c.registers.get(&88),Some(&Value::U32(features[slot].1)));
                        if slot>0{checked.insert((tape,estimate));}
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_ONLINE_FEATURE tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} features={features:?} choice={choice:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert!(expected<=3);
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.into_iter().take(2).collect::<Vec<_>>(),gas,balance,fees,paid,choice));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"identical first two intervals");
            assert_eq!(outcomes[0].6,outcomes[1].6);
            let (raw,encoded)=(&outcomes[0],&outcomes[1]);
            paired.push((tape,grant,raw.0,encoded.0,raw.2,encoded.2,raw.3,encoded.3,raw.4,encoded.4));
        }
        }
        println!("S29_ONLINE_FEATURE_RESULTS checked={checked:?} choices={choices:?} pairs={paired:?}");
        assert_eq!(checked.len(),4);assert_eq!(choices,std::collections::BTreeSet::from([0,1]));
    }

    #[test]
    fn s29_hidden_price_decision_native(){
        let tape="DENSE_TO_SPARSE";
        let grant=1152u64;
        let mut projections=std::collections::BTreeMap::new();
        let mut deltas=Vec::new();
        for third_price in [1u64,400]{
            let mut outcomes=Vec::new();
            for estimate in [false,true]{
                let p=encoded_feature_root(estimate);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                let mut tasks=chain_tasks(1);
                tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                tasks[2].1=third_price;
                let mut w=World::with_transform_sequence(Config{seed:129,epoch_length:16,
                    a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400).unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let paid=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                while w.state.step<16{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut balance=grant;let mut remaining=1400u64;let mut fees=0u64;
                let mut received=0u64;let mut settlements=Vec::new();let mut reads=Vec::new();let mut gas=0;
                let mut prefix=Vec::new();let mut third_paid=false;
                let mut features=Vec::new();let mut sensors=Vec::new();let mut intervals=Vec::new();let mut last_sensor:Option<(u64,u64,u64)>=None;
                for _ in 0..15{
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    balance=balance.checked_sub(fee).unwrap().checked_add(r.a_credited).unwrap();
                    remaining=remaining.checked_sub(r.a_credited).unwrap();
                    received+=r.a_credited;fees+=fee;
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    assert_eq!(remaining,escrow.remaining_a);assert_eq!(balance+remaining,grant+1400-fees);
                    let e=w.audit.last().unwrap();
                    if !third_paid{
                        let mut projected=r.clone();
                        if settlements.len()==2&&r.a_credited>0{projected.a_credited=0;third_paid=true;}
                        prefix.push((e.step,e.action.clone(),projected));
                    }
                    if r.code==Code::Gas{gas+=1;}
                    if matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/resource-status")&&r.code==Code::Ok{
                        assert_eq!(r.gas_charged,2);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        assert_eq!(v["a_available"].as_u64(),Some(balance));
                        assert_eq!(v["capacity"].as_u64(),Some(w.state.nodes[&NodeId::A].storage_capacity));
                        assert_eq!(v["used"].as_u64(),Some(w.state.organisms[&ORGANISM_ID].storage_used));
                        if let Some((old,credit,spent))=last_sensor{
                            let cost=old+(received-credit)-balance;
                            assert_eq!(cost,fees-spent);assert!(cost>0);
                            intervals.push((cost,balance,balance/cost));
                        }
                        last_sensor=Some((balance,received,fees));sensors.push((e.step,balance));
                    }
                    if matches!(&e.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        let slot=settlements.len();
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        reads.push((e.step,slot));
                        let raw_len=tasks[slot].0.held_out_input.len() as u32;
                        let json_len=r.payload.len() as u32;
                        let feature=if estimate{(raw_len+json_len)/2}else{raw_len};
                        if slot>0{
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            assert_eq!(c.registers.get(&93),Some(&Value::U32(features[slot-1])));
                        }
                        assert_eq!(features.len(),slot);features.push(feature);
                    }
                    if r.a_credited>0{
                        let slot=settlements.len();let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,20);
                        assert!(reads.iter().any(|(step,i)|*step<e.step&&*i==slot));
                        assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                        assert_eq!(c.registers.get(&98),Some(&Value::U32(features[slot])));
                        // No feature or price is supplied by the host.
                        settlements.push((e.step,slot,*price));
                        let ledger=&escrow.sequence.as_ref().unwrap().settled;
                        assert_eq!(ledger.len(),slot+1);
                        assert_eq!(ledger[slot],TransformSettlement{outcome_key:key,offer_version:slot as u64,step:e.step,price_a:*price});
                    }
                }
                println!("S29_HIDDEN_PRICE third_price={third_price} tape={tape} grant={grant} estimate={estimate} root={hash} root_B={} install_A={paid} settlements={settlements:?} reads={reads:?} sensors={sensors:?} intervals={intervals:?} features={features:?} credit={received} fees={fees} final_A={balance} payer_A={remaining} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let expected=settlements.len();
                assert_eq!(expected,if estimate{3}else{2});
                assert_eq!(gas,0);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(expected as u32)));
                assert_eq!(third_paid,estimate);
                if third_price==1{projections.insert(estimate,prefix);}else{
                    assert_eq!(projections.get(&estimate),Some(&prefix),"price-blind actual projection before payout");
                }
                assert_eq!(received,tasks.iter().take(expected).map(|(_,p)|*p).sum::<u64>());
                assert!(sensors.len()<=expected+1);
                assert_eq!(intervals.len(),sensors.len().saturating_sub(1));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    assert_eq!(w.state.objects.contains_key(&key),slot<expected);
                    if slot<expected{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                outcomes.push((expected,intervals.first().copied(),gas,balance,fees,paid));
            }
            assert_eq!(outcomes[0].1,outcomes[1].1,"same first observed interval");
            let (raw,encoded)=(&outcomes[0],&outcomes[1]);
            let delta=encoded.3 as i64-raw.3 as i64;
            deltas.push((third_price,delta));
            if third_price==1{assert!(delta<0);}else{assert!(delta>0);}
        }
        println!("S29_HIDDEN_PRICE_RESULTS deltas={deltas:?} exact_projection=true");
    }


    // Selected fixture only: threshold from the previous measured 158 A
    // marginal difference; not a learned or universally valid cost estimate.
    // mode 0=stop, 1=continue, 2=paid quote. All retain the same encoded
    // liquidity policy for the first two offers and any authorized third.
    fn price_decision_root(mode:u32)->Program{
        let mut p=encoded_feature_root(true);let f=&mut p.functions[0];
        let ctx=f.blocks.iter().find(|b|b.id=="size_model_start").unwrap().params.clone();
        let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        let fail=vec![90,91,93,94];
        let i=|id,op|Instruction{id,op};
        let mut slot_ctx=ctx.clone();slot_ctx.push(Param{id:13,ty:Type::Bytes});
        let mut slot_args=args.clone();slot_args.push(13);
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut compute.terminator{
            assert_eq!(if_false,"size_model_start");
            // Arguments are source-block registers; params are destination IDs.
            // ENCODED supplies computed feature r35 to destination r98.
            let mut source_args=args.clone();
            assert_eq!(source_args.pop(),Some(98));source_args.push(35);
            assert_eq!(*false_args,source_args);
            *if_false="price_slot".into();false_args.push(13);
        }else{panic!("expected compute branch");}
        f.blocks.push(Block{id:"price_slot".into(),params:slot_ctx.clone(),instructions:vec![
            i(10,Op::ConstU32(2)),i(11,Op::EqU32(90,10))
        ],terminator:Terminator::Branch{condition:11,
            if_true:"price_choice".into(),true_args:slot_args.clone(),
            if_false:"size_model_start".into(),false_args:args.clone()}});
        if mode<2{
            f.blocks.push(Block{id:"price_choice".into(),params:slot_ctx,instructions:vec![],
                terminator:Terminator::Jump{target:if mode==0{"failed"}else{"size_model_start"}.into(),
                    args:if mode==0{fail}else{args}}});
        }else{
            let mut reply=slot_ctx.clone();reply.push(Param{id:2,ty:Type::Bytes});
            let mut payload_ctx=slot_ctx.clone();payload_ctx.push(Param{id:14,ty:Type::Bytes});
            let mut payload_args=slot_args.clone();payload_args.push(14);
            f.blocks.extend([
                Block{id:"price_choice".into(),params:slot_ctx.clone(),instructions:vec![
                    i(10,literal(b"/sys/transform-price/")),i(11,Op::Concat(10,13)),
                    i(12,literal(b"/2")),i(20,Op::Concat(11,12))
                ],terminator:Terminator::Yield{call:WorldCall::Read,args:vec![20],
                    next:"price_reply".into(),next_args:slot_args.clone()}},
                Block{id:"price_reply".into(),params:reply.clone(),instructions:vec![
                    i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),
                    i(12,literal(b"Ok")),i(20,Op::EqBytes(11,12))
                ],terminator:Terminator::Branch{condition:20,if_true:"price_identity".into(),
                    true_args:{let mut a=slot_args.clone();a.push(2);a},
                    if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_identity".into(),params:reply,instructions:vec![
                    i(10,literal(b"payload")),i(14,Op::JsonFieldBytes(2,10)),
                    i(11,literal(b"task_id")),i(12,Op::JsonFieldString(14,11)),
                    i(20,Op::EqBytes(12,13))
                ],terminator:Terminator::Branch{condition:20,if_true:"price_version".into(),
                    true_args:payload_args.clone(),if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_version".into(),params:payload_ctx.clone(),instructions:vec![
                    i(10,literal(b"offer_version")),i(11,Op::JsonFieldU32(14,10)),
                    i(12,Op::EqU32(11,90))
                ],terminator:Terminator::Branch{condition:12,if_true:"price_threshold".into(),
                    true_args:payload_args,if_false:"failed".into(),false_args:fail.clone()}},
                Block{id:"price_threshold".into(),params:payload_ctx,instructions:vec![
                    i(10,literal(b"price_a")),i(11,Op::JsonFieldU32(14,10)),
                    i(12,Op::ConstU32(159)),i(20,Op::Div(11,12)),
                    i(21,Op::ConstU32(0)),i(22,Op::EqU32(20,21))
                ],terminator:Terminator::Branch{condition:22,if_true:"failed".into(),
                    true_args:fail,if_false:"size_model_start".into(),false_args:args}}
            ]);
        }
        if mode==3{
            // The synchronous, exact-key kernel READ already binds this reply
            // to the requested current task/version. Keep code guard and
            // price parsing, remove only duplicate identity/version checks.
            let b=f.blocks.iter_mut().find(|b|b.id=="price_identity").unwrap();
            b.instructions.truncate(2);
            let mut a=b.params.iter().map(|p|p.id).collect::<Vec<_>>();
            assert_eq!(a.pop(),Some(2));a.push(14);
            b.terminator=Terminator::Jump{target:"price_threshold".into(),args:a};
            f.blocks.retain(|b|b.id!="price_version");
        }
        p.validate().expect("typed price decision root");p
    }

    #[test]
    fn s29_paid_price_decision_native(){
        let mut totals=Vec::new();
        for fee in [8u64,32,96]{
            let mut sums=[0u64;3];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2]{
                    let p=price_decision_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:1152}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=1152u64;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,2552-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert_eq!(mode,2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            assert_ne!(mode,0);
                            if mode==2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled>=2);assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode==0{assert_eq!(settled,2);assert_eq!(quotes,0);}
                    if mode==1{assert_eq!(quotes,0);}
                    if mode==2{assert_eq!(quotes,1);if third_price==1{assert_eq!(third_attempts,0);assert_eq!(settled,2);}}
                    sums[mode as usize]+=balance;
                    println!("S29_PRICE_POLICY fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            totals.push((fee,sums,delta));
        }
        println!("S29_PRICE_POLICY_RESULTS equal_mixture_twice_mean={totals:?}");
    }


    #[test]
    fn s29_bound_quote_elision_native(){
        let mut totals=Vec::new();
        for fee in [8u64,32,96]{
            let mut sums=[0u64;4];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3]{
                    let p=price_decision_root(mode);let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:1152}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=1152u64;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,2552-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            assert_ne!(mode,0);
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled>=2);assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode==0{assert_eq!(settled,2);assert_eq!(quotes,0);}
                    if mode==1{assert_eq!(quotes,0);}
                    if mode>=2{assert_eq!(quotes,1);if third_price==1{assert_eq!(third_attempts,0);assert_eq!(settled,2);}}
                    sums[mode as usize]+=balance;
                    println!("S29_BOUND_QUOTE fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let lean_delta=sums[3] as i64-sums[0].max(sums[1]) as i64;
            totals.push((fee,sums,delta,lean_delta));
        }
        println!("S29_BOUND_QUOTE_RESULTS equal_mixture_twice_mean={totals:?}");
    }


    #[test]
    fn s29_bound_quote_transfer_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;3];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),_=>price_decision_root(3)};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode==2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_QUOTE_TRANSFER tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta));
        }
        }
        }
        println!("S29_QUOTE_TRANSFER_RESULTS equal_mixture_twice_mean={totals:?}");
    }



    // Move the existing encoded liquidity gate before the third-slot quote.
    // This is an ordering ablation, NOT a guarantee that the estimated
    // remaining resources cover the subsequent quote and production.
    fn liquidity_first_quote_root()->Program{
        let mut p=price_decision_root(3);let f=&mut p.functions[0];
        let compute=f.blocks.iter_mut().find(|b|b.id=="compute").unwrap();
        if let Terminator::Branch{if_false,..}=&mut compute.terminator{
            assert_eq!(if_false,"price_slot");*if_false="size_model_start".into();
        }else{panic!("expected compute branch");}
        for id in ["size_model_start","additive_compare","size_gate"]{
            let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
            b.params.push(Param{id:99,ty:Type::Bytes});
            if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
                if id=="size_gate"{
                    assert_eq!(if_false,"size_submit");*if_false="price_slot".into();
                }
                false_args.push(99);
            }else{panic!("expected liquidity branch");}
        }
        let slot=f.blocks.iter_mut().find(|b|b.id=="price_slot").unwrap();
        if let Terminator::Branch{if_false,..}=&mut slot.terminator{
            assert_eq!(if_false,"size_model_start");*if_false="size_submit".into();
        }else{panic!("expected slot branch");}
        let threshold=f.blocks.iter_mut().find(|b|b.id=="price_threshold").unwrap();
        if let Terminator::Branch{if_false,..}=&mut threshold.terminator{
            assert_eq!(if_false,"size_model_start");*if_false="size_submit".into();
        }else{panic!("expected threshold branch");}
        p.validate().expect("typed liquidity-first quote");p
    }

    #[test]
    fn s29_liquidity_first_quote_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;4];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),2=>price_decision_root(3),_=>liquidity_first_quote_root()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key=="/sys/transform-price/c/2"));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode>=2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_LIQUIDITY_FIRST tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let reordered=sums[3] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta,reordered));
        }
        }
        }
        println!("S29_LIQUIDITY_FIRST_RESULTS equal_mixture_twice_mean={totals:?}");
    }



    fn compact_liquidity_quote_root()->Program{
        let mut p=liquidity_first_quote_root();let f=&mut p.functions[0];
        let choice=f.blocks.iter_mut().find(|b|b.id=="price_choice").unwrap();
        choice.instructions[0].op=literal(b"/sys/transform-price-u16/");
        let threshold=f.blocks.iter_mut().find(|b|b.id=="price_threshold").unwrap();
        // Fixed LE u16, price>=159 iff high byte>0 or low byte>=159.
        // Reuses the paid exact-key synchronous READ and Ok guard.
        let i=|id,op|Instruction{id,op};
        threshold.instructions=vec![
            i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),
            i(12,Op::ByteAt(14,10)),i(20,Op::ByteAt(14,11)),
            i(21,Op::ConstU32(159)),i(23,Op::Div(12,21)),
            i(24,Op::Add(20,23)),i(22,Op::EqU32(24,10))
        ];
        p.validate().expect("typed compact liquidity quote");p
    }

    #[test]
    fn s29_compact_quote_transfer_native(){
        let mut totals=Vec::new();
        for tape in ["DENSE_TO_SPARSE","SPARSE_TO_DENSE","MIXED_MID"]{
        for grant in [1024u64,1152,1408]{
        for fee in [8u64,32]{
            let mut sums=[0u64;5];
            for third_price in [1u64,400]{
                for mode in [0u32,1,2,3,4]{
                    let p=match mode{0=>encoded_feature_root(false),1=>encoded_feature_root(true),2=>price_decision_root(3),3=>liquidity_first_quote_root(),_=>compact_liquidity_quote_root()};let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
                    let mut tasks=chain_tasks(1);
                    match tape{
                        "DENSE_TO_SPARSE"=>{tasks[1].0.held_out_input=vec![255;128];tasks[2].0.held_out_input=vec![7;255];},
                        "SPARSE_TO_DENSE"=>{tasks[1].0.held_out_input=vec![7;128];tasks[2].0.held_out_input=vec![255;255];},
                        _=>{tasks[1].0.held_out_input=vec![11;96];tasks[2].0.held_out_input=(0..192).map(|n|(n%2)*248+7).map(|n|n as u8).collect();}
                    }
                    tasks[2].1=third_price;
                    let mut w=World::with_priced_transform_sequence(Config{seed:129,epoch_length:16,
                        a_gas_per_epoch:12000,..Config::default()},tasks.clone(),1400,fee).unwrap();
                    for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    }
                    let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                    w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                        kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:grant}});
                    while w.state.step<16{w.tick(None);}
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut balance=grant;let mut payer=1400u64;let mut fees=0;let mut credit=0;
                    let mut settled=0usize;let mut quotes=0;let mut quote_ok=false;let mut gas=0;
                    let mut quote_fees=0;let mut third_attempts=0;
                    for _ in 0..15{
                        let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                        let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                        let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                        assert_eq!(r,rr);
                        let cost=r.gas_charged+r.vm_gas_charged;
                        balance=balance.checked_sub(cost).unwrap().checked_add(r.a_credited).unwrap();
                        payer=payer.checked_sub(r.a_credited).unwrap();fees+=cost;credit+=r.a_credited;
                        assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                        let escrow=w.state.transform_escrow.as_ref().unwrap();
                        assert_eq!(payer,escrow.remaining_a);assert_eq!(balance+payer,grant+1400-fees);
                        let e=w.audit.last().unwrap();
                        if r.code==Code::Gas{gas+=1;}
                        if matches!(&e.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-price/")||key.starts_with("/sys/transform-price-u16/")){
                            assert!(mode>=2);assert_eq!(settled,2);quotes+=1;
                            let expected_key=if mode==4{"/sys/transform-price-u16/c/2"}else{"/sys/transform-price/c/2"};
                            assert!(matches!(&e.action,Some(Action::Read{key,..}) if key==expected_key));
                            assert_eq!(r.a_credited,0);quote_fees+=r.gas_charged;
                            if r.code==Code::Ok{
                                quote_ok=true;assert_eq!(r.gas_charged,fee);
                                if mode==4{assert_eq!(r.payload,(third_price as u16).to_le_bytes().to_vec());}
                                else{assert_eq!(serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap(),
                                    serde_json::json!({"task_id":"c","offer_version":2,"price_a":third_price}));}
                            }
                        }
                        if matches!(&e.action,Some(Action::Write{key,..}) if key=="/self/outcomes/s29-offer-63"){
                            third_attempts+=1;
                            if mode>=2{assert!(quote_ok);assert_eq!(third_price,400);}
                        }
                        if r.a_credited>0{
                            let (task,price)=&tasks[settled];
                            let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                            assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                            assert!(matches!(&e.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                            let receipt=&w.state.objects[&key];
                            assert_eq!(receipt.owner,ORGANISM_ID);assert_eq!(receipt.version,0);
                            assert_eq!(receipt.bytes.len(),280);assert_eq!(receipt.bytes[0],task.held_out_input.len() as u8);
                            assert_eq!(&receipt.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                            assert!(receipt.bytes[33..].iter().all(|b|*b==0x55));
                            assert_eq!(escrow.sequence.as_ref().unwrap().settled[settled],
                                TransformSettlement{outcome_key:key,offer_version:settled as u64,step:e.step,price_a:*price});
                            settled+=1;
                        }
                    }
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    assert_eq!(credit,tasks.iter().take(settled).map(|(_,p)|*p).sum::<u64>());
                    assert!(settled<=3);
                    assert!(quotes<=1);assert!(third_attempts<=1);
                    if mode<2{assert_eq!(quotes,0);}
                    if mode>=2 && third_price==1{assert_eq!(third_attempts,0);assert!(settled<=2);}
                    sums[mode as usize]+=balance;
                    println!("S29_COMPACT_QUOTE tape={tape} grant={grant} fee={fee} third_price={third_price} mode={mode} root={hash} root_B={} install_A={install} settled={settled} quotes={quotes} quote_ok={quote_ok} quote_fees={quote_fees} third_attempts={third_attempts} credit={credit} fees={fees} final_A={balance} payer_A={payer} gas={gas} return={:?} replay=true",raw.len(),w.state.organisms[&ORGANISM_ID].last_return);
                }
            }
            let delta=sums[2] as i64-sums[0].max(sums[1]) as i64;
            let reordered=sums[3] as i64-sums[0].max(sums[1]) as i64;
            let compact=sums[4] as i64-sums[0].max(sums[1]) as i64;
            totals.push((tape,grant,fee,sums,delta,reordered,compact));
        }
        }
        }
        println!("S29_COMPACT_QUOTE_RESULTS equal_mixture_twice_mean={totals:?}");
    }

}
