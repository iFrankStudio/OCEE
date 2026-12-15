//! World construction, snapshot access, and deterministic tick orchestration.
use super::*;

impl World {
    pub fn new(config: Config) -> Self {
        assert!(config.epoch_length > 0, "epoch_length must be positive");
        assert!(config.message_delay > 0, "delivery delay must be positive");
        let mut nodes = BTreeMap::new();
        nodes.insert(NodeId::A, NodeState {
            gas_per_epoch: config.a_gas_per_epoch, gas_available: 0,
            storage_capacity: config.a_storage_bytes,
            bandwidth_per_epoch: 0, bandwidth_available: 0,
        });
        nodes.insert(NodeId::B, NodeState {
            gas_per_epoch: config.b_gas_per_epoch, gas_available: 0,
            storage_capacity: config.b_storage_bytes,
            bandwidth_per_epoch: 0, bandwidth_available: 0,
        });
        nodes.insert(NodeId::C, NodeState {
            gas_per_epoch: 0, gas_available: 0,
            storage_capacity: 0,
            bandwidth_per_epoch: config.c_bandwidth_per_epoch,
            bandwidth_available: 0,
        });
        let mut organisms = BTreeMap::new();
        organisms.insert(ORGANISM_ID, OrganismHostState {
            id: ORGANISM_ID, home: NodeId::A, storage_used: 0,
            active_program_hash: None, vm_continuation: None,
            pending_feedback: None, last_return: None, local_wait:None,
        });
        Self {
            state: WorldState {
                schema_version: 1, step: 0, last_granted_epoch: None,
                rng_state: config.seed, config, nodes, organisms,
                objects: BTreeMap::new(), mailboxes: BTreeMap::new(),
                pending_deliveries: vec![], events: vec![], next_sequence: 0,
                protocol_service: None, service_events: vec![],
                probe_count: 0,probe_record:None,probe_renewed_for:None,
                task_fences:BTreeMap::new(),guarded_sends:BTreeMap::new(),
                fence_drops:vec![],last_guarded_send:BTreeMap::new(),
                initial_root_hash:None,guarded_restarts:BTreeMap::new(),
                version_ref_index:None,transform_escrow:None,table_escrow:None,local_wait_enabled:None,
            },
            audit: vec![],
        }
    }

    /// Construct a self-contained simulated C/B service; never opens sockets.
    /// The protocol parameters are kept in privileged world state, not OBSERVE.
    pub fn with_protocol(config:Config,family:Family,seed:u64)->Self {
        let mut world=Self::new(config);
        world.state.protocol_service=Some(Service::new(family,seed));
        world
    }

    pub fn schedule_event(&mut self, event: ScheduledEvent) {
        assert!(event.due_step >= self.state.step, "cannot schedule event in the past");
        self.state.events.push(event);
    }

    pub fn state_hash(&self) -> String { canonical_hash(&self.state) }

    pub fn snapshot_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("serializable snapshot")
    }

    pub fn from_snapshot(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// Externally driven P1 action or explicit driver NOOP.
    pub fn tick(&mut self, action: Option<Action>) -> ActionResult {
        // Waiting actors cannot be advanced by a free driver tick. The sole
        // exception is a staged, authorized root replacement intervention.
        if self.state.organisms.values().any(|h|h.local_wait.is_some()) {
            if !matches!(&action,Some(Action::Write{actor,key,..}) if key=="/self/active" && self.state.organisms.get(actor).is_some_and(|h|h.local_wait.is_some())) {
                return ActionResult::fail(Code::Denied);
            }
            let mut staged=self.clone();
            let r=staged.tick_mode(action,None,None);
            if r.code==Code::Ok && !staged.state.organisms.values().any(|h|h.local_wait.is_some()) {
                *self=staged;return r;
            }
            return ActionResult::fail(if r.code==Code::Ok{Code::Denied}else{r.code});
        }
        self.tick_mode(action,None,None)
    }

    /// P2: execute the active organism program; it may yield at most one action
    /// and only the world kernel actually commits that action.
    pub fn tick_autonomous(&mut self, actor:u64) -> ActionResult {
        // An invalid/other actor cannot advance a registered wait without its debit.
        if self.state.organisms.values().any(|h|h.local_wait.is_some() && h.id!=actor){
            return ActionResult::fail(Code::Denied);
        }
        self.tick_mode(None,Some(actor),None)
    }

    /// Opt-in experiment boundary. The caller must supply the same policy on
    /// replay. Reject before applying a VM intent, retaining the attempted
    /// action, VM cost and Denied receipt in the ordinary audit chain.
    pub fn tick_autonomous_restricted(&mut self, actor:u64, allow:&dyn Fn(&Action)->bool)->ActionResult {
        self.tick_mode(None,Some(actor),Some(allow))
    }

    fn tick_mode(&mut self, input:Option<Action>, organism:Option<u64>,
        allow:Option<&dyn Fn(&Action)->bool>)->ActionResult {
        let k = self.state.step;
        self.deliver_events();
        self.grant_epoch_if_needed();
        self.publish_hello_sample();
        self.publish_work_item();
        if self.state.table_escrow.as_ref().is_some_and(|e|e.release_steps.is_some()){
            self.publish_due_table_demand(k);
        }else{
            self.publish_transform_task();
            self.publish_compose_task();
        }
        self.process_service_inbox(); // deterministic service phase, before VM intent
        let waiting=organism.filter(|actor|self.state.organisms.get(actor).is_some_and(|h|h.local_wait.is_some()));
        let wait_result=waiting.map(|actor|self.advance_local_wait(actor,k));
        let (action, vm_used, no_action_code, binary_read, metered_read) = if waiting.is_some(){
            (None,0,Code::Ok,false,false)
        } else if let Some(actor)=organism {
            let state=self.prepare_organism_action(actor);
            (state.action,state.gas_used,state.status,state.binary_read,state.metered_read)
        } else {(input,0,Code::Ok,false,false)};
        let denied=allow.is_some_and(|check|action.as_ref().is_some_and(|a|!check(a)));
        let mut result = match action.clone() {
            Some(_) if denied => ActionResult::fail(Code::Denied),
            None if wait_result.is_some()=>wait_result.unwrap(),
            Some(Action::WaitLocal{actor,mode,key,duration}) if organism==Some(actor)=>self.register_local_wait(actor,mode,key,duration,k),
            Some(a) => self.apply_action(a),
            None if no_action_code==Code::Ok => ActionResult::ok(vec![],0,0),
            None => ActionResult::fail(no_action_code),
        };
        result.vm_gas_charged=vm_used;
        if organism.is_none() && action.is_none() && self.state.transform_escrow.is_none() &&
            self.state.table_escrow.as_ref().is_some_and(|e|e.idle_rent.is_some()){
            result=self.charge_table_idle_residency();
        }
        if self.state.transform_escrow.is_some() && result.code==Code::Ok {
            if let Some(Action::Write{actor,key,expected_version:None,..})=action.as_ref(){
                result.a_credited=self.settle_transform_write(*actor,key,k);
                if result.a_credited==0{self.decline_transform_write(*actor,key,k);}
            }
        }
        if self.state.table_escrow.is_some() && self.state.transform_escrow.is_none() && result.code==Code::Ok {
            if let Some(Action::Write{actor,key,expected_version,..})=action.as_ref(){
                result.a_credited=self.settle_table_write(*actor,key,k,*expected_version);
            }
        }
        if matches!(action.as_ref(),Some(Action::Exec{..})) &&
            matches!(result.code,Code::Ok|Code::InvalidCode){
            result.exec_step=u32::try_from(k).ok();
        }
        if let Some(Action::Exec{actor,program_hash,input})=action.as_ref().filter(|_|!denied){
            self.publish_boundary_witness(*actor,program_hash,input,result.code,k);
            self.publish_semantic_witness(*actor,program_hash,input,result.code,k);
            self.publish_secondary_audit(*actor,program_hash,input,result.code,k);
        }
        if let Some(actor)=organism {
            // When switching the active program, the previous continuation has
            // been invalidated by after_write; never deliver old feedback to it.
            if let Some(host)=self.state.organisms.get_mut(&actor) {
                if host.vm_continuation.as_ref().is_some_and(|c| c.awaiting.is_some())
                    && action.is_some() {
                    let mut feedback=if metered_read{result.metered_read_feedback()}else if binary_read{result.binary_read_feedback()}else{
                        serde_json::to_vec(&result).expect("serializable action feedback")
                    };
                    // The opt-in field is exactly the sum of the two already
                    // visible charges, never an estimate or a future fee.
                    if !binary_read&&self.state.transform_escrow.as_ref().and_then(|e|e.fee_total_feedback)==Some(true){
                        if let Some(total)=result.gas_charged.checked_add(result.vm_gas_charged){
                            assert_eq!(feedback.pop(),Some(b'}'));
                            feedback.extend_from_slice(format!(",\"f\":{total}}}").as_bytes());
                        }
                    }
                    // A successful wait registration defers its sole feedback until wake.
                    if host.local_wait.is_none(){host.pending_feedback=Some(feedback);}
                    // Opt-in storage representation only: resume enters the
                    // next block from forwarded values + feedback, not the
                    // old register map. Never prune an exhausted slice.
                    if self.state.table_escrow.as_ref().and_then(|e|e.compact_awaiting)==Some(true){
                        let c=host.vm_continuation.as_mut().unwrap();
                        assert!(c.awaiting.is_some());c.registers.clear();
                    }
                }
            }
        }
        self.state.step = self.state.step.checked_add(1).expect("world step overflow");
        let state_hash = self.state_hash();
        let previous_record_hash = self.audit.last()
            .map_or_else(|| "GENESIS".to_owned(), |r| r.record_hash.clone());
        let record_hash = canonical_hash(&(
            k, &action, &result, &state_hash, &previous_record_hash
        ));
        self.audit.push(AuditRecord{
            step:k, action, result:result.clone(),
            state_hash, previous_record_hash, record_hash,
        });
        result
    }
}
