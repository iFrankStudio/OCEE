
    // Durability ablation: retain the actual ordered bytes in continuation,
    // rather than writing and reading the version-bound owned object.
    fn volatile_table_root(rows:u32,cutoff:Option<u32>)->Program{
        let i=|id,op|Instruction{id,op};
        let mut p=if let Some(c)=cutoff{staged_table_root(rows,c)}else{refreshing_table_root(2,rows,24)};
        let f=&mut p.functions[0];
        let name=if cutoff.is_some(){"stage_construct"}else{"table_prepare"};
        let b=f.blocks.iter_mut().find(|b|b.id==name).unwrap();
        let pos=b.instructions.iter().position(|x|x.id==14).unwrap();
        b.instructions.truncate(pos+1);
        b.terminator=Terminator::Jump{target:"read_query".into(),args:vec![93,14,90]};
        f.blocks.retain(|b|!matches!(b.id.as_str(),"artifact_written"|"artifact_read"|"artifact_shape"|"artifact_binding"|"artifact_load"));
        p.validate().expect("volatile ordered table");p
    }


    // A paid readiness probe precedes each ordinary lookup. Absence is a
    // normal invocation return; no future arrival schedule is an input.
    fn timed_poll_table_root(rows:u32,ordered:bool)->Program{
        let mut p=if ordered{volatile_table_root(rows,None)}else{refreshing_table_root(0,rows,24)};
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        let mut version=b.clone();version.id="poll_version".into();
        let ctx=b.params.clone();
        b.instructions=vec![i(10,literal(OFFER.as_bytes()))];
        b.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"poll_status".into(),next_args:vec![93,91,90]};
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        f.blocks.extend([version,Block{id:"poll_status".into(),params:fb,
            instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(18)),i(12,Op::EqU32(10,11))],
            terminator:Terminator::Branch{condition:12,if_true:"poll_version".into(),true_args:vec![93,91,90],
                if_false:"end".into(),false_args:vec![93,91,90]}}]);
        p.validate().expect("paid readiness polling");p
    }


    // B21b: the absent branch only. Both wait arms share identical graph
    // structure; only the three literal arguments differ. The old end
    // returns the count and discards binding/table, so only count is live.
    fn bounded_wait_table_root(rows:u32,ordered:bool,arm:u32)->Program{
        assert!(matches!(arm,1|2|3|4));
        let mut p=timed_poll_table_root(rows,ordered);
        let f=&mut p.functions[0];
        let b=f.blocks.iter_mut().find(|b|b.id=="poll_status").unwrap();
        if let Terminator::Branch{if_false,false_args,..}=&mut b.terminator{
            *if_false="poll_wait".into();*false_args=if arm>=3{vec![93,91,90]}else{vec![90]};
        }else{panic!("poll status");}
        let (mode,key,duration)=if arm==1{(0,b"".as_slice(),8)}else{(1,OFFER.as_bytes(),if arm==4{16}else{64})};
        // B22 retains binding and table while waiting, then rechecks
        // readiness and actual version via the existing bounded header.
        // The retry consumes a loop entry, not a paid-query count.
        let ctx=if arm>=3{
            let h=f.blocks.iter_mut().find(|b|b.id=="header").unwrap();
            if let Terminator::RepeatBounded{limit,..}=&mut h.terminator{*limit=256;}
            else{panic!("bounded retry header");}
            vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}]
        }else{vec![Param{id:90,ty:Type::U32}]};
        let forwarded=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        let mut resumed=ctx.clone();resumed.push(Param{id:2,ty:Type::Bytes});
        f.blocks.extend([
            Block{id:"poll_wait".into(),params:ctx,
                instructions:vec![Instruction{id:10,op:Op::ConstU32(mode)},
                    Instruction{id:11,op:literal(key)},Instruction{id:12,op:Op::ConstU32(duration)}],
                terminator:Terminator::Yield{call:WorldCall::WaitLocal,args:vec![10,11,12],
                    next:"poll_wait_return".into(),next_args:forwarded.clone()}},
            Block{id:"poll_wait_return".into(),params:resumed,
                instructions:if arm==4{vec![
                    Instruction{id:10,op:literal(b"payload")},
                    Instruction{id:11,op:Op::JsonFieldBytes(2,10)},
                    Instruction{id:12,op:literal(&[1])},
                    Instruction{id:13,op:Op::EqBytes(11,12)}
                ]}else{vec![]},terminator:if arm==4{
                    Terminator::Branch{condition:13,if_true:"header".into(),true_args:forwarded,
                        if_false:"poll_wait_cold".into(),false_args:vec![90]}
                }else if arm==3{
                    Terminator::Jump{target:"header".into(),args:forwarded}
                }else{Terminator::Return{value:90}}}
        ]);
        // B23: only an actual timeout discards the cached data. A second
        // bounded conditional wait retains just the count, then returns.
        if arm==4{
            f.blocks.extend([
                Block{id:"poll_wait_cold".into(),params:vec![Param{id:90,ty:Type::U32}],
                    instructions:vec![Instruction{id:10,op:Op::ConstU32(1)},
                        Instruction{id:11,op:literal(OFFER.as_bytes())},
                        Instruction{id:12,op:Op::ConstU32(64)}],
                    terminator:Terminator::Yield{call:WorldCall::WaitLocal,args:vec![10,11,12],
                        next:"poll_wait_cold_return".into(),next_args:vec![90]}},
                Block{id:"poll_wait_cold_return".into(),params:vec![Param{id:90,ty:Type::U32},Param{id:2,ty:Type::Bytes}],
                    instructions:vec![],terminator:Terminator::Return{value:90}}
            ]);
        }
        p.validate().expect("bounded wait absent branch");p
    }


    // B25: reuse the actual binary readiness response, not a guessed nonce
    // or a version oracle. Carry it through the normal paid version/source
    // path. The timed buyer leaves its head unchanged until settlement or
    // deadline; final write validation is still the ordinary kernel contract.
    fn fused_offer_wait_root(rows:u32,ordered:bool)->Program{
        let mut p=bounded_wait_table_root(rows,ordered,3);
        let f=&mut p.functions[0];
        let carries=|id:&str|matches!(id,"poll_version"|"check_version"|"bind_version"|
            "source_start"|"table_status"|"table_length"|"table_prepare"|"read_query");
        for b in &mut f.blocks{
            let carry=carries(&b.id);
            if carry{b.params.insert(0,Param{id:96,ty:Type::Bytes});}
            if b.id=="read_query"{
                b.instructions.clear();
                b.terminator=Terminator::Jump{target:"status".into(),args:vec![93,91,90,96]};
                continue;
            }
            let source=if carry{96}else if b.id=="poll_status"{2}else{u32::MAX};
            let forward=|target:&str,args:&mut Vec<u32>|{
                if carries(target){
                    assert_ne!(source,u32::MAX,"unbound actual offer edge");
                    args.insert(0,source);
                }
            };
            match &mut b.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);
                },
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    forward(body,body_args);forward(done,done_args);
                },
                Terminator::Return{..}=>{},
                _=>panic!("unexpected fixed root terminator")
            }
        }
        p.validate().expect("actual readiness response forwarded through version validation");p
    }


    // B27b: no reorder or fixture permutation inference. The contract
    // supplies fixed 32-byte rows, 29-byte values and unique tags. A
    // missing search returns MAX; slicing the whole row at that offset
    // fails deterministically rather than wrapping an offset into a hit.
    fn strided_offer_wait_root(rows:u32)->Program{
        let mut p=fused_offer_wait_root(rows,false);
        let b=p.functions[0].blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let i=|id,op|Instruction{id,op};
        b.instructions=vec![
            i(10,Op::ConstU32(0)),i(11,Op::ByteAt(41,10)),
            i(12,Op::ConstU32(32)),i(13,Op::ConstU32(rows)),
            i(14,Op::FindByteStrided(91,10,12,13,11)),
            i(15,Op::Slice(91,14,12)),i(16,Op::ConstU32(3)),i(17,Op::ConstU32(29)),
            i(42,Op::Slice(15,16,17))
        ];
        p.validate().expect("bounded fixed-width byte search");p
    }


    // B28: version-local paid-query count, not an arrival prediction.
    // Mode 7 promotes on the fifth actual request of the same version;
    // mode 8 is a same-graph never-promote sham (cutoff 25 > all demand).
    fn staged_strided_wait_root(rows:u32,cutoff:u32)->Program{
        let mut p=strided_offer_wait_root(rows);
        let ordered=fused_offer_wait_root(rows,true);
        let ordered_ops=ordered.functions[0].blocks.iter().find(|b|b.id=="hash").unwrap().instructions.clone();
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        for b in &mut f.blocks{
            if b.id=="entry"{
                b.instructions.extend([i(97,Op::ConstU32(0)),i(98,Op::ConstBool(false))]);
            }else{
                b.params.splice(0..0,[Param{id:97,ty:Type::U32},Param{id:98,ty:Type::Bool}]);
            }
            let state=if b.id=="bind_version"{
                b.instructions.extend([i(99,Op::ConstU32(0)),i(100,Op::ConstBool(false))]);[99,100]
            }else if b.id=="advance"{
                b.instructions.extend([i(99,Op::ConstU32(1)),i(100,Op::Add(97,99))]);[100,98]
            }else{[97,98]};
            let forward=|args:&mut Vec<u32>|{args.splice(0..0,state);};
            match &mut b.terminator{
                Terminator::Jump{args,..}=>forward(args),
                Terminator::Branch{true_args,false_args,..}=>{forward(true_args);forward(false_args);},
                Terminator::Yield{next_args,..}=>forward(next_args),
                Terminator::RepeatBounded{body_args,done_args,..}=>{forward(body_args);forward(done_args);},
                Terminator::Return{..}=>{},
                _=>panic!("unexpected fixed root")
            }
        }
        let b=f.blocks.iter_mut().find(|b|b.id=="hash").unwrap();
        let mut raw=b.clone();raw.id="stage_raw".into();
        let mut sorted=b.clone();sorted.id="stage_ordered".into();sorted.instructions=ordered_ops;
        let ctx=b.params.clone();let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
        b.instructions.clear();
        b.terminator=Terminator::Branch{condition:98,if_true:"stage_ordered".into(),true_args:args.clone(),
            if_false:"stage_count".into(),false_args:args.clone()};
        let mut promoted=args.clone();
        *promoted.iter_mut().find(|v|**v==98).unwrap()=101;
        *promoted.iter_mut().find(|v|**v==91).unwrap()=102;
        f.blocks.extend([raw,sorted,
            Block{id:"stage_count".into(),params:ctx.clone(),instructions:vec![
                i(10,Op::ConstU32(cutoff)),i(11,Op::EqU32(97,10))],
                terminator:Terminator::Branch{condition:11,if_true:"stage_promote".into(),true_args:args.clone(),
                    if_false:"stage_raw".into(),false_args:args}},
            Block{id:"stage_promote".into(),params:ctx,instructions:vec![
                i(10,literal(&(0..rows as u8).collect::<Vec<_>>())),
                i(102,Op::TlvReorder(91,10)),i(101,Op::ConstBool(true))],
                terminator:Terminator::Jump{target:"stage_ordered".into(),args:promoted}}
        ]);
        p.validate().expect("version-local staged representation");p
    }

    // B30b: same paid menu/parse/compare graph, only the selection
    // literal differs. The FIFO strong control has no menu overhead.
    fn menu_choice_wait_root(rows:u32,mode:u32)->Program{
        assert!(matches!(mode,1|2));
        let mut p=fused_offer_wait_root(rows,true);
        let f=&mut p.functions[0];let i=|id,op|Instruction{id,op};
        let b=f.blocks.iter_mut().find(|b|b.id=="read").unwrap();
        b.instructions=vec![i(10,literal(b"/sys/table-ready-menu"))];
        let b=f.blocks.iter_mut().find(|b|b.id=="poll_status").unwrap();
        let ctx=vec![Param{id:93,ty:Type::Bytes},Param{id:91,ty:Type::Bytes},Param{id:90,ty:Type::U32}];
        let mut fb=ctx.clone();fb.push(Param{id:2,ty:Type::Bytes});
        b.instructions=vec![i(10,Op::Len(2)),i(11,Op::ConstU32(48)),i(12,Op::EqU32(10,11))];
        b.terminator=Terminator::Branch{condition:12,if_true:"menu_compare".into(),true_args:vec![93,91,90,2],
            if_false:"menu_single_check".into(),false_args:vec![93,91,90,2]};
        f.blocks.extend([
            Block{id:"menu_single_check".into(),params:fb.clone(),
                instructions:vec![i(10,Op::Len(2)),i(11,Op::ConstU32(29)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"menu_first".into(),true_args:vec![93,91,90,2],
                    if_false:"poll_wait".into(),false_args:vec![93,91,90]}},
            Block{id:"menu_compare".into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(27)),i(11,Op::ByteAt(2,10)),
                i(12,Op::ConstU32(28)),i(13,Op::ByteAt(2,12)),
                i(14,Op::ConstU32(46)),i(15,Op::ByteAt(2,14)),
                i(16,Op::ConstU32(47)),i(17,Op::ByteAt(2,16)),
                // Unsigned comparison of u16 prices: sign of wrapping
                // subtraction, safe since both are at most 65535.
                i(18,Op::ConstU32(256)),i(19,Op::ConstU32(0)),
                i(20,Op::Sub(19,13)),i(21,Op::Sub(19,17)),
                // Form high-byte*256 using eight doublings.
                i(22,Op::Add(13,13)),i(23,Op::Add(22,22)),i(24,Op::Add(23,23)),i(25,Op::Add(24,24)),
                i(26,Op::Add(25,25)),i(27,Op::Add(26,26)),i(28,Op::Add(27,27)),i(29,Op::Add(28,28)),
                i(30,Op::Add(17,17)),i(31,Op::Add(30,30)),i(32,Op::Add(31,31)),i(33,Op::Add(32,32)),
                i(34,Op::Add(33,33)),i(35,Op::Add(34,34)),i(36,Op::Add(35,35)),i(37,Op::Add(36,36)),
                i(38,Op::Add(11,29)),i(39,Op::Add(15,37)),i(40,Op::Sub(38,39)),
                i(43,Op::ConstU32(2147483648)),i(44,Op::Div(40,43)),
                i(45,Op::ConstU32(if mode==2{1}else{2})),i(46,Op::EqU32(44,45))],
                terminator:Terminator::Branch{condition:46,if_true:"menu_second".into(),true_args:vec![93,91,90,2],
                    if_false:"menu_first".into(),false_args:vec![93,91,90,2]}}
        ]);
        for (name,offset) in [("menu_first",10),("menu_second",29)]{
            f.blocks.push(Block{id:name.into(),params:fb.clone(),instructions:vec![
                i(10,Op::ConstU32(offset)),i(11,Op::ConstU32(17)),i(12,Op::Slice(2,10,11)),
                i(13,literal(&[0])),i(96,Op::Concat(13,12))],
                terminator:Terminator::Jump{target:"poll_version".into(),args:vec![96,93,91,90]}});
        }
        // The unused constants above are deliberately not charged for
        // either graph; retain only work required for the comparison.
        let b=f.blocks.iter_mut().find(|b|b.id=="menu_compare").unwrap();
        b.instructions.retain(|ins|!matches!(ins.id,18|19|20|21));
        p.validate().expect("paid current menu decision");p
    }

    #[test]
    fn s29_ready_choice_production_native(){
        ready_choice_matrix(&["JITTER","CLUSTER"],&[160,200],&[1500],&["ALTERNATING"]);
    }

    // B31 mechanism challenge: only the first simultaneous pair differs.
    // Extreme payment contrast and lower startup are explicit external
    // counterfactuals; no new root, fee, grant renewal or parameter sweep.
    #[test]
    fn s29_ready_choice_liquidity_cliff_native(){
        ready_choice_matrix(&["CLUSTER"],&[200],&[1200,1500],&["FIRST_LOW","FIRST_HIGH"]);
    }

    fn ready_choice_matrix(arrivals:&[&str],means:&[u64],grants:&[u64],price_orders:&[&str]){
        const MENU:&str="/sys/table-ready-menu";
        for rows in [16u32,64]{
        for tape in ["STABLE","IRREGULAR"]{
        for &arrival in arrivals{
        for &mean in means{
        for &grant in grants{
        for &price_order in price_orders{
        for mode in 0..3u32{
            let generation=|j:usize|if tape=="STABLE"{0}else{[3usize,8,14,19,22].iter().filter(|&&cut|j>=cut).count() as u64};
            let value=|tag:u8,g:u64|(0..29u8).map(|j|tag.wrapping_mul(17).wrapping_add(j.wrapping_mul(31)).wrapping_add((g as u8).wrapping_mul(13))).collect::<Vec<_>>();
            let table=|g:u64,ordered:bool|(0..rows).flat_map(|j|{
                let tag=if ordered{j as u8}else{((j*5+3+g as u32)%rows) as u8};
                let mut v=vec![tag,0,29];v.extend(value(tag,g));v
            }).collect::<Vec<_>>();
            let releases=if arrival=="JITTER"{vec![7,15,48,53,80,99,111,146,151,174,208,219,236,270,273,310,328,341,374,392,407,436,455,487]}
                else{vec![11,11,11,31,31,75,75,75,75,149,149,149,170,170,238,238,238,307,307,307,360,430,430,480]};
            let payment=(0..24usize).map(|j|match price_order{
                "ALTERNATING"=>if j%2==0{mean-80}else{mean+80},
                "FIRST_LOW"=>match j{0=>1,1=>2*mean-1,_=>mean},
                "FIRST_HIGH"=>match j{0=>2*mean-1,1=>1,_=>mean},
                _=>panic!("unfrozen payment order")
            }).collect::<Vec<_>>();
            let tag=|j:usize|((j as u32*7+11)%rows) as u8;
            let offer=|j:usize|{let mut b=vec![(j+1) as u8;16];b.push(tag(j));b};
            let key_for=|j:usize|format!("/self/artifact-result/{}",format!("{:02x}",j+1).repeat(16));
            let output=|j:usize|{let mut b=vec![(j+1) as u8;16];b.extend(value(tag(j),generation(j)));b};
            let sources=(0..=generation(23)).map(|g|TableSource{version:7+g,bytes:table(g,false)}).collect();
            let demands=(0..24usize).map(|j|TableDemand{nonce:[(j+1) as u8;16],tag:tag(j),version:7+generation(j),price:payment[j]}).collect();
            let endowment=24*mean;assert_eq!(payment.iter().sum::<u64>(),endowment);
            let p=if mode==0{fused_offer_wait_root(rows,true)}else{menu_choice_wait_root(rows,mode)};
            let hash=p.content_hash().unwrap();let raw=p.canonical_bytes();let root_b=raw.len();
            let cfg=Config{seed:129,epoch_length:128,a_gas_per_epoch:grant,..Config::default()};
            let mut w=World::with_choice_table_escrow(cfg,sources,demands,endowment,releases.clone()).unwrap();
            assert_eq!(w.tick(None).code,Code::Ok);
            for (key,bytes) in [(format!("/self/versions/{hash}"),raw),("/self/active".into(),hash.as_bytes().to_vec())]{
                assert_eq!(w.tick(Some(Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None})).code,Code::Ok);
            }
            let setup=w.audit.iter().map(|a|a.result.gas_charged+a.result.vm_gas_charged).sum::<u64>();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=setup;let mut quota=grant-setup;let mut earned=0u64;let mut expired=0u64;let mut credit=0u64;
            let mut paid=vec![false;24];let mut sequence=vec![];let mut selected:Option<usize>=None;let mut cached_generation=None;
            let mut first_pair_trace=vec![];let mut first_pair_min=quota+earned;
            let mut settle_before=vec![];let mut settle_after=vec![];let mut settlement_steps=vec![];
            let mut epoch_min=[u64::MAX;4];epoch_min[0]=quota+earned;
            let mut gas_stop=false;let mut fail_block=String::from("none");let mut fail_pc=0;let mut fail_before=0;
            let mut menu_reads=0u64;let mut menu_fees=0u64;let mut two=0u64;let mut opportunities=0u64;let mut selections=0u64;let mut second_paid=0u64;
            let mut source_reads=0u64;let mut version_reads=0u64;let mut latency=0u64;let mut absent=0u64;
            let mut wait:Option<(u64,u64)>=None;let mut wait_ticks=0u64;let mut registrations=0u64;let mut rent_paid=0u64;let mut remainder=0u64;let mut residency=0u64;
            let mut epoch_fees=[0u64;4];epoch_fees[0]=setup;let mut epoch_credit=[0u64;4];let mut epoch_earned=[0u64;4];let mut epoch_count=[0usize;4];
            while w.state.step<512{
                let k=w.state.step;let ep=(k/128) as usize;if k==128{expired=quota;quota=0;}let before=quota+earned;
                // Independent menu oracle based only on actual settlements
                // and the frozen external arrival/version tapes.
                let eligible=if let Some(head)=paid.iter().position(|v|!*v){
                    (head..24).take_while(|&j|generation(j)==generation(head)).filter(|&j|!paid[j]&&k>=releases[j]).take(2).collect::<Vec<_>>()
                }else{vec![]};
                let pre=&w.state.organisms[&ORGANISM_ID];
                assert_eq!(pre.local_wait.is_some(),wait.is_some());
                let footprint=if wait.is_some(){
                    let c=pre.vm_continuation.as_ref().unwrap();assert!(c.registers.is_empty()&&pre.pending_feedback.is_none()&&pre.last_return.is_none());
                    let (binding,bytes)=if let Some(g)=cached_generation{let mut b=vec![0];b.extend_from_slice(&(7+g as u64).to_le_bytes());(b,table(g,true))}else{(vec![],vec![])};
                    let n=(binding.len()+bytes.len()) as u64+4+52+OFFER.len() as u64;
                    assert_eq!(c.awaiting.as_ref().unwrap().forwarded,vec![Value::Bytes(binding),Value::Bytes(bytes),Value::U32(sequence.len() as u32)]);
                    n
                }else{0};
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;credit+=r.a_credited;epoch_fees[ep]+=fee;epoch_credit[ep]+=r.a_credited;
                let debit=fee.min(quota);quota-=debit;earned=earned.checked_sub(fee-debit).unwrap()+r.a_credited;
                let e=w.state.table_escrow.as_ref().unwrap();
                assert_eq!(e.earned_a,Some(earned));assert_eq!(e.remaining_a,endowment-credit);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,quota+earned);assert_eq!(grant+credit,fees+expired+quota+earned);
                if wait.is_some()&&r.code==Code::Ok{
                    let units=footprint*64+remainder;let rent=units/(1024*128);remainder=units%(1024*128);rent_paid+=rent;residency+=footprint;wait_ticks+=1;
                    assert_eq!(r.gas_charged,1+rent);assert_eq!(r.vm_gas_charged,0);
                }
                assert_eq!(e.idle_rent.unwrap().paid_a,rent_paid);assert_eq!(e.idle_rent.unwrap().remainder,remainder);
                epoch_earned[ep]=earned;
                epoch_min[ep]=epoch_min[ep].min(before).min(quota+earned);
                if sequence.len()<2{first_pair_min=first_pair_min.min(before).min(quota+earned);}
                let h=&w.state.organisms[&ORGANISM_ID];
                let action=&w.audit.last().unwrap().action;
                if matches!(action,Some(Action::Read{key,..}) if key==MENU){menu_reads+=1;menu_fees+=fee;}
                if r.code==Code::Gas{
                    assert_eq!(r.a_credited,0);gas_stop=true;fail_before=before;
                    if let Some(c)=&h.vm_continuation{fail_block=c.block.clone();fail_pc=c.pc;}
                    epoch_count[ep]=sequence.len();break;
                }
                match action{
                    Some(Action::Read{key,..}) if key==OFFER||key==MENU=>{
                        assert!(selected.is_none()&&wait.is_none());assert_eq!(r.a_credited,0);
                        assert_eq!(key==MENU,mode!=0);
                        if key==MENU{assert_eq!(r.gas_charged,2);}
                        if eligible.is_empty(){assert_eq!(r.code,Code::NotFound);assert!(!w.state.objects.contains_key(OFFER));absent+=1;}
                        else{
                            assert_eq!(r.code,Code::Ok);
                            let j=eligible[0];
                            if mode==0{assert_eq!(r.payload,offer(j));}
                            else{
                                let mut expected=(7+generation(j)).to_le_bytes().to_vec();expected.push(eligible.len() as u8);
                                for &n in &eligible{expected.extend(offer(n));expected.extend_from_slice(&(payment[n] as u16).to_le_bytes());}
                                assert_eq!(r.payload,expected);
                            }
                            assert_eq!(h.pending_feedback.as_ref().unwrap(),&r.binary_read_feedback());
                            if eligible.len()==2{two+=1;if payment[eligible[1]]>payment[j]{opportunities+=1;}}
                            let n=if mode==2&&eligible.len()==2&&payment[eligible[1]]>payment[j]{selections+=1;eligible[1]}else{j};
                            selected=Some(n);
                        }
                    },
                    Some(Action::Read{key,..}) if key==TABLE_VERSION||key=="/public/E001/compose"=>{
                        let j=selected.expect("observed request");assert!(eligible.contains(&j));assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);
                        let mut b=vec![0];b.extend(offer(j));
                        assert_eq!(h.vm_continuation.as_ref().unwrap().awaiting.as_ref().unwrap().forwarded.first(),Some(&Value::Bytes(b)));
                        if key==TABLE_VERSION{assert_eq!(r.payload,(7+generation(j)).to_le_bytes());version_reads+=1;}
                        else{assert_eq!(r.payload,table(generation(j),false));source_reads+=1;}
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        let j=selected.take().expect("real observed request");assert!(eligible.contains(&j)&&!paid[j]);assert_eq!(r.code,Code::Ok);
                        assert_eq!(key,&key_for(j));assert_eq!(bytes,&output(j));assert_eq!(*expected_version,None);
                        assert_eq!(w.state.objects[key].bytes,*bytes);assert_eq!(r.a_credited,payment[j]);
                        assert!(!w.state.objects.contains_key(OFFER));if j!=eligible[0]{second_paid+=1;}
                        if sequence.len()<2{first_pair_trace.push(format!("{j}:{k}:{before}:{}:{}",payment[j],quota+earned));}
                        settle_before.push(before);settle_after.push(quota+earned);settlement_steps.push(k);
                        cached_generation=Some(generation(j));paid[j]=true;sequence.push(j);latency+=k-releases[j];
                    },
                    Some(Action::WaitLocal{mode,key,duration,..})=>{
                        assert!(selected.is_none()&&wait.is_none());assert_eq!((*mode,key.as_str(),*duration),(1,OFFER,64));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.gas_charged,2);assert_eq!(r.a_credited,0);
                        assert!(h.local_wait.is_some());wait=Some((k,k+64));registrations+=1;
                    },
                    None if wait.is_some()=>{
                        let (start,expires)=wait.unwrap();assert!(k>start);
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);assert_eq!(w.state.objects.contains_key(OFFER),!eligible.is_empty());
                        let reason=if !eligible.is_empty(){1}else if k>=expires{0}else{2};assert_eq!(r.payload,vec![reason]);
                        if reason!=2{wait=None;assert!(h.local_wait.is_none());}
                        else{assert!(h.local_wait.is_some());}
                    },
                    _=>panic!("unexpected choice root action")
                }
                epoch_count[ep]=sequence.len();
            }
            assert_eq!(credit,sequence.iter().map(|&j|payment[j]).sum::<u64>());
            assert_eq!(paid.iter().filter(|&&v|v).count(),sequence.len());
            if mode!=2{assert_eq!(sequence,(0..sequence.len()).collect::<Vec<_>>());assert_eq!(second_paid,0);}
            assert!(second_paid<=selections);assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            for j in 0..24{if paid[j]{assert_eq!(w.state.objects[&key_for(j)].bytes,output(j));}
                else{assert!(!w.state.objects.contains_key(&key_for(j)));}}
            let csv=|a:[u64;4]|a.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
            println!("S29_READY_CHOICE mode={mode} grant={grant} price_order={price_order} rows={rows} tape={tape} arrival={arrival} mean={mean} root_hash={hash} root_B={root_b} completed={} step={} gas_stop={gas_stop} fail_block={fail_block} fail_pc={fail_pc} fail_before_A={fail_before} sequence={} menu_reads={menu_reads} menu_fees_A={menu_fees} two={two} opportunities={opportunities} selections={selections} second_paid={second_paid} source_reads={source_reads} version_reads={version_reads} absent={absent} registrations={registrations} wait_ticks={wait_ticks} residency_Bticks={residency} rent_A={rent_paid} latency_ticks={latency} setup_A={setup} lifecycle_A={fees} credit_A={credit} expired_A={expired} earned_A={earned} quota_A={quota} payer_A={} epoch_fees_A={} epoch_credit_A={} epoch_earned_A={} epoch_completed={} epoch_min_A={} first_pair_min_A={first_pair_min} first_pair_trace={} settle_before_A={} settle_after_A={} settlement_steps={} replay=true",
                sequence.len(),w.state.step,sequence.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),endowment-credit,csv(epoch_fees),csv(epoch_credit),csv(epoch_earned),epoch_count.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                epoch_min.iter().map(|x|if *x==u64::MAX{"NA".into()}else{x.to_string()}).collect::<Vec<_>>().join(","),
                first_pair_trace.join(","),settle_before.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                settle_after.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),
                settlement_steps.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","));
        }
        }
        }
        }
        }
        }
        }
    }
