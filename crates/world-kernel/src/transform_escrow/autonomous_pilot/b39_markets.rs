use super::*;

const IN: &str = "/self/in";
const OUT: &str = "/self/out";
const OFFER: &str = "/public/E001/transform";
const TABLE: &str = "/public/E001/compose";
const PROOF: &str = "/sys/table-commitment";
const PREFIX: &str = "/self/artifact-result/";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Strategy {
    Search,
    Inspect,
    Learn,
    Compact,
    Adaptive,
    Refresh,
    Matched,
    NoRefresh,
    Frozen,
    Blind,
    Decay,
    Recent,
}

fn market_root(strategy: Strategy) -> Program {
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    let block = |name: &str, params, instructions, terminator| Block {
        id: name.into(),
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
    let jump = |target: &str, args| Terminator::Jump {
        target: target.into(),
        args,
    };
    let branch = |condition, t: &str, true_args, f: &str, false_args| Terminator::Branch {
        condition,
        if_true: t.into(),
        true_args,
        if_false: f.into(),
        false_args,
    };
    // 80 = sample count, 81 = transitions, 82 = previous value,
    // 83 = current nonce, 84 = current tag, 85 = verified value.
    let ctx = || vec![u(80), u(81), b(82), b(83), u(84)];
    let carry = || vec![80, 81, 82, 83, 84];
    let mut blocks = vec![
        block(
            "start",
            vec![b(0)],
            vec![i(10, literal(IN.as_bytes()))],
            read("load", vec![]),
        ),
        block(
            "load",
            vec![b(2)],
            vec![
                i(10, Op::Len(2)),
                i(11, Op::ConstU32(1)),
                i(12, Op::EqU32(10, 11)),
            ],
            branch(12, "cold", vec![], "restore", vec![2]),
        ),
        block(
            "cold",
            vec![],
            vec![i(10, Op::ConstU32(0)), i(11, literal(b""))],
            jump("offer", vec![10, 10, 11]),
        ),
        block(
            "restore",
            vec![b(2)],
            vec![
                i(10, Op::ConstU32(1)),
                i(11, Op::ConstU32(2)),
                i(12, Op::ConstU32(3)),
                i(13, Op::ConstU32(29)),
                i(80, Op::ByteAt(2, 10)),
                i(81, Op::ByteAt(2, 11)),
                i(82, Op::Slice(2, 12, 13)),
            ],
            jump("offer", vec![80, 81, 82]),
        ),
        block(
            "offer",
            vec![u(80), u(81), b(82)],
            vec![i(10, literal(OFFER.as_bytes()))],
            read("choose", vec![80, 81, 82]),
        ),
        block(
            "choose",
            vec![u(80), u(81), b(82), b(2)],
            vec![
                i(10, Op::ConstU32(1)),
                i(11, Op::ConstU32(16)),
                i(12, Op::ConstU32(17)),
                i(83, Op::Slice(2, 10, 11)),
                i(84, Op::ByteAt(2, 12)),
                i(13, Op::ConstU32(0)),
                i(14, Op::EqU32(80, 13)),
            ],
            branch(14, "source", carry(), "decide", carry()),
        ),
        block(
            "decide",
            ctx(),
            vec![
                i(10, Op::ConstU32(u32::from(strategy == Strategy::Inspect))),
                i(11, Op::ConstU32(1)),
                i(12, Op::EqU32(10, 11)),
            ],
            branch(12, "inspect", carry(), "source", carry()),
        ),
        block(
            "inspect",
            ctx(),
            vec![i(10, literal(PROOF.as_bytes()))],
            read("verify", carry()),
        ),
        block(
            "source",
            ctx(),
            vec![i(10, literal(TABLE.as_bytes()))],
            read("lookup", carry()),
        ),
    ];
    if strategy == Strategy::Learn {
        // Beta(1,1) predictive probability of a match = (n - changes)/(n+1).
        // With positive integer weights, floor(benefit/(cost+1)) != 0
        // exactly when benefit > cost, including ties and cold-start handling.
        let q = blocks.iter_mut().find(|q| q.id == "decide").unwrap();
        q.instructions = vec![
            i(10, Op::Sub(80, 81)),
            i(11, Op::ConstU32(1)),
            i(12, Op::Add(80, 11)),
        ];
        let mut next = 13;
        let mut scale = |value: u32, k: u32| {
            let mut result = value;
            for bit in (0..k.ilog2()).rev() {
                q.instructions.push(i(next, Op::Add(result, result)));
                result = next;
                next += 1;
                if k & (1 << bit) != 0 {
                    q.instructions.push(i(next, Op::Add(result, value)));
                    result = next;
                    next += 1;
                }
            }
            result
        };
        let avoid = scale(10, 119);
        let spend = scale(12, 36);
        q.instructions.extend([
            i(60, Op::Add(spend, 11)),
            i(61, Op::Div(avoid, 60)),
            i(62, Op::ConstU32(0)),
            i(63, Op::EqU32(61, 62)),
        ]);
        q.terminator = branch(63, "source", carry(), "inspect", carry());
    }
    if strategy == Strategy::Compact {
        // 3*(n-c) >= n+1 iff floor(n/(n-c)) < 3.
        let q = blocks.iter_mut().find(|q| q.id == "decide").unwrap();
        q.instructions = vec![
            i(10, Op::Sub(80, 81)),
            i(11, Op::Div(80, 10)),
            i(12, Op::ConstU32(3)),
            i(13, Op::Div(11, 12)),
            i(14, Op::ConstU32(0)),
            i(15, Op::EqU32(13, 14)),
        ];
        q.terminator = branch(15, "inspect", carry(), "source", carry());
    }
    let mut feedback = ctx();
    feedback.push(b(2));
    blocks.push(block(
        "verify",
        feedback.clone(),
        vec![
            i(10, Op::Concat(83, 82)),
            i(11, Op::Sha256(10)),
            i(12, Op::ConstU32(33)),
            i(13, Op::ConstU32(32)),
            i(14, Op::Slice(2, 12, 13)),
            i(15, Op::EqBytes(11, 14)),
        ],
        branch(15, "emit", vec![80, 81, 83, 82], "source", carry()),
    ));
    blocks.push(block(
        "lookup",
        feedback,
        vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::ConstU32(32)),
            i(12, Op::Len(2)),
            i(13, Op::Div(12, 11)),
            i(14, Op::FindByteStrided(2, 10, 11, 13, 84)),
            i(15, Op::ConstU32(3)),
            i(16, Op::Add(14, 15)),
            i(17, Op::ConstU32(29)),
            i(85, Op::Slice(2, 16, 17)),
            i(19, Op::ConstU32(0)),
            i(20, Op::EqU32(80, 19)),
        ],
        branch(
            20,
            "emit",
            vec![80, 81, 83, 85],
            "compare",
            vec![80, 81, 82, 83, 85],
        ),
    ));
    blocks.push(block(
        "compare",
        vec![u(80), u(81), b(82), b(83), b(85)],
        vec![
            i(10, Op::EqBytes(82, 85)),
            i(11, Op::ConstU32(1)),
            i(12, Op::Add(81, 11)),
        ],
        branch(
            10,
            "emit",
            vec![80, 81, 83, 85],
            "emit",
            vec![80, 12, 83, 85],
        ),
    ));
    let write = |next: &str, next_args| Terminator::Yield {
        call: WorldCall::Write,
        args: vec![12, 13, 14],
        next: next.into(),
        next_args,
    };
    blocks.push(block(
        "emit",
        vec![u(80), u(81), b(83), b(85)],
        vec![
            i(10, literal(PREFIX.as_bytes())),
            i(11, Op::HexEncode(83)),
            i(12, Op::Concat(10, 11)),
            i(13, Op::Concat(83, 85)),
            i(14, Op::ConstU32(u32::MAX)),
        ],
        write("remember", vec![80, 81, 85]),
    ));
    blocks.push(block(
        "remember",
        vec![u(80), u(81), b(85), b(2)],
        vec![
            i(10, Op::ConstU32(1)),
            i(11, Op::Add(80, 10)),
            i(12, literal(OUT.as_bytes())),
            i(15, Op::PackByte(11)),
            i(16, Op::PackByte(81)),
            i(17, Op::Concat(15, 16)),
            i(13, Op::Concat(17, 85)),
            i(14, Op::ConstU32(u32::MAX)),
        ],
        write("done", vec![]),
    ));
    blocks.push(block(
        "done",
        vec![b(2)],
        vec![i(10, literal(b"code")), i(11, Op::JsonFieldString(2, 10))],
        Terminator::Return { value: 11 },
    ));
    if strategy == Strategy::Recent {
        // Leading one encodes length. Low bits hold up to three change flags.
        let mut shift = [0u8; 16];
        let mut buy = [0u8; 16];
        for state in 1..16u8 {
            let samples = state.ilog2() + 1;
            let changes = state.count_ones() - 1;
            shift[state as usize] = if state < 8 {
                state * 2
            } else {
                8 | ((state & 3) * 2)
            };
            buy[state as usize] = u8::from(3 * (samples - changes) > samples);
        }
        let choose = blocks.iter_mut().find(|q| q.id == "choose").unwrap();
        // Cold path starts with no observed transitions (register 10 = 1).
        if let Terminator::Branch { true_args, .. } = &mut choose.terminator {
            true_args[1] = 10;
        }
        let q = blocks.iter_mut().find(|q| q.id == "decide").unwrap();
        q.instructions = vec![
            i(10, literal(&shift)),
            i(11, Op::ByteAt(10, 81)),
            i(12, literal(&buy)),
            i(13, Op::ByteAt(12, 81)),
            i(14, Op::ConstU32(1)),
            i(15, Op::EqU32(13, 14)),
        ];
        let mut args = carry();
        args[1] = 11; // compare adds one only for a changed value
        q.terminator = branch(15, "inspect", args.clone(), "source", args);
    }
    let matched = matches!(
        strategy,
        Strategy::Matched | Strategy::NoRefresh | Strategy::Frozen | Strategy::Blind
    );
    let refresh = matched || strategy == Strategy::Refresh;
    if refresh {
        blocks.push(block(
            "refresh",
            ctx(),
            vec![
                i(10, Op::ConstU32(3)),
                i(11, Op::Mod(80, 10)),
                i(
                    12,
                    Op::ConstU32(if strategy == Strategy::NoRefresh {
                        3
                    } else {
                        0
                    }),
                ),
                i(13, Op::EqU32(11, 12)),
            ],
            branch(13, "inspect", carry(), "source", carry()),
        ));
    }
    if refresh || matches!(strategy, Strategy::Adaptive | Strategy::Decay) {
        // Thread the last paid price through the VM. Only verify sees a new receipt.
        for q in &mut blocks {
            match q.id.as_str() {
                "start" | "load" | "done" => continue,
                "cold" => q.instructions.push(i(90, Op::ConstU32(8))),
                "restore" => q
                    .instructions
                    .extend([i(91, Op::ConstU32(32)), i(90, Op::ByteAt(2, 91))]),
                _ => q.params.insert(0, u(90)),
            }
            let mut price = 90;
            match q.id.as_str() {
                "decide" => {
                    // K / (floor(n/(n-c))+1) also handles K=0.
                    q.instructions = vec![
                        i(10, Op::Sub(80, 81)),
                        i(11, Op::Div(80, 10)),
                        i(12, Op::ConstU32(1)),
                        i(13, Op::Add(11, 12)),
                        i(14, Op::ConstU32(29)),
                        i(15, Op::Add(90, 14)),
                        i(16, Op::ConstU32(119)),
                        i(17, Op::Div(16, 15)),
                        i(18, Op::Div(17, 13)),
                        i(19, Op::ConstU32(0)),
                        i(20, Op::EqU32(18, 19)),
                    ];
                    if matched {
                        // Equal-width register substitutions leave program size unchanged.
                        q.instructions
                            .splice(0..0, [i(70, Op::ConstU32(8)), i(71, Op::ConstU32(0))]);
                        for inst in &mut q.instructions {
                            match &mut inst.op {
                                Op::Add(a, 14) if strategy == Strategy::Frozen => *a = 70,
                                Op::Sub(_, b) if strategy == Strategy::Blind => *b = 71,
                                _ => {}
                            }
                        }
                    }
                    q.terminator = branch(
                        20,
                        if refresh { "refresh" } else { "source" },
                        carry(),
                        "inspect",
                        carry(),
                    );
                }
                "inspect" => {
                    if let Terminator::Yield { call, .. } = &mut q.terminator {
                        *call = WorldCall::ReadMetered;
                    }
                }
                "verify" => {
                    // Metered header adds two u64s. Fee range 1..=128 fits a byte.
                    q.instructions.iter_mut().find(|i| i.id == 12).unwrap().op = Op::ConstU32(49);
                    q.instructions
                        .extend([i(91, Op::ConstU32(1)), i(92, Op::ByteAt(2, 91))]);
                    price = 92;
                }
                "remember" => {
                    q.instructions.iter_mut().find(|i| i.id == 13).unwrap().id = 93;
                    q.instructions
                        .extend([i(94, Op::PackByte(90)), i(13, Op::Concat(93, 94))]);
                    continue;
                }
                _ => {}
            }
            let decay = strategy == Strategy::Decay && q.id == "decide";
            if decay {
                q.instructions.extend([
                    i(21, Op::ConstU32(8)),
                    i(22, Op::Add(90, 21)),
                    i(23, Op::ConstU32(2)),
                    i(24, Op::Div(22, 23)),
                ]);
            }
            // Only a voluntary skip ages the estimate. A miss keeps its receipt.
            b39_visit_edges(q, |target, args| {
                args.insert(
                    0,
                    if decay && target == "source" {
                        24
                    } else {
                        price
                    },
                )
            });
        }
    }
    let root = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    root.validate().unwrap();
    root
}

struct Record {
    inspect: bool,
    lookup: bool,
    cost: u64,
    memory: Vec<u8>,
}

fn visit(root: &Program, index: u8, value: u8, previous: &[u8], fee: u64) -> Record {
    visit_checked(root, index, value, previous, fee, None)
}

fn visit_checked(
    root: &Program,
    index: u8,
    value: u8,
    previous: &[u8],
    fee: u64,
    recent: Option<u8>,
) -> Record {
    let version = u64::from(index) + 7;
    let nonce = [index + 1; 16];
    let order = TableDemand {
        nonce,
        tag: 3,
        version,
        price: 600,
    };
    let rows = (0..64u8)
        .flat_map(|k| {
            let tag = (k * 3 + index) % 64;
            let mut row = vec![tag, 0, 29];
            row.extend([if tag == 3 { value } else { tag + index }; 29]);
            row
        })
        .collect();
    let source = TableSource {
        version,
        bytes: rows,
    };
    let cfg = Config {
        seed: 129,
        epoch_length: 128,
        a_gas_per_epoch: 3000,
        ..Config::default()
    };
    let mut w =
        World::with_committed_table_escrow(cfg, vec![source], vec![order], 600, fee).unwrap();
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let hash = root.content_hash().unwrap();
    let mut cost = 0;
    for (key, bytes) in [
        (IN.to_string(), previous.to_vec()),
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ] {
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
        cost += t.gas_charged + t.vm_gas_charged;
    }
    let (mut inspect, mut lookup, mut paid, mut saved) = (false, false, false, false);
    let mut reads = 0;
    while w.state.step < 31 {
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(t.code, Code::Ok);
        cost += t.gas_charged + t.vm_gas_charged;
        match &w.audit.last().unwrap().action {
            Some(Action::Read { key, .. }) => {
                assert!(!paid);
                match key.as_str() {
                    IN => {
                        assert_eq!(reads, 0);
                        assert_eq!(t.payload, previous);
                    }
                    OFFER => assert_eq!(reads, 1),
                    PROOF => {
                        assert_eq!(reads, 2);
                        assert_eq!(t.gas_charged, fee);
                        inspect = true;
                    }
                    TABLE => {
                        assert_eq!(reads, 2 + usize::from(inspect));
                        assert!(!lookup);
                        lookup = true;
                    }
                    _ => panic!("unexpected read"),
                }
                reads += 1;
            }
            Some(Action::Write {
                key,
                bytes,
                expected_version,
                ..
            }) => {
                assert_eq!(*expected_version, None);
                if key == OUT {
                    assert!(paid && !saved);
                    saved = true;
                } else {
                    assert!(!paid);
                    assert_eq!(
                        key,
                        &format!("{PREFIX}{}", format!("{:02x}", index + 1).repeat(16))
                    );
                    assert_eq!(bytes, &[nonce.to_vec(), vec![value; 29]].concat());
                    assert_eq!(t.a_credited, 600);
                    paid = true;
                }
            }
            None => {}
            _ => panic!("unexpected market action"),
        }
        assert_eq!(
            w.state.nodes[&NodeId::A].gas_available + cost,
            3000 + 600 * u64::from(paid)
        );
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert!(paid && saved);
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(b"Ok".to_vec()))
    );
    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a, 0);
    let export = Action::Read {
        actor: ORGANISM_ID,
        key: OUT.into(),
    };
    let t = w.tick(Some(export.clone()));
    assert_eq!(t, replay.tick(Some(export)));
    assert_eq!(t.code, Code::Ok);
    cost += t.gas_charged + t.vm_gas_charged;
    assert_eq!(w.state.nodes[&NodeId::A].gas_available + cost, 3600);
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(w.audit, replay.audit);
    let memory = t.payload;
    let changed = !previous.is_empty() && previous[2] != value;
    assert_eq!(lookup, !inspect || changed);
    let n = previous.first().copied().unwrap_or(0) + 1;
    let c = previous.get(1).copied().unwrap_or(0) + u8::from(changed);
    assert_eq!(
        memory[..31],
        [vec![n, recent.unwrap_or(c)], vec![value; 29]].concat()
    );
    Record {
        inspect,
        lookup,
        cost,
        memory,
    }
}

#[test]
fn market_memory() {
    for strategy in [Strategy::Search, Strategy::Inspect] {
        let root = market_root(strategy);
        let mut memory = vec![];
        for (index, value) in [17, 17, 39, 39, 17, 17].into_iter().enumerate() {
            let r = visit(&root, index as u8, value, &memory, 8);
            assert_eq!(r.inspect, index > 0 && strategy == Strategy::Inspect);
            println!("MARKET strategy={strategy:?} index={index} inspect={} lookup={} cost={} n={} changes={}",r.inspect,r.lookup,r.cost,r.memory[0],r.memory[1]);
            memory = r.memory;
        }
        assert_eq!(&memory[..2], &[6, 2]);
        let reset = visit(&root, 6, 17, &[], 8);
        assert!(!reset.inspect && reset.lookup);
        assert_eq!(&reset.memory[..2], &[1, 0]);
    }
}

const TAPES: [(&str, [u8; 8]); 4] = [
    ("stable", [1; 8]),
    ("volatile", [1, 2, 3, 4, 5, 6, 7, 8]),
    ("settle", [1, 2, 3, 4, 4, 4, 4, 4]),
    ("shock", [1, 1, 1, 1, 2, 3, 4, 5]),
];

#[test]
fn market_probability() {
    for strategy in [
        Strategy::Search,
        Strategy::Inspect,
        Strategy::Learn,
        Strategy::Compact,
    ] {
        let root = market_root(strategy);
        for (name, tape) in TAPES {
            let mut history = vec![];
            let mut total = 0;
            let mut path = String::new();
            for (n, &v) in tape.iter().enumerate() {
                let c = tape[..n]
                    .windows(2)
                    .filter(|pair| pair[0] != pair[1])
                    .count();
                let r = visit(&root, n as u8, v, &history, 8);
                let buy = n > 0
                    && match strategy {
                        Strategy::Search => false,
                        Strategy::Inspect => true,
                        Strategy::Learn => 119 * (n - c) > 36 * (n + 1),
                        Strategy::Compact => 3 * (n - c) > n,
                        _ => unreachable!(),
                    };
                assert_eq!(r.inspect, buy);
                path.push(if !buy {
                    'S'
                } else if r.lookup {
                    'M'
                } else {
                    'H'
                });
                total += r.cost;
                history = r.memory;
            }
            println!(
                "B39_PROB strategy={strategy:?} tape={name} path={path} cost={total} credits=4800"
            );
        }
    }
}

#[test]
fn market_probability_boundary() {
    let compact = market_root(Strategy::Compact);
    let mut history = vec![];
    for n in 0..15 {
        history = visit(&compact, n, n.min(10), &history, 8).memory;
    }
    assert_eq!(&history[..2], &[15, 10]);
    assert!(visit(&market_root(Strategy::Learn), 15, 10, &history, 8).inspect);
    assert!(!visit(&compact, 15, 10, &history, 8).inspect);
}

#[test]
fn market_price() {
    price_panel(&[
        Strategy::Compact,
        Strategy::Adaptive,
        Strategy::Refresh,
        Strategy::Decay,
    ]);
}

#[test]
fn market_price_ablation() {
    price_panel(&[
        Strategy::Matched,
        Strategy::NoRefresh,
        Strategy::Frozen,
        Strategy::Blind,
    ]);
}

fn price_panel(strategies: &[Strategy]) {
    run_panel(
        strategies,
        &[
            ("low", [1; 8], [8; 8]),
            ("high", [1; 8], [120; 8]),
            ("return", [1; 8], [8, 8, 120, 120, 8, 8, 8, 8]),
            ("moving", TAPES[1].1, [8; 8]),
        ],
    );
}

fn run_panel<const N: usize>(
    strategies: &[Strategy],
    panel: &[(&str, [u8; N], [u64; N])],
) -> Vec<(String, u64)> {
    let mut outcomes = Vec::new();
    let mut cold = None;
    let mut size = None;
    for &strategy in strategies {
        let matched = strategies[0] == Strategy::Matched;
        let root = market_root(strategy);
        if matched {
            let len = root.canonical_bytes().len();
            assert_eq!(*size.get_or_insert(len), len);
        }
        for &(name, tape, fees) in panel {
            let mut history = vec![];
            let mut total = 0;
            let mut path = String::new();
            let mut last = 8usize;
            for (n, &v) in tape.iter().enumerate() {
                let c = tape[..n]
                    .windows(2)
                    .filter(|pair| pair[0] != pair[1])
                    .count();
                let k = if matches!(
                    strategy,
                    Strategy::Compact | Strategy::Recent | Strategy::Frozen
                ) {
                    3
                } else {
                    119 / (29 + last)
                };
                let refresh = matches!(
                    strategy,
                    Strategy::Refresh | Strategy::Matched | Strategy::Frozen | Strategy::Blind
                );
                let weight = if strategy == Strategy::Blind {
                    n
                } else {
                    n - c
                };
                let mut buy = (strategy != Strategy::Search && k * weight > n)
                    || (refresh && n > 0 && n % 3 == 0);
                let recent = (strategy == Strategy::Recent).then(|| {
                    let past = &tape[n.saturating_sub(4)..n];
                    let repeats = past.windows(2).filter(|p| p[0] == p[1]).count();
                    buy = n > 0 && 3 * (1 + repeats) >= past.len() + 1;
                    tape[n.saturating_sub(3)..=n]
                        .windows(2)
                        .fold(1u8, |state, p| 2 * state + u8::from(p[0] != p[1]))
                });
                let r = visit_checked(&root, n as u8, v, &history, fees[n], recent);
                assert_eq!(r.inspect, buy);
                if matched && n == 0 {
                    assert_eq!(*cold.get_or_insert(r.cost), r.cost);
                }
                if buy {
                    last = fees[n] as usize;
                } else if strategy == Strategy::Decay {
                    last = (last + 8) / 2;
                }
                if matches!(
                    strategy,
                    Strategy::Search | Strategy::Recent | Strategy::Compact
                ) {
                    assert_eq!(r.memory.len(), 31);
                } else {
                    assert_eq!(r.memory[31..], [last as u8]);
                }
                path.push(if !buy {
                    'S'
                } else if r.lookup {
                    'M'
                } else {
                    'H'
                });
                total += r.cost;
                history = r.memory;
            }
            println!(
                "B39_PRICE strategy={strategy:?} tape={name} path={path} cost={total} credits={}",
                600 * N
            );
            outcomes.push((path, total));
        }
    }
    outcomes
}

#[test]
fn market_mixed() {
    let fees = [12, 12, 96, 96, 96, 20, 20, 20, 64, 64, 12, 12];
    let panel = [
        ("rare", "00001001000"),
        ("often", "11110110111"),
        ("rise", "00000111111"),
        ("fall", "11111000000"),
    ]
    .map(|(name, bits)| {
        let mut tape = [1u8; 12];
        let mut scores = [0.0; 2];
        for (t, y) in bits.bytes().enumerate() {
            let changed = y - b'0';
            for (score, start) in scores.iter_mut().zip([0, t.saturating_sub(3)]) {
                let c = tape[start..=t].windows(2).filter(|p| p[0] != p[1]).count();
                let prediction = (c + 1) as f64 / (t - start + 2) as f64;
                *score += (prediction - f64::from(changed)).powi(2);
            }
            tape[t + 1] = tape[t] + changed;
        }
        println!(
            "B39_SCORE tape={name} full={:.5} recent={:.5}",
            scores[0] / 11.0,
            scores[1] / 11.0
        );
        (name, tape, fees)
    });
    let strategies = [Strategy::Compact, Strategy::Recent, Strategy::Decay];
    let original = run_panel(&strategies, &panel);
    run_panel(&[Strategy::Search, Strategy::Adaptive], &panel);
    for (offset, labels) in [
        (6, ["rare6", "often6", "rise6", "fall6"]),
        (3, ["rare3", "often3", "rise3", "fall3"]),
    ] {
        let mut shifted = panel;
        for ((name, _, prices), label) in shifted.iter_mut().zip(labels) {
            *name = label;
            prices.rotate_left(offset);
        }
        let rotated = run_panel(&strategies, &shifted);
        if offset == 3 {
            for (path, _) in &rotated[2 * panel.len()..] {
                assert_eq!(path.as_bytes()[2], b'S');
            }
        }
        for ((before, a), (after, b)) in original.iter().zip(&rotated).take(2 * panel.len()) {
            assert_eq!(before, after);
            let fees_paid = |p: &[u64; 12]| {
                before
                    .bytes()
                    .zip(p)
                    .filter(|(action, _)| *action != b'S')
                    .map(|(_, fee)| *fee)
                    .sum::<u64>()
            };
            assert_eq!(a - fees_paid(&fees), b - fees_paid(&shifted[0].2));
        }
    }

    // Confirm all three predicted wins from the price-only counterfactual.
    let checks = [("check9", 9), ("check10", 10), ("check11", 11)].map(|(label, offset)| {
        let mut prices = fees;
        prices.rotate_left(offset);
        (label, panel[3].1, prices)
    });
    let results = run_panel(&[Strategy::Compact, Strategy::Search], &checks);
    for (idx, predicted) in [6827, 6871, 6863].into_iter().enumerate() {
        assert_eq!(results[idx].0, original[3].0);
        assert_eq!(results[idx].1, predicted);
        assert_eq!(results[idx + 3].1, 6882);
    }
}
