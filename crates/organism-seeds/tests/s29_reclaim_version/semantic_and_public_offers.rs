

// Actual execution of the tool earned by the P2 baseline, not a supplied
// answer. Retry re-reads registry and re-executes; a correct computation
// only counts as useful task completion after the actual storage commit.
fn continuous_semantic_root()->Program{
    let mut p=continuous_task_root();
    let f=&mut p.functions[0];
    for (entry,suffix) in [("episode_task","initial"),("task_retry","retry")]{
        let old=f.blocks.iter_mut().find(|b|b.id==entry).unwrap();
        let reg=format!("semantic_{suffix}_registry");
        let exec=format!("semantic_{suffix}_exec");
        let result=format!("semantic_{suffix}_result");
        let store=format!("semantic_{suffix}_store");
        let output_reply=match &old.terminator{
            Terminator::Yield{next,..}=>next.clone(),
            _=>panic!("original task is a real Write")
        };
        old.instructions=vec![Instruction{id:10,op:lit(REGISTRY.as_bytes())}];
        old.terminator=Terminator::Yield{call:WorldCall::Read,args:vec![10],
            next:reg.clone(),next_args:vec![99]};
        let reply=||vec![Param{id:99,ty:Type::U32},Param{id:2,ty:Type::Bytes}];
        let code=||vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"Ok")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ];
        f.blocks.extend([
            Block{id:reg,params:reply(),instructions:code(),
                terminator:Terminator::Branch{condition:23,if_true:exec.clone(),
                    true_args:vec![99,2],if_false:"failed".into(),false_args:vec![99]}},
            Block{id:exec,params:reply(),instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:Op::ConstU32(7)},
                Instruction{id:13,op:Op::Add(99,12)},
                Instruction{id:14,op:Op::PackByte(13)},
                Instruction{id:15,op:lit(&[11,19,23,31])},
                Instruction{id:16,op:Op::ConstU32(0)},
                Instruction{id:17,op:Op::ConstU32(2)},
                Instruction{id:18,op:Op::Add(99,17)},
                Instruction{id:19,op:Op::Slice(15,16,18)},
                Instruction{id:24,op:Op::Concat(14,19)}
            ],terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![11,24],
                next:result.clone(),next_args:vec![99]}},
            Block{id:result,params:reply(),instructions:code(),
                terminator:Terminator::Branch{condition:23,if_true:store.clone(),
                    true_args:vec![99,2],if_false:"failed".into(),false_args:vec![99]}},
            Block{id:store,params:reply(),instructions:vec![
                Instruction{id:10,op:lit(b"payload")},
                Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                Instruction{id:12,op:lit(b"U32")},
                Instruction{id:13,op:Op::JsonFieldU32(11,12)},
                Instruction{id:14,op:Op::ConstU32(256)},
                Instruction{id:15,op:Op::Div(13,14)},
                Instruction{id:16,op:Op::ConstU32(0)},
                Instruction{id:17,op:Op::EqU32(15,16)}
            ],terminator:Terminator::Branch{condition:17,if_true:format!("semantic_{suffix}_write"),
                true_args:vec![99,13],if_false:"failed".into(),false_args:vec![99]}},
            Block{id:format!("semantic_{suffix}_write"),
                params:vec![Param{id:99,ty:Type::U32},Param{id:2,ty:Type::U32}],
                instructions:vec![
                    Instruction{id:10,op:lit(CONT_TASK_PREFIX.as_bytes())},
                    Instruction{id:13,op:Op::ConstU32(48)},
                    Instruction{id:14,op:Op::Add(99,13)},
                    Instruction{id:15,op:Op::PackByte(14)},
                    Instruction{id:16,op:Op::Concat(10,15)},
                    Instruction{id:17,op:Op::PackByte(2)},
                    Instruction{id:18,op:lit(&[0x55;279])},
                    Instruction{id:11,op:Op::Concat(17,18)},
                    Instruction{id:12,op:Op::ConstU32(u32::MAX)}
                ],terminator:Terminator::Yield{call:WorldCall::Write,args:vec![16,11,12],
                    next:output_reply,next_args:vec![99]}}
        ]);
    }
    p.validate().expect("continuous registered-tool computation and actual Write");
    p
}
fn semantic_input(slot:usize)->Vec<u8>{
    let mut input=vec![7+slot as u8];
    input.extend_from_slice(&[11,19,23,31][..2+slot]);
    input
}
#[test]
#[ignore="frozen continuous registered-tool utility across three actual P2 seeds"]
fn s29_continuous_registered_tool_native(){
    let seed:u64=std::env::var("OCEE_S29_LIFE_SEED").unwrap().parse().unwrap();
    assert!([129,130,131].contains(&seed));
    let arm=std::env::var("OCEE_S29_CONTINUOUS_ARM").unwrap();
    assert!(matches!(arm.as_str(),"RELEASED"|"PINNED"));
    let released=arm=="RELEASED";
    let (mut w,versions,target,_,registered)=lifetime_setup(seed);
    let setup_before=spend(&w);
    let p=continuous_semantic_root();
    let raw=p.canonical_bytes();
    assert!(!raw.windows(64).any(|x|x==target.as_bytes()||x==registered.as_bytes()));
    let root=p.content_hash().unwrap();
    let root_bytes=raw.len();
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    put(&mut w,version_key(&root),raw);
    put(&mut w,"/self/pins/s29-semantic-root".into(),root.as_bytes().to_vec());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut w);
    let setup_after=spend(&w);
    let base=w.state_hash();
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
    let mut tasks=Vec::new();let mut execs=Vec::new();let mut marks=Vec::new();
    let mut indexes=Vec::new();let mut reg_reads=Vec::new();
    let mut gc=0u64;let mut gc_step=None;let mut vm=0u64;let mut world=0u64;
    let mut task_a=0u64;let mut exec_a=0u64;let mut read_a=0u64;
    for e in w.audit.iter().filter(|e|e.step>=start){
        vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
        match &e.action{
            Some(Action::Read{key,..}) if key==REGISTRY=>{
                assert_eq!(e.result.code,Code::Ok);
                assert_eq!(e.result.payload,registered.as_bytes());
                read_a+=e.result.gas_charged;reg_reads.push(e.step);
            },
            Some(Action::Exec{program_hash,input,..})=>{
                assert_eq!(program_hash,&registered);
                let slot=execs.len().min(2);
                assert_eq!(input,&semantic_input(slot));
                assert_eq!(e.result.code,Code::Ok);
                let actual:Value=serde_json::from_slice(&e.result.payload).unwrap();
                let expected=hidden_transform(seed,input);
                assert_eq!(actual,Value::U32(expected));
                assert!(expected<=255);
                exec_a+=e.result.gas_charged;
                execs.push((e.step,slot,expected,e.result.gas_charged));
            },
            Some(Action::Write{key,bytes,..})=>{
                assert_ne!(key,"/self/active");
                if let Some(raw)=key.strip_prefix(CONT_TASK_PREFIX){
                    let slot:usize=raw.parse().unwrap();
                    assert!(slot<3);
                    assert_eq!(bytes.len(),280);
                    assert_eq!(bytes[0],hidden_transform(seed,&semantic_input(slot)) as u8);
                    assert!(bytes[1..].iter().all(|v|*v==0x55));
                    assert_eq!(execs.last().unwrap().1,slot);
                    assert!(execs.last().unwrap().0<e.step);
                    tasks.push((e.step,slot,e.result.code,e.result.gas_charged));
                    task_a+=e.result.gas_charged;
                }else if key==S29_DRY_KEY{
                    assert_eq!(e.result.code,Code::Ok);
                    assert!(e.result.gas_charged>0);
                    marks.push((e.step,bytes.clone(),e.result.gas_charged));
                }
            },
            Some(Action::IndexVersionRefs{..})=>{
                assert_eq!(e.result.code,Code::Ok);indexes.push(e.step);
            },
            Some(Action::ReclaimIndexedVersion{program_hash,..}) if e.result.code==Code::Ok=>{
                assert_eq!(program_hash,&target);
                gc+=u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());
                gc_step=Some(e.step);
            },
            _=>{}
        }
    }
    let expected_count=if released{4}else{3};
    assert_eq!(tasks.len(),expected_count);
    assert_eq!(execs.len(),expected_count);
    assert_eq!(reg_reads.len(),expected_count);
    for i in 0..expected_count{
        assert!(reg_reads[i]<execs[i].0&&execs[i].0<tasks[i].0);
        assert_eq!(tasks[i].1,i.min(2));
        assert_eq!(tasks[i].2,if i==3{Code::Ok}else{Code::Quota});
    }
    assert_eq!(indexes.len(),2);assert_eq!(marks.len(),3);
    assert_eq!(marks[0].1,b"1");assert_eq!(marks[1].1,b"2");
    assert_eq!(marks[2].1,if released{b"0"}else{b"1"});
    assert!(indexes[0]<marks[0].0&&marks[0].0<start+25);
    assert!(start+25<tasks[1].0&&tasks[1].0<marks[1].0&&marks[1].0<tasks[2].0);
    assert_eq!(gc,if released{target_len}else{0});
    if released{assert!(indexes[1]<gc_step.unwrap()&&gc_step.unwrap()<execs[3].0
        &&tasks[3].0<marks[2].0);}
    assert_eq!(paid_memory_value(&w),(if released{b"0".to_vec()}else{b"1".to_vec()},2));
    for slot in 0..3{
        let key=format!("{CONT_TASK_PREFIX}{slot}");
        assert_eq!(w.state.objects.contains_key(&key),released&&slot==2);
        if released&&slot==2{
            let bytes=&w.state.objects[&key].bytes;
            assert_eq!(bytes.len(),280);
            assert_eq!(bytes[0],hidden_transform(seed,&semantic_input(slot)) as u8);
            assert!(bytes[1..].iter().all(|v|*v==0x55));
        }
    }
    for h in &installed{
        assert_eq!(w.state.objects.contains_key(&version_key(h)),!(released&&h==&target));
    }
    assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
    println!("S29_SEMANTIC_CONTINUOUS seed={seed} arm={arm} root={root} root_B={root_bytes} base={base} registered={registered} target={target} start={start} start_A={start_a} tasks={tasks:?} execs={execs:?} reads={reg_reads:?} marks={marks:?} indexes={indexes:?} gc_B={gc} gc_step={gc_step:?} VM_A={vm} world_A={world} task_A={task_a} exec_A={exec_a} registry_read_A={read_a} external_A={external} other_world_A={} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} final_memory={:?} one_root=true replay=true B=20",
        world-task_a-exec_a-read_a-external,setup_after.0-setup_before.0,
        setup_after.1-setup_before.1,peak.storage_peak,peak.post_tick_peak,paid_memory_value(&w));
}


// Bounded polling of ordinary world-owned offers. The input and identity
// travel in the continuation, not in host-selected VM calls or baked literals.
const OFFER_PUBLIC:&str="/public/E001/transform";
const OFFER_OUTCOME:&str="/self/outcomes/s29-offer-";
fn public_offer_root()->Program{
    let mut p=continuous_semantic_root();
    let f=&mut p.functions[0];
    let header=f.blocks.iter_mut().find(|b|b.id=="episode_header").unwrap();
    if let Terminator::RepeatBounded{body,..}=&mut header.terminator{
        *body="offer_poll_header".into();
    }else{panic!("expected bounded opportunity loop");}
    let end=f.blocks.iter_mut().find(|b|b.id=="episode_end").unwrap();
    end.instructions.clear();
    end.terminator=Terminator::Jump{target:"episode_next".into(),args:vec![99]};
    f.blocks.retain(|b|!matches!(b.id.as_str(),
        "episode_delay"|"episode_observe"|"episode_observe_reply"));
    for suffix in ["initial","retry"]{
        let b=f.blocks.iter_mut().find(|b|b.id==format!("semantic_{suffix}_exec")).unwrap();
        b.instructions=vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)}
        ];
        if let Terminator::Yield{args,..}=&mut b.terminator{*args=vec![11,97];}
        else{panic!("expected actual EXEC");}
        let b=f.blocks.iter_mut().find(|b|b.id==format!("semantic_{suffix}_write")).unwrap();
        b.instructions=vec![
            Instruction{id:10,op:lit(OFFER_OUTCOME.as_bytes())},
            Instruction{id:15,op:Op::HexEncode(98)},
            Instruction{id:16,op:Op::Concat(10,15)},
            Instruction{id:17,op:Op::PackByte(2)},
            Instruction{id:18,op:lit(&[0x55;279])},
            Instruction{id:11,op:Op::Concat(17,18)},
            Instruction{id:12,op:Op::ConstU32(u32::MAX)}
        ];
    }
    // Preserve the exact received input and identity across all yields,
    // including a real GC and retry. Feedback remains the last parameter.
    let yield_targets=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        if b.id=="entry"{
            b.instructions.extend([
                Instruction{id:97,op:lit(b"")},Instruction{id:98,op:lit(b"")}
            ]);
        }else{
            let pos=if yield_targets.contains(&b.id){b.params.len()-1}else{b.params.len()};
            b.params.insert(pos,Param{id:97,ty:Type::Bytes});
            b.params.insert(pos+1,Param{id:98,ty:Type::Bytes});
        }
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.extend([97,98]),
            Terminator::Branch{true_args,false_args,..}=>{
                true_args.extend([97,98]);false_args.extend([97,98]);
            },
            Terminator::RepeatBounded{body_args,done_args,..} |
            Terminator::RepeatScoped{body_args,done_args,..}=>{
                body_args.extend([97,98]);done_args.extend([97,98]);
            },
            Terminator::Yield{next_args,..}=>next_args.extend([97,98]),
            Terminator::Return{..}=>{}
        }
    }
    let context=||vec![Param{id:99,ty:Type::U32},Param{id:97,ty:Type::Bytes},
        Param{id:98,ty:Type::Bytes}];
    let feedback=||{
        let mut v=context();v.push(Param{id:2,ty:Type::Bytes});v
    };
    f.blocks.extend([
        Block{id:"offer_poll_header".into(),params:context(),instructions:vec![],
            terminator:Terminator::RepeatScoped{limit:32,aggregate_limit:96,scope:99,
                body:"offer_read".into(),body_args:vec![99,97,98],
                done:"episode_return".into(),done_args:vec![99,97,98]}},
        Block{id:"offer_read".into(),params:context(),
            instructions:vec![Instruction{id:10,op:lit(OFFER_PUBLIC.as_bytes())}],
            terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],
                next:"offer_reply".into(),next_args:vec![99,97,98]}},
        Block{id:"offer_reply".into(),params:feedback(),instructions:vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"Ok")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ],terminator:Terminator::Branch{condition:23,if_true:"offer_parse".into(),
            true_args:vec![99,97,98,2],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}},
        Block{id:"offer_parse".into(),params:feedback(),instructions:vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:lit(b"task_id")},
            Instruction{id:13,op:Op::JsonFieldString(11,12)},
            Instruction{id:14,op:Op::EqBytes(13,98)}
        ],terminator:Terminator::Branch{condition:14,if_true:"offer_poll_header".into(),
            true_args:vec![99,97,98],if_false:"offer_fresh".into(),
            false_args:vec![99,97,98,11,13]}},
        Block{id:"offer_fresh".into(),params:{
            let mut v=context();v.extend([Param{id:1,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}]);v
        },instructions:vec![
            Instruction{id:10,op:Op::Len(2)},
            Instruction{id:11,op:Op::ConstU32(1)},
            Instruction{id:12,op:Op::EqU32(10,11)}
        ],terminator:Terminator::Branch{condition:12,if_true:"offer_input".into(),
            true_args:vec![99,97,98,1,2],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}},
        Block{id:"offer_input".into(),params:{
            let mut v=context();v.extend([Param{id:1,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}]);v
        },instructions:vec![
            Instruction{id:10,op:lit(b"held_out_input")},
            Instruction{id:11,op:Op::JsonFieldBytes(1,10)},
            Instruction{id:12,op:Op::Len(11)},
            Instruction{id:13,op:Op::ConstU32(0)},
            Instruction{id:14,op:Op::EqU32(12,13)}
        ],terminator:Terminator::Branch{condition:14,if_true:"offer_poll_header".into(),
            true_args:vec![99,97,98],if_false:"offer_input_bound".into(),
            false_args:vec![99,97,98,11,2]}},
        Block{id:"offer_input_bound".into(),params:{
            let mut v=context();v.extend([Param{id:1,ty:Type::Bytes},Param{id:2,ty:Type::Bytes}]);v
        },instructions:vec![
            Instruction{id:10,op:Op::Len(1)},
            Instruction{id:11,op:Op::ConstU32(256)},
            Instruction{id:12,op:Op::Div(10,11)},
            Instruction{id:13,op:Op::ConstU32(0)},
            Instruction{id:14,op:Op::EqU32(12,13)}
        ],terminator:Terminator::Branch{condition:14,if_true:"episode_task".into(),
            true_args:vec![99,1,2],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}}
    ]);
    p.validate().expect("bounded offer polling, retained input and identity");
    p
}
fn offer_fixture(slot:usize)->TransformTask{
    let (id,input)=match slot{
        0=>("a",vec![44,7,2]),1=>("b",vec![13,9,4,8]),
        2=>("c",vec![27,2,1,4,8]),3=>("d",vec![31,8,4,1,9,2]),
        4=>("e",vec![8,3,6,2,9,1,5]),5=>("f",vec![17,4,3,8,2,9,1,6]),
        6=>("g",vec![6,7,2,1]),7=>("h",vec![19,8,6,3,2]),
        8=>("i",vec![20,1,9]),9=>("j",vec![7,13,2,4,9]),_=>panic!("unknown frozen offer")
    };
    TransformTask{task_id:id.into(),examples:vec![],held_out_input:input}
}
fn offer_publish(w:&mut World,slot:usize){
    // Explicit environment-only fixture publication, not an organism action.
    let old=w.state.objects.get(OFFER_PUBLIC).expect("real public object");
    assert_eq!(old.owner,0);
    let version=old.version+1;
    w.state.version_ref_index=None;
    w.state.objects.insert(OFFER_PUBLIC.into(),ocee_world_kernel::Object{
        owner:0,version,bytes:serde_json::to_vec(&offer_fixture(slot)).unwrap()
    });
}
fn offer_episode(w:&mut World,root:&str,pin:&str,target:&str,arrivals:bool)
    ->(LifetimeIndexProbe,u64,Vec<(u64,u64,usize,String)>){
    let start=w.state.step;
    let mut peak=LifetimeIndexProbe::default();peak.sample(w);
    let mut external=None;let mut publications=Vec::new();
    while w.state.step<start+150{
        let offset=w.state.step-start;
        if [0,28,48].contains(&offset){
            let slot=if arrivals{match offset{0=>0,28=>1,48=>2,_=>unreachable!()}}else{0};
            offer_publish(w,slot);
            let obj=&w.state.objects[OFFER_PUBLIC];
            publications.push((w.state.step,obj.version,slot,w.state_hash()));
            peak.sample(w);
        }
        if offset==22{
            assert_eq!(paid_memory_value(w),(b"1".to_vec(),0));
            let r=lifetime_external_write(w,pin,vec![b'-';64],Some(0),&mut peak);
            assert_eq!(r.code,Code::Ok);assert!(r.gas_charged>0);
            external=Some(r.gas_charged);
        }else if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){
            w.tick(None);peak.sample(w);
        }else{
            let r=w.tick_autonomous(ORGANISM_ID);peak.sample(w);
            assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        }
        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(root));
    }
    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
        Some(Value::U32(if arrivals{3}else{1})));
    assert_eq!(b_gas(w),20);
    (peak,external.expect("fixed pin release"),publications)
}
#[test]
#[ignore="frozen public offer driven registered tool task pilot"]
fn s29_public_offer_driven_native(){
    use sha2::{Digest,Sha256};
    let arm=std::env::var("OCEE_S29_OFFER_ARM").unwrap();
    assert!(matches!(arm.as_str(),"ARRIVALS"|"DUPLICATE_ONLY"));
    let arrivals=arm=="ARRIVALS";
    let (mut w,versions,target,_,registered)=lifetime_setup(129);
    let before=spend(&w);
    let p=public_offer_root();let raw=p.canonical_bytes();let root_b=raw.len();
    assert!(!raw.windows(64).any(|x|x==target.as_bytes()||x==registered.as_bytes()));
    let root=p.content_hash().unwrap();
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    put(&mut w,version_key(&root),raw);
    put(&mut w,"/self/pins/s29-public-offer-root".into(),root.as_bytes().to_vec());
    let used=w.state.organisms[&ORGANISM_ID].storage_used;
    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut w);
    let setup=spend(&w);let base=w.state_hash();
    let installed=lifetime_extra_versions(&w);
    let idx=versions.iter().position(|h|h==&target).unwrap();
    let pin=format!("/self/pins/s29-dry-{idx}");
    let target_len=w.state.objects[&version_key(&target)].bytes.len() as u64;
    lifetime_set_active(&mut w,&root);
    let start=w.state.step;let start_a=w.state.nodes[&NodeId::A].gas_available;
    let schedule=serde_json::json!({"arm":arm,"start":start,"publications":[
        [0,0],[28,if arrivals{1}else{0}],[48,if arrivals{2}else{0}]],
        "offers":[offer_fixture(0),offer_fixture(1),offer_fixture(2)],
        "release_offset":22,"pin":pin,"target":target,"horizon":150});
    let schedule_hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&schedule).unwrap()));
    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
    let (peak,external,publications)=offer_episode(&mut w,&root,&pin,&target,arrivals);
    let (rp,re,rpub)=offer_episode(&mut replay,&root,&pin,&target,arrivals);
    assert_eq!(peak,rp);assert_eq!(external,re);assert_eq!(publications,rpub);
    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
    let mut reads=Vec::new();let mut execs=Vec::new();let mut tasks=Vec::new();
    let mut marks=Vec::new();let mut indexes=Vec::new();let mut gc=0;let mut gc_step=None;
    let mut vm=0u64;let mut world=0u64;let mut poll_a=0u64;let mut exec_a=0u64;let mut task_a=0u64;
    for e in w.audit.iter().filter(|e|e.step>=start){
        vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
        match &e.action{
            Some(Action::Read{key,..}) if key==OFFER_PUBLIC=>{
                assert_eq!(e.result.code,Code::Ok);
                let offer:TransformTask=serde_json::from_slice(&e.result.payload).unwrap();
                assert!(offer.examples.is_empty());
                let slot=if arrivals&&e.step>=start+48{2}else if arrivals&&e.step>=start+28{1}else{0};
                assert_eq!(offer,offer_fixture(slot));
                reads.push((e.step,offer.task_id));poll_a+=e.result.gas_charged;
            },
            Some(Action::Exec{program_hash,input,..})=>{
                assert_eq!(program_hash,&registered);assert_eq!(e.result.code,Code::Ok);
                let slot=execs.len().min(2);
                let offer=offer_fixture(slot);
                assert_eq!(input,&offer.held_out_input);
                let expected=hidden_transform(129,input);
                assert_eq!(serde_json::from_slice::<Value>(&e.result.payload).unwrap(),Value::U32(expected));
                assert!(reads.iter().any(|(step,id)|*step<e.step&&id==&offer.task_id));
                execs.push((e.step,slot,expected));exec_a+=e.result.gas_charged;
            },
            Some(Action::Write{key,bytes,..})=>{
                assert_ne!(key,"/self/active");
                if key.starts_with(OFFER_OUTCOME){
                    let slot=tasks.len().min(2);let offer=offer_fixture(slot);
                    assert_eq!(key,&format!("{OFFER_OUTCOME}{:02x}",offer.task_id.as_bytes()[0]));
                    assert_eq!(bytes.len(),280);assert_eq!(bytes[0],hidden_transform(129,&offer.held_out_input) as u8);
                    assert!(bytes[1..].iter().all(|x|*x==0x55));
                    assert_eq!(execs.last().unwrap().1,slot);
                    tasks.push((e.step,slot,e.result.code,e.result.gas_charged));
                    task_a+=e.result.gas_charged;
                }else if key==S29_DRY_KEY{
                    assert_eq!(e.result.code,Code::Ok);assert!(e.result.gas_charged>0);
                    marks.push((e.step,bytes.clone(),e.result.gas_charged));
                }
            },
            Some(Action::IndexVersionRefs{..})=>{
                assert_eq!(e.result.code,Code::Ok);indexes.push(e.step);
            },
            Some(Action::ReclaimIndexedVersion{program_hash,..}) if e.result.code==Code::Ok=>{
                assert_eq!(program_hash,&target);
                gc+=u64::from_le_bytes(e.result.payload.as_slice().try_into().unwrap());gc_step=Some(e.step);
            },
            _=>{}
        }
    }
    assert_eq!(tasks.len(),if arrivals{4}else{1});
    assert_eq!(execs.len(),tasks.len());
    assert!(reads.len()>tasks.len());
    assert_eq!(indexes.len(),if arrivals{2}else{1});
    assert_eq!(marks.len(),if arrivals{3}else{1});
    assert_eq!(marks[0].1,b"1");assert!(marks[0].0<start+22);
    if arrivals{
        assert_eq!(tasks[0].2,Code::Quota);assert_eq!(tasks[1].2,Code::Quota);
        assert_eq!(tasks[2].2,Code::Quota);assert_eq!(tasks[3].2,Code::Ok);
        assert!(tasks[1].0>=start+28&&tasks[2].0>=start+48);
        assert_eq!(marks[1].1,b"2");assert_eq!(marks[2].1,b"0");
        assert!(indexes[1]<gc_step.unwrap()&&gc_step.unwrap()<execs[3].0&&tasks[3].0<marks[2].0);
    }else{assert_eq!(tasks[0].2,Code::Quota);}
    assert_eq!(gc,if arrivals{target_len}else{0});
    assert_eq!(paid_memory_value(&w),if arrivals{(b"0".to_vec(),2)}else{(b"1".to_vec(),0)});
    for slot in 0..3{
        let offer=offer_fixture(slot);
        let key=format!("{OFFER_OUTCOME}{:02x}",offer.task_id.as_bytes()[0]);
        assert_eq!(w.state.objects.contains_key(&key),arrivals&&slot==2);
        if arrivals&&slot==2{assert_eq!(w.state.objects[&key].bytes[0],5);}
    }
    for h in &installed{assert_eq!(w.state.objects.contains_key(&version_key(h)),!(arrivals&&h==&target));}
    assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
    println!("S29_OFFER_DONE arm={arm} root={root} root_B={root_b} base={base} start={start} start_A={start_a} schedule={schedule_hash} publications={publications:?} reads={reads:?} execs={execs:?} tasks={tasks:?} marks={marks:?} indexes={indexes:?} gc_B={gc} VM_A={vm} world_A={world} poll_A={poll_a} exec_A={exec_a} task_A={task_a} external_A={external} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} replay=true B=20",
        setup.0-before.0,setup.1-before.1,peak.storage_peak,peak.post_tick_peak);
}


// Distinguish attempted ID from actually committed artifact. Retained input
// binds same-ID retry; real current space is paid and read, not guessed.
fn pending_offer_root()->Program{
    let mut p=public_offer_root();
    let f=&mut p.functions[0];
    let parse=f.blocks.iter_mut().find(|b|b.id=="offer_parse").unwrap();
    if let Terminator::Branch{if_true,true_args,..}=&mut parse.terminator{
        assert_eq!(if_true,"offer_poll_header");
        *if_true="pending_same_input".into();*true_args=vec![99,97,98,11];
    }else{panic!("expected actual same ID branch");}
    let context=||vec![Param{id:99,ty:Type::U32},
        Param{id:97,ty:Type::Bytes},Param{id:98,ty:Type::Bytes}];
    let reply=||{
        let mut v=context();v.push(Param{id:2,ty:Type::Bytes});v
    };
    f.blocks.extend([
        Block{id:"pending_same_input".into(),params:reply(),instructions:vec![
            Instruction{id:10,op:lit(b"held_out_input")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:Op::EqBytes(11,97)}
        ],terminator:Terminator::Branch{condition:12,if_true:"pending_artifact".into(),
            true_args:vec![99,97,98],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}},
        Block{id:"pending_artifact".into(),params:context(),instructions:vec![
            Instruction{id:10,op:lit(OFFER_OUTCOME.as_bytes())},
            Instruction{id:11,op:Op::HexEncode(98)},
            Instruction{id:12,op:Op::Concat(10,11)}
        ],terminator:Terminator::Yield{call:WorldCall::Read,args:vec![12],
            next:"pending_artifact_reply".into(),next_args:vec![99,97,98]}},
        Block{id:"pending_artifact_reply".into(),params:reply(),instructions:vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"NotFound")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ],terminator:Terminator::Branch{condition:23,if_true:"pending_resources".into(),
            true_args:vec![99,97,98],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}},
        Block{id:"pending_resources".into(),params:context(),
            instructions:vec![Instruction{id:10,op:lit(b"/sys/resource-status")}],
            terminator:Terminator::Yield{call:WorldCall::Read,args:vec![10],
                next:"pending_resource_reply".into(),next_args:vec![99,97,98]}},
        Block{id:"pending_resource_reply".into(),params:reply(),instructions:vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"Ok")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ],terminator:Terminator::Branch{condition:23,if_true:"pending_space".into(),
            true_args:vec![99,97,98,2],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98]}},
        Block{id:"pending_space".into(),params:reply(),instructions:vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:lit(b"capacity")},
            Instruction{id:13,op:Op::JsonFieldU32(11,12)},
            Instruction{id:14,op:lit(b"used")},
            Instruction{id:15,op:Op::JsonFieldU32(11,14)},
            Instruction{id:16,op:Op::Sub(13,15)},
            Instruction{id:17,op:Op::ConstU32(280)},
            Instruction{id:18,op:Op::Div(16,17)},
            Instruction{id:19,op:Op::ConstU32(0)},
            Instruction{id:20,op:Op::EqU32(18,19)}
        ],terminator:Terminator::Branch{condition:20,if_true:"offer_poll_header".into(),
            true_args:vec![99,97,98],if_false:"episode_task".into(),
            false_args:vec![99,97,98]}}
    ]);
    p.validate().expect("typed same-ID pending recovery");
    p
}
fn pending_offer_publish(w:&mut World,conflict:bool){
    offer_publish(w,0);
    if conflict{
        let obj=w.state.objects.get_mut(OFFER_PUBLIC).unwrap();
        let mut offer=offer_fixture(0);
        offer.held_out_input=offer_fixture(1).held_out_input;
        obj.bytes=serde_json::to_vec(&offer).unwrap();
    }
}
fn pending_offer_episode(w:&mut World,root:&str,arm:&str)
    ->(LifetimeIndexProbe,Vec<(u64,u64,u64,String)>){
    let start=w.state.step;
    let mut peak=LifetimeIndexProbe::default();peak.sample(w);
    let mut publications=Vec::new();
    while w.state.step<start+180{
        let offset=w.state.step-start;
        if offset==0 || offset==28{
            if offset==28{
                assert_eq!(paid_memory_value(w),(b"1".to_vec(),0));
                if arm!="NO_SPACE"{
                    w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity+=512;
                }
            }
            pending_offer_publish(w,offset==28&&arm=="ID_CONFLICT");
            publications.push((w.state.step,w.state.objects[OFFER_PUBLIC].version,
                w.state.nodes[&NodeId::A].storage_capacity,w.state_hash()));
            peak.sample(w);
        }
        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){
            w.tick(None);peak.sample(w);
        }else{
            let r=w.tick_autonomous(ORGANISM_ID);peak.sample(w);
            assert!(!matches!(r.code,Code::Denied|Code::InvalidCode));
        }
        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(root));
    }
    assert_eq!(b_gas(w),20);
    (peak,publications)
}
#[test]
#[ignore="frozen same-ID pending outcome and resource retry"]
fn s29_pending_offer_resource_native(){
    let arm=std::env::var("OCEE_S29_PENDING_ARM").unwrap();
    assert!(matches!(arm.as_str(),"SPACE"|"NO_SPACE"|"ID_CONFLICT"));
    let (mut base,_,target,_,registered)=lifetime_setup(129);
    let setup_before=spend(&base);
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+65_536;
    let mut roots=Vec::new();
    for (i,p) in [public_offer_root(),pending_offer_root()].into_iter().enumerate(){
        let bytes=p.canonical_bytes();
        assert!(!bytes.windows(64).any(|x|x==target.as_bytes()||x==registered.as_bytes()));
        let h=p.content_hash().unwrap();
        let len=bytes.len();
        put(&mut base,version_key(&h),bytes);
        put(&mut base,format!("/self/pins/s29-pending-root-{i}"),h.as_bytes().to_vec());
        roots.push((h,len));
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+195;
    quota_wait_next_grant(&mut base);
    let setup_after=spend(&base);let base_hash=base.state_hash();
    let installed=lifetime_extra_versions(&base);
    let key=format!("{OFFER_OUTCOME}61");
    let input=offer_fixture(0).held_out_input;
    let mut common_start=None;
    for (i,(root,len)) in roots.iter().enumerate(){
        let pending=i==1;
        let success=pending&&arm=="SPACE";
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        lifetime_set_active(&mut w,root);
        let start=w.state.step;
        let start_a=w.state.nodes[&NodeId::A].gas_available;
        if let Some(prev)=common_start{assert_eq!((start,start_a),prev);}
        else{common_start=Some((start,start_a));}
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let (peak,pubs)=pending_offer_episode(&mut w,root,&arm);
        let (rp,rpubs)=pending_offer_episode(&mut replay,root,&arm);
        assert_eq!(peak,rp);assert_eq!(pubs,rpubs);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,
            Some(Value::U32(if success{2}else{1})));
        let mut vm=0u64;let mut world=0u64;let mut task_a=0u64;
        let mut poll_a=0u64;let mut lookup_a=0u64;let mut sensor_a=0u64;let mut exec_a=0u64;
        let mut reads=0;let mut lookups=Vec::new();let mut sensors=Vec::new();
        let mut execs=Vec::new();let mut tasks=Vec::new();let mut marks=Vec::new();
        let mut indexes=0;
        for e in w.audit.iter().filter(|e|e.step>=start){
            vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
            match &e.action{
                Some(Action::Read{key,..}) if key==OFFER_PUBLIC=>{
                    assert_eq!(e.result.code,Code::Ok);poll_a+=e.result.gas_charged;reads+=1;
                    let mut expected=offer_fixture(0);
                    if arm=="ID_CONFLICT"&&e.step>=start+28{
                        expected.held_out_input=offer_fixture(1).held_out_input;
                    }
                    assert_eq!(serde_json::from_slice::<TransformTask>(&e.result.payload).unwrap(),expected);
                },
                Some(Action::Read{key:k,..}) if k==&key=>{
                    assert!(pending);assert!(matches!(e.result.code,Code::Ok|Code::NotFound));
                    lookup_a+=e.result.gas_charged;lookups.push((e.step,e.result.code));
                },
                Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                    assert_eq!(e.result.code,Code::Ok);sensor_a+=e.result.gas_charged;
                    let p:serde_json::Value=serde_json::from_slice(&e.result.payload).unwrap();
                    let free=p["capacity"].as_u64().unwrap()-p["used"].as_u64().unwrap();
                    sensors.push((e.step,free));
                },
                Some(Action::Exec{program_hash,input:actual,..})=>{
                    assert_eq!(program_hash,&registered);assert_eq!(actual,&input);
                    assert_eq!(e.result.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&e.result.payload).unwrap(),
                        Value::U32(hidden_transform(129,&input)));
                    execs.push(e.step);exec_a+=e.result.gas_charged;
                },
                Some(Action::Write{key:k,bytes,..})=>{
                    assert_ne!(k,"/self/active");
                    if k.starts_with(OFFER_OUTCOME){
                        assert_eq!(k,&key);assert_eq!(bytes.len(),280);
                        assert_eq!(bytes[0],hidden_transform(129,&input) as u8);
                        assert!(bytes[1..].iter().all(|x|*x==0x55));
                        tasks.push((e.step,e.result.code,e.result.gas_charged));task_a+=e.result.gas_charged;
                    }else if k==S29_DRY_KEY{
                        assert_eq!(e.result.code,Code::Ok);assert_eq!(bytes,b"1");
                        marks.push(e.step);
                    }
                },
                Some(Action::IndexVersionRefs{..})=>{
                    assert_eq!(e.result.code,Code::Ok);indexes+=1;
                },
                Some(Action::ReclaimIndexedVersion{..})=>assert_eq!(e.result.code,Code::Conflict),
                _=>{}
            }
        }
        assert_eq!(tasks.len(),if success{2}else{1});assert_eq!(execs.len(),tasks.len());
        assert_eq!(tasks[0].1,Code::Quota);assert_eq!(indexes,1);assert_eq!(marks.len(),1);
        assert_eq!(paid_memory_value(&w),(b"1".to_vec(),0));
        assert_eq!(w.state.objects.contains_key(&key),success);
        if success{
            assert_eq!(tasks[1].1,Code::Ok);assert!(tasks[1].0>=start+28);
            assert!(sensors.iter().any(|(step,free)|*step>=start+28&&*step<execs[1]&&*free>=280));
            assert!(lookups.iter().any(|(step,code)|*step>tasks[1].0&&*code==Code::Ok));
        }
        if pending&&arm=="NO_SPACE"{assert!(sensors.iter().all(|(_,free)|*free<280));}
        if arm=="ID_CONFLICT"{assert!(execs.iter().all(|step|*step<start+28));}
        if !pending{assert!(lookups.is_empty());assert_eq!(sensors.len(),1);}
        for h in &installed{assert!(w.state.objects.contains_key(&version_key(h)));}
        assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
        println!("S29_PENDING_DONE arm={arm} policy={} root={root} root_B={len} base={base_hash} start={start} start_A={start_a} publications={pubs:?} reads={reads} lookups={lookups:?} sensors={sensors:?} execs={execs:?} tasks={tasks:?} marks={marks:?} VM_A={vm} world_A={world} poll_A={poll_a} lookup_A={lookup_a} sensor_A={sensor_a} exec_A={exec_a} task_A={task_a} non_task_A={} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} replay=true B=20",
            if pending{"PENDING"}else{"LAST_ID"},vm+world-task_a,setup_after.0-setup_before.0,
            setup_after.1-setup_before.1,peak.storage_peak,peak.post_tick_peak);
    }
}
