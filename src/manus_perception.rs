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
    for turn in [0.,22.5,45.,67.5,90.,112.5,135.,157.5,180.,202.5,225.,247.5,270.,292.5,315.,337.5]{
        let y=(yaw+turn).to_radians();
        for pitch in [-60_f64,-30.,-15.,0.,15.,30.,60.,82.]{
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
            let at=[x,y,z];if seen.contains(&at){continue;}
            if level.entity_ticking(host,at)!=Some(true){continue;}
            let center=at.map(|n|f64::from(n)+0.5);
            if let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,center,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e)){
                if hit.block==at&&!hit.miss&&!hit.world_border{
                    seen.insert(at);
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
    blocks.sort_by(|a,b|{
        let dist=|v:&Value|->f64{
            let point=[v[1][0].as_f64().unwrap_or(eye[0])+0.5,v[1][1].as_f64().unwrap_or(eye[1])+0.5,v[1][2].as_f64().unwrap_or(eye[2])+0.5];
            crate::dist(eye,point)
        };
        dist(a).total_cmp(&dist(b))
    });
    entities.sort_by(|a,b|{
        let dist=|v:&Value|->f64{crate::dist(pos,[v["pos"][0].as_f64().unwrap_or(pos[0]),v["pos"][1].as_f64().unwrap_or(pos[1]),v["pos"][2].as_f64().unwrap_or(pos[2])])};
        dist(a).total_cmp(&dist(b))
    });
    let main=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::MainHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    let off=crate::handover::read_place(host,&ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand}).flatten().and_then(|s|s.item().id(host).map(|id|json!({"id":id,"count":s.count()})));
    json!({"available":true,"dimension":level.dimension().id(host),"game_time":level.game_time(host),"eye":eye,"visible_blocks_id_xyz":blocks,"walkable":walkable,"unresolved_rays":unknown,"visible_entities":entities,"main_hand":main,"off_hand":off})
}

// Generic survey is based on the same panorama supplied to Manus, not the
// legacy front-facing wood/stone parser. Exact identifiers remain exact.
fn matches_query(query:&str,id:&str)->bool{
    match query{
        ""=>true,
        "wood"|"log"=>id.ends_with("_log")||id.ends_with("_stem")||id.ends_with("_wood")||id.ends_with("_hyphae"),
        "stone"|"minecraft:cobblestone"=>matches!(id,"minecraft:stone"|"minecraft:cobblestone"|"minecraft:deepslate"|"minecraft:cobbled_deepslate"),
        _=>id==query
    }
}
pub fn survey(host:&mut dyn ServerHost,e:EntityRef,query:&str)->String{
    let scene=snapshot(host,e);
    let Some(blocks)=scene["visible_blocks_id_xyz"].as_array()else{return "Observação indisponível.".into();};
    let hits:Vec<_>=blocks.iter().filter(|v|v[0].as_str().is_some_and(|id|matches_query(query,id))).take(12).cloned().collect();
    if hits.is_empty(){return format!("Nenhum bloco {query} confirmado no panorama de 12 blocos; não prova ausência no terreno.");}
    format!("Blocos visíveis para {query}, mais próximos primeiro (ID e XYZ, acesso ainda não confirmado): {}",json!(hits))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn generic_queries(){
        assert!(matches_query("minecraft:dirt","minecraft:dirt"));
        assert!(!matches_query("minecraft:dirt","minecraft:grass_block"));
        assert!(matches_query("wood","minecraft:birch_log"));
        assert!(!matches_query("minecraft:oak_log","minecraft:birch_log"));
        assert!(matches_query("minecraft:cobblestone","minecraft:stone"));
    }
}
