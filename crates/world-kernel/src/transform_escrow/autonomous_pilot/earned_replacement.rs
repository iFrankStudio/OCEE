
    fn preinstalled_value_root(activate:bool,efficient:bool,start:u32)->Program{
        let mut p=earned_upgrade_root(true);
        let f=&mut p.functions[0];
        let dispatch=f.blocks.iter_mut().find(|b|b.id=="upgrade_dispatch").unwrap();
        dispatch.instructions[0].op=Op::ConstU32(start);
        let b=f.blocks.iter_mut().find(|b|b.id=="upgrade_install").unwrap();
        b.instructions.clear();
        b.terminator=Terminator::Jump{target:if activate{"upgrade_activate".into()}
            else{"summary_dispatch".into()},args:vec![90]};
        // The unreachable literal-install feedback path must not remain.
        f.blocks.retain(|b|b.id!="upgrade_installed"&&
            (activate||!matches!(b.id.as_str(),"upgrade_activate"|"upgrade_failed")));
        if activate&&efficient{
            let hash=efficient_value_tail(start).content_hash().unwrap();
            let b=f.blocks.iter_mut().find(|b|b.id=="upgrade_activate").unwrap();
            b.instructions[1].op=literal(hash.as_bytes());
        }
        p.validate().unwrap();p
    }

    #[test]
    fn s29_early_candidate_value_native(){
        // Fixed earlier decision point, same finite opportunities and grants.
        run_earned_code_replacement([18,19]);
    }

    #[test]
    fn s29_efficient_candidate_value_native(){
        run_earned_code_replacement([16,17]);
    }

    #[test]
    fn s29_preinstalled_investment_value_native(){
        run_earned_code_replacement([1,14,15]);
    }

    #[test]
    fn s29_reserve_earned_replacement_native(){
        // No investment, ungated, paid observation-only sham, enforced reserve.
        run_earned_code_replacement([1,11,12,13]);
    }

    #[test]
    fn s29_earned_code_replacement_native(){
        run_earned_code_replacement(0..4);
    }

    #[test]
    fn s29_compact_earned_code_replacement_native(){
        run_earned_code_replacement(0..6);
    }

    #[test]
    fn s29_range_earned_code_replacement_native(){
        run_earned_code_replacement(0..8);
    }

    #[test]
    fn s29_binary_range_replacement_native(){
        // Same matched JSON-range controls and binary range arms only.
        run_earned_code_replacement(6..10);
    }

    #[test]
    fn s29_fused_range_replacement_native(){
        run_earned_code_replacement(8..12);
    }

    fn run_earned_code_replacement(modes:impl IntoIterator<Item=u32>){
        run_earned_code_replacement_first(modes,&[650,1000]);
    }

    fn run_earned_code_replacement_first(modes:impl IntoIterator<Item=u32>,firsts:&[u64]){
        run_earned_code_replacement_cells(modes,firsts,false);
    }

    fn run_earned_code_replacement_cells(modes:impl IntoIterator<Item=u32>,firsts:&[u64],phase_probe:bool){
        for mode in modes{
            let switch_slot=if phase_probe{12usize}else if (18..24).contains(&mode){3usize}else{6usize};
            let p=if mode==0{repeated_summary_choice_root(0)}else if mode==1{repeated_summary_choice_root(3)}else if mode<4{earned_upgrade_root(mode==3)}else if mode<12{compact_earned_upgrade_root(mode==5||mode==7||mode==9||mode==11,mode>=6,mode>=8,mode>=10)}else if mode<14{reserve_earned_upgrade_root(mode==13)}else if mode<20{preinstalled_value_root(mode==15||mode==17||mode==19,mode>=16,switch_slot as u32)}else if mode<22{local_policy_root((mode==21||mode==23))}else if mode<24{shared_policy_root(mode==23)}else if mode==25{blind_binary_root()}else if mode>=51{assert!(mode<=55);service_phase_memory_root(mode.min(53))}else if mode>=49{sustained_service_root(mode==50)}else if mode>=33{information_schedule_root(mode-33)}else if mode>=30{rolling_information_root(mode)}else if mode>=27{sampled_information_root(mode)}else{assert!(mode==24||mode==26);efficient_value_tail(0)};
            let candidate=if mode>=16{efficient_value_tail(if phase_probe{6}else{switch_slot as u32})}else{six_slot_continuation()};let candidate_hash=candidate.content_hash().unwrap();
            let candidate_key=format!("/self/versions/{candidate_hash}");
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();
            for &first in firsts{
            for &tape in if phase_probe{&["LOSS_RICH","GAIN_RICH","MIXED_LOSS_FIRST","MIXED_GAIN_FIRST","ALTERNATING_LOSS_FIRST","ALTERNATING_GAIN_FIRST","SHIFT_MIXED","SHIFT_ALTERNATING"][..]}else if mode>=25{&["LOSS_RICH","GAIN_RICH","MIXED_LOSS_FIRST","MIXED_GAIN_FIRST",
                "ALTERNATING_LOSS_FIRST","ALTERNATING_GAIN_FIRST"][..]}
                else{&["LOW_FIRST","HIGH_FIRST","INTERLEAVED","REVERSE"][..]}{
            for summary_fee in [2u64,32]{
                // Equal opportunity multiset, different ordering.
                let choices:[(bool,u64);4]=match tape{
                    "LOW_FIRST"=>[(false,1),(true,250),(false,250),(true,600)],
                    "HIGH_FIRST"=>[(true,600),(false,250),(true,250),(false,1)],
                    "INTERLEAVED"=>[(false,250),(true,600),(false,1),(true,250)],
                    "LOSS_RICH"=>[(false,1),(true,1),(false,1),(true,1)],
                    "GAIN_RICH"=>[(false,250),(false,250),(false,250),(false,250)],
                    "MIXED_LOSS_FIRST"|"SHIFT_MIXED"=>[(true,1),(true,1),(false,250),(false,250)],
                    "MIXED_GAIN_FIRST"=>[(false,250),(false,250),(true,1),(true,1)],
                    "ALTERNATING_LOSS_FIRST"|"SHIFT_ALTERNATING"=>[(true,1),(false,250),(true,1),(false,250)],
                    "ALTERNATING_GAIN_FIRST"=>[(false,250),(true,1),(false,250),(true,1)],
                    _=>[(true,250),(false,1),(true,600),(false,250)]
                };
                let templates=chain_tasks(first);
                let count=if mode>=49{24usize}else{12usize};
                let endowment=if mode>=49{8192u64}else{4096u64};
                let tasks=(0..count).map(|slot|{
                    let mut task=templates[slot%3].0.clone();
                    task.task_id=char::from(b'a'+slot as u8).to_string();
                    let price=if slot==0{first}else if slot%3==1{
                        let shift=if slot>=12{match tape{"SHIFT_MIXED"=>2,"SHIFT_ALTERNATING"=>1,_=>0}}else{0};
                        let (long,price)=choices[(slot/3+shift)%4];
                        if long{task.held_out_input=vec![255;96];}price
                    }else{250};
                    (task,price)
                }).collect::<Vec<_>>();
                let expected_total=first+(count-count/3-1) as u64*250+(count/12) as u64*choices.iter().map(|(_,p)|*p).sum::<u64>();
                assert_eq!(tasks.iter().map(|(_,p)|*p).sum::<u64>(),expected_total);assert!(expected_total<=endowment);
                let config=Config{seed:129,epoch_length:16,a_gas_per_epoch:12000,..Config::default()};
                let mut w=if mode>=49{World::with_sustained_summarized_transform_sequence(config,tasks.clone(),endowment,summary_fee)}else{World::with_long_summarized_transform_sequence(config,tasks.clone(),endowment,summary_fee)}.unwrap();
                for (key,bytes) in [(format!("/self/versions/{hash}"),raw.clone()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                }
                let preinstalled=(14..20).contains(&mode);
                let mut candidate_setup_fee=0u64;
                if preinstalled{
                    let r=w.tick(Some(Action::Write{actor:ORGANISM_ID,key:candidate_key.clone(),
                        bytes:candidate.canonical_bytes(),expected_version:None}));
                    assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                    candidate_setup_fee=r.gas_charged;
                    assert!(candidate_setup_fee>=2+(candidate.canonical_bytes().len() as u64).div_ceil(16));
                    assert_eq!(w.state.objects[&candidate_key].bytes,candidate.canonical_bytes());
                    assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(hash.as_str()));
                }
                let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                w.schedule_event(ScheduledEvent{due_step:16,priority:0,sequence_no:0,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:256}});
                w.schedule_event(ScheduledEvent{due_step:32,priority:0,sequence_no:1,
                    kind:EventKind::ResourceChange{node:NodeId::A,gas_per_epoch:0}});
                while w.state.step<30{w.tick(None);}
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,256);
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let (mut balance,mut earned,mut payer)=(256u64,0u64,endowment);
                let (mut fees,mut expired,mut credit,mut post_fees,mut post_credit)=(0u64,0u64,0u64,0u64,0u64);
                let (mut at32,mut at48,mut at64,mut gas)=(0u64,0u64,0u64,0u64);
                let mut reads=Vec::new();let mut settlements=Vec::new();let mut declines=Vec::new();
                let mut summaries=Vec::new();
                let mut installed_at=None;let mut switched_at=None;let mut invest_fees=0u64;
                let activate=mode==3||mode==5||mode==7||mode==9||(11..=13).contains(&mode)||mode==15||mode==17||mode==19;
                let mut gate_balance=None;let mut gate_path=None;let mut gate_fees=0u64;let mut gate_at=None;let mut switch_balance=None;
                let mut range_reads=0u64;let mut range_bytes=0usize;let mut max_feedback=0usize;
                let mut construction_fees=0u64;let mut source_reads=0u64;let mut active_reads=0u64;
                // Audit prediction only; the VM never receives this tape or oracle.
                let sampled_losses=[1usize,4].iter().filter(|&&j|tasks[j].1<200+2*tasks[j].0.held_out_input.len() as u64).count();
                let use_value=|slot:usize,switched:bool|if mode>=51{
                    slot<12||mode==52||((mode==53||mode==55)&&{
                        let old_loss=tasks[slot-12].1<200+2*tasks[slot-12].0.held_out_input.len() as u64;
                        if mode==55{!old_loss}else{old_loss}
                    })
                }else if mode>=49{mode==50}else if mode>=33{
                    slot%3==1&&((mode-33)&(1u32<<(slot/3)))!=0
                }else if mode>=30{
                    // For these frozen tapes, declined tasks and receipts
                    // below 200A identify the same low-return class.
                    // Audit-only expectation; VM obtains actual feedback.
                    slot==1||mode==32||(mode==30&&slot>=4&&tasks[slot-3].1<200)
                }else if mode>=27{
                    slot<6||mode==28||(mode==29&&sampled_losses==2)
                }else{mode>0&&mode!=25&&!(mode<16&&activate&&switched&&slot>=6)};
                let want_decline=|slot:usize,switched:bool|slot%3==1&&use_value(slot,switched)&&tasks[slot].1<200+2*tasks[slot].0.held_out_input.len() as u64;
                assert_eq!(w.state.objects.contains_key(&candidate_key),preinstalled);
                let mut phase_memory=None;let mut effective_phase_memory=None;
                let mut policy_write_at=None;let mut policy_read_at=None;let mut policy_fees=0u64;
                let mut tail_start=None;let mut tail_fees=0u64;let mut tail_credit=0u64;let mut tail_min=None;
                let mut milestones=Vec::new();
                for step in 30..if mode>=49{126}else{78}{
                    assert_eq!(w.state.step,step);
                    if step>=32&&step%16==0{
                        expired+=balance-earned;balance=earned;
                        if step==32{at32=balance;}else if step==48{at48=balance;}else if step==64{at64=balance;}
                    }
                    let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                    let r=if finished{w.tick(None)}else{w.tick_autonomous(ORGANISM_ID)};
                    let rr=if finished{replay.tick(None)}else{replay.tick_autonomous(ORGANISM_ID)};
                    assert_eq!(r,rr);
                    let fee=r.gas_charged+r.vm_gas_charged;
                    let quota=balance.checked_sub(earned).unwrap();
                    earned=earned.checked_sub(fee.saturating_sub(quota)).unwrap()+r.a_credited;
                    balance=balance.checked_sub(fee).unwrap()+r.a_credited;
                    payer=payer.checked_sub(r.a_credited).unwrap();fees+=fee;credit+=r.a_credited;
                    if step>=32{post_fees+=fee;post_credit+=r.a_credited;assert_eq!(w.state.nodes[&NodeId::A].gas_per_epoch,0);}
                    if r.code==Code::Gas{gas+=1;}
                    let escrow=w.state.transform_escrow.as_ref().unwrap();
                    let seq=escrow.sequence.as_ref().unwrap();
                    assert_eq!(balance,w.state.nodes[&NodeId::A].gas_available);
                    assert_eq!(payer,escrow.remaining_a);assert_eq!(escrow.earned_a,Some(earned));
                    assert_eq!(balance+payer,endowment+256-fees-expired);
                    let a=w.audit.last().unwrap();
                    let slot=settlements.len()+declines.len();
                    if (4..14).contains(&mode)&&slot==6&&installed_at.is_none(){construction_fees+=fee;}
                    if tail_start.is_some(){tail_fees+=fee;tail_credit+=r.a_credited;tail_min=Some(tail_min.unwrap_or(balance).min(balance));}
                    if (12..14).contains(&mode)&&slot==6&&gate_path.is_none(){
                        gate_fees+=fee;
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/sys/resource-status"){
                            assert!(gate_at.is_none());assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);
                            let payload:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                            assert_eq!(payload["a_available"].as_u64(),Some(balance));assert_eq!(r.a_credited,0);
                            gate_balance=Some(balance);gate_at=Some(step);
                        }
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"||key==OFFER){
                            let allowed=mode==12||gate_balance.unwrap()>=u64::from(UPGRADE_RESERVE_GATE);
                            let invest=matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active");
                            assert_eq!(allowed,invest);gate_path=Some(invest);
                        }
                    }
                    if (20..24).contains(&mode){
                        if matches!(&a.action,Some(Action::Write{key,..}) if key=="/self/production-policy"){
                            assert_eq!(slot,3);assert!(step>=32);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                            assert!(policy_write_at.is_none());assert_eq!(r.gas_charged,3);
                            let object=&w.state.objects["/self/production-policy"];
                            assert_eq!(object.owner,ORGANISM_ID);assert_eq!(object.version,0);
                            assert_eq!(object.bytes,vec![u8::from((mode==21||mode==23))]);policy_write_at=Some(step);policy_fees+=fee;
                        }
                        if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/production-policy"){
                            assert_eq!(slot,3);assert!(policy_write_at.is_some_and(|n|n<step));assert!(policy_read_at.is_none());
                            assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(r.payload,vec![u8::from((mode==21||mode==23))]);
                            assert_eq!(w.state.organisms[&ORGANISM_ID].pending_feedback.as_deref(),Some([0,u8::from((mode==21||mode==23))].as_slice()));
                            policy_read_at=Some(step);policy_fees+=fee;
                        }
                    }
                    if let Some(Action::Read{key,..})=&a.action{
                        if let Some(rest)=key.strip_prefix("/sys/self-range/"){
                            assert!(mode>=6&&slot==6&&step>=32);assert_eq!(r.a_credited,0);
                            let mut fields=rest.splitn(3,'/');let offset=fields.next().unwrap().parse::<usize>().unwrap();
                            let count=fields.next().unwrap().parse::<usize>().unwrap();assert_eq!(fields.next().unwrap(),format!("versions/{hash}"));
                            if r.code==Code::Ok{assert_eq!(r.payload,raw[offset..offset+count]);assert_eq!(r.gas_charged,2+(count as u64).div_ceil(64));
                                range_reads+=1;range_bytes+=count;let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();
                                if mode>=8{assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                                else{assert_eq!(serde_json::from_slice::<ActionResult>(feedback).unwrap(),r);}
                                max_feedback=max_feedback.max(feedback.len());}
                        }
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"||key==&format!("/self/versions/{hash}")){
                        assert!(mode>=4&&slot==6&&step>=32);assert_eq!(r.a_credited,0);
                        if r.code==Code::Ok{if matches!(&a.action,Some(Action::Read{key,..}) if key=="/self/active"){
                            active_reads+=1;assert_eq!(r.payload,hash.as_bytes());
                        }else{source_reads+=1;assert_eq!(r.payload,raw);max_feedback=max_feedback.max(serde_json::to_vec(&r).unwrap().len());}}
                    }
                    if matches!(&a.action,Some(Action::Write{key,..}) if key==&candidate_key||key=="/self/active"){
                        assert!(mode>=2&&slot==switch_slot&&step>=32);invest_fees+=fee;
                        if r.code==Code::Ok{
                            assert_eq!(r.a_credited,0);assert!(fee>0);
                            if matches!(&a.action,Some(Action::Write{key,..}) if key==&candidate_key){
                                assert!(installed_at.is_none());if mode>=4{assert_eq!(active_reads,1);if mode>=6{assert_eq!(source_reads,0);assert_eq!(range_reads,2);}else{assert_eq!(source_reads,1);}}let o=&w.state.objects[&candidate_key];
                                assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);assert_eq!(o.bytes,candidate.canonical_bytes());installed_at=Some(step);
                            }else{
                                assert!(activate);assert!(preinstalled||installed_at.is_some_and(|t|t<step));assert!(switched_at.is_none());
                                assert_eq!(w.state.objects["/self/active"].version,1);
                                assert_eq!(w.state.objects["/self/active"].bytes,candidate_hash.as_bytes());
                                assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(candidate_hash.as_str()));
                                assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());switched_at=Some(step);switch_balance=Some(balance);
                            }
                        }
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key.starts_with("/sys/transform-summary/"))&&r.code==Code::Ok{
                        assert!(slot<count&&slot%3==1&&use_value(slot,switched_at.is_some()));
                        assert!(!summaries.iter().any(|(_,i)|*i==slot));
                        assert_eq!(r.gas_charged,summary_fee);assert_eq!(r.a_credited,0);
                        let mut expected=vec![tasks[slot].0.task_id.as_bytes()[0],slot as u8,0,tasks[slot].0.held_out_input.len() as u8];
                        expected.extend_from_slice(&(tasks[slot].1 as u16).to_le_bytes());
                        assert_eq!(r.payload,expected);
                        if mode>=24||(mode>=16&&switched_at.is_some())||((mode==21||mode==23)&&slot>=3){let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                        summaries.push((step,slot));
                    }
                    if matches!(&a.action,Some(Action::Read{key,..}) if key==OFFER)&&r.code==Code::Ok{
                        assert!(slot<count);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&r.payload).unwrap(),tasks[slot].0);
                        if phase_probe&&mode>=51&&slot==12{
                            assert!(phase_memory.is_none());
                            let mut expected=vec![0u8;4];
                            for &(_,j,_) in &declines{
                                assert!(j<12&&j%3==1);
                                expected[j/3]=1;
                            }
                            let c=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().unwrap();
                            let awaiting=c.awaiting.as_ref().expect("phase boundary offer feedback");
                            assert_eq!(awaiting.next,"offer");
                            assert_eq!(awaiting.forwarded.first(),Some(&Value::Bytes(expected.clone())));
                            assert_eq!(awaiting.forwarded.get(1),Some(&Value::U32(12)));
                            phase_memory=Some(expected.clone());
                            let effective=match mode{
                                54=>vec![0u8;4],
                                55=>expected.iter().map(|&v|1-v).collect::<Vec<u8>>(),
                                _=>expected.clone()
                            };
                            // Trusted causal intervention only. No world action,
                            // credit, timing, program or other state is changed.
                            // Apply the same explicit intervention to the replay.
                            if mode>=54{
                                for organisms in [&mut w.state.organisms,&mut replay.state.organisms]{
                                    let c=organisms.get_mut(&ORGANISM_ID).unwrap().vm_continuation.as_mut().unwrap();
                                    let awaiting=c.awaiting.as_mut().unwrap();
                                    assert_eq!(awaiting.forwarded[0],Value::Bytes(expected.clone()));
                                    awaiting.forwarded[0]=Value::Bytes(effective.clone());
                                }
                            }
                            effective_phase_memory=Some(effective);
                        }
                        if mode>=24||(mode>=16&&switched_at.is_some())||((mode==21||mode==23)&&slot>=3){let feedback=w.state.organisms[&ORGANISM_ID].pending_feedback.as_ref().unwrap();assert_eq!(feedback[0],0);assert_eq!(&feedback[1..],r.payload.as_slice());}
                        reads.push((step,slot));
                        if slot%3==1&&use_value(slot,switched_at.is_some()){assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!want_decline(slot,switched_at.is_some()));}
                    }
                    if r.a_credited>0{
                        assert!(slot<count);let (task,price)=&tasks[slot];
                        let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                        assert_eq!(r.a_credited,*price);assert_eq!(r.code,Code::Ok);
                        assert!(reads.iter().any(|(s,i)|*s<step&&*i==slot));
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(seq.settled.last().unwrap(),&TransformSettlement{outcome_key:key,offer_version:slot as u64,step,price_a:*price});
                        settlements.push((step,slot,*price,balance));
                    }
                    if seq.declined.as_ref().unwrap().len()>declines.len(){
                        assert!(slot<count&&slot%3==1);assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        assert!(fee>0);assert!(summaries.iter().any(|(s,i)|*s<step&&*i==slot));assert!(!reads.iter().any(|(_,i)|*i==slot));
                        let id=tasks[slot].0.task_id.as_bytes()[0];let key=format!("{DECLINE}{id:02x}");
                        assert!(matches!(&a.action,Some(Action::Write{key:k,expected_version:None,..}) if k==&key));
                        assert_eq!(w.state.objects[&key].bytes,(slot as u64).to_le_bytes().to_vec());
                        assert_eq!(seq.declined.as_ref().unwrap().last().unwrap(),&TransformDecline{outcome_key:format!("{OUTCOME}{id:02x}"),offer_version:slot as u64,step});
                        assert_eq!(w.state.objects[OFFER].version,slot as u64+1);
                        assert_eq!(serde_json::from_slice::<TransformTask>(&w.state.objects[OFFER].bytes).unwrap(),tasks[slot+1].0);
                        assert!(want_decline(slot,switched_at.is_some()));
                        declines.push((step,slot,balance));
                    }
                    assert_eq!(seq.settled.len(),settlements.len());
                    assert_eq!(seq.declined.as_ref().unwrap().len(),declines.len());
                    let resolved=settlements.len()+declines.len();
                    if resolved==switch_slot&&tail_start.is_none(){tail_start=Some(balance);tail_min=Some(balance);}
                    if resolved>0&&resolved%3==0&&milestones.len()<resolved/3{milestones.push((step,resolved,balance,post_fees,post_credit));}
                }
                assert_eq!(settlements.first().map(|s|(s.0,s.1,s.2)),Some((31,0,first)));
                for (slot,(task,_)) in tasks.iter().enumerate(){
                    let key=format!("{OUTCOME}{:02x}",task.task_id.as_bytes()[0]);
                    let paid=settlements.iter().any(|s|s.1==slot);
                    assert_eq!(w.state.objects.contains_key(&key),paid);
                    if paid{
                        let o=&w.state.objects[&key];assert_eq!(o.owner,ORGANISM_ID);assert_eq!(o.version,0);
                        assert_eq!(o.bytes.len(),280);assert_eq!(o.bytes[0],task.held_out_input.len() as u8);
                        assert_eq!(&o.bytes[1..33],Sha256::digest(&task.held_out_input).as_slice());
                        assert!(o.bytes[33..].iter().all(|b|*b==0x55));
                    }
                }
                if mode==0||mode==25||mode==49{assert!(declines.is_empty());}
                assert_eq!(w.state.objects.contains_key(&candidate_key),preinstalled||installed_at.is_some());
                if preinstalled{assert!(installed_at.is_none());assert_eq!(active_reads,0);assert_eq!(range_reads,0);assert_eq!(source_reads,0);}
                if !activate{assert!(switched_at.is_none());}
                if (20..24).contains(&mode){assert!(policy_write_at.is_some());assert!(policy_read_at.is_some());assert!(installed_at.is_none());assert!(switched_at.is_none());assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(hash.as_str()));}
                if (12..14).contains(&mode){assert!(gate_at.is_some());assert!(gate_path.is_some());if gate_path==Some(false){assert_eq!(active_reads,0);assert_eq!(range_reads,0);assert!(installed_at.is_none());assert!(switched_at.is_none());}}
                if switched_at.is_some(){assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_deref(),Some(candidate_hash.as_str()));}
                if mode==0||mode==25||mode==49{assert!(summaries.is_empty());}
                if settlements.len()+declines.len()==count{
                    if phase_probe&&mode>=51{assert!(phase_memory.is_some());}
                    assert!(settlements.iter().any(|s|s.1==count-1));
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if switched_at.is_some()&&mode<16{6}else{count as u32})));
                    assert_eq!(milestones.len(),count/3);
                    if mode>0&&mode!=25&&mode!=49{
                        assert_eq!(summaries.len(),(1..count).step_by(3).filter(|&j|use_value(j,switched_at.is_some())).count());
                    }
                }
                if let Some(start)=tail_start{assert_eq!(balance as i64-start as i64,tail_credit as i64-tail_fees as i64);}
                let net=post_credit as i64-post_fees as i64;
                assert_eq!(balance as i64-at32 as i64,net);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_EARNED_REPLACE mode={mode} count={count} endowment={endowment} installed_at={installed_at:?} switched_at={switched_at:?} invest_fees={invest_fees} construction_fees={construction_fees} active_reads={active_reads} source_reads={source_reads} range_reads={range_reads} range_bytes={range_bytes} max_feedback={max_feedback} binary_range={} fused={} preinstalled={preinstalled} switch_slot={switch_slot} candidate_B={} candidate_setup_A={candidate_setup_fee} policy_write_at={policy_write_at:?} policy_read_at={policy_read_at:?} policy_fees={policy_fees} tail_start={tail_start:?} tail_fees={tail_fees} tail_credit={tail_credit} tail_min={tail_min:?} gate_at={gate_at:?} gate_balance={gate_balance:?} gate_path={gate_path:?} gate_fees={gate_fees} switch_balance={switch_balance:?} phase_memory={phase_memory:?} effective_phase_memory={effective_phase_memory:?} sampled_losses={sampled_losses} summary_fee={summary_fee} summary_count={} first={first} tape={tape} root={hash} root_B={} install_A={install} settled={} declined={} credit={credit} fees={fees} expired_A={expired} boundary32_A={at32} boundary48_A={at48} boundary64_A={at64} post_credit={post_credit} post_fees={post_fees} net={net} final_A={balance} earned={earned} payer_A={payer} gas={gas} return={:?} replay=true settlements={settlements:?} declines={declines:?} milestones={milestones:?} summaries={summaries:?}",(8..14).contains(&mode),(10..14).contains(&mode),candidate.canonical_bytes().len(),summaries.len(),raw.len(),settlements.len(),declines.len(),w.state.organisms[&ORGANISM_ID].last_return);
            }
            }
            }
        }
    }
