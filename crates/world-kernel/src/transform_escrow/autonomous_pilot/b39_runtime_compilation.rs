
    const B39_RULE:&str="/self/b39-rule";
    const B39_COMPILED:&str="/self/tools/b39-compiled";

    // Same descriptor, same installed interpreter and same root graph.
    // The code arm pays for every edit and publication of its specialization.
    fn b39_compile_reuse_root(compile:bool,interpreter_hash:&str)->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let status=||vec![i(1,Op::ConstU32(0)),i(3,Op::ByteAt(2,1)),i(4,Op::EqU32(1,3))];
        let ok=||vec![i(1,literal(b"code")),i(3,Op::JsonFieldString(2,1)),i(4,literal(b"Ok")),i(5,Op::EqBytes(3,4))];
        let unary=serde_json::to_vec(&[Op::Len(0),Op::XorFold(0),Op::ByteAt(0,1)]).unwrap();
        let binary=serde_json::to_vec(&[Op::Add(2,3),Op::Xor(2,3)]).unwrap();
        let fragments=(0..=2u32).map(|depth|{
            let mut steps=vec![];let mut out=4;
            for _ in 0..depth{steps.push(i(out+1,Op::Len(0)));steps.push(i(out+2,Op::Add(out,out+1)));out+=2;}
            serde_json::json!({"steps":serde_json::to_vec(&steps).unwrap(),"output":out})
        }).collect::<Vec<_>>();
        let fragments=serde_json::to_vec(&fragments).unwrap();
        let skeleton=b39_specialized_rule([0,0,0,0]).canonical_bytes();
        let ctx=||vec![b(60),b(80),u(90)];
        let args=||vec![60,80,90];
        let mut input_ctx=ctx();input_ctx.push(b(81));
        let sample=(0..192usize).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
        let blocks=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_RULE.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"rule_status".into(),next_args:vec![]}),
            block("rule_status",vec![b(2)],status(),guard(4,"rule_length",vec![2])),
            block("rule_length",vec![b(2)],vec![i(10,Op::Len(2)),i(11,Op::ConstU32(5)),i(12,Op::EqU32(10,11))],
                guard(12,"rule_load",vec![2])),
            block("rule_load",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(4)),i(80,Op::Slice(2,10,11)),
                i(12,Op::ConstBool(compile))],
                Terminator::Branch{condition:12,if_true:"compile".into(),true_args:vec![80],
                    if_false:"interpret".into(),false_args:vec![80]}),
            block("interpret",vec![b(80)],vec![i(60,literal(interpreter_hash.as_bytes())),i(90,Op::ConstU32(0))],
                jump("reuse",args())),
            block("compile",vec![b(80)],vec![
                i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),i(4,Op::ConstU32(3)),
                i(5,Op::ConstU32(4)),i(11,Op::ByteAt(80,1)),i(12,Op::ByteAt(80,2)),
                i(13,Op::ByteAt(80,3)),i(14,Op::ByteAt(80,4)),
                i(20,literal(&unary)),i(21,literal(&binary)),i(22,literal(&fragments)),
                i(23,Op::JsonIndex(20,11)),i(24,Op::JsonIndex(20,12)),i(25,Op::JsonIndex(21,13)),
                i(26,Op::JsonIndex(22,14)),i(27,literal(b"steps")),i(28,Op::JsonFieldBytes(26,27)),
                i(29,literal(b"output")),i(30,Op::JsonFieldU32(26,29)),
                i(31,literal(&skeleton)),i(32,literal(b"entry")),i(33,Op::RewriteOp(31,32,3,23)),
                i(34,Op::RewriteOp(33,32,4,24)),i(35,Op::RewriteOp(34,32,5,25)),
                i(36,Op::AppendInstructions(35,32,28,30)),
                i(37,literal(b"OCEE-PROGRAM-V1\0")),i(38,Op::Concat(37,36)),i(39,Op::Sha256(38)),
                i(60,Op::HexEncode(39)),i(40,literal(b"/self/versions/")),i(41,Op::Concat(40,60)),
                i(42,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![41,36,42],next:"compiled".into(),next_args:vec![60]}),
            block("compiled",vec![b(60),b(2)],ok(),guard(5,"publish",vec![60])),
            block("publish",vec![b(60)],vec![i(10,literal(B39_COMPILED.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![10,60,11],next:"published".into(),next_args:vec![]}),
            block("published",vec![b(2)],ok(),guard(5,"load_compiled",vec![])),
            block("load_compiled",vec![],vec![i(10,literal(B39_COMPILED.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"compiled_status".into(),next_args:vec![]}),
            block("compiled_status",vec![b(2)],status(),guard(4,"compiled_load",vec![2])),
            block("compiled_load",vec![b(2)],vec![i(10,Op::ConstU32(1)),i(11,Op::ConstU32(64)),i(60,Op::Slice(2,10,11)),
                i(80,literal(b"")),i(90,Op::ConstU32(0))],jump("reuse",args())),
            block("reuse",ctx(),vec![],Terminator::RepeatBounded{limit:24,body:"sample".into(),body_args:args(),
                done:"done".into(),done_args:vec![90]}),
            block("sample",ctx(),vec![i(10,Op::ConstU32(8)),i(11,Op::Add(90,90)),
                i(12,Op::Add(11,11)),i(13,Op::Add(12,12)),i(14,Op::Add(13,10)),
                i(15,Op::ConstU32(0)),i(16,literal(&sample)),i(81,Op::Slice(16,15,14)),
                i(17,Op::ConstBool(compile))],
                Terminator::Branch{condition:17,if_true:"invoke".into(),true_args:vec![60,80,90,81],
                    if_false:"prefix".into(),false_args:vec![60,80,90,81]}),
            block("prefix",input_ctx.clone(),vec![i(82,Op::Concat(80,81))],jump("invoke",vec![60,80,90,82])),
            block("invoke",input_ctx,vec![],Terminator::Yield{call:WorldCall::Exec,args:vec![60,81],
                next:"invoked".into(),next_args:args()}),
            block("invoked",vec![b(60),b(80),u(90),b(2)],ok(),guard(5,"advance",args())),
            block("advance",ctx(),vec![i(1,Op::ConstU32(1)),i(91,Op::Add(90,1))],jump("reuse",vec![60,80,91])),
            block("done",vec![u(90)],vec![],Terminator::Return{value:90}),
            block("failed",vec![],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1})
        ];
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 runtime compilation and reuse");p
    }

    #[test]
    fn s29_b39_runtime_compilation_native(){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let mut outcomes=vec![];
        for compile in [false,true]{
            let root=b39_compile_reuse_root(compile,&ih);let rh=root.content_hash().unwrap();
            for rule in [[0u8,1,0,0],[2,1,1,1],[1,2,0,2]]{
                let specialized=b39_specialized_rule(rule);let sh=specialized.content_hash().unwrap();
                let expected=|input:&[u8]|{
                    let unary=|k|match k{0=>input.len() as u32,1=>input.iter().fold(0u32,|a,&v|a^u32::from(v)),
                        2=>u32::from(input[0]),_=>panic!("rule")};
                    let a=unary(rule[0]);let b=unary(rule[1]);
                    (if rule[2]==0{a+b}else{a^b})+u32::from(rule[3])*input.len() as u32
                };
                let mut w=World::new(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()});
                let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                let mut fees=0u64;
                for (key,bytes) in [(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                    (B39_RULE.into(),rule.to_vec()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                    ("/self/active".into(),rh.as_bytes().to_vec())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                    fees+=r.gas_charged+r.vm_gas_charged;
                }
                let setup=fees;let mut stop=None;let mut loaded=false;let mut created=false;
                let mut registered=false;let mut reread=false;let mut execs=0usize;
                let mut prefixes=vec![];let mut exec_fees=vec![];let mut compile_prefix=None;
                while w.state.step<128{
                    let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                    fees+=r.gas_charged+r.vm_gas_charged;assert_eq!(r.a_credited,0);
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,12000-fees);
                    if r.code!=Code::Ok{stop=Some(r.code);break;}
                    match &w.audit.last().unwrap().action{
                        Some(Action::Read{key,..}) if key==B39_RULE=>{
                            assert!(!loaded);assert_eq!(r.payload,rule);loaded=true;
                            if !compile{compile_prefix=Some(fees-setup);}
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key.starts_with("/self/versions/")=>{
                            assert!(compile&&loaded&&!created);assert_eq!(*expected_version,None);
                            assert_eq!(key,&format!("/self/versions/{sh}"));assert_eq!(bytes,&specialized.canonical_bytes());created=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_COMPILED=>{
                            assert!(compile&&created&&!registered);assert_eq!(*expected_version,None);
                            assert_eq!(bytes,sh.as_bytes());registered=true;
                        },
                        Some(Action::Read{key,..}) if key==B39_COMPILED=>{
                            assert!(compile&&registered&&!reread);assert_eq!(r.payload,sh.as_bytes());reread=true;
                            compile_prefix=Some(fees-setup);
                        },
                        Some(Action::Exec{program_hash,input,..})=>{
                            assert!(loaded&&execs<24);if compile{assert!(reread);}
                            let len=8*(execs+1);
                            let raw=(0..len).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                            let actual=if compile{raw.clone()}else{let mut v=rule.to_vec();v.extend(&raw);v};
                            assert_eq!(input,&actual);assert_eq!(program_hash,if compile{&sh}else{&ih});
                            assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(expected(&raw)));
                            execs+=1;exec_fees.push(r.gas_charged);prefixes.push(fees-setup);
                        },
                        None=>{},_=>panic!("unexpected B39 runtime compilation action")
                    }
                    if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                }
                let returned=w.state.organisms[&ORGANISM_ID].last_return.clone();
                assert_eq!(w.state.objects.contains_key(&format!("/self/versions/{sh}")),created);
                assert_eq!(w.state.objects.contains_key(B39_COMPILED),registered);
                assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                let csv=|v:&[u64]|v.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",");
                println!("B39_COMPILE compile={compile} rule={rule:?} root={rh} selected={} setup_A={setup} prefix_A={compile_prefix:?} created={created} registered={registered} reread={reread} execs={execs} exec_A={} run_A={} total_A={fees} stop={stop:?} returned={returned:?} exec_fees_A={} prefix_fees_A={} replay=true",
                    if compile{&sh}else{&ih},exec_fees.iter().sum::<u64>(),fees-setup,csv(&exec_fees),csv(&prefixes));
                outcomes.push((compile,stop,loaded,created,registered,reread,execs,returned));
            }
        }
        assert_eq!(outcomes.len(),6);
        for (compile,stop,loaded,created,registered,reread,execs,returned) in outcomes{
            assert_eq!((stop,loaded,created,registered,reread,execs,returned),
                (None,true,compile,compile,compile,24,Some(Value::U32(24))));
        }
    }
