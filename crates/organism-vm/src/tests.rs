    use super::*;
    fn p(instructions:Vec<Instruction>,term:Terminator,returns:Type)->Program {
        Program{format_version:1,entry_function:"main".into(),functions:vec![
            Function{name:"main".into(),args:vec![Type::Bytes],returns,
                blocks:vec![Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions,terminator:term}]}]}
    }
    #[test]
    fn concat4_metered_equivalence(){
        let joined=p(vec![Instruction{id:1,op:Op::Concat4(0,0,0,0)}],
            Terminator::Return{value:1},Type::Bytes);
        let tree=p(vec![Instruction{id:1,op:Op::Concat(0,0)},Instruction{id:2,op:Op::Concat(0,0)},
            Instruction{id:3,op:Op::Concat(1,2)}],Terminator::Return{value:3},Type::Bytes);
        let bytes=vec![7;64];
        let a=run_isolated(&joined,bytes.clone(),100).unwrap();
        let b=run_isolated(&tree,bytes,100).unwrap();
        assert_eq!(a.0,b.0);assert_eq!(a.1,18);assert_eq!(b.1,36);
        assert_eq!(run_isolated(&joined,vec![],100).unwrap().0,Value::Bytes(vec![]));
        assert!(run_isolated(&joined,vec![0;MAX_VALUE_BYTES/4+1],100000).is_err());
        let invalid=p(vec![Instruction{id:1,op:Op::ConstU32(1)},Instruction{id:2,op:Op::Concat4(0,0,0,1)}],
            Terminator::Return{value:2},Type::Bytes);
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn pure_vm_runs_and_hash_is_stable() {
        let program=p(vec![Instruction{id:1,op:Op::Len(0)}],
            Terminator::Return{value:1},Type::U32);
        let h=program.content_hash().unwrap();
        let decoded:Program=serde_json::from_slice(&program.canonical_bytes()).unwrap();
        assert_eq!(h,decoded.content_hash().unwrap());
        assert_eq!(run_isolated(&program,vec![1,2,3,4],100),
            Ok((Value::U32(4),2)));
    }

    #[test]
    fn append_instructions_extends_typed_graph_and_rejects_invalid_extensions(){
        let literal=|data:&[u8]|Op::ConstBytes{
            hex:data.iter().map(|b|format!("{b:02x}")).collect()
        };
        let base=p(vec![Instruction{id:1,op:Op::Len(0)}],
            Terminator::Return{value:1},Type::U32);
        let stage=vec![
            Instruction{id:2,op:Op::Len(0)},
            Instruction{id:3,op:Op::Add(1,2)},
        ];
        let editor=|raw:Vec<u8>,items:Vec<Instruction>,output:u32|{
            p(vec![
                Instruction{id:1,op:literal(&raw)},
                Instruction{id:2,op:literal(b"entry")},
                Instruction{id:3,op:literal(&serde_json::to_vec(&items).unwrap())},
                Instruction{id:4,op:Op::ConstU32(output)},
                Instruction{id:5,op:Op::AppendInstructions(1,2,3,4)},
            ],Terminator::Return{value:5},Type::Bytes)
        };
        let original=base.canonical_bytes();
        let edited=run_isolated(&editor(original.clone(),stage.clone(),3),vec![],4000)
            .unwrap().0;
        let Value::Bytes(raw)=edited else {panic!("new graph must be bytes")};
        let program:Program=serde_json::from_slice(&raw).unwrap();
        assert_eq!(program.canonical_bytes(),raw);
        assert_eq!(program.functions[0].blocks[0].instructions.len(),3);
        assert_eq!(run_isolated(&program,vec![1,2,3],200).unwrap().0,Value::U32(6));
        assert_ne!(base.content_hash().unwrap(),program.content_hash().unwrap());

        // Type safety: inputs, duplicate registers and declared return
        // must still satisfy the complete verifier.
        let wrong=vec![Instruction{id:2,op:Op::Add(0,1)}];
        assert_eq!(run_isolated(&editor(original.clone(),wrong,2),vec![],4000),
            Err(VmError::InvalidInput));
        let duplicate=vec![Instruction{id:1,op:Op::ConstU32(99)}];
        assert_eq!(run_isolated(&editor(original.clone(),duplicate,1),vec![],4000),
            Err(VmError::InvalidInput));
        assert_eq!(run_isolated(&editor(original.clone(),stage.clone(),99),vec![],4000),
            Err(VmError::InvalidInput));
        let no_op=run_isolated(&editor(original,vec![],1),vec![],4000).unwrap().0;
        assert_eq!(no_op,Value::Bytes(base.canonical_bytes()));
    }

    #[test]
    fn mutation_creates_a_new_valid_version() {
        let base=p(vec![Instruction{id:1,op:Op::ConstU32(4)}],
            Terminator::Return{value:1},Type::U32);
        let next=base.mutate_literal("entry",1,Literal::U32(8)).unwrap();
        assert_ne!(base.content_hash().unwrap(),next.content_hash().unwrap());
        assert_eq!(run_isolated(&next,vec![],100).unwrap().0,Value::U32(8));
        assert!(base.mutate_literal("entry",1,Literal::Bytes("00".into())).is_err());
    }
    #[test]
    fn type_error_and_unbounded_cycle_rejected() {
        let invalid=p(vec![Instruction{id:1,op:Op::Add(0,0)}],
            Terminator::Return{value:1},Type::U32);
        assert!(invalid.validate().is_err());
        let cyclic=p(vec![],Terminator::Jump{target:"entry".into(),args:vec![0]},Type::Bytes);
        assert!(cyclic.validate().is_err());
    }
    #[test]
    fn gas_precheck_and_bounds_are_enforced() {
        let program=p(vec![Instruction{id:1,op:Op::ConstBytes{hex:"ab".repeat(64)}}],
            Terminator::Return{value:1},Type::Bytes);
        assert_eq!(run_isolated(&program,vec![],3),Err(VmError::Gas));
        assert_eq!(run_isolated(&program,vec![],100).unwrap().0,
            Value::Bytes(vec![0xab;64]));
    }
    #[test]
    fn yield_retains_continuation_and_uses_next_tick_feedback() {
        let program=Program{format_version:1,entry_function:"main".into(),
            functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],
            returns:Type::U32,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![],terminator:Terminator::Yield{
                        call:WorldCall::Send,args:vec![0],next:"after".into(),next_args:vec![]}},
                Block{id:"after".into(),params:vec![Param{id:10,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:11,op:Op::Len(10)}],
                    terminator:Terminator::Return{value:11}},
            ]}]};
        let mut cont=Continuation::start(&program,vec![4]).unwrap();
        assert_eq!(cont.resume(&program,None,10).unwrap(),
            SliceResult::Yielded{call:WorldCall::Send,args:vec![Value::Bytes(vec![4])],gas_used:1});
        assert_eq!(cont.resume(&program,Some(vec![1,2,3]),10).unwrap(),
            SliceResult::Returned{output:Value::U32(3),gas_used:2});
        assert_eq!(cont.resume(&program,None,10),Err(VmError::Finished));
    }
    #[test]
    fn isolated_exec_cannot_call_world() {
        let program=Program{format_version:1,entry_function:"main".into(),
            functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],
            returns:Type::Bytes,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                instructions:vec![],terminator:Terminator::Yield{
                    call:WorldCall::Send,args:vec![0],next:"after".into(),next_args:vec![]}},
                Block{id:"after".into(),params:vec![Param{id:1,ty:Type::Bytes}],
                instructions:vec![],terminator:Terminator::Return{value:1}}
            ]}]};
        assert_eq!(run_isolated(&program,vec![1],100),Err(VmError::SideEffect));
    }
    #[test]
    fn bounded_loop_uses_persistent_counter_and_resumable_gas_slices() {
        let program=Program{format_version:1,entry_function:"main".into(),
            functions:vec![Function{name:"main".into(),args:vec![Type::Bytes],
                returns:Type::U32,blocks:vec![
                Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                    instructions:vec![Instruction{id:1,op:Op::ConstU32(0)}],
                    terminator:Terminator::Jump{target:"header".into(),args:vec![1]}},
                Block{id:"header".into(),params:vec![Param{id:10,ty:Type::U32}],
                    instructions:vec![],
                    terminator:Terminator::RepeatBounded{limit:3,
                        body:"body".into(),body_args:vec![10],
                        done:"done".into(),done_args:vec![10]}},
                Block{id:"body".into(),params:vec![Param{id:20,ty:Type::U32}],
                    instructions:vec![Instruction{id:21,op:Op::ConstU32(1)},
                        Instruction{id:22,op:Op::Add(20,21)}],
                    terminator:Terminator::Jump{target:"header".into(),args:vec![22]}},
                Block{id:"done".into(),params:vec![Param{id:30,ty:Type::U32}],
                    instructions:vec![],terminator:Terminator::Return{value:30}},
            ]}]
        };
        program.validate().expect("bounded loop must validate");
        let mut cont=Continuation::start(&program,vec![]).unwrap();
        let mut total_gas=0;
        let output=loop {
            match cont.resume(&program,None,4).unwrap() {
                SliceResult::Exhausted{gas_used}=>{
                    assert!(gas_used>0);
                    total_gas+=gas_used;
                },
                SliceResult::Returned{output,gas_used}=>{
                    total_gas+=gas_used;
                    break output;
                },
                other=>panic!("unexpected: {other:?}"),
            }
        };
        assert_eq!(output,Value::U32(3));
        assert!(total_gas>8);
        assert_eq!(cont.loop_counters.get("header"),Some(&3));
        let json=serde_json::to_vec(&cont).unwrap();
        let restored:Continuation=serde_json::from_slice(&json).unwrap();
        assert_eq!(restored,cont);
    }

    #[test]
    fn generic_block_insertion_guards_faults_but_rejects_unbounded_cycles(){
        fn literal(data:&[u8])->Op {
            Op::ConstBytes{hex:data.iter().map(|v|format!("{v:02x}")).collect()}
        }
        let base=p(vec![
            Instruction{id:1,op:Op::ConstU32(0)},
            Instruction{id:2,op:Op::ByteAt(0,1)},
        ],Terminator::Return{value:2},Type::U32);
        assert_eq!(run_isolated(&base,vec![],500),Err(VmError::Range));
        let guard=Block{
            id:"guard".into(),params:vec![Param{id:0,ty:Type::Bytes}],
            instructions:vec![
                Instruction{id:10,op:Op::Len(0)},
                Instruction{id:11,op:Op::ConstU32(0)},
                Instruction{id:12,op:Op::EqU32(10,11)},
            ],
            terminator:Terminator::Branch{condition:12,
                if_true:"empty".into(),true_args:vec![],
                if_false:"entry".into(),false_args:vec![0]},
        };
        let empty=Block{id:"empty".into(),params:vec![],
            instructions:vec![Instruction{id:20,op:Op::ConstU32(0)}],
            terminator:Terminator::Return{value:20}};
        let editor=|blocks:Vec<Block>|p(vec![
            Instruction{id:1,op:literal(&base.canonical_bytes())},
            Instruction{id:2,op:literal(&serde_json::to_vec(&blocks).unwrap())},
            Instruction{id:3,op:Op::PrependBlocks(1,2)},
        ],Terminator::Return{value:3},Type::Bytes);

        let (out,_gas)=run_isolated(&editor(vec![guard,empty]),vec![],2000).unwrap();
        let Value::Bytes(raw)=out else {panic!("expected canonical program")};
        let patched:Program=serde_json::from_slice(&raw).unwrap();
        assert_eq!(patched.canonical_bytes(),raw);
        assert_ne!(patched.content_hash().unwrap(),base.content_hash().unwrap());
        assert_eq!(run_isolated(&patched,vec![],500).unwrap().0,Value::U32(0));
        assert_eq!(run_isolated(&patched,vec![5],500).unwrap().0,Value::U32(5));

        let bad=Block{id:"guard".into(),
            params:vec![Param{id:0,ty:Type::Bytes}],
            instructions:vec![],
            terminator:Terminator::Jump{target:"guard".into(),args:vec![0]}};
        assert_eq!(run_isolated(&editor(vec![bad]),vec![],2000),
            Err(VmError::InvalidInput));
    }

    #[test]
    fn generic_graph_rewrite_changes_opcode_structure_and_revalidates_types() {
        fn hex(data:&[u8])->String {
            data.iter().map(|b|format!("{b:02x}")).collect()
        }
        let original=p(vec![Instruction{id:1,op:Op::Len(0)}],
            Terminator::Return{value:1},Type::U32);
        let src=original.canonical_bytes();
        let mutator=p(vec![
            Instruction{id:1,op:Op::ConstBytes{hex:hex(&src)}},
            Instruction{id:2,op:Op::ConstBytes{hex:hex(b"entry")}},
            Instruction{id:3,op:Op::ConstU32(1)},
            Instruction{id:4,op:Op::ConstBytes{
                hex:hex(&serde_json::to_vec(&Op::XorFold(0)).unwrap())}},
            Instruction{id:5,op:Op::RewriteOp(1,2,3,4)}
        ],Terminator::Return{value:5},Type::Bytes);
        let output=run_isolated(&mutator,vec![],2000).unwrap().0;
        let Value::Bytes(candidate)=output else {panic!("expected bytes")};
        let changed:Program=serde_json::from_slice(&candidate).unwrap();
        assert_eq!(changed.canonical_bytes(),candidate);
        assert_ne!(original.content_hash().unwrap(),changed.content_hash().unwrap());
        assert_eq!(run_isolated(&original,vec![1,2,4],100).unwrap().0,
            Value::U32(3));
        assert_eq!(run_isolated(&changed,vec![1,2,4],100).unwrap().0,
            Value::U32(7));
        let bad=p(vec![
            Instruction{id:1,op:Op::ConstBytes{hex:hex(&src)}},
            Instruction{id:2,op:Op::ConstBytes{hex:hex(b"entry")}},
            Instruction{id:3,op:Op::ConstU32(1)},
            Instruction{id:4,op:Op::ConstBytes{
                hex:hex(&serde_json::to_vec(&Op::Sha256(0)).unwrap())}},
            Instruction{id:5,op:Op::RewriteOp(1,2,3,4)}
        ],Terminator::Return{value:5},Type::Bytes);
        assert_eq!(run_isolated(&bad,vec![],2000),
            Err(VmError::InvalidInput)); // incompatible return type, reject
    }


    #[test]
    fn byte_stuffing_handles_reserved_bytes_and_rejects_malformed_escape() {
        let settings=vec![
            Instruction{id:1,op:Op::ConstU32(0x7e)},
            Instruction{id:2,op:Op::ConstU32(0x7d)},
            Instruction{id:3,op:Op::ConstU32(0x20)}
        ];
        let mut encoding=settings.clone();
        encoding.push(Instruction{id:4,op:Op::ByteStuffEncode(0,1,2,3)});
        let mut decoding=settings;
        decoding.push(Instruction{id:4,op:Op::ByteStuffDecode(0,1,2,3)});
        let input=vec![0x7e,0x7d,0,0x5e,0x5d,0xff];
        let encoded=run_isolated(&p(encoding,Terminator::Return{value:4},
            Type::Bytes),input.clone(),100).unwrap();
        assert_eq!(encoded.0,Value::Bytes(
            vec![0x7d,0x5e,0x7d,0x5d,0,0x5e,0x5d,0xff]));
        assert!(encoded.1>0,"byte stuffing must consume VM gas");
        let decoder=p(decoding,Terminator::Return{value:4},Type::Bytes);
        let Value::Bytes(data)=encoded.0 else {panic!("expected bytes")};
        assert_eq!(run_isolated(&decoder,data,100).unwrap().0,
            Value::Bytes(input));
        assert_eq!(run_isolated(&decoder,vec![0x7d],100),
            Err(VmError::InvalidInput));
        assert_eq!(run_isolated(&decoder,vec![0x7d,0x7f],100),
            Err(VmError::InvalidInput));
        let big_endian=p(vec![
            Instruction{id:1,op:Op::ConstU32(0x1234)},
            Instruction{id:2,op:Op::PackU16Be(1)}
        ],Terminator::Return{value:2},Type::Bytes);
        assert_eq!(run_isolated(&big_endian,vec![],100).unwrap().0,
            Value::Bytes(vec![0x12,0x34]));
    }

    #[test]
    fn generic_tlv_codec_is_metered_and_rejects_truncated_or_oversized_fields(){
        let encoder=p(vec![
            Instruction{id:1,op:Op::ConstU32(0xa9)},
            Instruction{id:2,op:Op::TlvEncode(1,0)}
        ],Terminator::Return{value:2},Type::Bytes);
        let input=vec![0x00,0x7e,0x99];
        let (wire,gas)=run_isolated(&encoder,input.clone(),100).unwrap();
        assert!(gas>1);
        assert_eq!(wire,Value::Bytes(vec![0xa9,0,3,0,0x7e,0x99]));
        let decoder=p(vec![Instruction{id:1,op:Op::TlvDecode(0)}],
            Terminator::Return{value:1},Type::Bytes);
        let Value::Bytes(wire)=wire else {panic!("bytes required")};
        let decoded=run_isolated(&decoder,wire,100).unwrap();
        assert!(decoded.1>1);
        let Value::Bytes(json)=decoded.0 else {panic!("json bytes required")};
        let fields:serde_json::Value=serde_json::from_slice(&json).unwrap();
        assert_eq!(fields[0]["tag"],0xa9);
        assert_eq!(fields[0]["value"],serde_json::json!([0,0x7e,0x99]));
        for invalid in [vec![0x20],vec![0x20,0,2,0x12],
            vec![0x20,0,0,0x21,0,1]] {
            assert_eq!(run_isolated(&decoder,invalid,100),
                Err(VmError::InvalidInput));
        }
        let bad_tag=p(vec![
            Instruction{id:1,op:Op::ConstU32(256)},
            Instruction{id:2,op:Op::TlvEncode(1,0)}
        ],Terminator::Return{value:2},Type::Bytes);
        assert_eq!(run_isolated(&bad_tag,input,100),Err(VmError::Range));
    }

    #[test]
    fn s29_strided_search_contract_native(){
        let search=|start,stride,count,wanted|p(vec![
            Instruction{id:1,op:Op::ConstU32(start)},
            Instruction{id:2,op:Op::ConstU32(stride)},
            Instruction{id:3,op:Op::ConstU32(count)},
            Instruction{id:4,op:Op::ConstU32(wanted)},
            Instruction{id:5,op:Op::FindByteStrided(0,1,2,3,4)},
        ],Terminator::Return{value:5},Type::U32);
        let raw=vec![9,7,9,9,9,9];
        for (wanted,expected) in [(7,1),(9,3),(8,u32::MAX)]{
            let p=search(1,2,3,wanted);
            assert_eq!(run_isolated(&p,raw.clone(),9).unwrap(),(Value::U32(expected),9));
            assert_eq!(run_isolated(&p,raw.clone(),7),Err(VmError::Gas));
            let mut c=Continuation::start(&p,raw.clone()).unwrap();
            assert_eq!(c.resume(&p,None,7).unwrap(),SliceResult::Exhausted{gas_used:4});
            assert_eq!(c.pc,4);assert!(!c.registers.contains_key(&5));
            let mut replay:Continuation=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
            let result=c.resume(&p,None,5).unwrap();
            assert_eq!(result,SliceResult::Returned{output:Value::U32(expected),gas_used:5});
            assert_eq!(replay.resume(&p,None,5).unwrap(),result);assert_eq!(replay,c);
        }
        for (start,stride,count,wanted) in [(0,0,1,9),(0,1,0,9),(0,1,1025,9),
            (0,1,1,256),(1,3,3,9),(u32::MAX,2,2,9),(0,u32::MAX,3,9)]{
            assert_eq!(run_isolated(&search(start,stride,count,wanted),raw.clone(),2000),Err(VmError::Range));
        }
        let max=search(0,1,1024,42);
        let mut data=vec![0;1024];data[1023]=42;
        assert_eq!(run_isolated(&max,data,1030).unwrap(),(Value::U32(1023),1030));
        let wrong=p(vec![Instruction{id:1,op:Op::ConstU32(1)},
            Instruction{id:2,op:Op::FindByteStrided(0,0,1,1,1)}],
            Terminator::Return{value:2},Type::U32);
        assert!(wrong.validate().is_err());
        println!("B27a generic strided search: absolute offset, first/miss, fixed probe debit, bounds/typing and exact resume replay");
    }

    #[test]
    fn tlv_lookup_and_reorder_are_generic_metered_and_reject_ambiguous_tags(){
        let tlvs=vec![0x44,0,1,0x05,0x33,0,2,0xa1,0xa2,0x22,0,0];
        let lookup=p(vec![
            Instruction{id:1,op:Op::ConstU32(0x33)},
            Instruction{id:2,op:Op::TlvLookup(0,1)},
        ],Terminator::Return{value:2},Type::Bytes);
        assert_eq!(run_isolated(&lookup,tlvs.clone(),100).unwrap().0,
            Value::Bytes(vec![0xa1,0xa2]));
        let reorder=p(vec![
            Instruction{id:1,op:Op::ConstBytes{hex:"223344".into()}},
            Instruction{id:2,op:Op::TlvReorder(0,1)},
        ],Terminator::Return{value:2},Type::Bytes);
        let (got,gas)=run_isolated(&reorder,tlvs.clone(),100).unwrap();
        assert!(gas>1);
        assert_eq!(got,Value::Bytes(vec![
            0x22,0,0,0x33,0,2,0xa1,0xa2,0x44,0,1,0x05
        ]));
        assert_eq!(run_isolated(&lookup,
            [tlvs.clone(),vec![0x33,0,0]].concat(),100),
            Err(VmError::InvalidInput));
        assert_eq!(run_isolated(&reorder,
            [tlvs.clone(),vec![0x33,0,0]].concat(),100),
            Err(VmError::InvalidInput));
        assert_eq!(run_isolated(&reorder,vec![0x33,0,1],100),
            Err(VmError::InvalidInput));
    }

    #[test]
    fn tlv_shape_preflight_is_total_metered_and_does_not_accept_duplicate_or_extra_tags(){
        let verifier=p(vec![
            Instruction{id:1,op:Op::ConstBytes{hex:"213141".into()}},
            Instruction{id:2,op:Op::TlvMatchesOrder(0,1)}
        ],Terminator::Return{value:2},Type::Bool);
        let good=vec![0x21,0,1,0x01,0x31,0,0,0x41,0,2,0x03,0x04];
        assert_eq!(run_isolated(&verifier,good.clone(),100).unwrap().0,
            Value::Bool(true));
        for bad in [
            vec![0x21], // truncated
            vec![0x21,0,4,0x00], // overflow length
            [good.clone(),vec![0x7f,0,0]].concat(), // extra valid TLV
            vec![0x21,0,1,1,0x21,0,0,0x41,0,0], // duplicate tag
            vec![0x31,0,0,0x21,0,1,1,0x41,0,2,3,4], // wrong order
        ] {
            let (result,gas)=run_isolated(&verifier,bad.clone(),100).unwrap();
            assert_eq!(result,Value::Bool(false),"bad={bad:?}");
            assert!(gas>1);
        }
        // Preflight never exposes a protocol-specific tag map and never
        // turns malformed bytes into an unchecked VM InvalidInput fault.
    }

    #[test]
    fn scoped_wait_budget_is_per_candidate_but_has_hard_global_cap(){
        fn run(global:u32)->(u32,BTreeMap<String,u32>){
            let u=Type::U32;
            let program=Program{
                format_version:1,entry_function:"main".into(),
                functions:vec![Function{
                    name:"main".into(),args:vec![Type::Bytes],returns:u,
                    blocks:vec![
                        Block{id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],
                            instructions:vec![Instruction{id:1,op:Op::ConstU32(0)}],
                            terminator:Terminator::Jump{target:"head".into(),args:vec![1]}},
                        Block{id:"head".into(),params:vec![Param{id:10,ty:u}],
                            instructions:vec![],terminator:Terminator::RepeatScoped{
                                scope:10,limit:2,aggregate_limit:global,
                                body:"poll".into(),body_args:vec![10],
                                done:"advance".into(),done_args:vec![10]}},
                        Block{id:"poll".into(),params:vec![Param{id:20,ty:u}],
                            instructions:vec![],terminator:Terminator::Yield{
                                call:WorldCall::Observe,args:vec![],
                                next:"again".into(),next_args:vec![20]}},
                        Block{id:"again".into(),params:vec![Param{id:30,ty:u},
                            Param{id:31,ty:Type::Bytes}],instructions:vec![],
                            terminator:Terminator::Jump{target:"head".into(),args:vec![30]}},
                        Block{id:"advance".into(),params:vec![Param{id:40,ty:u}],
                            instructions:vec![
                                Instruction{id:41,op:Op::ConstU32(1)},
                                Instruction{id:42,op:Op::Add(40,41)},
                                Instruction{id:43,op:Op::ConstU32(2)},
                                Instruction{id:44,op:Op::EqU32(42,43)}],
                            terminator:Terminator::Branch{condition:44,
                                if_true:"done".into(),true_args:vec![42],
                                if_false:"head".into(),false_args:vec![42]}},
                        Block{id:"done".into(),params:vec![Param{id:50,ty:u}],
                            instructions:vec![],terminator:Terminator::Return{value:50}},
                    ]}]
            };
            program.validate().unwrap();
            let mut state=Continuation::start(&program,vec![]).unwrap();
            let mut feedback=None;
            let mut ticks=0;
            loop{
                match state.resume(&program,feedback.take(),300).unwrap(){
                    SliceResult::Yielded{call:WorldCall::Observe,..}=>{
                        ticks+=1;
                        let serialized=serde_json::to_vec(&state).unwrap();
                        state=serde_json::from_slice(&serialized).unwrap();
                        feedback=Some(vec![]);
                    },
                    SliceResult::Returned{output:Value::U32(2),..}=>break,
                    result=>panic!("unexpected scoped VM result {result:?}"),
                }
                assert!(ticks<6);
            }
            (ticks,state.loop_counters)
        }
        let (ticks,counts)=run(4);
        assert_eq!(ticks,4);
        assert_eq!(counts["head"],4);
        assert_eq!(counts["head:0"],2);
        assert_eq!(counts["head:1"],2);
        let (ticks,counts)=run(3);
        assert_eq!(ticks,3);
        assert_eq!(counts["head"],3);
        assert_eq!(counts["head:0"],2);
        assert_eq!(counts["head:1"],1);
    }
