
    #[test]
    fn s29_timed_polling_native(){timed_wait_matrix(&[0]);}

    #[test]
    fn s29_bounded_wait_matrix_native(){timed_wait_matrix(&[0,1,2]);}

    #[test]
    fn s29_retained_wait_matrix_native(){timed_wait_matrix(&[2,3]);}

    #[test]
    fn s29_two_stage_wait_matrix_native(){timed_wait_matrix(&[2,3,4]);}

    // B24 freezes two unseen deterministic arrival tapes, crossed with
    // stable or independently irregular version boundaries. Both unchanged
    // B22 policies are evaluated; no root sees these fixture labels or times.
    #[test]
    fn s29_fresh_wait_matrix_native(){
        wait_matrix(&[2,3],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"]);
    }

    #[test]
    fn s29_fused_offer_matrix_native(){
        wait_matrix(&[3,5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"]);
    }

    fn timed_wait_matrix(arms:&[u32]){
        wait_matrix(arms,&["STABLE","EVERY6"],&["BURST","SPARSE"]);
    }

    // B26 changes only exogenous finite capital and payment price.
    // Fixed B25 ordered root, no knowledge of the price grid or grants.
    #[test]
    fn s29_wait_liquidity_boundary_native(){
        wait_matrix_grid(&[5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[80,120,160,200],&[true],&[1500,3000]);
    }

    #[test]
    fn s29_strided_production_matrix_native(){
        wait_matrix_grid(&[5,6],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[80,120,160,200],&[false,true],&[1500]);
    }

    #[test]
    fn s29_staged_strided_matrix_native(){
        wait_matrix_grid(&[5,6,7,8],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[160,200],&[false,true],&[1500]);
    }

    fn wait_matrix(arms:&[u32],tapes:&[&str],arrivals:&[&str]){
        wait_matrix_grid(arms,tapes,arrivals,&[80,200],&[false,true],&[1500]);
    }

    #[test]
    fn s29_timed_price_order_native(){
        wait_matrix_price_order(&[5],&["STABLE","IRREGULAR"],&["JITTER","CLUSTER"],
            &[160,200],&[true],&[1500],&["FLAT","HIGH_FIRST","LOW_FIRST","ALTERNATING"]);
    }

    fn wait_matrix_grid(arms:&[u32],tapes:&[&str],arrivals:&[&str],prices:&[u64],representations:&[bool],grants:&[u64]){
        wait_matrix_price_order(arms,tapes,arrivals,prices,representations,grants,&["FLAT"]);
    }

    fn wait_matrix_price_order(arms:&[u32],tapes:&[&str],arrivals:&[&str],prices:&[u64],representations:&[bool],grants:&[u64],price_orders:&[&str]){
        for rows in [16u32,64]{
        for &tape in tapes{
        for &arrival in arrivals{
        for &price in prices{
        for &ordered in representations{
        for &arm in arms{
        for &grant in grants{
        for &price_order in price_orders{
            if (arm>=6&&ordered)||(arms.contains(&7)&&arm==5&&!ordered){continue;}
            let rate=64u64;
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let generation=|slot:usize|match tape{
                "STABLE"=>0,
                "EVERY6"=>(slot/6) as u64,
                "IRREGULAR"=>[3usize,8,14,19,22].iter().filter(|&&cut|slot>=cut).count() as u64,
                _=>panic!("unfrozen version tape")
            };
            let releases=match arrival{
                "BURST"=>(0..24u64).map(|j|4+128*(j/6)).collect::<Vec<_>>(),
                "SPARSE"=>(0..24u64).map(|j|4+20*j).collect::<Vec<_>>(),
                "JITTER"=>vec![7,15,48,53,80,99,111,146,151,174,208,219,236,270,273,310,328,341,374,392,407,436,455,487],
                "CLUSTER"=>vec![11,11,11,31,31,75,75,75,75,149,149,149,170,170,238,238,238,307,307,307,360,430,430,480],
                _=>panic!("unfrozen arrival tape")
            };
            assert_eq!(releases.len(),24);
            assert!(releases.windows(2).all(|w|w[0]<=w[1])&&releases[23]<512);
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            // All non-flat arms have exactly twelve high and twelve low
            // payments, differing only in their order. No root sees the tape.
            let payment=(0..24usize).map(|j|match price_order{
                "FLAT"=>price,
                "HIGH_FIRST"=>if j<12{price+80}else{price-80},
                "LOW_FIRST"=>if j<12{price-80}else{price+80},
                "ALTERNATING"=>if j%2==0{price+80}else{price-80},
                _=>panic!("unfrozen price order")
            }).collect::<Vec<_>>();
            let endowment=24*price;
            assert_eq!(payment.iter().sum::<u64>(),endowment);
            assert!(payment.iter().all(|p|*p>0));
            let demands=(0..24u32).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:((j*7+11)%rows) as u8,version:7+generation(j as usize),price:payment[j as usize]}).collect();
            let p=if arm==0{timed_poll_table_root(rows,ordered)}else if arm==5{fused_offer_wait_root(rows,ordered)}else if arm==6{strided_offer_wait_root(rows)}else if matches!(arm,7|8){staged_strided_wait_root(rows,if arm==7{4}else{25})}else{bounded_wait_table_root(rows,ordered,arm)};let hash=p.content_hash().unwrap();
            let raw=p.canonical_bytes();let root_bytes=raw.len();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=if arm==0{World::with_timed_table_escrow(cfg,sources,demands,endowment,rate,releases.clone())}
                else{World::with_local_wait_table_escrow(cfg,sources,demands,endowment,releases.clone())}.unwrap();
            assert_eq!(w.tick(None).code,Code::Ok);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|e|e.result.gas_charged+e.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut credit=0u64;let mut quota=grant-setup;let mut earned=0u64;let mut expired=0u64;
            let mut slot=0usize;let mut gas_stop=false;let mut failed_fee=0u64;
            let mut absent=0u64;let mut ready=0u64;let mut source_reads=0u64;let mut version_reads=0u64;
            let mut absent_fees=0u64;let mut return_fees=0u64;let mut returns=0u64;
            let mut post_complete=0u64;let mut first=None;let mut last=None;let mut latency=0u64;
            let mut invocation_start=0usize;let mut read=false;let mut promotions=0u64;
            let mut offer_reads=0u64;let mut offer_read_fees=0u64;let mut source_fees=0u64;let mut version_fees=0u64;let mut output_fees=0u64;
            let mut failure_block=String::from("none");let mut failure_pc=0usize;
            let mut failure_before=0u64;let mut failure_after=0u64;
            let mut failure_epoch=0usize;let mut failure_action=String::from("none");
            let mut epoch_start=[0u64;4];epoch_start[0]=grant;
            let mut epoch_min=[u64::MAX;4];epoch_min[0]=grant-setup;
            let mut wait:Option<(u64,u64,usize,bool)>=None;
            let mut cold_next=false;let mut cold_regs=0u64;let mut short_timeouts=0u64;
            let mut registrations=0u64;let mut register_fees=0u64;let mut wait_ticks=0u64;
            let mut wake_ready=0u64;let mut wake_timeout=0u64;let mut wait_fees=0u64;
            let mut rent_paid=0u64;let mut rent_remainder=0u64;let mut residency=0u64;
            let mut failed_kind="none";
            let mut epoch_credit=[0u64;4];let mut epoch_fees=[0u64;4];let mut epoch_end=[0u64;4];let mut epoch_completed=[0usize;4];
            epoch_fees[0]=setup;
            while w.state.step<512{
                let k=w.state.step;let epoch=(k/128) as usize;
                if k==128{expired=quota;quota=0;}
                let balance_before=quota+earned;
                if k%128==0{epoch_start[epoch]=balance_before;}
                let already_complete=slot==24;
                let waiting=wait.is_some();
                let pre_host=&w.state.organisms[&ORGANISM_ID];
                assert_eq!(pre_host.local_wait.is_some(),waiting);
                // Independent footprint: B21 waits forward only count.
                // B22 additionally forwards the actual live binding/table;
                // check bytes against the last settled generation, not the
                // future tape, and charge every retained logical copy.
                let footprint=if let Some((_,_,key_len,retain))=wait{
                    let c=pre_host.vm_continuation.as_ref().unwrap();
                    assert!(c.registers.is_empty());assert!(pre_host.pending_feedback.is_none());
                    let forwarded=&c.awaiting.as_ref().unwrap().forwarded;
                    let mut expected=vec![];
                    let mut retained=0u64;
                    if retain{
                        let prior_count=if slot==0{0}else{(0..slot).rev().take_while(|&j|generation(j)==generation(slot-1)).count() as u32};
                        let promoted=arm==7&&prior_count>=5;
                        if arm>=7{
                            expected.push(Value::U32(prior_count));
                            expected.push(Value::Bool(promoted));
                            retained+=5;
                        }
                        let (binding,bytes)=if slot==invocation_start{(vec![],vec![])}else{
                            let g=generation(slot-1);
                            let mut b=vec![0];b.extend_from_slice(&(7+g).to_le_bytes());
                            (b,table(g,ordered||promoted))
                        };
                        retained+=(binding.len()+bytes.len()) as u64;
                        expected.push(Value::Bytes(binding));expected.push(Value::Bytes(bytes));
                    }
                    expected.push(Value::U32((slot-invocation_start) as u32));
                    assert_eq!(forwarded,&expected);
                    assert!(pre_host.last_return.is_none());
                    retained+4+52+key_len as u64
                }else{0};
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;
                fees+=fee;credit+=r.a_credited;epoch_fees[epoch]+=fee;epoch_credit[epoch]+=r.a_credited;
                if already_complete{post_complete+=fee;}
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);
                // Disjoint fee attribution by actual yielded action. VM
                // microsteps preceding the action belong to the same slice,
                // not a claim of exact individual opcode attribution.
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key==OFFER=>{offer_read_fees+=fee;offer_reads+=1;},
                    Some(Action::Read{key,..}) if key==TABLE_VERSION=>version_fees+=fee,
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>source_fees+=fee,
                    Some(Action::Write{..})=>output_fees+=fee,
                    _=>{}
                }
                let e=w.state.table_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                let rent=e.idle_rent.unwrap();
                if waiting && r.code==Code::Ok{
                    let units=footprint*rate+rent_remainder;
                    let debit=units/(1024*128);rent_remainder=units%(1024*128);rent_paid+=debit;
                    assert_eq!(r.gas_charged,1+debit);assert_eq!(r.vm_gas_charged,0);
                    residency+=footprint;wait_ticks+=1;wait_fees+=fee;
                }
                assert_eq!(rent.paid_a,rent_paid);assert_eq!(rent.remainder,rent_remainder);
                assert_eq!(grant+credit,fees+expired+quota+earned);
                epoch_end[epoch]=earned;
                epoch_min[epoch]=epoch_min[epoch].min(balance_before).min(quota+earned);
                if r.code==Code::Gas{assert_eq!(r.a_credited,0);gas_stop=true;failed_fee=fee;
                    failed_kind=if waiting{"wait"}else if matches!(&w.audit.last().unwrap().action,Some(Action::WaitLocal{..})){"register"}else{"production_or_poll"};
                    failure_before=balance_before;failure_after=quota+earned;failure_epoch=epoch;
                    failure_action=match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==OFFER=>"offer",
                        Some(Action::Read{key,..}) if key==TABLE_VERSION=>"version",
                        Some(Action::Read{key,..}) if key=="/public/E001/compose"=>"source",
                        Some(Action::Write{..})=>"write",
                        Some(Action::WaitLocal{..})=>"register",
                        None if waiting=>"wait",
                        None=>"vm",
                        _=>"other"
                    }.into();
                    if let Some(c)=&w.state.organisms[&ORGANISM_ID].vm_continuation{
                        failure_block=c.block.clone();failure_pc=c.pc;
                    }
                    epoch_completed[epoch]=slot;break;}
                let h=&w.state.organisms[&ORGANISM_ID];
                let action=&w.audit.last().unwrap().action;
                match action{
                    Some(Action::Read{key,..}) if key==OFFER=>{
                        assert_eq!(r.a_credited,0);
                        let next=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().next;
                        if slot==24||k<releases[slot]{
                            assert_eq!(next,"poll_status");assert_eq!(r.code,Code::NotFound);
                            assert!(!w.state.objects.contains_key(OFFER));assert!(!read);
                            absent+=1;absent_fees+=fee;
                        }else{
                            assert_eq!(r.code,Code::Ok);
                            let mut offer=vec![(slot+1) as u8;16];offer.push(((slot as u32*7+11)%rows) as u8);
                            assert_eq!(r.payload,offer);
                            if next=="poll_status"{
                                ready+=1;assert!(!read);
                                if matches!(arm,5|6|7|8){
                                    // First actual read is the only request
                                    // read. Its full binary feedback is then
                                    // forwarded, never observer-injected.
                                    assert_eq!(h.pending_feedback.as_ref().unwrap(),&r.binary_read_feedback());
                                    read=true;
                                }
                            }
                            else{
                                assert!(!matches!(arm,5|6|7|8));
                                assert_eq!(next,"status");assert!(!read);
                                let mut binding=vec![0];binding.extend_from_slice(&(7+generation(slot)).to_le_bytes());
                                let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                                assert_eq!(forwarded.first(),Some(&Value::Bytes(binding)));
                                assert_eq!(forwarded.get(1),Some(&Value::Bytes(table(generation(slot),ordered))));
                                read=true;
                            }
                        }
                    },
                    Some(Action::Read{key,..}) if key==TABLE_VERSION=>{
                        assert!(slot<24&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.payload,(7+generation(slot)).to_le_bytes());assert_eq!(r.a_credited,0);version_reads+=1;
                        if matches!(arm,5|6|7|8){
                            assert!(read);
                            let mut offer=vec![0];offer.extend(w.state.objects[OFFER].bytes.clone());
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.get(if arm>=7{2}else{0}),Some(&Value::Bytes(offer)));
                        }
                    },
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>{
                        assert!(slot<24&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.payload,table(generation(slot),false));assert_eq!(r.a_credited,0);source_reads+=1;
                        if matches!(arm,5|6|7|8){
                            assert!(read);
                            let mut offer=vec![0];offer.extend(w.state.objects[OFFER].bytes.clone());
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.get(if arm>=7{2}else{0}),Some(&Value::Bytes(offer)));
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert!(slot<24&&read&&k>=releases[slot]);assert_eq!(r.code,Code::Ok);
                        let nonce=vec![(slot+1) as u8;16];
                        let expected_key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                        let mut out=nonce;out.extend(value(((slot as u32*7+11)%rows) as u8,generation(slot)));
                        assert_eq!(key,&expected_key);assert_eq!(bytes,&out);assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,out);assert_eq!(r.a_credited,payment[slot]);
                        if arm>=7{
                            let prior=(0..slot).rev().take_while(|&j|generation(j)==generation(slot)).count() as u32;
                            let promoted=arm==7&&prior>=4;
                            let forwarded=&h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded;
                            assert_eq!(forwarded.first(),Some(&Value::U32(prior)));
                            assert_eq!(forwarded.get(1),Some(&Value::Bool(promoted)));
                            assert_eq!(forwarded.get(3),Some(&Value::Bytes(table(generation(slot),promoted))));
                            if promoted&&prior==4{promotions+=1;}
                        }
                        assert!(!w.state.objects.contains_key(OFFER));
                        latency+=k-releases[slot];if first.is_none(){first=Some(k);}last=Some(k);
                        slot+=1;read=false;
                    },
                    Some(Action::WaitLocal{mode,key,duration,..})=>{
                        assert!(arm>0&&!waiting&&!read);assert_eq!(r.code,Code::Ok);
                        assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        assert!(h.local_wait.is_some()&&h.pending_feedback.is_none());
                        // An offer may arrive between the missing poll and the request.
                        let retain=matches!(arm,3|5|6|7|8)||(arm==4&&!cold_next);
                        let expected=if arm==1{(0,"",8)}else if arm==4&&!cold_next{(1,OFFER,16)}else{(1,OFFER,64)};
                        assert_eq!((*mode,key.as_str(),*duration),expected);
                        if arm==4&&cold_next{cold_regs+=1;cold_next=false;}
                        wait=Some((k,k+u64::from(*duration),key.len(),retain));registrations+=1;register_fees+=fee;
                    },
                    None if waiting=>{
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert!(!read);
                        let (requested,expires,_,retain)=wait.unwrap();assert!(k>requested);
                        let actual_ready=slot<24&&k>=releases[slot];
                        assert_eq!(w.state.objects.contains_key(OFFER),actual_ready);
                        let reason=if arm>=2&&actual_ready{1}else if k>=expires{0}else{2};
                        assert_eq!(r.payload,vec![reason]);
                        if reason==2{assert!(h.local_wait.is_some()&&h.pending_feedback.is_none());}
                        else{
                            assert!(h.local_wait.is_none());
                            let fb:ActionResult=serde_json::from_slice(h.pending_feedback.as_ref().unwrap()).unwrap();
                            assert_eq!(fb.payload,vec![reason]);assert_eq!(fb.gas_charged,2);
                            wait=None;if reason==1{wake_ready+=1;}else{wake_timeout+=1;
                                if arm==4&&retain{cold_next=true;short_timeouts+=1;}
                            }
                        }
                    },
                    None=>{
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert!(!read);
                        assert!(h.vm_continuation.is_none());assert!(h.pending_feedback.is_none());
                        assert_eq!(h.last_return,Some(Value::U32((slot-invocation_start) as u32)));
                        invocation_start=slot;returns+=1;return_fees+=fee;
                    },
                    _=>panic!("unexpected timed polling action")
                }
                epoch_completed[epoch]=slot;
            }
            assert_eq!(credit,payment[..slot].iter().sum::<u64>());assert!(ready>=slot as u64);
            assert_eq!(registrations,wake_ready+wake_timeout+u64::from(wait.is_some()));
            assert_eq!(wait_fees,wait_ticks+rent_paid);
            if matches!(arm,3|5|6|7|8){assert_eq!(returns,0,"retry bound must not truncate this horizon");}
            if matches!(arm,5|6|7|8){assert!(offer_reads<=absent+ready+1);}
            let attributed=offer_read_fees+source_fees+version_fees+output_fees;
            assert!(attributed<=fees);let other_fees=fees-attributed;
            if arm==4{assert_eq!(short_timeouts,cold_regs+u64::from(cold_next));assert!(returns<=cold_regs);}
            assert!(absent_fees+return_fees+register_fees+wait_fees<=fees);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            assert!(!w.state.objects.keys().any(|k|k.starts_with("/self/table-artifact/")));
            for j in 0..24usize{
                let nonce=vec![(j+1) as u8;16];
                let key=format!("/self/artifact-result/{}",nonce.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(""));
                if j<slot{let mut out=nonce;out.extend(value(((j as u32*7+11)%rows) as u8,generation(j)));assert_eq!(w.state.objects[&key].bytes,out);}
                else{assert!(!w.state.objects.contains_key(&key));}
            }
            let csv=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            let completed_csv=epoch_completed.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            if arms.len()>1||arms==[5]{
                println!("S29_BOUNDED_WAIT arm={arm} grant={grant} rows={rows} tape={tape} arrival={arrival} price={price} price_order={price_order} endowment_A={endowment} ordered={ordered} root_hash={hash} root_B={root_bytes} completed={slot} step={} gas_stop={gas_stop} failed_kind={failed_kind} failure_block={failure_block} failure_pc={failure_pc} failure_epoch={failure_epoch} failure_action={failure_action} failure_before_A={failure_before} failure_after_A={failure_after} failed_fee_A={failed_fee} offer_reads={offer_reads} offer_read_fees_A={offer_read_fees} version_fees_A={version_fees} source_fees_A={source_fees} output_fees_A={output_fees} other_fees_A={other_fees} first={first:?} last={last:?} latency_ticks={latency} absent={absent} absent_fees_A={absent_fees} ready={ready} returns={returns} return_fees_A={return_fees} registrations={registrations} cold_regs={cold_regs} promotions={promotions} short_timeouts={short_timeouts} register_fees_A={register_fees} wait_ticks={wait_ticks} wake_ready={wake_ready} wake_timeout={wake_timeout} wait_fees_A={wait_fees} rent_paid_A={rent_paid} residency_Bticks={residency} rent_remainder={rent_remainder} source_reads={source_reads} version_reads={version_reads} post_complete_A={post_complete} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_start_A={} epoch_min_A={} epoch_completed={completed_csv} replay=true",
                    w.state.step,csv(epoch_fees),csv(epoch_credit),csv(epoch_end),csv(epoch_start),
                    epoch_min.iter().map(|x|if *x==u64::MAX{"NA".into()}else{x.to_string()}).collect::<Vec<String>>().join(","));
            }else{
            println!("S29_TIMED_POLL rows={rows} tape={tape} arrival={arrival} price={price} ordered={ordered} root_hash={hash} completed={slot} step={} gas_stop={gas_stop} failed_fee_A={failed_fee} first={first:?} last={last:?} latency_ticks={latency} absent={absent} absent_fees_A={absent_fees} ready={ready} returns={returns} return_fees_A={return_fees} source_reads={source_reads} version_reads={version_reads} post_complete_A={post_complete} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_completed={completed_csv} replay=true",
                w.state.step,csv(epoch_fees),csv(epoch_credit),csv(epoch_end));
            }
        }
        }
        }
        }
        }
        }
        }
        }
    }
