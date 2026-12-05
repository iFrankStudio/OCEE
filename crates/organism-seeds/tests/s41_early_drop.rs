//! S41: early paid failure check on the first truly Empty RECEIVE versus
//! the S40 128-poll timeout, and lifetime-prefix cleanup with unlisted
//! newly minted derived records. Independent real C/B causal checks.
use ocee_organism_seeds::{
    s36_active_probe::{s36_active_probe_root,
        s36_no_probe_control,s36_probe_bank_root,EVIDENCE},
    s37_evidence_guard::s37_verified_probe_root,
    s38_task_recovery::{s38_task_recovery_root,s38_no_renew_control},
    s39_task_fenced_remote::s39_task_fenced_remote_root,
    s40_dropped_recovery::{s40_dropped_recovery_root,
        s40_p1_consumer,s40_p2_recovery_consumer},
    s41_early_drop::{s41_early_drop_root,s41_p2_early_drop_consumer},
    s33_adaptive_depth::DEPTH_TASK,
    s32_composite_b_operand::{
        s32_p1_composite_consumer,s32_p2_composite_consumer,REMOTE_VALUES},
    s30_composed_transfer::REGISTRY,
    s31_causal_remote::PREPARED_COUNT,
};
use ocee_organism_vm::{Program,Value};
use ocee_protocol_sim::{Family,Operation,fold32};
use ocee_world_kernel::{
    Action,Code,Config,NodeId,Object,TransformExample,TransformTask,
    World,ORGANISM_ID,hidden_compose,
};

// Preserve the existing integration target and historical test names.
include!("s41_early_drop/probe_fixtures.rs");
include!("s41_early_drop/drop_recovery.rs");
include!("s41_early_drop/early_drop_and_receipts.rs");
include!("s41_early_drop/active_confirmation.rs");
