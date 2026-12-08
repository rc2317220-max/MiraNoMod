//! Quantitative resource planner for observed stock and validated recipes.
//! Projection only: the real inventory is never mutated by this module.
use std::collections::{BTreeMap,BTreeSet};
pub type Item=u32;
pub type Stock=BTreeMap<Item,u32>;
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Recipe {
    pub id:u32,pub output:Item,pub count:u32,pub inputs:Stock,
    pub station:u32,pub cost:u32,
}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Craft {pub recipe:u32,pub batches:u32}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Plan {pub steps:Vec<Craft>,pub surplus:Stock,pub cost:u64}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error { Invalid, Missing, Budget, Overflow }
#[derive(Clone)]
struct Trial {stock:Stock,steps:Vec<Craft>,cost:u64}
const BEAM:usize=12;
struct Search<'a>{recipes:&'a[Recipe],stations:&'a BTreeSet<u32>,remaining:usize,limited:bool,overflow:bool}
fn prune(v:&mut Vec<Trial>){
    v.sort_by_key(|x|(x.cost,x.steps.len()));
    // Equal remaining resources are interchangeable for later requirements.
    let mut seen=BTreeSet::new();
    v.retain(|x|seen.insert(x.stock.clone()));
    v.truncate(BEAM);
}
impl Search<'_>{
    fn charge(&mut self)->bool{
        if self.remaining==0{self.limited=true;false}else{self.remaining-=1;true}
    }
    fn spend(&mut self,mut t:Trial,item:Item,qty:u32,parents:&BTreeSet<Item>)->Vec<Trial>{
        if qty==0{return vec![t];}
        if !self.charge(){return vec![];}
        let available=t.stock.get(&item).copied().unwrap_or(0);
        let taken=available.min(qty);
        if available==taken{t.stock.remove(&item);}else{t.stock.insert(item,available-taken);}
        let needed=qty-taken;
        if needed==0{return vec![t];}
        if parents.contains(&item){return vec![];}
        if parents.len()>=24{self.limited=true;return vec![];}
        let mut parents=parents.clone();parents.insert(item);
        let mut results=Vec::new();
        let recipes=self.recipes;
        for r in recipes.iter().filter(|r|r.output==item&&self.stations.contains(&r.station)){
            if !self.charge(){break;}
            let batches=needed.div_ceil(r.count);
            let Some(produced)=r.count.checked_mul(batches)else{self.overflow=true;continue;};
            let mut options=vec![t.clone()];
            for (&ingredient,&per_batch) in &r.inputs{
                let Some(total)=per_batch.checked_mul(batches)else{self.overflow=true;options.clear();break;};
                let mut next=Vec::new();
                for trial in options{next.extend(self.spend(trial,ingredient,total,&parents));}
                if next.len()>BEAM{self.limited=true;}
                prune(&mut next);
                options=next;
                if options.is_empty(){break;}
            }
            for mut option in options {
                if option.steps.len()>=256{self.limited=true;continue;}
                let extra=produced-needed;
                let Some(total)=option.stock.get(&item).copied().unwrap_or(0).checked_add(extra)else{self.overflow=true;continue;};
                if total>0{option.stock.insert(item,total);}
                option.steps.push(Craft{recipe:r.id,batches});
                let Some(cost)=option.cost.checked_add(u64::from(r.cost)*u64::from(batches))else{self.overflow=true;continue;};
                option.cost=cost;
                results.push(option);
            }
            if results.len()>BEAM{self.limited=true;}
            prune(&mut results);
        }
        results
    }
}
/// Requirements are reserved in the returned projection, not added to surplus.
/// Recipes must come from an engine-validated catalogue. The station set
/// denotes available, authorized stations; no unknown station is guessed.
pub fn plan(stock:&Stock,requirements:&Stock,recipes:&[Recipe],stations:&BTreeSet<u32>,budget:usize)->Result<Plan,Error>{
    if recipes.len()>2048||stock.len()>2048||requirements.len()>256||budget>50_000{return Err(Error::Invalid);}
    let mut ids=BTreeSet::new();
    for r in recipes{
        if r.id==0||r.count==0||r.cost==0||r.inputs.is_empty()||r.inputs.len()>16
            ||r.inputs.values().any(|&n|n==0)||!ids.insert(r.id){return Err(Error::Invalid);}
    }
    let mut ordered:Vec<_>=recipes.to_vec();
    ordered.sort_by_key(|r|r.id);
    let mut search=Search{recipes:&ordered,stations,remaining:budget,limited:false,overflow:false};
    let mut trials=vec![Trial{stock:stock.clone(),steps:vec![],cost:0}];
    // Keep several competing resource allocations across requirements; a
    // cheaper recipe now can consume an ingredient needed by a later goal.
    for (&id,&qty) in requirements{
        let mut next=Vec::new();
        for t in trials{next.extend(search.spend(t,id,qty,&BTreeSet::new()));}
        if next.len()>BEAM{search.limited=true;}
        prune(&mut next);
        if next.is_empty(){return Err(if search.limited{Error::Budget}else if search.overflow{Error::Overflow}else{Error::Missing});}
        trials=next;
    }
    let mut t=trials.remove(0);
    t.stock.retain(|_,v|*v!=0);
    Ok(Plan{steps:t.steps,surplus:t.stock,cost:t.cost})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn r(id:u32,output:u32,count:u32,inputs:&[(u32,u32)],station:u32,cost:u32)->Recipe{
        Recipe{id,output,count,inputs:inputs.iter().copied().collect(),station,cost}
    }
    fn st(x:&[(u32,u32)])->Stock{x.iter().copied().collect()}
    #[test]fn nested_wood(){let recipes=[r(1,2,4,&[(1,1)],0,1),r(2,3,4,&[(2,2)],0,1)];
        let p=plan(&st(&[(1,3)]),&st(&[(2,6),(3,4)]),&recipes,&[0].into(),100).unwrap();
        assert_eq!(p.steps,vec![Craft{recipe:1,batches:2},Craft{recipe:2,batches:1}]);
        assert_eq!(p.surplus,st(&[(1,1)]));}
    #[test]fn surplus_not_duplicated(){let p=plan(&st(&[(1,2)]),&st(&[(2,5)]),&[r(1,2,4,&[(1,1)],0,1)],&[0].into(),100).unwrap();
        assert_eq!(p.surplus,st(&[(2,3)]));}
    #[test]fn unavailable_station(){assert_eq!(plan(&st(&[(1,2)]),&st(&[(2,1)]),&[r(1,2,1,&[(1,1)],4,1)],&[0].into(),100),Err(Error::Missing));}
    #[test]fn no_hidden_material(){assert_eq!(plan(&Stock::new(),&st(&[(2,1)]),&[r(1,2,1,&[(1,1)],0,1)],&[0].into(),100),Err(Error::Missing));}
    #[test]fn chooses_feasible_alternative(){let p=plan(&st(&[(1,2)]),&st(&[(3,1)]),&[r(1,3,1,&[(9,1)],0,1),r(2,3,1,&[(1,1)],0,4)],&[0].into(),100).unwrap();
        assert_eq!(p.steps,vec![Craft{recipe:2,batches:1}]);}
    #[test]fn lower_cost(){let p=plan(&st(&[(1,2)]),&st(&[(3,1)]),&[r(1,3,1,&[(1,1)],0,10),r(2,3,1,&[(1,2)],0,3)],&[0].into(),100).unwrap();
        assert_eq!(p.cost,3);assert_eq!(p.steps[0].recipe,2);}
    #[test]fn cycle_refused(){assert_eq!(plan(&Stock::new(),&st(&[(1,1)]),&[r(1,1,1,&[(2,1)],0,1),r(2,2,1,&[(1,1)],0,1)],&[0].into(),100),Err(Error::Missing));}
    #[test]fn no_double_reservation(){let original=st(&[(1,1)]);assert_eq!(plan(&original,&st(&[(2,1),(3,1)]),&[r(1,2,1,&[(1,1)],0,1),r(2,3,1,&[(1,1)],0,1)],&[0].into(),100),Err(Error::Missing));assert_eq!(original,st(&[(1,1)]));}
    #[test]fn considers_future_requirements(){
        let p=plan(&st(&[(1,1),(2,1)]),&st(&[(3,1),(4,1)]),&[
            r(1,3,1,&[(1,1)],0,1),r(2,3,1,&[(2,1)],0,3),r(3,4,1,&[(1,1)],0,1)],&[0].into(),100).unwrap();
        assert_eq!(p.steps,vec![Craft{recipe:2,batches:1},Craft{recipe:3,batches:1}]);}
    #[test]fn nested_alternatives_preserve_scarce_ingredient(){
        let p=plan(&st(&[(1,1),(2,1)]),&st(&[(5,1)]),&[
            r(1,3,1,&[(1,1)],0,1),r(2,3,1,&[(2,1)],0,2),r(3,4,1,&[(1,1)],0,1),
            r(4,5,1,&[(3,1),(4,1)],0,1)],&[0].into(),100).unwrap();
        assert_eq!(p.steps.iter().map(|a|a.recipe).collect::<Vec<_>>(),vec![2,3,4]);}
    #[test]fn limits(){assert_eq!(plan(&Stock::new(),&st(&[(1,1)]),&[],&[0].into(),0),Err(Error::Budget));}
    #[test]fn rejects_bad_catalogue(){assert_eq!(plan(&Stock::new(),&st(&[(1,1)]),&[r(1,1,0,&[(2,1)],0,1)],&[0].into(),100),Err(Error::Invalid));}
    #[test]fn overflow_is_rejected(){assert_eq!(plan(&Stock::new(),&st(&[(2,u32::MAX)]),&[r(1,2,2,&[(1,1)],0,1)],&[0].into(),100),Err(Error::Overflow));}
    #[test]fn plan_returns_empty_for_met_requirements(){let p=plan(&st(&[(1,1)]),&st(&[]),&[r(1,2,1,&[(1,1)],0,1)],&[0].into(),100).unwrap();assert_eq!(p.steps.len(),0);}
    #[test]fn plan_respects_station_availability(){let recipes=[r(1,2,1,&[(1,1)],0,1),r(2,2,1,&[(1,1)],1,1)];assert_eq!(plan(&st(&[(1,1)]),&st(&[(2,1)]),&recipes,&[0].into(),100),Err(Error::Missing));let p=plan(&st(&[(1,1)]),&st(&[(2,1)]),&recipes,&[0,1].into(),100).unwrap();assert_eq!(p.steps.len(),1);}
    #[test]fn beam_width_limits_trials(){let mut recipes=Vec::new();for i in 1..=20{recipes.push(r(i,i+1,1,&[(1,1)],0,1));}let p=plan(&st(&[(1,20)]),&st(&[(21,1)]),&recipes,&[0].into(),100).unwrap();assert!(p.steps.len()<=12);}
    #[test]fn plan_preserves_original_stock(){let original=st(&[(1,5),(2,3)]);let _=plan(&original,&st(&[(3,1)]),&[r(1,3,1,&[(1,1)],0,1),r(2,3,1,&[(2,1)],0,1)],&[0].into(),100);assert_eq!(original,st(&[(1,5),(2,3)]));}
}
