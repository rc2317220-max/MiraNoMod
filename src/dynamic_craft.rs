//! Bounded dependency search over data-defined recipes. No product enum.
use crate::slot_knowledge::{Catalogue,Error,Recipe};
use std::collections::{BTreeMap,BTreeSet};
pub type Stock=BTreeMap<String,u32>;
const BEAM:usize=6;
const MAX_STEPS:usize=24;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Step<'a>{pub recipe:&'a str,pub grid:Vec<Option<&'a str>>,pub output:&'a str,pub count:u32,pub table:bool,pub width:u8,pub height:u8}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Plan<'a>{pub steps:Vec<Step<'a>>,pub stock:Stock}
struct Search<'a,'b>{catalogue:&'b Catalogue<'a>,table:bool,budget:usize,limited:bool}
fn prune<'a>(states:&mut Vec<Plan<'a>>,limited:&mut bool){
    states.sort_by_key(|s|s.steps.len());
    let mut seen=BTreeSet::new();
    states.retain(|s|seen.insert(s.stock.clone()));
    if states.len()>BEAM{*limited=true;states.truncate(BEAM);}
}
fn take(stock:&mut Stock,id:&str)->bool{
    let Some(n)=stock.get_mut(id)else{return false;};
    if *n==0{return false;}
    *n-=1;if *n==0{stock.remove(id);}true
}
impl<'a> Search<'a,'_>{
    fn charge(&mut self)->bool{if self.budget==0{self.limited=true;false}else{self.budget-=1;true}}
    fn consume(&mut self,mut state:Plan<'a>,id:&str,parents:&BTreeSet<String>)->Vec<Plan<'a>>{
        if !self.charge(){return vec![];}
        if take(&mut state.stock,id){return vec![state];}
        if parents.contains(id){return vec![];}
        if parents.len()>=12||state.steps.len()>=MAX_STEPS{self.limited=true;return vec![];}
        let mut parents=parents.clone();parents.insert(id.to_owned());
        let catalogue=self.catalogue;
        let mut results=vec![];
        for r in catalogue.for_output(id){
            if r.table&&!self.table{continue;}
            if !self.charge(){break;}
            for mut next in self.batch(state.clone(),r,&parents){
                if take(&mut next.stock,id){results.push(next);}
            }
            prune(&mut results,&mut self.limited);
        }
        results
    }
    fn batch(&mut self,state:Plan<'a>,r:&Recipe<'a>,parents:&BTreeSet<String>)->Vec<Plan<'a>>{
        let mut variants=vec![(state,vec![None;r.slots.len()])];
        let mut order:Vec<_>=(0..r.slots.len()).filter(|&i|!r.slots[i].is_empty()).collect();
        order.sort_by_key(|&i|r.slots[i].len());
        for i in order{
            let mut next=vec![];
            for (s,grid) in variants{
                let mut options=r.slots[i].clone();
                options.sort_by_key(|id|!s.stock.contains_key(*id));
                for id in options{
                    if !self.charge(){break;}
                    for candidate in self.consume(s.clone(),id,parents){
                        let mut grid=grid.clone();grid[i]=Some(id);next.push((candidate,grid));
                    }
                    if next.len()>BEAM*4{
                        next.sort_by_key(|(p,_)|p.steps.len());next.truncate(BEAM);self.limited=true;
                    }
                }
            }
            next.sort_by_key(|(p,_)|p.steps.len());
            let mut seen=BTreeSet::new();
            next.retain(|(p,g)|seen.insert((p.stock.clone(),g.clone())));
            if next.len()>BEAM{next.truncate(BEAM);self.limited=true;}
            variants=next;
            if variants.is_empty(){break;}
        }
        let mut results=vec![];
        for (mut p,grid) in variants{
            if p.steps.len()>=MAX_STEPS{self.limited=true;continue;}
            let n=p.stock.entry(r.output.to_owned()).or_default();
            let Some(total)=n.checked_add(r.count)else{self.limited=true;continue;};*n=total;
            p.steps.push(Step{recipe:r.id,grid,output:r.output,count:r.count,table:r.table,width:r.width,height:r.height});
            results.push(p);
        }
        results
    }
}
/// Manufacture additional units, preserving preexisting target stock.
/// Whole recipe batches may leave surplus. Native preflight must verify
/// components, remainders and exact recipe identity.
pub fn more<'a>(catalogue:&Catalogue<'a>,stock:&Stock,target:&str,quantity:u32,table:bool)->Result<Plan<'a>,Error>{
    if !crate::slot_knowledge::valid(target)||target=="minecraft:air"||!(1..=64).contains(&quantity)||stock.len()>2048{return Err(Error::Invalid);}
    let mut initial=stock.clone();initial.retain(|_,n|*n>0);
    let reserved=initial.remove(target).unwrap_or(0);
    let mut search=Search{catalogue,table,budget:12_000,limited:false};
    let mut states=vec![Plan{steps:vec![],stock:initial}];
    for _ in 0..quantity{
        let mut next=vec![];
        for state in states{next.extend(search.consume(state,target,&BTreeSet::new()));}
        prune(&mut next,&mut search.limited);
        if next.is_empty(){return Err(if search.limited{Error::Budget}else{Error::Missing});}
        states=next;
    }
    let mut plan=states.remove(0);
    let n=plan.stock.entry(target.to_owned()).or_default();
    *n=n.checked_add(reserved).and_then(|n|n.checked_add(quantity)).ok_or(Error::Invalid)?;
    Ok(plan)
}
#[cfg(test)]
mod tests{
 use super::*;
 const DATA:&str="MIRA-SLOT-REFERENCE-V1\nx:planks\tx:planks\t4\thand\t1\t1\tx:log_a|x:log_b\nx:sticks\tx:sticks\t4\thand\t1\t2\tx:planks;x:planks\nx:tool\tx:tool\t1\ttable\t3\t3\tx:ore;x:ore;x:ore;-;x:sticks;-;-;x:sticks;-\n";
 #[test]fn unseen_goal_multistep(){
  let c=Catalogue::parse(DATA).unwrap();let p=more(&c,&Stock::from([("x:log_b".into(),1),("x:ore".into(),3)]),"x:tool",1,true).unwrap();
  assert_eq!(p.steps.iter().map(|s|s.recipe).collect::<Vec<_>>(),vec!["x:planks","x:sticks","x:tool"]);
  assert_eq!(p.stock,Stock::from([("x:planks".into(),2),("x:sticks".into(),2),("x:tool".into(),1)]));
 }
 #[test]fn conserve_original_target_and_round_batch(){
  let c=Catalogue::parse(DATA).unwrap();let p=more(&c,&Stock::from([("x:log_a".into(),1),("x:planks".into(),7)]),"x:planks",3,false).unwrap();
  assert_eq!(p.stock["x:planks"],11);assert_eq!(p.steps.len(),1);
 }
 #[test]fn insufficient_or_station_absent(){
  let c=Catalogue::parse(DATA).unwrap();
  assert_eq!(more(&c,&Stock::new(),"x:tool",1,true),Err(Error::Missing));
  assert_eq!(more(&c,&Stock::from([("x:log_b".into(),1),("x:ore".into(),3)]),"x:tool",1,false),Err(Error::Missing));
 }
 #[test]fn cyclic_without_seed_fails(){
  let c=Catalogue::parse("MIRA-SLOT-REFERENCE-V1\nx:a\tx:a\t1\thand\t1\t1\tx:b\nx:b\tx:b\t1\thand\t1\t1\tx:a\n").unwrap();
  assert_eq!(more(&c,&Stock::new(),"x:a",1,false),Err(Error::Missing));
 }
 #[test]fn backtracks_alternatives(){
  let c=Catalogue::parse("MIRA-SLOT-REFERENCE-V1\nx:r\tx:o\t1\thand\t2\t1\tx:a|x:b;x:a\n").unwrap();
  let p=more(&c,&Stock::from([("x:a".into(),1),("x:b".into(),1)]),"x:o",1,false).unwrap();
  assert_eq!(p.steps[0].grid,vec![Some("x:b"),Some("x:a")]);
 }
 #[test]fn step_cap(){
  let c=Catalogue::parse("MIRA-SLOT-REFERENCE-V1\nx:r\tx:o\t1\thand\t1\t1\tx:a\n").unwrap();
  assert_eq!(more(&c,&Stock::from([("x:a".into(),64)]),"x:o",25,false),Err(Error::Budget));
 }
}
