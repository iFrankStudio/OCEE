//! G1i. Public classification only, never passed off as a service solve.
use super::*;
use ocee_organism_seeds::s26_family::s26_public_family_router;
use ocee_world_kernel::HelloSample;

fn observed_tag() -> Program {
    let mut p = s26_public_family_router();
    for block in &mut p.functions[0].blocks {
        match block.id.as_str() {
            "p2_request_size" | "p2_response_size" => {
                // Three header bytes plus at least one byte before the slice.
                assert!(matches!(block.instructions[1].op, Op::ConstU32(3)));
                block.instructions[1].op = Op::ConstU32(4);
            }
            "p2_request_check" | "p2_response_check" => {
                let pos = block
                    .instructions
                    .iter()
                    .position(|i| matches!(i.id, 154 | 174))
                    .unwrap();
                let offset = block.instructions[pos - 3].id;
                assert!(matches!(block.instructions[pos - 3].op, Op::ConstU32(3)));
                // Both checks use the request tag. Reading each frame's own tag
                // would mistakenly accept disagreeing public examples.
                block.instructions[pos].op = Op::Slice(100, offset, 800);
                block.instructions.insert(
                    pos,
                    Instruction {
                        id: 800,
                        op: Op::ConstU32(1),
                    },
                );
            }
            _ => (),
        }
    }
    p.validate().unwrap();
    p
}

#[derive(Debug, Clone, Copy)]
enum Sample {
    Original,
    Retag,
    Disagree,
    Truncated,
    Shift(usize, usize),
}

fn classify(p: &Program, family: Family, seed: u64, case: Sample) -> Option<Vec<u8>> {
    let mut w = World::with_protocol(
        Config {
            seed,
            ..Config::default()
        },
        family,
        seed,
    );
    let h = p.content_hash().unwrap();
    write(&mut w, &version(&h), p.canonical_bytes());
    write(&mut w, ACTIVE, h.as_bytes().to_vec());
    let install = gas(&w);
    let obj = w.state.objects.get_mut("/public/C/hello").unwrap();
    let mut hello: HelloSample = serde_json::from_slice(&obj.bytes).unwrap();
    match case {
        Sample::Original => (),
        Sample::Retag => {
            hello.request[3] = 0x31;
            hello.response[3] = 0x31;
        }
        Sample::Disagree => hello.response[3] = 0x31,
        Sample::Truncated => hello.request.truncate(3),
        Sample::Shift(x, y) => {
            for _ in 0..x {
                hello.request.insert(3, 0xfa);
            }
            for _ in 0..y {
                hello.response.insert(3, 0xfa);
            }
        }
    }
    if !matches!(case, Sample::Original) {
        obj.bytes = serde_json::to_vec(&hello).unwrap();
    }
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < 32 {
        let r = w.tick_autonomous(ORGANISM_ID);
        assert_eq!(r, replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(r.code, Code::Ok);
        if w.state.organisms[&ORGANISM_ID]
            .vm_continuation
            .as_ref()
            .is_some_and(|c| c.finished)
        {
            break;
        }
    }
    assert!(w == replay && w.state.step < 32);
    assert!(w.state.service_events.is_empty());
    let result = w
        .state
        .objects
        .get("/self/discoveries/framing-family")
        .map(|o| o.bytes.clone());
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(u32::from(result.is_some())))
    );
    println!(
        "G1i {family:?} seed={seed} sample={case:?} root={} ticks={} A={} install={install} execution={} result={result:?}",
        &h[..10],
        w.state.step,
        gas(&w),gas(&w)-install
    );
    result
}

#[test]
fn paired_public_tag_without_a_constant() {
    use Sample::*;
    for (p, derived, scan) in [
        (s26_public_family_router(), false, false),
        (observed_tag(), true, false),
        (shared_offset(), true, true),
        (loop_offset(), true, true),
    ] {
        for seed in [7, 25] {
            for (family, label) in [
                (Family::P0, None),
                (Family::P1, Some(b"P1".to_vec())),
                (Family::P2, Some(b"P2".to_vec())),
            ] {
                assert_eq!(classify(&p, family, seed, Original), label);
            }
            assert_eq!(
                classify(&p, Family::P2, seed, Retag),
                derived.then(|| b"P2".to_vec())
            );
            if derived {
                assert_eq!(
                    classify(&p, Family::P2, seed, Shift(1, 1)),
                    scan.then(|| b"P2".to_vec())
                );
                for bad in [Shift(1, 0), Shift(4, 4)] {
                    assert_eq!(classify(&p, Family::P2, seed, bad), None);
                }
            }
            for bad in [Disagree, Truncated] {
                assert_eq!(classify(&p, Family::P2, seed, bad), None);
            }
        }
    }
}

// Instantiate a finite set of offset hypotheses as ordinary VM blocks.
// The VM, not the harness, selects one by checking both observed frames.
fn shared_offset() -> Program {
    let mut p = observed_tag();
    let blocks = &mut p.functions[0].blocks;
    let mut templates = Vec::new();
    blocks.retain(|b| {
        if b.id.starts_with("p2_") {
            templates.push(b.clone());
            false
        } else {
            true
        }
    });
    assert_eq!(templates.len(), 4);
    for k in 1..=6 {
        let rename = |name: &str| {
            if name.starts_with("p2_") && k != 1 {
                format!("{name}_{k}")
            } else {
                name.to_string()
            }
        };
        for mut block in templates.clone() {
            let check = block.id.ends_with("_check");
            if check {
                block.instructions[1].op = Op::ConstU32(k);
            } else {
                block.instructions[1].op = Op::ConstU32(k + 1);
            }
            block.id = rename(&block.id);
            let Terminator::Branch {
                if_true,
                if_false,
                false_args,
                ..
            } = &mut block.terminator
            else {
                unreachable!()
            };
            *if_true = rename(if_true);
            *if_false = rename(if_false);
            if check && k < 6 {
                assert_eq!(if_false, "failed");
                *if_false = format!("p2_request_size_{}", k + 1);
                *false_args = vec![100, 101];
            }
            blocks.push(block);
        }
    }
    p.validate().unwrap();
    p
}

// Same six candidates as shared_offset, carried in one bounded loop.
pub(super) fn loop_offset() -> Program {
    let mut p = observed_tag();
    let blocks = &mut p.functions[0].blocks;
    let i = |id, op| Instruction { id, op };
    let n = |id| Param { id, ty: Type::U32 };
    let bytes = |id| Param {
        id,
        ty: Type::Bytes,
    };
    let params = || vec![bytes(100), bytes(101), n(901)];
    for b in blocks.iter_mut().filter(|b| b.id.starts_with("p2_")) {
        b.params.push(n(901));
        let check = b.id.ends_with("_check");
        if check {
            // Copy the cursor to the existing offset register.
            b.instructions[1].op = Op::Add(901, 902);
            b.instructions.insert(1, i(902, Op::ConstU32(0)));
        } else {
            b.instructions[1].op = Op::Add(901, 902);
            b.instructions.insert(1, i(902, Op::ConstU32(1)));
        }
        let Terminator::Branch {
            if_true,
            true_args,
            if_false,
            false_args,
            ..
        } = &mut b.terminator
        else {
            unreachable!()
        };
        if check {
            if if_true.starts_with("p2_") {
                true_args.push(901);
            }
            *if_false = "advance".into();
            *false_args = vec![100, 101, 901];
        } else {
            false_args.push(901);
        }
        if b.id == "p2_request_size" {
            b.id = "try_offset".into();
        }
    }
    blocks.push(Block {
        id: "p2_request_size".into(),
        params: vec![bytes(100), bytes(101)],
        instructions: vec![i(901, Op::ConstU32(1))],
        terminator: Terminator::Jump {
            target: "offsets".into(),
            args: vec![100, 101, 901],
        },
    });
    blocks.push(Block {
        id: "offsets".into(),
        params: params(),
        instructions: vec![],
        terminator: Terminator::RepeatBounded {
            limit: 6,
            body: "try_offset".into(),
            body_args: vec![100, 101, 901],
            done: "failed".into(),
            done_args: vec![],
        },
    });
    blocks.push(Block {
        id: "advance".into(),
        params: params(),
        instructions: vec![i(902, Op::ConstU32(1)), i(903, Op::Add(901, 902))],
        terminator: Terminator::Jump {
            target: "offsets".into(),
            args: vec![100, 101, 903],
        },
    });
    p.validate().unwrap();
    p
}
