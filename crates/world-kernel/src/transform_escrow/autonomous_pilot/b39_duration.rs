use super::*;

// Memory: LL, LE, EL, EE, previous state (2 = gap), estimated L/E lengths,
// observed state and number of unmonitored batches requested.
const COLD: [u8; 9] = [0, 0, 0, 0, 2, 2, 2, 1, 0];

fn monitor(policy: Policy) -> Program {
    let mut root = timed(policy, false);
    let blocks = &mut root.functions[0].blocks;
    blocks.retain(|q| q.id != "plan" && q.id != "select");
    let i = |id, op| Instruction { id, op };
    let b = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let u = |id| Param { id, ty: Type::U32 };
    // The original paid clock and read survive. Remove the 10n payoff table.
    blocks.push(Block {
        id: "plan".into(),
        params: vec![u(88), b(3), b(2)],
        instructions: vec![
            i(10, Op::ConstU32(4)),
            i(11, Op::Div(88, 10)),
            i(12, Op::ConstU32(0)),
            i(13, Op::EqU32(11, 12)),
            i(14, Op::ConstU32(1)),
        ],
        terminator: Terminator::Branch {
            condition: 13,
            if_true: "count".into(),
            true_args: vec![3, 2, 12],
            if_false: "count".into(),
            false_args: vec![3, 2, 14],
        },
    });
    // Offset zero is the read status. Index 1+2*previous+current selects a
    // transition. For unknown previous state the update lands outside the
    // four counters and is discarded by the slice.
    let mut count = vec![
        i(10, Op::ConstU32(1)),
        i(11, Op::ConstU32(2)),
        i(12, Op::ConstU32(3)),
        i(13, Op::ConstU32(4)),
        i(14, Op::ConstU32(5)),
        i(15, Op::ByteAt(2, 14)),
        i(16, Op::Add(15, 15)),
        i(17, Op::Add(16, 4)),
        i(18, Op::Add(17, 10)),
        i(19, Op::ByteAt(2, 18)),
        i(20, Op::Add(19, 10)),
        i(21, Op::ReplaceByte(2, 18, 20)),
        i(22, Op::Slice(21, 10, 13)),
    ];
    for (base, stay, exit) in [(30, 10, 11), (40, 13, 12)] {
        count.extend([
            i(base, Op::ByteAt(21, stay)),
            i(base + 1, Op::ByteAt(21, exit)),
            i(base + 2, Op::Add(base, base + 1)),
            i(base + 3, Op::Add(base + 2, 11)),
            i(base + 4, Op::Add(base + 1, 10)),
            i(base + 5, Op::Div(base + 3, base + 4)),
        ]);
    }
    count.extend([
        i(50, Op::ConstU32(0)),
        i(51, Op::PackByte(4)),
        i(52, Op::PackByte(35)),
        i(53, Op::PackByte(45)),
        i(54, Op::PackByte(50)),
        i(55, Op::Concat4(3, 22, 51, 52)),
        i(56, Op::Concat4(55, 53, 51, 54)),
    ]);
    blocks.push(Block {
        id: "count".into(),
        params: vec![b(3), b(2), u(4)],
        instructions: count,
        terminator: Terminator::Return { value: 56 },
    });
    root.validate().unwrap();
    root
}

fn duration(tape: &str) -> Vec<u8> {
    let mut memory = COLD.to_vec();
    let mut counts = [0u8; 4];
    let mut previous = None;
    let mut net = 0;
    for (index, state) in tape.bytes().enumerate() {
        let policy = if memory[7] == 1 {
            Policy::Recheck
        } else {
            Policy::Marginal
        };
        let early = match state {
            b'E' => 1u8,
            b'L' => 0,
            _ => panic!("invalid state"),
        };
        let values = orders(if early == 1 { 4 } else { 23 });
        let (batch, out) =
            execute_batch(policy, 64, 8, &values, 120, monitor(policy), Some(&memory));
        if let Some(last) = previous {
            counts[(2 * last + early) as usize] += 1;
        }
        previous = Some(early);
        let [ll, le, el, ee] = counts;
        let dl = (ll + le + 2) / (le + 1);
        let de = (ee + el + 2) / (el + 1);
        assert_eq!(out, [ll, le, el, ee, early, dl, de, early, 0]);
        let profit = 2880 - batch.total() as i64;
        let raw = match (policy, early) {
            (Policy::Recheck, _) => 23,
            (_, 1) => -1347,
            _ => 116,
        };
        net += profit;
        println!("DURATION step={index} state={} policy={policy:?} dl={dl} de={de} net={profit} overhead={}",state as char,raw-profit);
        memory = out;
    }
    println!("RUN tape={tape} net={net} memory={memory:?}");
    memory
}

#[test]
fn duration_counts() {
    let alternating = duration("LELELELE");
    let sustained = duration("LLLLEEEE");
    assert_eq!(&alternating[5..7], &[1, 1]);
    assert_eq!(&sustained[5..7], &[3, 5]);
}
