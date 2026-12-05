//! S44 native causal controls for an active P2 VM.
#![forbid(unsafe_code)]
use ocee_organism_seeds::{
    s44_outcome_wait::{s44_p2_causal_wait_consumer,s44_outcome_aware_root},
    s45_scoped_result_wait::{s45_p2_scoped_result_wait,s45_scoped_result_root},
    s40_dropped_recovery::s40_p1_consumer,
    s43b_active_receipts::REQUEST_KEY_PREFIX,
    s33_adaptive_depth::DEPTH_TASK,
    s32_composite_b_operand::REMOTE_VALUES,
};
use ocee_organism_vm::{Program,Value};
use ocee_protocol_sim::{Family,Operation,fold32};
use ocee_world_kernel::{Action,Code,Config,NodeId,Object,TransformExample,
    TransformTask,World,RequestOutcome,RequestState,ORGANISM_ID,hidden_compose};


// Study groups share fixtures and retain the original Cargo test names.
include!("s44_uncertain_outcome/uncertain_outcome.rs");
include!("s44_uncertain_outcome/scoped_delay.rs");
include!("s44_uncertain_outcome/holdout_and_genesis.rs");
include!("s44_uncertain_outcome/route_selection.rs");
include!("s44_uncertain_outcome/semantic_disagreement.rs");
include!("s44_uncertain_outcome/zero_anchor_and_metamorphic.rs");
include!("s44_uncertain_outcome/two_coordinate.rs");
include!("s44_uncertain_outcome/exact_checker.rs");
