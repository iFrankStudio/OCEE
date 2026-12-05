

// Durable input-bound artifact. Cache is valid only in the declared
// single-writer, non-mutating receipt environment; fresh roots revalidate.
fn bound_receipt_root(cache:bool)->Program{
    let mut p=pending_offer_root();
    let f=&mut p.functions[0];
    for suffix in ["initial","retry"]{
        let b=f.blocks.iter_mut().find(|b|b.id==format!("semantic_{suffix}_write")).unwrap();
        b.instructions.retain(|i|i.id!=18&&i.id!=11&&i.id!=12);
        b.instructions.extend([
            Instruction{id:18,op:Op::Sha256(97)},
            Instruction{id:19,op:Op::Concat(17,18)},
            Instruction{id:20,op:lit(&[0x55;247])},
            Instruction{id:11,op:Op::Concat(19,20)},
            Instruction{id:12,op:Op::ConstU32(u32::MAX)}
        ]);
    }
    let yt=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        assert!(b.params.iter().all(|x|x.id!=96)&&b.instructions.iter().all(|x|x.id!=96&&x.id!=95));
        if b.id=="entry"{b.instructions.push(Instruction{id:96,op:Op::ConstU32(0)});}
        else{
            let pos=if yt.contains(&b.id){b.params.len()-1}else{b.params.len()};
            b.params.insert(pos,Param{id:96,ty:Type::U32});
        }
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.push(96),
            Terminator::Branch{true_args,false_args,..}=>{true_args.push(96);false_args.push(96);},
            Terminator::RepeatBounded{body_args,done_args,..}|
            Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.push(96);done_args.push(96);},
            Terminator::Yield{next_args,..}=>next_args.push(96),
            Terminator::Return{..}=>{}
        }
    }
    let ctx=||vec![Param{id:99,ty:Type::U32},Param{id:97,ty:Type::Bytes},
        Param{id:98,ty:Type::Bytes},Param{id:96,ty:Type::U32}];
    let reply=||{let mut x=ctx();x.push(Param{id:2,ty:Type::Bytes});x};
    // Non-yield targets that already carry extra parameters have the
    // status last; new targets always use the context order above.
    let fresh=f.blocks.iter_mut().find(|b|b.id=="offer_input_bound").unwrap();
    fresh.instructions.push(Instruction{id:95,op:Op::ConstU32(0)});
    if let Terminator::Branch{if_true,true_args,..}=&mut fresh.terminator{
        *if_true="receipt_fresh_read".into();*true_args=vec![99,1,2,95];
    }else{panic!("expected accepted new ID");}
    let ok=f.blocks.iter_mut().find(|b|b.id=="task_ok").unwrap();
    ok.instructions.push(Instruction{id:95,op:Op::ConstU32(1)});
    ok.terminator=Terminator::Jump{target:"episode_end".into(),args:vec![99,97,98,95]};
    let ret=f.blocks.iter_mut().find(|b|b.id=="episode_return").unwrap();
    ret.instructions=vec![Instruction{id:10,op:Op::Add(99,99)},
        Instruction{id:11,op:Op::Add(10,10)},Instruction{id:12,op:Op::Add(11,96)}];
    ret.terminator=Terminator::Return{value:12};
    let same=f.blocks.iter_mut().find(|b|b.id=="pending_same_input").unwrap();
    if cache{
        if let Terminator::Branch{if_true,..}=&mut same.terminator{*if_true="receipt_cached".into();}
        else{panic!("expected same input");}
    }
    let pending=f.blocks.iter_mut().find(|b|b.id=="pending_artifact_reply").unwrap();
    // NotFound still enters the ordinary paid resource gate; actual
    // existing bytes must pass the same identity verification as fresh IDs.
    if let Terminator::Branch{if_false,false_args,..}=&mut pending.terminator{
        *if_false="receipt_existing_code".into();
        *false_args=vec![99,97,98,96,2];
    }else{panic!("expected NotFound branch");}
    let key_ops=||vec![
        Instruction{id:10,op:lit(OFFER_OUTCOME.as_bytes())},
        Instruction{id:11,op:Op::HexEncode(98)},
        Instruction{id:12,op:Op::Concat(10,11)}
    ];
    f.blocks.extend([
        Block{id:"receipt_fresh_read".into(),params:ctx(),instructions:key_ops(),
            terminator:Terminator::Yield{call:WorldCall::Read,args:vec![12],
                next:"receipt_fresh_reply".into(),next_args:vec![99,97,98,96]}},
        Block{id:"receipt_fresh_reply".into(),params:reply(),instructions:vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"NotFound")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ],terminator:Terminator::Branch{condition:23,if_true:"episode_task".into(),
            true_args:vec![99,97,98,96],if_false:"receipt_existing_code".into(),
            false_args:vec![99,97,98,96,2]}},
        Block{id:"receipt_existing_code".into(),params:reply(),instructions:vec![
            Instruction{id:20,op:lit(b"code")},
            Instruction{id:21,op:Op::JsonFieldString(2,20)},
            Instruction{id:22,op:lit(b"Ok")},
            Instruction{id:23,op:Op::EqBytes(21,22)}
        ],terminator:Terminator::Branch{condition:23,if_true:"receipt_shape".into(),
            true_args:vec![99,97,98,96,2],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98,96]}},
        Block{id:"receipt_shape".into(),params:reply(),instructions:vec![
            Instruction{id:10,op:lit(b"payload")},
            Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
            Instruction{id:12,op:Op::Len(11)},
            Instruction{id:13,op:Op::ConstU32(280)},
            Instruction{id:14,op:Op::EqU32(12,13)}
        ],terminator:Terminator::Branch{condition:14,if_true:"receipt_digest".into(),
            true_args:vec![99,97,98,96,11],if_false:"receipt_collision".into(),
            false_args:vec![99,97,98,96]}},
        Block{id:"receipt_digest".into(),params:reply(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(1)},
            Instruction{id:11,op:Op::ConstU32(32)},
            Instruction{id:12,op:Op::Slice(2,10,11)},
            Instruction{id:13,op:Op::Sha256(97)},
            Instruction{id:14,op:Op::EqBytes(12,13)}
        ],terminator:Terminator::Branch{condition:14,if_true:"receipt_matched".into(),
            true_args:vec![99,97,98,96],if_false:"receipt_collision".into(),
            false_args:vec![99,97,98,96]}},
        Block{id:"receipt_matched".into(),params:ctx(),
            instructions:vec![Instruction{id:95,op:Op::ConstU32(1)}],
            terminator:Terminator::Jump{target:"offer_poll_header".into(),args:vec![99,97,98,95]}},
        Block{id:"receipt_collision".into(),params:ctx(),
            instructions:vec![Instruction{id:95,op:Op::ConstU32(2)}],
            terminator:Terminator::Jump{target:"offer_poll_header".into(),args:vec![99,97,98,95]}}
    ]);
    if cache{
        f.blocks.push(Block{id:"receipt_cached".into(),params:ctx(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(0)},
            Instruction{id:11,op:Op::EqU32(96,10)}
        ],terminator:Terminator::Branch{condition:11,if_true:"pending_artifact".into(),
            true_args:vec![99,97,98,96],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98,96]}});
    }
    p.validate().expect("typed content-bound artifact and receipt cache");
    p
}
fn receipt_offer(arm:&str,phase:usize,offset:u64)->(usize,bool){
    if arm=="SPACE"{return (0,false);}
    let slot=if offset==16{if phase==0{1}else{2}}else{0};
    (slot,arm=="ID_CONFLICT"&&slot==0&&(phase==1||offset==32))
}
fn receipt_episode(w:&mut World,root:&str,arm:&str,phase:usize)
    ->(LifetimeIndexProbe,Vec<(u64,u64,usize,bool,String)>){
    let start=w.state.step;
    let mut peak=LifetimeIndexProbe::default();peak.sample(w);
    let mut publications=Vec::new();
    while w.state.step<start+180{
        let offset=w.state.step-start;
        if (arm=="SPACE"&&[0,28].contains(&offset))||
            (arm!="SPACE"&&[0,16,32].contains(&offset)){
            let (slot,conflict)=receipt_offer(arm,phase,offset);
            if arm=="SPACE"&&offset==28{
                assert_eq!(paid_memory_value(w),(b"1".to_vec(),0));
                w.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity+=512;
            }
            offer_publish(w,slot);
            if conflict{
                let mut offer=offer_fixture(0);offer.held_out_input=offer_fixture(1).held_out_input;
                w.state.objects.get_mut(OFFER_PUBLIC).unwrap().bytes=serde_json::to_vec(&offer).unwrap();
            }
            publications.push((w.state.step,w.state.objects[OFFER_PUBLIC].version,
                slot,conflict,w.state_hash()));peak.sample(w);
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
fn assert_bound_artifact(bytes:&[u8],slot:usize){
    use sha2::{Digest,Sha256};
    let input=offer_fixture(slot).held_out_input;
    assert_eq!(bytes.len(),280);
    assert_eq!(bytes[0],hidden_transform(129,&input) as u8);
    assert_eq!(&bytes[1..33],Sha256::digest(&input).as_slice());
    assert!(bytes[33..].iter().all(|x|*x==0x55));
}
#[test]
#[ignore="frozen durable receipt identity and continuation caching"]
fn s29_content_bound_receipt_native(){
    receipt_native_impl(32,false,false,false);
}

#[test]
#[ignore="frozen bounded receipt polling budget revision"]
fn s29_bounded_receipt_poll_native(){
    receipt_native_impl(20,false,false,false);
}

#[test]
#[ignore="original receipt cache independently observed"]
fn s29_original_receipt_cache_native(){
    receipt_native_impl(32,true,false,false);
}

#[test]
#[ignore="frozen generic own-prefix receipt observation"]
fn s29_paid_prefix_receipt_native(){
    receipt_native_impl(32,false,true,false);
}

fn prefix_receipt_root(cache:bool)->Program{
    let mut p=bound_receipt_root(cache);
    let f=&mut p.functions[0];
    for id in ["receipt_fresh_read","pending_artifact"]{
        let b=f.blocks.iter_mut().find(|b|b.id==id).unwrap();
        b.instructions.iter_mut().find(|i|i.id==10).unwrap().op=
            lit(b"/sys/self-prefix/33/outcomes/s29-offer-");
    }
    let b=f.blocks.iter_mut().find(|b|b.id=="receipt_shape").unwrap();
    b.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstU32(37);
    if let Terminator::Branch{if_true,..}=&mut b.terminator{*if_true="receipt_prefix_size".into();}
    else{panic!("expected receipt shape guard");}
    let params=b.params.clone();
    f.blocks.push(Block{id:"receipt_prefix_size".into(),params,instructions:vec![
        Instruction{id:10,op:Op::ConstU32(0)},
        Instruction{id:11,op:Op::ConstU32(4)},
        Instruction{id:12,op:Op::Slice(2,10,11)},
        Instruction{id:13,op:lit(&280u32.to_le_bytes())},
        Instruction{id:14,op:Op::EqBytes(12,13)}
    ],terminator:Terminator::Branch{condition:14,if_true:"receipt_digest".into(),
        true_args:vec![99,97,98,96,2],if_false:"receipt_collision".into(),
        false_args:vec![99,97,98,96]}});
    let b=f.blocks.iter_mut().find(|b|b.id=="receipt_digest").unwrap();
    b.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::ConstU32(5);
    p.validate().expect("typed generic prefix receipt verifier");p
}

#[test]
#[ignore="frozen exact public payload memo at unchanged sensing cadence"]
fn s29_public_payload_memo_native(){
    receipt_native_impl(32,false,true,true);
}

fn public_payload_memo_root()->Program{
    let mut p=prefix_receipt_root(true);
    let f=&mut p.functions[0];
    let yields=f.blocks.iter().filter_map(|b|match &b.terminator{
        Terminator::Yield{next,..}=>Some(next.clone()),_=>None
    }).collect::<std::collections::BTreeSet<_>>();
    for b in &mut f.blocks{
        assert!(b.params.iter().all(|p|p.id!=94)&&b.instructions.iter().all(|i|i.id!=94));
        if b.id=="entry"{b.instructions.push(Instruction{id:94,op:lit(b"")});}
        else{
            let pos=if yields.contains(&b.id){b.params.len()-1}else{b.params.len()};
            b.params.insert(pos,Param{id:94,ty:Type::Bytes});
        }
        match &mut b.terminator{
            Terminator::Jump{args,..}=>args.push(94),
            Terminator::Branch{true_args,false_args,..}=>{true_args.push(94);false_args.push(94);},
            Terminator::RepeatBounded{body_args,done_args,..}|
            Terminator::RepeatScoped{body_args,done_args,..}=>{body_args.push(94);done_args.push(94);},
            Terminator::Yield{next_args,..}=>next_args.push(94),
            Terminator::Return{..}=>{}
        }
    }
    let ctx=||vec![Param{id:99,ty:Type::U32},Param{id:97,ty:Type::Bytes},
        Param{id:98,ty:Type::Bytes},Param{id:96,ty:Type::U32},Param{id:94,ty:Type::Bytes}];
    let with_payload=||{let mut ps=ctx();ps.push(Param{id:11,ty:Type::Bytes});ps};
    let b=f.blocks.iter_mut().find(|b|b.id=="offer_parse").unwrap();
    assert_eq!(b.instructions.iter().map(|i|i.id).collect::<Vec<_>>(),vec![10,11,12,13,14]);
    let parse_ops=b.instructions[2..].to_vec();
    let mut parse_term=b.terminator.clone();
    if let Terminator::Branch{true_args,false_args,..}=&mut parse_term{
        assert_eq!(true_args.pop(),Some(94));assert_eq!(false_args.pop(),Some(94));
        true_args.push(11);false_args.push(11);
    }else{panic!("expected exact original offer parser");}
    b.instructions.truncate(2);
    b.instructions.push(Instruction{id:15,op:Op::EqBytes(11,94)});
    b.terminator=Terminator::Branch{condition:15,if_true:"memo_check_status".into(),
        true_args:vec![99,97,98,96,94,11],if_false:"memo_parse".into(),
        false_args:vec![99,97,98,96,94,11]};
    f.blocks.extend([
        Block{id:"memo_check_status".into(),params:with_payload(),instructions:vec![
            Instruction{id:10,op:Op::ConstU32(0)},Instruction{id:12,op:Op::EqU32(96,10)}
        ],terminator:Terminator::Branch{condition:12,if_true:"memo_parse".into(),
            true_args:vec![99,97,98,96,94,11],if_false:"offer_poll_header".into(),
            false_args:vec![99,97,98,96,94]}},
        Block{id:"memo_parse".into(),params:with_payload(),instructions:parse_ops,terminator:parse_term}
    ]);
    p.validate().expect("typed exact public payload memo");p
}

#[test]
#[ignore="frozen resource-accounted memo equivalence revision"]
fn s29_public_memo_resource_accounting_native(){
    assert_eq!(std::env::var("OCEE_S29_RECEIPT_ARM").unwrap(),"SPACE");
    receipt_native_impl_accounted(32,false,true,true,true);
}

fn receipt_native_impl(poll_limit:u32,cache_only:bool,prefix:bool,memo:bool){
    receipt_native_impl_accounted(poll_limit,cache_only,prefix,memo,false);
}

fn receipt_native_impl_accounted(poll_limit:u32,cache_only:bool,prefix:bool,memo:bool,accounted:bool){
    let arm=std::env::var("OCEE_S29_RECEIPT_ARM").unwrap();
    assert!(matches!(arm.as_str(),"SPACE"|"REORDER"|"ID_CONFLICT"));
    let (mut base,_,target,_,registered)=lifetime_setup(129);
    let before=spend(&base);
    let roots=(if memo{[prefix_receipt_root(true),public_payload_memo_root()]}
        else if prefix{[prefix_receipt_root(false),prefix_receipt_root(true)]}
        else{[bound_receipt_root(false),bound_receipt_root(true)]}).into_iter()
        .map(|mut p|{
            if poll_limit!=32{
                let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="offer_poll_header").unwrap();
                if let Terminator::RepeatScoped{limit,aggregate_limit,..}=&mut b.terminator{
                    assert_eq!((*limit,*aggregate_limit),(32,96));
                    *limit=poll_limit;*aggregate_limit=3*poll_limit;
                }else{panic!("expected bounded polling header");}
                p.validate().expect("typed revised polling root");
            }
            (p.content_hash().unwrap(),p.canonical_bytes())
        }).collect::<Vec<_>>();
    let total=roots.iter().map(|(_,b)|b.len() as u64+64).sum::<u64>();
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+total;
    quota_wait_next_grant(&mut base);
    for (i,(h,b)) in roots.iter().enumerate(){
        assert!(!b.windows(64).any(|x|x==registered.as_bytes()||x==target.as_bytes()));
        put(&mut base,version_key(h),b.clone());
        put(&mut base,format!("/self/pins/s29-receipt-root-{i}"),h.as_bytes().to_vec());
    }
    let used=base.state.organisms[&ORGANISM_ID].storage_used;
    base.state.nodes.get_mut(&NodeId::A).unwrap().storage_capacity=used+if arm=="SPACE"{195}else{1200};
    quota_wait_next_grant(&mut base);
    let after=spend(&base);let base_hash=base.state_hash();
    let inventory=lifetime_extra_versions(&base);
    let mut measurements=Vec::new();
    let mut baseline=Vec::new();
    for (policy,(root,raw)) in roots.iter().enumerate(){
        if cache_only&&policy==0{continue;}
        let mut w=World::from_snapshot(&base.snapshot_json()).unwrap();
        for phase in 0..if arm=="SPACE"{1}else{2}{
            if phase==1{quota_wait_next_grant(&mut w);}
            lifetime_set_active(&mut w,root);
            assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
            let start=w.state.step;let start_a=w.state.nodes[&NodeId::A].gas_available;
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let (peak,pubs)=receipt_episode(&mut w,root,&arm,phase);
            // Observational diagnostic only: preserve the frozen endpoint and all assertions.
            let org=&w.state.organisms[&ORGANISM_ID];
            let mut codes=std::collections::BTreeMap::<String,usize>::new();
            let mut actions=std::collections::BTreeMap::<String,usize>::new();
            let mut trace=Vec::new();
            let mut vm_a=0u64;let mut action_a=0u64;
            for e in w.audit.iter().filter(|e|e.step>=start){
                *codes.entry(format!("{:?}",e.result.code)).or_default()+=1;
                vm_a+=e.result.vm_gas_charged;action_a+=e.result.gas_charged;
                let kind=match &e.action{
                    Some(Action::Read{key,..})=>format!("Read:{key}"),
                    Some(Action::Write{key,..})=>format!("Write:{key}"),
                    Some(Action::Exec{..})=>"Exec".to_string(),
                    Some(Action::IndexVersionRefs{..})=>"IndexVersionRefs".to_string(),
                    Some(Action::ReclaimIndexedVersion{..})=>"ReclaimIndexedVersion".to_string(),
                    Some(_)=>"Other".to_string(),None=>"NoAction".to_string()
                };
                *actions.entry(kind.clone()).or_default()+=1;
                trace.push((e.step,kind,format!("{:?}",e.result.code),e.result.vm_gas_charged,e.result.gas_charged));
            }
            let continuation=serde_json::to_value(&org.vm_continuation).unwrap();
            let continuation_summary=continuation.as_object().map(|m|m.iter()
                .map(|(k,v)|(k.clone(),if v.is_array(){serde_json::json!({"array_len":v.as_array().unwrap().len()})}
                    else if v.is_object(){serde_json::json!({"object_keys":v.as_object().unwrap().keys().collect::<Vec<_>>()})}
                    else{v.clone()})).collect::<std::collections::BTreeMap<_,_>>());
            println!("S29_RECEIPT_DIAG arm={arm} policy={policy} phase={phase} root={root} start={start} end={} start_A={start_a} remaining_A={} last_return={:?} continuation={continuation_summary:?} codes={codes:?} actions={actions:?} VM_A={vm_a} world_A={action_a} first={:?} tail={:?}",
                w.state.step,w.state.nodes[&NodeId::A].gas_available,org.last_return,
                &trace[..trace.len().min(20)],&trace[trace.len().saturating_sub(24)..]);
            let (rp,rpubs)=receipt_episode(&mut replay,root,&arm,phase);
            assert_eq!(peak,rp);assert_eq!(pubs,rpubs);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let expected_slots=if arm=="SPACE"{vec![0,0]}else if phase==0{vec![0,1]}else{vec![2]};
            let terminal=4*(expected_slots.len() as u32)+if arm=="ID_CONFLICT"{2}else{1};
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(terminal)));
            let mut tasks=Vec::new();let mut execs=Vec::new();let mut lookups=Vec::new();
            let mut poll_a=0u64;let mut lookup_a=0u64;let mut exec_a=0u64;let mut task_a=0u64;
            let mut vm=0u64;let mut world=0u64;let mut indexes=0;
            let mut marks=Vec::new();
            for e in w.audit.iter().filter(|e|e.step>=start){
                vm+=e.result.vm_gas_charged;world+=e.result.gas_charged;
                match &e.action{
                    Some(Action::Read{key,..}) if key==OFFER_PUBLIC=>{
                        assert_eq!(e.result.code,Code::Ok);poll_a+=e.result.gas_charged;
                    },
                    Some(Action::Read{key,..}) if key.starts_with(OFFER_OUTCOME)||
                        key.starts_with("/sys/self-prefix/33/outcomes/s29-offer-")=>{
                        assert!(matches!(e.result.code,Code::Ok|Code::NotFound));
                        let normalized=if prefix{
                            let suffix=key.strip_prefix("/sys/self-prefix/33/outcomes/s29-offer-").unwrap();
                            if e.result.code==Code::Ok{
                                assert_eq!(e.result.gas_charged,3);
                                assert_eq!(e.result.payload.len(),37);
                                assert_eq!(&e.result.payload[..4],&280u32.to_le_bytes());
                            }
                            format!("{OFFER_OUTCOME}{suffix}")
                        }else{assert!(key.starts_with(OFFER_OUTCOME));key.clone()};
                        lookup_a+=e.result.gas_charged;lookups.push((e.step,normalized,e.result.code));
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(program_hash,&registered);
                        let slot=expected_slots[execs.len()];
                        assert_eq!(input,&offer_fixture(slot).held_out_input);
                        assert_eq!(e.result.code,Code::Ok);
                        assert_eq!(serde_json::from_slice::<Value>(&e.result.payload).unwrap(),
                            Value::U32(hidden_transform(129,input)));
                        execs.push((e.step,slot));exec_a+=e.result.gas_charged;
                    },
                    Some(Action::Write{key,bytes,..})=>{
                        assert_ne!(key,"/self/active");
                        if key.starts_with(OFFER_OUTCOME){
                            let slot=expected_slots[tasks.len()];
                            assert_eq!(key,&format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8));
                            assert_bound_artifact(bytes,slot);
                            assert_eq!(execs.last().unwrap().1,slot);
                            let code=if arm=="SPACE"&&tasks.is_empty(){Code::Quota}else{Code::Ok};
                            assert_eq!(e.result.code,code);
                            tasks.push((e.step,slot,e.result.code,e.result.gas_charged));
                            task_a+=e.result.gas_charged;
                        }else if key==S29_DRY_KEY{
                            assert_eq!(e.result.code,Code::Ok);assert_eq!(bytes,b"1");marks.push(e.step);
                        }
                    },
                    Some(Action::IndexVersionRefs{..})=>{assert_eq!(e.result.code,Code::Ok);indexes+=1;},
                    Some(Action::ReclaimIndexedVersion{..})=>assert_eq!(e.result.code,Code::Conflict),
                    _=>{}
                }
            }
            assert_eq!(tasks.len(),expected_slots.len());assert_eq!(execs.len(),tasks.len());
            assert_eq!(indexes,usize::from(arm=="SPACE"));
            assert_eq!(marks.len(),indexes);
            if arm=="SPACE"{assert_eq!(paid_memory_value(&w),(b"1".to_vec(),0));}
            else{assert!(!w.state.objects.contains_key(S29_DRY_KEY));}
            for slot in 0..3{
                let key=format!("{OFFER_OUTCOME}{:02x}",b'a'+slot as u8);
                let exists=if arm=="SPACE"{slot==0}else{slot<=1||phase==1};
                assert_eq!(w.state.objects.contains_key(&key),exists);
                if exists{let obj=&w.state.objects[&key];assert_eq!(obj.version,0);assert_bound_artifact(&obj.bytes,slot);}
            }
            for h in &inventory{assert!(w.state.objects.contains_key(&version_key(h)));}
            assert_eq!(w.state.objects[REGISTRY].bytes,registered.as_bytes());
            let ok_reads=lookups.iter().filter(|(_,_,c)|*c==Code::Ok).count();
            let non_task=vm+world-task_a;
            if memo{
                let mut balance=start_a;
                let mut scans=0;
                let timeline=w.audit.iter().filter(|e|e.step>=start)
                    .map(|e|{
                        let mut payload=e.result.payload.clone();
                        let mut fee=e.result.gas_charged;
                        if accounted{
                            balance=balance.checked_sub(e.result.vm_gas_charged+fee).unwrap();
                            match &e.action{
                                Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                                    assert_eq!(e.result.code,Code::Ok);assert_eq!(fee,2);
                                    let mut v:serde_json::Value=serde_json::from_slice(&payload).unwrap();
                                    assert_eq!(v["a_available"].as_u64(),Some(balance));
                                    v["a_available"]=serde_json::Value::Null;
                                    payload=serde_json::to_vec(&v).unwrap();
                                },
                                Some(Action::Observe{..})=>{
                                    assert_eq!(e.result.code,Code::Ok);assert_eq!(fee,1);
                                    let mut v:serde_json::Value=serde_json::from_slice(&payload).unwrap();
                                    assert_eq!(v[0].as_u64(),Some(e.step));
                                    assert_eq!(v[1].as_u64(),Some(balance));
                                    v[1]=serde_json::Value::Null;
                                    payload=serde_json::to_vec(&v).unwrap();
                                },
                                Some(Action::IndexVersionRefs{..})=>{
                                    assert_eq!(e.result.code,Code::Ok);
                                    let scanned=u64::from_le_bytes(payload.as_slice().try_into().unwrap());
                                    assert_eq!(fee,2+scanned.div_ceil(64)+inventory.len() as u64);
                                    let adjusted=scanned+raw.len() as u64;
                                    println!("S29_MEMO_INDEX_ACCOUNT policy={policy} step={} scanned_B={scanned} fee_A={fee} installed={} active_root_B={} adjusted_B={adjusted}",e.step,inventory.len(),raw.len());
                                    payload=adjusted.to_le_bytes().to_vec();
                                    fee=0; // only comparison projection; real fee stays in non_task
                                    scans+=1;
                                },
                                _=>{}
                            }
                        }
                        (e.step,e.action.clone(),e.result.code,payload,fee)
                    }).collect::<Vec<_>>();
                if accounted{
                    assert_eq!(scans,1);
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                }
                if policy==0{baseline.push((timeline,non_task));}
                else{
                    assert_eq!(timeline,baseline[phase].0,"exact world timeline must be preserved");
                    assert!(non_task<baseline[phase].1,"memo must reduce cost at equal world trajectory");
                }
                println!("S29_PUBLIC_MEMO arm={arm} phase={phase} policy={policy} root_B={} non_task_A={non_task} VM_A={vm} world_A={world} task_A={task_a} final_A={} matched={}",
                    raw.len(),w.state.nodes[&NodeId::A].gas_available,policy==1);
            }
            if arm=="SPACE"{measurements.push((ok_reads,non_task));}
            if arm!="SPACE"{
                // At least one real on-disk lookup of a repeated identity
                // after intervening offer, and after the explicit restart.
                assert!(lookups.iter().any(|(step,key,code)|*step>=start+32&&
                    key==&format!("{OFFER_OUTCOME}61")&&*code==Code::Ok));
                if phase==1{assert!(lookups.iter().any(|(step,key,code)|*step<start+16&&
                    key==&format!("{OFFER_OUTCOME}61")&&*code==Code::Ok));}
            }
            println!("S29_RECEIPT_DONE arm={arm} phase={phase} policy={} root={root} root_B={} base={base_hash} start={start} start_A={start_a} pubs={pubs:?} tasks={tasks:?} execs={execs:?} lookups={lookups:?} receipt_status={terminal} VM_A={vm} world_A={world} poll_A={poll_a} lookup_A={lookup_a} exec_A={exec_a} task_A={task_a} non_task_A={non_task} setup_VM_A={} setup_world_A={} storage_peak={} index_peak_unbilled={} replay=true B=20",
                if memo{if policy==0{"CACHE_BASE"}else{"PUBLIC_MEMO"}}
                else if policy==0{"VERIFY"}else{"CACHE"},raw.len(),after.0-before.0,after.1-before.1,
                peak.storage_peak,peak.post_tick_peak);
        }
    }
    if arm=="SPACE"&&!cache_only&&!memo{
        assert_eq!(measurements.len(),2);
        assert!(measurements[1].0<measurements[0].0);
        assert!(measurements[1].1<measurements[0].1);
    }
}
