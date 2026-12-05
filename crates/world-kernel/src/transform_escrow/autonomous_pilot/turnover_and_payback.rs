
    #[test]
    fn s29_no_learning_turnover_native(){turnover_policy_matrix(false);}

    #[test]
    fn s29_turnover_abandon_native(){turnover_policy_matrix(true);}

    fn turnover_policy_matrix(adaptive:bool){turnover_policy_lifetime_matrix(adaptive,12);}

    #[test]
    fn s29_turnover_lifetime_native(){turnover_policy_lifetime_matrix(true,24);}

    fn turnover_policy_lifetime_matrix(adaptive:bool,n:usize){
        turnover_policy_tape_matrix(adaptive,n,false);
    }

    #[test]
    fn s29_turnover_timing_native(){turnover_policy_tape_matrix(true,24,true);}

    fn turnover_policy_tape_matrix(adaptive:bool,n:usize,timing:bool){
        turnover_policy_phase_matrix(adaptive,n,timing,96);
    }

    #[test]
    fn s29_turnover_start_phase_native(){
        for start_step in [64,112]{
            turnover_policy_phase_matrix(false,24,true,start_step);
        }
    }

    fn turnover_policy_phase_matrix(adaptive:bool,n:usize,timing:bool,start_step:u64){
        assert!(matches!(n,12|24));
        let base_tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        let tags=base_tags.into_iter().cycle().take(n).collect::<Vec<_>>();
        let endowment=1000+300*(n as u64-1);
        let mut roots=[turnover_fixed_root(false),turnover_fixed_root(true),turnover_abandon_root()];
        if n!=12{
            for root in &mut roots{
                let header=root.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
                if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=n as u32;}else{panic!("lifetime header");}
                root.validate().unwrap();
            }
        }
        let hashes=roots.each_ref().map(|p|p.content_hash().unwrap());
        let mut signs=[None,None];
        // For timing intervention keep six identical semantic source generations
        // and move only the five FIFO turnover boundaries.
        let cases:Vec<(&str,usize,Vec<usize>)>=if timing{
            vec![("early",2,vec![2,4,6,8,10]),("late",14,vec![14,16,18,20,22]),
                ("uniform",4,vec![4,8,12,16,20])]
        }else{
            (if adaptive{&[12usize,2,4][..]}else{&[12usize,2][..]}).iter()
                .map(|&p|("original",p,(p..12).step_by(p).collect())).collect()
        };
        for (case,(tape,per_version,boundaries)) in cases.into_iter().enumerate(){
            let version_index=|slot:usize|boundaries.iter().filter(|&&b|b<=slot).count();
            let first_turnover=boundaries.first().copied().unwrap_or(n);
            let sources=(0..=boundaries.len()).map(|g|TableSource{version:7+g as u64,
                bytes:(0..64u8).flat_map(|j|{
                    let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
                    let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,g as u8,tag,91])[..29]);row
                }).collect::<Vec<_>>()}).collect::<Vec<_>>();
            for pair in sources.windows(2){assert_ne!(pair[0].bytes,pair[1].bytes);}
            let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
                nonce:[(j+1) as u8;16],tag,version:7+version_index(j) as u64,price:if j==0{1000}else{300}
            }).collect::<Vec<_>>();
            let mut complete=[None,None,None];
            for mode in 0..if adaptive{3}else{2}{
                let root=&roots[mode];let hash=&hashes[mode];
                let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                    sources.clone(),demands.clone(),endowment,8).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                    assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                while w.state.step<start_step{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut quota=12000-setup;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
                let mut at_expiry=None;let mut paid=0usize;let mut source_at=vec![];let mut version_at=vec![];let mut prefix=vec![];let mut gas_stop=false;
                while w.state.step<400{
                    let k=w.state.step;if k==128{at_expiry=Some((setup+fees,paid,quota));expired=quota;quota=0;}
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                    let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                    assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                    assert_eq!(12000+credit,setup+fees+expired+quota+earned);
                    if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                    assert_eq!(r.code,Code::Ok);
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                            assert_eq!(r.payload,sources[version_index(paid)].bytes);source_at.push(paid);
                        },
                        Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                            assert_eq!(r.payload,demands[paid].version.to_le_bytes());version_at.push(paid);
                        },
                        Some(Action::Read{key,..})=>{assert_eq!(key,OFFER);assert_eq!(r.a_credited,0);},
                        Some(Action::Write{key,bytes,expected_version,..})=>{
                            let d=&demands[paid];let mut expected=d.nonce.to_vec();
                            expected.extend(&sources[version_index(paid)].bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                            assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                            assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                            paid+=1;prefix.push(setup+fees);
                        },
                        None=>assert_eq!(r.a_credited,0),
                        _=>panic!("unexpected fixed policy action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                let finished=w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished);
                let full=!gas_stop&&finished&&paid==n;
                if !gas_stop&&finished{assert_eq!(paid,n);}
                if full{
                    assert_eq!(credit,endowment);assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                    assert_eq!(source_at,match mode{
                        0=>(0..n).collect::<Vec<_>>(),1=>std::iter::once(0).chain(boundaries.iter().copied()).collect::<Vec<_>>(),
                        2=>std::iter::once(0).chain(first_turnover..n).collect::<Vec<_>>(),_=>unreachable!()
                    });
                    assert_eq!(version_at,match mode{0=>vec![],1=>(0..n).collect::<Vec<_>>(),2=>(0..n.min(first_turnover+1)).collect::<Vec<_>>(),_=>unreachable!()});
                    complete[mode]=Some((setup+fees,earned));
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                println!("S29_NO_LEARNING_TURNOVER tape={tape} boundaries={boundaries:?} per_version={per_version} mode={mode} paid={paid} source_at={source_at:?} version_at={version_at:?} prefix_A={prefix:?} install_A={setup} runtime_A={fees} full_A={} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} complete={full} root={hash} replay=true n={n} final_step={} start_step={start_step} at_expiry={at_expiry:?} remaining_quota_A={quota}",setup+fees,w.state.step);
            }
            if let [Some((direct,d_earned)),Some((cache,c_earned)),abandon]=complete{
                let delta=direct as i64-cache as i64;if case<2{signs[case]=Some(delta.signum());}
                if let Some((changed,changed_earned))=abandon{
                    println!("S29_TURNOVER_ABANDON_PAIR tape={tape} boundaries={boundaries:?} per_version={per_version} direct_A={direct} cache_A={cache} abandon_A={changed} vs_direct_A={} vs_cache_A={} vs_best_A={} earned_vs_best_A={} n={n} start_step={start_step}",direct as i64-changed as i64,cache as i64-changed as i64,direct.min(cache) as i64-changed as i64,changed_earned as i64-d_earned.max(c_earned) as i64);
                }
                println!("S29_NO_LEARNING_TURNOVER_PAIR tape={tape} boundaries={boundaries:?} per_version={per_version} direct_A={direct} cache_A={cache} cache_saving_A={delta} cache_earned_delta_A={} n={n} start_step={start_step}",c_earned as i64-d_earned as i64);
            }
        }
        let reversal=matches!(signs,[Some(a),Some(b)] if a*b<0);
        println!("S29_NO_LEARNING_TURNOVER_SUMMARY signs={signs:?} strict_reversal={reversal} n={n}");
    }

    #[test]
    fn s29_experience_transfer_native(){experience_payback_matrix(true);}

    fn experience_payback_matrix(transfer:bool){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        let first=experience_writer_root(true);let first_hash=first.content_hash().unwrap();
        let refresh=experience_refresh_root();
        // Same two-task boundary, but no new sampling or memory writes.
        // The existing consumer rejects stale experience and produces directly.
        let mut short=experience_consumer_root();
        let header=short.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=2;}else{panic!("short header");}
        let mut consumer=experience_consumer_root();
        let header=consumer.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=8;}else{panic!("consumer header");}
        let bounded=|mut root:Program,n:u32|{
            let header=root.functions[0].blocks.iter_mut().find(|b|b.id=="future_header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut header.terminator{*limit=n;}else{panic!("bounded header");}
            root.validate().unwrap();root
        };
        let transfer_short=bounded(experience_transfer_root(),2);
        let transfer_long=bounded(experience_transfer_root(),8);
        let fixed_short=bounded(measured_observation_root(Some(2)),2);
        let fixed_long=bounded(measured_observation_root(Some(2)),8);
        let table=|rows:usize,g:u8|(0..rows as u8).map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,g,tag,91])[..29]);row
        }).flatten().collect::<Vec<u8>>();
        for (old_rows,new_rows) in [(16usize,64usize),(64,16)]{
            let old=table(old_rows,0);let new=table(new_rows,1);
            let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
                nonce:[(j+1) as u8;16],tag,version:if j<2{7}else{8},price:if j==0{1000}else{300}
            }).collect::<Vec<_>>();
            let mut comparison=[None,None,None,None];
            for mode in 0..if transfer{4usize}else{2usize}{
                let skip_refresh=mode!=0;
                let (middle,consumer)=match mode{
                    0=>(&refresh,&consumer),1=>(&short,&consumer),
                    2=>(&transfer_short,&transfer_long),3=>(&fixed_short,&fixed_long),_=>unreachable!()
                };
                let middle_hash=middle.content_hash().unwrap();
                let consumer_hash=consumer.content_hash().unwrap();
                let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                    vec![TableSource{version:7,bytes:old.clone()},TableSource{version:8,bytes:new.clone()}],demands.clone(),4300,8).unwrap();
                w.tick(None);
                for (key,bytes) in [(format!("/self/versions/{first_hash}"),first.canonical_bytes()),
                    (format!("/self/versions/{middle_hash}"),middle.canonical_bytes()),
                    (format!("/self/versions/{consumer_hash}"),consumer.canonical_bytes()),
                    ("/self/active".into(),first_hash.as_bytes().to_vec())]{
                    assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
                }
                let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
                while w.state.step<96{w.tick(None);}
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut quota=12000-setup;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
                let mut paid=0usize;let mut source_at=vec![];let mut version_at=vec![];let mut experience_reads=vec![];
                let mut samples=[[0u64;2];2];let mut reports=[vec![],vec![]];let mut old_record=vec![];
                let mut saved=0usize;let mut phase_fees=[0u64;3];let mut prefix=vec![];let mut switch_fees=[0u64;2];let mut gas_stop=false;
                for phase in 0..3{
                    let start=fees;
                    if phase>0{
                        assert_eq!(paid,phase*2);
                        let hash=if phase==1{&middle_hash}else{&consumer_hash};
                        let version=w.state.objects["/self/active"].version;
                        let action=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:hash.as_bytes().to_vec(),expected_version:Some(version)};
                        // Account for epoch expiry even on a switch tick.
                        if w.state.step==128{expired=quota;quota=0;}
                        let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));assert_eq!(r.code,Code::Ok);
                        let fee=r.gas_charged+r.vm_gas_charged;switch_fees[phase-1]=fee;fees+=fee;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap();
                        let host=&w.state.organisms[&ORGANISM_ID];
                        assert!(host.vm_continuation.is_none()&&host.pending_feedback.is_none()&&host.last_return.is_none());
                        assert_eq!(host.active_program_hash.as_deref(),Some(hash.as_str()));
                    }
                    while w.state.step<400{
                        let k=w.state.step;if k==128{expired=quota;quota=0;}
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                        let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                        assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,4300-credit);
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                        assert_eq!(12000+credit,setup+fees+expired+quota+earned);
                        if r.code==Code::Gas{gas_stop=true;break;}
                        assert_eq!(r.code,Code::Ok,"phase={phase} paid={paid}");
                        match &w.audit.last().unwrap().action{
                            Some(Action::Read{key,..}) if key==EXPERIENCE_KEY=>{
                                experience_reads.push(paid);assert_eq!(r.payload,w.state.objects[EXPERIENCE_KEY].bytes);
                            },
                            Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                                assert_eq!(&r.payload,if paid<2{&old}else{&new});source_at.push(paid);
                                if phase==0||(phase==1&&!skip_refresh){assert_eq!(paid,phase*2);samples[phase][0]+=fee;}
                            },
                            Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{
                                assert_eq!(r.payload,(if paid<2{7u64}else{8u64}).to_le_bytes());version_at.push(paid);
                                if (phase==0||(phase==1&&!skip_refresh))&&paid==phase*2+1{samples[phase][1]+=fee;}
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..}) if key==EXPERIENCE_KEY=>{
                                assert!(phase==0||(phase==1&&!skip_refresh));assert_eq!(paid,(phase+1)*2);assert_eq!(r.a_credited,0);
                                assert_eq!(*expected_version,if phase==0{None}else{Some(0)});
                                let mut expected=vec![0];expected.extend((7+phase as u64).to_le_bytes());expected.extend(&reports[phase]);
                                assert_eq!(out,&expected);let obj=&w.state.objects[EXPERIENCE_KEY];
                                assert_eq!(obj.bytes,expected);assert_eq!(obj.version,phase as u64);
                                if phase==0{old_record=expected;}saved+=1;
                            },
                            Some(Action::Write{key,bytes:out,expected_version,..})=>{
                                let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                                let current=if paid<2{&old}else{&new};
                                receipt.extend(&current.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                                assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                                assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                                if phase==0||(phase==1&&!skip_refresh){samples[phase][paid-phase*2]+=fee;}
                                paid+=1;prefix.push(setup+fees);
                                if (phase==0||(phase==1&&!skip_refresh))&&paid==(phase+1)*2{
                                    let [d,h]=samples[phase];assert!(d<65536&&h<65536);
                                    reports[phase].extend((d as u16).to_le_bytes());reports[phase].extend((h as u16).to_le_bytes());
                                    reports[phase].push(u8::from(h<=d));
                                }
                            },
                            _=>assert_eq!(r.a_credited,0)
                        }
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    phase_fees[phase]=fees-start;
                    assert!(!gas_stop);
                    if phase<2{
                        assert_eq!(paid,(phase+1)*2);assert_eq!(saved,if skip_refresh{1}else{phase+1});
                        let expected=if phase==1&&mode==2&&reports[0][4]==1{reports[0].clone()}else{reports[phase].clone()};
                        assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(expected)));
                        if phase==1&&skip_refresh{assert_eq!(w.state.objects[EXPERIENCE_KEY].bytes,old_record);assert_eq!(w.state.objects[EXPERIENCE_KEY].version,0);}
                    }
                }
                assert_eq!(paid,12);assert_eq!(credit,4300);assert_eq!(saved,if skip_refresh{1}else{2});assert_eq!(experience_reads,if mode==3{vec![]}else{vec![2,4]});
                let chosen=match mode{0=>reports[1][4]==1,1=>false,2=>reports[0][4]==1,3=>true,_=>unreachable!()};
                let mut expected_source=if mode==1||(mode==2&&!chosen){vec![0,2,3]}else{vec![0,2]};
                let mut expected_version=match mode{
                    0=>vec![0,1,2,2,3],1=>vec![0,1,2],
                    2 if !chosen=>vec![0,1],_=>vec![0,1,2,2,3]
                };
                if chosen{expected_source.push(4);expected_version.push(4);expected_version.extend(4..tags.len());}
                else{expected_source.extend(4..tags.len());if (mode==1&&reports[0][4]==1)||(mode==0&&reports[1][4]==1){expected_version.push(4);}}
                assert_eq!(source_at,expected_source);assert_eq!(version_at,expected_version);
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(if chosen&&mode==0{reports[1].clone()}else if chosen&&mode==2{reports[0].clone()}else{vec![]})));
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                comparison[mode]=Some((setup,phase_fees,setup+fees,earned,prefix));
                println!("S29_REFRESH_PAYBACK old_rows={old_rows} new_rows={new_rows} mode={mode} skip_refresh={skip_refresh} reports={reports:?} paid={paid} chosen_cache={chosen} source_at={source_at:?} version_at={version_at:?} setup_A={setup} phase_A={phase_fees:?} switch_A={switch_fees:?} full_A={} expired_A={expired} earned_A={earned} replay=true",setup+fees);
            }
            let [fresh,skip,carried,fixed]=comparison;
            let fresh=fresh.expect("refresh complete");let skip=skip.expect("skip complete");
            if transfer{
                let carried=carried.expect("transfer complete");let fixed=fixed.expect("fixed complete");
                assert_eq!(carried.1[0],skip.1[0]);assert_eq!(fixed.1[0],skip.1[0]);
                println!("S29_EXPERIENCE_TRANSFER_PAIR old_rows={old_rows} new_rows={new_rows} refresh_A={} skip_A={} transfer_A={} fixed_cache_A={} transfer_vs_refresh_A={} transfer_vs_skip_A={} transfer_vs_fixed_A={} earned_vs_skip_A={} earned_vs_fixed_A={}",fresh.2,skip.2,carried.2,fixed.2,fresh.2 as i64-carried.2 as i64,skip.2 as i64-carried.2 as i64,fixed.2 as i64-carried.2 as i64,carried.3 as i64-skip.3 as i64,carried.3 as i64-fixed.3 as i64);
            }
            assert_eq!(fresh.1[0],skip.1[0]);
            let mut first_payback=None;
            for n in 1..=tags.len(){
                let delta=skip.4[n-1] as i64-fresh.4[n-1] as i64;
                if n>=5&&delta>0&&first_payback.is_none(){first_payback=Some(n);}
                println!("S29_REFRESH_PAYBACK_PREFIX old_rows={old_rows} new_rows={new_rows} paid={n} refresh_A={} skip_A={} delta_A={delta}",fresh.4[n-1],skip.4[n-1]);
            }
            println!("S29_REFRESH_PAYBACK_PAIR old_rows={old_rows} new_rows={new_rows} refresh_install_A={} skip_install_A={} refresh_A={} skip_A={} delta_A={} earned_delta_A={} first_positive_paid_prefix={first_payback:?}",fresh.0,skip.0,fresh.2,skip.2,skip.2 as i64-fresh.2 as i64,fresh.3 as i64-skip.3 as i64);
        }
    }


    #[test]
    fn s29_receipt_observation_native(){receipt_observation_matrix(false);}

    #[test]
    fn s29_metered_observation_native(){receipt_observation_matrix(true);}

    fn receipt_observation_matrix(metered:bool){
        let tags=[7u8,11,3,12,0,6,15,2,8,4,13,1];
        for &rows in &[16usize,64]{
        let bytes=(0..rows as u8).flat_map(|j|{
            let t=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![t,0,29];row.extend(&Sha256::digest([129,0,t,91])[..29]);row
        }).collect::<Vec<u8>>();
        let demands=tags.iter().enumerate().map(|(j,&tag)|TableDemand{
            nonce:[(j+1) as u8;16],tag,version:7,price:if j==0{1000}else{300}
        }).collect::<Vec<_>>();
        let endowment=4300u64;
        let mut prefixes: [Vec<u64>;6]=std::array::from_fn(|_|Vec::new());
        let mut terminals=[None;6];
        for mode in 0..=if metered{5u32}else{4u32}{
            let root=if mode==5{metered_observation_root()}else if mode>=4{receipt_observation_root()}else if mode==3{productive_observation_root()}else{measured_observation_root(Some(mode))};
            let hash=root.content_hash().expect("transfer graph");
            let mut w=World::with_committed_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:bytes.clone()}],demands.clone(),endowment,8).unwrap();
            w.tick(None);
            for (key,bytes) in [(format!("/self/versions/{hash}"),root.canonical_bytes()),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let install=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            while w.state.step<96{w.tick(None);}
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut quota=12000-install;let mut earned=0u64;let mut expired=0u64;let mut fees=0u64;let mut credit=0u64;
            let mut statuses=vec![];let mut source_at=vec![];let mut version_at=vec![];let mut paid=0usize;
            let mut gas_stop=false;let mut receipt_fees=[0u64;2];
            while w.state.step<400{
                let k=w.state.step;if k==128{expired=quota;quota=0;}
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(earned));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                assert_eq!(12000+credit,install+fees+expired+quota+earned);
                if r.code==Code::Gas{gas_stop=true;assert_eq!(r.a_credited,0);break;}
                assert_eq!(r.code,Code::Ok);
                // Only the two actual JSON read+write action slices.
                if mode>=4 && paid<2 && matches!(&w.audit.last().unwrap().action,
                    Some(Action::Read{key,..}) if (paid==0&&key=="/public/E001/compose")||(paid==1&&key=="/sys/public-compose-version")){
                    receipt_fees[paid]+=fee;
                }
                if mode>=4 && paid<2 && matches!(&w.audit.last().unwrap().action,Some(Action::Write{..})){receipt_fees[paid]+=fee;}
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        assert!(mode==0||mode==3);assert_eq!(paid,if mode==3{statuses.len()/2}else{0});assert!(k<128);
                        let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                        let observed=v["a_available"].as_u64().unwrap();
                        assert_eq!(observed,quota+earned);statuses.push((observed,fees));
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{assert_eq!(r.payload,bytes);source_at.push(paid);},
                    Some(Action::Read{key,..}) if key=="/sys/public-compose-version"=>{assert_eq!(r.payload,7u64.to_le_bytes());version_at.push(paid);},
                    Some(Action::Write{key,bytes:out,expected_version,..})=>{
                        let d=&demands[paid];let mut receipt=d.nonce.to_vec();
                        receipt.extend(&bytes.chunks_exact(32).find(|r|r[0]==d.tag).unwrap()[3..]);
                        assert_eq!(out,&receipt);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,d.price);
                        assert_eq!(key,&format!("/self/artifact-result/{}",d.nonce.iter().map(|v|format!("{v:02x}")).collect::<String>()));
                        paid+=1;
                        prefixes[mode as usize].push(install+fees);
                    },
                    _=>assert_eq!(r.a_credited,0)
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!(statuses.len(),if mode==0{3}else if mode==3{4}else{0});
            let mut measured=None;
            if mode==0{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[1].0-statuses[2].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[2].1-statuses[1].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);
                measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0,0];let mut ver=vec![0,0];
                    if choice==1{ver.extend(1..tags.len());}else{src.extend(1..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==3{
                let direct=statuses[0].0-statuses[1].0;let cache=statuses[2].0-statuses[3].0;
                assert_eq!(direct,statuses[1].1-statuses[0].1);assert_eq!(cache,statuses[3].1-statuses[2].1);
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode>=4 && paid>=2{
                let [direct,cache]=receipt_fees;
                assert!(direct<65536&&cache<65536);
                let choice=u8::from(cache<=direct);measured=Some((direct,cache,choice));
                let mut report=(direct as u16).to_le_bytes().to_vec();report.extend((cache as u16).to_le_bytes());report.push(choice);
                if !gas_stop{
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(report)));
                    let mut src=vec![0];let mut ver=vec![0,1];
                    if choice==1{ver.extend(2..tags.len());}else{src.extend(2..tags.len());}
                    assert_eq!(source_at,src);assert_eq!(version_at,ver);
                }
            }else if mode==4{
                assert!(gas_stop); // incomplete observations cannot establish a policy
                println!("S29_RECEIPT_INCOMPLETE rows={rows} paid={paid} partial_receipt_fees={receipt_fees:?}");
            }else if !gas_stop{
                assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::Bytes(vec![])));
                if mode==1{assert_eq!(source_at,(0..tags.len()).collect::<Vec<_>>());assert!(version_at.is_empty());}
                else{assert_eq!(source_at,vec![0]);assert_eq!(version_at,std::iter::once(0).chain(0..tags.len()).collect::<Vec<_>>());}
            }
            if !gas_stop{assert_eq!(paid,tags.len());assert_eq!(credit,endowment);}
            if !gas_stop {terminals[mode as usize]=Some(install+fees);}
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_RECEIPT_TRANSFER rows={rows} mode={mode} measured={measured:?} paid={paid} source_at={source_at:?} version_at={version_at:?} install_A={install} runtime_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} gas_stop={gas_stop} root_hash={hash} replay=true");
        }
        let matched=prefixes[..if metered{6}else{5}].iter().map(Vec::len).min().unwrap();
        for n in 1..=matched{
            let [sample,direct,cache,productive,receipt]=std::array::from_fn(|m|prefixes[m][n-1]);
            println!("S29_RECEIPT_PREFIX rows={rows} paid={n} sample_A={sample} direct_A={direct} cache_A={cache} productive_A={productive} receipt_A={receipt} delta_vs_productive_A={} delta_vs_best_fixed_A={}",productive as i64-receipt as i64,direct.min(cache) as i64-receipt as i64);
        }
        if metered{
            // JSON may truncate at zero; do not hide the complete compact
            // comparison with the four productive baselines.
            let matched=[0usize,1,2,3,5].iter().map(|&m|prefixes[m].len()).min().unwrap();
            for n in 1..=matched{
                let compact=prefixes[5][n-1];let direct=prefixes[1][n-1];let cache=prefixes[2][n-1];
                println!("S29_METERED_PREFIX rows={rows} paid={n} compact_A={compact} direct_A={direct} cache_A={cache} delta_vs_productive_A={} delta_vs_best_fixed_A={}",prefixes[3][n-1] as i64-compact as i64,direct.min(cache) as i64-compact as i64);
            }
            println!("S29_METERED_SUMMARY rows={rows} matched={matched} terminal_full_A={terminals:?}");
        }else{
            println!("S29_RECEIPT_SUMMARY rows={rows} matched={matched} terminal_full_A={:?}",&terminals[..5]);
        }
        }
    }
