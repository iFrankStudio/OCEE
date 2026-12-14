//! B39f.24: routing, persistence and delayed publication experiments.
use super::*;

// Preserve the mandatory exit flag and emit a separate scheduling byte.
// The launcher still has to execute the requested skip and retain the state.
fn route_program(slice: bool, absolute: bool) -> Program {
    let mut root = carry_program();
    let body = &mut root.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap()
        .instructions;
    if slice {
        body.retain(|x| x.id != 21);
        body.iter_mut().find(|x| x.id == 25).unwrap().op = Op::Slice(2, 20, 10);
    }
    body.pop();
    let ins = |id, op| Instruction { id, op };
    if absolute {
        body.extend([
            ins(27, Op::ConstU32(254)),
            ins(28, Op::Add(27, 13)),
            ins(29, Op::PackByte(28)),
        ]);
    }
    body.extend([
        ins(30, Op::Concat(26, if absolute { 29 } else { 14 })),
        ins(19, Op::Concat(3, 30)),
    ]);
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_route() {
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    let (_, base) = native(&raw, end_program(false), 120, &[10]);
    let envs = [0., 0.0005].map(Pause::new);
    let table = recovery_table();
    for slice in [false, true] {
        for absolute in [false, true] {
            let root = route_program(slice, absolute);
            let vm = isolated(root.clone(), 120);
            let mut fee = None;
            for id in (0..64).step_by(2) {
                for x in [0, 1, 2, 4, 6, 8, 10] {
                    let flag = u8::from(x == 10);
                    let out = isolated_bytes(&vm, &[x, id]);
                    assert_eq!(out, [flag, id, if absolute { 254 + flag } else { flag }]);
                    let skip = u16::from(out[2]) + if absolute { 0 } else { 254 };
                    assert_eq!(skip + 1, if x == 10 { 256 } else { 255 });
                    if id == 62 && (x == 10 || x == 1) {
                        let (actual, paid) = native(&raw, root.clone(), 120, &[x, id]);
                        assert_eq!(actual, out);
                        assert_eq!(*fee.get_or_insert(paid - base), paid - base);
                    }
                }
            }
            let price = fee.unwrap() as f64;
            let gain = envs
                .iter()
                .map(|e| recovery_value(e, &table, price, 35.))
                .sum::<f64>()
                / 2.;
            println!("ROUTE24 slice={slice} absolute={absolute} price={price} gain={gain:.6}");
        }
    }
}

fn routing_world(local_wait: bool) -> World {
    let cfg = Config {
        epoch_length: 128,
        a_gas_per_epoch: 3000,
        ..Config::default()
    };
    let source = TableSource {
        version: 7,
        bytes: (0..16u8)
            .flat_map(|tag| {
                let mut row = vec![tag, 0, 29];
                row.extend(0..29u8);
                row
            })
            .collect(),
    };
    let order = TableDemand {
        nonce: [1; 16],
        version: 7,
        tag: 3,
        price: 100,
    };
    if local_wait {
        World::with_local_wait_table_escrow(cfg, vec![source], vec![order], 100, vec![300]).unwrap()
    } else {
        World::with_committed_table_escrow(cfg, vec![source], vec![order], 100, 120).unwrap()
    }
}

#[test]
fn cohort_policy_store() {
    let envs = [0., 0.0005].map(Pause::new);
    let table = recovery_table();
    for (delay, funded) in [(255, false), (0, true), (64, true), (255, true)] {
        let mut costs = vec![];
        for (name, data) in [
            ("/self/in", vec![10]),
            ("/self/in", vec![10, 62]),
            ("/self/route", vec![62]),
        ] {
            let mut world = routing_world(false);
            if funded {
                let mut bytes = vec![1; 16];
                bytes.extend(0..29u8);
                let delivery = Action::Write {
                    actor: ORGANISM_ID,
                    key: format!("/self/artifact-result/{}", "01".repeat(16)),
                    bytes,
                    expected_version: None,
                };
                let mut replay = World::from_snapshot(&world.snapshot_json()).unwrap();
                let t = world.tick(Some(delivery.clone()));
                assert_eq!(t, replay.tick(Some(delivery)));
                assert_eq!(t.code, Code::Ok);
                assert_eq!(t.a_credited, 100);
                println!("FUND24 credit={} gas={}", t.a_credited, t.gas_charged);
            }
            let write = world.tick(Some(Action::Write {
                actor: ORGANISM_ID,
                key: name.into(),
                bytes: data.clone(),
                expected_version: None,
            }));
            assert_eq!(write.code, Code::Ok);
            let mut replay = World::from_snapshot(&world.snapshot_json()).unwrap();
            let mut idle = 0;
            for d in 0..delay {
                if d == delay / 2 {
                    replay = World::from_snapshot(&world.snapshot_json()).unwrap();
                }
                let tick = world.tick(None);
                assert_eq!(tick, replay.tick(None));
                assert_eq!(tick.code, Code::Ok);
                idle += tick.gas_charged + tick.vm_gas_charged;
            }
            let read = Action::Read {
                actor: ORGANISM_ID,
                key: name.into(),
            };
            let out = world.tick(Some(read.clone()));
            assert_eq!(out, replay.tick(Some(read)));
            if !funded {
                assert_eq!(out.code, Code::Gas);
                assert_eq!(world.state.nodes[&NodeId::A].gas_available, 0);
                assert_eq!(world.state.objects[name].bytes, data);
                assert_eq!(world.snapshot_json(), replay.snapshot_json());
                continue;
            }
            assert_eq!(out.code, Code::Ok);
            assert_eq!(out.payload, data);
            assert_eq!(world.snapshot_json(), replay.snapshot_json());
            let total = write.gas_charged + idle + out.gas_charged;
            costs.push(total);
            println!(
                "STORE24 key={name} bytes={} delay={delay} write={} idle={idle} read={}",
                data.len(),
                write.gas_charged,
                out.gas_charged
            );
        }
        if !funded {
            continue;
        }
        let extra = costs[2] as f64;
        let separate = envs
            .iter()
            .map(|e| recovery_value(e, &table, 15. + extra, 35.))
            .sum::<f64>()
            / 2.;
        println!(
            "STORE24 delay={delay} bundled_delta={} separate={separate:.6}",
            costs[1] as i64 - costs[0] as i64
        );
    }
}

fn wait_screen(delay: u32) -> Program {
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    let mut blocks = vec![Block {
        id: "entry".into(),
        params: vec![bytes(0)],
        instructions: vec![ins(1, literal(b"/self/in"))],
        terminator: Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![1],
            next: "route".into(),
            next_args: vec![],
        },
    }];
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ByteAt(2, 10)),
        ins(12, Op::ConstU32(10)),
        ins(13, Op::Div(11, 12)),
        ins(14, Op::PackByte(13)),
        ins(20, Op::ConstU32(2)),
        ins(25, Op::Slice(2, 20, 10)),
        ins(26, Op::Concat(14, 25)),
    ];
    let terminator = if delay == 0 {
        Terminator::Return { value: 26 }
    } else {
        body.extend([
            ins(27, Op::ConstU32(0)),
            ins(28, literal(&[])),
            ins(29, Op::ConstU32(delay)),
            ins(30, Op::Add(29, 13)),
        ]);
        Terminator::Yield {
            call: WorldCall::WaitLocal,
            args: vec![27, 28, 30],
            next: "awake".into(),
            next_args: vec![26],
        }
    };
    blocks.push(Block {
        id: "route".into(),
        params: vec![bytes(2)],
        instructions: body,
        terminator,
    });
    if delay > 0 {
        blocks.push(Block {
            id: "awake".into(),
            params: vec![bytes(31), bytes(32)],
            instructions: vec![],
            terminator: Terminator::Return { value: 31 },
        });
    }
    let program = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    program.validate().unwrap();
    program
}

#[test]
fn cohort_policy_wait() {
    for x in [1, 10] {
        let mut baseline = 0;
        for delay in [0, 1, 15, 63] {
            let root = wait_screen(delay);
            let mut w = routing_world(true);
            let hash = root.content_hash().unwrap();
            let mut setup = 0;
            for (key, bytes) in [
                ("/self/in".to_string(), vec![x, 62]),
                (format!("/self/versions/{hash}"), root.canonical_bytes()),
                ("/self/active".to_string(), hash.into_bytes()),
            ] {
                let t = w.tick(Some(Action::Write {
                    actor: ORGANISM_ID,
                    key,
                    bytes,
                    expected_version: None,
                }));
                assert_eq!(t.code, Code::Ok);
                setup += t.gas_charged + t.vm_gas_charged;
            }
            let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut runtime = 0;
            let mut waiting = 0;
            let flag = u8::from(x == 10);
            let duration = if delay == 0 {
                0
            } else {
                delay + u32::from(flag)
            };
            for step in 0..70 {
                if step == 2 + duration / 2 {
                    replay = World::from_snapshot(&w.snapshot_json()).unwrap();
                }
                let asleep = w.state.organisms[&ORGANISM_ID].local_wait.is_some();
                let t = w.tick_autonomous(ORGANISM_ID);
                assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code, Code::Ok);
                runtime += t.gas_charged + t.vm_gas_charged;
                if asleep {
                    waiting += 1;
                    assert_eq!(t.payload, [if waiting == duration { 0 } else { 2 }]);
                }
                if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
                    break;
                }
            }
            assert_eq!(waiting, duration);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::Bytes(vec![flag, 62]))
            );
            assert_eq!(w.snapshot_json(), replay.snapshot_json());
            assert_eq!(
                w.state.nodes[&NodeId::A].gas_available,
                3000 - setup - runtime
            );
            if delay == 0 {
                baseline = runtime;
            }
            println!(
                "WAIT24 x={x} d={duration} setup={setup} runtime={runtime} extra={}",
                runtime - baseline
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lookup24 {
    Base,
    Always,
    Conditional,
}

fn lookup_program(mode: Lookup24) -> Program {
    let mut root = wait_screen(0);
    let blocks = &mut root.functions[0].blocks;
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    if mode == Lookup24::Base {
        blocks[1].instructions.retain(|x| x.id <= 14);
        blocks[1].terminator = Terminator::Return { value: 14 };
        root.validate().unwrap();
        return root;
    }
    let route = &mut blocks[1];
    route.instructions.push(ins(27, Op::EqU32(13, 10)));
    let branch = |skip, read| Terminator::Branch {
        condition: 27,
        if_true: "skip".into(),
        true_args: vec![skip],
        if_false: read,
        false_args: vec![26],
    };
    if mode == Lookup24::Conditional {
        route.terminator = branch(26, "read".into());
        blocks.push(Block {
            id: "read".into(),
            params: vec![bytes(26)],
            instructions: vec![ins(28, literal(b"/self/last"))],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![28],
                next: "check".into(),
                next_args: vec![26],
            },
        });
    } else {
        route.instructions.push(ins(28, literal(b"/self/last")));
        route.terminator = Terminator::Yield {
            call: WorldCall::ReadBinary,
            args: vec![28],
            next: "choose".into(),
            next_args: vec![26, 27],
        };
        blocks.push(Block {
            id: "choose".into(),
            params: vec![
                bytes(26),
                Param {
                    id: 27,
                    ty: Type::Bool,
                },
                bytes(29),
            ],
            instructions: vec![],
            terminator: Terminator::Branch {
                condition: 27,
                if_true: "skip".into(),
                true_args: vec![26],
                if_false: "check".into(),
                false_args: vec![26, 29],
            },
        });
    }
    blocks.push(Block {
        id: "skip".into(),
        params: vec![bytes(26)],
        instructions: vec![],
        terminator: Terminator::Return { value: 26 },
    });
    blocks.push(Block {
        id: "check".into(),
        params: vec![bytes(26), bytes(29)],
        instructions: vec![
            ins(30, Op::ConstU32(0)),
            ins(31, Op::ByteAt(29, 30)),
            ins(32, Op::EqU32(30, 31)),
        ],
        terminator: Terminator::Branch {
            condition: 32,
            if_true: "update".into(),
            true_args: vec![26, 29],
            if_false: "skip".into(),
            false_args: vec![26],
        },
    });
    blocks.push(Block {
        id: "update".into(),
        params: vec![bytes(26), bytes(29)],
        instructions: vec![
            ins(10, Op::ConstU32(1)),
            ins(11, Op::ByteAt(29, 10)),
            ins(12, Op::ConstU32(10)),
            ins(13, Op::Div(11, 12)),
            ins(20, Op::ByteAt(26, 10)),
            ins(21, Op::Add(20, 13)),
            ins(22, literal(&recovery_table())),
            ins(23, Op::Slice(22, 21, 10)),
            ins(24, Op::ConstU32(0)),
            ins(25, Op::PackByte(24)),
            ins(33, Op::Concat(25, 23)),
        ],
        terminator: Terminator::Return { value: 33 },
    });
    root.validate().unwrap();
    root
}

fn lookup_cost(mode: Lookup24, x: u8, id: u8, last: Option<u8>) -> (i64, i64) {
    let root = lookup_program(mode);
    let mut w = routing_world(false);
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    let mut data = 0;
    let mut writes = vec![
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
        ("/self/in".into(), vec![x, id]),
    ];
    if let Some(y) = last {
        writes.push(("/self/last".into(), vec![y]));
    }
    for (key, bytes) in writes {
        let input = key == "/self/in" || key == "/self/last";
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        if input {
            assert_eq!(t.gas_charged, 3);
            data += t.gas_charged;
        } else {
            setup += t.gas_charged;
        }
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut reads = vec![];
    let mut runtime = 0;
    for _ in 0..4 {
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        if let Some(Action::Read { key, .. }) = &w.audit.last().unwrap().action {
            reads.push(key.clone());
            if key == "/self/last" && last.is_none() {
                assert_eq!(t.code, Code::NotFound);
            } else {
                assert_eq!(t.code, Code::Ok);
            }
        }
        runtime += t.vm_gas_charged + t.gas_charged;
        if w.state.organisms[&ORGANISM_ID].last_return.is_some() {
            break;
        }
    }
    let mut expected = vec![u8::from(x == 10)];
    if mode != Lookup24::Base {
        expected.push(match last {
            Some(y) if x != 10 => recovery_table()[id as usize + usize::from(y == 10)],
            _ => id,
        });
    }
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(expected))
    );
    if mode == Lookup24::Always || (mode == Lookup24::Conditional && x != 10) {
        assert_eq!(reads, ["/self/in", "/self/last"]);
    } else {
        assert_eq!(reads, ["/self/in"]);
    }
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - data - runtime
    );
    (setup as i64, runtime as i64)
}

#[test]
fn cohort_policy_lookup() {
    let mut measured = vec![];
    for mode in [Lookup24::Base, Lookup24::Always, Lookup24::Conditional] {
        let mut price = None;
        for id in [0, 62] {
            let [skip, hit, miss] =
                [(10, 1), (1, 1), (1, 10)].map(|(x, y)| lookup_cost(mode, x, id, Some(y)));
            assert_eq!(hit, miss);
            let row = (skip.0, skip.1, hit.1);
            assert_eq!(*price.get_or_insert(row), row);
        }
        measured.push(price.unwrap());
    }
    lookup_cost(Lookup24::Conditional, 1, 62, None);
    let (install, base, _) = measured[0];
    let envs = [0., 0.0005].map(Pause::new);
    println!("LOOK24 base_setup={install} base_run={base}");
    for (setup, skip, hit) in measured.into_iter().skip(1) {
        let gain = |extra| {
            envs.iter()
                .map(|e| {
                    recovery_value(
                        e,
                        &recovery_table(),
                        (skip - base) as f64 + extra,
                        (hit - skip) as f64,
                    )
                })
                .sum::<f64>()
                / 2.
        };
        println!(
            "LOOK24 install={setup} extra={} skip={skip} hit={hit} shared={:.6} dedicated={:.6}",
            setup - install,
            gain(0.),
            gain(3.)
        );
    }
}

// One input version per group. The state and tally are forwarded solely
// through the VM continuation. Both arms compute the same mandatory tally.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamMode {
    Tally,
    Shared,
    Standalone,
}
fn stream_program(limit: u32, mode: StreamMode) -> Program {
    let active = mode != StreamMode::Tally;
    let solo = mode == StreamMode::Standalone;
    let state = |sum, id| if solo { vec![id] } else { vec![sum, id] };
    let u = |id| Param { id, ty: Type::U32 };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    let args = if active { state(80, 81) } else { vec![80] };
    let ctx = || args.iter().copied().map(u).collect::<Vec<_>>();
    let jump = |target: &str, args| Terminator::Jump {
        target: target.into(),
        args,
    };
    let mut fb = ctx();
    fb.push(bytes(2));
    let mut body = vec![
        ins(10, Op::ConstU32(1)),
        ins(11, Op::ByteAt(2, 10)),
        ins(12, Op::ConstU32(10)),
        ins(13, Op::Div(11, 12)),
        ins(14, Op::Add(80, 13)),
    ];
    let mut output = vec![ins(15, Op::PackByte(80))];
    if active {
        body.push(ins(16, Op::EqU32(13, 10)));
        output.extend([ins(17, Op::PackByte(81)), ins(18, Op::Concat(15, 17))]);
    }
    if solo {
        body.truncate(3);
        body.push(ins(16, Op::EqU32(11, 12)));
        output = vec![ins(17, Op::PackByte(81))];
    }
    let mut blocks = vec![
        Block {
            id: "entry".into(),
            params: vec![bytes(0)],
            instructions: vec![ins(5, Op::ConstU32(0))],
            terminator: jump("head", vec![5; args.len()]),
        },
        Block {
            id: "head".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::RepeatBounded {
                limit,
                body: "read".into(),
                body_args: args.clone(),
                done: "end".into(),
                done_args: args.clone(),
            },
        },
        Block {
            id: "read".into(),
            params: ctx(),
            instructions: vec![ins(1, literal(b"/self/in"))],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![1],
                next: "first".into(),
                next_args: args.clone(),
            },
        },
        Block {
            id: "first".into(),
            params: fb,
            instructions: body,
            terminator: if active {
                Terminator::Branch {
                    condition: 16,
                    if_true: "head".into(),
                    true_args: state(14, 81),
                    if_false: "last".into(),
                    false_args: if solo { vec![81, 2] } else { vec![14, 81, 2] },
                }
            } else {
                jump("head", vec![14])
            },
        },
        Block {
            id: "end".into(),
            params: ctx(),
            instructions: output,
            terminator: Terminator::Return {
                value: if solo {
                    17
                } else if active {
                    18
                } else {
                    15
                },
            },
        },
    ];
    if active {
        blocks.push(Block {
            id: "last".into(),
            params: if solo {
                vec![u(81), bytes(2)]
            } else {
                vec![u(80), u(81), bytes(2)]
            },
            instructions: vec![
                ins(20, Op::ConstU32(2)),
                ins(21, Op::ByteAt(2, 20)),
                ins(22, Op::ConstU32(10)),
                ins(23, Op::Div(21, 22)),
                ins(24, Op::Add(81, 23)),
                ins(25, literal(&recovery_table())),
                ins(26, Op::ByteAt(25, 24)),
                ins(27, Op::ConstU32(254)),
                ins(28, Op::Div(26, 27)),
                ins(29, Op::ConstU32(0)),
                ins(30, Op::EqU32(28, 29)),
            ],
            terminator: Terminator::Branch {
                condition: 30,
                if_true: "head".into(),
                true_args: state(80, 26),
                if_false: "end".into(),
                false_args: state(80, 26),
            },
        });
    }
    let program = Program {
        format_version: 1,
        entry_function: "main".into(),
        functions: vec![Function {
            name: "main".into(),
            args: vec![Type::Bytes],
            returns: Type::Bytes,
            blocks,
        }],
    };
    program.validate().unwrap();
    program
}

fn stream_bill(trace: &[[u8; 2]], mode: StreamMode, limit: u32) -> (i64, i64) {
    stream_with(trace, mode, limit, None)
}
fn stream_with(
    trace: &[[u8; 2]],
    mode: StreamMode,
    limit: u32,
    expiry: Option<&[u8]>,
) -> (i64, i64) {
    let mut w = routing_world(false);
    let mut root = stream_program(limit, mode);
    if let Some(actions) = expiry {
        let blocks = &mut root.functions[0].blocks;
        let Terminator::RepeatBounded { done, .. } = &mut blocks[1].terminator else {
            unreachable!()
        };
        *done = "expire".into();
        let ins = |id, op| Instruction { id, op };
        let (instructions, value) = if actions.is_empty() {
            (vec![ins(10, literal(&[KEEP]))], 10)
        } else {
            (
                vec![
                    ins(10, literal(actions)),
                    ins(11, Op::ConstU32(1)),
                    ins(12, Op::Slice(10, 81, 11)),
                ],
                12,
            )
        };
        blocks.push(Block {
            id: "expire".into(),
            params: vec![Param {
                id: 81,
                ty: Type::U32,
            }],
            instructions,
            terminator: Terminator::Return { value },
        });
        root.validate().unwrap();
    }
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    for (key, bytes) in [
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ] {
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        setup += t.gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut runtime = 0;
    let mut id = 0;
    let mut exits = 0;
    let table = recovery_table();
    for (i, &[first, last]) in trace.iter().enumerate() {
        let write = Action::Write {
            actor: ORGANISM_ID,
            key: "/self/in".into(),
            bytes: vec![first, last],
            expected_version: (i as u64).checked_sub(1),
        };
        let t = w.tick(Some(write.clone()));
        assert_eq!(t, replay.tick(Some(write)));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.gas_charged, 3);
        let read = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(read, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(read.code, Code::Ok);
        assert_eq!(read.payload, [first, last]);
        runtime += read.gas_charged + read.vm_gas_charged;
        if i == trace.len() / 2 {
            replay = World::from_snapshot(&w.snapshot_json()).unwrap();
        }
        if first == 10 {
            exits += 1;
        } else {
            id = table[id as usize + usize::from(last == 10)];
        }
    }
    let t = w.tick_autonomous(ORGANISM_ID);
    assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
    assert_eq!(t.code, Code::Ok);
    runtime += t.gas_charged + t.vm_gas_charged;
    if let Some(actions) = expiry {
        if id < KEEP {
            id = if actions.is_empty() {
                KEEP
            } else {
                actions[id as usize]
            };
        }
    }
    let expected = if mode == StreamMode::Standalone {
        vec![id]
    } else if mode == StreamMode::Shared {
        vec![exits, id]
    } else {
        vec![exits]
    };
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::Bytes(expected))
    );
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - runtime - 3 * trace.len() as u64
    );
    (setup as i64, runtime as i64)
}

#[test]
fn cohort_policy_stream() {
    for (skip, hit, miss) in [
        (1, 0, 0),
        (2, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 4, 0),
        (0, 0, 8),
        (49, 3, 8),
        (60, 0, 0),
    ] {
        let mut trace = vec![[10, 1]; skip];
        trace.extend(vec![[1, 1]; hit]);
        trace.extend(vec![[1, 10]; miss]);
        let n = trace.len() as u32;
        let terminal = hit == 4 || miss == 8;
        let (base, normal) = stream_bill(&trace, StreamMode::Tally, n);
        let (install, run) = stream_bill(&trace, StreamMode::Shared, if terminal { 60 } else { n });
        assert_eq!(install - base, 60);
        assert_eq!(normal, 5 + 12 * n as i64);
        assert_eq!(
            run - normal,
            3 + n as i64 + 16 * (hit + miss) as i64 - i64::from(terminal)
        );
        println!("STREAM24 skip={skip} hit={hit} miss={miss} base={base} setup={} normal={normal} extra={}",install-base,run-normal);
    }
}

#[derive(Default, Clone, Copy)]
struct Flow24 {
    gross: f64,
    entered: f64,
    groups: f64,
    finished: f64,
    resumed: f64,
}
impl Flow24 {
    fn net(self, shared: bool) -> f64 {
        let valid = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
        // Includes installation only upon entry; the dedicated arm also
        // pays for producing the input file, three A per version.
        let (setup, step) = if shared {
            (60. + 3., 1.)
        } else {
            (135. + 8., 16.)
        };
        self.gross - self.entered * setup - self.groups * (step + 16. * valid) + self.finished
    }
}

fn stream_flow(env: &Pause) -> Vec<Flow24> {
    stream_deadline(env).0
}
fn stream_deadline(env: &Pause) -> (Vec<Flow24>, [f64; 32], f64) {
    let mut gains = [0.; 32];
    let mut expired = 0.;
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut out = vec![Flow24::default(); 60];
    for initial in 0..2 {
        let mut w = [[0.; 2]; 32];
        w[0][initial] = 1.;
        let mut totals = Flow24::default();
        totals.entered = env.stop[1..].iter().map(|x| x[initial]).sum();
        for age in 1..=60 {
            let mut next = [[0.; 2]; 32];
            let mut yes = [0.; 2];
            let mut no = 0.;
            let active = w.iter().flatten().sum::<f64>();
            for i in 0..32 {
                for j in 0..2 {
                    let x = w[i][j];
                    next[i][j] += x * (1. - first);
                    if i < 24 {
                        next[i + 8][j] += x * both[j];
                    } else {
                        yes[j] += x * both[j];
                    }
                    if i % 8 < 7 {
                        next[i + 1][j] += x * (first - both[j]);
                    } else {
                        no += x * (first - both[j]);
                    }
                }
            }
            let resume = change(yes, env.flip);
            let done = no + yes[0] + yes[1];
            w = next.map(|x| change(x, env.flip));
            assert!((active - done - w.iter().flatten().sum::<f64>()).abs() < 1e-9);
            for r in age..env.stop.len() {
                let p = env.stop[r][initial];
                let v = env.future[r - age];
                if age == 60 {
                    for (i, x) in w.iter().enumerate() {
                        gains[i] += p * (v[0] * x[0] + v[1] * x[1]);
                        expired += p * (x[0] + x[1]);
                    }
                }
                totals.gross += p * (v[0] * resume[0] + v[1] * resume[1]);
                totals.groups += p * active;
                totals.finished += p * done;
                totals.resumed += p * (yes[0] + yes[1]);
            }
            let row = &mut out[age - 1];
            row.gross += totals.gross;
            row.entered += totals.entered;
            row.groups += totals.groups;
            row.finished += totals.finished;
            row.resumed += totals.resumed;
        }
    }
    (out, gains, expired)
}

#[test]
fn cohort_policy_stream_value() {
    let mut trace = vec![[10, 1]; 60];
    for d in [1, 4, 7, 19, 25, 43, 50] {
        trace[d] = [1, 10];
    }
    for d in [3, 18, 27] {
        trace[d] = [1, 1];
    }
    let (_, normal) = stream_bill(&trace, StreamMode::Tally, 60);
    let (_, run) = stream_bill(&trace, StreamMode::Shared, 60);
    assert_eq!(run - normal, 223);
    let stable = Pause::new(0.);
    let s = stream_flow(&stable);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let m = stream_flow(&moving);
        for shared in [false, true] {
            let net = |i: usize| (s[i].net(shared) + m[i].net(shared)) / 2.;
            let best = (0..60).max_by(|&a, &b| net(a).total_cmp(&net(b))).unwrap();
            let entry = s[best].entered + m[best].entered;
            println!("FLOW24 flip={flip} shared={shared} cap={} gain={:.6} total={:.6} at60={:.6} groups={:.5} unresolved={:.5} resume={:.5}",best+1,net(best),net(best)+(stable.net+moving.net)/2.,net(59),(s[best].groups+m[best].groups)/entry,1.-(s[best].finished+m[best].finished)/entry,(s[best].resumed+m[best].resumed)/entry);
        }
    }
}

#[test]
fn cohort_policy_stream_solo() {
    let check = |trace: &[[u8; 2]], limit| stream_bill(trace, StreamMode::Standalone, limit);
    let (small, single) = check(&[[10, 1]], 1);
    let step = check(&[[10, 1]; 2], 2).1 - single;
    let valid = check(&[[1, 1]], 1).1 - single;
    let startup = single - step;
    let (install, four) = check(&[[1, 1]; 4], 60);
    let rebate = startup + 4 * (step + valid) - four;
    for limit in [2, 9, 10] {
        let (setup, runtime) = check(&vec![[10, 1]; limit], limit as u32);
        assert_eq!(setup, if limit < 10 { small } else { install });
        assert_eq!(runtime, startup + step * limit as i64);
    }
    assert_eq!((small, install), (119, 120));
    for (skip, hit, miss) in [(0, 0, 8), (49, 3, 8), (60, 0, 0), (50, 3, 7), (44, 4, 6)] {
        let mut trace = vec![[10, 1]; skip];
        trace.extend(vec![[1, 10]; miss.min(7)]);
        trace.extend(vec![[1, 1]; hit]);
        if miss == 8 {
            trace.push([1, 10]);
        }
        let (setup, run) = check(&trace, 60);
        assert_eq!(setup, install);
        let terminal = hit == 4 || miss == 8;
        assert_eq!(
            run,
            startup + step * trace.len() as i64 + valid * (hit + miss) as i64
                - rebate * i64::from(terminal)
        );
    }
    println!(
        "SOLO24 install={install} startup={startup} step={step} valid={valid} rebate={rebate}"
    );
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let net = |f: Flow24, i: usize| {
        let install = if i < 9 { small } else { install };
        f.gross
            - f.entered * (install + startup) as f64
            - f.groups * ((step + 3) as f64 + first * valid as f64)
            + f.finished * rebate as f64
    };
    let stable = Pause::new(0.);
    let s = stream_flow(&stable);
    for flip in [0.0005, 0.001, 0.0025] {
        let moving = Pause::new(flip);
        let m = stream_flow(&moving);
        let gain = |i: usize| (net(s[i], i) + net(m[i], i)) / 2.;
        let best = (0..60)
            .max_by(|&a, &b| gain(a).total_cmp(&gain(b)))
            .unwrap();
        println!(
            "SOLO24 flip={flip} cap={} net={:.6} total={:.6} slack={:.6}",
            best + 1,
            gain(best),
            gain(best) + (stable.net + moving.net) / 2.,
            2. * gain(best) / (s[best].groups + m[best].groups)
        );
    }
}

#[test]
fn cohort_policy_stream_deadline() {
    let stable = Pause::new(0.);
    let (base, s, sp) = stream_deadline(&stable);
    let (_, m, _) = stream_deadline(&Pause::new(0.0005));
    let mut table = [KEEP; 64];
    for i in 0..32 {
        if s[i] + m[i] > 0. {
            table[2 * i] = SWITCH_RULE;
        }
    }
    for actions in [&[][..], &table[..]] {
        let run = |trace: &[[u8; 2]]| stream_with(trace, StreamMode::Standalone, 60, Some(actions));
        let (install, early) = run(&[[1, 1]; 4]);
        assert_eq!(early, 5 + 27 * 4 - 1);
        let (setup, full) = run(&[[10, 1]; 60]);
        assert_eq!(setup, install);
        let expiry_fee = full - 5 - 11 * 60;
        // Reach each distinct decision on a complete, nonterminal prefix.
        for action in [KEEP, SWITCH_RULE] {
            let Some(index) = actions.iter().step_by(2).position(|&x| x == action) else {
                continue;
            };
            let hit = index / 8;
            let miss = index % 8;
            let mut trace = vec![[10, 1]; 60 - hit - miss];
            trace.extend(vec![[1, 1]; hit]);
            trace.extend(vec![[1, 10]; miss]);
            assert_eq!(run(&trace), (install, full + 16 * (hit + miss) as i64));
        }
        let net = |f: Flow24, gains: [f64; 32], p: f64| {
            let gain = actions
                .iter()
                .step_by(2)
                .enumerate()
                .filter(|(_, x)| **x == SWITCH_RULE)
                .map(|(i, _)| gains[i])
                .sum::<f64>();
            let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
            f.gross + gain - f.entered * (install + 5) as f64 - f.groups * (14. + first * 16.)
                + f.finished
                - p * expiry_fee as f64
        };
        let codes = actions
            .iter()
            .step_by(2)
            .enumerate()
            .filter(|(_, x)| **x == SWITCH_RULE)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        println!("END24 install={install} fee={expiry_fee} resume={codes:?}");
        for flip in [0.0005, 0.001, 0.0025] {
            let moving = Pause::new(flip);
            let (other, y, yp) = stream_deadline(&moving);
            let value = (net(base[59], s, sp) + net(other[59], y, yp)) / 2.;
            println!(
                "END24 flip={flip} active={} net={value:.6} total={:.6}",
                !actions.is_empty(),
                value + (stable.net + moving.net) / 2.
            );
        }
    }
}

// The source writes [first, last, group index]. Only a contiguous prefix
// is admissible; a dropped publication must not count twice.
fn checked_stream() -> Program {
    let mut root = stream_program(60, StreamMode::Standalone);
    let blocks = &mut root.functions[0].blocks;
    let u = |id| Param { id, ty: Type::U32 };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    for block in blocks.iter_mut() {
        match block.id.as_str() {
            "entry" => {
                let Terminator::Jump { args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                args.push(5);
            }
            "head" => {
                block.params.push(u(82));
                let Terminator::RepeatBounded {
                    body_args,
                    done,
                    done_args,
                    ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                body_args.push(82);
                *done = "off".into();
                done_args.clear();
            }
            "read" => {
                block.params.push(u(82));
                let Terminator::Yield {
                    next, next_args, ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                *next = "check".into();
                next_args.push(82);
            }
            "first" => {
                block.params.push(u(82));
                let Terminator::Branch {
                    true_args,
                    false_args,
                    ..
                } = &mut block.terminator
                else {
                    unreachable!()
                };
                true_args.push(82);
                false_args.push(82);
            }
            "last" => {
                block.params.push(u(82));
                let Terminator::Branch { true_args, .. } = &mut block.terminator else {
                    unreachable!()
                };
                true_args.push(82);
            }
            "end" => (),
            _ => unreachable!(),
        }
    }
    blocks.push(Block {
        id: "check".into(),
        params: vec![u(81), u(82), b(2)],
        instructions: vec![
            ins(10, Op::ConstU32(3)),
            ins(11, Op::ByteAt(2, 10)),
            ins(12, Op::EqU32(11, 82)),
            ins(13, Op::ConstU32(1)),
            ins(14, Op::Add(82, 13)),
        ],
        terminator: Terminator::Branch {
            condition: 12,
            if_true: "first".into(),
            true_args: vec![81, 2, 14],
            if_false: "off".into(),
            false_args: vec![],
        },
    });
    blocks.push(Block {
        id: "off".into(),
        params: vec![],
        instructions: vec![ins(1, literal(&[KEEP]))],
        terminator: Terminator::Return { value: 1 },
    });
    root.validate().unwrap();
    root
}

fn delayed_stream(checked: bool, trace: &[(u8, u8, Option<u8>)], expected: u8) -> (u64, u64) {
    let root = if checked {
        checked_stream()
    } else {
        stream_program(60, StreamMode::Standalone)
    };
    run_delayed(root, checked, trace, expected)
}
fn run_delayed(
    root: Program,
    checked: bool,
    trace: &[(u8, u8, Option<u8>)],
    expected: u8,
) -> (u64, u64) {
    let (install, run, bytes) = read_publications(root, checked, trace);
    assert_eq!(bytes, [expected]);
    (install, run)
}

fn read_publications(
    root: Program,
    checked: bool,
    trace: &[(u8, u8, Option<u8>)],
) -> (u64, u64, Vec<u8>) {
    let mut w = routing_world(false);
    let hash = root.content_hash().unwrap();
    let mut setup = 0;
    for (key, bytes) in [
        (format!("/self/versions/{hash}"), root.canonical_bytes()),
        ("/self/active".into(), hash.into_bytes()),
    ] {
        let t = w.tick(Some(Action::Write {
            actor: ORGANISM_ID,
            key,
            bytes,
            expected_version: None,
        }));
        assert_eq!(t.code, Code::Ok);
        setup += t.gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut run = 0;
    let mut version = None;
    let mut writes = 0;
    for &(first, last, index) in trace {
        if let Some(seq) = index {
            let mut bytes = vec![first, last];
            if checked {
                bytes.push(seq);
            }
            let a = Action::Write {
                actor: ORGANISM_ID,
                key: "/self/in".into(),
                bytes,
                expected_version: version,
            };
            let t = w.tick(Some(a.clone()));
            assert_eq!(t, replay.tick(Some(a)));
            assert_eq!(t.code, Code::Ok);
            assert_eq!(t.gas_charged, 3);
            writes += 3;
            version = Some(version.map_or(0, |v| v + 1));
        }
        let t = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(t.code, Code::Ok);
        assert_eq!(t.payload[..2], [first, last]);
        if run == 0 {
            println!(
                "SIZE24 bytes={}",
                crate::local_wait::logical_payload(&w.state.organisms[&ORGANISM_ID])
            );
        }
        run += t.gas_charged + t.vm_gas_charged;
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let t = w.tick_autonomous(ORGANISM_ID);
    assert_eq!(t, replay.tick_autonomous(ORGANISM_ID));
    assert_eq!(t.code, Code::Ok);
    run += t.gas_charged + t.vm_gas_charged;
    let Some(Value::Bytes(bytes)) = &w.state.organisms[&ORGANISM_ID].last_return else {
        panic!("expected VM byte result")
    };
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - setup - writes - run
    );
    (setup, run, bytes.clone())
}

#[test]
fn cohort_policy_fresh() {
    let first = (1, 1, Some(0));
    let stale = (1, 1, None);
    let old = delayed_stream(false, &[first, stale, stale, stale], SWITCH_RULE);
    let guarded = delayed_stream(true, &[first, stale], KEEP);
    delayed_stream(true, &[first, (1, 1, Some(2))], KEEP);
    delayed_stream(true, &[first, (1, 1, Some(0))], KEEP);
    println!("STALE24 old={old:?} guarded={guarded:?}");
    for (skip, hit, miss) in [
        (0, 4, 0),
        (1, 4, 0),
        (0, 0, 8),
        (49, 3, 8),
        (60, 0, 0),
        (50, 3, 7),
    ] {
        let trace = (0..skip + hit + miss)
            .map(|i| {
                (
                    if i < skip { 10 } else { 1 },
                    if i < skip + hit { 1 } else { 10 },
                    Some(i),
                )
            })
            .collect::<Vec<_>>();
        let (setup, run) = delayed_stream(true, &trace, if hit == 4 { SWITCH_RULE } else { KEEP });
        println!("FRESH24 skip={skip} hit={hit} miss={miss} setup={setup} run={run}");
    }
}

fn boundary_screen(hit: usize, miss: usize) -> Vec<u8> {
    assert!(hit > 0 && miss > 0 && hit * miss <= 32);
    let mut table = vec![KEEP; 64];
    for i in 0..hit * miss {
        if i + miss >= hit * miss {
            table[2 * i] = SWITCH_RULE;
        } else {
            table[2 * i] = (2 * (i + miss)) as u8;
        }
        if (i + 1) % miss != 0 {
            table[2 * i + 1] = (2 * (i + 1)) as u8;
        }
    }
    table
}

// Backward evaluation for exactly 60 publications at most. Outcomes after
// the last available group have no value. An unresolved run pays the
// timeout charge even if the overall deployment ends first.
fn guarded_net(env: &Pause, table: &[u8]) -> f64 {
    priced_guard(env, table, [161., 20., 16., 2.])
}
fn priced_guard(env: &Pause, table: &[u8], [entry, step, valid, timeout]: [f64; 4]) -> f64 {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut value = 0.;
    for initial in 0..2 {
        let mut next = [[-2.; 2]; 32];
        let mut now = next;
        let mut stops = 0.;
        let mut rewards = [0.; 2];
        for age in (1..=60).rev() {
            if age == 60 {
                stops = env.stop[age..].iter().map(|w| w[initial]).sum();
                next = [[-timeout * stops; 2]; 32];
            } else {
                let end = env.stop[age][initial];
                stops += end;
                for row in &mut next {
                    for x in row {
                        *x -= timeout * end;
                    }
                }
            }
            rewards.fill(0.);
            for r in age..env.stop.len() {
                for j in 0..2 {
                    rewards[j] += env.stop[r][initial] * env.future[r - age][j];
                }
            }
            let resume = change(rewards, env.flip);
            for i in 0..32 {
                let wait = change(next[i], env.flip);
                let [yes, no] = [table[2 * i], table[2 * i + 1]].map(|id| match id {
                    KEEP => [0.; 2],
                    SWITCH_RULE => resume,
                    _ => change(next[id as usize / 2], env.flip),
                });
                for j in 0..2 {
                    now[i][j] =
                        (1. - first) * wait[j] + both[j] * yes[j] + (first - both[j]) * no[j]
                            - stops * (step + valid * first);
                }
            }
            std::mem::swap(&mut now, &mut next);
        }
        value += next[0][initial] - entry * stops;
    }
    value
}

#[test]
fn cohort_policy_threshold() {
    let stable = Pause::new(0.);
    let moving = Pause::new(0.0005);
    let old = recovery_table();
    assert_eq!(old, boundary_screen(4, 8));
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    for env in [&stable, &moving] {
        let f = stream_flow(env)[59];
        let check = f.gross
            - 161. * f.entered
            - f.groups * (20. + 16. * first)
            - 2. * (f.entered - f.finished);
        assert!((guarded_net(env, &old) - check).abs() < 1e-7);
    }
    let score = |table: &[u8]| (guarded_net(&stable, table) + guarded_net(&moving, table)) / 2.;
    let mut best = (f64::NEG_INFINITY, 0, 0);
    for hit in 1..=32 {
        for miss in 1..=32 / hit {
            let net = score(&boundary_screen(hit, miss));
            if net > best.0 {
                best = (net, hit, miss);
            }
        }
    }
    println!("GUARD24 original={:.6} best={best:.6?}", score(&old));
    let chosen = boundary_screen(best.1, best.2);
    let low = guarded_net(&stable, &chosen);
    for flip in [0.0005, 0.001, 0.0025] {
        let env = Pause::new(flip);
        let high = guarded_net(&env, &chosen);
        let gain = (low + high) / 2.;
        println!(
            "GUARD24 flip={flip} low={low:.5} high={high:.5} gain={gain:.6} total={:.6}",
            gain + (stable.net + env.net) / 2.
        );
    }
}

// Registers 1..8 hold immutable values. Registers 9 and 10 are the
// recovery state and expected group number. No fixture-provided progress.
fn resident_screen(table: &[u8]) -> Program {
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    let ins = |id, op| Instruction { id, op };
    let ctx = || vec![u(1), u(2), u(3), u(4), u(5), u(6), b(7), b(8), u(9), u(10)];
    let args = |state, index| vec![1, 2, 3, 4, 5, 6, 7, 8, state, index];
    let fb = || {
        let mut p = ctx();
        p.push(b(11));
        p
    };
    let data = || {
        let mut a = args(9, 10);
        a.push(11);
        a
    };
    let blocks = vec![
        Block {
            id: "entry".into(),
            params: vec![b(0)],
            instructions: vec![
                ins(1, Op::ConstU32(0)),
                ins(2, Op::ConstU32(1)),
                ins(3, Op::ConstU32(2)),
                ins(4, Op::ConstU32(3)),
                ins(5, Op::ConstU32(10)),
                ins(6, Op::ConstU32(254)),
                ins(7, literal(b"/self/in")),
                ins(8, literal(table)),
            ],
            terminator: Terminator::Jump {
                target: "head".into(),
                args: args(1, 1),
            },
        },
        Block {
            id: "head".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::RepeatBounded {
                limit: 60,
                body: "read".into(),
                body_args: args(9, 10),
                done: "off".into(),
                done_args: vec![],
            },
        },
        Block {
            id: "read".into(),
            params: ctx(),
            instructions: vec![],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![7],
                next: "check".into(),
                next_args: args(9, 10),
            },
        },
        Block {
            id: "check".into(),
            params: fb(),
            instructions: vec![ins(12, Op::ByteAt(11, 4)), ins(13, Op::EqU32(12, 10))],
            terminator: Terminator::Branch {
                condition: 13,
                if_true: "first".into(),
                true_args: data(),
                if_false: "off".into(),
                false_args: vec![],
            },
        },
        Block {
            id: "first".into(),
            params: fb(),
            instructions: vec![
                ins(12, Op::ByteAt(11, 2)),
                ins(13, Op::EqU32(12, 5)),
                ins(14, Op::Add(10, 2)),
            ],
            terminator: Terminator::Branch {
                condition: 13,
                if_true: "head".into(),
                true_args: args(9, 14),
                if_false: "last".into(),
                false_args: {
                    let mut a = args(9, 14);
                    a.push(11);
                    a
                },
            },
        },
        Block {
            id: "last".into(),
            params: fb(),
            instructions: vec![
                ins(12, Op::ByteAt(11, 3)),
                ins(13, Op::Div(12, 5)),
                ins(14, Op::Add(9, 13)),
                ins(15, Op::ByteAt(8, 14)),
                ins(16, Op::Div(15, 6)),
                ins(17, Op::EqU32(16, 1)),
            ],
            terminator: Terminator::Branch {
                condition: 17,
                if_true: "head".into(),
                true_args: args(15, 10),
                if_false: "end".into(),
                false_args: vec![15],
            },
        },
        Block {
            id: "off".into(),
            params: vec![],
            instructions: vec![ins(1, literal(&[KEEP]))],
            terminator: Terminator::Return { value: 1 },
        },
        Block {
            id: "end".into(),
            params: vec![u(1)],
            instructions: vec![ins(2, Op::PackByte(1))],
            terminator: Terminator::Return { value: 2 },
        },
    ];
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

#[test]
fn cohort_policy_fresh_resident() {
    let root = resident_screen(&recovery_table());
    let first = (1, 1, Some(0));
    for index in [None, Some(0), Some(2)] {
        run_delayed(root.clone(), true, &[first, (1, 1, index)], KEEP);
    }
    let price = |skip: u8, hit: u8, miss: u8| {
        let trace = (0..skip + hit + miss)
            .map(|i| {
                (
                    if i < skip { 10 } else { 1 },
                    if i < skip + hit { 1 } else { 10 },
                    Some(i),
                )
            })
            .collect::<Vec<_>>();
        let (setup, run) = run_delayed(
            root.clone(),
            true,
            &trace,
            if hit == 4 { SWITCH_RULE } else { KEEP },
        );
        (setup as f64, run as f64)
    };
    let (setup, four) = price(0, 4, 0);
    let step = price(1, 4, 0).1 - four;
    let valid = (price(0, 0, 8).1 - four) / 4. - step;
    let startup = four - 4. * (step + valid);
    let timeout = price(60, 0, 0).1 - startup - 60. * step;
    assert_eq!(price(49, 3, 8), (setup, startup + 60. * step + 11. * valid));
    assert_eq!(
        price(50, 3, 7),
        (setup, startup + 60. * step + 10. * valid + timeout)
    );
    let fees = [setup + startup, step + 3., valid, timeout];
    let stable = Pause::new(0.);
    let moving = Pause::new(0.0005);
    let net = |t: &[u8]| (priced_guard(&stable, t, fees) + priced_guard(&moving, t, fees)) / 2.;
    let mut best = (f64::NEG_INFINITY, 0, 0);
    for h in 1..=32 {
        for m in 1..=32 / h {
            let v = net(&boundary_screen(h, m));
            if v > best.0 {
                best = (v, h, m);
            }
        }
    }
    println!("RESIDENT24 setup={setup} startup={startup} step={step} valid={valid} timeout={timeout} old={:.6} best={best:.6?}",net(&recovery_table()));
}

// Delay is a failed read attempt, not another hidden group transition.
// All attempts consume the same 60-slot budget.
fn delay_screen(retry: bool) -> Program {
    let mut root = resident_screen(&recovery_table());
    if retry {
        let check = root.functions[0]
            .blocks
            .iter_mut()
            .find(|x| x.id == "check")
            .unwrap();
        let Terminator::Branch {
            if_false,
            false_args,
            ..
        } = &mut check.terminator
        else {
            unreachable!()
        };
        *if_false = "head".into();
        *false_args = (1..=10).collect();
    }
    root.validate().unwrap();
    root
}

fn delayed_value(rows: &[Flow24], retry: bool, p: f64, setup: f64, stale: f64) -> f64 {
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let arrivals = counts22([1. - p; 2], 59);
    let mut value = 0.;
    let mut total = 0.;
    for (i, row) in rows.iter().enumerate() {
        let probability = if retry {
            arrivals[i][0]
        } else {
            (1. - p).powi(i as i32) * if i == 59 { 1. } else { p }
        };
        // After the first successful publication, every attempted read has
        // the same failure probability conditional on reaching that attempt.
        let repeats = (row.groups - row.entered) * p / (1. - p);
        let net = row.gross
            - (setup + 16.) * row.entered
            - (14. + 7. * first) * row.groups
            - 2. * (row.entered - row.finished)
            - stale * repeats;
        value += probability * net;
        total += probability;
    }
    assert!((total - 1.).abs() < 1e-9);
    value
}

#[test]
fn cohort_policy_delays() {
    let stable = stream_flow(&Pause::new(0.));
    let moving = stream_flow(&Pause::new(0.0005));
    for retry in [false, true] {
        let root = delay_screen(retry);
        let bill = |trace: &[(u8, u8, Option<u8>)], expected| {
            run_delayed(root.clone(), true, trace, expected)
        };
        let first = (1, 1, Some(0));
        let old = (1, 1, None);
        let clean = [first, (1, 1, Some(1)), (1, 1, Some(2)), (1, 1, Some(3))];
        let (setup, paid) = bill(&clean, SWITCH_RULE);
        assert_eq!(paid, 16 + 4 * 18);
        let stale = if retry {
            let (_, once) = bill(&[first, old, clean[1], clean[2], clean[3]], SWITCH_RULE);
            let charge = once - paid;
            let (_, twice) = bill(
                &[first, old, old, clean[1], clean[2], clean[3]],
                SWITCH_RULE,
            );
            assert_eq!(twice, paid + 2 * charge);
            let mut expired = vec![old; 60];
            expired[0] = first;
            assert_eq!(bill(&expired, KEEP).1, 16 + 18 + 59 * charge + 2);
            expired[1] = (1, 1, Some(2));
            assert_eq!(bill(&expired, KEEP).1, 16 + 18 + 59 * charge + 2);
            charge
        } else {
            let (_, once) = bill(&[first, old], KEEP);
            once - 16 - 18 - 2
        };
        for p in [0., 0.001, 0.005, 0.01, 0.02, 0.05, 0.1, 0.25] {
            let gain = |rows: &[Flow24]| delayed_value(rows, retry, p, setup as f64, stale as f64);
            let net = (gain(&stable) + gain(&moving)) / 2.;
            if !retry && p == 0. {
                assert!((net - 1.568873).abs() < 1e-5);
            }
            println!("DELAY24 retry={retry} setup={setup} stale={stale} p={p} net={net:.6}");
        }
    }
}

// Distinguish repeated reads from deliveries. After the first publication,
// a stationary two-state process controls all 59 remaining attempts.
fn burst_value(rows: &[Flow24], p: f64, rho: f64, retry: bool) -> f64 {
    let mut live = [[0.; 2]; 61];
    live[1] = [1. - p, p];
    let mut done = [0.; 61];
    let mut repeats = 0.;
    for _ in 1..60 {
        let mut next = [[0.; 2]; 61];
        for n in 1..60 {
            let [ok, late] = live[n];
            let eligible = rows[n].groups - rows[n - 1].groups;
            repeats += late * eligible;
            let fail = p * (1. - rho);
            let persist = fail + rho;
            next[n + 1][0] += ok * (1. - fail);
            next[n + 1][1] += ok * fail;
            if retry {
                next[n][0] += late * (1. - persist);
                next[n][1] += late * persist;
            } else {
                done[n] += late;
            }
        }
        live = next;
    }
    for n in 1..=60 {
        done[n] += live[n][0] + live[n][1];
    }
    assert!((done.iter().sum::<f64>() - 1.).abs() < 1e-9);
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let (fixed, stale) = if retry { (225., 7.) } else { (224., 6.) };
    let mut gain = -repeats * stale;
    for (i, row) in rows.iter().enumerate() {
        gain += done[i + 1]
            * (row.gross
                - fixed * row.entered
                - (14. + 7. * first) * row.groups
                - 2. * (row.entered - row.finished));
    }
    gain
}

#[test]
fn cohort_policy_burst() {
    let samples = [0., 0.0005].map(|f| stream_flow(&Pause::new(f)));
    let value = |p, rho, retry| {
        samples
            .iter()
            .map(|rows| {
                let net = burst_value(rows, p, rho, retry);
                if rho == 0. {
                    let (setup, fee) = if retry { (209., 7.) } else { (208., 6.) };
                    let reference = delayed_value(rows, retry, p, setup, fee);
                    assert!((net - reference).abs() < 1e-7);
                }
                net / 2.
            })
            .sum::<f64>()
    };
    for rho in [0., 0.5, 0.9, 0.99] {
        for p in [0.001, 0.005, 0.01, 0.05, 0.1] {
            let stop = value(p, rho, false);
            let retry = value(p, rho, true);
            println!(
                "BURST24 rho={rho} p={p} stop={stop:.6} retry={retry:.6} best={:.6}",
                stop.max(retry).max(0.)
            );
        }
    }
}

fn streak_screen(cap: u32) -> Program {
    let mut root = delay_screen(true);
    let blocks = &mut root.functions[0].blocks;
    let counter = || Param {
        id: 40,
        ty: Type::U32,
    };
    for block in blocks.iter_mut() {
        match (&*block.id, &mut block.terminator) {
            ("entry", Terminator::Jump { args, .. }) => args.push(1),
            ("head", Terminator::RepeatBounded { body_args, .. }) => {
                block.params.push(counter());
                body_args.push(40);
            }
            ("read", Terminator::Yield { next_args, .. }) => {
                block.params.push(counter());
                next_args.push(40);
            }
            (
                "check",
                Terminator::Branch {
                    if_false,
                    false_args,
                    ..
                },
            ) => {
                block.params.insert(10, counter());
                *if_false = "late".into();
                false_args.push(40);
            }
            ("first" | "last", Terminator::Branch { true_args, .. }) => true_args.push(1),
            ("end" | "off", _) => (),
            _ => unreachable!(),
        }
    }
    let params = blocks
        .iter()
        .find(|b| b.id == "head")
        .unwrap()
        .params
        .clone();
    let mut forward: Vec<_> = (1..=10).collect();
    forward.push(41);
    blocks.push(Block {
        id: "late".into(),
        params,
        instructions: vec![
            Instruction {
                id: 41,
                op: Op::Add(40, 2),
            },
            Instruction {
                id: 42,
                op: Op::ConstU32(cap),
            },
            Instruction {
                id: 43,
                op: Op::EqU32(41, 42),
            },
        ],
        terminator: Terminator::Branch {
            condition: 43,
            if_true: "off".into(),
            true_args: vec![],
            if_false: "head".into(),
            false_args: forward,
        },
    });
    root.validate().unwrap();
    root
}

// n successful publications, k consecutive misses. Terminal misses
// branch directly to off, saving one trip through the loop header.
fn streak_value(rows: &[Flow24], p: f64, rho: f64, cap: usize, setup: f64, price: f64) -> f64 {
    let mut live = vec![vec![0.; cap]; 61];
    live[1][0] = 1.;
    let mut next = live.clone();
    let mut done = [0.; 61];
    let mut cost = 0.;
    for attempt in 1..60 {
        for row in &mut next {
            row.fill(0.);
        }
        for n in 1..=attempt {
            let eligible = rows[n].groups - rows[n - 1].groups;
            for k in 0..cap {
                let w = live[n][k];
                let late = if attempt == 1 {
                    p
                } else {
                    p * (1. - rho) + if k > 0 { rho } else { 0. }
                };
                next[n + 1][0] += w * (1. - late);
                if k + 1 == cap {
                    done[n] += w * late;
                    cost += w * late * eligible * (price - 1.);
                } else {
                    next[n][k + 1] += w * late;
                    cost += w * late * eligible * price;
                }
            }
        }
        std::mem::swap(&mut live, &mut next);
    }
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    for n in 1..=60 {
        done[n] += live[n].iter().sum::<f64>();
        let row = rows[n - 1];
        cost += done[n]
            * ((setup + 16.) * row.entered
                + (14. + 7. * first) * row.groups
                + 2. * (row.entered - row.finished)
                - row.gross);
    }
    assert!((done.iter().sum::<f64>() - 1.).abs() < 1e-9);
    -cost
}

#[test]
fn cohort_policy_streak() {
    let rows = [0., 0.0005].map(|f| stream_flow(&Pause::new(f)));
    let cases = [0.01, 0.05, 0.1];
    let mut best = [(f64::NEG_INFINITY, 0); 3];
    let mut free = best;
    for cap in [1, 2, 3, 4, 5, 8, 60] {
        let (setup, price) = match cap {
            1 => (208., 7.),
            60 => (209., 7.),
            _ => {
                let root = streak_screen(cap as u32);
                let bill = |trace: &[(u8, u8, Option<u8>)], out| {
                    run_delayed(root.clone(), true, trace, out)
                };
                let mut trace = vec![(1, 1, Some(0))];
                let old = (1, 1, None);
                trace.extend(vec![old; cap]);
                let (setup, quit) = bill(&trace, KEEP);
                let price = (quit + 1 - 16 - 18 - 2) / cap as u64;
                assert_eq!(quit, 16 + 18 + cap as u64 * price - 1 + 2);
                trace.pop();
                trace.push((1, 1, Some(1)));
                trace.extend(vec![old; cap - 1]);
                trace.extend([(1, 1, Some(2)), (1, 1, Some(3))]);
                assert_eq!(
                    bill(&trace, SWITCH_RULE),
                    (setup, 16 + 4 * 18 + 2 * (cap as u64 - 1) * price)
                );
                let mut full = (0..59).map(|i| (10, 1, Some(i))).collect::<Vec<_>>();
                full.push((10, 1, None));
                assert_eq!(bill(&full, KEEP), (setup, 16 + 59 * 11 + price + 2));
                (setup as f64, price as f64)
            }
        };
        for (i, p) in cases.into_iter().enumerate() {
            let mut net = 0.;
            let mut ideal = 0.;
            for env in &rows {
                for rho in [0., 0.99] {
                    let value = streak_value(env, p, rho, cap, setup, price);
                    if cap == 1 || cap == 60 {
                        assert!((value - burst_value(env, p, rho, cap == 60)).abs() < 1e-7);
                    }
                    net += value / 4.;
                    ideal +=
                        streak_value(env, p, rho, cap, if cap == 1 { 208. } else { 209. }, 7.) / 4.;
                }
            }
            if net > best[i].0 {
                best[i] = (net, cap);
            }
            if ideal > free[i].0 {
                free[i] = (ideal, cap);
            }
            println!("STREAK24 cap={cap} setup={setup} price={price} p={p} net={net:.6} ideal={ideal:.6}");
        }
    }
    println!("CHOICE24 best={best:.6?} free={free:.6?}");
}

#[test]
fn cohort_policy_break_even() {
    let samples = [0., 0.0005].map(|f| stream_flow(&Pause::new(f)));
    for modes in [&[0.][..], &[0.99][..], &[0., 0.99][..]] {
        let net = |p: f64, retry: bool| {
            let mut total = 0.;
            for env in &samples {
                for &rho in modes {
                    total += burst_value(env, p, rho, retry);
                }
            }
            total / (2 * modes.len()) as f64
        };
        let (mut a, mut b) = (0., 0.25);
        assert!(net(a, true) > 0. && net(b, true) < 0.);
        for _ in 0..23 {
            let mid = (a + b) / 2.;
            if net(mid, true) > 0. {
                a = mid;
            } else {
                b = mid;
            }
        }
        for env in &samples {
            for &rho in modes {
                for p in [a, b] {
                    assert!(
                        (streak_value(env, p, rho, 60, 209., 7.) - burst_value(env, p, rho, true))
                            .abs()
                            < 1e-7
                    );
                }
            }
        }
        println!(
            "LIMIT24 rho={modes:?} lower={a:.9} upper={b:.9} stop={:.6}",
            net(a, false)
        );
    }
}

// One calendar slot elapses even when the previous publication is reread.
// Index the hidden market at the next unread group for FIFO, or at the
// current group for latest-only. Lag is never visible to the reader.
#[derive(Clone, Copy, PartialEq)]
enum Feed {
    Fifo,
    Latest,
}

fn calendar_value(env: &Pause, p: f64, rho: f64, retry: bool, feed: Feed) -> f64 {
    calendar_flow(
        env,
        p,
        rho,
        feed,
        if retry {
            Observation::Retry
        } else {
            Observation::First
        },
    )
    .0
}

#[derive(Clone, Copy, PartialEq)]
enum Observation {
    First,
    Pair,
    Retry,
}

// Absorb on the first signal. Pair is only a censored probability
// calculation and has no deployable policy value.
fn calendar_flow(env: &Pause, p: f64, rho: f64, feed: Feed, mode: Observation) -> (f64, f64) {
    let retry = mode != Observation::First;
    let mut signal = 0.;
    let first = 1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.;
    let both = [0.0005, 0.0025].map(|h| bookends(h)[0]);
    let mut net = 0.;
    for initial in 0..2 {
        let mut live = vec![[[[0.; 2]; 32]; 2]; 1];
        live[0][0][0][initial] = 1.;
        let mut finished = 0.;
        for age in 1..=60 {
            // Weight costs by eligibility and rewards by remaining horizon.
            let mut eligible = 0.;
            let mut value = [0.; 2];
            for r in age..env.stop.len() {
                let weight = env.stop[r][initial];
                eligible += weight;
                for j in 0..2 {
                    value[j] += weight * env.future[r - age][j];
                }
            }
            if age == 1 {
                net -= eligible * if retry { 225. } else { 224. };
            }
            let mut next = vec![[[[0.; 2]; 32]; 2]; if feed == Feed::Latest { 1 } else { age + 1 }];
            let mut active = 0.;
            for (lag, states) in live.iter().enumerate() {
                let reward = env.after(value, lag + 1);
                for prev in 0..2 {
                    let late = match age {
                        1 => 0.,
                        2 => p,
                        _ => p * (1. - rho) + rho * prev as f64,
                    };
                    for i in 0..32 {
                        for j in 0..2 {
                            let w = states[prev][i][j];
                            if w == 0. {
                                continue;
                            }
                            let ok = w * (1. - late);
                            let old = w * late;
                            net -= eligible
                                * (ok * (14. + 7. * first) + old * if retry { 7. } else { 8. });
                            if retry && !(mode == Observation::Pair && prev == 1) {
                                if feed == Feed::Latest {
                                    next[0][1][i][j] += old * (1. - env.flip);
                                    next[0][1][i][1 - j] += old * env.flip;
                                } else {
                                    next[lag + 1][1][i][j] += old;
                                }
                            } else {
                                signal += eligible * old;
                                finished += old;
                            }
                            let hit = ok * both[j];
                            let miss = ok * (first - both[j]);
                            let fresh = &mut next[lag][0];
                            fresh[i][j] += ok * (1. - first);
                            if i < 24 {
                                fresh[i + 8][j] += hit;
                            } else {
                                net += hit * reward[j];
                                finished += hit;
                            }
                            if i % 8 < 7 {
                                fresh[i + 1][j] += miss;
                            } else {
                                finished += miss;
                            }
                        }
                    }
                }
            }
            for stages in &mut next {
                for pair in &mut stages[0] {
                    *pair = change(*pair, env.flip);
                }
                active += stages.iter().flatten().flatten().sum::<f64>();
            }
            assert!((active + finished - 1.).abs() < 1e-9);
            let expires = if age == 60 {
                eligible
            } else {
                env.stop[age][initial]
            };
            net -= 2. * expires * active;
            live = next;
        }
    }
    (
        if mode == Observation::Pair {
            f64::NAN
        } else {
            net
        },
        signal,
    )
}

#[test]
fn cohort_policy_calendar() {
    let envs = [0., 0.0005].map(Pause::new);
    for rho in [0., 0.99] {
        for p in [0., 0.01, 0.05, 0.09, 0.1, 0.25, 1.] {
            let mut values = [0.; 4];
            for env in &envs {
                let rows = stream_flow(env);
                let paused = burst_value(&rows, p, rho, true);
                let fifo = calendar_value(env, p, rho, true, Feed::Fifo);
                let latest = calendar_value(env, p, rho, true, Feed::Latest);
                let stop = calendar_value(env, p, rho, false, Feed::Latest);
                assert!((stop - burst_value(&rows, p, rho, false)).abs() < 1e-7);
                if p == 0. {
                    assert!((fifo - paused).abs() < 1e-7);
                }
                if env.flip == 0. || p == 0. {
                    assert!((fifo - latest).abs() < 1e-7);
                }
                if p == 1. {
                    let cost = env
                        .stop
                        .iter()
                        .enumerate()
                        .skip(1)
                        .map(|(r, w)| {
                            (w[0] + w[1])
                                * (225.
                                    + 14.
                                    + 7. * (1. - (EXIT_PROBS[0][0] + EXIT_PROBS[0][1]) / 2.)
                                    + 7. * (r.min(60) - 1) as f64
                                    + 2.)
                        })
                        .sum::<f64>();
                    assert!((fifo + cost).abs() < 1e-7 && (latest + cost).abs() < 1e-7);
                }
                for (total, v) in values.iter_mut().zip([paused, fifo, latest, stop]) {
                    *total += v / 2.;
                }
            }
            println!("CAL25 rho={rho} p={p} paused/fifo/latest/stop={values:.7?}");
        }
    }
}

struct DelayStudy {
    // Per deployment: skip, stop on stale, keep trying.
    payoff: [[f64; 3]; 2],
    signal: [[f64; 2]; 2],
}

fn decision25(payoff: [[f64; 3]; 2], weights: [f64; 2]) -> (f64, usize) {
    let mut best = (0., 0);
    for i in 1..3 {
        let v = weights[0] * payoff[0][i] + weights[1] * payoff[1][i];
        if v > best.0 {
            best = (v, i);
        }
    }
    best
}

impl DelayStudy {
    fn new(p: f64) -> Self {
        let mut payoff = [[0.; 3]; 2];
        let mut signal = [[0.; 2]; 2];
        for env in [0., 0.0005].map(Pause::new) {
            for (k, rho) in [0., 0.99].into_iter().enumerate() {
                let (stop, one) = calendar_flow(&env, p, rho, Feed::Latest, Observation::First);
                let pair = calendar_flow(&env, p, rho, Feed::Latest, Observation::Pair).1;
                assert!(0. <= pair && pair <= one + 1e-10 && one <= 1.);
                payoff[k][1] += stop / 2.;
                payoff[k][2] += calendar_value(&env, p, rho, true, Feed::Latest) / 2.;
                signal[0][k] += one / 2.;
                signal[1][k] += pair / 2.;
            }
        }
        Self { payoff, signal }
    }

    fn split(&self, seen: [f64; 2]) -> (f64, [usize; 2]) {
        let (yes, a) = decision25(self.payoff, seen);
        let (no, b) = decision25(self.payoff, seen.map(|q| 1. - q));
        ((yes + no) / 2., [a, b])
    }
}

#[test]
fn cohort_policy_memory25() {
    for p in [0.05, 0.10] {
        let study = DelayStudy::new(p);
        let base = decision25(study.payoff, [0.5; 2]).0;
        let oracle = study.split([0., 1.]).0;
        let train = base - (study.payoff[0][2] + study.payoff[1][2]) / 2.;
        println!(
            "INFO25 p={p} base={base:.7} oracle={oracle:.7} train={train:.7} signal={:.8?}",
            study.signal
        );
        for (kind, q) in study.signal.into_iter().enumerate() {
            for n in [1, 16, 64, 256, 1024] {
                let seen = q.map(|v| 1. - (1. - v).powi(n));
                let (v, actions) = study.split(seen);
                assert!(v >= base - 1e-9 && v <= oracle + 1e-9);
                let gain = v - base;
                let fee = (seen[0] + seen[1]) / 2.;
                let reuse = |cost: f64| {
                    if gain > 1e-10 {
                        (cost / gain).ceil()
                    } else {
                        f64::INFINITY
                    }
                };
                println!("MEM25 p={p} kind={kind} n={n} actions={actions:?} gain={gain:.8} free={} paid={}",reuse(train*n as f64),reuse(train*n as f64+fee));
            }
        }
    }
}

fn entry25() -> f64 {
    [0., 0.0005]
        .map(Pause::new)
        .iter()
        .map(|env| env.stop[1..].iter().flatten().sum::<f64>() / 2.)
        .sum()
}

// States 0..k count consecutive clean windows, k+1 is a frozen
// rejection. All actions share the same probability of reaching an
// opportunity and of observing a first miss before ending a window.
fn online25(
    study: &DelayStudy,
    entry: f64,
    k: usize,
    drift: f64,
    freeze: bool,
    reject: usize,
    segments: usize,
) -> f64 {
    let mut live = vec![[0.; 2]; k + 2];
    live[0] = [0.5; 2];
    let mut total = 0.;
    for _ in 0..segments {
        let mut next = vec![[0.; 2]; k + 2];
        for (s, w) in live.iter().enumerate() {
            let action = if s == k {
                1
            } else if s > k {
                reject
            } else {
                2
            };
            for j in 0..2 {
                total += w[j] * study.payoff[j][action];
                if freeze && s >= k {
                    next[s][j] += w[j];
                } else {
                    let late = study.signal[0][j];
                    assert!(late <= entry);
                    next[s][j] += w[j] * (1. - entry);
                    next[(s + 1).min(k)][j] += w[j] * (entry - late);
                    next[if freeze { k + 1 } else { 0 }][j] += w[j] * late;
                }
            }
        }
        for w in &mut next {
            *w = change(*w, drift);
        }
        assert!((next.iter().flatten().sum::<f64>() - 1.).abs() < 1e-9);
        live = next;
    }
    total / segments as f64
}

#[test]
fn cohort_policy_online25() {
    let entry = entry25();
    let n = 2048;
    for (p, reject) in [(0.05, 2), (0.1, 0)] {
        let study = DelayStudy::new(p);
        let base = decision25(study.payoff, [0.5; 2]).0;
        let oracle = study.split([0., 1.]).0;
        let pending = (1. - (1. - entry).powi(n as i32)) / (entry * n as f64);
        let check = (0..2)
            .map(|j| {
                let late = study.signal[0][j] / entry;
                let [_, stop, retry] = study.payoff[j];
                (pending * retry
                    + (1. - pending) * ((1. - late) * stop + late * study.payoff[j][reject]))
                    / 2.
            })
            .sum::<f64>();
        assert!((online25(&study, entry, 1, 0., true, reject, n) - check).abs() < 1e-8);
        for drift in [0., 0.001, 0.01, 0.05] {
            for freeze in [true, false] {
                let gains = [1, 2, 3, 4, 8].map(|k| {
                    let value = online25(&study, entry, k, drift, freeze, reject, n);
                    assert!(value <= oracle + 1e-9);
                    (value - base) / entry
                });
                println!(
                    "ONLINE25 p={p} drift={drift} frozen={freeze} entry={entry:.6} fee={gains:.4?}"
                );
            }
        }
    }
}

// Consume one publication per recovery window. The bounded loop itself
// remembers the number of clean windows across autonomous reads.
fn freeze_program(k: u32, reject: u8) -> Program {
    let mut root = delay_screen(true);
    let u = |id| Param { id, ty: Type::U32 };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let ins = |id, op| Instruction { id, op };
    root.functions[0].blocks = vec![
        Block {
            id: "entry".into(),
            params: vec![b(0)],
            instructions: vec![
                ins(1, Op::ConstU32(0)),
                ins(2, Op::ConstU32(1)),
                ins(3, literal(b"/self/in")),
            ],
            terminator: Terminator::Jump {
                target: "head".into(),
                args: vec![1, 2, 3],
            },
        },
        Block {
            id: "head".into(),
            params: vec![u(1), u(2), b(3)],
            instructions: vec![],
            terminator: Terminator::RepeatBounded {
                limit: k,
                body: "read".into(),
                body_args: vec![1, 2, 3],
                done: "stop".into(),
                done_args: vec![],
            },
        },
        Block {
            id: "read".into(),
            params: vec![u(1), u(2), b(3)],
            instructions: vec![],
            terminator: Terminator::Yield {
                call: WorldCall::ReadBinary,
                args: vec![3],
                next: "check".into(),
                next_args: vec![1, 2, 3],
            },
        },
        Block {
            id: "check".into(),
            params: vec![u(1), u(2), b(3), b(4)],
            instructions: vec![ins(5, Op::ByteAt(4, 2)), ins(6, Op::EqU32(5, 1))],
            terminator: Terminator::Branch {
                condition: 6,
                if_true: "head".into(),
                true_args: vec![1, 2, 3],
                if_false: "reject".into(),
                false_args: vec![],
            },
        },
        Block {
            id: "stop".into(),
            params: vec![],
            instructions: vec![ins(1, literal(&[1]))],
            terminator: Terminator::Return { value: 1 },
        },
        Block {
            id: "reject".into(),
            params: vec![],
            instructions: vec![ins(1, literal(&[reject]))],
            terminator: Terminator::Return { value: 1 },
        },
    ];
    root.validate().unwrap();
    root
}

fn freeze_bills(k: usize, reject: usize) -> Vec<f64> {
    let root = freeze_program(k as u32, reject as u8);
    (0..=k).map(|clean|{
        let mut trace=vec![(0,0,Some(0));clean];
        if clean<k {trace.push((1,0,Some(0)));}
        let action=if clean<k {reject as u8} else {1};
        let (setup,run)=run_delayed(root.clone(),false,&trace,action);
        let writes=3*trace.len() as u64;
        println!("BILL25 k={k} clean={clean} action={action} setup={setup} run={run} writes={writes}");
        (setup+run+writes) as f64
    }).collect()
}

// Reserve the full invoice for unfinished training. Integrate over the
// number of opportunities, including the mass with fewer than k entries.
fn reserve25(study: &DelayStudy, entry: f64, bills: &[f64], n: usize) -> f64 {
    let k = bills.len() - 1;
    let mut count = vec![0.; k + 1];
    count[0] = 1.;
    for _ in 0..n {
        for i in (1..=k).rev() {
            let moved = count[i - 1] * entry;
            count[i] += moved;
            count[i - 1] -= moved;
        }
    }
    assert!((count.iter().sum::<f64>() - 1.).abs() < 1e-9);
    let max = bills.iter().copied().fold(0., f64::max);
    let mut cost = 0.;
    for late in study.signal[0].map(|x| x / entry) {
        for (m, w) in count.iter().enumerate() {
            let mut pending = w / 2.;
            for &fee in &bills[..m] {
                cost += pending * late * fee;
                pending *= 1. - late;
            }
            cost += pending * if m == k { bills[k] } else { max };
        }
    }
    cost
}

#[test]
fn cohort_policy_frozen25() {
    let entry = entry25();
    for (p, k, reject) in [(0.05, 3, 2), (0.10, 2, 0)] {
        let study = DelayStudy::new(p);
        let base = decision25(study.payoff, [0.5; 2]).0;
        let bills = freeze_bills(k, reject);
        for n in [256, 512, 1024, 2048] {
            let gross = (online25(&study, entry, k, 0., true, reject, n) - base) * n as f64;
            let reserve = reserve25(&study, entry, &bills, n);
            println!(
                "PAID25 p={p} n={n} gross={gross:.5} reserve={reserve:.5} net={:.5}",
                gross - reserve
            );
        }
    }
}

// In stationarity the distance between recovery opportunities is
// geometric. Its market-mode kernel has eigenvalues 1 and E[z^gap].
fn gap25(entry: f64, drift: f64) -> f64 {
    let z = 1. - 2. * drift;
    // Preserve the exact identity kernel when drift is zero.
    entry * z / (2. * drift + entry * z)
}

fn previous25(study: &DelayStudy, memory: f64) -> (f64, usize) {
    let same = (1. + memory) / 2.;
    let independent = decision25(study.payoff, [same, 1. - same]);
    let clustered = decision25(study.payoff, [1. - same, same]);
    ((independent.0 + clustered.0) / 2., clustered.1)
}

#[test]
fn cohort_policy_age25() {
    let entry = entry25();
    for p in [0.05, 0.1] {
        let study = DelayStudy::new(p);
        let base = previous25(&study, 0.).0;
        let oracle = previous25(&study, 1.).0;
        for drift in [0., 0.001, 0.01, 0.05] {
            let z: f64 = 1. - 2. * drift;
            let mut mass = entry;
            let mut timed = 0.;
            let mut bound = 0;
            let mut moment = 0.;
            for gap in 1..=4096 {
                let memory = z.powi(gap);
                let (v, action) = previous25(&study, memory);
                if action == 1 {
                    assert_eq!(bound, gap - 1);
                    bound = gap;
                }
                timed += mass * v;
                moment += mass * memory;
                mass *= 1. - entry;
            }
            let exact = gap25(entry, drift);
            assert!((moment - exact).abs() < 1e-10);
            let blind = previous25(&study, exact).0;
            assert!(base <= blind + 1e-9 && blind <= timed + 1e-9 && timed <= oracle + 1e-9);
            if drift == 0. {
                assert!((timed - oracle).abs() < 1e-9);
            }
            if drift > 0. {
                assert!(bound < 4096);
            }
            println!(
                "AGE25 p={p} drift={drift} last={bound} blind={:.6} timed={:.6} clock={:.6}",
                (blind - base) / entry,
                (timed - base) / entry,
                (timed - blind) / entry
            );
        }
    }
}

// Apply the unnormalised transition over gaps 1..limit. Lost mass
// takes the default retry action, so no conditioning on future arrivals.
fn recent25(entry: f64, drift: f64, limit: i32) -> [f64; 2] {
    let mass = 1. - (1. - entry).powi(limit);
    let moment = gap25(entry, drift) * (1. - ((1. - entry) * (1. - 2. * drift)).powi(limit));
    [(mass + moment) / 2., (mass - moment) / 2.]
}

fn clean25(study: &DelayStudy, entry: f64, k: usize, prior: [f64; 2], last: [f64; 2]) -> f64 {
    let mut w = [0.5; 2];
    for i in 1..=k {
        let [same, other] = if i == k { last } else { prior };
        let [a, b] = [0, 1].map(|j| w[j] * (1. - study.signal[0][j] / entry));
        w = [a * same + b * other, b * same + a * other];
    }
    (0..2)
        .map(|j| w[j] * (study.payoff[j][1] - study.payoff[j][2]) / entry)
        .sum()
}

#[test]
fn cohort_policy_expiry25() {
    let entry = entry25();
    let study = DelayStudy::new(0.05);
    let base = decision25(study.payoff, [0.5; 2]);
    assert_eq!(base.1, 2);
    for drift in [0., 0.001, 0.01, 0.05] {
        let full = recent25(entry, drift, 4096);
        let mut upper = 0.;
        let mut mass = entry;
        for gap in 1..=4096 {
            upper += mass * (previous25(&study, (1. - 2. * drift).powi(gap)).0 - base.0) / entry;
            mass *= 1. - entry;
        }
        let mut best = [(0., 0, 0); 3];
        for k in 1..=8 {
            let plain = clean25(&study, entry, k, full, full);
            let flow = |n| online25(&study, entry, k, drift, false, 2, n);
            let check = (2. * flow(4096) - flow(2048) - base.0) / entry;
            assert!((check - plain).abs() < 1e-6);
            for limit in 1..=512 {
                let short = recent25(entry, drift, limit);
                let recent = clean25(&study, entry, k, full, short);
                let all = clean25(&study, entry, k, short, short);
                for (i, gain) in [plain, recent, all].into_iter().enumerate() {
                    assert!(gain <= upper + 1e-8);
                    if gain > best[i].0 {
                        best[i] = (gain, k, if i == 0 { 0 } else { limit });
                    }
                }
            }
        }
        println!(
            "EXPIRY25 drift={drift} bound={upper:.7} plain/latest/all={best:.8?} paid={:.8}",
            best.iter().map(|x| x.0).fold(0., f64::max) - 1.
        );
    }
}

// Joint mass of capped streak and mode at the PREVIOUS opportunity.
// The new gap is independent of both. A saturated streak means >= cap.
fn streak_mass25(study: &DelayStudy, entry: f64, drift: f64, cap: usize) -> Vec<[f64; 2]> {
    let flip = (1. - gap25(entry, drift)) / 2.;
    let mut tail = [0.5; 2];
    let mut mass = vec![];
    for _ in 0..cap {
        let before = change(tail, flip);
        let longer = [0, 1].map(|j| before[j] * (1. - study.signal[0][j] / entry));
        mass.push([tail[0] - longer[0], tail[1] - longer[1]]);
        tail = longer;
    }
    mass.push(tail);
    assert!(mass.iter().flatten().all(|&x| x >= -1e-12));
    assert!((mass.iter().flatten().sum::<f64>() - 1.).abs() < 1e-10);
    mass
}

fn price25() -> (f64, f64) {
    let mut w = routing_world(false);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    let key = "/self/route".to_string();
    let bytes = 43u16.to_le_bytes().to_vec();
    let mut costs = vec![];
    for action in [
        Action::Write {
            actor: ORGANISM_ID,
            key: key.clone(),
            bytes: bytes.clone(),
            expected_version: None,
        },
        Action::Read {
            actor: ORGANISM_ID,
            key,
        },
    ] {
        let t = w.tick(Some(action.clone()));
        assert_eq!(t, replay.tick(Some(action)));
        assert_eq!(t.code, Code::Ok);
        if !costs.is_empty() {
            assert_eq!(t.payload, bytes);
        }
        costs.push(t.gas_charged);
    }
    assert_eq!(
        w.state.nodes[&NodeId::A].gas_available,
        3000 - costs.iter().sum::<u64>()
    );
    assert_eq!(w.snapshot_json(), replay.snapshot_json());
    (costs[0] as f64, costs[1] as f64)
}

#[test]
fn cohort_policy_purchase25() {
    let entry = entry25();
    let study = DelayStudy::new(0.05);
    let (write, read) = price25();
    let base = decision25(study.payoff, [0.5; 2]).0;
    for drift in [0., 0.001, 0.01, 0.05] {
        let mut direct = 0.;
        let mut gains = [0.; 3];
        let mut rates = [0.; 3];
        let mut thresholds = vec![];
        for (s, w) in streak_mass25(&study, entry, drift, 8)
            .into_iter()
            .enumerate()
        {
            let blind = decision25(study.payoff, change(w, (1. - gap25(entry, drift)) / 2.)).0;
            let mut timed = 0.;
            let mut mass = entry;
            let mut limit = 0;
            for gap in 1..=4096 {
                let flip = (1. - (1. - 2. * drift).powi(gap)) / 2.;
                let (v, a) = decision25(study.payoff, change(w, flip));
                timed += mass * v;
                mass *= 1. - entry;
                if a == 1 {
                    limit = gap;
                }
            }
            direct += blind;
            let benefit = (timed - blind) / entry;
            assert!(benefit >= -1e-9);
            for (i, fee) in [0., read, write + read].into_iter().enumerate() {
                let q = w[0] + w[1];
                if benefit - fee * q > 1e-10 {
                    gains[i] += benefit - fee * q;
                    rates[i] += q;
                    if i == 1 {
                        thresholds.push((s, limit));
                    }
                }
            }
        }
        let extra = (direct - base) / entry;
        assert!(gains[0] >= gains[1] && gains[1] >= gains[2]);
        if drift == 0. {
            assert_eq!(rates, [0.; 3]);
        }
        if drift == 0.001 {
            let benchmark = clean25(
                &study,
                entry,
                3,
                recent25(entry, drift, 4096),
                recent25(entry, drift, 43),
            );
            assert!(extra + gains[0] >= benchmark - 1e-9);
        }
        println!("BUY25 drift={drift} write={write} read={read} blind={extra:.6} increments={gains:.7?} rates={rates:.6?} thresholds={thresholds:?} always_write={:.6}",extra+gains[1]-write);
    }
}

// Number of observed changes, not the hidden mode or gap sequence.
// Integrate over unknown gaps before emitting the next observed flag.
fn changes25(study: &DelayStudy, entry: f64, drift: f64, n: usize) -> Vec<f64> {
    if n == 0 {
        return vec![1.];
    }
    let flip = (1. - gap25(entry, drift)) / 2.;
    let late = study.signal[0].map(|q| q / entry);
    let mut live = vec![[[0.; 2]; 2]; n];
    let mut next = live.clone();
    let mut mean = 0.;
    for j in 0..2 {
        live[0][0][j] = (1. - late[j]) / 2.;
        live[0][1][j] = late[j] / 2.;
        let q = change(late, flip)[j];
        mean += (late[j] * (1. - q) + (1. - late[j]) * q) / 2.;
    }
    for t in 1..n {
        next[..=t].fill([[0.; 2]; 2]);
        for c in 0..t {
            for old in 0..2 {
                let w = change(live[c][old], flip);
                for j in 0..2 {
                    next[c + old][0][j] += w[j] * (1. - late[j]);
                    next[c + 1 - old][1][j] += w[j] * late[j];
                }
            }
        }
        std::mem::swap(&mut live, &mut next);
    }
    let dist: Vec<f64> = live.iter().map(|v| v.iter().flatten().sum()).collect();
    assert!((dist.iter().sum::<f64>() - 1.).abs() < 1e-9);
    let actual = dist
        .iter()
        .enumerate()
        .map(|(i, q)| i as f64 * q)
        .sum::<f64>();
    assert!((actual - mean * (n - 1) as f64).abs() < 1e-7);
    dist
}

fn transfer_pay25(study: &DelayStudy, entry: f64, drift: f64, fee: f64) -> [f64; 3] {
    available25(study, entry, drift, fee, 8)
}

fn available25(study: &DelayStudy, entry: f64, drift: f64, fee: f64, available: usize) -> [f64; 3] {
    if available < 3 {
        return [0.; 3];
    }
    let full = recent25(entry, drift, 4096);
    let plain = clean25(study, entry, 3, full, full);
    let mut paid = 0.;
    for (s, w) in streak_mass25(study, entry, drift, available.min(8))
        .into_iter()
        .enumerate()
        .skip(4)
    {
        let [a, b] = recent25(
            entry,
            drift,
            match s {
                4 => 43,
                5 => 45,
                _ => 46,
            },
        );
        let active = [w[0] * a + w[1] * b, w[1] * a + w[0] * b];
        for j in 0..2 {
            paid += active[j] * (study.payoff[j][1] - study.payoff[j][2]) / entry - w[j] * fee;
        }
    }
    [0., plain, paid]
}

#[test]
fn cohort_policy_transfer25() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let drift = [0., 0.001, 0.01, 0.05];
    let fee = price25().1;
    let pay = drift.map(|d| transfer_pay25(&study, entry, d, fee));
    let upper = pay
        .iter()
        .map(|row| row.iter().copied().fold(0., f64::max) / 4.)
        .sum::<f64>();
    println!("ARM25 upper={upper:.6} pay={pay:.6?}");
    for n in [0, 8, 32, 128, 512, 1024] {
        let dist = drift.map(|d| changes25(&study, entry, d, n));
        let mut gain = [0.; 4];
        let mut chosen = [0.; 3];
        for c in 0..dist[0].len() {
            let mut best = (0., 0);
            for a in 1..3 {
                let v = (0..4).map(|j| dist[j][c] * pay[j][a]).sum::<f64>();
                if v > best.0 {
                    best = (v, a);
                }
            }
            for j in 0..4 {
                gain[j] += dist[j][c] * pay[j][best.1];
                chosen[best.1] += dist[j][c] / 4.;
            }
        }
        let avg = gain.iter().sum::<f64>() / 4.;
        assert!(avg >= -1e-9 && avg <= upper + 1e-9);
        assert!((chosen.iter().sum::<f64>() - 1.).abs() < 1e-9);
        println!("LEARN25 n={n} mean={avg:.7} by_drift={gain:.6?} choices={chosen:.6?}");
    }
}

struct Budget25 {
    likelihood: [Vec<f64>; 4],
    returns: [[f64; 3]; 4],
    cost: f64,
}

#[derive(Default)]
struct Plan25 {
    action: u8,
    net: f64,
    batches: f64,
    fixed: [f64; 4],
    // Conditional on the true training parameter, for forward audit.
    realized: [f64; 4],
}

impl Budget25 {
    // w contains joint probabilities, so sibling values add directly.
    fn plan(&self, w: [f64; 4], left: usize) -> Plan25 {
        let mut out = Plan25::default();
        for a in 1..3 {
            let v = (0..4).map(|j| w[j] * self.returns[j][a]).sum::<f64>();
            if v > out.net {
                out.net = v;
                out.action = a as u8;
                out.realized = self.returns.map(|row| row[a]);
            }
        }
        out.fixed[0] = out.net;
        if left == 0 {
            return out;
        }
        let mass = w.iter().sum::<f64>();
        let mut buy = -mass * self.cost;
        let mut batches = mass;
        let mut realized = [-self.cost; 4];
        for c in 0..self.likelihood[0].len() {
            let probs = [0, 1, 2, 3].map(|j| self.likelihood[j][c]);
            let child = self.plan([0, 1, 2, 3].map(|j| w[j] * probs[j]), left - 1);
            buy += child.net;
            batches += child.batches;
            for j in 0..4 {
                realized[j] += probs[j] * child.realized[j];
            }
            for i in 1..=left {
                out.fixed[i] += child.fixed[i - 1];
            }
        }
        for i in 1..=left {
            out.fixed[i] -= mass * self.cost;
        }
        if buy > out.net {
            out.net = buy;
            out.batches = batches;
            out.realized = realized;
        }
        assert!(out.fixed[..=left].iter().all(|&v| v <= out.net + 1e-9));
        assert!((out.net - (0..4).map(|j| w[j] * out.realized[j]).sum::<f64>()).abs() < 1e-8);
        out
    }
}

#[test]
fn cohort_policy_budget25() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let drift = [0., 0.001, 0.01, 0.05];
    let (write, read) = price25();
    let pay = drift.map(|d| transfer_pay25(&study, entry, d, read));
    let avg = [0, 1, 2].map(|a| pay.iter().map(|row| row[a] / 4.).sum::<f64>());
    let likelihood = drift.map(|d| changes25(&study, entry, d, 8));
    for retain in [1., 0.9, 0.5, 0.] {
        for n in [32., 128., 512.] {
            let returns =
                pay.map(|row| [0, 1, 2].map(|a| n * (retain * row[a] + (1. - retain) * avg[a])));
            for fee in [read, read + write] {
                let study = Budget25 {
                    likelihood: likelihood.clone(),
                    returns,
                    cost: 8. * fee,
                };
                let plan = study.plan([0.25; 4], 3);
                assert!(plan.batches <= 3. + 1e-9);
                if retain == 0. {
                    assert_eq!(plan.batches, 0.);
                }
                let fixed = plan.fixed.iter().copied().fold(0., f64::max);
                println!("BUDGET25 retain={retain} n={n} fee={fee} fixed={fixed:.4} adaptive={:.4} batches={:.4} by_train={:.3?}",plan.net,plan.batches,plan.realized);
            }
        }
    }
}

#[test]
fn cohort_policy_cold25() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let drift = [0., 0.001, 0.01, 0.05];
    let (write, read) = price25();
    let likelihood = drift.map(|d| changes25(&study, entry, d, 8));
    let steady = drift.map(|d| transfer_pay25(&study, entry, d, read));
    let startup: Vec<_> = (0..9)
        .map(|s| drift.map(|d| available25(&study, entry, d, read, s)))
        .collect();
    assert_eq!(startup[8], steady);
    for row in &startup[..3] {
        assert_eq!(*row, [[0.; 3]; 4]);
    }
    for (prior, weights) in [
        ("all", [0.25; 4]),
        ("moving", [0., 1. / 3., 1. / 3., 1. / 3.]),
    ] {
        for fee in [read, read + write] {
            let mut budget = Budget25 {
                likelihood: likelihood.clone(),
                returns: [[0.; 3]; 4],
                cost: fee * 8.,
            };
            let mut first = None;
            for n in 1..=512 {
                for j in 0..4 {
                    for a in 0..3 {
                        budget.returns[j][a] += startup[(n - 1).min(8)][j][a];
                    }
                }
                let plan = budget.plan(weights, 3);
                if plan.batches > 0. && first.is_none() {
                    first = Some(n);
                }
                if n == 128 || n == 512 {
                    let fixed = plan.fixed.iter().copied().fold(0., f64::max);
                    println!("COLD25 prior={prior} fee={fee} n={n} first={first:?} fixed={fixed:.5} adaptive={:.5} batches={:.5} realized={:.4?}",plan.net,plan.batches,plan.realized);
                }
            }
        }
    }
}

struct Leaf25 {
    counts: Vec<u8>,
    action: u8,
    weights: [f64; 4],
}

impl Budget25 {
    fn compile(
        &self,
        w: [f64; 4],
        path: &mut Vec<u8>,
        table: &mut Vec<u8>,
        leaves: &mut Vec<Leaf25>,
    ) -> u8 {
        let plan = self.plan(w, 3 - path.len());
        if plan.batches == 0. {
            leaves.push(Leaf25 {
                counts: path.clone(),
                action: plan.action,
                weights: w,
            });
            return 248 + plan.action;
        }
        let width = self.likelihood[0].len();
        let mut row = vec![0; width];
        for (c, cell) in row.iter_mut().enumerate() {
            path.push(c as u8);
            let child = [0, 1, 2, 3].map(|j| w[j] * self.likelihood[j][c]);
            *cell = self.compile(child, path, table, leaves);
            path.pop();
        }
        if let Some(i) = table.chunks_exact(width).position(|v| v == row) {
            return (width * i) as u8;
        }
        let offset = table.len();
        assert!(offset < 248 && offset + width <= 256);
        table.extend(row);
        offset as u8
    }
}

fn controller25(table: &[u8], start: u8) -> Program {
    let mut root = resident_screen(table);
    let blocks = &mut root.functions[0].blocks;
    blocks.retain(|b| b.id != "first" && b.id != "last");
    let ins = |id, op| Instruction { id, op };
    for block in blocks {
        match (&*block.id, &mut block.terminator) {
            ("entry", Terminator::Jump { args, .. }) => {
                block.instructions[4].op = Op::ConstU32(start as u32);
                block.instructions[5].op = Op::ConstU32(248);
                args[8] = 5;
            }
            ("head", Terminator::RepeatBounded { limit, .. }) => *limit = 3,
            ("check", term) => {
                block.instructions = vec![
                    ins(12, Op::ByteAt(11, 2)),
                    ins(13, Op::Add(9, 12)),
                    ins(14, Op::ByteAt(8, 13)),
                    ins(15, Op::Div(14, 6)),
                    ins(16, Op::EqU32(15, 1)),
                ];
                *term = Terminator::Branch {
                    condition: 16,
                    if_true: "head".into(),
                    true_args: vec![1, 2, 3, 4, 5, 6, 7, 8, 14, 10],
                    if_false: "end".into(),
                    false_args: vec![14],
                };
            }
            ("read" | "off" | "end", _) => (),
            _ => unreachable!(),
        }
    }
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_controller25() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let drift = [0., 0.001, 0.01, 0.05];
    let (write, read) = price25();
    for n in [128, 256, 384, 512] {
        for marginal in [0., 13.] {
            let budget = Budget25 {
                cost: 8. * (write + read) + marginal,
                likelihood: drift.map(|d| changes25(&study, entry, d, 8)),
                returns: drift.map(|d| {
                    let mut total = [0.; 3];
                    for s in 0..n {
                        let gains = available25(&study, entry, d, read, s);
                        for j in 0..3 {
                            total[j] += gains[j];
                        }
                    }
                    total
                }),
            };
            let prior = [0.25; 4];
            let plan = budget.plan(prior, 3);
            if plan.batches == 0. {
                println!("CTRL25 n={n} marginal={marginal} skip");
                continue;
            }
            let mut overhead = None;
            let mut leaves = vec![];
            let mut table = vec![];
            let start = budget.compile(prior, &mut vec![], &mut table, &mut leaves);
            let root = controller25(&table, start);
            let mut setup = None;
            let (mut mass, mut batches, mut value, mut extra) = (0., 0., 0., 0.);
            for leaf in &leaves {
                let trace: Vec<_> = leaf.counts.iter().map(|&c| (c, 0, Some(0))).collect();
                let (install, run) = run_delayed(root.clone(), false, &trace, 248 + leaf.action);
                assert_eq!(*setup.get_or_insert(install), install);
                let fixed = run + (write as u64) * trace.len() as u64 - 13 * trace.len() as u64;
                assert_eq!(*overhead.get_or_insert(fixed), fixed);
                let p = leaf.weights.iter().sum::<f64>();
                mass += p;
                batches += p * trace.len() as f64;
                extra += p * (run as f64 + write * trace.len() as f64);
                for j in 0..4 {
                    value += leaf.weights[j] * budget.returns[j][leaf.action as usize];
                }
            }
            value -= batches * budget.cost;
            assert!((mass - 1.).abs() < 1e-9 && (batches - plan.batches).abs() < 1e-9);
            assert!((value - plan.net).abs() < 1e-7);
            let install = setup.unwrap();
            value += marginal * batches;
            let after = value - extra - install as f64;
            println!("CTRL25 n={n} marginal={marginal} batches={batches:.5} fixed={overhead:?} deploy={:.5} paths={} bytes={} setup={install} extra={extra:.5} before={value:.5} after={:.5}",after.max(0.),leaves.len(),table.len(),after);
        }
    }
}

#[path = "b39_flags.rs"]
mod flags;
