//! B21a: opt-in active-VM requested bounded local scheduler pause.
//! Static public ACL only; never observe private timetable or external systems.
use super::*;
use ocee_organism_vm::Value;
use crate::table_escrow::RENT_DENOMINATOR;

#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct LocalWait {
    mode:u32,key:String,requested_at:u64,expires_at:u64,root_hash:String,
}

// Shared with ordinary local Read. No dynamic owner or existence check here.
// Own-object waits are deliberately excluded: legacy Read checks ownership only
// after lookup, so absence cannot establish an existence-independent ACL.
pub(super) fn public_read_key(key:&str)->bool{
    matches!(key,"/public/C/hello"|"/public/E001/job0"|"/public/E001/transform"|
        "/public/E001/compose"|"/public/E001/compose-depth"|"/public/E001/compose-counterexample"|
        "/public/E001/boundary-witness"|"/public/E001/semantic-witness"|"/public/E001/semantic-audit")
}

pub(super) fn logical_payload(h:&OrganismHostState)->u64{
        let size=|v:&Value|->u64{match v{Value::Bool(_)=>1,Value::U32(_)=>4,Value::Bytes(b)=>b.len() as u64}};
        let mut payload=h.pending_feedback.as_ref().map_or(0,|b|b.len() as u64);
        if let Some(c)=&h.vm_continuation{
            payload+=c.registers.values().map(&size).sum::<u64>();
            if let Some(a)=&c.awaiting{payload+=a.forwarded.iter().map(&size).sum::<u64>();}
        }
        if let Some(v)=&h.last_return{payload+=size(v);}
    payload
}

impl World{
    pub fn with_local_wait_table_escrow(config:Config,sources:Vec<TableSource>,demands:Vec<TableDemand>,
        endowment:u64,release_steps:Vec<u64>)->Result<Self,Code>{
        let mut w=Self::with_timed_table_escrow(config,sources,demands,endowment,64,release_steps)?;
        w.state.local_wait_enabled=Some(true);Ok(w)
    }

    pub(super) fn register_local_wait(&mut self,actor:u64,mode:u32,key:String,duration:u32,k:u64)->ActionResult{
        if self.state.local_wait_enabled!=Some(true)||actor!=ORGANISM_ID{
            return ActionResult::fail(Code::Denied);
        }
        if !(1..=64).contains(&duration)||mode>1||(mode==0&&!key.is_empty())||
            (mode==1&&(key.is_empty()||key.len()>128)){
            return ActionResult::fail(Code::BadRequest);
        }
        if mode==1&&!public_read_key(&key){return ActionResult::fail(Code::Denied);}
        let Some(expires_at)=k.checked_add(u64::from(duration)) else{return ActionResult::fail(Code::BadRequest);};
        let Some(h)=self.state.organisms.get(&actor) else{return ActionResult::fail(Code::Denied);};
        let Some(root_hash)=h.active_program_hash.clone() else{return ActionResult::fail(Code::Denied);};
        if h.local_wait.is_some()||!h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some())||
            h.pending_feedback.is_some(){return ActionResult::fail(Code::Denied);}
        if let Err(code)=self.spend_a_gas(2){return ActionResult::fail(code);}
        self.state.organisms.get_mut(&actor).unwrap().local_wait=Some(LocalWait{mode,key,requested_at:k,expires_at,root_hash});
        ActionResult::ok(vec![],2,0)
    }

    pub(super) fn advance_local_wait(&mut self,actor:u64,k:u64)->ActionResult{
        let h=&self.state.organisms[&actor];
        let wait=h.local_wait.as_ref().unwrap().clone();
        if self.state.local_wait_enabled!=Some(true)||actor!=ORGANISM_ID||
            h.active_program_hash.as_ref()!=Some(&wait.root_hash)||
            !h.vm_continuation.as_ref().is_some_and(|c|c.awaiting.is_some())||
            h.pending_feedback.is_some()||wait.mode>1||(wait.mode==0&&!wait.key.is_empty())||
            (wait.mode==1&&!public_read_key(&wait.key))||k<=wait.requested_at||
            wait.expires_at.checked_sub(wait.requested_at).is_none_or(|d|!(1..=64).contains(&d)){
            return ActionResult::fail(Code::Denied);
        }
        let Some(rent)=self.state.table_escrow.as_ref().and_then(|e|e.idle_rent) else{return ActionResult::fail(Code::Denied);};
        if rent.rate!=64||rent.remainder>=RENT_DENOMINATOR{return ActionResult::fail(Code::BadRequest);}
        let Some(units)=logical_payload(h).checked_add(52+wait.key.len() as u64)
            .and_then(|p|p.checked_mul(rent.rate)).and_then(|v|v.checked_add(rent.remainder))
            else{return ActionResult::fail(Code::Quota);};
        let rent_fee=units/RENT_DENOMINATOR;
        let Some(paid)=rent.paid_a.checked_add(rent_fee) else{return ActionResult::fail(Code::Quota);};
        let Some(total)=rent_fee.checked_add(1) else{return ActionResult::fail(Code::Quota);};
        if let Err(code)=self.spend_a_gas(total){return ActionResult::fail(code);}
        let rent=self.state.table_escrow.as_mut().unwrap().idle_rent.as_mut().unwrap();
        rent.remainder=units%RENT_DENOMINATOR;rent.paid_a=paid;
        // Readiness is evaluated only AFTER successful combined debit.
        let ready=wait.mode==1&&self.state.objects.contains_key(&wait.key);
        let reason=if ready{Some(1)}else if k>=wait.expires_at{Some(0)}else{None};
        if let Some(reason)=reason{
            let h=self.state.organisms.get_mut(&actor).unwrap();
            h.local_wait=None;
            h.pending_feedback=Some(serde_json::to_vec(&ActionResult::ok(vec![reason],2,0)).expect("wait feedback"));
        }
        // Auditable result: 2 still waiting; 1 ready; 0 timeout.
        ActionResult::ok(vec![reason.unwrap_or(2)],total,0)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use ocee_organism_vm::{Block,Function,Instruction,Op,Param,Program,Terminator,Type,WorldCall};
    const OFFER:&str="/public/E001/transform";
    fn program(mode:u32,key:&str,duration:u32)->Program{
        Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:vec![
                Instruction{id:1,op:Op::ConstU32(mode)},
                Instruction{id:2,op:Op::ConstBytes{hex:key.as_bytes().iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")}},
                Instruction{id:3,op:Op::ConstU32(duration)},
            ],terminator:Terminator::Yield{call:WorldCall::WaitLocal,args:vec![1,2,3],next:"done".into(),next_args:vec![]}},
            Block{id:"done".into(),params:vec![Param{id:4,ty:Type::Bytes}],instructions:vec![],terminator:Terminator::Return{value:4}}
        ]}]}
    }
    fn world(gas:u64,arrival:u64)->World{
        let source=TableSource{version:7,bytes:(0..16u8).flat_map(|tag|{
            let mut v=vec![tag,0,29];v.extend(0..29u8);v
        }).collect()};
        World::with_local_wait_table_escrow(Config{epoch_length:128,a_gas_per_epoch:gas,..Config::default()},
            vec![source],vec![TableDemand{nonce:[1;16],tag:3,version:7,price:100}],100,vec![arrival]).unwrap()
    }
    fn install(w:&mut World,p:&Program)->u64{
        let hash=p.content_hash().unwrap();
        let a=w.tick(Some(Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),expected_version:None,bytes:p.canonical_bytes()}));
        assert_eq!(a.code,Code::Ok);
        let b=w.tick(Some(Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),expected_version:None,bytes:hash.into_bytes()}));
        assert_eq!(b.code,Code::Ok);a.gas_charged+b.gas_charged
    }
    fn step(w:&mut World,replay:&mut World)->ActionResult{
        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(w.snapshot_json(),replay.snapshot_json());r
    }
    #[test]
    fn s29_local_wait_contract_native(){
        // Registration at step2; actual ready event may precede registration,
        // arrive on the first wait tick, or coincide with expiry.
        for (mode,key,duration,arrival,wake,reason) in [
            (1,OFFER,2,0,3,1),(1,OFFER,2,3,3,1),(1,OFFER,2,4,4,1),
            (1,OFFER,2,10,4,0),(0,"",2,0,4,0)
        ]{
            let mut w=world(1500,arrival);let setup=install(&mut w,&program(mode,key,duration));
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let registered=step(&mut w,&mut replay);
            assert_eq!(registered.code,Code::Ok);assert_eq!(registered.gas_charged,2);
            let h=&w.state.organisms[&ORGANISM_ID];
            assert!(h.local_wait.is_some()&&h.pending_feedback.is_none());
            let before=w.snapshot_json();assert_eq!(w.tick(None).code,Code::Denied);assert_eq!(before,w.snapshot_json());
            assert_eq!(w.tick_autonomous(ORGANISM_ID+1).code,Code::Denied);assert_eq!(before,w.snapshot_json());
            let mut fees=setup+registered.vm_gas_charged+2;
            let mut remainder=0;
            while w.state.step<=wake{
                let k=w.state.step;
                let payload=logical_payload(&w.state.organisms[&ORGANISM_ID])+52+key.len() as u64;
                let units=payload*64+remainder;remainder=units%RENT_DENOMINATOR;
                let r=step(&mut w,&mut replay);
                assert_eq!(r.code,Code::Ok);assert_eq!(r.vm_gas_charged,0);
                assert_eq!(r.gas_charged,1+units/RENT_DENOMINATOR);
                assert_eq!(r.payload,vec![if k==wake{reason}else{2}]);fees+=r.gas_charged;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().idle_rent.unwrap().remainder,remainder);
            }
            let h=&w.state.organisms[&ORGANISM_ID];
            assert!(h.local_wait.is_none());assert!(h.vm_continuation.is_some());
            let feedback:ActionResult=serde_json::from_slice(h.pending_feedback.as_ref().unwrap()).unwrap();
            assert_eq!(feedback.payload,vec![reason]);assert_eq!(feedback.gas_charged,2);
            let r=step(&mut w,&mut replay);assert_eq!(r.code,Code::Ok);assert!(r.vm_gas_charged>0);
            fees+=r.vm_gas_charged;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,1500-fees);
            let h=&w.state.organisms[&ORGANISM_ID];assert!(h.local_wait.is_none()&&h.vm_continuation.is_none());
            assert_eq!(h.last_return,Some(Value::Bytes(serde_json::to_vec(&feedback).unwrap())));
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,100);
        }
        // Refuse private/unknown ACL irrespective of actual existence.
        for (mode,key,duration,code) in [(1,"/self/active",2,Code::Denied),
            (1,"/public/unknown",2,Code::Denied),(0,"",0,Code::BadRequest),(0,"x",2,Code::BadRequest)]{
            let mut w=world(1500,10);install(&mut w,&program(mode,key,duration));
            let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r.code,code);
            assert_eq!(r.gas_charged,0);assert!(w.state.organisms[&ORGANISM_ID].local_wait.is_none());
        }
        let p=program(1,OFFER,3);
        let mut probe=world(1500,10);let setup=install(&mut probe,&p);
        let r=probe.tick_autonomous(ORGANISM_ID);assert_eq!(r.code,Code::Ok);
        for (budget,registered) in [(setup+r.vm_gas_charged+1,false),(setup+r.vm_gas_charged+2,true)]{
            let mut w=world(budget,10);install(&mut w,&p);
            let r=w.tick_autonomous(ORGANISM_ID);
            if registered{
                assert_eq!(r.code,Code::Ok);let before=w.state.table_escrow.as_ref().unwrap().idle_rent;
                let wait=w.state.organisms[&ORGANISM_ID].local_wait.clone();
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r.code,Code::Gas);
                assert_eq!(r.gas_charged,0);assert_eq!(w.state.table_escrow.as_ref().unwrap().idle_rent,before);
                assert_eq!(w.state.organisms[&ORGANISM_ID].local_wait,wait);
                assert!(w.state.organisms[&ORGANISM_ID].pending_feedback.is_none());
            }else{assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);
                assert!(w.state.organisms[&ORGANISM_ID].local_wait.is_none());}
        }
        // Driver cannot manufacture an active request. Isolated execution rejects side effects.
        let mut w=world(1500,10);install(&mut w,&p);
        assert_eq!(w.tick(Some(Action::WaitLocal{actor:ORGANISM_ID,mode:0,key:String::new(),duration:1})).code,Code::Denied);
        assert_eq!(w.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:p.content_hash().unwrap(),input:vec![]})).code,Code::IsolatedSideEffect);
        // A successful existing root CAS cancels wait; failed CAS is rolled back
        // including tick/fees and cannot advance a waiting world for free.
        assert_eq!(w.tick_autonomous(ORGANISM_ID).code,Code::Ok);
        let before=w.snapshot_json();
        let replace=|version|Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),expected_version:Some(version),bytes:p.content_hash().unwrap().into_bytes()};
        assert_eq!(w.tick(Some(replace(99))).code,Code::Conflict);assert_eq!(before,w.snapshot_json());
        let mut replay=World::from_snapshot(&before).unwrap();
        let r=w.tick(Some(replace(0)));assert_eq!(r.code,Code::Ok);assert_eq!(r,replay.tick(Some(replace(0))));
        assert_eq!(w.snapshot_json(),replay.snapshot_json());
        let h=&w.state.organisms[&ORGANISM_ID];assert!(h.local_wait.is_none()&&h.vm_continuation.is_none()&&h.pending_feedback.is_none());
        println!("B21a active wait: ready/timeout/expiry priority, registration and wait refusal, shared ACL, isolated/driver denial, cancellation and exact replay");
    }

    #[test]
    fn s29_local_wait_stale_ready_native(){
        // An actual first settlement funds the later request after startup
        // expiry. The second offer becomes ready at 511 and expires at 512
        // before the resumed VM can read it. No injected balance or object.
        let source=TableSource{version:7,bytes:(0..16u8).flat_map(|tag|{
            let mut v=vec![tag,0,29];v.extend(0..29u8);v
        }).collect()};
        let demands=vec![
            TableDemand{nonce:[1;16],tag:3,version:7,price:100},
            TableDemand{nonce:[2;16],tag:4,version:7,price:100}];
        let mut w=World::with_local_wait_table_escrow(
            Config{epoch_length:128,a_gas_per_epoch:1500,..Config::default()},
            vec![source],demands,200,vec![0,511]).unwrap();
        let mut p=program(1,OFFER,1);
        let blocks=&mut p.functions[0].blocks;
        blocks[1].instructions=vec![Instruction{id:5,op:Op::ConstBytes{
            hex:OFFER.as_bytes().iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")}}];
        blocks[1].terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![5],
            next:"read_done".into(),next_args:vec![]};
        blocks.push(Block{id:"read_done".into(),params:vec![Param{id:6,ty:Type::Bytes}],
            instructions:vec![],terminator:Terminator::Return{value:6}});
        install(&mut w,&p);
        let mut bytes=vec![1;16];bytes.extend(0..29u8);
        let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,
            key:format!("/self/artifact-result/{}","01".repeat(16)),
            expected_version:None,bytes}));
        assert_eq!(r.a_credited,100);
        while w.state.step<510{assert_eq!(w.tick(None).code,Code::Ok);}
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,100);
        assert!(!w.state.objects.contains_key(OFFER));
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let r=step(&mut w,&mut replay);
        assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);
        let r=step(&mut w,&mut replay);
        assert_eq!(r.payload,vec![1]);assert_eq!(r.vm_gas_charged,0);
        assert!(w.state.objects.contains_key(OFFER));
        assert_eq!(w.state.step,512);
        let r=step(&mut w,&mut replay);
        assert_eq!(r.code,Code::NotFound);
        assert!(!w.state.objects.contains_key(OFFER));
        assert_eq!(r.a_credited,0);
        assert!(matches!(&w.audit.last().unwrap().action,Some(Action::Read{key,..}) if key==OFFER));
        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,100);
        println!("B21a stale readiness: paid earlier settlement, actual Ready at511, ordinary Read NotFound at512, exact replay");
        // Feature disabled on a legacy timed world: real VM yield is denied.
        let mut legacy=world(1500,10);
        legacy.state.local_wait_enabled=None;
        install(&mut legacy,&p);
        let r=legacy.tick_autonomous(ORGANISM_ID);
        assert_eq!(r.code,Code::Denied);assert_eq!(r.gas_charged,0);
        assert!(legacy.state.organisms[&ORGANISM_ID].local_wait.is_none());
    }
}
