//! Conservative, metered version retirement in the actual deterministic world.
//! This validates the explicit reference safety boundary, NOT general GC of
//! encoded unknown pointers or a self-invented organism maintenance policy.
use ocee_organism_seeds::s19_p1_tool::s19_p1_build_and_use_tool;
use ocee_organism_seeds::s23_p2_transfer::s23_p2_remote_tool_transfer;
use ocee_organism_seeds::s29_public_transform::{
    s29_atomic_publish_repair_root,s29_template,REGISTRY,PREDICTION
};
use ocee_organism_vm::{
    Block,Function,Instruction,Op,Param,Program,Terminator,Type,Value,WorldCall
};
use ocee_protocol_sim::Family;
use ocee_world_kernel::{
    Action,Code,Config,NodeId,World,ORGANISM_ID,hidden_transform,TransformTask
};

// Study groups share fixtures and retain the original Cargo test names.
include!("s29_reclaim_version/reclaim_baseline.rs");
include!("s29_reclaim_version/indexed_reclaim.rs");
include!("s29_reclaim_version/feedback_retry.rs");
include!("s29_reclaim_version/versioned_memory.rs");
include!("s29_reclaim_version/certified_write_and_delta.rs");
include!("s29_reclaim_version/catalog_and_budget.rs");
include!("s29_reclaim_version/dry_run_memory.rs");
include!("s29_reclaim_version/lifetime_baseline.rs");
include!("s29_reclaim_version/lifetime_complement_and_quota.rs");
include!("s29_reclaim_version/task_history_and_recovery.rs");
include!("s29_reclaim_version/semantic_and_public_offers.rs");
include!("s29_reclaim_version/bound_receipts.rs");
include!("s29_reclaim_version/paced_perception.rs");
include!("s29_reclaim_version/experience_revision.rs");
include!("s29_reclaim_version/delayed_exploration.rs");
