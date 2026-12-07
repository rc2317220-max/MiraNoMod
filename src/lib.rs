#![allow(dead_code)]
mod brain;
mod visual;
use brain::{Mode,Intent,Observation,Threat,Request,Decision};
use mod_api::*;
use std::{collections::HashMap, sync::Mutex, ops::ControlFlow};

const KIND:&str="mira:mira";
const TOKEN:&str="mira:token";
const BOUND:&str="mira:bonded";
const OWNER:&str="mira:owner/";
const STAY:&str="mira:stay";
const FOLLOW:&str="mira:follow";
#[derive(Default)]
struct Runtime {
    next_plan:i64,
    last_threat:Option<(u32,i64)>,
    pending:Option<(u32,u8)>,
    hits:u8,
}
#[derive(Default)]
struct MiraMod { runtime:Mutex<HashMap<EntityRef,Runtime>> }

fn is_mira(host:&dyn Host,e:EntityRef)->bool {
    e.kind(host).and_then(|k|k.id(host)).is_some_and(|n|n.as_str()==KIND)
}
fn is_player(host:&dyn Host,e:EntityRef)->bool {
    e.kind(host).and_then(|k|k.id(host)).is_some_and(|n|n.as_str()=="minecraft:player")
}
fn tag(host:&dyn Host,e:EntityRef,t:&str)->bool{
    e.tags(host).is_some_and(|tags|tags.contains(t))
}
fn owner(host:&dyn Host,e:EntityRef)->Option<u128>{
    e.tags(host)?.iter_utf16().filter_map(|t|String::from_utf16(t).ok())
        .find_map(|t|t.strip_prefix(OWNER).and_then(|id|u128::from_str_radix(id,16).ok()))
}
fn mode(host:&dyn Host,e:EntityRef)->Mode{
    if tag(host,e,STAY){Mode::Stay}else if tag(host,e,FOLLOW){Mode::Follow}else{Mode::Autonomous}
}
fn dist(a:[f64;3],b:[f64;3])->f64{
    a.iter().zip(b).map(|(x,y)|(x-y).powi(2)).sum::<f64>().sqrt()
}
fn reply(host:&mut dyn ServerHost,p:PlayerRef,line:&str){
    let _=p.tell(host,Text::literal(line));
}
fn set_mode(host:&mut dyn ServerHost,e:EntityRef,m:Mode){
    let _=e.remove_tag(host,STAY);
    let _=e.remove_tag(host,FOLLOW);
    match m{Mode::Stay=>{let _=e.add_tag(host,STAY);},Mode::Follow=>{let _=e.add_tag(host,FOLLOW);},Mode::Autonomous=>{}}
    if let Some(mob)=host.mob(e){let _=mob.stop(host);}
}
/// Never load chunks, teleport or conjure a replacement for an absent Mira.
fn nearby_owned(host:&dyn Host,p:PlayerRef,r:f64)->Option<EntityRef>{
    let level=p.entity().level(host)?;
    let pos=p.entity().position(host)?;
    let min=pos.map(|x|x-r);let max=pos.map(|x|x+r);
    let mut found=None;
    let _=level.visit_entities_in(host,min,max,&mut |e|{
        if is_mira(host,e)&&owner(host,e)==Some(p.uuid())
          &&host.living(e).and_then(|l|l.alive(host))==Some(true)
          &&e.position(host).is_some_and(|a|dist(a,pos)<=r) {
            found=Some(e);return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    });
    found
}
fn block_is_air(host:&dyn Host,level:LevelRef,pos:[i32;3])->bool{
    level.block(host,pos).and_then(|k|k.id(host)).is_some_and(|n|matches!(n,"minecraft:air"|"minecraft:cave_air"|"minecraft:void_air"))
}
/// Conservative full-block whitelist until the collision/shape adapter is integrated.
fn safe_ground(host:&dyn Host,level:LevelRef,pos:[i32;3])->bool{
    level.block(host,pos).and_then(|k|k.id(host)).is_some_and(|n|matches!(n,
        "minecraft:stone"|"minecraft:grass_block"|"minecraft:dirt"|"minecraft:cobblestone"|
        "minecraft:deepslate"|"minecraft:oak_planks"|"minecraft:spruce_planks"|
        "minecraft:birch_planks"|"minecraft:bricks"|"minecraft:stone_bricks"|"minecraft:andesite"|
        "minecraft:granite"|"minecraft:diorite"|"minecraft:sandstone"))
}
fn spawn_position(host:&dyn Host,p:PlayerRef,level:LevelRef)->Option<[f64;3]>{
    let at=p.entity().position(host)?;
    let [x,y,z]=at.map(|x|x.floor() as i32);
    for [dx,dz] in [[2,0],[-2,0],[0,2],[0,-2],[2,1],[-2,1],[1,2],[1,-2]]{
        let pos=[x+dx,y,z+dz];
        if !safe_ground(host,level,[pos[0],y-1,pos[2]]) ||
            !block_is_air(host,level,pos)||!block_is_air(host,level,[pos[0],y+1,pos[2]]){continue;}
        let a=[pos[0] as f64+0.5,y as f64,pos[2] as f64+0.5];
        let mut occupied=false;
        if level.visit_entities_in(host,[a[0]-0.31,a[1],a[2]-0.31],[a[0]+0.31,a[1]+1.95,a[2]+0.31],
            &mut |_|{occupied=true;ControlFlow::Break(())}).is_err(){continue;}
        if !occupied{return Some(a);}
    }
    None
}
/// Token is a reusable binding item. Its cost is the recipe; no teleport/resurrection.
fn use_token(host:&mut dyn ServerHost,p:PlayerRef) {
    if let Some(e)=nearby_owned(host,p,8.) {
        let hp=host.living(e).and_then(|l|l.health(host)).unwrap_or(0.);
        let m=mode(host,e); reply(host,p,&format!("Mira: Estou aqui. Vida: {hp:.1}. Modo: {m:?}."));
        return
    }
    // Do not assume an absent/unloaded bond is a dead companion.
    if p.entity().tags(host).is_none(){reply(host,p,"Mira: Não foi possível verificar o vínculo salvo.");return;}
    if tag(host,p.entity(),BOUND){reply(host,p,"Mira: Seu vínculo já existe. Procure-me na última localização conhecida.");return;}
    let Some(level)=p.entity().level(host)else{return;};
    let Some(pos)=spawn_position(host,p,level)else{
        reply(host,p,"Mira: Preciso de um espaço seguro e livre ao seu lado.");return;
    };
    let Some(e)=level.spawn_mob(host,KIND,pos,SpawnReason::Command)else{
        reply(host,p,"Mira: A entidade não pôde entrar no mundo.");return;
    };
    let own=format!("{OWNER}{:032x}",p.uuid());
    // Fail closed if persistence could not be set. No duplicate on an ordinary unload.
    if !e.add_tag(host,&own) || !p.entity().add_tag(host,BOUND) {
        let _=e.discard(host);
        reply(host,p,"Mira: Falha ao registrar o vínculo. Nenhuma nova Mira foi mantida.");return;
    }
    let _=e.add_tag(host,FOLLOW);
    if let Some(mob)=host.mob(e){let _=mob.set_persistence_required(host);}
    reply(host,p,"Mira: Olá. Sou a Mira. Vou acompanhá-lo enquanto for seguro.");
}
fn request(host:&mut dyn ServerHost,p:PlayerRef,req:Request)->Result<i32,Box<Text>>{
    let Some(e)=nearby_owned(host,p,6.)else{return Err(Text::literal("Mira não está por perto.").into());};
    let Some(l)=host.living(e)else{return Err(Text::literal("Mira indisponível.").into());};
    let o=Observation{health:l.health(host).unwrap_or(0.),max_health:l.max_health(host).unwrap_or(20.),..Observation::default()};
    match brain::decide_request(req,true,&o) {
        Decision::Accept(m)=>{
            set_mode(host,e,m);
            reply(host,p,match m{Mode::Stay=>"Mira: Vou ficar aqui, a menos que haja perigo.",Mode::Follow=>"Mira: Vou acompanhá-lo.",Mode::Autonomous=>"Mira: Vou decidir o que fazer por conta própria."});Ok(1)
        },
        Decision::Refuse(s)=>Err(Text::literal(s).into()),
        Decision::Adapt(_)=>Err(Text::literal("Mira: Preciso cuidar da minha segurança primeiro.").into())
    }
}
fn tune_mob(host:&mut dyn ServerHost,e:EntityRef) {
    if let Some(m)=host.mob(e){
        // Remove inherited aggressive/default movement goals. Custom locomotion
        // uses the native navigation service, not direct position writes.
        if let Some(goals)=m.goals(host){for g in goals{let _=m.remove_goal(host,g.id);}}
        if let Some(goals)=m.target_goals(host){for g in goals{let _=m.remove_target_goal(host,g.id);}}
        let _=m.set_target(host,None);
        let _=m.set_persistence_required(host);
        let _=m.set_baby(host,false);
        let _=m.set_can_float(host,true);
        let _=m.set_can_open_doors(host,true);
        let _=m.set_can_pass_doors(host,true);
        // Don't collect loot until the ownership-aware inventory executor exists.
        let _=m.set_can_pick_up_loot(host,false);
        let _=m.add_goal(host,0,&GoalSpec::Float);
    }
    let _=e.set_custom_name(host,Some(Text::literal("Mira")));
}
impl MiraMod {
    fn tick_mira(&self,host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,tick:i64){
        let Some(l)=host.living(e)else{return;};let Some(mob)=host.mob(e)else{return;};
        if l.alive(host)!=Some(true){return;}
        let Some(pos)=e.position(host)else{return;};
        let hp=l.health(host).unwrap_or(0.);let max=l.max_health(host).unwrap_or(20.);
        let mut guard=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        let rt=guard.entry(e).or_default();
        // Only the authoritative post-damage event records an attacker.
        if let Some((id,n))=rt.pending.take(){
            if rt.last_threat.is_some_and(|(a,t)|a==id&&tick.saturating_sub(t)<=200){
                rt.hits=rt.hits.saturating_add(n);
            }else{rt.hits=n;}
            rt.last_threat=Some((id,tick));
        }
        if tick<rt.next_plan{return;}
        rt.next_plan=tick.saturating_add(10);
        let attacker=rt.last_threat.filter(|(_,t)|tick-*t<=200)
            .and_then(|(id,_)|host.entity(id))
            .filter(|&a|a.level(host)==Some(level)&&a.position(host).is_some_and(|p|dist(pos,p)<=16.));
        let hits=rt.hits;
        drop(guard); // no mutex across mutation, engine may re-enter hooks
        let player=owner(host,e).and_then(|uuid|host.player(uuid))
            .filter(|p|p.entity().level(host)==Some(level));
        let owner_pos=player.and_then(|p|p.entity().position(host));
        let owner_visible=player.is_some_and(|p|owner_pos.is_some_and(|p0|dist(pos,p0)<=24.)
            &&l.has_line_of_sight(host,p.entity())==Some(true));
        let threat=Threat{
            observed_attack:attacker.is_some(),
            visible:attacker.is_some_and(|a|l.has_line_of_sight(host,a)==Some(true)),
            player:attacker.is_some_and(|a|is_player(host,a)),
            // Deliberately fail closed until verified PvP/attack executor.
            pvp_confirmed:false,allies_in_danger:false,recent_hits:hits
        };
        let o=Observation{health:hp,max_health:max,owner_visible,distance_to_owner:owner_pos.map_or(0.,|p|dist(pos,p)),threat,..Observation::default()};
        match brain::choose(mode(host,e),&o) {
            Intent::Follow=>{
                if let Some(target)=owner_pos{
                    let _=mob.look_at(host,[target[0],target[1]+1.5,target[2]]);
                    let _=mob.move_to(host,target,1.0);
                }
            }
            Intent::Retreat|Intent::Defend=>{
                // Defend is adapted to retreat until vanilla combat has a verified executor.
                if let Some(a)=attacker.and_then(|a|a.position(host)){
                    let dx=pos[0]-a[0];let dz=pos[2]-a[2];let len=dx.hypot(dz);
                    if len>0.05{
                        // Only ask navigation to move through loaded terrain; never teleport.
                        let dest=[pos[0]+dx/len*6.,pos[1],pos[2]+dz/len*6.];
                        let block=dest.map(|x|x.floor() as i32);
                        if block_is_air(host,level,block)&&block_is_air(host,level,[block[0],block[1]+1,block[2]])
                            &&safe_ground(host,level,[block[0],block[1]-1,block[2]]){let _=mob.move_to(host,dest,1.15);}
                        else{let _=mob.stop(host);}
                    }
                }else{let _=mob.stop(host);}
            }
            _=>{let _=mob.stop(host);}
        }
    }
}
#[mod_api::sunrise_mod]
impl Hooks for MiraMod {
    fn entity_join_level(&self,host:&mut dyn ServerHost,event:&mut EntityJoinLevelEvent<'_>)->Flow{
        if event.kind==KIND{
            if let Some(e)=host.entity(event.entity){tune_mob(host,e);self.runtime.lock().unwrap_or_else(|e|e.into_inner()).entry(e).or_default();}
        }
        Flow::Continue
    }
    fn living_conversion_pre(&self,_host:&mut dyn ServerHost,event:&mut LivingConversionPreEvent<'_>)->Flow{
        if event.kind==KIND {event.cancelled=true;return Flow::Cancel;}
        Flow::Continue
    }
    fn living_damage_post(&self,_host:&mut dyn HitHost,event:&mut LivingDamagePostEvent<'_>){
        if event.kind!=KIND||event.source.causing<=0||event.container.health_damage()<=0. {return;}
        let id=event.entity as u32;let cause=event.source.causing as u32;
        if id==cause{return;}
        let mut rt=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        // IDs must resolve unambiguously to an entity tracked this session.
        let mut matching=rt.iter_mut().filter(|(e,_)|e.id()==id);
        let Some((_,r))=matching.next()else{return;};
        if matching.next().is_some(){return;}
        r.pending=Some((cause,r.pending.filter(|(a,_)|*a==cause).map_or(1,|(_,n)|n.saturating_add(1))));
    }
    fn mob_despawn(&self,_host:&dyn Host,event:&mut MobDespawnEvent<'_>){
        if event.kind==KIND{*event.result=Despawn::Deny;}
    }
    fn living_change_target(&self,host:&dyn Host,event:&mut LivingChangeTargetEvent<'_>)->Flow{
        // No unsolicited vanilla targeting (the future combat adapter must
        // replace this guard with verified per-target authorization).
        if is_mira(host,event.mob.entity()) && event.new_target.is_some(){*event.new_target=None;}
        Flow::Continue
    }
    fn right_click_item(&self,host:HostSide,event:&mut RightClickItemEvent<'_>)->Flow{
        match host {
            HostSide::Server(host)=>{
                if event.click.stack.item().id(host)!=Some(TOKEN){return Flow::Continue;}
                if let Some(p)=host.player(event.click.player){use_token(host,p);}
                *event.cancellation_result=InteractionResult::SuccessServer;
                Flow::Cancel
            }
            HostSide::Client(host)=>{
                if event.click.stack.item().id(host)==Some(TOKEN){
                    *event.cancellation_result=InteractionResult::SuccessServer;Flow::Cancel
                }else{Flow::Continue}
            }
        }
    }
    fn entity_interact(&self,host:HostSide,event:&mut EntityInteractEvent<'_>)->Option<InteractionResult>{
        if event.kind!=KIND{return None;}
        // Stop inherited merchant or zombie interaction; use Token/commands.
        if let HostSide::Server(host)=host {
            if let Some(p)=host.players().acting_player(){
                if let Some(e)=host.entity(event.entity as u32){
                    let line=if owner(host,e)==Some(p.uuid()){"Mira: Use o Token para consultar meu estado, ou /mira seguir, ficar, livre."}
                        else{"Mira: Olá. Prazer em conhecê-lo."};
                    reply(host,p,line);
                }
            }
        }
        Some(InteractionResult::SuccessServer)
    }
    fn level_tick_post(&self,host:HostSide,event:&mut LevelTickPostEvent){
        let HostSide::Server(host)=host else{return;};
        let Some(tick)=event.level.game_time(host)else{return;};
        if tick%5!=0{return;}
        let tracked:Vec<_>=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).keys().copied().collect();
        let entities:Vec<_>=tracked.iter().copied()
            .filter(|e|e.level(host)==Some(event.level)).take(64).collect();
        for e in entities{self.tick_mira(host,event.level,e,tick);}
        if tick%100==0{
            let gone:Vec<_>=tracked.into_iter().filter(|e|host.entity_residency(*e)==EntityResidency::Gone).collect();
            let mut rt=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
            for e in gone{rt.remove(&e);}
        }
    }
    fn register_commands(&self,_host:&mut dyn ServerHost,event:&mut RegisterCommandsEvent<'_>){
        for (usage,req) in [("mira seguir",Request::Follow),("mira ficar",Request::Stay),("mira livre",Request::Free)]{
            event.commands.push(Command::new(usage).executes(move |host,source,_|{
                if let CommandSource::Player{player,..}=source{request(host,*player,req)}
                else{Err(Text::literal("Este pedido requer um jogador perto de Mira.").into())}
            }));
        }
        event.commands.push(Command::new("mira estado").executes(|host,source,_|{
            if let CommandSource::Player{player,..}=source{
                let Some(e)=nearby_owned(host,*player,8.)else{return Err(Text::literal("Mira não está por perto.").into());};
                let hp=host.living(e).and_then(|l|l.health(host)).unwrap_or(0.);
                let m=mode(host,e);
                reply(host,*player,&format!("Mira: Vida {hp:.1}; modo {m:?}."));
                Ok(1)
            }else{Err(Text::literal("Este comando requer um jogador.").into())}
        }));
    }
    fn standalone_models(&self,_cx:&RegistrationContext,event:&mut StandaloneModelsEvent<'_>){visual::register_models(event);}
    fn model_baking_completed(&self,host:&mut dyn ClientHost,_event:&mut ModelBakingCompletedEvent){visual::bake_complete(host);}
    fn register_entity_renderers(&self,_cx:&RegistrationContext,event:&mut RegisterEntityRenderersEvent<'_>){visual::register_renderer(event);}
}
