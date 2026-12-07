//! Native observations and conservative navigation. No direct position,
/// velocity, air, fire or health writes. The actual engine owns pathfinding.
use mod_api::*;
use crate::brain::Observation;
use crate::survival::{self, Danger, Sensors, Site};

pub fn observe(host:&dyn Host,e:EntityRef,l:LivingRef)->Option<(Observation,Sensors)>{
    let health=l.health(host)?;
    let max_health=l.max_health(host)?;
    if !health.is_finite() || !max_health.is_finite() || max_health<=0. || health<0. {return None;}
    let air=e.air_supply(host)?;
    let lava=e.is_in_lava(host)?;
    let burning=e.is_on_fire(host)?;
    let falling=survival::falling(e.on_ground(host)?,e.fall_distance(host)?)?;
    let sensors=Sensors{air,lava,burning,falling};
    let o=Observation{health,max_health,air:Some(air),in_lava:lava,burning,falling,..Observation::default()};
    Some((o,sensors))
}

/// Endpoint proof, not a guarantee about every block in the path.
fn inspect_site(host:&dyn Host,level:LevelRef,eye:[f64;3],b:[i32;3])->Option<Site>{
    let foot=[b[0],b[1],b[2]];
    let above=[b[0],b[1].checked_add(1)?,b[2]];
    let floor=[b[0],b[1].checked_sub(1)?,b[2]];
    if !level.in_place(host) || level.entity_ticking(host,foot)!=Some(true) {return None;}
    // Only observed endpoints. Check sight before reading block types.
    let at=[f64::from(b[0])+0.5,f64::from(b[1]),f64::from(b[2])+0.5];
    if level.line_of_sight(host,eye,[at[0],at[1]+1.3,at[2]])!=Some(true){return None;}
    let supported=super::safe_ground(host,level,floor);
    let clear=super::block_is_air(host,level,foot)&&super::block_is_air(host,level,above)
        && level.has_collisions(host,[at[0]-0.31,at[1],at[2]-0.31,at[0]+0.31,at[1]+1.95,at[2]+0.31])==Some(false);
    Some(Site{at,loaded:true,clear,supported,visible:true})
}
pub fn flee(host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,mob:MobRef,attacker:Option<[f64;3]>,danger:Danger)->bool{
    // Fall rescue and item-based healing need actual executors. Don't walk
    // toward a cliff or manufacture immunity when they are unavailable.
    if matches!(danger,Danger::Fall|Danger::None) || (danger==Danger::CriticalHealth && attacker.is_none()){
        let _=mob.stop(host);return false;
    }
    let Some(pos)=e.position(host).filter(|p|p.iter().all(|x|x.is_finite())) else{let _=mob.stop(host);return false;};
    let Some(eye)=e.eye_position(host).filter(|p|p.iter().all(|x|x.is_finite())) else{let _=mob.stop(host);return false;};
    let [x,y,z]=pos.map(|x|x.floor() as i32);
    let mut sites=Vec::with_capacity(72);
    for radius in [2_i32,4,6]{
        for [dx,dz] in [[1,0],[-1,0],[0,1],[0,-1],[1,1],[-1,1],[1,-1],[-1,-1]]{
            for dy in [0,1,-1]{
                let (Some(a),Some(b),Some(c))=(x.checked_add(dx*radius),y.checked_add(dy),z.checked_add(dz*radius)) else{continue;};
                if let Some(site)=inspect_site(host,level,eye,[a,b,c]){sites.push(site);}
            }
        }
    }
    let avoid=if danger==Danger::Attacker || danger==Danger::CriticalHealth{attacker}else{None};
    for at in survival::ranked(pos,avoid,&sites){
        if mob.move_to(host,at,1.15){return true;}
    }
    // Native Float goal remains active; no claim of swimming to surface.
    let _=mob.stop(host);false
}
