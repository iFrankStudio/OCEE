

/// Common paid learning root and specialist capabilities; a RESEARCHER
/// intervention on /self/compute-route selects L or R at the normal
/// S45 root handover AFTER learning real fourth remote operand.
fn equal_origin_route_root(local_hash:&str)->Program{
    use ocee_organism_vm::{Block,Instruction,Op,Param,Terminator,Type,WorldCall};
    fn lit(v:&[u8])->Op{Op::ConstBytes{hex:v.iter().map(|b|format!("{b:02x}")).collect()}}
    fn i(id:u32,op:Op)->Instruction{Instruction{id,op}}
    fn p(id:u32,ty:Type)->Param{Param{id,ty}}
    fn b(id:&str,params:Vec<Param>,ins:Vec<Instruction>,term:Terminator)->Block{
        Block{id:id.into(),params,instructions:ins,terminator:term}
    }
    fn branch(c:u32,t:&str,ta:Vec<u32>,f:&str,fa:Vec<u32>)->Terminator{
        Terminator::Branch{condition:c,if_true:t.into(),true_args:ta,
            if_false:f.into(),false_args:fa}
    }
    fn y(call:WorldCall,args:Vec<u32>,next:&str,carry:Vec<u32>)->Terminator{
        Terminator::Yield{call,args,next:next.into(),next_args:carry}
    }
    let mut root=s45_scoped_result_root();
    let f=&mut root.functions[0];
    let sw=f.blocks.iter_mut().find(|b|b.id=="switch_active")
        .expect("original S40 paid switch");
    assert_eq!(sw.params[0].id,700);
    let mut remote=sw.clone();
    remote.id="equal_remote_switch".into();
    // switch_active is ALSO used for the original P1 handover.
    // Only divert the actual final P2 target, preserving the early
    // common learning phase in both arms.
    let p2_hash=s45_p2_scoped_result_wait().content_hash().unwrap();
    sw.instructions=vec![
        i(17100,lit(p2_hash.as_bytes())),
        i(17101,Op::EqBytes(700,17100))
    ];
    sw.terminator=branch(17101,"equal_route_read",vec![700],
        "equal_remote_switch",vec![700]);
    f.blocks.extend([
        remote,
        b("equal_route_read",vec![p(700,Type::Bytes)],vec![
            i(17102,lit(b"/self/compute-route"))
        ],y(WorldCall::Read,vec![17102],"equal_route_reply",vec![700])),
        b("equal_route_reply",vec![p(700,Type::Bytes),p(17110,Type::Bytes)],vec![
            i(17111,lit(b"code")),i(17112,Op::JsonFieldString(17110,17111)),
            i(17113,lit(b"Ok")),i(17114,Op::EqBytes(17112,17113))
        ],branch(17114,"equal_route_decode",vec![700,17110],"failed",vec![])),
        b("equal_route_decode",vec![p(700,Type::Bytes),p(17120,Type::Bytes)],vec![
            i(17121,lit(b"payload")),i(17122,Op::JsonFieldBytes(17120,17121)),
            i(17123,lit(b"L")),i(17124,Op::EqBytes(17122,17123)),
        ],branch(17124,"equal_local_read",vec![],
            "equal_route_remote_gate",vec![700,17122])),
        b("equal_route_remote_gate",vec![p(700,Type::Bytes),p(17130,Type::Bytes)],vec![
            i(17131,lit(b"R")),i(17132,Op::EqBytes(17130,17131)),
        ],branch(17132,"equal_remote_switch",vec![700],"failed",vec![])),
        b("equal_local_read",vec![],vec![i(17201,lit(REMOTE_VALUES.as_bytes()))],
            y(WorldCall::Read,vec![17201],"equal_local_read_reply",vec![])),
        b("equal_local_read_reply",vec![p(17210,Type::Bytes)],vec![
            i(17211,lit(b"code")),i(17212,Op::JsonFieldString(17210,17211)),
            i(17213,lit(b"Ok")),i(17214,Op::EqBytes(17212,17213))
        ],branch(17214,"equal_local_exec",vec![17210],"failed",vec![])),
        b("equal_local_exec",vec![p(17220,Type::Bytes)],vec![
            i(17221,lit(b"payload")),i(17222,Op::JsonFieldBytes(17220,17221)),
            i(17223,lit(local_hash.as_bytes())),
        ],y(WorldCall::Exec,vec![17223,17222],"equal_local_exec_reply",vec![])),
        b("equal_local_exec_reply",vec![p(17300,Type::Bytes)],vec![
            i(17301,lit(b"code")),i(17302,Op::JsonFieldString(17300,17301)),
            i(17303,lit(b"Ok")),i(17304,Op::EqBytes(17302,17303))
        ],branch(17304,"equal_local_pack",vec![17300],"failed",vec![])),
        b("equal_local_pack",vec![p(17310,Type::Bytes)],vec![
            i(17311,lit(b"payload")),i(17312,Op::JsonFieldBytes(17310,17311)),
            i(17313,lit(b"U32")),i(17314,Op::JsonFieldU32(17312,17313)),
            i(17315,Op::ConstU32(65536)),i(17316,Op::Mod(17314,17315)),
            i(17317,Op::Div(17314,17315)),i(17318,Op::PackU16Le(17316)),
            i(17319,Op::PackU16Le(17317)),i(17320,Op::Concat(17318,17319)),
            i(17321,lit(b"/self/results/p2-job0/value_le")),
            i(17322,Op::ConstU32(u32::MAX))
        ],y(WorldCall::Write,vec![17321,17320,17322],
            "equal_local_saved",vec![])),
        b("equal_local_saved",vec![p(17400,Type::Bytes)],vec![
            i(17401,lit(b"code")),i(17402,Op::JsonFieldString(17400,17401)),
            i(17403,lit(b"Ok")),i(17404,Op::EqBytes(17402,17403))
        ],branch(17404,"equal_local_done",vec![],"failed",vec![])),
        b("equal_local_done",vec![],vec![i(17410,Op::ConstU32(1))],
            Terminator::Return{value:17410}),
    ]);
    root.validate().expect("typed common A-only/A+B routed root");
    root
}

/// Separate native CI job per route, same initial snapshot hash and
/// initial program hashes. Neither route is the organism's own choice.
#[test]
#[ignore = "explicit same-snapshot A-only vs A+B full-task pair"]
fn p2_equal_origin_researcher_route_full_task_pair(){
    let arm=std::env::var("OCEE_P2_PAIR_ROUTE").expect("matrix route");
    assert!(arm=="L" || arm=="R");
    let local=local_fold4_vm_program();
    let local_hash=local.content_hash().unwrap();
    let root=equal_origin_route_root(&local_hash);
    let root_hash=root.content_hash().unwrap();
    let p2=s45_p2_scoped_result_wait();
    let p2_hash=p2.content_hash().unwrap();
    let mut base=boot_with_protocol_seed_budget(8,2027,12_000,p2,root);
    let install=base.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:format!("/self/versions/{local_hash}"),
        expected_version:None,bytes:local.canonical_bytes()
    }));
    assert_eq!(install.code,Code::Ok);
    let genesis=base.audit.iter().map(|r|
        r.result.gas_charged+r.result.vm_gas_charged).sum::<u64>();
    let remaining=base.state.nodes[&NodeId::A].gas_available;
    assert_eq!(genesis+remaining,12_000);
    assert_eq!(base.state.step,5);
    let before_hash=base.state_hash();
    let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
    assert_eq!(w.state_hash(),before_hash);
    let route=w.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:"/self/compute-route".into(),
        expected_version:None,bytes:arm.as_bytes().to_vec()
    }));
    assert_eq!(route.code,Code::Ok);
    assert_eq!(route.gas_charged,3);
    let mut gas_refusals=0u64;
    let mut invalid=0u64;
    for _ in 0..14_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        if r.code==Code::Gas{gas_refusals+=1;}
        if matches!(r.code,Code::InvalidCode|Code::Denied){invalid+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let host=&w.state.organisms[&ORGANISM_ID];
    let finished=host.vm_continuation.as_ref().is_some_and(|c|c.finished);
    let ret=host.last_return.clone();
    let success=finished&&ret==Some(Value::U32(1));
    let a_vm=w.audit.iter().map(|r|r.result.vm_gas_charged).sum::<u64>();
    let a_actions=w.audit.iter().map(|r|r.result.gas_charged).sum::<u64>();
    let a_total=a_vm+a_actions;
    let b=b_total(&w);
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    let mut c_sends=0usize;
    let mut bandwidth=0u64;
    let mut remote_ids=Vec::<u64>::new();
    let mut result_ids=Vec::<u64>::new();
    let mut local_exec=Vec::<u64>::new();
    for record in &w.audit{
        match &record.action{
            Some(Action::Send{destination:NodeId::C,bytes,..})
                if record.result.code==Code::Ok=>{
                c_sends+=1;bandwidth+=record.result.bandwidth_charged;
                if let Ok(frame)=decoder.decode(bytes){
                    let id=u64::from_le_bytes(record.result.payload[..8]
                        .try_into().unwrap());
                    match frame.operation{
                        Operation::RemoteEval if frame.body.len()==18=>remote_ids.push(id),
                        Operation::Result=>result_ids.push(id),
                        _=>()
                    }
                }
            },
            Some(Action::Exec{program_hash,input,..})
                if program_hash==&local_hash && record.result.code==Code::Ok=>{
                assert_eq!(input.len(),16);
                local_exec.push(record.result.gas_charged)
            },
            _=>()
        }
    }
    let local_exec_gas=w.audit.iter().filter_map(|r|match &r.action{
        Some(Action::Exec{program_hash,..}) if program_hash==&local_hash
            && r.result.code==Code::Gas=>Some((r.step,r.result.gas_charged)),
        _=>None
    }).collect::<Vec<_>>();
    let failed_local_attempts=w.audit.iter().filter_map(|r|match &r.action{
        Some(Action::Exec{program_hash,..}) if program_hash==&local_hash
            && r.result.code!=Code::Ok && r.result.code!=Code::Gas=>
                Some((r.step,r.result.code)),
        _=>None
    }).collect::<Vec<_>>();
    let confirmed=w.audit.iter().filter_map(|r|match &r.action{
        Some(Action::ConfirmResponseFor{request_id,..})
            if r.result.code==Code::Ok=>Some(*request_id),
        _=>None
    }).collect::<Vec<_>>();
    let bytes=w.state.objects.get(REMOTE_VALUES)
        .expect("common root computed fourth operand").bytes.clone();
    assert_eq!(bytes.len(),16);
    let values=bytes.chunks_exact(4).map(|c|
        u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>();
    let expected=fold32(&values).unwrap();
    let output=w.state.objects.get("/self/results/p2-job0/value_le")
        .map(|obj|{
            assert_eq!(obj.bytes.len(),4);
            u32::from_le_bytes(obj.bytes[..4].try_into().unwrap())
        });
    println!(
        "P2_EQUAL_ORIGIN arm={arm} success={success} finished={finished} \\
         return={ret:?} prehash={before_hash} root_hash={root_hash} \\
         p2_hash={p2_hash} local_hash={local_hash} \\
         genesis_A={genesis} route_A={} remaining={remaining} \\
         A_vm={a_vm} A_actions={a_actions} A_total={a_total} B={b} \\
         C_sends={c_sends} C_send_bandwidth={bandwidth} \\
         remote_ids={remote_ids:?} result_ids={result_ids:?} \\
         local_exec={local_exec:?} local_exec_gas={local_exec_gas:?} \\
         local_exec_bad={failed_local_attempts:?} gas_refusals={gas_refusals} \\
         invalid={invalid} final_step={} output={output:?} expected={expected}",
        route.gas_charged,w.state.step);
    assert_eq!(invalid,0);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(success,"full task must succeed in both fixed-route arms");
    assert_eq!(output,Some(expected));
    if arm=="L"{
        assert_eq!(b,0);
        assert_eq!(c_sends,0);
        assert!(remote_ids.is_empty() && result_ids.is_empty());
        assert_eq!(local_exec,vec![165]);
        assert!(confirmed.is_empty());
    }else{
        assert_eq!(b,24);
        assert_eq!(w.state.service_events.iter()
            .filter(|event|event.b_gas_charged>0).count(),1);
        assert_eq!(remote_ids.len(),1);
        assert!(confirmed.contains(&remote_ids[0]));
        assert!(result_ids.iter().any(|id|confirmed.contains(id)));
        assert!(local_exec.is_empty());
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}


/// Follow-up to the paid L/R pair: the ACTIVE VM attempts its actually
/// installed local tool and selects the P2 service ONLY after an observed
/// NotFound response. The investigator never writes a route byte.
/// This is fixed researcher-authored availability fallback, NOT a learned
/// cost policy or autonomous creation of a tool.
fn p2_feedback_availability_route_root(local_hash:&str)->Program{
    use ocee_organism_vm::{Block,Instruction,Op,Param,Terminator,Type};
    fn lit(v:&[u8])->Op{
        Op::ConstBytes{hex:v.iter().map(|b|format!("{b:02x}")).collect()}
    }
    let mut root=equal_origin_route_root(local_hash);
    let f=&mut root.functions[0];
    let sw=f.blocks.iter_mut().find(|b|b.id=="switch_active").unwrap();
    // P1 still hands over to its ordinary specialist. Only P2 tries A first.
    sw.terminator=Terminator::Branch{
        condition:17101,if_true:"equal_local_read".into(),true_args:vec![],
        if_false:"equal_remote_switch".into(),false_args:vec![700]
    };
    // No investigator route object is consulted; remove the unreachable
    // route reader and gates instead of leaking another hidden permission.
    f.blocks.retain(|b|!matches!(b.id.as_str(),
        "equal_route_read"|"equal_route_reply"|
        "equal_route_decode"|"equal_route_remote_gate"));
    let exec_reply=f.blocks.iter_mut().find(|b|
        b.id=="equal_local_exec_reply").unwrap();
    exec_reply.terminator=Terminator::Branch{
        condition:17304,if_true:"equal_local_pack".into(),
        true_args:vec![17300],if_false:"availability_missing_gate".into(),
        false_args:vec![17300]
    };
    let p2_hash=s45_p2_scoped_result_wait().content_hash().unwrap();
    f.blocks.push(Block{
        id:"availability_missing_gate".into(),
        params:vec![Param{id:17500,ty:Type::Bytes}],
        instructions:vec![
            Instruction{id:17501,op:lit(b"code")},
            Instruction{id:17502,op:Op::JsonFieldString(17500,17501)},
            Instruction{id:17503,op:lit(b"NotFound")},
            Instruction{id:17504,op:Op::EqBytes(17502,17503)},
            Instruction{id:17505,op:lit(p2_hash.as_bytes())}
        ],
        terminator:Terminator::Branch{
            condition:17504,if_true:"equal_remote_switch".into(),
            true_args:vec![17505],if_false:"availability_gas_gate".into(),
            false_args:vec![17500]
        }
    });
    // The native red run #44998024761 proved that this real EXEC can
    // debit 85 A gas and return Gas at step 41, just before the epoch
    // replenishment. Gas means temporary budget pressure, NOT a
    // missing algorithm. Keep the same local route and retry at most 8
    // times; each attempt remains an ordinary paid world Exec action.
    // In particular, Gas is NEVER treated as NotFound/remote consent.
    f.blocks.push(Block{
        id:"availability_gas_gate".into(),
        params:vec![Param{id:17510,ty:Type::Bytes}],
        instructions:vec![
            Instruction{id:17511,op:lit(b"code")},
            Instruction{id:17512,op:Op::JsonFieldString(17510,17511)},
            Instruction{id:17513,op:lit(b"Gas")},
            Instruction{id:17514,op:Op::EqBytes(17512,17513)}
        ],
        terminator:Terminator::Branch{
            condition:17514,if_true:"availability_exec_retry".into(),
            true_args:vec![],if_false:"failed".into(),false_args:vec![]
        }
    });
    f.blocks.push(Block{
        id:"availability_exec_retry".into(),params:vec![],instructions:vec![],
        terminator:Terminator::RepeatBounded{
            limit:8,body:"equal_local_read".into(),body_args:vec![],
            done:"failed".into(),done_args:vec![]
        }
    });
    root.validate().expect("finite typed VM feedback-routed root");
    root
}

/// Two bounded real-world runs: local executable genuinely present or
/// genuinely absent at paid genesis. They are NOT equal-initial-capability
/// cost controls; they test an organism-controlled branch on actual EXEC
/// feedback (Ok vs NotFound), not researcher selection of L/R.
/// CI must inspect both full task results; safety green alone is not enough.
#[test]
#[ignore = "charged VM choice from actual local EXEC availability; expensive"]
fn p2_feedback_route_from_real_exec_availability(){
    let condition=std::env::var("OCEE_P2_AVAILABILITY").expect("availability");
    assert!(condition=="PRESENT"||condition=="ABSENT");
    let local=local_fold4_vm_program();
    let local_hash=local.content_hash().unwrap();
    let root=p2_feedback_availability_route_root(&local_hash);
    let root_hash=root.content_hash().unwrap();
    let p2=s45_p2_scoped_result_wait();
    let p2_hash=p2.content_hash().unwrap();
    let mut w=boot_with_protocol_seed_budget(8,2027,12_000,p2,root);
    if condition=="PRESENT"{
        let r=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:format!("/self/versions/{local_hash}"),
            expected_version:None,bytes:local.canonical_bytes()
        }));
        assert_eq!(r.code,Code::Ok);
    }
    let genesis=w.audit.iter().map(|r|
        r.result.gas_charged+r.result.vm_gas_charged).sum::<u64>();
    assert_eq!(genesis+w.state.nodes[&NodeId::A].gas_available,12_000);
    let prehash=w.state_hash();
    assert_eq!(prehash,World::from_snapshot(&w.snapshot_json())
        .unwrap().state_hash());
    let mut gas_refusals=0u64;
    let mut invalid=0u64;
    for _ in 0..14_000{
        let r=w.tick_autonomous(ORGANISM_ID);
        if r.code==Code::Gas{gas_refusals+=1;}
        if matches!(r.code,Code::InvalidCode|Code::Denied){invalid+=1;}
        if w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished){break;}
    }
    let host=&w.state.organisms[&ORGANISM_ID];
    let finished=host.vm_continuation.as_ref().is_some_and(|c|c.finished);
    let success=finished&&host.last_return==Some(Value::U32(1));
    let a_vm=w.audit.iter().map(|r|r.result.vm_gas_charged).sum::<u64>();
    let a_actions=w.audit.iter().map(|r|r.result.gas_charged).sum::<u64>();
    let b=b_total(&w);
    let mut exec_ok=0usize;
    let mut exec_not_found=0usize;
    let mut c_sends=0usize;
    let mut remote_ids=Vec::<u64>::new();
    let mut result_ids=Vec::<u64>::new();
    let decoder=&w.state.protocol_service.as_ref().unwrap().protocol;
    for r in &w.audit{
        match &r.action{
            Some(Action::Exec{program_hash,input,..}) if program_hash==&local_hash=>{
                assert_eq!(input.len(),16);
                if r.result.code==Code::Ok{exec_ok+=1;}
                if r.result.code==Code::NotFound{exec_not_found+=1;}
            },
            Some(Action::Send{destination:NodeId::C,bytes,..})
                if r.result.code==Code::Ok=>{
                c_sends+=1;
                if let Ok(frame)=decoder.decode(bytes){
                    let id=u64::from_le_bytes(r.result.payload[..8].try_into().unwrap());
                    match frame.operation{
                        Operation::RemoteEval if frame.body.len()==18=>
                            remote_ids.push(id),
                        Operation::Result=>result_ids.push(id),
                        _=>()
                    }
                }
            },
            _=>()
        }
    }
    let confirmed=w.audit.iter().filter_map(|r|match &r.action{
        Some(Action::ConfirmResponseFor{request_id,..})
            if r.result.code==Code::Ok=>Some(*request_id),
        _=>None
    }).collect::<Vec<_>>();
    let bytes=&w.state.objects.get(REMOTE_VALUES)
        .expect("common root generated actual fourth operand").bytes;
    assert_eq!(bytes.len(),16);
    let values=bytes.chunks_exact(4).map(|c|
        u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>();
    let expected=fold32(&values).unwrap();
    let observed=w.state.objects.get("/self/results/p2-job0/value_le")
        .map(|o|u32::from_le_bytes(o.bytes[..4].try_into().unwrap()));
    println!(
        "P2_FEEDBACK_ROUTE condition={condition} success={success} \\
         genesis_A={genesis} prehash={prehash} root_hash={root_hash} \\
         p2_hash={p2_hash} local_hash={local_hash} A_vm={a_vm} \\
         A_actions={a_actions} A_total={} B={b} C_sends={c_sends} \\
         exec_ok={exec_ok} exec_not_found={exec_not_found} \\
         remote_ids={remote_ids:?} result_ids={result_ids:?} \\
         confirmed_ids={confirmed:?} gas_refusals={gas_refusals} \\
         step={} observed={observed:?} expected={expected}",
        a_vm+a_actions,w.state.step);
    if !success {
        println!("P2_FEEDBACK_FAILURE_DIAG condition={condition} objects={} \
            remote_values_present={} root_hash={root_hash}",
            w.state.objects.len(),w.state.objects.contains_key(REMOTE_VALUES));
        for r in w.audit.iter().rev().filter(|r|r.action.is_some()).take(18){
            let action=format!("{:?}",r.action);
            println!("P2_FEEDBACK_AUDIT step={} code={:?} gas={} vm_gas={} action={}",
                r.step,r.result.code,r.result.gas_charged,
                r.result.vm_gas_charged,action.chars().take(180).collect::<String>());
        }
    }
    assert_eq!(invalid,0);
    assert!(w.state.guarded_restarts.is_empty());
    assert!(success,"actual full task, not just safe failure, must complete");
    assert_eq!(observed,Some(expected));
    if condition=="PRESENT"{
        assert_eq!(exec_ok,1);
        assert_eq!(exec_not_found,0);
        assert_eq!(c_sends,0);
        assert_eq!(b,0);
        assert!(confirmed.is_empty());
    }else{
        assert_eq!(exec_ok,0);
        assert_eq!(exec_not_found,1);
        assert_eq!(b,24);
        assert!(c_sends>0);
        assert_eq!(remote_ids.len(),1);
        assert!(confirmed.contains(&remote_ids[0]));
        assert!(result_ids.iter().any(|id|confirmed.contains(id)));
        assert_eq!(w.state.service_events.iter()
            .filter(|e|e.b_gas_charged>0).count(),1);
    }
    assert_eq!(w.state_hash(),
        World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
}
