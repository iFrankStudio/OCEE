

// DEV S29: This researcher-supplied *policy graph* embeds NO candidate
// program hashes. It discovers candidates only from real, paid, actor-owned
// kernel Read metadata, and treats paid GC feedback as the safety authority.
// One page, at most eight tries. Not endogenous goal creation or general GC.
fn catalog_discovery_root()->Program {
    let params=||vec![
        Param{id:1,ty:Type::Bytes},
        Param{id:2,ty:Type::U32},
        Param{id:3,ty:Type::U32}
    ];
    let feedback_params=||vec![
        Param{id:1,ty:Type::Bytes},
        Param{id:2,ty:Type::U32},
        Param{id:3,ty:Type::U32},
        Param{id:4,ty:Type::Bytes}
    ];
    let code_match=|feedback:u32,expected:&[u8]|vec![
        Instruction{id:20,op:lit(b"code")},
        Instruction{id:21,op:Op::JsonFieldString(feedback,20)},
        Instruction{id:22,op:lit(expected)},
        Instruction{id:23,op:Op::EqBytes(21,22)}
    ];
    let f=Function {
        name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,
        blocks:vec![
            Block{
                id:"entry".into(),
                params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![Instruction{
                    id:1,op:lit(b"/sys/self-version-catalog/0")
                }],
                terminator:Terminator::Yield{
                    call:WorldCall::Read,args:vec![1],
                    next:"catalog_reply".into(),next_args:vec![]
                }
            },
            Block{
                id:"catalog_reply".into(),
                params:vec![Param{id:2,ty:Type::Bytes}],
                instructions:code_match(2,b"Ok"),
                terminator:Terminator::Branch{
                    condition:23,if_true:"parse_catalog".into(),
                    true_args:vec![2],if_false:"failed".into(),
                    false_args:vec![]
                }
            },
            Block{
                id:"parse_catalog".into(),
                params:vec![Param{id:2,ty:Type::Bytes}],
                instructions:vec![
                    Instruction{id:10,op:lit(b"payload")},
                    Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                    Instruction{id:12,op:lit(b"entries")},
                    Instruction{id:13,op:Op::JsonFieldJson(11,12)},
                    Instruction{id:14,op:lit(b"count")},
                    Instruction{id:15,op:Op::JsonFieldU32(11,14)},
                    Instruction{id:16,op:Op::ConstU32(0)}
                ],
                terminator:Terminator::Jump{
                    target:"build_index".into(),
                    args:vec![13,15,16]
                }
            },
            Block{
                id:"build_index".into(),params:params(),instructions:vec![],
                terminator:Terminator::Yield{
                    call:WorldCall::IndexVersionRefs,args:vec![],
                    next:"index_reply".into(),next_args:vec![1,2,3]
                }
            },
            Block{
                id:"index_reply".into(),params:feedback_params(),
                instructions:code_match(4,b"Ok"),
                terminator:Terminator::Branch{
                    condition:23,if_true:"search_header".into(),
                    true_args:vec![1,2,3],if_false:"failed".into(),
                    false_args:vec![]
                }
            },
            Block{
                id:"search_header".into(),params:params(),instructions:vec![],
                terminator:Terminator::RepeatBounded{
                    limit:8,body:"check_count".into(),body_args:vec![1,2,3],
                    done:"failed".into(),done_args:vec![]
                }
            },
            Block{
                id:"check_count".into(),params:params(),
                instructions:vec![Instruction{
                    id:4,op:Op::EqU32(3,2)
                }],
                terminator:Terminator::Branch{
                    condition:4,if_true:"failed".into(),true_args:vec![],
                    if_false:"choose_hash".into(),false_args:vec![1,2,3]
                }
            },
            Block{
                id:"choose_hash".into(),params:params(),
                instructions:vec![
                    Instruction{id:4,op:Op::JsonIndex(1,3)},
                    Instruction{id:5,op:lit(b"hash")},
                    Instruction{id:6,op:Op::JsonFieldString(4,5)}
                ],
                terminator:Terminator::Yield{
                    call:WorldCall::ReclaimIndexedVersion,args:vec![6],
                    next:"gc_reply".into(),next_args:vec![1,2,3]
                }
            },
            Block{
                id:"gc_reply".into(),params:feedback_params(),
                instructions:code_match(4,b"Ok"),
                terminator:Terminator::Branch{
                    condition:23,if_true:"succeeded".into(),
                    true_args:vec![],if_false:"gc_conflict".into(),
                    false_args:vec![1,2,3,4]
                }
            },
            Block{
                id:"gc_conflict".into(),params:feedback_params(),
                instructions:code_match(4,b"Conflict"),
                terminator:Terminator::Branch{
                    condition:23,if_true:"advance".into(),
                    true_args:vec![1,2,3],if_false:"gc_missing".into(),
                    false_args:vec![1,2,3,4]
                }
            },
            Block{
                id:"gc_missing".into(),params:feedback_params(),
                instructions:code_match(4,b"NotFound"),
                terminator:Terminator::Branch{
                    condition:23,if_true:"advance".into(),
                    true_args:vec![1,2,3],if_false:"failed".into(),
                    false_args:vec![]
                }
            },
            Block{
                id:"advance".into(),params:params(),
                instructions:vec![
                    Instruction{id:4,op:Op::ConstU32(1)},
                    Instruction{id:5,op:Op::Add(3,4)}
                ],
                terminator:Terminator::Jump{
                    target:"search_header".into(),args:vec![1,2,5]
                }
            },
            Block{
                id:"succeeded".into(),params:vec![],
                instructions:vec![Instruction{
                    id:1,op:Op::ConstU32(1)
                }],
                terminator:Terminator::Return{value:1}
            },
            Block{
                id:"failed".into(),params:vec![],
                instructions:vec![Instruction{
                    id:1,op:Op::ConstU32(0)
                }],
                terminator:Terminator::Return{value:1}
            }
        ]
    };
    let p=Program{format_version:1,entry_function:"main".into(),
        functions:vec![f]};
    p.validate().expect("finite policy must pass static typed verifier");
    p
}
const S29_CATALOG_PAGE0:&str="/sys/self-version-catalog/0";
fn catalog_research_setup()->(World,Vec<String>,String,String,u64){
    let (mut w,old_hash,new_hash,_)=boot_repaired();
    let mut candidates=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let h=p.content_hash().unwrap();
        assert!(!w.state.objects.contains_key(&version_key(&h)));
        put(&mut w,version_key(&h),p.canonical_bytes());
        candidates.push(h);
    }
    let policy=catalog_discovery_root();
    let policy_bytes=policy.canonical_bytes();
    assert!(candidates.iter().all(|hash|
        !policy_bytes.windows(64).any(|w|w==hash.as_bytes())),
        "researcher must not preload candidate identity into VM bytecode");
    let root=policy.content_hash().unwrap();
    put(&mut w,version_key(&root),policy_bytes);
    let metadata=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(metadata.code,Code::Ok);
    let parsed:serde_json::Value=
        serde_json::from_slice(&metadata.payload).unwrap();
    alter(&mut w,"/self/active",root.as_bytes().to_vec(),
        parsed["version"].as_u64().unwrap());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+2048;
    assert_eq!(b_gas(&w),20);
    assert_eq!(candidates.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64)
        .sum::<u64>(),834);
    (w,candidates,root,new_hash,used)
}
fn paid_catalog_read(w:&mut World,key:&str)->ocee_world_kernel::ActionResult {
    w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:key.into()
    }))
}
fn catalog_entries(w:&World,start:u64)->(Vec<String>,u64){
    let actual=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::Read{key,..})
            if key==S29_CATALOG_PAGE0))
        .collect::<Vec<_>>();
    assert_eq!(actual.len(),1,
        "the active graph may read the catalog only once");
    assert_eq!(actual[0].result.code,Code::Ok);
    assert!(actual[0].result.gas_charged>0);
    let parsed:serde_json::Value=
        serde_json::from_slice(&actual[0].result.payload).unwrap();
    let items=parsed["entries"].as_array().expect("real paid entries");
    assert_eq!(parsed["page"],0);
    assert_eq!(parsed["count"].as_u64().unwrap() as usize,items.len());
    (items.iter().map(|v|v["hash"].as_str().unwrap().to_owned())
        .collect(),actual[0].result.gas_charged)
}
fn advance_to_catalog_index(w:&mut World,start:u64){
    let mut observed=false;
    for _ in 0..24{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::InvalidCode|Code::Denied));
        if matches!(w.audit.last().unwrap().action,
            Some(Action::IndexVersionRefs{..})){
            assert_eq!(r.code,Code::Ok);
            observed=true;break;
        }
    }
    assert!(observed,"real active policy must pay to certify after inventory");
    let _=catalog_entries(w,start);
}
fn discovery_gc_audit(w:&World,start:u64)->Vec<(String,Code,u64)>{
    w.audit.iter().filter_map(|e|{
        if e.step<start{return None;}
        match &e.action{
            Some(Action::ReclaimIndexedVersion{program_hash,..})=>
                Some((program_hash.clone(),e.result.code,
                    e.result.gas_charged)),
            _=>None
        }
    }).collect()
}
fn test_catalog_discovery_arm(arm:&str){
    let (mut w,candidates,root,new_hash,used)=catalog_research_setup();
    let start=w.state.step;
    let (vm_begin,action_begin)=spend(&w);
    if arm=="CATALOG_CONTRACT"{
        let first=paid_catalog_read(&mut w,S29_CATALOG_PAGE0);
        assert_eq!(first.code,Code::Ok);
        assert!(first.gas_charged>0);
        let parsed:serde_json::Value=
            serde_json::from_slice(&first.payload).unwrap();
        let mut expected=w.state.objects.iter().filter_map(|(key,obj)|{
            let hash=key.strip_prefix("/self/versions/")?;
            (obj.owner==ORGANISM_ID && hash.len()==64).then_some(
                (obj.bytes.len() as u64,hash.to_owned()))
        }).collect::<Vec<_>>();
        expected.sort();
        assert_eq!(parsed["total"].as_u64().unwrap(),expected.len() as u64);
        let rows=parsed["entries"].as_array().unwrap();
        assert_eq!(rows.len(),expected.len().min(8));
        for (i,v) in rows.iter().enumerate(){
            assert_eq!(v["hash"],expected[i].1);
            assert_eq!(v["bytes"].as_u64().unwrap(),expected[i].0);
            assert!(!v.as_object().unwrap().contains_key("referenced"));
            assert!(!v.as_object().unwrap().contains_key("protected"));
        }
        let repeat=paid_catalog_read(&mut w,S29_CATALOG_PAGE0);
        assert_eq!(repeat.code,Code::Ok);
        assert_eq!(repeat.payload,first.payload);
        assert_eq!(repeat.gas_charged,first.gas_charged);
        let later=paid_catalog_read(&mut w,
            "/sys/self-version-catalog/127");
        assert_eq!(later.code,Code::Ok);
        let empty:serde_json::Value=
            serde_json::from_slice(&later.payload).unwrap();
        assert_eq!(empty["count"],0);
        assert_eq!(empty["total"].as_u64(),Some(expected.len() as u64));
        for malformed in [
            "/sys/self-version-catalog/00",
            "/sys/self-version-catalog/nope",
            "/sys/self-version-catalog/128"
        ]{
            assert_eq!(paid_catalog_read(&mut w,malformed).code,
                Code::BadRequest);
        }
        // Researcher-injected gas starvation is a negative test fixture,
        // NOT a paid organism action. It must not mutate owned state.
        let before_obj=w.state.objects.clone();
        let before_storage=w.state.organisms[&ORGANISM_ID].storage_used;
        let before_index=w.state.version_ref_index.clone();
        w.state.nodes.get_mut(&NodeId::A).unwrap().gas_available=0;
        let refused=paid_catalog_read(&mut w,S29_CATALOG_PAGE0);
        assert_eq!(refused.code,Code::Gas);
        assert_eq!(refused.gas_charged,0);
        assert!(refused.payload.is_empty());
        assert_eq!(w.state.objects,before_obj);
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
            before_storage);
        assert_eq!(w.state.version_ref_index,before_index);
        assert_eq!(b_gas(&w),20);
        assert_eq!(w.state_hash(),World::from_snapshot(
            &w.snapshot_json()).unwrap().state_hash());
        println!("S29_CATALOG CONTRACT root={root} count={} first_A={}             empty_page=Ok malformed=BadRequest starvation=Gas B=20",
            expected.len(),first.gas_charged);
        return;
    }
    if arm=="PIN_AND_CONTINUATION"{
        let pinned=candidates.iter().min_by_key(|h|
            (w.state.objects[&version_key(h)].bytes.len(),h.as_str().to_owned()))
            .unwrap().clone();
        // The pin is installed by the RESEARCHER; the fixed VM program
        // has no literal target hash or privileged reference-status oracle.
        put(&mut w,"/self/pins/s29-catalog".into(),
            pinned.as_bytes().to_vec());
        let started=w.state.step;
        advance_to_catalog_index(&mut w,started);
        let before_snap=w.snapshot_json();
        let mut restore=World::from_snapshot(&before_snap).unwrap();
        run(&mut w,96);
        run(&mut restore,96);
        assert_eq!(w.snapshot_json(),restore.snapshot_json());
        assert_eq!(w.audit,restore.audit);
        let gc=discovery_gc_audit(&w,start);
        assert!(gc.iter().any(|(h,code,_)|
            h==&pinned && *code==Code::Conflict),
            "pinned discovered candidate must be vetoed by real kernel");
        assert!(w.state.objects.contains_key(&version_key(&pinned)));
        assert!(gc.iter().any(|(_,code,_)|*code==Code::Ok),
            "after a pinned cheapest candidate there are other candidates");
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1)));
        println!("S29_CATALOG PIN_AND_CONTINUATION root={root} pinned={pinned}             attempts={gc:?} epoch={} deterministic_snapshot=true",
            w.state.step/w.state.config.epoch_length);
    }else if arm=="INVALIDATED_CERT"{
        advance_to_catalog_index(&mut w,start);
        let pin=&candidates[0];
        put(&mut w,"/self/pins/s29-catalog".into(),
            pin.as_bytes().to_vec());
        assert!(w.state.version_ref_index.is_none());
        run(&mut w,96);
        let gc=discovery_gc_audit(&w,start);
        assert!(!gc.is_empty());
        assert!(gc.iter().all(|(_,code,fee)|
            *code==Code::Conflict && *fee==0));
        assert!(candidates.iter().all(|h|
            w.state.objects.contains_key(&version_key(h))));
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(0)));
        println!("S29_CATALOG INVALIDATED_CERT root={root}             attempts={gc:?} no_delete=true");
    }else if arm=="DYNAMIC_RECOVERY"{
        run(&mut w,96);
        let gc=discovery_gc_audit(&w,start);
        assert!(!gc.is_empty());
        assert!(gc.iter().any(|(_,code,fee)|
            *code==Code::Ok && *fee>0));
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(1)));
    }else{panic!("unknown catalog arm {arm}");}
    let (catalog_hashes,catalog_fee)=catalog_entries(&w,start);
    let gc=discovery_gc_audit(&w,start);
    assert!(gc.len()<=8);
    assert!(gc.iter().all(|(hash,_,_)|catalog_hashes.contains(hash)));
    assert_eq!(w.audit.iter().filter(|e|e.step>=start &&
        matches!(e.action,Some(Action::IndexVersionRefs{..})))
        .count(),1);
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(w.state.objects["/self/active"].bytes,root.as_bytes());
    assert_eq!(count_internal_active_switches(&w,start),0);
    assert_eq!(b_gas(&w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    // Infer byte savings only from genuine, audited kernel GC receipts,
    // never from researcher-provided size guesses or secret oracle values.
    let reclaimed=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::ReclaimIndexedVersion{..})) &&
        e.result.code==Code::Ok)
        .map(|e|u64::from_le_bytes(
            e.result.payload.as_slice().try_into()
                .expect("real GC receipt is u64 reclaimed bytes")))
        .sum::<u64>();
    assert_eq!(used +
        if arm=="PIN_AND_CONTINUATION"||arm=="INVALIDATED_CERT"{
            64
        }else{0}
        - w.state.organisms[&ORGANISM_ID].storage_used,reclaimed);
    let (vm_end,action_end)=spend(&w);
    println!("S29_CATALOG {arm} root={root} catalog_A={catalog_fee}         attempted={gc:?} reclaimed={reclaimed}B VM_A={} Action_A={}         remaining={} B={} step={} epoch={} replay=true",
        vm_end-vm_begin,action_end-action_begin,
        w.state.organisms[&ORGANISM_ID].storage_used,b_gas(&w),
        w.state.step,w.state.step/w.state.config.epoch_length);
}
#[test]
#[ignore="preregistered paid owner-inventory autonomous bounded candidate discovery"]
fn s29_paid_catalog_discovery_native(){
    let arm=std::env::var("OCEE_S29_CATALOG_ARM")
        .expect("four-arm paid own version catalog preregistration");
    match arm.as_str(){
        "CATALOG_CONTRACT"|"DYNAMIC_RECOVERY"|
        "PIN_AND_CONTINUATION"|"INVALIDATED_CERT"=>
            test_catalog_discovery_arm(&arm),
        other=>panic!("unexpected inventory arm {other}")
    }
}


/// DEV S29: A researcher-installed typed resource gate wraps the same
/// runtime-discovered catalog GC policy. No target program hash appears in
/// its bytecode; no new world call or privileged environment probe is added.
/// Both fixed thresholds are preregistered researcher choices, not learning.
fn resource_budget_catalog_root()->Program{
    let mut p=catalog_discovery_root();
    let func=&mut p.functions[0];
    assert_eq!(func.blocks[0].id,"entry");
    func.blocks[0].id="catalog_entry".into();
    let prefix=vec![
        Block{
            id:"entry".into(),
            params:vec![Param{id:0,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:1,op:lit(b"/sys/resource-status")}
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Read,args:vec![1],
                next:"status_reply".into(),next_args:vec![]
            }
        },
        Block{
            id:"status_reply".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:10,op:lit(b"code")},
                Instruction{id:11,op:Op::JsonFieldString(2,10)},
                Instruction{id:12,op:lit(b"Ok")},
                Instruction{id:13,op:Op::EqBytes(11,12)}
            ],
            terminator:Terminator::Branch{
                condition:13,if_true:"parse_resource_status".into(),
                true_args:vec![2],if_false:"failed".into(),
                false_args:vec![]
            }
        },
        Block{
            id:"parse_resource_status".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:lit(b"used")},
                Instruction{id:13,op:Op::JsonFieldU32(11,12)},
                Instruction{id:14,op:lit(b"capacity")},
                Instruction{id:15,op:Op::JsonFieldU32(11,14)},
                Instruction{id:16,op:lit(b"a_available")},
                Instruction{id:17,op:Op::JsonFieldU32(11,16)},
                Instruction{id:18,op:Op::Sub(15,13)},
                Instruction{id:19,op:Op::ConstU32(4096)},
                Instruction{id:20,op:Op::Div(18,19)},
                Instruction{id:21,op:Op::ConstU32(0)},
                Instruction{id:22,op:Op::EqU32(20,21)},
                Instruction{id:23,op:Op::ConstU32(3000)},
                Instruction{id:24,op:Op::Div(17,23)},
                Instruction{id:25,op:Op::EqU32(24,21)},
                Instruction{id:26,op:lit(b"")}
            ],
            // Quota/gas starvation is a terminal strategy state, not an
            // excuse to attempt an expensive index with inadequate A.
            terminator:Terminator::Branch{
                condition:25,if_true:"failed".into(),
                true_args:vec![],if_false:"check_storage_pressure".into(),
                false_args:vec![22,26]
            }
        },
        Block{
            id:"check_storage_pressure".into(),
            params:vec![
                Param{id:1,ty:Type::Bool},
                Param{id:2,ty:Type::Bytes}
            ],
            instructions:vec![],
            terminator:Terminator::Branch{
                condition:1,if_true:"catalog_entry".into(),
                true_args:vec![2],if_false:"failed".into(),
                false_args:vec![]
            }
        }
    ];
    let mut old=std::mem::take(&mut func.blocks);
    func.blocks=prefix;
    func.blocks.append(&mut old);
    p.validate().expect("resource-gated runtime discovery must validate");
    p
}

/// Actual P2 repair and charged installation, as in earlier S29 experiments,
/// but with a SINGLE researcher-supplied generic resource-gated program.
fn setup_resource_budget_world()->(World,Vec<String>,String,String,u64){
    let (mut w,old_hash,new_hash,_)=boot_repaired();
    let mut candidates=vec![old_hash];
    for tool in extra_unreferenced_tools(){
        let h=tool.content_hash().unwrap();
        assert!(!w.state.objects.contains_key(&version_key(&h)));
        put(&mut w,version_key(&h),tool.canonical_bytes());
        candidates.push(h);
    }
    let p=resource_budget_catalog_root();
    let serialized=p.canonical_bytes();
    assert!(candidates.iter().all(|h|
        !serialized.windows(64).any(|v|v==h.as_bytes())),
        "candidate identity must not be injected into gated VM code");
    let root=p.content_hash().unwrap();
    put(&mut w,version_key(&root),serialized);
    let meta=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(meta.code,Code::Ok);
    let value:serde_json::Value=
        serde_json::from_slice(&meta.payload).unwrap();
    alter(&mut w,"/self/active",root.as_bytes().to_vec(),
        value["version"].as_u64().unwrap());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+2048;
    assert_eq!(candidates.iter().map(|h|
        w.state.objects[&version_key(h)].bytes.len() as u64)
        .sum::<u64>(),834);
    assert_eq!(b_gas(&w),20);
    (w,candidates,root,new_hash,used)
}
const S29_RESOURCE_READ:&str="/sys/resource-status";
fn resource_status_receipt(w:&World,start:u64)->(u64,u64,u64,u64){
    let records=w.audit.iter().filter(|a|a.step>=start &&
        matches!(&a.action,Some(Action::Read{key,..})
            if key==S29_RESOURCE_READ))
        .collect::<Vec<_>>();
    assert_eq!(records.len(),1,
        "active VM must consult real own-resource status once");
    assert_eq!(records[0].result.code,Code::Ok);
    assert_eq!(records[0].result.gas_charged,2,
        "resource status is really paid: 2 A");
    let parsed:serde_json::Value=
        serde_json::from_slice(&records[0].result.payload).unwrap();
    let used=parsed["used"].as_u64().unwrap();
    let capacity=parsed["capacity"].as_u64().unwrap();
    let a=parsed["a_available"].as_u64().unwrap();
    assert!(capacity>=used);
    (used,capacity,a,records[0].step)
}
fn advance_to_paid_resource_status(w:&mut World,start:u64){
    let mut found=false;
    for _ in 0..12{
        let r=w.tick_autonomous(ORGANISM_ID);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        if matches!(&w.audit.last().unwrap().action,
            Some(Action::Read{key,..}) if key==S29_RESOURCE_READ){
            assert_eq!(r.code,Code::Ok);
            found=true;break;
        }
    }
    assert!(found,"true VM must pay for current own-resource status");
    let _=resource_status_receipt(w,start);
}
fn test_resource_budget_gate_arm(arm:&str){
    let (mut w,candidates,root,new_hash,used)=setup_resource_budget_world();
    let (should_execute,expected_free)=match arm{
        "PRESSURE_EXECUTE"|"RACE_AFTER_SENSOR"=>(true,2048u64),
        "PROTECTED_ONLY"=>(true,2048u64),
        "SPARE_SKIP"=>(false,8192u64),
        "LOW_A_SKIP"=>(false,2048u64),
        _=>panic!("unknown preregistered resource gate arm {arm}")
    };
    if arm=="SPARE_SKIP"{
        // Researcher-controlled world configuration, not an organism action.
        w.state.nodes.get_mut(&NodeId::A).unwrap()
            .storage_capacity=used+8192;
    }
    if arm=="LOW_A_SKIP"{
        // A real deterministic scheduled resource event followed by a REAL
        // epoch grant. Never overwrite the gas balance by test fiat.
        use ocee_world_kernel::{EventKind,ScheduledEvent};
        let length=w.state.config.epoch_length;
        let next=(w.state.step/length+1)*length;
        w.schedule_event(ScheduledEvent{
            due_step:next,priority:0,sequence_no:0,
            kind:EventKind::ResourceChange{
                node:NodeId::A,gas_per_epoch:2400
            }
        });
        while w.state.step<=next {w.tick(None);}
        assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,2400);
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,2400);
        assert_eq!(w.state.last_granted_epoch,Some(next/length));
    }
    let mut fully_protected_pin_bytes=0u64;
    if arm=="PROTECTED_ONLY"{
        // First-run research fixture mistake (#45202464053): pinning only
        // three researcher-added orphans did NOT guarantee that the real
        // existing P2 world had no other reclaimable installed version.
        // Enumerate ALL actual actor-owned installed versions in this
        // researcher-only negative-control setup, and pay for one 64-byte
        // full raw-hash pin per version, including the original three.
        let actual_versions=w.state.objects.iter().filter_map(|(k,o)|{
            let hash=k.strip_prefix("/self/versions/")?;
            (o.owner==ORGANISM_ID && hash.len()==64).then_some(hash.to_owned())
        }).collect::<Vec<_>>();
        assert!(candidates.iter().all(|h|actual_versions.contains(h)));
        assert!(!actual_versions.is_empty());
        fully_protected_pin_bytes=actual_versions.len() as u64 * 64;
        assert!(fully_protected_pin_bytes<=2048);
        for (i,h) in actual_versions.iter().enumerate(){
            put(&mut w,format!("/self/pins/s29-gate-{i}"),
                h.as_bytes().to_vec());
        }
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
            used+fully_protected_pin_bytes);
    }
    let start=w.state.step;
    let (vm_before,action_before)=spend(&w);
    let mut pinned:Option<String>=None;
    if arm=="RACE_AFTER_SENSOR"{
        advance_to_paid_resource_status(&mut w,start);
        let target=candidates.iter().min_by_key(|h|
            (w.state.objects[&version_key(h)].bytes.len(),h.as_str().to_owned()))
            .unwrap().clone();
        let r=w.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:"/self/pins/s29-gate-race".into(),
            expected_version:None,bytes:target.as_bytes().to_vec()
        }));
        assert_eq!(r.code,Code::Ok);
        assert_eq!(r.gas_charged,6);
        pinned=Some(target);
    }
    let replay_point=World::from_snapshot(&w.snapshot_json()).unwrap();
    run(&mut w,100);
    // Same frozen VM bytes, continuation and world state must replay.
    let mut replay=replay_point;
    run(&mut replay,100);
    assert_eq!(w.snapshot_json(),replay.snapshot_json());
    assert_eq!(w.audit,replay.audit);
    let (reported_used,cap,a_remaining,observed_step)=
        resource_status_receipt(&w,start);
    if arm=="PROTECTED_ONLY"{
        assert_eq!(reported_used,used+fully_protected_pin_bytes);
        assert_eq!(cap-reported_used,2048-fully_protected_pin_bytes);
    }else{
        assert_eq!(reported_used,used);
        assert_eq!(cap-reported_used,expected_free);
    }
    if arm=="LOW_A_SKIP"{
        assert!(a_remaining<3000);
    }else{
        assert!(a_remaining>=3000);
    }
    let cat=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::Read{key,..})
            if key==S29_CATALOG_PAGE0))
        .collect::<Vec<_>>();
    let index=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::IndexVersionRefs{..})))
        .collect::<Vec<_>>();
    let gc=discovery_gc_audit(&w,start);
    if should_execute{
        assert_eq!(cat.len(),1);
        assert_eq!(index.len(),1);
        assert_eq!(cat[0].result.code,Code::Ok);
        assert_eq!(index[0].result.code,Code::Ok);
        assert!(cat[0].result.gas_charged>0);
        assert!(index[0].result.gas_charged>0);
        let (observed_candidates,_)=catalog_entries(&w,start);
        assert!(gc.iter().all(|(h,_,_)|
            observed_candidates.contains(h)),
            "no program hash may be injected outside paid inventory");
        assert!(gc.len()<=8);
        if arm=="PROTECTED_ONLY"{
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(0)));
            assert!(!gc.is_empty());
            assert!(gc.iter().all(|(_,code,_)|*code==Code::Conflict));
            assert!(candidates.iter().all(|h|
                w.state.objects.contains_key(&version_key(h))));
        }else{
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(1)));
            assert!(gc.iter().any(|(_,code,fee)|
                *code==Code::Ok&&*fee>0));
            if let Some(pin)=pinned.as_ref(){
                assert!(gc.iter().any(|(h,code,_)|
                    h==pin&&*code==Code::Conflict),
                    "true pin introduced after sensor must block later GC");
                assert!(w.state.objects.contains_key(&version_key(pin)));
            }
        }
    }else{
        assert!(cat.is_empty(),"spare or low-A policy must not read catalog");
        assert!(index.is_empty(),"spare or low-A policy must not scan index");
        assert!(gc.is_empty(),"spare or low-A policy must not attempt GC");
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(0)));
        assert!(candidates.iter().all(|h|
            w.state.objects.contains_key(&version_key(h))));
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,used);
    }
    assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
    assert_eq!(w.state.objects["/self/active"].bytes,root.as_bytes());
    assert_eq!(count_internal_active_switches(&w,start),0);
    assert_eq!(b_gas(&w),20);
    let reclaimed=w.audit.iter().filter(|e|e.step>=start &&
        matches!(&e.action,Some(Action::ReclaimIndexedVersion{..})) &&
        e.result.code==Code::Ok)
        .map(|e|u64::from_le_bytes(
            e.result.payload.as_slice().try_into().unwrap()))
        .sum::<u64>();
    assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
        used + fully_protected_pin_bytes +
        if pinned.is_some(){64}else{0} - reclaimed);
    let (vm_after,action_after)=spend(&w);
    println!("S29_RESOURCE_GATE {arm} root={root} \
        observed_step={observed_step} free={} a_remaining={} \
        sensor_A=2 catalog_reads={} index_count={} GC={gc:?} \
        reclaimed_B={} VM_A={} Action_A={} \
        used={} capacity={} B={} last_return={:?} \
        replay_snapshot=true",
        cap-reported_used,a_remaining,cat.len(),index.len(),reclaimed,
        vm_after-vm_before,action_after-action_before,
        w.state.organisms[&ORGANISM_ID].storage_used,
        w.state.nodes[&NodeId::A].storage_capacity,b_gas(&w),
        w.state.organisms[&ORGANISM_ID].last_return);
}
#[test]
#[ignore="preregistered charged resource and gas policy gate with native P2 controls"]
fn s29_resource_budget_gate_native(){
    let arm=std::env::var("OCEE_S29_GATE_ARM")
        .expect("five-arm genuine own-resource budget gate");
    match arm.as_str(){
        "PRESSURE_EXECUTE"|"SPARE_SKIP"|"LOW_A_SKIP"|
        "RACE_AFTER_SENSOR"|"PROTECTED_ONLY"=>
            test_resource_budget_gate_arm(&arm),
        other=>panic!("unknown resource gate arm {other}")
    }
}
