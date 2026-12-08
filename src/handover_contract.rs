//! R02 handover contract: one real, unstacked vanilla tool. No creative,
/// no partial transfers, no implicit item substitution or inventory overflow.
pub fn tool(id: &str) -> bool {
    let Some(name)=id.strip_prefix("minecraft:") else{return false;};
    let Some((material,kind))=name.split_once('_') else{return false;};
    matches!(material,"wooden"|"stone"|"iron"|"golden"|"diamond"|"netherite")
        && matches!(kind,"axe"|"pickaxe"|"shovel"|"hoe")
}
pub fn admissible(count:u32, destination_count:u32, id:&str)->bool{
    count==1 && destination_count==0 && tool(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn vanilla_tools(){for m in ["wooden","stone","iron","golden","diamond","netherite"]{for k in ["axe","pickaxe","shovel","hoe"]{assert!(tool(&format!("minecraft:{m}_{k}")));}}}
    #[test]fn not_arbitrary_suffix(){for s in ["minecraft:fake_axe","mod:iron_axe","minecraft:iron_axe_extra","minecraft:iron_sword","minecraft:diamond","minecraft:air","mira:token"]{assert!(!tool(s));}}
    #[test]fn exactly_one(){assert!(admissible(1,0,"minecraft:iron_axe"));for n in [0,2,64,u32::MAX]{assert!(!admissible(n,0,"minecraft:iron_axe"));}}
    #[test]fn occupied_refused(){assert!(!admissible(1,1,"minecraft:iron_axe"));}
    #[test]fn tool_includes_all_vanilla_tool_materials(){assert!(tool("minecraft:wooden_axe"));assert!(tool("minecraft:stone_pickaxe"));assert!(tool("minecraft:iron_shovel"));assert!(tool("minecraft:golden_hoe"));assert!(tool("minecraft:diamond_axe"));assert!(tool("minecraft:netherite_pickaxe"));}
    #[test]fn tool_excludes_swords_and_other_items(){assert!(!tool("minecraft:wooden_sword"));assert!(!tool("minecraft:iron_sword"));assert!(!tool("minecraft:diamond_sword"));assert!(!tool("minecraft:netherite_sword"));assert!(!tool("minecraft:bow"));assert!(!tool("minecraft:crossbow"));assert!(!tool("minecraft:trident"));}
    #[test]fn admissible_requires_valid_tool_id(){assert!(!admissible(1,0,"minecraft:fake_tool"));assert!(!admissible(1,0,"mod:iron_axe"));assert!(!admissible(1,0,"minecraft:iron_axe_extra"));}
}
