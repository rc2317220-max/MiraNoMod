//! World-scoped historical farm observations. Hints never authorize actions.
use std::{collections::BTreeMap,fs::{self,File,OpenOptions},io::{self,Read,Write},path::Path};
pub type Pos=[i32;3];
const CAP:usize=512;
const MAX:u64=64*1024;
#[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd)]
pub enum Kind{Water,Spawner,Dark}
impl Kind{fn code(self)->&'static str{match self{Self::Water=>"w",Self::Spawner=>"s",Self::Dark=>"d"}}}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Hint{pub at:Pos,pub age:u64}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Memory{owner:u128,records:BTreeMap<(String,Pos,Kind),u64>}
fn invalid()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"invalid farm memory")}
fn valid(dim:&str,p:Pos)->bool{dim.len()<=96&&dim.split_once(':').is_some_and(|(a,b)|!a.is_empty()&&!b.is_empty()&&!b.contains(':'))&&dim.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b':'|b'_'|b'-'|b'.'|b'/'))&&p[0].unsigned_abs()<=30_000_000&&p[2].unsigned_abs()<=30_000_000&&p[1].unsigned_abs()<=4096}
impl Memory{
 pub fn new(owner:u128)->io::Result<Self>{if owner==0{return Err(invalid());}Ok(Self{owner,records:BTreeMap::new()})}
 pub fn rewind(&mut self,dim:&str,tick:u64){self.records.retain(|(d,_,_),t|d!=dim||*t<=tick);}
 /// Call only for a confirmed observation of this specific property.
 pub fn observe(&mut self,dim:&str,p:Pos,k:Kind,present:bool,tick:u64){
    if !valid(dim,p){return;}let key=(dim.to_owned(),p,k);
    if present{self.records.insert(key,tick);}else{self.records.remove(&key);}
    if self.records.len()>CAP{if let Some(key)=self.records.iter().min_by_key(|(k,t)|(**t,*k)).map(|(k,_)|k.clone()){self.records.remove(&key);}}
 }
 pub fn nearest(&self,dim:&str,origin:Pos,k:Kind,tick:u64,exclude:&[Pos])->Option<Hint>{
    self.records.iter().filter_map(|((d,p,kind),t)|{
      if d!=dim||*kind!=k||exclude.contains(p){return None;}
      let age=tick.checked_sub(*t)?;
      let distance=p.iter().zip(origin).map(|(a,b)|i128::from(a.abs_diff(b)).pow(2)).sum::<i128>();
      if distance>128*128{return None;}
      Some((age>1200,distance,age,*p))
    }).min().map(|(_,_,age,at)|Hint{at,age})
 }
 fn encode(&self)->String{let mut s=format!("MIRA-FARMS-V1 {:032x}\n",self.owner);for ((d,[x,y,z],k),t) in &self.records{s.push_str(&format!("{d} {x} {y} {z} {} {t}\n",k.code()));}s}
 fn decode(s:&str,owner:u128)->io::Result<Self>{let mut m=Self::new(owner)?;let mut lines=s.lines();if !s.ends_with('\n')||lines.next()!=Some(format!("MIRA-FARMS-V1 {owner:032x}").as_str()){return Err(invalid());}for line in lines{let fields:Vec<_>=line.split_ascii_whitespace().collect();let [d,x,y,z,k,t]=fields.as_slice()else{return Err(invalid());};let p=[x.parse().map_err(|_|invalid())?,y.parse().map_err(|_|invalid())?,z.parse().map_err(|_|invalid())?];let k=match *k{"w"=>Kind::Water,"s"=>Kind::Spawner,"d"=>Kind::Dark,_=>return Err(invalid())};let t=t.parse().map_err(|_|invalid())?;if !valid(d,p)||m.records.len()>=CAP||m.records.insert((d.to_string(),p,k),t).is_some(){return Err(invalid());}}Ok(m)}
 fn path(world:&Path)->std::path::PathBuf{world.join("sunrise-mod-data/mira/memory/farms.v1")}
 pub fn load(world:&Path,owner:u128)->io::Result<Self>{let f=match File::open(Self::path(world)){Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Self::new(owner),Err(e)=>return Err(e)};let mut b=Vec::new();f.take(MAX+1).read_to_end(&mut b)?;if b.len() as u64>MAX{return Err(invalid());}Self::decode(std::str::from_utf8(&b).map_err(|_|invalid())?,owner)}
 pub fn save(&self,world:&Path)->io::Result<()>{let _=Self::load(world,self.owner)?;let dest=Self::path(world);let dir=dest.parent().ok_or_else(invalid)?;let s=self.encode();if s.len() as u64>MAX{return Err(invalid());}fs::create_dir_all(dir)?;let tmp=dir.join("farms.v1.pending");let mut f=OpenOptions::new().write(true).create_new(true).open(&tmp)?;let result=(||{f.write_all(s.as_bytes())?;f.sync_all()?;drop(f);fs::rename(&tmp,&dest)?;Ok(())})();if result.is_err(){let _=fs::remove_file(&tmp);}result}
}
#[cfg(test)]mod tests{use super::*;const D:&str="minecraft:overworld";const N:&str="minecraft:the_nether";
 #[test]fn separate_dimensions_and_kinds(){let mut m=Memory::new(1).unwrap();m.observe(N,[1,2,3],Kind::Spawner,true,4);assert!(m.nearest(D,[0;3],Kind::Spawner,5,&[]).is_none());assert!(m.nearest(N,[0;3],Kind::Water,5,&[]).is_none());}
 #[test]fn observation_invalidates(){let mut m=Memory::new(1).unwrap();m.observe(D,[1,2,3],Kind::Spawner,true,4);m.observe(D,[1,2,3],Kind::Spawner,false,5);assert!(m.nearest(D,[0;3],Kind::Spawner,5,&[]).is_none());}
 #[test]fn historical_only_nearby(){let mut m=Memory::new(1).unwrap();m.observe(D,[200,0,0],Kind::Dark,true,10);m.observe(D,[2,0,0],Kind::Dark,true,1);assert_eq!(m.nearest(D,[0;3],Kind::Dark,2000,&[]),Some(Hint{at:[2,0,0],age:1999}));assert!(m.nearest(D,[0;3],Kind::Dark,2000,&[[2,0,0]]).is_none());}
 #[test]fn clock_rewind(){let mut m=Memory::new(1).unwrap();m.observe(D,[0;3],Kind::Water,true,12);m.rewind(D,11);assert!(m.nearest(D,[0;3],Kind::Water,30,&[]).is_none());}
 #[test]fn roundtrip_and_owner(){let mut m=Memory::new(1).unwrap();m.observe(D,[1,2,3],Kind::Spawner,true,4);assert_eq!(Memory::decode(&m.encode(),1).unwrap(),m);assert!(Memory::decode(&m.encode(),2).is_err());}
 #[test]fn cap(){let mut m=Memory::new(1).unwrap();for x in 0..600{m.observe(D,[x,0,0],Kind::Water,true,x as u64);}assert_eq!(m.records.len(),CAP);}
 #[test]fn bad_records(){assert!(Memory::new(0).is_err());let mut m=Memory::new(1).unwrap();m.observe(D,[i32::MIN,0,0],Kind::Water,true,0);m.observe("bad",[0;3],Kind::Water,true,0);assert!(m.records.is_empty());}
 #[test]fn disk_preserves_corrupt(){let w=std::env::temp_dir().join(format!("mira-farm-memory-{}",std::process::id()));fs::create_dir(&w).unwrap();let mut m=Memory::new(1).unwrap();m.observe(D,[1,2,3],Kind::Spawner,true,4);m.save(&w).unwrap();assert_eq!(Memory::load(&w,1).unwrap(),m);fs::write(Memory::path(&w),"corrupt").unwrap();assert!(m.save(&w).is_err());assert_eq!(fs::read_to_string(Memory::path(&w)).unwrap(),"corrupt");fs::remove_dir_all(w).unwrap();}
}
