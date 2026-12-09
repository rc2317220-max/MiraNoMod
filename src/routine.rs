//! Local autonomous life cycle. Goals are proposals; the perception adapter
//! must still verify each step. No resource mutation, chunk loading or teleport.
use std::collections::VecDeque;
pub type Cell=[i32;3];
const RADIUS:u64=14;
const MAX_VISITED:usize=48;
const MAX_REJECTED:usize=16;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Action{Observe(u8),Roam(Cell),Return(Cell),Rest}
impl Action{
    pub fn label(self)->&'static str{match self{
        Self::Observe(_)=>"observando o ambiente",
        Self::Roam(_)=>"explorando os arredores",
        Self::Return(_)=>"retornando à área de referência",
        Self::Rest=>"descansando e mantendo vigilância",
    }}
}
#[derive(Debug,Default)]
pub struct Routine{
    home:Option<Cell>,active:Option<(Action,u64)>,last_tick:Option<u64>,
    visited:VecDeque<Cell>,rejected:VecDeque<(Cell,u64)>,look:u8,
    trips:u8,next_scan:u64,paused:bool,
    /// Learned reachability per compass sector around home: (reached, failed), decayed.
    sectors:[(u8,u8);8],
}
/// Eight compass sectors around `home`; None at home itself.
fn sector(home:Cell,p:Cell)->Option<usize>{
    let (dx,dz)=(i64::from(p[0])-i64::from(home[0]),i64::from(p[2])-i64::from(home[2]));
    if dx==0&&dz==0{return None;}
    // Octant from signs and the 2.414 (tan 67.5°) ratio, without floating point.
    let (ax,az)=(dx.abs()*1000,dz.abs()*1000);
    let axis=if ax>az*2414/1000{0}else if az>ax*2414/1000{2}else{1};
    Some(match (dx>=0,dz>=0,axis){
        (true,_,0)=>0,(true,true,1)=>1,(_,true,2)=>2,(false,true,1)=>3,
        (false,_,0)=>4,(false,false,1)=>5,(_,false,2)=>6,(true,false,1)=>7,_=>0,
    })
}
fn distance(a:Cell,b:Cell)->u64{a.iter().zip(b).map(|(x,y)|u64::from(x.abs_diff(y))).sum()}
fn remember<T:PartialEq>(v:&mut VecDeque<T>,value:T,cap:usize){
    if let Some(i)=v.iter().position(|x|*x==value){v.remove(i);}
    if v.len()>=cap{v.pop_front();}
    v.push_back(value);
}
impl Routine{
    pub fn clear(&mut self){*self=Self::default();}
    pub fn interrupt(&mut self){
        self.active=None;self.paused=true;
    }
    pub fn activity(&self)->Option<Action>{self.active.map(|(a,_)|a)}
    pub fn scan_due(&mut self,now:u64)->bool{
        if now<self.next_scan{return false;}
        self.next_scan=now.saturating_add(160);true
    }
    fn learn(&mut self,goal:Cell,reached:bool){
        let Some(home)=self.home else{return;};
        let Some(i)=sector(home,goal)else{return;};
        let (ok,bad)=&mut self.sectors[i];
        if reached{*ok=ok.saturating_add(1);}else{*bad=bad.saturating_add(1);}
        if *ok>=8||*bad>=8{*ok/=2;*bad/=2;}
    }
    /// 0 = no evidence against the sector, 2 = it mostly fails.
    fn penalty(&self,p:Cell)->u8{
        let Some(i)=self.home.and_then(|h|sector(h,p))else{return 0;};
        let (ok,bad)=self.sectors[i];
        if bad>=2&&bad>ok.saturating_mul(2){2}else if bad>ok{1}else{0}
    }
    pub fn failed(&mut self,goal:Cell,now:u64){
        self.learn(goal,false);
        self.rejected.retain(|(p,t)|*p!=goal&&*t>now);
        remember(&mut self.rejected,(goal,now.saturating_add(200)),MAX_REJECTED);
        self.active=Some((Action::Rest,now.saturating_add(30)));
    }
    fn hold(&mut self,a:Action,until:u64)->Action{self.active=Some((a,until));a}
    pub fn decide(&mut self,now:u64,pos:Cell,hp:f32,options:impl FnOnce()->Vec<Cell>)->Action{
        if self.last_tick.is_some_and(|t|now<t){self.clear();}
        self.last_tick=Some(now);
        self.rejected.retain(|(_,t)|*t>now);
        let home=*self.home.get_or_insert(pos);
        if self.visited.back()!=Some(&pos){remember(&mut self.visited,pos,MAX_VISITED);}
        if !hp.is_finite()||hp<0.65{
            self.paused=true;return self.hold(Action::Rest,now.saturating_add(80));
        }
        if self.paused{
            self.paused=false;self.active=None;
            // Reorient after work or danger, before undertaking another trip.
            let i=self.look;self.look=(i+1)%4;
            return self.hold(Action::Observe(i),now.saturating_add(40));
        }
        let returning=distance(pos,home)>RADIUS;
        if let Some((a,until))=self.active{
            match a{
                Action::Roam(goal)|Action::Return(goal) if pos==goal=>{
                    if matches!(a,Action::Roam(_)){self.learn(goal,true);}
                    self.trips=self.trips.saturating_add(1);
                    let i=self.look;self.look=(i+1)%4;
                    return self.hold(Action::Observe(i),now.saturating_add(40));
                }
                Action::Roam(goal)|Action::Return(goal) if now>=until=>{
                    self.failed(goal,now);return Action::Rest;
                }
                Action::Roam(_) if returning=>{},
                _ if now<until=>return a,
                _=>{}
            }
        }
        if self.active.is_none(){
            let i=self.look;self.look=(i+1)%4;
            return self.hold(Action::Observe(i),now.saturating_add(40));
        }
        if self.trips>=3&&!returning{
            self.trips=0;return self.hold(Action::Rest,now.saturating_add(100));
        }
        let current_distance=distance(pos,home);
        let mut candidates=options();
        candidates.retain(|p|{
            let d=distance(pos,*p);let h=distance(home,*p);
            // A narrow corridor may offer only one verified inward step.
            // Keep the minimum exploration distance, but allow adjacent return.
            ((if returning{1}else{2})..=9).contains(&d)&&p[1].abs_diff(pos[1])<=1
                &&!self.rejected.iter().any(|(r,_)|r==p)
                &&if returning{h<current_distance}else{h<=RADIUS}
        });
        candidates.sort_by_key(|p|{
            let h=distance(home,*p);
            let visits=self.visited.iter().rev().position(|v|v==p).map_or(0,|i|MAX_VISITED-i);
            (if returning{h}else{0},if returning{0}else{self.penalty(*p)},visits,distance(pos,*p),*p)
        });
        let Some(goal)=candidates.first().copied()else{
            let i=self.look;self.look=(i+1)%4;
            return self.hold(Action::Observe(i),now.saturating_add(60));
        };
        self.hold(if returning{Action::Return(goal)}else{Action::Roam(goal)},now.saturating_add(140))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn autonomous_not_idle_forever(){
        let mut r=Routine::default();assert_eq!(r.decide(0,[0;3],1.,Vec::new),Action::Observe(0));
        assert_eq!(r.decide(40,[0;3],1.,||vec![[3,0,0]]),Action::Roam([3,0,0]));
        assert_eq!(r.decide(50,[1,0,0],1.,||panic!("must keep goal")),Action::Roam([3,0,0]));
        assert_eq!(r.decide(60,[3,0,0],1.,Vec::new),Action::Observe(1));
    }
    #[test]fn injury_and_interrupt(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        assert_eq!(r.decide(40,[0;3],0.5,||panic!()),Action::Rest);
        assert!(matches!(r.decide(41,[0;3],1.,Vec::new),Action::Observe(_)));
        r.interrupt();assert!(matches!(r.decide(42,[0;3],1.,Vec::new),Action::Observe(_)));
    }
    #[test]fn failed_goal_is_temporarily_excluded(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        r.decide(40,[0;3],1.,||vec![[3,0,0]]);r.failed([3,0,0],41);
        assert_eq!(r.decide(71,[0;3],1.,||vec![[3,0,0],[-3,0,0]]),Action::Roam([-3,0,0]));
    }
    #[test]fn return_can_use_single_adjacent_inward_step(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        assert_eq!(r.decide(40,[15,0,0],1.,||vec![[16,0,0],[14,0,0]]),Action::Return([14,0,0]));
    }
    #[test]fn exploration_still_requires_non_adjacent_goal(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        assert!(matches!(r.decide(40,[0;3],1.,||vec![[1,0,0]]),Action::Observe(_)));
    }
    #[test]fn bounded_range_and_recovery(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        assert_eq!(r.decide(40,[15,0,0],1.,||vec![[18,0,0],[12,0,0]]),Action::Return([12,0,0]));
        assert!(matches!(r.decide(50,[12,0,0],1.,Vec::new),Action::Observe(_)));
        assert!(!matches!(r.decide(100,[12,0,0],1.,||vec![[16,0,0]]),Action::Roam(_)));
    }
    #[test]fn scan_and_time_rewind(){let mut r=Routine::default();assert!(r.scan_due(0));assert!(!r.scan_due(159));assert!(r.scan_due(160));r.decide(160,[0;3],1.,Vec::new);assert_eq!(r.decide(1,[9,0,0],1.,Vec::new),Action::Observe(0));assert_eq!(r.home,Some([9,0,0]));}
    #[test]fn routine_prefers_unvisited_cells(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        r.decide(40,[0;3],1.,||vec![[3,0,0],[-3,0,0]]);
        r.decide(50,[3,0,0],1.,||panic!());
        r.decide(60,[3,0,0],1.,Vec::new);
        let a=r.decide(100,[0;3],1.,||vec![[3,0,0],[-3,0,0]]);
        assert_eq!(a,Action::Roam([-3,0,0]));
    }
    #[test]fn sectors_cover_compass(){
        assert_eq!(sector([0;3],[0,5,0]),None);
        let got:Vec<_>=[[5,0,0],[5,0,5],[0,0,5],[-5,0,5],[-5,0,0],[-5,0,-5],[0,0,-5],[5,0,-5]].iter().map(|p|sector([0;3],*p).unwrap()).collect();
        assert_eq!(got,(0..8).collect::<Vec<_>>());
    }
    #[test]fn exploration_learns_to_avoid_failing_directions(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        // East keeps failing (blocked path), west is reachable.
        for t in 0..3u64{r.failed([4+t as i32,0,0],t);}
        r.learn([-4,0,0],true);
        // Rejections expire, but the learned penalty remains and biases the choice
        // even though the eastern cell is closer.
        let a=r.decide(1000,[0;3],1.,||vec![[3,0,0],[-4,0,0]]);
        assert_eq!(a,Action::Roam([-4,0,0]));
        assert_eq!(r.penalty([6,0,1]),2);assert_eq!(r.penalty([-6,0,0]),0);
    }
    #[test]fn learned_penalty_decays_with_new_successes(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        r.failed([4,0,0],0);r.failed([5,0,0],1);
        for _ in 0..10{r.learn([4,0,0],true);}
        assert_eq!(r.penalty([4,0,0]),0);
    }
    #[test]fn routine_respects_manhattan_radius(){
        let mut r=Routine::default();r.decide(0,[0;3],1.,Vec::new);
        let a=r.decide(40,[13,0,0],1.,||vec![[15,0,0],[11,0,0]]);
        assert_eq!(a,Action::Roam([11,0,0]));
    }
}
