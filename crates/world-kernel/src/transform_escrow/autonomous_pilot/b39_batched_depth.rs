
    // Evaluate all 64 ordered two-edit candidates against one observed
    // example. The input contains the actual old descriptor, not a target.
    fn b39_batched_depth_filter()->Program{
        let i=|id,op|Instruction{id,op};
        let mut ins=vec![
            i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(2)),i(4,Op::ConstU32(3)),i(5,Op::ConstU32(4)),
            i(6,Op::Len(0)),i(7,Op::Sub(6,5)),i(8,Op::Slice(0,5,7)),
            i(9,literal(b"input")),i(10,Op::JsonFieldBytes(8,9)),i(11,literal(b"output")),i(12,Op::JsonFieldU32(8,11)),
            i(13,Op::Len(10)),i(14,Op::XorFold(10)),i(15,Op::ByteAt(10,1)),
            i(16,Op::Sub(13,2)),i(17,Op::ByteAt(10,16)),
            i(18,Op::PackByte(13)),i(19,Op::PackByte(14)),i(20,Op::PackByte(15)),i(21,Op::PackByte(17)),
            i(22,Op::Concat4(18,19,20,21)),
            i(23,Op::ByteAt(0,1)),i(24,Op::ByteAt(0,2)),i(25,Op::ByteAt(0,3)),i(26,Op::ByteAt(0,4)),
            i(27,Op::ByteAt(22,23)),i(28,Op::ByteAt(22,24)),
            i(29,Op::And(26,2)),i(30,Op::Div(26,3)),i(31,Op::Sub(1,29)),i(32,Op::Sub(1,30)),
            i(33,Op::And(13,31)),i(34,Op::Add(13,13)),i(35,Op::And(34,32)),i(36,Op::Add(33,35)),
            i(37,Op::Add(27,28)),i(38,Op::Xor(27,28)),i(39,Op::Sub(1,25)),i(40,Op::Sub(25,2)),
            i(41,Op::And(38,39)),i(42,Op::And(37,40)),i(43,Op::Add(41,42)),i(44,Op::Add(43,36)),
            i(45,Op::ConstU32(0x80000000))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let features=[13,14,15,17];let mut first=vec![];
        for o in 0..2{for f in features{first.push(emit(if o==0{Op::Add(44,f)}else{Op::Xor(44,f)}));}}
        let mut bytes=vec![];
        for a in first{
            let mut flags=vec![];
            for o in 0..2{for f in features{
                let value=emit(if o==0{Op::Add(a,f)}else{Op::Xor(a,f)});
                let diff=emit(Op::Xor(value,12));let minus=emit(Op::Sub(diff,2));
                let bit=emit(Op::And(minus,45));flags.push(emit(Op::Div(bit,45)));
            }}
            let mut acc=flags[7];
            for &f in flags[..7].iter().rev(){let double=emit(Op::Add(acc,acc));acc=emit(Op::Add(double,f));}
            bytes.push(emit(Op::PackByte(acc)));
        }
        let lo=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let hi=emit(Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7]));
        let result=emit(Op::Concat(lo,hi));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,terminator:Terminator::Return{value:result}}]}]};
        p.validate().expect("B39 batched depth mask");p
    }

    // B39f.3k: same forward predictions and same bounded-label equality
    // arithmetic as the validated batch filter. Div(x, 2^31) is already
    // exactly the high bit of a U32; the preceding And is redundant.
    fn b39_compact_depth_filter()->Program{
        let mut p=b39_batched_depth_filter();
        let block=&mut p.functions[0].blocks[0];
        let redundant=block.instructions.iter().filter_map(|i|match i.op{
            Op::And(a,45) if i.id>=100=>Some((i.id,a)),
            _=>None,
        }).collect::<std::collections::BTreeMap<_,_>>();
        assert_eq!(redundant.len(),64);
        for i in &mut block.instructions{
            if let Op::Div(a,45)=&mut i.op{
                if let Some(&source)=redundant.get(a){*a=source;}
            }
        }
        block.instructions.retain(|i|!redundant.contains_key(&i.id));
        p.validate().expect("B39 compact depth mask");p
    }

    // B39f.3l: factor the second edit into eight inverse targets.
    // Contract: a valid prior and 1..=255 input bytes imply all predictions
    // are <= 6*255=1530. Reject labels >=2048 before bounded equality.
    // For Add, (label-feature) mod 2048 is sufficient: both the actual
    // prediction and the admitted label are below 2048. For XOR, inversion
    // is exact. All 64 ordered candidate bits are still evaluated.
    fn b39_factored_depth_filter()->Program{
        let mut p=b39_compact_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let entry=&mut blocks[0];
        entry.instructions.retain(|i|i.id<100);
        entry.instructions.extend([
            Instruction{id:46,op:Op::ConstU32(2048)},
            Instruction{id:47,op:Op::Div(12,46)},
            Instruction{id:48,op:Op::EqU32(47,1)},
        ]);
        let ctx=vec![44,13,14,15,17,12,2,45];
        entry.terminator=Terminator::Branch{condition:48,if_true:"compare".into(),
            true_args:ctx.clone(),if_false:"empty".into(),false_args:vec![]};
        let mut ins=vec![Instruction{id:49,op:Op::ConstU32(2047)}];
        let mut next=100u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(Instruction{id,op});id};
        let features=[13,14,15,17];
        let mut first=vec![];let mut inverse=vec![];
        for o in 0..2{for f in features{
            first.push(emit(if o==0{Op::Add(44,f)}else{Op::Xor(44,f)}));
            let z=emit(if o==0{Op::Sub(12,f)}else{Op::Xor(12,f)});
            inverse.push(if o==0{emit(Op::And(z,49))}else{z});
        }}
        let mut bytes=vec![];
        for a in first{
            let mut flags=vec![];
            for &z in &inverse{
                let d=emit(Op::Xor(a,z));
                let minus=emit(Op::Sub(d,2));
                flags.push(emit(Op::Div(minus,45)));
            }
            let mut acc=flags[7];
            for &f in flags[..7].iter().rev(){
                let double=emit(Op::Add(acc,acc));acc=emit(Op::Add(double,f));
            }
            bytes.push(emit(Op::PackByte(acc)));
        }
        let lo=emit(Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3]));
        let hi=emit(Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7]));
        let result=emit(Op::Concat(lo,hi));
        blocks.push(Block{id:"compare".into(),params:ctx.into_iter().map(|id|Param{id,ty:Type::U32}).collect(),
            instructions:ins,terminator:Terminator::Return{value:result}});
        blocks.push(Block{id:"empty".into(),params:vec![],instructions:vec![Instruction{id:1,op:literal(&[0u8;8])}],
            terminator:Terminator::Return{value:1}});
        p.validate().expect("B39 factored exact depth mask");p
    }

    // Only one set bit permits construction. The ordinal is decoded
    // arithmetically, with no table of complete expression descriptions.
    fn b39_batched_depth_selector()->Program{
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let mut ins=vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(4)),i(4,Op::ConstU32(8)),
            i(5,Op::Slice(0,1,3)),i(6,Op::Slice(0,3,4))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=1;let mut ordinal=1;
        for j in 0..64u32{
            let byte=emit(Op::ConstU32(j/8));let bit=emit(Op::ConstU32(1<<(j%8)));
            let x=emit(Op::ByteAt(6,byte));let masked=emit(Op::And(x,bit));let flag=emit(Op::Div(masked,bit));
            count=emit(Op::Add(count,flag));
            let m=emit(Op::Sub(1,flag));let k=emit(Op::ConstU32(j));
            let selected=emit(Op::And(m,k));ordinal=emit(Op::Add(ordinal,selected));
        }
        let unique=emit(Op::EqU32(count,2));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:ins,
                    terminator:Terminator::Branch{condition:unique,if_true:"one".into(),true_args:vec![5,ordinal],if_false:"none".into(),false_args:vec![]}},
                Block{id:"one".into(),params:vec![b(91),u(71)],instructions:vec![
                    i(10,Op::ConstU32(8)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                    i(13,Op::ConstU32(4)),i(14,Op::Div(11,13)),i(15,Op::Mod(11,13)),
                    i(16,Op::Div(12,13)),i(17,Op::Mod(12,13)),
                    i(18,Op::PackByte(14)),i(19,Op::PackByte(15)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
                    i(22,Op::Concat4(18,19,20,21)),i(90,Op::Concat(91,22))],
                    terminator:Terminator::Return{value:90}},
                Block{id:"none".into(),params:vec![],instructions:vec![i(1,literal(b""))],terminator:Terminator::Return{value:1}}
            ]}]};
        p.validate().expect("B39 batched unique descriptor");p
    }

    fn b39_compact_depth_selector()->Program{
        let i=|id,op|Instruction{id,op};let u=|id|Param{id,ty:Type::U32};let b=|id|Param{id,ty:Type::Bytes};
        let mut ins=vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(1)),i(3,Op::ConstU32(4)),i(4,Op::ConstU32(8)),
            i(5,Op::Slice(0,1,3)),i(6,Op::Slice(0,3,4)),i(7,Op::ConstU32(0x80000000))];
        let mut next=100u32;let mut emit=|op:Op|{let id=next;next+=1;ins.push(i(id,op));id};
        let mut count=1;let mut offset=1;let mut multi=1;let mut combined=1;
        for j in 0..8u32{
            let index=emit(Op::ConstU32(j));
            let x=emit(Op::ByteAt(6,index));
            let prev=emit(Op::Sub(x,2));
            let zero_bit=emit(Op::And(prev,7));
            let zero=emit(Op::Div(zero_bit,7));
            let nonzero=emit(Op::Sub(2,zero));
            count=emit(Op::Add(count,nonzero));
            let many=emit(Op::And(x,prev));
            multi=emit(Op::Add(multi,many));
            combined=emit(Op::Xor(combined,x));
            let weight=emit(Op::ConstU32(j*8));
            let mask=emit(Op::Sub(1,nonzero));
            let position=emit(Op::And(weight,mask));
            offset=emit(Op::Add(offset,position));
        }
        let mut ordinal=offset;
        for (group,weight) in [(0xaau32,1u32),(0xcc,2),(0xf0,4)]{
            let g=emit(Op::ConstU32(group));let x=emit(Op::And(combined,g));
            let prev=emit(Op::Sub(x,2));let bit=emit(Op::And(prev,7));
            let zero=emit(Op::Div(bit,7));let flag=emit(Op::Sub(2,zero));
            let mask=emit(Op::Sub(1,flag));let w=emit(Op::ConstU32(weight));
            let position=emit(Op::And(mask,w));ordinal=emit(Op::Add(ordinal,position));
        }
        // count=1 AND multi=0: both terms are nonnegative, so
        // (count-1)^2 is zero exactly at one nonzero byte.
        // Avoid multiplication: XOR with one is zero iff count is one.
        let different=emit(Op::Xor(count,2));
        let invalid=emit(Op::Add(different,multi));
        let unique=emit(Op::EqU32(invalid,1));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![b(0)],instructions:ins,
                    terminator:Terminator::Branch{condition:unique,if_true:"one".into(),true_args:vec![5,ordinal],if_false:"none".into(),false_args:vec![]}},
                Block{id:"one".into(),params:vec![b(91),u(71)],instructions:vec![
                    i(10,Op::ConstU32(8)),i(11,Op::Div(71,10)),i(12,Op::Mod(71,10)),
                    i(13,Op::ConstU32(4)),i(14,Op::Div(11,13)),i(15,Op::Mod(11,13)),
                    i(16,Op::Div(12,13)),i(17,Op::Mod(12,13)),
                    i(18,Op::PackByte(14)),i(19,Op::PackByte(15)),i(20,Op::PackByte(16)),i(21,Op::PackByte(17)),
                    i(22,Op::Concat4(18,19,20,21)),i(90,Op::Concat(91,22))],
                    terminator:Terminator::Return{value:90}},
                Block{id:"none".into(),params:vec![],instructions:vec![i(1,literal(b""))],terminator:Terminator::Return{value:1}}
            ]}]};
        p.validate().expect("B39 compact unique descriptor");p
    }

    fn b39_batched_depth_root(old:&str,mh:&str,vh:&str,bh:&str,sh:&str,dv:&str)->Program{
        let mut p=b39_second_depth_root(old,mh,vh,bh,dv);
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|!q.id.starts_with("deep_mut_")||matches!(q.id.as_str(),"deep_mut_read"|"deep_mut_status"|"deep_mut_init"));
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let ctx=||vec![b(70),b(91),b(80),u(71)];let args=||vec![70,91,80,71];
        let q=blocks.iter_mut().find(|q|q.id=="deep_mut_init").unwrap();
        q.instructions.truncate(4);q.instructions.extend([i(80,literal(&[255u8;8])),i(71,Op::ConstU32(0))]);
        q.terminator=jump("batch_loop",args());
        blocks.extend([
            block("batch_loop",ctx(),vec![],Terminator::RepeatBounded{limit:8,body:"batch_call".into(),body_args:args(),
                done:"batch_select".into(),done_args:vec![70,91,80]}),
            block("batch_call",ctx(),vec![i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(91,10)),i(12,literal(bh.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"batch_ok",args())),
            block("batch_ok",{let mut p=ctx();p.push(b(2));p},ok(),guard(13,"batch_decode",vec![70,91,80,71,2])),
            block("batch_decode",{let mut p=ctx();p.push(b(2));p},vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(85,Op::JsonFieldBytes(11,12)),
                i(13,Op::Len(85)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14))],guard(15,"batch_intersect",vec![70,91,80,71,85])),
            block("batch_intersect",{let mut p=ctx();p.push(b(85));p},{
                let mut x=vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))];let mut packed=vec![];
                for k in 0..8u32{let n=100+5*k;x.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),
                    i(n+2,Op::ByteAt(85,n)),i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);packed.push(n+4);}
                x.extend([i(200,Op::Concat4(packed[0],packed[1],packed[2],packed[3])),
                    i(201,Op::Concat4(packed[4],packed[5],packed[6],packed[7])),i(202,Op::Concat(200,201))]);x
            },jump("batch_loop",vec![70,91,202,72])),
            block("batch_select",vec![b(70),b(91),b(80)],vec![i(10,Op::Concat(91,80)),i(11,literal(sh.as_bytes()))],
                y(WorldCall::Exec,vec![11,10],"batch_select_ok",vec![70])),
            block("batch_select_ok",vec![b(70),b(2)],ok(),guard(13,"batch_select_decode",vec![70,2])),
            block("batch_select_decode",vec![b(70),b(2)],vec![
                i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(90,Op::JsonFieldBytes(11,12)),
                i(13,Op::Len(90)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14)),i(71,Op::ConstU32(0))],
                guard(15,"deep_verify_loop",vec![70,90,71]))
        ]);
        p.validate().expect("B39 batch depth root");p
    }

    #[test]
    fn s29_b39_batched_depth_native(){b39_depth_native_matrix(false);}
    #[test]
    fn s29_b39_compact_depth_native(){b39_depth_native_matrix(true);}
    fn b39_depth_native_matrix(compact:bool){
        let old=b39_rule_interpreter();let oh=old.content_hash().unwrap();
        let one=b39_append_expression_interpreter(false);let mh=one.content_hash().unwrap();
        let verify=b39_append_expression_interpreter(true);let vh=verify.content_hash().unwrap();
        let two=b39_batched_depth_filter();let dm=two.content_hash().unwrap();
        let selector=if compact{b39_compact_depth_selector()}else{b39_batched_depth_selector()};let sh=selector.content_hash().unwrap();
        let deep_verify=b39_double_expression_interpreter(true);let dv=deep_verify.content_hash().unwrap();
        let root=b39_batched_depth_root(&oh,&mh,&vh,&dm,&sh,&dv);let rh=root.content_hash().unwrap();
        println!("B39_BATCH_DEPTH_SIZE compact={compact} root={rh} bytes={} blocks={} deep_screen_B={} deep_verify_B={} selector_B={}",
            root.canonical_bytes().len(),root.functions[0].blocks.len(),two.canonical_bytes().len(),deep_verify.canonical_bytes().len(),selector.canonical_bytes().len());
        for ordinal in [1usize,19]{for mode in 0..3usize{
            let negative=mode==1;let shallow=mode==2;
            let prior=b39_ordinal_rule(ordinal);
            let mut target=prior.to_vec();target.extend(if shallow{vec![1,3]}else{vec![0,3,0,3]});
            let truth=|x:&[u8]|{
                let base=b39_rule_value(prior,x);let last=*x.last().unwrap() as u32;
                if shallow{base^last}else{base+last+last}
            };
            let inputs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
            let mut examples=inputs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            assert!(examples[..5].iter().all(|e|b39_rule_value(prior,&e.input)==e.output));
            assert_ne!(b39_rule_value(prior,&examples[5].input),examples[5].output);
            let six=serde_json::to_vec(&examples).unwrap();
            let q7=vec![0,3,0];examples.push(TransformExample{input:q7.clone(),output:truth(&q7)});
            let seven=serde_json::to_vec(&examples).unwrap();
            let q8=vec![1];assert!(!examples.iter().any(|e|e.input==q8));
            if !shallow{examples.push(TransformExample{input:q8.clone(),output:if negative{99}else{truth(&q8)}});}
            let eight=serde_json::to_vec(&examples).unwrap();
            let mut first_calls=vec![];let mut first_survivors=vec![];
            for o in 0..2u8{for k in 0..4u8{
                let mut d=prior.to_vec();d.extend([o,k]);let mut fits=true;
                for e in &examples[..7]{
                    let pred=b39_append_expression_value(&d,&e.input);
                    let mut input=d.clone();input.extend(&e.input);first_calls.push((input,pred));
                    if pred!=e.output{fits=false;break;}
                }
                if fits{first_survivors.push(d);}
            }}
            assert_eq!(first_survivors,if shallow{vec![target.clone()]}else{vec![]});
            assert_eq!(first_calls.len(),if shallow{27}else{26});
            let mut masks=vec![];let mut live=vec![255u8;8];
            if !shallow{
                for e in &examples{
                    let mut mask=vec![0u8;8];
                    for a in 0..8u8{for b in 0..8u8{
                        let mut d=prior.to_vec();d.extend([a/4,a%4,b/4,b%4]);
                        if b39_double_expression_value(&d,&e.input)==e.output{mask[a as usize]|=1<<b;}
                    }}
                    masks.push(mask);
                }
                let mut intersection=vec![255u8;8];
                for m in &masks{for (a,b) in intersection.iter_mut().zip(m){*a&=*b;}}
                let mut survivors=vec![];
                for a in 0..8u8{for b in 0..8u8{
                    if intersection[a as usize]&(1<<b)!=0{
                        let mut d=prior.to_vec();d.extend([a/4,a%4,b/4,b%4]);survivors.push(d);
                    }
                }}
                assert_eq!(survivors,if negative{vec![]}else{vec![target.clone()]});
            }
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut fees=0u64;let mut response=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),
                (format!("/self/versions/{mh}"),one.canonical_bytes()),(format!("/self/versions/{vh}"),verify.canonical_bytes()),
                (format!("/self/versions/{dm}"),two.canonical_bytes()),(format!("/self/versions/{dv}"),deep_verify.canonical_bytes()),
                (format!("/self/versions/{sh}"),selector.canonical_bytes()),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_EXAMPLES.into(),six.clone()),
                (B39_OLD_CANDIDATE.into(),prior.to_vec()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut old_calls=0usize;let mut old_reads=0usize;let mut reads=0usize;let mut requests=0usize;
            let mut first=0usize;let mut second=0usize;let mut selections=0usize;let mut trials=0usize;let mut execs=0usize;
            let mut saved=false;let mut loaded=false;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok,"ordinal={ordinal} mode={mode} step={} spent={fees}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{
                        assert_eq!(t.payload,prior.to_vec());
                        assert_eq!(old_reads,requests);old_reads+=1;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(reads,requests);
                        assert_eq!(t.payload,match reads{0=>six.clone(),1=>seven.clone(),2 if !shallow=>eight.clone(),_=>panic!("extra evidence read")});reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                        assert_eq!((old_calls,old_reads,reads),(0,1,1));
                        let mut expected=prior.to_vec();expected.extend(&examples[5].input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(b39_rule_value(prior,&examples[5].input)));old_calls+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY||key==B39_DEEP_QUERY=>{
                        assert_eq!(expected_version,None);
                        let payload=if requests==0{
                            assert_eq!(key,B39_EXPANSION_QUERY);assert_eq!(bytes,q7);assert_eq!(old_calls,1);seven.clone()
                        }else{
                            assert_eq!(requests,1);assert!(!shallow&&first==first_calls.len()&&second==0);
                            assert_eq!(key,B39_DEEP_QUERY);assert_eq!(bytes,q8);eight.clone()
                        };
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:payload,expected_version:Some(requests as u64)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);
                        let cost=t.gas_charged+t.vm_gas_charged;response+=cost;fees+=cost;requests+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==mh=>{
                        assert_eq!((requests,old_reads),(1,2));assert!(first<first_calls.len()&&second==0&&trials==0);
                        let (expected,pred)=&first_calls[first];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(*pred));first+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dm=>{
                        assert!(!shallow&&first==first_calls.len()&&second<masks.len()&&trials==0&&selections==0);
                        assert_eq!((requests,old_reads),(2,3));
                        let mut expected=prior.to_vec();expected.extend(serde_json::to_vec(&examples[second]).unwrap());
                        assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(masks[second].clone()));
                        for (a,b) in live.iter_mut().zip(&masks[second]){*a&=*b;}second+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh=>{
                        assert!(!shallow&&second==8&&selections==0&&trials==0);
                        let mut expected=prior.to_vec();expected.extend(&live);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if negative{vec![]}else{target.clone()}));selections+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if (program_hash==vh||program_hash==dv)&&!saved=>{
                        assert!(!negative&&first==first_calls.len()&&second==masks.len()&&selections==usize::from(!shallow)&&trials<examples.len());
                        assert_eq!(program_hash,if shallow{vh.clone()}else{dv.clone()});
                        let e=&examples[trials];let mut expected=target.clone();expected.extend(&e.input);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(e.output));trials+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(!negative&&!saved&&trials==examples.len());assert_eq!(bytes,target);assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(t.payload,target);loaded=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh||program_hash==dv=>{
                        assert!(saved&&loaded&&execs<24);assert_eq!(program_hash,if shallow{vh.clone()}else{dv.clone()});
                        let x=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=target.clone();expected.extend(&x);
                        assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));execs+=1;
                    },
                    None=>{},_=>panic!("unexpected second depth action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((old_calls,old_reads,reads,requests),if shallow{(1,2,2,1)}else{(1,3,3,2)});
            assert_eq!((first,second,selections),(first_calls.len(),masks.len(),usize::from(!shallow)));
            assert_eq!((trials,execs),if negative{(0,0)}else{(examples.len(),24)});
            assert_eq!((saved,loaded,w.state.objects.contains_key(B39_EXPANDED_RULE)),(!negative,!negative,!negative));
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if negative{u32::MAX}else{24})));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_BATCH_DEPTH compact={compact} ordinal={ordinal} mode={mode} requests={requests} first_calls={first} second_calls={second} selections={selections} trials={trials} correct={execs} wrong=0 published={saved} setup_A={setup} response_A={response} total_A={fees} replay=true");
        }}
    }
