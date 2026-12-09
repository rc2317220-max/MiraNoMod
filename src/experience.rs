//! Pure, bounded empirical strategy estimates. A learned preference never grants
//! permission or establishes an action's preconditions. No world I/O.
use std::collections::BTreeMap;
use std::fs::{self,File,OpenOptions};
use std::io::{self,Read,Write};
use std::path::{Path,PathBuf};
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
    pub fn successes(self)->u32{self.success}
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
/// Task families recorded from real, verified job outcomes. Values are part of the
/// on-disk format: append new families, never renumber.
pub mod family{pub const MINE:u64=1;pub const BUILD:u64=2;pub const COLLECT:u64=3;pub const ROAM:u64=4;}
/// Generation for task-level evidence (not tied to a catalogue snapshot).
pub const TASK_GENERATION:u64=1;
/// Stable 64-bit FNV-1a of a semantic label, used as strategy id across versions.
pub fn intern(label:&str)->u64{label.bytes().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(b)).wrapping_mul(0x100000001b3))}
impl Key{pub fn task(family:u64,strategy:&str)->Self{Key{generation:TASK_GENERATION,context:family,strategy:intern(strategy)}}}
fn invalid()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"invalid experience journal")}
const HEADER:&str="MIRA-EXPERIENCE-V1";
const MAX_BYTES:u64=128*1024;
#[derive(Default,Debug,PartialEq)]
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
    /// One plain PT-BR sentence about a task's verified record, once there is evidence.
    pub fn describe(&self,key:Key,label:&str)->Option<String>{
        let s=self.estimate(key);let n=s.samples();
        if n==0{return None;}
        let rate=s.success*100/n;
        let secs=s.average_ticks().map_or(0,|t|t/20);
        Some(format!("{label}: {n} tentativa{} verificada{}, {rate}% concluída{} com sucesso, em média {secs}s.",
            if n==1{""}else{"s"},if n==1{""}else{"s"},if s.success==1{""}else{"s"}))
    }
    /// The best-evidenced cases first, at most `limit`.
    pub fn strongest(&self,limit:usize)->Vec<(Key,Stats)>{
        let mut v:Vec<_>=self.cases.iter().map(|(k,s)|(*k,*s)).collect();
        v.sort_by_key(|(k,s)|(std::cmp::Reverse(s.samples()),*k));v.truncate(limit);v
    }
    pub fn encode(&self,owner:u128)->String{
        let mut out=format!("{HEADER} {owner:032x}\n");
        for (k,s) in &self.cases{out.push_str(&format!("{} {} {} {} {} {}\n",k.generation,k.context,k.strategy,s.success,s.failure,s.ticks));}
        out
    }
    pub fn decode(text:&str,owner:u128)->io::Result<Self>{
        let mut lines=text.lines();
        let head=lines.next().ok_or_else(invalid)?;
        if head!=format!("{HEADER} {owner:032x}"){return Err(invalid());}
        let mut e=Self::default();
        for l in lines{
            let f:Vec<u64>=l.split_ascii_whitespace().map(str::parse).collect::<Result<_,_>>().map_err(|_|invalid())?;
            let [g,c,st,ok,bad,t]=f.as_slice()else{return Err(invalid());};
            let key=Key{generation:*g,context:*c,strategy:*st};
            let stats=Stats{success:u32::try_from(*ok).map_err(|_|invalid())?,failure:u32::try_from(*bad).map_err(|_|invalid())?,ticks:*t};
            if stats.samples()>WINDOW*2||e.cases.len()>=MAX_CASES||e.cases.insert(key,stats).is_some(){return Err(invalid());}
        }
        Ok(e)
    }
    fn path(world:&Path)->PathBuf{world.join("sunrise-mod-data/mira/memory/experience.v1")}
    /// Missing journal means no experience yet; a corrupt or foreign one is an error.
    pub fn load(world:&Path,owner:u128)->io::Result<Self>{
        let f=match File::open(Self::path(world)){Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(Self::default()),Err(e)=>return Err(e)};
        let mut b=Vec::new();f.take(MAX_BYTES+1).read_to_end(&mut b)?;
        if b.len() as u64>MAX_BYTES{return Err(invalid());}
        Self::decode(std::str::from_utf8(&b).map_err(|_|invalid())?,owner)
    }
    /// Write-then-rename; refuses to replace a journal that no longer decodes for this owner.
    pub fn save(&self,world:&Path,owner:u128)->io::Result<()>{
        let _=Self::load(world,owner)?;
        let dest=Self::path(world);let dir=dest.parent().ok_or_else(invalid)?;
        fs::create_dir_all(dir)?;
        let temp=dir.join("experience.v1.tmp");
        let mut f=OpenOptions::new().write(true).create(true).truncate(true).open(&temp)?;
        f.write_all(self.encode(owner).as_bytes())?;f.sync_all()?;drop(f);
        fs::rename(&temp,&dest)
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
    #[test]fn journal_roundtrip_owner_and_corruption(){
        let mut e=Experience::default();
        e.observe(Key::task(family::MINE,"stone"),Outcome::ConfirmedSuccess,400);
        e.observe(Key::task(family::MINE,"stone"),Outcome::ConfirmedFailure,200);
        e.observe(Key::task(family::BUILD,"house"),Outcome::ConfirmedSuccess,1200);
        let text=e.encode(7);
        assert_eq!(Experience::decode(&text,7).unwrap(),e);
        assert!(Experience::decode(&text,8).is_err());
        assert!(Experience::decode(&(text.clone()+"1 2 x 4 5 6\n"),7).is_err());
        let dup=text.lines().nth(1).unwrap().to_string()+"\n";
        assert!(Experience::decode(&(text+&dup),7).is_err());
        let dir=std::env::temp_dir().join(format!("mira-exp-{}",std::process::id()));let _=fs::remove_dir_all(&dir);fs::create_dir_all(&dir).unwrap();
        assert_eq!(Experience::load(&dir,7).unwrap().len(),0);
        e.save(&dir,7).unwrap();assert_eq!(Experience::load(&dir,7).unwrap(),e);
        assert!(e.save(&dir,9).is_err(),"a foreign journal is never overwritten");
        let _=fs::remove_dir_all(&dir);
    }
    #[test]fn describes_and_ranks_real_evidence(){
        let mut e=Experience::default();let k=Key::task(family::MINE,"stone");
        assert!(e.describe(k,"Pedra").is_none());
        for _ in 0..3{e.observe(k,Outcome::ConfirmedSuccess,400);}e.observe(k,Outcome::ConfirmedFailure,400);
        e.observe(Key::task(family::BUILD,"x"),Outcome::ConfirmedSuccess,20);
        assert_eq!(e.describe(k,"Pedra").unwrap(),"Pedra: 4 tentativas verificadas, 75% concluídas com sucesso, em média 20s.");
        assert_eq!(e.strongest(1)[0].0,k);
        assert_ne!(intern("a"),intern("b"));assert_eq!(intern("stone"),intern("stone"));
    }
    #[test]fn bounded_store_preserves_existing_cases(){
        let mut e=Experience::default();
        for i in 0..MAX_CASES as u64{assert!(e.observe(k(i),Outcome::ConfirmedSuccess,1));}
        assert!(!e.observe(k(MAX_CASES as u64),Outcome::ConfirmedSuccess,1));
        assert!(e.observe(k(1),Outcome::ConfirmedFailure,1));
        assert_eq!(e.len(),MAX_CASES);
    }
}
