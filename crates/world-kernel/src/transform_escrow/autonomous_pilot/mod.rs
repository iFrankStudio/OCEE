    use super::*;
    use ocee_organism_vm::{Block,Function,Instruction,Op,Param,Program,Terminator,Type,Value,WorldCall};

// Keep historical test paths and private shared fixtures stable.
include!("earn_spend.rs");
include!("productive_chain.rs");
include!("price_order.rs");
include!("reserve_history.rs");
include!("cost_sampling.rs");
include!("offer_choice.rs");
include!("upgrade_candidates.rs");
include!("artifact_binding.rs");
include!("table_reconstruction.rs");
include!("table_wait.rs");
include!("tool_revision.rs");
include!("commitment_controls.rs");
include!("measured_choice.rs");
include!("observation_transfer.rs");
include!("experience_causality.rs");
include!("experience_refresh.rs");
include!("resource_history.rs");
include!("resource_fulfillment.rs");
include!("turnover_and_payback.rs");
include!("committed_production.rs");
include!("revision_recovery.rs");
include!("wait_matrix.rs");
include!("table_checkpoint.rs");
include!("table_recovery.rs");
include!("continuation_carry.rs");
include!("residency_rent.rs");
include!("version_release_schedule.rs");
include!("version_conditioned_checkpoint.rs");
include!("information_policy.rs");
include!("earned_replacement.rs");
include!("trial_and_choice.rs");
include!("measured_liquidity.rs");
include!("size_and_cost_fit.rs");
include!("cost_features.rs");
include!("paid_quote_policy.rs");
include!("policy_revision.rs");
include!("b38_policy_mutation.rs");
include!("b38_policy_live.rs");
include!("b38_policy_baselines.rs");
include!("b38_policy_handoff.rs");
include!("b38_structural_search.rs");
include!("b38_paid_structural_reuse.rs");
include!("b39_composition_representation.rs");
include!("b39_runtime_compilation.rs");
include!("b39_label_learning.rs");
include!("b39_workload_choice.rs");
include!("b39_measured_workload.rs");
include!("b39_factored_learning.rs");

include!("b39_persistent_revision.rs");

include!("b39_query_choice.rs");

include!("b39_query_partition.rs");

include!("b39_query_rounds.rs");

include!("b39_query_retention.rs");

include!("b39_outside_grammar.rs");

include!("b39_expanded_grammar.rs");

include!("b39_active_recovery.rs");

include!("b39_module_handoff.rs");

include!("b39_union_grammar.rs");
include!("b39_union_baseline.rs");

include!("b39_runtime_expression.rs");

include!("b39_runtime_handoff.rs");

include!("b39_second_depth.rs");

include!("b39_batched_depth.rs");
include!("b39_single_depth_batch.rs");

include!("b39_depth_handoff.rs");

include!("b39_active_challenge.rs");

include!("b39_pair_disagreement.rs");
include!("b39_third_publication.rs");
include!("b39_third_screening.rs");
include!("b39_third_recovery.rs");
include!("b39_third_gate.rs");
include!("b39_gated_third_recovery.rs");
include!("b39_challenge_third.rs");

include!("b39_shared_joint_score.rs");

include!("b39_indexed_third_filter.rs");

include!("b39_runtime_dependency.rs");
mod b39_rule_switch;
mod b39_paid_retry;
mod b39_markets;
mod b39_ledger;
