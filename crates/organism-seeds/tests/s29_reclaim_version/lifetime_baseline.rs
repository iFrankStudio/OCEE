

// This is the FIRST native pilot of the already-frozen
// MAINTENANCE-MATCHED-LIFETIME-UTILITY-PROTOCOL, not its full five-tape,
// three-seed calibration. It uses truly matched exogenous tick schedules.
fn lifetime_always_retry_root()->Program{
    let mut p=dry_run_cooldown_root();
    let block=p.functions[0].blocks.iter_mut()
        .find(|b|b.id=="probe_memory_exists").unwrap();
    block.terminator=Terminator::Jump{
        target:"start_uncached".into(),args:vec![]
    };
    p.validate().expect("always retry without cached-negative skipping");
    p
}
fn lifetime_no_maintenance_root()->Program{
    let p=Program{
        format_version:1,entry_function:"main".into(),
        functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],
            returns:Type::U32,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![Instruction{id:1,op:Op::ConstU32(0)}],
                terminator:Terminator::Return{value:1}
            }]
        }]
    };
    p.validate().unwrap();p
}
const S29_LIFE_TASK:&str="/self/outcomes/s29-lifetime-useful-artifact";
fn lifetime_set_active(w:&mut World,root:&str){
    let r=w.tick(Some(Action::Read{
        actor:ORGANISM_ID,key:"/sys/active-version".into()
    }));
    assert_eq!(r.code,Code::Ok);
    let info:serde_json::Value=
        serde_json::from_slice(&r.payload).unwrap();
    alter(w,"/self/active",root.as_bytes().to_vec(),
        info["version"].as_u64().unwrap());
}
fn lifetime_setup(seed:u64)->(World,Vec<String>,String,[String;3],String){
    let (mut w,old_hash,new_hash,_)=boot_repaired_seed(seed);
    let mut introduced=vec![old_hash];
    for p in extra_unreferenced_tools(){
        let h=p.content_hash().unwrap();
        let key=version_key(&h);
        let canonical=p.canonical_bytes();
        if let Some(existing)=w.state.objects.get(&key){
            // The real seed130/131 P2 root may have already generated
            // this exact program: never write duplicate immutable code.
            assert_eq!(existing.bytes,canonical);
        }else{
            put(&mut w,key,canonical);
        }
        introduced.push(h);
    }
    let roots=[
        lifetime_always_retry_root(),
        dry_run_cooldown_root(),
        lifetime_no_maintenance_root()
    ];
    let mut hashes=Vec::new();
    for p in roots{
        let hash=p.content_hash().unwrap();
        let bytes=p.canonical_bytes();
        assert!(introduced.iter().all(|h|
            !bytes.windows(64).any(|window|window==h.as_bytes())),
            "policy bytecode is forbidden to encode a fixture's target hash");
        put(&mut w,version_key(&hash),bytes);
        hashes.push(hash);
    }
    let policy_hashes:[String;3]=hashes.try_into().unwrap();
    let all=w.state.objects.iter().filter_map(|(k,obj)|{
        let h=k.strip_prefix("/self/versions/")?;
        (obj.owner==ORGANISM_ID&&h.len()==64).then_some(h.to_owned())
    }).collect::<Vec<_>>();
    assert!(introduced.iter().all(|h|all.contains(h)));
    assert!(policy_hashes.iter().all(|h|all.contains(h)));
    // The same physical pin objects exist in EVERY policy arm, and include
    // all three maintenance roots (inactive as well as active). Thus the
    // roots are not confounded with additional reclaimable code candidates.
    paid_pin_all_dry(&mut w,&all,false);
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    // Seed-independent, PREDECLARED researcher decision rule:
    // choose smallest physical candidate NOT registered by real P2;
    // tie-break lexical hash. The VM never receives target identity.
    let target=introduced.iter().filter(|h|*h!=&new_hash)
        .min_by_key(|h|(
            w.state.objects[&version_key(h)].bytes.len(),(*h).clone()
        )).expect("there must be a nonregistered candidate").clone();
    let target_bytes=w.state.objects[&version_key(&target)].bytes.len();
    assert!(target_bytes>85,"a reclaimed version must unlock 280B task");
    // Discarded RESEARCHER-ONLY fork verifies actual reference safety and
    // real catalog eligibility. No trusted answer is added to VM state.
    let mut validate=World::from_snapshot(&w.snapshot_json()).unwrap();
    let inventory=paid_catalog_read(&mut validate,S29_CATALOG_PAGE0);
    assert_eq!(inventory.code,Code::Ok);
    assert!(inventory.gas_charged>0);
    let listing:serde_json::Value=
        serde_json::from_slice(&inventory.payload).unwrap();
    assert!(listing["entries"].as_array().unwrap().iter()
        .any(|entry|entry["hash"].as_str()==Some(target.as_str())),
        "selected researcher validation target must really appear on paid page0");
    let pin_index=all.iter().position(|h|h==&target).unwrap();
    let pin_path=format!("/self/pins/s29-dry-{pin_index}");
    let release=validate.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:pin_path,
        expected_version:Some(0),bytes:vec![b'-';64]
    }));
    assert_eq!(release.code,Code::Ok);
    assert_eq!(index_refs(&mut validate).code,Code::Ok);
    let reclaimed=fast_reclaim(&mut validate,&target);
    assert_eq!(reclaimed.code,Code::Ok,
        "true prebranch research clone proves chosen candidate is safely orphaned");
    assert_eq!(u64::from_le_bytes(
        reclaimed.payload.as_slice().try_into().unwrap()),
        target_bytes as u64);
    assert_eq!(b_gas(&w),20);
    (w,all,target,policy_hashes,new_hash)
}
#[derive(Debug,Clone,Default,Eq,PartialEq)]
struct LifetimeIndexProbe{
    samples:u64,
    post_tick_peak:usize,
    storage_peak:u64,
}
impl LifetimeIndexProbe{
    fn sample(&mut self,w:&World){
        let len=w.state.version_ref_index.as_ref()
            .map(|cert|serde_json::to_vec(cert).unwrap().len())
            .unwrap_or(0);
        self.post_tick_peak=self.post_tick_peak.max(len);
        self.storage_peak=self.storage_peak.max(
            w.state.organisms[&ORGANISM_ID].storage_used);
        self.samples+=1;
    }
}
fn lifetime_advance_to_action(
    w:&mut World,kind:&str,max:u64,probe:&mut LifetimeIndexProbe
){
    let mut hit=false;
    for _ in 0..max{
        let result=w.tick_autonomous(ORGANISM_ID);
        probe.sample(w);
        assert!(!matches!(result.code,Code::Denied|Code::InvalidCode),
            "maintenance world calls must remain typed and authorized");
        let evt=w.audit.last().unwrap();
        let triggered=match kind{
            "DRY_MARK"=>matches!(&evt.action,
                Some(Action::Write{key,bytes,..})
                    if key==S29_DRY_KEY&&bytes==b"1" &&
                        evt.result.code==Code::Ok),
            "COOLDOWN_RESET"=>matches!(&evt.action,
                Some(Action::Write{key,bytes,..})
                    if key==S29_DRY_KEY&&bytes==b"0" &&
                        evt.result.code==Code::Ok),
            "GC_SUCCESS"=>matches!(&evt.action,
                Some(Action::ReclaimIndexedVersion{..})
                    if evt.result.code==Code::Ok),
            "NO_OP"=>w.state.organisms[&ORGANISM_ID]
                .vm_continuation.as_ref().is_some_and(|c|c.finished),
            _=>panic!("unknown frozen advance goal {kind}")
        };
        if triggered{hit=true;break;}
    }
    assert!(hit,"VM must reach requested paid checkpoint {kind}");
}
fn lifetime_pad_to(w:&mut World,due:u64,probe:&mut LifetimeIndexProbe){
    assert!(w.state.step<=due,"VM missed the frozen exogenous event tick");
    while w.state.step<due{
        w.tick(None);
        probe.sample(w);
    }
    assert_eq!(w.state.step,due);
}
fn lifetime_finish(
    w:&mut World,policy:usize,tape:&str,pin_key:&str,target:&str,
    release_step:u64,task_step:u64,horizon:u64,
    probe:&mut LifetimeIndexProbe
)->(Code,u64){
    // Single exact external pin-CAS action at release_step, irrespective of
    // which policy was selected and whether it has discovered the target.
    lifetime_pad_to(w,release_step,probe);
    let original=w.state.objects.get(pin_key).unwrap();
    assert_eq!(original.bytes,target.as_bytes());
    let version=original.version;
    let data=if matches!(tape,"RELEASE_BEFORE_SECOND"|"RELEASE_AFTER_COOLDOWN"){
        vec![b'-';64]
    }else{
        assert_eq!(tape,"ALL_PINNED");
        target.as_bytes().to_vec()
    };
    let mutation=w.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:pin_key.into(),
        expected_version:Some(version),bytes:data
    }));
    probe.sample(w);
    assert_eq!(mutation.code,Code::Ok);
    assert!(mutation.gas_charged>0);
    // One bounded VM service opportunity after the same exogenous release.
    if policy==0{
        if matches!(tape,"RELEASE_BEFORE_SECOND"|"RELEASE_AFTER_COOLDOWN"){
            lifetime_advance_to_action(w,"GC_SUCCESS",75,probe);
        }else{
            lifetime_advance_to_action(w,"DRY_MARK",75,probe);
        }
    }else if policy==1{
        if tape=="RELEASE_AFTER_COOLDOWN"{
            lifetime_advance_to_action(w,"GC_SUCCESS",75,probe);
        }else{
            lifetime_advance_to_action(w,"COOLDOWN_RESET",75,probe);
            let (mark,version)=paid_memory_value(w);
            assert_eq!(mark,b"0".to_vec());
            assert_eq!(version,1);
        }
    }
    lifetime_pad_to(w,task_step,probe);
    // This is an EXTERNAL, identically timed useful storage artifact
    // submission (a bounded synthetic proxy), not a self-created task.
    let task=w.tick(Some(Action::Write{
        actor:ORGANISM_ID,key:S29_LIFE_TASK.into(),
        expected_version:None,bytes:vec![0x55;280]
    }));
    probe.sample(w);
    assert!(matches!(task.code,Code::Ok|Code::Quota));
    if task.code==Code::Ok{
        assert_eq!(w.state.objects[S29_LIFE_TASK].bytes.len(),280);
    }else{
        assert!(!w.state.objects.contains_key(S29_LIFE_TASK));
    }
    // The cooldown policy may discover the released target in its *third*
    // episode, but this cannot retroactively make the already failed task
    // succeed. Record any later GC separately.
    for _ in 0..95{
        let done=w.state.organisms[&ORGANISM_ID].vm_continuation
            .as_ref().is_some_and(|c|c.finished);
        if done{break;}
        let r=w.tick_autonomous(ORGANISM_ID);
        probe.sample(w);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
    }
    assert!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().is_some_and(|c|c.finished));
    lifetime_pad_to(w,horizon,probe);
    assert_eq!(b_gas(w),20);
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
    (task.code,task.gas_charged)
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct LifetimeMeasured{
    policy:&'static str,
    vm_a:u64,maintenance_action_a:u64,exogenous_a:u64,
    task_ok:bool,task_cost_a:u64,
    gc_attempts:usize,gc_successes:usize,gc_bytes:u64,
    catalog_count:usize,index_count:usize,
    used:u64,a_available:u64,
    policy_bytes:usize,index_serialized_final_unbilled:usize,
    index_serialized_post_tick_peak_unbilled:usize,
    index_post_tick_samples:u64,
}
fn measure_lifetime(
    w:&World,start:u64,policy:&'static str,policy_bytes:usize,
    task_code:Code,task_cost_a:u64,peak:&LifetimeIndexProbe
)->LifetimeMeasured{
    let mut vm_a=0u64;
    let mut maintenance_a=0u64;
    let mut external_a=0u64;
    let mut gcs=0usize;
    let mut successes=0usize;
    let mut reclaimed=0u64;
    let mut catalog=0usize;
    let mut indexes=0usize;
    for e in w.audit.iter().filter(|a|a.step>=start){
        vm_a+=e.result.vm_gas_charged;
        let exogenous=match &e.action{
            Some(Action::Write{key,..})=>
                key.starts_with("/self/pins/s29-dry-") ||
                key==S29_LIFE_TASK,
            _=>false
        };
        if exogenous{
            external_a+=e.result.gas_charged;
        }else{
            maintenance_a+=e.result.gas_charged;
        }
        if matches!(&e.action,Some(Action::Read{key,..})
            if key==S29_CATALOG_PAGE0){catalog+=1;}
        if matches!(&e.action,Some(Action::IndexVersionRefs{..})){
            indexes+=1;
        }
        if matches!(&e.action,Some(Action::ReclaimIndexedVersion{..})){
            gcs+=1;
            if e.result.code==Code::Ok{
                successes+=1;
                reclaimed+=u64::from_le_bytes(
                    e.result.payload.as_slice().try_into().unwrap());
            }
        }
    }
    // This is the ENDPOINT certificate serialization, not a sampled
    // lifetime peak: its actual peak still needs dedicated instrumentation
    // in the full multi-tape study. Not charged to organism physical quota.
    let index_bytes=w.state.version_ref_index.as_ref()
        .map(|x|serde_json::to_vec(x).unwrap().len()).unwrap_or(0);
    assert!(peak.samples>0);
    if indexes>0{
        assert!(peak.post_tick_peak>0,
            "real paid indexes must have nonzero post-tick certificate high-water");
    }
    LifetimeMeasured{
        policy,vm_a,maintenance_action_a:maintenance_a,
        exogenous_a:external_a,task_ok:task_code==Code::Ok,
        task_cost_a,gc_attempts:gcs,gc_successes:successes,
        gc_bytes:reclaimed,catalog_count:catalog,index_count:indexes,
        used:w.state.organisms[&ORGANISM_ID].storage_used,
        a_available:w.state.nodes[&NodeId::A].gas_available,
        policy_bytes,index_serialized_final_unbilled:index_bytes,
        index_serialized_post_tick_peak_unbilled:peak.post_tick_peak,
        index_post_tick_samples:peak.samples
    }
}
fn test_matched_lifetime_pilot(tape:&str,seed:u64){
    use sha2::{Digest,Sha256};
    let (base,versions,target,roots,new_hash)=lifetime_setup(seed);
    let initial_hash=base.state_hash();
    let pin_idx=versions.iter().position(|v|v==&target).unwrap();
    let pin_key=format!("/self/pins/s29-dry-{pin_idx}");
    let target_bytes=base.state.objects[&version_key(&target)]
        .bytes.len() as u64;
    let start_storage=base.state.organisms[&ORGANISM_ID].storage_used;
    let capacity=base.state.nodes[&NodeId::A].storage_capacity;
    assert_eq!(capacity-start_storage,195);
    let start_a=base.state.nodes[&NodeId::A].gas_available;
    let mut metrics=Vec::<LifetimeMeasured>::new();
    let policies=["ALWAYS_RETRY","NEGATIVE_COOLDOWN","NO_MAINTENANCE"];
    let mut common_schedule:Option<(u64,u64,u64)>=None;
    let mut common_branch_a:Option<u64>=None;
    for (p,policy) in policies.iter().enumerate(){
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        lifetime_set_active(&mut w,&roots[p]);
        let mut peak=LifetimeIndexProbe::default();
        peak.sample(&w);
        let study_start=w.state.step;
        let (release_step,task_step,horizon)=if tape=="RELEASE_AFTER_COOLDOWN"{
            (study_start+140,study_start+205,study_start+295)
        }else{
            (study_start+90,study_start+155,study_start+245)
        };
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,
            start_storage);
        let active_a=w.state.nodes[&NodeId::A].gas_available;
        assert!(active_a<start_a,
            "each root activation must pay real A");
        if let Some(previous)=common_branch_a{
            assert_eq!(active_a,previous,
                "all active root CAS operations have the same paid A");
        }else{common_branch_a=Some(active_a);}
        if let Some(sched)=common_schedule{
            assert_eq!(sched,(release_step,task_step,horizon));
        }else{
            common_schedule=Some((release_step,task_step,horizon));
        }
        if p==0 || p==1{
            lifetime_advance_to_action(&mut w,"DRY_MARK",80,&mut peak);
            assert_eq!(paid_memory_value(&w),(b"1".to_vec(),0));
        }else{
            lifetime_advance_to_action(&mut w,"NO_OP",10,&mut peak);
        }
        if tape=="RELEASE_AFTER_COOLDOWN"{
            // The exogenous release is expressly AFTER the verified
            // second round, not simply after researcher-idled ticks.
            if p==0{
                lifetime_advance_to_action(&mut w,"DRY_MARK",80,&mut peak);
                assert_eq!(paid_memory_value(&w),(b"1".to_vec(),1));
            }else if p==1{
                lifetime_advance_to_action(&mut w,"COOLDOWN_RESET",80,&mut peak);
                assert_eq!(paid_memory_value(&w),(b"0".to_vec(),1));
            }
            let pre_release_indexes=w.audit.iter()
                .filter(|e|e.step>=study_start &&
                    matches!(e.action,Some(Action::IndexVersionRefs{..})))
                .count();
            assert_eq!(pre_release_indexes,if p==0{2}else if p==1{1}else{0},
                "after-cooldown tape must prove actual pre-release episode");
        }
        let before_release=World::from_snapshot(
            &w.snapshot_json()).unwrap();
        let mut replay_peak=peak.clone();
        let (task,task_a)=lifetime_finish(
            &mut w,p,tape,&pin_key,&target,
            release_step,task_step,horizon,&mut peak
        );
        let mut replay=before_release;
        let (replay_task,replay_a)=lifetime_finish(
            &mut replay,p,tape,&pin_key,&target,
            release_step,task_step,horizon,&mut replay_peak
        );
        assert_eq!(peak,replay_peak,
            "actual post-tick index certificate peak must replay");
        assert_eq!((task,task_a),(replay_task,replay_a));
        assert_eq!(w.snapshot_json(),replay.snapshot_json());
        assert_eq!(w.audit,replay.audit);
        assert_eq!(w.state.objects[REGISTRY].bytes,new_hash.as_bytes());
        let root_program_len=base.state.objects[&version_key(&roots[p])]
            .bytes.len();
        metrics.push(measure_lifetime(
            &w,study_start,policy,root_program_len,task,task_a,&peak
        ));
    }
    let (release_step,task_step,horizon)=common_schedule.unwrap();
    let tape_bytes=serde_json::to_vec(&serde_json::json!({
        "seed":seed,"protocol":42,"family":"P2",
        "tape":tape,"release_step":release_step,
        "task_step":task_step,"horizon":horizon,
        "released_program":target,"pin_key":pin_key,
        "task_key":S29_LIFE_TASK,"task_bytes":280
    })).unwrap();
    let tape_sha=format!("{:x}",Sha256::digest(&tape_bytes));
    let shared_versions=versions.len();
    let always=&metrics[0];
    let cool=&metrics[1];
    let none=&metrics[2];
    assert!(always.vm_a>0&&cool.vm_a>0);
    assert_eq!(none.index_count,0);
    assert_eq!(none.gc_attempts,0);
    assert!(always.index_count<=3,
        "strictly bounded three episodes");
    assert_eq!(cool.index_count,2);
    if tape=="ALL_PINNED"{
        assert!(always.vm_a+always.maintenance_action_a >
            cool.vm_a+cool.maintenance_action_a,
            "when all versions remain pinned the cached negative result must save A");
        assert!(!always.task_ok&&!cool.task_ok&&!none.task_ok);
        assert_eq!((always.gc_bytes,cool.gc_bytes,none.gc_bytes),
            (0,0,0));
        assert_eq!(always.index_count,3);
        assert_eq!(cool.index_count,2);
    }else if tape=="RELEASE_BEFORE_SECOND"{
        assert!(always.task_ok);
        assert!(!cool.task_ok);
        assert!(!none.task_ok);
        assert_eq!(always.gc_bytes,target_bytes);
        assert_eq!(cool.gc_bytes,target_bytes,
            "late third-episode discovery still does not rescue earlier task");
        assert_eq!(none.gc_bytes,0);
    }else{
        assert_eq!(tape,"RELEASE_AFTER_COOLDOWN");
        assert!(always.task_ok&&cool.task_ok,
            "both real maintenance policies must reclaim before a later task");
        assert!(!none.task_ok);
        assert_eq!(always.gc_bytes,target_bytes);
        assert_eq!(cool.gc_bytes,target_bytes);
        assert_eq!(none.gc_bytes,0);
        assert_eq!(always.index_count,3);
        assert_eq!(cool.index_count,2);
    }
    assert_eq!(b_gas(&base),20);
    println!("S29_LIFETIME_PILOT tape={tape} seed={seed} base_snapshot_SHA={initial_hash} \
        event_tape_SHA256={tape_sha} \
        policy_hashes={roots:?} release_step={release_step} \
        task_step={task_step} horizon={horizon} \
        shared_installed={shared_versions} initial_used={start_storage} \
        actual_registered_P2_tool={new_hash} selected_research_orphan={target} \
        orphan_physical_bytes={target_bytes} \
        initial_capacity={capacity} initial_A={start_a} \
        metrics={metrics:?} true_P2_B=20 paired_replay=true \
        all_exogenous_actions_identical=true");
}
#[test]
#[ignore="registered paired P2 lifetime pilot, two tapes, three paid VM policies"]
fn s29_lifetime_matched_pilot_native(){
    let tape=std::env::var("OCEE_S29_LIFE_TAPE")
        .expect("pair-matched frozen exogenous tape");
    let seed: u64=std::env::var("OCEE_S29_LIFE_SEED")
        .unwrap_or_else(|_|"129".into()).parse()
        .expect("preregistered P2 seed is numeric");
    assert!([129,130,131].contains(&seed),
        "only three preregistered matched lifetime seeds");
    match tape.as_str(){
        "ALL_PINNED"|"RELEASE_BEFORE_SECOND"|"RELEASE_AFTER_COOLDOWN"=>
            test_matched_lifetime_pilot(&tape,seed),
        other=>panic!("unregistered lifetime tape {other}")
    }
}

/// After failures in the frozen three-seed maintenance matrix, inspect the
/// real public-example-selected P2 program, not the seed129 Len assumption.
/// This is diagnostic only: no host-selected replacement and no maintenance.
#[test]
#[ignore="three frozen P2 seed outcomes: actual selected tool, hidden oracle, billing"]
fn s29_crossseed_p2_baseline_native(){
    let seed:u64=std::env::var("OCEE_S29_BASE_SEED")
        .expect("one of exactly three preregistered P2 baseline seeds")
        .parse().expect("seed must be numeric");
    assert!([129,130,131].contains(&seed));
    let p1=s19_p1_build_and_use_tool();
    let p2=s23_p2_remote_tool_transfer();
    let root=s29_atomic_publish_repair_root(
        &p1.content_hash().unwrap(),&p2.content_hash().unwrap());
    let initial=wrong_tool();
    let old_hash=initial.content_hash().unwrap();
    let (len_hash,_)=intended_len();
    let root_hash=root.content_hash().unwrap();
    let mut w=World::with_protocol(Config{
        seed,a_gas_per_epoch:12_000,..Config::default()
    },Family::P2,42);
    for p in [p1,p2,root,initial]{
        put(&mut w,version_key(&p.content_hash().unwrap()),
            p.canonical_bytes());
    }
    put(&mut w,"/self/active".into(),root_hash.as_bytes().to_vec());
    put(&mut w,REGISTRY.into(),old_hash.as_bytes().to_vec());
    run(&mut w,16_384);
    let selected=String::from_utf8(w.state.objects[REGISTRY].bytes.clone())
        .expect("registered tool must have canonical ASCII hex hash");
    assert_eq!(selected.len(),64);
    assert!(selected.bytes().all(|b|b.is_ascii_hexdigit()&&
        !b.is_ascii_uppercase()));
    let installed=w.state.objects.get(&version_key(&selected))
        .expect("VM-selected published tool must really exist in storage");
    assert_eq!(installed.owner,ORGANISM_ID);
    let program:Program=serde_json::from_slice(&installed.bytes)
        .expect("VM-selected tool must be real Program object");
    assert_eq!(program.canonical_bytes(),installed.bytes);
    assert_eq!(program.content_hash().unwrap(),selected);
    let selected_op=format!("{:?}",
        &program.functions[0].blocks[0].instructions[1].op);
    let tr:TransformTask=serde_json::from_slice(
        &w.state.objects["/public/E001/transform"].bytes).unwrap();
    let prediction:u32=serde_json::from_slice(
        &w.state.objects[PREDICTION].bytes).unwrap();
    let hidden=hidden_transform(seed,&tr.held_out_input);
    let last=w.state.organisms[&ORGANISM_ID].last_return.clone();
    let published=w.audit.iter().filter(|e|
        matches!(&e.action,Some(Action::PublishTool{..})))
        .collect::<Vec<_>>();
    let publ_ok=published.iter().filter(|e|e.result.code==Code::Ok).count();
    let b=b_gas(&w);
    let reg_v=w.state.objects[REGISTRY].version;
    let old_retained=selected==old_hash;
    let expected_len=selected==len_hash;
    println!("S29_CROSSSEED_P2 seed={seed} root={root_hash} \
        actual_selected_tool={selected} selected_op={selected_op} \
        original_wrong_retained={old_retained} expected_len={expected_len} \
        registry_version={reg_v} publish_attempts={} publish_ok={publ_ok} \
        completed={last:?} p2_real_B={b} prediction={prediction} \
        hidden_oracle={hidden} hidden_matches={} \
        installed_bytes={} snapshot_replay=true",
        published.len(),prediction==hidden,installed.bytes.len());
    assert_eq!(last,Some(Value::U32(1)));
    assert_eq!(prediction,hidden,
        "real P2 held-out semantics must work on this predetermined seed");
    assert_eq!(b,20,"P2 service must have real correct B20 result");
    assert_eq!(w.state_hash(),World::from_snapshot(
        &w.snapshot_json()).unwrap().state_hash());
}
