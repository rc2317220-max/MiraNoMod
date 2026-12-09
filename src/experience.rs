//! Pure, bounded empirical strategy estimates. A learned preference never grants
//! permission or establishes an action's preconditions. No world I/O.
use std::collections::BTreeMap;
pub const MAX_CASES:usize=1024;
const MAX_TICKS:u32=72_000;
const WINDOW:u32=256;
/// Keys must be scoped by the caller to one world/profile. Generation is the
/// active knowledge snapshot; context and strategy are interned semantic IDs.
#[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd)]
pub struct Key{pub generation:u64,pub context:u64,pub strategy:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Outcome{ConfirmedSuccess,ConfirmedFailure,Uncertain,Cancelled}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Stats{success:u32,failure:u32,ticks:u64}
impl Stats{
    pub fn samples(self)->u32{self.success+self.failure}
    /// Beta(1,1) smoothing, in thousandths. Unseen strategies start neutral.
    pub fn success_permille(self)->u32{(self.success+1)*1000/(self.samples()+2)}
    pub fn average_ticks(self)->Option<u32>{
        let n=self.samples();
        (n!=0).then(||(self.ticks/u64::from(n)) as u32)
    }
    fn observe(&mut self,outcome:Outcome,ticks:u32){
        if self.samples()>=WINDOW{
            self.success/=2;self.failure/=2;self.ticks/=2;
        }
        match outcome{Outcome::ConfirmedSuccess=>self.success+=1,Outcome::ConfirmedFailure=>self.failure+=1,_=>return}
        self.ticks+=u64::from(ticks);
    }
}
#[derive(Default,Debug)]
pub struct Experience{cases:BTreeMap<Key,Stats>}
impl Experience{
    /// Return false for non-evidence, malformed or unadmitted observations.
    /// Full stores decline new keys instead of silently replacing learned cases.
    pub fn observe(&mut self,key:Key,outcome:Outcome,ticks:u32)->bool{
        if !matches!(outcome,Outcome::ConfirmedSuccess|Outcome::ConfirmedFailure)||ticks==0||ticks>MAX_TICKS{return false;}
        if !self.cases.contains_key(&key)&&self.cases.len()>=MAX_CASES{return false;}
        self.cases.entry(key).or_default().observe(outcome,ticks);true
    }
    pub fn estimate(&self,key:Key)->Stats{self.cases.get(&key).copied().unwrap_or_default()}
    pub fn len(&self)->usize{self.cases.len()}
    /// Only strategies that passed current hard constraints may be supplied.
    /// Learned evidence adjusts their expected time cost, never admits an action.
    /// Missing evidence uses the caller's baseline. Lower score is preferred.
    pub fn expected_cost(&self,key:Key,baseline_ticks:u32)->u64{
        let s=self.estimate(key);
        let duration=s.average_ticks().unwrap_or(baseline_ticks.max(1));
        u64::from(duration)*1000/u64::from(s.success_permille().max(1))
    }
    /// Old catalogue facts do not become evidence for a new version.
    pub fn retain_generation(&mut self,generation:u64){self.cases.retain(|k,_|k.generation==generation);}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn k(strategy:u64)->Key{Key{generation:1,context:3,strategy}}
    #[test]fn learns_from_verified_outcomes_not_a_fixed_ranking(){
        let mut e=Experience::default();
        assert_eq!(e.expected_cost(k(1),20),e.expected_cost(k(2),20));
        for _ in 0..8{assert!(e.observe(k(1),Outcome::ConfirmedSuccess,20));assert!(e.observe(k(2),Outcome::ConfirmedFailure,20));}
        assert!(e.expected_cost(k(1),20)<e.expected_cost(k(2),20));
    }
    #[test]fn adapts_to_changed_performance(){
        let mut e=Experience::default();
        for _ in 0..32{e.observe(k(1),Outcome::ConfirmedSuccess,20);}
        for _ in 0..512{e.observe(k(1),Outcome::ConfirmedFailure,20);}
        assert!(e.estimate(k(1)).success_permille()<500);
    }
    #[test]fn uncertain_and_cancelled_do_not_teach(){
        let mut e=Experience::default();
        for o in [Outcome::Uncertain,Outcome::Cancelled]{assert!(!e.observe(k(1),o,20));}
        assert_eq!(e.len(),0);
        assert!(!e.observe(k(1),Outcome::ConfirmedSuccess,0));
        assert!(!e.observe(k(1),Outcome::ConfirmedSuccess,MAX_TICKS+1));
    }
    #[test]fn context_and_generation_are_distinct(){
        let mut e=Experience::default();e.observe(k(1),Outcome::ConfirmedSuccess,20);
        assert_eq!(e.estimate(Key{context:4,..k(1)}).samples(),0);
        assert_eq!(e.estimate(Key{generation:2,..k(1)}).samples(),0);
        e.retain_generation(2);assert_eq!(e.len(),0);
    }
    #[test]fn bounded_store_preserves_existing_cases(){
        let mut e=Experience::default();
        for i in 0..MAX_CASES as u64{assert!(e.observe(k(i),Outcome::ConfirmedSuccess,1));}
        assert!(!e.observe(k(MAX_CASES as u64),Outcome::ConfirmedSuccess,1));
        assert!(e.observe(k(1),Outcome::ConfirmedFailure,1));
        assert_eq!(e.len(),MAX_CASES);
    }
}
