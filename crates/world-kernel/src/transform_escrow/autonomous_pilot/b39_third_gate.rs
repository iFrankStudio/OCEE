
    // B39f.5c: only exact emptiness of both lower-depth domains permits
    // the third-depth screen. Use the same immutable evidence snapshot
    // for the gate and the subsequent screen. Nonempty means defer to
    // the lower-depth path, not claim a lower-depth recovery succeeded.
    fn b39_gated_third_screening_root(joint:&str,filter:&str)->Program{
        let mut p=b39_third_screening_root(filter);
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let ctx=||vec![b(70),b(90),b(80),u(71)];
        let args=||vec![70,90,80,71];
        let feedback=||{let mut p=ctx();p.push(b(2));p};
        let fa=||{let mut a=args();a.push(2);a};
        let q=blocks.iter_mut().find(|q|q.id=="init").unwrap();
        q.instructions.iter_mut().find(|i|i.id==80).unwrap().op=literal(&[255u8;9]);
        q.terminator=jump("lower_loop",args());
        blocks.extend([
            block("lower_loop",ctx(),vec![],Terminator::RepeatBounded{limit:6,body:"lower_call".into(),body_args:args(),
                done:"lower_decide".into(),done_args:vec![70,90,80]}),
            block("lower_call",ctx(),vec![i(10,Op::JsonIndex(70,71)),i(11,Op::Concat(90,10)),i(12,literal(joint.as_bytes()))],
                y(WorldCall::Exec,vec![12,11],"lower_ok",args())),
            block("lower_ok",feedback(),vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))],
                guard(13,"lower_decode",fa())),
            block("lower_decode",feedback(),vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),
                i(85,Op::JsonFieldBytes(11,12)),i(13,Op::Len(85)),i(14,Op::ConstU32(9)),i(15,Op::EqU32(13,14))],
                guard(15,"lower_intersect",vec![70,90,80,71,85])),
            block("lower_intersect",{let mut p=ctx();p.push(b(85));p},{
                let mut v=vec![i(10,Op::ConstU32(1)),i(72,Op::Add(71,10))];
                let mut bytes=vec![];
                for k in 0..9u32{
                    let n=100+5*k;
                    v.extend([i(n,Op::ConstU32(k)),i(n+1,Op::ByteAt(80,n)),i(n+2,Op::ByteAt(85,n)),i(n+3,Op::And(n+1,n+2)),i(n+4,Op::PackByte(n+3))]);bytes.push(n+4);
                }
                v.extend([i(200,Op::Concat4(bytes[0],bytes[1],bytes[2],bytes[3])),i(201,Op::Concat4(bytes[4],bytes[5],bytes[6],bytes[7])),
                    i(202,Op::Concat(200,201)),i(203,Op::Concat(202,bytes[8]))]);v
            },jump("lower_loop",vec![70,90,203,72])),
            block("lower_decide",vec![b(70),b(90),b(80)],vec![i(10,literal(&[0u8;9])),i(11,Op::EqBytes(80,10))],
                Terminator::Branch{condition:11,if_true:"third_init".into(),true_args:vec![70,90],if_false:"defer_lower".into(),false_args:vec![]}),
            block("third_init",vec![b(70),b(90)],vec![i(80,literal(&[255u8;64])),i(71,Op::ConstU32(0))],jump("samples",args())),
            block("defer_lower",vec![],vec![i(1,Op::ConstU32(0))],Terminator::Return{value:1})
        ]);
        p.validate().expect("B39 zero-lower-depth gated screening");p
    }

    #[test]
    fn s29_b39_depth_handoff_native_third_gate(){
        let joint=b39_joint_depth_filter();let jh=joint.content_hash().unwrap();
        let filter=b39_third_live_filter();let fh=filter.content_hash().unwrap();
        let root=b39_gated_third_screening_root(&jh,&fh);let rh=root.content_hash().unwrap();
        let prior=b39_ordinal_rule(1);
        let obs=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0],vec![0,3]];
        for depth in 1..=3u32{
            let truth=|x:&[u8]|b39_rule_value(prior,x)+depth*u32::from(*x.last().unwrap());
            let examples=obs.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            let labels=serde_json::to_vec(&examples).unwrap();
            let prediction=|edits:&[usize],x:&[u8]|{
                let f=[x.len() as u32,x.iter().fold(0u8,|a,&v|a^v) as u32,u32::from(x[0]),u32::from(*x.last().unwrap())];
                edits.iter().fold(b39_rule_value(prior,x),|a,&e|if e<4{a+f[e]}else{a^f[e%4]})
            };
            let mut lower=vec![255u8;9];let mut lower_calls=vec![];
            for (k,x) in obs.iter().enumerate(){
                let mut m=vec![0u8;9];
                for a in 0..8usize{
                    if prediction(&[a],x)==truth(x){m[0]|=1u8<<a;}
                    for b in 0..8usize{if prediction(&[a,b],x)==truth(x){m[1+a]|=1u8<<b;}}
                }
                for (a,b) in lower.iter_mut().zip(&m){*a&=*b;}
                let mut input=prior.to_vec();input.extend(serde_json::to_vec(&examples[k]).unwrap());lower_calls.push((input,m));
            }
            let expand=depth==3;
            assert_eq!(lower.iter().all(|&v|v==0),expand);
            if depth==2{assert_eq!(lower[0],0);assert_eq!(lower[1..].iter().map(|b|b.count_ones()).sum::<u32>(),2);}
            if depth==1{assert_eq!(lower[0].count_ones(),1);}
            let mut live=vec![255u8;64];let mut third_calls=vec![];
            if expand{
                for k in [5usize,0,1,2,3,4]{
                    let x=&obs[k];let mut next=live.clone();
                    for n in 0..512usize{if prediction(&[n/64,(n/8)%8,n%8],x)!=truth(x){next[n/8]&=!(1u8<<(n%8));}}
                    for row in (0..64usize).step_by(4){
                        if live[row..row+4].iter().all(|&v|v==0){continue;}
                        let mut input=prior.to_vec();input.extend(&live[row..row+4]);input.push(row as u8);input.extend(serde_json::to_vec(&examples[k]).unwrap());
                        third_calls.push((input,next[row..row+4].to_vec()));
                    }
                    live=next;
                }
                assert_eq!(third_calls.len(),32);
            }
            let mut record=prior.to_vec();record.extend(live);use sha2::Digest as _;record.extend(sha2::Sha256::digest(&labels));
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{jh}"),joint.canonical_bytes()),
                (format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                (B39_OLD_CANDIDATE.into(),prior.to_vec()),(B39_EXAMPLES.into(),labels.clone()),("/self/active".into(),rh.as_bytes().to_vec())]{
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut lc=0usize;let mut tc=0usize;let mut saved=0usize;
            while w.state.step<256{
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                assert_eq!(t.code,Code::Ok,"depth={depth} lower={lc} third={tc} fees={fees} step={}",w.state.step);
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>assert_eq!(t.payload,prior.to_vec()),
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>assert_eq!(t.payload,labels),
                    Some(Action::Exec{program_hash,input,..}) if program_hash==jh=>{
                        let (expected,mask)=&lower_calls[lc];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));lc+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                        assert!(expand&&lc==6);let (expected,mask)=&third_calls[tc];assert_eq!(&input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(mask.clone()));tc+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_THIRD_BOUND_MASK=>{
                        assert!(expand&&tc==third_calls.len());assert_eq!(bytes,record);assert_eq!(expected_version,None);saved+=1;
                    },
                    None=>{},_=>panic!("unexpected gated third screening action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                assert!(!w.state.objects.contains_key(B39_EXPANDED_RULE));
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert_eq!((lc,tc,saved),(6,third_calls.len(),usize::from(expand)));
            assert_eq!(w.state.objects.contains_key(B39_THIRD_BOUND_MASK),expand);
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(u32::from(expand))));
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("B39_THIRD_GATE depth={depth} lower_single={} lower_double={} third_calls={tc} expanded={expand} setup_A={setup} total_A={fees} steps={} replay=true",
                lower[0].count_ones(),lower[1..].iter().map(|b|b.count_ones()).sum::<u32>(),w.state.step);
        }
    }
