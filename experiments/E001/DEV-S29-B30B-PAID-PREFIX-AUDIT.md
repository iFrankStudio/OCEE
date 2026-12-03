# DEV S29 B30b — matched paid-prefix causal audit (post hoc)

Source: archived native [B30b log](./evidence/B30b-ready-choice-native.txt), [run 47048912691](https://github.com/iFrankStudio/OCEE/actions/runs/47048912691), root commit 111e92e. This is an offline reconstruction of already accepted native trajectories, **not a new native experiment**. All 48 distinct rows and conservation identities checked. Compare mode2 high price vs mode1 equal-menu first at the same number of completed tasks, using each actual recorded settlement ID and frozen price schedule (even ID mean−80, odd mean+80). Let D(n) be the difference of cumulative gross settlement credit at paid prefix n. Do not equate equal-count prefixes to equal ticks, or gross D to actual spendable reserve; within-tick debit/credit and refusal require native measurements.

| Cell rows/version/arrival/mean | Paid in both menu arms | Positive-credit episodes | Max gross D (A) | Longest positive run (settlements) | High-menu minus FIFO fee if both full (A) |
|---|---:|---:|---:|---:|---:|
| 16/STABLE/JITTER/160 | 24 | 0 | 0 | 0 | 654 |
| 16/STABLE/JITTER/200 | 24 | 0 | 0 | 0 | 654 |
| 16/STABLE/CLUSTER/160 | 24 | 6 | 160 | 1 | 968 |
| 16/STABLE/CLUSTER/200 | 24 | 6 | 160 | 1 | 968 |
| 16/IRREGULAR/JITTER/160 | 24 | 0 | 0 | 0 | 654 |
| 16/IRREGULAR/JITTER/200 | 24 | 0 | 0 | 0 | 654 |
| 16/IRREGULAR/CLUSTER/160 | 24 | 5 | 160 | 1 | 884 |
| 16/IRREGULAR/CLUSTER/200 | 24 | 5 | 160 | 1 | 884 |
| 64/STABLE/JITTER/160 | 24 | 0 | 0 | 0 | 654 |
| 64/STABLE/JITTER/200 | 24 | 0 | 0 | 0 | 654 |
| 64/STABLE/CLUSTER/160 | 24 | 6 | 160 | 1 | 968 |
| 64/STABLE/CLUSTER/200 | 24 | 6 | 160 | 1 | 968 |
| 64/IRREGULAR/JITTER/160 | 3 | 0 | 0 | 0 | NA |
| 64/IRREGULAR/JITTER/200 | 3 | 0 | 0 | 0 | NA |
| 64/IRREGULAR/CLUSTER/160 | 3 | 1 | 160 | 1 | NA |
| 64/IRREGULAR/CLUSTER/200 | 3 | 1 | 160 | 1 | NA |

All 36 actual second settlements create exactly 36 one-settlement positive episodes of 160 A, followed by a return to D=0 on the next successful settlement. D never negative and D=0 at each observed censor/horizon. No JITTER trajectory has an actual high-second selection. All 16 menu-pairs have exactly the same final count, step, realized credit, lifecycle fee, final earned reserve and epoch earned series. Thus the observed B30b choice effects are transient gross-credit timing, not sustained net value; the raw native traces alone do not establish whether intermediate spendable reserve rose by the same amount. In common complete FIFO comparisons the full-lifecycle extra cost remains 654–968 A. Censored costs not compared.

## B31 interpretation gate (before result)

Native [run 47049865847](https://github.com/iFrankStudio/OCEE/actions/runs/47049865847) @2278e0c is the frozen first-pair liquidity-cliff challenge. It was in progress when this audit was prepared. Do not change its fixtures or policy parameters. Use its actual first_pair_trace, first_pair_min_A, settlement_steps, settle_before_A, settle_after_A, first refusal and full ledger, not D alone. A genuine rescued paid prefix requires high mode to cross an observed refusal in equal-menu mode1 on FIRST_LOW; a gain that also beats mode0 strong FIFO is distinct. FIRST_HIGH should be checked as a mechanism control, not assumed equal a priori. Report incomplete or negative evidence. No new threshold sweep or retrospective claim of blind validation. A one-settlement credit increase that fails to fund additional correct production does not establish economic benefit. If no rescue under the frozen challenge, archive this narrow price-priority strategy and reassess which production opportunities differ in *cost* as well as income rather than manufacture a favorable fee or capital grid. G0 GO/G1,G2 NO-GO.
