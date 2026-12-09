//! R05: bounded resource jobs. Decisions are pure; only receipts can finish a job.
use crate::construction::Material;
use std::collections::{BTreeMap,VecDeque};
pub type Cell=[i32;3];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Request { Collect(Material), Mine(MineKind,u32), Status, Cancel }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MineKind{Wood,Stone,Dirt}
impl MineKind{
    pub fn label(self)->&'static str{match self{Self::Wood=>"troncos de carvalho",Self::Stone=>"blocos de pedra",Self::Dirt=>"blocos de terra"}}
    pub fn drop_id(self)->&'static str{match self{Self::Wood=>"minecraft:oak_log",Self::Stone=>"minecraft:cobblestone",Self::Dirt=>"minecraft:dirt"}}
    pub fn supply_source(self,id:&str)->bool{match self{Self::Wood=>id=="minecraft:oak_log",Self::Stone=>id=="minecraft:stone",Self::Dirt=>self.matches(id)}}
    pub fn matches(self,id:&str)->bool{match self{Self::Wood=>id=="minecraft:oak_log",Self::Stone=>matches!(id,"minecraft:stone"|"minecraft:cobblestone"),Self::Dirt=>matches!(id,"minecraft:dirt"|"minecraft:grass_block")}}
    pub fn tool(self,id:Option<&str>)->bool{match (self,id){
        (Self::Wood|Self::Dirt,None)=>true,
        (Self::Dirt,Some(id))=>crate::handover_contract::tool(id)&&id.ends_with("_shovel"),
        (Self::Wood,Some(id))=>crate::handover_contract::tool(id)&&id.ends_with("_axe"),
        (Self::Stone,Some(id))=>crate::handover_contract::tool(id)&&id.ends_with("_pickaxe"),
        _=>false
    }}
    /// Ground excavation may target one block below the feet, never the actual support.
    pub fn minimum_y(self,feet:i32)->i32{if self==Self::Dirt{feet.saturating_sub(1)}else{feet}}
}
/// A construction's resource acquisition is an explicit, bounded subgoal.
/// The quantities are computed from missing *usable* blocks, not number of
/// break attempts or arbitrary drops.
pub const PROJECT_HARVEST_LIMIT:u32=128;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Supply{Ready,CraftPlanks(u32),Gather(MineKind,u32),NoPermission(MineKind,u32),Budget(MineKind,u32),Unknown}
pub fn supply(kind:Material,missing:u32,logs:Option<u32>,permitted:bool,remaining:u32)->Supply{
    if missing==0{return Supply::Ready;}
    let (raw,need)=match kind{
        Material::Oak=>{
            let Some(logs)=logs else{return Supply::Unknown;};
            let need=missing.div_ceil(4).saturating_sub(logs);
            if need==0{return Supply::CraftPlanks(missing);}
            (MineKind::Wood,need)
        }
        Material::Cobble=>(MineKind::Stone,missing)
    };
    if !permitted{return Supply::NoPermission(raw,need);}
    if need>remaining.min(PROJECT_HARVEST_LIMIT){return Supply::Budget(raw,need);}
    Supply::Gather(raw,need.min(16))
}
/// Prefer a tool already carried over spending resources on a new one.
/// Gold is deliberately ranked below wood for sustained work.
pub fn tool_priority(kind:MineKind,id:&str)->Option<u8>{
    if !kind.tool(Some(id)){return None;}
    let (tier,_)=id.strip_prefix("minecraft:")?.split_once('_')?;
    Some(match tier{"netherite"=>6,"diamond"=>5,"iron"=>4,"stone"=>3,"wooden"=>2,"golden"=>1,_=>return None})
}
/// Failed approaches or changed, unissued targets may be replaced. Never retry
/// a target whose irreversible operation has an unknown result.
#[derive(Default,Debug)]
pub struct Alternatives{rejected:std::collections::BTreeSet<Cell>}
impl Alternatives{
    pub const LIMIT:usize=8;
    pub fn contains(&self,cell:Cell)->bool{self.rejected.contains(&cell)}
    pub fn reject(&mut self,cell:Cell)->bool{
        if self.rejected.len()>=Self::LIMIT{return false;}
        self.rejected.insert(cell)
    }
}
/// Mob work model, not a player destroy_progress hook: deliberately no
/// efficiency, haste or airborne boost. Reject unknown hardness and tool speed.
pub fn mob_dig_fraction(hardness:f32,speed:f32)->Option<f32>{
    if !hardness.is_finite()||!speed.is_finite()||hardness<=0.||speed<=0.{return None;}
    let fraction=speed/hardness/30.;
    (fraction.is_finite()&&fraction>0.).then_some(fraction.min(1.))
}
pub fn parse_mine(s:&str)->Option<Request>{
    let rest=s.strip_prefix("minere ").or_else(||s.strip_prefix("corte ")).or_else(||s.strip_prefix("extraia ")).or_else(||s.strip_prefix("colete ")).or_else(||s.strip_prefix("recolha ")).or_else(||s.strip_prefix("cave ")).or_else(||s.strip_prefix("pegue "))?;
    if rest=="terra"||rest=="um pouco de terra"{return Some(Request::Mine(MineKind::Dirt,1));}
    for (i,_) in rest.match_indices(' '){
        let kind=match &rest[i+1..]{
            "troncos de carvalho"|"tronco de carvalho"=>MineKind::Wood,
            "blocos de pedra"|"bloco de pedra"=>MineKind::Stone,
            "terra"|"blocos de terra"|"bloco de terra"=>MineKind::Dirt,
            _=>continue
        };
        let count=crate::language::number(&rest[..i])?;
        return (1..=16).contains(&count).then_some(Request::Mine(kind,count));
    }
    None
}
pub fn parse(s:&str)->Option<Request>{
    if let Some(request)=parse_mine(s){return Some(request);}
    Some(match s {
        "pegue as tábuas que joguei no chão"|"recolha as tábuas que joguei no chão"=>Request::Collect(Material::Oak),
        "pegue o pedregulho que joguei no chão"|"recolha o pedregulho que joguei no chão"=>Request::Collect(Material::Cobble),
        "como está a tarefa"|"como vai a tarefa"=>Request::Status,
        "pare a tarefa"|"cancele a tarefa"=>Request::Cancel,
        _=>return None,
    })
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State{Approach,Issued,Complete,Stopped,Uncertain}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Decision{Navigate,Collect,Stop,Wait,Done}
#[derive(Clone,Copy,Debug)]
pub struct Facts{pub now:u64,pub authorized:bool,pub safe:bool,pub target_same:bool,pub in_reach:bool,pub route:bool,pub distance:f64}
#[derive(Debug)]
pub struct Job{pub state:State, deadline:u64, best:f64, last_progress:u64}
impl Job{
    pub fn new(now:u64)->Self{Self{state:State::Approach,deadline:now.saturating_add(15_000),best:f64::INFINITY,last_progress:now}}
    pub fn note_progress(&mut self,now:u64){if self.state==State::Approach&&now>=self.last_progress{self.last_progress=now;}}
    pub fn expired(&self,now:u64)->bool{now>=self.deadline}
    pub fn receipt_timeout(&self,now:u64)->bool{self.state==State::Issued&&now>=self.deadline.saturating_add(5_000)}
    pub fn step(&mut self,f:Facts)->Decision{
        match self.state{State::Complete=>return Decision::Done,State::Issued|State::Uncertain=>return Decision::Wait,State::Stopped=>return Decision::Stop,State::Approach=>{}}
        if !f.authorized||!f.safe||!f.target_same||f.now>=self.deadline||!f.distance.is_finite()||f.distance<0.||f.distance>8.{self.state=State::Stopped;return Decision::Stop;}
        if f.in_reach {self.state=State::Issued;return Decision::Collect;}
        if f.distance+0.10<self.best{self.best=f.distance;self.last_progress=f.now;}
        if !f.route||f.now.saturating_sub(self.last_progress)>=3_000{self.state=State::Stopped;return Decision::Stop;}
        Decision::Navigate
    }
    pub fn receipt(&mut self,committed:bool,source_empty:bool,destination_exact:bool){
        if self.state!=State::Issued{return;}
        self.state=if committed&&source_empty&&destination_exact{State::Complete}else{State::Uncertain};
    }
}
/// BFS over observed, flat, four-connected safe cells. No unknown is traversed.
/// Return only a next waypoint, not a permission to modify blocks.
pub fn next_step(start:Cell,goal:Cell,mut safe:impl FnMut(Cell)->bool)->Option<Cell>{
    if start[1]!=goal[1]||start==goal||u64::from(start[0].abs_diff(goal[0]))+u64::from(start[2].abs_diff(goal[2]))>12{return None;}
    let mut q=VecDeque::from([start]);
    let mut visited=BTreeMap::from([(start,None)]);
    let mut budget=80;
    while let Some(p)=q.pop_front(){
        for [dx,dz] in [[1,0],[-1,0],[0,1],[0,-1]]{
            let (Some(x),Some(z))=(p[0].checked_add(dx),p[2].checked_add(dz))else{continue;};let n=[x,p[1],z];
            if visited.contains_key(&n)||x.abs_diff(start[0])>6||z.abs_diff(start[2])>6{continue;}
            if budget==0{return None;}budget-=1;
            let allowed=safe(n);
            if !allowed{visited.insert(n,None);continue;}
            let first=if p==start{n}else{visited[&p]?};
            if n==goal{return Some(first);}
            visited.insert(n,Some(first));q.push_back(n);
        }
    }
    None
}
/// Native destroy-progress accumulation. Missing tick, changed block/tool, or danger resets.
/// A ready decision is not a break: the future native executor still needs an atomic handoff.
#[derive(Default,Debug)]
pub struct Dig{key:Option<u128>,last:Option<u64>,progress:f64,issued:bool}
impl Dig{
    pub fn progress(&self)->f64{self.progress}
    pub fn tick(&mut self,key:u128,tick:u64,fraction:f32,safe:bool)->bool{
        if self.issued{return false;}
        if key==0||!safe||!fraction.is_finite()||fraction<=0.{*self=Self::default();return false;}
        if self.key!=Some(key)||self.last.is_none_or(|t|t.checked_add(1)!=Some(tick)){self.progress=0.;}
        self.key=Some(key);self.last=Some(tick);self.progress=(self.progress+f64::from(fraction.min(1.))).min(1.);
        if self.progress>=1.{self.issued=true;true}else{false}
    }
}
#[cfg(test)]mod tests{
 use super::*;
 fn f(now:u64,d:f64)->Facts{Facts{now,authorized:true,safe:true,target_same:true,in_reach:d<=1.,route:true,distance:d}}
 #[test]fn project_supply_uses_owned_stock_and_explicit_permission(){
     use Supply::*;
     assert_eq!(supply(Material::Oak,0,None,false,0),Ready);
     assert_eq!(supply(Material::Oak,33,Some(9),false,0),CraftPlanks(33));
     assert_eq!(supply(Material::Oak,33,Some(4),false,128),NoPermission(MineKind::Wood,5));
     assert_eq!(supply(Material::Oak,33,Some(4),true,128),Gather(MineKind::Wood,5));
     assert_eq!(supply(Material::Oak,33,None,true,128),Unknown);
     assert_eq!(supply(Material::Cobble,32,None,true,32),Gather(MineKind::Stone,16));
     assert_eq!(supply(Material::Cobble,33,None,true,32),Budget(MineKind::Stone,33));
     assert_eq!(supply(Material::Cobble,129,None,true,u32::MAX),Budget(MineKind::Stone,129));
     assert_eq!(supply(Material::Cobble,1,None,false,0),NoPermission(MineKind::Stone,1));
 }
 #[test]fn project_supply_batches_converge(){
     for missing in 1u32..=418 {
         let mut logs=0;let mut budget=PROJECT_HARVEST_LIMIT;
         loop{
             match supply(Material::Oak,missing,Some(logs),true,budget){
                 Supply::Gather(MineKind::Wood,n)=>{assert!((1..=16).contains(&n));logs+=n;budget-=n;}
                 Supply::CraftPlanks(n)=>{assert_eq!(n,missing);assert_eq!(logs,missing.div_ceil(4));break;}
                 other=>panic!("unexpected {other:?}"),
             }
         }
     }
 }
 #[test]fn mining_tool_order(){
     assert!(tool_priority(MineKind::Stone,"minecraft:iron_pickaxe")>tool_priority(MineKind::Stone,"minecraft:wooden_pickaxe"));
     assert_eq!(tool_priority(MineKind::Stone,"minecraft:diamond_axe"),None);
     assert_eq!(tool_priority(MineKind::Wood,"mod:diamond_axe"),None);
     assert!(tool_priority(MineKind::Wood,"minecraft:stone_axe")>tool_priority(MineKind::Wood,"minecraft:golden_axe"));
 }
 #[test]fn alternatives_are_bounded_and_unique(){
     let mut a=Alternatives::default();
     for x in 0..Alternatives::LIMIT{assert!(a.reject([x as i32,0,0]));assert!(a.contains([x as i32,0,0]));}
     assert!(!a.reject([20,0,0]));assert!(!a.contains([20,0,0]));
 }
 #[test]fn natural_requests(){assert_eq!(parse("pegue as tábuas que joguei no chão"),Some(Request::Collect(Material::Oak)));assert_eq!(parse("pegue as tábuas do baú"),None);assert_eq!(parse("não pegue as tábuas que joguei no chão"),None);}
 #[test]fn approach_then_receipt(){let mut j=Job::new(0);assert_eq!(j.step(f(0,5.)),Decision::Navigate);assert_eq!(j.step(f(500,2.)),Decision::Navigate);assert_eq!(j.step(f(1000,0.8)),Decision::Collect);assert_eq!(j.step(f(1100,0.8)),Decision::Wait);j.receipt(true,true,true);assert_eq!(j.step(f(1200,0.8)),Decision::Done);}
 #[test]fn uncertain_never_retries(){let mut j=Job::new(0);j.step(f(0,0.));j.receipt(true,false,true);assert_eq!(j.state,State::Uncertain);assert_eq!(j.step(f(20,0.)),Decision::Wait);}
 #[test]fn receipt_timeout_does_not_enable_retry(){let mut j=Job::new(0);assert_eq!(j.step(f(0,0.)),Decision::Collect);assert!(!j.receipt_timeout(19999));assert!(j.receipt_timeout(20000));assert_eq!(j.step(f(20000,0.)),Decision::Wait);}
 #[test]fn no_early_receipt(){let mut j=Job::new(0);j.receipt(true,true,true);assert_eq!(j.state,State::Approach);}
 #[test]fn expire_without_body(){let j=Job::new(1000);assert!(!j.expired(15999));assert!(j.expired(16000));}
 #[test]fn expire(){let mut j=Job::new(0);assert_eq!(j.step(f(15000,0.)),Decision::Stop);}
 #[test]fn danger(){let mut j=Job::new(0);assert_eq!(j.step(Facts{safe:false,..f(0,0.)}),Decision::Stop);}
 #[test]fn unauthorized(){let mut j=Job::new(0);assert_eq!(j.step(Facts{authorized:false,..f(0,0.)}),Decision::Stop);}
 #[test]fn changed_target(){let mut j=Job::new(0);assert_eq!(j.step(Facts{target_same:false,..f(0,0.)}),Decision::Stop);}
 #[test]fn stuck(){let mut j=Job::new(0);j.step(f(0,5.));assert_eq!(j.step(f(3000,5.)),Decision::Stop);}
 #[test]fn progress_extends_stuck_timer(){let mut j=Job::new(0);j.step(f(0,5.));assert_eq!(j.step(f(2999,4.)),Decision::Navigate);assert_eq!(j.step(f(3000,4.)),Decision::Navigate);}
 #[test]fn detour_progress_extends_timer(){let mut j=Job::new(0);j.step(f(0,5.));j.note_progress(2500);assert_eq!(j.step(f(3000,5.5)),Decision::Navigate);assert_eq!(j.step(f(5500,5.5)),Decision::Stop);}
 #[test]fn unreachable(){let mut j=Job::new(0);assert_eq!(j.step(Facts{route:false,..f(0,2.)}),Decision::Stop);}
 #[test]fn nonfinite(){let mut j=Job::new(0);assert_eq!(j.step(f(0,f64::NAN)),Decision::Stop);}
 #[test]fn route_straight(){assert_eq!(next_step([0,0,0],[2,0,0],|p|p[2]==0),Some([1,0,0]));}
 #[test]fn route_detour(){assert_eq!(next_step([0,0,0],[2,0,0],|p|p[2]>=0&&p[2]<=1&&p!=[1,0,0]),Some([0,0,1]));}
 #[test]fn route_unknown(){assert_eq!(next_step([0,0,0],[2,0,0],|_|false),None);}
 #[test]fn route_not_vertical(){assert_eq!(next_step([0,0,0],[0,1,0],|_|true),None);}
 #[test]fn extreme_coordinates(){assert_eq!(next_step([i32::MIN,0,i32::MIN],[i32::MAX,0,i32::MAX],|_|true),None);}
 #[test]fn route_budget(){let mut calls=0;let _=next_step([0,0,0],[6,0,6],|_|{calls+=1;true});assert!(calls<=80);}
 #[test]fn mining_requests_and_tools(){
    assert_eq!(parse("minere oito blocos de pedra"),Some(Request::Mine(MineKind::Stone,8)));
    assert_eq!(parse("corte um tronco de carvalho"),Some(Request::Mine(MineKind::Wood,1)));
    for s in ["minere 17 blocos de pedra","minere 0 blocos de pedra","não minere um bloco de pedra","minere 2 diamantes","minere 2 blocos de pedra e destrua a casa"]{assert_eq!(parse(s),None);}
    assert!(MineKind::Wood.tool(None));assert!(MineKind::Wood.tool(Some("minecraft:wooden_axe")));
    assert!(!MineKind::Stone.tool(None));assert!(!MineKind::Stone.tool(Some("minecraft:iron_axe")));
    assert!(MineKind::Stone.tool(Some("minecraft:stone_pickaxe")));
 }
 #[test]fn dirt_requests_and_tools(){
    assert_eq!(parse("colete 5 blocos de terra"),Some(Request::Mine(MineKind::Dirt,5)));
    assert_eq!(parse("pegue terra"),Some(Request::Mine(MineKind::Dirt,1)));
    assert_eq!(parse("não cave terra"),None);
    assert_eq!(parse("colete 17 terras"),None);
    assert!(MineKind::Dirt.tool(None));assert!(MineKind::Dirt.tool(Some("minecraft:iron_shovel")));
    assert!(!MineKind::Dirt.tool(Some("minecraft:iron_pickaxe")));
    assert!(MineKind::Dirt.matches("minecraft:grass_block"));assert!(!MineKind::Dirt.matches("minecraft:farmland"));
    assert_eq!(MineKind::Dirt.minimum_y(64),63);assert_eq!(MineKind::Stone.minimum_y(64),64);
 }
 #[test]fn mob_speed_is_bounded(){
    assert!((mob_dig_fraction(1.5,4.).unwrap()-4./45.).abs()<0.0001);
    assert_eq!(mob_dig_fraction(1.,1000.),Some(1.));
    for (h,s) in [(-1.,4.),(0.,4.),(f32::NAN,1.),(1.,f32::INFINITY),(1.,0.)]{assert_eq!(mob_dig_fraction(h,s),None);}
 }
 #[test]fn dig_waits(){let mut d=Dig::default();for t in 0..3{assert!(!d.tick(1,t,0.25,true));}assert!(d.tick(1,3,0.25,true));assert!(!d.tick(1,4,1.,true));}
 #[test]fn dig_resets_gap(){let mut d=Dig::default();d.tick(1,0,0.5,true);assert!(!d.tick(1,2,0.5,true));assert!(d.tick(1,3,0.5,true));}
 #[test]fn dig_changed_tool_or_block(){let mut d=Dig::default();d.tick(1,0,0.5,true);assert!(!d.tick(2,1,0.5,true));assert!(d.tick(2,2,0.5,true));}
 #[test]fn dig_danger(){let mut d=Dig::default();d.tick(1,0,0.5,true);assert!(!d.tick(1,1,1.,false));assert!(!d.tick(1,2,0.5,true));}
  #[test]fn dig_invalid_speed(){let mut d=Dig::default();assert!(!d.tick(1,0,f32::NAN,true));assert!(!d.tick(1,1,0.,true));}
  #[test]fn supply_handles_missing_logs_unknown(){
      assert_eq!(supply(Material::Oak,10,None,true,128),Supply::Unknown);
  }
  #[test]fn supply_budget_exceeds_harvest_limit(){
      assert_eq!(supply(Material::Oak,516,Some(0),true,128),Supply::Budget(MineKind::Wood,129));
  }
  #[test]fn supply_no_permission_for_cobble(){
      assert_eq!(supply(Material::Cobble,5,None,false,128),Supply::NoPermission(MineKind::Stone,5));
  }
  #[test]fn job_step_requires_authorization_and_safety(){
      let mut j=Job::new(100);
      assert_eq!(j.step(Facts{now:100,authorized:false,safe:true,target_same:true,in_reach:true,route:true,distance:0.5}),Decision::Stop);
      assert_eq!(j.step(Facts{now:100,authorized:true,safe:false,target_same:true,in_reach:true,route:true,distance:0.5}),Decision::Stop);
  }
  #[test]fn job_receipt_only_from_issued_state(){
      let mut j=Job::new(0);
      j.receipt(true,true,true);
      assert_eq!(j.state,State::Approach);
      j.step(f(0,0.8));
      j.receipt(true,true,true);
      assert_eq!(j.state,State::Complete);
  }
  #[test]fn alternatives_reject_limit_enforced(){
      let mut a=Alternatives::default();
      for i in 0..Alternatives::LIMIT{
          assert!(a.reject([i as i32,0,0]));
      }
      assert!(!a.reject([99,0,0]));
      assert_eq!(a.rejected.len(),Alternatives::LIMIT);
  }
  #[test]fn next_step_respects_height_constraint(){
      assert_eq!(next_step([0,0,0],[0,1,0],|_|true),None);
      assert_eq!(next_step([0,0,0],[0,0,1],|_|false),None);
      assert_eq!(next_step([0,0,0],[0,0,1],|_|true),Some([0,0,1]));
  }
}
