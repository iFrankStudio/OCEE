//! Pure instruction evaluation and deterministic instruction gas accounting.
use super::*;

pub(super) fn get<'a>(regs:&'a BTreeMap<u32,Value>,id:u32)->Result<&'a Value,VmError>{
    regs.get(&id).ok_or(VmError::InvalidInput)
}
pub(super) fn num(regs:&BTreeMap<u32,Value>,id:u32)->Result<u32,VmError>{
    if let Value::U32(v)=get(regs,id)? {Ok(*v)} else {Err(VmError::InvalidInput)}
}
fn bytes<'a>(regs:&'a BTreeMap<u32,Value>,id:u32)->Result<&'a [u8],VmError>{
    if let Value::Bytes(v)=get(regs,id)? {Ok(v)} else {Err(VmError::InvalidInput)}
}
pub(super) fn bool_value(regs:&BTreeMap<u32,Value>,id:u32)->Result<bool,VmError>{
    if let Value::Bool(v)=get(regs,id)? {Ok(*v)} else {Err(VmError::InvalidInput)}
}
fn json_field(regs:&BTreeMap<u32,Value>,source:u32,key:u32)
    ->Result<serde_json::Value,VmError> {
    let data=bytes(regs,source)?;
    let name=std::str::from_utf8(bytes(regs,key)?).map_err(|_|VmError::InvalidInput)?;
    let object:serde_json::Value=serde_json::from_slice(data).map_err(|_|VmError::InvalidInput)?;
    object.as_object().and_then(|fields|fields.get(name))
        .cloned().ok_or(VmError::InvalidInput)
}

pub(super) fn execute(op:&Op,regs:&BTreeMap<u32,Value>)->Result<Value,VmError>{
    Ok(match op {
        Op::ConstU32(v)=>Value::U32(*v),
        Op::ConstBool(v)=>Value::Bool(*v),
        Op::ConstBytes{hex}=>Value::Bytes(decode_hex(hex)?),
        Op::Add(a,b)=>Value::U32(num(regs,*a)?.wrapping_add(num(regs,*b)?)),
        Op::Sub(a,b)=>Value::U32(num(regs,*a)?.wrapping_sub(num(regs,*b)?)),
        Op::Xor(a,b)=>Value::U32(num(regs,*a)? ^ num(regs,*b)?),
        Op::And(a,b)=>Value::U32(num(regs,*a)? & num(regs,*b)?),
        Op::Mod(a,b)=>{
            let d=num(regs,*b)?;
            if d==0 {return Err(VmError::Arithmetic);}
            Value::U32(num(regs,*a)?%d)
        },
        Op::Div(a,b)=>{
            let d=num(regs,*b)?;
            if d==0 {return Err(VmError::Arithmetic);}
            Value::U32(num(regs,*a)?/d)
        },
        Op::EqU32(a,b)=>Value::Bool(num(regs,*a)?==num(regs,*b)?),
        Op::EqBytes(a,b)=>Value::Bool(bytes(regs,*a)?==bytes(regs,*b)?),
        Op::Len(a)=>Value::U32(bytes(regs,*a)?.len() as u32),
        Op::ByteAt(a,i)=>Value::U32(*bytes(regs,*a)?.get(num(regs,*i)? as usize)
            .ok_or(VmError::Range)? as u32),
        Op::FindByteStrided(a,start,stride,count,wanted)=>{
            let raw=bytes(regs,*a)?;
            let start=num(regs,*start)?;
            let stride=num(regs,*stride)?;
            let count=num(regs,*count)?;
            let wanted=num(regs,*wanted)?;
            if stride==0||!(1..=1024).contains(&count)||wanted>255{return Err(VmError::Range);}
            let last=(count-1).checked_mul(stride).and_then(|n|start.checked_add(n)).ok_or(VmError::Range)?;
            if last as usize>=raw.len(){return Err(VmError::Range);}
            let mut found=u32::MAX;
            for i in 0..count{
                let at=start+i*stride;
                if raw[at as usize]==wanted as u8&&found==u32::MAX{found=at;}
            }
            Value::U32(found)
        },
        Op::Slice(a,start,len)=>{
            let raw=bytes(regs,*a)?;
            let s=num(regs,*start)? as usize;
            let l=num(regs,*len)? as usize;
            let end=s.checked_add(l).ok_or(VmError::Range)?;
            Value::Bytes(raw.get(s..end).ok_or(VmError::Range)?.to_vec())
        },
        Op::Concat(a,b)=>{
            let x=bytes(regs,*a)?;
            let y=bytes(regs,*b)?;
            if x.len().saturating_add(y.len())>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            let mut out=x.to_vec();
            out.extend_from_slice(y);
            Value::Bytes(out)
        },
        Op::Concat4(a,b,c,d)=>{
            let parts=[bytes(regs,*a)?,bytes(regs,*b)?,bytes(regs,*c)?,bytes(regs,*d)?];
            let len=parts.iter().map(|v|v.len()).sum::<usize>();
            if len>MAX_VALUE_BYTES{return Err(VmError::OutputTooLarge);}
            let mut out=Vec::with_capacity(len);
            for part in parts{out.extend_from_slice(part);}
            Value::Bytes(out)
        },
        Op::XorFold(a)=>Value::U32(bytes(regs,*a)?.iter().fold(0u32,|acc,&v|acc ^ u32::from(v))),
        Op::PackU16Le(a)=>{
            let value=num(regs,*a)?;
            if value>u16::MAX as u32 {return Err(VmError::Range);}
            Value::Bytes((value as u16).to_le_bytes().to_vec())
        },
        Op::PackU16Be(a)=>{
            let value=num(regs,*a)?;
            if value>u16::MAX as u32 {return Err(VmError::Range);}
            Value::Bytes((value as u16).to_be_bytes().to_vec())
        },
        Op::TlvEncode(tag,payload)=>{
            let t=num(regs,*tag)?;
            let value=bytes(regs,*payload)?;
            if t>255 || value.len()>u16::MAX as usize ||
                value.len().saturating_add(3)>MAX_VALUE_BYTES {
                return Err(VmError::Range);
            }
            let mut out=Vec::with_capacity(value.len()+3);
            out.push(t as u8);
            out.extend_from_slice(&(value.len() as u16).to_be_bytes());
            out.extend_from_slice(value);
            Value::Bytes(out)
        },
        Op::TlvLookup(source,tag)=>{
            let raw=bytes(regs,*source)?;
            let wanted=num(regs,*tag)?;
            if wanted>255 {return Err(VmError::Range);}
            let mut at=0usize;
            let mut answer=None;
            while at<raw.len(){
                if raw.len()-at<3 {return Err(VmError::InvalidInput);}
                let n=u16::from_be_bytes([raw[at+1],raw[at+2]]) as usize;
                let end=(at+3).checked_add(n).ok_or(VmError::Range)?;
                if end>raw.len() {return Err(VmError::InvalidInput);}
                if raw[at]==wanted as u8 {
                    if answer.is_some(){return Err(VmError::InvalidInput);}
                    answer=Some(raw[at+3..end].to_vec());
                }
                at=end;
            }
            Value::Bytes(answer.ok_or(VmError::InvalidInput)?)
        },
        Op::TlvMatchesOrder(source,order)=>{
            let raw=bytes(regs,*source)?;
            let tags=bytes(regs,*order)?;
            let mut at=0usize;
            let mut n=0usize;
            let mut seen=[false;256];
            let mut valid=tags.len()<=256;
            while valid && at<raw.len(){
                if raw.len()-at<3 || n>=tags.len(){valid=false;break;}
                let tag=raw[at];
                if tag!=tags[n] || seen[usize::from(tag)] {
                    valid=false;
                    break;
                }
                seen[usize::from(tag)]=true;
                let len=u16::from_be_bytes([raw[at+1],raw[at+2]]) as usize;
                if len>raw.len()-(at+3){valid=false;break;}
                at+=3+len;
                n+=1;
            }
            Value::Bool(valid && at==raw.len() && n==tags.len())
        },
        Op::TlvReorder(source,order)=>{
            let raw=bytes(regs,*source)?;
            let desired=bytes(regs,*order)?;
            if desired.len()>256 {return Err(VmError::InvalidInput);}
            let mut at=0usize;
            let mut fields=std::collections::BTreeMap::<u8,Vec<u8>>::new();
            while at<raw.len(){
                if raw.len()-at<3 {return Err(VmError::InvalidInput);}
                let n=u16::from_be_bytes([raw[at+1],raw[at+2]]) as usize;
                let end=(at+3).checked_add(n).ok_or(VmError::Range)?;
                if end>raw.len() {return Err(VmError::InvalidInput);}
                if fields.insert(raw[at],raw[at..end].to_vec()).is_some(){
                    return Err(VmError::InvalidInput);
                }
                at=end;
            }
            if fields.len()!=desired.len(){return Err(VmError::InvalidInput);}
            let mut result=Vec::with_capacity(raw.len());
            for tag in desired {
                let part=fields.remove(tag).ok_or(VmError::InvalidInput)?;
                result.extend(part);
            }
            if result.len()>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            Value::Bytes(result)
        },
        Op::TlvDecode(source)=>{
            let wire=bytes(regs,*source)?;
            let mut at=0usize;
            let mut fields=Vec::<serde_json::Value>::new();
            while at<wire.len(){
                if wire.len()-at<3 {return Err(VmError::InvalidInput);}
                let length=u16::from_be_bytes([wire[at+1],wire[at+2]]) as usize;
                let start=at+3;
                let end=start.checked_add(length).ok_or(VmError::Range)?;
                if end>wire.len() || fields.len()>=256 {
                    return Err(VmError::InvalidInput);
                }
                fields.push(serde_json::json!({
                    "tag":wire[at] as u32, "value":wire[start..end]
                }));
                at=end;
            }
            let encoded=canonical_bytes(&fields);
            if encoded.len()>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            Value::Bytes(encoded)
        },
        Op::ByteStuffEncode(a,marker,escape,mask)=>{
            let m=num(regs,*marker)?;
            let e=num(regs,*escape)?;
            let x=num(regs,*mask)?;
            if m>255 || e>255 || x>255 || m==e || x==0 {
                return Err(VmError::Range);
            }
            let mut out=Vec::new();
            for &b in bytes(regs,*a)? {
                if b==m as u8 || b==e as u8 {
                    out.extend_from_slice(&[e as u8,b^(x as u8)]);
                } else {out.push(b);}
                if out.len()>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            }
            Value::Bytes(out)
        },
        Op::ByteStuffDecode(a,marker,escape,mask)=>{
            let m=num(regs,*marker)?;
            let e=num(regs,*escape)?;
            let x=num(regs,*mask)?;
            if m>255 || e>255 || x>255 || m==e || x==0 {
                return Err(VmError::Range);
            }
            let input=bytes(regs,*a)?;
            let mut out=Vec::with_capacity(input.len());
            let mut i=0;
            while i<input.len(){
                let b=input[i];
                if b==m as u8{return Err(VmError::InvalidInput);}
                if b==e as u8 {
                    i+=1;
                    let next=*input.get(i).ok_or(VmError::InvalidInput)?^(x as u8);
                    if next!=m as u8 && next!=e as u8 {
                        return Err(VmError::InvalidInput);
                    }
                    out.push(next);
                } else {out.push(b);}
                i+=1;
            }
            Value::Bytes(out)
        },
        Op::PackByte(a)=>{
            let value=num(regs,*a)?;
            if value>255 {return Err(VmError::Range);}
            Value::Bytes(vec![value as u8])
        },
        Op::AppendInstructions(source,name,steps,output)=>{
            let original=bytes(regs,*source)?;
            let block_id=std::str::from_utf8(bytes(regs,*name)?)
                .map_err(|_|VmError::InvalidInput)?;
            let additions:Vec<Instruction>=serde_json::from_slice(bytes(regs,*steps)?)
                .map_err(|_|VmError::InvalidInput)?;
            let final_register=num(regs,*output)?;
            let mut program:Program=serde_json::from_slice(original)
                .map_err(|_|VmError::InvalidInput)?;
            if program.canonical_bytes()!=original || program.validate().is_err(){
                return Err(VmError::InvalidInput);
            }
            let block=program.functions[0].blocks.iter_mut()
                .find(|b|b.id==block_id).ok_or(VmError::InvalidInput)?;
            if !matches!(block.terminator,Terminator::Return{..}){
                return Err(VmError::InvalidInput);
            }
            block.instructions.extend(additions);
            block.terminator=Terminator::Return{value:final_register};
            // Full verification also rejects duplicate register IDs,
            // invalid operands, excessive length, and broken types.
            program.validate().map_err(|_|VmError::InvalidInput)?;
            Value::Bytes(program.canonical_bytes())
        },
        Op::PrependBlocks(source,new_blocks)=>{
            let original=bytes(regs,*source)?;
            let additions:Vec<Block>=serde_json::from_slice(bytes(regs,*new_blocks)?)
                .map_err(|_|VmError::InvalidInput)?;
            if additions.is_empty(){return Err(VmError::InvalidInput);}
            let mut program:Program=serde_json::from_slice(original)
                .map_err(|_|VmError::InvalidInput)?;
            if program.canonical_bytes()!=original || program.validate().is_err(){
                return Err(VmError::InvalidInput);
            }
            program.functions[0].blocks.splice(0..0,additions);
            program.validate().map_err(|_|VmError::InvalidInput)?;
            Value::Bytes(program.canonical_bytes())
        },
        Op::RewriteOp(source,name,reg,replacement)=>{
            let original=bytes(regs,*source)?;
            let block_id=std::str::from_utf8(bytes(regs,*name)?)
                .map_err(|_|VmError::InvalidInput)?;
            let reg=num(regs,*reg)?;
            let next_op:Op=serde_json::from_slice(bytes(regs,*replacement)?)
                .map_err(|_|VmError::InvalidInput)?;
            let mut program:Program=serde_json::from_slice(original)
                .map_err(|_|VmError::InvalidInput)?;
            if program.canonical_bytes()!=original || program.validate().is_err(){
                return Err(VmError::InvalidInput);
            }
            let block=program.functions[0].blocks.iter_mut()
                .find(|b|b.id==block_id).ok_or(VmError::InvalidInput)?;
            let instruction=block.instructions.iter_mut().find(|i|i.id==reg)
                .ok_or(VmError::InvalidInput)?;
            instruction.op=next_op;
            program.validate().map_err(|_|VmError::InvalidInput)?;
            Value::Bytes(program.canonical_bytes())
        },
        Op::JsonIndex(source,index)=>{
            let raw=bytes(regs,*source)?;
            let data:serde_json::Value=serde_json::from_slice(raw)
                .map_err(|_|VmError::InvalidInput)?;
            let index=num(regs,*index)? as usize;
            let item=data.as_array().and_then(|list|list.get(index))
                .ok_or(VmError::InvalidInput)?;
            Value::Bytes(canonical_bytes(item))
        },
        Op::ReplaceByte(a,index,byte)=>{
            let mut data=bytes(regs,*a)?.to_vec();
            let index=num(regs,*index)? as usize;
            let value=num(regs,*byte)?;
            if value>255 {return Err(VmError::Range);}
            *data.get_mut(index).ok_or(VmError::Range)?=value as u8;
            Value::Bytes(data)
        },
        Op::JsonFieldBytes(source,field)=>{
            let value=json_field(regs,*source,*field)?;
            let serde_json::Value::Array(items)=value else {return Err(VmError::InvalidInput);};
            if items.len()>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            let result=items.into_iter().map(|v|{
                v.as_u64().filter(|n|*n<=255).map(|n|n as u8)
                    .ok_or(VmError::InvalidInput)
            }).collect::<Result<Vec<u8>,VmError>>()?;
            Value::Bytes(result)
        },
        Op::JsonFieldJson(source,field)=>{
            let value=json_field(regs,*source,*field)?;
            Value::Bytes(canonical_bytes(&value))
        },
        Op::JsonFieldU32(source,field)=>{
            let value=json_field(regs,*source,*field)?;
            let n=value.as_u64().ok_or(VmError::InvalidInput)?;
            Value::U32(u32::try_from(n).map_err(|_|VmError::Range)?)
        },
        Op::JsonFieldString(source,field)=>{
            let value=json_field(regs,*source,*field)?;
            let serde_json::Value::String(text)=value else {return Err(VmError::InvalidInput);};
            if text.len()>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            Value::Bytes(text.into_bytes())
        },
        Op::Sha256(a)=>Value::Bytes(Sha256::digest(bytes(regs,*a)?).to_vec()),
        Op::HexEncode(a)=>{
            let input=bytes(regs,*a)?;
            if input.len().saturating_mul(2)>MAX_VALUE_BYTES {return Err(VmError::OutputTooLarge);}
            let mut out=Vec::with_capacity(input.len()*2);
            for b in input {out.extend_from_slice(format!("{b:02x}").as_bytes());}
            Value::Bytes(out)
        },
    })
}
pub(super) fn gas_cost(op:&Op,regs:&BTreeMap<u32,Value>)->Result<u64,VmError>{
    // Fixed debit per requested probe, including missing or early hit.
    if let Op::FindByteStrided(_,_,_,count,_)=op{
        return Ok(1+u64::from(num(regs,*count)?.min(1024)));
    }
    let len = match op {
        Op::ConstBytes{hex} => hex.len()/2,
        Op::Concat(a,b) => bytes(regs,*a)?.len().saturating_add(bytes(regs,*b)?.len()),
        Op::Concat4(a,b,c,d)=>[bytes(regs,*a)?,bytes(regs,*b)?,bytes(regs,*c)?,bytes(regs,*d)?]
            .iter().map(|v|v.len()).sum::<usize>(),
        Op::Slice(_,_,len)=>num(regs,*len)? as usize,
        Op::Sha256(a)=>bytes(regs,*a)?.len(),
        Op::HexEncode(a)=>bytes(regs,*a)?.len().saturating_mul(2),
        Op::XorFold(a)=>bytes(regs,*a)?.len(),
        Op::JsonIndex(a,_)|Op::ReplaceByte(a,_,_)=>bytes(regs,*a)?.len(),
        Op::TlvDecode(a)=>bytes(regs,*a)?.len().saturating_mul(8),
        Op::TlvLookup(a,_)=>bytes(regs,*a)?.len().saturating_mul(2),
        Op::TlvReorder(a,b)|Op::TlvMatchesOrder(a,b)=>
            bytes(regs,*a)?.len().saturating_mul(2)
                .saturating_add(bytes(regs,*b)?.len()),
        Op::TlvEncode(_,a)=>bytes(regs,*a)?.len().saturating_add(3),
        Op::ByteStuffEncode(a,_,_,_)=>bytes(regs,*a)?.len().saturating_mul(2),
        Op::ByteStuffDecode(a,_,_,_)=>bytes(regs,*a)?.len(),
        Op::AppendInstructions(a,b,c,_)=>bytes(regs,*a)?.len().saturating_mul(3)
            .saturating_add(bytes(regs,*b)?.len())
            .saturating_add(bytes(regs,*c)?.len()),
        Op::PrependBlocks(a,b)=>bytes(regs,*a)?.len().saturating_mul(3)
            .saturating_add(bytes(regs,*b)?.len()),
        Op::RewriteOp(a,b,_,d)=>bytes(regs,*a)?.len().saturating_mul(3)
            .saturating_add(bytes(regs,*b)?.len())
            .saturating_add(bytes(regs,*d)?.len()),
        Op::JsonFieldBytes(a,b)|Op::JsonFieldString(a,b)|Op::JsonFieldU32(a,b)|Op::JsonFieldJson(a,b)=>
            bytes(regs,*a)?.len().saturating_add(bytes(regs,*b)?.len()),
        _=>0,
    };
    Ok((if matches!(op,Op::Sha256(_)){10}else{1}) + (len as u64).saturating_add(15)/16)
}
