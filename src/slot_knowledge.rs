//! Versioned, read-only recipe cell alternatives. This is an advisory single
//! batch allocation, NOT proof of a native recipe match or permission.
use std::collections::{BTreeMap,BTreeSet};
#[derive(Debug,PartialEq,Eq)]
pub enum Error{Invalid,Missing,Budget}
#[derive(Debug)]
pub struct Recipe<'a>{pub id:&'a str,pub output:&'a str,pub count:u32,pub table:bool,pub width:u8,pub height:u8,pub slots:Vec<Vec<&'a str>>}
pub struct Catalogue<'a>{recipes:BTreeMap<&'a str,Recipe<'a>>,by_output:BTreeMap<&'a str,Vec<&'a str>>}
pub fn valid(s:&str)->bool{
    let Some((ns,path))=s.split_once(':')else{return false;};
    let b=|c:u8|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'_'|b'.'|b'-');
    s.len()<=160&&!ns.is_empty()&&ns.bytes().all(b)&&!path.is_empty()
        &&path.bytes().all(|c|b(c)||c==b'/')&&path.split('/').all(|p|!matches!(p,""|"."|".."))
}
impl<'a> Catalogue<'a>{
    pub fn parse(input:&'a str)->Result<Self,Error>{
        if input.len()>2*1024*1024{return Err(Error::Budget);}
        let mut lines=input.lines();if lines.next()!=Some("MIRA-SLOT-REFERENCE-V1"){return Err(Error::Invalid);}
        let mut recipes=BTreeMap::new();let mut by_output:BTreeMap<&str,Vec<&str>>=BTreeMap::new();
        for line in lines{
            if recipes.len()>=2048{return Err(Error::Budget);}
            let f:Vec<_>=line.split('\t').collect();
            if f.len()!=7||!valid(f[0])||!valid(f[1])||f[1]=="minecraft:air"||recipes.contains_key(f[0]){return Err(Error::Invalid);}
            let count=f[2].parse::<u32>().ok().filter(|n|(1..=64).contains(n)).ok_or(Error::Invalid)?;
            let table=match f[3]{"hand"=>false,"table"=>true,_=>return Err(Error::Invalid)};
            let w=f[4].parse::<u8>().map_err(|_|Error::Invalid)?;let h=f[5].parse::<u8>().map_err(|_|Error::Invalid)?;
            let mut slots=Vec::new();
            for cell in f[6].split(';'){
                if slots.len()>=9{return Err(Error::Invalid);}
                if cell=="-"{slots.push(vec![]);continue;}
                let mut seen=BTreeSet::new();let mut options=Vec::new();
                for id in cell.split('|'){
                    if !valid(id)||id=="minecraft:air"||!seen.insert(id)||options.len()>=256{return Err(Error::Invalid);}
                    options.push(id);
                }
                slots.push(options);
            }
            if slots.iter().all(|s|s.is_empty()){return Err(Error::Invalid);}
            if w==0&&h==0{
                if slots.iter().any(|s|s.is_empty())||table!=(slots.len()>4){return Err(Error::Invalid);}
            }else if !(1..=3).contains(&w)||!(1..=3).contains(&h)||slots.len()!=usize::from(w)*usize::from(h)||table!=(w>2||h>2){return Err(Error::Invalid);}
            let recipe=Recipe{id:f[0],output:f[1],count,table,width:w,height:h,slots};
            by_output.entry(f[1]).or_default().push(f[0]);recipes.insert(f[0],recipe);
        }
        Ok(Self{recipes,by_output})
    }
    pub fn len(&self)->usize{self.recipes.len()}
    pub fn recipe(&self,id:&str)->Option<&Recipe<'a>>{self.recipes.get(id)}
    pub fn for_output(&self,id:&str)->Vec<&Recipe<'a>>{
        self.by_output.get(id).into_iter().flatten().filter_map(|r|self.recipes.get(r)).collect()
    }
}
impl<'a> Recipe<'a>{
    /// Choose one concrete item per occupied cell using observed plain stock.
    /// Hard cap on search. Never reuse the same inventory unit twice.
    pub fn allocate(&self,stock:&BTreeMap<&str,u32>,table:bool)->Result<Vec<Option<&'a str>>,Error>{
        if self.table&&!table{return Err(Error::Missing);}
        if stock.len()>2048{return Err(Error::Budget);}
        let mut left:BTreeMap<&'a str,u32>=BTreeMap::new();
        for cell in &self.slots{for &id in cell{left.insert(id,stock.get(id).copied().unwrap_or(0));}}
        let mut order:Vec<_>=(0..self.slots.len()).filter(|&i|!self.slots[i].is_empty()).collect();
        order.sort_by_key(|&i|self.slots[i].iter().filter(|id|left.get(**id).copied().unwrap_or(0)>0).count());
        let mut result=vec![None;self.slots.len()];let mut budget=8192;
        fn visit<'a>(r:&Recipe<'a>,order:&[usize],depth:usize,left:&mut BTreeMap<&'a str,u32>,out:&mut[Option<&'a str>],budget:&mut usize)->Result<bool,Error>{
            if depth==order.len(){return Ok(true);}
            let i=order[depth];
            for &id in &r.slots[i]{
                if *budget==0{return Err(Error::Budget);}*budget-=1;
                let n=left.get(id).copied().unwrap_or(0);
                if n==0{continue;}
                left.insert(id,n-1);out[i]=Some(id);
                if visit(r,order,depth+1,left,out,budget)?{return Ok(true);}
                left.insert(id,n);out[i]=None;
            }
            Ok(false)
        }
        if visit(self,&order,0,&mut left,&mut result,&mut budget)?{Ok(result)}else{Err(Error::Missing)}
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 const DATA:&str="MIRA-SLOT-REFERENCE-V1\nx:r\tx:o\t4\thand\t2\t2\tx:a|x:b;x:a;-;x:b|x:c\n";
 #[test]fn alternatives_and_geometry(){
  let c=Catalogue::parse(DATA).unwrap();let r=c.for_output("x:o")[0];
  let s=BTreeMap::from([("x:a",1),("x:b",1),("x:c",1)]);
  assert_eq!(r.allocate(&s,false).unwrap(),vec![Some("x:b"),Some("x:a"),None,Some("x:c")]);
 }
 #[test]fn no_double_spend(){
  let c=Catalogue::parse(DATA).unwrap();let r=c.recipe("x:r").unwrap();
  assert_eq!(r.allocate(&BTreeMap::from([("x:a",1),("x:b",1)]),false),Err(Error::Missing));
 }
 #[test]fn invalid_and_duplicate(){
  assert!(Catalogue::parse(&format!("{DATA}x:r\tx:o\t1\thand\t1\t1\tx:a\n")).is_err());
  assert!(Catalogue::parse("MIRA-SLOT-REFERENCE-V1\nx:r\tx:o\t1\thand\t3\t1\tx:a;x:a;x:a\n").is_err());
 }
 #[test]fn table_and_shapeless(){
  let c=Catalogue::parse("MIRA-SLOT-REFERENCE-V1\nx:r\tx:o\t1\ttable\t0\t0\tx:a;x:a;x:a;x:a;x:a\n").unwrap();
  let r=c.recipe("x:r").unwrap();let s=BTreeMap::from([("x:a",5)]);
  assert_eq!(r.allocate(&s,false),Err(Error::Missing));assert_eq!(r.allocate(&s,true).unwrap().len(),5);
 }
}
