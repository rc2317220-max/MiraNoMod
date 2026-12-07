//! Read-only perception from the body's actual eyes; no chunk enumeration or hidden ores.
use mod_api::*;
use crate::materials::Search;
#[cfg(not(mira_legacy_sdk_check))]
use crate::materials;
#[cfg(not(mira_legacy_sdk_check))]
use std::collections::BTreeSet;

#[cfg(not(mira_legacy_sdk_check))]
pub fn observe(host:&mut dyn ServerHost,e:EntityRef,goal:Search)->String{
    let Some(level)=e.level(host).filter(|l|l.in_place(host)) else{return "Mira: Não consigo observar este lugar agora.".into();};
    let Some(eye)=e.eye_position(host) else{return "Mira: Não consegui verificar minha visão.".into();};
    let Some([_,pitch])=e.rotation(host) else{return "Mira: Não consegui verificar minha direção.".into();};
    let Some(yaw)=e.head_yaw(host) else{return "Mira: Não consegui verificar minha direção.".into();};
    let Some(rays)=materials::rays(eye,f64::from(yaw),f64::from(pitch)) else{return "Mira: Minha posição não está confirmada.".into();};
    let mut seen=BTreeSet::new();
    let mut nearest=None;
    let mut unresolved=0;
    for end in rays {
        match level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
            Ok(ClipOutcome::Hit(hit)) if !hit.miss&&!hit.inside&&!hit.world_border=>{
                if !seen.insert(hit.block){continue;}
                let Some(block)=level.block(host,hit.block).and_then(|b|b.id(host)) else{unresolved+=1;continue;};
                if !goal.matches(block){continue;}
                let distance=super::dist(eye,hit.location);
                if distance.is_finite()&&distance<=8.01&&nearest.as_ref().is_none_or(|(d,_)|distance<*d){
                    nearest=Some((distance,hit.block));
                }
            },
            Ok(ClipOutcome::Miss)=>{},
            _=>{unresolved+=1;}
        }
    }
    if let Some((distance,[x,y,z]))=nearest{
        format!("Mira: Vi {} em {x}, {y}, {z}, a cerca de {distance:.1} blocos dos meus olhos. Ainda preciso verificar acesso e permissão para coletar.",goal.label())
    }else{
        format!("Mira: Não encontrei {} nas direções que examinei, até 8 blocos. Isso não significa que não exista perto. {unresolved} raios não puderam ser confirmados.",goal.label())
    }
}

#[cfg(mira_legacy_sdk_check)]
pub fn observe(_host:&mut dyn ServerHost,_e:EntityRef,_goal:Search)->String{
    "Mira: Sensor visual indisponível nesta checagem de SDK antigo.".into()
}
