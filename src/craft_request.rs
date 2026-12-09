//! Open vocabulary: the grammar identifies an operation, not a product list.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Request{pub target:String,pub quantity:u32}
pub fn parse(s:&str)->Option<Request>{
    let rest=["fabrique ","crafta ","crafte ","confeccione ","produza "].iter().find_map(|p|s.strip_prefix(p))?;
    // Namespaced identifiers are unambiguous. Never interpret extra clauses,
    // negations, destinations or arbitrary filesystem paths.
    let (quantity,target)=if crate::slot_knowledge::valid(rest){(1,rest)}else{
        rest.match_indices(' ').find_map(|(i,_)|{
            let n=crate::language::number(&rest[..i])?;
            let target=&rest[i+1..];crate::slot_knowledge::valid(target).then_some((n,target))
        })?
    };
    if !(1..=64).contains(&quantity)||target=="minecraft:air"{return None;}
    Some(Request{target:target.to_owned(),quantity})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn arbitrary_mod_ids(){assert_eq!(parse("fabrique vinte e quatro demo:part").unwrap().quantity,24);assert_eq!(parse("crafte minecraft:shield").unwrap().target,"minecraft:shield");}
 #[test]fn no_ambiguous_or_negated(){for x in ["não fabrique minecraft:shield","fabrique 0 x:a","fabrique 65 x:a","fabrique x:a e x:b","fabrique x:../a"]{assert!(parse(x).is_none());}}
}
