
    // B39a.1: equal acquired knowledge, executable specialization versus
    // a small parameterized interpreter of the existing S34 grammar.
    // Host supplies the same rule in both representations for this isolated
    // economics benchmark; no claim of autonomous acquisition here.
    fn b39_specialized_rule(rule:[u8;4])->Program{
        let i=|id,op|Instruction{id,op};
        let unary=|kind|match kind{0=>Op::Len(0),1=>Op::XorFold(0),2=>Op::ByteAt(0,1),_=>panic!("unary")};
        let mut ins=vec![i(1,Op::ConstU32(0)),i(2,unary(rule[0])),i(3,unary(rule[1])),
            i(4,if rule[2]==0{Op::Add(2,3)}else{Op::Xor(2,3)})];
        let mut out=4;
        for _ in 0..rule[3]{
            ins.push(i(out+1,Op::Len(0)));ins.push(i(out+2,Op::Add(out,out+1)));out+=2;
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:out}}]}]};
        p.validate().unwrap();p
    }

    fn b39_rule_interpreter()->Program{
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let branch=|condition,yes:&str,no:&str,args:Vec<u32>|Terminator::Branch{condition,if_true:yes.into(),
            true_args:args.clone(),if_false:no.into(),false_args:args};
        // Input is [unary1, unary2, combine, depth] || actual input bytes.
        // Valid descriptors are a trusted finite grammar in this benchmark.
        let mut blocks=vec![block("entry",vec![b(0)],vec![
            i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),i(4,Op::ConstU32(3)),
            i(5,Op::ConstU32(4)),i(11,Op::ByteAt(0,1)),i(12,Op::ByteAt(0,2)),
            i(13,Op::ByteAt(0,3)),i(14,Op::ByteAt(0,4)),i(6,Op::Len(0)),i(7,Op::Sub(6,5)),
            i(10,Op::Slice(0,5,7))],jump("unary_a",vec![10,11,12,13,14]))];
        for second in [false,true]{
            let prefix=if second{"unary_b"}else{"unary_a"};
            let select=if second{12}else{11};
            let mut ctx=if second{vec![b(10),u(12),u(13),u(14),u(20)]}
                else{vec![b(10),u(11),u(12),u(13),u(14)]};
            let args=ctx.iter().map(|p|p.id).collect::<Vec<_>>();
            let zero=format!("{prefix}_zero");let nonzero=format!("{prefix}_nonzero");
            let xor=format!("{prefix}_xor");let byte=format!("{prefix}_byte");
            blocks.push(block(prefix,ctx.clone(),vec![i(1,Op::ConstU32(0)),i(2,Op::EqU32(select,1))],
                branch(2,&zero,&nonzero,args.clone())));
            blocks.push(block(&nonzero,ctx.clone(),vec![i(1,Op::ConstU32(1)),i(2,Op::EqU32(select,1))],
                branch(2,&xor,&byte,args)));
            for (name,op) in [(zero,Op::Len(10)),(xor,Op::XorFold(10)),(byte,Op::ByteAt(10,1))]{
                let out=if second{21}else{20};
                let ins=vec![i(1,Op::ConstU32(0)),i(out,op)];
                blocks.push(block(&name,ctx.clone(),ins,
                    if second{jump("combine",vec![10,13,14,20,21])}
                    else{jump("unary_b",vec![10,12,13,14,20])}));
            }
        }
        let cp=||vec![b(10),u(13),u(14),u(20),u(21)];
        let dp=||vec![b(10),u(14),u(22)];
        blocks.extend([
            block("combine",cp(),vec![i(1,Op::ConstU32(0)),i(2,Op::EqU32(13,1))],
                branch(2,"add","xor",vec![10,13,14,20,21])),
            block("add",cp(),vec![i(22,Op::Add(20,21))],jump("depth",vec![10,14,22])),
            block("xor",cp(),vec![i(22,Op::Xor(20,21))],jump("depth",vec![10,14,22])),
            block("depth",dp(),vec![i(1,Op::ConstU32(0)),i(2,Op::EqU32(14,1))],
                branch(2,"done","extend",vec![10,14,22])),
            block("extend",dp(),vec![i(23,Op::Len(10)),i(24,Op::Add(22,23)),i(1,Op::ConstU32(1)),
                i(2,Op::EqU32(14,1))],
                Terminator::Branch{condition:2,if_true:"done".into(),true_args:vec![10,14,24],
                    if_false:"extend_twice".into(),false_args:vec![24,23]}),
            block("extend_twice",vec![u(24),u(23)],vec![i(25,Op::Add(24,23))],Terminator::Return{value:25}),
            block("done",dp(),vec![],Terminator::Return{value:22})
        ]);
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 bounded descriptor interpreter");p
    }

    #[test]
    fn s29_b39_composition_representation_native(){
        let interpreter=b39_rule_interpreter();
        let ih=interpreter.content_hash().unwrap();
        for rule in [[0u8,1,0,0],[2,1,1,1],[1,2,0,2]]{
            let expected=|input:&[u8]|{
                let unary=|k|match k{0=>input.len() as u32,1=>input.iter().fold(0u32,|a,&v|a^u32::from(v)),
                    2=>u32::from(input[0]),_=>panic!("invalid rule")};
                let a=unary(rule[0]);let b=unary(rule[1]);
                (if rule[2]==0{a+b}else{a^b})+u32::from(rule[3])*input.len() as u32
            };
            for code in [false,true]{
                let specialized=b39_specialized_rule(rule);let sh=specialized.content_hash().unwrap();
                let (p,hash)=if code{(&specialized,&sh)}else{(&interpreter,&ih)};
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;
                let record=if code{sh.as_bytes().to_vec()}else{rule.to_vec()};
                for (key,bytes) in [(format!("/self/versions/{hash}"),p.canonical_bytes()),("/self/b39-rule".into(),record.clone())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                let setup=fees;
                let a=Action::Read{actor:ORGANISM_ID,key:"/self/b39-rule".into()};
                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                assert_eq!(r.payload,record);fees+=r.gas_charged+r.vm_gas_charged;
                let loaded=r.payload;let read_fee=fees-setup;
                let mut exec_fees=vec![];let mut prefixes=vec![];
                for j in 0..24usize{
                    let len=[8usize,32,128,255][j%4];
                    let raw=(0..len).map(|k|((k*31+j*17+k/10)%256) as u8).collect::<Vec<_>>();
                    let input=if code{raw.clone()}else{let mut v=loaded.clone();v.extend(&raw);v};
                    let chosen=if code{String::from_utf8(loaded.clone()).unwrap()}else{ih.clone()};
                    let a=Action::Exec{actor:ORGANISM_ID,program_hash:chosen,input};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(expected(&raw)));
                    assert_eq!(r.a_credited,0);
                    let fee=r.gas_charged+r.vm_gas_charged;fees+=fee;exec_fees.push(fee);prefixes.push(fees);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-fees);
                }
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
                println!("B39_REP code={code} rule={rule:?} tool={hash} tool_B={} record_B={} setup_A={setup} read_A={read_fee} exec_A={} total_A={fees} exec_fees_A={} prefix_fees_A={} replay=true",
                    p.canonical_bytes().len(),record.len(),exec_fees.iter().sum::<u64>(),csv(&exec_fees),csv(&prefixes));
            }
        }
    }
