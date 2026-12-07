//! Bounded, single-pending request per authenticated session. Wall-clock
/// expiry prevents executing old chat after a paused server resumes.
use std::collections::VecDeque;

pub struct Queue<K,V>{entries:VecDeque<(K,V,u64)>,limit:usize}
impl<K:Eq,V> Queue<K,V>{
    pub fn new(limit:usize)->Self{Self{entries:VecDeque::new(),limit}}
    pub fn purge(&mut self,now:u64){self.entries.retain(|(_,_,until)|now<*until);}
    pub fn insert(&mut self,key:K,value:V,now:u64,ttl:u64)->bool{
        self.purge(now);
        if ttl==0||self.entries.len()>=self.limit||self.entries.iter().any(|(k,_,_)|k==&key){return false;}
        self.entries.push_back((key,value,now.saturating_add(ttl)));true
    }
    pub fn take_matching(&mut self,now:u64,max:usize,mut matches:impl FnMut(&V)->bool)->Vec<V>{
        self.purge(now);
        let mut out=Vec::new();
        let mut remaining=VecDeque::new();
        while let Some((k,v,until))=self.entries.pop_front(){
            if out.len()<max&&matches(&v){out.push(v);}else{remaining.push_back((k,v,until));}
        }
        self.entries=remaining;out
    }
    pub fn clear(&mut self){self.entries.clear();}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn no_overwrite(){let mut q=Queue::new(3);assert!(q.insert(1,"first",0,10));assert!(!q.insert(1,"second",1,10));assert_eq!(q.take_matching(2,3,|_|true),vec!["first"]);}
 #[test]fn expires_at_deadline(){let mut q=Queue::new(1);assert!(q.insert(1,1,3,2));assert!(q.take_matching(5,1,|_|true).is_empty());}
 #[test]fn bounded(){let mut q=Queue::new(2);assert!(q.insert(1,1,0,10));assert!(q.insert(2,2,0,10));assert!(!q.insert(3,3,0,10));}
 #[test]fn other_level_remains_pending(){let mut q=Queue::new(3);q.insert(1,1,0,10);q.insert(2,2,0,10);assert_eq!(q.take_matching(1,2,|v|*v==2),vec![2]);assert_eq!(q.take_matching(2,2,|_|true),vec![1]);}
 #[test]fn max_drain_and_order(){let mut q=Queue::new(3);for i in 1..=3{q.insert(i,i,0,10);}assert_eq!(q.take_matching(1,2,|_|true),vec![1,2]);assert_eq!(q.take_matching(1,2,|_|true),vec![3]);}
 #[test]fn server_stop_discards(){let mut q=Queue::new(1);q.insert(1,1,0,10);q.clear();assert!(q.take_matching(1,1,|_|true).is_empty());}
}
