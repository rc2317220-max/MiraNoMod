//! Open item vocabulary, exact resolution against operator-provisioned names.
//! No uncertain lexical guess authorizes a mutation.
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Request{pub target:String,pub quantity:u32}
pub fn parse(s:&str)->Option<Request>{
    let rest=["fabrique ","crafta ","crafte ","confeccione ","produza "].iter().find_map(|p|s.strip_prefix(p))?;
    let (quantity,target)=rest.match_indices(' ').filter_map(|(i,_)|crate::language::number(&rest[..i]).map(|n|(n,&rest[i+1..]))).last().unwrap_or((1,rest));
    if !(1..=64).contains(&quantity)||target=="minecraft:air"||target.is_empty()||target.len()>160{return None;}
    if !crate::slot_knowledge::valid(target){
        if target.contains(':')||!target.chars().all(|c|c.is_alphanumeric()||matches!(c,' '|'-'|'\''))||!target.chars().next().is_some_and(char::is_alphabetic){return None;}
        // Unknown multi-clause messages remain unresolvable as complete names.
        if [" e "," mas "," depois "," sem "," não "," do baú"," da mochila"].iter().any(|s|target.contains(s)){return None;}
    }
    Some(Request{target:target.to_owned(),quantity})
}
fn normalize(s:&str)->String{
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase().chars().map(|c|match c{
        'á'|'à'|'ã'|'â'|'ä'=>'a','é'|'ê'|'è'|'ë'=>'e','í'|'ì'|'î'|'ï'=>'i','ó'|'ô'|'õ'|'ò'|'ö'=>'o','ú'|'ù'|'û'|'ü'=>'u','ç'=>'c',_=>c
    }).collect()
}
#[derive(Debug,PartialEq,Eq)]
pub enum Resolve{Missing,Ambiguous(Vec<String>),Invalid}
pub struct Names{exact:BTreeMap<String,BTreeSet<String>>,plural:BTreeMap<String,BTreeSet<String>>}
fn pluralize(label:&str)->Option<String>{
    let (first,tail)=label.split_once(' ').unwrap_or((label,""));
    if first.ends_with('s')||!first.ends_with(['a','e','i','o','u']){return None;}
    Some(if tail.is_empty(){format!("{first}s")}else{format!("{first}s {tail}")})
}
impl Names{
    pub fn parse(data:&str)->Result<Self,Resolve>{
        if data.len()>1024*1024{return Err(Resolve::Invalid);}
        let mut rows=data.lines();if rows.next()!=Some("MIRA-NAMES-V1"){return Err(Resolve::Invalid);}
        let mut out=Self{exact:BTreeMap::new(),plural:BTreeMap::new()};let mut seen=BTreeSet::new();
        for row in rows{
            let (id,label)=row.split_once('\t').ok_or(Resolve::Invalid)?;
            if seen.len()>=8192||!crate::slot_knowledge::valid(id)||!seen.insert(id)||label.is_empty()||label.len()>640||label.chars().any(char::is_control){return Err(Resolve::Invalid);}
            let name=normalize(label);if name.is_empty(){return Err(Resolve::Invalid);}
            out.exact.entry(name.clone()).or_default().insert(id.to_owned());
            if let Some(alias)=pluralize(&name){out.plural.entry(alias).or_default().insert(id.to_owned());}
        }
        Ok(out)
    }
    pub fn resolve(&self,name:&str)->Result<String,Resolve>{
        if crate::slot_knowledge::valid(name){return Ok(name.to_owned());}
        let key=normalize(name);
        let mut ids=BTreeSet::new();
        if let Some(v)=self.exact.get(&key){ids.extend(v.iter().cloned());}
        if let Some(v)=self.plural.get(&key){ids.extend(v.iter().cloned());}
        match ids.len(){0=>Err(Resolve::Missing),1=>Ok(ids.into_iter().next().unwrap()),_=>Err(Resolve::Ambiguous(ids.into_iter().take(8).collect()))}
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn arbitrary_mod_ids(){assert_eq!(parse("fabrique vinte e quatro demo:part").unwrap().quantity,24);assert_eq!(parse("crafte minecraft:shield").unwrap().target,"minecraft:shield");}
 #[test]fn no_ambiguous_or_negated(){for x in ["não fabrique minecraft:shield","fabrique 0 x:a","fabrique 65 x:a","fabrique x:a e x:b","fabrique x:../a","fabrique 0 escudo"]{assert!(parse(x).is_none());}}
 #[test]fn arbitrary_portuguese_names(){let n=Names::parse("MIRA-NAMES-V1\nx:tool\tPicareta de Ferro\n").unwrap();let r=parse("fabrique duas picaretas de ferro").unwrap();assert_eq!(r.quantity,2);assert_eq!(n.resolve(&r.target),Ok("x:tool".into()));assert_eq!(n.resolve("picareta de ferro"),Ok("x:tool".into()));}
 #[test]fn ambiguous_labels_do_not_choose(){let n=Names::parse("MIRA-NAMES-V1\nx:a\tPá\nx:b\tPa\n").unwrap();assert!(matches!(n.resolve("pá"),Err(Resolve::Ambiguous(_))));assert_eq!(n.resolve("x:b"),Ok("x:b".into()));}
 #[test]fn negation_and_unknown_label(){let n=Names::parse("MIRA-NAMES-V1\nx:a\tEscudo\n").unwrap();assert_eq!(n.resolve("escudo de ferro"),Err(Resolve::Missing));assert!(parse("fabrique escudo e ataque").is_none());}
}
