//! Quantitative, data-driven inventory goals. The plan is a projection;
//! every real step is revalidated against live observations and native receipts.
use crate::{knowledge::{self,Resource},materials::CraftProduct as Product};
use std::collections::{BTreeMap,BTreeSet};
pub type Stock=BTreeMap<&'static str,u32>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Goal{pub item:&'static str,pub count:u32}
impl Goal{pub fn label(self)->&'static str{knowledge::by_id(self.item).map(|r|r.label()).or_else(||product(self.item).map(|p|p.label())).unwrap_or(self.item)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Gather(Resource,u32),Craft(Product,u32)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Unknown,Station,Budget,Cycle,Invalid}
fn product(id:&str)->Option<Product>{Product::ALL.into_iter().find(|p|p.output_id()==id)}
pub fn known_id(id:&str)->Option<&'static str>{knowledge::by_id(id).map(Resource::drop_id).or_else(||product(id).map(Product::output_id))}
fn named(name:&str)->Option<&'static str>{
    knowledge::by_name(name).map(Resource::drop_id).or_else(||Product::from_name(name).map(Product::output_id))
        .or_else(||matches!(name,"tábua de carvalho"|"tábuas de carvalho"|"tabuas de carvalho").then_some(Product::Planks.output_id())).or_else(||known_id(name))
}
pub fn parse(text:&str)->Option<Goal>{
    let rest=["preciso de ","consiga ","obtenha ","arranje ","junte ","garanta ","quero ter "].into_iter().find_map(|p|text.strip_prefix(p))?;
    if let Some(item)=named(rest){return Some(Goal{item,count:1});}
    for (i,_) in rest.match_indices(' '){
        let Some(item)=named(&rest[i+1..])else{continue;};
        let n=crate::language::number(&rest[..i])?;
        return (1..=64).contains(&n).then_some(Goal{item,count:n});
    }
    None
}
/// Explicit registry identity, inline and bounded; no leaked strings or global interning.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LiveGoal{bytes:[u8;96],len:u8,pub count:u32}
impl LiveGoal{
    pub fn new(id:&str,count:u32)->Option<Self>{
        let (ns,path)=id.split_once(':')?;
        if id.len()>96||ns.is_empty()||path.is_empty()||!(1..=64).contains(&count)||!ns.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'))||!path.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'|b'/')){return None;}
        let mut bytes=[0;96];bytes[..id.len()].copy_from_slice(id.as_bytes());Some(Self{bytes,len:id.len() as u8,count})
    }
    pub fn id(&self)->&str{std::str::from_utf8(&self.bytes[..self.len as usize]).expect("validated ASCII")}
}
pub fn parse_live(text:&str)->Option<LiveGoal>{
    let rest=["preciso de ","consiga ","obtenha ","arranje ","junte ","garanta ","quero ter "].into_iter().find_map(|p|text.strip_prefix(p))?;
    if let Some(g)=LiveGoal::new(rest,1){return Some(g);}
    for (i,_) in rest.match_indices(' '){if let Some(n)=crate::language::number(&rest[..i]){if let Some(g)=LiveGoal::new(&rest[i+1..],n){return Some(g);}}}None
}
struct Planner{stock:Stock,actions:Vec<Action>,stack:BTreeSet<&'static str>,station:bool,budget:usize}
impl Planner{
    fn count(&self,id:&str)->u32{self.stock.get(id).copied().unwrap_or(0)}
    fn add(&mut self,id:&'static str,n:u32)->Result<(),Error>{
        let count=self.stock.entry(id).or_default();*count=count.checked_add(n).ok_or(Error::Budget)?;Ok(())
    }
    fn spend(&mut self,id:&'static str,n:u32)->Result<(),Error>{
        if n==0{return Ok(());}
        self.ensure(id,n)?;let v=self.stock.get_mut(id).ok_or(Error::Invalid)?;
        *v=v.checked_sub(n).ok_or(Error::Invalid)?;Ok(())
    }
    fn action(&mut self,a:Action)->Result<(),Error>{
        if self.actions.len()>=48{return Err(Error::Budget);}self.actions.push(a);Ok(())
    }
    fn ensure(&mut self,id:&'static str,goal:u32)->Result<(),Error>{
        if goal>256||self.budget==0{return Err(Error::Budget);}self.budget-=1;
        if self.count(id)>=goal{return Ok(());}
        if !self.stack.insert(id){return Err(Error::Cycle);}
        let result=self.produce(id,goal);
        self.stack.remove(id);result
    }
    fn produce(&mut self,id:&'static str,goal:u32)->Result<(),Error>{
        if let Some(raw)=knowledge::by_id(id){
            while self.count(id)<goal{
                let n=(goal-self.count(id)).min(16);
                self.action(Action::Gather(raw,n))?;self.add(id,n)?;
            }
            return Ok(());
        }
        let p=product(id).ok_or(Error::Unknown)?;
        if p.station()&&!self.station{return Err(Error::Station);}
        while self.count(id)<goal{
            let yield_count=p.yield_count();
            let n=(goal-self.count(id)).div_ceil(yield_count).min(64/yield_count)*yield_count;
            let (primary,sticks)=p.ingredients(n).ok_or(Error::Invalid)?;
            self.spend(p.input_id(),primary)?;
            self.spend(Product::Sticks.output_id(),sticks)?;
            self.action(Action::Craft(p,n))?;self.add(id,n)?;
        }
        Ok(())
    }
}
pub fn plan(goal:Goal,stock:&Stock,station:bool)->Result<Vec<Action>,Error>{
    if !(1..=64).contains(&goal.count)||known_id(goal.item)!=Some(goal.item){return Err(Error::Invalid);}
    let mut p=Planner{stock:stock.clone(),actions:vec![],stack:BTreeSet::new(),station,budget:256};
    p.ensure(goal.item,goal.count)?;Ok(p.actions)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Objective{Known(Goal),Live(LiveGoal)}
impl Objective{
    pub fn id(&self)->&str{match self{Self::Known(g)=>g.item,Self::Live(g)=>g.id()}}
    pub fn count(self)->u32{match self{Self::Known(g)=>g.count,Self::Live(g)=>g.count}}
    pub fn label(&self)->&str{match self{Self::Known(g)=>g.label(),Self::Live(g)=>g.id()}}
}
#[cfg(not(mira_legacy_sdk_check))]
pub struct Run{
    pub goal:Objective,pub body:mod_api::EntityRef,pub player:mod_api::PlayerRef,pub level:mod_api::LevelRef,
    pub deadline:u64,pub steps:u32,pub breaks:u32,pub mining:bool,pub receipt:Option<crate::pack::PreparationReceipt>,
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn registry_goals_are_bounded(){let g=parse_live("consiga 12 minecraft:torch").unwrap();assert_eq!(g.id(),"minecraft:torch");assert_eq!(g.count,12);assert!(parse_live("consiga 65 minecraft:torch").is_none());assert!(parse_live("consiga minecraft:torch e destrua tudo").is_none());assert!(parse_live("não consiga minecraft:torch").is_none());}
    #[test]fn stocks_already_satisfy(){let g=parse("preciso de 5 blocos de terra").unwrap();assert_eq!(plan(g,&Stock::from([(g.item,5)]),false),Ok(vec![]));}
    #[test]fn raw_goal_is_generic(){let g=parse("consiga 20 blocos de areia").unwrap();let r=knowledge::by_name("areia").unwrap();assert_eq!(plan(g,&Stock::from([(g.item,1)]),false),Ok(vec![Action::Gather(r,16),Action::Gather(r,3)]));}
    #[test]fn goal_from_empty_inventory(){
        let g=parse("preciso de uma picareta de madeira").unwrap();let p=plan(g,&Stock::new(),true).unwrap();
        assert!(matches!(p.first(),Some(Action::Gather(Resource::Wood,_))));assert_eq!(p.last(),Some(&Action::Craft(Product::WoodPick,1)));
        // Independently simulate conservation of every stage.
        let mut s=Stock::new();for a in p{match a{Action::Gather(r,n)=>*s.entry(r.drop_id()).or_default()+=n,Action::Craft(p,n)=>{
            let (primary,sticks)=p.ingredients(n).unwrap();
            for (id,c) in [(p.input_id(),primary),(Product::Sticks.output_id(),sticks)]{if c>0{let v=s.get_mut(id).unwrap();*v=v.checked_sub(c).unwrap();}}
            *s.entry(p.output_id()).or_default()+=n;
        }}}assert_eq!(s[&g.item],1);
    }
    #[test]fn no_station_no_false_plan(){let g=parse("consiga uma picareta de madeira").unwrap();assert_eq!(plan(g,&Stock::new(),false),Err(Error::Station));}
    #[test]fn uses_existing_inputs(){let g=parse("consiga 4 gravetos").unwrap();assert_eq!(plan(g,&Stock::from([("minecraft:oak_planks",2)]),false),Ok(vec![Action::Craft(Product::Sticks,4)]));}
    #[test]fn refuses_unrecognized_or_negated(){for s in ["não consiga terra","consiga 0 terra","consiga 65 terra","consiga diamantes","consiga areia e destrua tudo"]{assert!(parse(s).is_none());}}
}
