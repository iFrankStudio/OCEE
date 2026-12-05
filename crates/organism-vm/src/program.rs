//! Program canonicalization, graph validation and typed literal mutation.
use super::*;

impl Program {
    pub fn canonical_bytes(&self) -> Vec<u8> { canonical_bytes(self) }
    pub fn content_hash(&self) -> Result<String,VmError> {
        self.validate()?;
        let mut bytes=b"OCEE-PROGRAM-V1\0".to_vec();
        bytes.extend(self.canonical_bytes());
        Ok(sha(&bytes))
    }
    pub(super) fn main(&self) -> Result<&Function,VmError> {
        self.functions.iter().find(|f| f.name==self.entry_function)
            .ok_or_else(||bad("missing entry function"))
    }
    pub fn validate(&self) -> Result<(),VmError> {
        if self.format_version != 1 {return Err(bad("unknown program format")); }
        if self.functions.len()!=1 {return Err(bad("P2 supports one function (CALL deferred)")); }
        let f=self.main()?;
        if f.args!=vec![Type::Bytes] {return Err(bad("entry expects one Bytes argument")); }
        if f.blocks.is_empty() || f.blocks.len()>MAX_BLOCKS {return Err(bad("block count")); }
        if self.canonical_bytes().len()>MAX_PROGRAM_BYTES {return Err(bad("program too large")); }
        let mut blocks=BTreeMap::new();
        for b in &f.blocks {
            if blocks.insert(b.id.as_str(),b).is_some() {return Err(bad("duplicate block id")); }
        }
        let entry=f.blocks.first().ok_or_else(||bad("missing entry block"))?;
        if entry.params.len()!=1 || entry.params[0].ty!=Type::Bytes {return Err(bad("entry block signature")); }
        let mut edges:BTreeMap<String,Vec<String>>=BTreeMap::new();
        let mut instr_count=0usize;
        for b in &f.blocks {
            instr_count+=b.instructions.len();
            if instr_count>MAX_INSTRUCTIONS {return Err(bad("instruction count")); }
            let mut defs=BTreeMap::<u32,Type>::new();
            for p in &b.params {
                if defs.insert(p.id,p.ty).is_some() {return Err(bad("duplicate parameter")); }
            }
            for inst in &b.instructions {
                if defs.contains_key(&inst.id) {return Err(bad("register redefinition")); }
                let ty=check_op(&inst.op,&defs)?;
                defs.insert(inst.id,ty);
            }
            let mut outgoing=Vec::<String>::new();
            let mut check_jump=|target:&str,args:&[u32],feedback:bool| -> Result<(),VmError> {
                let target_block=blocks.get(target).ok_or_else(||bad("unknown block target"))?;
                let n=args.len()+usize::from(feedback);
                if target_block.params.len()!=n {return Err(bad("block parameter arity")); }
                for (reg,param) in args.iter().zip(&target_block.params) {
                    if defs.get(reg)!=Some(&param.ty) {return Err(bad("block parameter type")); }
                }
                if feedback && target_block.params.last().map(|p|p.ty)!=Some(Type::Bytes) {
                    return Err(bad("feedback must be Bytes"));
                }
                outgoing.push(target.to_owned());
                Ok(())
            };
            match &b.terminator {
                Terminator::Return {value} if defs.get(value)==Some(&f.returns) => {},
                Terminator::Return {..} => return Err(bad("return type")),
                Terminator::Jump {target,args} => check_jump(target,args,false)?,
                Terminator::Branch {condition,if_true,true_args,if_false,false_args} => {
                    if defs.get(condition)!=Some(&Type::Bool) {return Err(bad("branch condition")); }
                    check_jump(if_true,true_args,false)?;
                    check_jump(if_false,false_args,false)?;
                }
                Terminator::RepeatBounded {limit,body,body_args,done,done_args} => {
                    if *limit>256 {return Err(bad("repeat limit exceeds 256"));}
                    check_jump(body,body_args,false)?;
                    check_jump(done,done_args,false)?;
                    // The bounded header removes its outgoing graph edges from
                    // the cycle check: every remaining cycle is forbidden.
                    outgoing.clear();
                }
                Terminator::RepeatScoped{limit,aggregate_limit,scope,
                    body,body_args,done,done_args}=>{
                    if *limit==0 || *limit>256 ||
                        *aggregate_limit==0 || *aggregate_limit>4096 {
                        return Err(bad("scoped repeat limit"));
                    }
                    if defs.get(scope)!=Some(&Type::U32){
                        return Err(bad("scoped repeat U32 scope"));
                    }
                    check_jump(body,body_args,false)?;
                    check_jump(done,done_args,false)?;
                    // Finite aggregate_limit bounds control flow even when
                    // an organism changes scope on every visit.
                    outgoing.clear();
                }
                Terminator::Yield {call,args,next,next_args} => {
                    check_call(*call,args,&defs)?;
                    check_jump(next,next_args,true)?;
                }
            }
            edges.insert(b.id.clone(),outgoing);
        }
        // Prevent unbounded cyclic control flow in P2; bounded loops can be added as a separate opcode.
        fn visit(n:&str,edges:&BTreeMap<String,Vec<String>>,
            pending:&mut BTreeSet<String>,done:&mut BTreeSet<String>) -> Result<(),VmError> {
            if done.contains(n) {return Ok(());}
            if !pending.insert(n.to_owned()) {return Err(bad("unbounded control-flow cycle")); }
            for to in edges.get(n).ok_or_else(||bad("missing graph block"))? {
                visit(to,edges,pending,done)?;
            }
            pending.remove(n);
            done.insert(n.to_owned());
            Ok(())
        }
        for key in edges.keys() {
            visit(key,&edges,&mut BTreeSet::new(),&mut BTreeSet::new())?;
        }
        Ok(())
    }

    pub fn mutate_literal(&self, block_id:&str, register:u32, replacement:Literal)
        -> Result<Program,VmError> {
        self.validate()?; // reject malformed inputs before indexing the entry function
        let mut cloned=self.clone();
        let mut changed=false;
        for block in &mut cloned.functions[0].blocks {
            if block.id!=block_id {continue;}
            for inst in &mut block.instructions {
                if inst.id!=register {continue;}
                inst.op=match (&inst.op,replacement.clone()) {
                    (Op::ConstU32(_),Literal::U32(v))=>Op::ConstU32(v),
                    (Op::ConstBool(_),Literal::Bool(v))=>Op::ConstBool(v),
                    (Op::ConstBytes{..},Literal::Bytes(v))=>Op::ConstBytes{hex:v},
                    _=>return Err(bad("mutation type mismatch or non-literal")),
                };
                changed=true;
                break;
            }
        }
        if !changed {return Err(bad("unknown mutation target")); }
        cloned.validate()?;
        Ok(cloned)
    }
}

fn need(defs:&BTreeMap<u32,Type>,reg:u32,ty:Type) -> Result<(),VmError> {
    if defs.get(&reg)!=Some(&ty) {return Err(bad(format!("invalid operand {reg}"))); }
    Ok(())
}
fn check_op(op:&Op,defs:&BTreeMap<u32,Type>) -> Result<Type,VmError> {
    match op {
        Op::ConstU32(_)=>Ok(Type::U32),
        Op::ConstBool(_)=>Ok(Type::Bool),
        Op::ConstBytes {hex}=>{decode_hex(hex)?;Ok(Type::Bytes)},
        Op::Add(a,b)|Op::Sub(a,b)|Op::Xor(a,b)|Op::And(a,b)|Op::Mod(a,b)|Op::Div(a,b)=>{
            need(defs,*a,Type::U32)?;need(defs,*b,Type::U32)?;Ok(Type::U32)
        },
        Op::EqU32(a,b)=>{need(defs,*a,Type::U32)?;need(defs,*b,Type::U32)?;Ok(Type::Bool)},
        Op::EqBytes(a,b)=>{need(defs,*a,Type::Bytes)?;need(defs,*b,Type::Bytes)?;Ok(Type::Bool)},
        Op::Len(a)|Op::Sha256(a)|Op::HexEncode(a)|Op::XorFold(a)=>{
            need(defs,*a,Type::Bytes)?;
            Ok(if matches!(op,Op::Len(_)|Op::XorFold(_)){Type::U32}else{Type::Bytes})
        },
        Op::FindByteStrided(a,start,stride,count,wanted)=>{
            need(defs,*a,Type::Bytes)?;
            for reg in [start,stride,count,wanted]{need(defs,*reg,Type::U32)?;}
            Ok(Type::U32)
        },
        Op::TlvDecode(a)=>{need(defs,*a,Type::Bytes)?;Ok(Type::Bytes)},
        Op::TlvLookup(a,t)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*t,Type::U32)?;Ok(Type::Bytes)
        },
        Op::TlvReorder(a,order)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*order,Type::Bytes)?;Ok(Type::Bytes)
        },
        Op::TlvMatchesOrder(a,order)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*order,Type::Bytes)?;Ok(Type::Bool)
        },
        Op::TlvEncode(tag,value)=>{
            need(defs,*tag,Type::U32)?;need(defs,*value,Type::Bytes)?;
            Ok(Type::Bytes)
        },
        Op::PackByte(a)|Op::PackU16Le(a)|Op::PackU16Be(a)=>{
            need(defs,*a,Type::U32)?;Ok(Type::Bytes)
        },
        Op::ByteStuffEncode(a,m,e,mask)|Op::ByteStuffDecode(a,m,e,mask)=>{
            need(defs,*a,Type::Bytes)?;
            for reg in [m,e,mask] {need(defs,*reg,Type::U32)?;}
            Ok(Type::Bytes)
        },
        Op::ByteAt(a,i)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*i,Type::U32)?;Ok(Type::U32)
        },
        Op::Slice(a,start,len)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*start,Type::U32)?;
            need(defs,*len,Type::U32)?;Ok(Type::Bytes)
        },
        Op::AppendInstructions(program,block,steps,output)=>{
            need(defs,*program,Type::Bytes)?;
            need(defs,*block,Type::Bytes)?;
            need(defs,*steps,Type::Bytes)?;
            need(defs,*output,Type::U32)?;
            Ok(Type::Bytes)
        },
        Op::PrependBlocks(program,blocks)=>{
            need(defs,*program,Type::Bytes)?;
            need(defs,*blocks,Type::Bytes)?;
            Ok(Type::Bytes)
        },
        Op::RewriteOp(program,block,reg,op)=>{
            need(defs,*program,Type::Bytes)?;
            need(defs,*block,Type::Bytes)?;
            need(defs,*reg,Type::U32)?;
            need(defs,*op,Type::Bytes)?;
            Ok(Type::Bytes)
        },
        Op::JsonIndex(a,i)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*i,Type::U32)?;Ok(Type::Bytes)
        },
        Op::ReplaceByte(a,i,v)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*i,Type::U32)?;
            need(defs,*v,Type::U32)?;Ok(Type::Bytes)
        },
        Op::JsonFieldU32(a,b)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*b,Type::Bytes)?;Ok(Type::U32)
        },
        Op::Concat4(a,b,c,d)=>{
            for id in [a,b,c,d]{need(defs,*id,Type::Bytes)?;}
            Ok(Type::Bytes)
        },
        Op::Concat(a,b)|Op::JsonFieldBytes(a,b)|Op::JsonFieldString(a,b)|Op::JsonFieldJson(a,b)=>{
            need(defs,*a,Type::Bytes)?;need(defs,*b,Type::Bytes)?;Ok(Type::Bytes)
        },
    }
}
fn check_call(call:WorldCall,args:&[u32],defs:&BTreeMap<u32,Type>) -> Result<(),VmError> {
    let signature:&[Type]=match call {
        WorldCall::Observe|WorldCall::IndexVersionRefs|WorldCall::Receive|WorldCall::FenceStatus|WorldCall::RestartRoot=>&[],
        WorldCall::Read|WorldCall::ReadBinary|WorldCall::ReadMetered|WorldCall::ReclaimVersion|WorldCall::ReclaimIndexedVersion|WorldCall::Send|WorldCall::Probe|WorldCall::VerifyProbe|WorldCall::RenewProbe|WorldCall::ArmTaskFence|WorldCall::FenceStatusFor|WorldCall::RestartRootFor|WorldCall::RequestOutcomeFor=>&[Type::Bytes],
        WorldCall::Exec|WorldCall::ConfirmResponseFor=>&[Type::Bytes,Type::Bytes],
        WorldCall::WaitLocal=>&[Type::U32,Type::Bytes,Type::U32],
        WorldCall::Write|WorldCall::WriteIndexed|WorldCall::PublishTool=>&[Type::Bytes,Type::Bytes,Type::U32],
    };
    if args.len()!=signature.len() {return Err(bad("world call arity")); }
    for (reg,ty) in args.iter().zip(signature) {need(defs,*reg,*ty)?;}
    Ok(())
}
