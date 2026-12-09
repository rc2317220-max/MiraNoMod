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
    // One sensory panorama per remote request, never per game tick.
    // Include the ground and all directions, not merely the old forward cone.
    let yaw=f64::from(e.head_yaw(host).unwrap_or(0.));
    for turn in [0.,45.,90.,135.,180.,225.,270.,315.]{
        let y=(yaw+turn).to_radians();
        for pitch in [-60_f64,-30.,0.,30.,60.,82.]{
            let p=pitch.to_radians();
            let end=[eye[0]-12.*y.sin()*p.cos(),eye[1]-12.*p.sin(),eye[2]+12.*y.cos()*p.cos()];
            match level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
                Ok(ClipOutcome::Hit(hit)) if !hit.miss&&!hit.inside&&!hit.world_border=>{
                    if !seen.insert(hit.block){continue;}
                    if crate::dist(eye,hit.location)>12.01{continue;}
                    if let Some(id)=level.block(host,hit.block).and_then(|b|b.id(host)){blocks.push(json!([id,hit.block]));}
                    else{unknown+=1;}
                },
                Ok(ClipOutcome::Miss)=>{},
                _=>unknown+=1
            }
        }
    }
    // A small nearby surface sample lets the agent distinguish terrain
    // directly beneath it and neighbouring cells without seeing through walls.
    if let Some(origin)=crate::perception::cell(pos){
        for dx in -2_i32..=2{for dz in -2_i32..=2{
            let (Some(x),Some(z))=(origin[0].checked_add(dx),origin[2].checked_add(dz))else{continue;};
            let Some(y)=origin[1].checked_sub(1)else{continue;};
            let at=[x,y,z];if !seen.insert(at){continue;}
            if level.entity_ticking(host,at)!=Some(true){continue;}
            let center=at.map(|n|f64::from(n)+0.5);
            if let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,center,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
                if hit.block==at&&!hit.miss&&!hit.world_border{
                    if let Some(id)=level.block(host,at).and_then(|b|b.id(host)){blocks.push(json!([id,at]));}
                }
            }
        }}
    }
    let walkable=crate::perception::routine_candidates(host,level,e);
    let mut handles=Vec::new();
    let result=level.visit_entities_in(host,pos.map(|x|x-16.),pos.map(|x|x+16.),&mut |a|{
        if handles.len()>=96{return ControlFlow::Break(());}
        if a!=e{handles.push(a);}ControlFlow::Continue(())
    });
    let mut entities=Vec::new();
    if result.is_ok(){
        if let Some(l)=host.living(e){
            for a in handles{
                let Some(at)=a.position(host).filter(|p|p.iter().all(|v|v.is_finite())&&crate::dist(pos,*p)<=16.)else{continue;};
                if l.has_line_of_sight(host,a)!=Some(true){continue;}
                let Some(id)=a.kind(host).and_then(|k|k.id(host))else{continue;};
                let dropped=if id=="minecraft:item"{
                    crate::handover::project(host,&ItemPlace::ItemEntity{id:a.id()}).and_then(|s|s.item().id(host).map(|id|json!({"item":id,"count":s.count()})))
                }else{None};
                entities.push(json!({"id":a.id(),"kind":id,"pos":at.map(|v|(v*10.).round()/10.),"drop":dropped}));
                if entities.len()>=32{break;}
            }
        }
    }
    let main=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::MainHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    let off=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    json!({"available":true,"dimension":level.dimension().id(host),"game_time":level.game_time(host),"eye":eye,"visible_blocks_id_xyz":blocks,"walkable":walkable,"unresolved_rays":unknown,"visible_entities":entities,"main_hand":main,"off_hand":off})
}
