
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

    // B38d.2: remove representation and redundant local verification
    // costs before attempting to finance an optimization search.
    // Buyer still independently validates every actual paid artifact.
    fn b38_lean_paid_root(mode:u8)->Program{
        assert!((1..=3).contains(&mode));
        let mut p=b38_paid_search_reuse_root(mode==2);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let read=f.blocks.iter_mut().find(|b|b.id=="reuse_read_second").unwrap();
        if let Terminator::Yield{call,..}=&mut read.terminator{*call=WorldCall::ReadBinary;}
        else{panic!("production read");}
        let input=f.blocks.iter_mut().find(|b|b.id=="reuse_second_input").unwrap();
        let params=input.params.clone();
        assert_eq!(params.iter().map(|p|p.id).collect::<Vec<_>>(),vec![99,80,2]);
        let mut decode=input.clone();decode.id="b38_lean_offer_decode".into();
        // ReadBinary yields status byte then actual task JSON. Strip the
        // prefix rather than decode the metered ActionResult JSON wrapper.
        decode.instructions.splice(0..2,[
            i(10,Op::Len(2)),i(30,Op::ConstU32(1)),i(31,Op::Sub(10,30)),
            i(11,Op::Slice(2,30,31))]);
        input.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        input.terminator=Terminator::Branch{condition:12,if_true:"b38_lean_offer_decode".into(),true_args:vec![99,80,2],
            if_false:"failed".into(),false_args:vec![]};
        let verify=f.blocks.iter_mut().find(|b|b.id=="reuse_verify_digest").unwrap();
        assert!(matches!(verify.instructions.iter().find(|i|i.id==14).unwrap().op,Op::Sha256(82)));
        verify.instructions.retain(|i|i.id!=14);
        verify.instructions.iter_mut().find(|i|i.id==13).unwrap().op=Op::ConstBool(true);
        if mode==3{
            // A deliberately strong baseline: use the available SHA256
            // primitive directly rather than paying an isolated tool call.
            decode.instructions.push(i(83,Op::Sha256(82)));
            decode.terminator=Terminator::Jump{target:"reuse_second_emit".into(),args:vec![99,81,82,83]};
            let gate=f.blocks.iter_mut().find(|b|b.id=="revision_gate").unwrap();
            gate.instructions=vec![i(60,literal(b""))];
            gate.terminator=Terminator::Jump{target:"reuse_header".into(),args:vec![60]};
        }
        f.blocks.push(decode);
        p.validate().expect("B38 lean paid production");p
    }

    // B38d.3: the existing trusted contract serializes a one-letter
    // ASCII task_id. Inspect the actual prefix and closing quote, then
    // extract that field without reparsing the large input array twice.
    // A different field order uses the original generic parser instead.
    fn b38_prefix_direct_root(force_fallback:bool)->Program{
        let mut p=b38_lean_paid_root(3);
        let f=&mut p.functions[0];
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};
        let ctx=||vec![b(99),b(11)];
        let decode=f.blocks.iter_mut().find(|b|b.id=="b38_lean_offer_decode").unwrap();
        let mut tail=decode.instructions.split_off(4);
        assert_eq!(tail[0].id,12);
        assert_eq!(tail[1].id,13);
        assert!(matches!(tail[1].op,Op::JsonFieldString(11,12)));
        tail.drain(0..2);
        let output=decode.terminator.clone();
        // Every valid offer is longer than the 14-byte header under the
        // existing contract. No claim about arbitrary malformed JSON.
        let expected=if force_fallback{b"{\"task_ID\":\""}else{b"{\"task_id\":\""};
        assert_eq!(expected.len(),12);
        decode.instructions.extend([
            i(40,Op::ConstU32(0)),i(41,Op::ConstU32(12)),i(42,Op::Slice(11,40,41)),
            i(43,literal(expected)),i(44,Op::EqBytes(42,43))]);
        decode.terminator=Terminator::Branch{condition:44,if_true:"b38_prefix_close".into(),true_args:vec![99,11],
            if_false:"b38_prefix_generic".into(),false_args:vec![99,11]};
        f.blocks.extend([
            Block{id:"b38_prefix_close".into(),params:ctx(),instructions:vec![
                i(40,Op::ConstU32(13)),i(41,Op::ByteAt(11,40)),i(42,Op::ConstU32(34)),i(43,Op::EqU32(41,42))],
                terminator:Terminator::Branch{condition:43,if_true:"b38_prefix_id".into(),true_args:vec![99,11],
                    if_false:"b38_prefix_generic".into(),false_args:vec![99,11]}},
            Block{id:"b38_prefix_id".into(),params:ctx(),instructions:vec![
                i(40,Op::ConstU32(12)),i(41,Op::ConstU32(1)),i(13,Op::Slice(11,40,41))],
                terminator:Terminator::Jump{target:"b38_prefix_produce".into(),args:vec![99,11,13]}},
            Block{id:"b38_prefix_generic".into(),params:ctx(),instructions:vec![
                i(12,literal(b"task_id")),i(13,Op::JsonFieldString(11,12))],
                terminator:Terminator::Jump{target:"b38_prefix_produce".into(),args:vec![99,11,13]}},
            Block{id:"b38_prefix_produce".into(),params:vec![b(99),b(11),b(13)],instructions:tail,terminator:output}
        ]);
        p.validate().expect("B38 guarded offer prefix");p
    }

    #[test]
    fn s29_b38_paid_structural_amortization_native(){b38_paid_reuse_matrix(0);}

    #[test]
    fn s29_b38_lean_paid_production_native(){b38_paid_reuse_matrix(1);}

    #[test]
    fn s29_b38_guarded_prefix_production_native(){b38_paid_reuse_matrix(2);}

    fn b38_paid_reuse_matrix(variant:u8){
        assert!(variant<=2);
        let lean=variant!=0;
        let prefix=variant==2;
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
        for &mode in if prefix{&[4u8,5][..]}else if lean{&[1u8,2,3][..]}else{&[0u8,2][..]}{
        let search=mode==2;
        let direct=mode>=3;
        let root=if prefix{b38_prefix_direct_root(mode==5)}
            else if lean{b38_lean_paid_root(mode)}else{b38_paid_search_reuse_root(search)};
        let rh=root.content_hash().unwrap();
        for layout in if prefix{&[8u32][..]}else if lean{&[8u32,10][..]}else{&[8u32,9,10][..]}{
            let layout=*layout;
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
                    Some(Action::Read{key,..})=>{
                        assert_eq!(key,OFFER);
                        if prefix&&paid>0{
                            assert!(r.payload.starts_with(b"{\"task_id\":\""));
                            assert_eq!(r.payload[12],tasks[paid].0.task_id.as_bytes()[0]);
                            assert_eq!(r.payload[13],b'"');
                        }
                    },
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
                        if paid==0{
                            assert_eq!(k,31);
                            if direct{production_ready=true;pre_production=Some(fees);}
                        }else{
                            assert!(production_ready&&k>=32);
                            assert_eq!(production_execs,if direct{0}else{paid});
                        }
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
            if prefix{
                println!("B38_PREFIX_PAID mode={mode} layout={layout} root={rh} paid={paid} install_A={install} at32_A={at32} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} stop={stop:?} prefix_fees_A={} prefix_earned_A={} replay=true",csv(&prefixes),csv(&earned_prefixes));
            }else if lean{println!("B38_LEAN_PAID mode={mode} layout={layout} root={rh} old={oh} candidates={candidates:?} trials={trials:?} second_indices={second_indices:?} adopted={adopted} registry_reads={registry_reads} paid={paid} production_execs={production_execs} production_exec_A={production_exec_fees} install_A={install} at32_A={at32} pre_production_A={pre_production:?} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} stop={stop:?} prefix_fees_A={} prefix_earned_A={} replay=true",csv(&prefixes),csv(&earned_prefixes));}
            else{println!("B38_PAID_REUSE search={search} layout={layout} root={rh} old={oh} candidates={candidates:?} trials={trials:?} second_indices={second_indices:?} adopted={adopted} registry_reads={registry_reads} paid={paid} production_execs={production_execs} production_exec_A={production_exec_fees} install_A={install} at32_A={at32} pre_production_A={pre_production:?} fees_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} stop={stop:?} prefix_fees_A={} prefix_earned_A={} replay=true",csv(&prefixes),csv(&earned_prefixes));}
            outcomes.push((mode,layout,stop,paid,production_execs,adopted,registry_reads,at32,second_indices));
        }
        }
        // The original d.1 all-complete prediction was falsified.
        // Retain its original root and reproduce the archived negative
        // result as a regression, not as successful amortization.
        assert_eq!(outcomes.len(),if prefix{2}else{6});
        for (mode,layout,stop,paid,execs,adopted,reads,at32,indices) in outcomes{
            let search=mode==2;let direct=mode>=3;
            assert_eq!((adopted,reads,at32),(search&&layout!=10,if direct{0}else if search{2}else{1},3000));
            assert_eq!(indices,if !search{vec![]}else if layout==9{vec![0]}else{vec![0,1]});
            if prefix{
                assert_eq!((stop,paid,execs),(None,24,0),"guarded direct production and fallback must complete");
            }else if lean{
                assert!(paid>1&&paid<=24);
                assert!(matches!(stop,None|Some(Code::Gas)));
                if stop.is_none(){assert_eq!(paid,24);}
                assert_eq!(if direct{0}else{paid-1},if direct{execs}else{execs.min(paid-1)});
                if !direct{assert!(execs<=paid);}
            }else{
                let expected_paid=match (search,layout){(false,10)=>15,(false,_)=>14,(true,9)=>8,(true,_)=>7};
                assert_eq!((stop,paid,execs),(Some(Code::Gas),expected_paid,expected_paid),
                    "archived d.1 insolvency regression, original prediction failed");
            }
        }
    }
