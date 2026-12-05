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
mod tests{
    use super::*;
    fn source(version:u64,delta:u8)->TableSource{
        let bytes=(0..16u8).rev().flat_map(|tag|{
            let mut v=vec![tag,0,29];v.extend((0..29u8).map(|x|x.wrapping_add(tag).wrapping_add(delta)));v
        }).collect();TableSource{version,bytes}
    }
    fn world(gas:u64)->World{
        let cfg=Config{epoch_length:128,a_gas_per_epoch:gas,..Config::default()};
        World::with_table_escrow(cfg,vec![source(7,0),source(8,13)],
            vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
                 TableDemand{nonce:[2;16],tag:3,version:8,price:100}],201).unwrap()
    }
    fn write(k:String,bytes:Vec<u8>,expected_version:Option<u64>)->Action{
        Action::Write{actor:ORGANISM_ID,key:k,bytes,expected_version}
    }


    #[test]
    fn s29_table_commitment_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:3,version:8,price:100}];
        let read=||Action::Read{actor:ORGANISM_ID,key:"/sys/table-commitment".into()};
        let mut legacy=World::with_carrying_table_escrow(cfg.clone(),sources.clone(),demands.clone(),200).unwrap();
        legacy.tick(None);let absent=legacy.tick(Some(read()));
        assert_eq!(absent.code,Code::NotFound);assert_eq!(absent.gas_charged,0);
        assert!(World::with_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),200,0).is_err());
        let mut w=World::with_committed_table_escrow(cfg,sources.clone(),demands.clone(),200,8).unwrap();
        w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut fees=0;let mut credit=0;
        for (index,d) in demands.iter().enumerate(){
            let before=w.state.nodes[&NodeId::A].gas_available;
            let r=w.tick(Some(read()));assert_eq!(r,replay.tick(Some(read())));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,8);assert_eq!(r.a_credited,0);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,before-8);
            let receipt=expected(d,&sources[index].bytes).unwrap();
            assert_eq!(r.payload.len(),64);assert_eq!(&r.payload[..16],&d.nonce);
            assert_eq!(&r.payload[16..24],&d.version.to_le_bytes());
            assert_eq!(&r.payload[24..32],&(index as u64).to_le_bytes());
            assert_eq!(&r.payload[32..],Sha256::digest(&receipt).as_slice());
            let mut wrong=receipt.clone();wrong[16]^=1;
            assert_ne!(&r.payload[32..],Sha256::digest(&wrong).as_slice());
            let again=w.tick(Some(read()));assert_eq!(again,replay.tick(Some(read())));
            assert_eq!(again,r);fees+=r.gas_charged+again.gas_charged;
            let action=write(key(d),receipt,None);
            let paid=w.tick(Some(action.clone()));assert_eq!(paid,replay.tick(Some(action)));
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.a_credited,100);
            fees+=paid.gas_charged;credit+=paid.a_credited;
            println!("S29_TABLE_COMMITMENT index={index} version={} fee_A={} receipt_credit_A={} digest={} replay=true",
                d.version,r.gas_charged,paid.a_credited,r.payload[32..].iter().map(|b|format!("{b:02x}")).collect::<String>());
        }
        let ended=w.tick(Some(read()));assert_eq!(ended,replay.tick(Some(read())));
        assert_eq!(ended.code,Code::NotFound);assert_eq!(ended.gas_charged,8);assert_eq!(ended.a_credited,0);
        fees+=ended.gas_charged;
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);assert_eq!(credit,200);
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000+credit-fees);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    }

    #[test]
    fn s29_table_repair_once_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:12000,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:8,price:200},
            TableDemand{nonce:[3;16],tag:5,version:8,price:300}];
        let good=|j:usize|expected(&demands[j],&sources[usize::from(j>0)].bytes).unwrap();
        let bad=|j:usize|{let mut v=good(j);v[16]^=1;v};
        for &repair in &[false,true]{
            let mut w=if repair{World::with_repairable_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8)}
                else{World::with_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8)}.unwrap();
            w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut income=0u64;
            let mut run=|w:&mut World,replay:&mut World,a:Action,code:Code,credit:u64|{
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                assert_eq!(r.code,code);assert_eq!(r.a_credited,credit);
                fees+=r.gas_charged+r.vm_gas_charged;income+=r.a_credited;
            };
            run(&mut w,&mut replay,write(key(&demands[0]),bad(0),None),Code::Ok,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),None),Code::Conflict,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(0)),Code::Ok,if repair{100}else{0});
            assert_eq!(w.state.objects[&key(&demands[0])].version,1);
            assert_eq!(w.state.objects[&key(&demands[0])].bytes,good(0));
            // Stale CAS fails. A subsequent legal overwrite cannot earn twice.
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(0)),Code::Conflict,0);
            run(&mut w,&mut replay,write(key(&demands[0]),good(0),Some(1)),Code::Ok,0);
            if repair{
                run(&mut w,&mut replay,write(key(&demands[1]),good(1),None),Code::Ok,200);
                // Wrong first correction consumes the single settlement opportunity.
                run(&mut w,&mut replay,write(key(&demands[2]),bad(2),None),Code::Ok,0);
                run(&mut w,&mut replay,write(key(&demands[2]),bad(2),Some(0)),Code::Ok,0);
                run(&mut w,&mut replay,write(key(&demands[2]),good(2),Some(1)),Code::Ok,0);
                assert_eq!(w.state.objects[&key(&demands[2])].version,2);
            }
            assert_eq!(income,if repair{300}else{0});
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,600-income);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(income));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000+income-fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_TABLE_REPAIR_ONCE repair={repair} income_A={income} fees_A={fees} first_corrected=true replay=true");
        }
        // Expiry: a v0 error before the deadline, correct v1 after it,
        // and an otherwise-valid current task must still earn nothing.
        let mut w=World::with_repairable_committed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),600,8).unwrap();
        w.tick(None);
        assert_eq!(w.tick(Some(write(key(&demands[0]),good(0),None))).a_credited,100);
        assert_eq!(w.tick(Some(write(key(&demands[1]),bad(1),None))).a_credited,0);
        while w.state.step<512{w.tick(None);}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let a=write(key(&demands[1]),good(1),Some(0));
        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,500);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_TABLE_REPAIR_ONCE expired_credit_A=0 replay=true");
    }

    #[test]
    fn s29_table_ready_choice_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:150,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![
            TableDemand{nonce:[1;16],tag:3,version:7,price:80},
            TableDemand{nonce:[2;16],tag:4,version:7,price:240},
            TableDemand{nonce:[3;16],tag:5,version:7,price:160},
            TableDemand{nonce:[4;16],tag:6,version:8,price:240},
            TableDemand{nonce:[5;16],tag:7,version:8,price:80}];
        let make=|gas|World::with_choice_table_escrow(
            Config{a_gas_per_epoch:gas,..cfg.clone()},sources.clone(),demands.clone(),800,vec![4,4,4,4,500]).unwrap();
        let menu=||Action::Read{actor:ORGANISM_ID,key:"/sys/table-ready-menu".into()};
        let result=|j:usize|write(key(&demands[j]),expected(&demands[j],&sources[usize::from(j>=3)].bytes).unwrap(),None);
        let payload=|indices:&[usize]|{
            let mut b=demands[indices[0]].version.to_le_bytes().to_vec();b.push(indices.len() as u8);
            for &j in indices{b.extend_from_slice(&offer(&demands[j]));b.extend_from_slice(&(demands[j].price as u16).to_le_bytes());}
            b
        };
        let mut w=make(150);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let mut quota=150u64;let mut earned=0u64;let mut expired=0u64;let mut credit=0u64;let mut fees=0u64;
        for step in 0..=512{
            assert_eq!(w.state.step,step);
            let action=match step{
                1|4|6|8|10|12|127|128|499|500|512=>Some(menu()),
                5=>Some(result(1)),7=>Some(result(2)),9=>Some(result(0)),11=>Some(result(3)),
                _=>None
            };
            let r=w.tick(action.clone());assert_eq!(r,replay.tick(action));
            if step==128{expired=quota;quota=0;}
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(e.remaining_a,800-credit);assert_eq!(e.earned_a,Some(earned));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
            assert_eq!(150+credit,fees+expired+quota+earned);
            match step{
                1|12|127|128|499|512=>{assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,2);},
                4|6|8|10|500=>{
                    let ix:&[usize]=match step{4=>&[0,1],6=>&[0,2],8=>&[0],10=>&[3],_=>&[4]};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,payload(ix));assert_eq!(r.gas_charged,2);
                    assert_eq!(w.state.objects[OFFER].version,ix[0] as u64);
                },
                5|7|9|11=>{
                    let j=match step{5=>1,7=>2,9=>0,_=>3};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,demands[j].price);
                    assert!(!w.state.objects.contains_key(OFFER));
                },
                _=>assert_eq!(r.a_credited,0)
            }
        }
        assert_eq!(credit,720);assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,80);
        let late=w.tick(Some(result(4)));assert_eq!(late,replay.tick(Some(result(4))));assert_eq!(late.a_credited,0);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // No payment for a third candidate outside the bounded menu, a
        // later version, a premature release, or an already settled nonce.
        for j in [2usize,3,4]{
            let mut w=make(150);while w.state.step<4{w.tick(None);}
            let r=w.tick(Some(result(j)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,800);
        }
        let mut dup=make(150);while dup.state.step<4{dup.tick(None);}
        assert_eq!(dup.tick(Some(result(1))).a_credited,240);
        let r=dup.tick(Some(result(1)));assert_eq!(r.code,Code::Conflict);assert_eq!(r.a_credited,0);
        let mut poor=make(1);while poor.state.step<4{poor.tick(None);}
        let before=poor.state.nodes[&NodeId::A].gas_available;
        let r=poor.tick(Some(menu()));assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
        assert_eq!(poor.state.nodes[&NodeId::A].gas_available,before);
        let mut legacy=World::with_local_wait_table_escrow(cfg,sources,demands,800,vec![4,4,4,4,500]).unwrap();
        while legacy.state.step<4{legacy.tick(None);}
        let r=legacy.tick(Some(menu()));assert_eq!(r.code,Code::NotFound);assert_eq!(r.gas_charged,0);
        println!("B30a table ready choice: credit={credit} fees={fees} expired={expired} earned={earned} non-FIFO=1,2,0,3 replay=true");
    }

    #[test]
    fn s29_timed_table_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:150,..Config::default()};
        let sources=vec![source(7,0),source(8,13)];
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:8,price:100},
            TableDemand{nonce:[3;16],tag:5,version:8,price:100}];
        let make=|times|World::with_timed_table_escrow(cfg.clone(),sources.clone(),demands.clone(),300,64,times);
        for bad in [vec![4,128],vec![4,3,500],vec![4,128,512]]{assert!(matches!(make(bad),Err(Code::BadRequest)));}
        let mut w=make(vec![4,128,500]).unwrap();
        assert!(!w.state.objects.contains_key(OFFER));assert!(!w.state.objects.contains_key(SOURCE));
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let read=|path:&str|Action::Read{actor:ORGANISM_ID,key:path.into()};
        let result=|j:usize|write(key(&demands[j]),expected(&demands[j],&sources[usize::from(j>0)].bytes).unwrap(),None);
        let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
            let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
        };
        let mut fees=0u64;let mut credit=0u64;let mut expired=0u64;
        let mut quota=150u64;let mut earned=0u64;
        for step in 0..=512u64{
            assert_eq!(w.state.step,step);
            let a=match step{
                0|3|4|6|127|128|130|499|500|511|512=>Some(read(OFFER)),
                5=>Some(result(0)),
                129=>Some(result(1)),
                _=>None,
            };
            let r=tick(&mut w,&mut replay,a);
            if step==128{expired=quota;quota=0;}
            let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
            let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,300-credit);
            assert_eq!(150+credit,fees+expired+quota+earned);
            assert_eq!(r.a_credited,if matches!(step,5|129){100}else{0});
            match step{
                0|3|6|127|130|499|512=>{assert_eq!(r.code,Code::NotFound);assert!(!w.state.objects.contains_key(OFFER));}
                4|128|500|511=>{
                    let j=if step==4{0}else if step==128{1}else{2};
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.payload,offer(&demands[j]));
                    assert_eq!(w.state.objects[OFFER].version,j as u64);
                },
                5|129=>{assert_eq!(r.code,Code::Ok);assert!(!w.state.objects.contains_key(OFFER));}
                _=>assert_eq!(r.code,Code::Ok),
            }
            if step<4{assert!(!w.state.objects.contains_key(SOURCE));}
            else{assert_eq!(w.state.objects[SOURCE].version,if step<128{7}else{8});}
        }
        assert_eq!(credit,200);assert_eq!(w.state.table_escrow.as_ref().unwrap().receipts.len(),2);
        let late=tick(&mut w,&mut replay,Some(result(2)));assert_eq!(late.code,Code::Ok);assert_eq!(late.a_credited,0);
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,100);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // Already-due backlog releases next tick, without bypassing the
        // unsettled head. Premature correct bytes still earn nothing.
        let mut backlog=make(vec![4,4,4]).unwrap();
        let premature=backlog.tick(Some(result(1)));assert_eq!(premature.code,Code::Ok);assert_eq!(premature.a_credited,0);
        while backlog.state.step<4{backlog.tick(None);}
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[0]));
        assert_eq!(backlog.tick(Some(result(0))).a_credited,100);
        assert!(!backlog.state.objects.contains_key(OFFER));
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[1]));
        assert_eq!(backlog.tick(Some(result(1))).a_credited,0); // create-only conflict, no bypass
        assert_eq!(backlog.tick(Some(read(OFFER))).payload,offer(&demands[1]));
        println!("S29_TIMED_TABLE credit_A={credit} fees_A={fees} expired_A={expired} earned_before_late_A={earned} payer_A=100 gap=true backlog=true early=false late=false replay=true");
    }

    // B36a: equal single paid resource observations, unequal composition.
    // Both worlds obtain income through a genuine independently verified
    // settlement. Different trusted initial quota and price are explicit.
    #[test]
    fn s29_resource_observation_alias_native(){
        let src=source(7,0);
        let mut observations=Vec::new();
        for (startup,price) in [(120u64,100u64),(20,200)]{
            let demand=TableDemand{nonce:[1;16],tag:3,version:7,price};
            let cfg=Config{epoch_length:128,a_gas_per_epoch:startup,..Config::default()};
            let mut w=World::with_carrying_table_escrow(cfg,vec![src.clone()],vec![demand.clone()],price).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
                let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
            };
            let r=tick(&mut w,&mut replay,Some(write(key(&demand),expected(&demand,&src.bytes).unwrap(),None)));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,5);assert_eq!(r.vm_gas_charged,0);assert_eq!(r.a_credited,price);
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,215);
            let r=tick(&mut w,&mut replay,Some(Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()}));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
            let first=r.payload;
            let status:serde_json::Value=serde_json::from_slice(&first).unwrap();
            assert_eq!(status["a_available"].as_u64(),Some(213));
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,213);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(price));
            let expired=startup-7;assert_eq!(expired+price,213);
            while w.state.step<=128{tick(&mut w,&mut replay,None);}
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,price);
            let r=tick(&mut w,&mut replay,Some(Action::Read{actor:ORGANISM_ID,key:"/sys/resource-status".into()}));
            assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
            let status:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
            assert_eq!(status["a_available"].as_u64(),Some(price-2));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(price-2));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,0);
            assert_eq!(startup+price,9+expired+price-2);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RESOURCE_OBSERVATION_ALIAS startup_A={startup} payment_A={price} first={} expired_A={expired} second={} final_A={} replay=true",
                String::from_utf8_lossy(&first),String::from_utf8_lossy(&r.payload),price-2);
            observations.push((first,r.payload));
        }
        assert_eq!(observations[0].0,observations[1].0);
        assert_ne!(observations[0].1,observations[1].1);
    }

    #[test]
    fn s29_table_carry_contract_native(){
        let cfg=Config{epoch_length:128,a_gas_per_epoch:20,..Config::default()};
        let demands=vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:7,price:100},
            TableDemand{nonce:[3;16],tag:5,version:7,price:100}];
        let src=source(7,0);
        let mut w=World::with_carrying_table_escrow(cfg,vec![src.clone()],demands.clone(),300).unwrap();
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let tick=|w:&mut World,replay:&mut World,a:Option<Action>|{
            let r=w.tick(a.clone());assert_eq!(r,replay.tick(a));r
        };
        let account=|w:&World,total:u64,earned:u64,remaining:u64|{
            let e=w.state.table_escrow.as_ref().unwrap();
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,total);
            assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,remaining);
            assert!(earned<=300-remaining);
        };
        let receipt=|j:usize|write(key(&demands[j]),expected(&demands[j],&src.bytes).unwrap(),None);
        let r=tick(&mut w,&mut replay,Some(receipt(0)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);assert_eq!(r.gas_charged,5);
        account(&w,115,100,200);
        // Failed writes never debit balance or earn.
        let r=tick(&mut w,&mut replay,Some(write("/self/overspend".into(),vec![0;2048],None)));
        assert_eq!(r.code,Code::Gas);assert_eq!(r.a_credited,0);account(&w,115,100,200);
        let r=tick(&mut w,&mut replay,Some(Action::Observe{actor:ORGANISM_ID}));assert_eq!(r.code,Code::Ok);account(&w,114,100,200);
        // At epoch1 the remaining 14 startup units expire. No new grant.
        while w.state.step<=128{tick(&mut w,&mut replay,None);}
        account(&w,100,100,200);
        let r=tick(&mut w,&mut replay,Some(receipt(0)));assert_eq!(r.code,Code::Conflict);assert_eq!(r.a_credited,0);account(&w,100,100,200);
        let r=tick(&mut w,&mut replay,Some(receipt(1)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,100);account(&w,195,195,100);
        let r=tick(&mut w,&mut replay,Some(Action::Observe{actor:ORGANISM_ID}));assert_eq!(r.code,Code::Ok);account(&w,194,194,100);
        // No-action ticks must not mint or decay earned A.
        while w.state.step<=512{tick(&mut w,&mut replay,None);}
        account(&w,194,194,100);
        // Correct receipt after finite contract expiry is not paid.
        let r=tick(&mut w,&mut replay,Some(receipt(2)));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);account(&w,189,189,100);
        assert_eq!(w.audit,replay.audit);assert_eq!(w.snapshot_json(),replay.snapshot_json());
        println!("S29_TABLE_CARRY credit_A=200 expired_startup_A=14 earned_A=189 payer_A=100 no_refill=true deadline=true replay=true");
    }

    #[test]
    fn s29_table_payment_contract_native(){
        let mut w=world(1000);w.tick(None);let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let e=w.state.table_escrow.as_ref().unwrap();let d=e.demands.clone();
        let out0=expected(&d[0],&source(7,0).bytes).unwrap();
        let out1=expected(&d[1],&source(8,13).bytes).unwrap();
        let actions=[
            write("/self/table-artifact/test".into(),vec![0;32],None),
            write(key(&d[0]),out0.clone(),None),
            write(key(&d[0]),out0.clone(),None),
            write(key(&d[0]),out0.clone(),Some(0)),
            write(key(&d[1]),out1.clone(),None),
        ];
        let mut fees=0;let mut credit=0;
        for (i,a) in actions.into_iter().enumerate(){
            let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
            assert_eq!(r.a_credited,if matches!(i,1|4){100}else{0});
            if matches!(i,0|1|4){assert_eq!(r.code,Code::Ok);}
            fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,1000+credit-fees);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,201-credit);
            assert_eq!(w.state.objects[SOURCE].version,if i==0{7}else{8});
        }
        assert_eq!(credit,200);assert_eq!(w.state.table_escrow.as_ref().unwrap().receipts.len(),2);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // Wrong-version result has the current nonce but an obsolete value.
        let mut stale=world(1000);stale.tick(None);
        assert_eq!(stale.tick(Some(write(key(&d[0]),out0.clone(),None))).a_credited,100);
        let mut wrong=d[1].nonce.to_vec();wrong.extend_from_slice(&out0[16..]);
        let r=stale.tick(Some(write(key(&d[1]),wrong,None)));
        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
        assert_eq!(stale.state.table_escrow.as_ref().unwrap().remaining_a,101);
        // Future key and insufficient compute cannot unlock payer credit.
        let mut future=world(1000);future.tick(None);
        assert_eq!(future.tick(Some(write(key(&d[1]),out1,None))).a_credited,0);
        assert_eq!(future.state.table_escrow.as_ref().unwrap().remaining_a,201);
        let mut poor=world(0);poor.tick(None);
        let r=poor.tick(Some(write(key(&d[0]),out0,None)));assert_eq!(r.code,Code::Gas);assert_eq!(r.a_credited,0);
        assert_eq!(poor.state.table_escrow.as_ref().unwrap().remaining_a,201);
        println!("S29_TABLE_PAYMENT settled=2 credit={credit} fees={fees} payer_A=1 final_A={} stale=true future=true gas=true replay=true",w.state.nodes[&NodeId::A].gas_available);
    }
}
