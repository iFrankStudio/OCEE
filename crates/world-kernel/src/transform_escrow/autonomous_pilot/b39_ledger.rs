use super::*;
#[path = "b39_timing.rs"]
mod timing;

const OFFER: &str = "/public/E001/transform";
const SOURCE: &str = "/public/E001/compose";
const PROOF: &str = "/sys/table-commitment";
const PREFIX: &str = "/self/artifact-result/";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Policy {
    Search,
    Inspect,
    Ledger,
    Lean,
    Marginal,
    Recheck,
    Settled,
    Cached,
    Recover,
    BareVerify,
    Calibrate,
    Matched,
    Commit,
    Quit,
}

fn trader(policy: Policy, count: u32) -> Program {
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
        call: WorldCall::ReadMetered,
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
    // 80 and 81 are the most recent whole-order debits for search and inspection.
    // 82 last result, 83 journal, 84 nonce, 85 tag, 86 subtotal, 87 inspected.
    let state = || vec![u(80), u(81), b(82), b(83)];
    let ctx = || vec![u(80), u(81), b(82), b(83), b(84), u(85), u(86), u(87)];
    let carry = || vec![80, 81, 82, 83, 84, 85, 86, 87];
    let feedback = || {
        let mut v = ctx();
        v.push(b(2));
        v
    };
    // Each fee is checked to fit in a byte by the world-side auditor.
    let meter = || {
        [
            i(40, Op::ConstU32(1)),
            i(41, Op::ConstU32(9)),
            i(42, Op::ByteAt(2, 40)),
            i(43, Op::ByteAt(2, 41)),
            i(44, Op::Add(42, 43)),
        ]
    };
    let mut offer = meter().to_vec();
    offer.extend([
        i(11, Op::ConstU32(17)),
        i(12, Op::ConstU32(16)),
        i(13, Op::ConstU32(33)),
        i(84, Op::Slice(2, 11, 12)),
        i(85, Op::ByteAt(2, 13)),
        i(14, Op::ConstU32(0)),
        i(15, Op::EqU32(80, 14)),
    ]);
    let mut verify = meter().to_vec();
    verify.extend([
        i(45, Op::Add(86, 44)),
        i(11, Op::Concat(84, 82)),
        i(12, Op::Sha256(11)),
        i(13, Op::ConstU32(49)),
        i(14, Op::ConstU32(32)),
        i(15, Op::Slice(2, 13, 14)),
        i(16, Op::EqBytes(12, 15)),
    ]);
    let mut lookup = meter().to_vec();
    lookup.extend([
        i(45, Op::Add(86, 44)),
        i(11, Op::ConstU32(17)),
        i(12, Op::ConstU32(32)),
        i(13, Op::Len(2)),
        i(14, Op::Div(13, 12)),
        i(15, Op::FindByteStrided(2, 11, 12, 14, 85)),
        i(16, Op::ConstU32(3)),
        i(17, Op::Add(15, 16)),
        i(18, Op::ConstU32(29)),
        i(19, Op::Slice(2, 17, 18)),
    ]);
    let marginal = matches!(
        policy,
        Policy::Marginal | Policy::Recheck | Policy::Settled | Policy::Cached | Policy::Recover
    );
    if marginal {
        offer.drain(..5);
        offer.push(i(44, Op::ConstU32(0)));
    }
    let mut blocks = if matches!(
        policy,
        Policy::BareVerify | Policy::Calibrate | Policy::Matched | Policy::Commit | Policy::Quit
    ) {
        let plain = |next: &str, next_args| Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![10],
            next: next.into(),
            next_args,
        };
        vec![
            block(
                "start",
                vec![b(0)],
                vec![i(10, literal(b""))],
                jump("round", vec![10, 10]),
            ),
            block(
                "round",
                vec![b(82), b(2)],
                vec![],
                Terminator::RepeatBounded {
                    limit: count,
                    body: "offer".into(),
                    body_args: vec![82],
                    done: "done".into(),
                    done_args: vec![],
                },
            ),
            block(
                "offer",
                vec![b(82)],
                vec![i(10, literal(OFFER.as_bytes()))],
                plain("choose", vec![82]),
            ),
            block(
                "choose",
                vec![b(82), b(2)],
                vec![
                    i(11, Op::ConstU32(1)),
                    i(12, Op::ConstU32(16)),
                    i(13, Op::ConstU32(17)),
                    i(84, Op::Slice(2, 11, 12)),
                    i(85, Op::ByteAt(2, 13)),
                    i(14, Op::Len(82)),
                    i(15, Op::ConstU32(0)),
                    i(16, Op::EqU32(14, 15)),
                ],
                branch(16, "source", vec![84, 85], "inspect", vec![82, 84, 85]),
            ),
            block(
                "inspect",
                vec![b(82), b(84), u(85)],
                vec![i(10, literal(PROOF.as_bytes()))],
                plain("verify", vec![82, 84, 85]),
            ),
            block(
                "verify",
                vec![b(82), b(84), u(85), b(2)],
                vec![
                    i(11, Op::Concat(84, 82)),
                    i(12, Op::Sha256(11)),
                    i(13, Op::ConstU32(33)),
                    i(14, Op::ConstU32(32)),
                    i(15, Op::Slice(2, 13, 14)),
                    i(16, Op::EqBytes(12, 15)),
                ],
                branch(16, "emit", vec![84, 82], "source", vec![84, 85]),
            ),
            block(
                "source",
                vec![b(84), u(85)],
                vec![i(10, literal(SOURCE.as_bytes()))],
                plain("lookup", vec![84, 85]),
            ),
            block(
                "lookup",
                vec![b(84), u(85), b(2)],
                vec![
                    i(11, Op::ConstU32(1)),
                    i(12, Op::ConstU32(32)),
                    i(13, Op::Len(2)),
                    i(14, Op::Div(13, 12)),
                    i(15, Op::FindByteStrided(2, 11, 12, 14, 85)),
                    i(16, Op::ConstU32(3)),
                    i(17, Op::Add(15, 16)),
                    i(18, Op::ConstU32(29)),
                    i(19, Op::Slice(2, 17, 18)),
                ],
                jump("emit", vec![84, 19]),
            ),
            block(
                "emit",
                vec![b(84), b(82)],
                vec![
                    i(20, literal(PREFIX.as_bytes())),
                    i(21, Op::HexEncode(84)),
                    i(22, Op::Concat(20, 21)),
                    i(23, Op::Concat(84, 82)),
                    i(24, Op::ConstU32(u32::MAX)),
                ],
                Terminator::Yield {
                    call: WorldCall::Write,
                    args: vec![22, 23, 24],
                    next: "round".into(),
                    next_args: vec![82],
                },
            ),
            block(
                "done",
                vec![],
                vec![i(10, literal(b""))],
                Terminator::Return { value: 10 },
            ),
        ]
    } else if policy == Policy::Lean {
        // Direct lookup baseline pays for neither a journal nor a verifier.
        let plain = |next: &str, next_args| Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![10],
            next: next.into(),
            next_args,
        };
        vec![
            block("start", vec![b(0)], vec![], jump("round", vec![0])),
            block(
                "round",
                vec![b(2)],
                vec![],
                Terminator::RepeatBounded {
                    limit: count,
                    body: "offer".into(),
                    body_args: vec![],
                    done: "done".into(),
                    done_args: vec![],
                },
            ),
            block(
                "offer",
                vec![],
                vec![i(10, literal(OFFER.as_bytes()))],
                plain("source", vec![]),
            ),
            block(
                "source",
                vec![b(2)],
                vec![
                    i(10, literal(SOURCE.as_bytes())),
                    i(11, Op::ConstU32(1)),
                    i(12, Op::ConstU32(16)),
                    i(13, Op::ConstU32(17)),
                    i(84, Op::Slice(2, 11, 12)),
                    i(85, Op::ByteAt(2, 13)),
                ],
                plain("lookup", vec![84, 85]),
            ),
            block(
                "lookup",
                vec![b(84), u(85), b(2)],
                vec![
                    i(11, Op::ConstU32(1)),
                    i(12, Op::ConstU32(32)),
                    i(13, Op::Len(2)),
                    i(14, Op::Div(13, 12)),
                    i(15, Op::FindByteStrided(2, 11, 12, 14, 85)),
                    i(16, Op::ConstU32(3)),
                    i(17, Op::Add(15, 16)),
                    i(18, Op::ConstU32(29)),
                    i(19, Op::Slice(2, 17, 18)),
                    i(20, literal(PREFIX.as_bytes())),
                    i(21, Op::HexEncode(84)),
                    i(22, Op::Concat(20, 21)),
                    i(23, Op::Concat(84, 19)),
                    i(24, Op::ConstU32(u32::MAX)),
                ],
                Terminator::Yield {
                    call: WorldCall::Write,
                    args: vec![22, 23, 24],
                    next: "round".into(),
                    next_args: vec![],
                },
            ),
            block(
                "done",
                vec![],
                vec![i(10, literal(b""))],
                Terminator::Return { value: 10 },
            ),
        ]
    } else {
        vec![
            block(
                "start",
                vec![b(0)],
                vec![i(10, Op::ConstU32(0)), i(11, literal(b""))],
                jump("round", vec![10, 10, 11, 11]),
            ),
            block(
                "round",
                state(),
                vec![],
                Terminator::RepeatBounded {
                    limit: count,
                    body: "offer".into(),
                    body_args: vec![80, 81, 82, 83],
                    done: "done".into(),
                    done_args: vec![83],
                },
            ),
            block(
                "offer",
                state(),
                vec![i(10, literal(OFFER.as_bytes()))],
                read("decide", vec![80, 81, 82, 83]),
            ),
            block(
                "decide",
                vec![u(80), u(81), b(82), b(83), b(2)],
                offer,
                branch(
                    15,
                    "source",
                    vec![80, 81, 82, 83, 84, 85, 44, 14],
                    "compare",
                    vec![80, 81, 82, 83, 84, 85, 44, 14],
                ),
            ),
            block(
                "compare",
                ctx(),
                vec![
                    i(
                        11,
                        match policy {
                            Policy::Ledger
                            | Policy::Marginal
                            | Policy::Recheck
                            | Policy::Settled
                            | Policy::Cached
                            | Policy::Recover => Op::Div(81, 80),
                            Policy::Inspect
                            | Policy::BareVerify
                            | Policy::Calibrate
                            | Policy::Matched
                            | Policy::Commit
                            | Policy::Quit => Op::ConstU32(0),
                            Policy::Lean | Policy::Search => Op::ConstU32(1),
                        },
                    ),
                    i(12, Op::ConstU32(0)),
                    i(13, Op::EqU32(11, 12)),
                    i(14, Op::ConstU32(1)),
                ],
                branch(
                    13,
                    "inspect",
                    vec![80, 81, 82, 83, 84, 85, 86, 14],
                    "source",
                    carry(),
                ),
            ),
            block(
                "inspect",
                ctx(),
                vec![i(10, literal(PROOF.as_bytes()))],
                read("verify", carry()),
            ),
            block(
                "verify",
                feedback(),
                verify,
                branch(
                    16,
                    "emit",
                    vec![80, 81, 82, 83, 84, 45, 87],
                    "source",
                    vec![80, 81, 82, 83, 84, 85, 45, 87],
                ),
            ),
            block(
                "source",
                ctx(),
                vec![i(10, literal(SOURCE.as_bytes()))],
                read("lookup", carry()),
            ),
            block(
                "lookup",
                feedback(),
                lookup,
                jump("emit", vec![80, 81, 19, 83, 84, 45, 87]),
            ),
            block(
                "emit",
                vec![u(80), u(81), b(82), b(83), b(84), u(86), u(87)],
                vec![
                    i(10, literal(PREFIX.as_bytes())),
                    i(11, Op::HexEncode(84)),
                    i(12, Op::Concat(10, 11)),
                    i(13, Op::Concat(84, 82)),
                    i(14, Op::ConstU32(u32::MAX)),
                ],
                Terminator::Yield {
                    call: WorldCall::Write,
                    args: vec![12, 13, 14],
                    next: "book".into(),
                    next_args: vec![80, 81, 82, 83, 86, 87],
                },
            ),
            block(
                "book",
                vec![u(80), u(81), b(82), b(83), u(86), u(87), b(2)],
                vec![
                    i(10, literal(b"gas_charged")),
                    i(11, literal(b"vm_gas_charged")),
                    i(12, literal(b"a_credited")),
                    i(13, Op::JsonFieldU32(2, 10)),
                    i(14, Op::JsonFieldU32(2, 11)),
                    i(15, Op::JsonFieldU32(2, 12)),
                    i(16, Op::Add(86, 13)),
                    i(17, Op::Add(16, 14)),
                    i(18, Op::PackU16Le(17)),
                    i(19, Op::PackU16Le(15)),
                    i(20, Op::Concat(18, 19)),
                    i(21, Op::Concat(83, 20)),
                    i(22, Op::ConstU32(0)),
                    i(23, Op::EqU32(87, 22)),
                ],
                branch(
                    23,
                    "round",
                    vec![17, 81, 82, 21],
                    "round",
                    vec![80, 17, 82, 21],
                ),
            ),
            block(
                "done",
                vec![b(83)],
                vec![],
                Terminator::Return { value: 83 },
            ),
        ]
    };
    if marginal {
        for q in &mut blocks {
            match q.id.as_str() {
                "round" => {
                    if let Terminator::RepeatBounded { done_args, .. } = &mut q.terminator {
                        *done_args = vec![80, 81];
                    }
                }
                "book" => {
                    q.instructions = vec![i(22, Op::ConstU32(0)), i(23, Op::EqU32(87, 22))];
                    let debit =
                        if matches!(policy, Policy::Settled | Policy::Cached | Policy::Recover) {
                            q.instructions.extend([
                                i(10, literal(b"vm_gas_charged")),
                                i(11, Op::JsonFieldU32(2, 10)),
                                i(12, Op::Add(86, 11)),
                            ]);
                            12
                        } else {
                            86
                        };
                    q.terminator = branch(
                        23,
                        "round",
                        vec![debit, 81, 82, 83],
                        "round",
                        vec![80, debit, 82, 83],
                    );
                }
                "done" => {
                    *q = block(
                        "done",
                        vec![u(80), u(81)],
                        vec![
                            i(10, Op::PackU16Le(80)),
                            i(11, Op::PackU16Le(81)),
                            i(12, Op::Concat(10, 11)),
                        ],
                        Terminator::Return { value: 12 },
                    )
                }
                _ => {}
            }
        }
    }
    if matches!(policy, Policy::Cached | Policy::Recover) {
        // Use a zero subtotal only on a hit with a previous paid observation.
        let q = blocks.iter_mut().find(|q| q.id == "verify").unwrap();
        if let Terminator::Branch { if_true, .. } = &mut q.terminator {
            *if_true = "hit".into();
        }
        blocks.push(block(
            "hit",
            vec![u(80), u(81), b(82), b(83), b(84), u(86), u(87)],
            vec![i(10, Op::ConstU32(0)), i(11, Op::EqU32(81, 10))],
            branch(
                11,
                "emit",
                vec![80, 81, 82, 83, 84, 86, 87],
                "emit",
                vec![80, 81, 82, 83, 84, 10, 87],
            ),
        ));
        let q = blocks.iter_mut().find(|q| q.id == "book").unwrap();
        q.id = "settle".into();
        let params = q.params.clone();
        blocks.push(block(
            "book",
            params,
            vec![i(10, Op::ConstU32(0)), i(11, Op::EqU32(86, 10))],
            branch(
                11,
                "round",
                vec![80, 81, 82, 83],
                "settle",
                vec![80, 81, 82, 83, 86, 87, 2],
            ),
        ));
    }
    if matches!(policy, Policy::Recover | Policy::Recheck) {
        // In the compact program the journal slot is free. Mark actual misses
        // so an expensive but correct inspection never triggers a retry.
        let q = blocks.iter_mut().find(|q| q.id == "verify").unwrap();
        q.instructions.push(i(46, literal(b"m")));
        if let Terminator::Branch { false_args, .. } = &mut q.terminator {
            false_args[3] = 46;
        }
        let q = blocks.iter_mut().find(|q| q.id == "lookup").unwrap();
        q.instructions.push(i(46, Op::EqBytes(82, 19)));
        let args = vec![80, 81, 19, 83, 84, 45, 87];
        q.terminator = branch(46, "repeat", args.clone(), "emit", args);
        blocks.push(block(
            "repeat",
            vec![u(80), u(81), b(82), b(83), b(84), u(86), u(87)],
            vec![
                i(10, literal(b"m")),
                i(11, Op::EqBytes(83, 10)),
                i(12, literal(b"")),
                i(13, Op::ConstU32(0)),
            ],
            branch(
                11,
                "emit",
                vec![80, 13, 82, 12, 84, 86, 87],
                "emit",
                vec![80, 81, 82, 83, 84, 86, 87],
            ),
        ));
    }
    if matches!(
        policy,
        Policy::Calibrate | Policy::Matched | Policy::Commit | Policy::Quit
    ) {
        // 80 is zero only before the first sale. 81 tracks the paid proof fee,
        // which is constant in this FIFO contract. Never parse later writes.
        for q in &mut blocks {
            let mut paid = 81;
            if q.id == "start" {
                q.instructions
                    .extend([i(80, Op::ConstU32(0)), i(81, Op::ConstU32(0))]);
            } else if q.id == "done" {
                continue;
            } else {
                q.params.splice(0..0, [u(80), u(81)]);
            }
            match q.id.as_str() {
                "choose" => {
                    q.instructions.truncate(5);
                    q.instructions.extend([
                        i(14, Op::Add(81, 11)),
                        i(15, Op::Div(80, 14)),
                        i(16, Op::ConstU32(0)),
                        i(17, Op::EqU32(15, 16)),
                    ]);
                    q.terminator = branch(17, "source", vec![84, 85], "inspect", vec![82, 84, 85]);
                }
                "inspect" => {
                    if let Terminator::Yield { call, .. } = &mut q.terminator {
                        *call = WorldCall::ReadMetered;
                    }
                }
                "verify" => {
                    q.instructions.iter_mut().find(|i| i.id == 13).unwrap().op = Op::ConstU32(49);
                    q.instructions
                        .extend([i(17, Op::ConstU32(1)), i(18, Op::ByteAt(2, 17))]);
                    paid = if policy == Policy::Commit { 17 } else { 18 };
                }
                "emit" => {
                    if let Terminator::Yield { next, .. } = &mut q.terminator {
                        *next = "posted".into();
                    }
                }
                _ => {}
            }
            b39_visit_edges(q, |target, args| {
                if target != "done" {
                    args.splice(0..0, [80, paid]);
                }
            });
        }
        blocks.push(block(
            "posted",
            vec![u(80), u(81), b(82), b(2)],
            vec![i(10, Op::ConstU32(0)), i(11, Op::EqU32(80, 10))],
            branch(11, "sample", vec![81, 82, 2], "round", vec![80, 81, 82, 2]),
        ));
        let mut sample = vec![
            i(10, literal(b"vm_gas_charged")),
            i(11, Op::JsonFieldU32(2, 10)),
        ];
        if policy != Policy::Calibrate {
            sample.push(i(12, Op::ConstU32(1)));
        }
        let threshold = if policy == Policy::Quit { 12 } else { 11 };
        blocks.push(block(
            "sample",
            vec![u(81), b(82), b(2)],
            sample,
            jump("round", vec![threshold, 81, 82, 2]),
        ));
    }
    let p = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    p.validate().unwrap();
    p
}

struct Batch {
    setup: u64,
    costs: Vec<u64>,
    tail: u64,
    path: String,
    measured: Option<u64>,
}
impl Batch {
    fn total(&self) -> u64 {
        self.setup + self.costs.iter().sum::<u64>() + self.tail
    }
}

fn batch(policy: Policy, rows: u8, fee: u64, values: &[u8]) -> Batch {
    paid_batch(policy, rows, fee, values, 300)
}

fn paid_batch(policy: Policy, rows: u8, fee: u64, values: &[u8], price: u64) -> Batch {
    execute_batch(
        policy,
        rows,
        fee,
        values,
        price,
        trader(policy, values.len() as u32),
        None,
    )
    .0
}

fn execute_batch(
    policy: Policy,
    rows: u8,
    fee: u64,
    values: &[u8],
    price: u64,
    root: Program,
    history: Option<&[u8]>,
) -> (Batch, Vec<u8>) {
    let mut sources = vec![];
    let mut orders = vec![];
    for (n, &value) in values.iter().enumerate() {
        if n == 0 || value != values[n - 1] {
            sources.push(TableSource {
                version: sources.len() as u64 + 1,
                bytes: (0..rows)
                    .flat_map(|k| {
                        let tag = (k * 3) % rows;
                        let mut row = vec![tag, 0, 29];
                        row.extend([if tag == 3 { value } else { tag }; 29]);
                        row
                    })
                    .collect(),
            });
        }
        orders.push(TableDemand {
            nonce: [n as u8 + 1; 16],
            tag: 3,
            version: sources.len() as u64,
            price,
        });
    }
    let cfg = Config {
        seed: 129,
        epoch_length: 128,
        a_gas_per_epoch: 3000,
        ..Config::default()
    };
    let mut w =
        World::with_committed_table_escrow(cfg, sources, orders, values.len() as u64 * price, fee)
            .unwrap();
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    // Some(empty) exports only the program selection, without a memory file.
    let carried = history.filter(|bytes| !bytes.is_empty());
    let input = carried.map(|bytes| ("/self/in".to_string(), bytes.to_vec()));
    for (key, bytes) in input.into_iter().chain([
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ]) {
        let input_bytes = (key == "/self/in").then_some(bytes.len());
        let a = Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        };
        let t = w.tick(Some(a.clone()));
        assert_eq!(t, replay.tick(Some(a)));
        assert_eq!(t.code, Code::Ok);
        if let Some(len) = input_bytes {
            println!(
                "INPUT_WRITE len={len} cost={}",
                t.gas_charged + t.vm_gas_charged
            );
        }
        setup += t.gas_charged + t.vm_gas_charged;
    }
    let mut costs = vec![];
    let mut path = String::new();
    let mut journal = vec![];
    let (mut direct, mut checked) = (0, 0);
    let mut sample = 0;
    let mut stale = false;
    let mut fixed = None;
    let mut offer_fee = 0;
    let mut route = 0;
    let mut subtotal = 0;
    let mut measured = None;
    let mut imported = false;
    let mut reads = vec![];
    while w.state.step < 127 {
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(t.code, Code::Ok);
        subtotal += t.gas_charged + t.vm_gas_charged;
        let n = costs.len();
        match &w.audit.last().unwrap().action {
            Some(Action::Read { key, .. }) => {
                assert!(t.gas_charged < 256 && t.vm_gas_charged < 256);
                assert_eq!(t.a_credited, 0);
                if key == OFFER {
                    offer_fee = t.gas_charged;
                }
                if key == PROOF || key == SOURCE {
                    route += t.gas_charged + t.vm_gas_charged;
                }
                if key == PROOF {
                    assert_eq!(t.gas_charged, fee);
                }
                if key == "/sys/resource-status" {
                    assert!(
                        history.is_some()
                            && imported == carried.is_some()
                            && measured.is_none()
                            && n == values.len()
                    );
                    let v: serde_json::Value = serde_json::from_slice(&t.payload).unwrap();
                    measured = Some(w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(v["a_available"].as_u64(), measured);
                } else if key == "/self/in" {
                    assert!(!imported && n == values.len());
                    assert_eq!(Some(t.payload.as_slice()), carried);
                    imported = true;
                } else {
                    reads.push(key.clone());
                }
            }
            Some(Action::Write { key, bytes, .. }) => {
                assert_eq!(
                    key,
                    &format!("{PREFIX}{}", format!("{:02x}", n + 1).repeat(16))
                );
                assert_eq!(
                    bytes,
                    &[vec![n as u8 + 1; 16], vec![values[n]; 29]].concat()
                );
                assert_eq!(t.a_credited, price);
                if n == 0 {
                    sample = t.vm_gas_charged;
                }
                let buy = n > 0
                    && match policy {
                        Policy::Quit => n == 1,
                        Policy::Commit => true,
                        Policy::Matched | Policy::Calibrate => n == 1 || fee < sample,
                        Policy::Lean | Policy::Search => false,
                        Policy::Inspect | Policy::BareVerify => true,
                        Policy::Ledger
                        | Policy::Marginal
                        | Policy::Recheck
                        | Policy::Settled
                        | Policy::Cached
                        | Policy::Recover => checked < direct,
                    };
                let mut expected = vec![OFFER];
                if buy {
                    expected.push(PROOF);
                }
                let miss = buy && values[n] != values[n - 1];
                if !buy || miss {
                    expected.push(SOURCE);
                }
                assert_eq!(reads, expected);
                reads.clear();
                assert_eq!(
                    *fixed.get_or_insert((offer_fee, t.gas_charged)),
                    (offer_fee, t.gas_charged)
                );
                if matches!(policy, Policy::Settled | Policy::Cached | Policy::Recover) {
                    route += t.vm_gas_charged;
                }
                let observed = if matches!(
                    policy,
                    Policy::Marginal
                        | Policy::Recheck
                        | Policy::Settled
                        | Policy::Cached
                        | Policy::Recover
                ) {
                    route
                } else {
                    subtotal
                };
                if buy {
                    if matches!(policy, Policy::Cached | Policy::Recover) && !miss && checked > 0 {
                        assert_eq!(checked, observed);
                    }
                    checked = observed;
                } else {
                    direct = observed;
                }
                if matches!(policy, Policy::Recover | Policy::Recheck) {
                    if miss {
                        stale = true;
                    }
                    if stale && !buy && n > 0 && values[n] == values[n - 1] {
                        checked = 0;
                        stale = false;
                    }
                }
                route = 0;
                path.push(if !buy {
                    'S'
                } else if miss {
                    'M'
                } else {
                    'H'
                });
                journal.extend(u16::try_from(subtotal).unwrap().to_le_bytes());
                journal.extend(u16::try_from(price).unwrap().to_le_bytes());
                costs.push(subtotal);
                subtotal = 0;
            }
            None => {}
            _ => panic!("unexpected action"),
        }
        assert_eq!(
            w.state.nodes[&NodeId::A].gas_available + setup + costs.iter().sum::<u64>() + subtotal,
            3000 + price * costs.len() as u64
        );
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert_eq!(costs.len(), values.len());
    if matches!(
        policy,
        Policy::Marginal | Policy::Recheck | Policy::Settled | Policy::Cached | Policy::Recover
    ) {
        journal = [direct, checked]
            .into_iter()
            .flat_map(|a| u16::try_from(a).unwrap().to_le_bytes())
            .collect();
    }
    assert_eq!(imported, carried.is_some());
    let Some(Value::Bytes(output)) = &w.state.organisms[&ORGANISM_ID].last_return else {
        panic!("missing batch result")
    };
    let expected = if matches!(
        policy,
        Policy::Lean
            | Policy::BareVerify
            | Policy::Calibrate
            | Policy::Matched
            | Policy::Commit
            | Policy::Quit
    ) {
        vec![]
    } else {
        journal
    };
    let memory = output
        .strip_prefix(expected.as_slice())
        .expect("wrong journal")
        .to_vec();
    if history.is_none() {
        assert!(memory.is_empty());
    }
    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a, 0);
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(w.audit, replay.audit);
    let result = Batch {
        setup,
        costs,
        tail: subtotal,
        path,
        measured,
    };
    println!("LEDGER price={price} policy={policy:?} rows={rows} fee={fee} n={} path={} setup={setup} costs={:?} sample={sample} tail={subtotal} direct={direct} checked={checked} total={}",values.len(),result.path,result.costs,result.total());
    (result, memory)
}

#[test]
fn ledger_prices() {
    for rows in [16, 64] {
        for fee in [8, 120] {
            for policy in [Policy::Ledger, Policy::Search, Policy::Inspect] {
                batch(policy, rows, fee, &[7; 6]);
            }
        }
    }
}

#[test]
fn ledger_batch() {
    let mut reset = 0;
    for n in 1..=20 {
        reset += batch(Policy::Ledger, 64, 8, &[7]).total();
        if ![1, 2, 4, 8, 12, 20].contains(&n) {
            continue;
        }
        let orders = vec![7; n];
        let ledger = batch(Policy::Ledger, 64, 8, &orders).total();
        let lean = batch(Policy::Lean, 64, 8, &orders).total();
        if n == 1 {
            assert_eq!(ledger, reset);
        } else {
            assert!(ledger < reset);
        }
        println!(
            "AMORT n={n} reset={reset} ledger={ledger} lean={lean} credits={}",
            300 * n
        );
    }
}

#[test]
fn ledger_margin() {
    for n in 1..=20 {
        let orders = vec![7; n];
        let lean = batch(Policy::Lean, 64, 8, &orders).total();
        let cost = batch(Policy::Marginal, 64, 8, &orders).total();
        println!(
            "MARGIN n={n} lean={lean} cost={cost} saving={}",
            lean as i64 - cost as i64
        );
    }
    for rows in [16, 64] {
        for fee in [8, 120] {
            batch(Policy::Marginal, rows, fee, &[7; 6]);
            batch(Policy::Marginal, rows, fee, &[1, 2, 3, 4, 5, 6]);
        }
    }
}

#[test]
fn ledger_settlement() {
    for fee in [8, 40, 80, 120] {
        for policy in [
            Policy::Lean,
            Policy::Marginal,
            Policy::Settled,
            Policy::Ledger,
        ] {
            batch(policy, 64, fee, &[7; 12]);
        }
    }
}

#[test]
fn ledger_cache() {
    for fee in [8, 40, 80, 120] {
        batch(Policy::Cached, 64, fee, &[7; 12]);
        for policy in [Policy::Lean, Policy::Settled, Policy::Cached] {
            batch(policy, 64, fee, &[7; 20]);
            if fee <= 40 {
                let mut shock = [7; 20];
                shock[3..].fill(8);
                batch(policy, 64, fee, &shock);
            }
        }
    }
}

#[test]
fn ledger_recovery() {
    for fee in [8, 40, 120] {
        for pattern in ["stable", "shock", "burst", "cycle"] {
            if fee == 120 && pattern != "stable" {
                continue;
            }
            let orders: Vec<u8> = (0..20)
                .map(|n| match pattern {
                    "stable" => 1,
                    "shock" => 1 + u8::from(n >= 3),
                    "burst" => n.min(5),
                    _ => (n / 3).min(5),
                })
                .collect();
            let cached = batch(Policy::Cached, 64, fee, &orders);
            let recover = batch(Policy::Recover, 64, fee, &orders);
            println!(
                "RECOVER pattern={pattern} fee={fee} cached={} recover={} path={}",
                cached.total(),
                recover.total(),
                recover.path
            );
        }
    }
}

#[test]
fn ledger_controls() {
    for rows in [16, 64] {
        for fee in [8, 40, 88, 96] {
            batch(Policy::Calibrate, rows, fee, &[7; 6]);
        }
    }
    for fee in [8, 40, 120] {
        for cycle in [false, true] {
            let orders: Vec<u8> = (0..20)
                .map(|n| if cycle { (n / 3).min(5) } else { 1 })
                .collect();
            let totals = [
                Policy::Lean,
                Policy::BareVerify,
                Policy::Cached,
                Policy::Recover,
                Policy::Calibrate,
            ]
            .map(|p| batch(p, 64, fee, &orders).total());
            println!("CONTROL fee={fee} cycle={cycle} costs={totals:?}");
        }
    }
}

#[test]
fn ledger_transfer() {
    for rows in [16, 64] {
        for fee in [16, 64, 112] {
            for burst in [false, true] {
                let orders: Vec<u8> = (0..16)
                    .map(|n| if burst { n.min(5) } else { u8::from(n >= 4) })
                    .collect();
                let totals = [Policy::Lean, Policy::BareVerify, Policy::Calibrate]
                    .map(|p| batch(p, rows, fee, &orders).total());
                let arms = [Policy::Matched, Policy::Commit, Policy::Quit];
                let sizes = arms.map(|p| trader(p, 16).canonical_bytes().len());
                assert_eq!(sizes, [sizes[0]; 3]);
                let runs = arms.map(|p| batch(p, rows, fee, &orders));
                for other in &runs[1..] {
                    assert_eq!(runs[0].setup, other.setup);
                    assert_eq!(runs[0].costs[..2], other.costs[..2]);
                }
                let matched = runs.map(|r| r.total());
                println!("MATCHED rows={rows} fee={fee} burst={burst} costs={matched:?}");
                println!("TRANSFER rows={rows} fee={fee} burst={burst} costs={totals:?}");
            }
        }
    }
}

#[test]
fn ledger_payback() {
    for fee in [8, 40] {
        for policy in [
            Policy::Lean,
            Policy::BareVerify,
            Policy::Calibrate,
            Policy::Marginal,
            Policy::Ledger,
        ] {
            for n in [4, 8, 12, 16, 20, 24] {
                let r = paid_batch(policy, 64, fee, &vec![7; n], 120);
                println!(
                    "PAYBACK policy={policy:?} fee={fee} n={n} net={} last={}",
                    120 * n as i64 - r.total() as i64,
                    120 - *r.costs.last().unwrap() as i64
                );
            }
        }
    }

    for (policy, fee, n) in [
        (Policy::BareVerify, 8, 7),
        (Policy::Calibrate, 8, 10),
        (Policy::Marginal, 8, 14),
        (Policy::BareVerify, 40, 20),
    ] {
        let net = |size: usize, shock: bool| {
            let mut orders = vec![7; size];
            if shock {
                orders[3..].fill(8);
            }
            120 * size as i64 - paid_batch(policy, 64, fee, &orders, 120).total() as i64
        };
        let before = net(n - 1, false);
        let at = net(n, false);
        assert!(before < 0 && at >= 0);
        let changed = net(n, true);
        let end = net(24, true);
        println!("BOUNDARY policy={policy:?} fee={fee} n={n} before={before} at={at} changed={changed} end={end}");
    }
}

// A single miss can otherwise overturn a profitable batch. Check recovery
// separately from the original, frozen nine-experiment accounting panel.
#[test]
fn ledger_recheck() {
    for pattern in ["stable", "shock", "cycle"] {
        let orders: Vec<u8> = (0..24)
            .map(|n| match pattern {
                "stable" => 1,
                "shock" => 1 + u8::from(n >= 3),
                _ => (n / 3).min(5),
            })
            .collect();
        let old = paid_batch(Policy::Marginal, 64, 8, &orders, 120);
        let new = paid_batch(Policy::Recheck, 64, 8, &orders, 120);
        if pattern == "shock" {
            assert!(new.path.starts_with("SHHMSH"));
            assert!(new.total() < old.total());
        }
        println!(
            "RECHECK pattern={pattern} old={} new={} path={}",
            2880 - old.total() as i64,
            2880 - new.total() as i64,
            new.path
        );
    }
    for (p, n) in [(Policy::BareVerify, 9), (Policy::Calibrate, 13)] {
        let net = |size: usize| {
            let mut orders = vec![7; size];
            orders[3..].fill(8);
            120 * size as i64 - paid_batch(p, 64, 8, &orders, 120).total() as i64
        };
        let before = net(n - 1);
        let at = net(n);
        assert!(before < 0 && at >= 0);
        println!("DELAY policy={p:?} n={n} before={before} at={at}");
    }

    for position in 2..=24 {
        let mut orders = [7; 24];
        orders[position - 1..].fill(8);
        let old = paid_batch(Policy::Marginal, 64, 8, &orders, 120);
        let new = paid_batch(Policy::Recheck, 64, 8, &orders, 120);
        let suffix = &new.path[position - 1..];
        assert_eq!(
            suffix,
            if position == 24 {
                "M".into()
            } else {
                format!("MS{}", "H".repeat(23 - position))
            }
        );
        println!(
            "TIMING position={position} old={} new={}",
            2880 - old.total() as i64,
            2880 - new.total() as i64
        );
    }
}
