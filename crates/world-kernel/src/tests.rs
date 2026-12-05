    use super::*;

    #[test]
    fn paid_own_range_contract(){
        let mut w=World::new(Config::default());
        let bytes=(0..280).map(|i|(i%256) as u8).collect::<Vec<_>>();
        assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key:"/self/range/probe".into(),
            bytes:bytes.clone(),expected_version:None})).code,Code::Ok);
        w.state.objects.insert("/self/range/foreign".into(),Object{owner:0,version:0,bytes:vec![9]});
        let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
        let before=w.state.objects.clone();
        let cases=[
            ("/sys/self-range/0/64/range/probe",Code::Ok,3,bytes[..64].to_vec()),
            ("/sys/self-range/65/129/range/probe",Code::Ok,5,bytes[65..194].to_vec()),
            ("/sys/self-range/279/1/range/probe",Code::Ok,3,bytes[279..].to_vec()),
            ("/sys/self-range/280/1/range/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-range/01/1/range/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-range/0/0/range/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-range/0/4097/range/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-range/0/1/range/../probe",Code::BadRequest,0,vec![]),
            ("/sys/self-range/0/1/range/missing",Code::NotFound,0,vec![]),
            ("/sys/self-range/0/1/range/foreign",Code::Denied,0,vec![]),
        ];
        for (key,code,fee,payload) in cases{
            let action=Action::Read{actor:ORGANISM_ID,key:key.into()};
            let a=w.state.nodes[&NodeId::A].gas_available;
            let r=w.tick(Some(action.clone()));
            assert_eq!(r.code,code);assert_eq!(r.gas_charged,fee);assert_eq!(r.payload,payload);
            assert_eq!(a-w.state.nodes[&NodeId::A].gas_available,fee);
            assert_eq!(r,replay.tick(Some(action)));
        }
        assert_eq!(w.state.objects,before);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        let mut low=World::new(Config{a_gas_per_epoch:2,..Config::default()});
        low.state.objects.insert("/self/range/probe".into(),Object{owner:ORGANISM_ID,version:0,bytes:vec![7]});
        low.state.organisms.get_mut(&ORGANISM_ID).unwrap().storage_used=1;
        let r=low.tick(Some(Action::Read{actor:ORGANISM_ID,key:"/sys/self-range/0/1/range/probe".into()}));
        assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);assert!(r.payload.is_empty());
        assert_eq!(low.state.nodes[&NodeId::A].gas_available,2);
        println!("S29_RANGE_CONTRACT replay=true");
    }

    #[test]
    fn paid_own_prefix_contract(){
        let mut w=World::new(Config::default());
        let bytes=(0..280).map(|i|(i%256) as u8).collect::<Vec<_>>();
        for (key,value) in [("/self/prefix/probe",bytes.clone()),("/self/prefix/empty",vec![])]{
            assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key:key.into(),
                bytes:value,expected_version:None})).code,Code::Ok);
        }
        // Explicit foreign fixture; neither prefix nor full read may disclose it.
        w.state.objects.insert("/self/prefix/foreign".into(),Object{owner:0,version:0,bytes:vec![9]});
        let initial=w.snapshot_json();
        let before=w.state.objects.clone();
        let used=w.state.organisms[&ORGANISM_ID].storage_used;
        let read=|key:&str|Action::Read{actor:ORGANISM_ID,key:key.into()};
        let cases=[
            ("/self/prefix/probe",Code::Ok,6,bytes.clone()),
            ("/sys/self-prefix/33/prefix/probe",Code::Ok,3,
                [280u32.to_le_bytes().as_slice(),&bytes[..33]].concat()),
            ("/sys/self-prefix/256/prefix/probe",Code::Ok,7,
                [280u32.to_le_bytes().as_slice(),&bytes[..256]].concat()),
            ("/sys/self-prefix/33/prefix/empty",Code::Ok,3,0u32.to_le_bytes().to_vec()),
            ("/sys/self-prefix/33/prefix/missing",Code::NotFound,0,vec![]),
            ("/sys/self-prefix/33/prefix/foreign",Code::Denied,0,vec![]),
            ("/sys/self-prefix/033/prefix/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-prefix/0/prefix/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-prefix/257/prefix/probe",Code::BadRequest,0,vec![]),
            ("/sys/self-prefix/33/prefix/../probe",Code::BadRequest,0,vec![]),
            ("/sys/self-prefix/33//probe",Code::BadRequest,0,vec![]),
            ("/sys/self-prefix/33/",Code::BadRequest,0,vec![]),
        ];
        let mut replay=World::from_snapshot(&initial).unwrap();
        for (key,code,fee,payload) in cases{
            let a=w.state.nodes[&NodeId::A].gas_available;
            let result=w.tick(Some(read(key)));
            assert_eq!(result.code,code);assert_eq!(result.gas_charged,fee);
            assert_eq!(result.payload,payload);
            assert_eq!(a-w.state.nodes[&NodeId::A].gas_available,fee);
            assert_eq!(result,replay.tick(Some(read(key))));
        }
        assert_eq!(w.state.objects,before);assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,used);
        assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
        // True configured low grant (not a balance mutation); a zero-byte write
        // costs at least one A, leaving insufficient gas for the three-A read.
        let mut low=World::new(Config{a_gas_per_epoch:2,..Config::default()});
        // A foreign/missing object may not be used as a proxy for a gas refusal.
        // Install a real existing own object in the initial fixture, with proper storage accounting.
        low.state.objects.insert("/self/prefix/probe".into(),Object{owner:ORGANISM_ID,version:0,bytes:vec![7]});
        low.state.organisms.get_mut(&ORGANISM_ID).unwrap().storage_used=1;
        let r=low.tick(Some(read("/sys/self-prefix/33/prefix/probe")));
        assert_eq!(r.code,Code::Gas);assert_eq!(r.gas_charged,0);assert!(r.payload.is_empty());
        assert_eq!(low.state.nodes[&NodeId::A].gas_available,2);
        println!("S29_PREFIX_CONTRACT full_B=280 full_A=6 prefix_payload_B=37 prefix_A=3 replay=true");
    }

    #[test]
    fn event_is_applied_before_new_epoch_grant() {
        let mut w=World::new(Config::default());
        w.schedule_event(ScheduledEvent {
            due_step: 1024, priority:0,sequence_no:0,
            kind: EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:4_000},
        });
        for _ in 0..1024 { w.tick(None); }
        assert_eq!(w.state.step,1024);
        let r=w.tick(Some(Action::Observe{actor:ORGANISM_ID}));
        assert_eq!(r.code,Code::Ok);
        assert_eq!(w.state.nodes[&NodeId::A].gas_available,3_999);
        assert_eq!(w.state.last_granted_epoch,Some(1));
    }

    #[test]
    fn c_message_is_delayed_and_b_cannot_be_addressed() {
        let mut w=World::new(Config::default());
        assert_eq!(w.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::B,bytes:vec![1],
        })).code,Code::Denied);
        assert_eq!(w.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:vec![42],
        })).code,Code::Ok);
        assert!(w.state.mailboxes.get(&NodeId::C).is_none());
        w.tick(None); // at step=2, message is still in flight
        assert!(w.state.mailboxes.get(&NodeId::C).is_none());
        w.tick(None); // at step=3, first delivery
        assert_eq!(w.state.mailboxes[&NodeId::C][0].bytes,vec![42]);
    }

    #[test]
    fn atomic_cas_and_storage_limit() {
        let mut w=World::new(Config{a_storage_bytes:2,..Config::default()});
        let write=|bytes:Vec<u8>,expected_version| Action::Write{
            actor:ORGANISM_ID,key:"/self/test".into(),expected_version,bytes
        };
        assert_eq!(w.tick(Some(write(vec![1,2],None))).code,Code::Ok);
        assert_eq!(w.tick(Some(write(vec![9],None))).code,Code::Conflict);
        assert_eq!(w.tick(Some(write(vec![1,2,3],Some(0)))).code,Code::Quota);
        assert_eq!(w.state.objects["/self/test"].bytes,vec![1,2]);
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,2);
    }

    #[test]
    fn identical_trace_produces_identical_hashes_and_snapshots() {
        let actions=[
            Some(Action::Observe{actor:ORGANISM_ID}),
            Some(Action::Write{actor:ORGANISM_ID,key:"/self/n".into(),
                expected_version:None,bytes:vec![1,2,3]}),
            Some(Action::Send{actor:ORGANISM_ID,destination:NodeId::C,
                bytes:vec![7]}),
            None,
            None,
        ];
        let mut a=World::new(Config::default());
        let mut b=World::new(Config::default());
        for action in actions {
            a.tick(action.clone());
            b.tick(action);
        }
        assert_eq!(a.state_hash(),b.state_hash());
        assert_eq!(a.audit,b.audit);
        let restored=World::from_snapshot(&a.snapshot_json()).unwrap();
        assert_eq!(a,restored);
        b.tick(Some(Action::Observe{actor:ORGANISM_ID}));
        assert_ne!(a.state_hash(),b.state_hash());
    }

    #[test]
    fn semantic_witness_requires_a_real_executed_tool_not_a_gas_refusal(){
        use ocee_organism_vm::{
            Block,Function,Instruction,Op,Param,Program,Terminator,Type,
        };
        let pure=Program{format_version:1,entry_function:"main".into(),
            functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],
                returns:Type::U32,blocks:vec![Block{id:"entry".into(),
                    params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:1,op:Op::ConstU32(0)}],
                    terminator:Terminator::Return{value:1}
                }]}]};
        pure.validate().unwrap();
        let hash=pure.content_hash().unwrap();
        let mut world=World::with_protocol(Config::default(),Family::P0,5);
        assert_eq!(world.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),
            expected_version:None,bytes:pure.canonical_bytes()
        })).code,Code::Ok);
        assert_eq!(world.tick(Some(Action::Write{
            actor:ORGANISM_ID,key:"/self/tools/transform-v1".into(),
            expected_version:None,bytes:hash.as_bytes().to_vec()
        })).code,Code::Ok);
        world.state.nodes.get_mut(&NodeId::A).unwrap().gas_available=0;
        let refused=world.tick(Some(Action::Exec{
            actor:ORGANISM_ID,program_hash:hash,input:vec![]
        }));
        assert_eq!(refused.code,Code::Gas);
        assert!(!world.state.objects.contains_key("/public/E001/semantic-witness"),
            "a refused action must not leak the hidden output as a witness");
        assert!(!world.state.objects.contains_key("/public/E001/semantic-audit"),
            "a refused action must not leak the secondary simulated answer");
    }

    #[test]
    fn s42_stale_drop_cannot_authorize_recovery_for_newer_inflight_request(){
        // Fixture directly arms a known task hash. S39 independently tests
        // that an organism cannot forge an ArmTaskFence capability.
        let mut w=World::with_protocol(Config{
            message_delay:8,..Config::default()
        },Family::P2,42);
        let original=b"task-v1".to_vec();
        w.state.objects.insert("/public/E001/compose-depth".into(),
            Object{owner:0,version:0,bytes:original.clone()});
        w.state.task_fences.insert(ORGANISM_ID,hash_bytes(&original));
        let send=||Action::Send{actor:ORGANISM_ID,
            destination:NodeId::C,bytes:vec![0x10]};
        let first=w.tick(Some(send()));
        assert_eq!(first.code,Code::Ok);
        let first_id=u64::from_le_bytes(first.payload.as_slice().try_into().unwrap());
        for _ in 0..4{w.tick(None);}
        let second=w.tick(Some(send()));
        assert_eq!(second.code,Code::Ok);
        let second_id=u64::from_le_bytes(second.payload.as_slice().try_into().unwrap());
        assert!(second_id>first_id);
        assert_eq!(w.state.last_guarded_send.get(&ORGANISM_ID),Some(&second_id));

        // World revision occurs after BOTH accepted sends, before either
        // service commitment. The first drop is not the latest request.
        let task=w.state.objects.get_mut("/public/E001/compose-depth").unwrap();
        task.bytes=b"task-v2".to_vec();task.version+=1;
        for _ in 0..12{
            if !w.state.fence_drops.is_empty(){break;}
            w.tick(None);
        }
        assert_eq!(w.state.fence_drops.len(),1);
        assert_eq!(w.state.fence_drops[0].message_id,first_id);
        assert!(w.state.guarded_sends.contains_key(&second_id));
        assert!(!w.has_latest_recoverable_drop(ORGANISM_ID));
        let stale=w.tick(Some(Action::FenceStatus{actor:ORGANISM_ID}));
        assert_eq!(stale.code,Code::Empty);
        assert_eq!(stale.gas_charged,1);
        assert_eq!(w.tick(Some(Action::RestartRoot{
            actor:ORGANISM_ID
        })).code,Code::Denied);

        // Only after the newer request is itself actually dropped may
        // FenceStatus report an eligible cause; no B operation executed.
        for _ in 0..12{
            if w.state.fence_drops.len()==2{break;}
            w.tick(None);
        }
        assert_eq!(w.state.fence_drops.len(),2);
        assert_eq!(w.state.fence_drops[1].message_id,second_id);
        assert!(w.has_latest_recoverable_drop(ORGANISM_ID));
        let restored=World::from_snapshot(&w.snapshot_json()).unwrap();
        assert_eq!(w.state_hash(),restored.state_hash());
        assert_eq!(restored.state.last_guarded_send[&ORGANISM_ID],second_id);
        let fresh=w.tick(Some(Action::FenceStatus{actor:ORGANISM_ID}));
        assert_eq!(fresh.code,Code::Ok);
        assert_eq!(fresh.gas_charged,1);
        assert!(w.state.service_events.is_empty());
        assert!(w.state.guarded_restarts.is_empty());
    }

    #[test]
    fn s42_missing_public_task_never_authorizes_restart(){
        let mut w=World::with_protocol(Config{
            message_delay:2,..Config::default()
        },Family::P2,42);
        let task=b"task-v1".to_vec();
        w.state.objects.insert("/public/E001/compose-depth".into(),
            Object{owner:0,version:0,bytes:task.clone()});
        w.state.task_fences.insert(ORGANISM_ID,hash_bytes(&task));
        let sent=w.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:vec![0x10]
        }));
        assert_eq!(sent.code,Code::Ok);
        let id=u64::from_le_bytes(sent.payload.as_slice().try_into().unwrap());
        // The environment removes the public task before service consumption.
        w.state.objects.remove("/public/E001/compose-depth");
        for _ in 0..12{
            if !w.state.fence_drops.is_empty(){break;}
            w.tick(None);
        }
        assert_eq!(w.state.fence_drops.len(),1);
        assert_eq!(w.state.fence_drops[0].message_id,id);
        assert_eq!(w.state.fence_drops[0].observed_hash,None);
        assert!(!w.has_latest_recoverable_drop(ORGANISM_ID));
        let status=w.tick(Some(Action::FenceStatus{actor:ORGANISM_ID}));
        assert_eq!(status.code,Code::Empty);
        assert_eq!(status.gas_charged,1);
        assert_eq!(w.tick(Some(Action::RestartRoot{
            actor:ORGANISM_ID
        })).code,Code::Denied);
        assert!(w.state.guarded_restarts.is_empty());
        assert!(w.state.service_events.is_empty());
        let reloaded=World::from_snapshot(&w.snapshot_json()).unwrap();
        assert_eq!(w.state_hash(),reloaded.state_hash());
    }


    #[test]
    fn s42b_explicit_u64_receipt_blocks_wrong_id_and_pending_sibling(){
        let mut w=World::with_protocol(Config{
            message_delay:8,..Config::default()
        },Family::P2,42);
        // Real successful SEND ids extend beyond u32::MAX.
        w.state.next_sequence=(u32::MAX as u64)+80;
        let old=b"task-v1".to_vec();
        w.state.objects.insert("/public/E001/compose-depth".into(),
            Object{owner:0,version:0,bytes:old.clone()});
        w.state.task_fences.insert(ORGANISM_ID,hash_bytes(&old));
        let send=||Action::Send{actor:ORGANISM_ID,
            destination:NodeId::C,bytes:vec![0x10]};
        let first=w.tick(Some(send()));
        let id1=u64::from_le_bytes(first.payload.as_slice().try_into().unwrap());
        assert_eq!(first.code,Code::Ok);
        assert!(id1>u32::MAX as u64);
        for _ in 0..4 {w.tick(None);}
        let second=w.tick(Some(send()));
        let id2=u64::from_le_bytes(second.payload.as_slice().try_into().unwrap());
        assert_eq!(second.code,Code::Ok);
        assert!(id2>id1);
        let task=w.state.objects.get_mut("/public/E001/compose-depth").unwrap();
        task.bytes=b"task-v2".to_vec();task.version+=1;
        for _ in 0..12{
            if !w.state.fence_drops.is_empty(){break;}
            w.tick(None);
        }
        assert_eq!(w.state.fence_drops.len(),1);
        assert_eq!(w.state.fence_drops[0].message_id,id1);
        assert!(w.state.guarded_sends.contains_key(&id2));
        // Exact id1 is known to be dropped, but other guarded B request
        // remains in flight; cannot restart and later double-execute B.
        let pending=w.tick(Some(Action::FenceStatusFor{
            actor:ORGANISM_ID,request_id:id1}));
        assert_eq!(pending.code,Code::Empty);
        assert_eq!(pending.gas_charged,1);
        assert_eq!(w.tick(Some(Action::RestartRootFor{
            actor:ORGANISM_ID,request_id:id1})).code,Code::Denied);
        // Invented, truncated, and merely adjacent IDs are not evidence.
        for wrong in [id1 as u32 as u64,id1-1]{
            assert_eq!(w.tick(Some(Action::FenceStatusFor{
                actor:ORGANISM_ID,request_id:wrong})).code,Code::Empty);
        }
        for _ in 0..12{
            if w.state.fence_drops.len()==2{break;}
            w.tick(None);
        }
        assert_eq!(w.state.fence_drops[1].message_id,id2);
        assert!(w.state.guarded_sends.is_empty());
        assert_eq!(w.tick(Some(Action::FenceStatusFor{
            actor:ORGANISM_ID,request_id:id1})).code,Code::Ok);
        assert_eq!(w.tick(Some(Action::FenceStatusFor{
            actor:ORGANISM_ID,request_id:id2})).code,Code::Ok);
        assert_eq!(w.tick(Some(Action::FenceStatusFor{
            actor:ORGANISM_ID,request_id:id1 as u32 as u64})).code,Code::Empty);
        assert!(w.state.service_events.is_empty());
        assert_eq!(w.state_hash(),
            World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
    }

    #[test]
    fn s43a_service_commit_is_not_reply_delivery_or_retry_permission(){
        use ocee_protocol_sim::{Decoded,FrameKind,Operation};
        let mut w=World::with_protocol(Config{
            message_delay:8,..Config::default()
        },Family::P2,42);
        w.state.next_sequence=(u32::MAX as u64)+10;
        let unissued=(u32::MAX as u64)+9;
        let unknown=w.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:unissued}));
        assert_eq!(unknown.code,Code::Ok);
        assert_eq!(unknown.gas_charged,2);
        let status:RequestOutcome=serde_json::from_slice(&unknown.payload).unwrap();
        assert_eq!(status.state,RequestState::Unknown);
        let mut body=3u16.to_le_bytes().to_vec();
        for n in [1u32,2,3] {body.extend_from_slice(&n.to_le_bytes());}
        let protocol=&w.state.protocol_service.as_ref().unwrap().protocol;
        let wire=protocol.encode(&Decoded{
            kind:FrameKind::Request,operation:Operation::RemoteEval,
            request_id:7,body
        }).unwrap();
        let sent=w.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:wire.clone()}));
        assert_eq!(sent.code,Code::Ok);
        let id=u64::from_le_bytes(sent.payload.as_slice().try_into().unwrap());
        assert!(id>u32::MAX as u64);
        let pending=w.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:id}));
        let p:RequestOutcome=serde_json::from_slice(&pending.payload).unwrap();
        assert_eq!(p.state,RequestState::InFlight);
        assert_eq!(p.response_message_id,None);

        for _ in 0..30{
            if !w.state.service_events.is_empty(){break;}
            w.tick(None);
        }
        assert_eq!(w.state.service_events.len(),1);
        assert_eq!(w.state.service_events[0].request_message_id,id);
        assert_eq!(w.state.service_events[0].b_gas_charged,20);
        let consumed=w.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:id}));
        let state:RequestOutcome=serde_json::from_slice(&consumed.payload).unwrap();
        assert_eq!(state.state,RequestState::CommittedB);
        assert_eq!(state.b_gas_charged,Some(20));
        assert_eq!(state.reply_location,Some(ReplyLocation::InTransit));
        let response_id=state.response_message_id.unwrap();
        let reply_in_wire=w.state.pending_deliveries.iter()
            .find(|m|m.id==response_id).unwrap().clone();
        // Even knowing the in-flight response bytes is NOT evidence of
        // receipt. A confirmed reply needs a real audited RECEIVE.
        let early=w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:id,
            reply:serde_json::to_vec(&reply_in_wire).unwrap()}));
        assert_eq!(early.code,Code::Conflict);
        assert!(early.gas_charged>=2);

        for _ in 0..30{
            if w.state.mailboxes.get(&NodeId::A)
                .is_some_and(|m|m.iter().any(|r|r.id==response_id)){break;}
            w.tick(None);
        }
        assert!(w.state.mailboxes.get(&NodeId::A)
            .is_some_and(|m|m.iter().any(|r|r.id==response_id)));
        let received=w.tick(Some(Action::Receive{
            actor:ORGANISM_ID,max_count:1}));
        assert_eq!(received.code,Code::Ok);
        let replies:Vec<Message>=serde_json::from_slice(&received.payload).unwrap();
        assert_eq!(replies.len(),1);
        assert_eq!(replies[0].id,response_id);
        let raw=serde_json::to_vec(&replies[0]).unwrap();
        let validated=w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:id,reply:raw.clone()}));
        assert_eq!(validated.code,Code::Ok);
        let proof:ConfirmedReply=serde_json::from_slice(&validated.payload).unwrap();
        assert_eq!(proof.request_id,id);
        assert_eq!(proof.response_message_id,response_id);
        assert_eq!(proof.b_gas_charged,20);
        let mut tampered=replies[0].clone();
        tampered.bytes.push(0xaa);
        // Stronger than a never-observed forged reply: the counterfeit
        // genuinely passes through RECEIVE, yet must not be attributed
        // to the service's event with the same response message ID.
        w.state.mailboxes.entry(NodeId::A).or_default().push(tampered.clone());
        let forged_receive=w.tick(Some(Action::Receive{
            actor:ORGANISM_ID,max_count:1}));
        assert_eq!(forged_receive.code,Code::Ok);
        let observed:Vec<Message>=serde_json::from_slice(
            &forged_receive.payload).unwrap();
        assert_eq!(observed,vec![tampered.clone()]);
        assert_eq!(w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:id,
            reply:serde_json::to_vec(&tampered).unwrap()})).code,Code::Conflict);
        // A legitimate already-received reply remains valid despite
        // an adversarial duplicate being present in the audit log.
        assert_eq!(w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:id,
            reply:serde_json::to_vec(&replies[0]).unwrap()})).code,Code::Ok);
        assert_eq!(w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:id+999,reply:raw.clone()})).code,Code::Conflict);

        // The same protocol-level u32 job ID is submitted AGAIN with a new
        // kernel-level u64 message ID. The service deduplicates B work;
        // the first reply must NOT confirm the second transport request.
        let duplicate=w.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:wire}));
        assert_eq!(duplicate.code,Code::Ok);
        let second_id=u64::from_le_bytes(
            duplicate.payload.as_slice().try_into().unwrap());
        assert_ne!(second_id,id);
        for _ in 0..30{
            if w.state.service_events.len()==2{break;}
            w.tick(None);
        }
        assert_eq!(w.state.service_events.len(),2);
        let repeated=w.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:second_id}));
        let repeated:RequestOutcome=serde_json::from_slice(&repeated.payload).unwrap();
        assert_eq!(repeated.state,RequestState::HandledNoB);
        assert_eq!(repeated.b_gas_charged,Some(0));
        assert_ne!(repeated.response_message_id,state.response_message_id);
        assert_eq!(w.tick(Some(Action::ConfirmResponseFor{
            actor:ORGANISM_ID,request_id:second_id,reply:raw}))
            .code,Code::Conflict);
        let after=w.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:id}));
        let after:RequestOutcome=serde_json::from_slice(&after.payload).unwrap();
        assert_eq!(after.state,RequestState::CommittedB);
        assert_eq!(after.reply_location,Some(ReplyLocation::NotQueued));
        assert_eq!(w.state.service_events.iter()
            .map(|e|e.b_gas_charged).sum::<u64>(),20);
        assert_eq!(w.state_hash(),
            World::from_snapshot(&w.snapshot_json()).unwrap().state_hash());
    }

    #[test]
    fn s43a_drop_and_handled_without_b_are_not_unknown_or_success(){
        let mut dropped=World::with_protocol(Config{
            message_delay:2,..Config::default()
        },Family::P2,42);
        let task=b"task-v1".to_vec();
        dropped.state.objects.insert("/public/E001/compose-depth".into(),
            Object{owner:0,version:0,bytes:task.clone()});
        dropped.state.task_fences.insert(ORGANISM_ID,hash_bytes(&task));
        let sent=dropped.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:vec![0x10]}));
        let id=u64::from_le_bytes(sent.payload.as_slice().try_into().unwrap());
        let t=dropped.state.objects.get_mut("/public/E001/compose-depth").unwrap();
        t.bytes=b"task-v2".to_vec();t.version+=1;
        for _ in 0..12{
            if !dropped.state.fence_drops.is_empty(){break;}
            dropped.tick(None);
        }
        assert_eq!(dropped.state.fence_drops.len(),1);
        let state=dropped.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:id}));
        let o:RequestOutcome=serde_json::from_slice(&state.payload).unwrap();
        assert_eq!(o.state,RequestState::Dropped);
        assert_eq!(o.b_gas_charged,None);
        assert!(dropped.state.service_events.is_empty());

        let mut no_b=World::with_protocol(Config{
            message_delay:2,..Config::default()
        },Family::P2,42);
        let malformed=no_b.tick(Some(Action::Send{
            actor:ORGANISM_ID,destination:NodeId::C,bytes:vec![0x10]}));
        let bad_id=u64::from_le_bytes(malformed.payload.as_slice().try_into().unwrap());
        for _ in 0..12{
            if !no_b.state.service_events.is_empty(){break;}
            no_b.tick(None);
        }
        assert_eq!(no_b.state.service_events.len(),1);
        assert_eq!(no_b.state.service_events[0].b_gas_charged,0);
        assert!(no_b.state.service_events[0].diagnostic.is_some());
        let q=no_b.tick(Some(Action::RequestOutcomeFor{
            actor:ORGANISM_ID,request_id:bad_id}));
        let o:RequestOutcome=serde_json::from_slice(&q.payload).unwrap();
        assert_eq!(o.state,RequestState::HandledNoB);
        assert_eq!(o.b_gas_charged,Some(0));
        assert_eq!(no_b.state_hash(),
            World::from_snapshot(&no_b.snapshot_json()).unwrap().state_hash());
    }
    #[test]
    fn exhausting_gas_does_not_destroy_persistent_data() {
        let mut w=World::new(Config{a_gas_per_epoch:4,..Config::default()});
        let first=w.tick(Some(Action::Write{actor:ORGANISM_ID,
            key:"/self/v".into(),expected_version:None,bytes:vec![1]}));
        assert_eq!(first.code,Code::Ok); // cost=3
        let refused=w.tick(Some(Action::Write{actor:ORGANISM_ID,
            key:"/self/v".into(),expected_version:Some(0),bytes:vec![2]}));
        assert_eq!(refused.code,Code::Gas);
        assert_eq!(w.state.objects["/self/v"].bytes,vec![1]);
        assert_eq!(w.state.organisms[&ORGANISM_ID].storage_used,1);
    }
