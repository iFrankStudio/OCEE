//! Finite development buyer for version-bound structured lookup.
//! No reward for building, retaining, or using any particular representation.
use super::*;
const SOURCE:&str="/public/E001/compose";
const OFFER:&str="/public/E001/transform";
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TableSource{pub version:u64,pub bytes:Vec<u8>}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TableDemand{pub nonce:[u8;16],pub tag:u8,pub version:u64,pub price:u64}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
struct TableReceipt{key:String,version:u64,step:u64,price:u64}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TableEscrow{
    pub initial_a:u64,pub remaining_a:u64,
    /// Opt-in conserved earned balance, no fresh A after startup epoch.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub earned_a:Option<u64>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) idle_rent:Option<IdleRent>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) compact_awaiting:Option<bool>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) reentrant_return:Option<bool>,
    /// Private buyer arrival schedule, never exposed as a VM observation.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) release_steps:Option<Vec<u64>>,
    /// Opt-in two currently due, same-source-version offers. Legacy
    /// FIFO state/serialization remains unchanged when absent.
    #[serde(default,skip_serializing_if="Option::is_none")]
    ready_choice:Option<bool>,
    /// Opt-in paid commitment of the current FIFO receipt, never its bytes.
    #[serde(default,skip_serializing_if="Option::is_none")]
    commitment_fee:Option<u64>,
    /// Opt-in: only the first ordinary CAS correction of an unpaid FIFO receipt may settle.
    #[serde(default,skip_serializing_if="Option::is_none")]
    repair_once:Option<bool>,
    sources:Vec<TableSource>,demands:Vec<TableDemand>,receipts:Vec<TableReceipt>,
}
// A narrow diagnostic tariff on externally unscheduled ticks only.
// Integer remainder carries across ticks and epochs, never rounds up per tick.
#[derive(Clone,Copy,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub(crate) struct IdleRent{
    pub rate:u64,pub remainder:u64,pub paid_a:u64,
}
pub(super) const RENT_DENOMINATOR:u64=1024*128;
fn key(d:&TableDemand)->String{
    format!("/self/artifact-result/{}",d.nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""))
}
fn offer(d:&TableDemand)->Vec<u8>{let mut v=d.nonce.to_vec();v.push(d.tag);v}
fn expected(d:&TableDemand,source:&[u8])->Option<Vec<u8>>{
    let mut matches=source.chunks_exact(32).filter(|r|r[0]==d.tag&&r[1]==0&&r[2]==29);
    let r=matches.next()?;if matches.next().is_some(){return None;}
    let mut v=d.nonce.to_vec();v.extend_from_slice(&r[3..]);Some(v)
}
fn valid_source(s:&TableSource)->bool{
    let n=s.bytes.len()/32;
    if !matches!(n,16|64)||s.bytes.len()!=n*32{return false;}
    let mut seen=BTreeSet::new();
    s.bytes.chunks_exact(32).all(|r|r[1]==0&&r[2]==29&&(r[0] as usize)<n&&seen.insert(r[0]))
}
// Only the earliest unresolved version can be served. Bound the menu
// to two due unsettled offers, in original order. No price-dependent
// sorting, future release, or later-generation bypass by the host.
fn ready_indices(e:&TableEscrow,step:u64)->Vec<usize>{
    if step>=512{return vec![];}
    let Some(times)=&e.release_steps else{return vec![];};
    let unpaid=|d:&TableDemand|!e.receipts.iter().any(|r|r.key==key(d));
    let Some(first)=e.demands.iter().position(unpaid) else{return vec![];};
    let version=e.demands[first].version;
    e.demands.iter().enumerate().skip(first)
        .take_while(|(_,d)|d.version==version)
        .filter(|(i,d)|unpaid(d)&&times.get(*i).is_some_and(|&due|step>=due))
        .take(2).map(|(i,_)|i).collect()
}
impl World{
    /// Explicit buyer precommitment; one epoch only, no new grants or
    /// earned-balance persistence guaranteed across epochs by this contract.
    pub fn with_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64)->Result<Self,Code>{
        if config.epoch_length!=128 || !(1..=24).contains(&demands.len()) ||
            !(1..=6).contains(&sources.len()) || endowment>8192 ||
            !sources.iter().all(valid_source) ||
            !sources.windows(2).all(|s|s[0].version<s[1].version) ||
            !demands.windows(2).all(|d|d[0].version<=d[1].version){return Err(Code::BadRequest);}
        let mut nonces=BTreeSet::new();let mut total=0u64;let mut used=BTreeSet::new();
        for d in &demands{
            let Some(s)=sources.iter().find(|s|s.version==d.version) else{return Err(Code::BadRequest);};
            if !nonces.insert(d.nonce)||d.price==0||expected(d,&s.bytes).is_none(){return Err(Code::BadRequest);}
            used.insert(d.version);total=total.checked_add(d.price).ok_or(Code::BadRequest)?;
        }
        if total>endowment||used.len()!=sources.len(){return Err(Code::BadRequest);}
        let mut w=Self::new(config);
        w.state.table_escrow=Some(TableEscrow{initial_a:endowment,remaining_a:endowment,earned_a:None,idle_rent:None,compact_awaiting:None,reentrant_return:None,release_steps:None,ready_choice:None,commitment_fee:None,repair_once:None,sources,demands,receipts:vec![]});
        w.publish_table_demand(0);Ok(w)
    }
    /// Development-only bounded four-epoch contract. Startup quota expires;
    /// only unspent settlement proceeds survive. No new A grant after epoch0.
    pub fn with_carrying_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64)->Result<Self,Code>{
        let mut w=Self::with_table_escrow(config,sources,demands,endowment)?;
        w.state.table_escrow.as_mut().unwrap().earned_a=Some(0);Ok(w)
    }
    /// Trusted finite FIFO buyer opt-in; no new funding or settlement rule.
    pub fn with_committed_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        if !(1..=128).contains(&fee){return Err(Code::BadRequest);}
        let mut w=Self::with_carrying_table_escrow(config,sources,demands,endowment)?;
        w.state.table_escrow.as_mut().unwrap().commitment_fee=Some(fee);Ok(w)
    }

    /// Development-only committed FIFO buyer: first CAS correction of an
    /// unpaid result may settle if all original verification gates hold.
    /// The write itself uses the ordinary ownership/version/space/gas rules.
    pub fn with_repairable_committed_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,
        endowment:u64,fee:u64)->Result<Self,Code>{
        let mut w=Self::with_committed_table_escrow(config,sources,demands,endowment,fee)?;
        w.state.table_escrow.as_mut().unwrap().repair_once=Some(true);Ok(w)
    }

    /// Paid current commitment: nonce16 | source version u64 LE |
    /// offer index u64 LE | SHA256(receipt)32. No result bytes, future
    /// commitment, alternate-candidate query or payment on this path.
    pub(super) fn read_table_commitment(&mut self,actor:u64)->ActionResult{
        let Some(fee)=self.state.table_escrow.as_ref().and_then(|e|e.commitment_fee)
            else{return ActionResult::fail(Code::NotFound);};
        if actor!=ORGANISM_ID{return ActionResult::fail(Code::Denied);}
        if !(1..=128).contains(&fee){return ActionResult::fail(Code::BadRequest);}
        if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
        let payload=(||{
            let e=self.state.table_escrow.as_ref()?;
            if e.earned_a.is_none()||e.ready_choice.is_some()||e.release_steps.is_some()||
                self.state.step>=self.state.config.epoch_length.checked_mul(4)?{return None;}
            let index=e.receipts.len();let d=e.demands.get(index)?;
            let o=self.state.objects.get(OFFER)?;let s=self.state.objects.get(SOURCE)?;
            let bound=e.sources.iter().find(|s|s.version==d.version)?;
            let spent=e.receipts.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price))?;
            if e.initial_a.checked_sub(spent)!=Some(e.remaining_a)||d.price==0||d.price>e.remaining_a||
                e.receipts.iter().any(|r|r.key==key(d))||o.owner!=0||o.version!=index as u64||
                o.bytes!=offer(d)||s.owner!=0||s.version!=d.version||s.bytes!=bound.bytes{return None;}
            let mut bytes=d.nonce.to_vec();bytes.extend(d.version.to_le_bytes());
            bytes.extend((index as u64).to_le_bytes());bytes.extend(Sha256::digest(expected(d,&bound.bytes)?));
            Some(bytes)
        })();
        match payload{
            Some(bytes)=>ActionResult::ok(bytes,fee,0),
            None=>ActionResult{gas_charged:fee,..ActionResult::fail(Code::NotFound)}
        }
    }

    /// Opt-in externally scheduled idle residency diagnostic. The rate is
    /// A per KiB per 128 idle ticks; active execution and objects excluded.
    pub fn with_rented_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64,rate:u64)->Result<Self,Code>{
        if !matches!(rate,64|128){return Err(Code::BadRequest);}
        let mut w=Self::with_carrying_table_escrow(config,sources,demands,endowment)?;
        w.state.table_escrow.as_mut().unwrap().idle_rent=Some(IdleRent{rate,remainder:0,paid_a:0});Ok(w)
    }
    /// Same tariff and root semantics, prune dead old registers at completed yields.
    pub fn with_compacted_rented_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64,rate:u64)->Result<Self,Code>{
        let mut w=Self::with_rented_table_escrow(config,sources,demands,endowment,rate)?;
        w.state.table_escrow.as_mut().unwrap().compact_awaiting=Some(true);Ok(w)
    }
    /// Opt-in invocation lifecycle: successful Return releases only the
    /// frame, retaining its output; a later autonomous tick starts anew.
    pub fn with_reentrant_rented_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64,rate:u64)->Result<Self,Code>{
        let mut w=Self::with_compacted_rented_table_escrow(config,sources,demands,endowment,rate)?;
        w.state.table_escrow.as_mut().unwrap().reentrant_return=Some(true);Ok(w)
    }
    /// Finite exogenous demand arrivals, ordered backlog and no future quote.
    /// A previous unsettled offer remains available until paid or expiry.
    pub fn with_timed_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,endowment:u64,rate:u64,release_steps:Vec<u64>)->Result<Self,Code>{
        if release_steps.len()!=demands.len() || release_steps.iter().any(|&s|s>=512)
            || !release_steps.windows(2).all(|w|w[0]<=w[1]){return Err(Code::BadRequest);}
        let mut w=Self::with_reentrant_rented_table_escrow(config,sources,demands,endowment,rate)?;
        w.state.table_escrow.as_mut().unwrap().release_steps=Some(release_steps);
        // The legacy constructor published the first item. Hide it before
        // the initial snapshot; actual first release is in the tick pipeline.
        w.state.objects.remove(OFFER);w.state.objects.remove(SOURCE);
        w.state.version_ref_index=None;Ok(w)
    }
    /// Development-only choice contract. Same finite timed buyer and
    /// rent, no new resource grant or reward. Choice is expressed by an
    /// ordinary validated output write, not a free host selection.
    pub fn with_choice_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,
        endowment:u64,release_steps:Vec<u64>)->Result<Self,Code>{
        let mut w=Self::with_local_wait_table_escrow(config,sources,demands,endowment,release_steps)?;
        w.state.table_escrow.as_mut().unwrap().ready_choice=Some(true);Ok(w)
    }
    /// Paid current menu, not a reservation: [version u64 LE, count u8,
    /// (nonce[16],tag u8,price u16 LE)*count]. Fee 2A even on empty/stale
    /// read, no information on unreleased offers.
    pub(super) fn read_table_ready_menu(&mut self,actor:u64)->ActionResult{
        if self.state.table_escrow.as_ref().and_then(|e|e.ready_choice)!=Some(true){
            return ActionResult::fail(Code::NotFound);
        }
        if actor!=ORGANISM_ID{return ActionResult::fail(Code::Denied);}
        if let Err(code)=self.spend_a_gas(2){return ActionResult::fail(code);}
        let payload=(||{
            let e=self.state.table_escrow.as_ref()?;
            let indices=ready_indices(e,self.state.step);
            let first=*indices.first()?;
            let d=e.demands.get(first)?;
            let o=self.state.objects.get(OFFER)?;
            let s=self.state.objects.get(SOURCE)?;
            let bound=e.sources.iter().find(|x|x.version==d.version)?;
            if o.owner!=0||o.version!=first as u64||o.bytes!=offer(d)||
                s.owner!=0||s.version!=d.version||s.bytes!=bound.bytes{return None;}
            let spent=e.receipts.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price))?;
            if e.initial_a.checked_sub(spent)!=Some(e.remaining_a){return None;}
            let mut bytes=d.version.to_le_bytes().to_vec();
            bytes.push(indices.len() as u8);
            for j in indices{
                let d=e.demands.get(j)?;
                if d.price==0||d.price>e.remaining_a{return None;}
                bytes.extend_from_slice(&offer(d));
                bytes.extend_from_slice(&u16::try_from(d.price).ok()?.to_le_bytes());
            }
            Some(bytes)
        })();
        match payload{
            Some(bytes)=>ActionResult::ok(bytes,2,0),
            None=>ActionResult{gas_charged:2,..ActionResult::fail(Code::NotFound)}
        }
    }
    pub(super) fn publish_due_table_demand(&mut self,step:u64){
        let Some(e)=self.state.table_escrow.as_ref() else{return;};
        let Some(times)=&e.release_steps else{return;};
        if e.ready_choice==Some(true){
            let next=ready_indices(e,step).first().copied();
            if let Some(index)=next{
                if !self.state.objects.get(OFFER).is_some_and(|o|o.owner==0&&o.version==index as u64){
                    self.publish_table_demand(index);
                }
            }else if self.state.objects.remove(OFFER).is_some(){self.state.version_ref_index=None;}
            return;
        }
        let index=e.receipts.len();
        if step>=512||index>=e.demands.len(){
            if self.state.objects.remove(OFFER).is_some(){self.state.version_ref_index=None;}
            return;
        }
        if times.get(index).is_some_and(|&due|step>=due)&&!self.state.objects.contains_key(OFFER){
            self.publish_table_demand(index);
        }
    }
    pub(super) fn charge_table_idle_residency(&mut self)->ActionResult{
        let Some(rent)=self.state.table_escrow.as_ref().and_then(|e|e.idle_rent) else{return ActionResult::fail(Code::BadRequest);};
        if !matches!(rent.rate,64|128)||rent.remainder>=RENT_DENOMINATOR{return ActionResult::fail(Code::BadRequest);}
        let payload=super::local_wait::logical_payload(&self.state.organisms[&ORGANISM_ID]);
        let Some(units)=payload.checked_mul(rent.rate).and_then(|v|v.checked_add(rent.remainder)) else{return ActionResult::fail(Code::Quota);};
        let fee=units/RENT_DENOMINATOR;
        let Some(paid)=rent.paid_a.checked_add(fee) else{return ActionResult::fail(Code::Quota);};
        if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
        self.state.table_escrow.as_mut().unwrap().idle_rent=Some(IdleRent{rate:rent.rate,remainder:units%RENT_DENOMINATOR,paid_a:paid});
        ActionResult::ok(vec![],fee,0)
    }
    fn publish_table_demand(&mut self,index:usize){
        let e=self.state.table_escrow.as_ref().unwrap();let d=&e.demands[index];
        let s=e.sources.iter().find(|s|s.version==d.version).unwrap();
        self.state.objects.insert(SOURCE.into(),Object{owner:0,version:s.version,bytes:s.bytes.clone()});
        self.state.objects.insert(OFFER.into(),Object{owner:0,version:index as u64,bytes:offer(d)});
        self.state.version_ref_index=None;
    }
    pub(super) fn settle_table_write(&mut self,actor:u64,k:&str,step:u64,previous_version:Option<u64>)->u64{
        if actor!=ORGANISM_ID{return 0;}
        let Some(e)=self.state.table_escrow.as_ref() else{return 0;};
        let output_version=match previous_version{
            None=>0,
            Some(0) if e.repair_once==Some(true)&&e.commitment_fee.is_some()&&
                e.earned_a.is_some()&&e.ready_choice.is_none()&&e.release_steps.is_none()=>1,
            _=>return 0,
        };
        let horizon=if e.earned_a.is_some(){4}else{1};
        if step>=self.state.config.epoch_length*horizon{return 0;}
        let (index,head)=if e.ready_choice==Some(true){
            let indices=ready_indices(e,step);
            let Some(head)=indices.first().copied() else{return 0;};
            let Some(index)=indices.into_iter().find(|&j|key(&e.demands[j])==k) else{return 0;};
            (index,head)
        }else{(e.receipts.len(),e.receipts.len())};
        let Some(d)=e.demands.get(index) else{return 0;};
        let Some(head_demand)=e.demands.get(head) else{return 0;};
        if e.release_steps.as_ref().is_some_and(|times|!times.get(index).is_some_and(|&due|step>=due)){return 0;}
        if d.price==0||k!=key(d)||e.receipts.iter().any(|r|r.key==k){return 0;}
        let Some(spent)=e.receipts.iter().try_fold(0u64,|sum,r|sum.checked_add(r.price)) else{return 0;};
        if e.initial_a.checked_sub(spent)!=Some(e.remaining_a){return 0;}
        let Some(remaining)=e.remaining_a.checked_sub(d.price) else{return 0;};
        let Some(o)=self.state.objects.get(OFFER) else{return 0;};
        let Some(source)=self.state.objects.get(SOURCE) else{return 0;};
        let Some(bound)=e.sources.iter().find(|s|s.version==d.version) else{return 0;};
        let Some(out)=self.state.objects.get(k) else{return 0;};
        if o.owner!=0||o.version!=head as u64||o.bytes!=offer(head_demand)||
            source.owner!=0||source.version!=d.version||source.bytes!=bound.bytes||
            out.owner!=actor||out.version!=output_version||expected(d,&source.bytes).as_ref()!=Some(&out.bytes){return 0;}
        let price=d.price;let version=d.version;
        let Some(balance)=self.state.nodes[&NodeId::A].gas_available.checked_add(price) else{return 0;};
        let earned=if let Some(old)=e.earned_a{
            if old>spent||old>self.state.nodes[&NodeId::A].gas_available{return 0;}
            let Some(new)=old.checked_add(price) else{return 0;};
            if new>e.initial_a-remaining{return 0;}Some(new)
        }else{None};
        self.state.nodes.get_mut(&NodeId::A).unwrap().gas_available=balance;
        let e=self.state.table_escrow.as_mut().unwrap();e.remaining_a=remaining;e.earned_a=earned;
        e.receipts.push(TableReceipt{key:k.into(),version,step,price});
        if e.release_steps.is_some(){
            self.state.objects.remove(OFFER);self.state.version_ref_index=None;
            // Next demand, even already due, appears only next tick.
        }else if index+1<e.demands.len(){self.publish_table_demand(index+1);}
        price
    }
}
#[cfg(test)]
mod tests;
