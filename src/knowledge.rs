//! Read-only projections from local game knowledge. No native action authority.
use crate::resources::{self,Recipe,Stock,Error};
use std::collections::{BTreeMap,BTreeSet};
const HEADER:&str="MIRA-REFERENCE-RECIPES-V1";
const HEADER_V2:&str="MIRA-REFERENCE-RECIPES-V2";
/// Geometry is descriptive, not a native grid or proof of a live recipe.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Geometry{Unknown,Shaped{width:u8,height:u8},Shapeless}
const MAX_BYTES:usize=2*1024*1024;
#[derive(Debug)]
pub struct Catalogue{items:BTreeMap<String,u32>,ids:Vec<String>,recipes:Vec<Recipe>,geometry:Vec<Geometry>}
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
        let v2=match lines.next(){Some(HEADER)=>false,Some(HEADER_V2)=>true,_=>return Err(Error::Invalid)};
        let mut items=BTreeMap::new();let mut ids=Vec::new();let mut recipes=Vec::new();let mut geometry=Vec::new();let mut seen=BTreeSet::new();
        for line in lines{
            if recipes.len()>=2048{return Err(Error::Budget);}
            let fields:Vec<_>=line.split('\t').collect();
            if fields.len()!=(if v2{8}else{5}){return Err(Error::Invalid);}
            if !valid_id(fields[0])||!seen.insert(fields[0]){return Err(Error::Invalid);}
            if fields[1]=="minecraft:air"{return Err(Error::Invalid);}
            let output=intern(&mut items,fields[1])?;
            let count=fields[2].parse::<u32>().ok().filter(|n|(1..=64).contains(n)).ok_or(Error::Invalid)?;
            let (station,shape,ingredients)=if v2{
                let w=fields[4].parse::<u8>().map_err(|_|Error::Invalid)?;
                let h=fields[5].parse::<u8>().map_err(|_|Error::Invalid)?;
                let shape=match fields[3]{
                    "shaped" if (1..=3).contains(&w)&&(1..=3).contains(&h)=>Geometry::Shaped{width:w,height:h},
                    "shapeless" if w==0&&h==0=>Geometry::Shapeless,
                    _=>return Err(Error::Invalid),
                };
                let station=match fields[6]{"inventory_or_table"=>0,"crafting_table_required_or_supported"=>1,_=>return Err(Error::Invalid)};
                (station,shape,fields[7])
            }else{
                let station=match fields[3]{"hand"=>0,"table"=>1,_=>return Err(Error::Invalid)};
                (station,Geometry::Unknown,fields[4])
            };
            let mut inputs=Stock::new();let mut slots=0u32;
            for entry in ingredients.split(','){
                let (id,n)=entry.split_once('=').ok_or(Error::Invalid)?;
                let n=n.parse::<u32>().ok().filter(|n|(1..=9).contains(n)).ok_or(Error::Invalid)?;
                slots=slots.checked_add(n).ok_or(Error::Overflow)?;
                if slots>9||id=="minecraft:air"||inputs.insert(intern(&mut items,id)?,n).is_some(){return Err(Error::Invalid);}
            }
            if inputs.is_empty()||station==0&&slots>4{return Err(Error::Invalid);}
            match shape{
                Geometry::Shaped{width,height}=>{
                    if slots>u32::from(width)*u32::from(height)||station!=(width>2||height>2) as u32{return Err(Error::Invalid);}
                },
                Geometry::Shapeless=>if station!=(slots>4) as u32{return Err(Error::Invalid);},
                Geometry::Unknown=>{},
            }
            geometry.push(shape);
            ids.push(fields[0].to_owned());
            recipes.push(Recipe{id:ids.len() as u32,output,count,inputs,station,cost:1});
        }
        Ok(Self{items,ids,recipes,geometry})
    }
    pub fn recipe_count(&self)->usize{self.recipes.len()}
    pub fn geometry(&self,id:&str)->Option<Geometry>{self.ids.iter().position(|s|s==id).and_then(|i|self.geometry.get(i).copied())}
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
    #[test]fn v2_geometry_preserved_and_table_required(){
        let c=Catalogue::parse("MIRA-REFERENCE-RECIPES-V2\nx:r\tx:o\t1\tshaped\t3\t1\tcrafting_table_required_or_supported\tx:i=3\n").unwrap();
        assert_eq!(c.geometry("x:r"),Some(Geometry::Shaped{width:3,height:1}));
        assert_eq!(c.project(&[("x:i",3)],"x:o",1,false),Err(Error::Missing));
        assert_eq!(c.project(&[("x:i",3)],"x:o",1,true).unwrap(),vec![("x:r".into(),1)]);
    }
    #[test]fn v2_rejects_inconsistent_dimensions_and_scope(){
        for row in [
            "x:r\tx:o\t1\tshaped\t2\t2\tinventory_or_table\tx:i=5",
            "x:r\tx:o\t1\tshaped\t3\t1\tinventory_or_table\tx:i=3",
            "x:r\tx:o\t1\tshapeless\t1\t0\tinventory_or_table\tx:i=1",
            "x:r\tx:o\t1\tshapeless\t0\t0\tcrafting_table_required_or_supported\tx:i=1",
        ]{assert!(Catalogue::parse(&format!("{HEADER_V2}\n{row}\n")).is_err());}
    }
    #[test]fn v2_and_v1_same_advisory_plan(){
        let old=Catalogue::parse(SAMPLE).unwrap();
        let new=Catalogue::parse("MIRA-REFERENCE-RECIPES-V2\nexample:planks\texample:planks\t4\tshapeless\t0\t0\tinventory_or_table\texample:log=1\nexample:tool\texample:tool\t1\tshaped\t3\t1\tcrafting_table_required_or_supported\texample:planks=3\n").unwrap();
        assert_eq!(old.project(&[("example:log",1)],"example:tool",1,true),new.project(&[("example:log",1)],"example:tool",1,true));
    }
    #[test]fn invalid_or_duplicate_rejected(){
        assert!(Catalogue::parse("wrong\n").is_err());
        assert!(Catalogue::parse(&format!("{SAMPLE}example:tool\texample:tool\t1\ttable\texample:log=1\n")).is_err());
        assert!(Catalogue::parse("MIRA-REFERENCE-RECIPES-V1\nx:r\tx:o\t1\thand\tx:i=9\n").is_err());
    }
}
