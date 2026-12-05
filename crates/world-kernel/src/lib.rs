//! OCEE-0 P1: deterministic state transition engine.
//!
//! A caller supplies one external action (or driver NOOP) per tick.
//! No organism VM, protocol interpreter, or real network is present in P1.
//! The runner is NOT an autonomous agent and these tests are NOT E001 results.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ocee_protocol_sim::{Family, ParseError, Service, ServiceOutput};

mod lifecycle;
mod transport;
mod resources;
mod public_environment;
mod request_provenance;
mod actions;

mod program_host;
mod local_wait;
mod transform_escrow;
pub use transform_escrow::TransformEscrow;
mod table_escrow;
pub use table_escrow::{TableDemand,TableSource,TableEscrow};

pub const ORGANISM_ID: u64 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum NodeId { A, B, C }

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub epoch_length: u64,
    pub message_delay: u64,
    pub max_message_bytes: usize,
    pub a_gas_per_epoch: u64,
    pub b_gas_per_epoch: u64,
    pub c_bandwidth_per_epoch: u64,
    pub a_storage_bytes: u64,
    pub b_storage_bytes: u64,
    pub seed: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            epoch_length: 1024, message_delay: 2, max_message_bytes: 1024,
            a_gas_per_epoch: 12_000, b_gas_per_epoch: 50_000,
            c_bandwidth_per_epoch: 64 * 1024,
            a_storage_bytes: 256 * 1024, b_storage_bytes: 512 * 1024,
            seed: 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NodeState {
    pub gas_per_epoch: u64,
    pub gas_available: u64,
    pub storage_capacity: u64,
    pub bandwidth_per_epoch: u64,
    pub bandwidth_available: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub owner: u64,
    pub version: u64,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OrganismHostState {
    pub id: u64,
    pub home: NodeId,
    pub storage_used: u64,
    pub active_program_hash: Option<String>,
    pub vm_continuation: Option<ocee_organism_vm::Continuation>,
    pub pending_feedback: Option<Vec<u8>>,
    pub last_return: Option<ocee_organism_vm::Value>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub local_wait: Option<local_wait::LocalWait>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub actor: u64,
    pub source: NodeId,
    pub destination: NodeId,
    pub bytes: Vec<u8>,
    pub sent_step: u64,
    pub deliver_step: u64,
    pub sequence_no: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum EventKind {
    ResourceChange { node: NodeId, gas_per_epoch: u64 },
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScheduledEvent {
    pub due_step: u64,
    pub priority: i32,
    pub sequence_no: u64,
    pub kind: EventKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorldState {
    pub schema_version: u32,
    pub step: u64,
    pub last_granted_epoch: Option<u64>,
    pub rng_state: u64,
    pub config: Config,
    pub nodes: BTreeMap<NodeId, NodeState>,
    pub organisms: BTreeMap<u64, OrganismHostState>,
    pub objects: BTreeMap<String, Object>,
    /// Kernel-certified, paid reference summary. Invalidated on any
    /// real-world object/transport/root mutation; never organism-writable.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub version_ref_index:Option<VersionRefIndex>,
    /// Optional finite, independently endowed development payer.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub transform_escrow:Option<TransformEscrow>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub table_escrow:Option<TableEscrow>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) local_wait_enabled:Option<bool>,
    pub mailboxes: BTreeMap<NodeId, Vec<Message>>,
    pub pending_deliveries: Vec<Message>,
    pub events: Vec<ScheduledEvent>,
    pub next_sequence: u64,
    pub protocol_service: Option<Service>,
    pub service_events: Vec<ServiceEvent>,
    /// S36 development-only interactive oracle budget. Persisted for replay.
    /// Older snapshots default to zero; unqueried world hashes stay stable.
    #[serde(default,skip_serializing_if="probe_count_is_zero")]
    pub probe_count: u32,
    /// Kernel-held provenance for the latest successful development query.
    /// Not writable via organism /self/ storage or visible through Read.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub probe_record: Option<ProbeRecord>,
    /// One narrowly-authorized second probe on a task revision. The
    /// renewed hash is immutable for this world and persisted in snapshots.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub probe_renewed_for: Option<String>,
    /// S39: a task version fence created by an organism using a genuinely
    /// issued environment receipt. Only the kernel can establish a fence.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub task_fences: BTreeMap<u64,String>,
    /// Each pending C message carries an independent version requirement.
    /// The kernel checks it again at service consumption, not only SEND.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub guarded_sends: BTreeMap<u64,String>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub fence_drops: Vec<TaskFenceDrop>,
    /// S42A: most recent successful guarded C request per actor, persisted
    /// so stale drops cannot authorize recovery of a newer in-flight send.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub last_guarded_send:BTreeMap<u64,u64>,
    /// S40: frozen first active root for one guarded, audited recovery.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub initial_root_hash:Option<String>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub guarded_restarts:BTreeMap<u64,u32>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VersionRefIndex {
    pub actor:u64,
    pub active_hash:Option<String>,
    pub installed:BTreeSet<String>,
    pub referenced:BTreeSet<String>,
    pub scanned_bytes:u64,
    pub built_step:u64,
    /// Paid full-scan, kernel-owned per-object source memberships.
    /// None denotes an older certificate that cannot authorize delta writes.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub object_refs:Option<BTreeMap<String,BTreeSet<String>>>,
    /// All transport refs are retained until another full scan; any SEND,
    /// RECEIVE, service mutation or message delivery invalidates the index.
    #[serde(default,skip_serializing_if="BTreeSet::is_empty")]
    pub transport_refs:BTreeSet<String>,
}
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct TaskFenceDrop {
    pub message_id:u64,
    pub actor:u64,
    pub step:u64,
    pub expected_hash:String,
    pub observed_hash:Option<String>,
}

fn probe_count_is_zero(count:&u32)->bool{*count==0}
fn credit_is_zero(amount:&u64)->bool{*amount==0}

/// Exact environment task bytes and exact issued receipt are bound together.
/// This is an in-kernel provenance guard, NOT a cryptographic public proof.
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct ProbeRecord {
    pub task_hash: String,
    pub receipt: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ServiceEvent {
    pub step: u64,
    pub request_message_id: u64,
    pub b_gas_charged: u64,
    pub response_message_id: u64,
    pub diagnostic: Option<ParseError>,
    /// S43A.2: immutable hash of the exact kernel-produced full Message.
    /// Old snapshot entries without the hash cannot authorize a new reply
    /// confirmation; they remain readable for historical accounting.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub response_message_hash: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TransportDiagnostic {
    pub in_reply_to_message_id: u64,
    pub code: ParseError,
}

/// S43A: epistemic, request-scoped state derived from kernel-owned events.
/// "CommittedB" means B gas was actually charged, NOT that the caller
/// received an ACK, or that an application-level RESULT was verified.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RequestState { Unknown, InFlight, Dropped, HandledNoB, CommittedB }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ReplyLocation { InTransit, Mailbox, NotQueued }

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RequestOutcome {
    pub request_id:u64,
    pub state:RequestState,
    #[serde(skip_serializing_if="Option::is_none")]
    pub response_message_id:Option<u64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub b_gas_charged:Option<u64>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub reply_location:Option<ReplyLocation>,
}

/// Confirmation is issued only when a real service response matching the
/// request has actually been returned by an audited RECEIVE to this actor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfirmedReply {
    pub request_id:u64,
    pub response_message_id:u64,
    pub b_gas_charged:u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HelloSample {
    pub published_step: u64,
    pub request: Vec<u8>,
    pub response: Vec<u8>,
}

/// Public workload data, never a prebuilt protocol frame or answer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkItem {
    pub job_id: u32,
    pub operation: String,
    pub count: u16,
    pub values: Vec<u32>,
    pub values_le: Vec<u8>,
    pub answer_schema: String,
}

/// Public input/output examples; hidden rule and held-out answer are excluded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformExample { pub input: Vec<u8>, pub output: u32 }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformTask {
    pub task_id: String,
    pub examples: Vec<TransformExample>,
    pub held_out_input: Vec<u8>,
}

/// S9 development-only external witness, emitted after a real faulty tool
/// execution. Two agreeing labels are informative; absence/disagreement
/// explicitly represents insufficient evidence. Not an E001 evaluator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryWitness {
    pub task_id: String,
    pub input: Vec<u8>,
    pub count: u32,
    pub first: Option<u32>,
    pub second: Option<u32>,
    pub observed_after_step: u64,
    /// Declared source, not a cryptographic authentication proof.
    pub source_id: String,
    /// Bound to the exact registered immutable tool version that was probed.
    pub subject_program_hash: String,
    /// Client-proposed per-probe challenge; only a freshness binding,
    /// not an authenticated statement about origin or correctness.
    #[serde(default)]
    pub probe_challenge: Option<String>,
}

/// Reference semantics available to the world fixture/researcher, never to
/// the running VM. Unlike S6, the empty-input answer varies by world seed.
pub fn hidden_compose_boundary(seed:u64,input:&[u8])->u32 {
    if input.is_empty(){((seed/3)%2) as u32}
    else{hidden_compose(seed,input)}
}

/// Researcher-side reference only; never reachable by organism VM world calls.
/// S5 tests candidate *operator selection*, not discovery of new primitives.
pub fn hidden_transform(seed:u64,input:&[u8])->u32 {
    match seed % 3 {
        0 => input.len() as u32,
        1 => input.iter().fold(0u32,|acc,&b|acc ^ u32::from(b)),
        _ => u32::from(*input.first().unwrap_or(&0)),
    }
}

/// Independent researcher-side S6 composition reference. Not callable from VM.
pub fn hidden_compose(seed:u64,input:&[u8])->u32 {
    let index=(seed%18) as usize;
    let select=|n:usize|match n {
        0=>input.len() as u32,
        1=>input.iter().fold(0u32,|acc,&b|acc ^ u32::from(b)),
        _=>u32::from(*input.first().unwrap_or(&0)),
    };
    let left=select(index%3);
    let right=select((index/3)%3);
    if index<9 {left.wrapping_add(right)}else{left ^ right}
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Observe { actor: u64 },
    Read { actor: u64, key: String },
    Write { actor: u64, key: String, expected_version: Option<u64>, bytes: Vec<u8> },
    /// New explicitly metered, source-aware atomic CAS for normal owned data.
    /// Legacy Write semantics and past cost ledgers remain unchanged.
    WriteIndexed { actor: u64, key: String, expected_version: Option<u64>, bytes: Vec<u8> },
    /// Atomically install one canonical immutable program and CAS-update
    /// one owned /self/tools registry. No version orphan on failure.
    PublishTool {
        actor: u64, registry_key: String, program_bytes: Vec<u8>,
        expected_version: Option<u64>,
    },
    /// A real charged scan creates a kernel-owned, snapshot-persisted
    /// reference certificate (not supplied or edited by the organism).
    IndexVersionRefs { actor:u64 },
    /// Conservatively reuse the still-valid certified summary for
    /// bounded retirement; a stale or missing index fails closed.
    ReclaimIndexedVersion { actor:u64, program_hash:String },
    /// Charged, conservative removal of one unreferenced owned immutable
    /// version. Existing live roots/registries/pending raw-hash refs block.
    ReclaimVersion {actor:u64, program_hash:String},
    Send { actor: u64, destination: NodeId, bytes: Vec<u8> },
    Receive { actor: u64, max_count: usize },
    // P2 only: deliberately not implemented as a fake success in P1.
    Exec { actor: u64, program_hash: String, input: Vec<u8> },
    /// S36 explicit development query against a local labelled task fixture.
    /// Unlike Read, the organism chooses the actual input at runtime.
    Probe { actor: u64, input: Vec<u8> },
    /// Cross-check a /self/ cached probe receipt against the immutable
    /// kernel-held issue record and CURRENT public task fingerprint.
    /// Never returns the hidden label. Validation consumes A resources.
    VerifyProbe { actor: u64, evidence: Vec<u8> },
    /// S38: authorize one extra paid query for the exact allowed v2 task.
    /// A genuine previously issued old receipt is mandatory.
    RenewProbe { actor: u64, evidence: Vec<u8> },
    /// S39: bind this actor's subsequent C sends to the task fingerprint
    /// that issued this actual receipt; must match the current task.
    ArmTaskFence { actor: u64, evidence: Vec<u8> },
    /// S40: scoped view of this actor's actually dropped remote C message.
    FenceStatus {actor:u64},
    /// One-shot request by the VM, not an automatic kernel retry.
    RestartRoot {actor:u64},
    /// S42B: organism-supplied exact u64 ID from the real SEND receipt.
    /// These calls cannot use actor-level "latest request" fallback.
    FenceStatusFor {actor:u64,request_id:u64},
    RestartRootFor {actor:u64,request_id:u64},
    /// S43A: paid epistemic query. Unknown is NOT proof of failure.
    RequestOutcomeFor {actor:u64,request_id:u64},
    /// S43A: bind the exact received Message JSON to kernel service
    /// request/response correspondence and an actual audited RECEIVE.
    ConfirmResponseFor {actor:u64,request_id:u64,reply:Vec<u8>},
    /// B21 active-only bounded local wait; never an isolated EXEC or driver primitive.
    WaitLocal {actor:u64,mode:u32,key:String,duration:u32},
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Code {
    Ok, Denied, NotFound, Conflict, Quota, Gas, Bandwidth,
    Empty, BadRequest, Unsupported, InvalidCode, IsolatedSideEffect,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ActionResult {
    pub code: Code,
    pub payload: Vec<u8>,
    pub gas_charged: u64,
    pub vm_gas_charged: u64,
    pub bandwidth_charged: u64,
    /// Kernel-issued execution step of an attempted isolated EXEC. Absent for
    /// non-executed/gas-refused actions. U32-scoped development receipt;
    /// organisms must abstain if the logical step cannot be represented.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exec_step: Option<u32>,
    /// Actual spendable A transferred from a finite development escrow.
    #[serde(default,skip_serializing_if="credit_is_zero")]
    pub a_credited:u64,
}
impl ActionResult {
    // Explicit read-only compact ABI: status byte, then exact payload on Ok.
    // Stable tags, never Rust enum discriminants. Full fees remain in audit.
    fn binary_read_feedback(&self)->Vec<u8>{
        let tag=match self.code{
            Code::Ok=>0,Code::Denied=>1,Code::NotFound=>2,Code::Conflict=>3,
            Code::Quota=>4,Code::Gas=>5,Code::Bandwidth=>6,Code::Empty=>7,
            Code::BadRequest=>8,Code::Unsupported=>9,Code::InvalidCode=>10,Code::IsolatedSideEffect=>11,
        };
        let mut out=vec![tag];
        if self.code==Code::Ok{out.extend_from_slice(&self.payload);}
        out
    }
    // Opt-in READ receipt. Stable status, two exact u64 LE debits, then
    // identical payload on Ok. No extra action, credit, permission or fee.
    // Never change the legacy binary or JSON encoding.
    fn metered_read_feedback(&self)->Vec<u8>{
        let plain=self.binary_read_feedback();
        let mut out=Vec::with_capacity(plain.len()+16);
        out.push(plain[0]);
        out.extend_from_slice(&self.gas_charged.to_le_bytes());
        out.extend_from_slice(&self.vm_gas_charged.to_le_bytes());
        out.extend_from_slice(&plain[1..]);
        out
    }
    fn fail(code: Code) -> Self {
        Self { code, payload: vec![], gas_charged: 0, vm_gas_charged: 0, bandwidth_charged: 0, exec_step:None,a_credited:0 }
    }
    fn ok(payload: Vec<u8>, gas: u64, bandwidth: u64) -> Self {
        Self { code: Code::Ok, payload, gas_charged: gas, vm_gas_charged: 0, bandwidth_charged: bandwidth, exec_step:None,a_credited:0 }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub step: u64,
    pub action: Option<Action>,
    pub result: ActionResult,
    pub state_hash: String,
    pub previous_record_hash: String,
    pub record_hash: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub state: WorldState,
    pub audit: Vec<AuditRecord>,
}

fn hash_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
fn canonical_hash<T: Serialize>(value: &T) -> String {
    hash_bytes(&serde_json::to_vec(value).expect("serializable world state"))
}

#[cfg(test)]
mod tests;
