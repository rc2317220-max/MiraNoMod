//! Bounded construction reasoning. Pure plans never mutate the world.
use std::collections::{BTreeMap,BTreeSet};

pub type Pos=[i32;3];
#[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd)]
pub enum Material { Oak, Cobble }
impl Material {
    pub fn label(self)->&'static str { match self {Self::Oak=>"tábuas de carvalho",Self::Cobble=>"pedregulho"} }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Shape { Shelter, Wall, Platform }
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Design { pub shape:Shape,pub material:Material,pub width:u8,pub depth:u8 }
impl Design {
    pub fn parse(text:&str)->Option<Self> {
        let v:Vec<_>=text.split_whitespace().collect();
        if v.len()!=6 || !matches!(v[0],"planeje"|"projete"|"construa"|"constrói"|"construa-me")
            || !matches!(v[1],"uma"|"um") || v[3]!="de" {return None;}
        let shape=match v[2] {"casa"|"abrigo"=>Shape::Shelter,"muro"=>Shape::Wall,"plataforma"=>Shape::Platform,_=>return None};
        let material=match v[4] {"madeira"|"carvalho"=>Material::Oak,"pedregulho"=>Material::Cobble,_=>return None};
        let (a,b)=v[5].split_once('x')?;
        if !a.bytes().all(|c|c.is_ascii_digit())||!b.bytes().all(|c|c.is_ascii_digit()){return None;}
        let d=Self{shape,material,width:a.parse().ok()?,depth:b.parse().ok()?};
        d.valid().then_some(d)
    }
    fn valid(self)->bool {
        match self.shape {
            Shape::Shelter=>(5..=12).contains(&self.width)&&(5..=12).contains(&self.depth),
            Shape::Wall=>(1..=12).contains(&self.width)&&(1..=4).contains(&self.depth),
            Shape::Platform=>(1..=12).contains(&self.width)&&(1..=12).contains(&self.depth),
        }
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd)]
pub enum Phase { Foundation, Walls, Roof }
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Target {pub material:Material,pub phase:Phase}
#[derive(Debug)]
pub struct Blueprint {pub scope:u128,pub blocks:BTreeMap<Pos,Target>,pub clearance:BTreeSet<Pos>}
impl Blueprint {
    pub fn generate(d:Design,scope:u128,origin:Pos)->Option<Self> {
        if !d.valid()||scope==0{return None;}
        let mut out=Self{scope,blocks:BTreeMap::new(),clearance:BTreeSet::new()};
        let point=|x:i32,y:i32,z:i32|->Option<Pos>{
            Some([origin[0].checked_add(x)?,origin[1].checked_add(y)?,origin[2].checked_add(z)?])
        };
        let mut put=|pos:Pos,phase|{out.blocks.insert(pos,Target{material:d.material,phase});};
        let w=i32::from(d.width);let n=i32::from(d.depth);
        match d.shape {
            Shape::Shelter=>{
                for x in 0..w {for z in 0..n {
                    put(point(x,0,z)?,Phase::Foundation);
                    let edge=x==0||x==w-1||z==0||z==n-1;
                    for y in 1..=3 {
                        let door=x==w/2&&z==0&&y<=2;
                        if edge&&!door{put(point(x,y,z)?,Phase::Walls);}
                        else{out.clearance.insert(point(x,y,z)?);}
                    }
                    put(point(x,4,z)?,Phase::Roof);
                }}
                for y in 1..=2{out.clearance.insert(point(w/2,y,-1)?);}
            }
            Shape::Wall=>for y in 0..n{for x in 0..w{put(point(x,y,0)?,if y==0{Phase::Foundation}else{Phase::Walls});}},
            Shape::Platform=>for x in 0..w{for z in 0..n{put(point(x,0,z)?,Phase::Foundation);}},
        }
        Some(out)
    }
    pub fn counts(&self)->BTreeMap<Material,u32>{
        let mut counts=BTreeMap::new();
        for t in self.blocks.values(){*counts.entry(t.material).or_insert(0)+=1;}
        counts
    }
    pub fn summary(d:Design)->Option<String>{
        let p=Self::generate(d,1,[0;3])?;
        let n=p.blocks.len();
        Some(format!("Projeto {}×{}: {n} blocos de {}. {}. Ainda não posso construir: preciso validar terreno, estoque e colocação física.",
            d.width,d.depth,d.material.label(),
            match d.shape {Shape::Shelter=>"Piso, paredes de 3 blocos, entrada livre e teto plano",Shape::Wall=>"Muro sem fundação adicional",Shape::Platform=>"Piso plano de uma camada"}))
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Cell { Air, Block(Material), Solid, Obstruction, Hazard }
#[derive(Clone,Copy,Debug)]
pub struct Observation {pub cell:Cell,pub tick:u64,pub allowed:bool,pub reachable:bool}
#[derive(Default)]
pub struct Snapshot {
    pub scope:u128,pub now:u64,pub cells:BTreeMap<Pos,Observation>,
    pub stock:Option<BTreeMap<Material,u32>>,pub safe:bool,pub executor:bool,
    /// Exact target/support pairs validated by the adapter from the current actor pose.
    pub reachable_faces:BTreeSet<(Pos,Pos)>,
}
impl Snapshot {
    fn known(&self,p:&Pos)->Option<Observation>{
        self.cells.get(p).copied().filter(|c|c.tick<=self.now&&self.now-c.tick<=40)
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Placement {pub target:Pos,pub support:Pos,pub material:Material}
#[derive(Clone,Debug,Eq,PartialEq)]
pub enum Next { Pause, WrongScope, Disabled, Survey(Pos), Conflict(Pos), Permission(Pos),
    Need(Material,u32), StockUnknown, Approach, Unsupported, RetryExhausted, Place(Placement), Complete }
#[derive(Default)]
pub struct Project {attempts:BTreeMap<Pos,u8>,pending:Option<Pending>}
#[derive(Clone,Copy,Debug)]
struct Pending { action:Placement, scope:u128, issued:u64 }
pub fn neighbors(p:Pos)->impl Iterator<Item=Pos>{
    [[0,-1,0],[-1,0,0],[1,0,0],[0,0,-1],[0,0,1],[0,1,0]].into_iter()
        .filter_map(move |d|Some([p[0].checked_add(d[0])?,p[1].checked_add(d[1])?,p[2].checked_add(d[2])?]))
}
/// Center of the face on the support, and an endpoint just inside it.
/// Only adjacent cells admit a face; the native ray must still hit it.
pub fn support_face(target:Pos,support:Pos)->Option<([f64;3],[f64;3])>{
    let delta=target.into_iter().zip(support).map(|(a,b)|i64::from(a)-i64::from(b)).collect::<Vec<_>>();
    if delta.iter().map(|d|d.abs()).sum::<i64>()!=1{return None;}
    let face=std::array::from_fn(|i|f64::from(support[i])+0.5+delta[i] as f64*0.5);
    let inner=std::array::from_fn(|i|face[i]-delta[i] as f64*0.015);
    Some((face,inner))
}
/// Unique, bounded survey cells, including potential supports.
pub fn survey_cells(b:&Blueprint)->Vec<Pos>{
    let mut set:BTreeSet<_>=b.blocks.keys().chain(b.clearance.iter()).copied().collect();
    for &p in b.blocks.keys(){set.extend(neighbors(p));}
    set.into_iter().collect()
}
impl Project {
    pub fn next(&self,b:&Blueprint,s:&Snapshot,actor:Pos)->Next{
        if s.scope!=b.scope{return Next::WrongScope;}
        if !s.safe{return Next::Pause;}
        if !s.executor{return Next::Disabled;}
        if self.pending.is_some(){return Next::Pause;}
        for p in &b.clearance {
            match s.known(p){None=>return Next::Survey(*p),Some(o) if o.cell!=Cell::Air=>return Next::Conflict(*p),_=>{}}
        }
        let mut phase=None;
        let mut outstanding=Vec::new();
        for (&p,t) in &b.blocks {
            match s.known(&p) {
                None=>return Next::Survey(p),
                Some(o) if o.cell==Cell::Block(t.material)=>continue,
                Some(o) if o.cell!=Cell::Air=>return Next::Conflict(p),
                Some(o) if !o.allowed=>return Next::Permission(p),
                Some(o)=>{
                    phase=Some(phase.map_or(t.phase,|x:Phase|x.min(t.phase)));
                    outstanding.push((p,*t,o));
                }
            }
        }
        let Some(phase)=phase else{return Next::Complete;};
        // Never request acquisition for a phase that cannot even begin with
        // one currently observed support. Later supports are built in sequence.
        if !outstanding.iter().any(|(p,t,_)|t.phase==phase&&neighbors(*p).any(|n|
            s.known(&n).is_some_and(|c|matches!(c.cell,Cell::Block(_)|Cell::Solid)))){
            return Next::Unsupported;
        }
        let Some(stock)=&s.stock else{return Next::StockUnknown;};
        let mut missing=BTreeMap::<Material,u32>::new();
        for (_,t,_) in &outstanding{*missing.entry(t.material).or_default()+=1;}
        for (m,n) in missing {
            if stock.get(&m).copied().unwrap_or(0)<n{return Next::Need(m,n-stock.get(&m).copied().unwrap_or(0));}
        }
        let mut chosen=None;
        let mut supported=false;let mut retry=false;
        for (p,t,o) in outstanding.into_iter().filter(|(_,t,_)|t.phase==phase){
            // No simulated support: only a fresh observed full block.
            let support:Vec<_>=neighbors(p).filter(|n|s.known(n).is_some_and(|c|matches!(c.cell,Cell::Block(_)|Cell::Solid))).collect();
            if support.is_empty(){continue;}
            supported=true;
            if self.attempts.get(&p).copied().unwrap_or(0)>=3{retry=true;continue;}
            if !o.reachable{continue;}
            let Some(support)=support.into_iter().find(|n|s.reachable_faces.contains(&(p,*n))) else{continue;};
            let distance=p.into_iter().zip(actor).map(|(a,b)|u64::from(a.abs_diff(b))).sum::<u64>();
            let score=(distance,p);
            let placement=Placement{target:p,support,material:t.material};
            if chosen.as_ref().is_none_or(|(old,_)|score<*old){chosen=Some((score,placement));}
        }
        if let Some((_,a))=chosen{return Next::Place(a);}
        if retry{return Next::RetryExhausted;}
        if supported{Next::Approach}else{Next::Unsupported}
    }
    pub fn begin(&mut self,b:&Blueprint,s:&Snapshot,actor:Pos,p:Placement)->bool{
        if self.next(b,s,actor)!=Next::Place(p){return false;}
        self.pending=Some(Pending{action:p,scope:s.scope,issued:s.now});true
    }
    /// A returned success flag alone never advances progress. Reconcile world
    /// and actual inventory externally; unknown outcomes remain pending.
    pub fn confirm(&mut self,s:&Snapshot,scope:u128,consumed:Option<u32>)->bool{
        let Some(p)=self.pending else{return false;};
        if scope!=p.scope||scope!=s.scope||s.now<p.issued{return false;}
        if consumed!=Some(1)||!s.known(&p.action.target).is_some_and(|c|c.tick>=p.issued&&c.cell==Cell::Block(p.action.material)){return false;}
        self.pending=None;self.attempts.remove(&p.action.target);true
    }
    /// Only call after adapter proves unchanged world AND inventory.
    pub fn confirmed_no_change(&mut self,s:&Snapshot,consumed:Option<u32>)->bool{
        let Some(p)=self.pending else{return false;};
        if s.scope!=p.scope||s.now<p.issued||consumed!=Some(0)
            ||!s.known(&p.action.target).is_some_and(|c|c.tick>=p.issued&&c.cell==Cell::Air){return false;}
        self.pending=None;
        let n=self.attempts.entry(p.action.target).or_default();*n=n.saturating_add(1);true
    }
}

#[cfg(test)]
mod physical_geometry_tests{
    use super::*;
    #[test]fn exact_support_face(){
        assert_eq!(support_face([0,1,0],[0,0,0]),Some(([0.5,1.,0.5],[0.5,0.985,0.5])));
        assert_eq!(support_face([1,0,0],[0,0,0]),Some(([1.,0.5,0.5],[0.985,0.5,0.5])));
        assert_eq!(support_face([1,1,0],[0,0,0]),None);
        assert_eq!(support_face([i32::MAX,0,0],[i32::MIN,0,0]),None);
    }
    #[test]fn bounded_unique_survey(){
        let d=Design{shape:Shape::Shelter,material:Material::Oak,width:12,depth:12};
        let b=Blueprint::generate(d,1,[0;3]).unwrap();
        let cells=survey_cells(&b);
        assert!(cells.len()<=1400);
        assert!(cells.windows(2).all(|w|w[0]<w[1]));
        assert!(b.blocks.keys().all(|p|cells.binary_search(p).is_ok()));
        assert!(b.clearance.iter().all(|p|cells.binary_search(p).is_ok()));
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(shape:Shape)->Design{Design{shape,material:Material::Oak,width:5,depth:5}}
    fn obs(cell:Cell)->Observation{Observation{cell,tick:10,allowed:true,reachable:true}}
    fn setup()->(Blueprint,Snapshot){
        let b=Blueprint::generate(Design{shape:Shape::Platform,material:Material::Oak,width:2,depth:1},9,[0;3]).unwrap();
        let mut s=Snapshot{scope:9,now:10,safe:true,executor:true,stock:Some([(Material::Oak,2)].into()),..Default::default()};
        for p in b.blocks.keys(){s.cells.insert(*p,obs(Cell::Air));}
        s.cells.insert([0,-1,0],obs(Cell::Solid));s.reachable_faces.insert(([0,0,0],[0,-1,0]));s.reachable_faces.insert(([1,0,0],[0,0,0]));(b,s)
    }
    #[test]fn house_geometry(){let b=Blueprint::generate(d(Shape::Shelter),1,[0;3]).unwrap();assert_eq!(b.blocks.len(),96);assert_eq!(b.clearance.len(),31);assert!(!b.blocks.contains_key(&[2,1,0]));assert_eq!(b.blocks[&[2,4,2]].phase,Phase::Roof);}
    #[test]fn no_overlap(){for w in 5..=12{for n in 5..=12{let b=Blueprint::generate(Design{width:w,depth:n,..d(Shape::Shelter)},1,[0;3]).unwrap();assert!(b.clearance.iter().all(|p|!b.blocks.contains_key(p)));assert_eq!(b.blocks.len(),2*w as usize*n as usize+6*(w+n) as usize-14);}}}
    #[test]fn rejects_invalid(){assert!(Blueprint::generate(Design{width:255,..d(Shape::Shelter)},1,[0;3]).is_none());assert!(Blueprint::generate(d(Shape::Shelter),1,[i32::MAX,0,0]).is_none());assert!(Blueprint::generate(d(Shape::Shelter),0,[0;3]).is_none());}
    #[test]fn parse_language(){assert_eq!(Design::parse("construa uma casa de madeira 5x5"),Some(d(Shape::Shelter)));assert!(Design::parse("planeje uma casa de madeira 5x5 e roube").is_none());assert!(Design::parse("não construa uma casa de madeira 5x5").is_none());}
    #[test]fn unknown_is_not_air(){let(b,mut s)=setup();s.cells.remove(&[1,0,0]);assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Survey([1,0,0]));}
    #[test]fn stale_and_future(){let(b,mut s)=setup();s.now=51;assert!(matches!(Project::default().next(&b,&s,[0;3]),Next::Survey(_)));s.now=9;assert!(matches!(Project::default().next(&b,&s,[0;3]),Next::Survey(_)));}
    #[test]fn scope_and_emergency(){let(b,mut s)=setup();s.safe=false;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Pause);s.scope=10;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::WrongScope);}
    #[test]fn disabled_executor(){let(b,mut s)=setup();s.executor=false;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Disabled);}
    #[test]fn conserve_materials(){let(b,mut s)=setup();s.stock=Some([(Material::Oak,1)].into());assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Need(Material::Oak,1));s.stock=None;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::StockUnknown);}
    #[test]fn no_breaking(){let(b,mut s)=setup();s.cells.insert([1,0,0],obs(Cell::Obstruction));assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Conflict([1,0,0]));}
    #[test]fn permission(){let(b,mut s)=setup();s.cells.get_mut(&[1,0,0]).unwrap().allowed=false;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Permission([1,0,0]));}
    #[test]fn unsupported_phase_does_not_request_acquisition(){let(b,mut s)=setup();s.cells.remove(&[0,-1,0]);s.stock=Some([(Material::Oak,0)].into());assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Unsupported);}
    #[test]fn observed_support_only(){let(b,mut s)=setup();s.cells.remove(&[0,-1,0]);assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Unsupported);}
    #[test]fn reach_required(){let(b,mut s)=setup();s.cells.get_mut(&[0,0,0]).unwrap().reachable=false;assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Approach);}
    #[test]fn incremental_confirmation(){let(b,mut s)=setup();let mut p=Project::default();let Next::Place(a)=p.next(&b,&s,[0;3])else{panic!()};assert_eq!(a.target,[0,0,0]);assert!(p.begin(&b,&s,[0;3],a));assert!(!p.confirm(&s,9,Some(1)));assert_eq!(p.next(&b,&s,[0;3]),Next::Pause);s.cells.insert(a.target,obs(Cell::Block(Material::Oak)));assert!(!p.confirm(&s,9,None));assert!(p.confirm(&s,9,Some(1)));s.stock=Some([(Material::Oak,1)].into());let Next::Place(z)=p.next(&b,&s,[0;3])else{panic!()};assert_eq!(z.support,a.target);assert_eq!(z.target,[1,0,0]);}
    #[test]fn retry_cap(){let(b,s)=setup();let mut p=Project::default();for _ in 0..3{let Next::Place(a)=p.next(&b,&s,[0;3])else{panic!()};assert!(p.begin(&b,&s,[0;3],a));assert!(p.confirmed_no_change(&s,Some(0)));}assert_eq!(p.next(&b,&s,[0;3]),Next::RetryExhausted);}
    #[test]fn exact_face_required(){let(b,mut s)=setup();s.reachable_faces.clear();assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Approach);}
    #[test]fn cross_scope_confirmation_refused(){let(b,mut s)=setup();let mut p=Project::default();let Next::Place(a)=p.next(&b,&s,[0;3])else{panic!()};assert!(p.begin(&b,&s,[0;3],a));s.scope=10;s.cells.insert(a.target,obs(Cell::Block(a.material)));assert!(!p.confirm(&s,10,Some(1)));assert!(!p.confirmed_no_change(&s,Some(0)));}
    #[test]fn uncertain_result_stays_pending(){let(b,mut s)=setup();let mut p=Project::default();let Next::Place(a)=p.next(&b,&s,[0;3])else{panic!()};assert!(p.begin(&b,&s,[0;3],a));s.cells.insert(a.target,obs(Cell::Block(a.material)));assert!(!p.confirmed_no_change(&s,Some(0)));assert_eq!(p.next(&b,&s,[0;3]),Next::Pause);}
    #[test]fn complete_shelter_in_order(){
        let b=Blueprint::generate(d(Shape::Shelter),9,[0;3]).unwrap();
        let mut s=Snapshot{scope:9,now:10,safe:true,executor:true,
            stock:Some([(Material::Oak,b.blocks.len() as u32)].into()),..Default::default()};
        for p in b.blocks.keys().chain(b.clearance.iter()){s.cells.insert(*p,obs(Cell::Air));}
        for x in 0..5{for z in 0..5{s.cells.insert([x,-1,z],obs(Cell::Solid));}}
        for &p in b.blocks.keys(){for n in neighbors(p){s.reachable_faces.insert((p,n));}}
        let mut pr=Project::default();
        let mut last=Phase::Foundation;
        for _ in 0..b.blocks.len(){
            let Next::Place(a)=pr.next(&b,&s,[0;3])else{panic!("unexpected {:?}",pr.next(&b,&s,[0;3]))};
            assert!(b.blocks[&a.target].phase>=last);
            last=b.blocks[&a.target].phase;
            assert!(pr.begin(&b,&s,[0;3],a));
            s.cells.insert(a.target,obs(Cell::Block(a.material)));
            *s.stock.as_mut().unwrap().get_mut(&a.material).unwrap()-=1;
            assert!(pr.confirm(&s,9,Some(1)));
        }
        assert_eq!(last,Phase::Roof);
        assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Complete);
        assert_eq!(s.stock.as_ref().unwrap()[&Material::Oak],0);
        s.cells.insert([2,1,0],obs(Cell::Hazard));
        assert_eq!(pr.next(&b,&s,[0;3]),Next::Conflict([2,1,0]));
    }
    #[test]fn actual_completion(){let(b,mut s)=setup();for p in b.blocks.keys(){s.cells.insert(*p,obs(Cell::Block(Material::Oak)));}assert_eq!(Project::default().next(&b,&s,[0;3]),Next::Complete);}
    #[test]fn blueprint_generates_correct_block_counts(){for w in 5..=12{for d in 5..=12{let b=Blueprint::generate(Design{shape:Shape::Shelter,material:Material::Oak,width:w,depth:d},1,[0;3]).unwrap();let expected=2*usize::from(w)*usize::from(d)+6*(usize::from(w)+usize::from(d))-14;assert_eq!(b.blocks.len(),expected);}}}
    #[test]fn blueprint_wall_has_correct_count(){for w in 1..=12{for h in 1..=4{let b=Blueprint::generate(Design{shape:Shape::Wall,material:Material::Oak,width:w,depth:h},1,[0;3]).unwrap();assert_eq!(b.blocks.len(),w as usize*h as usize);}}}
    #[test]fn blueprint_platform_has_correct_count(){for w in 1..=12{for d in 1..=12{let b=Blueprint::generate(Design{shape:Shape::Platform,material:Material::Oak,width:w,depth:d},1,[0;3]).unwrap();assert_eq!(b.blocks.len(),w as usize*d as usize);}}}
    #[test]fn design_parse_rejects_invalid_dimensions(){assert_eq!(Design::parse("construa uma casa de madeira 4x4"),None);assert_eq!(Design::parse("construa uma casa de madeira 13x5"),None);assert_eq!(Design::parse("construa um muro de madeira 13x2"),None);assert_eq!(Design::parse("construa uma plataforma de madeira 13x5"),None);}
    #[test]fn design_parse_rejects_invalid_material(){assert_eq!(Design::parse("construa uma casa de diamante 7x5"),None);}
    #[test]fn snapshot_tracks_reachable_faces(){let(_b,s)=setup();assert!(s.reachable_faces.contains(&([0,0,0],[0,-1,0])));assert!(s.reachable_faces.contains(&([1,0,0],[0,0,0])));}
}
