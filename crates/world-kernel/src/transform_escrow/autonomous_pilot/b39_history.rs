use super::*;

// Input byte zero is the sampler signal. The remaining bytes are count pairs.
fn reader(limit: u32) -> Program {
    let mut program = batch_program(&[0], 1, false);
    let blocks = &mut program.functions[0].blocks;
    let plan = blocks.iter_mut().find(|b| b.id == "plan").unwrap();
    let ins = |id, op| Instruction { id, op };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let num = |id| Param { id, ty: Type::U32 };
    let gap: Vec<_> = (0u8..=64).map(|x| u8::from(x.abs_diff(32) >= 8)).collect();
    plan.instructions = vec![
        ins(10, literal(&gap)),
        ins(11, Op::ConstU32(32)),
        ins(12, Op::ConstU32(1)),
        ins(13, Op::ConstU32(1)),
        ins(14, Op::ConstU32(0)),
    ];
    let params = vec![
        bytes(2),
        bytes(3),
        bytes(10),
        num(11),
        num(12),
        num(13),
        num(14),
    ];
    let args = vec![2, 3, 10, 11, 12, 13, 14];
    let jump = |args| Terminator::Jump {
        target: "scan".into(),
        args,
    };
    plan.terminator = jump(args.clone());
    blocks.push(Block {
        id: "scan".into(),
        params: params.clone(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit,
            body: "pair".into(),
            body_args: args,
            done: "summary".into(),
            done_args: vec![3, 14],
        },
    });
    blocks.push(Block {
        id: "pair".into(),
        params,
        instructions: vec![
            ins(20, Op::ByteAt(2, 13)),
            ins(21, Op::Add(13, 12)),
            ins(22, Op::ByteAt(2, 21)),
            ins(23, Op::Add(21, 12)),
            ins(24, Op::Add(20, 11)),
            ins(25, Op::Sub(24, 22)),
            ins(26, Op::ByteAt(10, 25)),
            ins(27, Op::Add(14, 26)),
        ],
        terminator: jump(vec![2, 3, 10, 11, 12, 23, 27]),
    });
    blocks.push(Block {
        id: "summary".into(),
        params: vec![bytes(3), num(14)],
        instructions: vec![ins(30, Op::PackByte(14)), ins(31, Op::Concat(3, 30))],
        terminator: Terminator::Return { value: 31 },
    });
    program.validate().unwrap();
    program
}

#[test]
fn history_meter() {
    let vm = isolated(reader(1), 8);
    for a in 0u8..=32 {
        for b in 0..=32 {
            assert_eq!(isolated_bytes(&vm, &[a, b]), [u8::from(a.abs_diff(b) >= 8)]);
        }
    }
    let tape: Vec<u8> = (0..128usize)
        .flat_map(|i| [(i % 33) as u8, ((17 * i + 7) % 33) as u8])
        .collect();
    let raw = paid_batch(Policy::Calibrate, 64, 120, &orders(4), 120);
    for n in [0, 1, 2, 4, 8, 16, 32, 64, 128] {
        let prefix = &tape[..2 * n];
        let expected = prefix
            .chunks_exact(2)
            .filter(|p| p[0].abs_diff(p[1]) >= 8)
            .count();
        for input in [tape.as_slice(), prefix] {
            if input.is_empty() {
                continue;
            }
            let (batch, out) = execute_batch(
                Policy::Calibrate,
                64,
                120,
                &orders(4),
                120,
                reader(n as u32),
                Some(input),
            );
            assert_eq!(batch.path, raw.path);
            assert_eq!(batch.costs, raw.costs);
            assert_eq!(out, [expected as u8]);
            println!(
                "METER19 n={n} len={} hits={expected} setup={} run={} total={}",
                input.len(),
                batch.setup as i64 - raw.setup as i64,
                batch.tail as i64 - raw.tail as i64,
                batch.total() as i64 - raw.total() as i64
            );
            if n == 128 {
                break;
            }
        }
    }
}
