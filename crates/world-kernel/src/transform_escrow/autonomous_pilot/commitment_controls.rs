
    // B33a: independent table buyer, candidate-producing executable and
    // non-generative commitment predicate. This is a host-driven native
    // boundary preflight, not an autonomous controller or earned repair.
    #[test]
    fn s29_commitment_verifier_boundary_native(){
        let i=|id,op|Instruction{id,op};
        let program=|returns,instructions,ret|Program{format_version:1,entry_function:"main".into(),functions:vec![Function{
            name:"main".into(),args:vec![Type::Bytes],returns,blocks:vec![Block{
                id:"entry".into(),params:vec![Param{id:0,ty:Type::Bytes}],instructions,terminator:Terminator::Return{value:ret}}]}]};
        // Receipt bytes (nonce16 + row29) followed by committed digest32.
        let verifier=program(Type::Bool,vec![i(1,Op::ConstU32(0)),i(2,Op::ConstU32(45)),
            i(3,Op::Slice(0,1,2)),i(4,Op::Sha256(3)),i(5,Op::ConstU32(32)),
            i(6,Op::Slice(0,2,5)),i(7,Op::EqBytes(4,6))],7);
        let verifier_hash=verifier.content_hash().unwrap();
        let mut source=vec![];
        // Artificial deterministic rows, no external credentials or data.
        for j in 0..16u8{
            let tag=(j*5)%16;source.extend([tag,0,29]);
            source.extend(&Sha256::digest([129,tag,91])[..29]);
        }
        for tag in [0u8,7]{
        for faulty in [false,true]{
            // input: demanded tag followed by complete public source.
            let mut ops=vec![i(1,Op::ConstU32(0)),i(2,Op::ByteAt(0,1)),
                i(3,Op::ConstU32(1)),i(4,Op::ConstU32(32)),i(5,Op::ConstU32(16))];
            ops.push(i(6,if faulty{Op::ConstU32(1)}else{Op::FindByteStrided(0,3,4,5,2)}));
            ops.extend([i(7,Op::ConstU32(3)),i(8,Op::Add(6,7)),i(9,Op::ConstU32(29)),i(10,Op::Slice(0,8,9))]);
            let producer=program(Type::Bytes,ops,10);let ph=producer.content_hash().unwrap();
            let nonce=[tag+1;16];
            let truth=source.chunks_exact(32).find(|r|r[0]==tag).unwrap()[3..].to_vec();
            let mut expected=nonce.to_vec();expected.extend(&truth);
            // Independent environment precommitment, passed by the host in
            // this preflight; not yet a live metered commitment publication.
            let committed=Sha256::digest(&expected).to_vec();
            let mut w=World::with_table_escrow(Config{seed:129,epoch_length:128,a_gas_per_epoch:12000,..Config::default()},
                vec![TableSource{version:7,bytes:source.clone()}],
                vec![TableDemand{nonce,tag,version:7,price:300}],300).unwrap();
            w.tick(None);
            let mut replay=World::from_snapshot(&w.snapshot_json()).unwrap();
            let mut tick=|action:Action|{
                let r=w.tick(Some(action.clone()));assert_eq!(r,replay.tick(Some(action)));r
            };
            for (hash,p) in [(&ph,&producer),(&verifier_hash,&verifier)]{
                assert_eq!(tick(Action::Write{actor:ORGANISM_ID,key:format!("/self/versions/{hash}"),
                    bytes:p.canonical_bytes(),expected_version:None}).code,Code::Ok);
            }
            let offered=tick(Action::Read{actor:ORGANISM_ID,key:OFFER.into()});
            assert_eq!(offered.code,Code::Ok);assert_eq!(offered.payload[..16],nonce);assert_eq!(offered.payload[16],tag);
            let read=tick(Action::Read{actor:ORGANISM_ID,key:"/public/E001/compose".into()});
            assert_eq!(read.code,Code::Ok);assert_eq!(read.payload,source);
            let mut input=vec![offered.payload[16]];input.extend(&read.payload);
            let generated=tick(Action::Exec{actor:ORGANISM_ID,program_hash:ph.clone(),input});
            assert_eq!(generated.code,Code::Ok);
            let Value::Bytes(candidate)=serde_json::from_slice::<Value>(&generated.payload).unwrap() else{panic!("producer bytes");};
            assert_eq!(candidate.len(),29);
            let mut receipt=nonce.to_vec();receipt.extend(&candidate);
            let mut verify_input=receipt.clone();verify_input.extend(&committed);
            let checked=tick(Action::Exec{actor:ORGANISM_ID,program_hash:verifier_hash.clone(),input:verify_input});
            assert_eq!(checked.code,Code::Ok);
            let correct=!faulty||tag==0;
            assert_eq!(serde_json::from_slice::<Value>(&checked.payload).unwrap(),Value::Bool(correct));
            assert_eq!(receipt==expected,correct);
            // Intentional diagnostic submission even when rejected by the
            // predicate: independent buyer must also reject, with zero credit.
            let key=format!("/self/artifact-result/{}",nonce.iter().map(|v|format!("{v:02x}")).collect::<String>());
            let paid=tick(Action::Write{actor:ORGANISM_ID,key,bytes:receipt,expected_version:None});
            assert_eq!(paid.code,Code::Ok);assert_eq!(paid.a_credited,if correct{300}else{0});
            drop(tick);
            assert_eq!(w.state.table_escrow.as_ref().unwrap().remaining_a,300-paid.a_credited);
            assert_eq!(w.snapshot_json(),replay.snapshot_json());assert_eq!(w.audit,replay.audit);
            println!("S29_COMMITMENT_BOUNDARY tag={tag} faulty={faulty} accepted={correct} producer_A={} verifier_A={} buyer_credit_A={} producer_hash={ph} verifier_hash={verifier_hash} replay=true",
                generated.gas_charged,checked.gas_charged,paid.a_credited);
        }
        }
    }

    // B33c: all post-install actions are generated by the bounded controller.
    // Commitment supplies a predicate, not the row. Direct source search is
    // a matched productive control, not artificially prohibited.
    #[test]
    fn s29_committed_production_native(){
        committed_production_matrix(false,false,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_source_reuse_native(){
        committed_production_matrix(true,false,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_amortization_native(){
        committed_production_matrix(false,true,false,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_turnover_native(){
        committed_production_matrix(false,false,true,false,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_break_even_native(){
        committed_production_matrix(false,false,true,true,false,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_semantic_native(){
        committed_production_matrix(false,false,true,false,true,false,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_refresh_native(){
        committed_production_matrix(false,false,true,false,true,true,false,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_write_boundary_native(){
        committed_production_matrix(false,false,true,false,true,true,true,None,false,None,false,false,false);
    }

    #[test]
    fn s29_committed_reuse_cas_repair_native(){
        for &repair in &[false,true]{
            committed_production_matrix(false,false,true,false,true,true,true,Some(repair),false,None,false,false,false);
        }
    }

    #[test]
    fn s29_commitment_value_boundary_native(){
        committed_production_matrix(false,false,true,false,true,false,false,None,true,None,false,false,false);
    }

    #[test]
    fn s29_plain_reuse_source_scale_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),false,false,false);
        }
    }

    #[test]
    fn s29_plain_reuse_copy_elimination_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,false,false);
        }
    }

    #[test]
    fn s29_plain_reuse_observed_size_policy_native(){
        for &rows in &[16usize,64]{
            committed_production_matrix(false,false,true,false,true,false,false,None,true,Some(rows),true,true,false);
        }
    }
