//! Cérebro offline e determinístico: fatos observados, planejamento limitado e
//! executor separado. Nenhuma decisão de alto nível altera o mundo diretamente.
use std::collections::{BinaryHeap, HashMap};
use std::cmp::Reverse;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum Mode { Autonomous, Follow, Stay }
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum Intent { Idle, Follow, Retreat, SeekAir, SeekShelter, Eat, Heal, Defend, Work }
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Request { Follow, Stay, Free, Work, AttackPlayer, LootPrivate }
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Decision { Accept(Mode), Refuse(&'static str), Adapt(Intent) }

#[derive(Debug, Clone, Copy)]
pub struct Observation {
    pub health: f32,
    pub max_health: f32,
    pub air: Option<i32>,
    pub burning: bool,
    pub in_lava: bool,
    pub falling: bool,
    pub hunger: Option<u8>,
    pub food: bool,
    pub medicine: bool,
    pub owner_visible: bool,
    pub distance_to_owner: f64,
    pub threat: Threat,
}
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct Threat {
    pub observed_attack: bool,
    pub anticipated: bool,
    pub visible: bool,
    pub player: bool,
    pub pvp_confirmed: bool,
    pub allies_in_danger: bool,
    pub recent_hits: u8,
    pub severe_pressure: bool,
}
impl Default for Observation {
    fn default() -> Self {
        Self { health:20., max_health:20., air:None,burning:false,in_lava:false,
            falling:false,hunger:None,food:false,medicine:false,owner_visible:false,
            distance_to_owner:0.,threat:Threat::default() }
    }
}
impl Observation {
    pub fn health_fraction(&self) -> f32 {
        if self.health.is_finite() && self.max_health.is_finite() && self.max_health > 0. {
            (self.health / self.max_health).clamp(0.,1.)
        } else { 0. }
    }
}
pub fn decide_request(req: Request, trusted: bool, obs: &Observation) -> Decision {
    if !trusted { return Decision::Refuse("Não tenho autorização para isso."); }
    if matches!(req,Request::AttackPlayer | Request::LootPrivate) {
        return Decision::Refuse("Não vou atacar sem motivo nem tomar itens alheios.");
    }
    if obs.in_lava || obs.burning || obs.falling || obs.air.is_some_and(|v|v<=40)
        || obs.health_fraction() <= 0.25 || obs.threat.observed_attack || obs.threat.anticipated {
        return Decision::Adapt(choose(Mode::Autonomous,obs));
    }
    match req {
        Request::Follow => Decision::Accept(Mode::Follow),
        Request::Stay => Decision::Accept(Mode::Stay),
        Request::Free => Decision::Accept(Mode::Autonomous),
        Request::Work => Decision::Adapt(Intent::Work),
        _ => unreachable!()
    }
}
pub fn choose(mode: Mode, o: &Observation) -> Intent {
    if o.air.is_some_and(|a|a<=40) { return Intent::SeekAir; }
    if o.in_lava || o.burning || o.falling { return Intent::Retreat; }
    if o.health_fraction() <= 0.25 {
        return if o.medicine { Intent::Heal } else { Intent::Retreat };
    }
    if o.threat.anticipated&&!o.threat.observed_attack{return Intent::Retreat;}
    if o.threat.observed_attack {
        if !o.threat.visible || o.threat.severe_pressure { return Intent::Retreat; }
        if o.threat.player && !o.threat.pvp_confirmed { return Intent::Retreat; }
        if o.threat.allies_in_danger || o.health_fraction() < 0.6 || o.threat.recent_hits >= 3 {
            return Intent::Retreat;
        }
        return Intent::Defend;
    }
    if o.hunger.is_some_and(|h|h<=6) { return if o.food {Intent::Eat} else {Intent::SeekShelter}; }
    if mode == Mode::Stay { return Intent::Idle; }
    if mode == Mode::Follow && o.owner_visible && o.distance_to_owner.is_finite() && o.distance_to_owner>3.0 {
        return Intent::Follow;
    }
    Intent::Idle
}

/// A commitment stabilizes *intent*, not permission to perform an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Commitment { pub intent: Intent, pub since: u64, pub mode: Mode }
fn urgency(i:Intent)->u8{match i{
    Intent::SeekAir=>6,Intent::Retreat=>5,Intent::Heal=>4,Intent::Defend=>3,
    Intent::Eat|Intent::SeekShelter=>2,Intent::Follow|Intent::Work=>1,Intent::Idle=>0,
}}
pub fn choose_stable(mode:Mode,o:&Observation,prior:Option<Commitment>,tick:u64,min_ticks:u64)->Commitment{
    let wanted=choose(mode,o);
    let fresh=Commitment{intent:wanted,since:tick,mode};
    let Some(old)=prior else{return fresh;};
    if tick<old.since||mode!=old.mode{return fresh;}
    if wanted==old.intent{return old;}
    // Equal-priority substitution and urgent escalation must never wait.
    // A different live emergency also overrides obsolete commitments.
    if urgency(wanted)>=urgency(old.intent)||matches!(wanted,Intent::SeekAir|Intent::Retreat|Intent::Heal)
        ||tick-old.since>=min_ticks{return fresh;}
    old
}
/// A retained intent is a quiet settling period if its live basis disappeared.
/// In particular this must never authorize chasing or attacking a stale target.
pub fn executable(mode:Mode,o:&Observation,c:Commitment)->Intent{
    let wanted=choose(mode,o);
    if wanted==c.intent||matches!(wanted,Intent::SeekAir|Intent::Retreat|Intent::Heal){wanted}
    else if wanted==Intent::Defend&&c.intent==Intent::Retreat{Intent::Retreat}
    else{Intent::Idle}
}
/// Normal work may resume only after the previous urgent intent settles.
pub fn permits_work(c:Commitment)->bool{urgency(c.intent)<=1}

/// Fatos booleanos de uma operação. O executor confirma efeitos reais antes de
/// atualizar sua observação. A busca nunca supõe que um recurso existe no mundo.
pub type Facts = u64;
pub const FOOD:Facts=1<<0;
pub const HUNGRY:Facts=1<<1;
pub const SAFE:Facts=1<<2;
pub const CHEST_AUTH:Facts=1<<3;
pub const CHEST_FOOD_OBSERVED:Facts=1<<4;
pub const CHEST_REACHABLE:Facts=1<<5;
pub const AT_CHEST:Facts=1<<6;
pub const FURNACE_READY:Facts=1<<7;
pub const RAW_FOOD:Facts=1<<8;
pub const FUEL:Facts=1<<9;
pub const AT_FURNACE:Facts=1<<10;
pub const MEDICINE:Facts=1<<11;
pub const INJURED:Facts=1<<12;
pub const IN_COVER:Facts=1<<13;
pub const COVER_OBSERVED:Facts=1<<14;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum SkillId { MoveChest, TakeFood, Eat, MoveCover, MoveFurnace, Cook, DrinkMedicine }
#[derive(Debug, Clone, Copy)]
pub struct Skill {
    pub id: SkillId, pub requires: Facts, pub forbids: Facts,
    pub adds: Facts, pub clears: Facts, pub cost: u16, pub risk: u16,
}
pub const SKILLS:[Skill;7]=[
    Skill{id:SkillId::MoveChest,requires:CHEST_AUTH|CHEST_FOOD_OBSERVED|CHEST_REACHABLE,forbids:0,adds:AT_CHEST,clears:0,cost:8,risk:1},
    Skill{id:SkillId::TakeFood,requires:CHEST_AUTH|CHEST_FOOD_OBSERVED|AT_CHEST,forbids:0,adds:FOOD,clears:CHEST_FOOD_OBSERVED,cost:4,risk:0},
    Skill{id:SkillId::Eat,requires:FOOD|SAFE|HUNGRY,forbids:0,adds:0,clears:HUNGRY|FOOD,cost:5,risk:0},
    Skill{id:SkillId::MoveCover,requires:COVER_OBSERVED,forbids:0,adds:SAFE|IN_COVER,clears:0,cost:7,risk:2},
    Skill{id:SkillId::MoveFurnace,requires:FURNACE_READY,forbids:0,adds:AT_FURNACE,clears:0,cost:8,risk:1},
    Skill{id:SkillId::Cook,requires:FURNACE_READY|AT_FURNACE|RAW_FOOD|FUEL,forbids:0,adds:FOOD,clears:RAW_FOOD|FUEL,cost:30,risk:0},
    Skill{id:SkillId::DrinkMedicine,requires:MEDICINE|SAFE|INJURED,forbids:0,adds:0,clears:MEDICINE|INJURED,cost:6,risk:0},
];
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PlanError { Unreachable, Budget }
#[derive(Debug, Clone, Copy)]
pub struct Goal { pub present:Facts, pub absent:Facts }
impl Goal { fn reached(self,f:Facts)->bool {f&self.present==self.present && f&self.absent==0} }
/// Dijkstra/GOAP: custo + risco. `enabled` vem da matriz do adaptador;
/// habilidades não integradas jamais entram em planos executáveis.
pub fn plan(initial:Facts,goal:Goal,skills:&[Skill],enabled:&[SkillId],budget:usize)
    -> Result<Vec<SkillId>,PlanError> {
    if goal.reached(initial) {return Ok(vec![]);}
    let mut frontier=BinaryHeap::new();
    let mut best=HashMap::<Facts,u32>::new();
    let mut previous=HashMap::<Facts,(Facts,SkillId)>::new();
    best.insert(initial,0);
    frontier.push(Reverse((0u32,initial)));
    let mut expanded=0;
    while let Some(Reverse((cost, state)))=frontier.pop() {
        if best.get(&state)!=Some(&cost) {continue;}
        if goal.reached(state) {
            let mut out=Vec::new(); let mut cursor=state;
            while let Some(&(parent,skill))=previous.get(&cursor) {out.push(skill);cursor=parent;}
            out.reverse();return Ok(out);
        }
        if expanded>=budget {return Err(PlanError::Budget);}
        expanded+=1;
        for s in skills.iter().filter(|s|enabled.contains(&s.id)) {
            if state&s.requires!=s.requires || state&s.forbids!=0 {continue;}
            let next=(state&!s.clears)|s.adds;
            if next==state {continue;}
            let c=cost.saturating_add(u32::from(s.cost)+4*u32::from(s.risk)+1);
            if best.get(&next).is_some_and(|old|*old<=c) {continue;}
            best.insert(next,c);previous.insert(next,(state,s.id));frontier.push(Reverse((c,next)));
        }
    }
    Err(PlanError::Unreachable)
}

/// Registro limitado de agressões. Memória de ameaça expira; texto isolado não
/// conta como dano. É um núcleo puro, não substitui o hook autoritativo.
#[derive(Debug,Default,Clone)]
pub struct SocialMemory { hits:HashMap<u128,std::collections::VecDeque<u64>> }
impl SocialMemory {
    pub fn record_hit(&mut self,id:u128,tick:u64) {
        self.prune(tick);
        if self.hits.len()>=64 && !self.hits.contains_key(&id) {
            if let Some(old)=self.hits.iter().min_by_key(|(k,v)|(v.back().copied().unwrap_or(0),**k)).map(|(k,_)|*k) {self.hits.remove(&old);}
        }
        let v=self.hits.entry(id).or_default();
        if v.len()==255{v.pop_front();}
        v.push_back(tick);
    }
    pub fn recent(&self,id:u128,tick:u64)->u8 {
        self.hits.get(&id).map_or(0,|v|v.iter().filter(|&&t|tick.checked_sub(t).is_some_and(|age|age<=200)).count() as u8)
    }
    pub fn forgive(&mut self,id:u128){self.hits.remove(&id);}
    pub fn prune(&mut self,tick:u64){
        self.hits.retain(|_,v|{v.retain(|&t|tick.checked_sub(t).is_some_and(|age|age<=200));!v.is_empty()});
    }
}

/// Pressure includes all confirmed damaging sources, even if the last
/// attacker changed. One bucket per game tick; no permanent hit accumulation.
#[derive(Debug,Default)]
pub struct Pressure { samples:std::collections::VecDeque<(u64,u8,f32)> }
impl Pressure {
    pub fn record(&mut self,tick:u64,count:u8,damage:f32){
        if count==0||!damage.is_finite()||damage<=0.{return;}
        self.prune(tick);
        if let Some((t,n,d))=self.samples.back_mut(){if *t==tick{
            *n=n.saturating_add(count);*d=(*d+damage).min(f32::MAX);return;
        }}
        self.samples.push_back((tick,count,damage));
    }
    pub fn prune(&mut self,tick:u64){
        self.samples.retain(|(t,_,_)|tick.checked_sub(*t).is_some_and(|age|age<=200));
    }
    pub fn assessment(&self,tick:u64,max_health:f32)->(u8,bool){
        let (mut hits,mut damage)=(0u8,0f32);
        for &(t,n,d) in &self.samples{
            if let Some(age)=tick.checked_sub(t).filter(|age|*age<=200){
                hits=hits.saturating_add(n);
                if age<=60{damage=(damage+d).min(f32::MAX);}
            }
        }
        (hits,max_health.is_finite()&&max_health>0.&&damage/max_health>=0.35)
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 const ALL:[SkillId;7]=[SkillId::MoveChest,SkillId::TakeFood,SkillId::Eat,SkillId::MoveCover,SkillId::MoveFurnace,SkillId::Cook,SkillId::DrinkMedicine];
 #[test]fn emergency_overrides_stay(){let o=Observation{in_lava:true,..Default::default()};assert_eq!(choose(Mode::Stay,&o),Intent::Retreat);}
 #[test]fn oxygen_priority(){let o=Observation{air:Some(10),burning:true,..Default::default()};assert_eq!(choose(Mode::Stay,&o),Intent::SeekAir);}
 #[test]fn no_unknown_health_assumption(){let o=Observation{health:f32::NAN,..Default::default()};assert_eq!(choose(Mode::Follow,&o),Intent::Retreat);}
 #[test]fn no_pvp_without_confirmation(){let o=Observation{threat:Threat{observed_attack:true,visible:true,player:true,..Default::default()},..Default::default()};assert_eq!(choose(Mode::Follow,&o),Intent::Retreat);}
 #[test]fn text_is_not_attack(){let o=Observation{threat:Threat{visible:true,player:true,pvp_confirmed:true,..Default::default()},..Default::default()};assert_eq!(choose(Mode::Stay,&o),Intent::Idle);}
 #[test]fn low_health_refuses_follow(){let o=Observation{health:3.,..Default::default()};assert_eq!(decide_request(Request::Follow,true,&o),Decision::Adapt(Intent::Retreat));}
 #[test]fn refuses_loot(){assert!(matches!(decide_request(Request::LootPrivate,true,&Observation::default()),Decision::Refuse(_)));}
 #[test]fn untrusted_cannot_order(){assert!(matches!(decide_request(Request::Stay,false,&Observation::default()),Decision::Refuse(_)));}
 #[test]fn aggression_preempts_request(){let o=Observation{threat:Threat{observed_attack:true,visible:true,player:true,..Default::default()},..Default::default()};assert_eq!(decide_request(Request::Stay,true,&o),Decision::Adapt(Intent::Retreat));}
 #[test]fn autonomous_does_not_follow_owner(){let o=Observation{owner_visible:true,distance_to_owner:8.,..Default::default()};assert_eq!(choose(Mode::Autonomous,&o),Intent::Idle);}
 #[test]fn follow_standoff(){let o=Observation{owner_visible:true,distance_to_owner:4.,..Default::default()};assert_eq!(choose(Mode::Follow,&o),Intent::Follow);assert_eq!(choose(Mode::Stay,&o),Intent::Idle);}
 #[test]fn no_chest_without_permission(){let goal=Goal{present:0,absent:HUNGRY};assert_eq!(plan(HUNGRY|SAFE|CHEST_FOOD_OBSERVED|CHEST_REACHABLE,goal,&SKILLS,&ALL,100),Err(PlanError::Unreachable));}
 #[test]fn goap_chest_chain(){let goal=Goal{present:0,absent:HUNGRY};assert_eq!(plan(HUNGRY|SAFE|CHEST_AUTH|CHEST_FOOD_OBSERVED|CHEST_REACHABLE,goal,&SKILLS,&ALL,100),Ok(vec![SkillId::MoveChest,SkillId::TakeFood,SkillId::Eat]));}
 #[test]fn goap_cook(){assert_eq!(plan(HUNGRY|SAFE|FURNACE_READY|RAW_FOOD|FUEL,Goal{present:0,absent:HUNGRY},&SKILLS,&ALL,100),Ok(vec![SkillId::MoveFurnace,SkillId::Cook,SkillId::Eat]));}
 #[test]fn requires_cover_before_eating(){assert_eq!(plan(HUNGRY|FOOD|COVER_OBSERVED,Goal{present:0,absent:HUNGRY},&SKILLS,&ALL,100),Ok(vec![SkillId::MoveCover,SkillId::Eat]));}
 #[test]fn no_unimplemented_actions(){assert_eq!(plan(HUNGRY|SAFE|FOOD,Goal{present:0,absent:HUNGRY},&SKILLS,&[],100),Err(PlanError::Unreachable));}
 #[test]fn planner_budget(){assert_eq!(plan(HUNGRY|SAFE|FOOD,Goal{present:0,absent:HUNGRY},&SKILLS,&ALL,0),Err(PlanError::Budget));}
 #[test]fn goal_already_met(){assert_eq!(plan(0,Goal{present:0,absent:HUNGRY},&SKILLS,&[],0),Ok(vec![]));}
 #[test]fn memory_expires(){let mut s=SocialMemory::default();s.record_hit(1,10);s.record_hit(1,20);assert_eq!(s.recent(1,21),2);assert_eq!(s.recent(1,221),0);}
 #[test]fn bounded_memory(){let mut s=SocialMemory::default();for i in 0..1000{s.record_hit(i,1);}assert_eq!(s.hits.len(),64);}
 #[test]fn forgiveness(){let mut s=SocialMemory::default();s.record_hit(1,10);s.forgive(1);assert_eq!(s.recent(1,10),0);}
}

#[cfg(test)]mod stability_tests{
 use super::*;
 fn threat()->Observation{Observation{threat:Threat{observed_attack:true,visible:true,..Default::default()},..Default::default()}}
 #[test]fn hysteresis_holds_defend_through_brief_flicker(){let c=choose_stable(Mode::Autonomous,&threat(),None,0,20);assert_eq!(c.intent,Intent::Defend);assert_eq!(choose_stable(Mode::Autonomous,&Observation::default(),Some(c),5,20),c);}
 #[test]fn hysteresis_releases_after_budget(){let c=choose_stable(Mode::Autonomous,&threat(),None,0,20);let n=choose_stable(Mode::Autonomous,&Observation::default(),Some(c),21,20);assert_eq!((n.intent,n.since),(Intent::Idle,21));}
 #[test]fn hysteresis_never_delays_escalation(){let c=choose_stable(Mode::Stay,&Observation::default(),None,0,20);assert_eq!(choose_stable(Mode::Stay,&Observation{in_lava:true,..Default::default()},Some(c),1,20).intent,Intent::Retreat);}
 #[test]fn hysteresis_fresh_commitment_adopts_immediately(){assert_eq!(choose_stable(Mode::Stay,&Observation::default(),None,42,20),Commitment{intent:Intent::Idle,since:42,mode:Mode::Stay});}
 #[test]fn lost_threat_cannot_attack(){let c=choose_stable(Mode::Autonomous,&threat(),None,0,20);assert_eq!(executable(Mode::Autonomous,&Observation::default(),c),Intent::Idle);assert!(!permits_work(c));}
 #[test]fn emergency_substitution(){let c=choose_stable(Mode::Stay,&Observation{air:Some(1),..Default::default()},None,0,20);assert_eq!(choose_stable(Mode::Stay,&Observation{in_lava:true,..Default::default()},Some(c),1,20).intent,Intent::Retreat);}
 #[test]fn explicit_stay_overrides_follow(){let o=Observation{owner_visible:true,distance_to_owner:6.,..Default::default()};let c=choose_stable(Mode::Follow,&o,None,0,20);assert_eq!(choose_stable(Mode::Stay,&o,Some(c),1,20).intent,Intent::Idle);}
 #[test]fn clock_rewind_resets(){let c=choose_stable(Mode::Stay,&threat(),None,100,20);assert_eq!(choose_stable(Mode::Stay,&Observation::default(),Some(c),99,20).intent,Intent::Idle);}
 #[test]fn hidden_owner_no_motion(){let c=choose_stable(Mode::Follow,&Observation{owner_visible:true,distance_to_owner:6.,..Default::default()},None,0,20);assert_eq!(executable(Mode::Follow,&Observation::default(),c),Intent::Idle);}
 #[test]fn oscillation_escalates_but_does_not_chase(){let o=threat();let c=choose_stable(Mode::Autonomous,&o,None,0,20);let severe=Observation{threat:Threat{recent_hits:3,..o.threat},..o};let n=choose_stable(Mode::Autonomous,&severe,Some(c),1,20);assert_eq!(n.intent,Intent::Retreat);let n=choose_stable(Mode::Autonomous,&o,Some(n),2,20);assert_eq!(n.intent,Intent::Retreat);assert_eq!(executable(Mode::Autonomous,&o,n),Intent::Retreat);}
}

#[cfg(test)]mod pressure_tests{
 use super::*;
 #[test]fn sliding_window_not_last_hit(){let mut m=SocialMemory::default();m.record_hit(5,0);m.record_hit(5,150);m.record_hit(5,220);assert_eq!(m.recent(5,220),2);}
 #[test]fn future_hits_are_not_evidence(){let mut m=SocialMemory::default();m.record_hit(5,100);assert_eq!(m.recent(5,99),0);m.prune(99);assert_eq!(m.recent(5,101),0);}
 #[test]fn recent_damage_overrides_high_hp(){let o=Observation{threat:Threat{observed_attack:true,visible:true,severe_pressure:true,..Default::default()},..Default::default()};assert_eq!(choose(Mode::Autonomous,&o),Intent::Retreat);}
 #[test]fn hidden_attacker_does_not_resume_follow(){let o=Observation{owner_visible:true,distance_to_owner:8.,threat:Threat{observed_attack:true,..Default::default()},..Default::default()};assert_eq!(choose(Mode::Follow,&o),Intent::Retreat);}
 #[test]fn pressure_is_bounded_and_ages_independently(){let mut p=Pressure::default();for tick in 0..1000{p.record(tick,1,0.1);}assert!(p.samples.len()<=201);assert_eq!(p.assessment(1000,20.).0,200);assert!(!p.assessment(1000,20.).1);p.record(1000,1,8.);assert!(p.assessment(1000,20.).1);assert!(!p.assessment(1061,20.).1);assert_eq!(p.assessment(1201,20.),(0,false));}
 #[test]fn simultaneous_damage_and_rewind(){let mut p=Pressure::default();p.record(20,1,4.);p.record(20,2,4.);assert_eq!(p.assessment(20,20.),(3,true));p.prune(19);assert_eq!(p.assessment(21,20.),(0,false));}
}

#[cfg(test)]mod proactive_tests{use super::*;#[test]fn observed_intent_not_attack_permission(){let o=Observation{threat:Threat{anticipated:true,visible:true,..Default::default()},..Default::default()};assert_eq!(choose(Mode::Autonomous,&o),Intent::Retreat);assert_eq!(decide_request(Request::Stay,true,&o),Decision::Adapt(Intent::Retreat));}}
