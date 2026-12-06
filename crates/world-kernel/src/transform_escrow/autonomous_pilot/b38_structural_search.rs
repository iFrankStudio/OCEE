
    // B38c.1: bounded search over two possible data-flow edges, not
    // an oracle that tells the editor which source contains the digest.
    const B38_SEARCH_REG:&str="/self/tools/b38-structural-search";

    fn b38_search_old(layout:u32)->Program{
        assert!(matches!(layout,0|2|7));
        let mut p=earned_digest_tool(false);
        let i=|id,op|Instruction{id,op};
        let ins=&mut p.functions[0].blocks[0].instructions;
        ins[0].op=if layout==2{Op::Sha256(0)}else{literal(&[0x11;32])};
        ins.insert(1,i(7,if layout==7{Op::Sha256(0)}else{literal(&[0x22;32])}));
        p.validate().unwrap();p
    }

    fn b38_structural_search_root()->Program{
        let mut root=b38_calibration_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),
            true_args:args,if_false:"failed".into(),false_args:vec![]};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let read=|key,next:&str,args|Terminator::Yield{call:WorldCall::ReadBinary,args:vec![key],next:next.into(),next_args:args};
        // Context: original bytes, reference result, best fee/hash, ordinal.
        let ctx=||vec![b(80),b(81),u(82),b(83),u(90)];
        let args=||vec![80,81,82,83,90];
        let plus=|extra:Vec<Param>|{let mut p=ctx();p.extend(extra);p};
        let xa=|extra:Vec<u32>|{let mut a=args();a.extend(extra);a};
        let report=blocks.iter_mut().find(|b|b.id=="b38_report").unwrap();
        report.instructions=vec![i(10,literal(B38_SEARCH_REG.as_bytes()))];
        report.terminator=read(10,"b38_search_registry",vec![]);
        blocks.extend([
            block("b38_search_registry",vec![b(2)],status(),guard(12,"b38_search_old",vec![2])),
            block("b38_search_old",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(64)),
                i(60,Op::Slice(2,10,11)),i(12,literal(b"/self/versions/")),i(13,Op::Concat(12,60))],
                read(13,"b38_search_old_status",vec![60])),
            block("b38_search_old_status",vec![b(60),b(2)],status(),guard(12,"b38_search_reference",vec![60,2])),
            block("b38_search_reference",vec![b(60),b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::Len(2)),
                i(12,Op::Sub(11,10)),i(80,Op::Slice(2,10,12)),i(14,literal(&[0x35;128]))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![60,14],next:"b38_search_ref_status".into(),next_args:vec![80]}),
            block("b38_search_ref_status",vec![b(80),b(2)],ok(),guard(13,"b38_search_ref_decode",vec![80,2])),
            block("b38_search_ref_decode",vec![b(80),b(2)],vec![
                i(10,literal(b"payload")),i(81,Op::JsonFieldBytes(2,10)),i(11,literal(b"gas_charged")),
                i(82,Op::JsonFieldU32(2,11)),i(83,literal(b"")),i(90,Op::ConstU32(0))],
                Terminator::Jump{target:"b38_search_header".into(),args:args()}),
            block("b38_search_header",ctx(),vec![],Terminator::RepeatBounded{limit:2,body:"b38_search_mutate".into(),
                body_args:args(),done:"b38_search_finish".into(),done_args:vec![83]}),
            block("b38_search_mutate",ctx(),vec![
                // enumerate register 2 + 5*j; build a generic Slice op
                // from a computed decimal digit, not a candidate program.
                i(10,Op::Add(90,90)),i(11,Op::Add(10,10)),i(12,Op::Add(11,90)),
                i(13,Op::ConstU32(50)),i(14,Op::Add(12,13)),i(15,Op::PackByte(14)),
                i(16,literal(b"{\"Slice\":[")),i(17,literal(b",3,4]}")),i(18,Op::Concat(16,15)),i(19,Op::Concat(18,17)),
                i(20,literal(b"entry")),i(21,Op::ConstU32(5)),i(22,Op::RewriteOp(80,20,21,19)),
                i(23,literal(b"OCEE-PROGRAM-V1\0")),i(24,Op::Concat(23,22)),i(25,Op::Sha256(24)),i(61,Op::HexEncode(25)),
                i(26,literal(b"/self/versions/")),i(27,Op::Concat(26,61)),i(28,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![27,22,28],next:"b38_search_written".into(),next_args:xa(vec![61])}),
            block("b38_search_written",plus(vec![b(61),b(2)]),ok(),guard(13,"b38_search_trial",xa(vec![61]))),
            block("b38_search_trial",plus(vec![b(61)]),vec![i(10,literal(&[0x35;128]))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![61,10],next:"b38_search_trial_status".into(),next_args:xa(vec![61])}),
            block("b38_search_trial_status",plus(vec![b(61),b(2)]),ok(),guard(13,"b38_search_check",xa(vec![61,2]))),
            block("b38_search_check",plus(vec![b(61),b(2)]),vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),
                i(12,Op::EqBytes(11,81)),i(13,literal(b"gas_charged")),i(62,Op::JsonFieldU32(2,13))],
                Terminator::Branch{condition:12,if_true:"b38_search_cost".into(),true_args:xa(vec![61,62]),
                    if_false:"b38_search_next".into(),false_args:args()}),
            block("b38_search_cost",plus(vec![b(61),u(62)]),vec![i(10,Op::Sub(62,82)),i(11,Op::ConstU32(0x80000000)),
                i(12,Op::And(10,11)),i(13,Op::EqU32(11,12))],
                Terminator::Branch{condition:13,if_true:"b38_search_next".into(),true_args:vec![80,81,62,61,90],
                    if_false:"b38_search_next".into(),false_args:args()}),
            block("b38_search_next",ctx(),vec![i(10,Op::ConstU32(1)),i(91,Op::Add(90,10))],
                Terminator::Jump{target:"b38_search_header".into(),args:vec![80,81,82,83,91]}),
            block("b38_search_finish",vec![b(83)],vec![i(10,Op::Len(83)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                Terminator::Branch{condition:12,if_true:"b38_search_use".into(),true_args:vec![],
                    if_false:"b38_search_adopt".into(),false_args:vec![83]}),
            block("b38_search_adopt",vec![b(83)],vec![i(10,literal(B38_SEARCH_REG.as_bytes())),i(11,Op::ConstU32(0))],
                Terminator::Yield{call:WorldCall::Write,args:vec![10,83,11],next:"b38_search_adopted".into(),next_args:vec![]}),
            block("b38_search_adopted",vec![b(2)],ok(),guard(13,"b38_search_use",vec![])),
            block("b38_search_use",vec![],vec![i(10,literal(B38_SEARCH_REG.as_bytes()))],read(10,"b38_search_use_status",vec![])),
            block("b38_search_use_status",vec![b(2)],status(),guard(12,"b38_search_use_exec",vec![2])),
            block("b38_search_use_exec",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(64)),i(60,Op::Slice(2,10,11)),
                i(14,literal(&[0x73;128]))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![60,14],next:"b38_search_use_ok".into(),next_args:vec![]}),
            block("b38_search_use_ok",vec![b(2)],ok(),guard(13,"b38_search_return",vec![2])),
            block("b38_search_return",vec![b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10))],
                Terminator::Return{value:11})
        ]);
        root.validate().expect("B38 measured bounded data-flow search");root
    }

    // B38c.2: a sample-alias edge matches the first real reference
    // but is stale on other inputs. Never inject the correct edge.
    fn b38_alias_search_old(layout:u32)->Program{
        assert!(matches!(layout,8|9|10));
        let mut p=b38_search_old(if layout==8{7}else if layout==9{2}else{0});
        let stale=Sha256::digest([0x35;128]);
        for inst in &mut p.functions[0].blocks[0].instructions{
            if (inst.id==2&&layout!=9)||(inst.id==7&&layout!=8){
                inst.op=literal(&stale);
            }
        }
        p.validate().unwrap();p
    }

    fn b38_alias_search_root(multi:bool)->Program{
        let mut root=b38_structural_search_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let ctx=||vec![b(80),b(81),u(82),b(83),u(90),b(61),u(62)];
        let args=||vec![80,81,82,83,90,61,62];
        let plus=|x:Vec<Param>|{let mut p=ctx();p.extend(x);p};
        let xa=|x:Vec<u32>|{let mut a=args();a.extend(x);a};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let guard=|condition,target:&str,args|Terminator::Branch{condition,if_true:target.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let check=blocks.iter_mut().find(|b|b.id=="b38_search_check").unwrap();
        if let Terminator::Branch{if_true,..}=&mut check.terminator{*if_true="b38_alias_gate".into();}
        else{panic!("search result gate");}
        let final_exec=blocks.iter_mut().find(|b|b.id=="b38_search_use_exec").unwrap();
        final_exec.instructions.iter_mut().find(|i|i.id==14).unwrap().op=literal(&[0xa9;128]);
        blocks.extend([
            Block{id:"b38_alias_gate".into(),params:ctx(),instructions:vec![i(10,Op::ConstBool(multi))],
                terminator:Terminator::Branch{condition:10,if_true:"b38_alias_ref".into(),true_args:args(),
                    if_false:"b38_search_cost".into(),false_args:args()}},
            Block{id:"b38_alias_ref".into(),params:ctx(),instructions:vec![
                i(10,literal(b"OCEE-PROGRAM-V1\0")),i(11,Op::Concat(10,80)),i(12,Op::Sha256(11)),
                i(60,Op::HexEncode(12)),i(14,literal(&[0x73;128]))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![60,14],next:"b38_alias_ref_ok".into(),next_args:args()}},
            Block{id:"b38_alias_ref_ok".into(),params:plus(vec![b(2)]),instructions:ok(),
                terminator:guard(13,"b38_alias_trial",xa(vec![2]))},
            Block{id:"b38_alias_trial".into(),params:plus(vec![b(2)]),instructions:vec![
                i(10,literal(b"payload")),i(64,Op::JsonFieldBytes(2,10)),i(14,literal(&[0x73;128]))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![61,14],next:"b38_alias_trial_ok".into(),next_args:xa(vec![64])}},
            Block{id:"b38_alias_trial_ok".into(),params:plus(vec![b(64),b(2)]),instructions:ok(),
                terminator:guard(13,"b38_alias_check",xa(vec![64,2]))},
            Block{id:"b38_alias_check".into(),params:plus(vec![b(64),b(2)]),instructions:vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,Op::EqBytes(11,64))],
                terminator:Terminator::Branch{condition:12,if_true:"b38_search_cost".into(),true_args:args(),
                    if_false:"b38_search_next".into(),false_args:vec![80,81,82,83,90]}}
        ]);
        root.validate().expect("B38 two-sample structural search");root
    }

    // B38c.3: cache the actual reference within this immutable pure-tool
    // search and avoid testing a candidate that cannot win the strict fee
    // ordering. Keep the same two-sample acceptance rule for every winner.
    fn b38_economic_search_root()->Program{
        let mut root=b38_alias_search_root(true);
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};
        let cache=||Param{id:85,ty:Type::Bytes};
        let names=["b38_search_header","b38_search_mutate","b38_search_written","b38_search_trial",
            "b38_search_trial_status","b38_search_check","b38_search_cost","b38_search_next",
            "b38_alias_gate","b38_alias_ref","b38_alias_ref_ok","b38_alias_trial",
            "b38_alias_trial_ok","b38_alias_check"];
        let init=blocks.iter_mut().find(|b|b.id=="b38_search_ref_decode").unwrap();
        init.instructions.push(i(85,literal(b"")));
        if let Terminator::Jump{args,..}=&mut init.terminator{args.push(85);}else{panic!("search init");}
        // Capture the original parameter slot, not just its type.
        // An explicit branch to a feedback block already carries the
        // feedback bytes; a yield target gets them appended by the VM.
        let slots=blocks.iter().filter(|b|names.contains(&b.id.as_str()))
            .map(|b|(b.id.clone(),if b.params.last().is_some_and(|p|p.id==2){b.params.len()-1}else{b.params.len()}))
            .collect::<std::collections::BTreeMap<_,_>>();
        for b in blocks.iter_mut().filter(|b|names.contains(&b.id.as_str())){
            b.params.insert(slots[&b.id],cache());
            let forward=|target:&str,args:&mut Vec<u32>|{
                if let Some(&slot)=slots.get(target){
                    assert!(slot<=args.len(),"cache argument slot in {target}");
                    args.insert(slot,85);
                }
            };
            match &mut b.terminator{
                Terminator::Jump{target,args}=>forward(target,args),
                Terminator::Branch{if_true,true_args,if_false,false_args,..}=>{
                    forward(if_true,true_args);forward(if_false,false_args);},
                Terminator::Yield{next,next_args,..}=>forward(next,next_args),
                Terminator::RepeatBounded{body,body_args,done,done_args,..}=>{
                    forward(body,body_args);forward(done,done_args);},
                _=>panic!("search cache propagation")
            }
        }
        let gate=blocks.iter_mut().find(|b|b.id=="b38_alias_gate").unwrap();
        let params=gate.params.clone();
        let ctx=vec![80,81,82,83,90,61,62,85];
        gate.instructions=vec![i(10,Op::Sub(62,82)),i(11,Op::ConstU32(0x80000000)),
            i(12,Op::And(10,11)),i(13,Op::EqU32(11,12))];
        gate.terminator=Terminator::Branch{condition:13,if_true:"b38_economic_cache".into(),true_args:ctx.clone(),
            if_false:"b38_search_next".into(),false_args:vec![80,81,82,83,90,85]};
        let fresh=blocks.iter_mut().find(|b|b.id=="b38_alias_trial").unwrap();
        if let Terminator::Yield{next_args,..}=&mut fresh.terminator{
            assert_eq!(next_args.last(),Some(&85));*next_args.last_mut().unwrap()=64;
        }else{panic!("cache actual reference feedback");}
        blocks.extend([
            Block{id:"b38_economic_cache".into(),params:params.clone(),instructions:vec![
                i(10,Op::Len(85)),i(11,Op::ConstU32(0)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"b38_alias_ref".into(),true_args:ctx.clone(),
                    if_false:"b38_economic_cached_trial".into(),false_args:ctx}},
            Block{id:"b38_economic_cached_trial".into(),params,instructions:vec![i(14,literal(&[0x73;128]))],
                terminator:Terminator::Yield{call:WorldCall::Exec,args:vec![61,14],
                    next:"b38_alias_trial_ok".into(),next_args:vec![80,81,82,83,90,61,62,85,85]}}
        ]);
        root.validate().expect("B38 fee-pruned cached verification");root
    }

    // B38c.4: reserve gate on earned rather than total resources.
    // The 2200A reserve is a frozen experiment allowance, not a learned
    // cost estimator. No host-supplied balance or earned-account oracle.
    const B38_SEARCH_RESERVE:u32=2200;
    fn b38_financed_search_root(enforce:bool)->Program{
        let mut root=b38_economic_search_root();
        let blocks=&mut root.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let report=blocks.iter_mut().find(|b|b.id=="b38_report").unwrap();
        report.instructions=vec![i(10,literal(b"/sys/resource-status"))];
        report.terminator=Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],
            next:"b38_finance_status".into(),next_args:vec![91]};
        blocks.extend([
            Block{id:"b38_finance_status".into(),params:vec![u(91),b(2)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                terminator:Terminator::Branch{condition:12,if_true:"b38_finance_budget".into(),true_args:vec![91,2],
                    if_false:"failed".into(),false_args:vec![]}},
            Block{id:"b38_finance_budget".into(),params:vec![u(91),b(2)],instructions:vec![
                i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(13,Op::Slice(2,11,12)),
                i(14,literal(b"a_available")),i(15,Op::JsonFieldU32(13,14)),i(16,Op::ConstU32(B38_SEARCH_RESERVE)),
                i(17,Op::Sub(15,16)),i(18,Op::Sub(91,16)),i(19,Op::ConstU32(0x80000000)),
                i(20,Op::And(17,19)),i(21,Op::And(18,19)),i(22,Op::Add(20,21)),
                i(23,Op::ConstBool(enforce))],
                terminator:Terminator::Branch{condition:23,if_true:"b38_finance_balance_gate".into(),true_args:vec![20,21],
                    if_false:"b38_finance_begin".into(),false_args:vec![]}},
            Block{id:"b38_finance_balance_gate".into(),params:vec![u(20),u(21)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::EqU32(20,10))],
                terminator:Terminator::Branch{condition:11,if_true:"b38_finance_credit_gate".into(),true_args:vec![21],
                    if_false:"b38_finance_defer".into(),false_args:vec![]}},
            Block{id:"b38_finance_credit_gate".into(),params:vec![u(21)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::EqU32(21,10))],
                terminator:Terminator::Branch{condition:11,if_true:"b38_finance_begin".into(),true_args:vec![],
                    if_false:"b38_finance_defer".into(),false_args:vec![]}},
            Block{id:"b38_finance_begin".into(),params:vec![],instructions:vec![i(10,literal(B38_SEARCH_REG.as_bytes()))],
                terminator:Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"b38_search_registry".into(),next_args:vec![]}},
            Block{id:"b38_finance_defer".into(),params:vec![],instructions:vec![i(10,literal(b"deferred"))],
                terminator:Terminator::Return{value:10}}
        ]);
        root.validate().expect("B38 earned reserve search");root
    }

    #[test]
    fn s29_b38_structural_search_native(){b38_search_matrix(None,false,None);}

    #[test]
    fn s29_b38_structural_alias_native(){
        for multi in [false,true]{b38_search_matrix(Some(multi),false,None);}
    }

    #[test]
    fn s29_b38_economic_search_native(){b38_search_matrix(Some(true),true,None);}

    #[test]
    fn s29_b38_earned_search_finance_native(){
        for enforce in [false,true]{b38_search_matrix(Some(true),true,Some(enforce));}
    }

    fn b38_search_matrix(multi:Option<bool>,economical:bool,finance:Option<bool>){
        assert!(!economical||multi==Some(true));
        assert!(finance.is_none()||economical);
        let root=if let Some(enforce)=finance{b38_financed_search_root(enforce)}
            else if economical{b38_economic_search_root()}else{multi.map_or_else(b38_structural_search_root,b38_alias_search_root)};
        let rh=root.content_hash().unwrap();
        let source=TableSource{version:7,bytes:(0..64u8).flat_map(|j|{
            let tag=if j<16{(j*5)%16}else{16+(((j-16) as u16*5)%48) as u8};
            let mut row=vec![tag,0,29];row.extend(&Sha256::digest([129,0,tag,91])[..29]);row
        }).collect::<Vec<_>>()};
        let mut economic_outcomes=vec![];
        let mut finance_outcomes=vec![];
        let prices=if finance.is_some(){&[400u64,3000][..]}else{&[400u64][..]};
        for &price in prices{
        for layout in if multi.is_some(){[8u32,9,10]}else{[2,7,0]}{
            let old=if multi.is_some(){b38_alias_search_old(layout)}else{b38_search_old(layout)};let oh=old.content_hash().unwrap();
            let old_key=format!("/self/versions/{oh}");let startup=12000u64;
            let demand=TableDemand{nonce:[2;16],tag:11,version:7,price};
            let mut w=World::with_carrying_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:startup,..Config::default()},
                vec![source.clone()],vec![demand.clone()],price).unwrap();
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut credit=0u64;let mut stop=None;let mut paid=0usize;
            let mut candidates:Vec<String>=vec![];let mut trials:Vec<(bool,u64)>=vec![];let mut reference=None;
            let mut best=None::<String>;let mut best_fee=0u64;let mut adopted=false;let mut read_count=0;let mut used=false;
            let mut second_reference=None;let mut second_trials=vec![];let mut final_correct=None;
            let mut second_reference_count=0usize;let mut second_indices=vec![];
            let mut expired=None;let mut observations=0usize;let mut gate_balance:Option<u64>=None;let mut phase_prefix=0u64;
            for (key,bytes) in [(old_key.clone(),old.canonical_bytes()),(B38_SEARCH_REG.into(),oh.as_bytes().to_vec()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));
                fees+=r.gas_charged+r.vm_gas_charged;if r.code!=Code::Ok{stop=Some(r.code);break;}
            }
            let setup=fees;
            while stop.is_none()&&w.state.step<if finance.is_some(){256}else{128}{
                let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                fees+=r.gas_charged+r.vm_gas_charged;credit+=r.a_credited;
                let q=if expired.is_some(){0}else{startup.saturating_sub(fees)};
                let balance=startup+credit-fees-expired.unwrap_or(0);
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,balance);
                assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(balance-q));
                assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,price-credit);
                if r.code!=Code::Ok{stop=Some(r.code);break;}
                match &w.audit.last().unwrap().action{
                    Some(Action::Read{key,..}) if key==B38_SEARCH_REG=>{
                        assert_eq!(paid,1);assert!(read_count<2);
                        if finance==Some(true){assert!(gate_balance.unwrap().min(credit)>=B38_SEARCH_RESERVE as u64);}
                        assert_eq!(r.payload,if read_count==0{oh.as_bytes()}else if adopted{best.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
                        read_count+=1;
                    },
                    Some(Action::Read{key,..}) if key==&old_key=>assert_eq!(r.payload,old.canonical_bytes()),
                    Some(Action::Read{key,..}) if key=="/public/E001/compose"=>assert_eq!(r.payload,source.bytes),
                    Some(Action::Read{key,..}) if key=="/sys/resource-status"=>{
                        observations+=1;
                        if finance.is_some(){
                            let v:serde_json::Value=serde_json::from_slice(&r.payload).unwrap();
                            assert_eq!(v["a_available"].as_u64(),Some(balance));
                            if observations==3{
                                assert!(expired.is_some());assert_eq!(paid,1);assert_eq!(q,0);
                                gate_balance=Some(balance);
                            }else{assert!(observations<=2&&expired.is_none());}
                        }
                    },
                    Some(Action::Read{key,..})=>assert_eq!(key,OFFER),
                    Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                        assert!(reference.is_some());assert_eq!(candidates.len(),trials.len());assert!(candidates.len()<2);
                        let mut expected=old.clone();let reg=[2,7][candidates.len()];
                        expected.functions[0].blocks[0].instructions.iter_mut().find(|i|i.id==5).unwrap().op=Op::Slice(reg,3,4);
                        assert_eq!(bytes,&expected.canonical_bytes());assert_eq!(*expected_version,None);
                        let hash=expected.content_hash().unwrap();assert_eq!(key,&format!("/self/versions/{hash}"));candidates.push(hash);
                    },
                    Some(Action::Exec{program_hash,input,..})=>{
                        let output=serde_json::from_slice::<Value>(&r.payload).unwrap();
                        if reference.is_none(){
                            assert_eq!(program_hash,&oh);assert_eq!(input.as_slice(),&[0x35;128]);
                            assert_eq!(output,Value::Bytes(Sha256::digest(input).to_vec()));
                            reference=Some(output);best_fee=r.gas_charged;
                        }else if read_count==2{
                            let expected_byte=if multi.is_some(){0xa9}else{0x73};
                            assert_eq!(input.as_slice(),&[expected_byte;128]);
                            assert_eq!(program_hash,if adopted{best.as_ref().unwrap()}else{&oh});
                            let correct=output==Value::Bytes(Sha256::digest(input).to_vec());
                            final_correct=Some(correct);used=true;
                            if multi!=Some(false){assert!(correct);}
                        }else if multi==Some(true)&&input.as_slice()==&[0x73;128]{
                            assert!(!trials.is_empty());
                            let idx=trials.len()-1;
                            if program_hash==&oh{
                                assert!(second_reference.is_none());assert_eq!(output,Value::Bytes(Sha256::digest(input).to_vec()));
                                if economical{assert_eq!(second_reference_count,0);}
                                second_reference_count+=1;second_reference=Some(output);
                            }else{
                                assert_eq!(program_hash,&candidates[idx]);
                                let valid=if economical{
                                    assert!(trials[idx].1<best_fee);
                                    Some(&output)==second_reference.as_ref()
                                }else{output==second_reference.take().expect("actual second reference")};
                                assert_eq!(valid,(layout==8&&idx==1)||(layout==9&&idx==0));
                                second_trials.push((valid,r.gas_charged));second_indices.push(idx);
                                let fee=trials[idx].1;
                                if valid&&fee<best_fee{best_fee=fee;best=Some(program_hash.clone());}
                            }
                        }else{
                            let idx=trials.len();assert_eq!(program_hash,&candidates[idx]);assert_eq!(input.as_slice(),&[0x35;128]);
                            let valid=Some(&output)==reference.as_ref();assert_eq!(valid,multi.is_some()||[2,7][idx]==layout);
                            if valid&&multi!=Some(true)&&r.gas_charged<best_fee{best_fee=r.gas_charged;best=Some(program_hash.clone());}
                            trials.push((valid,r.gas_charged));
                        }
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B38_SEARCH_REG=>{
                        assert_eq!(trials.len(),2);assert!(!adopted);assert_eq!(*expected_version,Some(0));
                        assert_eq!(bytes,best.as_ref().expect("observed cheaper correct candidate").as_bytes());adopted=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..})=>{
                        assert_eq!(paid,0);let mut expected=demand.nonce.to_vec();
                        expected.extend(&source.bytes.chunks_exact(32).find(|r|r[0]==demand.tag).unwrap()[3..]);
                        assert_eq!(bytes,&expected);assert_eq!(*expected_version,None);assert_eq!(r.a_credited,price);
                        assert_eq!(key,&format!("/self/artifact-result/{}","02".repeat(16)));paid+=1;
                    },
                    None=>assert_eq!(r.a_credited,0),_=>panic!("unexpected structural search action")
                }
                if finance.is_some()&&observations==2&&expired.is_none(){
                    assert_eq!(paid,1);assert!(w.state.step<128);
                    assert!(candidates.is_empty()&&reference.is_none());
                    let org=w.state.organisms[&ORGANISM_ID].clone();let objects=w.state.objects.clone();let escrow=w.state.table_escrow.clone();
                    phase_prefix=fees;expired=Some(startup.saturating_sub(fees));
                    while w.state.step<129{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
                    let now=&w.state.organisms[&ORGANISM_ID];assert_eq!(now.vm_continuation,org.vm_continuation);
                    assert_eq!(now.pending_feedback,org.pending_feedback);assert_eq!(w.state.objects,objects);assert_eq!(w.state.table_escrow,escrow);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,price);
                }
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            if stop.is_none()&&!w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){stop=Some(Code::Gas);}
            let deferred=finance.is_some()&&stop.is_none()&&w.state.organisms[&ORGANISM_ID].last_return==Some(Value::Bytes(b"deferred".to_vec()));
            if deferred{
                assert_eq!(finance,Some(true));assert!(gate_balance.unwrap().min(credit)<B38_SEARCH_RESERVE as u64);
                assert_eq!(read_count,0);assert!(candidates.is_empty()&&!adopted&&!used);
            }
            if stop.is_none()&&used{
                assert_eq!(paid,1);assert_eq!(trials.len(),2);assert_eq!(adopted,best.is_some());
                let Some(Value::Bytes(raw))=&w.state.organisms[&ORGANISM_ID].last_return else{panic!("search return")};
                let expected_byte=if multi.is_some(){0xa9}else{0x73};
                let correct=serde_json::from_slice::<Value>(raw).unwrap()==Value::Bytes(Sha256::digest([expected_byte;128]).to_vec());
                assert_eq!(final_correct,Some(correct));
                if let Some(multi)=multi{
                    if economical{
                        assert_eq!(second_reference_count,1);
                        assert_eq!(second_indices,if layout==9{vec![0]}else{vec![0,1]});
                        assert_eq!(second_trials.len(),second_indices.len());
                    }else{
                        assert_eq!(second_trials.len(),if multi{2}else{0});
                        assert_eq!(second_reference_count,second_trials.len());
                    }
                    // Single-sample chooses first on equal fees; the alias
                    // can win despite matching only the training sample.
                    assert_eq!(correct,multi||layout==9);
                    assert_eq!(adopted,!multi||layout!=10);
                }else{assert!(correct);}
            }
            assert_eq!(w.state.objects[&old_key].bytes,old.canonical_bytes());
            assert_eq!(w.state.objects[B38_SEARCH_REG].bytes,if adopted{best.as_ref().unwrap().as_bytes()}else{oh.as_bytes()});
            let expired=expired.unwrap_or_else(||startup.saturating_sub(fees));
            while w.state.step<=128{let r=w.tick(None);assert_eq!(r,replay.tick(None));assert_eq!(r.gas_charged+r.vm_gas_charged+r.a_credited,0);}
            let final_a=startup+credit-fees-expired;
            assert_eq!(w.state.nodes[&NodeId::A].gas_available,final_a);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().earned_a,Some(final_a));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let reference_fee=w.audit.iter().find(|a|matches!(&a.action,Some(Action::Exec{program_hash,..}) if program_hash==&oh)).map(|a|a.result.gas_charged);
            if let Some(enforce)=finance{
                finance_outcomes.push((price,layout,stop,deferred,used,final_correct,adopted,final_a));
                println!("B38_FINANCE enforce={enforce} price_A={price} layout={layout} root={rh} gate_balance={gate_balance:?} deferred={deferred} candidates={candidates:?} trials={trials:?} second_reference_count={second_reference_count} second_trials={second_trials:?} adopted={adopted} used={used} final_correct={final_correct:?} paid={paid} setup_A={setup} prefix_A={phase_prefix} post_expiry_A={} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true",fees.saturating_sub(phase_prefix));
            }else if economical{
                economic_outcomes.push((layout,stop,used,final_correct,adopted,second_reference_count,second_indices.clone()));
                println!("B38_ECONOMIC_SEARCH layout={layout} root={rh} old={oh} reference_A={reference_fee:?} candidates={candidates:?} trials={trials:?} second_reference_count={second_reference_count} second_indices={second_indices:?} second_trials={second_trials:?} best={best:?} best_A={best_fee} adopted={adopted} used={used} final_correct={final_correct:?} paid={paid} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");
            }else if let Some(multi)=multi{
                println!("B38_ALIAS multi={multi} layout={layout} root={rh} old={oh} reference_A={reference_fee:?} candidates={candidates:?} trials={trials:?} second_trials={second_trials:?} best={best:?} best_A={best_fee} adopted={adopted} used={used} final_correct={final_correct:?} paid={paid} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");
            }else{println!("B38_SEARCH layout={layout} root={rh} old={oh} reference_A={reference_fee:?} candidates={candidates:?} trials={trials:?} best={best:?} best_A={best_fee} adopted={adopted} used={used} paid={paid} setup_A={setup} fees_A={fees} expired_A={expired} final_A={final_a} stop={stop:?} replay=true");}
        }
        }
        // Keep all genuine failed trajectories in the log, then distinguish
        // successful execution of the test harness from mechanism acceptance.
        if let Some(enforce)=finance{
            assert_eq!(finance_outcomes.len(),6);
            for (price,layout,stop,deferred,used,correct,adopted,final_a) in finance_outcomes{
                if price==3000{
                    assert_eq!((stop,deferred,used,correct,adopted),(None,false,true,Some(true),layout!=10));
                    assert!(final_a>0);
                }else if enforce{
                    assert_eq!((stop,deferred,used,correct,adopted),(None,true,false,None,false));
                    assert!(final_a>0);
                }else{
                    // Low-income ungated outcome is a measurement, not a
                    // mandated failure. Never rescue or change its budget.
                    assert!(!deferred);
                }
            }
        }else if economical{
            assert_eq!(economic_outcomes,vec![
                (8,None,true,Some(true),true,1,vec![0,1]),
                (9,None,true,Some(true),true,1,vec![0]),
                (10,None,true,Some(true),false,1,vec![0,1])
            ],"B38c.3 frozen mechanism acceptance; failed trajectories logged above");
        }
    }
