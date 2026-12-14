use super::*;

struct Tagged {
    old: Vec<u8>,
    table: Vec<u8>,
    code: Vec<u8>,
    cut: u8,
    examples: [Vec<u8>; 2],
}

fn votes(mask: usize) -> Vec<u8> {
    (0..8).map(|i| ((mask >> i) & 1) as u8).collect()
}

fn walk(table: &[u8], input: &[u8]) -> u8 {
    input.iter().fold(0u8, |s, b| table[(s + b) as usize])
}

fn tagged() -> Tagged {
    let e = classifier(&market(256));
    let old = fixed_table(e);
    let (end, _) = advance_table(e, &old, 8, initial_states(&old));
    let support: Vec<bool> = end
        .iter()
        .map(|s| {
            let [a, b] = s.map(|row| row[0] + row[1]);
            a + b > 0. && a >= b
        })
        .collect();
    let (table, code, cut) = relabel_states(&old, &support);
    let (new, _) = advance_table(e, &table, 8, initial_states(&table));
    let expected = classifier(&fixed_run(e, &old, 8).0);
    for h in 0..2 {
        let observed: f64 = new[cut / 2..].iter().map(|s| s[h][0] + s[h][1]).sum();
        assert!((observed - expected[h]).abs() < 1e-10);
    }
    let mut examples = [vec![], vec![]];
    for mask in 0..256 {
        let tape = votes(mask);
        let state = walk(&old, &tape) as usize / 2;
        examples[usize::from(support[state])] = tape;
    }
    assert!(examples.iter().all(|x| x.len() == 8));
    Tagged {
        old,
        table,
        code,
        cut: cut.try_into().unwrap(),
        examples,
    }
}

fn isolated_bytes(vm: &Program, input: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0];
    bytes.extend_from_slice(input);
    let (Value::Bytes(out), _) = ocee_organism_vm::run_isolated(vm, bytes, 100000).unwrap() else {
        panic!("missing byte result")
    };
    out[4..].to_vec()
}

fn native(raw: &Batch, root: Program, fee: u64, input: &[u8]) -> (Vec<u8>, i64) {
    let (batch, out) = execute_batch(
        Policy::Calibrate,
        64,
        fee,
        &orders(4),
        120,
        root,
        Some(input),
    );
    assert_eq!(batch.path, raw.path);
    assert_eq!(batch.costs, raw.costs);
    (out, batch.total() as i64 - raw.total() as i64)
}

#[test]
fn archive_tags() {
    let t = tagged();
    let roots = [&t.old, &t.table].map(|x| batch_program(x, 8, false));
    let vm = roots.each_ref().map(|p| isolated(p.clone(), 8));
    for mask in 0..256 {
        let tape = votes(mask);
        let state = walk(&t.old, &tape);
        assert_eq!(isolated_bytes(&vm[0], &tape), [state]);
        assert_eq!(isolated_bytes(&vm[1], &tape), [t.code[state as usize / 2]]);
    }
    for (bit, tape) in t.examples.iter().enumerate() {
        let fee = [8, 120][bit];
        let raw = paid_batch(Policy::Calibrate, 64, fee, &orders(4), 120);
        let [(a, base), (b, paid)] = roots.each_ref().map(|p| native(&raw, p.clone(), fee, tape));
        assert_eq!(b, [t.code[a[0] as usize / 2]]);
        assert_eq!(usize::from(b[0] >= t.cut), bit);
        assert_eq!(base, paid);
        println!(
            "TAG bit={bit} cut={} old={a:?} new={b:?} base={base} paid={paid}",
            t.cut
        );
    }
}

fn counted(t: &Tagged) -> Program {
    let mut p = batch_program(&t.table, 8, false);
    let plan = p.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    let state = plan
        .instructions
        .iter()
        .find_map(|i| match i.op {
            Op::PackByte(s) => Some(s),
            _ => None,
        })
        .unwrap();
    plan.instructions.pop();
    plan.instructions.extend([
        ins(20, Op::ConstU32(9)),
        ins(21, Op::ByteAt(2, 20)),
        ins(22, Op::ConstU32(t.cut.into())),
        ins(23, Op::Div(state, 22)),
        ins(24, Op::Add(21, 23)),
        ins(25, Op::PackByte(24)),
        ins(26, Op::Concat(18, 25)),
        ins(19, Op::Concat(3, 26)),
    ]);
    p.validate().unwrap();
    p
}

#[test]
fn archive_counter() {
    let t = tagged();
    let program = counted(&t);
    let vm = isolated(program.clone(), 8);
    let check = |mut tape: Vec<u8>, old: u8| {
        let state = walk(&t.table, &tape);
        tape.push(old);
        assert_eq!(
            isolated_bytes(&vm, &tape),
            [state, old + u8::from(state >= t.cut)]
        );
    };
    for m in 0..256 {
        for old in [0, 31, 127] {
            check(votes(m), old);
        }
    }
    for tape in &t.examples {
        for old in 0..128 {
            check(tape.clone(), old);
        }
    }
    let mut old = 0;
    for (i, bit) in [0, 1, 1, 0].into_iter().enumerate() {
        let fee = [8, 120][i % 2];
        let raw = paid_batch(Policy::Calibrate, 64, fee, &orders(4), 120);
        let mut input = t.examples[bit].clone();
        let (state, base) = native(&raw, batch_program(&t.table, 8, false), fee, &input);
        input.push(old);
        let (out, cost) = native(&raw, program.clone(), fee, &input);
        assert_eq!(out, [state[0], old + bit as u8]);
        old = out[1];
        println!(
            "COUNTER bit={bit} sum={old} base={base} cost={cost} delta={}",
            cost - base
        );
    }
}

fn group_program(t: &Tagged, n: u32, count: bool) -> Program {
    let mut p = batch_program(&t.table, 8, false);
    let blocks = &mut p.functions[0].blocks;
    let plan = blocks.iter_mut().find(|b| b.id == "plan").unwrap();
    let ins = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    let mut params = vec![b(2), b(3), b(10), u(11), u(12)];
    let mut args = vec![2, 3, 10, 11, 12];
    plan.instructions = vec![
        ins(10, literal(&t.table)),
        ins(11, Op::ConstU32(1)),
        ins(12, Op::ConstU32(1)),
    ];
    let mut body = vec![];
    let mut pos = 11;
    // State zero makes the first index equal to the first vote.
    let mut state = 0;
    for i in 0..8 {
        let id = 100 + 4 * i;
        body.push(ins(id, Op::ByteAt(2, pos)));
        let index = if i == 0 {
            id
        } else {
            body.push(ins(id + 1, Op::Add(id, state)));
            id + 1
        };
        body.push(ins(id + 2, Op::ByteAt(10, index)));
        body.push(ins(id + 3, Op::Add(pos, 12)));
        state = id + 2;
        pos = id + 3;
    }
    body.extend([ins(20, Op::PackByte(state)), ins(21, Op::Concat(3, 20))]);
    let mut next = vec![2, 21, 10, pos, 12];
    let mut done_args = vec![3];
    let mut done_params = vec![b(3)];
    let mut finish = vec![];
    if count {
        plan.instructions.extend([
            ins(13, Op::ConstU32(t.cut.into())),
            ins(14, Op::ConstU32(0)),
        ]);
        params.extend([u(13), u(14)]);
        args.extend([13, 14]);
        body.extend([ins(22, Op::Div(state, 13)), ins(23, Op::Add(14, 22))]);
        next.extend([13, 23]);
        done_args.push(14);
        done_params.push(u(14));
        finish.extend([ins(15, Op::PackByte(14)), ins(16, Op::Concat(3, 15))]);
    }
    let jump = |args| Terminator::Jump {
        target: "group".into(),
        args,
    };
    plan.terminator = jump(args.clone());
    blocks.push(Block {
        id: "group".into(),
        params: params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: n,
            body: "record".into(),
            body_args: args,
            done: "finish".into(),
            done_args,
        },
    });
    blocks.push(Block {
        id: "record".into(),
        params,
        instructions: body,
        terminator: jump(next),
    });
    blocks.push(Block {
        id: "finish".into(),
        params: done_params,
        instructions: finish,
        terminator: Terminator::Return {
            value: if count { 16 } else { 3 },
        },
    });
    p.validate().unwrap();
    p
}

#[test]
fn archive_group() {
    let t = tagged();
    let raw = paid_batch(Policy::Calibrate, 64, 8, &orders(4), 120);
    for n in [4, 8, 16, 32] {
        let input: Vec<u8> = (0..n)
            .flat_map(|i| t.examples[[0, 1, 1, 0][i % 4]].clone())
            .collect();
        let mut expected: Vec<_> = input.chunks_exact(8).map(|x| walk(&t.table, x)).collect();
        let [(a, base), (b, paid)] =
            [false, true].map(|count| native(&raw, group_program(&t, n as u32, count), 8, &input));
        assert_eq!(a, expected);
        expected.push((n / 2) as u8);
        assert_eq!(b, expected);
        println!("GROUP n={n} base={base} paid={paid} delta={}", paid - base);
    }
}

fn first_gate(extend: bool) -> Vec<u8> {
    (0..=32)
        .map(|k| {
            if extend && REPRICED.contains(&k) {
                2
            } else {
                u8::from(k == 17)
            }
        })
        .collect()
}

fn decision(t: &Tagged, gate: &[u8]) -> Program {
    let mut p = group_program(t, 32, true);
    let finish = p.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "finish")
        .unwrap();
    let ins = |id, op| Instruction { id, op };
    finish.instructions.extend([
        ins(17, literal(gate)),
        ins(18, Op::ByteAt(17, 14)),
        ins(19, Op::PackByte(18)),
        ins(20, Op::Concat(16, 19)),
    ]);
    finish.terminator = Terminator::Return { value: 20 };
    p.validate().unwrap();
    p
}

fn sample(t: &Tagged, k: usize) -> Vec<u8> {
    (0..32)
        .flat_map(|i| t.examples[usize::from(i < k)].clone())
        .collect()
}

fn states(t: &Tagged, tape: &[u8]) -> Vec<u8> {
    tape.chunks_exact(8).map(|x| walk(&t.table, x)).collect()
}

#[test]
fn archive_decide() {
    let t = tagged();
    let root = decision(&t, &first_gate(true));
    let vm = isolated(root.clone(), 8);
    let raws = [8, 120].map(|f| paid_batch(Policy::Calibrate, 64, f, &orders(4), 120));
    for k in 0..=32 {
        let mut tape = sample(&t, k);
        let action = match k {
            16 | 18 | 19 => 2,
            17 => 1,
            _ => 0,
        };
        for reverse in [false, true] {
            let mut expected = states(&t, &tape);
            expected.extend([k as u8, action]);
            assert_eq!(isolated_bytes(&vm, &tape), expected);
            if !reverse && (15..=20).contains(&k) {
                let fee = [8, 120][k % 2];
                let run = |p| native(&raws[k % 2], p, fee, &tape);
                let (old, base) = run(group_program(&t, 32, false));
                let (out, cost) = run(root.clone());
                assert_eq!(old, expected[..32]);
                assert_eq!(out, expected);
                if k == 16 {
                    let (short, price) = run(decision(&t, &first_gate(false)));
                    assert_eq!(price, cost);
                    assert_eq!(short[..33], out[..33]);
                    assert_eq!(short[33], 0);
                }
                println!(
                    "DECIDE k={k} action={action} base={base} paid={cost} delta={}",
                    cost - base
                );
            }
            tape = tape.chunks_exact(8).rev().flatten().copied().collect();
        }
    }
}

fn carry_program(t: &Tagged, last: bool) -> Program {
    let p = if last {
        let gate: Vec<u8> = (0..=128)
            .map(|k| u8::from((64..=68).contains(&k)))
            .collect();
        decision(t, &gate)
    } else {
        group_program(t, 32, true)
    };
    import_counter(p, 257)
}

fn import_counter(mut p: Program, index: u32) -> Program {
    let plan = p.functions[0]
        .blocks
        .iter_mut()
        .find(|b| b.id == "plan")
        .unwrap();
    let init = plan.instructions.iter_mut().find(|i| i.id == 14).unwrap();
    init.id = 15;
    init.op = Op::ConstU32(index);
    plan.instructions.push(Instruction {
        id: 14,
        op: Op::ByteAt(2, 15),
    });
    p.validate().unwrap();
    p
}

#[test]
fn archive_carry() {
    let t = tagged();
    let roots = [false, true].map(|last| carry_program(&t, last));
    let vm = isolated(roots[1].clone(), 8);
    for k in 0..=32 {
        let mut tape = sample(&t, k);
        for previous in 0..=96 {
            tape.push(previous);
            let out = isolated_bytes(&vm, &tape);
            let total = previous + k as u8;
            assert_eq!(out[32..], [total, u8::from((64..=68).contains(&total))]);
            tape.pop();
        }
    }
    let raw = [8, 120].map(|f| paid_batch(Policy::Calibrate, 64, f, &orders(4), 120));
    for path in [[16, 15, 16, 16], [19, 16, 16, 17]] {
        let mut previous = 0;
        let mut extra = 0;
        for (i, k) in path.into_iter().enumerate() {
            let mut tape = sample(&t, k);
            let run = |p, input: &[u8]| native(&raw[i % 2], p, [8, 120][i % 2], input);
            let (states, base) = run(group_program(&t, 32, false), &tape);
            let program = if i == 0 {
                decision(&t, &first_gate(true))
            } else {
                tape.push(previous);
                roots[usize::from(i == 3)].clone()
            };
            let (out, paid) = run(program, &tape);
            assert_eq!(states, out[..32]);
            assert_eq!(out[32], previous + k as u8);
            previous = out[32];
            match i {
                0 => assert_eq!(out[33], 2),
                3 => assert_eq!(out[33], u8::from((64..=68).contains(&previous))),
                _ => assert_eq!(out.len(), 33),
            }
            if i > 0 {
                extra += paid - base;
            }
            println!(
                "CARRY step={i} sum={previous} delta={} extra={extra}",
                paid - base
            );
        }
    }
}

#[derive(Clone)]
pub(super) struct Stage {
    expiry: f64,
    reset_error: Vec<f64>,
    rule: Vec<PolicyPair>,
    actions: Vec<u8>,
    likelihood: Vec<Vec<f64>>,
}

impl Stage {
    pub(super) fn new(
        rule: Vec<PolicyPair>,
        gate: Option<(usize, usize)>,
        likelihood: Vec<Vec<f64>>,
    ) -> Self {
        let actions = (0..rule.len())
            .map(|k| u8::from(gate.is_some_and(|(l, h)| l <= k && k <= h)))
            .collect();
        Self {
            expiry: 0.,
            reset_error: vec![0.; rule.len()],
            rule,
            actions,
            likelihood,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Return {
    expired: f64,
    net: f64,
    buy: f64,
    wrong: f64,
    rounds: f64,
}

impl Return {
    fn add(&mut self, w: f64, x: Self) {
        self.net += w * x.net;
        self.expired += w * x.expired;
        self.buy += w * x.buy;
        self.wrong += w * x.wrong;
        self.rounds += w * x.rounds;
    }
}

pub(super) fn stopping(stages: &[Stage], rows: &[PolicyPair]) {
    let base = rows[50][1];
    evaluate_expiry(stages, rows);
    for (mode, fees) in [
        ("short", [114., 96., 96., 137.]),
        ("frozen", [114., 96., 96., 137.]),
        ("commit", [114., 96., 96., 137.]),
        ("free", [114., 96., 96., 137.]),
        ("priced", [114., 137., 137., 137.]),
    ] {
        solve(stages, base, mode, fees, true);
    }
    for (name, prices) in [
        ("shared", [113., 123., 129., 135.]),
        ("dedicated", [366., 376., 382., 388.]),
    ] {
        let mut first = None;
        let mut last = 0.;
        for groups in 1..=8 {
            let scale = groups as f64;
            let fees = prices.map(|x| x / scale);
            let trace = matches!(groups, 1 | 2 | 4 | 8);
            let (fresh, expired) = solve_pair(stages, base, name, fees, trace);
            let net = scale * fresh;
            if first.is_none() && net > 0. {
                assert!(expired <= -fees[0] + 1e-7);
                let threshold = fresh / (fresh - expired);
                let outcomes = [0., 0.05, 0.1, 0.25, 0.5, 1.]
                    .map(|z| scale * ((1. - z) * fresh + z * expired));
                println!("STALE18 name={name} groups={groups} threshold={threshold:.7} outcomes={outcomes:.5?}");
            }
            let single = scale * 245.659156 - prices[0];
            assert!(net + 1e-5 >= single && net.max(0.) + 1e-8 >= last);
            if net > 0. {
                first.get_or_insert(groups);
            }
            last = net.max(0.);
            if trace {
                println!("SCALE18 mode={name} groups={groups} single={single:.5} net={net:.5} chosen={last:.5}");
            }
        }
        println!("FIRST18 mode={name} groups={first:?}");
    }
    let measured = [114., 125., 131., 137.];
    let fit = |extra: f64, trace| solve(stages, base, "actual", measured.map(|x| x + extra), trace);
    for fraction in [0., 0.02, 0.05, 0.08, 0.09, 0.10, 1.] {
        let extra = 1375. * fraction;
        let locked = solve(stages, base, "locked", measured.map(|x| x + extra), false);
        let best = fit(extra, true);
        assert!(best + 1e-7 >= locked && best + 1e-6 >= 131.659156 - extra);
        println!(
            "SHARE frac={fraction} locked={locked:.6} net={best:.6} chosen={:.6}",
            best.max(0.)
        );
    }
    let (mut lo, mut hi) = (0., 1375.);
    for _ in 0..25 {
        let mid = (lo + hi) / 2.;
        if fit(mid, false) > 0. {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!(fit(lo, false) > 0. && fit(hi, false) <= 0.);
    println!("CAP18 lo={lo} hi={hi} fraction={}", lo / 1375.);
}
const LOCKED: [&[usize]; 3] = [&[15, 16, 18, 19], &[31, 32, 35], &[]];
fn solve(stages: &[Stage], base: [f64; 2], mode: &str, fees: [f64; 4], trace: bool) -> f64 {
    solve_pair(stages, base, mode, fees, trace).0
}
fn solve_pair(
    stages: &[Stage],
    base: [f64; 2],
    mode: &str,
    fees: [f64; 4],
    trace: bool,
) -> (f64, f64) {
    let draw = &stages[0].likelihood;
    let mut future: Vec<Vec<Return>> = vec![];
    for (idx, stage) in stages.iter().enumerate().rev() {
        let mut current = vec![];
        let mut keep = vec![];
        for (k, &rule) in stage.rule.iter().enumerate() {
            let action = stage.actions[k];
            let mut stop = vec![];
            let mut extend = vec![];
            let mut diff = 0.;
            for (i, prob) in draw.iter().enumerate() {
                let p = i as f64 / 100.;
                let mut end = Return {
                    net: mix(rule[action as usize], p) - mix(base, p) - fees[idx],
                    expired: mix(rule[action as usize], 0.5) - mix(base, 0.5) - fees[idx],
                    rounds: 1.,
                    ..Return::default()
                };
                assert!(end.expired <= -fees[idx] + 1e-7);
                if action == 1 {
                    end.buy = 1.;
                    if advantage(rule, p) < 0. {
                        end.wrong = 1.;
                    }
                }
                end.net = (1. - stage.expiry) * end.net + stage.expiry * end.expired;
                end.wrong =
                    (1. - stage.expiry) * end.wrong + stage.expiry * stage.reset_error[k] * end.buy;
                stop.push(end);
                if !future.is_empty() {
                    let mut next = Return {
                        net: -fees[idx],
                        expired: -fees[idx],
                        rounds: 1.,
                        ..Return::default()
                    };
                    for (j, &w) in prob.iter().enumerate() {
                        next.add(w, future[k + j][i]);
                    }
                    diff += stage.likelihood[i][k] * (next.net - end.net);
                    extend.push(next);
                }
            }
            let renew = idx < 3
                && match mode {
                    "short" => false,
                    "locked" => LOCKED[idx].contains(&k),
                    "frozen" => idx > 0 || REPRICED.contains(&k),
                    "commit" => idx > 0 || diff > 0.,
                    _ => diff > 0.,
                };
            if renew {
                keep.push(k);
            }
            current.push(if renew { extend } else { stop });
        }
        if trace && idx < 3 {
            println!("KEEP mode={mode} stage={idx} ids={keep:?}");
        }
        future = current;
    }
    let mut ends = [Return::default(); 2];
    for (i, dist) in draw.iter().enumerate() {
        let p = i as f64 / 100.;
        for (s, w) in ends.iter_mut().zip([2. * (1. - p), 2. * p]) {
            for (k, &prob) in dist.iter().enumerate() {
                s.add(w * prob / 101., future[k][i]);
            }
        }
    }
    if mode == "protected" {
        for x in ends {
            assert!(x.wrong <= 0.1 * x.buy + 1e-10);
        }
    }
    let net = (ends[0].net + ends[1].net) / 2.;
    let depth = (ends[0].rounds + ends[1].rounds) / 2.;
    if mode == "short" {
        assert!((net - 131.659156).abs() < 1e-5);
    }
    if trace {
        println!(
            "STOP18 mode={mode} net={net:.5} depth={depth:.5} ends={:.5?} harm={:.5?}",
            ends.map(|s| s.net),
            ends.map(|s| if s.buy > 0. {
                Some(s.wrong / s.buy)
            } else {
                None
            })
        );
    }
    (net, (ends[0].expired + ends[1].expired) / 2.)
}
fn stage_gate(stage: usize, extend: &[usize]) -> Vec<u8> {
    let range = [17..=17, 33..=34, 48..=51][stage].clone();
    (0..=32 * (stage + 1))
        .map(|k| {
            if extend.contains(&k) {
                2
            } else {
                u8::from(range.contains(&k))
            }
        })
        .collect()
}

fn stage_program(t: &Tagged, stage: usize, extend: &[usize]) -> Program {
    let root = decision(t, &stage_gate(stage, extend));
    if stage == 0 {
        root
    } else {
        import_counter(root, 257)
    }
}

fn test_stages(gates: [&[usize]; 3], paths: &[&[usize]]) -> [i64; 3] {
    let t = tagged();
    let programs = [0, 1, 2].map(|i| stage_program(&t, i, gates[i]));
    for (i, p) in programs.iter().enumerate() {
        let gate = stage_gate(i, gates[i]);
        let vm = isolated(p.clone(), 8);
        for k in 0..=32 {
            let mut tape = sample(&t, k);
            for old in 0..=32 * i {
                if i > 0 {
                    tape.push(old as u8);
                }
                let out = isolated_bytes(&vm, &tape);
                assert_eq!(out[32..], [(old + k) as u8, gate[old + k]]);
                if i > 0 {
                    tape.pop();
                }
            }
        }
    }
    let raw = [8, 120].map(|f| paid_batch(Policy::Calibrate, 64, f, &orders(4), 120));
    let mut cost = [None; 3];
    for path in paths {
        let mut seen = 0;
        for (i, &total) in path.iter().enumerate() {
            let mut tape = sample(&t, total - seen);
            let run = |p, input: &[u8]| native(&raw[i % 2], p, [8, 120][i % 2], input);
            let (before, base) = run(group_program(&t, 32, false), &tape);
            if i > 0 {
                tape.push(seen as u8);
            }
            let (out, paid) = run(programs[i].clone(), &tape);
            assert_eq!(out[..32], before);
            seen = out[32] as usize;
            assert_eq!(seen, total);
            assert_eq!(out[33], stage_gate(i, gates[i])[seen]);
            assert_eq!(out[33] == 2, i + 1 < path.len());
            assert_eq!(*cost[i].get_or_insert(paid - base), paid - base);
            println!(
                "STAGE18 path={path:?} i={i} total={total} action={} delta={}",
                out[33],
                paid - base
            );
        }
    }
    cost.map(Option::unwrap)
}

#[test]
fn archive_stages_native() {
    let costs = test_stages(
        LOCKED,
        &[&[15, 31, 48], &[16, 32, 52], &[18, 33], &[19, 36]],
    );
    println!("STAGED18 costs={costs:?}");
}

const RECALIBRATED: [&[usize]; 3] = [&[15, 16, 18, 19, 20], &[31, 32, 35], &[]];

fn packed_group(t: &Tagged, gate: Option<&[u8]>, emit: bool) -> Program {
    let mut p = match gate {
        Some(map) => decision(t, map),
        None => group_program(t, 32, false),
    };
    let table: Vec<_> = (0..256)
        .map(|i| {
            let s = walk(&t.table, &votes(i));
            if emit {
                s
            } else {
                u8::from(s >= t.cut)
            }
        })
        .collect();
    let ins = |id, op| Instruction { id, op };
    let blocks = &mut p.functions[0].blocks;
    let plan = blocks.iter_mut().find(|b| b.id == "plan").unwrap();
    plan.instructions
        .iter_mut()
        .find(|i| i.id == 10)
        .unwrap()
        .op = literal(&table);
    let record = blocks.iter_mut().find(|b| b.id == "record").unwrap();
    let mut ops = vec![
        ins(100, Op::ByteAt(2, 11)),
        ins(130, Op::ByteAt(10, 100)),
        ins(131, Op::Add(11, 12)),
    ];
    if emit {
        ops.extend([ins(20, Op::PackByte(130)), ins(21, Op::Concat(3, 20))]);
    } else if let Terminator::Jump { args, .. } = &mut record.terminator {
        args[1] = 3;
    }
    if gate.is_some() {
        if emit {
            ops.push(ins(22, Op::Div(130, 13)));
        }
        ops.push(ins(23, Op::Add(14, if emit { 22 } else { 130 })));
    }
    record.instructions = ops;
    p.validate().unwrap();
    p
}

fn packed_sample(t: &Tagged, k: usize) -> Vec<u8> {
    sample(t, k)
        .chunks_exact(8)
        .map(|v| v.iter().enumerate().fold(0, |n, (i, b)| n | (b << i)))
        .collect()
}

#[test]
fn archive_packed() {
    let t = tagged();
    let gate = stage_gate(0, RECALIBRATED[0]);
    let programs = [
        packed_group(&t, None, true),
        packed_group(&t, Some(&gate), true),
        packed_group(&t, Some(&first_gate(false)), false),
    ];
    let vm = programs.each_ref().map(|p| isolated(p.clone(), 8));
    let raw = [8, 120].map(|f| paid_batch(Policy::Calibrate, 64, f, &orders(4), 120));
    for bytes in (0..=32)
        .map(|k| packed_sample(&t, k))
        .chain((0..8).map(|i| (0..32).map(|j| (32 * i + j) as u8).collect()))
    {
        let mut expected: Vec<u8> = bytes
            .iter()
            .map(|b| walk(&t.table, &votes(*b as usize)))
            .collect();
        let k = expected.iter().filter(|&&s| s >= t.cut).count();
        assert_eq!(isolated_bytes(&vm[0], &bytes), expected);
        expected.extend([k as u8, gate[k]]);
        assert_eq!(isolated_bytes(&vm[1], &bytes), expected);
        assert_eq!(isolated_bytes(&vm[2], &bytes), [k as u8, u8::from(k == 17)]);
    }
    for (i, k) in [16, 17, 20].into_iter().enumerate() {
        let input = packed_sample(&t, k);
        let [base, shared, alone] = [0, 1, 2].map(|j| {
            let (out, cost) = native(&raw[i % 2], programs[j].clone(), [8, 120][i % 2], &input);
            assert_eq!(out, isolated_bytes(&vm[j], &input));
            cost
        });
        println!(
            "PACK18 k={k} base={base} shared={shared} alone={alone} extra={}",
            shared - base
        );
    }
}

#[test]
fn archive_packed_chain() {
    let t = tagged();
    let raw = [8, 120].map(|fee| paid_batch(Policy::Calibrate, 64, fee, &orders(4), 120));
    let mut prices = [None; 4];
    for path in [&[20usize, 35, 51, 68][..], &[15, 34], &[17]] {
        let mut previous = [0u8; 2];
        for (i, &total) in path.iter().enumerate() {
            let fee = [8, 120][i % 2];
            let tape = packed_sample(&t, total - previous[0] as usize);
            let (old, base) = native(&raw[i % 2], packed_group(&t, None, true), fee, &tape);
            let gate = if i == 3 {
                (0..=128)
                    .map(|k| u8::from((64..=68).contains(&k)))
                    .collect()
            } else {
                stage_gate(i, RECALIBRATED[i])
            };
            let [shared, alone] = [0, 1].map(|j| {
                let mut input = tape.clone();
                let mut root = packed_group(&t, Some(&gate), j == 0);
                if i > 0 {
                    input.push(previous[j]);
                    root = import_counter(root, 33);
                }
                let (out, cost) = native(&raw[i % 2], root, fee, &input);
                if j == 0 {
                    assert_eq!(&out[..32], old);
                }
                let tail = &out[out.len() - 2..];
                assert_eq!(tail, [total as u8, gate[total]]);
                if i < 3 {
                    assert_eq!(tail[1] == 2, i + 1 < path.len().min(3));
                }
                previous[j] = tail[0];
                cost
            });
            let quote = [base, shared - base, alone];
            assert_eq!(*prices[i].get_or_insert(quote), quote);
            println!(
                "CHAIN stage={i} total={total} action={} prices={quote:?}",
                gate[total]
            );
        }
    }
    println!("CHAIN18 prices={:?}", prices.map(Option::unwrap));
}

fn adjusted(stage: &Stage, rows: &[PolicyPair], z: f64) -> Stage {
    let mut model = stage.likelihood.clone();
    let mut choices = vec![];
    let mut rules = vec![];
    let mut errors = vec![];
    for k in 0..stage.rule.len() {
        let mass = stage.likelihood.iter().map(|x| x[k]).sum::<f64>() / 101.;
        let mut mean = 0.;
        for (i, row) in model.iter_mut().enumerate() {
            row[k] = (1. - z) * row[k] + z * mass;
            mean += row[k] * i as f64 / 100.;
        }
        let post = mean / (101. * mass);
        let policy = select_policy(rows, post);
        let gain = advantage(policy, post);
        let mut loss = 0.;
        let mut bad = 0.;
        for (i, row) in model.iter().enumerate() {
            if advantage(policy, i as f64 / 100.) < 0. {
                loss += row[k];
                bad += 1.;
            }
        }
        rules.push(policy);
        errors.push(bad / 101.);
        if gain > 0. {
            choices.push(Candidate {
                k,
                probability: mass,
                harm: loss / (101. * mass),
                gain,
                policy,
            });
        }
    }
    let gate = interval_gate(&model, &choices, f64::INFINITY);
    let mut updated = Stage::new(rules, gate, stage.likelihood.clone());
    updated.expiry = z;
    updated.reset_error = errors;
    updated
}

fn evaluate_expiry(stages: &[Stage], rows: &[PolicyPair]) {
    for z in [0., 0.05, 0.10, 0.15, 0.20, 0.25, 0.30, 0.50, 1.] {
        let changed: Vec<_> = stages
            .iter()
            .map(|stage| adjusted(stage, rows, z))
            .collect();
        let mut protected = changed.clone();
        for stage in &mut protected {
            for k in 0..stage.rule.len() {
                alternative_purchase(stage, rows, k, false);
            }
        }
        for (name, scale, prices) in [
            ("shared", 1., [113., 123., 129., 135.]),
            ("dedicated", 2., [366., 376., 382., 388.]),
        ] {
            let fees = prices.map(|x| x / scale);
            let (good, bad) = solve_pair(stages, rows[50][1], name, fees, false);
            let frozen = scale * ((1. - z) * good + z * bad);
            let net = scale * solve(&changed, rows[50][1], "updated", fees, true);
            let (expected, reset) = solve_pair(&protected, rows[50][1], "protected", fees, true);
            let safe = scale * expected;
            if z == 0.15 && name == "dedicated" {
                learn_entry(&stages[0].likelihood, safe, scale * reset);
            }
            println!(
                "SAFE18 z={z} name={name} delta={:.5} net={safe:.5} chosen={:.5}",
                safe - net,
                safe.max(0.)
            );
            if z == 0.05 {
                let mut repaired = changed.clone();
                alternative_purchase(&mut repaired[0], rows, 17, true);
                let adjusted_pay = scale * solve(&repaired, rows[50][1], "repair", fees, true);
                assert!(adjusted_pay + 1e-8 >= net);
                println!("LOCAL18 name={name} new={adjusted_pay:.6} previous={net:.6}");
                for (mode, revalue, regate) in [
                    ("old", false, false),
                    ("price", true, false),
                    ("both", true, true),
                    ("gate", false, true),
                ] {
                    let mut hybrid = if revalue {
                        changed.clone()
                    } else {
                        stages.to_vec()
                    };
                    for (j, item) in hybrid.iter_mut().enumerate() {
                        item.expiry = z;
                        item.actions = if regate {
                            changed[j].actions.clone()
                        } else {
                            stages[j].actions.clone()
                        };
                        for (k, policy) in item.rule.iter().enumerate() {
                            item.reset_error[k] = (0..=100)
                                .filter(|i| advantage(*policy, *i as f64 / 100.) < 0.)
                                .count() as f64
                                / 101.;
                        }
                    }
                    let pay = scale * solve(&hybrid, rows[50][1], mode, fees, true);
                    if mode == "old" {
                        assert!(pay + 1e-8 >= frozen);
                    }
                    if mode == "both" {
                        assert!((pay - net).abs() < 1e-8);
                    }
                    let allowed: Vec<_> = hybrid[0]
                        .actions
                        .iter()
                        .enumerate()
                        .filter_map(|(k, &a)| (a == 1).then_some(k))
                        .collect();
                    println!("ABLATE name={name} mode={mode} pay={pay:.6} first={allowed:?}");
                }
            }
            if z == 0. {
                assert!((net - frozen).abs() < 1e-7);
            }
            if z == 1. {
                assert!(net < 0.);
            }
            println!(
                "ADJUST18 z={z} mode={name} frozen={frozen:.5} net={net:.5} chosen={:.5}",
                net.max(0.)
            );
        }
    }
}

fn alternative_purchase(stage: &mut Stage, rows: &[PolicyPair], k: usize, trace: bool) {
    stage.actions[k] = 0;
    let skip = stage.rule[k][0];
    let z = stage.expiry;
    let mut best = 0.;
    let mut candidate = None;
    for (id, row) in rows.iter().enumerate() {
        let rule = [skip, row[1]];
        let bad = (0..=100)
            .filter(|&i| advantage(rule, i as f64 / 100.) < 0.)
            .count() as f64
            / 101.;
        let mut harm = [0.; 2];
        let mut mass = [0.; 2];
        let mut gain = 0.;
        for (i, archive) in stage.likelihood.iter().enumerate() {
            let p = i as f64 / 100.;
            let d = advantage(rule, p);
            gain += archive[k] * ((1. - z) * d + z * advantage(rule, 0.5)) / 101.;
            let error = (1. - z) * f64::from(u8::from(d < 0.)) + z * bad;
            for (j, w) in [2. * (1. - p), 2. * p].into_iter().enumerate() {
                mass[j] += w * archive[k];
                harm[j] += w * archive[k] * error;
            }
        }
        let rates = [0, 1].map(|j| harm[j] / mass[j]);
        if gain > best && rates.iter().all(|&x| x <= 0.1) {
            candidate = Some((id, rates, bad));
            best = gain;
        }
    }
    if let Some((id, _, bad)) = candidate {
        stage.actions[k] = 1;
        stage.rule[k][1] = rows[id][1];
        stage.reset_error[k] = bad;
    }
    assert_eq!(stage.rule[k][0], skip);
    if trace {
        println!("REPAIR18 candidate={candidate:.6?} average={best:.6}");
    }
}

// History is observed before the next market. Neither p nor resets are exposed.
fn learn_entry(draw: &[Vec<f64>], prior: f64, reset: f64) {
    let mut marginal = vec![0.; 33];
    for row in draw {
        for (m, x) in marginal.iter_mut().zip(row) {
            *m += x / draw.len() as f64;
        }
    }
    let gap = |a: &[f64], threshold: usize| {
        let mut prob = 0.;
        for (i, x) in a.iter().enumerate() {
            for (j, y) in a.iter().enumerate() {
                if i.abs_diff(j) >= threshold {
                    prob += x * y;
                }
            }
        }
        prob
    };
    // Keep the continuation policy fixed when unmixing its two returns.
    let fresh = (prior - 0.15 * reset) / 0.85;
    let payoff = [fresh, 0.7 * fresh + 0.3 * reset];
    let ceiling = payoff.map(|x| x.max(0.) / 2.).iter().sum::<f64>();
    for threshold in 1..=32 {
        let stable = draw.iter().map(|a| gap(a, threshold)).sum::<f64>() / draw.len() as f64;
        let signal = [stable, 0.7 * stable + 0.3 * gap(&marginal, threshold)];
        assert!(signal.iter().all(|p| (0.0..=1.0).contains(p)));
        if threshold == 8 {
            println!("SIGNAL18 gap={signal:.6?} pay={payoff:.5?} ceiling={ceiling:.5}");
        }
        let fixed = fixed_history(signal, payoff, prior, ceiling, threshold == 8);
        paid_history(signal, payoff, &fixed, threshold);
        if threshold == 8 {
            history::reuse(signal, payoff, &fixed);
        }
    }
}

fn fixed_history(
    signal: [f64; 2],
    payoff: [f64; 2],
    prior: f64,
    ceiling: f64,
    trace: bool,
) -> Vec<f64> {
    let mut fixed = Vec::new();
    let mut dist = vec![[1., 1.]];
    let mut last = prior.max(0.);
    for n in 0usize..=128 {
        {
            let mut enter = [0.; 2];
            let mut total = [0.; 2];
            for mass in &dist {
                let accept = mass[0] * payoff[0] + mass[1] * payoff[1] > 0.;
                for j in 0..2 {
                    total[j] += mass[j];
                    if accept {
                        enter[j] += mass[j];
                    }
                }
            }
            let net = (enter[0] * payoff[0] + enter[1] * payoff[1]) / 2.;
            assert!(total.iter().all(|x| (x - 1.).abs() < 1e-9));
            assert!(net + 1e-8 >= last && net <= ceiling + 1e-8);
            if n == 0 {
                assert!((net - last).abs() < 1e-8);
            }
            last = net;
            fixed.push(net);
            if trace && (n == 0 || n.is_power_of_two()) {
                println!("ENTRY18 n={n} enter={enter:.5?} net={net:.5}");
            }
        }
        let mut next = vec![[0.; 2]; n + 2];
        for (k, mass) in dist.iter().enumerate() {
            for j in 0..2 {
                next[k][j] += mass[j] * (1. - signal[j]);
                next[k + 1][j] += mass[j] * signal[j];
            }
        }
        dist = next;
    }
    fixed
}

fn priced(
    signal: [f64; 2],
    payoff: [f64; 2],
    fixed: &[f64],
    fee: f64,
) -> ((f64, usize), (f64, f64)) {
    let value = |w: [f64; 2]| (w[0] * payoff[0] + w[1] * payoff[1]).max(0.);
    let mut best = (fixed[0], 0);
    let mut future: Vec<(f64, f64)> = vec![];
    for n in (0..=128).rev() {
        let net = fixed[n] - fee * n as f64;
        if net >= best.0 {
            best = (net, n);
        }
        let mut current = vec![];
        for k in 0..=n {
            // Joint weights for one ordered history, not all permutations.
            let w = signal.map(|s| 0.5 * s.powi(k as i32) * (1. - s).powi((n - k) as i32));
            let mass = w[0] + w[1];
            let stop = value(w);
            let mut choice = (stop, 0.);
            if !future.is_empty() {
                let read = future[k].0 + future[k + 1].0 - fee * mass;
                if read > stop {
                    choice = (read, mass + future[k].1 + future[k + 1].1);
                }
            }
            current.push(choice);
        }
        future = current;
    }
    (best, future[0])
}
fn paid_history(signal: [f64; 2], payoff: [f64; 2], fixed: &[f64], threshold: usize) {
    let free = fixed[128];
    let mut previous = (free, 128.);
    for fee in [0., 0.1, 0.2, 0.25, 0.5, 1., 113.] {
        let (best, (net, reads)) = priced(signal, payoff, fixed, fee);
        assert!(net + 1e-8 >= best.0 && net <= previous.0 + 1e-8);
        assert!(reads <= previous.1 + 1e-8);
        if fee == 0. {
            assert!((net - free).abs() < 1e-8);
        }
        previous = (net, reads);
        println!(
            "PAID18 fee={fee} fixed={best:.5?} net={net:.5} reads={reads:.4} threshold={threshold}"
        );
    }
}

#[path = "b39_history.rs"]
mod history;
