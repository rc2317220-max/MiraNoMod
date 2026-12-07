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

/// Shared work-space proof. Unknown cells, unsupported ground and collisions
/// are never treated as walkable. This checks a local waypoint, not a global path.
pub fn walk_cell(host:&dyn Host,level:LevelRef,eye:[f64;3],at:[i32;3],forbidden:Option<[i32;3]>)->bool{
    if !level.in_place(host)||!eye.iter().all(|v|v.is_finite()){return false;}
    let (Some(up),Some(down))=(at[1].checked_add(1),at[1].checked_sub(1))else{return false;};
    let above=[at[0],up,at[2]];let floor=[at[0],down,at[2]];
    if [at,above,floor].into_iter().any(|p|Some(p)==forbidden||level.entity_ticking(host,p)!=Some(true)){return false;}
    let x=f64::from(at[0]);let y=f64::from(at[1]);let z=f64::from(at[2]);
    #[cfg(not(mira_legacy_sdk_check))]
    {
        let Some([min_x,min_z,max_x,max_z])=level.world_border(host)else{return false;};
        if !(x>=min_x&&z>=min_z&&x+1.<=max_x&&z+1.<=max_z){return false;}
    }
    let (x,z)=(x+0.5,z+0.5);
    level.line_of_sight(host,eye,[x,y+0.9,z])==Some(true)
        &&super::safe_ground(host,level,floor)&&super::block_is_air(host,level,at)
        &&super::block_is_air(host,level,above)
        &&level.has_collisions(host,[x-0.31,y,z-0.31,x+0.31,y+1.95,z+0.31])==Some(false)
}
pub fn walk_edge(host:&dyn Host,level:LevelRef,eye:[f64;3],from:[i32;3],to:[i32;3],forbidden:Option<[i32;3]>)->bool{
    if u64::from(from[0].abs_diff(to[0]))+u64::from(from[2].abs_diff(to[2]))!=1
        ||from[1].abs_diff(to[1])>1||!walk_cell(host,level,eye,to,forbidden){return false;}
    if from[1]!=to[1]{
        // The lower column must have clearance for the body at the higher elevation.
        let low=if from[1]<to[1]{from}else{to};
        let Some(y)=low[1].checked_add(2)else{return false;};
        let clearance=[low[0],y,low[2]];
        if Some(clearance)==forbidden||level.entity_ticking(host,clearance)!=Some(true)||!super::block_is_air(host,level,clearance){return false;}
    }
    true
}
fn inspect_site(host:&dyn Host,level:LevelRef,eye:[f64;3],b:[i32;3])->Option<Site>{
    if !walk_cell(host,level,eye,b,None){return None;}
    let at=[f64::from(b[0])+0.5,f64::from(b[1]),f64::from(b[2])+0.5];
    Some(Site{at,loaded:true,clear:true,supported:true,visible:true})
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
