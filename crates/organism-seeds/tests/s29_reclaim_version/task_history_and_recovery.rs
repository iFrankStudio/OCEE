

// Earned binary history causal transfer: training branches get their memory
// from real task/GC receipts, not researcher writes. The probe's task path is
// distinct, and physical object maps are normalized by actual paid actions.
const S29_HISTORY_PROBE_TASK:&str="/self/outcomes/s29-history-probe";
fn history_training_root()->Program{
    let mut p=quota_task_root(true);
    let f=&mut p.functions[0];
    let reply=f.blocks.iter_mut().find(|b|b.id=="task_retry_reply").unwrap();
    if let Terminator::Branch{if_true,..}=&mut reply.terminator{
        assert_eq!(if_true,"task_ok");
        *if_true="record_recovery".into();
    }else{panic!("expected actual successful task receipt");}
    f.blocks.extend([
        Block{
            id:"record_recovery".into(),params:vec![],
            instructions:vec![
                Instruction{id:10,op:lit(S29_DRY_KEY.as_bytes())},
                Instruction{id:11,op:lit(b"0")},
                Instruction{id:12,op:Op::ConstU32(u32::MAX)}
            ],
            terminator:Terminator::Yield{
                call:WorldCall::Write,args:vec![10,11,12],
                next:"record_recovery_reply".into(),next_args:vec![]
            }
        },
        Block{
            id:"record_recovery_reply".into(),
            params:vec![Param{id:2,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:20,op:lit(b"code")},
                Instruction{id:21,op:Op::JsonFieldString(2,20)},
                Instruction{id:22,op:lit(b"Ok")},
                Instruction{id:23,op:Op::EqBytes(21,22)}
            ],
            terminator:Terminator::Branch{
                condition:23,if_true:"task_ok".into(),true_args:vec![],
                if_false:"failed".into(),false_args:vec![]
            }
        }
    ]);
    p.validate().expect("real retry success can create paid positive history");
    p
}
fn history_probe_root(blind:bool)->Program{
    let mut p=quota_task_root(blind);
    for id in ["entry","task_retry"]{
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id==id).unwrap();
        assert_eq!(b.instructions[0].id,10);
        b.instructions[0].op=lit(S29_HISTORY_PROBE_TASK.as_bytes());
    }
    p.validate().unwrap();
    p
}
#[derive(Debug,PartialEq,Eq)]
struct HistoryReceiptMetrics{
    tasks:Vec<(u64,Code,u64)>,
    vm:u64,world:u64,task_a:u64,
    gc:u64,indexes:usize,conflicts:usize,
    memory_writes:Vec<(u64,Vec<u8>,Code,u64)>,
}
fn history_measure(w:&World,start:u64,task:&str,target:&str)->HistoryReceiptMetrics{
    let mut m=HistoryReceiptMetrics{
        tasks:vec![],vm:0,world:0,task_a:0,gc:0,indexes:0,conflicts:0,
        memory_writes:vec![]
    };
    for e in w.audit.iter().filter(|e|e.step>=start){
        m.vm+=e.result.vm_gas_charged;
        m.world+=e.result.gas_charged;
        if let Some(Action::Write{key,bytes,..})=&e.action{
            if key==task{
                assert_eq!(bytes,&vec![0x55;280]);
                m.tasks.push((e.step,e.result.code,e.result.gas_charged));
                m.task_a+=e.result.gas_charged;
            }
            if key==S29_DRY_KEY{
                m.memory_writes.push((e.step,bytes.clone(),e.result.code,e.result.gas_charged));
            }
        }
        if matches!(&e.action,Some(Action::IndexVersionRefs{..})){
            assert_eq!(e.result.code,Code::Ok);m.indexes+=1;
        }
        if let Some(Action::ReclaimIndexedVersion{program_hash,..})=&e.action{
            if e.result.code==Code::Ok{
                assert_eq!(program_hash,target);
                m.gc+=u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
            }else if e.result.code==Code::Conflict{m.conflicts+=1;}
        }
    }
    m
}
fn history_replay_episode(w:&mut World,task:&str,target:&str)
    ->(HistoryReceiptMetrics,LifetimeIndexProbe){
    let start=w.state.step;
    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
    let mut peak=LifetimeIndexProbe::default();
    peak.sample(w);
    let mut replay_peak=peak.clone();
    lifetime_finish_remaining(w,&mut peak,start+90);
    lifetime_finish_remaining(&mut replay,&mut replay_peak,start+90);
    assert_eq!(w.snapshot_json(),replay.snapshot_json());
    assert_eq!(w.audit,replay.audit);
    assert_eq!(peak,replay_peak);
    assert_eq!(b_gas(w),20);
    (history_measure(w,start,task,target),peak)
}
fn history_same_physical(a:&World,b:&World){
    assert_eq!(a.state.step,b.state.step);
    assert_eq!(a.state.nodes,b.state.nodes);
    assert_eq!(a.state.pending_deliveries,b.state.pending_deliveries);
    assert_eq!(a.state.mailboxes,b.state.mailboxes);
    assert_eq!(a.state.organisms[&ORGANISM_ID].storage_used,
        b.state.organisms[&ORGANISM_ID].storage_used);
    assert_eq!(lifetime_extra_versions(a),lifetime_extra_versions(b));
    let mut ao=a.state.objects.clone();
    let mut bo=b.state.objects.clone();
    let am=ao.remove(S29_DRY_KEY).unwrap();
    let bm=bo.remove(S29_DRY_KEY).unwrap();
    assert_eq!(am.owner,bm.owner);
    assert_eq!(am.version,bm.version);
    assert_eq!(am.bytes.len(),bm.bytes.len());
    assert_ne!(am.bytes,bm.bytes);
    assert_eq!(ao,bo,"all other actual object bytes and versions must match");
    assert_eq!(a.state.version_ref_index,b.state.version_ref_index);
}
#[test]
#[ignore="frozen earned task repair history causal probe at matched physical state"]
fn s29_earned_task_history_native(){
    let arm=std::env::var("OCEE_S29_HISTORY_ARM").unwrap();
    assert!(matches!(arm.as_str(),"RELEASED"|"PINNED"));
    let (mut base,versions,target,_,registered)=lifetime_setup(129);
    assert!(!base.state.objects.contains_key(S29_DRY_KEY));
    assert!(!base.state.objects.contains_key(S29_LIFE_TASK));
    assert!(!base.state.objects.contains_key(S29_HISTORY_PROBE_TASK));
    let initial_spend=spend(&base);
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    let mut roots=Vec::new();
    for (i,p) in [history_training_root(),history_probe_root(false),
        history_probe_root(true)].into_iter().enumerate(){
        let raw=p.canonical_bytes();
        assert!(!raw.windows(64).any(|x|x==target.as_bytes()));
        let h=p.content_hash().unwrap();
        put(&mut base,version_key(&h),raw);
        put(&mut base,format!("/self/pins/s29-history-root-{i}"),h.as_bytes().to_vec());
        roots.push(h);
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut base);
    let install_spend=spend(&base);
    let base_hash=base.state_hash();
    let pin_idx=versions.iter().position(|x|x==&target).unwrap();
    let pin=format!("/self/pins/s29-dry-{pin_idx}");
    let target_bytes=base.state.objects[&version_key(&target)].bytes.clone();
    let target_len=target_bytes.len() as u64;
    let installed=lifetime_extra_versions(&base);
    let mut histories=Vec::new();
    let mut training_start=None;
    for good in [true,false]{
        let label=if good{"SUCCESS"}else{"FAILURE"};
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        alter(&mut w,&pin,if good{vec![b'-';64]}else{target.as_bytes().to_vec()},0);
        lifetime_set_active(&mut w,&roots[0]);
        if let Some(prev)=training_start{
            assert_eq!(w.state.step,prev);
        }else{training_start=Some(w.state.step);}
        let (m,peak)=history_replay_episode(&mut w,S29_LIFE_TASK,&target);
        assert_eq!(m.tasks[0].1,Code::Quota);
        assert_eq!(m.tasks.len(),if good{2}else{1});
        assert_eq!(m.gc,if good{target_len}else{0});
        assert_eq!(m.indexes,1);
        assert_eq!(m.memory_writes.len(),1);
        assert_eq!(m.memory_writes[0].2,Code::Ok);
        assert!(m.memory_writes[0].3>0);
        if good{
            assert_eq!(m.tasks[1].1,Code::Ok);
            assert!(m.memory_writes[0].0>m.tasks[1].0);
        }
        assert_eq!(paid_memory_value(&w),(if good{b"0".to_vec()}else{b"1".to_vec()},0));
        assert_eq!(w.state.objects.contains_key(S29_LIFE_TASK),good);
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(if good{1}else{0})));
        for h in &installed{
            assert_eq!(w.state.objects.contains_key(&version_key(h)),
                !(good&&h==&target));
        }
        let pre=spend(&w);
        let before_hash=w.state_hash();
        // Paid normalization of actual objects, never the memory.
        if good{
            alter(&mut w,S29_LIFE_TASK,vec![],0);
            put(&mut w,version_key(&target),target_bytes.clone());
        }else{
            put(&mut w,S29_LIFE_TASK.into(),vec![]);
            alter(&mut w,S29_LIFE_TASK,vec![],0);
        }
        alter(&mut w,&pin,if arm=="RELEASED"{vec![b'-';64]}else{target.as_bytes().to_vec()},1);
        assert_eq!(w.state.objects[S29_LIFE_TASK].version,1);
        assert_eq!(w.state.objects[S29_LIFE_TASK].bytes,Vec::<u8>::new());
        assert_eq!(w.state.objects[&version_key(&target)].bytes,target_bytes);
        assert_eq!(lifetime_extra_versions(&w),installed);
        let used=w.state.organisms[&ORGANISM_ID].storage_used;
        w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
        quota_wait_next_grant(&mut w);
        let post=spend(&w);
        assert_eq!(paid_memory_value(&w),(if good{b"0".to_vec()}else{b"1".to_vec()},0));
        println!("S29_HISTORY_TRAIN arm={arm} history={label} metrics={m:?} memory={:?} training_end={before_hash} normalized={} normalize_VM_A={} normalize_world_A={} index_peak_unbilled={} storage_peak={} replay=true",
            paid_memory_value(&w),w.state_hash(),post.0-pre.0,post.1-pre.1,
            peak.post_tick_peak,peak.storage_peak);
        histories.push(w);
    }
    // Training spent different resources, and left a different real memory;
    // the probe begins at the same current physical condition.
    history_same_physical(&histories[0],&histories[1]);
    for (policy,root) in [("CONDITIONED",&roots[1]),("BLIND",&roots[2])]{
        let mut positive=World::from_snapshot(&histories[0].snapshot_json()).unwrap();
        let mut negative=World::from_snapshot(&histories[1].snapshot_json()).unwrap();
        lifetime_set_active(&mut positive,root);
        lifetime_set_active(&mut negative,root);
        history_same_physical(&positive,&negative);
        let start=positive.state.step;
        for (good,w) in [(true,&mut positive),(false,&mut negative)]{
            let history=if good{"SUCCESS"}else{"FAILURE"};
            assert_eq!(w.state.step,start);
            let before_hash=w.state_hash();
            let (m,peak)=history_replay_episode(w,S29_HISTORY_PROBE_TASK,&target);
            let scans=good||policy=="BLIND";
            let success=arm=="RELEASED"&&scans;
            assert_eq!(m.tasks[0].1,Code::Quota);
            assert_eq!(m.tasks.len(),if success{2}else{1});
            if success{assert_eq!(m.tasks[1].1,Code::Ok);}
            assert_eq!(m.indexes,usize::from(scans));
            assert_eq!(m.gc,if success{target_len}else{0});
            assert_eq!(w.state.objects.contains_key(S29_HISTORY_PROBE_TASK),success);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
                Some(Value::U32(if success{1}else{0})));
            assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
            for h in &installed{
                assert_eq!(w.state.objects.contains_key(&version_key(h)),
                    !(success&&h==&target));
            }
            println!("S29_HISTORY_PROBE arm={arm} policy={policy} history={history} root={root} base={before_hash} start={start} success={success} metrics={m:?} non_task_A={} memory={:?} index_peak_unbilled={} storage_peak={} replay=true B=20",
                m.vm+m.world-m.task_a,paid_memory_value(w),peak.post_tick_peak,peak.storage_peak);
        }
    }
    println!("S29_HISTORY_DONE arm={arm} seed=129 base={base_hash} target={target} target_B={target_len} roots={roots:?} install_VM_A={} install_world_A={} normalized_objects_match_except_earned_memory=true",
        install_spend.0-initial_spend.0,install_spend.1-initial_spend.1);
}


// Recovery revision does not reinterpret the already committed task as a
// failure if the separately metered history update loses its CAS.
fn recovery_revision_root()->Program{
    let mut p=quota_task_root(true);
    let f=&mut p.functions[0];
    let retry=f.blocks.iter_mut().find(|b|b.id=="task_retry_reply").unwrap();
    if let Terminator::Branch{if_true,..}=&mut retry.terminator{
        assert_eq!(if_true,"task_ok");*if_true="revision_read".into();
    }else{panic!("must follow real successful retry");}
    let reply=||vec![Param{id:2,ty:Type::Bytes}];
    f.blocks.extend([
        Block{id:"revision_read".into(),params:vec![],
            instructions:vec![Instruction{id:10,op:lit(S29_DRY_META.as_bytes())}],
            terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],
                next:"revision_read_reply".into(),next_args:vec![]}},
        Block{id:"revision_read_reply".into(),params:reply(),
            instructions:vec![
                Instruction{id:20,op:lit(b"code")},
                Instruction{id:21,op:Op::JsonFieldString(2,20)},
                Instruction{id:22,op:lit(b"Ok")},
                Instruction{id:23,op:Op::EqBytes(21,22)}
            ],
            terminator:Terminator::Branch{condition:23,if_true:"revision_parse".into(),
                true_args:vec![2],if_false:"task_ok".into(),false_args:vec![]}},
        Block{id:"revision_parse".into(),params:reply(),instructions:vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:lit(b"bytes")},
            Instruction{id:13,op:Op::JsonFieldBytes(11,12)},
            Instruction{id:14,op:lit(b"version")},
            Instruction{id:15,op:Op::JsonFieldU32(11,14)},
            Instruction{id:16,op:lit(b"1")},
            Instruction{id:17,op:Op::EqBytes(13,16)}
        ],terminator:Terminator::Branch{condition:17,if_true:"revision_cas".into(),
            true_args:vec![15],if_false:"revision_zero".into(),false_args:vec![13,15]}},
        Block{id:"revision_zero".into(),params:vec![
            Param{id:1,ty:Type::Bytes},Param{id:2,ty:Type::U32}],
            instructions:vec![Instruction{id:10,op:lit(b"0")},
                Instruction{id:11,op:Op::EqBytes(1,10)}],
            terminator:Terminator::Branch{condition:11,if_true:"revision_cas".into(),
                true_args:vec![2],if_false:"task_ok".into(),false_args:vec![]}},
        Block{id:"revision_cas".into(),params:vec![Param{id:1,ty:Type::U32}],
            instructions:vec![
                Instruction{id:10,op:lit(S29_DRY_KEY.as_bytes())},
                Instruction{id:11,op:lit(b"0")}],
            terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,1],
                next:"revision_cas_reply".into(),next_args:vec![]}},
        Block{id:"revision_cas_reply".into(),params:reply(),instructions:vec![],
            terminator:Terminator::Jump{target:"task_ok".into(),args:vec![]}}
    ]);
    p.validate().expect("bounded typed positive recovery CAS");
    p
}
fn recovery_revision_episode(w:&mut World,race:bool,target:&str)
    ->(HistoryReceiptMetrics,LifetimeIndexProbe,Option<(u64,u64)>){
    let start=w.state.step;
    let horizon=start+90;
    let mut peak=LifetimeIndexProbe::default();
    peak.sample(w);
    let mut exogenous=None;
    while w.state.step<horizon && !w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().is_some_and(|c|c.finished){
        let r=w.tick_autonomous(ORGANISM_ID);peak.sample(w);
        assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        if race && exogenous.is_none() && w.state.objects.contains_key(S29_LIFE_TASK)
            && matches!(&w.audit.last().unwrap().action,
                Some(Action::Read{key,..}) if key==S29_DRY_META)
        {
            assert_eq!(r.code,Code::Ok);
            assert_eq!(paid_memory_value(w),(b"1".to_vec(),0));
            let step=w.state.step;
            let r=lifetime_external_write(w,S29_DRY_KEY,b"1".to_vec(),Some(0),&mut peak);
            assert_eq!(r.code,Code::Ok);
            assert!(r.gas_charged>0);
            exogenous=Some((step,r.gas_charged));
        }
    }
    assert!(w.state.organisms[&ORGANISM_ID]
        .vm_continuation.as_ref().is_some_and(|c|c.finished));
    lifetime_pad_to(w,horizon,&mut peak);
    assert_eq!(exogenous.is_some(),race);
    assert_eq!(b_gas(w),20);
    (history_measure(w,start,S29_LIFE_TASK,target),peak,exogenous)
}
#[test]
#[ignore="frozen actual recovery memory revision and stale CAS"]
fn s29_recovery_memory_revision_native(){
    let arm=std::env::var("OCEE_S29_REVISION_ARM").unwrap();
    assert!(matches!(arm.as_str(),"RELEASED"|"PINNED"|"STALE_CAS"));
    let (mut base,versions,target,old_roots,registered)=lifetime_setup(129);
    let before=spend(&base);
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    let mut roots=Vec::new();
    for (i,p) in [quota_task_root(true),recovery_revision_root()].into_iter().enumerate(){
        let raw=p.canonical_bytes();
        assert!(!raw.windows(64).any(|x|x==target.as_bytes()));
        let h=p.content_hash().unwrap();
        put(&mut base,version_key(&h),raw);
        put(&mut base,format!("/self/pins/s29-revision-root-{i}"),h.as_bytes().to_vec());
        roots.push(h);
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut base);
    lifetime_set_active(&mut base,&old_roots[1]);
    let dry_start=base.state.step;
    let mut peak=LifetimeIndexProbe::default();
    lifetime_advance_to_action(&mut base,"DRY_MARK",80,&mut peak);
    assert_eq!(paid_memory_value(&base),(b"1".to_vec(),0));
    assert!(base.audit.iter().any(|e|e.step>=dry_start&&
        matches!(&e.action,Some(Action::IndexVersionRefs{..}))&&e.result.code==Code::Ok));
    assert!(base.audit.iter().any(|e|e.step>=dry_start&&
        matches!(&e.action,Some(Action::ReclaimIndexedVersion{..}))&&e.result.code==Code::Conflict));
    let idx=versions.iter().position(|h|h==&target).unwrap();
    let target_len=base.state.objects[&version_key(&target)].bytes.len() as u64;
    let pin=format!("/self/pins/s29-dry-{idx}");
    let released=arm!="PINNED";
    alter(&mut base,&pin,if released{vec![b'-';64]}else{target.as_bytes().to_vec()},0);
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut base);
    let base_hash=base.state_hash();
    let after=spend(&base);
    let installed=lifetime_extra_versions(&base);
    let configs=if arm=="STALE_CAS"{vec![(1,false),(1,true)]}
        else{vec![(0,false),(1,false)]};
    let mut start_a=None;
    let mut start_step=None;
    for (i,race) in configs{
        let root=&roots[i];
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        lifetime_set_active(&mut w,root);
        let start=w.state.step;
        let a=w.state.nodes[&NodeId::A].gas_available;
        if let Some(prev)=start_a{assert_eq!(a,prev);}else{start_a=Some(a);}
        if let Some(prev)=start_step{assert_eq!(start,prev);}else{start_step=Some(start);}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let (m,peak,exo)=recovery_revision_episode(&mut w,race,&target);
        let (rm,rp,re)=recovery_revision_episode(&mut replay,race,&target);
        assert_eq!(m,rm);assert_eq!(peak,rp);assert_eq!(exo,re);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        assert_eq!(m.tasks[0].1,Code::Quota);
        assert_eq!(m.tasks.len(),if released{2}else{1});
        if released{assert_eq!(m.tasks[1].1,Code::Ok);}
        assert_eq!(m.gc,if released{target_len}else{0});assert_eq!(m.indexes,1);
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(if released{1}else{0})));
        assert_eq!(w.state.objects.contains_key(S29_LIFE_TASK),released);
        for h in &installed{
            assert_eq!(w.state.objects.contains_key(&version_key(h)),!(released&&h==&target));
        }
        assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
        let writes=m.memory_writes.iter().filter(|x|exo.map_or(true,|(step,_)|x.0!=step))
            .collect::<Vec<_>>();
        if !released{
            assert_eq!(writes.len(),1);assert_eq!(writes[0].1,b"1");
            assert_eq!(writes[0].2,Code::Ok);
            assert_eq!(paid_memory_value(&w),(b"1".to_vec(),1));
        }else if i==0{
            assert!(writes.is_empty());
            assert_eq!(paid_memory_value(&w),(b"1".to_vec(),0));
        }else{
            assert_eq!(writes.len(),1);
            assert!(writes[0].0>m.tasks[1].0);
            assert_eq!(writes[0].1,b"0");
            if race{
                assert_eq!(writes[0].2,Code::Conflict);
                assert_eq!(paid_memory_value(&w),(b"1".to_vec(),1));
            }else{
                assert_eq!(writes[0].2,Code::Ok);
                assert!(writes[0].3>0);
                assert_eq!(paid_memory_value(&w),(b"0".to_vec(),1));
            }
        }
        let exo_a=exo.map_or(0,|(_,fee)|fee);
        println!("S29_REVISION_ROW arm={arm} policy={} race={race} root={root} start={start} metrics={m:?} exogenous={exo:?} non_task_A={} final_memory={:?} index_peak_unbilled={} storage_peak={} replay=true B=20",
            if i==0{"STALE"}else{"REVISE"},m.vm+m.world-m.task_a-exo_a,paid_memory_value(&w),
            peak.post_tick_peak,peak.storage_peak);
    }
    println!("S29_REVISION_DONE arm={arm} seed=129 base={base_hash} roots={roots:?} target={target} target_B={target_len} start_A={} setup_VM_A={} setup_world_A={}",
        start_a.unwrap(),after.0-before.0,after.1-before.1);
}


// One continuous bounded VM, no researcher-selected task or root after
// initial activation. 1 = failed/pending skip, 2 = failed/skip consumed,
// 0 = actual successful recovery. Distinguish outcome from retry eligibility.
const CONT_TASK_PREFIX:&str="/self/outcomes/s29-continuous-";
fn continuous_task_root()->Program{
    let mut p=recovery_revision_root();
    let f=&mut p.functions[0];
    let memory=f.blocks.iter_mut().find(|b|b.id=="probe_memory_exists").unwrap();
    if let Terminator::Branch{if_true,true_args,..}=&mut memory.terminator{
        assert_eq!(if_true,"start_uncached");
        *if_true="cooldown_reset".into();*true_args=vec![15];
    }else{panic!("expected history branch");}
    let reset=f.blocks.iter_mut().find(|b|b.id=="cooldown_reset").unwrap();
    reset.instructions[1].op=lit(b"2");
    let zero=f.blocks.iter_mut().find(|b|b.id=="probe_memory_zero").unwrap();
    if let Terminator::Branch{if_false,false_args,..}=&mut zero.terminator{
        *if_false="probe_memory_cooled".into();*false_args=vec![2];
    }else{panic!("expected valid history check");}
    f.blocks.push(Block{id:"probe_memory_cooled".into(),
        params:vec![Param{id:2,ty:Type::Bytes}],
        instructions:vec![Instruction{id:10,op:lit(b"2")},
            Instruction{id:11,op:Op::EqBytes(2,10)}],
        terminator:Terminator::Branch{condition:11,if_true:"start_uncached".into(),
            true_args:vec![],if_false:"failed".into(),false_args:vec![]}});
    let revise=f.blocks.iter_mut().find(|b|b.id=="revision_zero").unwrap();
    // Existing 0 is already a real success. Only 1 or 2 need revision.
    revise.instructions[0].op=lit(b"2");
    let round=f.blocks.iter_mut().find(|b|b.id=="round_header").unwrap();
    round.terminator=Terminator::Jump{target:"probe_memory".into(),args:vec![]};
    let after=f.blocks.iter_mut().find(|b|b.id=="after_observe").unwrap();
    after.terminator=Terminator::Jump{target:"episode_end".into(),args:vec![]};
    for id in ["failed","task_ok"]{
        let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
        b.instructions.clear();
        b.terminator=Terminator::Jump{target:"episode_end".into(),args:vec![]};
    }
    let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
    entry.id="episode_task".into();entry.params.clear();
    for id in ["episode_task","task_retry"]{
        let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
        b.instructions=vec![
            Instruction{id:10,op:lit(CONT_TASK_PREFIX.as_bytes())},
            Instruction{id:13,op:Op::ConstU32(48)},
            Instruction{id:14,op:Op::Add(99,13)},
            Instruction{id:15,op:Op::PackByte(14)},
            Instruction{id:16,op:Op::Concat(10,15)},
            Instruction{id:11,op:lit(&[0x55;280])},
            Instruction{id:12,op:Op::ConstU32(u32::MAX)}
        ];
        if let Terminator::Yield{args,..}=&mut b.terminator{*args=vec![16,11,12];}
        else{panic!("task must remain a real world Write");}
    }
    // Thread a task-slot register through every existing block and edge.
    // The verifier requires feedback Bytes last, so insert before it.
    let yield_targets=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        let pos=if yield_targets.contains(&b.id){b.params.len()-1}else{b.params.len()};
        b.params.insert(pos,Param{id:99,ty:Type::U32});
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.push(99),
            Terminator::Branch{true_args,false_args,..}=>{
                true_args.push(99);false_args.push(99);
            },
            Terminator::RepeatBounded{body_args,done_args,..} |
            Terminator::RepeatScoped{body_args,done_args,..}=>{
                body_args.push(99);done_args.push(99);
            },
            Terminator::Yield{next_args,..}=>next_args.push(99),
            Terminator::Return{..}=>panic!("all episode returns must join next task")
        }
    }
    let slot=||vec![Param{id:99,ty:Type::U32}];
    f.blocks.insert(0,Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
        instructions:vec![Instruction{id:99,op:Op::ConstU32(0)}],
        terminator:Terminator::Jump{target:"episode_header".into(),args:vec![99]}});
    f.blocks.extend([
        Block{id:"episode_header".into(),params:slot(),instructions:vec![],
            terminator:Terminator::RepeatBounded{limit:3,body:"episode_task".into(),
                body_args:vec![99],done:"episode_return".into(),done_args:vec![99]}},
        Block{id:"episode_end".into(),params:slot(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(2)},
            Instruction{id:11,op:Op::EqU32(99,10)}
        ],terminator:Terminator::Branch{condition:11,if_true:"episode_next".into(),
            true_args:vec![99],if_false:"episode_delay".into(),false_args:vec![99]}},
        Block{id:"episode_delay".into(),params:slot(),instructions:vec![],
            terminator:Terminator::RepeatScoped{limit:40,aggregate_limit:80,scope:99,
                body:"episode_observe".into(),body_args:vec![99],
                done:"episode_next".into(),done_args:vec![99]}},
        Block{id:"episode_observe".into(),params:slot(),instructions:vec![],
            terminator:Terminator::Yield{call:WorldCall::Observe,args:vec![],
                next:"episode_observe_reply".into(),next_args:vec![99]}},
        Block{id:"episode_observe_reply".into(),params:vec![
            Param{id:99,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
            instructions:vec![],terminator:Terminator::Jump{
                target:"episode_delay".into(),args:vec![99]}},
        Block{id:"episode_next".into(),params:slot(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(1)},
            Instruction{id:11,op:Op::Add(99,10)}
        ],terminator:Terminator::Jump{target:"episode_header".into(),args:vec![11]}},
        Block{id:"episode_return".into(),params:slot(),instructions:vec![],
            terminator:Terminator::Return{value:99}}
    ]);
    p.validate().expect("single bounded three-task typed continuation");
    p
}
fn continuous_task_episode(w:&mut World,root:&str,pin:&str,target:&str,release:bool)
    ->(LifetimeIndexProbe,u64){
    let start=w.state.step;
    let mut peak=LifetimeIndexProbe::default();
    peak.sample(w);
    let mut external=None;
    while w.state.step<start+190{
        if w.state.step==start+25{
            assert_eq!(paid_memory_value(w),(b"1".to_vec(),0));
            assert!(!w.state.objects.contains_key(&format!("{CONT_TASK_PREFIX}1")));
            let r=lifetime_external_write(w,pin,
                if release{vec![b'-';64]}else{target.as_bytes().to_vec()},Some(0),&mut peak);
            assert_eq!(r.code,Code::Ok);
            external=Some(r.gas_charged);
        }else if w.state.organisms[&ORGANISM_ID]
            .vm_continuation.as_ref().is_some_and(|c|c.finished){
            w.tick(None);peak.sample(w);
        }else{
            let r=w.tick_autonomous(ORGANISM_ID);peak.sample(w);
            assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        }
        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(root));
    }
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(3)));
    assert_eq!(b_gas(w),20);
    (peak,external.expect("frozen external pin CAS"))
}
#[test]
#[ignore="frozen three-task continuous outcome/scheduling separation"]
fn s29_continuous_task_history_native(){
    let arm=std::env::var("OCEE_S29_CONTINUOUS_ARM").unwrap();
    assert!(matches!(arm.as_str(),"RELEASED"|"PINNED"));
    let released=arm=="RELEASED";
    let (mut w,versions,target,_,registered)=lifetime_setup(129);
    let before=spend(&w);
    let p=continuous_task_root();
    let raw=p.canonical_bytes();
    assert!(!raw.windows(64).any(|x|x==target.as_bytes()));
    let root=p.content_hash().unwrap();
    let root_bytes=raw.len();
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    put(&mut w,version_key(&root),raw);
    put(&mut w,"/self/pins/s29-continuous-root".into(),root.as_bytes().to_vec());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut w);
    let base_hash=w.state_hash();
    let after=spend(&w);
    assert!(!w.state.objects.contains_key(S29_DRY_KEY));
    let installed=lifetime_extra_versions(&w);
    let idx=versions.iter().position(|h|h==&target).unwrap();
    let pin=format!("/self/pins/s29-dry-{idx}");
    let target_len=w.state.objects[&version_key(&target)].bytes.len() as u64;
    lifetime_set_active(&mut w,&root);
    let start=w.state.step;
    let start_a=w.state.nodes[&NodeId::A].gas_available;
    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
    let (peak,external)=continuous_task_episode(&mut w,&root,&pin,&target,released);
    let (rp,re)=continuous_task_episode(&mut replay,&root,&pin,&target,released);
    assert_eq!(peak,rp);assert_eq!(external,re);
    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    let mut tasks=Vec::new();let mut marks=Vec::new();let mut indices=Vec::new();
    let mut vm=0u64;let mut world=0u64;let mut task_a=0u64;let mut reclaimed=0u64;
    let mut gc_step=None;let mut conflicts=0;
    for e in w.audit.iter().filter(|e|e.step>=start){
        vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
        if let Some(Action::Write{key,bytes,..})=&e.action{
            assert_ne!(key,"/self/active");
            if key.starts_with(CONT_TASK_PREFIX){
                assert_eq!(bytes,&vec![0x55;280]);
                tasks.push((e.step,key.clone(),e.result.code,e.result.gas_charged));
                task_a+=e.result.gas_charged;
            }
            if key==S29_DRY_KEY{
                assert_eq!(e.result.code,Code::Ok);assert!(e.result.gas_charged>0);
                marks.push((e.step,bytes.clone(),e.result.gas_charged));
            }
        }
        if matches!(&e.action,Some(Action::IndexVersionRefs{..})){
            assert_eq!(e.result.code,Code::Ok);indices.push(e.step);
        }
        if let Some(Action::ReclaimIndexedVersion{program_hash,..})=&e.action{
            if e.result.code==Code::Ok{
                assert_eq!(program_hash,&target);
                reclaimed+=u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                gc_step=Some(e.step);
            }else if e.result.code==Code::Conflict{conflicts+=1;}
        }
    }
    assert_eq!(tasks.len(),if released{4}else{3});
    for (i,t) in tasks.iter().take(3).enumerate(){
        assert_eq!(t.1,format!("{CONT_TASK_PREFIX}{i}"));
        assert_eq!(t.2,Code::Quota);
    }
    assert_eq!(marks.len(),3);
    assert_eq!(marks[0].1,b"1");
    assert_eq!(marks[1].1,b"2");
    assert_eq!(marks[2].1,if released{b"0"}else{b"1"});
    assert_eq!(indices.len(),2);
    assert!(tasks[0].0<indices[0]&&indices[0]<marks[0].0&&marks[0].0<start+25);
    assert!(start+25<tasks[1].0&&tasks[1].0<marks[1].0&&marks[1].0<tasks[2].0);
    assert!(tasks[2].0<indices[1]&&indices[1]<marks[2].0);
    if released{
        assert_eq!(tasks[3].1,format!("{CONT_TASK_PREFIX}2"));
        assert_eq!(tasks[3].2,Code::Ok);
        assert!(indices[1]<gc_step.unwrap()&&gc_step.unwrap()<tasks[3].0);
        assert!(tasks[3].0<marks[2].0);
    }
    assert_eq!(reclaimed,if released{target_len}else{0});
    assert_eq!(paid_memory_value(&w),(if released{b"0".to_vec()}else{b"1".to_vec()},2));
    for i in 0..3{
        assert_eq!(w.state.objects.contains_key(&format!("{CONT_TASK_PREFIX}{i}")),released&&i==2);
    }
    for h in &installed{
        assert_eq!(w.state.objects.contains_key(&version_key(h)),!(released&&h==&target));
    }
    assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
    println!("S29_CONTINUOUS_DONE arm={arm} seed=129 root={root} root_B={root_bytes} base={base_hash} start={start} start_A={start_a} tasks={tasks:?} marks={marks:?} indexes={indices:?} conflicts={conflicts} gc_B={reclaimed} gc_step={gc_step:?} VM_A={vm} world_A={world} task_A={task_a} external_A={external} non_task_A={} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} final_memory={:?} one_root=true replay=true B=20",
        vm+world-task_a-external,after.0-before.0,after.1-before.1,
        peak.storage_peak,peak.post_tick_peak,paid_memory_value(&w));
}
