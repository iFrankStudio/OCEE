//! Resumable execution slices, block transitions and world-call yields.
use super::*;
use super::execution::{get,num,bool_value,execute,gas_cost};

impl Continuation {
    pub fn start(program:&Program,input:Vec<u8>)->Result<Self,VmError> {
        program.validate()?;
        if input.len()>MAX_VALUE_BYTES {return Err(VmError::InvalidInput);}
        let entry=&program.main()?.blocks[0];
        let mut registers=BTreeMap::new();
        registers.insert(entry.params[0].id,Value::Bytes(input));
        Ok(Self{program_hash:program.content_hash()?,block:entry.id.clone(),
            pc:0,registers,awaiting:None,loop_counters:BTreeMap::new(),finished:false})
    }

    pub fn resume(&mut self,program:&Program,feedback:Option<Vec<u8>>,limit:u64)
        ->Result<SliceResult,VmError> {
        program.validate()?;
        if self.program_hash!=program.content_hash()? {return Err(VmError::InvalidInput);}
        if self.finished {return Err(VmError::Finished);}
        let f=program.main()?;
        if let Some(awaiting)=self.awaiting.clone() {
            let response=feedback.ok_or(VmError::MissingFeedback)?;
            if response.len()>MAX_VALUE_BYTES {return Err(VmError::InvalidInput);}
            let mut incoming=awaiting.forwarded;
            incoming.push(Value::Bytes(response));
            self.enter(f,&awaiting.next,incoming)?;
            self.awaiting=None;
        } else if feedback.is_some() {return Err(VmError::InvalidInput);}
        let mut gas: u64=0;
        loop {
            let block=f.blocks.iter().find(|b|b.id==self.block).ok_or(VmError::InvalidInput)?;
            if self.pc<block.instructions.len() {
                let inst=&block.instructions[self.pc];
                let fee=gas_cost(&inst.op,&self.registers)?;
                if gas.saturating_add(fee)>limit {return Ok(SliceResult::Exhausted{gas_used:gas});}
                let result=execute(&inst.op,&self.registers);
                gas+=fee;
                let result=match result {
                    Ok(value)=>value,
                    Err(error)=>return Ok(SliceResult::Faulted{error,gas_used:gas}),
                };
                if let Value::Bytes(v)=&result {
                    if v.len()>MAX_VALUE_BYTES {
                        return Ok(SliceResult::Faulted{error:VmError::OutputTooLarge,gas_used:gas});
                    }
                }
                self.registers.insert(inst.id,result);
                self.pc+=1;
                continue;
            }
            if gas>=limit {return Ok(SliceResult::Exhausted{gas_used:gas});}
            // Every block terminator has a fixed cost of one gas.
            gas+=1;
            match &block.terminator {
                Terminator::Return {value}=>{
                    let output=get(&self.registers,*value)?.clone();
                    if let Value::Bytes(v)=&output {
                        if v.len()>MAX_OUTPUT_BYTES {
                            return Ok(SliceResult::Faulted{error:VmError::OutputTooLarge,gas_used:gas});
                        }
                    }
                    self.finished=true;
                    return Ok(SliceResult::Returned{output,gas_used:gas});
                },
                Terminator::Jump{target,args}=>{
                    let vals=values(&self.registers,args)?;
                    self.enter(f,target,vals)?;
                },
                Terminator::Branch{condition,if_true,true_args,if_false,false_args}=>{
                    let (target,args)=if bool_value(&self.registers,*condition)? {
                        (if_true,true_args)
                    } else {(if_false,false_args)};
                    let vals=values(&self.registers,args)?;
                    self.enter(f,target,vals)?;
                },
                Terminator::RepeatBounded{limit,body,body_args,done,done_args}=>{
                    let count=self.loop_counters.entry(block.id.clone()).or_insert(0);
                    let (target,args)=if *count<*limit {
                        *count+=1;
                        (body,body_args)
                    }else{(done,done_args)};
                    let vals=values(&self.registers,args)?;
                    self.enter(f,target,vals)?;
                },
                Terminator::RepeatScoped{
                    limit,aggregate_limit,scope,body,body_args,done,done_args
                }=>{
                    let scope_value=num(&self.registers,*scope)?;
                    let local_key=format!("{}:{scope_value}",block.id);
                    let global=self.loop_counters.get(&block.id).copied().unwrap_or(0);
                    let local=self.loop_counters.get(&local_key).copied().unwrap_or(0);
                    let (target,args)=if global<*aggregate_limit && local<*limit{
                        self.loop_counters.insert(block.id.clone(),global+1);
                        self.loop_counters.insert(local_key,local+1);
                        (body,body_args)
                    }else{(done,done_args)};
                    let vals=values(&self.registers,args)?;
                    self.enter(f,target,vals)?;
                },
                Terminator::Yield{call,args,next,next_args}=>{
                    let provided=values(&self.registers,args)?;
                    let forwarded=values(&self.registers,next_args)?;
                    self.awaiting=Some(AwaitFeedback{next:next.clone(),forwarded});
                    return Ok(SliceResult::Yielded{call:*call,args:provided,gas_used:gas});
                },
            }
        }
    }
    fn enter(&mut self,f:&Function,target:&str,values:Vec<Value>)->Result<(),VmError> {
        let b=f.blocks.iter().find(|b|b.id==target).ok_or(VmError::InvalidInput)?;
        if b.params.len()!=values.len() ||
            !b.params.iter().zip(&values).all(|(p,v)|p.ty==v.kind()) {
            return Err(VmError::InvalidInput);
        }
        self.block=target.to_owned();
        self.pc=0;
        self.registers=b.params.iter().zip(values)
            .map(|(p,v)|(p.id,v)).collect();
        Ok(())
    }
}
fn values(regs:&BTreeMap<u32,Value>,ids:&[u32])->Result<Vec<Value>,VmError>{
    ids.iter().map(|id|get(regs,*id).cloned()).collect()
}
