pub(in super::super) fn binary_sample(blocks: &mut [Block]) {
    let read = blocks.iter_mut().find(|x| x.id == "result_read").unwrap();
    let Terminator::Yield { call, .. } = &mut read.terminator else {
        unreachable!()
    };
    assert_eq!(*call, WorldCall::Read);
    *call = WorldCall::ReadBinary;
    // A binary receipt has one status byte. Only success carries a body.
    let sample = blocks.iter_mut().find(|x| x.id == "result_sample").unwrap();
    let at = sample
        .instructions
        .iter()
        .position(|x| x.id == 331)
        .unwrap();
    assert_eq!(sample.instructions[at + 1].id, 332);
    sample.instructions.splice(
        at..at + 2,
        [
            i(331, Op::ConstU32(1)),
            i(810, Op::Len(330)),
            i(811, Op::Sub(810, 331)),
            i(332, Op::Slice(330, 331, 811)),
        ],
    );
}

#[test]
fn early_reserve() {
    for strategy in [Recovery::BinarySample, Recovery::LeanCursor] {
        let pack = sequence(true, true, strategy);
        for (seed, target) in [(114017, 16), (113381, 17), (118618, 18)] {
            early_trial(&pack, seed, target, strategy);
        }
    }
}

fn early_trial(pack: &Bundle, seed: u64, target: u8, strategy: Recovery) {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut w, permit) = paid_protocol(&policy, 64, seed);
    pressure::grant(&mut w, START / 64, 1440);
    let mut replay = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < START {
        w.tick(None);
        replay.tick(None);
    }
    assert!(w == replay);
    let finish = |mut w: World| {
        if w.state.organisms[&ORGANISM_ID].last_return != Some(Value::U32(1)) {
            w = pressure::cold_start(&w);
            let (_, sends) = search_epoch(&mut w, &policy, &permit);
            assert!(sends.is_empty());
        }
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    };
    let legacy = strategy == Recovery::LeanCursor;
    let stalled = legacy && target == 18;
    let mut candidate = 16;
    for round in 0..if stalled { 6 } else { 8 } {
        w = pressure::reset_execution(&w);
        let prefix = w.clone();
        let threshold = prefix
            .state
            .objects
            .get(DEFERRED)
            .map_or(960, |o| 660 + 4 * u64::from(o.bytes[3]));
        let (balance, sends) = search_epoch(&mut w, &policy, &permit);
        println!(
            "early seed={seed} round={round} balance={balance:?} sends={sends:?} ack={}",
            w.state.objects[P1_ACK].version
        );
        assert_eq!(sends.len(), usize::from(balance.unwrap() >= threshold));
        if legacy && (round < 3 || stalled) {
            assert!(sends.is_empty());
        }
        if sends.is_empty() {
            assert_eq!(w.state.objects[DEFERRED].bytes[0], candidate);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(2))
            );
            continue;
        }
        assert_eq!(sends[0].0, candidate);
        if candidate != target {
            candidate += 1;
            continue;
        }
        assert_eq!(w.state.objects[P1_ACK].version, 1);
        for amount in [threshold - 1, threshold] {
            let mut fork = prefix.clone();
            let period = START / 64 + round;
            pressure::grant(&mut fork, period, 1440 - balance.unwrap() + amount);
            pressure::grant(&mut fork, period + 1, 1440);
            let (seen, probes) = search_epoch(&mut fork, &policy, &permit);
            println!(
                "early seed={seed} threshold={threshold} seen={seen:?} probes={probes:?} ack={}",
                fork.state.objects[P1_ACK].version
            );
            assert_eq!(seen, Some(amount));
            if amount < threshold {
                assert!(probes.is_empty());
                assert_eq!(fork.state.objects[DEFERRED].bytes[0], target);
                assert_eq!(
                    fork.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(2))
                );
                assert_eq!(fork.state.objects[P1_ACK].version, 0);
                fork = pressure::cold_start(&fork);
                let (_, retried) = search_epoch(&mut fork, &policy, &permit);
                assert_eq!(retried, sends);
            } else {
                assert_eq!(probes, sends);
            }
            assert_eq!(fork.state.objects[P1_ACK].version, 1);
            finish(fork);
        }
        assert!(!stalled);
        finish(w);
        return;
    }
    assert!(stalled);
    assert_eq!(ledger(&w), [256]);
}

#[test]
fn sample_phase() {
    let pack = sequence(true, true, Recovery::BinarySample);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = paid_protocol(&policy, 64, 118618);
    let mut replay = World::from_snapshot(&root.snapshot_json()).unwrap();
    for phase in [15, 16] {
        while root.state.step < phase * 256 {
            assert_eq!(root.tick(None), replay.tick(None));
        }
        assert!(root == replay);
        let mut w = root.clone();
        pressure::grant(&mut w, phase * 4, 1440);
        let mut candidate = 16;
        let mut pauses = 0;
        for round in 0..12 {
            w = pressure::reset_execution(&w);
            let before = w.state.objects.get(DEFERRED).cloned();
            let (balance, sends) = search_epoch(&mut w, &policy, &permit);
            let hello: ocee_world_kernel::HelloSample =
                serde_json::from_slice(&w.state.objects["/public/C/hello"].bytes).unwrap();
            let req = w
                .state
                .protocol_service
                .as_ref()
                .unwrap()
                .protocol
                .decode(&hello.request)
                .unwrap();
            assert_eq!(req.operation, Operation::Hello);
            assert_eq!(u64::from(req.request_id), phase + round / 4);
            assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 1440);
            println!(
                "phase {phase} round={round} id={} len={} balance={balance:?} sends={sends:?}",
                req.request_id,
                hello.request.len()
            );
            if req.request_id == 17 {
                assert_eq!(hello.request.len(), 13);
                assert!(sends.is_empty());
                assert_eq!(candidate, 17);
                assert_eq!(w.state.objects.get(DEFERRED), before.as_ref());
                assert!(balance.unwrap() < 924);
                assert_eq!(
                    w.state.organisms[&ORGANISM_ID].last_return,
                    Some(Value::U32(2))
                );
                pauses += 1;
            } else if round < 3 || candidate == 19 {
                assert!(sends.is_empty());
            } else {
                assert_eq!(hello.request.len(), 12);
                assert_eq!(sends.len(), 1);
                assert_eq!(sends[0].0, candidate);
                if candidate == 18 {
                    assert_eq!(w.state.objects[P1_ACK].version, 1);
                }
                candidate += 1;
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(candidate, 19);
        assert_eq!(pauses, if phase == 16 { 4 } else { 0 });
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    }
}

// Read each plain byte once. Preserve the invalid-marker edge and the
// original bounded loop. Only validated escaped bytes reach the pair block.
pub(in super::super) fn reuse_sample(blocks: &mut Vec<Block>) {
    reuse_decoder(blocks, 343);
}
fn reuse_decoder(blocks: &mut Vec<Block>, out: u32) {
    let plain = blocks.remove(
        blocks
            .iter()
            .position(|x| x.id == format!("s{out}_copy"))
            .unwrap(),
    );
    let read = blocks
        .iter_mut()
        .find(|x| x.id == format!("s{out}_read"))
        .unwrap();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut read.terminator
    else {
        unreachable!()
    };
    assert_eq!(*if_false, format!("s{out}_marker"));
    false_args.push(801);
    let marker = blocks
        .iter_mut()
        .find(|x| x.id == format!("s{out}_marker"))
        .unwrap();
    assert_eq!(marker.params, plain.params);
    marker.params.push(n(810));
    let Op::EqU32(801, delimiter) = marker.instructions[1].op else {
        unreachable!()
    };
    marker.instructions = vec![
        i(811, Op::EqU32(810, delimiter)),
        i(801, Op::ConstU32(1)),
        i(802, Op::Add(800, 801)),
        i(803, Op::PackByte(810)),
        i(804, Op::Concat(out, 803)),
    ];
    let Terminator::Branch {
        condition,
        if_false,
        false_args,
        ..
    } = &mut marker.terminator
    else {
        unreachable!()
    };
    let Terminator::Jump { target, args } = plain.terminator else {
        unreachable!()
    };
    *condition = 811;
    *if_false = target;
    *false_args = args;
    let unmask = blocks
        .iter_mut()
        .find(|x| x.id == format!("s{out}_unmask"))
        .unwrap();
    let Terminator::Branch {
        if_false,
        false_args,
        ..
    } = &mut unmask.terminator
    else {
        unreachable!()
    };
    assert_eq!(*if_false, format!("s{out}_pair"));
    false_args.extend([801, 802, 804]);
    let pair = blocks
        .iter_mut()
        .find(|x| x.id == format!("s{out}_pair"))
        .unwrap();
    pair.params.extend([n(801), n(802), n(804)]);
    pair.instructions.drain(..4);
}

#[test]
fn reuse_sample_phase() {
    let pack = sequence(true, true, Recovery::ReuseSample);
    let policy = Policy {
        bundle: &pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    let (mut root, permit) = paid_protocol(&policy, 64, 118618);
    let mut replay = World::from_snapshot(&root.snapshot_json()).unwrap();
    let mut escaped = 0;
    for epoch in [64, 67, 68] {
        while root.state.step < epoch * 64 {
            assert_eq!(root.tick(None), replay.tick(None));
        }
        assert!(root == replay);
        let mut w = root.clone();
        pressure::grant(&mut w, epoch, 1440);
        let mut candidate = 16;
        for round in 0..8 {
            w = pressure::reset_execution(&w);
            let threshold = w
                .state
                .objects
                .get(DEFERRED)
                .map_or(960, |o| 660 + 4 * u64::from(o.bytes[3]));
            let (balance, sends) = search_epoch(&mut w, &policy, &permit);
            let hello: ocee_world_kernel::HelloSample =
                serde_json::from_slice(&w.state.objects["/public/C/hello"].bytes).unwrap();
            let req = w
                .state
                .protocol_service
                .as_ref()
                .unwrap()
                .protocol
                .decode(&hello.request)
                .unwrap();
            assert_eq!(u64::from(req.request_id), (epoch + round) / 4);
            println!("phase epoch={epoch} round={round} id={} threshold={threshold} balance={balance:?} sends={sends:?}",req.request_id);
            if candidate <= 18 {
                assert_eq!(sends.len(), usize::from(balance.unwrap() >= threshold));
                if candidate > 16 {
                    assert_eq!(sends.len(), 1);
                }
                if !sends.is_empty() {
                    if req.request_id == 17 {
                        escaped += 1;
                    }
                    assert_eq!(sends[0].0, candidate);
                    if candidate == 18 {
                        assert_eq!(w.state.objects[P1_ACK].version, 1);
                    }
                    candidate += 1;
                }
            } else {
                assert!(sends.is_empty());
            }
            if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
                break;
            }
        }
        assert_eq!(candidate, 19);
        assert_eq!(
            w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1))
        );
        assert_eq!(ledger(&w), [256, 257]);
        check_publication(&w, &policy, &permit);
    }
    assert!(escaped > 0);
}

// Local VM check only. The fixture changes the receipt in a cloned
// continuation, never the world or the native comparison runs.
#[test]
fn reuse_sample_rejects_bad_escapes() {
    use ocee_organism_vm::SliceResult;
    for strategy in [Recovery::BinarySample, Recovery::ReuseSample] {
        let pack = sequence(true, true, strategy);
        let policy = Policy {
            bundle: &pack,
            group: Group::C,
            flags: settings(Group::C, 1),
        };
        let (mut w, permit) = paid_protocol(&policy, 64, 118618);
        while w.state.step < START {
            w.tick(None);
        }
        w = pressure::reset_execution(&w);
        for _ in 0..64 {
            policy.step(&mut w, &permit).unwrap();
            if matches!(&w.audit.last().unwrap().action,Some(Action::Read{key,..}) if key=="/public/C/hello")
            {
                break;
            }
        }
        let org = &w.state.organisms[&ORGANISM_ID];
        let feedback = org.pending_feedback.as_ref().unwrap();
        assert_eq!(feedback[0], 0);
        let hello: ocee_world_kernel::HelloSample = serde_json::from_slice(&feedback[1..]).unwrap();
        let check = |request: Vec<u8>| {
            let mut sample = hello.clone();
            sample.request = request;
            let mut bytes = vec![0];
            bytes.extend(serde_json::to_vec(&sample).unwrap());
            let mut vm = org.vm_continuation.clone().unwrap();
            vm.resume(&pack.programs[1], Some(bytes), 12000).unwrap()
        };
        let wire = hello.request.clone();
        assert!(matches!(
            check(wire.clone()),
            SliceResult::Yielded {
                call: WorldCall::ReadBinary,
                ..
            }
        ));
        for malformed in [vec![17], vec![125, 0], vec![125]] {
            let mut bad = wire.clone();
            bad.splice(bad.len() - 2..bad.len() - 1, malformed);
            assert!(matches!(
                check(bad),
                SliceResult::Returned {
                    output: Value::U32(0),
                    ..
                }
            ));
        }
    }
}

#[test]
fn distant_results() {
    let pack = sequence(true, true, Recovery::ReuseSample);
    for (seed, target) in [(208700, 63), (202525, 95), (233435, 125), (207090, 127)] {
        distant_trial(&pack, seed, target, 1280);
    }
}

#[test]
fn unfiltered_results() {
    let pack = sequence(true, true, Recovery::ReuseSample);
    // Audit inputs in generator order. The VM never receives the targets.
    let mut failures = Vec::new();
    for (k, target) in [31, 113, 79, 117, 21, 98, 60, 83].into_iter().enumerate() {
        let seed = 300000 + k as u64;
        if std::panic::catch_unwind(|| distant_trial(&pack, seed, target, 3072)).is_err() {
            failures.push(seed);
        }
    }
    assert!(failures.is_empty(), "unfiltered failures: {failures:?}");
}

fn distant_trial(pack: &Bundle, seed: u64, target: u8, start: u64) {
    let policy = Policy {
        bundle: pack,
        group: Group::C,
        flags: settings(Group::C, 1),
    };
    println!("distant seed={seed} target={target}");
    let (mut w, permit) = paid_before(&policy, 64, seed, if start == 1280 { 1024 } else { start });
    assert!(w.state.step < start);
    pressure::grant(&mut w, start / 64, 3500);
    let mut copy = World::from_snapshot(&w.snapshot_json()).unwrap();
    while w.state.step < start {
        w.tick(None);
        copy.tick(None);
    }
    assert!(w == copy);
    let mut first = 16;
    for round in 1..=28 {
        w = pressure::reset_execution(&w);
        let (_, sends) = search_epoch(&mut w, &policy, &permit);
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch, 3500);
        let next = first + sends.len() as u8;
        assert_eq!(
            sends.iter().map(|s| s.0).collect::<Vec<_>>(),
            (first..next).collect::<Vec<_>>()
        );
        assert!(next <= target + 1);
        if next <= target {
            assert!(!sends.is_empty());
            let cursor = &w.state.objects[DEFERRED];
            assert_eq!(cursor.version + 1, round);
            assert_eq!(cursor.bytes[0], next);
            assert_eq!(u64::from(cursor.bytes[3]), sends.last().unwrap().1 / 4);
            assert_eq!(
                w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(2))
            );
        } else {
            assert_eq!(w.state.objects[P1_ACK].version, 1);
        }
        first = next;
        if w.state.organisms[&ORGANISM_ID].last_return == Some(Value::U32(1)) {
            println!(
                "distant seed={seed} rounds={round} end={} frames={}",
                w.state.step,
                first - 16
            );
            break;
        }
    }
    assert_eq!(first, target + 1);
    assert_eq!(
        w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1))
    );
    assert_eq!(ledger(&w), [256, 257]);
    check_publication(&w, &policy, &permit);
}
