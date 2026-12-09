//! Native observations and conservative navigation. No direct position,
/// velocity, air, fire or health writes. The actual engine owns pathfinding.
use mod_api::*;
use crate::brain::Observation;
use crate::navigation::{self,Cell};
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
/// A single verified waypoint is submitted to the engine. Retains progress and
/// rejects changed or stalled routes instead of repeatedly issuing the endpoint.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum TravelKind{Follow,Retreat(Danger),Roam}
#[derive(Default,Debug)]
pub struct Travel{kind:Option<TravelKind>,nav:navigation::Navigator,retry_after:u64}
impl Travel{
    pub fn clear(&mut self){*self=Self::default();}
    fn route(&mut self,host:&mut dyn ServerHost,level:LevelRef,eye:[f64;3],pos:[f64;3],mob:MobRef,
        kind:TravelKind,goals:&[Cell],now:u64,speed:f64,risk:impl FnMut(Cell)->u32)->bool{
        if self.kind!=Some(kind){self.clear();self.kind=Some(kind);}
        if now<self.retry_after{let _=mob.stop(host);return false;}
        if !self.nav.can_retry(){self.nav=navigation::Navigator::default();}
        self.nav.visit(pos);
        let Some(step)=self.nav.plan_weighted(pos,goals,now,true,|a,b|walk_edge(host,level,eye,a,b,None),risk)else{
            self.nav=navigation::Navigator::default();self.retry_after=now.saturating_add(750);
            let _=mob.stop(host);return false;
        };
        if !step.issue{return true;}
        let at=point(step.cell);
        #[cfg(not(mira_legacy_sdk_check))]
        let accepted=mob.move_to_path(host,vec![PathNode::new(at)],speed).is_ok();
        #[cfg(mira_legacy_sdk_check)]
        let accepted=mob.move_to(host,at,speed);
        if accepted{self.nav.accepted(step.cell);true}
        else{
            self.nav.rejected(step.cell,now);let _=mob.stop(host);
            // Roaming owns a longer-lived goal. Retain its navigator (and
            // rejected cell) while a bounded alternative route is still possible.
            // True here means the goal remains active, not that movement occurred.
            kind==TravelKind::Roam&&self.nav.can_retry()
        }
    }
}
pub fn point(c:Cell)->[f64;3]{[f64::from(c[0])+0.5,f64::from(c[1]),f64::from(c[2])+0.5]}
pub fn cell(at:[f64;3])->Option<Cell>{
    let at=at.map(f64::floor);at.iter().all(|v|v.is_finite()&&*v>=f64::from(i32::MIN)&&*v<=f64::from(i32::MAX)).then(||at.map(|v|v as i32))
}
fn distance(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn candidates(origin:Cell)->impl Iterator<Item=Cell>{
    [1_i32,3,5].into_iter().flat_map(move |radius|
        [[1,0],[-1,0],[0,1],[0,-1],[1,1],[-1,1],[1,-1],[-1,-1]].into_iter().flat_map(move |[dx,dz]|
            [0,1,-1].into_iter().filter_map(move |dy|Some([
                origin[0].checked_add(dx*radius)?,origin[1].checked_add(dy)?,origin[2].checked_add(dz)?
            ]))))
}
fn retreat_risk(origin:[f64;3],attacker:Option<[f64;3]>,at:Cell)->u32{
    let Some(a)=attacker else{return 0;};
    let gain=distance(point(at),a)-distance(origin,a);
    if !gain.is_finite()||gain< -0.25{u32::MAX}else if gain<0.5{20}else{0}
}
pub fn flee(host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,mob:MobRef,attacker:Option<[f64;3]>,danger:Danger,travel:&mut Travel,now:u64)->bool{
    // Without a location there is no directional evidence. Do not chase a
    // hidden attacker, manufacture air or walk blindly during a fall.
    if matches!(danger,Danger::Fall|Danger::None) || (matches!(danger,Danger::Attacker|Danger::CriticalHealth)&&attacker.is_none()){
        travel.clear();let _=mob.stop(host);return false;
    }
    let Some(pos)=e.position(host).filter(|p|cell(*p).is_some())else{travel.clear();let _=mob.stop(host);return false;};
    let Some(eye)=e.eye_position(host).filter(|p|p.iter().all(|x|x.is_finite()))else{travel.clear();let _=mob.stop(host);return false;};
    let origin=cell(pos).unwrap();
    let avoid=if matches!(danger,Danger::Attacker|Danger::CriticalHealth){attacker}else{None};
    let sites:Vec<_>=candidates(origin).filter_map(|b|inspect_site(host,level,eye,b)).collect();
    let goals:Vec<_>=survival::ranked_limit(pos,avoid,&sites,24).into_iter().filter_map(cell).collect();
    travel.route(host,level,eye,pos,mob,TravelKind::Retreat(danger),&goals,now,1.15,|p|retreat_risk(pos,avoid,p))
}
pub fn follow(host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,mob:MobRef,target:[f64;3],travel:&mut Travel,now:u64)->bool{
    let Some(pos)=e.position(host).filter(|p|cell(*p).is_some())else{travel.clear();let _=mob.stop(host);return false;};
    let Some(eye)=e.eye_position(host).filter(|p|p.iter().all(|x|x.is_finite()))else{travel.clear();let _=mob.stop(host);return false;};
    if !target.iter().all(|x|x.is_finite())||distance(pos,target)<=3.{travel.clear();let _=mob.stop(host);return false;}
    let origin=cell(pos).unwrap();let start_distance=distance(pos,target);
    let mut goals:Vec<_>=candidates(origin).filter_map(|c|{
        let at=point(c);let d=distance(at,target);
        if d<1.75||d+0.5>=start_distance||!walk_cell(host,level,eye,c,None){return None;}
        Some((d+0.25*distance(pos,at),c))
    }).collect();
    goals.sort_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let goals:Vec<_>=goals.into_iter().take(24).map(|(_,p)|p).collect();
    travel.route(host,level,eye,pos,mob,TravelKind::Follow,&goals,now,1.0,|p|{
        let d=distance(point(p),target);if d<1.25{u32::MAX}else if d>start_distance+1.{15}else{0}
    })
}

/// Only currently visible, loaded, supported destinations. A selected
/// destination remains a proposal until every actual step is checked.
/// Early warning uses only visible living mobs whose native target is Mira.
pub fn imminent(host:&dyn Host,level:LevelRef,e:EntityRef,l:LivingRef)->Option<[f64;3]>{
    #[cfg(not(mira_legacy_sdk_check))]
    {
        let pos=e.position(host)?;if !pos.iter().all(|v|v.is_finite()){return None;}
        let mut best:Option<(f64,[f64;3])>=None;let mut budget=48;
        let result=level.visit_entities_in(host,pos.map(|v|v-8.),pos.map(|v|v+8.),&mut |candidate|{
            if budget==0{return std::ops::ControlFlow::Break(());}budget-=1;
            if candidate==e{return std::ops::ControlFlow::Continue(());}
            let hostile=candidate.kind(host).and_then(|k|k.id(host)).is_some_and(|id|
                crate::defense::hostile_kind(id.as_ref())||id.as_ref()=="minecraft:creeper");
            if !hostile{return std::ops::ControlFlow::Continue(());}
            if host.mob(candidate).and_then(|m|m.target(host)).map(|t|t.entity())!=Some(e)
                ||host.living(candidate).and_then(|t|t.alive(host))!=Some(true)
                ||l.has_line_of_sight(host,candidate)!=Some(true){return std::ops::ControlFlow::Continue(());}
            if let Some(at)=candidate.position(host){
                let d=distance(pos,at);
                if d.is_finite()&&d<=8.&&best.is_none_or(|(old,_)|d<old){best=Some((d,at));}
            }
            std::ops::ControlFlow::Continue(())
        });
        if result.is_err(){return None;}best.map(|(_,p)|p)
    }
    #[cfg(mira_legacy_sdk_check)]
    {let _=(host,level,e,l);None}
}
pub fn routine_candidates(host:&dyn Host,level:LevelRef,e:EntityRef)->Vec<Cell>{
    let Some(origin)=e.position(host).and_then(cell)else{return Vec::new();};
    let Some(eye)=e.eye_position(host)else{return Vec::new();};
    candidates(origin).filter(|&p|walk_cell(host,level,eye,p,None)).collect()
}
pub fn roam(host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,mob:MobRef,goal:Cell,travel:&mut Travel,now:u64)->bool{
    let Some(pos)=e.position(host).filter(|p|cell(*p).is_some())else{return false;};
    let Some(eye)=e.eye_position(host)else{return false;};
    if cell(pos)==Some(goal){travel.clear();let _=mob.stop(host);return true;}
    if !walk_cell(host,level,eye,goal,None){travel.clear();let _=mob.stop(host);return false;}
    travel.route(host,level,eye,pos,mob,TravelKind::Roam,&[goal],now,0.85,|_|0)
}
#[cfg(test)]mod tests{
 use super::*;
  #[test]fn bounded_candidates(){assert_eq!(candidates([0;3]).count(),72);assert!(candidates([i32::MAX,0,0]).count()<72);}
  #[test]fn retreat_does_not_approach_attacker(){assert_eq!(retreat_risk([0.5,0.,0.5],Some([4.5,0.,0.5]),[1,0,0]),u32::MAX);assert_eq!(retreat_risk([0.5,0.,0.5],Some([4.5,0.,0.5]),[-1,0,0]),0);}
  #[test]fn cell_floors_coordinates_and_rejects_nonfinite(){assert_eq!(cell([1.9,-0.1,0.5]),Some([1,-1,0]));assert_eq!(cell([f64::NAN,0.,0.]),None);assert_eq!(cell([f64::INFINITY,0.,0.]),None);}
  #[test]fn point_centers_horizontally(){assert_eq!(point([2,-3,4]),[2.5,-3.,4.5]);}
  #[test]fn retreat_risk_penalizes_standing_or_approaching(){assert_eq!(retreat_risk([0.5,0.,0.5],Some([4.5,0.,0.5]),[0,0,0]),20);assert_eq!(retreat_risk([0.5,0.,0.5],None,[1,0,0]),0);}
}
