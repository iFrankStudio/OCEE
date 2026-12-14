//! B39f.26: charge changes counted inside the VM.
use super::*;

// Register 9 accumulates the row offset plus flips. Register 10
// remembers the preceding flag only within the current batch.
fn flag_stream(table: &[u8], start: u8) -> Program {
    let mut root = controller25(table, start);
    let blocks = &mut root.functions[0].blocks;
    let read = blocks.iter().find(|b| b.id == "read").unwrap().clone();
    let check = blocks.iter().find(|b| b.id == "check").unwrap().clone();
    blocks.retain(|b| b.id != "read" && b.id != "check");
    let ins = |id, op| Instruction { id, op };
    for i in 0..8 {
        let mut request = read.clone();
        if i > 0 {
            request.id = format!("r{i}");
        }
        let mut step = check.clone();
        step.id = format!("c{i}");
        let Terminator::Yield { next, .. } = &mut request.terminator else {
            unreachable!()
        };
        *next = step.id.clone();
        let mut ops = vec![ins(12, Op::ByteAt(11, 2))];
        let offset = if i == 0 {
            9
        } else {
            ops.push(ins(17, Op::Xor(10, 12)));
            ops.push(ins(13, Op::Add(9, 17)));
            13
        };
        if i < 7 {
            step.terminator = Terminator::Jump {
                target: format!("r{}", i + 1),
                args: vec![1, 2, 3, 4, 5, 6, 7, 8, offset, 12],
            };
        } else {
            ops.extend_from_slice(&check.instructions[2..]);
        }
        step.instructions = ops;
        blocks.extend([request, step]);
    }
    root.validate().unwrap();
    root
}

fn flag_trace(patterns: &[u8]) -> Vec<(u8, u8, Option<u8>)> {
    patterns
        .iter()
        .flat_map(|&x| (0..8).map(move |i| ((x >> i) & 1, 0, Some(0))))
        .collect()
}

fn flips(x: u8) -> u8 {
    ((x ^ (x >> 1)) & 127).count_ones() as u8
}

#[test]
fn cohort_policy_flags26() {
    verify_flags26(flag_stream, flag_trace, 24);
}

type Trace26 = fn(&[u8]) -> Vec<(u8, u8, Option<u8>)>;
type Build26 = fn(&[u8], u8) -> Program;
fn verify_flags26(build: Build26, encode: Trace26, writes: u64) {
    let lookup: Vec<_> = (248..=255).collect();
    let root = build(&lookup, 0);
    let mut bill = None;
    for pattern in 0..=255 {
        let trace = encode(&[pattern]);
        let count = flag_trace(&[pattern])
            .windows(2)
            .filter(|v| v[0].0 != v[1].0)
            .count() as u8;
        assert_eq!(count, flips(pattern));
        let price = run_delayed(root.clone(), false, &trace, 248 + count);
        assert_eq!(*bill.get_or_insert(price), price);
    }
    let mut table = lookup;
    table[0] = 0;
    let root = build(&table, 0);
    let mut bills = vec![];
    for patterns in [&[170][..], &[255, 170], &[255, 0, 170]] {
        let (install, run) = run_delayed(root.clone(), false, &encode(patterns), 255);
        bills.push(run + writes * patterns.len() as u64);
        assert_eq!(install, bill.unwrap().0);
    }
    assert_eq!(bills[2] - bills[1], bills[1] - bills[0]);
    println!(
        "FLAGS26 writes={writes} single={bill:?} with_writes={bills:?} marginal={}",
        bills[1] - bills[0]
    );
}

fn packed_flags(table: &[u8], start: u8) -> Program {
    let mut root = controller25(table, start);
    let counts: Vec<_> = (0..=255).map(flips).collect();
    for block in &mut root.functions[0].blocks {
        match block.id.as_str() {
            "entry" => block.instructions[3].op = literal(&counts),
            "head" | "read" | "check" => {
                block.params[3].ty = Type::Bytes;
                if block.id == "check" {
                    block.instructions[1].op = Op::Add(9, 17);
                    block.instructions.insert(
                        1,
                        Instruction {
                            id: 17,
                            op: Op::ByteAt(4, 12),
                        },
                    );
                }
            }
            "end" | "off" => (),
            _ => unreachable!(),
        }
    }
    root.validate().unwrap();
    root
}

fn packed_trace(patterns: &[u8]) -> Vec<(u8, u8, Option<u8>)> {
    patterns.iter().map(|&x| (x, 0, Some(0))).collect()
}

#[test]
fn cohort_policy_packed26() {
    verify_flags26(packed_flags, packed_trace, 3);
}

// Register 3 is the zero-based position; 4 is the final position.
// The original controller's head counts reads here, not batches.
fn loop_flags(table: &[u8], start: u8) -> Program {
    loop_width::<8>(table, start)
}

fn loop_width<const K: usize>(table: &[u8], start: u8) -> Program {
    assert!((2..=8).contains(&K));
    let mut root = controller25(table, start);
    let blocks = &mut root.functions[0].blocks;
    let mut route = blocks.iter().find(|b| b.id == "check").unwrap().clone();
    let ins = |id, op| Instruction { id, op };
    for block in blocks.iter_mut() {
        match (&*block.id, &mut block.terminator) {
            ("entry", Terminator::Jump { args, .. }) => {
                args[2] = 1;
                block.instructions[3].op = Op::ConstU32((K - 1) as u32);
            }
            ("head", Terminator::RepeatBounded { limit, .. }) => *limit = (3 * K) as u32,
            ("check", term) => {
                block.instructions = vec![ins(12, Op::ByteAt(11, 2)), ins(13, Op::EqU32(3, 1))];
                *term = Terminator::Branch {
                    condition: 13,
                    if_true: "head".into(),
                    true_args: vec![1, 2, 2, 4, 5, 6, 7, 8, 9, 12],
                    if_false: "count".into(),
                    false_args: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12],
                };
            }
            ("read" | "off" | "end", _) => (),
            _ => unreachable!(),
        }
    }
    route.id = "route".into();
    route.params.pop();
    let mut params = route.params.clone();
    params.push(Param {
        id: 11,
        ty: Type::U32,
    });
    blocks.push(Block {
        id: "count".into(),
        params,
        instructions: vec![
            ins(12, Op::Xor(10, 11)),
            ins(13, Op::Add(9, 12)),
            ins(14, Op::Add(3, 2)),
            ins(15, Op::EqU32(3, 4)),
        ],
        terminator: Terminator::Branch {
            condition: 15,
            if_true: "route".into(),
            true_args: vec![1, 2, 1, 4, 5, 6, 7, 8, 13, 11],
            if_false: "head".into(),
            false_args: vec![1, 2, 14, 4, 5, 6, 7, 8, 13, 11],
        },
    });
    route.instructions.drain(0..2);
    route.instructions[0].op = Op::ByteAt(8, 9);
    blocks.push(route);
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_loop26() {
    verify_flags26(loop_flags, flag_trace, 24);
}

struct Reader26 {
    name: &'static str,
    build: Build26,
    encode: Trace26,
    marginal: u64,
    upstream: u64,
}

impl Reader26 {
    fn evaluate(&self, budget: &Budget25, n: usize) -> f64 {
        let prior = [0.25; 4];
        let plan = budget.plan(prior, 3);
        if plan.batches == 0. {
            println!("NET26 n={n} mode={} skip", self.name);
            return 0.;
        }
        let mut leaves = vec![];
        let mut table = vec![];
        let start = budget.compile(prior, &mut vec![], &mut table, &mut leaves);
        let root = (self.build)(&table, start);
        let mut selected = [[false; 3]; 4];
        let mut fixed = None;
        let mut setup = None;
        let (mut mass, mut gross, mut batches) = (0., 0., 0.);
        for leaf in &leaves {
            let mut offset = start;
            let mut patterns = vec![];
            for &count in &leaf.counts {
                assert!(offset < 248);
                offset = table[(offset + count) as usize];
                // Alternate for count edges, then hold zero.
                let x = 0x55u8 >> (7 - count);
                assert_eq!(flips(x), count);
                patterns.push(if patterns.len() % 2 == 0 { x } else { !x });
            }
            assert_eq!(offset, 248 + leaf.action);
            let depth = patterns.len();
            let cell = &mut selected[depth][leaf.action as usize];
            if !*cell {
                *cell = true;
                let trace = (self.encode)(&patterns);
                let (install, run) = run_delayed(root.clone(), false, &trace, offset);
                let overhead = run + 3 * trace.len() as u64 - self.marginal * depth as u64;
                assert_eq!(*fixed.get_or_insert(overhead), overhead);
                assert_eq!(*setup.get_or_insert(install), install);
            }
            let p = leaf.weights.iter().sum::<f64>();
            mass += p;
            batches += p * depth as f64;
            for j in 0..4 {
                gross += leaf.weights[j] * budget.returns[j][leaf.action as usize];
            }
        }
        assert!((mass - 1.).abs() < 1e-8 && (batches - plan.batches).abs() < 1e-8);
        let before = gross - batches * (self.marginal + self.upstream) as f64;
        assert!((before - plan.net).abs() < 1e-7);
        let fixed = fixed.unwrap();
        let setup = setup.unwrap();
        let net = before - (fixed + setup) as f64;
        let native = selected.iter().flatten().filter(|&&v| v).count();
        println!("NET26 n={n} mode={} paths={} native={native} batches={batches:.6} gross={gross:.6} before={before:.6} setup={setup} fixed={fixed} net={net:.6}",self.name,leaves.len());
        net
    }
}

fn budget26(n: usize, cost: f64) -> Budget25 {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let drift = [0., 0.001, 0.01, 0.05];
    let read = price25().1;
    Budget25 {
        cost,
        likelihood: drift.map(|d| changes25(&study, entry, d, 8)),
        returns: drift.map(|d| {
            let mut total = [0.; 3];
            for s in 0..=8 {
                let gains = available25(&study, entry, d, read, s);
                let weight = if s == 8 {
                    n.saturating_sub(8)
                } else {
                    usize::from(s < n)
                };
                for j in 0..3 {
                    total[j] += gains[j] * weight as f64;
                }
            }
            total
        }),
    }
}

#[test]
fn cohort_policy_reprice26() {
    let readers = [
        Reader26 {
            name: "stream",
            build: flag_stream,
            encode: flag_trace,
            marginal: 82,
            upstream: 0,
        },
        Reader26 {
            name: "loop",
            build: loop_flags,
            encode: flag_trace,
            marginal: 119,
            upstream: 0,
        },
        Reader26 {
            name: "packed",
            build: packed_flags,
            encode: packed_trace,
            marginal: 14,
            upstream: 0,
        },
        Reader26 {
            name: "copy",
            build: packed_flags,
            encode: packed_trace,
            marginal: 14,
            upstream: 40,
        },
    ];
    for n in [256, 384, 512, 1024] {
        let mut best = (0., "skip");
        for reader in &readers {
            let budget = budget26(n, (reader.marginal + reader.upstream) as f64);
            let net = reader.evaluate(&budget, n);
            if net > best.0 {
                best = (net, reader.name);
            }
        }
        println!("BEST26 n={n} best={best:.6?}");
    }
}

fn short_trace<const K: usize>(patterns: &[u8]) -> Vec<(u8, u8, Option<u8>)> {
    flag_trace(patterns)
        .into_iter()
        .enumerate()
        .filter_map(|(i, t)| (i % 8 < K).then_some(t))
        .collect()
}

fn short26<const K: usize>() -> [f64; 3] {
    let mut lookup = vec![249; K];
    lookup[0] = 0;
    let root = loop_width::<K>(&lookup, 0);
    let bills = [1, 2, 3].map(|depth| {
        let mut raw = vec![0; depth];
        raw[depth - 1] = 1;
        let trace = short_trace::<K>(&raw);
        let (_, run) = run_delayed(root.clone(), false, &trace, 249);
        run + 3 * trace.len() as u64
    });
    let marginal = bills[1] - bills[0];
    assert_eq!(bills[2] - bills[1], marginal);
    let reader = Reader26 {
        name: "short",
        build: loop_width::<K>,
        encode: short_trace::<K>,
        marginal,
        upstream: 0,
    };
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let scores = [384, 512, 1024].map(|n| {
        let mut budget = budget26(n, marginal as f64);
        budget.likelihood = [0., 0.001, 0.01, 0.05].map(|d| changes25(&study, entry, d, K));
        reader.evaluate(&budget, n)
    });
    println!("SHORT26 k={K} marginal={marginal} scores={scores:.6?}");
    scores
}

#[test]
fn cohort_policy_short26() {
    let scores = [
        short26::<2>(),
        short26::<3>(),
        short26::<4>(),
        short26::<5>(),
        short26::<6>(),
        short26::<7>(),
        short26::<8>(),
    ];
    for (v, reference) in scores[6].iter().zip([-148.848761, -57.954734, 354.189640]) {
        assert!((v - reference).abs() < 1e-5);
    }
}

struct Flex26 {
    value: f64,
    action: u8,
    children: Vec<Flex26>,
}

fn alternatives26(n: usize) -> Vec<Budget25> {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let returns = budget26(n, 0.).returns;
    (2..=8)
        .map(|k| Budget25 {
            likelihood: [0., 0.001, 0.01, 0.05].map(|d| changes25(&study, entry, d, k)),
            cost: (15 * k - 1) as f64,
            returns,
        })
        .collect()
}

fn flexible26(options: &[Budget25], w: [f64; 4], left: usize, switch: f64) -> Flex26 {
    let stop = options[0].plan(w, 0);
    let mut best = Flex26 {
        value: stop.net,
        action: stop.action,
        children: vec![],
    };
    if left == 0 {
        return best;
    }
    for option in options {
        let mut value = -w.iter().sum::<f64>() * (option.cost + if left < 3 { switch } else { 0. });
        let mut children = vec![];
        for c in 0..option.likelihood[0].len() {
            let child = flexible26(
                options,
                [0, 1, 2, 3].map(|j| w[j] * option.likelihood[j][c]),
                left - 1,
                switch,
            );
            value += child.value;
            children.push(child);
        }
        if value > best.value {
            best = Flex26 {
                value,
                action: 0,
                children,
            };
        }
    }
    best
}

struct Audit26 {
    mass: f64,
    net: f64,
    sizes: [f64; 9],
}

impl Audit26 {
    fn visit(&mut self, node: &Flex26, options: &[Budget25], w: [f64; 4], spent: f64, switch: f64) {
        let k = node.children.len();
        if k == 0 {
            for j in 0..4 {
                self.mass += w[j];
                self.net += w[j] * (options[0].returns[j][node.action as usize] - spent);
            }
        } else {
            self.sizes[k] += w.iter().sum::<f64>();
            let cost = spent + options[k - 2].cost + if spent > 0. { switch } else { 0. };
            for (c, child) in node.children.iter().enumerate() {
                let p = [0, 1, 2, 3].map(|j| w[j] * options[k - 2].likelihood[j][c]);
                self.visit(child, options, p, cost, switch);
            }
        }
    }
}

#[test]
fn cohort_policy_flexible26() {
    let prior = [0.25; 4];
    for n in [384, 512, 640, 1024] {
        let options = alternatives26(n);
        let mut fixed = (0., 0);
        for (i, opt) in options.iter().enumerate() {
            let value = opt.plan(prior, 3).net;
            if value > fixed.0 {
                fixed = (value, i + 2);
            }
        }
        let tree = flexible26(&options, prior, 3, 0.);
        let mut check = Audit26 {
            mass: 0.,
            net: 0.,
            sizes: [0.; 9],
        };
        check.visit(&tree, &options, prior, 0., 0.);
        assert!((check.mass - 1.).abs() < 1e-9 && (check.net - tree.value).abs() < 1e-7);
        assert!(tree.value + 1e-8 >= fixed.0);
        println!(
            "FLEX26 n={n} first={} fixed={fixed:.5?} extra={:.6} sizes={:.5?}",
            tree.children.len(),
            tree.value - fixed.0,
            &check.sizes[2..]
        );
    }
}

impl Flex26 {
    // Internal pointers address the length prefix. Terminal bytes
    // never enter the resize block.
    fn encode(&self, table: &mut Vec<u8>, offsets: &mut Vec<u8>) -> u8 {
        if self.children.is_empty() {
            return 248 + self.action;
        }
        let mut row = vec![(self.children.len() - 1) as u8];
        for child in &self.children {
            row.push(child.encode(table, offsets));
        }
        for &offset in offsets.iter() {
            if table[offset as usize..].starts_with(&row) {
                return offset;
            }
        }
        assert!(table.len() < 248 && table.len() + row.len() <= 256);
        let offset = table.len() as u8;
        offsets.push(offset);
        table.extend(row);
        offset
    }
}

fn resize26(table: &[u8], start: u8) -> Program {
    let mut root = loop_flags(table, start + 1);
    let blocks = &mut root.functions[0].blocks;
    let mut size = blocks.iter().find(|b| b.id == "route").unwrap().clone();
    size.id = "size".into();
    size.instructions = vec![
        Instruction {
            id: 12,
            op: Op::ByteAt(8, 9),
        },
        Instruction {
            id: 13,
            op: Op::Add(9, 2),
        },
    ];
    size.terminator = Terminator::Jump {
        target: "head".into(),
        args: vec![1, 2, 3, 12, 5, 6, 7, 8, 13, 10],
    };
    for b in blocks.iter_mut() {
        if b.id == "entry" {
            b.instructions[3].op = Op::ConstU32(table[start as usize] as u32);
        }
        if b.id == "route" {
            let Terminator::Branch { if_true, .. } = &mut b.terminator else {
                unreachable!()
            };
            *if_true = "size".into();
        }
    }
    blocks.push(size);
    root.validate().unwrap();
    root
}

#[derive(Default)]
struct Paths26 {
    seen: [[bool; 9]; 4],
    leaves: usize,
    fixed: Option<u64>,
}

impl Paths26 {
    fn replay(
        &mut self,
        tree: &Flex26,
        root: &Program,
        table: &[u8],
        offset: u8,
        path: &mut Vec<(usize, u8)>,
    ) {
        if tree.children.is_empty() {
            self.leaves += 1;
            assert_eq!(offset, 248 + tree.action);
            let depth = path.len();
            let last = path.last().unwrap().0;
            if self.seen[depth][last] {
                return;
            }
            self.seen[depth][last] = true;
            let mut trace = vec![];
            for &(k, c) in path.iter() {
                let x = 0x55u8 >> (7 - c);
                trace.extend_from_slice(&flag_trace(&[x])[..k]);
            }
            let (setup, run) = run_delayed(root.clone(), false, &trace, offset);
            let fee = 15 * trace.len() as u64 - depth as u64 + 3 * (depth as u64 - 1);
            let fixed = setup + run + 3 * trace.len() as u64 - fee;
            assert_eq!(*self.fixed.get_or_insert(fixed), fixed);
            return;
        }
        let k = tree.children.len();
        assert_eq!(table[offset as usize] as usize + 1, k);
        for (c, child) in tree.children.iter().enumerate() {
            path.push((k, c as u8));
            self.replay(child, root, table, table[offset as usize + 1 + c], path);
            path.pop();
        }
    }
}

#[test]
fn cohort_policy_route26() {
    let baseline = Reader26 {
        name: "eight",
        build: loop_flags,
        encode: flag_trace,
        marginal: 119,
        upstream: 0,
    };
    for n in [384, 512, 640, 1024] {
        let options = alternatives26(n);
        let tree = flexible26(&options, [0.25; 4], 3, 3.);
        let mut audit = Audit26 {
            mass: 0.,
            net: 0.,
            sizes: [0.; 9],
        };
        audit.visit(&tree, &options, [0.25; 4], 0., 3.);
        assert!((audit.net - tree.value).abs() < 1e-7);
        let mut table = vec![];
        let start = tree.encode(&mut table, &mut vec![]);
        let root = resize26(&table, start);
        let mut paths = Paths26::default();
        paths.replay(&tree, &root, &table, start, &mut vec![]);
        let eight = baseline.evaluate(&options[6], n);
        let fixed = paths.fixed.unwrap();
        let adaptive = tree.value - fixed as f64;
        let samples = paths.seen.iter().flatten().filter(|&&x| x).count();
        println!("ROUTE26 n={n} paths={} native={samples} bytes={} fixed={fixed} adaptive={adaptive:.6} eight={eight:.6} delta={:.6}",paths.leaves,table.len(),adaptive-eight);
    }
}

// Latch a mismatch on the existing failed-read branch. The extra
// register starts at zero and never resets until the program returns.
fn observed26(retry: bool) -> Program {
    let mut root = delay_screen(retry);
    let flag = || Param {
        id: 18,
        ty: Type::U32,
    };
    for b in &mut root.functions[0].blocks {
        match (&*b.id, &mut b.terminator) {
            ("entry", Terminator::Jump { args, .. }) => args.push(1),
            (
                "head",
                Terminator::RepeatBounded {
                    body_args,
                    done_args,
                    ..
                },
            ) => {
                b.params.push(flag());
                body_args.push(18);
                done_args.push(18);
            }
            ("read", Terminator::Yield { next_args, .. }) => {
                b.params.push(flag());
                next_args.push(18);
            }
            (
                "check",
                Terminator::Branch {
                    true_args,
                    false_args,
                    ..
                },
            ) => {
                b.params.insert(10, flag());
                true_args.push(18);
                false_args.push(2);
            }
            (
                "first" | "last",
                Terminator::Branch {
                    true_args,
                    false_args,
                    ..
                },
            ) => {
                b.params.push(flag());
                true_args.push(18);
                false_args.push(18);
            }
            ("off" | "end", Terminator::Return { value }) => {
                b.params.push(flag());
                b.instructions.push(Instruction {
                    id: 19,
                    op: Op::PackByte(18),
                });
                b.instructions.push(Instruction {
                    id: 20,
                    op: Op::Concat(19, *value),
                });
                *value = 20;
            }
            _ => unreachable!(),
        }
    }
    root.validate().unwrap();
    root
}

#[test]
fn cohort_policy_source26() {
    let mut trace = vec![];
    let mut fee = None;
    for (i, old) in [0, 1, 2, 0, 59, 0, 0, 1].into_iter().enumerate() {
        let (first, last, len, action) = match i {
            2 | 3 => (1, 10, 8, KEEP),
            4 | 5 => (10, 1, 60 - old, KEEP),
            _ => (1, 1, 4, SWITCH_RULE),
        };
        let mut window = vec![(first, last, Some(0))];
        window.extend(vec![(first, last, None); old]);
        window.extend((1..len).map(|s| (first, last, Some(s as u8))));
        let (setup, run) = run_delayed(delay_screen(true), true, &window, action);
        let (install, paid, out) = read_publications(observed26(true), true, &window);
        assert_eq!(out, [u8::from(old > 0), action]);
        let delta = (install - setup, paid - run);
        assert_eq!(*fee.get_or_insert(delta), delta);
        trace.push((out[0], out[1], Some(0)));
    }
    let table: Vec<_> = (248..=255).collect();
    // 01101001 has five adjacent changes.
    let bill = run_delayed(loop_flags(&table, 0), false, &trace, 253);
    println!("SOURCE26 fee={fee:?} downstream={bill:?}");
}

fn report_cost26(retry: bool) -> (f64, f64) {
    let mut result = None;
    for stale in [false, true] {
        let mut trace = vec![(1, 1, Some(0))];
        if stale {
            trace.push((1, 1, None));
        }
        let stopped = stale && !retry;
        if !stopped {
            trace.extend((1..4).map(|i| (1, 1, Some(i))));
        }
        let action = if stopped { KEEP } else { SWITCH_RULE };
        let (setup, run) = run_delayed(delay_screen(retry), true, &trace, action);
        let (install, paid, out) = read_publications(observed26(retry), true, &trace);
        assert_eq!(out, [stale as u8, action]);
        let price = ((install - setup) as f64, (paid - run) as f64);
        assert_eq!(*result.get_or_insert(price), price);
    }
    result.unwrap()
}

// Fraction of opportunities that use stop-on-stale. Only the latest
// gap is queried. The first three records cannot yet trigger a switch.
fn stops26(study: &DelayStudy, entry: f64, drift: f64, prior: usize) -> [f64; 3] {
    let mut stop = [0.; 3];
    for (s, w) in streak_mass25(study, entry, drift, prior.min(8))
        .into_iter()
        .enumerate()
    {
        let p = w[0] + w[1];
        if s >= 3 {
            stop[1] += p;
        }
        if s >= 4 {
            let gap = match s {
                4 => 43,
                5 => 45,
                _ => 46,
            };
            stop[2] += p * (1. - (1. - entry).powi(gap));
        }
    }
    assert!(stop[2] <= stop[1] && stop[1] <= 1.);
    stop
}

fn lifetime26(n: usize, retry: f64, stop: f64) -> Budget25 {
    let mut budget = budget26(n, 119. + 8. * retry);
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    for (j, d) in [0., 0.001, 0.01, 0.05].into_iter().enumerate() {
        for s in 0..=8 {
            let shares = stops26(&study, entry, d, s);
            let count = if s == 8 {
                n.saturating_sub(9)
            } else {
                usize::from(s + 1 < n)
            };
            for a in 1..3 {
                budget.returns[j][a] -=
                    count as f64 * ((1. - shares[a]) * retry + shares[a] * stop);
            }
        }
    }
    budget
}

#[test]
fn cohort_policy_lifetime26() {
    let (a, b) = report_cost26(true);
    let (c, d) = report_cost26(false);
    println!("REPORT26 retry={a}+{b} stop={c}+{d}");
    for n in [512, 1024, 4096] {
        let mut last = f64::INFINITY;
        for (mode, r, s) in [
            ("free", 0., 0.),
            ("resident", b, d),
            ("full", a + b, c + d),
            ("optimistic", a + b, 0.),
        ] {
            let budget = lifetime26(n, r, s);
            let upper = budget
                .returns
                .iter()
                .map(|row| row.iter().copied().fold(0., f64::max) / 4.)
                .sum::<f64>();
            let plan = budget.plan([0.25; 4], 3);
            assert!(plan.net <= upper + 1e-8);
            if mode == "optimistic" {
                assert!(plan.net + 1e-8 >= last);
            } else {
                assert!(plan.net <= last + 1e-8);
            }
            last = plan.net;
            println!(
                "LIFE26 n={n} mode={mode} upper={upper:.6} net={:.6} batches={:.5}",
                plan.net, plan.batches
            );
        }
    }
}

struct Prefix26 {
    k: usize,
    install: f64,
    start: f64,
    step: f64,
    finish: f64,
}

impl Prefix26 {
    fn measure(k: usize, report: f64) -> Self {
        let root = freeze_program(k as u32, 2);
        let bill = |count: usize, clean: bool| {
            let mut trace = vec![(0, KEEP, Some(0)); count];
            if !clean {
                trace[count - 1].0 = 1;
            }
            let (setup, run) = run_delayed(root.clone(), false, &trace, if clean { 1 } else { 2 });
            (setup, run + 3 * count as u64)
        };
        let (setup, first) = bill(1, false);
        let step = bill(2, false).1 - first;
        let last = bill(k, false).1;
        let clean = bill(k, true).1;
        assert_eq!(last, first + (k as u64 - 1) * step);
        let middle = (k + 1) / 2;
        assert_eq!(bill(middle, false).1, first + (middle as u64 - 1) * step);
        Self {
            k,
            install: setup as f64,
            start: (first - step) as f64,
            step: step as f64 + report,
            finish: (clean - last) as f64,
        }
    }

    fn value(&self, study: &DelayStudy, entry: f64, d: f64, n: usize) -> (f64, f64, f64) {
        assert!(n >= self.k);
        let flip = (1. - gap25(entry, d)) / 2.;
        let clean = study.signal[0].map(|q| 1. - q / entry);
        let mut w = [0.5; 2];
        let mut reads = 0.;
        for _ in 0..self.k {
            reads += w[0] + w[1];
            w = change([w[0] * clean[0], w[1] * clean[1]], flip);
        }
        let accept = w[0] + w[1];
        let cost = self.install + self.start + self.step * reads + self.finish * accept;
        let delta = study.payoff.map(|v| (v[1] - v[2]) / entry);
        let mut gross = 0.;
        for _ in self.k..n {
            gross += w[0] * delta[0] + w[1] * delta[1];
            w = change(w, flip);
        }
        if d == 0. {
            let check = (0..2)
                .map(|i| clean[i].powi(self.k as i32) * delta[i] / 2.)
                .sum::<f64>()
                * (n - self.k) as f64;
            assert!((gross - check).abs() < 1e-6);
        }
        (gross - cost, reads, accept)
    }
}

#[test]
fn cohort_policy_prefix26() {
    let (a, b) = report_cost26(true);
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let arms = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48].map(|k| Prefix26::measure(k, a + b));
    for n in [512, 1024, 4096] {
        let mut best = (f64::NEG_INFINITY, 0);
        for arm in &arms {
            let mut by_drift = [0.; 4];
            let mut reads = 0.;
            for (j, d) in [0., 0.001, 0.01, 0.05].into_iter().enumerate() {
                let (v, count, _) = arm.value(&study, entry, d, n);
                by_drift[j] = v;
                reads += count / 4.;
            }
            let avg = by_drift.iter().sum::<f64>() / 4.;
            if avg > best.0 {
                best = (avg, arm.k);
            }
            println!("PREFIX26 n={n} k={} setup={} step={} reads={reads:.4} net={avg:.4} by_drift={by_drift:.3?}",arm.k,arm.install,arm.step);
        }
        println!("PICK26 n={n} best={best:.6?} deploy={:.6}", best.0.max(0.));
    }
}

#[test]
fn cohort_policy_gate26() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let (a, b) = report_cost26(true);
    let upstream = 8 * (a + b) as u64;
    let reader = Reader26 {
        name: "gate",
        build: loop_flags,
        encode: flag_trace,
        marginal: 119,
        upstream,
    };
    let arms = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48].map(|k| Prefix26::measure(k, a + b));
    for n in [512, 1024, 4096, 16384] {
        let mut budget = budget26(n, (119 + upstream) as f64);
        let mut best = (0., 0, budget.returns, 0.);
        let mut oracle: f64 = 0.;
        let mut direct: f64 = 0.;
        for arm in &arms {
            budget.returns =
                [0., 0.001, 0.01, 0.05].map(|d| [0., arm.value(&study, entry, d, n).0, 0.]);
            let plan = budget.plan([0.25; 4], 3);
            let upper = budget
                .returns
                .iter()
                .map(|v| v[1].max(0.) / 4.)
                .sum::<f64>();
            assert!(plan.net <= upper + 1e-7 && plan.net >= plan.fixed[0] - 1e-7);
            oracle = oracle.max(upper);
            direct = direct.max(plan.fixed[0]);
            if plan.net > best.0 {
                best = (plan.net, arm.k, budget.returns, plan.batches);
            }
        }
        let mut net = best.0;
        if best.3 > 0. {
            budget.returns = best.2;
            net = reader.evaluate(&budget, n);
        }
        println!("GATE26 n={n} k={} oracle={oracle:.5} direct={direct:.5} batches={:.5} before={:.5} chosen={:.5}",best.1,best.3,best.0,net.max(direct));
    }
}

fn sequences26(study: &DelayStudy, entry: f64) -> Vec<[f64; 4]> {
    let late = study.signal[0].map(|q| q / entry);
    let mut patterns = vec![[0.; 4]; 256];
    for (j, d) in [0., 0.001, 0.01, 0.05].into_iter().enumerate() {
        let mut grouped = [0.; 8];
        let flip = (1. - gap25(entry, d)) / 2.;
        for (bits, row) in patterns.iter_mut().enumerate() {
            let mut w = [0.5; 2];
            for i in 0..8 {
                for m in 0..2 {
                    w[m] *= if bits & (1 << i) == 0 {
                        1. - late[m]
                    } else {
                        late[m]
                    };
                }
                w = change(w, flip);
            }
            row[j] = w[0] + w[1];
            grouped[flips(bits as u8) as usize] += row[j];
        }
        for (q, v) in grouped.into_iter().zip(changes25(study, entry, d, 8)) {
            assert!((q - v).abs() < 1e-10);
        }
    }
    patterns
}

// Exchangeability is across independent markets only. Keep all
// within-market order when assigning a likelihood to each pattern.
fn free26(rows: &[[f64; 4]], arms: &[[f64; 4]]) -> (f64, f64) {
    let mut total = 0.;
    let mut buy = 0.;
    let mut gain = 0.;
    for (a, x) in rows.iter().enumerate() {
        for (b, y) in rows[..=a].iter().enumerate() {
            for (c, z) in rows[..=b].iter().enumerate() {
                let permutations = if a == c {
                    1.
                } else if a == b || b == c {
                    3.
                } else {
                    6.
                };
                let w = [0, 1, 2, 3].map(|j| x[j] * y[j] * z[j] * permutations * 0.25);
                let mass = w[0] + w[1] + w[2] + w[3];
                total += mass;
                let mut best: f64 = 0.;
                for v in arms {
                    best = best.max(w[0] * v[0] + w[1] * v[1] + w[2] * v[2] + w[3] * v[3]);
                }
                if best > 0. {
                    buy += mass;
                }
                gain += best;
            }
        }
    }
    assert!((total - 1.).abs() < 1e-8);
    (gain, buy)
}

#[test]
fn cohort_policy_information26() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let (a, b) = report_cost26(true);
    let arms = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48].map(|k| Prefix26::measure(k, a + b));
    let raw = sequences26(&study, entry);
    let mut compressed = [[0.; 4]; 8];
    for (i, w) in raw.iter().enumerate() {
        for j in 0..4 {
            compressed[flips(i as u8) as usize][j] += w[j];
        }
    }
    for n in [4096, 16384] {
        let values = arms
            .each_ref()
            .map(|arm| [0., 0.001, 0.01, 0.05].map(|d| arm.value(&study, entry, d, n).0));
        let oracle = (0..4)
            .map(|j| values.iter().map(|v| v[j]).fold(0., f64::max) / 4.)
            .sum::<f64>();
        let count = free26(&compressed, &values);
        let all = free26(&raw, &values);
        assert!(count.0 <= all.0 + 1e-7 && all.0 <= oracle + 1e-7);
        println!("INFO26 n={n} count={count:.9?} all={all:.9?} oracle={oracle:.6}");
    }
}

// Sum each unordered pair once, crediting both possible first
// observations. The third draw remains conditional on that pair.
fn optional26(rows: &[[f64; 4]], values: &[[f64; 4]], fee: f64) -> (f64, f64, f64) {
    let mass = |w: [f64; 4]| w[0] + w[1] + w[2] + w[3];
    let terminal = |w: [f64; 4]| {
        let mut v: f64 = 0.;
        for u in values {
            v = v.max(w[0] * u[0] + w[1] * u[1] + w[2] * u[2] + w[3] * u[3]);
        }
        v
    };
    let mut second = vec![(0., 0.); rows.len()];
    let mut free = 0.;
    for (i, x) in rows.iter().enumerate() {
        for (j, y) in rows[..=i].iter().enumerate() {
            let w = [0, 1, 2, 3].map(|a| 0.25 * x[a] * y[a]);
            let mut third = 0.;
            for z in rows {
                third += terminal([w[0] * z[0], w[1] * z[1], w[2] * z[2], w[3] * z[3]]);
            }
            free += third * if i == j { 1. } else { 2. };
            let now = terminal(w);
            let later = third - fee * mass(w);
            let mut add = |index: usize| {
                second[index].0 += now.max(later);
                if later > now {
                    second[index].1 += mass(w);
                }
            };
            add(i);
            if i != j {
                add(j);
            }
        }
    }
    let mut forced = -fee;
    let mut batches = 1.;
    for (x, (v, extra)) in rows.iter().zip(second) {
        let w = x.map(|q| q / 4.);
        let later = v - fee * mass(w);
        let now = terminal(w);
        forced += now.max(later);
        if later > now {
            batches += mass(w) + extra;
        }
    }
    assert!(batches <= 3. + 1e-8 && forced + fee <= free + 1e-7);
    (forced, batches, free)
}

#[test]
fn cohort_policy_optional26() {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let (a, b) = report_cost26(true);
    let fee = 119. + 8. * (a + b);
    let arms = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48].map(|k| Prefix26::measure(k, a + b));
    let raw = sequences26(&study, entry);
    let mut grouped = [[0.; 4]; 8];
    for (bits, w) in raw.iter().enumerate() {
        for j in 0..4 {
            grouped[flips(bits as u8) as usize][j] += w[j];
        }
    }
    for n in [4096, 16384, 65536] {
        let values = arms
            .each_ref()
            .map(|arm| [0., 0.001, 0.01, 0.05].map(|d| arm.value(&study, entry, d, n).0));
        let direct = values
            .iter()
            .map(|v| v.iter().sum::<f64>() / 4.)
            .fold(0., f64::max);
        let mut lower = f64::NEG_INFINITY;
        for rows in [&grouped[..], &raw[..]] {
            let (forced, batches, free) = optional26(rows, &values, fee);
            assert!(forced >= lower - 1e-7);
            lower = forced;
            assert!((free - free26(rows, &values).0).abs() < 1e-5);
            println!("OPT26 n={n} alphabet={} direct={direct:.6} first_value={:.6} forced={forced:.6} batches={batches:.6} best={:.6}",rows.len(),forced+fee,forced.max(direct));
        }
    }
}

fn gate_tree26(
    rows: &[[f64; 4]],
    values: &[[f64; 4]],
    w: [f64; 4],
    left: usize,
    fee: f64,
) -> Flex26 {
    let mut best = Flex26 {
        value: 0.,
        action: 0,
        children: vec![],
    };
    for (i, v) in values.iter().enumerate() {
        let value = (0..4).map(|j| w[j] * v[j]).sum::<f64>();
        if value > best.value {
            best.value = value;
            best.action = i as u8;
        }
    }
    if left > 0 {
        let children: Vec<_> = rows
            .iter()
            .map(|row| {
                gate_tree26(
                    rows,
                    values,
                    [0, 1, 2, 3].map(|j| w[j] * row[j]),
                    left - 1,
                    fee,
                )
            })
            .collect();
        let value = children.iter().map(|x| x.value).sum::<f64>() - fee * w.iter().sum::<f64>();
        if value > best.value {
            best = Flex26 {
                value,
                action: 0,
                children,
            };
        }
    }
    best
}

// Compress only terminal actions reachable under the selected policy.
// Rows have fixed width; the VM needs no resize instruction here.
#[derive(Default)]
struct Gate26 {
    table: Vec<u8>,
    actions: Vec<u8>,
    leaves: Vec<Leaf25>,
}
// Reserve 24 terminal codes and 29 eight-byte rows.
const GATE_END: u8 = 232;
impl Gate26 {
    fn encode(&mut self, node: &Flex26, rows: &[[f64; 4]], path: &mut Vec<u8>, w: [f64; 4]) -> u8 {
        if node.children.is_empty() {
            let id = self
                .actions
                .iter()
                .position(|&a| a == node.action)
                .unwrap_or_else(|| {
                    self.actions.push(node.action);
                    self.actions.len() - 1
                });
            assert!(id < 256 - GATE_END as usize);
            self.leaves.push(Leaf25 {
                counts: path.clone(),
                action: id as u8,
                weights: w,
            });
            return GATE_END + id as u8;
        }
        let mut row = [0; 8];
        for (i, child) in node.children.iter().enumerate() {
            path.push(i as u8);
            row[i] = self.encode(child, rows, path, [0, 1, 2, 3].map(|j| w[j] * rows[i][j]));
            path.pop();
        }
        if let Some(i) = self.table.chunks_exact(8).position(|r| r == row) {
            return (8 * i) as u8;
        }
        let offset = self.table.len();
        assert!(offset < GATE_END as usize);
        self.table.extend(row);
        offset as u8
    }
}

#[test]
fn cohort_policy_deploy26() {
    screen26(
        &[2, 3, 4, 6, 8, 12, 16, 24, 32, 48],
        &[(16384, 1.), (65536, 1.)],
    );
}

#[test]
fn cohort_policy_extend26() {
    let cases = [0., 0.5, 0.65, 0.75, 0.9, 1.].map(|q| (65536, q));
    screen26(
        &[
            2, 3, 4, 6, 8, 12, 16, 24, 32, 40, 44, 48, 50, 52, 54, 56, 58, 60, 62,
        ],
        &cases,
    );
}

fn screen26(lengths: &[usize], cases: &[(usize, f64)]) {
    let study = DelayStudy::new(0.05);
    let entry = entry25();
    let (a, b) = report_cost26(true);
    let fee = 119. + 8. * (a + b);
    let arms: Vec<_> = lengths
        .iter()
        .map(|&k| Prefix26::measure(k, a + b))
        .collect();
    let mut rows = [[0.; 4]; 8];
    for (bits, w) in sequences26(&study, entry).iter().enumerate() {
        for j in 0..4 {
            rows[flips(bits as u8) as usize][j] += w[j];
        }
    }
    for &(n, retain) in cases {
        let mut values = vec![[0.; 4]];
        values.extend(
            arms.iter()
                .map(|arm| [0., 0.001, 0.01, 0.05].map(|d| arm.value(&study, entry, d, n).0)),
        );
        for v in &mut values {
            let mean = v.iter().sum::<f64>() / 4.;
            for item in v {
                *item = retain * *item + (1. - retain) * mean;
            }
        }
        let direct = values
            .iter()
            .map(|v| v.iter().sum::<f64>() / 4.)
            .fold(0., f64::max);
        let best_k = values
            .iter()
            .position(|v| v.iter().sum::<f64>() / 4. == direct)
            .unwrap();
        let cap = if best_k == 0 { 0 } else { lengths[best_k - 1] };
        let frozen = if n == 65536 {
            retain * 419.669738 - (1. - retain) * 818.68982
        } else {
            0.
        };
        let tree = gate_tree26(&rows, &values, [0.25; 4], 3, fee);
        let forced = optional26(&rows, &values, fee).0;
        assert!((forced.max(direct) - tree.value).abs() < 1e-7);
        if tree.children.is_empty() {
            assert!((tree.value - direct).abs() < 1e-7);
            println!(
                "DEPLOY26 n={n} retain={retain} cap={cap} old={frozen:.6} direct={direct:.6} skip"
            );
            continue;
        }
        let mut gate = Gate26::default();
        let start = gate.encode(&tree, &rows, &mut vec![], [0.25; 4]);
        let mut root = loop_flags(&gate.table, start);
        let entry_block = root.functions[0]
            .blocks
            .iter_mut()
            .find(|b| b.id == "entry")
            .unwrap();
        entry_block.instructions[5].op = Op::ConstU32(GATE_END as u32);
        root.validate().unwrap();
        let mut seen = vec![vec![false; gate.actions.len()]; 4];
        let mut fixed = None;
        let mut shared = [0.; 4];
        let (mut reset, mut mass) = (0., 0.);
        for leaf in &gate.leaves {
            let depth = leaf.counts.len();
            let id = leaf.action as usize;
            let mut offset = start;
            let mut raw = vec![];
            for &count in &leaf.counts {
                assert!(offset < GATE_END);
                offset = gate.table[(offset + count) as usize];
                raw.push(0x55u8 >> (7 - count));
            }
            assert_eq!(offset, GATE_END + leaf.action);
            if !seen[depth][id] {
                seen[depth][id] = true;
                let (install, run) = run_delayed(root.clone(), false, &flag_trace(&raw), offset);
                let price = install + run + 24 * depth as u64 - 119 * depth as u64;
                assert_eq!(*fixed.get_or_insert(price), price);
            }
            let payoff = values[gate.actions[id] as usize];
            for j in 0..4 {
                let w = leaf.weights[j];
                mass += w;
                shared[j] += 4. * w * (payoff[j] - depth as f64 * fee);
                reset += w * (payoff.iter().sum::<f64>() / 4. - depth as f64 * fee);
            }
        }
        assert!(
            (mass - 1.).abs() < 1e-8 && (shared.iter().sum::<f64>() / 4. - tree.value).abs() < 1e-7
        );
        let fixed = fixed.unwrap() as f64;
        let net = tree.value - fixed;
        reset -= fixed;
        let lengths: Vec<_> = gate
            .actions
            .iter()
            .map(|&x| if x == 0 { 0 } else { arms[x as usize - 1].k })
            .collect();
        let native = seen.iter().flatten().filter(|&&v| v).count();
        println!("DEPLOY26 n={n} retain={retain} cap={cap} old={frozen:.6} direct={direct:.6} paths={} native={native} lengths={lengths:?} fixed={fixed} net={net:.6} by_train={:.5?} reset={reset:.5}",gate.leaves.len(),shared.map(|v|v-fixed));
    }
}

#[test]
fn cohort_policy_tail26() {
    let n = 65536;
    let entry = entry25();
    let study = DelayStudy::new(0.05);
    let (a, b) = report_cost26(true);
    let delta = study.payoff.map(|row| (row[1] - row[2]) / entry);
    let mut best = (0., 0);
    for k in 53..=62 {
        let arm = Prefix26::measure(k, a + b);
        let (mut avg_reads, mut accepted, mut costs) = (0., 0., 0.);
        let by_drift = [0., 0.001, 0.01, 0.05].map(|d| {
            let (net, reads, p) = arm.value(&study, entry, d, n);
            let cost = arm.install + arm.start + arm.step * reads + arm.finish * p;
            let first = arm.value(&study, entry, d, k + 1).0 + cost;
            let stationary = p * (delta[0] + delta[1]) / 2.;
            let z = gap25(entry, d);
            let tail = (n - k) as f64;
            let series = if d == 0. {
                tail
            } else {
                (1. - z.powi((n - k) as i32)) / (1. - z)
            };
            let check = stationary * tail + (first - stationary) * series - cost;
            assert!((net - check).abs() < 1e-5);
            avg_reads += reads / 4.;
            accepted += p / 4.;
            costs += cost / 4.;
            net
        });
        let avg = by_drift.iter().sum::<f64>() / 4.;
        if avg > best.0 {
            best = (avg, k);
        }
        let moving = by_drift[1..].iter().sum::<f64>() / 3.;
        let weight = -moving / (by_drift[0] - moving);
        println!("TAIL26 k={k} net={avg:.6} reads={avg_reads:.6} accept={accepted:.9} cost={costs:.6} static_weight={weight:.7} by_drift={by_drift:.4?}");
    }
    // Search all horizons for the selected cap, without assuming monotonicity.
    let k = best.1;
    let arm = Prefix26::measure(k, a + b);
    let mut state = [0., 0.001, 0.01, 0.05].map(|d| {
        let (initial, _, p) = arm.value(&study, entry, d, k);
        let steady = p * (delta[0] + delta[1]) / 2.;
        let transient = arm.value(&study, entry, d, k + 1).0 - initial - steady;
        (initial, steady, transient, gap25(entry, d))
    });
    let mut crossings = vec![];
    let mut positive = false;
    for horizon in k + 1..=n {
        let mut net = 0.;
        for (sum, steady, transient, z) in &mut state {
            *sum += *steady + *transient;
            *transient *= *z;
            net += *sum / 4.;
        }
        if (net > 0.) != positive {
            crossings.push(horizon);
            positive = net > 0.;
        }
        if horizon == n {
            assert!((best.0 - net).abs() < 1e-5);
        }
    }
    println!("TAILBEST26 best={best:.6?} crossings={crossings:?}");
}
