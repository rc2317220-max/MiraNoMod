//! Historical observations; never a source of current visibility, ownership or action permission.
use std::{collections::BTreeMap,fs::{self,File,OpenOptions},io::{self,Read,Write},path::Path};
pub type Cell=[i32;3];
const CAP:usize=256;
const MAX_BYTES:u64=32*1024;
const FRESH:u64=1200; // 60 s at 20 TPS; historical hints only.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Kind { Wood, Stone }
impl Kind{
    pub fn from_block(id:&str)->Option<Self>{match id{
        "minecraft:oak_log"|"minecraft:oak_wood"=>Some(Self::Wood),
        "minecraft:stone"|"minecraft:cobblestone"=>Some(Self::Stone),_=>None,
    }}
    pub fn label(self)->&'static str{match self{Self::Wood=>"carvalho",Self::Stone=>"pedra"}}
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Hint{pub at:Cell,pub kind:Kind,pub age:u64}
impl Hint{pub fn recent(&self)->bool{self.age<=FRESH}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Memory{owner:u128,entries:BTreeMap<(String,Cell),(Kind,u64)>}
fn invalid()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"invalid Mira spatial memory")}
fn valid_dim(d:&str)->bool{!d.is_empty()&&d.len()<=96&&d.split_once(':').is_some_and(|(a,b)|!a.is_empty()&&!b.is_empty()&&!b.contains(':'))&&d.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b':'|b'_'|b'-'|b'.'|b'/'))}
fn valid_cell(p:Cell)->bool{p[0].unsigned_abs()<=30_000_000&&p[2].unsigned_abs()<=30_000_000&&p[1].unsigned_abs()<=4096}
impl Memory{
    pub fn new(owner:u128)->io::Result<Self>{if owner==0{return Err(invalid());}Ok(Self{owner,entries:BTreeMap::new()})}
    /// Only call for a confirmed, visible first ray hit. A different observed
    /// block invalidates the old resource. Unobserved positions are untouched.
    pub fn observe(&mut self,dim:&str,at:Cell,kind:Option<Kind>,tick:u64){
        if !valid_dim(dim)||!valid_cell(at){return;}
        let key=(dim.to_owned(),at);
        if let Some(k)=kind{self.entries.insert(key,(k,tick));}else{self.entries.remove(&key);}
        if self.entries.len()>CAP{
            if let Some(key)=self.entries.iter().min_by_key(|(p,(_,t))|(*t,*p)).map(|(p,_)|p.clone()){self.entries.remove(&key);}
        }
    }
    /// A world clock rewind cannot promote a future observation to current knowledge.
    pub fn reconcile_clock(&mut self,dim:&str,tick:u64){self.entries.retain(|(d,_),(_,t)|d!=dim||*t<=tick);}
    pub fn nearest(&self,dim:&str,origin:Cell,kind:Kind,tick:u64)->Option<Hint>{
        self.entries.iter().filter_map(|((d,p),(k,t))|{
            if d!=dim||*k!=kind{return None;}
            let age=tick.checked_sub(*t)?;
            let distance=p.iter().zip(origin).map(|(a,b)|u64::from(a.abs_diff(b))).sum::<u64>();
            Some((age>FRESH,distance,age,*p))
        }).min().map(|(_,_,age,at)|Hint{at,kind,age})
    }
    fn encode(&self)->String{
        let mut out=format!("MIRA-SPATIAL-V1 {:032x}\n",self.owner);
        for ((d,[x,y,z]),(k,t)) in &self.entries{out.push_str(&format!("{d} {x} {y} {z} {} {t}\n",if *k==Kind::Wood{"w"}else{"s"}));}
        out
    }
    fn decode(text:&str,owner:u128)->io::Result<Self>{
        let mut m=Self::new(owner)?;
        let mut lines=text.lines();
        if !text.ends_with('\n')||lines.next()!=Some(format!("MIRA-SPATIAL-V1 {owner:032x}").as_str()){return Err(invalid());}
        for l in lines{
            let fields:Vec<_>=l.split_ascii_whitespace().collect();
            let [dim,x,y,z,k,t]=fields.as_slice()else{return Err(invalid());};
            let p=[x.parse().map_err(|_|invalid())?,y.parse().map_err(|_|invalid())?,z.parse().map_err(|_|invalid())?];
            let kind=match *k{"w"=>Kind::Wood,"s"=>Kind::Stone,_=>return Err(invalid())};
            let tick=t.parse().map_err(|_|invalid())?;
            if !valid_dim(dim)||!valid_cell(p)||m.entries.len()>=CAP||m.entries.insert((dim.to_string(),p),(kind,tick)).is_some(){return Err(invalid());}
        }
        Ok(m)
    }
    fn path(world:&Path)->std::path::PathBuf{world.join("sunrise-mod-data/mira/memory/resources.v1")}
    pub fn load(world:&Path,owner:u128)->io::Result<Self>{
        let f=match File::open(Self::path(world)){Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Self::new(owner),Err(e)=>return Err(e)};
        let mut b=Vec::new();f.take(MAX_BYTES+1).read_to_end(&mut b)?;
        if b.len() as u64>MAX_BYTES{return Err(invalid());}
        Self::decode(std::str::from_utf8(&b).map_err(|_|invalid())?,owner)
    }
    /// Single server-thread writer. A stale temp is not removed automatically;
    /// no blind replacement of a corrupt/mismatched existing record.
    pub fn save(&self,world:&Path)->io::Result<()>{
        let _=Self::load(world,self.owner)?;
        let dest=Self::path(world);let dir=dest.parent().ok_or_else(invalid)?;
        let bytes=self.encode();if bytes.len() as u64>MAX_BYTES{return Err(invalid());}
        fs::create_dir_all(dir)?;
        let temp=dir.join("resources.v1.pending");
        let mut f=OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(bytes.as_bytes())?;f.sync_all()?;drop(f);
        fs::rename(&temp,&dest)?;File::open(dir)?.sync_all()
    }
}
#[cfg(test)]mod tests{
 use super::*;
 const D:&str="minecraft:overworld";const N:&str="minecraft:the_nether";
 fn m()->Memory{Memory::new(7).unwrap()}
 #[test]fn exact_classification(){assert_eq!(Kind::from_block("minecraft:oak_log"),Some(Kind::Wood));assert_eq!(Kind::from_block("minecraft:oak_planks"),None);}
 #[test]fn scope(){let mut a=m();a.observe(N,[1,2,3],Some(Kind::Stone),10);assert!(a.nearest(D,[0;3],Kind::Stone,10).is_none());}
 #[test]fn observed_replacement_invalidates(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),10);a.observe(D,[1,2,3],Some(Kind::Stone),11);assert!(a.nearest(D,[0;3],Kind::Wood,11).is_none());assert!(a.nearest(D,[0;3],Kind::Stone,11).is_some());}
 #[test]fn confirmed_nonresource_invalidates(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),10);a.observe(D,[1,2,3],None,11);assert!(a.nearest(D,[0;3],Kind::Wood,11).is_none());}
 #[test]fn old_hint_not_fresh(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Stone),10);assert!(!a.nearest(D,[0;3],Kind::Stone,1211).unwrap().recent());}
 #[test]fn recent_preferred_over_stale(){let mut a=m();a.observe(D,[1,0,0],Some(Kind::Stone),1);a.observe(D,[8,0,0],Some(Kind::Stone),2000);assert_eq!(a.nearest(D,[0;3],Kind::Stone,2001).unwrap().at,[8,0,0]);}
 #[test]fn rewind_ignores_future(){let mut a=m();a.observe(D,[1,0,0],Some(Kind::Stone),100);assert!(a.nearest(D,[0;3],Kind::Stone,99).is_none());a.reconcile_clock(D,99);assert!(a.nearest(D,[0;3],Kind::Stone,101).is_none());}
 #[test]fn bounded_eviction(){let mut a=m();for x in 0..300{a.observe(D,[x,0,0],Some(Kind::Stone),x as u64);}assert_eq!(a.entries.len(),CAP);assert_eq!(a.nearest(D,[0;3],Kind::Stone,300).unwrap().at,[44,0,0]);}
 #[test]fn roundtrip(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),10);a.observe(N,[-1,2,3],Some(Kind::Stone),20);assert_eq!(Memory::decode(&a.encode(),7).unwrap(),a);}
 #[test]fn wrong_owner_and_schema(){let a=m();assert!(Memory::decode(&a.encode(),8).is_err());assert!(Memory::decode("MIRA-SPATIAL-V2\n",7).is_err());}
 #[test]fn malformed_duplicate(){let a=m();let row="minecraft:overworld 1 2 3 w 10\n";assert!(Memory::decode(&(a.encode()+row+row),7).is_err());}
 #[test]fn invalid_coordinates_dimension(){let mut a=m();a.observe("bad dimension",[0;3],Some(Kind::Stone),0);a.observe(D,[i32::MIN,0,0],Some(Kind::Stone),0);assert!(a.entries.is_empty());}
 #[test]fn pending_write_does_not_replace_existing(){let w=std::env::temp_dir().join(format!("mira-spatial-pending-{}",std::process::id()));fs::create_dir(&w).unwrap();let a=m();a.save(&w).unwrap();let old=fs::read(Memory::path(&w)).unwrap();let temp=Memory::path(&w).with_file_name("resources.v1.pending");fs::write(&temp,b"partial").unwrap();let mut b=a.clone();b.observe(D,[2,2,3],Some(Kind::Stone),10);assert!(b.save(&w).is_err());assert_eq!(fs::read(Memory::path(&w)).unwrap(),old);assert_eq!(fs::read(temp).unwrap(),b"partial");fs::remove_dir_all(w).unwrap();}
 #[test]fn bounded_file_read(){let w=std::env::temp_dir().join(format!("mira-spatial-large-{}",std::process::id()));fs::create_dir(&w).unwrap();let p=Memory::path(&w);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,vec![b'x';MAX_BYTES as usize+1]).unwrap();assert!(Memory::load(&w,7).is_err());fs::remove_dir_all(w).unwrap();}
  #[test]fn disk_preserves_and_rejects_corruption(){let world=std::env::temp_dir().join(format!("mira-spatial-{}",std::process::id()));fs::create_dir(&world).unwrap();let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),10);a.save(&world).unwrap();assert_eq!(Memory::load(&world,7).unwrap(),a);a.observe(D,[2,2,3],Some(Kind::Stone),11);a.save(&world).unwrap();assert_eq!(Memory::load(&world,7).unwrap(),a);fs::write(Memory::path(&world),b"corrupt").unwrap();assert!(a.save(&world).is_err());assert_eq!(fs::read(Memory::path(&world)).unwrap(),b"corrupt");fs::remove_dir_all(world).unwrap();}
  #[test]fn nearest_returns_none_for_unknown_kind(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),10);assert!(a.nearest(D,[0;3],Kind::Stone,10).is_none());}
  #[test]fn observe_rejects_invalid_dimension(){let mut a=m();a.observe("invalid",[1,2,3],Some(Kind::Wood),10);assert!(a.entries.is_empty());}
  #[test]fn observe_rejects_out_of_bounds_coordinates(){let mut a=m();a.observe(D,[30000001,0,0],Some(Kind::Wood),10);assert!(a.entries.is_empty());}
  #[test]fn reconcile_clock_removes_future_entries(){let mut a=m();a.observe(D,[1,2,3],Some(Kind::Wood),100);a.reconcile_clock(D,50);assert!(a.nearest(D,[0;3],Kind::Wood,100).is_none());}
}
