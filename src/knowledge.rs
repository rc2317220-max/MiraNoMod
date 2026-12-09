//! Declarative acquisition knowledge. Facts are hypotheses until the live
//! registry, block visibility, tool and native drop receipt confirm them.
use std::sync::OnceLock;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct Resource(pub(crate) &'static str);
#[derive(Clone,Copy,Debug)]
pub struct Rule{pub item:Resource,pub label:&'static str,pub aliases:&'static str,pub sources:&'static str,pub tool:&'static str,pub hand:bool,pub surface:bool}
const DATA:&str=include_str!("../data/mira/knowledge/resources.tsv");
fn valid_id(s:&str)->bool{s.strip_prefix("minecraft:").is_some_and(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'))}
fn parse(data:&'static str)->Option<Vec<Rule>>{
    let mut rows=Vec::new();
    let mut ids=std::collections::BTreeSet::new();
    let mut aliases=std::collections::BTreeSet::new();
    for line in data.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')){
        let mut f=line.split('|');
        let (id,label,names,sources,tool,hand,surface)=(f.next()?,f.next()?,f.next()?,f.next()?,f.next()?,f.next()?,f.next()?);
        if f.next().is_some()||!valid_id(id)||!ids.insert(id)||label.is_empty()||names.split(';').any(|n|n.is_empty()||!aliases.insert(n))
            ||!sources.split(';').all(valid_id)||!matches!(tool,"axe"|"pickaxe"|"shovel")||!matches!(hand,"0"|"1")||!matches!(surface,"0"|"1"){return None;}
        rows.push(Rule{item:Resource(id),label,aliases:names,sources,tool,hand:hand=="1",surface:surface=="1"});
        if rows.len()>256{return None;}
    }
    (!rows.is_empty()).then_some(rows)
}
pub fn rules()->&'static [Rule]{
    static DB:OnceLock<Vec<Rule>>=OnceLock::new();
    DB.get_or_init(||parse(DATA).unwrap_or_default()).as_slice()
}
pub fn by_id(id:&str)->Option<Resource>{rules().iter().find(|r|r.item.0==id).map(|r|r.item)}
pub fn by_name(name:&str)->Option<Resource>{rules().iter().find(|r|r.item.0==name||r.aliases.split(';').any(|a|a==name)).map(|r|r.item)}
impl Resource{
    #[allow(non_upper_case_globals)] pub const Wood:Self=Self("minecraft:oak_log");
    #[allow(non_upper_case_globals)] pub const Stone:Self=Self("minecraft:cobblestone");
    #[allow(non_upper_case_globals)] pub const Dirt:Self=Self("minecraft:dirt");
    fn rule(self)->Option<&'static Rule>{rules().iter().find(|r|r.item==self)}
    pub fn label(self)->&'static str{self.rule().map_or(self.0,|r|r.label)}
    pub fn drop_id(self)->&'static str{self.0}
    pub fn matches(self,id:&str)->bool{self.rule().is_some_and(|r|r.sources.split(';').any(|s|s==id))}
    pub fn supply_source(self,id:&str)->bool{self==Self::Stone&&id=="minecraft:stone"||self!=Self::Stone&&self.matches(id)}
    pub fn surface(self)->bool{self.rule().is_some_and(|r|r.surface)}
    pub fn minimum_y(self,feet:i32)->i32{if self.surface(){feet.saturating_sub(1)}else{feet}}
    pub fn tool(self,id:Option<&str>)->bool{
        self.rule().is_some_and(|r|match id{
            None=>r.hand,
            Some(id)=>crate::handover_contract::tool(id)&&id.rsplit_once('_').is_some_and(|(_,suffix)|suffix==r.tool),
        })
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn all_rules_validate(){assert_eq!(rules().len(),19);for r in rules(){assert_eq!(by_id(r.item.drop_id()),Some(r.item));assert!(r.sources.split(';').all(|id|r.item.matches(id)));}}
    #[test]fn knowledge_not_action(){assert!(by_name("diamantes").is_none());assert!(by_name("areia").unwrap().surface());assert!(!Resource::Stone.tool(None));}
    #[test]fn invalid_data_is_rejected(){assert!(parse("minecraft:dirt|terra|terra|minecraft:dirt|shovel|2|1").is_none());}
}

 
/// Bounded experiential knowledge; stores only confirmed extraction outcomes.
/// Learned cost never grants permission or substitutes for actual drops.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
struct Sample{attempts:u32,units:u32,millis:u64}
const EXPERIENCE_CAP:usize=512;
const EXPERIENCE_BYTES:u64=131_072;
pub struct Experience{
    path:std::path::PathBuf,owner:u128,dimension:String,
    rows:std::collections::BTreeMap<(String,String,String),Sample>,dirty:bool,
}
fn valid_dimension(s:&str)->bool{s.len()<=96&&s.split_once(':').is_some_and(|(a,b)|!a.is_empty()&&!b.is_empty()&&!b.contains(':'))&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b':'|b'_'|b'-'|b'.'|b'/'))}
impl Experience{
    pub fn open(world:&std::path::Path,owner:u128,dimension:String)->std::io::Result<Self>{
        use std::io::{Read,Error,ErrorKind};
        if owner==0||!valid_dimension(&dimension){return Err(Error::new(ErrorKind::InvalidData,"invalid experience identity"));}
        let path=world.join("sunrise-mod-data/mira/cognition").join(format!("experience-{owner:032x}.v1"));
        let mut x=Self{path,owner,dimension,rows:Default::default(),dirty:false};
        let file=match std::fs::File::open(&x.path){Ok(f)=>f,Err(e) if e.kind()==ErrorKind::NotFound=>return Ok(x),Err(e)=>return Err(e)};
        let mut text=String::new();file.take(EXPERIENCE_BYTES+1).read_to_string(&mut text)?;
        if text.len() as u64>EXPERIENCE_BYTES{return Err(Error::new(ErrorKind::InvalidData,"experience too large"));}
        x.decode(&text).ok_or_else(||Error::new(ErrorKind::InvalidData,"invalid experience"))?;
        Ok(x)
    }
    fn decode(&mut self,text:&str)->Option<()>{
        let mut lines=text.lines();
        if !text.ends_with('\n')||lines.next()!=Some(format!("MIRA-EXPERIENCE-V1 {:032x}",self.owner).as_str()){return None;}
        for line in lines{
            let mut f=line.split_ascii_whitespace();let (d,item,source)=(f.next()?,f.next()?,f.next()?);
            let sample=Sample{attempts:f.next()?.parse().ok()?,units:f.next()?.parse().ok()?,millis:f.next()?.parse().ok()?};
            if f.next().is_some()||!valid_dimension(d)||!by_id(item).is_some_and(|r|r.matches(source))
                ||sample.attempts==0||sample.attempts>1_000_000||u64::from(sample.units)>u64::from(sample.attempts)*64
                ||sample.millis>u64::from(sample.attempts)*30_000||self.rows.len()>=EXPERIENCE_CAP
                ||self.rows.insert((d.to_owned(),item.to_owned(),source.to_owned()),sample).is_some(){return None;}
        }Some(())
    }
    pub fn penalty(&self,item:Resource,source:&str)->f64{
        // Small prior avoids overfitting one lucky drop. New sources remain explorable.
        let key=(self.dimension.clone(),item.drop_id().to_owned(),source.to_owned());
        self.rows.get(&key).map_or(2.,|s|{
            let mean=(s.millis as f64+2000.+1500.*f64::from(s.attempts))/(f64::from(s.units)+1.)/1000.;
            mean.clamp(0.,8.)
        })
    }
    pub fn observe(&mut self,item:Resource,source:&str,units:u32,millis:u64){
        if !item.matches(source)||units>64{return;}
        let key=(self.dimension.clone(),item.drop_id().to_owned(),source.to_owned());
        if self.rows.len()>=EXPERIENCE_CAP&&!self.rows.contains_key(&key){return;}
        let s=self.rows.entry(key).or_default();
        if s.attempts>=1_000_000{s.attempts/=2;s.units/=2;s.millis/=2;}
        s.attempts+=1;s.units=s.units.saturating_add(units);s.millis=s.millis.saturating_add(millis.min(30_000));self.dirty=true;
    }
    pub fn save(&mut self)->std::io::Result<()>{
        use std::io::{Write,Error,ErrorKind};
        if !self.dirty{return Ok(());}
        let mut text=format!("MIRA-EXPERIENCE-V1 {:032x}\n",self.owner);
        for ((d,i,b),s) in &self.rows{text.push_str(&format!("{d} {i} {b} {} {} {}\n",s.attempts,s.units,s.millis));}
        if text.len() as u64>EXPERIENCE_BYTES{return Err(Error::new(ErrorKind::InvalidData,"experience too large"));}
        let dir=self.path.parent().ok_or_else(||Error::new(ErrorKind::InvalidInput,"experience path"))?;
        std::fs::create_dir_all(dir)?;
        // Refuse to overwrite an invalid on-disk file, including changes during this job.
        let world=dir.ancestors().nth(3).ok_or_else(||Error::new(ErrorKind::InvalidInput,"world path"))?;
        let _=Self::open(world,self.owner,self.dimension.clone())?;
        let temp=self.path.with_extension("pending");
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result=(||{file.write_all(text.as_bytes())?;file.sync_all()?;drop(file);std::fs::rename(&temp,&self.path)?;Ok(())})();
        if result.is_err(){let _=std::fs::remove_file(&temp);}else{self.dirty=false;}
        result
    }
}
#[cfg(test)]mod experience_tests{
    use super::*;
    #[test]fn confirmed_cost_affects_choice(){
        let mut x=Experience{path:"unused".into(),owner:1,dimension:"minecraft:overworld".into(),rows:Default::default(),dirty:false};
        for _ in 0..5{x.observe(Resource::Dirt,"minecraft:grass_block",1,500);x.observe(Resource::Dirt,"minecraft:dirt",1,8000);}
        assert!(x.penalty(Resource::Dirt,"minecraft:grass_block")<x.penalty(Resource::Dirt,"minecraft:dirt"));
        x.dimension="minecraft:the_nether".into();assert_eq!(x.penalty(Resource::Dirt,"minecraft:dirt"),2.);
    }
}
