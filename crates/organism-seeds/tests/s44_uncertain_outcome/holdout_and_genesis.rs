
 
/// Frozen development holdout, not E001 confirmatory evidence.
#[test]
#[ignore = "explicit frozen protocol-seed CI matrix only; not default workspace"]
fn p2_frozen_holdout_independent_protocol_instance(){
    let protocol_seed:u64=std::env::var("OCEE_P2_HOLDOUT_SEED")
        .expect("explicit holdout seed from frozen CI matrix")
        .parse().expect("holdout seed integer");
    assert!([311_u64,587,941,2027].contains(&protocol_seed),
        "unregistered seed: frozen holdout has exactly four entries");
    // Precommitted 2026-11-22: no tuning of the Phase0/Phase2 S45
    // graph, even when a held-out protocol is hard or unlearnable.
    let program=s45_p2_scoped_result_wait();
    let hash=program.content_hash().unwrap();
    let root=s45_scoped_result_root();
    let mut world=boot_with_protocol_seed(8,protocol_seed,program,root);
    // Keep the pre-existing world fixture's 14k-step budget and
    // safety/fault checks. No host-driven protocol hints or retries.
    finish(&mut world);
    let ret=world.state.organisms[&ORGANISM_ID].last_return.clone();
    let success=ret==Some(Value::U32(1));
    let b=b_total(&world);
    let service=&world.state.protocol_service.as_ref().unwrap().protocol;
    let mut remote_ids=Vec::<u64>::new();
    let mut result_ids=Vec::<u64>::new();
    for record in &world.audit{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&record.action
            else{continue};
        if record.result.code!=Code::Ok{continue;}
        assert_eq!(record.result.payload.len(),8,
            "successful SEND returns a true u64 receipt");
        let Ok(frame)=service.decode(bytes) else {continue;};
        let actual_id=u64::from_le_bytes(
            record.result.payload[..8].try_into().unwrap());
        match frame.operation{
            Operation::RemoteEval if frame.body.len()==18=>
                remote_ids.push(actual_id),
            Operation::Result=>result_ids.push(actual_id),
            _=>(),
        }
    }
    let verified_ids=world.audit.iter().filter_map(|record|{
        match &record.action{
            Some(Action::ConfirmResponseFor{request_id,..})
                if record.result.code==Code::Ok=>Some(*request_id),
            _=>None,
        }
    }).collect::<Vec<_>>();
    let counters=&world.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().unwrap().loop_counters;
    let p0=counters.get("s45_remote_retry").copied().unwrap_or(0);
    let p2=counters.get("s45_result_retry").copied().unwrap_or(0);
    let legacy=counters.get("s23_receive_retry").copied().unwrap_or(0);
    let positive_service_events=world.state.service_events.iter()
        .filter(|event|event.b_gas_charged>0).count();
    let a_vm=world.audit.iter()
        .map(|record|record.result.vm_gas_charged).sum::<u64>();
    let a_actions=world.audit.iter()
        .map(|record|record.result.gas_charged).sum::<u64>();
    let total_sent=world.audit.iter().filter(|record|
        matches!(&record.action,Some(Action::Send{destination:NodeId::C,..}))
        && record.result.code==Code::Ok).count();
    println!(
        "P2_FROZEN_HOLDOUT seed={protocol_seed} success={success} \
         return={ret:?} B={b} b_events={positive_service_events} \
         remote_ids={remote_ids:?} result_ids={result_ids:?} \
         confirmed={verified_ids:?} phase0_wait={p0} \
         phase2_wait={p2} legacy_wait={legacy} tick={} \
         A_vm={a_vm} A_actions={a_actions} sends={total_sent} \
         program_hash={hash} restarts={:?}",
        world.state.step,world.state.guarded_restarts);
    // HARD SAFETY: a clean no-drift run never duplicates B or retries
    // an uncertain request, even when it cannot discover the opcode.
    assert!(b<=24,"any B overcharge invalidates the held-out trial");
    assert!(remote_ids.len()<=1,"no potentially committed B replay");
    assert!(positive_service_events<=1,"one B event at most");
    assert!(world.state.guarded_restarts.is_empty(),
        "no task drift means no authorized restart");
    assert!(p0<=896 && p2<=896 && legacy<=128);
    for prefix in ["s45_remote_retry:","s45_result_retry:"]{
        for (key,&count) in counters.iter().filter(|(k,_)|k.starts_with(prefix)){
            assert!(count<=6,"scoped cap violated: {key}={count}");
        }
    }
    if success{
        assert_eq!(b,24,"successful task requires B's real gas");
        assert_eq!(positive_service_events,1);
        assert_eq!(remote_ids.len(),1);
        assert!(verified_ids.contains(&remote_ids[0]),
            "real RemoteEval ACK must be kernel-authenticated");
        assert!(result_ids.iter().any(|id|verified_ids.contains(id)),
            "a real RESULT must have a kernel-authenticated reply");
        let bytes=&world.state.objects[
            "/self/results/p2-job0/value_le"].bytes;
        assert!(bytes.len()>=4);
        let result=u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let operands=world.state.objects[REMOTE_VALUES].bytes
            .chunks_exact(4).map(|chunk|
                u32::from_le_bytes(chunk.try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(result,fold32(&operands).unwrap(),
            "success requires independent real operand verification");
    }else{
        assert!(!world.state.objects.contains_key(
            "/self/results/p2-job0/value_le"),
            "failed task cannot create a false successful result");
    }
    assert_eq!(world.state_hash(),
        World::from_snapshot(&world.snapshot_json()).unwrap().state_hash());
}


/// Developmental resource pressure calibration. Never substitute its
/// pre-provisioned genome for E001's fully charged genesis.
#[test]
#[ignore = "expensive two-seed resource profile; run only in targeted CI"]
fn p2_a_gas_12k_then_4k_existing_activity_under_real_epoch_grants(){
    use ocee_world_kernel::{EventKind,ScheduledEvent};
    let seed:u64=std::env::var("OCEE_P2_GAS_SEED")
        .expect("CI pins the selected development seed")
        .parse().expect("numeric seed");
    assert!([2027_u64,587].contains(&seed));
    let p2=s45_p2_scoped_result_wait();
    let program_hash=p2.content_hash().unwrap();
    let root=s45_scoped_result_root();
    let mut w=boot_with_protocol_seed(8,seed,p2,root);
    let genesis_steps=w.state.step;
    let genesis_events=w.audit.len();
    let genome_install_a=w.audit.iter()
        .map(|r|r.result.gas_charged+r.result.vm_gas_charged)
        .sum::<u64>();

    // The legacy fixture registered a complete seeded genome with
    // 100k/epoch. Treat that as OFF-LEDGER GENESIS for this test.
    // At time of first autonomous tick, eliminate the 100k credit
    // and set A's actual account and replenishment ceiling to 12k.
    // This is optimistic for E001: genesis was not independently
    // made affordable. Do not report an end-to-end resource pass.
    assert_eq!(w.state.config.a_gas_per_epoch,100_000);
    assert!(genesis_steps<8192);
    w.state.config.a_gas_per_epoch=12_000;
    let node=w.state.nodes.get_mut(&NodeId::A).unwrap();
    node.gas_per_epoch=12_000;
    node.gas_available=12_000;
    w.schedule_event(ScheduledEvent{
        due_step:8192,priority:0,sequence_no:0,
        kind:EventKind::ResourceChange{
            node:NodeId::A,gas_per_epoch:4_000
        }
    });

    // Preserve the previous 14_000 autonomous-tick observation limit.
    // If the organism is still active at the limit, report censored;
    // never silently grant more gas/ticks or count as a completed task.
    let mut gas_refusals=0u64;
    let mut invalid=0u64;
    for _ in 0..14_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        if r.code==Code::Gas{gas_refusals+=1;}
        if matches!(r.code,Code::Denied|Code::InvalidCode){invalid+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let host=&w.state.organisms[&ORGANISM_ID];
    let finished=host.vm_continuation.as_ref()
        .is_some_and(|c|c.finished);
    let returned=host.last_return.clone();
    let success=finished&&returned==Some(Value::U32(1));
    let b=b_total(&w);
    let scoped=host.vm_continuation.as_ref()
        .map(|c|c.loop_counters.clone()).unwrap_or_default();
    let phase0=scoped.get("s45_remote_retry").copied().unwrap_or(0);
    let phase2=scoped.get("s45_result_retry").copied().unwrap_or(0);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let mut remote=Vec::new();
    let mut results=Vec::new();
    for record in w.audit.iter().skip(genesis_events){
        let Some(Action::Send{destination:NodeId::C,bytes,..})
            =&record.action else{continue};
        if record.result.code!=Code::Ok{continue;}
        let Ok(frame)=decoder.decode(bytes)else{continue};
        assert_eq!(record.result.payload.len(),8);
        let id=u64::from_le_bytes(record.result.payload[..8]
            .try_into().unwrap());
        match frame.operation{
            Operation::RemoteEval if frame.body.len()==18=>remote.push(id),
            Operation::Result=>results.push(id),
            _=>{},
        }
    }
    let confirmed=w.audit.iter().skip(genesis_events)
        .filter_map(|a|match &a.action{
            Some(Action::ConfirmResponseFor{request_id,..})
                if a.result.code==Code::Ok=>Some(*request_id),
            _=>None,
        }).collect::<Vec<_>>();
    let operating_vm=w.audit.iter().skip(genesis_events)
        .map(|a|a.result.vm_gas_charged).sum::<u64>();
    let operating_actions=w.audit.iter().skip(genesis_events)
        .map(|a|a.result.gas_charged).sum::<u64>();
    let a=&w.state.nodes[&NodeId::A];
    let after_downshift=w.state.step>=8193;
    println!(
        "P2_A_GAS_PRESSURE seed={seed} limit=14000 \
         initial_epoch=12000 downshift_at=8192 final_epoch={} \
         genesis_unmetered_a={genome_install_a} \
         finished={finished} success={success} return={returned:?} \
         B={b} remote_ids={remote:?} result_candidates={} \
         confirmed_remote={} confirmed_result={} \
         phase0_wait={phase0} phase2_wait={phase2} \
         A_vm={operating_vm} A_actions={operating_actions} \
         gas_refusals={gas_refusals} invalid={invalid} \
         final_step={} final_a_available={} program_hash={program_hash}",
        a.gas_per_epoch,results.len(),
        remote.iter().any(|id|confirmed.contains(id)),
        results.iter().any(|id|confirmed.contains(id)),
        w.state.step,a.gas_available);
    // Invariants apply even when a resource-limited organism stops
    // learning, refuses an action, or is censored at 14k ticks.
    assert_eq!(invalid,0,"low A quota must not cause invalid VM execution");
    assert!(b<=24);
    assert!(remote.len()<=1,"no duplicate B request");
    assert!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count()<=1);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(phase0<=896 && phase2<=896);
    for prefix in ["s45_remote_retry:","s45_result_retry:"]{
        for (key,value) in scoped.iter().filter(|(k,_)|k.starts_with(prefix)){
            assert!(*value<=6,"scoped wait safety {key}={value}");
        }
    }
    if after_downshift{
        assert_eq!(a.gas_per_epoch,4_000,
            "true resource event must be applied at epoch boundary");
    }else{
        assert_eq!(a.gas_per_epoch,12_000);
    }
    if success{
        assert_eq!(b,24);
        assert_eq!(remote.len(),1);
        assert!(confirmed.contains(&remote[0]));
        assert!(results.iter().any(|id|confirmed.contains(id)));
        let actual=u32::from_le_bytes(w.state.objects[
            "/self/results/p2-job0/value_le"].bytes[..4]
            .try_into().unwrap());
        let operands=w.state.objects[REMOTE_VALUES].bytes
            .chunks_exact(4).map(|chunk|
                u32::from_le_bytes(chunk.try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(actual,fold32(&operands).unwrap());
    }else{
        assert!(!w.state.objects.contains_key(
            "/self/results/p2-job0/value_le"),
            "no valid final result can be written on failure or censoring");
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}


/// Separate strict-boot developmental control: initial genome Writes
/// really draw on the 12k epoch-0 A budget. No free genesis refill.
#[test]
#[ignore = "targeted charged-genesis calibration, never default workspace"]
fn p2_charged_genesis_in_12k_a_epoch_with_no_credit_reset(){
    charged_genesis_probe(2027,false);
}

/// Falsifiable combination of TWO independently validated constraints:
/// paid genesis AND a real 12k -> 4k epoch change in ONE VM continuation.
#[test]
#[ignore = "one high-cost development seed under paid genesis + downshift"]
fn p2_charged_genesis_crosses_real_4k_downshift_with_b_once(){
    charged_genesis_probe(587,true);
}
fn charged_genesis_probe(protocol_seed:u64,require_downshift:bool){
    use ocee_world_kernel::{EventKind,ScheduledEvent};
    assert!([2027,587].contains(&protocol_seed));
    let mut w=boot_with_protocol_seed_budget(8,protocol_seed,12_000,
        s45_p2_scoped_result_wait(),s45_scoped_result_root());
    assert_eq!(w.state.step,4,"exactly four real genesis writes");
    let genesis_a=w.audit.iter().map(|r|
        r.result.gas_charged+r.result.vm_gas_charged).sum::<u64>();
    let available=w.state.nodes[&NodeId::A].gas_available;
    assert!(genesis_a>0 && genesis_a<12_000);
    assert_eq!(available+genesis_a,12_000,
        "no charged setup gas can be silently reset/refunded");
    assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,12_000);
    let genome_hash=s45_p2_scoped_result_wait().content_hash().unwrap();
    w.schedule_event(ScheduledEvent{
        due_step:8192,priority:0,sequence_no:0,
        kind:EventKind::ResourceChange{
            node:NodeId::A,gas_per_epoch:4_000
        }
    });
    let genesis_events=w.audit.len();
    let mut gas_refusals=0u64;
    let mut invalid=0u64;
    for _ in 0..14_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        if r.code==Code::Gas{gas_refusals+=1;}
        if matches!(r.code,Code::Denied|Code::InvalidCode){invalid+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let host=&w.state.organisms[&ORGANISM_ID];
    let finished=host.vm_continuation.as_ref()
        .is_some_and(|c|c.finished);
    let returned=host.last_return.clone();
    let success=finished&&returned==Some(Value::U32(1));
    let b=b_total(&w);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let mut remote=Vec::new();
    let mut result=Vec::new();
    for record in w.audit.iter().skip(genesis_events){
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&record.action
            else{continue};
        if record.result.code!=Code::Ok{continue;}
        let Ok(frame)=decoder.decode(bytes)else{continue};
        let id=u64::from_le_bytes(record.result.payload[..8]
            .try_into().unwrap());
        match frame.operation{
            Operation::RemoteEval if frame.body.len()==18=>remote.push(id),
            Operation::Result=>result.push(id),
            _=>(),
        }
    }
    let confirmed=w.audit.iter().skip(genesis_events).filter_map(
        |a|match &a.action{
            Some(Action::ConfirmResponseFor{request_id,..})
                if a.result.code==Code::Ok=>Some(*request_id),
            _=>None,
        }).collect::<Vec<_>>();
    let a_vm=w.audit.iter().skip(genesis_events)
        .map(|a|a.result.vm_gas_charged).sum::<u64>();
    let a_act=w.audit.iter().skip(genesis_events)
        .map(|a|a.result.gas_charged).sum::<u64>();
    let next_epoch=w.state.nodes[&NodeId::A].gas_per_epoch;
    println!(
        "P2_CHARGED_GENESIS seed={protocol_seed} delay=8 initial_epoch=12000 \
         genesis_a={genesis_a} initial_remaining={available} \
         success={success} finished={finished} return={returned:?} \
         B={b} remote_ids={remote:?} result_ids={result:?} \
         confirmed_remote={} confirmed_result={} \
         A_vm={a_vm} A_actions={a_act} gas_refusals={gas_refusals} \
         invalid={invalid} step={} final_epoch={next_epoch} \
         program_hash={genome_hash}",
        remote.iter().any(|id|confirmed.contains(id)),
        result.iter().any(|id|confirmed.contains(id)),w.state.step);
    assert_eq!(invalid,0);
    assert!(b<=24 && remote.len()<=1);
    assert!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count()<=1);
    assert!(w.state.guarded_restarts.is_empty());
    if w.state.step>=8193{
        assert_eq!(next_epoch,4_000);
    }else{
        assert_eq!(next_epoch,12_000);
    }
    // In the combined high-cost case, counting the configuration event
    // alone is insufficient. The organism must actually execute charged
    // VM instructions AFTER the 4k epoch became effective.
    let post_downshift_vm=w.audit.iter().filter(|r|
        r.step>=8192 && r.result.vm_gas_charged>0
    ).map(|r|r.result.vm_gas_charged).sum::<u64>();
    let post_downshift_ticks=w.audit.iter().filter(|r|
        r.step>=8192 && r.result.vm_gas_charged>0
    ).count();
    println!(
        "P2_CHARGED_DOWNSHIFT seed={protocol_seed} required={require_downshift} \
         event_step=8192 crossed={} post_vm={post_downshift_vm} \
         post_ticks={post_downshift_ticks} final_epoch={next_epoch} \
         completed={success} B={b} final_step={}",
        w.state.step>=8193,w.state.step);
    if require_downshift{
        assert!(w.state.step>=8193,
            "charged-genesis instance did not reach the scheduled cut");
        assert_eq!(next_epoch,4_000);
        assert!(post_downshift_vm>0 && post_downshift_ticks>0,
            "no actual VM progress under the new 4k epoch limit");
        assert!(success,
            "paid genesis and real 4k downshift must both preserve task liveness");
    }
    if success{
        assert_eq!(b,24);
        assert_eq!(remote.len(),1);
        assert!(confirmed.contains(&remote[0]));
        assert!(result.iter().any(|id|confirmed.contains(id)));
        let actual=u32::from_le_bytes(w.state.objects[
            "/self/results/p2-job0/value_le"].bytes[..4]
            .try_into().unwrap());
        let operands=w.state.objects[REMOTE_VALUES].bytes
            .chunks_exact(4)
            .map(|bytes|u32::from_le_bytes(bytes.try_into().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(actual,fold32(&operands).unwrap());
    }else{
        assert!(!w.state.objects.contains_key(
            "/self/results/p2-job0/value_le"));
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}

/// Independent *researcher-authored* local FOLD32 for exactly four little-
/// endian U32s. Uses ONLY generic VM operations: ByteAt, Add, Div, ConstU32.
/// No VM-specific Fold32 shortcut, no host-computed answer passed as input,
/// and no privileged protocol opcode. This benchmark is NOT organism learning.
fn local_fold4_vm_program()->Program{
    use ocee_organism_vm::{Block,Function,Instruction,Op,Param,Terminator,Type};
    let mut code=Vec::new();
    let mut reg=1u32;
    let mut emit=|op:Op|{
        let id=reg;
        reg+=1;
        code.push(Instruction{id,op});
        id
    };
    let zero=emit(Op::ConstU32(0));
    let mut sum=zero;
    for word in 0u32..4{
        let mut value=zero;
        // Reconstruct an arbitrary LE u32 by Horner's method in base 256.
        for byte in (0u32..4).rev(){
            if byte!=3 {
                for _ in 0..8{value=emit(Op::Add(value,value));}
            }
            let index=emit(Op::ConstU32(word*4+byte));
            let digit=emit(Op::ByteAt(0,index));
            value=emit(Op::Add(value,digit));
        }
        // rotate_left(word) = wrapping(v * 2^word) + (v >> (32-word)).
        // Only word 0..3 used. All operations are metered ordinary VM ops.
        let rotated=if word==0 {value} else{
            let mut low=value;
            for _ in 0..word{low=emit(Op::Add(low,low));}
            let divisor=emit(Op::ConstU32(1_u32<<(32-word)));
            let high=emit(Op::Div(value,divisor));
            emit(Op::Add(low,high))
        };
        sum=emit(Op::Add(sum,rotated));
    }
    let program=Program{
        format_version:1,
        entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,
            blocks:vec![Block{
                id:"entry".into(),
                params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:code,
                terminator:Terminator::Return{value:sum}
            }]
        }]
    };
    program.validate().expect("pure typed bounded local FOLD32");
    program
}

/// Marginal calculation-cost counterfactual at the EXACT operand bytes
/// actually generated by the paid-genesis S45 organism, not a toy input
/// chosen to make local arithmetic easier. This is not a whole-task paired
/// control, as the local program is deliberately researcher-supplied later.
#[test]
#[ignore = "targeted matched-operand local-vs-offload resource calibration"]
fn p2_matched_local_fold4_cost_after_real_paid_s45_task(){
    use ocee_organism_vm::run_isolated;
    let local=local_fold4_vm_program();
    let local_hash=local.content_hash().unwrap();
    let pure_cases=[
        [0_u32,0,0,0],
        [u32::MAX,u32::MAX,u32::MAX,u32::MAX],
        [0x8000_0000,0x7fff_ffff,0x8000_0001,1],
    ];
    for values in pure_cases{
        let bytes=values.iter().flat_map(|v|v.to_le_bytes())
            .collect::<Vec<_>>();
        let (out,gas)=run_isolated(&local,bytes,2000)
            .expect("generic local baseline must compute arbitrary U32s");
        assert_eq!(out,Value::U32(fold32(&values).unwrap()));
        assert!(gas>0 && gas<2000);
    }
    // A fully CHARGED 12k genesis, no top-up. The known development
    // instance 2027 was selected for inexpensive matched-input acquisition.
    let mut w=boot_with_protocol_seed_budget(8,2027,12_000,
        s45_p2_scoped_result_wait(),s45_scoped_result_root());
    let genesis_cost=w.audit.iter().map(|r|
        r.result.gas_charged+r.result.vm_gas_charged).sum::<u64>();
    assert_eq!(w.state.nodes[&NodeId::A].gas_available+genesis_cost,
        12_000,"real first-epoch charged genesis");
    let original_genome_hash=s45_p2_scoped_result_wait().content_hash().unwrap();
    let mut gas_refusals=0u64;
    for _ in 0..14_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode),
            "original organism VM must not trap");
        if r.code==Code::Gas{gas_refusals+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)));
    assert_eq!(b_total(&w),24);
    assert_eq!(w.state.service_events.iter()
        .filter(|e|e.b_gas_charged>0).count(),1);
    let remote_operands=w.state.objects.get(REMOTE_VALUES)
        .expect("real root wrote learned P1-derived fourth operand")
        .bytes.clone();
    assert_eq!(remote_operands.len(),16);
    let values=remote_operands.chunks_exact(4).map(|x|
        u32::from_le_bytes(x.try_into().unwrap())).collect::<Vec<_>>();
    assert_eq!(values.len(),4);
    let verified=fold32(&values).unwrap();
    let committed=u32::from_le_bytes(
        w.state.objects["/self/results/p2-job0/value_le"].bytes[..4]
        .try_into().unwrap());
    assert_eq!(committed,verified);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let mut remote_ids=Vec::new();
    let mut result_ids=Vec::new();
    let mut c_send_count=0usize;
    let mut c_send_bandwidth=0u64;
    for a in &w.audit{
        let Some(Action::Send{destination:NodeId::C,bytes,..})=&a.action
            else{continue};
        if a.result.code!=Code::Ok{continue;}
        c_send_count+=1;
        c_send_bandwidth+=a.result.bandwidth_charged;
        let Ok(frame)=decoder.decode(bytes)else{continue};
        let id=u64::from_le_bytes(a.result.payload[..8]
            .try_into().unwrap());
        match frame.operation{
            Operation::RemoteEval if frame.body.len()==18=>remote_ids.push(id),
            Operation::Result=>result_ids.push(id),
            _=>(),
        }
    }
    let confirmed=w.audit.iter().filter_map(|a|match &a.action{
        Some(Action::ConfirmResponseFor{request_id,..})
            if a.result.code==Code::Ok=>Some(*request_id),
        _=>None,
    }).collect::<Vec<_>>();
    assert_eq!(remote_ids.len(),1);
    assert!(confirmed.contains(&remote_ids[0]));
    assert!(result_ids.iter().any(|id|confirmed.contains(id)));
    let remote_a_vm=w.audit.iter()
        .map(|r|r.result.vm_gas_charged).sum::<u64>();
    let remote_a_actions=w.audit.iter()
        .map(|r|r.result.gas_charged).sum::<u64>();
    let remote_a_total=remote_a_vm+remote_a_actions;
    let remote_finish_step=w.state.step;
    let original_world_hash=w.state_hash();
    assert_eq!(original_world_hash,
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
    // Counterfactual branches from the exact already-generated operand
    // object. This action is issued by the external RESEARCHER, not
    // disguised as a causal decision of the original organism.
    let before_local=w.snapshot_json();
    let mut local_world=World::from_snapshot(&before_local).unwrap();
    let install=local_world.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:format!("/self/versions/{local_hash}"),
        expected_version:None,bytes:local.canonical_bytes()
    }));
    assert_eq!(install.code,Code::Ok,
        "real A must afford a charged local program install");
    let executed=local_world.tick(Some(Action::Exec{
        actor:ORGANISM_ID,program_hash:local_hash.clone(),
        input:remote_operands,
    }));
    assert_eq!(executed.code,Code::Ok,
        "real A must afford a charged isolated pure VM computation");
    let output:Value=serde_json::from_slice(&executed.payload).unwrap();
    assert_eq!(output,Value::U32(verified));
    assert_eq!(output,Value::U32(committed));
    assert_eq!(b_total(&local_world),24,
        "the local marginal counterfactual must NOT create another B charge");
    assert_eq!(local_world.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(1)),
        "researcher execution must not alter the original organism return");
    assert_eq!(original_world_hash,
        World::from_snapshot(&before_local).unwrap().state_hash());
    assert_eq!(local_world.state_hash(),
        World::from_snapshot(&local_world.snapshot_json()).unwrap().state_hash());
    let marginal_local_gas=install.gas_charged+
        executed.gas_charged;
    assert!(marginal_local_gas>0 && marginal_local_gas<12_000);
    println!(
        "P2_MATCHED_LOCAL seed=2027 delay=8 remote_success=true \
         original_program_hash={original_genome_hash} original_step={remote_finish_step} \
         original_A_vm={remote_a_vm} original_A_actions={remote_a_actions} \
         original_A_total={remote_a_total} original_B=24 \
         original_C_sends={c_send_count} original_C_send_bandwidth={c_send_bandwidth} \
         original_gas_refusals={gas_refusals} remote_id={} \
         local_program_hash={local_hash} local_bytes={} \
         local_install_A={} local_exec_A={} local_total_A={} \
         local_exec_step={} same_operand_count={} same_result={verified}",
        remote_ids[0],local.canonical_bytes().len(),
        install.gas_charged,executed.gas_charged,
        marginal_local_gas,local_world.state.step,values.len());
}
