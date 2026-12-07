//! Pure defensive policy: no target acquisition from chat or autonomous hunting.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Retreat,Hold,Strike}
#[derive(Clone,Copy,Debug,Default)]
pub struct Facts{
    pub confirmed_damage:bool,pub hostile:bool,pub visible:bool,pub reach:bool,
    pub alive:bool,pub same_level:bool,pub same_attacker:bool,pub safe_environment:bool,
    pub health_fraction:f32,pub recent_hits:u8,
}
pub const INTERVAL:i64=20;
pub fn hostile_kind(id:&str)->bool{
    matches!(id,"minecraft:zombie"|"minecraft:husk"|"minecraft:drowned"|
        "minecraft:skeleton"|"minecraft:stray"|"minecraft:bogged"|
        "minecraft:spider"|"minecraft:cave_spider"|"minecraft:slime"|
        "minecraft:magma_cube"|"minecraft:pillager"|"minecraft:vindicator"|
        "minecraft:silverfish"|"minecraft:endermite"|"minecraft:phantom")
}
pub fn choose(f:Facts,tick:i64,last:Option<i64>)->Action{
    if !f.confirmed_damage||!f.hostile||!f.visible||!f.reach||!f.alive||!f.same_level||!f.same_attacker
        ||!f.safe_environment||!f.health_fraction.is_finite()||f.health_fraction<0.6
        ||f.recent_hits==0||f.recent_hits>=3||tick<0{return Action::Retreat;}
    if last.is_some_and(|t|tick<t||tick.saturating_sub(t)<INTERVAL){Action::Hold}else{Action::Strike}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn good()->Facts{Facts{confirmed_damage:true,hostile:true,visible:true,reach:true,alive:true,same_level:true,same_attacker:true,safe_environment:true,health_fraction:0.8,recent_hits:1}}
    #[test]fn only_actual_attacker(){assert_eq!(choose(Facts{confirmed_damage:false,..good()},40,None),Action::Retreat);assert_eq!(choose(Facts{same_attacker:false,..good()},40,None),Action::Retreat);}
    #[test]fn no_players_or_passive(){for id in ["minecraft:player","minecraft:cow","minecraft:wolf","minecraft:creeper","mira:mira"]{assert!(!hostile_kind(id));}assert!(hostile_kind("minecraft:zombie"));}
    #[test]fn cooldown_and_clock(){assert_eq!(choose(good(),40,None),Action::Strike);assert_eq!(choose(good(),59,Some(40)),Action::Hold);assert_eq!(choose(good(),60,Some(40)),Action::Strike);assert_eq!(choose(good(),39,Some(40)),Action::Hold);}
    #[test]fn retreat_under_pressure(){for f in [Facts{recent_hits:3,..good()},Facts{health_fraction:0.59,..good()},Facts{health_fraction:f32::NAN,..good()},Facts{reach:false,..good()},Facts{visible:false,..good()},Facts{safe_environment:false,..good()},Facts{alive:false,..good()},Facts{same_level:false,..good()}]{assert_eq!(choose(f,40,None),Action::Retreat);}}
}
