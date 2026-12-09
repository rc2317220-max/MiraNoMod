//! Read-only sensory bridge. Reports only first-hit blocks and visible nearby
//! entities; does not read hidden ores, inventories of other players or chunks.
use mod_api::*;
use serde_json::{Value,json};
use std::{collections::BTreeSet,ops::ControlFlow};
pub fn snapshot(host:&mut dyn ServerHost,e:EntityRef)->Value{
    let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return json!({"available":false});};
    let Some(eye)=e.eye_position(host).filter(|p|p.iter().all(|v|v.is_finite()))else{return json!({"available":false});};
    let Some(pos)=e.position(host).filter(|p|p.iter().all(|v|v.is_finite()))else{return json!({"available":false});};
    let mut blocks=Vec::new();let mut seen=BTreeSet::new();let mut unknown=0;
    // Same vision ray contract used by the native survey. Only first hits.
    if let Some(rays)=e.rotation(host).zip(e.head_yaw(host)).and_then(|([_,pitch],yaw)|crate::materials::rays(eye,f64::from(yaw),f64::from(pitch))){
        for end in rays{
            match level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
                Ok(ClipOutcome::Hit(hit)) if !hit.miss&&!hit.inside&&!hit.world_border=>{
                    if !seen.insert(hit.block){continue;}
                    if crate::dist(eye,hit.location)>8.01{continue;}
                    if let Some(id)=level.block(host,hit.block).and_then(|b|b.id(host)){blocks.push(json!({"id":id,"pos":hit.block}));}
                    else{unknown+=1;}
                },
                Ok(ClipOutcome::Miss)=>{},
                _=>unknown+=1
            }
            if blocks.len()>=48{break;}
        }
    }
    let mut handles=Vec::new();
    let result=level.visit_entities_in(host,pos.map(|x|x-8.),pos.map(|x|x+8.),&mut |a|{
        if handles.len()>=96{return ControlFlow::Break(());}
        if a!=e{handles.push(a);}ControlFlow::Continue(())
    });
    let mut entities=Vec::new();
    if result.is_ok(){
        if let Some(l)=host.living(e){
            for a in handles{
                let Some(at)=a.position(host).filter(|p|p.iter().all(|v|v.is_finite())&&crate::dist(pos,*p)<=8.)else{continue;};
                if l.has_line_of_sight(host,a)!=Some(true){continue;}
                let Some(id)=a.kind(host).and_then(|k|k.id(host))else{continue;};
                let dropped=if id=="minecraft:item"{
                    crate::handover::project(host,&ItemPlace::ItemEntity{id:a.id()}).and_then(|s|s.item().id(host).map(|id|json!({"item":id,"count":s.count()})))
                }else{None};
                entities.push(json!({"kind":id,"pos":at,"drop":dropped}));
                if entities.len()>=24{break;}
            }
        }
    }
    let main=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::MainHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    let off=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    json!({"available":true,"dimension":level.dimension().id(host),"game_time":level.game_time(host),"eye":eye,"visible_blocks":blocks,"unresolved_rays":unknown,"visible_entities":entities,"main_hand":main,"off_hand":off})
}
