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
