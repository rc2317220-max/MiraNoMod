//! Candidate native collection of an explicitly offered dropped stack.
//! No block destruction, fake actor, invented inventory, or automatic looting.
use mod_api::*;
use crate::{construction::Material,handover,materials,work,navigation};
use std::ops::ControlFlow;

pub struct Pickup {
    pub body:EntityRef, pub player:PlayerRef, pub level:LevelRef,
    target:EntityRef, target_uuid:u128, body_uuid:u128, stack:ItemStack,
    destination:Option<ItemStack>, take:u32, left:u32, total:u32,
    pub job:work::Job, issued_tick:Option<i64>,nav:navigation::Navigator,
}
fn available(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef)->bool{
    if !level.in_place(host)||host.player(p.uuid())!=Some(p)||!crate::body::private_world_owner(host,p)
        ||p.is_spectator(host)!=Some(false)||p.entity().level(host)!=Some(level)
        ||e.level(host)!=Some(level)||super::owner(host,e)!=Some(p.uuid())||!super::body::registered(host,e){return false;}
    let (Some(a),Some(b))=(e.position(host),p.entity().position(host))else{return false;};
    let Some(l)=host.living(e)else{return false;};
    super::dist(a,b)<=64.&&l.alive(host)==Some(true)&&l.item_use_remaining(host)==Some(0)
        &&host.living(p.entity()).and_then(|l|l.alive(host))==Some(true)
        &&crate::perception::observe(host,e,l).is_some_and(|(o,s)|s.danger(o.health_fraction(),false)==crate::survival::Danger::None)
}
fn offered(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,target:EntityRef,level:LevelRef)->Option<ItemStack>{
    if target.level(host)!=Some(level){return None;}
    let item=host.item_entity(target)?;
    let owner=item.owner(host);
    // Unowned public drops can be collected in an isolated world; never take
    // another player's attributed or reserved item.
    if owner.is_some_and(|o|o!=p.entity())||(owner.is_none()&&host.server_max_players().is_some())||item.target(host).is_some()||item.pickup_delay(host)!=Some(0)||item.age(host)?<0{return None;}
    let a=e.position(host)?;let b=target.position(host)?;
    if !(super::dist(a,b)<=12.)||host.living(e)?.has_line_of_sight(host,target)!=Some(true){return None;}
    let s=handover::project(host,&ItemPlace::ItemEntity{id:target.id()})?;
    (s.count()>0&&s.count()<=64).then_some(s)
}
fn slot(e:EntityRef)->ItemPlace{ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand}}
impl Pickup{
    pub fn start(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:Material,now:u64)->Option<Self>{
        Self::start_id(host,p,e,materials::kind_id(kind),now)
    }
    pub fn start_id(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,item_id:&str,now:u64)->Option<Self>{
        if !crate::slot_knowledge::valid(item_id)||item_id=="minecraft:air"{return None;}
        let level=e.level(host)?;
        if !available(host,p,e,level){return None;}
        let destination=handover::read_place(host,&slot(e))?;
        let pos=e.position(host)?;
        // Collect handles only inside the visitor; do not mutate or project stacks in a live walk.
        let mut candidates=Vec::new();
        let r=level.visit_entities_in(host,pos.map(|x|x-12.),pos.map(|x|x+12.),&mut |a|{
            if candidates.len()>=64{return ControlFlow::Break(());}
            candidates.push(a);ControlFlow::Continue(())
        });
        if r.is_err(){return None;}
        let mut best=None;
        for target in candidates{
            let Some(stack)=offered(host,p,e,target,level)else{continue;};
            if stack.item().id(host)!=Some(item_id){continue;}
            let Some((take,left,total))=materials::pickup_counts(stack.count(),destination.as_ref().map_or(0,|s|s.count()),destination.as_ref().is_none_or(|s|handover::compatible(&stack,s)))else{continue;};
            let Some(uuid)=target.uuid(host).filter(|n|*n!=0)else{continue;};
            let Some(at)=target.position(host)else{continue;};
            let d=super::dist(pos,at);
            if best.as_ref().is_none_or(|(old,_,_,_,_,_,_)|d<*old){best=Some((d,target,uuid,stack,take,left,total));}
        }
        let (_,target,target_uuid,stack,take,left,total)=best?;
        Some(Self{body:e,player:p,level,target,target_uuid,body_uuid:e.uuid(host)?,stack,destination,take,left,total,job:work::Job::new(now),issued_tick:None,nav:navigation::Navigator::default()})
    }
    pub fn status(&self)->&'static str{match self.job.state{work::State::Approach=>"Estou me aproximando dos materiais.",work::State::Issued=>"Estou verificando a transferência.",work::State::Complete=>"A coleta foi confirmada.",work::State::Stopped=>"Interrompi a tarefa.",work::State::Uncertain=>"Não consegui confirmar a coleta."}}
    fn unchanged(&self,host:&mut dyn ServerHost)->bool{
        self.body.uuid(host)==Some(self.body_uuid)&&self.target.uuid(host)==Some(self.target_uuid)
            &&offered(host,self.player,self.body,self.target,self.level).is_some_and(|s|handover::same(&Some(self.stack.clone()),&Some(s)))
            &&handover::read_place(host,&slot(self.body)).is_some_and(|s|handover::same(&self.destination,&s))
    }
    fn at_item(&self,host:&dyn Host)->bool{
        self.body.position(host).zip(self.target.position(host)).is_some_and(|(a,b)|super::dist(a,b)<=1.0)
    }
    fn waypoint(&mut self,host:&dyn Host,now:u64)->Option<navigation::Step>{
        let pos=self.body.position(host)?;let at=self.target.position(host)?;let eye=self.body.eye_position(host)?;
        if !pos.iter().chain(at.iter()).chain(eye.iter()).all(|x|x.is_finite()){return None;}
        let end=at.map(|x|x.floor() as i32);
        let level=self.level;
        let mut goals=Vec::new();
        for dy in [0,1,-1]{for dx in -1..=1{for dz in -1..=1{
            let (Some(x),Some(y),Some(z))=(end[0].checked_add(dx),end[1].checked_add(dy),end[2].checked_add(dz))else{continue;};
            let c=[x,y,z];let center=[f64::from(x)+0.5,f64::from(y),f64::from(z)+0.5];
            if super::dist(center,at)<=0.95&&crate::perception::walk_cell(host,level,eye,c,None){goals.push(c);}
        }}}
        self.nav.plan_to_any(pos,&goals,now,true,|a,b|crate::perception::walk_edge(host,level,eye,a,b,None))
    }
    /// Return None while navigating, or a terminal message. Never retry an ambiguous write.
    pub fn tick(&mut self,host:&mut dyn ServerHost,mob:MobRef,now:u64,safe:bool)->Option<String>{
        // Level-tick listeners may own an outer journal. Do not call a nested
        // transaction's return a durable receipt; verify on a later game tick.
        if let Some(issued)=self.issued_tick{
            if safe{let _=mob.stop(host);}
            let Some(tick)=self.level.game_time(host)else{return Some("Mira: A confirmação da coleta foi interrompida; não repetirei a operação.".into());};
            if tick<=issued{return None;}
            let src=ItemPlace::ItemEntity{id:self.target.id()};let dst=slot(self.body);let n=self.take;
            let same_body=self.body.uuid(host)==Some(self.body_uuid)&&super::body::registered(host,self.body);
            let source_exact=if self.target.uuid(host)==Some(self.target_uuid){
                self.target.level(host)==Some(self.level)&&handover::matches_count(host,&src,&self.stack,self.left)
            }else{self.left==0&&self.target.residency(&*host)==EntityResidency::Gone};
            let exact=same_body&&self.body.level(host)==Some(self.level)&&handover::matches_count(host,&dst,&self.stack,self.total);
            self.job.receipt(true,source_exact,exact);
            return Some(if self.job.state==work::State::Complete{format!("Mira: Recolhi {n} blocos; agora tenho {} na mão secundária. Deixei {} da pilha original no chão.",self.total,self.left)}else{"Mira: A coleta não foi confirmada no tick seguinte. Confira os materiais; não repetirei automaticamente.".into()});
        }
        let authorized=available(host,self.player,self.body,self.level);
        let target_same=authorized&&self.unchanged(host);
        let in_reach=target_same&&self.at_item(host);
        if safe&&target_same&&self.body.position(host).is_some_and(|p|self.nav.visit(p)){self.job.note_progress(now);}
        let waypoint=if safe&&target_same&&!in_reach{self.waypoint(host,now)}else{None};
        let distance=self.body.position(host).zip(self.target.position(host)).map_or(f64::INFINITY,|(a,b)|super::dist(a,b));
        match self.job.step(work::Facts{now,authorized,safe,target_same,in_reach,route:waypoint.is_some(),distance}){
            work::Decision::Navigate=>{
                let Some(step)=waypoint else{return Some("Mira: Não encontrei um caminho seguro.".into());};
                if !step.issue{return None;}
                let [x,y,z]=step.cell;let at=[f64::from(x)+0.5,f64::from(y),f64::from(z)+0.5];
                if mob.move_to_path(host,vec![PathNode::new(at)],0.9).is_ok(){self.nav.accepted(step.cell);None}
                else{self.nav.rejected(step.cell,now);let _=mob.stop(host);if self.nav.can_retry(){None}else{Some("Mira: Esgotei as tentativas de deslocamento.".into())}}
            },
            work::Decision::Collect=>{
                let _=mob.stop(host);
                let src=ItemPlace::ItemEntity{id:self.target.id()};let dst=slot(self.body);let n=self.take;
                let Some(tick)=self.level.game_time(host)else{return Some("Mira: Não consegui confirmar o tempo do mundo; não vou transferir os itens.".into());};
                let result=host.transaction(|host,tx|->Result<(),()>{
                    if !available(host,self.player,self.body,self.level)||!self.unchanged(host)||!self.at_item(host){return Err(());}
                    let resource=ItemResource::of(&self.stack);
                    if src.extract(host,tx,&resource,n).map_err(|_|())?!=n||dst.insert(host,tx,&resource,n).map_err(|_|())?!=n{return Err(());}
                    if !handover::matches_count(host,&src,&self.stack,self.left)||!handover::matches_count(host,&dst,&self.stack,self.total){return Err(());}
                    Ok(())
                });
                if result.is_err(){self.job.receipt(false,false,false);return Some("Mira: A coleta não foi confirmada. Confira os materiais; não repetirei automaticamente.".into());}
                self.issued_tick=Some(tick);
                None
            },
            _=>{if safe{let _=mob.stop(host);}Some("Mira: Interrompi a coleta: alvo, segurança, autorização ou caminho não confirmados.".into())}
        }
    }
}
