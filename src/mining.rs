//! Candidate native mob mining, never a fake player or an owner-attributed action.
//! Explicit local-world requests only; no ores, containers, unknown cells or raw block writes.
use mod_api::*;
use crate::work::MineKind;

mod native{
    use super::*;
    use crate::{work::{self,Dig,Alternatives},navigation,handover,pack::{Inventory,MineReceipt,PreparationReceipt},survival::Danger};
    use std::collections::BTreeSet;
    #[derive(Clone,Copy,Debug)]
    pub struct Target{pub at:[i32;3],pub state:BlockState,pub kind:MineKind}
    pub struct Job{
        pub body:EntityRef,pub player:PlayerRef,pub level:LevelRef,
        uuid:u128,kind:MineKind,goal:u32,done:u32,loot:u32,deadline:u64,
        target:Option<Target>,dig:Dig,tool:Option<ItemStack>,receipt:Option<MineReceipt>,
        nav:navigation::Navigator,crack:Option<[i32;3]>,last_stage:i32,
        alternatives:Alternatives,preparation:Option<PreparationReceipt>,tool_bound:bool,paused:bool,
        protected:BTreeSet<work::Cell>,supply:bool,usable:u32,
        scan_base:Option<f64>,scan_turns:u8,scan_after:u64,exact_target:bool,
        experience:Option<crate::knowledge::Experience>,target_started:u64,
    }
    pub fn authorized(host:&dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef)->bool{
        if host.player(p.uuid())!=Some(p)||!crate::body::integrated_owner(host,p)
            ||p.is_creative(host)!=Some(false)||p.is_spectator(host)!=Some(false)
            ||p.has_infinite_materials(host)!=Some(false)||p.entity().level(host)!=Some(level)
            ||e.level(host)!=Some(level)||!level.in_place(host)||super::super::owner(host,e)!=Some(p.uuid())
            ||!super::super::is_mira(host,e){return false;}
        let (Some(a),Some(b))=(e.position(host),p.entity().position(host))else{return false;};
        let Some(l)=host.living(e)else{return false;};
        super::super::dist(a,b)<=8.&&l.alive(host)==Some(true)&&l.item_use_remaining(host)==Some(0)
            &&host.living(p.entity()).and_then(|l|l.alive(host))==Some(true)
            &&crate::perception::observe(host,e,l).is_some_and(|(o,s)|s.danger(o.health_fraction(),false)==Danger::None)
    }
    // The server-only gates are repeated immediately before the journal write.
    pub fn local_rules(host:&mut dyn ServerHost,level:LevelRef)->bool{
        host.server_max_players().is_none()
            &&matches!(level.game_rule(host,"minecraft:mob_griefing"),Ok(Some(GameRuleValue::Bool(true))))
    }
    fn center(at:[i32;3])->[f64;3]{at.map(|v|f64::from(v)+0.5)}
    fn finite(p:[f64;3])->bool{p.iter().all(|x|x.is_finite())}
    fn foot(p:[f64;3])->Option<[i32;3]>{
        let p=p.map(f64::floor);p.iter().all(|v|v.is_finite()&&*v>=f64::from(i32::MIN)&&*v<=f64::from(i32::MAX)).then(||p.map(|v|v as i32))
    }
    fn ray(host:&dyn Host,e:EntityRef,level:LevelRef,from:[f64;3],at:[i32;3])->Option<f64>{
        if !finite(from){return None;}
        let Ok(ClipOutcome::Hit(hit))=level.clip(host,from,center(at),ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e))else{return None;};
        if hit.miss||hit.inside||hit.world_border||hit.block!=at{return None;}
        let d=super::super::dist(from,hit.location);d.is_finite().then_some(d)
    }
    fn supports(at:[i32;3],pos:[f64;3])->bool{
        foot(pos).is_none_or(|p|p[1].checked_sub(1)==Some(at[1])
            &&pos[0]+0.32>f64::from(at[0])&&pos[0]-0.32<f64::from(at[0])+1.
            &&pos[2]+0.32>f64::from(at[2])&&pos[2]-0.32<f64::from(at[2])+1.)
    }
    fn gravity(id:&str)->bool{
        matches!(id,"minecraft:sand"|"minecraft:red_sand"|"minecraft:gravel"|"minecraft:anvil"|"minecraft:chipped_anvil"|"minecraft:damaged_anvil"|"minecraft:dragon_egg"|"minecraft:suspicious_sand"|"minecraft:suspicious_gravel")||id.ends_with("_concrete_powder")
    }
    pub fn valid(host:&dyn Host,p:PlayerRef,e:EntityRef,level:LevelRef,t:Target)->bool{
        let Some(pos)=e.position(host)else{return false;};let Some(player)=p.entity().position(host)else{return false;};
        let Some(feet)=foot(pos)else{return false;};
        if t.at[1]<t.kind.minimum_y(feet[1])||supports(t.at,pos)||supports(t.at,player)||level.entity_ticking(host,t.at)!=Some(true)
            ||level.block_state(host,t.at)!=Some(t.state)||!t.state.block().id(host).is_some_and(|id|t.kind.matches(id))
            ||host.block_states().has_block_entity(t.state)!=Some(false){return false;}
        let Some([min_x,min_z,max_x,max_z])=level.world_border(host)else{return false;};
        let x=f64::from(t.at[0]);let z=f64::from(t.at[2]);
        if !(x>=min_x&&z>=min_z&&x+1.<=max_x&&z+1.<=max_z){return false;}
        let Some(y)=t.at[1].checked_add(1)else{return false;};
        let above=[t.at[0],y,t.at[2]];
        level.entity_ticking(host,above)==Some(true)
            &&level.block(host,above).and_then(|b|b.id(host)).is_some_and(|id|!gravity(id)&&(!t.kind.surface()||matches!(id,"minecraft:air"|"minecraft:cave_air"|"minecraft:void_air")))
    }
    pub fn tool_and_speed(host:&mut dyn ServerHost,e:EntityRef,level:LevelRef,t:Target)->Option<(Option<ItemStack>,f32)>{
        let place=ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::MainHand};
        let tool=handover::read_place(host,&place)?;
        let id=match &tool{Some(s) if s.count()==1=>Some(s.item().id(host)?),Some(_)=>return None,None=>None};
        if !t.kind.tool(id){return None;}
        let states=host.block_states();
        if states.requires_correct_tool(t.state)?&& !tool.as_ref().is_some_and(|s|states.is_correct_tool_for_drops(s,t.state)==Some(true)){return None;}
        let hardness=states.destroy_speed(t.state)?;
        let speed=level.block_break_speed(host,t.at,tool.as_ref())?;
        Some((tool,work::mob_dig_fraction(hardness,speed)?))
    }
    pub fn reachable(host:&dyn Host,e:EntityRef,level:LevelRef,t:Target)->bool{
        e.eye_position(host).and_then(|eye|ray(host,e,level,eye,t.at)).is_some_and(|d|d<=3.)
            &&e.on_ground(host)==Some(true)&&e.is_in_water(host)==Some(false)
    }
    fn select(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,kind:MineKind,alternatives:&Alternatives,protected:&BTreeSet<work::Cell>,supply:bool,experience:Option<&crate::knowledge::Experience>)->Option<Target>{
        let eye=e.eye_position(host)?;let [_,pitch]=e.rotation(host)?;let yaw=e.head_yaw(host)?;
        let mut candidates=Vec::new();
        let mut rays=crate::materials::rays(eye,f64::from(yaw),f64::from(pitch))?;
        if kind.surface(){
            // Explicit ground survey: ordinary forward rays miss flat terrain.
            rays.extend(crate::materials::rays(eye,f64::from(yaw),55.)?);
        }
        for end in rays{
            let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e))else{continue;};
            if hit.miss||hit.inside||hit.world_border||alternatives.contains(hit.block)||protected.contains(&hit.block)||candidates.iter().any(|(_,t):&(f64,Target)|t.at==hit.block){continue;}
            let Some(state)=level.block_state(host,hit.block)else{continue;};
            let t=Target{at:hit.block,state,kind};
            if !valid(host,p,e,level,t)||(supply&&!protected.is_empty()&&!state.block().id(host).is_some_and(|id|kind.supply_source(id))){continue;}
            let Some(d)=ray(host,e,level,eye,t.at).filter(|d|*d<=8.)else{continue;};
            if host.block_states().destroy_speed(t.state).is_some_and(|h|h.is_finite()&&h>0.){
                let cost=state.block().id(host).and_then(|id|experience.map(|m|m.penalty(kind,id))).unwrap_or(2.);
                candidates.push((d+cost*0.5,t));
            }
        }
        candidates.sort_by(|a,b|a.0.total_cmp(&b.0));candidates.first().map(|(_,t)|*t)
    }
    fn approaches(host:&dyn Host,e:EntityRef,level:LevelRef,t:Target)->Option<Vec<[i32;3]>>{
        let pos=e.position(host)?;let eye=e.eye_position(host)?;let feet=foot(pos)?;
        let height=eye[1]-pos[1];if !(0.5..=2.5).contains(&height){return None;}
        let mut choices=Vec::new();
        for dy in [0,1,-1]{for dx in -2..=2{for dz in -2..=2{
            let (Some(x),Some(y),Some(z))=(t.at[0].checked_add(dx),feet[1].checked_add(dy),t.at[2].checked_add(dz))else{continue;};
            let at=[x,y,z];
            if at==feet||t.kind.minimum_y(at[1])>t.at[1]||!crate::perception::walk_cell(host,level,eye,at,Some(t.at)){continue;}
            let [x,_,z]=center(at);let from=[x,f64::from(at[1])+height,z];
            if ray(host,e,level,from,t.at).is_some_and(|d|d<=2.9){choices.push((super::super::dist(pos,from),at));}
        }}}
        choices.sort_by(|a,b|a.0.total_cmp(&b.0));Some(choices.into_iter().take(24).map(|(_,at)|at).collect())
    }
    impl Job{
        pub fn start(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:MineKind,goal:u32,now:u64)->Option<Self>{
            Self::start_inner(host,p,e,kind,goal,now,BTreeSet::new(),false)
        }
        /// An inventory goal authorizes exactly the requested useful quantity,
        /// with at most 16 physical breaks per batch and normal safety gates.
        pub fn start_at(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,at:[i32;3],now:u64)->Option<Self>{
            let level=e.level(host)?;
            let state=level.block_state(host,at)?;
            let id=state.block().id(host)?;
            let kind=crate::knowledge::rules().iter().find(|r|r.item.matches(id)).map(|r|r.item)?;
            let t=Target{at,state,kind};
            if !authorized(host,p,e,level)||!local_rules(host,level)||!valid(host,p,e,level,t)
                ||!ray(host,e,level,e.eye_position(host)?,at).is_some_and(|d|d<=8.0){return None;}
            let mut job=Self::start_inner(host,p,e,kind,1,now,BTreeSet::new(),false)?;
            job.target=Some(t);job.exact_target=true;Some(job)
        }
        pub fn start_goal(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:MineKind,goal:u32,now:u64)->Option<Self>{
            Self::start_inner(host,p,e,kind,goal,now,BTreeSet::new(),true)
        }
        pub fn start_supply(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:MineKind,goal:u32,now:u64,
            protected:BTreeSet<work::Cell>)->Option<Self>{
            if protected.is_empty()||protected.len()>1400{return None;}
            Self::start_inner(host,p,e,kind,goal,now,protected,true)
        }
        fn start_inner(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:MineKind,goal:u32,now:u64,
            protected:BTreeSet<work::Cell>,supply:bool)->Option<Self>{
            let level=e.level(host)?;
            if !(1..=16).contains(&goal)||!authorized(host,p,e,level)||!local_rules(host,level)||!crate::body::registered(host,e){return None;}
            let alternatives=Alternatives::default();
            let experience=host.world_dir().and_then(|world|level.dimension().id(host).map(|dim|(world,dim.to_owned())))
                .and_then(|(world,dim)|crate::knowledge::Experience::open(&world,p.uuid(),dim).ok());
            let target=select(host,p,e,level,kind,&alternatives,&protected,supply,experience.as_ref());
            Some(Self{body:e,player:p,level,uuid:e.uuid(host)?,kind,goal,done:0,loot:0,deadline:now.saturating_add(90_000),
                target,dig:Dig::default(),tool:None,receipt:None,nav:navigation::Navigator::default(),crack:None,last_stage:-1,
                alternatives,preparation:None,tool_bound:false,paused:false,protected,supply,usable:0,scan_base:None,scan_turns:0,scan_after:now,exact_target:false,experience,target_started:now})
        }
        pub fn completed(&self)->bool{!self.issued()&&if self.supply{self.usable>=self.goal}else{self.done>=self.goal}}
        pub fn confirmed_blocks(&self)->u32{self.done}
        pub fn status(&self)->String{format!("Mineração: {}/{} {} confirmadas; {} blocos quebrados, {} unidades recolhidas. {}",if self.supply{self.usable}else{self.done},self.goal,if self.supply{"unidades úteis"}else{"operações"},self.done,self.loot,if self.receipt.is_some(){"Verificando a última quebra."}else if self.preparation.is_some(){"Verificando a ferramenta preparada."}else if self.paused{"Pausada por segurança."}else if self.target.is_none(){"Examinando os arredores visíveis."}else{"Aproximando ou minerando um alvo observado."})}
        pub fn issued(&self)->bool{self.receipt.is_some()||self.preparation.is_some()}
        pub fn expired(&self,now:u64)->bool{now>=self.deadline}
        fn breaker(&self)->Option<i32>{i32::try_from(self.body.id()).ok().filter(|id|*id>0).map(|id|-id)}
        pub fn clear(&mut self,host:&mut dyn ServerHost){
            if let (Some(at),Some(id))=(self.crack.take(),self.breaker()){
                if self.level.in_place(host){let _=self.level.set_break_progress(host,id,at,-1);}
            }
            self.last_stage=-1;
        }
        fn finish(&mut self,host:&mut dyn ServerHost,why:&str)->Option<String>{
            self.clear(host);
            if let Some(memory)=self.experience.as_mut(){if memory.save().is_err(){eprintln!("[mira cognition] experience save refused");}}
            Some(if self.supply{format!("Mira: {why} Obtive {}/{} unidades úteis, de {} blocos confirmados.",self.usable,self.goal,self.done)}
            else{format!("Mira: {why} Minerei {}/{} blocos confirmados e recolhi {} unidades.",self.done,self.goal,self.loot)})
        }
        fn replace_target(&mut self,host:&mut dyn ServerHost,mob:MobRef,t:Target,reason:&str)->Option<String>{
            self.clear(host);let _=mob.stop(host);
            if self.exact_target||!self.alternatives.reject(t.at){return self.finish(host,reason);}
            self.target=None;self.tool=None;self.tool_bound=false;self.dig=Dig::default();self.nav=navigation::Navigator::default();
            None
        }
        pub fn tick(&mut self,host:&mut dyn ServerHost,pack:&Inventory,mob:MobRef,now:u64,safe:bool)->Option<String>{
            if let Some(receipt)=&self.preparation{
                match pack.verify_preparation(host,receipt,now){
                    None if !self.expired(now)=>return None,
                    Some(true)=>{self.preparation=None;self.tool_bound=false;self.tool=None;self.dig=Dig::default();}
                    _=>return self.finish(host,"Não consegui confirmar a preparação da ferramenta. Confira a mochila; não repetirei a operação."),
                }
            }
            if let Some(receipt)=&self.receipt{
                match pack.verify_mine(host,receipt){
                    None if !self.expired(now)=>return None,
                    Some(true)=>{
                        let usable=receipt.usable();
                        if let (Some(memory),Some(target))=(self.experience.as_mut(),self.target){
                            if let Some(source)=target.state.block().id(host){memory.observe(self.kind,source,usable,now.saturating_sub(self.target_started));}
                        }
                        self.done+=1;self.loot=self.loot.saturating_add(receipt.count());self.usable=self.usable.saturating_add(usable);
                        self.receipt=None;self.target=None;self.tool=None;self.tool_bound=false;self.dig=Dig::default();self.nav=navigation::Navigator::default();
                        if self.supply&&usable==0{return self.finish(host,"O bloco não produziu o material comum necessário; parei a aquisição.");}
                    }
                    _=>return self.finish(host,"Não consegui confirmar a última quebra. Confira o mundo e a mochila; não vou repetir a operação."),
                }
            }
            if self.completed(){return self.finish(host,"Terminei a tarefa.");}
            if self.done>=self.goal{return self.finish(host,"A quantidade de blocos autorizada não forneceu material útil suficiente.");}
            if self.expired(now)||self.body.uuid(host)!=Some(self.uuid)||self.body.level(host)!=Some(self.level)
                ||host.player(self.player.uuid())!=Some(self.player)||self.player.entity().level(host)!=Some(self.level)
                ||!local_rules(host,self.level){
                return self.finish(host,"Interrompi a mineração por prazo, identidade ou autorização.");
            }
            if !safe{
                self.paused=true;self.dig=Dig::default();self.clear(host);self.nav=navigation::Navigator::default();
                return None; // survival controller owns movement during danger
            }
            self.paused=false;
            if !authorized(host,self.player,self.body,self.level){return self.finish(host,"As condições de trabalho ou a autorização mudaram.");}
            if self.target.is_none(){
                if self.exact_target{return self.finish(host,"O alvo exato deixou de estar disponível; não escolherei outro.");}
                if now<self.scan_after{return None;}
                let _=mob.stop(host);
                self.target=select(host,self.player,self.body,self.level,self.kind,&self.alternatives,&self.protected,self.supply,self.experience.as_ref());
                if self.target.is_none(){
                    if self.scan_turns>=4{return self.finish(host,"Não encontrei outro bloco adequado nas direções examinadas.");}
                    let Some(yaw)=self.body.head_yaw(host).map(f64::from).filter(|v|v.is_finite())else{return self.finish(host,"Não consegui confirmar a direção do olhar.");};
                    let Some(eye)=self.body.eye_position(host).filter(|p|finite(*p))else{return self.finish(host,"Não consegui confirmar a visão.");};
                    let base=*self.scan_base.get_or_insert(yaw);
                    self.scan_turns+=1;
                    let a=(base+72.*f64::from(self.scan_turns)).to_radians();
                    let _=mob.look_at(host,[eye[0]-6.*a.sin(),eye[1],eye[2]+6.*a.cos()]);
                    // Only the actual head direction read in a later tick may discover a block.
                    self.scan_after=now.saturating_add(500);
                    return None;
                }
                self.scan_base=None;self.scan_turns=0;self.scan_after=now;self.target_started=now;
            }
            let Some(t)=self.target else{return self.finish(host,"Alvo indisponível.");};
            let Some(eye)=self.body.eye_position(host)else{return self.finish(host,"Não consigo confirmar minha visão.");};
            if self.protected.contains(&t.at)||!valid(host,self.player,self.body,self.level,t)
                ||(self.supply&&!self.protected.is_empty()&&!t.state.block().id(host).is_some_and(|id|self.kind.supply_source(id)))
                ||ray(host,self.body,self.level,eye,t.at).is_none_or(|d|d>8.){
                return self.replace_target(host,mob,t,"Esgotei as alternativas de alvos visíveis.");
            }
            let Some((tool,fraction))=tool_and_speed(host,self.body,self.level,t)else{
                if self.tool_bound{return self.finish(host,"Minha ferramenta mudou durante a mineração.");}
                let _=mob.stop(host);
                match pack.prepare_mining(host,self.player,self.body,self.level,self.kind,now){
                    Ok(receipt)=>{self.preparation=Some(receipt);return None;}
                    Err(line)=>return self.finish(host,&line),
                }
            };
            if !self.tool_bound{self.tool=tool.clone();self.tool_bound=true;}
            if !handover::same(&self.tool,&tool){return self.finish(host,"Minha ferramenta mudou durante a mineração.");}
            let Some(tick)=self.level.game_time(host).and_then(|t|u64::try_from(t).ok())else{return self.finish(host,"O tempo do mundo não pôde ser confirmado.");};
            if !reachable(host,self.body,self.level,t){
                self.dig=Dig::default();self.clear(host);
                if tick%5!=0{return None;}
                let Some(pos)=self.body.position(host)else{return self.finish(host,"Minha posição não pôde ser confirmada.");};
                let Some(goals)=approaches(host,self.body,self.level,t)else{return self.replace_target(host,mob,t,"Esgotei as alternativas de aproximação segura.");};
                let level=self.level;
                self.nav.visit(pos);
                let Some(step)=self.nav.plan_to_any(pos,&goals,now,true,|a,b|t.kind.minimum_y(b[1])<=t.at[1]&&crate::perception::walk_edge(host,level,eye,a,b,Some(t.at)))else{return self.replace_target(host,mob,t,"Esgotei os caminhos seguros para os alvos observados.");};
                if step.issue{
                    let [x,y,z]=step.cell;let at=[f64::from(x)+0.5,f64::from(y),f64::from(z)+0.5];
                    if mob.move_to_path(host,vec![PathNode::new(at)],0.9).is_ok(){self.nav.accepted(step.cell);}
                    else{self.nav.rejected(step.cell,now);if !self.nav.can_retry(){return self.replace_target(host,mob,t,"Esgotei as tentativas de navegação.");}}
                }
                return None;
            }
            let _=mob.stop(host);let _=mob.look_at(host,center(t.at));
            let ready=self.dig.tick(1,tick,fraction,true);
            crate::visual::cue(host,self.body,crate::animation::Gesture::Mine);
            let stage=((self.dig.progress()*10.).floor() as i32).min(9);
            if self.last_stage!=stage{
                if let Some(id)=self.breaker(){if self.level.set_break_progress(host,id,t.at,stage){self.crack=Some(t.at);self.last_stage=stage;}}
            }
            if ready{
                self.clear(host);
                match pack.mine(host,self.player,self.body,self.level,t,&tool){
                    Ok(receipt)=>self.receipt=Some(receipt),
                    Err(line)=>return self.finish(host,&line),
                }
            }
            None
        }
    }
}
pub use native::{Job,Target,authorized,local_rules,valid,tool_and_speed,reachable};

