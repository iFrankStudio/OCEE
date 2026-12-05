//! OCEE-0 P2: deterministic, capability-free, typed program VM.
//! The VM emits intents; it never performs a world action or selects a candidate.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod program;
mod execution;
mod continuation;

pub const MAX_PROGRAM_BYTES: usize = 64 * 1024;
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 1024;
pub const MAX_BLOCKS: usize = 128;
pub const MAX_INSTRUCTIONS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Type { Bool, U32, Bytes }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value { Bool(bool), U32(u32), Bytes(Vec<u8>) }
impl Value {
    fn kind(&self) -> Type {
        match self { Self::Bool(_) => Type::Bool, Self::U32(_) => Type::U32, Self::Bytes(_) => Type::Bytes }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldCall { Observe, Read, ReadBinary, Write, WriteIndexed, PublishTool, ReclaimVersion, IndexVersionRefs, ReclaimIndexedVersion, Send, Receive, Exec, Probe, VerifyProbe, RenewProbe, ArmTaskFence, FenceStatus, RestartRoot, FenceStatusFor, RestartRootFor, RequestOutcomeFor, ConfirmResponseFor, WaitLocal, ReadMetered }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param { pub id: u32, pub ty: Type }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruction { pub id: u32, pub op: Op }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    ConstU32(u32), ConstBool(bool), ConstBytes { hex: String },
    Add(u32,u32), Sub(u32,u32), Xor(u32,u32), And(u32,u32), Mod(u32,u32), Div(u32,u32),
    EqU32(u32,u32), EqBytes(u32,u32),
    Len(u32), ByteAt(u32,u32), Slice(u32,u32,u32), Concat(u32,u32),
    /// Generic bounded byte search: source, start, stride, count, wanted.
    /// First matching absolute offset or u32::MAX; all probes charged.
    FindByteStrided(u32,u32,u32,u32,u32),
    // Generic bounded single-copy concatenation of four byte vectors.
    Concat4(u32,u32,u32,u32),
    Sha256(u32), HexEncode(u32),
    /// Read a JSON object's named field; the field must be an array of bytes.
    JsonFieldBytes(u32,u32),
    /// Read a JSON object's named string field as UTF-8 bytes.
    JsonFieldString(u32,u32),
    /// Extract a non-negative JSON integer within the U32 range.
    JsonFieldU32(u32,u32),
    /// Return any JSON object's named member as canonical serialized JSON bytes.
    JsonFieldJson(u32,u32),
    /// Generic array indexing: emits canonical JSON bytes for the selected value.
    JsonIndex(u32,u32),
    /// Copy a byte vector while replacing a single byte at the given index.
    ReplaceByte(u32,u32,u32),
    /// Generic byte-vector XOR reduction, not protocol-specific.
    XorFold(u32),
    /// Pack the low 8 bits of U32 as a one-byte vector.
    PackByte(u32),
    /// Pack a bounded integer into two little-endian bytes.
    PackU16Le(u32),
    /// Encode/decode generic two-byte stuffing for reserved marker/escape
    /// with an XOR mask; all four operands are explicit VM values.
    ByteStuffEncode(u32,u32,u32,u32), ByteStuffDecode(u32,u32,u32,u32),
    PackU16Be(u32),
    /// Generic big-endian length-tag-value codecs, not protocol role inference.
    TlvEncode(u32,u32), TlvDecode(u32),
    /// Generic TLV tag search and physical-order permutation; all tags
    /// are organism-supplied data, not special protocol constants.
    TlvLookup(u32,u32), TlvReorder(u32,u32),
    /// Total, metered TLV shape preflight on untrusted bytes. Returns Bool
    /// rather than trapping on truncation, duplicates or unexpected tags.
    /// The expected tag order is supplied by the organism, never by the VM.
    TlvMatchesOrder(u32,u32),
    /// Generic validated graph edit: program JSON, block name, register id, new Op JSON.
    /// It changes executable structure; selection/fitness remain organism decisions.
    RewriteOp(u32,u32,u32,u32),
    /// Prepend a list of arbitrary serialized blocks; full graph revalidated.
    /// This can introduce branches/guards but cannot bypass VM static checks.
    PrependBlocks(u32,u32),
    /// Extend one existing Return block by appended typed instructions
    /// and change its return register. Input is a canonical Program,
    /// block name, JSON Vec<Instruction>, and U32 register to return.
    /// Every intermediate program must pass full static validation; no
    /// privileged action or remote service is exposed by this editor.
    AppendInstructions(u32,u32,u32,u32),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terminator {
    Return { value: u32 },
    Jump { target: String, args: Vec<u32> },
    Branch { condition: u32, if_true: String, true_args: Vec<u32>,
             if_false: String, false_args: Vec<u32> },
    /// A statically bounded loop header; the counter persists in Continuation.
    /// Only cycles passing through bounded headers are admitted by the verifier.
    RepeatBounded { limit: u32, body: String, body_args: Vec<u32>,
                    done: String, done_args: Vec<u32> },
    /// Per-scope local bound AND an aggregate bound across all changing scopes.
    /// Both counters persist across yields and snapshots.
    RepeatScoped { limit: u32, aggregate_limit: u32, scope: u32,
                   body: String, body_args: Vec<u32>,
                   done: String, done_args: Vec<u32> },
    // The target block receives next_args followed by one Bytes feedback parameter.
    Yield { call: WorldCall, args: Vec<u32>, next: String, next_args: Vec<u32> },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub params: Vec<Param>,
    pub instructions: Vec<Instruction>,
    pub terminator: Terminator,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub args: Vec<Type>,
    pub returns: Type,
    pub blocks: Vec<Block>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub format_version: u32,
    pub entry_function: String,
    pub functions: Vec<Function>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VmError {
    InvalidProgram(String), InvalidInput, Arithmetic, Range, Gas,
    OutputTooLarge, SideEffect, MissingFeedback, Finished,
}

fn bad(msg: impl Into<String>) -> VmError { VmError::InvalidProgram(msg.into()) }

fn decode_hex(hex: &str) -> Result<Vec<u8>, VmError> {
    if hex.len() % 2 != 0 || hex.len() > MAX_VALUE_BYTES * 2
        || !hex.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return Err(bad("byte literal must be bounded, even-length lowercase hex"));
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i+2],16)
        .map_err(|_|bad("invalid hex"))).collect()
}
fn canonical_bytes<T: Serialize>(value: &T) -> Vec<u8> {
    // serde_json::Value maps sort object keys unless the preserve_order feature is enabled.
    let val = serde_json::to_value(value).expect("serializable");
    serde_json::to_vec(&val).expect("serializable")
}
fn sha(bytes: &[u8]) -> String {
    let h=Sha256::digest(bytes);
    h.iter().map(|v| format!("{v:02x}")).collect::<String>()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal { U32(u32), Bool(bool), Bytes(String) }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuation {
    pub program_hash: String,
    pub block: String,
    pub pc: usize,
    pub registers: BTreeMap<u32,Value>,
    pub awaiting: Option<AwaitFeedback>,
    #[serde(default)]
    pub loop_counters: BTreeMap<String,u32>,
    pub finished: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwaitFeedback { pub next: String, pub forwarded: Vec<Value> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SliceResult {
    Returned { output: Value, gas_used: u64 },
    Yielded { call: WorldCall, args: Vec<Value>, gas_used: u64 },
    Exhausted { gas_used: u64 },
    Faulted { error: VmError, gas_used: u64 },
}

/// Explicit isolated EXEC: no world I/O, including READ/SEND/WRITE.
/// It runs only finite pure programs. Persistent state remains with the caller.
pub fn run_isolated(program:&Program,input:Vec<u8>,limit:u64)
    ->Result<(Value,u64),VmError> {
    let mut cont=Continuation::start(program,input)?;
    let mut used=0;
    match cont.resume(program,None,limit)? {
        SliceResult::Returned{output,gas_used}=>{used+=gas_used;Ok((output,used))},
        SliceResult::Yielded{..}=>Err(VmError::SideEffect),
        SliceResult::Exhausted{..}=>Err(VmError::Gas),
        SliceResult::Faulted{error,..}=>Err(error),
    }
}

#[cfg(test)]
mod tests;
