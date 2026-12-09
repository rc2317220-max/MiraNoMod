//! Read-only projections from local game knowledge. No native action authority.
use crate::resources::{self,Recipe,Stock,Error};
use std::collections::{BTreeMap,BTreeSet};
const HEADER:&str="MIRA-REFERENCE-RECIPES-V1";
const MAX_BYTES:usize=2*1024*1024;
#[derive(Debug)]
pub struct Catalogue{items:BTreeMap<String,u32>,ids:Vec<String>,recipes:Vec<Recipe>}
fn valid_id(id:&str)->bool{
    let Some((ns,path))=id.split_once(':')else{return false;};
    let base=|b:u8|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'.'|b'-');
    id.len()<=160&&!ns.is_empty()&&ns.bytes().all(base)&&!path.is_empty()
        &&path.bytes().all(|b|base(b)||b==b'/')&&path.split('/').all(|p|!matches!(p,""|"."|".."))
}
fn intern(items:&mut BTreeMap<String,u32>,id:&str)->Result<u32,Error>{
    if !valid_id(id){return Err(Error::Invalid);}
    if let Some(n)=items.get(id){return Ok(*n);}
    if items.len()>=8192{return Err(Error::Budget);}
    let n=items.len() as u32+1;
    items.insert(id.to_owned(),n);Ok(n)
}
impl Catalogue{
    pub fn parse(input:&str)->Result<Self,Error>{
        if input.len()>MAX_BYTES{return Err(Error::Budget);}
        let mut lines=input.lines();
        if lines.next()!=Some(HEADER){return Err(Error::Invalid);}
        let mut items=BTreeMap::new();let mut ids=Vec::new();let mut recipes=Vec::new();let mut seen=BTreeSet::new();
        for line in lines{
            if recipes.len()>=2048{return Err(Error::Budget);}
            let fields:Vec<_>=line.split('\t').collect();
            if fields.len()!=5||!valid_id(fields[0])||!seen.insert(fields[0]){return Err(Error::Invalid);}
            let output=intern(&mut items,fields[1])?;
            let count=fields[2].parse::<u32>().ok().filter(|n|(1..=64).contains(n)).ok_or(Error::Invalid)?;
            let station=match fields[3]{"hand"=>0,"table"=>1,_=>return Err(Error::Invalid)};
            let mut inputs=Stock::new();let mut slots=0u32;
            for entry in fields[4].split(','){
                let (id,n)=entry.split_once('=').ok_or(Error::Invalid)?;
                let n=n.parse::<u32>().ok().filter(|n|(1..=9).contains(n)).ok_or(Error::Invalid)?;
                slots=slots.checked_add(n).ok_or(Error::Overflow)?;
                if slots>9||id=="minecraft:air"||inputs.insert(intern(&mut items,id)?,n).is_some(){return Err(Error::Invalid);}
            }
            if inputs.is_empty()||station==0&&slots>4{return Err(Error::Invalid);}
            ids.push(fields[0].to_owned());
            recipes.push(Recipe{id:ids.len() as u32,output,count,inputs,station,cost:1});
        }
        Ok(Self{items,ids,recipes})
    }
    pub fn recipe_count(&self)->usize{self.recipes.len()}
    /// Advisory stock-goal plan only. Local data cannot establish live recipes,
    /// permissions, components, remaining containers or execution feasibility.
    pub fn project(&self,stock:&[(&str,u32)],target:&str,qty:u32,table:bool)->Result<Vec<(String,u32)>,Error>{
        if qty==0||qty>4096||stock.len()>2048{return Err(Error::Invalid);}
        let mut known=Stock::new();
        for &(id,n) in stock{
            if let Some(&key)=self.items.get(id){
                let total=known.entry(key).or_insert(0u32);*total=total.checked_add(n).ok_or(Error::Overflow)?;
            }
        }
        let key=*self.items.get(target).ok_or(Error::Missing)?;
        let stations=if table{BTreeSet::from([0,1])}else{BTreeSet::from([0])};
        let p=resources::plan(&known,&Stock::from([(key,qty)]),&self.recipes,&stations,4096)?;
        p.steps.into_iter().map(|s|Ok((self.ids.get(s.recipe as usize-1).ok_or(Error::Invalid)?.clone(),s.batches))).collect()
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const SAMPLE:&str="MIRA-REFERENCE-RECIPES-V1\nexample:planks\texample:planks\t4\thand\texample:log=1\nexample:tool\texample:tool\t1\ttable\texample:planks=3\n";
    #[test]fn unseen_namespace_and_dependency(){
        let c=Catalogue::parse(SAMPLE).unwrap();
        assert_eq!(c.recipe_count(),2);
        assert_eq!(c.project(&[("example:log",1)],"example:tool",1,true).unwrap(),vec![("example:planks".into(),1),("example:tool".into(),1)]);
    }
    #[test]fn no_station_no_plan(){let c=Catalogue::parse(SAMPLE).unwrap();assert_eq!(c.project(&[("example:log",1)],"example:tool",1,false),Err(Error::Missing));}
    #[test]fn missing_material_is_not_created(){let c=Catalogue::parse(SAMPLE).unwrap();assert_eq!(c.project(&[],"example:tool",1,true),Err(Error::Missing));}
    #[test]fn invalid_or_duplicate_rejected(){
        assert!(Catalogue::parse("wrong\n").is_err());
        assert!(Catalogue::parse(&format!("{SAMPLE}example:tool\texample:tool\t1\ttable\texample:log=1\n")).is_err());
        assert!(Catalogue::parse("MIRA-REFERENCE-RECIPES-V1\nx:r\tx:o\t1\thand\tx:i=9\n").is_err());
    }
}
