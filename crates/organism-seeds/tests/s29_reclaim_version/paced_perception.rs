

// Pacing is executed by the real VM, not the host scheduler. Only a
// confirmed unchanged receipt enters the paid bounded delay.
fn feedback_paced_root()->Program{
    let mut p=prefix_receipt_root(true);
    let f=&mut p.functions[0];
    let h=f.blocks.iter_mut().find(|b|b.id=="offer_poll_header").unwrap();
    if let Terminator::RepeatScoped{limit,aggregate_limit,..}=&mut h.terminator{
        assert_eq!((*limit,*aggregate_limit),(32,96));
        *limit=12;*aggregate_limit=36;
    }else{panic!("expected scoped polling");}
    let b=f.blocks.iter_mut().find(|b|b.id=="receipt_cached").unwrap();
    if let Terminator::Branch{if_false,..}=&mut b.terminator{
        assert_eq!(if_false,"offer_poll_header");
        *if_false="paced_wait_0".into();
    }else{panic!("expected confirmed receipt branch");}
    let ctx=b.params.clone();
    assert_eq!(ctx.iter().map(|p|p.id).collect::<Vec<_>>(),vec![99,97,98,96]);
    for i in 0..3{
        let wait=format!("paced_wait_{i}");
        let reply=format!("paced_reply_{i}");
        let next=if i==2{"offer_poll_header".to_string()}else{format!("paced_wait_{}",i+1)};
        f.blocks.push(Block{id:wait,params:ctx.clone(),instructions:vec![],
            terminator:Terminator::Yield{call:WorldCall::Observe,args:vec![],
                next:reply.clone(),next_args:vec![99,97,98,96]}});
        let mut params=ctx.clone();params.push(Param{id:2,ty:Type::Bytes});
        f.blocks.push(Block{id:reply,params,instructions:vec![],
            terminator:Terminator::Jump{target:next,args:vec![99,97,98,96]}});
    }
    p.validate().expect("typed feedback-paced perception");p
}
// A finite feedback-conditioned counter, reset by real fresh identity.
fn adaptive_perception_root()->Program{
    let mut p=feedback_paced_root();
    let f=&mut p.functions[0];
    let yields=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        assert!(b.params.iter().all(|p|p.id!=93&&p.id!=92)&&
            b.instructions.iter().all(|i|i.id!=93&&i.id!=92));
        if b.id=="entry"{b.instructions.push(Instruction{id:93,op:Op::ConstU32(0)});}
        else{
            let pos=if yields.contains(&b.id){b.params.len()-1}else{b.params.len()};
            b.params.insert(pos,Param{id:93,ty:Type::U32});
        }
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.push(93),
            Terminator::Branch{true_args,false_args,..}=>{true_args.push(93);false_args.push(93);},
            Terminator::RepeatBounded{body_args,done_args,..}|
            Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.push(93);done_args.push(93);},
            Terminator::Yield{next_args,..}=>next_args.push(93),
            Terminator::Return{..}=>{}
        }
    }
    let fresh=f.blocks.iter_mut().find(|b|b.id=="receipt_fresh_read").unwrap();
    fresh.instructions.push(Instruction{id:92,op:Op::ConstU32(0)});
    if let Terminator::Yield{next_args,..}=&mut fresh.terminator{
        assert_eq!(next_args.pop(),Some(93));next_args.push(92);
    }else{panic!("expected fresh receipt lookup");}
    let cache=f.blocks.iter_mut().find(|b|b.id=="receipt_cached").unwrap();
    if let Terminator::Branch{if_false,..}=&mut cache.terminator{
        assert_eq!(if_false,"paced_wait_0");*if_false="adaptive_repeat".into();
    }else{panic!("expected confirmed repeat");}
    let ctx=cache.params.clone();
    assert_eq!(ctx.iter().map(|p|p.id).collect::<Vec<_>>(),vec![99,97,98,96,93]);
    f.blocks.extend([
        Block{id:"adaptive_repeat".into(),params:ctx.clone(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(2)},Instruction{id:11,op:Op::EqU32(93,10)}
        ],terminator:Terminator::Branch{condition:11,if_true:"paced_wait_0".into(),
            true_args:vec![99,97,98,96,93],if_false:"adaptive_increment".into(),
            false_args:vec![99,97,98,96,93]}},
        Block{id:"adaptive_increment".into(),params:ctx,instructions:vec![
            Instruction{id:10,op:Op::ConstU32(1)},Instruction{id:11,op:Op::Add(93,10)}
        ],terminator:Terminator::Jump{target:"offer_poll_header".into(),
            args:vec![99,97,98,96,11]}}
    ]);
    p.validate().expect("typed finite perception backoff");p
}
fn paced_tape(arm:&str)->Vec<(u64,usize)>{
    match arm{
        "STABLE"=>vec![(0,0),(16,1)],
        "PULSE"=>vec![(0,0),(7,1),(9,0)],
        "LATE"=>vec![(0,0),(40,1)],
        "SHIFTED_PULSE"=>vec![(0,0),(24,1),(26,0)],
        _=>panic!("unknown frozen tape")
    }
}
fn paced_episode(w:&mut World,root:&str,tape:&[(u64,usize)])
    ->(LifetimeIndexProbe,Vec<(u64,usize,u64,String)>,Option<u64>){
    paced_episode_horizon(w,root,tape,120)
}
fn paced_episode_horizon(w:&mut World,root:&str,tape:&[(u64,usize)],horizon:u64)
    ->(LifetimeIndexProbe,Vec<(u64,usize,u64,String)>,Option<u64>){
    let start=w.state.step;let mut peak=LifetimeIndexProbe::default();peak.sample(w);
    let mut pubs=Vec::new();let mut finished=None;
    while w.state.step<start+horizon{
        let offset=w.state.step-start;
        if let Some((_,slot))=tape.iter().find(|(at,_)|*at==offset){
            offer_publish(w,*slot);
            pubs.push((w.state.step,*slot,w.state.objects[OFFER_PUBLIC].version,w.state_hash()));
            peak.sample(w);
        }
        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){
            if finished.is_none(){finished=Some(w.state.step);}
            w.tick(None);
        }else{
            let r=w.tick_autonomous(ORGANISM_ID);
            assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        }
        peak.sample(w);
        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(root));
    }
    assert_eq!(b_gas(w),20);
    (peak,pubs,finished)
}
#[test]
#[ignore="frozen matched feedback-paced perception"]
fn s29_feedback_paced_perception_native(){
    paced_perception_impl(false);
}
#[test]
#[ignore="frozen finite feedback-conditioned perception backoff"]
fn s29_adaptive_perception_native(){
    paced_perception_impl(true);
}
fn paced_perception_impl(adaptive:bool){
    let arm=std::env::var("OCEE_S29_PACED_ARM").unwrap();
    let tape=paced_tape(&arm);
    let (mut base,_,target,_,registered)=lifetime_setup(129);
    let before=spend(&base);
    assert!(adaptive||arm!="SHIFTED_PULSE");
    let mut programs=vec![prefix_receipt_root(true),feedback_paced_root()];
    if adaptive{programs.push(adaptive_perception_root());}
    let roots=programs.into_iter()
        .map(|p|(p.content_hash().unwrap(),p.canonical_bytes())).collect::<Vec<_>>();
    let total=roots.iter().map(|(_,b)|b.len() as u64+64).sum::<u64>();
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+total;
    quota_wait_next_grant(&mut base);
    for (i,(h,b)) in roots.iter().enumerate(){
        assert!(!b.windows(64).any(|x|x==registered.as_bytes()||x==target.as_bytes()));
        put(&mut base,version_key(h),b.clone());
        put(&mut base,format!("/self/pins/s29-paced-root-{i}"),h.as_bytes().to_vec());
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+1200;
    quota_wait_next_grant(&mut base);
    let after=spend(&base);let base_hash=base.state_hash();
    let inventory=lifetime_extra_versions(&base);
    let mut common_start=None;let mut costs=Vec::new();
    for (policy,(root,raw)) in roots.iter().enumerate(){
        let paced=policy!=0;
        let expected_b=match arm.as_str(){
            "STABLE"=>true,"PULSE"=>policy!=1,"LATE"=>paced,
            "SHIFTED_PULSE"=>policy!=2,_=>unreachable!()};
        let label=["DENSE","PACED","ADAPT"][policy];
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        lifetime_set_active(&mut w,root);
        let start=w.state.step;let start_a=w.state.nodes[&NodeId::A].gas_available;
        if let Some(prev)=common_start{assert_eq!((start,start_a),prev);}
        else{common_start=Some((start,start_a));}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let (peak,pubs,finished)=paced_episode(&mut w,root,&tape);
        let (rp,rpubs,rf)=paced_episode(&mut replay,root,&tape);
        assert_eq!(peak,rp);assert_eq!(pubs,rpubs);assert_eq!(finished,rf);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        let mut reads=Vec::new();let mut execs=Vec::new();let mut tasks=Vec::new();
        let mut lookups=Vec::new();let mut observations=Vec::new();
        let mut vm=0u64;let mut world=0u64;let mut task_a=0u64;
        let mut poll_a=0u64;let mut observe_a=0u64;let mut lookup_a=0u64;
        let mut gas=0;
        for e in w.audit.iter().filter(|e|e.step>=start){
            vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
            if e.result.code==Code::Gas{gas+=1;}
            match &e.action{
                Some(Action::Read{key,..}) if key==OFFER_PUBLIC=>{
                    assert_eq!(e.result.code,Code::Ok);
                    let slot=tape.iter().rev().find(|(at,_)|start+*at<=e.step).unwrap().1;
                    assert_eq!(serde_json::from_slice::<TransformTask>(&e.result.payload).unwrap(),offer_fixture(slot));
                    reads.push((e.step,slot));poll_a+=e.result.gas_charged;
                },
                Some(Action::Read{key,..}) if key.starts_with("/sys/self-prefix/33/outcomes/s29-offer-")=>{
                    assert!(matches!(e.result.code,Code::Ok|Code::NotFound));
                    if e.result.code==Code::Ok{
                        assert_eq!(e.result.gas_charged,3);
                        assert_eq!(e.result.payload.len(),37);
                    }
                    lookups.push((e.step,key.clone(),e.result.code));lookup_a+=e.result.gas_charged;
                },
                Some(Action::Observe{..})=>{
                    assert!(paced);assert_eq!(e.result.code,Code::Ok);
                    observations.push(e.step);observe_a+=e.result.gas_charged;
                },
                Some(Action::Exec{program_hash,input,..})=>{
                    assert_eq!(program_hash,&registered);assert_eq!(e.result.code,Code::Ok);
                    let slot=execs.len();assert!(slot<2);
                    assert_eq!(input,&offer_fixture(slot).held_out_input);
                    assert_eq!(serde_json::from_slice::<Value>(&e.result.payload).unwrap(),
                        Value::U32(hidden_transform(129,input)));
                    assert!(reads.iter().any(|(at,s)|*at<e.step&&*s==slot));
                    execs.push((e.step,slot));
                },
                Some(Action::Write{key,bytes,..})=>{
                    let slot=tasks.len();assert!(slot<2);
                    assert_eq!(key,&format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8));
                    assert_eq!(e.result.code,Code::Ok);assert_eq!(e.result.gas_charged,20);
                    assert_bound_artifact(bytes,slot);
                    tasks.push((e.step,slot));task_a+=e.result.gas_charged;
                },
                Some(Action::IndexVersionRefs{..})|Some(Action::ReclaimIndexedVersion{..})=>
                    panic!("roomy tape must not maintain"),
                _=>{}
            }
        }
        let non_task=vm+world-task_a;
        let latencies=tasks.iter().map(|(step,slot)|step-start-tape.iter().find(|(_,s)|s==slot).unwrap().0)
            .collect::<Vec<_>>();
        println!("S29_PACED arm={arm} policy={} root={root} root_B={} base={base_hash} start={start} start_A={start_a} final_A={} finished={finished:?} return={:?} pubs={pubs:?} reads={reads:?} observes={observations:?} lookups={lookups:?} execs={execs:?} tasks={tasks:?} latencies={latencies:?} gas={gas} VM_A={vm} world_A={world} task_A={task_a} non_task_A={non_task} poll_A={poll_a} observe_A={observe_a} lookup_A={lookup_a} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} replay=true B=20",
            label,raw.len(),w.state.nodes[&NodeId::A].gas_available,
            w.state.organisms[&ORGANISM_ID].last_return,after.0-before.0,after.1-before.1,
            peak.storage_peak,peak.post_tick_peak);
        assert!(finished.is_some());assert_eq!(gas,0);
        let expected=if expected_b{2}else{1};
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(4*expected as u32+1)));
        assert_eq!(execs.len(),expected);assert_eq!(tasks.len(),expected);
        assert_eq!(reads.iter().any(|(_,s)|*s==1),expected_b);
        if paced{assert!(!observations.is_empty());}else{assert!(observations.is_empty());}
        if policy==2{
            assert!(reads.iter().any(|(t,_)|*t==start+5));
            assert!(reads.iter().any(|(t,_)|*t==start+6));
            assert!(reads.iter().any(|(t,_)|*t==start+7));
            println!("S29_ADAPTIVE arm={arm} first_reads={:?} first_wait={:?}",
                &reads[..reads.len().min(8)],observations.first());
        }
        for slot in 0..3{
            let key=format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8);
            assert_eq!(w.state.objects.contains_key(&key),slot<expected);
            if slot<expected{let obj=&w.state.objects[&key];assert_eq!(obj.version,0);assert_bound_artifact(&obj.bytes,slot);}
        }
        for h in &inventory{assert!(w.state.objects.contains_key(&version_key(h)));}
        assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
        assert!(!w.state.objects.contains_key(S29_DRY_KEY));
        costs.push(non_task);
    }
    if arm=="STABLE"{assert!(costs[1]<costs[0]);if adaptive{assert!(costs[2]<costs[0]);}}
}


const EXPERIENCE_KEY:&str="/self/maintenance/s29-perception-experience";
fn experience_perception_root(use_experience:bool)->Program{
    let mut p=adaptive_perception_root();
    let f=&mut p.functions[0];
    let yields=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        assert!(b.params.iter().all(|p|p.id!=90&&p.id!=91)&&
            b.instructions.iter().all(|i|i.id!=90&&i.id!=91));
        if b.id=="entry"{
            b.instructions.extend([Instruction{id:90,op:Op::ConstU32(0)},Instruction{id:91,op:Op::ConstU32(0)}]);
        }else{
            let pos=if yields.contains(&b.id){b.params.len()-1}else{b.params.len()};
            b.params.insert(pos,Param{id:90,ty:Type::U32});
            b.params.insert(pos+1,Param{id:91,ty:Type::U32});
        }
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.extend([90,91]),
            Terminator::Branch{true_args,false_args,..}=>{true_args.extend([90,91]);false_args.extend([90,91]);},
            Terminator::RepeatBounded{body_args,done_args,..}|
            Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.extend([90,91]);done_args.extend([90,91]);},
            Terminator::Yield{next_args,..}=>next_args.extend([90,91]),
            Terminator::Return{..}=>{}
        }
    }
    let ctx=f.blocks.iter().find(|b|b.id=="adaptive_repeat").unwrap().params.clone();
    assert_eq!(ctx.iter().map(|p|p.id).collect::<Vec<_>>(),vec![99,97,98,96,93,90,91]);
    let args=vec![99,97,98,96,93,90,91];
    let mut reply=ctx.clone();reply.push(Param{id:2,ty:Type::Bytes});
    let entry=f.blocks.iter_mut().find(|b|b.id=="entry").unwrap();
    assert_eq!(entry.terminator,Terminator::Jump{target:"episode_header".into(),args:args.clone()});
    entry.instructions.push(Instruction{id:10,op:lit(EXPERIENCE_KEY.as_bytes())});
    entry.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],next:"experience_load".into(),next_args:args.clone()};
    let header=f.blocks.iter_mut().find(|b|b.id=="offer_poll_header").unwrap();
    if let Terminator::RepeatScoped{limit,aggregate_limit,..}=&mut header.terminator{
        *limit=20;*aggregate_limit=60;
    }else{panic!("expected polling header");}
    let ok=f.blocks.iter_mut().find(|b|b.id=="task_ok").unwrap();
    ok.instructions.extend([Instruction{id:10,op:Op::ConstU32(1)},Instruction{id:11,op:Op::Add(91,10)}]);
    if let Terminator::Jump{args,..}=&mut ok.terminator{
        assert_eq!(args.pop(),Some(91));args.push(11);
    }else{panic!("expected real success");}
    let repeat=f.blocks.iter_mut().find(|b|b.id=="adaptive_repeat").unwrap();
    if use_experience{
        repeat.instructions=vec![Instruction{id:10,op:Op::ConstU32(1)},
            Instruction{id:11,op:Op::EqU32(90,10)}];
        repeat.terminator=Terminator::Branch{condition:11,if_true:"experience_dense".into(),
            true_args:args.clone(),if_false:"experience_default".into(),false_args:args.clone()};
    }
    let ret=f.blocks.iter_mut().find(|b|b.id=="episode_return").unwrap();
    let original_return=ret.clone();
    ret.instructions=vec![Instruction{id:10,op:Op::ConstU32(2)},Instruction{id:11,op:Op::EqU32(91,10)}];
    ret.terminator=Terminator::Branch{condition:11,if_true:"experience_absent".into(),
        true_args:args.clone(),if_false:"experience_return".into(),false_args:args.clone()};
    f.blocks.extend([
        Block{id:"experience_load".into(),params:reply.clone(),instructions:vec![
            Instruction{id:10,op:lit(b"code")},Instruction{id:11,op:Op::JsonFieldString(2,10)},
            Instruction{id:12,op:lit(b"Ok")},Instruction{id:13,op:Op::EqBytes(11,12)}
        ],terminator:Terminator::Branch{condition:13,if_true:"experience_decode".into(),true_args:{
            let mut a=args.clone();a.push(2);a
        },if_false:"episode_header".into(),false_args:args.clone()}},
        Block{id:"experience_decode".into(),params:reply.clone(),instructions:vec![
            Instruction{id:10,op:lit(b"payload")},Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:lit(b"1")},Instruction{id:13,op:Op::EqBytes(11,12)}
        ],terminator:Terminator::Branch{condition:13,if_true:"experience_loaded".into(),
            true_args:args.clone(),if_false:"episode_header".into(),false_args:args.clone()}},
        Block{id:"experience_loaded".into(),params:ctx.clone(),instructions:vec![Instruction{id:10,op:Op::ConstU32(1)}],
            terminator:Terminator::Jump{target:"episode_header".into(),args:vec![99,97,98,96,93,10,91]}},
        Block{id:"experience_absent".into(),params:ctx.clone(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(0)},Instruction{id:11,op:Op::EqU32(90,10)}
        ],terminator:Terminator::Branch{condition:11,if_true:"experience_save".into(),
            true_args:args.clone(),if_false:"experience_return".into(),false_args:args.clone()}},
        Block{id:"experience_save".into(),params:ctx.clone(),instructions:vec![
            Instruction{id:10,op:lit(EXPERIENCE_KEY.as_bytes())},Instruction{id:11,op:lit(b"1")},
            Instruction{id:12,op:Op::ConstU32(u32::MAX)}
        ],terminator:Terminator::Yield{call:WorldCall::Write,args:vec![10,11,12],
            next:"experience_save_reply".into(),next_args:args.clone()}},
        Block{id:"experience_save_reply".into(),params:reply,instructions:vec![],
            terminator:Terminator::Jump{target:"experience_return".into(),args:args.clone()}},
        Block{id:"experience_return".into(),..original_return}
    ]);
    if use_experience{
        f.blocks.extend([
            Block{id:"experience_default".into(),params:ctx.clone(),instructions:vec![
                Instruction{id:10,op:Op::ConstU32(2)},Instruction{id:11,op:Op::EqU32(93,10)}
            ],terminator:Terminator::Branch{condition:11,if_true:"paced_wait_0".into(),
                true_args:args.clone(),if_false:"adaptive_increment".into(),false_args:args.clone()}},
            Block{id:"experience_dense".into(),params:ctx,instructions:vec![
                Instruction{id:10,op:Op::ConstU32(32)},Instruction{id:11,op:Op::EqU32(93,10)}
            ],terminator:Terminator::Branch{condition:11,if_true:"paced_wait_0".into(),
                true_args:args.clone(),if_false:"adaptive_increment".into(),false_args:args}}
        ]);
    }
    p.validate().expect("typed durable experience-conditioned pacing");p
}

#[test]
#[ignore="frozen durable experience reuse versus ignored record"]
fn s29_durable_perception_experience_native(){
    durable_experience_impl("POSITIVE");
}
#[test]
#[ignore="frozen negative transfer and naturally absent memory controls"]
fn s29_experience_transfer_limits_native(){
    let arm=std::env::var("OCEE_S29_EXPERIENCE_ARM").unwrap();
    assert!(matches!(arm.as_str(),"NEGATIVE_TRANSFER"|"ABSENT_EXPERIENCE"));
    durable_experience_impl(&arm);
}
#[test]
#[ignore="frozen resource-accounted experience transfer follow-up"]
fn s29_experience_transfer_accounted_native(){
    let arm=std::env::var("OCEE_S29_EXPERIENCE_ARM").unwrap();
    assert!(matches!(arm.as_str(),"NEGATIVE_TRANSFER"|"ABSENT_EXPERIENCE"));
    durable_experience_impl_accounted(&arm,true);
}
fn durable_experience_impl(arm:&str){
    durable_experience_impl_accounted(arm,false);
}
fn durable_experience_impl_accounted(arm:&str,accounted:bool){
    let absent=arm=="ABSENT_EXPERIENCE";
    let negative=arm=="NEGATIVE_TRANSFER";
    let (mut base,_,target,_,registered)=lifetime_setup(129);
    let before=spend(&base);
    let roots=[false,true].into_iter().map(|enable|{
        let p=experience_perception_root(enable);(p.content_hash().unwrap(),p.canonical_bytes())
    }).collect::<Vec<_>>();
    let total=roots.iter().map(|(_,b)|b.len() as u64+64).sum::<u64>();
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+total;
    quota_wait_next_grant(&mut base);
    for (i,(h,b)) in roots.iter().enumerate(){
        assert!(!b.windows(64).any(|x|x==registered.as_bytes()||x==target.as_bytes()));
        put(&mut base,version_key(h),b.clone());
        put(&mut base,format!("/self/pins/s29-experience-{i}"),h.as_bytes().to_vec());
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+1200;
    quota_wait_next_grant(&mut base);
    let after=spend(&base);let inventory=lifetime_extra_versions(&base);
    let mut starts=Vec::new();
    let mut absent_timeline=None;
    for (policy,(root,raw)) in roots.iter().enumerate(){
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        for phase in 0..2{
            if phase==1{quota_wait_next_grant(&mut w);}
            lifetime_set_active(&mut w,root);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let start=w.state.step;let start_a=w.state.nodes[&NodeId::A].gas_available;
            if policy==0{starts.push((start,start_a));}else{assert_eq!(starts[phase],(start,start_a));}
            let tape=if phase==0{
                if absent{vec![(0,0)]}else{vec![(0,0),(7,1),(9,0)]}
            }else if negative{vec![(0,2),(40,3)]}
            else{vec![(0,2),(9,3),(11,2)]};
            let expected=if phase==0{
                if absent{vec![0]}else{vec![0,1]}
            }else if absent||(negative&&policy==1)||(!negative&&policy==0){vec![2]}
            else{vec![2,3]};
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let horizon=if accounted&&negative&&phase==1{180}else{120};
            let (peak,pubs,finished)=paced_episode_horizon(&mut w,root,&tape,horizon);
            let (rp,rpubs,rf)=paced_episode_horizon(&mut replay,root,&tape,horizon);
            assert_eq!(peak,rp);assert_eq!(pubs,rpubs);assert_eq!(finished,rf);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let mut reads=Vec::new();let mut execs=Vec::new();let mut tasks=Vec::new();
            let mut observations=Vec::new();let mut marker_reads=Vec::new();let mut marker_writes=Vec::new();
            let mut vm=0u64;let mut world=0u64;let mut task_a=0u64;let mut marker_a=0u64;
            for e in w.audit.iter().filter(|e|e.step>=start){
                vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
                assert_ne!(e.result.code,Code::Gas);
                match &e.action{
                    Some(Action::Read{key,..}) if key==OFFER_PUBLIC=>{
                        assert_eq!(e.result.code,Code::Ok);
                        let slot=tape.iter().rev().find(|(at,_)|start+*at<=e.step).unwrap().1;
                        assert_eq!(serde_json::from_slice::<TransformTask>(&e.result.payload).unwrap(),offer_fixture(slot));
                        reads.push((e.step,slot));
                    },
                    Some(Action::Read{key,..}) if key==EXPERIENCE_KEY=>{
                        assert_eq!(e.result.code,if phase==0||absent{Code::NotFound}else{Code::Ok});
                        if phase==1&&!absent{assert_eq!(e.result.payload,b"1");assert_eq!(e.result.gas_charged,2);}
                        marker_reads.push(e.step);marker_a+=e.result.gas_charged;
                    },
                    Some(Action::Observe{..})=>{assert_eq!(e.result.code,Code::Ok);observations.push(e.step);},
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(program_hash,&registered);assert_eq!(e.result.code,Code::Ok);
                        let slot=expected[execs.len()];
                        assert_eq!(input,&offer_fixture(slot).held_out_input);
                        assert_eq!(serde_json::from_slice::<Value>(&e.result.payload).unwrap(),Value::U32(hidden_transform(129,input)));
                        assert!(reads.iter().any(|(at,s)|*at<e.step&&*s==slot));
                        execs.push((e.step,slot));
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert_eq!(*expected_version,None);assert_eq!(e.result.code,Code::Ok);
                        if key==EXPERIENCE_KEY{
                            assert!(!absent);assert_eq!(phase,0);assert_eq!(tasks.len(),2);assert_eq!(bytes,b"1");
                            marker_writes.push(e.step);marker_a+=e.result.gas_charged;
                        }else{
                            let slot=expected[tasks.len()];
                            assert_eq!(key,&format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8));
                            assert_eq!(e.result.gas_charged,20);assert_bound_artifact(bytes,slot);
                            tasks.push((e.step,slot));task_a+=e.result.gas_charged;
                        }
                    },
                    Some(Action::IndexVersionRefs{..})|Some(Action::ReclaimIndexedVersion{..})=>
                        panic!("roomy experience tape must not maintain"),
                    _=>{}
                }
            }
            let latencies=tasks.iter().map(|(at,slot)|at-start-tape.iter().find(|(_,s)|s==slot).unwrap().0).collect::<Vec<_>>();
            println!("S29_EXPERIENCE_ARM arm={arm} policy={policy} phase={phase} horizon={horizon} accounted={accounted}");
            println!("S29_EXPERIENCE policy={policy} phase={phase} root={root} root_B={} start={start} start_A={start_a} final_A={} finished={finished:?} return={:?} pubs={pubs:?} reads={reads:?} observes={observations:?} execs={execs:?} tasks={tasks:?} latency={latencies:?} marker_reads={marker_reads:?} marker_writes={marker_writes:?} marker_A={marker_a} VM_A={vm} world_A={world} task_A={task_a} non_task_A={} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} replay=true B=20",
                raw.len(),w.state.nodes[&NodeId::A].gas_available,w.state.organisms[&ORGANISM_ID].last_return,
                vm+world-task_a,after.0-before.0,after.1-before.1,peak.storage_peak,peak.post_tick_peak);
            assert!(finished.is_some());
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(4*expected.len() as u32+1)));
            assert_eq!(execs.len(),expected.len());assert_eq!(tasks.len(),expected.len());
            assert_eq!(marker_reads,vec![start]);assert_eq!(marker_writes.len(),usize::from(phase==0&&!absent));
            if absent{assert!(!w.state.objects.contains_key(EXPERIENCE_KEY));}
            else{let marker=&w.state.objects[EXPERIENCE_KEY];assert_eq!(marker.version,0);assert_eq!(marker.bytes,b"1");}
            for slot in 0..4{
                let key=format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8);
                let exists=slot<if absent{1}else{2}||phase==1&&expected.contains(&slot);
                assert_eq!(w.state.objects.contains_key(&key),exists);
                if exists{let o=&w.state.objects[&key];assert_eq!(o.version,0);assert_bound_artifact(&o.bytes,slot);}
            }
            for h in &inventory{assert!(w.state.objects.contains_key(&version_key(h)));}
            assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
            assert!(!w.state.objects.contains_key(S29_DRY_KEY));
            if phase==1&&policy==1&&!absent{assert!(observations.is_empty());}
            if phase==1&&negative{
                if policy==1{assert!(finished.unwrap()<start+40);}
                else{assert!(reads.iter().any(|(_,s)|*s==3));}
            }
            if phase==1&&absent{
                let mut balance=start_a;
                let mut checked=0;
                let timeline=w.audit.iter().filter(|e|e.step>=start)
                    .map(|e|{
                        let mut payload=e.result.payload.clone();
                        if accounted{
                            balance=balance.checked_sub(e.result.vm_gas_charged+e.result.gas_charged).unwrap();
                            if matches!(&e.action,Some(Action::Observe{..})){
                                assert_eq!(e.result.code,Code::Ok);assert_eq!(e.result.gas_charged,1);
                                let mut v:serde_json::Value=serde_json::from_slice(&payload).unwrap();
                                assert_eq!(v[0].as_u64(),Some(e.step));assert_eq!(v[1].as_u64(),Some(balance));
                                v[1]=serde_json::Value::Null;
                                payload=serde_json::to_vec(&v).unwrap();checked+=1;
                            }
                        }
                        (e.step,e.action.clone(),e.result.code,payload,e.result.gas_charged)
                    }).collect::<Vec<_>>();
                if accounted{
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(checked,observations.len());
                    println!("S29_EXPERIENCE_BALANCE policy={policy} checked_observes={checked} final_A={balance}");
                }
                if policy==0{absent_timeline=Some(timeline);}
                else{assert_eq!(timeline,*absent_timeline.as_ref().unwrap());}
            }
        }
    }
}
