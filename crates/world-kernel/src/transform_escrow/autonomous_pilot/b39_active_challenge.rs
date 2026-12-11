
    // B39f.3z: share feature extraction and first-edit predictions across
    // the one- and two-edit filters. Exact output = single byte || deep8.
    fn b39_joint_depth_filter()->Program{
        let mut p=b39_factored_depth_filter();
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="compare").unwrap();
        let first=[13u32,14,15,17].iter().map(|&f|q.instructions.iter().find(|i|i.op==Op::Add(44,f)).unwrap().id)
            .chain([13u32,14,15,17].iter().map(|&f|q.instructions.iter().find(|i|i.op==Op::Xor(44,f)).unwrap().id))
            .collect::<Vec<_>>();
        let result=match q.terminator{Terminator::Return{value}=>value,_=>unreachable!()};
        let mut next=1000u32;
        let mut emit=|op:Op|{let id=next;next+=1;q.instructions.push(Instruction{id,op});id};
        let mut flags=vec![];
        for a in first{
            let d=emit(Op::Xor(a,12));let minus=emit(Op::Sub(d,2));flags.push(emit(Op::Div(minus,45)));
        }
        let mut acc=flags[7];
        for &flag in flags[..7].iter().rev(){let double=emit(Op::Add(acc,acc));acc=emit(Op::Add(double,flag));}
        let single=emit(Op::PackByte(acc));let both=emit(Op::Concat(single,result));
        q.terminator=Terminator::Return{value:both};
        let q=blocks.iter_mut().find(|q|q.id=="empty").unwrap();
        q.instructions[0].op=literal(&[0u8;9]);
        p.validate().expect("B39 joint exact depth mask");p
    }


    // B39f.4c: select a unique one-edit descriptor, or when its mask
    // is empty, a unique two-edit descriptor. Never treat ambiguity as zero.
    fn b39_bound_depth_selector()->Program{
        let mut p=b39_compact_depth_selector();
        let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        blocks[0].id="double_entry".into();
        // The existing selector receives prior4||deep8, unchanged.
        blocks.splice(0..0,[
            Block{id:"entry".into(),params:vec![b(0)],instructions:vec![
                i(10,Op::ConstU32(4)),i(11,Op::ByteAt(0,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],
                terminator:Terminator::Branch{condition:13,if_true:"double_input".into(),true_args:vec![0],if_false:"single_input".into(),false_args:vec![0,11]}},
            Block{id:"double_input".into(),params:vec![b(0)],instructions:vec![
                i(10,Op::ConstU32(0)),i(11,Op::ConstU32(4)),i(12,Op::Slice(0,10,11)),i(13,Op::ConstU32(5)),
                i(14,Op::ConstU32(8)),i(15,Op::Slice(0,13,14)),i(16,Op::Concat(12,15))],
                terminator:Terminator::Jump{target:"double_entry".into(),args:vec![16]}},
            Block{id:"single_input".into(),params:vec![b(0),u(71)],instructions:vec![
                i(10,Op::ConstU32(1)),i(11,Op::Sub(71,10)),i(12,Op::And(71,11)),i(13,Op::ConstU32(0)),i(14,Op::EqU32(12,13))],
                terminator:Terminator::Branch{condition:14,if_true:"single_decode".into(),true_args:vec![0,71],if_false:"none".into(),false_args:vec![]}},
            Block{id:"single_decode".into(),params:vec![b(0),u(71)],instructions:{
                let table=(0..=255u32).map(|x|if x==0{0}else{x.trailing_zeros() as u8}).collect::<Vec<_>>();
                vec![i(10,literal(&table)),i(11,Op::ByteAt(10,71)),i(12,Op::ConstU32(4)),i(13,Op::Div(11,12)),
                    i(14,Op::Mod(11,12)),i(15,Op::PackByte(13)),i(16,Op::PackByte(14)),i(17,Op::Concat(15,16)),
                    i(18,Op::ConstU32(0)),i(19,Op::Slice(0,18,12)),i(20,Op::Concat(19,17))]
            },terminator:Terminator::Return{value:20}}
        ]);
        p.validate().expect("B39 bound depth selection");p
    }

    // B39f.3w: consume an internally produced, evidence-bound record in a
    // fresh active root. This isolated path accepts only a unique two-edit
    // survivor and zero one-edit survivors. It does not claim ambiguity
    // resolution or a complete learning lifecycle.
    fn b39_bound_recovery_root(old:&str,selector:&str,verify:&str,shallow:Option<&str>)->Program{
        let mut p=b39_active_recovery_root(old,selector,selector,verify);
        let blocks=&mut p.functions[0].blocks;
        blocks.retain(|q|q.id.starts_with("verify_")||matches!(q.id.as_str(),
            "save"|"save_ok"|"read_rule"|"rule_status"|"produce_init"|"produce_loop"|"produce_call"|"produce_ok"|"done"|"failed"));
        let q=blocks.iter_mut().find(|q|q.id=="verify_loop").unwrap();
        if let Terminator::RepeatBounded{limit,..}=&mut q.terminator{*limit=6;}else{unreachable!()}
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,if_false:"failed".into(),false_args:vec![]};
        let y=|call,args,next:&str,next_args|Terminator::Yield{call,args,next:next.into(),next_args};
        let status=||vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))];
        let strip=|out|vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),i(out,Op::Slice(2,11,12))];
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let entry=vec![
            block("entry",vec![b(0)],vec![i(10,literal(b"/self/b39-challenge-live"))],y(WorldCall::ReadBinary,vec![10],"record_status",vec![])),
            block("record_status",vec![b(2)],status(),guard(12,"record_read",vec![2])),
            block("record_read",vec![b(2)],{let mut v=strip(80);v.extend([i(20,Op::Len(80)),i(21,Op::ConstU32(45)),i(22,Op::EqU32(20,21))]);v},guard(22,"prior_request",vec![80])),
            block("prior_request",vec![b(80)],vec![i(10,literal(B39_OLD_CANDIDATE.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"prior_status",vec![80])),
            block("prior_status",vec![b(80),b(2)],status(),guard(12,"prior_bind",vec![80,2])),
            block("prior_bind",vec![b(80),b(2)],{let mut v=strip(90);v.extend([i(20,Op::ConstU32(0)),i(21,Op::ConstU32(4)),i(22,Op::Slice(80,20,21)),i(23,Op::EqBytes(22,90))]);v},guard(23,"labels_request",vec![80,90])),
            block("labels_request",vec![b(80),b(90)],vec![i(10,literal(B39_EXAMPLES.as_bytes()))],y(WorldCall::ReadBinary,vec![10],"labels_status",vec![80,90])),
            block("labels_status",vec![b(80),b(90),b(2)],status(),guard(12,"labels_bind",vec![80,90,2])),
            block("labels_bind",vec![b(80),b(90),b(2)],{let mut v=strip(70);v.extend([i(20,Op::ConstU32(4)),i(21,Op::ConstU32(32)),i(22,Op::Slice(80,20,21)),
                i(23,Op::Sha256(70)),i(24,Op::EqBytes(22,23))]);v},guard(24,"single_gate",vec![80,90,70])),
            block("single_gate",vec![b(80),b(90),b(70)],vec![i(10,Op::ConstU32(36)),i(11,Op::ByteAt(80,10)),i(12,Op::ConstU32(0)),i(13,Op::EqU32(11,12))],guard(13,"select",vec![80,90,70])),
            block("select",vec![b(80),b(90),b(70)],vec![i(10,Op::ConstU32(37)),i(11,Op::ConstU32(8)),i(12,Op::Slice(80,10,11)),i(13,Op::Concat(90,12)),i(14,literal(selector.as_bytes()))],
                y(WorldCall::Exec,vec![14,13],"select_ok",vec![70])),
            block("select_ok",vec![b(70),b(2)],ok(),guard(13,"select_decode",vec![70,2])),
            block("select_decode",vec![b(70),b(2)],vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"Bytes")),i(90,Op::JsonFieldBytes(11,12)),
                i(13,Op::Len(90)),i(14,Op::ConstU32(8)),i(15,Op::EqU32(13,14)),i(71,Op::ConstU32(0))],guard(15,"verify_loop",vec![70,90,71]))
        ];
        blocks.splice(0..0,entry);
        if let Some(shallow_hash)=shallow{
            let q=blocks.iter_mut().find(|q|q.id=="labels_bind").unwrap();
            if let Terminator::Branch{if_true,..}=&mut q.terminator{*if_true="select".into();}else{unreachable!()}
            blocks.retain(|q|q.id!="single_gate");
            let q=blocks.iter_mut().find(|q|q.id=="select").unwrap();
            q.instructions.iter_mut().find(|i|i.id==10).unwrap().op=Op::ConstU32(36);
            q.instructions.iter_mut().find(|i|i.id==11).unwrap().op=Op::ConstU32(9);
            // Clone the verified publication graph, with the independent
            // one-edit interpreter, for the shallow selected descriptor.
            let names=blocks.iter().filter(|q|q.id.starts_with("verify_")||matches!(q.id.as_str(),
                "save"|"save_ok"|"read_rule"|"rule_status"|"produce_init"|"produce_loop"|"produce_call"|"produce_ok"|"done"))
                .map(|q|q.id.clone()).collect::<std::collections::BTreeSet<_>>();
            let rename=|s:&mut String|{if names.contains(s){*s=format!("shallow_{s}");}};
            let mut copied=blocks.iter().filter(|q|names.contains(&q.id)).cloned().collect::<Vec<_>>();
            for q in &mut copied{
                rename(&mut q.id);
                for ins in &mut q.instructions{if ins.op==literal(verify.as_bytes()){ins.op=literal(shallow_hash.as_bytes());}}
                match &mut q.terminator{
                    Terminator::Jump{target,..}=>rename(target),
                    Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                    Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                    Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{},_=>unreachable!()
                }
            }
            blocks.extend(copied);
            let q=blocks.iter_mut().find(|q|q.id=="select_decode").unwrap();
            if let Terminator::Branch{if_false,false_args,..}=&mut q.terminator{*if_false="shallow_gate".into();*false_args=vec![70,90,71];}else{unreachable!()}
            blocks.push(block("shallow_gate",vec![b(70),b(90),Param{id:71,ty:Type::U32}],vec![
                i(10,Op::Len(90)),i(11,Op::ConstU32(6)),i(12,Op::EqU32(10,11))],guard(12,"shallow_verify_loop",vec![70,90,71])));
        }
        p.validate().expect("B39 evidence-bound recovery");p
    }


    // B39f.3s: isolated active challenge acquisition. Prior and five
    // observations are fixture inputs; no live masks, scores or query choice
    // are installed. Stop at contradiction decision, before any publication.
    fn b39_active_challenge_root(old:&str,single:&str,deep:&str,score:&str,carry:bool,next_root:Option<&str>,active_version:u32,joint:bool)->Program{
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
        // B39f.3y: full-lifecycle unchanged-rule control. A successful
        // finite challenge permits old-rule publication in this arm only.
        // This is not a proof of global semantic equivalence.
        if next_root.is_some()&&active_version==1{
            let valid=b39_active_recovery_root(old,old,old,old);
            let names=["save","save_ok","read_rule","rule_status","produce_init","produce_loop","produce_call","produce_ok","done"];
            let rename=|s:&mut String|{if names.contains(&s.as_str()){*s=format!("valid_{s}");}};
            let mut copied=valid.functions[0].blocks.iter().filter(|q|names.contains(&q.id.as_str())).cloned().collect::<Vec<_>>();
            for q in &mut copied{
                rename(&mut q.id);
                for ins in &mut q.instructions{if ins.op==literal(B39_EXPANDED_RULE.as_bytes()){ins.op=literal(B39_RULE.as_bytes());}}
                match &mut q.terminator{
                    Terminator::Jump{target,..}=>rename(target),
                    Terminator::Branch{if_true,if_false,..}=>{rename(if_true);rename(if_false);},
                    Terminator::RepeatBounded{body,done,..}=>{rename(body);rename(done);},
                    Terminator::Yield{next,..}=>rename(next),Terminator::Return{..}=>{},_=>unreachable!()
                }
            }
            blocks.extend(copied);
            let q=blocks.iter_mut().find(|q|q.id=="decision").unwrap();
            if let Terminator::Branch{if_true,true_args,..}=&mut q.terminator{
                *if_true="valid_save".into();*true_args=vec![90];
            }else{unreachable!()}
            blocks.retain(|q|q.id!="agree");
        }
        if joint{
            // Both existing filtering chains now receive the same 9-byte
            // exact mask from one paid call instead of two.
            for prefix in ["","carry_"]{
                let decode_name=format!("{prefix}single_decode");
                let intersect_name=format!("{prefix}intersect");
                let q=blocks.iter_mut().find(|q|q.id==decode_name).unwrap();
                q.instructions=decode(9);
                q.terminator=guard(15,&intersect_name,vec![70,90,80,71,85]);
                let q=blocks.iter_mut().find(|q|q.id==intersect_name).unwrap();
                q.params.retain(|p|p.id!=86);
                assert_eq!(q.instructions[0].op,Op::Concat(85,86));
                q.instructions.remove(0);
                for ins in &mut q.instructions{
                    if let Op::ByteAt(a,_) =&mut ins.op{if *a==10{*a=85;}}
                }
                blocks.retain(|q|!["deep_call","deep_ok","deep_decode"].iter().any(|s|q.id==format!("{prefix}{s}")));
            }
        }
        if let Some(next)=next_root{
            let q=blocks.iter_mut().find(|q|q.id=="carry_saved").unwrap();
            q.terminator=guard(13,"handoff",vec![]);
            blocks.push(block("handoff",vec![],vec![i(10,literal(b"/self/active")),i(11,literal(next.as_bytes())),i(12,Op::ConstU32(active_version))],
                y(WorldCall::Write,vec![10,11,12],"handoff_unreachable",vec![])));
            blocks.push(block("handoff_unreachable",vec![b(2)],vec![i(1,Op::ConstU32(u32::MAX))],Terminator::Return{value:1}));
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
        let joint=b39_joint_depth_filter();let jh=joint.content_hash().unwrap();
        let score=b39_packed_prior_agreement_tool();let sh=score.content_hash().unwrap();
        let sparse=b39_sparse_prior_agreement_tool();let sph=sparse.content_hash().unwrap();
        let selector=b39_compact_depth_selector();let dh=selector.content_hash().unwrap();
        let verify=b39_double_expression_interpreter(true);let vh=verify.content_hash().unwrap();
        let consumer=b39_bound_recovery_root(&oh,&dh,&vh,None);let ch=consumer.content_hash().unwrap();
        let multi=b39_bound_depth_selector();let msh=multi.content_hash().unwrap();
        let shallow=b39_append_expression_interpreter(true);let avh=shallow.content_hash().unwrap();
        let mixed_consumer=b39_bound_recovery_root(&oh,&msh,&vh,Some(&avh));let mch=mixed_consumer.content_hash().unwrap();
        let pair=b39_pair_disagreement_tool();let psh=pair.content_hash().unwrap();
        let pair_consumer=b39_adaptive_double_recovery_root(&oh,&dh,&vh,&psh,&jh);let pch=pair_consumer.content_hash().unwrap();
        let shared=b39_shared_depth_interpreter();let uvh=shared.content_hash().unwrap();
        let unified=b39_unified_recovery_root(&oh,&dh,&uvh,&psh,&jh);let uch=unified.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let partition=b39_growing_partition_tool();let ph=partition.content_hash().unwrap();
        let live_partition=b39_live_partition_tool();let lph=live_partition.content_hash().unwrap();
        let observations=[vec![0,0],vec![0],vec![1,0],vec![0,0,1,0],vec![3,0]];
        let menu=[vec![0,3],vec![0,5],vec![1,0,7],vec![1,2,7]];
        // B39f.4m: same unified installation, with two causal seventh-label controls.
        for arm in 0..24usize{for ordinal in [1usize,10,19,28]{for changed in [false,true]{
            if arm!=0&&arm!=4&&arm!=17&&!changed{continue;}
            if arm==17&&changed{continue;}
            // B39f.4n: cross-check the shared graph on a second prior for
            // each positive/retention route, using previously accepted
            // separate-graph conditions. Keep the new intervention controls
            // at ordinal 1 to isolate the structural generalization factor.
            if arm>=13&&ordinal!=1{
                let extra=match arm{13|14|15|17|18=>ordinal==10,16=>ordinal==28,_=>false};
                if !extra{continue;}
            }
            if (7..12).contains(&arm)&&ordinal>=19{continue;}
            if matches!(arm,10|11)&&ordinal!=1{continue;}
            if arm==12&&!matches!(ordinal,1|28){continue;}
            if matches!(arm,2|3)&&ordinal!=28{continue;}
            let full=arm>=4;let unified_case=arm>=13;let shallow_case=matches!(arm,5|6|13|14|21);let ambiguous=arm==7;
            let pair_zero=matches!(arm,10|19);let pair_stale=matches!(arm,11|20);
            let handoff_stale=matches!(arm,21|22);let outside_depth=arm==23;
            let recover=arm==1||(full&&changed&&!ambiguous&&!pair_zero&&!pair_stale&&!handoff_stale&&!outside_depth);let retain=full&&!changed;
            let pair_case=(8..12).contains(&arm)||matches!(arm,15|18|19|20);let adaptive_case=arm>=8;let expanded=(5..8).contains(&arm);let consumer_hash=if unified_case{&uch}else if adaptive_case{&pch}else if expanded{&mch}else{&ch};
            let root=b39_active_challenge_root(&oh,if full{&jh}else{&mh},&bh,if full{&sph}else{&sh},true,if arm==0{None}else{Some(consumer_hash)},u32::from(full),full);let rh=root.content_hash().unwrap();
            let learning=b39_handoff_learning_root(&oh,&fh,if unified_case{&lph}else{&ph},&rh);let lh=learning.content_hash().unwrap();
            let prior=b39_ordinal_rule(ordinal);
            let truth=|x:&[u8]|{let y=b39_rule_value(prior,x);let last=u32::from(*x.last().unwrap());if !changed{y}else if outside_depth{y+last+last+last}else if matches!(arm,5|13|21){y+last}else if matches!(arm,6|14){y^last}else if ambiguous||matches!(arm,8|10|11|15|19|20){y+last+last}else if matches!(arm,9|18){(y+last)^last}else{(y^last)+last}};
            let mut labels=observations.iter().map(|x|TransformExample{input:x.clone(),output:truth(x)}).collect::<Vec<_>>();
            assert!(labels.iter().all(|e|b39_rule_value(prior,&e.input)==e.output));
            let initial=serde_json::to_vec(&labels[..if full{3}else{5}]).unwrap();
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
            let frozen=labels.clone();if full{labels.truncate(3);}
            let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:30000,..Config::default()});
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();let mut fees=0u64;
            for (key,bytes) in [(format!("/self/versions/{oh}"),old.canonical_bytes()),(format!("/self/versions/{}",if full{&jh}else{&mh}),if full{joint.canonical_bytes()}else{single.canonical_bytes()}),
                (format!("/self/versions/{bh}"),deep.canonical_bytes()),(format!("/self/versions/{}",if full{&sph}else{&sh}),if full{sparse.canonical_bytes()}else{score.canonical_bytes()}),
                (format!("/self/versions/{rh}"),root.canonical_bytes()),(B39_OLD_CANDIDATE.into(),prior.to_vec()),
                (B39_EXAMPLES.into(),initial.clone()),("/self/active".into(),if full{lh.as_bytes().to_vec()}else{rh.as_bytes().to_vec()})]{
                if full&&(key==B39_OLD_CANDIDATE||key=="/self/active"||key==format!("/self/versions/{bh}")){continue;}
                let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            if full{
                for (key,bytes) in [(format!("/self/versions/{fh}"),filter.canonical_bytes()),(format!("/self/versions/{}",if unified_case{&lph}else{&ph}),if unified_case{live_partition.canonical_bytes()}else{partition.canonical_bytes()}),(format!("/self/versions/{lh}"),learning.canonical_bytes())]{
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
                assert!(!w.state.objects.contains_key(B39_OLD_CANDIDATE));
            }
            if arm!=0{
                for (key,bytes) in [(format!("/self/versions/{}",if expanded{&msh}else{&dh}),if expanded{multi.canonical_bytes()}else{selector.canonical_bytes()}),(format!("/self/versions/{}",if unified_case{&uvh}else{&vh}),if unified_case{shared.canonical_bytes()}else{verify.canonical_bytes()}),(format!("/self/versions/{consumer_hash}"),if unified_case{unified.canonical_bytes()}else if adaptive_case{pair_consumer.canonical_bytes()}else if expanded{mixed_consumer.canonical_bytes()}else{consumer.canonical_bytes()}),(format!("/self/versions/{avh}"),shallow.canonical_bytes())]{
                    if !expanded&&key==format!("/self/versions/{avh}"){continue;}
                    let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                    let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
                }
            }
            if adaptive_case{
                let a=Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{psh}"),bytes:pair.canonical_bytes(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            if full{
                let a=Action::Write{actor:ORGANISM_ID,key:"/self/active".into(),bytes:lh.as_bytes().to_vec(),expected_version:None};
                let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;
            }
            let setup=fees;let mut s=0usize;let mut d=0usize;let mut scored=0usize;let mut requested=false;let mut verified=false;let mut reads=0usize;let mut carried=false;let mut switched=false;let mut selected=false;let mut trials=0usize;let mut saved=false;let mut loaded=false;let mut outputs=0usize;
            let mut target=prior.to_vec();if matches!(arm,5|13|21){target.extend([0,3]);}else if matches!(arm,6|14){target.extend([1,3]);}else if ambiguous||matches!(arm,8|10|11|15|19|20){target.extend([0,3,0,3]);}else if matches!(arm,9|18){target.extend([0,3,1,3]);}else{target.extend([1,3,0,3]);}let mut record=vec![];let mut pair_scored=0usize;let mut pair_requested=false;
            let mut learned=!full;let mut learn_requests=0usize;let mut learn_trials=0usize;let mut learn_filters=0usize;let mut learn_scores=0usize;let mut candidate_written=false;
            let mut phase_cost=std::collections::BTreeMap::<&str,(u64,u64,u64)>::new();
            let mut response_cost=0u64;
            while w.state.step<256{
                let phase=if !learned{"learning"}else if saved{"production"}else if switched{
                    if selected{"verification"}else if pair_case&&!pair_requested{"discrimination"}
                    else if pair_case&&s<7{"incremental"}else{"selection"}
                }else if carried{"handoff"}else if !requested{"challenge_search"}else{"challenge_feedback"};
                let t=w.tick_autonomous(ORGANISM_ID);assert_eq!(t,replay.tick_autonomous(ORGANISM_ID));
                let e=phase_cost.entry(phase).or_default();e.0+=1;e.1+=t.gas_charged;e.2+=t.vm_gas_charged;
                if t.code!=Code::Ok{
                    println!("B39_LIFECYCLE_FAULT arm={arm} ordinal={ordinal} code={:?} setup_A={setup} response_A={response_cost} spent_before={fees} failing_A={} outputs={outputs} phases={phase_cost:?}",t.code,t.gas_charged+t.vm_gas_charged);
                }
                assert_eq!(t.code,Code::Ok,"active challenge arm={arm} ordinal={ordinal} changed={changed} outputs={outputs} setup_A={setup} step={} spent={fees} continuation={:?}",w.state.step,w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().map(|c|(&c.block,c.pc)));
                assert_eq!(t.a_credited,0);fees+=t.gas_charged+t.vm_gas_charged;
                if !learned{
                    match w.audit.last().unwrap().action.clone(){
                        Some(Action::Read{key,..}) if key==B39_EXAMPLES=>assert_eq!(t.payload,serde_json::to_vec(&labels).unwrap()),
                        Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                            assert!(learn_filters<labels.len());assert_eq!(input,serde_json::to_vec(&labels[learn_filters]).unwrap());
                            let e=&labels[learn_filters];let mut m=vec![0u8;7];
                            for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{m[j/8]|=1<<(j%8);}}
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(m));learn_filters+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==ph||program_hash==lph=>{
                            assert_eq!(program_hash,if unified_case{lph.clone()}else{ph.clone()});
                            // Exact independent partition audit over canonical live representatives.
                            assert!(input.len()>21);
                            let mut bins=std::collections::BTreeMap::<u32,u32>::new();
                            for j in b39_canonical_ordinals(){
                                if (input[j/8]&input[7+j/8]&input[14+j/8])&(1<<(j%8))!=0{
                                    *bins.entry(b39_rule_value(b39_ordinal_rule(j),&input[21..])).or_default()+=1;
                                }
                            }
                            assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(bins.values().copied().max().unwrap_or(0)));learn_scores+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST||key==B39_QUERY_REQUEST_2=>{
                            assert!(learn_requests<2);assert_eq!(key,if learn_requests==0{B39_QUERY_REQUEST}else{B39_QUERY_REQUEST_2});
                            assert_eq!(bytes,frozen[3+learn_requests].input);assert_eq!(expected_version,None);
                            labels.push(TransformExample{input:bytes.clone(),output:truth(&bytes)});
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&labels).unwrap(),expected_version:Some(learn_requests as u64)};
                            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;response_cost+=t.gas_charged+t.vm_gas_charged;learn_requests+=1;
                        },
                        Some(Action::Exec{program_hash,input,..}) if program_hash==oh=>{
                            assert!(learn_trials<5&&learn_requests==2);let mut expected=prior.to_vec();expected.extend(&labels[learn_trials].input);
                            assert_eq!(input,expected);assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(labels[learn_trials].output));learn_trials+=1;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key==B39_OLD_CANDIDATE=>{
                            assert!(!candidate_written&&learn_trials==5);assert_eq!(bytes,prior);assert_eq!(expected_version,None);candidate_written=true;
                        },
                        Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/active"=>{
                            assert!(candidate_written);assert_eq!(bytes,rh.as_bytes());assert_eq!(expected_version,Some(0));learned=true;
                            assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(&rh));assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
                            assert_eq!((learn_requests,learn_trials,learn_filters,learn_scores),(2,5,5,6));
                        },
                        None=>{},_=>panic!("unexpected initial learning action")
                    }
                    assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                    assert!(!w.state.objects.contains_key(B39_RULE)&&!w.state.objects.contains_key(B39_EXPANDED_RULE));
                    continue;
                }
                match w.audit.last().unwrap().action.clone(){
                    Some(Action::Read{key,..}) if key==B39_OLD_CANDIDATE=>{let expected=if switched&&arm==3{b39_ordinal_rule(19)}else{prior};assert_eq!(t.payload,expected);},
                    Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                        assert_eq!(t.payload,serde_json::to_vec(&labels).unwrap());reads+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==jh=>{
                        assert!(full);assert_eq!(s,d);let k=s;
                        let mut e=prior.to_vec();e.extend(serde_json::to_vec(&labels[k]).unwrap());assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(masks[k].clone()));
                        s+=1;d+=1;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==mh||program_hash==bh=>{
                        assert!(!full);
                        let (k,range)=if program_hash==mh{assert_eq!(s,d);let k=s;s+=1;(k,0..1)}else{assert_eq!(s,d+1);let k=d;d+=1;(k,1..9)};
                        let mut e=prior.to_vec();e.extend(serde_json::to_vec(&labels[k]).unwrap());assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(masks[k][range].to_vec()));
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==psh=>{
                        assert!(pair_case&&switched&&!pair_requested);assert_eq!(pair_scored,0);
                        let mut expected=prior.to_vec();expected.extend(&record[36..45]);expected.extend(&menu[1]);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(2));pair_scored+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANSION_QUERY=>{
                        assert!(pair_case&&switched&&!pair_requested);assert_eq!(pair_scored,1);assert_eq!(bytes,menu[1]);assert_eq!(expected_version,None);pair_requested=true;
                        assert!(!labels.iter().any(|e|e.input==bytes));
                        // Intervention controls: the new label can exclude both
                        // genuine survivors, or the existing evidence can change.
                        // Neither case permits publication. The synthetic label
                        // is explicitly not claimed to be a true-function result.
                        let output=if pair_zero{0x80000000}else{truth(&bytes)};
                        if pair_stale{labels[0].output+=1;}
                        labels.push(TransformExample{input:bytes.clone(),output});
                        let mut m=vec![0u8;9];for row in 0..9{for k in 0..8{if pred(row,k,&bytes)==output{m[row]|=1<<k;}}}masks.push(m);
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&labels).unwrap(),expected_version:Some(3)};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;response_cost+=t.gas_charged+t.vm_gas_charged;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==sh||program_hash==sph=>{
                        assert_eq!(program_hash,if full{sph.clone()}else{sh.clone()});
                        assert_eq!((s,d),(5,5));assert!(!requested&&scored<4);
                        let mut e=prior.to_vec();e.extend(&live);e.extend(&menu[scored]);assert_eq!(input,e);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(scores[scored]));scored+=1;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_CHALLENGE=>{
                        assert!(!requested&&scored==4);assert_eq!(bytes,q);assert_eq!(expected_version,None);requested=true;
                        labels.push(TransformExample{input:bytes.clone(),output:truth(&bytes)});
                        let mut m=vec![0u8;9];for row in 0..9{for k in 0..8{if pred(row,k,&bytes)==truth(&bytes){m[row]|=1<<k;}}}masks.push(m);
                        let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&labels).unwrap(),expected_version:Some(if full{2}else{0})};
                        let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;response_cost+=t.gas_charged+t.vm_gas_charged;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==oh&&saved=>{
                        assert!(retain&&loaded&&outputs<24);
                        let x=(0..8*(outputs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                        let mut expected=prior.to_vec();expected.extend(&x);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));outputs+=1;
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
                        assert_eq!(bytes,expected);assert_eq!(bytes.len(),45);
                        if unified_case{
                            let deep_count=bytes[37..45].iter().map(|v|v.count_ones()).sum::<u32>();
                            if pair_case{assert_eq!(bytes[36],0);assert_eq!(deep_count,2);}
                            if matches!(arm,16|22){assert_eq!(bytes[36],0);assert_eq!(deep_count,1);}
                            if arm==21{assert_eq!(bytes[36].count_ones(),1);}
                            // Genuine feedback from a three-edit environment, not a corrupted label.
                            if outside_depth{assert_eq!(bytes[36],0);assert_eq!(deep_count,0);}
                        }
                        record=bytes;carried=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key=="/self/active"=>{
                        assert!(arm!=0&&carried&&!switched);assert_eq!(bytes,consumer_hash.as_bytes());assert_eq!(expected_version,Some(u64::from(full)));switched=true;
                        assert_eq!(w.state.organisms[&ORGANISM_ID].active_program_hash.as_ref(),Some(consumer_hash));
                        assert!(w.state.organisms[&ORGANISM_ID].vm_continuation.is_none());
                        // Causal interventions occur after the genuine producer
                        // writes the record, before the consumer reads it.
                        if arm==2||handoff_stale{
                            labels[0].output+=1;
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:serde_json::to_vec(&labels).unwrap(),expected_version:Some(if handoff_stale{3}else{1})};
                            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;response_cost+=t.gas_charged+t.vm_gas_charged;
                        }else if arm==3{
                            let a=Action::Write{actor:ORGANISM_ID,key:B39_OLD_CANDIDATE.into(),bytes:b39_ordinal_rule(19).to_vec(),expected_version:Some(0)};
                            let t=w.tick(Some(a.clone()));assert_eq!(t,replay.tick(Some(a)));assert_eq!(t.code,Code::Ok);fees+=t.gas_charged+t.vm_gas_charged;response_cost+=t.gas_charged+t.vm_gas_charged;
                        }
                    },
                    Some(Action::Read{key,..}) if key=="/self/b39-challenge-live"=>{
                        assert!(switched);assert_eq!(t.payload,record);
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==dh||program_hash==msh=>{
                        assert!((recover||ambiguous||pair_zero)&&switched&&!selected);
                        assert_eq!(program_hash,if expanded{msh.clone()}else{dh.clone()});
                        let mut expected=prior.to_vec();if pair_case{assert!(pair_requested);expected.extend(record[37..45].iter().zip(&masks[6][1..]).map(|(a,b)|a&b));if pair_zero{assert!(expected[4..].iter().all(|&v|v==0));}}else{expected.extend(&record[if expanded{36}else{37}..45]);}assert_eq!(input,expected);
                        if shallow_case{assert_eq!(record[36].count_ones(),1);}else{assert_eq!(record[36],0);}
                        if arm==12{assert_eq!(record[37..45].iter().map(|v|v.count_ones()).sum::<u32>(),1);assert!(!pair_requested);}
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::Bytes(if ambiguous||pair_zero{vec![]}else{target.clone()}));selected=true;
                    },
                    Some(Action::Exec{program_hash,input,..}) if program_hash==vh||program_hash==avh||program_hash==uvh=>{
                        if unified_case&&shallow_case&&!selected{assert!(switched&&record[36].count_ones()==1);selected=true;}
                        assert!(recover&&selected);assert_eq!(program_hash,if unified_case{uvh.clone()}else if shallow_case{avh.clone()}else{vh.clone()});
                        let x=if !saved{assert!(trials<if pair_case{7}else{6});let x=labels[trials].input.clone();trials+=1;x}
                            else{assert!(loaded&&outputs<24);let x=(0..8*(outputs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();outputs+=1;x};
                        let mut expected=if unified_case{vec![target.len() as u8]}else{vec![]};expected.extend(&target);expected.extend(&x);assert_eq!(input,expected);
                        assert_eq!(serde_json::from_slice::<Value>(&t.payload).unwrap(),Value::U32(truth(&x)));
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                        assert!(retain&&verified&&!carried&&!switched&&!saved);assert_eq!(bytes,prior);assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_RULE=>{
                        assert!(retain&&saved&&!loaded);assert_eq!(t.payload,prior);loaded=true;
                    },
                    Some(Action::Write{key,bytes,expected_version,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(recover&&selected&&!saved);assert_eq!(trials,if pair_case{7}else{6});assert_eq!(bytes,target);assert_eq!(expected_version,None);saved=true;
                    },
                    Some(Action::Read{key,..}) if key==B39_EXPANDED_RULE=>{
                        assert!(saved&&!loaded);assert_eq!(t.payload,target);loaded=true;
                    },
                    None=>{},_=>panic!("unexpected active challenge action")
                }
                assert_eq!(w.state.nodes[&NodeId::A].gas_available,30000-fees);
                if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
            }
            assert!(requested&&verified);assert_eq!(carried,changed);
            assert_eq!((s,d,scored,reads),if pair_stale{(6,6,4,4)}else if pair_case{(7,7,4,4)}else if changed{(6,6,4,if recover||arm==2||ambiguous||handoff_stale||outside_depth{3}else{2})}else{(5,5,4,2)});
            assert_eq!(w.state.objects.contains_key(B39_RULE),retain);assert_eq!(w.state.objects.contains_key(B39_EXPANDED_RULE),recover);
            assert_eq!((switched,selected,saved,loaded),(arm!=0&&changed,recover||ambiguous||pair_zero,recover||retain,recover||retain));assert_eq!((trials,outputs),if recover{(if pair_case{7}else{6},24)}else if retain{(0,24)}else{(0,0)});
            assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if recover||retain{24}else if arm>=2{u32::MAX}else{u32::from(changed)})));
            assert_eq!((pair_scored,pair_requested),if pair_case{(1,true)}else{(0,false)});
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            let autonomous_cost=phase_cost.values().map(|&(_,a,v)|a+v).sum::<u64>();
            assert_eq!(fees,setup+response_cost+autonomous_cost);
            println!("B39_LIFECYCLE_COST arm={arm} ordinal={ordinal} changed={changed} setup_A={setup} response_A={response_cost} autonomous_A={autonomous_cost} phases={phase_cost:?}");
            println!("B39_ACTIVE_CHALLENGE sparse={full} joint={full} arm={arm} outputs={outputs} ordinal={ordinal} changed={changed} scores={scores:?} chosen={q:?} setup_A={setup} total_A={fees} root_B={} steps={} replay=true",root.canonical_bytes().len(),w.state.step);
        }}}
    }
