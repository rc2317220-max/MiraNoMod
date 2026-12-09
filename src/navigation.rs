//! Local planning over currently verified edges, not a global map or a chunk loader.
use std::{cmp::Reverse,collections::{BTreeMap,BTreeSet,BinaryHeap}};
pub type Cell=[i32;3];
const BUDGET:usize=120;
fn dist(a:Cell,b:Cell)->u64{a.into_iter().zip(b).map(|(x,y)|u64::from(x.abs_diff(y))).sum()}
fn near(a:Cell,b:Cell)->bool{dist(a,b)==1&&a[1]==b[1]}
fn near_height(a:Cell,b:Cell,height:bool)->bool{if !height{return near(a,b);}u64::from(a[0].abs_diff(b[0]))+u64::from(a[2].abs_diff(b[2]))==1&&a[1].abs_diff(b[1])<=1}
fn center(c:Cell)->[f64;3]{[f64::from(c[0])+0.5,f64::from(c[1]),f64::from(c[2])+0.5]}
fn gap(a:[f64;3],b:[f64;3])->f64{(a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])}
fn cell(at:[f64;3])->Option<Cell>{let at=at.map(f64::floor);at.iter().all(|v|v.is_finite()&&*v>=f64::from(i32::MIN)&&*v<=f64::from(i32::MAX)).then(||at.map(|v|v as i32))}
/// A* with a hard limit on edge observations. Each edge must be confirmed by
/// the caller. All candidate goals share one observation budget.
pub fn next(start:Cell,goal:Cell,height:bool,edge:impl FnMut(Cell,Cell)->bool,penalty:impl FnMut(Cell)->u32)->Option<Cell>{
    next_any(start,&[goal],height,edge,penalty).map(|(step,_)|step)
}
pub fn next_any(start:Cell,goals:&[Cell],height:bool,mut edge:impl FnMut(Cell,Cell)->bool,mut penalty:impl FnMut(Cell)->u32)->Option<(Cell,Cell)>{
    let goals:BTreeSet<_>=goals.iter().take(24).copied().filter(|&g|g!=start&&dist(start,g)<=14&&g[0].abs_diff(start[0])<=6&&g[2].abs_diff(start[2])<=6&&g[1].abs_diff(start[1])<=if height{2}else{0}).collect();
    if goals.is_empty(){return None;}
    let heuristic=|c:Cell|->u32{goals.iter().map(|g|{let horizontal=u64::from(c[0].abs_diff(g[0]))+u64::from(c[2].abs_diff(g[2]));(horizontal.max(u64::from(c[1].abs_diff(g[1])))*10).min(u64::from(u32::MAX)) as u32}).min().unwrap_or(0)};
    let mut queue=BinaryHeap::from([Reverse((heuristic(start),0,start))]);
    let mut best=BTreeMap::from([(start,(0u32,start))]);
    let mut queried=BTreeMap::new();
    let mut remaining=BUDGET;
    while let Some(Reverse((_,cost,p)))=queue.pop(){
        let (known,first)=best[&p];if cost!=known{continue;}
        if goals.contains(&p){return Some((first,p));}
        for [dx,dz] in [[1,0],[-1,0],[0,1],[0,-1]]{
            for dy in [0,1,-1].into_iter().take(if height{3}else{1}){
                let (Some(x),Some(y),Some(z))=(p[0].checked_add(dx),p[1].checked_add(dy),p[2].checked_add(dz))else{continue;};
                let n=[x,y,z];if x.abs_diff(start[0])>6||z.abs_diff(start[2])>6||y.abs_diff(start[1])>2{continue;}
                let surcharge=penalty(n);if surcharge==u32::MAX{continue;}
                let c=cost.saturating_add(10+if dy!=0{4}else{0}).saturating_add(surcharge);
                if best.get(&n).is_some_and(|(old,_)|*old<=c){continue;}
                let allowed=if let Some(v)=queried.get(&(p,n)){*v}else{
                    if remaining==0{continue;}remaining-=1;
                    let v=edge(p,n);queried.insert((p,n),v);v
                };
                if !allowed{continue;}
                best.insert(n,(c,if p==start{n}else{first}));queue.push(Reverse((c.saturating_add(heuristic(n)),c,n)));
            }
        }
    }
    None
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Step{pub cell:Cell,pub issue:bool}
#[derive(Debug)]struct Active{cell:Cell,goal:Cell,best:f64,last_progress:u64,accepted:bool}
#[derive(Default,Debug)]pub struct Navigator{visited:BTreeSet<Cell>,blocked:BTreeMap<Cell,u64>,active:Option<Active>,failures:u8,last_time:Option<u64>}
impl Navigator{
    /// A real arrival at a previously unvisited cell can count as progress;
    /// oscillating between two cells cannot refresh the task's deadline.
    pub fn visit(&mut self,at:[f64;3])->bool{cell(at).is_some_and(|c|self.visited.len()<80&&self.visited.insert(c))}
    pub fn rejected(&mut self,at:Cell,now:u64){
        self.failures=self.failures.saturating_add(1);self.blocked.insert(at,now.saturating_add(2_000));self.active=None;
    }
    pub fn accepted(&mut self,at:Cell){if let Some(a)=&mut self.active{if a.cell==at{a.accepted=true;}}}
    pub fn can_retry(&self)->bool{self.failures<4}
    pub fn plan(&mut self,at:[f64;3],goal:Cell,now:u64,edge:impl FnMut(Cell,Cell)->bool)->Option<Step>{self.plan_height(at,goal,now,false,edge)}
    pub fn plan_height(&mut self,at:[f64;3],goal:Cell,now:u64,height:bool,edge:impl FnMut(Cell,Cell)->bool)->Option<Step>{
        self.plan_to_any(at,&[goal],now,height,edge)
    }
    pub fn plan_to_any(&mut self,at:[f64;3],goals:&[Cell],now:u64,height:bool,edge:impl FnMut(Cell,Cell)->bool)->Option<Step>{
        self.plan_weighted(at,goals,now,height,edge,|_|0)
    }
    pub fn plan_weighted(&mut self,at:[f64;3],goals:&[Cell],now:u64,height:bool,mut edge:impl FnMut(Cell,Cell)->bool,mut risk:impl FnMut(Cell)->u32)->Option<Step>{
        let start=cell(at)?;
        if self.last_time.is_some_and(|t|now<t){self.active=None;return None;}
        self.last_time=Some(now);self.blocked.retain(|_,t|now<*t);
        if !self.can_retry(){return None;}
        if let Some(mut a)=self.active.take(){
            if a.cell!=start&&goals.iter().take(24).any(|g|*g==a.goal)&&near_height(start,a.cell,height)&&risk(a.cell)!=u32::MAX&&edge(start,a.cell){
                let d=gap(at,center(a.cell));
                if d+0.08<a.best{a.best=d;a.last_progress=now;}
                if now.saturating_sub(a.last_progress)<1_200{
                    let step=Step{cell:a.cell,issue:!a.accepted};self.active=Some(a);return Some(step);
                }
                self.rejected(a.cell,now);
            }
        }
        if !self.can_retry(){return None;}
        let (c,goal)=next_any(start,goals,height,edge,|p|{
            if self.blocked.contains_key(&p){return u32::MAX;}
            let extra=risk(p);if extra==u32::MAX{return extra;}
            extra.saturating_add(if self.visited.contains(&p){4}else{0})
        })?;
        self.active=Some(Active{cell:c,goal,best:gap(at,center(c)),last_progress:now,accepted:false});
        Some(Step{cell:c,issue:true})
    }
}
#[cfg(test)]mod tests{
 use super::*;
 fn flat(_:Cell,to:Cell)->bool{to[1]==0&&to[0]>=0&&to[0]<=3&&to[2]>=0&&to[2]<=1}
 #[test]fn multiple_goals_choose_reachable_alternative(){
    assert_eq!(next_any([0;3],&[[1,0,0],[0,0,2]],false,|_,p|p[0]==0&&p[1]==0&&p[2]>=0,|_|0),Some(([0,0,1],[0,0,2])));
 }
 #[test]fn candidate_order_preserves_accepted_path(){
    let mut n=Navigator::default();
    let a=n.plan_to_any([0.5,0.,0.5],&[[3,0,0],[3,0,1]],0,false,flat).unwrap();
    n.accepted(a.cell);
    assert_eq!(n.plan_to_any([0.6,0.,0.5],&[[3,0,1],[3,0,0]],100,false,flat),Some(Step{cell:a.cell,issue:false}));
 }
 #[test]fn candidate_budget_shared(){
    let mut n=0;let goals=[[6,2,6],[6,2,-6],[-6,2,6],[-6,2,-6]];
    let _=next_any([0;3],&goals,true,|_,_|{n+=1;true},|_|0);assert!(n<=BUDGET);
 }
 #[test]fn direct(){assert_eq!(next([0;3],[3,0,0],false,flat,|_|0),Some([1,0,0]));}
 #[test]fn avoidance(){assert_eq!(next([0;3],[3,0,0],false,flat,|p|if p==[1,0,0]{u32::MAX}else{0}),Some([0,0,1]));}
 #[test]fn higher_cost_chooses_detour(){assert_eq!(next([0;3],[3,0,0],false,flat,|p|if p==[1,0,0]{100}else{0}),Some([0,0,1]));}
 #[test]fn unknown_refused(){assert!(next([0;3],[3,0,0],false,|_,_|false,|_|0).is_none());}
 #[test]fn edge_budget(){let mut n=0;let _=next([0;3],[6,0,6],true,|_,_|{n+=1;true},|_|0);assert!(n<=BUDGET);}
 #[test]fn height_only_when_enabled(){assert!(next([0;3],[1,1,0],false,|_,_|true,|_|0).is_none());assert_eq!(next([0;3],[1,1,0],true,|_,p|p==[1,1,0],|_|0),Some([1,1,0]));}
 #[test]fn vertical_edge_must_be_verified(){assert!(next([0;3],[1,1,0],true,|_,p|p[1]==0,|_|0).is_none());}
 #[test]fn overflow_bounds(){assert!(next([i32::MAX,0,0],[i32::MIN,0,0],true,|_,_|true,|_|0).is_none());}
 #[test]fn navigator_height_revalidates(){
    let mut n=Navigator::default();let a=n.plan_height([0.5,0.,0.5],[1,1,0],0,true,|_,p|p==[1,1,0]).unwrap();
    assert_eq!(a.cell,[1,1,0]);n.accepted(a.cell);
    assert!(!n.plan_height([0.6,0.,0.5],[1,1,0],100,true,|_,p|p==[1,1,0]).unwrap().issue);
    assert_eq!(n.plan_height([0.6,0.,0.5],[1,1,0],150,true,|_,_|false),None);
 }
 #[test]fn rejected_route_changes(){let mut n=Navigator::default();let a=n.plan([0.5,0.,0.5],[3,0,0],0,flat).unwrap();n.rejected(a.cell,1);assert_eq!(n.plan([0.5,0.,0.5],[3,0,0],2,flat).unwrap().cell,[0,0,1]);}
 #[test]fn rejected_waypoint_retains_goal_with_alternate_path(){
    let mut n=Navigator::default();
    let goal=[3,0,0];
    let first=n.plan([0.5,0.,0.5],goal,0,flat).unwrap();
    assert_eq!(first.cell,[1,0,0]);
    n.rejected(first.cell,1);
    assert!(n.can_retry());
    let second=n.plan([0.5,0.,0.5],goal,100,flat).unwrap();
    assert_eq!(second,Step{cell:[0,0,1],issue:true});
    n.accepted(second.cell);
    assert_eq!(n.plan([0.5,0.,0.6],goal,200,flat),Some(Step{cell:second.cell,issue:false}));
 }
 #[test]fn no_reissue_until_needed(){let mut n=Navigator::default();let a=n.plan([0.5,0.,0.5],[3,0,0],0,flat).unwrap();n.accepted(a.cell);assert!(!n.plan([0.6,0.,0.5],[3,0,0],500,flat).unwrap().issue);}
 #[test]fn stall_tries_another_route(){let mut n=Navigator::default();let a=n.plan([0.5,0.,0.5],[3,0,0],0,flat).unwrap();n.accepted(a.cell);let b=n.plan([0.5,0.,0.5],[3,0,0],1200,flat).unwrap();assert_ne!(a.cell,b.cell);}
 #[test]fn progress_renews_waypoint(){let mut n=Navigator::default();let a=n.plan([0.5,0.,0.5],[3,0,0],0,flat).unwrap();n.accepted(a.cell);let b=n.plan([0.8,0.,0.5],[3,0,0],1100,flat).unwrap();assert_eq!(a.cell,b.cell);assert_eq!(n.plan([0.8,0.,0.5],[3,0,0],2000,flat).unwrap().cell,a.cell);}
 #[test]fn fresh_observation_required(){let mut n=Navigator::default();let a=n.plan([0.5,0.,0.5],[3,0,0],0,flat).unwrap();n.accepted(a.cell);assert_ne!(n.plan([0.5,0.,0.5],[3,0,0],10,|from,to|flat(from,to)&&to!=a.cell).unwrap().cell,a.cell);}
 #[test]fn bounded_failures(){let mut n=Navigator::default();for i in 0..4{n.rejected([i,0,0],0);}assert!(!n.can_retry());assert!(n.plan([0.5,0.,0.5],[3,0,0],10000,flat).is_none());}
 #[test]fn oscillation_no_false_progress(){let mut n=Navigator::default();assert!(n.visit([0.5,0.,0.5]));assert!(n.visit([1.5,0.,0.5]));assert!(!n.visit([0.5,0.,0.5]));assert!(!n.visit([f64::NAN,0.,0.]));}
 #[test]fn bounded_exhaustive_small_maps(){
    // Compare with an independent shortest-path reference on every 4x3 map
    // where endpoints are open. Budget suffices for these small graphs.
    use std::collections::VecDeque;
    let start=[0,0,0];let goal=[3,0,2];
    for mask in 0u32..(1<<10){
        let allowed=|p:Cell|p[1]==0&&(0..4).contains(&p[0])&&(0..3).contains(&p[2])&&{
            let i=p[2]*4+p[0];i==0||i==11||mask&(1<<(i-1))==0
        };
        let shortest=|origin:Cell|{
            let mut q=VecDeque::from([(origin,0)]);let mut seen=BTreeSet::from([origin]);
            while let Some((p,d))=q.pop_front(){if p==goal{return Some(d);}
                for [dx,dz] in [[1,0],[-1,0],[0,1],[0,-1]]{let n=[p[0]+dx,0,p[2]+dz];if allowed(n)&&seen.insert(n){q.push_back((n,d+1));}}
            }None
        };
        let step=next(start,goal,false,|_,p|allowed(p),|_|0);
        match (shortest(start),step){(None,None)=>{},(Some(d),Some(p))=>{assert!(near(start,p)&&allowed(p));assert_eq!(shortest(p),Some(d-1));},_=>panic!("map {mask} disagrees with reference")}
    }
 }
 #[test]fn time_rewind_refused(){let mut n=Navigator::default();assert!(n.plan([0.5,0.,0.5],[3,0,0],100,flat).is_some());assert!(n.plan([0.5,0.,0.5],[3,0,0],99,flat).is_none());}
}

#[cfg(test)]mod weighted_tests{
 use super::*;
  #[test]fn risk_revalidates_accepted_step(){
     let mut n=Navigator::default();let open=|_:Cell,p:Cell|p[1]==0;
     let a=n.plan_weighted([0.5,0.,0.5],&[[2,0,0]],0,false,open,|_|0).unwrap();
     n.accepted(a.cell);
     let b=n.plan_weighted([0.5,0.,0.5],&[[2,0,0]],1,false,open,|p|if p==a.cell{u32::MAX}else{0}).unwrap();
     assert_ne!(a.cell,b.cell);
  }
  #[test]fn navigator_blocks_rejected_cells(){
      let mut n=Navigator::default();let open=|_:Cell,p:Cell|p[1]==0;
      let a=n.plan([0.5,0.,0.5],[3,0,0],0,open).unwrap();
      n.rejected(a.cell,0);
      let b=n.plan([0.5,0.,0.5],[3,0,0],1,open).unwrap();
      assert_ne!(a.cell,b.cell);
  }
  #[test]fn navigator_respects_horizontal_budget(){
      let mut n=0;let goals=[[6,0,6],[6,0,-6],[-6,0,6],[-6,0,-6]];
      let _=next_any([0;3],&goals,false,|_,_|{n+=1;true},|_|0);assert!(n<=BUDGET);
  }
  #[test]fn navigator_visit_tracks_unique_cells(){
      let mut n=Navigator::default();
      assert!(n.visit([0.5,0.,0.5]));
      assert!(n.visit([1.5,0.,0.5]));
      assert!(!n.visit([0.5,0.,0.5]));
      assert!(n.visit([2.5,0.,0.5]));
      assert!(!n.visit([f64::NAN,0.,0.5]));
  }
  #[test]fn navigator_visit_is_bounded(){
      let mut n=Navigator::default();
      for i in 0..80{assert!(n.visit([f64::from(i)+0.5,0.,0.5]));}
      assert!(!n.visit([200.5,0.,0.5]));
  }
}
