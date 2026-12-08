//! Read-only perception from the body's actual eyes; no chunk enumeration or hidden ores.
use mod_api::*;
use crate::{materials::Search,spatial::{Memory,Kind}};
use std::path::PathBuf;
#[cfg(not(mira_legacy_sdk_check))]
use crate::materials;
#[cfg(not(mira_legacy_sdk_check))]
use std::collections::BTreeSet;

fn kind(goal:Search)->Kind{match goal{Search::Wood=>Kind::Wood,Search::Stone=>Kind::Stone}}
struct Context{world:PathBuf,dim:String,tick:u64,origin:[i32;3],owner:u128}
fn context(host:&mut dyn ServerHost,e:EntityRef)->Option<Context>{
    let id=super::body::registered_identity(host,e)?;
    let level=e.level(host).filter(|l|l.in_place(host))?;
    let pos=e.position(host)?.map(|x|x.floor());
    if !pos.iter().all(|x|x.is_finite()&&*x>=f64::from(i32::MIN)&&*x<=f64::from(i32::MAX)){return None;}
    Some(Context{world:host.world_dir()?,dim:level.dimension().id(host)?.to_owned(),
        tick:u64::try_from(level.game_time(host)?).ok()?,origin:pos.map(|x|x as i32),owner:id.owner})
}
pub fn recall(host:&mut dyn ServerHost,e:EntityRef,goal:Search)->String{
    let Some(c)=context(host,e)else{return "Mira: Não consegui confirmar o mundo e minha identidade.".into();};
    let Ok(mut m)=Memory::load(&c.world,c.owner)else{return "Mira: Minha memória espacial não pôde ser lida. Não vou sobrescrevê-la.".into();};
    let before=m.clone();m.reconcile_clock(&c.dim,c.tick);
    if m!=before&&m.save(&c.world).is_err(){return "Mira: O relógio do mundo retrocedeu e não consegui reconciliar minha memória; não vou usá-la agora.".into();}
    if let Some(h)=m.nearest(&c.dim,c.origin,kind(goal),c.tick){
        let [x,y,z]=h.at;
        let age=if h.recent(){"recente"}else{"antiga"};
        format!("Mira: Lembro de ter visto {} em {x}, {y}, {z}. É uma observação {age}, de {} ticks atrás, não uma confirmação de que o recurso continua lá.",goal.label(),h.age)
    }else{format!("Mira: Não tenho uma lembrança válida de {} nesta dimensão.",goal.label())}
}

#[cfg(not(mira_legacy_sdk_check))]
pub fn observe(host:&mut dyn ServerHost,e:EntityRef,goal:Search)->String{
    let Some(level)=e.level(host).filter(|l|l.in_place(host)) else{return "Mira: Não consigo observar este lugar agora.".into();};
    let Some(eye)=e.eye_position(host) else{return "Mira: Não consegui verificar minha visão.".into();};
    let Some([_,pitch])=e.rotation(host) else{return "Mira: Não consegui verificar minha direção.".into();};
    let Some(yaw)=e.head_yaw(host) else{return "Mira: Não consegui verificar minha direção.".into();};
    let Some(rays)=materials::rays(eye,f64::from(yaw),f64::from(pitch)) else{return "Mira: Minha posição não está confirmada.".into();};
    let memory_context=context(host,e);
    let mut record=memory_context.as_ref().and_then(|c|Memory::load(&c.world,c.owner).ok());
    let before=record.clone();
    if let (Some(c),Some(m))=(&memory_context,&mut record){m.reconcile_clock(&c.dim,c.tick);}
    let mut seen=BTreeSet::new();
    let mut nearest=None;
    let mut unresolved=0;
    for end in rays {
        match level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
            Ok(ClipOutcome::Hit(hit)) if !hit.miss&&!hit.inside&&!hit.world_border=>{
                if !seen.insert(hit.block){continue;}
                let Some(block)=level.block(host,hit.block).and_then(|b|b.id(host)) else{unresolved+=1;continue;};
                let distance=super::dist(eye,hit.location);
                if !distance.is_finite()||distance>8.01{continue;}
                if let (Some(c),Some(m))=(&memory_context,&mut record){m.observe(&c.dim,hit.block,Kind::from_block(block),c.tick);}
                if !goal.matches(block){continue;}
                if nearest.as_ref().is_none_or(|(d,_)|distance<*d){
                    nearest=Some((distance,hit.block));
                }
            },
            Ok(ClipOutcome::Miss)=>{},
            _=>{unresolved+=1;}
        }
    }
    let memory_note=match (&memory_context,&record){
        (Some(c),Some(m)) if record!=before=>if m.save(&c.world).is_ok(){" Registrei as observações na memória."}else{" Não consegui gravar a memória; mantive os dados anteriores quando possível."},
        (Some(_),Some(_))=>"",
        _=>" Memória indisponível; não vou sobrescrever dados inválidos.",
    };
    if let Some((distance,[x,y,z]))=nearest{
        format!("Mira: Vi {} em {x}, {y}, {z}, a cerca de {distance:.1} blocos dos meus olhos. Ainda preciso verificar acesso e permissão para coletar.{memory_note}",goal.label())
    }else{
        format!("Mira: Não encontrei {} nas direções que examinei, até 8 blocos. Isso não significa que não exista perto. {unresolved} raios não puderam ser confirmados.{memory_note}",goal.label())
    }
}

#[cfg(mira_legacy_sdk_check)]
pub fn observe(_host:&mut dyn ServerHost,_e:EntityRef,_goal:Search)->String{
    "Mira: Sensor visual indisponível nesta checagem de SDK antigo.".into()
}

// A real, visible station within reach of the body; never infer from stored items.
#[cfg(not(mira_legacy_sdk_check))]
pub fn crafting_station(host:&dyn Host,e:EntityRef,level:LevelRef)->Option<[i32;3]>{
    if e.level(host)!=Some(level)||!level.in_place(host){return None;}
    let eye=e.eye_position(host)?;let [_,pitch]=e.rotation(host)?;let yaw=e.head_yaw(host)?;
    let rays=materials::rays(eye,f64::from(yaw),f64::from(pitch))?;
    rays.into_iter().filter_map(|end|{
        let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e))else{return None;};
        if hit.miss||hit.inside||hit.world_border||super::dist(eye,hit.location)>3.0
            ||level.entity_ticking(host,hit.block)!=Some(true)
            ||level.block(host,hit.block).and_then(|b|b.id(host))!=Some("minecraft:crafting_table"){return None;}
        Some(hit.block)
    }).next()
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn kind_maps_search_to_spatial(){assert_eq!(kind(Search::Wood),Kind::Wood);assert_eq!(kind(Search::Stone),Kind::Stone);}
}
