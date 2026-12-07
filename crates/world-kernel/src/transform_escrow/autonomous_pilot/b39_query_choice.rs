
    const B39_QUERY_MENU:&str="/self/b39-query-menu";
    const B39_QUERY_REQUEST:&str="/self/b39-query-request";

    // B39d.2: nonzero iff at least two surviving candidate predictions
    // differ at the offered input. The score is a disagreement bitmask,
    // not entropy or a probability. No true label is supplied to this tool.
    fn b39_disagreement_tool()->Program{b39_disagreement_tool_grouped(false)}

    // Group only algebraically identical predictions, never candidates by
    // observed labels. A group is active iff any of its ordinals survives.
    fn b39_disagreement_tool_grouped(grouped:bool)->Program{b39_disagreement_tool_bitmap(grouped,false)}

    // B39d.6: group membership is tested by intersecting the live
    // bitmap with fixed algebraic-group membership masks per byte.
    fn b39_disagreement_tool_bitmap(grouped:bool,compact:bool)->Program{
        assert!(!compact||grouped);
        let mut ins=vec![];let mut next=1u32;
        let mut emit=|op:Op|{let id=next;next+=1;ins.push(Instruction{id,op});id};
        let zero=emit(Op::ConstU32(0));let one=emit(Op::ConstU32(1));
        let all=emit(Op::ConstU32(u32::MAX));let offset=emit(Op::ConstU32(21));
        let len=emit(Op::Len(0));let n=emit(Op::Sub(len,offset));let raw=emit(Op::Slice(0,offset,n));
        let features=[emit(Op::Len(raw)),emit(Op::XorFold(raw)),emit(Op::ByteAt(raw,zero))];
        let mut masks=vec![];
        for k in 0..7u32{
            let a=emit(Op::ConstU32(k));let b=emit(Op::ConstU32(k+7));let c=emit(Op::ConstU32(k+14));
            let a=emit(Op::ByteAt(0,a));let b=emit(Op::ByteAt(0,b));let c=emit(Op::ByteAt(0,c));
            let ab=emit(Op::And(a,b));masks.push(emit(Op::And(ab,c)));
        }
        let bits=(0..8).map(|k|emit(Op::ConstU32(1u32<<k))).collect::<Vec<_>>();
        let mut predictions=vec![];let mut union=zero;let mut intersection=all;
        let mut groups=std::collections::BTreeMap::<u32,Vec<u32>>::new();
        for j in 0..54{
            let r=b39_ordinal_rule(j);
            let pred=if grouped&&r[0]<r[1]{predictions[usize::from(r[1])+3*usize::from(r[0])+9*usize::from(r[2])+18*usize::from(r[3])]}
                else if r[3]>0{emit(Op::Add(predictions[j-18],features[0]))}
                else if r[0]<r[1]{predictions[usize::from(r[1])+3*usize::from(r[0])+9*usize::from(r[2])]}
                else{let a=features[r[0] as usize];let b=features[r[1] as usize];
                    emit(if r[2]==0{Op::Add(a,b)}else{Op::Xor(a,b)})};
            predictions.push(pred);
            if compact{groups.entry(pred).or_default().push(j as u32);continue;}
            let bit=emit(Op::And(masks[j/8],bits[j%8]));let flag=emit(Op::Div(bit,bits[j%8]));
            if grouped{groups.entry(pred).or_default().push(flag);continue;}
            let mask=emit(Op::Sub(zero,flag));let masked=emit(Op::And(pred,mask));
            let inverse=emit(Op::Sub(all,mask));let neutral=emit(Op::Add(masked,inverse));
            let xor=emit(Op::Xor(union,masked));let overlap=emit(Op::And(union,masked));
            union=emit(Op::Add(xor,overlap));intersection=emit(Op::And(intersection,neutral));
        }
        if grouped{
            let high=emit(Op::ConstU32(0x80000000));
            for (pred,flags) in groups{
                let flag=if compact{
                    let mut membership=[0u32;7];
                    for &j in &flags{membership[(j/8) as usize]|=1u32<<(j%8);}
                    let mut live=vec![];
                    for (k,&m) in membership.iter().enumerate(){
                        if m!=0{
                            let mask=if m.is_power_of_two(){bits[m.trailing_zeros() as usize]}else{emit(Op::ConstU32(m))};
                            live.push(emit(Op::And(masks[k],mask)));
                        }
                    }
                    let mut count=live[0];
                    for &v in &live[1..]{count=emit(Op::Add(count,v));}
                    if flags.len()==1{emit(Op::Div(count,bits[(flags[0]%8) as usize]))}
                    else{let neg=emit(Op::Sub(zero,count));let bit=emit(Op::And(neg,high));emit(Op::Div(bit,high))}
                }else{
                    let mut count=flags[0];
                    for &flag in &flags[1..]{count=emit(Op::Add(count,flag));}
                    if flags.len()==1{count}else{
                        let neg=emit(Op::Sub(zero,count));let bit=emit(Op::And(neg,high));emit(Op::Div(bit,high))
                    }
                };
                let mask=emit(Op::Sub(zero,flag));let masked=emit(Op::And(pred,mask));
                let inverse=emit(Op::Sub(all,mask));let neutral=emit(Op::Add(masked,inverse));
                let xor=emit(Op::Xor(union,masked));let overlap=emit(Op::And(union,masked));
                union=emit(Op::Add(xor,overlap));intersection=emit(Op::And(intersection,neutral));
            }
        }
        let _=one;
        let out=emit(Op::Xor(union,intersection));
        let p=Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns:Type::U32,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions:ins,
                terminator:Terminator::Return{value:out}}]}]};
        p.validate().expect("B39 disagreement tool");p
    }

    fn b39_query_choice_root(active:bool,ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_four_mask_root(ih,fh);let blocks=&mut p.functions[0].blocks;
        let i=|id,op|Instruction{id,op};let b=|id|Param{id,ty:Type::Bytes};let u=|id|Param{id,ty:Type::U32};
        let block=|id:&str,params,instructions,terminator|Block{id:id.into(),params,instructions,terminator};
        let jump=|target:&str,args|Terminator::Jump{target:target.into(),args};
        let guard=|condition,yes:&str,args|Terminator::Branch{condition,if_true:yes.into(),true_args:args,
            if_false:"failed".into(),false_args:vec![]};
        let ok=||vec![i(10,literal(b"code")),i(11,Op::JsonFieldString(2,10)),i(12,literal(b"Ok")),i(13,Op::EqBytes(11,12))];
        let base=||vec![b(70),b(100),b(101),b(102)];
        let ids=||vec![70,100,101,102];
        let mut menu=base();menu.push(b(2));
        let mut choices=base();choices.extend([b(80),b(81)]);
        let mut score0=choices.clone();score0.push(b(2));
        let mut score1=choices.clone();score1.extend([u(82),b(2)]);
        let mut chosen=base();chosen.push(b(83));
        let mut chosen_fb=chosen.clone();chosen_fb.push(b(2));
        let old=blocks.iter_mut().find(|q|q.id=="filter_nonempty_2").unwrap();
        match &mut old.terminator{Terminator::Branch{if_false,..}=>*if_false="query_menu".into(),_=>unreachable!()}
        blocks.extend([
            block("query_menu",base(),vec![i(10,literal(B39_QUERY_MENU.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"query_menu_ok".into(),next_args:ids()}),
            block("query_menu_ok",menu.clone(),vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"query_choices",vec![70,100,101,102,2])),
            block("query_choices",menu,vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(13,Op::Slice(2,11,12)),i(14,Op::ConstU32(0)),i(15,Op::JsonIndex(13,14)),i(16,Op::JsonIndex(13,11)),
                i(17,literal(b"input")),i(80,Op::JsonFieldBytes(15,17)),i(81,Op::JsonFieldBytes(16,17))],
                if active{jump("query_score0",vec![70,100,101,102,80,81])}
                else{jump("query_request",vec![70,100,101,102,80])}),
            block("query_score0",choices.clone(),vec![i(10,Op::Concat4(100,101,102,80)),i(11,literal(dh.as_bytes()))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![11,10],next:"query_score0_ok".into(),next_args:vec![70,100,101,102,80,81]}),
            block("query_score0_ok",score0.clone(),ok(),guard(13,"query_score1",vec![70,100,101,102,80,81,2])),
            block("query_score1",score0,vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
                i(82,Op::JsonFieldU32(11,12)),i(13,Op::Concat4(100,101,102,81)),i(14,literal(dh.as_bytes()))],
                Terminator::Yield{call:WorldCall::Exec,args:vec![14,13],next:"query_score1_ok".into(),next_args:vec![70,100,101,102,80,81,82]}),
            block("query_score1_ok",score1.clone(),ok(),guard(13,"query_select",vec![70,100,101,102,80,81,82,2])),
            block("query_select",score1,vec![i(10,literal(b"payload")),i(11,Op::JsonFieldBytes(2,10)),i(12,literal(b"U32")),
                i(13,Op::JsonFieldU32(11,12)),i(14,Op::ConstU32(0)),i(15,Op::EqU32(82,14)),i(16,Op::EqU32(13,14))],
                Terminator::Branch{condition:15,if_true:"query_second".into(),true_args:vec![70,100,101,102,80,81,16],
                    if_false:"query_request".into(),false_args:vec![70,100,101,102,80]}),
            block("query_second",{let mut p=choices;p.push(Param{id:16,ty:Type::Bool});p},vec![],
                Terminator::Branch{condition:16,if_true:"query_request".into(),true_args:vec![70,100,101,102,80],
                    if_false:"query_request".into(),false_args:vec![70,100,101,102,81]}),
            block("query_request",chosen.clone(),vec![i(10,literal(B39_QUERY_REQUEST.as_bytes())),i(11,Op::ConstU32(u32::MAX))],
                Terminator::Yield{call:WorldCall::Write,args:vec![10,83,11],next:"query_written".into(),next_args:vec![70,100,101,102,83]}),
            block("query_written",chosen_fb.clone(),ok(),guard(13,"query_read_label",vec![70,100,101,102,83])),
            block("query_read_label",chosen,vec![i(10,literal(B39_EXAMPLES.as_bytes()))],
                Terminator::Yield{call:WorldCall::ReadBinary,args:vec![10],next:"query_label_ok".into(),next_args:vec![70,100,101,102,83]}),
            block("query_label_ok",chosen_fb.clone(),vec![i(10,Op::ConstU32(0)),i(11,Op::ByteAt(2,10)),i(12,Op::EqU32(10,11))],
                guard(12,"query_label_check",vec![70,100,101,102,83,2])),
            block("query_label_check",chosen_fb,vec![i(10,Op::Len(2)),i(11,Op::ConstU32(1)),i(12,Op::Sub(10,11)),
                i(84,Op::Slice(2,11,12)),i(13,Op::ConstU32(3)),i(14,Op::JsonIndex(84,13)),i(15,literal(b"input")),
                i(16,Op::JsonFieldBytes(14,15)),i(17,Op::EqBytes(16,83))],
                guard(17,"filter_sample_3",vec![84,100,101,102]))
        ]);
        p.validate().expect("B39 query choice");p
    }


    // B39d.3: no offered query menu. Construct two candidates from the
    // actual received examples: reuse x0, or concatenate x0 and x1.
    // The direct-concatenation arm is a strong cheap structural baseline.
    fn b39_generated_query_root(mode:u8,ih:&str,fh:&str,dh:&str)->Program{
        b39_generated_query_root_order(mode,false,ih,fh,dh)
    }

    fn b39_generated_query_root_order(mode:u8,order:bool,ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_query_choice_root(mode==1,ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let q=blocks.iter_mut().find(|q|q.id=="query_menu").unwrap();
        let i=|id,op|Instruction{id,op};
        q.instructions=vec![i(10,Op::ConstU32(0)),i(11,Op::ConstU32(1)),
            i(12,Op::JsonIndex(70,10)),i(13,Op::JsonIndex(70,11)),i(14,literal(b"input")),
            i(80,Op::JsonFieldBytes(12,14)),i(15,Op::JsonFieldBytes(13,14)),i(81,Op::Concat(80,15))];
        if order{
            q.instructions.push(i(82,Op::Concat(15,80)));
            q.instructions.push(i(83,Op::Concat(80,15)));
        }
        q.terminator=Terminator::Jump{target:if mode==1{"query_score0"}else{"query_request"}.into(),
            args:if mode==1{vec![70,100,101,102,if order{83}else{80},if order{82}else{81}]}else{vec![70,100,101,102,if order{if mode==2{82}else{83}}else if mode==2{81}else{80}]}};
        blocks.retain(|q|!matches!(q.id.as_str(),"query_menu_ok"|"query_choices"));
        p.validate().expect("B39 generated query");p
    }

    // B39d.5: the original policy chooses the first nonzero score. If
    // the first is nonzero the second score cannot change that decision.
    fn b39_query_short_root(ih:&str,fh:&str,dh:&str)->Program{
        let mut p=b39_generated_query_root_order(1,true,ih,fh,dh);
        let blocks=&mut p.functions[0].blocks;
        let ok=blocks.iter_mut().find(|q|q.id=="query_score0_ok").unwrap();
        match &mut ok.terminator{Terminator::Branch{if_true,..}=>*if_true="query_short_check".into(),_=>unreachable!()}
        let q=blocks.iter().find(|q|q.id=="query_score1").unwrap();
        let mut check=q.clone();check.id="query_short_check".into();
        check.instructions.truncate(4);
        check.instructions.extend([Instruction{id:13,op:Op::ConstU32(0)},Instruction{id:14,op:Op::EqU32(82,13)}]);
        check.terminator=Terminator::Branch{condition:14,if_true:"query_score1".into(),true_args:vec![70,100,101,102,80,81,2],
            if_false:"query_request".into(),false_args:vec![70,100,101,102,80]};
        blocks.push(check);p.validate().expect("B39 short query selection");p
    }

    // B39d.7: both generated alternatives may disagree, but leave
    // different residual ambiguity. Preserve the existing selection policy.
    fn b39_query_partition_boundary_root(mode:u8,ih:&str,fh:&str,dh:&str)->Program{
        let mut p=if mode==3{b39_query_short_root(ih,fh,dh)}else{b39_generated_query_root_order(mode,true,ih,fh,dh)};
        let q=p.functions[0].blocks.iter_mut().find(|q|q.id=="query_menu").unwrap();
        let i=|id,op|Instruction{id,op};
        q.instructions.retain(|x|x.id!=82);
        q.instructions.extend([i(16,Op::ConstU32(2)),i(17,Op::JsonIndex(70,16)),
            i(18,Op::JsonFieldBytes(17,14)),i(82,Op::Concat(80,18))]);
        p.validate().expect("B39 partition boundary");p
    }

    #[test]
    fn s29_b39_query_choice_native(){b39_query_matrix(false,false,false,false,false,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_generated_query_native(){b39_query_matrix(true,false,false,false,false,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_order_boundary_native(){b39_query_matrix(true,true,false,false,false,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_cost_native(){b39_query_matrix(true,true,true,false,false,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_bitmap_native(){b39_query_matrix(true,true,true,true,false,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_partition_boundary_native(){b39_query_matrix(true,true,true,true,true,false,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_minimax_native(){b39_query_matrix(true,true,true,true,true,true,false,false,false,false,false);}

    #[test]
    fn s29_b39_query_canonical_native(){b39_query_matrix(true,true,true,true,true,true,true,false,false,false,false);}

    #[test]
    fn s29_b39_query_sufficiency_native(){b39_query_matrix(true,true,true,true,true,true,true,true,false,false,false);}

    #[test]
    fn s29_b39_query_release_gate_native(){b39_query_matrix(true,true,true,true,true,true,true,true,true,false,false);}

    #[test]
    fn s29_b39_query_expand_native(){b39_query_matrix(true,true,true,true,true,true,true,true,true,true,false);}

    #[test]
    fn s29_b39_query_shared_paths_native(){b39_query_matrix(true,true,true,true,true,true,true,true,true,true,true);}

    fn b39_query_matrix(generated:bool,order:bool,cost:bool,compact:bool,partition:bool,minimax:bool,canonical:bool,sufficiency:bool,release:bool,expand:bool,shared_paths:bool){
        let interp=b39_rule_interpreter();let ih=interp.content_hash().unwrap();
        let filter=b39_sample_filter_format(true,true);let fh=filter.content_hash().unwrap();
        let disagreement=if canonical{b39_canonical_partition_tool()}else if minimax{b39_partition_tool()}else if compact{b39_disagreement_tool_bitmap(true,true)}else if cost{b39_disagreement_tool_grouped(true)}else{b39_disagreement_tool()};let dh=disagreement.content_hash().unwrap();
        for &mode in if shared_paths{&[7u8,8][..]}else if expand{&[6u8,7][..]}else if release{&[5u8,6][..]}else if sufficiency{&[4u8,5][..]}else if minimax{&[4u8][..]}else if partition{&[1u8,2,3][..]}else if cost{&[1u8,3][..]}else if generated{&[0u8,1,2][..]}else{&[0u8,1][..]}{
            let active=mode==1||mode==3||mode==4||mode==5||mode==6||mode==7||mode==8;
            let root=if mode==8{b39_query_two_round_root(&ih,&fh,&dh)}else if mode==7{b39_query_expand_root(&ih,&fh,&dh)}else if mode==6{b39_query_release_gate_root(&ih,&fh,&dh)}else if mode==5{b39_query_sufficiency_root(&ih,&fh,&dh)}else if minimax{b39_query_minimax_root(&ih,&fh,&dh)}else if partition{b39_query_partition_boundary_root(mode,&ih,&fh,&dh)}else if mode==3{b39_query_short_root(&ih,&fh,&dh)}else if order{b39_generated_query_root_order(mode,true,&ih,&fh,&dh)}else if generated{b39_generated_query_root(mode,&ih,&fh,&dh)}else{b39_query_choice_root(active,&ih,&fh,&dh)};let rh=root.content_hash().unwrap();
            for &case_j in if shared_paths{&[100usize,104,109,127,132,146,2,10,209,220,226,238][..]}else if expand{&[100usize,132,2,10,209,220,226,227,229,238,244,247,302,350][..]}else if release{&[100usize,132,2,10,209,220,226,227,229,238,244,247][..]}else if sufficiency{&[100usize,104,109,127,132,146,2,10,11,20,28,46][..]}else if partition{&[2usize,10,11,20,28,46][..]}else if order{&[2usize,5,11,14,20,23][..]}else{&[0usize,4,8,20,50,32][..]}{
                let stalled=case_j>=200;let hard=case_j>=300;let singleton=(100..200).contains(&case_j);let target_j=case_j%100;
                let skip=(mode==5||mode==6||mode==7||mode==8)&&singleton;let expanded=(mode==7||mode==8)&&stalled;let recovered=expanded&&!hard;
                let reject=(mode==6||mode==7)&&stalled&&!recovered;
                for reverse in [false,true]{
                    let target=b39_ordinal_rule(target_j);
                    let mut inputs=if hard{vec![vec![1],vec![0],vec![0,0]]}else if stalled{vec![vec![0],vec![0,1],vec![0,0]]}else if singleton{vec![vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9]]}else if partition{vec![vec![2],vec![if matches!(target_j,10|28|46){4}else{0}],vec![1,0]]}else if order{vec![vec![1],vec![0],vec![0,0]]}else if target_j==32{vec![vec![13,7,11],vec![18,9,4,6],vec![31,2,5,7,9]]}
                        else{vec![vec![1],vec![2],vec![3]]};
                    if partition&&reverse{inputs.swap(1,2);}else if order&&reverse{inputs.swap(0,1);}else if generated&&reverse{inputs.reverse();}
                    let mut examples=inputs.iter().map(|input|TransformExample{input:input.clone(),output:b39_rule_value(target,input)}).collect::<Vec<_>>();
                    let candidates=(0..54).filter(|&j|examples.iter().all(|e|b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output)).collect::<Vec<_>>();
                    let mut menu=if partition{[[inputs[0].clone(),inputs[1].clone()].concat(),[inputs[0].clone(),inputs[2].clone()].concat()]}else if order{[[inputs[0].clone(),inputs[1].clone()].concat(),[inputs[1].clone(),inputs[0].clone()].concat()]}else if generated{[inputs[0].clone(),[inputs[0].clone(),inputs[1].clone()].concat()]}else{[vec![4u8],vec![21,3]]};
                    if !generated&&reverse{menu.swap(0,1);}
                    let scores=menu.iter().map(|input|{
                        let values=candidates.iter().map(|&j|b39_rule_value(b39_ordinal_rule(j),input)).collect::<Vec<_>>();
                        values.iter().fold(0,|a,&v|a|v)^values.iter().fold(u32::MAX,|a,&v|a&v)
                    }).collect::<Vec<_>>();
                    let pick=if mode==2||(active&&scores[0]==0&&scores[1]!=0){1}else{0};
                    let worst=menu.iter().map(|input|{
                        let mut buckets=std::collections::BTreeMap::<u32,usize>::new();
                        for &j in &candidates{*buckets.entry(b39_rule_value(b39_ordinal_rule(j),input)).or_default()+=1;}
                        buckets.values().copied().max().unwrap_or(0)
                    }).collect::<Vec<_>>();
                    if stalled||singleton{assert!(scores.iter().all(|&v|v==0));assert_eq!(worst,vec![candidates.len();2]);}
                    else if partition{assert_eq!(candidates.len(),8);assert!(scores.iter().all(|&v|v!=0));
                        assert_eq!(worst,if reverse{vec![2,4]}else{vec![4,2]});}
                    else if order{assert_eq!(scores[0]!=0,reverse);assert_eq!(scores[1]!=0,!reverse);}
                    else if generated{assert_eq!(scores[0],0);assert_eq!(scores[1]!=0,target_j!=32);}
                    // Frozen independent representative list, not the tool's mask.
                    let reps=[0usize,1,2,4,5,8,9,10,11,14,18,19,20,22,23,26,27,28,29,32,36,37,38,40,41,44,46,47,50];
                    let canonical_worst=menu.iter().map(|input|{
                        let mut buckets=std::collections::BTreeMap::<u32,usize>::new();
                        for &j in &candidates{if reps.contains(&j){*buckets.entry(b39_rule_value(b39_ordinal_rule(j),input)).or_default()+=1;}}
                        buckets.values().copied().max().unwrap_or(0)
                    }).collect::<Vec<_>>();
                    if stalled{
                        let n=candidates.iter().filter(|j|reps.contains(j)).count();assert!(n>1);assert_eq!(canonical_worst,vec![n,n]);
                    }else if singleton{
                        assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),1);
                        assert_eq!(canonical_worst,vec![1,1]);
                    }else if canonical{
                        assert_eq!(candidates.iter().filter(|j|reps.contains(j)).count(),4);
                        assert_eq!(canonical_worst,if reverse{vec![1,2]}else{vec![2,1]});
                    }
                    let pick=if canonical{usize::from(canonical_worst[1]<canonical_worst[0])}else if minimax{usize::from(worst[1]<worst[0])}else{pick};
                    let mut alternate=inputs[0].clone();alternate[0]^=1;
                    let mut buckets=std::collections::BTreeMap::<u32,usize>::new();
                    for &j in &candidates{if reps.contains(&j){*buckets.entry(b39_rule_value(b39_ordinal_rule(j),&alternate)).or_default()+=1;}}
                    let alternate_worst=buckets.values().copied().max().unwrap_or(0);
                    if stalled&&expand{assert_eq!(alternate_worst,if hard{canonical_worst[pick]}else{1});}
                    let query=if recovered{alternate.clone()}else{menu[pick].clone()};
                    let initial=serde_json::to_vec(&examples).unwrap();
                    let menu_bytes=serde_json::to_vec(&menu.iter().map(|input|serde_json::json!({"input":input})).collect::<Vec<_>>()).unwrap();
                    examples.push(TransformExample{input:query.clone(),output:b39_rule_value(target,&query)});
                    let revised=serde_json::to_vec(&examples).unwrap();
                    let survivors=candidates.iter().copied().filter(|&j|b39_rule_value(b39_ordinal_rule(j),&query)==examples[3].output).collect::<Vec<_>>();
                    let selected=b39_ordinal_rule(survivors[0]);
                    if stalled&&!recovered{assert_eq!(survivors,candidates);}
                    if recovered{assert_eq!(survivors.iter().filter(|j|reps.contains(j)).count(),1);}
                    let startup=30000u64;let mut fees=0u64;
                    let mut w=World::new(Config{seed:129,epoch_length:256,a_gas_per_epoch:startup,..Config::default()});
                    let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
                    let mut installs=vec![(format!("/self/versions/{ih}"),interp.canonical_bytes()),
                        (format!("/self/versions/{fh}"),filter.canonical_bytes()),(B39_EXAMPLES.into(),initial.clone()),
                        (B39_QUERY_MENU.into(),menu_bytes.clone()),(format!("/self/versions/{rh}"),root.canonical_bytes()),
                        ("/self/active".into(),rh.as_bytes().to_vec())];
                    if generated{installs.retain(|(key,_)|key!=B39_QUERY_MENU);}
                    if active{installs.insert(2,(format!("/self/versions/{dh}"),disagreement.canonical_bytes()));}
                    for (key,bytes) in installs{
                        let a=Action::Write{actor:ORGANISM_ID,key,bytes,expected_version:None};
                        let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);fees+=r.gas_charged+r.vm_gas_charged;
                    }
                    assert_eq!(w.state.objects.contains_key(B39_QUERY_MENU),!generated);
                    let setup=fees;let mut reads=0;let mut filters=0usize;let mut mask_bytes=vec![];
                    let required=if skip{3}else{4};
                    let mut scored=0usize;let mut requested=false;let mut saved=false;let mut loaded=false;
                    let mut trials=0usize;let mut execs=0usize;let mut wrong=0usize;let mut response_a=0u64;
                    while w.state.step<256{
                        let r=w.tick_autonomous(ORGANISM_ID);assert_eq!(r,replay.tick_autonomous(ORGANISM_ID));
                        assert_eq!(r.code,Code::Ok);assert_eq!(r.a_credited,0);fees+=r.gas_charged+r.vm_gas_charged;
                        match w.audit.last().unwrap().action.clone(){
                            Some(Action::Read{key,..}) if key==B39_EXAMPLES=>{
                                assert_eq!(r.payload,if reads==0{initial.clone()}else{assert!(requested);revised.clone()});reads+=1;
                            },
                            Some(Action::Read{key,..}) if key==B39_QUERY_MENU=>{assert!(!generated);assert_eq!(filters,3);assert_eq!(r.payload,menu_bytes);},
                            Some(Action::Exec{program_hash,input,..}) if program_hash==fh=>{
                                assert!(filters<required);if filters==3{assert!(requested);}
                                let e=&examples[filters];assert_eq!(serde_json::from_slice::<TransformExample>(&input).unwrap(),*e);
                                let mut mask=vec![0u8;7];
                                for j in 0..54{if b39_rule_value(b39_ordinal_rule(j),&e.input)==e.output{mask[j/8]|=1<<(j%8);}}
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::Bytes(mask.clone()));
                                if filters<3{mask_bytes.extend(mask);}filters+=1;
                            },
                            Some(Action::Exec{program_hash,input,..}) if program_hash==dh=>{
                                assert!(!skip&&active&&!requested&&filters==3&&scored<if expanded{3}else{2});
                                let mut expected=mask_bytes.clone();expected.extend(if scored==2{&alternate}else{&menu[scored]});assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(if scored==2{alternate_worst as u32}else if canonical{canonical_worst[scored] as u32}else if minimax{worst[scored] as u32}else{scores[scored]}));scored+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_QUERY_REQUEST=>{
                                assert!(!skip&&!requested&&!saved);assert_eq!(scored,if expanded{3}else if mode==3&&scores[0]!=0{1}else if active{2}else{0});assert_eq!(filters,3);
                                assert_eq!(bytes,query);assert_eq!(expected_version,None);requested=true;
                                // Paid, deterministic fixture response. No true label is visible before the request.
                                let a=Action::Write{actor:ORGANISM_ID,key:B39_EXAMPLES.into(),bytes:revised.clone(),expected_version:Some(0)};
                                let r=w.tick(Some(a.clone()));assert_eq!(r,replay.tick(Some(a)));assert_eq!(r.code,Code::Ok);
                                response_a=r.gas_charged+r.vm_gas_charged;fees+=response_a;
                            },
                            Some(Action::Exec{program_hash,input,..}) if !saved=>{
                                assert!(!reject);assert_eq!(program_hash,ih);assert_eq!(filters,required);assert!(trials<required);
                                let e=&examples[trials];let mut expected=selected.to_vec();expected.extend(&e.input);assert_eq!(input,expected);
                                assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(e.output));trials+=1;
                            },
                            Some(Action::Write{key,bytes,expected_version,..}) if key==B39_RULE=>{
                                assert!(!reject&&!saved&&requested==!skip&&trials==required);assert_eq!(expected_version,None);assert_eq!(bytes,selected);saved=true;
                            },
                            Some(Action::Read{key,..}) if key==B39_RULE=>{assert!(saved&&!loaded);assert_eq!(r.payload,selected);loaded=true;},
                            Some(Action::Exec{program_hash,input,..})=>{
                                assert!(loaded&&execs<24);assert_eq!(program_hash,ih);
                                let raw=(0..8*(execs+1)).map(|k|((k*31+17+k/10)%256) as u8).collect::<Vec<_>>();
                                let mut expected=selected.to_vec();expected.extend(&raw);assert_eq!(input,expected);
                                let value=b39_rule_value(selected,&raw);assert_eq!(serde_json::from_slice::<Value>(&r.payload).unwrap(),Value::U32(value));
                                if value!=b39_rule_value(target,&raw){wrong+=1;}execs+=1;
                            },
                            None=>{},_=>panic!("unexpected B39 query choice action")
                        }
                        assert_eq!(w.state.nodes[&NodeId::A].gas_available,startup-fees);
                        if w.state.organisms[&ORGANISM_ID].vm_continuation.as_ref().is_some_and(|c|c.finished){break;}
                    }
                    assert_eq!((reads,filters,trials,execs),(if skip{1}else{2},required,if reject{0}else{required},if reject{0}else{24}));assert_eq!(requested,!skip);assert_eq!((saved,loaded,w.state.objects.contains_key(B39_RULE)),(!reject,!reject,!reject));
                    if shared_paths{assert_eq!(scored,if skip{0}else if expanded{3}else{2});assert!(!w.state.objects.contains_key(B39_QUERY_REQUEST_2));}
                    if skip{assert_eq!(scored,0);assert_eq!(response_a,0);assert!(!w.state.objects.contains_key(B39_QUERY_REQUEST));}
                    assert_eq!(wrong,if reject||recovered{0}else if stalled{24}else if singleton{0}else if partition{if worst[pick]==4{24}else{0}}else if order{if scores[pick]==0{24}else{0}}else if (if generated{pick==0}else{query==vec![4]})&&matches!(target_j,8|20|50){24}else{0});
                    assert_eq!(w.state.organisms[&ORGANISM_ID].last_return,Some(Value::U32(if reject{u32::MAX}else{24})));
                    assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
                    println!("B39_QUERY shared_paths={shared_paths} expand={expand} expanded={expanded} recovered={recovered} hard={hard} alternate_worst={alternate_worst} release={release} stalled={stalled} reject={reject} execs={execs} sufficiency={sufficiency} singleton={singleton} skip={skip} filters={filters} trials={trials} canonical={canonical} canonical_worst={canonical_worst:?} minimax={minimax} partition={partition} worst={worst:?} compact={compact} cost={cost} scored={scored} order={order} generated={generated} mode={mode} active={active} target={target_j} reverse={reverse} root={rh} candidates={candidates:?} scores={scores:?} picked={pick} query={query:?} survivors={survivors:?} wrong={wrong} setup_A={setup} response_A={response_a} total_A={fees} replay=true");
                }
            }
        }
    }
