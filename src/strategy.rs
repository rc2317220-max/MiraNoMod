//! Advisory, source-attributed graph. Never grants execution or treats a
//! tutorial's requirements as proven engine rules. No Host access.
use std::collections::{BTreeMap,BTreeSet};
const DATA:&str=include_str!("../knowledge/strategy.tsv");
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Rule<'a>{pub id:&'a str,pub outputs:Vec<&'a str>,pub needs:Vec<&'a str>,pub category:&'a str,pub note:&'a str,pub source:&'a str}
pub struct Graph<'a>{rules:Vec<Rule<'a>>,index:BTreeMap<&'a str,Vec<usize>>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Proposal<'a>{pub steps:Vec<&'a str>,pub missing:BTreeSet<&'a str>}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=96&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'-')}
impl<'a> Graph<'a>{
 pub fn parse(data:&'a str)->Option<Self>{
  if data.len()>262144{return None;}
  let mut lines=data.lines();if lines.next()!=Some("MIRA-STRATEGY-V1"){return None;}
  let mut rules=Vec::new();let mut index:BTreeMap<&str,Vec<usize>>=BTreeMap::new();let mut seen=BTreeSet::new();
  for l in lines{
   let x:Vec<_>=l.split('\t').collect();
   if x.len()!=6||rules.len()>=512||!token(x[0])||!seen.insert(x[0])||!token(x[3])||x[4].is_empty()||x[4].len()>1024||!token(x[5]){return None;}
   let outputs:Vec<_>=x[1].split(',').collect();let needs:Vec<_>=x[2].split(',').collect();
   if outputs.len()>8||needs.len()>16||!outputs.iter().chain(&needs).all(|v|token(v)){return None;}
   for &o in &outputs{index.entry(o).or_default().push(rules.len());}
   rules.push(Rule{id:x[0],outputs,needs,category:x[3],note:x[4],source:x[5]});
  }
  Some(Self{rules,index})
 }
 pub fn for_goal(&self,goal:&str)->Vec<&Rule<'a>>{
  self.index.get(goal).into_iter().flatten().map(|&i|&self.rules[i]).collect()
 }
 pub fn rule(&self,id:&str)->Option<&Rule<'a>>{self.rules.iter().find(|r|r.id==id)}
 /// Bounded dependency alternatives. Requirements are symbolic, not
 /// quantities or consumed stock; no prediction of throughput or success.
 /// Return no plan when the search budget is exhausted, never a partial
 /// result marked as complete. Unknown leaves remain explicit.
 pub fn propose(&self,goal:&'a str,available:&BTreeSet<&str>)->Option<Vec<Proposal<'a>>>{
  let mut budget=2048;let mut visiting=BTreeSet::new();
  self.expand(goal,available,&mut visiting,&mut budget,0)
 }
 fn expand(&self,goal:&'a str,available:&BTreeSet<&str>,visiting:&mut BTreeSet<&'a str>,budget:&mut usize,depth:usize)->Option<Vec<Proposal<'a>>>{
  if *budget==0||depth>16{return None;}*budget-=1;
  if available.contains(goal){return Some(vec![Proposal{steps:vec![],missing:BTreeSet::new()}]);}
  if visiting.contains(goal){return Some(vec![]);}
  let Some(ids)=self.index.get(goal)else{return Some(vec![Proposal{steps:vec![],missing:BTreeSet::from([goal])}]);};
  visiting.insert(goal);let mut alternatives=Vec::new();
  for &idx in ids{
   let r=&self.rules[idx];let mut acc=vec![Proposal{steps:vec![],missing:BTreeSet::new()}];
   for &need in &r.needs{
    let sub=self.expand(need,available,visiting,budget,depth+1)?;
    let mut next=Vec::new();
    for a in &acc{for b in &sub{
     if *budget==0{return None;}*budget-=1;
     let mut p=a.clone();
     for &s in &b.steps{if !p.steps.contains(&s){p.steps.push(s);}}
     p.missing.extend(b.missing.iter().copied());
     if p.steps.len()<=64{next.push(p);}
    }}
    next.sort_by_key(|p|(p.missing.len(),p.steps.len()));next.dedup();next.truncate(12);acc=next;
   }
   for mut p in acc{if !p.steps.contains(&r.id){p.steps.push(r.id);}alternatives.push(p);}
   alternatives.sort_by_key(|p|(p.missing.len(),p.steps.len()));alternatives.dedup();alternatives.truncate(12);
  }
  visiting.remove(goal);Some(alternatives)
 }
}
pub fn bundled()->Option<Graph<'static>>{Graph::parse(DATA)}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn alternative_emerald_chains(){let g=bundled().unwrap();let p=g.propose("emerald",&BTreeSet::new()).unwrap();assert!(p.iter().any(|p|p.steps.contains(&"bamboo")&&p.steps.contains(&"trade_sticks")));assert!(p.iter().any(|p|p.steps.contains(&"cane")&&p.steps.contains(&"trade_paper")));}
 #[test]fn unknown_not_invented(){let g=bundled().unwrap();assert_eq!(g.propose("diamond",&BTreeSet::new()).unwrap()[0].missing,BTreeSet::from(["diamond"]));}
 #[test]fn available_inputs_reused(){let g=bundled().unwrap();let p=g.propose("emerald",&BTreeSet::from(["sticks","fletcher","reachable_workstation","available_trade"])).unwrap();assert_eq!(p[0].steps,vec!["trade_sticks"]);assert!(p[0].missing.is_empty());}
 #[test]fn conflicting_iron_sources_retained(){let g=bundled().unwrap();assert_eq!(g.for_goal("iron_ingot").len(),2);assert!(g.for_goal("iron_ingot").iter().all(|r|r.category=="hypothesis"));}
 #[test]fn cycle_does_not_assert_success(){let g=Graph::parse("MIRA-STRATEGY-V1\na\tx\ty\tadvice\tnote\tsource\nb\ty\tx\tadvice\tnote\tsource").unwrap();assert!(g.propose("x",&BTreeSet::new()).unwrap().is_empty());}
 #[test]fn invalid_source_format(){assert!(Graph::parse("MIRA-STRATEGY-V1\na\tx\ty\tadvice\tnote\t../bad").is_none());}
}
