use super::*;

const STATUS: &str = "/sys/resource-status";
const OFFER: &str = "/public/E001/transform";
const SOURCE: &str = "/public/E001/compose";
const PREFIX: &str = "/self/artifact-result/";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Policy {
    Always,
    Never,
    Experience,
    Early,
    TwoLoss,
    Mean,
    Forecast,
    Shadow,
    Probe,
}

// Register 80 is the previous paid balance, 81 the learned retry bit.
// Both survive yields. The VM receives no future prices or schedule labels.
fn participant(policy: Policy, checked: bool) -> Program {
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    let block = |id: &str, params, instructions, terminator| Block {
        id: id.into(),
        params,
        instructions,
        terminator,
    };
    let read = |next: &str, next_args| Terminator::Yield {
        call: WorldCall::ReadBinary,
        args: vec![10],
        next: next.into(),
        next_args,
    };
    let write = |next: &str, next_args| Terminator::Yield {
        call: WorldCall::Write,
        args: vec![82, 83, 30],
        next: next.into(),
        next_args,
    };
    let guard = |condition, next: &str, true_args| Terminator::Branch {
        condition,
        if_true: next.into(),
        true_args,
        if_false: "exit".into(),
        false_args: vec![],
    };
    let balance = || {
        vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::Len(2)),
            i(12, Op::Sub(11, 10)),
            i(13, Op::Slice(2, 10, 12)),
            i(14, literal(b"a_available")),
            i(15, Op::JsonFieldU32(13, 14)),
        ]
    };
    let mut init = balance();
    init.push(i(16, Op::ConstU32(u32::from(policy != Policy::Never))));
    let mut decide = balance();
    decide.extend([
        i(16, Op::ConstU32(128)),
        i(17, Op::Div(15, 16)),
        i(18, Op::ConstU32(0)),
        i(19, Op::EqU32(17, 18)),
    ]);
    let mut learn = balance();
    // Floor(current / previous) is zero precisely when the round lost A.
    learn.push(i(
        16,
        match policy {
            Policy::Experience
            | Policy::Early
            | Policy::TwoLoss
            | Policy::Mean
            | Policy::Forecast
            | Policy::Shadow
            | Policy::Probe => Op::Div(15, 80),
            Policy::Always => Op::ConstU32(1),
            Policy::Never => Op::ConstU32(0),
        },
    ));
    let mut p = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::U32,
            blocks: vec![
                block(
                    "start",
                    vec![b(0)],
                    vec![i(10, literal(STATUS.as_bytes()))],
                    read("initial", vec![]),
                ),
                block(
                    "initial",
                    vec![b(2)],
                    init,
                    Terminator::Jump {
                        target: "round".into(),
                        args: vec![15, 16],
                    },
                ),
                block(
                    "round",
                    vec![u(80), u(81)],
                    vec![],
                    Terminator::RepeatBounded {
                        limit: 6,
                        body: "offer".into(),
                        body_args: vec![80, 81],
                        done: "done".into(),
                        done_args: vec![],
                    },
                ),
                block(
                    "offer",
                    vec![u(80), u(81)],
                    vec![i(10, literal(OFFER.as_bytes()))],
                    read("source", vec![80, 81]),
                ),
                block(
                    "source",
                    vec![u(80), u(81), b(2)],
                    vec![
                        i(10, literal(SOURCE.as_bytes())),
                        i(11, Op::ConstU32(1)),
                        i(12, Op::ConstU32(16)),
                        i(13, Op::Slice(2, 11, 12)),
                        i(14, Op::ConstU32(17)),
                        i(15, Op::ByteAt(2, 14)),
                    ],
                    read("lookup", vec![80, 81, 13, 15]),
                ),
                block(
                    "lookup",
                    vec![u(80), u(81), b(3), u(4), b(2)],
                    vec![
                        i(10, Op::ConstU32(1)),
                        i(11, Op::ConstU32(32)),
                        i(12, Op::ConstU32(16)),
                        i(13, Op::FindByteStrided(2, 10, 11, 12, 4)),
                        i(14, Op::ConstU32(3)),
                        i(15, Op::Add(13, 14)),
                        i(16, Op::ConstU32(29)),
                        i(17, Op::Slice(2, 15, 16)),
                        i(18, literal(PREFIX.as_bytes())),
                        i(19, Op::HexEncode(3)),
                        i(82, Op::Concat(18, 19)),
                        i(83, Op::Concat(3, 17)),
                        i(30, Op::ConstU32(u32::MAX)),
                    ],
                    write("conflict", vec![80, 81, 82, 83]),
                ),
                block(
                    "conflict",
                    vec![u(80), u(81), b(82), b(83), b(2)],
                    vec![
                        i(10, literal(b"code")),
                        i(11, Op::JsonFieldString(2, 10)),
                        i(12, literal(b"Conflict")),
                        i(13, Op::EqBytes(11, 12)),
                    ],
                    guard(13, "sense", vec![80, 81, 82, 83]),
                ),
                block(
                    "sense",
                    vec![u(80), u(81), b(82), b(83)],
                    vec![i(10, literal(STATUS.as_bytes()))],
                    read("funds", vec![80, 81, 82, 83]),
                ),
                block(
                    "funds",
                    vec![u(80), u(81), b(82), b(83), b(2)],
                    decide,
                    Terminator::Branch {
                        condition: 19,
                        if_true: "exit".into(),
                        true_args: vec![],
                        if_false: "choose".into(),
                        false_args: vec![80, 81, 82, 83],
                    },
                ),
                block(
                    "choose",
                    vec![u(80), u(81), b(82), b(83)],
                    vec![i(10, Op::ConstU32(0)), i(11, Op::EqU32(81, 10))],
                    Terminator::Branch {
                        condition: 11,
                        if_true: "exit".into(),
                        true_args: vec![],
                        if_false: "retry".into(),
                        false_args: vec![80, 82, 83],
                    },
                ),
                block(
                    "retry",
                    vec![u(80), b(82), b(83)],
                    vec![i(30, Op::ConstU32(0))],
                    write("receipt", vec![80]),
                ),
                block(
                    "receipt",
                    vec![u(80), b(2)],
                    vec![
                        i(10, literal(b"code")),
                        i(11, Op::JsonFieldString(2, 10)),
                        i(12, literal(b"Ok")),
                        i(14, Op::EqBytes(11, 12)),
                    ],
                    guard(14, "credit1", vec![80, 2]),
                ),
                block(
                    "after",
                    vec![u(80)],
                    vec![i(10, literal(STATUS.as_bytes()))],
                    read("learn", vec![80]),
                ),
                block(
                    "learn",
                    vec![u(80), b(2)],
                    learn,
                    Terminator::Jump {
                        target: "round".into(),
                        args: vec![15, 16],
                    },
                ),
                block(
                    "exit",
                    vec![],
                    vec![i(1, Op::ConstU32(0))],
                    Terminator::Return { value: 1 },
                ),
                block(
                    "done",
                    vec![],
                    vec![i(1, Op::ConstU32(1))],
                    Terminator::Return { value: 1 },
                ),
            ],
        }],
    };
    // Table Write feedback omits zero credit. In this compact ABI a positive
    // credit is the final member, with 1..4 decimal digits (escrow <= 8192).
    let key = br#""a_credited":"#;
    if !checked {
        let q = p.functions[0]
            .blocks
            .iter_mut()
            .find(|q| q.id == "receipt")
            .unwrap();
        q.instructions = vec![
            i(10, literal(STATUS.as_bytes())),
            i(11, literal(b"a_credited")),
            i(12, Op::JsonFieldU32(2, 11)),
            i(13, Op::ConstU32(0)),
            i(14, Op::EqU32(12, 13)),
        ];
        q.terminator = Terminator::Branch {
            condition: 14,
            if_true: "exit".into(),
            true_args: vec![],
            if_false: "after".into(),
            false_args: vec![80],
        };
    } else {
        for digits in 1..=4 {
            let next = if digits < 4 {
                format!("credit{}", digits + 1)
            } else {
                "exit".into()
            };
            p.functions[0].blocks.push(block(
                &format!("credit{digits}"),
                vec![u(80), b(2)],
                vec![
                    i(10, Op::Len(2)),
                    i(11, Op::ConstU32(key.len() as u32 + digits + 1)),
                    i(12, Op::Sub(10, 11)),
                    i(13, literal(key)),
                    i(14, Op::Len(13)),
                    i(15, Op::Slice(2, 12, 14)),
                    i(16, Op::EqBytes(13, 15)),
                ],
                Terminator::Branch {
                    condition: 16,
                    if_true: "after".into(),
                    true_args: vec![80],
                    if_false: next,
                    false_args: if digits < 4 { vec![80, 2] } else { vec![] },
                },
            ));
        }
    }
    if matches!(
        policy,
        Policy::Early
            | Policy::TwoLoss
            | Policy::Mean
            | Policy::Forecast
            | Policy::Shadow
            | Policy::Probe
    ) {
        let blocks = &mut p.functions[0].blocks;
        for q in blocks.iter_mut() {
            match q.id.as_str() {
                "choose" => {
                    q.instructions.clear();
                    q.terminator = Terminator::Jump {
                        target: "retry".into(),
                        args: vec![81, 80, 82, 83],
                    };
                }
                "retry" | "receipt" | "after" | "credit1" | "credit2" | "credit3" | "credit4" => {
                    q.params.insert(0, u(81));
                    b39_visit_edges(q, |name, args| {
                        if name != "exit" {
                            args.insert(0, 81)
                        }
                    });
                }
                "learn" => {
                    q.params.insert(0, u(81));
                    q.instructions.push(i(17, Op::ConstU32(0)));
                    let loss = if matches!(
                        policy,
                        Policy::TwoLoss
                            | Policy::Mean
                            | Policy::Forecast
                            | Policy::Shadow
                            | Policy::Probe
                    ) {
                        q.instructions.push(i(18, Op::Add(81, 16)));
                        18
                    } else {
                        16
                    };
                    q.instructions.push(i(19, Op::EqU32(loss, 17)));
                    q.terminator = Terminator::Branch {
                        condition: 19,
                        if_true: "exit".into(),
                        true_args: vec![],
                        if_false: "round".into(),
                        // For Mean, 80 remains the initial balance. The exploration
                        // bit 81 is cleared after the first paid observation.
                        false_args: if matches!(
                            policy,
                            Policy::Mean | Policy::Forecast | Policy::Shadow | Policy::Probe
                        ) {
                            vec![80, 17]
                        } else {
                            vec![15, 16]
                        },
                    };
                }
                _ => {}
            }
        }
    }
    if matches!(policy, Policy::Forecast | Policy::Shadow | Policy::Probe) {
        // Register 84 is the most recent start balance, then the predicted
        // admission cost. No price or row count is passed to the decision.
        let blocks = &mut p.functions[0].blocks;
        for q in blocks.iter_mut() {
            match q.id.as_str() {
                "start" | "exit" | "done" => continue,
                "initial" => {
                    let Terminator::Jump { args, .. } = &mut q.terminator else {
                        unreachable!()
                    };
                    args.insert(0, 15);
                    continue;
                }
                "funds" => {
                    q.instructions.extend([
                        i(85, Op::Sub(84, 15)),
                        i(86, Op::ConstU32(144)),
                        i(87, Op::Add(85, 86)),
                    ]);
                }
                "learn" => {
                    let Terminator::Branch {
                        if_false,
                        false_args,
                        ..
                    } = &mut q.terminator
                    else {
                        unreachable!()
                    };
                    *if_false = "forecast".into();
                    false_args.insert(0, 15);
                }
                _ => {}
            }
            q.params.insert(0, u(84));
            let carry = if q.id == "funds" { 87 } else { 84 };
            b39_visit_edges(q, |name, args| {
                if name != "exit" && name != "done" {
                    args.insert(0, carry)
                }
            });
        }
        blocks.push(block(
            "forecast",
            vec![u(84), u(15), u(80), u(81)],
            vec![
                // Equal-size ablation: divide a strictly positive estimate by itself.
                i(
                    1,
                    Op::Div(if policy == Policy::Shadow { 84 } else { 15 }, 84),
                ),
                i(2, Op::ConstU32(0)),
                i(3, Op::EqU32(1, 2)),
            ],
            Terminator::Branch {
                condition: 3,
                if_true: "exit".into(),
                true_args: vec![],
                if_false: "round".into(),
                false_args: vec![15, 80, 81],
            },
        ));
    }
    if policy == Policy::Probe {
        let blocks = &mut p.functions[0].blocks;
        let q = blocks.iter_mut().find(|q| q.id == "forecast").unwrap();
        let Terminator::Branch {
            if_true, true_args, ..
        } = &mut q.terminator
        else {
            unreachable!()
        };
        *if_true = "inspect".into();
        *true_args = vec![15, 80, 81];
        blocks.push(block(
            "inspect",
            vec![u(15), u(80), u(81)],
            vec![i(10, literal(SOURCE.as_bytes()))],
            read("size", vec![15, 80, 81]),
        ));
        blocks.push(block(
            "size",
            vec![u(15), u(80), u(81), b(2)],
            vec![
                i(10, Op::Len(2)),
                i(11, Op::ConstU32(513)),
                i(12, Op::EqU32(10, 11)),
            ],
            guard(12, "round", vec![15, 80, 81]),
        ));
    }
    p.validate().unwrap();
    p
}

fn market(policy: Policy, prices: [u64; 6]) -> (usize, u64) {
    let (n, left, _) = sized_market(policy, prices, None);
    (n, left)
}

fn sized_market(policy: Policy, prices: [u64; 6], rows: Option<u8>) -> (usize, u64, String) {
    let result = trade(policy, prices, rows, 3000, true, false);
    (result.paid, result.left, result.hash)
}

struct ResultBook {
    paid: usize,
    left: u64,
    hash: String,
    fees: u64,
    credits: u64,
    conflicts: usize,
    balances: Vec<u64>,
    source_reads: usize,
}

fn trade(
    policy: Policy,
    prices: [u64; 6],
    rows: Option<u8>,
    startup: u64,
    repair: bool,
    checked: bool,
) -> ResultBook {
    schedule(policy, prices, rows, startup, repair, checked, None)
}

fn schedule(
    policy: Policy,
    prices: [u64; 6],
    rows: Option<u8>,
    startup: u64,
    repair: bool,
    checked: bool,
    next: Option<u8>,
) -> ResultBook {
    let mut p = participant(policy, checked);
    if rows.is_some() {
        let q = p.functions[0]
            .blocks
            .iter_mut()
            .find(|b| b.id == "lookup")
            .unwrap();
        // The extra status byte disappears in integer division by 32.
        q.instructions[2].op = Op::Div(31, 11);
        q.instructions.insert(
            2,
            Instruction {
                id: 31,
                op: Op::Len(2),
            },
        );
    }
    let count = rows.unwrap_or(16);
    let hash = p.content_hash().unwrap();
    let source = |version, count: u8| TableSource {
        version,
        bytes: (0..count)
            .flat_map(|k| {
                let tag = k.wrapping_mul(5) % count;
                let mut row = vec![tag, 0, 29];
                row.extend([tag + 11; 29]);
                row
            })
            .collect(),
    };
    let mut sources = vec![source(7, count)];
    if let Some(n) = next {
        sources.push(source(8, n));
    }
    let orders = prices
        .iter()
        .enumerate()
        .map(|(k, &price)| TableDemand {
            nonce: [k as u8 + 1; 16],
            tag: (k * 7 % 16) as u8,
            version: if next.is_some() && k > 0 { 8 } else { 7 },
            price,
        })
        .collect::<Vec<_>>();
    let key = |k: usize| format!("{PREFIX}{}", format!("{:02x}", k + 1).repeat(16));
    let cfg = Config {
        seed: 129,
        epoch_length: 128,
        a_gas_per_epoch: startup,
        ..Config::default()
    };
    let buyer = if repair {
        World::with_repairable_committed_table_escrow
    } else {
        World::with_committed_table_escrow
    };
    let mut w = buyer(cfg, sources, orders.clone(), 6000, 8).unwrap();
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut fees = 0;
    let mut credits = 0;
    let mut setup = (0..6).map(|k| (key(k), vec![0])).collect::<Vec<_>>();
    setup.push((format!("/self/versions/{hash}"), p.canonical_bytes()));
    setup.push(("/self/active".into(), hash.as_bytes().to_vec()));
    for (key, bytes) in setup {
        let a = Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        };
        let t = w.tick(Some(a.clone()));
        assert_eq!(t, replay.tick(Some(a)));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.a_credited, 0);
        fees += t.gas_charged + t.vm_gas_charged;
    }
    let install = fees;
    let mut paid = 0;
    let mut conflicts = 0;
    let mut balances = vec![];
    let mut source_reads = 0;
    while w.state.step < 128 {
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        fees += t.gas_charged + t.vm_gas_charged;
        credits += t.a_credited;
        let left = w.state.nodes[&NodeId::A].gas_available;
        assert_eq!(left + fees, startup + credits);
        assert_eq!(
            w.state.table_escrow.as_ref().unwrap().remaining_a + credits,
            6000
        );
        match &w.audit.last().unwrap().action {
            Some(Action::Write {
                key: k,
                bytes,
                expected_version,
                ..
            }) => {
                assert_eq!(k, &key(paid));
                let mut correct = orders[paid].nonce.to_vec();
                correct.extend([orders[paid].tag + 11; 29]);
                assert_eq!(bytes, &correct);
                if expected_version.is_none() {
                    assert_eq!(t.code, Code::Conflict);
                    assert_eq!(t.a_credited, 0);
                    conflicts += 1;
                } else {
                    assert_eq!(*expected_version, Some(0));
                    assert_eq!(t.code, Code::Ok);
                    assert_eq!(conflicts, paid + 1);
                    assert_eq!(t.a_credited, if repair { prices[paid] } else { 0 });
                    assert_eq!(w.state.objects[k].version, 1);
                    if repair {
                        paid += 1;
                    }
                }
            }
            Some(Action::Read { key: k, .. }) => {
                assert_eq!(t.code, Code::Ok);
                assert_eq!(t.a_credited, 0);
                if k == STATUS {
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(&t.payload).unwrap()
                            ["a_available"],
                        left
                    );
                    balances.push(left);
                } else {
                    assert!(k == SOURCE || k == OFFER);
                    source_reads += usize::from(k == SOURCE);
                }
            }
            None => {
                assert_eq!(t.code, Code::Ok);
                assert_eq!(t.a_credited, 0);
            }
            _ => panic!("unexpected market action"),
        }
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    let early = matches!(
        policy,
        Policy::Early
            | Policy::TwoLoss
            | Policy::Mean
            | Policy::Forecast
            | Policy::Shadow
            | Policy::Probe
    );
    let denied = balances.last().is_some_and(|&n| n < 128) && balances.len() == 2 * paid + 2;
    assert_eq!(
        conflicts,
        if !repair {
            1
        } else if early && !denied {
            paid
        } else {
            (paid + 1).min(6)
        }
    );
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(u32::from(paid == 6)))
    );
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(w.audit, replay.audit);
    let left = w.state.nodes[&NodeId::A].gas_available;
    println!("PAID startup={startup} repair={repair} rows={count} next={next:?} policy={policy:?} prices={prices:?} paid={paid} source_reads={source_reads} install={install} fees={fees} credits={credits} left={left} balances={balances:?}");
    ResultBook {
        paid,
        left,
        hash,
        fees,
        credits,
        conflicts,
        balances,
        source_reads,
    }
}

#[test]
fn paid_retry_learning() {
    for (prices, n) in [([600; 6], 6), ([5; 6], 1), ([600, 600, 600, 5, 5, 5], 4)] {
        let all = market(Policy::Always, prices);
        let stop = market(Policy::Never, prices);
        let learned = market(Policy::Experience, prices);
        assert_eq!((all.0, stop.0, learned.0), (6, 0, n));
        if n < 6 {
            assert!(learned.1 > all.1);
        }
    }
}

#[test]
fn paid_retry_reversals() {
    for (prices, one, two) in [
        ([5; 6], 1, 2),
        ([5, 600, 600, 600, 600, 600], 1, 6),
        ([5, 5, 600, 600, 600, 600], 1, 2),
        ([600, 600, 600, 5, 5, 5], 4, 5),
        ([600, 5, 600, 5, 600, 600], 2, 6),
    ] {
        let a = market(Policy::Early, prices);
        let b = market(Policy::TwoLoss, prices);
        let c = market(Policy::Always, prices);
        assert_eq!((a.0, b.0), (one, two));
        if two == 6 {
            assert!(b.1 > a.1);
        }
        if prices[0..2] == [5, 5] && prices[2] == 600 {
            assert!(c.1 > b.1);
        }
    }
}

#[test]
fn paid_retry_magnitude() {
    use Policy::*;
    for (first, tail, expected) in [(180, 600, 2), (180, 5, 2), (600, 600, 6), (600, 5, 4)] {
        let prices = [first, 5, tail, tail, tail, tail];
        let mean = market(Mean, prices);
        let streak = market(TwoLoss, prices);
        assert_eq!(mean.0, expected);
        assert_eq!(streak.0, if tail == 600 { 6 } else { 3 });
    }
}

#[test]
fn paid_retry_cost_transfer() {
    let small = sized_market(Policy::Mean, [180; 6], Some(16));
    let large = sized_market(Policy::Mean, [180; 6], Some(64));
    let rich = sized_market(Policy::Mean, [600; 6], Some(64));
    assert_eq!(small.2, large.2);
    assert_eq!(large.2, rich.2);
    assert_eq!((small.0, large.0, rich.0), (6, 2, 6));
}

#[test]
fn paid_retry_liquidity() {
    let play = |prices, repair| trade(Policy::Mean, prices, Some(16), 850, repair, true);
    let poor = play([5, 600, 600, 600, 600, 600], true);
    let rich = play([600, 600, 600, 600, 600, 5], true);
    let unpaid = play([600, 600, 600, 600, 600, 5], false);
    assert_eq!(poor.hash, rich.hash);
    assert_eq!(unpaid.hash, rich.hash);
    assert_eq!((poor.paid, poor.conflicts, poor.credits), (1, 2, 5));
    assert_eq!((rich.paid, rich.credits), (6, 3005));
    assert!(rich.fees > 850);
    assert_eq!((unpaid.paid, unpaid.credits, unpaid.conflicts), (0, 0, 1));
}

#[test]
fn paid_retry_forecast() {
    for rows in [16, 64] {
        for policy in [Policy::Mean, Policy::Forecast] {
            let play = |start, first| {
                trade(
                    policy,
                    [first, 600, 600, 600, 600, 600],
                    Some(rows),
                    start,
                    true,
                    true,
                )
            };
            let rich = play(3000, 600);
            assert_eq!(rich.paid, 6);
            let calibration = play(3000, 5);
            let start = 3000 + 270 - calibration.balances[2];
            let edge = play(start, 5);
            assert_eq!(edge.balances[2], 270);
            assert_eq!(edge.paid, if rows == 16 { 6 } else { 1 });
            assert_eq!(
                edge.conflicts,
                if rows == 16 {
                    6
                } else if policy == Policy::Mean {
                    2
                } else {
                    1
                }
            );
        }
    }
}

#[test]
fn paid_retry_size_reversal() {
    for (size, funds, other) in [(16, 992, 64), (64, 1064, 16)] {
        for next in [None, Some(other)] {
            let play = |policy| {
                schedule(
                    policy,
                    [5, 600, 600, 600, 600, 600],
                    Some(size),
                    funds,
                    true,
                    true,
                    next,
                )
            };
            let mean = play(Policy::Mean);
            let forecast = play(Policy::Forecast);
            assert_eq!(forecast.balances[2], 270);
            assert_eq!(mean.paid, 6);
            assert_eq!(
                forecast.paid,
                if size == 16 && next.is_none() { 6 } else { 1 }
            );
        }
    }
}

#[test]
fn paid_retry_forecast_ablation() {
    for (size, funds, other) in [(16, 992, 64), (64, 1064, 16)] {
        for next in [None, Some(other)] {
            let play = |policy| {
                schedule(
                    policy,
                    [5, 600, 600, 600, 600, 600],
                    Some(size),
                    funds,
                    true,
                    true,
                    next,
                )
            };
            let active = play(Policy::Forecast);
            let shadow = play(Policy::Shadow);
            assert_eq!(&active.balances[..3], &shadow.balances[..3]);
            assert_eq!(shadow.paid, if next.unwrap_or(size) == 16 { 6 } else { 1 });
            if size == 16 {
                assert_eq!(active.left, shadow.left);
            } else if next.is_some() {
                assert!(shadow.left > active.left);
            } else {
                assert!(shadow.left < active.left);
            }
        }
    }
}

#[test]
fn paid_retry_inspection() {
    let play = |policy, start, next| {
        schedule(
            policy,
            [5, 600, 600, 600, 600, 600],
            Some(64),
            start,
            true,
            true,
            next,
        )
    };
    let initial = 3300 - play(Policy::Probe, 3000, None).balances[2];
    for next in [None, Some(16)] {
        let probe = play(Policy::Probe, initial, next);
        assert_eq!(probe.balances[2], 300);
        assert_eq!(probe.source_reads, probe.conflicts + 1);
        assert_eq!(probe.paid, if next.is_some() { 6 } else { 1 });
        for policy in [Policy::Forecast, Policy::Shadow] {
            let other = play(policy, initial, next);
            assert_eq!(other.source_reads, other.conflicts);
        }
    }
}

#[test]
fn paid_retry_inspection_window() {
    use Policy::*;
    let play = |policy, start, next, tail| {
        schedule(
            policy,
            [5, tail, tail, tail, tail, tail],
            Some(64),
            start,
            true,
            true,
            next,
        )
    };
    for next in [None, Some(16)] {
        let probe = play(Probe, 1094, next, 600);
        let forecast = play(Forecast, 1094, next, 600);
        let blind = play(Shadow, 1094, next, 600);
        assert_eq!(forecast.paid, 1);
        assert_eq!(probe.source_reads, probe.conflicts + 1);
        if next.is_some() {
            assert_eq!((probe.paid, blind.paid), (6, 6));
            assert!(probe.left > forecast.left);
        } else {
            assert_eq!((probe.paid, blind.paid), (1, 1));
            assert!(forecast.left > probe.left && probe.left > blind.left);
        }
    }
    for budget in [1091, 1092] {
        let r = play(Probe, budget, Some(16), 600);
        assert_eq!(r.balances[3], budget - 964);
        assert_eq!(r.paid, if budget == 1091 { 1 } else { 6 });
    }
    let down = play(Probe, 1094, Some(16), 5);
    assert_eq!(down.paid, 2);
}

#[test]
fn paid_retry_mixture() {
    use Policy::*;
    for tail in [320, 450, 800] {
        let outcomes = [Forecast, Probe, Shadow].map(|policy| {
            let play = |next| {
                schedule(
                    policy,
                    [5, tail, tail, tail, tail, tail],
                    Some(64),
                    1094,
                    true,
                    true,
                    next,
                )
            };
            let stable = play(None);
            let shifted = play(Some(16));
            assert_eq!(stable.hash, shifted.hash);
            (stable.left, shifted.left)
        });
        for shrinks in 1..=3 {
            // Four independent end balances, not a single transferable bankroll.
            let totals =
                outcomes.map(|(stable, shifted)| stable * (4 - shrinks) + shifted * shrinks);
            println!(
                "MIXTURE tail={tail} shrinks={shrinks} forecast={} probe={} shadow={}",
                totals[0], totals[1], totals[2]
            );
            if tail >= 450 {
                let best = if shrinks < 3 { 1 } else { 2 };
                assert_eq!(totals[best], *totals.iter().max().unwrap());
            }
        }
    }
}
