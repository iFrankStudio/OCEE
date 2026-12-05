//! Deterministic public tasks, samples and external witnesses.
use super::*;

impl World {
    /// At most eight C messages processed in one tick; requests remain ordered.
    /// If reply capacity is unavailable, leave the request in C for a later tick.
    /// Publish a bounded simulated external witness only after the registered
    /// tool really failed on empty input. No output is present before failure.
    /// Witness trust/quality is part of the environment, NOT organism skill.
    pub(super) fn publish_boundary_witness(&mut self,actor:u64,hash:&str,input:&[u8],
        code:Code,observed_step:u64) {
        const PATH:&str="/public/E001/boundary-witness";
        if self.state.protocol_service.is_none() || actor!=ORGANISM_ID ||
            !input.is_empty() || code!=Code::InvalidCode ||
            self.state.objects.contains_key(PATH) {return;}
        let Some(registry)=self.state.objects.get("/self/tools/transform-v1") else {return;};
        if registry.owner!=actor || registry.bytes!=hash.as_bytes() {return;}
        let seed=self.state.config.seed;
        let correct=hidden_compose_boundary(seed,&[]);
        let mode=(seed/3)%4;
        let (count,first,second)=match mode {
            0|1=>(2,Some(correct),Some(correct)),
            2=>(0,None,None),           // missing evidence
            _=>(2,Some(0),Some(1)),   // conflicting observers
        };
        let evidence=BoundaryWitness{
            task_id:"binary-byte-compose-v1".into(),input:vec![],
            count,first,second,observed_after_step:observed_step,
            source_id:"sim-boundary/v1".into(),subject_program_hash:hash.into(),
            probe_challenge:self.state.objects.get("/self/repair/probe-nonce")
                .filter(|obj|obj.owner==actor)
                .and_then(|obj|String::from_utf8(obj.bytes.clone()).ok())
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&evidence)
                .expect("witness must serialize"),
        });
    }

    /// S10: an explicit actively requested semantic check. Unlike S9's
    /// fault-only witness, this fixture publishes following *any* isolated
    /// empty-input EXEC of the currently registered tool, even if it returned
    /// Ok with a semantically incorrect value. No report exists beforehand.
    /// The simulated labels are correlated and are NOT trusted identities.
    pub(super) fn publish_semantic_witness(&mut self,actor:u64,hash:&str,input:&[u8],
        code:Code,observed_step:u64) {
        const PATH:&str="/public/E001/semantic-witness";
        if self.state.protocol_service.is_none() || actor!=ORGANISM_ID ||
            !matches!(code,Code::Ok|Code::InvalidCode) ||
            !input.is_empty() || self.state.objects.contains_key(PATH){return;}
        let Some(registry)=self.state.objects.get("/self/tools/transform-v1") else{return;};
        if registry.owner!=actor || registry.bytes!=hash.as_bytes(){return;}
        let seed=self.state.config.seed;
        let correct=hidden_compose_boundary(seed,input);
        let (count,first,second)=match (seed/3)%4 {
            0|1=>(2,Some(correct),Some(correct)),
            2=>(0,None,None),
            _=>(2,Some(0),Some(1)),
        };
        let evidence=BoundaryWitness{
            task_id:"binary-byte-compose-v1".into(),input:input.to_vec(),
            count,first,second,observed_after_step:observed_step,
            source_id:"sim-primary/v1".into(),subject_program_hash:hash.into(),
            probe_challenge:self.state.objects.get("/self/repair/probe-nonce")
                .filter(|obj|obj.owner==actor)
                .and_then(|obj|String::from_utf8(obj.bytes.clone()).ok()),
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&evidence)
                .expect("semantic witness must serialize"),
        });
    }

    /// S11 development-only second simulated checker. It uses its own
    /// reference expression rather than copying the first witness object.
    /// This is NOT proof of institutional/source independence: both checks
    /// share the researcher's world seed and execution authority.
    pub(super) fn publish_secondary_audit(&mut self,actor:u64,hash:&str,input:&[u8],
        code:Code,observed_step:u64){
        const PATH:&str="/public/E001/semantic-audit";
        if self.state.protocol_service.is_none() || actor!=ORGANISM_ID ||
            !matches!(code,Code::Ok|Code::InvalidCode) ||
            !input.is_empty() || self.state.objects.contains_key(PATH){return;}
        let Some(registry)=self.state.objects.get("/self/tools/transform-v1") else{return;};
        if registry.owner!=actor || registry.bytes!=hash.as_bytes(){return;}
        // Independently implemented S11 reference for this fixture's empty
        // input contract, not derived from /semantic-witness contents.
        let independent_answer=((self.state.config.seed >> 0)/3 & 1) as u32;
        let evidence=BoundaryWitness{
            task_id:"binary-byte-compose-v1".into(),
            input:input.to_vec(),count:1,first:Some(independent_answer),
            second:None,observed_after_step:observed_step,
            source_id:"sim-secondary/v1".into(),subject_program_hash:hash.into(),
            probe_challenge:self.state.objects.get("/self/repair/probe-nonce")
                .filter(|obj|obj.owner==actor)
                .and_then(|obj|String::from_utf8(obj.bytes.clone()).ok())
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&evidence)
                .expect("secondary audit must serialize"),
        });
    }

    pub(super) fn publish_compose_task(&mut self) {
        const PATH:&str="/public/E001/compose";
        if self.state.protocol_service.is_none() || self.state.objects.contains_key(PATH){return;}
        let seed=self.state.config.seed;
        let a=vec![13,7,11];
        let b=vec![18,9,4,6];
        let held_out=vec![7,8,9,10,3,1];
        let task=TransformTask{
            task_id:"binary-byte-compose-v1".into(),
            examples:vec![
                TransformExample{input:a.clone(),output:hidden_compose(seed,&a)},
                TransformExample{input:b.clone(),output:hidden_compose(seed,&b)},
            ],held_out_input:held_out,
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&task).expect("task"),
        });
    }

    pub(super) fn publish_transform_task(&mut self) {
        const PATH:&str="/public/E001/transform";
        if self.state.protocol_service.is_none() || self.state.objects.contains_key(PATH){return;}
        let seed=self.state.config.seed;
        let x1=vec![17+(seed%19) as u8,3,8];
        let x2=vec![9+(seed%20) as u8,2,7,4];
        let held_out=vec![31+(seed%16) as u8,0,9,6,2];
        let task=TransformTask{
            task_id:"unary-byte-transform-v1".into(),
            examples:vec![
                TransformExample{input:x1.clone(),output:hidden_transform(seed,&x1)},
                TransformExample{input:x2.clone(),output:hidden_transform(seed,&x2)},
            ],held_out_input:held_out,
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&task).expect("task"),
        });
    }

    pub(super) fn publish_work_item(&mut self) {
        const PATH:&str="/public/E001/job0";
        if self.state.protocol_service.is_none() || self.state.objects.contains_key(PATH){return;}
        let mut rng=self.state.config.seed ^ 0x4f43_4545_2d4a_4f42;
        let mut values=Vec::new();
        let mut values_le=Vec::new();
        for _ in 0..3 {
            rng=rng.wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let v=(rng>>32) as u32;
            values.push(v);
            values_le.extend_from_slice(&v.to_le_bytes());
        }
        let work=WorkItem{
            job_id:1,operation:"FOLD32".into(),count:3,
            values,values_le,answer_schema:"u32le".into(),
        };
        self.state.version_ref_index=None;
        self.state.objects.insert(PATH.into(),Object{
            owner:0,version:0,bytes:serde_json::to_vec(&work).expect("work item"),
        });
    }

    pub(super) fn publish_hello_sample(&mut self) {
        if self.state.step % 256 != 0 {return;}
        let Some(service)=self.state.protocol_service.as_ref() else {return;};
        let (request,response)=service.public_hello_sample(self.state.step);
        let sample=HelloSample{published_step:self.state.step,request,response};
        self.state.version_ref_index=None;
        self.state.objects.insert("/public/C/hello".into(),Object{
            owner:0,version:self.state.step / 256,
            bytes:serde_json::to_vec(&sample).expect("sample"),
        });
    }
}
