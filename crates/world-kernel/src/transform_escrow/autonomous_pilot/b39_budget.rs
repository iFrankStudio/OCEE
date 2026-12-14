use super::*;
const STATUS: &str = "/sys/resource-status";

// Compare balance < reserve by testing whether the integer quotient is zero.
fn gate(p: &mut Program, from: &str, target: &str, reserve: u32) {
    let blocks = &mut p.functions[0].blocks;
    let source = blocks.iter_mut().find(|q| q.id == from).unwrap();
    let name = format!("sense_{from}");
    let decide = format!("decide_{from}");
    b39_visit_edges(source, |id, _| {
        if id == target {
            *id = name.clone()
        }
    });
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let i = |id, op| Instruction { id, op };
    blocks.push(Block {
        id: name,
        params: vec![b(0)],
        instructions: vec![i(1, literal(STATUS.as_bytes()))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: decide.clone(),
            next_args: vec![],
        },
    });
    blocks.push(Block {
        id: decide,
        params: vec![b(0)],
        instructions: vec![
            i(1, Op::ConstU32(1)),
            i(2, Op::Len(0)),
            i(3, Op::Sub(2, 1)),
            i(4, Op::Slice(0, 1, 3)),
            i(5, literal(b"a_available")),
            i(6, Op::JsonFieldU32(4, 5)),
            i(7, Op::ConstU32(reserve)),
            i(8, Op::Div(6, 7)),
            i(9, Op::ConstU32(0)),
            i(10, Op::EqU32(8, 9)),
        ],
        terminator: Terminator::Branch {
            condition: 10,
            if_true: "invalid".into(),
            true_args: vec![],
            if_false: target.into(),
            false_args: vec![0],
        },
    });
    if from == "base1" {
        let pair = || {
            vec![
                b(100),
                Param {
                    id: 101,
                    ty: Type::U32,
                },
            ]
        };
        let [sensor, decision] = blocks.last_chunk_mut::<2>().unwrap();
        sensor.params = pair();
        let Terminator::Yield { next_args, .. } = &mut sensor.terminator else {
            unreachable!()
        };
        *next_args = vec![100, 101];
        decision.params.splice(0..0, pair());
        let Terminator::Branch { false_args, .. } = &mut decision.terminator else {
            unreachable!()
        };
        *false_args = vec![100, 101];
    }
    if from == "round" {
        let [sensor, decision] = blocks.last_chunk_mut::<2>().unwrap();
        sensor.params = vec![b(100), b(101), b(102)];
        let Terminator::Yield { next_args, .. } = &mut sensor.terminator else {
            unreachable!()
        };
        *next_args = vec![100, 101, 102];
        decision.params.splice(0..0, sensor.params.clone());
        let Terminator::Branch {
            true_args,
            false_args,
            ..
        } = &mut decision.terminator
        else {
            unreachable!()
        };
        *true_args = next_args.clone();
        *false_args = next_args.clone();
    }
    p.validate().unwrap();
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Complete,
    Exit,
    Exhausted,
}

struct Run {
    outcome: Outcome,
    paid: u64,
    balance: Option<u64>,
    published: bool,
}

fn run(budget: u64, reserve: Option<u32>) -> Run {
    experiment(budget, reserve, None)
}
fn experiment(budget: u64, reserve: Option<u32>, fill: Option<u8>) -> Run {
    measure(budget, reserve, fill, false)
}
fn measure(budget: u64, reserve: Option<u32>, fill: Option<u8>, late: bool) -> Run {
    scenario(budget, reserve, fill, late, false)
}
fn scenario(budget: u64, reserve: Option<u32>, fill: Option<u8>, late: bool, drain: bool) -> Run {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let mut p = committed_root(publisher(
        packed_root(b39_runtime_repair_root(&tool.content_hash().unwrap(), true)),
        true,
    ));
    if let Some(limit) = reserve {
        if late {
            gate(&mut p, "base1", "put1", limit);
        } else {
            gate(&mut p, "retry", "get1", limit);
        }
    }
    let mut t = Trial::with_budget(p, tool, true, budget);
    let mut data = original_input();
    let old = Rule::FirstPlusLength;
    t.write(PAIR, packet(old, &data));
    t.write("/self/active", t.root.as_bytes().to_vec());
    let mut balance = None;
    let mut conflicts = 0;
    let mut reads = 0;
    let mut published = false;
    let mut calls = 0;
    let outcome = loop {
        assert!(t.w.state.step < 32);
        let step = t.w.tick_autonomous(ORGANISM_ID);
        assert_eq!(step, t.replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(step.a_credited, 0);
        t.fees += step.vm_gas_charged + step.gas_charged;
        assert_eq!(budget - t.fees, t.w.state.nodes[&NodeId::A].gas_available);
        if step.code == Code::Gas {
            break Outcome::Exhausted;
        }
        let action = t.w.audit.last().unwrap().action.clone();
        if !matches!(action, Some(Action::Write { .. })) {
            assert_eq!(step.code, Code::Ok);
        }
        match action {
            Some(Action::Read { key, .. }) if key == STATUS => {
                assert_eq!(
                    (reads, conflicts, balance),
                    (if late { 2 } else { 1 }, 1, None)
                );
                let left = serde_json::from_slice::<serde_json::Value>(&step.payload).unwrap()
                    ["a_available"]
                    .as_u64()
                    .unwrap();
                assert_eq!(left, budget - t.fees);
                balance = Some(left);
                if drain {
                    t.write("/self/b39-other-work", vec![1; 16]);
                    assert_eq!(left - (budget - t.fees), 3);
                }
            }
            Some(Action::Read { key, .. }) => {
                assert_eq!(key, META);
                reads += 1;
                if reads == 1 {
                    if let Some(v) = fill {
                        data.fill(v);
                    } else {
                        data[0] = 99;
                    }
                    t.write(PAIR, packet(old, &data));
                }
            }
            Some(Action::Write {
                key,
                expected_version,
                bytes,
                ..
            }) => {
                assert_eq!(key, PAIR);
                assert_eq!(expected_version, Some(conflicts));
                if conflicts == 0 {
                    assert_eq!(step.code, Code::Conflict);
                    conflicts += 1;
                } else {
                    assert_eq!(step.code, Code::Ok);
                    assert_eq!(bytes, packet(Rule::First, &data));
                    published = true;
                }
            }
            Some(Action::Exec {
                program_hash,
                input,
                ..
            }) => {
                assert!(published);
                assert_eq!(program_hash, t.tool);
                assert_eq!(input[10], calls * 96);
                calls += 1;
            }
            None => {}
            _ => panic!("unexpected budget action"),
        }
        if t.w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            if published {
                assert_eq!(calls, 2);
                t.check(Rule::First.outputs(&data, 0, 24));
                break Outcome::Complete;
            }
            assert_eq!(calls, 0);
            t.check(vec![]);
            break Outcome::Exit;
        }
    };
    assert_eq!(conflicts, 1);
    assert_eq!(t.w.state.objects[PAIR].version, 1 + u64::from(published));
    assert_eq!(
        t.w.state.objects[PAIR].bytes,
        packet(if published { Rule::First } else { old }, &data)
    );
    assert_eq!(t.w.snapshot_json(), t.replay.snapshot_json());
    println!("B39_BUDGET drain={drain} late={late} fill={fill:?} budget={budget} reserve={reserve:?} balance={balance:?} paid={} outcome={outcome:?} published={published} reads={reads} calls={calls}",t.fees);
    Run {
        outcome,
        paid: t.fees,
        balance,
        published,
    }
}

#[test]
fn budget_after_conflict() {
    let low = run(3000, None);
    assert!(low.published);
    assert_eq!(low.outcome, Outcome::Exhausted);
    assert_eq!(run(5000, None).outcome, Outcome::Complete);
    assert_eq!(run(3000, Some(2200)).outcome, Outcome::Exit);
    let high = run(5000, Some(2200));
    assert_eq!(high.outcome, Outcome::Complete);
    println!(
        "B39_COST remainder={}",
        high.paid + high.balance.unwrap() - 5000
    );
}

#[test]
fn budget_transfer() {
    let cutoff = Some(2054);
    let below = run(3603, cutoff);
    assert_eq!(below.balance, Some(2053));
    assert_eq!(below.outcome, Outcome::Exit);
    let exact = run(3604, cutoff);
    assert_eq!(exact.balance, Some(2054));
    assert_eq!(exact.outcome, Outcome::Complete);
    for v in [0, 255] {
        let high = experiment(5000, cutoff, Some(v));
        assert_eq!(high.outcome, Outcome::Complete);
        let edge = experiment(3604, cutoff, Some(v));
        assert_eq!(edge.balance, exact.balance);
        assert_eq!(
            edge.outcome,
            if high.paid > 3604 {
                Outcome::Exhausted
            } else {
                Outcome::Complete
            }
        );
    }
}

#[test]
fn budget_after_reread() {
    let mut costs = vec![];
    for fill in [None, Some(0), Some(255)] {
        let high = measure(5000, Some(1900), fill, true);
        assert_eq!(high.outcome, Outcome::Complete);
        costs.push(high.paid + high.balance.unwrap() - 5000);
    }
    println!("B39_LATE costs={costs:?}");
    assert!(costs.iter().max().unwrap() - costs.iter().min().unwrap() < 75);
    let low = measure(3000, Some(1900), None, true);
    assert_eq!(low.outcome, Outcome::Exit);
}

#[test]
fn budget_holdout() {
    for value in [9, 10, 100, 199] {
        let eval = |n| measure(n, Some(1864), Some(value), true);
        let calibration = eval(5000);
        let before = 5000 - calibration.balance.unwrap();
        let below = eval(before + 1863);
        assert_eq!(below.balance, Some(1863));
        assert_eq!(below.outcome, Outcome::Exit);
        let edge = eval(before + 1864);
        assert_eq!(edge.balance, Some(1864));
        assert_eq!(
            edge.outcome,
            if calibration.paid <= before + 1864 {
                Outcome::Complete
            } else {
                Outcome::Exhausted
            }
        );
    }
}

#[test]
fn budget_stale_balance() {
    let eval = |budget, limit, drain| scenario(budget, Some(limit), Some(255), true, drain);
    assert_eq!(eval(3629, 1864, false).outcome, Outcome::Complete);
    let stale = eval(3629, 1864, true);
    assert!(stale.published);
    assert_eq!(stale.outcome, Outcome::Exhausted);
    assert_eq!(eval(3629, 1867, true).outcome, Outcome::Exit);
    assert_eq!(eval(3632, 1867, true).outcome, Outcome::Complete);
}

fn sequence(
    start_limit: u32,
    contention: bool,
    budget: u64,
    expected_rounds: usize,
    expected_conflicts: usize,
) -> Vec<u64> {
    schedule(
        start_limit,
        contention,
        budget,
        expected_rounds,
        expected_conflicts,
        None,
    )
}
fn schedule(
    start_limit: u32,
    contention: bool,
    budget: u64,
    expected_rounds: usize,
    expected_conflicts: usize,
    previous: Option<bool>,
) -> Vec<u64> {
    compare(
        start_limit,
        contention,
        budget,
        expected_rounds,
        expected_conflicts,
        previous.unwrap_or(false),
        previous.is_some(),
    )
    .0
}
fn compare(
    start_limit: u32,
    contention: bool,
    budget: u64,
    expected_rounds: usize,
    expected_conflicts: usize,
    prior: bool,
    memory: bool,
) -> (Vec<u64>, u64) {
    let tool = b39_local_total_dce(b39_local_scalar_cse(b39_wider_hoisted_prefix_batch(12)));
    let mut p = committed_root(publisher(
        packed_root(b39_runtime_repair_root(&tool.content_hash().unwrap(), true)),
        true,
    ));
    gate(&mut p, "retry", "get1", 2100);
    let mut root = super::cycles::cycling_root(p);
    gate(&mut root, "round", "get0", start_limit);
    if memory {
        remember_retry(&mut root);
    }

    let mut t = Trial::with_budget(root.clone(), tool.clone(), true, budget);
    let mut data = original_input();
    let mut rule = Rule::FirstPlusLength;
    t.write(PAIR, packet(rule, &data));
    t.write("/self/active", t.root.as_bytes().to_vec());
    let mut balances = vec![];
    let mut outputs = vec![];
    let mut rounds = 0;
    let mut conflicts = 0;
    let mut calls = 0;
    let mut reads = 0;
    while t.w.state.step < 32 {
        let version = t.w.state.objects[PAIR].version;
        let r = t.w.tick_autonomous(ORGANISM_ID);
        assert_eq!(r, t.replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(r.a_credited, 0);
        t.fees += r.gas_charged + r.vm_gas_charged;
        let action = t.w.audit.last().unwrap().action.clone();
        if !matches!(action, Some(Action::Write { .. })) {
            assert_eq!(r.code, Code::Ok);
        }
        match action {
            Some(Action::Read { key, .. }) if key == STATUS => {
                let balance = serde_json::from_slice::<serde_json::Value>(&r.payload).unwrap()
                    ["a_available"]
                    .as_u64()
                    .unwrap();
                assert_eq!(balance, budget - t.fees);
                balances.push(balance);
            }
            Some(Action::Read { key, .. }) => {
                assert_eq!(key, META);
                reads += 1;
                if (prior && reads == 1) || (contention && reads == 2 + usize::from(prior)) {
                    data[0] = if reads == 1 { 66 } else { 99 };
                    t.write(PAIR, packet(rule, &data));
                }
            }
            Some(Action::Write {
                key,
                bytes,
                expected_version,
                ..
            }) => {
                assert_eq!(key, PAIR);
                if expected_version != Some(version) {
                    assert_eq!(r.code, Code::Conflict);
                    conflicts += 1;
                } else {
                    assert_eq!(r.code, Code::Ok);
                    rule = if rule == Rule::First {
                        Rule::FirstPlusLength
                    } else {
                        Rule::First
                    };
                    assert_eq!(bytes, packet(rule, &data));
                    outputs.extend(rule.outputs(&data, 0, 24));
                    rounds += 1;
                }
            }
            Some(Action::Exec {
                program_hash,
                input,
                ..
            }) => {
                assert_eq!(program_hash, t.tool);
                let offset = 96 * (calls % 2);
                let mut expected = rule.descriptor();
                expected.push(offset as u8);
                expected.extend(&data[..offset + 96]);
                assert_eq!(input, expected);
                calls += 1;
            }
            None => {}
            _ => panic!("unexpected multi-round action"),
        }
        if t.w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    println!("B39_FINITE prior={prior} memory={memory} limit={start_limit} contention={contention} budget={budget} balances={balances:?} conflicts={conflicts} rounds={rounds} paid={} left={}",t.fees,budget-t.fees);
    assert_eq!(
        (rounds, conflicts, calls),
        (expected_rounds, expected_conflicts, 2 * expected_rounds)
    );
    assert_eq!(t.w.state.objects[PAIR].bytes, packet(rule, &data));
    assert_eq!(t.w.state.objects["/self/active"].version, 0);
    t.check(outputs);
    (balances, budget - t.fees)
}

#[test]
fn budget_across_rounds() {
    let simulate = |budget, n, c| sequence(2150, true, budget, n, c);
    let before = 12000 - simulate(12000, 4, 1)[1];
    for (left, rounds, conflicts) in [(2149, 1, 0), (2150, 1, 1), (2600, 2, 1)] {
        assert_eq!(simulate(before + left, rounds, conflicts)[1], left);
    }
}

#[test]
fn budget_opportunity_cost() {
    for contention in [false, true] {
        assert_eq!(sequence(2387, contention, 5787, 1, 0)[1], 2150);
    }
    assert_eq!(sequence(2150, false, 5787, 2, 0)[1], 2150);
    assert_eq!(sequence(2387, true, 6024, 2, 1)[1], 2387);
}

// Route one U32 through the continuation, including every paid yield.
// Only the actual paths through get0 and get1 update the following round's reserve.
fn remember_retry(root: &mut Program) {
    for q in &mut root.functions[0].blocks {
        if q.id != "start" {
            q.params.insert(
                0,
                Param {
                    id: 500,
                    ty: Type::U32,
                },
            );
        }
        let next = match q.id.as_str() {
            "start" | "get0" => Some(2150),
            "get1" => Some(2387),
            _ => None,
        };
        if let Some(n) = next {
            q.instructions.push(Instruction {
                id: 501,
                op: Op::ConstU32(n),
            });
        }
        if q.id == "decide_round" {
            q.instructions.retain(|i| i.id != 7);
            q.instructions.iter_mut().find(|i| i.id == 8).unwrap().op = Op::Div(6, 500);
        }
        b39_visit_edges(q, |_, args| {
            args.insert(0, if next.is_some() { 501 } else { 500 })
        });
    }
    root.validate()
        .expect("previous attempt sets next round reserve");
}

#[test]
fn budget_retry_memory() {
    for prior in [false, true] {
        let conflicts = usize::from(prior);
        let rich = schedule(2150, false, 12000, 4, conflicts, Some(prior));
        let index = 1 + conflicts;
        let before = 12000 - rich[index];
        for contested in [false, true] {
            let rounds = if !prior && !contested { 2 } else { 1 };
            let observed = schedule(
                2150,
                contested,
                before + 2250,
                rounds,
                usize::from(prior || contested),
                Some(prior),
            );
            assert_eq!(observed[index], 2250);
        }
        if prior {
            let third = 12000 - rich[index + 1];
            let observed = schedule(2150, false, third + 2250, 3, 1, Some(true));
            assert_eq!(observed[index + 1], 2250);
        }
    }
}

#[test]
fn budget_equal_allocation() {
    for (limit, memory) in [(2150, false), (2387, false), (2150, true)] {
        let mut completed = 0;
        let mut remaining = 0;
        for prior in [false, true] {
            for contention in [false, true] {
                let skip = prior && (memory || limit == 2387);
                let rounds = if skip || (prior && contention) { 1 } else { 2 };
                let conflicts = usize::from(prior) + usize::from(contention && !skip);
                let (_, left) = compare(limit, contention, 6243, rounds, conflicts, prior, memory);
                completed += rounds;
                remaining += left;
            }
        }
        println!("B39_ALLOCATION limit={limit} memory={memory} completed={completed} remaining={remaining}");
    }
}

#[test]
fn budget_matched_after_history() {
    for (limit, memory) in [(2150, false), (2387, false), (2150, true)] {
        let mut groups = [(0usize, 0u64); 2];
        for prior in [false, true] {
            let first = usize::from(prior);
            let rich = compare(limit, false, 12000, 4, first, prior, memory).0;
            let before = 12000 - rich[1 + first];
            for contention in [false, true] {
                let starts = limit == 2150 && !(memory && prior);
                let done = usize::from(starts && !contention);
                let conflicts = first + usize::from(starts && contention);
                let (balances, left) = compare(
                    limit,
                    contention,
                    before + 2250,
                    1 + done,
                    conflicts,
                    prior,
                    memory,
                );
                assert_eq!(balances[1 + first], 2250);
                let g = &mut groups[usize::from(prior != contention)];
                g.0 += done;
                g.1 += left;
            }
        }
        println!(
            "B39_MATCHED limit={limit} memory={memory} stable={:?} shifted={:?}",
            groups[0], groups[1]
        );
    }
}
