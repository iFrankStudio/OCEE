
    // B39f.3s: isolated active challenge acquisition. Prior and five
    // observations are fixture inputs; no live masks, scores or query choice
    // are installed. Stop at contradiction decision, before any publication.
    fn b39_active_challenge_root(old:&str,single:&str,deep:&str,score:&str,carry:bool)->Program{
        let i=|id,op|Instruction{id,op};
        let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let decode=|len|vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
            i(85,Op::JsonFieldBytes(11,12)),i(13,Op::Len(85)),i(14,Op::ConstU32(len)),i(15,Op::EqU32(13,14))];
        let ctx=||vec![b(70),b(90),b(80),u(71)];
        let args=||vec![70,90,80,71];
        let sc=||vec![b(90),b(80),u(71),b(83),u(84)];
        let sa=||vec![90,80,71,83,84];
        let mut blocks=vec![
            block("entry",vec![b(0)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"prior_status",vec![])),
            block("prior_status",vec![b(2)],status(),guard(12,"prior_read",vec![2])),
            block("prior_read",vec![b(2)],{let mut v=strip(90);v.extend([i(20,Op::Len(90)),i(21,Op::ConstU32(4)),i(22,Op::EqU32(20,21))]);v},guard(22,"labels",vec![90])),
            block("labels",vec![b(90)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"labels_status",vec![90])),
            block("labels_status",vec![b(90),b(2)],status(),guard(12,"init",vec![90,2])),
            block("init",vec![b(90),b(2)],{let mut v=strip(70);v.extend([i(80,literal(&[255u8;9])),i(71,Op::ConstU32(0))]);v},jump("filter_loop",args())),
            block("filter_loop",ctx(),vec![],Terminator::RepeatBounded{limit:5,body:"single_call".into(),body_args:args(),done:"score_init".into(),done_args:vec![90,80]}),
            block("single_call",ctx(),vec![i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(90,10)),i(12,literal(single.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"single_ok",args())),
            block("single_ok",{let mut v=ctx();v.push(b(2));v},ok(),guard(13,"single_decode",vec![70,90,80,71,2])),
            block("single_decode",{let mut v=ctx();v.push(b(2));v},decode(1),guard(15,"deep_call",vec![70,90,80,71,85])),
            block("deep_call",{let mut v=ctx();v.push(b(85));v},vec![i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(90,10)),i(12,literal(deep.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"deep_ok",vec![70,90,80,71,85])),
            block("deep_ok",{let mut v=ctx();v.extend([b(85),b(2)]);v},ok(),guard(13,"deep_decode",vec![70,90,80,71,85,2])),
            block("deep_decode",{let mut v=ctx();v.extend([b(85),b(2)]);v},{
                let mut v=decode(8);v.iter_mut().find(|x|x.id==85).unwrap().id=86;
                v.iter_mut().find(|x|x.id==13).unwrap().op=Op::Len(86);v
            },guard(15,"intersect",vec![70,90,80,71,85,86])),
            block("intersect",{let mut v=ctx();v.extend([b(85),b(86)]);v},{
                let mut v=vec![i(10,Op::Concat(85,86)),i(11,Op::ConstU32(1)),i(72,Op::Add(71,11))];
                let mut bytes=vec![];
                for k in 0..9u32{let n=100+5*k;v.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),i(n+2,Op::ByteAt(10,n)),
                    i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);bytes.push(n+4);}
                v.extend([i(200,Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3])),i(201,Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7])),
                    i(202,Op::Concat(200,201)),i(203,Op::Concat(202,bytes[8]))]);v
            },jump("filter_loop",vec![70,90,203,72])),
            block("score_init",vec![b(90),b(80)],vec![i(71,Op::ConstU32(0)),i(83,literal(b"")),i(84,Op::ConstU32(73))],jump("score_loop",sa())),
            block("score_loop",sc(),vec![],Terminator::RepeatBounded{limit:4,body:"score_call".into(),body_args:sa(),done:"request".into(),done_args:vec![90,83]}),
            block("score_call",sc(),vec![
                // Four fixed-width menu records: length followed by bytes.
                i(10,literal(&[2,0,3,0,2,0,5,0,3,1,0,7,3,1,2,7])),
                i(11,Op::Add(71,71)),i(12,Op::Add(11,11)),i(13,Op::ByteAt(10,12)),i(14,Op::ConstU32(1)),i(15,Op::Add(12,14)),
                i(86,Op::Slice(10,15,13)),i(16,Op::Concat(90,80)),i(17,Op::Concat(16,86)),i(18,literal(score.as_bytes()))],
                y(WorldCall::Exec,vec![18,17],"score_ok",vec![90,80,71,83,84,86])),
            block("score_ok",{let mut v=sc();v.extend([b(86),b(2)]);v},ok(),guard(13,"score_compare",vec![90,80,71,83,84,86,2])),
            block("score_compare",{let mut v=sc();v.extend([b(86),b(2)]);v},vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),i(87,Op::JsonFieldU32(11,12)),
                i(13,Op::Sub(87,84)),i(14,Op::ConstU32(0x80000000)),i(15,Op::And(13,14)),
                i(16,Op::EqU32(15,14)),i(17,Op::ConstU32(1)),i(72,Op::Add(71,17))],
                Terminator::Branch{condition:16,if_true:"score_loop".into(),true_args:vec![90,80,72,86,87],
                    if_false:"score_loop".into(),false_args:vec![90,80,72,83,84]}),
            block("request",vec![b(90),b(83)],vec![i(10,literal(B39_CHALLENGE.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                y(WorldCall::Write,vec![10,83,11],"request_ok",vec![90,83])),
            block("request_ok",vec![b(90),b(83),b(2)],ok(),guard(13,"response",vec![90,83])),
            block("response",vec![b(90),b(83)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"response_status",vec![90,83])),
            block("response_status",vec![b(90),b(83),b(2)],status(),guard(12,"response_bind",vec![90,83,2])),
            block("response_bind",vec![b(90),b(83),b(2)],{let mut v=strip(70);v.extend([
                i(20,Op::ConstU32(5)),i(21,Op::JsonIndex(70,20)),i(22,literal(b"input")),i(23,Op::JsonFieldBytes(21,22)),
                i(24,Op::EqBytes(23,83)),i(25,literal(b"output")),i(81,Op::JsonFieldU32(21,25))]);v},guard(24,"verify",vec![90,83,81])),
            block("verify",vec![b(90),b(83),u(81)],vec![i(10,literal(old.as_bytes())),i(11,Op::Concat(90,83))],
                y(WorldCall::Exec,vec![10,11],"verify_ok",vec![81])),
            block("verify_ok",vec![u(81),b(2)],ok(),guard(13,"decision",vec![81,2])),
            block("decision",vec![u(81),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
                i(13,Op::JsonFieldU32(11,12)),i(14,Op::EqU32(13,81))],Terminator::Branch{condition:14,if_true:"agree".into(),true_args:vec![],if_false:"contradiction".into(),false_args:vec![]}),
        ];
        for (name,value) in [("agree",0u32),("contradiction",1),("failed",u32::MAX)]{
            blocks.push(block(name,vec![],vec![i(1,Op::ConstU32(value))],Terminator::Return{value:1}));
        }
        if carry{
            // Carry the exact observation snapshot and prior through scoring.
            // Never reread a different prior or evidence prefix when updating
            // a mask calculated against the original snapshot.
            let q=blocks.iter_mut().find(|q|q.id=="filter_loop").unwrap();
            if let Terminator::RepeatBounded{done_args,..}=&mut q.terminator{done_args.push(70);}else{unreachable!()}
            for name in ["score_init","score_loop","score_call","score_ok","score_compare"]{
                let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
                if let Some(pos)=q.params.iter().position(|p|p.id==2){q.params.insert(pos,b(73));}
                else{q.params.push(b(73));}
                match &mut q.terminator{
                    Terminator::Jump{args,..}=>args.push(73),
                    Terminator::RepeatBounded{body_args,done_args,..}=>{
                        body_args.push(73);done_args.extend([80,73]);
                    },
                    Terminator::Yield{next_args,..}=>next_args.push(73),
                    Terminator::Branch{true_args,false_args,..}=>{
                        if let Some(pos)=true_args.iter().position(|&id|id==2){true_args.insert(pos,73);}
                        else{true_args.push(73);}
                        if name=="score_compare"{false_args.push(73);}
                    },
                    _=>unreachable!()
                }
            }
            for name in ["request","request_ok","response","response_status","response_bind"]{
                let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
                if let Some(pos)=q.params.iter().position(|p|p.id==2){q.params.splice(pos..pos,[b(80),b(73)]);}
                else{q.params.extend([b(80),b(73)]);}
                match &mut q.terminator{
                    Terminator::Yield{next_args,..}=>next_args.extend([80,73]),
                    Terminator::Branch{true_args,..} if name!="response_bind"=>{
                        if let Some(pos)=true_args.iter().position(|&id|id==2){true_args.splice(pos..pos,[80,73]);}
                        else{true_args.extend([80,73]);}
                    },
                    Terminator::Branch{if_true,true_args,..} if name=="response_bind"=>{
                        *if_true="prefix_guard".into();true_args.extend([80,70,600]);
                    },
                    _=>unreachable!()
                }
            }
            // Bind all five canonical observation objects, not just the new
            // query input. Concatenated complete JSON values have unambiguous
            // boundaries; JsonIndex produces canonical serialized values.
            let q=blocks.iter_mut().find(|q|q.id=="response_bind").unwrap();
            let mut before=vec![];let mut after=vec![];
            for k in 0..5u32{
                let n=500+3*k;
                q.instructions.extend([i(n,Op::ConstU32(k)),i(n+1,Op::JsonIndex(73,n)),i(n+2,Op::JsonIndex(70,n))]);
                before.push(n+1);after.push(n+2);
            }
            q.instructions.extend([
                i(550,Op::Concat4(before[0],before[1],before[2],before[3])),
                i(551,Op::Concat(550,before[4])),
                i(552,Op::Concat4(after[0],after[1],after[2],after[3])),
                i(553,Op::Concat(552,after[4])),i(600,Op::EqBytes(551,553)),
            ]);
            blocks.push(block("prefix_guard",vec![b(90),b(83),u(81),b(80),b(70),Param{id:600,ty:Type::Bool}],
                vec![],guard(600,"verify",vec![90,83,81,80,70])));
            let q=blocks.iter_mut().find(|q|q.id=="verify").unwrap();
            q.params.extend([b(80),b(70)]);
            if let Terminator::Yield{next_args,..}=&mut q.terminator{next_args.extend([80,70,90]);}else{unreachable!()}
            for name in ["verify_ok","decision"]{
                let q=blocks.iter_mut().find(|q|q.id==name).unwrap();
                let pos=q.params.iter().position(|p|p.id==2).unwrap();
                q.params.splice(pos..pos,[b(80),b(70),b(90)]);
                match &mut q.terminator{
                    Terminator::Branch{true_args,..} if name=="verify_ok"=>{*true_args=vec![81,80,70,90,2];},
                    Terminator::Branch{if_false,false_args,..} if name=="decision"=>{
                        *if_false="carry_init".into();*false_args=vec![70,90,80];
                    },
                    _=>unreachable!()
                }
            }
            blocks.push(block("carry_init",vec![b(70),b(90),b(80)],
                vec![i(71,Op::ConstU32(5))],jump("single_call",args())));
            // For the incremental arm, use a separate copy of the shared
            // filtering chain to avoid re-entering the five-label loop.
            let names=["single_call","single_ok","single_decode","deep_call","deep_ok","deep_decode","intersect"];
            let rename=|s:&mut String|{if names.contains(&s.as_str()){*s=format!("carry_{s}");}};
            let mut copied=names.iter().map(|name|blocks.iter().find(|q|q.id==*name).unwrap().clone()).collect::<Vec<_>>();
            for q in &mut copied{
                rename(&mut q.id);
                match &mut q.terminator{
                    Terminator::Yield{next,..}=>rename(next),
                    Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                    Terminator::Jump{target,args}=>{assert_eq!(target,"filter_loop");*target="carry_save".into();*args=vec![70,90,203];},
                    _=>unreachable!()
                }
            }
            blocks.extend(copied);
            let q=blocks.iter_mut().find(|q|q.id=="carry_init").unwrap();q.terminator=jump("carry_single_call",args());
            blocks.extend([
                block("carry_save",vec![b(70),b(90),b(80)],vec![i(10,literal(b"/self/b39-challenge-live")),i(11,Op::ConstU32(u32::MAX)),
                    i(12,Op::Sha256(70)),i(13,Op::Concat(90,12)),i(14,Op::Concat(13,80))],
                    y(WorldCall::Write,vec![10,14,11],"carry_saved",vec![])),
                block("carry_saved",vec![b(2)],ok(),guard(13,"contradiction",vec![])),
            ]);
        }
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks}]};
        p.validate().expect("B39 active challenge acquisition");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_active_challenge(){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let single=b39_single_depth_filter();let mh=single.content_hash().unwrap();
        let deep=b39_factored_depth_filter();let bh=deep.content_hash().unwrap();
        let score=b39_packed_prior_agreement_tool();let sh=score.content_hash().unwrap();
        let root=b39_active_challenge_root(&oh,&mh,&bh,&sh,true);let rh=root.content_hash().unwrap();
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        for ordinal in [1usize,10,19,28]{for changed in [false,true]{
            let prior=b39_ordinal_rule(ordinal);
            let truth=|x:&[u8]|{let y=b39_rule_value(prior,x);let last=u32::from(*x.last().unwrap());if changed{(y^last)+last}else{y}};
            let mut labels=observations.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            assert!(labels.iter().all(|e|b39_rule_value(prior,&e.input)==e.output));
            let initial=serde_json::to_vec(&labels).unwrap();
            let pred=|row:usize,k:usize,x:&[u8]|{
                let mut d=prior.to_vec();
                if row==0{d.extend([(k/4) as u8,(k%4) as u8]);b39_append_expression_value(&d,x)}
                else{let a=row-1;d.extend([(a/4) as u8,(a%4) as u8,(k/4) as u8,(k%4) as u8]);b39_double_expression_value(&d,x)}
            };
            let mut masks=labels.iter().map(|e|{
                let mut m=vec![0u8;9];for row in 0..9{for k in 0..8{if pred(row,k,&e.input)==e.output{m[row]|=1<<k;}}}m
            }).collect::<Vec<_>>();
            let mut live=vec![255u8;9];for m in &masks{for (a,b) in live.iter_mut().zip(m){*a&=*b;}}
            let scores=menu.iter().map(|x|{let mut n=0u32;for row in 0..9{for k in 0..8{
                if live[row]&(1<<k)!=0&&pred(row,k,x)==b39_rule_value(prior,x){n+=1;}
            }}n}).collect::<Vec<_>>();
            let chosen=(0..4).min_by_key(|&k|(scores[k],k)).unwrap();
            let q=menu[chosen].clone();assert_eq!(truth(&q)!=b39_rule_value(prior,&q),changed);
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),(format!("/self/versions/{mh}"),single.canonical_bytes()),
                (format!("/self/versions/{bh}"),deep.canonical_bytes()),(format!("/self/versions/{sh}"),score.canonical_bytes()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut s=0usize;let mut d=0usize;let mut scored=0usize;let mut requested=false;let mut verified=false;let mut reads=0usize;let mut carried=false;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));assert_eq!(t.code,Code::Ok,"active challenge ordinal={ordinal} changed={changed} step={} spent={fees} continuation={:?}",w.state.step,w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().map(|c|(&c.block,c.pc)));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>assert_eq!(t.payload,prior),
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(t.payload,serde_json::to_vec(&labels).unwrap());reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==mh||program_hash==bh=>{
                        let (k,range)=if program_hash==mh{assert_eq!(s,d);let k=s;s+=1;(k,0..1)}else{assert_eq!(s,d+1);let k=d;d+=1;(k,1..9)};
                        let mut e=prior.to_vec();e.extend(serde_json::to_vec(&labels[k]).unwrap());assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(masks[k][range].to_vec()));
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert_eq!((s,d),(5,5));assert!(!requested&&scored<4);
                        let mut e=prior.to_vec();e.extend(&live);e.extend(&menu[scored]);assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(scores[scored]));scored+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_CHALLENGE=>{
                        assert!(!requested&&scored==4);assert_eq!(bytes,q);assert_eq!(expected_version,None);requested=true;
                        labels.push(TransformExample{input:bytes.clone(),output:truth(&bytes)});
                        let mut m=vec![0u8;9];for row in 0..9{for k in 0..8{if pred(row,k,&bytes)==truth(&bytes){m[row]|=1<<k;}}}masks.push(m);
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&labels).unwrap(),expected_version:Some(0)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                        assert!(requested&&!verified);assert_eq!(reads,2);
                        let mut e=prior.to_vec();e.extend(&q);assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(b39_rule_value(prior,&q)));verified=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/b39-challenge-live"=>{
                        assert!(changed&&verified&&!carried);assert_eq!((s,d),(6,6));
                        assert_eq!(expected_version,None);
                        let mut expected=prior.to_vec();
                        use sha2::Digest as _;
                        expected.extend(sha2::Sha256::digest(serde_json::to_vec(&labels).unwrap()));
                        expected.extend(live.iter().zip(&masks[5]).map(|(a,b)|a&b));
                        assert_eq!(bytes,expected);assert_eq!(bytes.len(),45);carried=true;
                    },
                    None=>{},_=>panic!("unexpected active challenge action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(requested&&verified);assert_eq!(carried,changed);
            assert_eq!((s,d,scored,reads),if changed{(6,6,4,2)}else{(5,5,4,2)});
            assert!(!w.state.objects.contains_key(B39_RULE)&&!w.state.objects.contains_key(B39_EXPANDED_RULE));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(u32::from(changed))));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_ACTIVE_CHALLENGE ordinal={ordinal} changed={changed} scores={scores:?} chosen={q:?} setup_A={setup} total_A={fees} root_B={} steps={} replay=true",root.canonical_bytes().len(),w.state.step);
        }}
    }
