
    // B38d.1: bounded real buyer demand, not repeated diagnostic EXEC.
    // Reuse B32's independently verified output path, and B38c.3's
    // real two-sample search. Only search permission differs by arm.
    fn b38_paid_search_reuse_root(search:bool)->Program{
        let mut p=earned_revision_reuse_root("",false);
        let graph=b38_economic_search_root();
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let gate=f.blocks.iter_mut().find(|b|b.id=="revision_gate").unwrap();
        gate.instructions=vec![i(10,Op::ConstBool(search))];
        gate.terminator=Terminator::Branch{condition:10,if_true:"b38_paid_search_start".into(),true_args:vec![],
            if_false:"b38_search_use".into(),false_args:vec![]};
        // B32's first-job path remains. The old prescribed-rewrite and
        // second-job paths are unreachable but retained with their types.
        let header=f.blocks.iter_mut().find(|b|b.id=="reuse_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=23;}
        else{panic!("paid reuse bound");}
        for mut block in graph.functions[0].blocks.iter().filter(|b|
            b.id.starts_with("b38_search_")||b.id.starts_with("b38_alias_")||b.id.starts_with("b38_economic_")).cloned(){
            if matches!(block.id.as_str(),"b38_search_use_ok"|"b38_search_return"){continue;}
            if block.id=="b38_search_use_exec"{
                block.instructions.retain(|x|x.id!=14);
                block.terminator=Terminator::Jump{target:"reuse_header".into(),args:vec![60]};
            }
            f.blocks.push(block);
        }
        f.blocks.push(Block{id:"b38_paid_search_start".into(),params:vec![],instructions:vec![i(10,literal(B38_SEARCH_REG.as_bytes()))],
            terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_search_registry".into(),next_args:vec![]}});
        // The shared B38 search graph uses the existing no-argument failed
        // block. Production uses the same selected hash across real offers.
        let selected=f.blocks.iter().find(|b|b.id=="b38_search_use_exec").unwrap();
        assert_eq!(selected.params,vec![b(2)]);
        p.validate().expect("B38 searched paid production");p
    }

    #[test]
    fn s29_b38_paid_structural_amortization_native(){
        let tasks=(0..24usize).map(|j|{
            let input=if j==0{vec![44,7,2]}else{
                (0..128usize).map(|k|((k*31+j*17+k/10)%256) as u8).collect()
            };
            (TransformTask{task_id:((b'a'+j as u8) as char).to_string(),examples:vec![],held_out_input:input},
                if j==0{3000u64}else{220})
        }).collect::<Vec<_>>();
        let endowment=8060u64;
        assert_eq!(tasks.iter().map(|t|t.1).sum::<u64>(),endowment);
        let mut outcomes=vec![];
        for search in [false,true]{
        let root=b38_paid_search_reuse_root(search);let rh=root.content_hash().unwrap();
        for layout in [8u32,9,10]{
            let old=b38_alias_search_old(layout);let oh=old.content_hash().unwrap();let old_key=format!("/self/versions/{oh}");
            let cfg=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
            // Same finite 24-offer fixture and genesis accounting opt-in
            // as B32b. This is a development experiment, not new world API.
            let mut w=World::with_bounded_transform_sequence(cfg,tasks.clone(),endowment,Some(24)).unwrap();
            w.state.transform_escrow.as_mut().unwrap().earned_a=Some(0);
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(B38_SEARCH_REG.into(),oh.as_bytes().to_vec()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
            w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
            while w.state.step<30{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=256u64;let mut earned=0u64;let mut fees=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut stop=None;let mut paid=0usize;let mut production_execs=0usize;let mut production_exec_fees=0u64;
            let mut first_ref=None;let mut second_ref=None;let mut best_fee=0u64;let mut best=None::<String>;
            let mut candidates=vec![];let mut trials=vec![];let mut second_indices=vec![];let mut adopted=false;
            let mut registry_reads=0usize;let mut production_ready=false;let mut pre_production=None;
            let mut at32=0u64;let mut prefixes=vec![];let mut earned_prefixes=vec![];
            while w.state.step<160{
                let k=w.state.step;if k==32{expired=quota;quota=0;at32=earned;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.transform_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(256+credit,fees+expired+quota+earned);
                if k>=32{assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);assert_eq!(quota,0);}
                if r.code!=Code::Ok{stop=Some(r.code);break;}
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key==B38_SEARCH_REG=>{
                        assert_eq!(paid,1);assert!(k>=32);registry_reads+=1;
                        if search&&registry_reads==1{assert_eq!(r.payload,oh.as_bytes());}
                        else{
                            assert_eq!(registry_reads,if search{2}else{1});
                            assert_eq!(r.payload,if adopted{best.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
                            production_ready=true;pre_production=Some(fees);
                        }
                    },
                    Some(Action::Read{key,..}) if key==&old_key=>{
                        assert!(search&&!production_ready&&k>=32);assert_eq!(r.payload,old.canonical_bytes());
                    },
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                        assert!(search&&!production_ready&&first_ref.is_some()&&k>=32);
                        assert_eq!(candidates.len(),trials.len());assert!(candidates.len()<2);
                        let mut expected=old.clone();let reg=[2,7][candidates.len()];
                        expected.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::Slice(reg,3,4);
                        assert_eq!(bytes,&expected.canonical_bytes());assert_eq!(*expected_version,None);
                        let hash=expected.content_hash().unwrap();assert_eq!(key,&format!("/self/versions/{hash}"));candidates.push(hash);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        assert_eq!(paid>=1,true);assert!(k>=32);
                        let output=serde_json::from_slice::<Value>(&r.payload).unwrap();
                        if production_ready{
                            assert!(paid<24);assert_eq!(production_execs,paid-1);
                            assert_eq!(program_hash,if adopted{best.as_ref().unwrap()}else{&oh});
                            assert_eq!(input,&tasks[paid].0.held_out_input);
                            assert_eq!(output,Value::Bytes(Sha256::digest(input).to_vec()));
                            production_execs+=1;production_exec_fees+=r.gas_charged;
                        }else{
                            assert!(search);assert_eq!(paid,1);
                            if first_ref.is_none(){
                                assert_eq!(program_hash,&oh);assert_eq!(input.as_slice(),&[0x35;128]);
                                assert_eq!(output,Value::Bytes(Sha256::digest(input).to_vec()));
                                first_ref=Some(output);best_fee=r.gas_charged;
                            }else if input.as_slice()==&[0x73;128]{
                                if program_hash==&oh{
                                    assert!(second_ref.is_none());assert_eq!(output,Value::Bytes(Sha256::digest(input).to_vec()));
                                    second_ref=Some(output);
                                }else{
                                    let idx=trials.len()-1;assert_eq!(program_hash,&candidates[idx]);
                                    let valid=Some(&output)==second_ref.as_ref();
                                    assert_eq!(valid,(layout==8&&idx==1)||(layout==9&&idx==0));
                                    assert!(trials[idx]<best_fee);second_indices.push(idx);
                                    if valid{best_fee=trials[idx];best=Some(program_hash.clone());}
                                }
                            }else{
                                assert_eq!(input.as_slice(),&[0x35;128]);assert_eq!(program_hash,&candidates[trials.len()]);
                                assert_eq!(Some(&output),first_ref.as_ref());trials.push(r.gas_charged);
                            }
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B38_SEARCH_REG=>{
                        assert!(search&&!adopted&&!production_ready&&k>=32);assert_eq!(trials.len(),2);
                        assert_eq!(*expected_version,Some(0));assert_eq!(bytes,best.as_ref().unwrap().as_bytes());adopted=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with(OUTCOME)=>{
                        let (task,price)=&tasks[paid];let mut expected=vec![task.held_out_input.len() as u8];
                        expected.extend(Sha256::digest(&task.held_out_input));expected.extend([0x55;247]);
                        assert_eq!(key,&format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]));assert_eq!(bytes,&expected);
                        assert_eq!(*expected_version,None);assert_eq!(r.a_credited,*price);
                        if paid==0{assert_eq!(k,31);}else{assert!(production_ready&&k>=32);assert_eq!(production_execs,paid);}
                        paid+=1;prefixes.push(fees);earned_prefixes.push(earned);
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected B38 paid search action")
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects[B38_SEARCH_REG].bytes,if adopted{best.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("B38_PAID_REUSE search={search} layout={layout} root={rh} old={oh} candidates={candidates:?} trials={trials:?} second_indices={second_indices:?} adopted={adopted} registry_reads={registry_reads} paid={paid} production_execs={production_execs} production_exec_A={production_exec_fees} install_A={install} at32_A={at32} pre_production_A={pre_production:?} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} stop={stop:?} prefix_fees_A={} prefix_earned_A={} replay=true",csv(&prefixes),csv(&earned_prefixes));
            outcomes.push((search,layout,stop,paid,production_execs,adopted,registry_reads,at32,second_indices));
        }
        }
        // Preserve failed and truncated paths in logs, but do not count
        // a mere harness pass as evidence of complete production.
        for (search,layout,stop,paid,execs,adopted,reads,at32,indices) in outcomes{
            assert_eq!((stop,paid,execs,adopted,reads,at32),(None,24,23,search&&layout!=10,if search{2}else{1},3000));
            assert_eq!(indices,if !search{vec![]}else if layout==9{vec![0]}else{vec![0,1]});
        }
    }
