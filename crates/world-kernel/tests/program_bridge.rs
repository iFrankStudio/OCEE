//! P2 integration acceptance: program lifecycle + autonomous tick, not learning tests.
use ocee_organism_vm::{
    Block, Function, Instruction, Literal, Op, Param, Program, Terminator, Type, WorldCall,
};
use ocee_world_kernel::{Action, Code, Config, NodeId, World, ORGANISM_ID};

fn base_program()->Program {
    Program{
        format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,
            blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![Instruction{id:1,op:Op::ConstU32(7)}],
                terminator:Terminator::Return{value:1},
            }]
        }]
    }
}
fn store(world:&mut World,p:&Program) -> String {
    let hash=p.content_hash().expect("program valid");
    let r=world.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),
        expected_version:None,bytes:p.canonical_bytes(),
    }));
    assert_eq!(r.code,Code::Ok);
    hash
}
fn select(world:&mut World,hash:&str,expected_version:Option<u64>)->Code {
    world.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:"/self/active".into(),
        expected_version,bytes:hash.as_bytes().to_vec(),
    })).code
}

#[test]
fn candidate_is_immutable_and_active_switch_can_rollback() {
    let mut w=World::new(Config::default());
    let original=base_program();
    let h0=store(&mut w,&original);
    let changed=original.mutate_literal("entry",1,Literal::U32(19)).unwrap();
    let h1=store(&mut w,&changed);
    assert_ne!(h0,h1);
    assert_eq!(select(&mut w,&h0,None),Code::Ok);
    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(h0.as_str()));
    assert_eq!(select(&mut w,&h1,Some(0)),Code::Ok);
    assert_eq!(select(&mut w,&h0,Some(0)),Code::Conflict);
    assert_eq!(select(&mut w,&h0,Some(1)),Code::Ok);
    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(h0.as_str()));
    let reused=w.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:format!("/self/versions/{h0}"),
        expected_version:Some(0),bytes:original.canonical_bytes(),
    }));
    assert_eq!(reused.code,Code::Conflict); // no mutation of historical program
    assert_eq!(w.state.objects[&format!("/self/versions/{h0}")].version,0);
}

#[test]
fn autonomous_tick_emits_action_then_resumes_with_feedback() {
    let p=Program{format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,
            blocks:vec![
                Block{
                    id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:1,op:Op::ConstBytes{hex:"abcd".into()}}],
                    terminator:Terminator::Yield{
                        call:WorldCall::Send,args:vec![1],
                        next:"after".into(),next_args:vec![],
                    },
                },
                Block{
                    id:"after".into(),params:vec![Param{id:10,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:11,op:Op::Len(10)}],
                    terminator:Terminator::Return{value:11},
                },
            ],
        }]
    };
    let mut w=World::new(Config::default());
    let hash=store(&mut w,&p);
    assert_eq!(select(&mut w,&hash,None),Code::Ok);
    let first=w.tick_autonomous(ORGANISM_ID);
    assert_eq!(first.code,Code::Ok);
    assert_eq!(first.vm_gas_charged,3); // byte literal (2) + YIELD (1)
    assert_eq!(w.state.pending_deliveries.len(),1);
    assert_eq!(w.state.pending_deliveries[0].destination,NodeId::C);
    let snapshot=w.snapshot_json();
    let mut restored=World::from_snapshot(&snapshot).unwrap();
    let second=w.tick_autonomous(ORGANISM_ID);
    let second_again=restored.tick_autonomous(ORGANISM_ID);
    assert_eq!(second,second_again);
    assert_eq!(w.state_hash(),restored.state_hash());
    assert_eq!(second.vm_gas_charged,2); // LEN + RETURN
    assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap().finished);
    assert_eq!(w.tick_autonomous(ORGANISM_ID).code,Code::Empty);
}

#[test]
fn exec_accepts_pure_candidate_but_rejects_world_side_effects() {
    let mut w=World::new(Config::default());
    let pure=base_program();
    let hash=store(&mut w,&pure);
    let response=w.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:hash,input:vec![]}));
    assert_eq!(response.code,Code::Ok);
    assert_eq!(response.gas_charged,2);
    let returned:ocee_organism_vm::Value=serde_json::from_slice(&response.payload).unwrap();
    assert_eq!(returned,ocee_organism_vm::Value::U32(7));

    let side_effect=Program{format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,
            blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![],
                    terminator:Terminator::Yield{
                        call:WorldCall::Send,args:vec![0],
                        next:"done".into(),next_args:vec![]}},
                Block{id:"done".into(),params:vec![Param{id:1,ty:Type::Bytes}],
                    instructions:vec![],terminator:Terminator::Return{value:1}},
            ]
        }]
    };
    let hash=store(&mut w,&side_effect);
    let response=w.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:hash,input:vec![]}));
    assert_eq!(response.code,Code::IsolatedSideEffect);
    assert_eq!(response.gas_charged,1);
    assert!(w.state.pending_deliveries.is_empty());
}


#[test]
fn organism_program_can_create_and_activate_a_candidate_using_world_calls() {
    // A deliberately prearranged candidate is embedded as test data.
    // This verifies the self-edit *mechanism*, not spontaneous invention.
    fn hex(bytes:&[u8])->String {
        bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()
    }
    let candidate=base_program().mutate_literal("entry",1,Literal::U32(42)).unwrap();
    let hash=candidate.content_hash().unwrap();
    let key_prefix="/self/versions/".as_bytes();
    let p=Program {
        format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,
            blocks:vec![
                Block{id:"entry".into(),
                    params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![
                        Instruction{id:1,op:Op::ConstBytes{hex:hex(&candidate.canonical_bytes())}},
                        Instruction{id:2,op:Op::ConstBytes{hex:hex(b"OCEE-PROGRAM-V1\0")}},
                        Instruction{id:3,op:Op::Concat(2,1)},
                        Instruction{id:4,op:Op::Sha256(3)},
                        Instruction{id:5,op:Op::HexEncode(4)},
                        Instruction{id:6,op:Op::ConstBytes{hex:hex(key_prefix)}},
                        Instruction{id:7,op:Op::Concat(6,5)},
                        Instruction{id:8,op:Op::ConstU32(u32::MAX)},
                    ],
                    terminator:Terminator::Yield{call:WorldCall::Write,
                        args:vec![7,1,8],next:"activate".into(),next_args:vec![5]},
                },
                Block{id:"activate".into(),
                    params:vec![Param{id:10,ty:Type::Bytes},Param{id:11,ty:Type::Bytes}],
                    instructions:vec![
                        Instruction{id:12,op:Op::ConstBytes{hex:hex(b"/self/active")}},
                        Instruction{id:13,op:Op::ConstU32(0)}, // /self/active exists at version 0
                    ],
                    terminator:Terminator::Yield{call:WorldCall::Write,
                        args:vec![12,10,13],next:"done".into(),next_args:vec![]},
                },
                Block{id:"done".into(),
                    params:vec![Param{id:20,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:21,op:Op::ConstU32(1)}],
                    terminator:Terminator::Return{value:21},
                },
            ],
        }],
    };
    let mut world=World::new(Config::default());
    let parent=store(&mut world,&p);
    assert_eq!(select(&mut world,&parent,None),Code::Ok);
    assert_eq!(world.tick_autonomous(ORGANISM_ID).code,Code::Ok);
    assert!(world.state.objects.contains_key(&format!("/self/versions/{hash}")));
    assert_eq!(world.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),
        Some(parent.as_str()));
    assert_eq!(world.tick_autonomous(ORGANISM_ID).code,Code::Ok);
    assert_eq!(world.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),
        Some(hash.as_str()));
    assert!(world.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
    let resumed=world.tick_autonomous(ORGANISM_ID);
    assert_eq!(resumed.code,Code::Ok);
    assert_eq!(resumed.vm_gas_charged,2);
    assert_eq!(world.state.organisms[&ORGANISM_ID].last_return,
        Some(ocee_organism_vm::Value::U32(42)));
    // Independent functional check of adopted candidate, not just its content hash.
    let evaluated=world.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:hash,input:vec![]}));
    assert_eq!(evaluated.code,Code::Ok);
    assert_eq!(serde_json::from_slice::<ocee_organism_vm::Value>(&evaluated.payload).unwrap(),
        ocee_organism_vm::Value::U32(42));
}


#[test]
fn isolated_exec_can_read_authorized_snapshot_but_cannot_mutate_it() {
    let mut world=World::new(Config::default());
    assert_eq!(world.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:"/self/n".into(),expected_version:None,bytes:vec![1,2,3],
    })).code,Code::Ok);
    let program=Program{format_version:1,entry_function:"main".into(),functions:vec![
        Function{name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![
            Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![Instruction{id:1,op:Op::ConstBytes{
                    hex:"2f73656c662f6e".into(), // /self/n
                }}],
                terminator:Terminator::Yield{call:WorldCall::Read,args:vec![1],
                    next:"after".into(),next_args:vec![]}},
            Block{id:"after".into(),params:vec![Param{id:2,ty:Type::Bytes}],
                instructions:vec![Instruction{id:3,op:Op::Len(2)}],
                terminator:Terminator::Return{value:3}},
        ]}]
    };
    let hash=store(&mut world,&program);
    let before=world.state.objects.clone();
    let result=world.tick(Some(Action::Exec{actor:ORGANISM_ID,program_hash:hash,input:vec![]}));
    assert_eq!(result.code,Code::Ok);
    assert!(result.gas_charged>4); // VM and snapshot read both charged
    let observed:ocee_organism_vm::Value=serde_json::from_slice(&result.payload).unwrap();
    if let ocee_organism_vm::Value::U32(length)=observed {
        assert!(length>3); // serialized ActionResult includes the actual three bytes
    }else{panic!("unexpected return value");}
    assert_eq!(world.state.objects,before);
    assert!(world.state.pending_deliveries.is_empty());
}


// B34l: this is a feedback contract test, not a learned policy.
// Same real Read intent, same paid result, only the explicit ABI differs.
#[test]
fn s29_metered_read_feedback_native(){
    use ocee_organism_vm::Value;
    let cases=[
        (WorldCall::ReadMetered,b"/self/metered-fixture".as_slice(),Code::Ok,0u8),
        (WorldCall::ReadMetered,b"/self/metered-missing".as_slice(),Code::NotFound,2),
        (WorldCall::ReadMetered,b"\xff".as_slice(),Code::BadRequest,8),
        (WorldCall::ReadBinary,b"/self/metered-fixture".as_slice(),Code::Ok,0),
        (WorldCall::ReadBinary,b"/self/metered-missing".as_slice(),Code::NotFound,2),
        (WorldCall::Read,b"/self/metered-fixture".as_slice(),Code::Ok,0),
    ];
    let mut comparable=Vec::new();
    for (call,key,code,tag) in cases{
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![
            Function{name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:1,op:Op::ConstBytes{hex:key.iter().map(|v|format!("{v:02x}")).collect::<String>()}}],
                    terminator:Terminator::Yield{call,args:vec![1],next:"done".into(),next_args:vec![]}},
                Block{id:"done".into(),params:vec![Param{id:2,ty:Type::Bytes}],instructions:vec![],terminator:Terminator::Return{value:2}},
            ]}
        ]};
        let mut w=World::new(Config::default());
        let payload=vec![0,255,1,128,7];
        assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key:"/self/metered-fixture".into(),bytes:payload.clone(),expected_version:None})).code,Code::Ok);
        let hash=store(&mut w,&p);
        assert_eq!(select(&mut w,&hash,None),Code::Ok);
        let before=w.state.nodes[&NodeId::A].gas_available;
        let r=w.tick_autonomous(ORGANISM_ID);
        assert_eq!(r.code,code);assert_eq!(r.a_credited,0);
        assert_eq!(before-w.state.nodes[&NodeId::A].gas_available,r.gas_charged+r.vm_gas_charged);
        if code==Code::Ok{assert_eq!(r.payload,payload);comparable.push((r.gas_charged,r.vm_gas_charged));}
        else{assert!(r.payload.is_empty());}
        let mut expected=vec![tag];
        if call==WorldCall::ReadMetered{
            expected.extend_from_slice(&r.gas_charged.to_le_bytes());
            expected.extend_from_slice(&r.vm_gas_charged.to_le_bytes());
        }
        if code==Code::Ok{expected.extend_from_slice(&payload);}
        if call==WorldCall::Read{expected=serde_json::to_vec(&r).unwrap();}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        assert_eq!(w.tick_autonomous(ORGANISM_ID),replay.tick_autonomous(ORGANISM_ID));
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(expected.clone())));
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        println!("S29_METERED_READ call={call:?} code={code:?} action_A={} vm_A={} feedback_B={} replay=true",r.gas_charged,r.vm_gas_charged,expected.len());
    }
    assert_eq!(comparable.len(),3);
    assert!(comparable.windows(2).all(|pair|pair[0]==pair[1]));
}
