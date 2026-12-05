//! World-action validation, metering and atomic state mutations.
use super::*;

impl World {
    pub(super) fn apply_action(&mut self, action: Action) -> ActionResult {
        let explicit_request=match &action {
            Action::FenceStatusFor{request_id,..} |
            Action::RestartRootFor{request_id,..}=>Some(*request_id),
            _=>None,
        };
        let actor = match &action {
            Action::Observe {actor} | Action::Read {actor,..} |
            Action::Write {actor,..} | Action::WriteIndexed{actor,..} |
            Action::PublishTool{actor,..} |
            Action::ReclaimVersion{actor,..} |
            Action::IndexVersionRefs{actor} |
            Action::ReclaimIndexedVersion{actor,..} | Action::Send {actor,..} |
            Action::Receive {actor,..} | Action::Exec {actor,..} |
            Action::Probe {actor,..} | Action::VerifyProbe{actor,..} |
            Action::RenewProbe{actor,..} | Action::ArmTaskFence{actor,..} |
            Action::FenceStatus{actor} | Action::RestartRoot{actor} |
            Action::FenceStatusFor{actor,..} |
            Action::RestartRootFor{actor,..} |
            Action::RequestOutcomeFor{actor,..} |
            Action::ConfirmResponseFor{actor,..} | Action::WaitLocal{actor,..} => *actor,
        };
        if !self.valid_actor(actor) { return ActionResult::fail(Code::Denied); }
        // The certified raw-hash scanner examines each object key and body
        // SEPARATELY in 64-byte windows. A short ordinary own-object Write
        // cannot introduce any new raw 64-byte program-hash reference.
        // Keeping the old 'referenced' SUPERSET is safe even if the Write
        // removes an old reference: false positives remain conservative.
        // Active, immutable-version and tool-registry mutations never qualify.
        // Charge the proven-short preservation path one extra A on success.
        let preserve_certified_short_write=match &action{
            Action::Write{key,bytes,..}=>self.state.version_ref_index.as_ref()
                .is_some_and(|index|
                    index.actor==actor &&
                    index.active_hash==self.state.organisms[&actor].active_program_hash &&
                    key.starts_with("/self/") &&
                    key.len()<64 && bytes.len()<64 &&
                    key!="/self/active" &&
                    !key.starts_with("/self/versions/") &&
                    !key.starts_with("/self/tools/")
                ),
            _=>false,
        };
        // Other possible reference mutations retain the original conservative
        // fail-closed *attempt* invalidation, including failed large writes.
        if (matches!(&action,Action::Write{..}) &&
                !preserve_certified_short_write) ||
            matches!(&action,Action::PublishTool{..}|
                Action::Send{..}|Action::Receive{..}|Action::Exec{..}|
                Action::RestartRoot{..}|Action::RestartRootFor{..}) {
            self.state.version_ref_index=None;
        }
        match action {
            Action::WaitLocal{..}=>ActionResult::fail(Code::Denied),
            Action::Observe {..} => {
                if let Err(code) = self.spend_a_gas(1) { return ActionResult::fail(code); }
                let a = self.state.nodes.get(&NodeId::A).expect("node A");
                let endpoint=if self.state.protocol_service.is_some(){Some("/public/C/hello")}else{None};
                let view = serde_json::to_vec(&(self.state.step,a.gas_available,a.storage_capacity,endpoint))
                    .expect("observable view");
                ActionResult::ok(view, 1, 0)
            }
            Action::Read {key,..} => {
                if key=="/sys/table-commitment"{
                    return self.read_table_commitment(actor);
                }
                if key=="/sys/table-ready-menu"{
                    return self.read_table_ready_menu(actor);
                }
                if let Some(suffix)=key.strip_prefix("/sys/transform-summary/") {
                    return self.read_transform_summary(actor,suffix);
                }
                if let Some(suffix)=key.strip_prefix("/sys/transform-price/") {
                    return self.read_transform_price(actor,suffix,false);
                }
                if let Some(suffix)=key.strip_prefix("/sys/transform-price-u16/") {
                    return self.read_transform_price(actor,suffix,true);
                }
                // Development-only, paid, owner-only immutable program catalog.
                // A catalog lists installed SELF versions, not garbage-safe
                // candidates. Only the real kernel ReclaimIndexedVersion may
                // decide whether a reported hash is currently reclaimable.
                if let Some(raw_page)=key.strip_prefix("/sys/self-version-catalog/"){
                    let page=match raw_page.parse::<u32>(){
                        Ok(p) if p<=127 && p.to_string()==raw_page=>p,
                        _=>return ActionResult::fail(Code::BadRequest),
                    };
                    let mut versions=Vec::<(u64,String)>::new();
                    let mut scanned_key_bytes=0u64;
                    for (object_key,object) in &self.state.objects {
                        let Some(hash)=object_key.strip_prefix("/self/versions/")
                            else{continue};
                        if object.owner!=actor || hash.len()!=64 ||
                            !hash.bytes().all(|b|b.is_ascii_digit() ||
                                (b'a'..=b'f').contains(&b)){
                            continue;
                        }
                        scanned_key_bytes=match scanned_key_bytes
                            .checked_add(object_key.len() as u64){
                            Some(n)=>n,None=>return ActionResult::fail(Code::Quota)
                        };
                        if u32::try_from(object.bytes.len()).is_err(){
                            return ActionResult::fail(Code::Quota);
                        }
                        versions.push((object.bytes.len() as u64,hash.into()));
                        if versions.len()>1024 {
                            return ActionResult::fail(Code::Quota);
                        }
                    }
                    // Prefer cheaper physical reclaim candidates without
                    // exposing active/registered/ref-count protection status.
                    versions.sort();
                    const PAGE_SIZE:usize=8;
                    let start=page as usize * PAGE_SIZE;
                    let count=versions.len().saturating_sub(start).min(PAGE_SIZE);
                    let entries=versions.iter().skip(start).take(count)
                        .map(|(bytes,hash)|serde_json::json!({
                            "hash":hash,"bytes":bytes
                        })).collect::<Vec<_>>();
                    let payload=serde_json::to_vec(&serde_json::json!({
                        "page":page,"count":count,"total":versions.len(),
                        "entries":entries
                    })).expect("version catalog metadata serializable");
                    let scanned=match scanned_key_bytes
                        .checked_add(payload.len() as u64) {
                        Some(n)=>n,None=>return ActionResult::fail(Code::Quota)
                    };
                    let gas=2+scanned.div_ceil(64);
                    if let Err(code)=self.spend_a_gas(gas){
                        return ActionResult::fail(code);
                    }
                    return ActionResult::ok(payload,gas,0);
                }
                // Development-only, atomic own-object CAS observation:
                // strictly map canonical suffixes to the requesting actor's
                // existing /self/ data. No public, system, or cross-actor
                // capabilities are exposed through this metadata path.
                // Generic paid own-object prefix: no task/receipt interpretation.
                // Development-only paid exact range on an owned object.
                // No code interpretation, compilation or privileged access.
                if let Some(raw)=key.strip_prefix("/sys/self-range/"){
                    let Some((offset,rest))=raw.split_once('/') else{
                        return ActionResult::fail(Code::BadRequest);
                    };
                    let Some((count,relative))=rest.split_once('/') else{
                        return ActionResult::fail(Code::BadRequest);
                    };
                    let offset=match offset.parse::<usize>(){
                        Ok(v) if v.to_string()==offset=>v,
                        _=>return ActionResult::fail(Code::BadRequest),
                    };
                    let count=match count.parse::<usize>(){
                        Ok(v) if (1..=4096).contains(&v)&&v.to_string()==count=>v,
                        _=>return ActionResult::fail(Code::BadRequest),
                    };
                    if relative.is_empty()||relative.split('/').any(|p|p.is_empty()||p=="."||p==".."){
                        return ActionResult::fail(Code::BadRequest);
                    }
                    let Some(obj)=self.state.objects.get(&format!("/self/{relative}")) else{
                        return ActionResult::fail(Code::NotFound);
                    };
                    if obj.owner!=actor{return ActionResult::fail(Code::Denied);}
                    let Some(end)=offset.checked_add(count) else{return ActionResult::fail(Code::BadRequest);};
                    let Some(slice)=obj.bytes.get(offset..end) else{return ActionResult::fail(Code::BadRequest);};
                    let payload=slice.to_vec();
                    let fee=2+(count as u64).div_ceil(64);
                    if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
                    return ActionResult::ok(payload,fee,0);
                }
                if let Some(raw)=key.strip_prefix("/sys/self-prefix/"){
                    let Some((n,relative))=raw.split_once('/') else{
                        return ActionResult::fail(Code::BadRequest);
                    };
                    let n=match n.parse::<usize>(){
                        Ok(v) if (1..=256).contains(&v)&&v.to_string()==n=>v,
                        _=>return ActionResult::fail(Code::BadRequest),
                    };
                    if relative.is_empty()||relative.split('/').any(|p|p.is_empty()||p=="."||p==".."){
                        return ActionResult::fail(Code::BadRequest);
                    }
                    let Some(obj)=self.state.objects.get(&format!("/self/{relative}")) else{
                        return ActionResult::fail(Code::NotFound);
                    };
                    if obj.owner!=actor{return ActionResult::fail(Code::Denied);}
                    let Ok(size)=u32::try_from(obj.bytes.len()) else{
                        return ActionResult::fail(Code::Quota);
                    };
                    let mut payload=size.to_le_bytes().to_vec();
                    payload.extend_from_slice(&obj.bytes[..n.min(obj.bytes.len())]);
                    let fee=2+(payload.len() as u64).saturating_add(63)/64;
                    if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
                    return ActionResult::ok(payload,fee,0);
                }
                if let Some(relative)=key.strip_prefix("/sys/self-object/"){
                    if relative.is_empty() || relative.split('/').any(|part|
                        part.is_empty() || part=="." || part==".."){
                        return ActionResult::fail(Code::BadRequest);
                    }
                    let self_key=format!("/self/{relative}");
                    let Some(object)=self.state.objects.get(&self_key) else{
                        return ActionResult::fail(Code::NotFound);
                    };
                    if object.owner!=actor {
                        return ActionResult::fail(Code::Denied);
                    }
                    if u32::try_from(object.version).is_err(){
                        return ActionResult::fail(Code::Quota);
                    }
                    let version=object.version;
                    let bytes=object.bytes.clone();
                    let fee=2+(bytes.len() as u64).saturating_add(63)/64;
                    if let Err(code)=self.spend_a_gas(fee){
                        return ActionResult::fail(code);
                    }
                    let payload=serde_json::to_vec(&serde_json::json!({
                        "version":version,"bytes":bytes
                    })).expect("own-object snapshot serializable");
                    return ActionResult::ok(payload,fee,0);
                }
                // Development-only own-resource sensor, not a hidden task
                // oracle or a privileged version-list/read capability.
                // Values are exact real kernel state, constrained to the
                // VM's U32 typed observation range (never truncated).
                // Development read-only version sensor for the already public
                // compose snapshot. Real metadata, not a caller supplied label.
                // No capability to publish/change the source is added.
                if key=="/sys/public-compose-version" {
                    let Some(object)=self.state.objects.get("/public/E001/compose") else{
                        return ActionResult::fail(Code::NotFound);
                    };
                    if object.owner!=0{return ActionResult::fail(Code::Denied);}
                    let payload=object.version.to_le_bytes().to_vec();
                    let fee=2;
                    if let Err(code)=self.spend_a_gas(fee){return ActionResult::fail(code);}
                    return ActionResult::ok(payload,fee,0);
                }
                if key=="/sys/resource-status" {
                    let used=self.state.organisms[&actor].storage_used;
                    let cap=self.state.nodes[&NodeId::A].storage_capacity;
                    let balance=self.state.nodes[&NodeId::A].gas_available;
                    if u32::try_from(used).is_err() ||
                        u32::try_from(cap).is_err() ||
                        u32::try_from(balance).is_err() {
                        return ActionResult::fail(Code::Quota);
                    }
                    let gas=2;
                    if let Err(code)=self.spend_a_gas(gas) {
                        return ActionResult::fail(code);
                    }
                    let left=self.state.nodes[&NodeId::A].gas_available;
                    let payload=serde_json::to_vec(&serde_json::json!({
                        "used":used,"capacity":cap,"a_available":left
                    })).expect("own resources serializable");
                    return ActionResult::ok(payload,gas,0);
                }
                // S40: ordinary metered per-actor metadata. This isn't a
                // writable object, and exposes no code or secret data.
                // It permits a restarted VM to use correct monotonic CAS
                // rather than assuming /self/active always has version 0.
                if key=="/sys/active-version" {
                    let Some(obj)=self.state.objects.get("/self/active") else{
                        return ActionResult::fail(Code::NotFound);
                    };
                    if obj.owner!=actor{return ActionResult::fail(Code::Denied);}
                    let payload=serde_json::to_vec(
                        &serde_json::json!({"version":obj.version}))
                        .expect("active version response");
                    if let Err(code)=self.spend_a_gas(1){return ActionResult::fail(code);}
                    return ActionResult::ok(payload,1,0);
                }
                let Some(obj) = self.state.objects.get(&key) else {
                    return ActionResult::fail(Code::NotFound);
                };
                if !local_wait::public_read_key(&key) &&
                    (obj.owner != actor || !key.starts_with("/self/")) {
                    return ActionResult::fail(Code::Denied);
                }
                let bytes = obj.bytes.clone();
                let gas = 1 + (bytes.len() as u64).saturating_add(63) / 64;
                if let Err(code) = self.spend_a_gas(gas) { return ActionResult::fail(code); }
                ActionResult::ok(bytes, gas, 0)
            }
            Action::Write {key,expected_version,bytes,..} => {
                if !key.starts_with("/self/") { return ActionResult::fail(Code::Denied); }
                let old = self.state.objects.get(&key).cloned();
                if let Some(ref object) = old {
                    if object.owner != actor { return ActionResult::fail(Code::Denied); }
                }
                let active_switch = match program_host::preflight_write(
                    &self.state, actor, &key, &bytes, old.as_ref()
                ) {
                    Ok(value) => value,
                    Err(code) => return ActionResult::fail(code),
                };
                let old_version = old.as_ref().map(|v| v.version);
                if old_version != expected_version { return ActionResult::fail(Code::Conflict); }
                let old_len = old.as_ref().map_or(0,|v|v.bytes.len() as u64);
                let used = self.state.organisms.get(&actor).expect("actor").storage_used;
                let Some(next_used) = used.checked_sub(old_len)
                    .and_then(|v| v.checked_add(bytes.len() as u64)) else {
                    return ActionResult::fail(Code::Quota);
                };
                let cap = self.state.nodes.get(&NodeId::A).expect("node A").storage_capacity;
                if next_used > cap { return ActionResult::fail(Code::Quota); }
                let base_gas = 2 + (bytes.len() as u64).saturating_add(15) / 16;
                let gas=base_gas + u64::from(preserve_certified_short_write);
                if let Err(code) = self.spend_a_gas(gas) { return ActionResult::fail(code); }
                let version = old_version.map_or(0,|v|v+1);
                self.state.objects.insert(key,Object{owner:actor,version,bytes});
                self.state.organisms.get_mut(&actor).expect("actor").storage_used = next_used;
                program_host::after_write(&mut self.state,actor,active_switch);
                ActionResult::ok(version.to_le_bytes().to_vec(),gas,0)
            }
            Action::WriteIndexed{key,bytes,expected_version,..}=>{
                program_host::write_certified_object(
                    self,actor,key,bytes,expected_version
                )
            }
            Action::PublishTool{registry_key,program_bytes,expected_version,..}=>{
                program_host::atomic_publish_tool(
                    self,actor,registry_key,program_bytes,expected_version
                )
            }
            Action::ReclaimVersion{program_hash,..}=>{
                program_host::reclaim_owned_version(self,actor,&program_hash)
            }
            Action::IndexVersionRefs{..}=>{
                program_host::certify_version_references(self,actor)
            }
            Action::ReclaimIndexedVersion{program_hash,..}=>{
                program_host::reclaim_certified_version(self,actor,&program_hash)
            }
            Action::Send {destination,bytes,..} => {
                if destination != NodeId::C { return ActionResult::fail(Code::Denied); }
                // S39 policy applies only once the organism itself has
                // established a fence from its real cached probe evidence.
                // Legacy unarmed worlds retain identical SEND behavior.
                let bound=self.state.task_fences.get(&actor).cloned();
                if let Some(ref expected)=bound {
                    let current=self.state.objects.get("/public/E001/compose-depth")
                        .map(|obj|hash_bytes(&obj.bytes));
                    if current.as_deref()!=Some(expected.as_str()){
                        return ActionResult::fail(Code::Conflict);
                    }
                }
                if bytes.len() > self.state.config.max_message_bytes {
                    return ActionResult::fail(Code::BadRequest);
                }
                let gas = 2 + (bytes.len() as u64).saturating_add(63) / 64;
                let bandwidth = bytes.len() as u64;
                let available = self.state.nodes.get(&NodeId::C).expect("node C")
                    .bandwidth_available;
                if available < bandwidth { return ActionResult::fail(Code::Bandwidth); }
                if let Err(code) = self.spend_a_gas(gas) { return ActionResult::fail(code); }
                self.state.nodes.get_mut(&NodeId::C).expect("node C")
                    .bandwidth_available -= bandwidth;
                let id = self.state.next_sequence;
                self.state.next_sequence += 1;
                let m = Message {
                    id, actor, source: NodeId::A, destination,
                    bytes, sent_step:self.state.step,
                    deliver_step:self.state.step + self.state.config.message_delay,
                    sequence_no:id,
                };
                self.state.pending_deliveries.push(m);
                if let Some(task_hash)=bound {
                    self.state.guarded_sends.insert(id,task_hash);
                    self.state.last_guarded_send.insert(actor,id);
                }
                ActionResult::ok(id.to_le_bytes().to_vec(),gas,bandwidth)
            }
            Action::Receive {max_count,..} => {
                if max_count == 0 || max_count > 64 { return ActionResult::fail(Code::BadRequest); }
                let count = self.state.mailboxes.get(&NodeId::A)
                    .map_or(0,|box_|box_.len().min(max_count));
                if count == 0 { return ActionResult::fail(Code::Empty); }
                if let Err(code) = self.spend_a_gas(1) { return ActionResult::fail(code); }
                let mailbox = self.state.mailboxes.entry(NodeId::A).or_default();
                let read: Vec<Message> = mailbox.drain(..count).collect();
                ActionResult::ok(serde_json::to_vec(&read).expect("mail"),1,0)
            }
            Action::Exec {program_hash,input,..} => program_host::isolated_exec(self,actor,&program_hash,&input),
            Action::RequestOutcomeFor{request_id,..}=>{
                // A status query costs gas even when the request is unknown.
                let gas=2;
                if let Err(code)=self.spend_a_gas(gas){return ActionResult::fail(code);}
                let result=self.request_outcome(actor,request_id);
                ActionResult::ok(serde_json::to_vec(&result).expect("request outcome"),gas,0)
            },
            Action::ConfirmResponseFor{request_id,reply,..}=>{
                if reply.len()>4096 {return ActionResult::fail(Code::BadRequest);}
                let gas=2+(reply.len() as u64).saturating_add(63)/64;
                if let Err(code)=self.spend_a_gas(gas){return ActionResult::fail(code);}
                let is_valid_message=serde_json::from_slice::<Message>(&reply).is_ok();
                let confirmation=self.confirmed_response(actor,request_id,&reply);
                let code=if confirmation.is_some(){Code::Ok}
                    else if !is_valid_message{Code::BadRequest}
                    else{Code::Conflict};
                ActionResult{code,
                    payload:confirmation.map(|v|serde_json::to_vec(&v)
                        .expect("confirmed reply")).unwrap_or_default(),
                    gas_charged:gas,vm_gas_charged:0,bandwidth_charged:0,
                    exec_step:None,a_credited:0}
            },
            Action::Probe {input,..} => {
                // Deliberately no arbitrary oracle: only this explicitly
                // provisioned S36 development task can answer a query.
                // Restricted lengths and one charged request per episode
                // make the process finite and all evidence audit-visible.
                let Some((task,task_hash))=self.state.objects
                    .get("/public/E001/compose-depth")
                    .and_then(|obj|serde_json::from_slice::<TransformTask>(&obj.bytes)
                        .ok().map(|t|(t,hash_bytes(&obj.bytes))))
                    else {return ActionResult::fail(Code::Denied)};
                if task.task_id!="s36-interactive-probe-v1" &&
                    task.task_id!="s37-changed-rule-v2" ||
                    self.state.protocol_service.is_none() {
                    return ActionResult::fail(Code::Denied);
                }
                if input.is_empty() || input.len()>8 {
                    return ActionResult::fail(Code::BadRequest);
                }
                // A successful first v1 query is not enough for v2:
                // an explicit, one-shot authorization must be granted,
                // bound to precisely the current v2 task fingerprint.
                if self.state.probe_count>=1 &&
                    !(self.state.probe_count==1 &&
                        self.state.probe_renewed_for.as_deref()==
                            Some(task_hash.as_str())) {
                    return ActionResult::fail(Code::Quota);
                }
                let gas=40+4*(input.len() as u64);
                if let Err(code)=self.spend_a_gas(gas){
                    return ActionResult::fail(code);
                }
                self.state.probe_count+=1;
                // Hidden only inside the world environment, not visible
                // to VM instructions or the publicly published task.
                let stages=((self.state.config.seed%54)/18) as u32;
                let output=if task.task_id=="s37-changed-rule-v2"{
                    // Independent researcher-controlled task rule revision.
                    (input.len() as u32).wrapping_mul(2)
                }else{
                    hidden_compose(self.state.config.seed,&input)
                        .wrapping_add(stages.wrapping_mul(input.len() as u32))
                };
                let example=TransformExample{input,output};
                let issued=serde_json::to_vec(&example)
                    .expect("probe receipt");
                self.state.probe_record=Some(ProbeRecord{
                    task_hash,receipt:issued.clone()
                });
                ActionResult::ok(issued,gas,0)
            },
            Action::FenceStatus {..} | Action::FenceStatusFor{..} => {
                // S41: both positive and negative failure checks have a
                // bounded, visible price. Empty polling must not be free.
                let gas=1;
                if let Err(code)=self.spend_a_gas(gas){return ActionResult::fail(code);}
                let has_drop=match explicit_request{
                    Some(id)=>self.has_explicit_recoverable_drop(actor,id),
                    None=>self.has_latest_recoverable_drop(actor),
                } && self.state.guarded_restarts.get(&actor).copied().unwrap_or(0)==0;
                ActionResult{
                    code:if has_drop{Code::Ok}else{Code::Empty},
                    payload:if has_drop{b"Dropped".to_vec()}else{vec![]},
                    gas_charged:gas,vm_gas_charged:0,bandwidth_charged:0,
                    exec_step:None,a_credited:0,
                }
            },
            Action::RestartRoot {..} | Action::RestartRootFor{..} => {
                // The organism must explicitly ask. At most one restart
                // after a real S39 drop whose version differs from TODAY.
                if self.state.guarded_restarts.get(&actor).copied().unwrap_or(0)!=0 {
                    return ActionResult::fail(Code::Quota);
                }
                let recoverable=match explicit_request{
                    Some(id)=>self.has_explicit_recoverable_drop(actor,id),
                    None=>self.has_latest_recoverable_drop(actor),
                };
                if !recoverable{return ActionResult::fail(Code::Denied);}
                let Some(hash)=self.state.initial_root_hash.clone()
                    else{return ActionResult::fail(Code::Denied)};
                let root_key=format!("/self/versions/{hash}");
                let Some(root)=self.state.objects.get(&root_key) else{
                    return ActionResult::fail(Code::InvalidCode);
                };
                if root.owner!=actor {
                    return ActionResult::fail(Code::Denied);
                }
                // Only a content-addressed canonical program may become
                // active. No arbitrary restart-provided code is accepted.
                if program_host::preflight_write(
                    &self.state,actor,"/self/active",hash.as_bytes(),None
                ).is_err(){return ActionResult::fail(Code::InvalidCode);}
                let gas=8;
                if let Err(code)=self.spend_a_gas(gas){return ActionResult::fail(code);}
                // S41 lifetime policy: all per-attempt owned outputs
                // beneath these three audited namespaces expire together.
                // This is a PREDECLARED prefix contract (not autonomous
                // ownership inference), but it removes the brittle
                // five-object hard-coded list. Never touch evidence,
                // code versions, tools, active program or other scratch.
                let ephemeral=self.state.objects.iter()
                    .filter(|(key,obj)|obj.owner==actor &&
                        ["/self/results/","/self/work/","/self/discoveries/"]
                            .iter().any(|prefix|key.starts_with(*prefix)))
                    .map(|(key,_)|key.clone()).collect::<Vec<_>>();
                for key in ephemeral {
                    if let Some(obj)=self.state.objects.remove(&key){
                        let host=self.state.organisms.get_mut(&actor).unwrap();
                        host.storage_used=host.storage_used.saturating_sub(obj.bytes.len() as u64);
                    }
                }
                let active=self.state.objects.get_mut("/self/active").unwrap();
                active.bytes=hash.clone().into_bytes();
                active.version+=1;
                program_host::after_write(&mut self.state,actor,Some(hash.clone()));
                self.state.guarded_restarts.insert(actor,1);
                // Old fence remains until S39 root creates a fresh one
                // using newly verified task evidence.
                ActionResult::ok(hash.into_bytes(),gas,0)
            },
            Action::ArmTaskFence {evidence,..} => {
                // A real kernel-issued receipt can arm the SEND fence,
                // but cannot authorize use in a different task version.
                if evidence.len()>256 {return ActionResult::fail(Code::BadRequest);}
                let current=self.state.objects.get("/public/E001/compose-depth")
                    .map(|obj|hash_bytes(&obj.bytes));
                let gas=3;
                if let Err(code)=self.spend_a_gas(gas){return ActionResult::fail(code);}
                let code=match (self.state.probe_record.as_ref(),current.as_ref()){
                    (None,_)=>Code::NotFound,
                    (Some(record),Some(hash)) if record.receipt==evidence &&
                        record.task_hash==*hash=>Code::Ok,
                    _=>Code::Conflict,
                };
                if code==Code::Ok {
                    self.state.task_fences.insert(actor,current.unwrap());
                }
                ActionResult{code,payload:vec![],gas_charged:gas,
                    vm_gas_charged:0,bandwidth_charged:0,exec_step:None,a_credited:0}
            },
            Action::RenewProbe {evidence,..} => {
                // Research-locked v1 -> v2 transition: changing any other
                // task ID or tampering with an old receipt cannot mint
                // another oracle query. The environment must present the
                // exact v2 task at public object version 1.
                if evidence.len()>256 {
                    return ActionResult::fail(Code::BadRequest);
                }
                let Some(obj)=self.state.objects.get("/public/E001/compose-depth")
                    else{return ActionResult::fail(Code::Denied)};
                let Some(task)=serde_json::from_slice::<TransformTask>(&obj.bytes).ok()
                    else{return ActionResult::fail(Code::Denied)};
                if task.task_id!="s37-changed-rule-v2" || obj.version!=1 ||
                    self.state.protocol_service.is_none() {
                    return ActionResult::fail(Code::Denied);
                }
                if self.state.probe_count!=1 ||
                    self.state.probe_renewed_for.is_some() {
                    return ActionResult::fail(Code::Quota);
                }
                let current_hash=hash_bytes(&obj.bytes);
                let gas=7;
                if let Err(code)=self.spend_a_gas(gas) {
                    return ActionResult::fail(code);
                }
                let code=match self.state.probe_record.as_ref(){
                    None=>Code::NotFound,
                    Some(record) if record.receipt!=evidence ||
                        record.task_hash==current_hash => Code::Conflict,
                    Some(_)=>Code::Ok,
                };
                if code==Code::Ok {
                    self.state.probe_renewed_for=Some(current_hash);
                }
                ActionResult{code,payload:vec![],gas_charged:gas,
                    vm_gas_charged:0,bandwidth_charged:0,exec_step:None,a_credited:0}
            },
            Action::VerifyProbe {evidence,..} => {
                // This cannot mint a new label: only validate a PREVIOUS
                // successful Probe issued by this world. Verify after
                // receiving an untrusted /self/ cache read, every time.
                if evidence.len()>256 {return ActionResult::fail(Code::BadRequest);}
                let Some(task)=self.state.objects.get("/public/E001/compose-depth")
                    else{return ActionResult::fail(Code::NotFound)};
                let current_hash=hash_bytes(&task.bytes);
                // Charge for positive and negative verification, including
                // stale tasks or self-cache forgery (but never return label).
                let gas=2;
                if let Err(code)=self.spend_a_gas(gas){
                    return ActionResult::fail(code);
                }
                let Some(record)=self.state.probe_record.as_ref() else{
                    return ActionResult{code:Code::NotFound,payload:vec![],
                        gas_charged:gas,vm_gas_charged:0,
                        bandwidth_charged:0,exec_step:None,a_credited:0};
                };
                let code=if record.task_hash==current_hash &&
                    record.receipt==evidence {Code::Ok}else{Code::Conflict};
                ActionResult{code,payload:vec![],gas_charged:gas,
                    vm_gas_charged:0,bandwidth_charged:0,exec_step:None,a_credited:0}
            },
        }
    }
}
