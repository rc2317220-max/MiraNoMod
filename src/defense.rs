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
/// Vanilla mobs that may deliberately damage Mira. Creepers are excluded on purpose: a melee
/// answer at fuse range is the worst choice, so they always resolve to retreat. Neutral mobs
/// that only fight back (piglin, enderman, bee, wolf…) are also excluded; Mira retreats instead
/// of escalating. Zombified piglins are included because they only hit after being provoked
/// and their whole group then pursues, so a guarded counter is safer than turning away.
pub fn hostile_kind(id:&str)->bool{
    let Some(name)=id.strip_prefix("minecraft:")else{return false;};
    matches!(name,"zombie"|"husk"|"drowned"|"zombie_villager"|"zombified_piglin"|
        "skeleton"|"stray"|"bogged"|"wither_skeleton"|"parched"|
        "spider"|"cave_spider"|"slime"|"magma_cube"|"silverfish"|"endermite"|"phantom"|
        "pillager"|"vindicator"|"evoker"|"illusioner"|"ravager"|"vex"|"witch"|
        "hoglin"|"zoglin"|"piglin_brute"|"blaze"|"ghast"|"breeze"|"creaking"|
        "guardian"|"elder_guardian"|"shulker"|"warden"|"wither")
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
    #[test]fn hostile_kind_includes_all_vanilla_hostiles(){assert!(hostile_kind("minecraft:zombified_piglin"));assert!(hostile_kind("minecraft:hoglin"));assert!(hostile_kind("minecraft:zoglin"));assert!(hostile_kind("minecraft:blaze"));assert!(hostile_kind("minecraft:ghast"));assert!(hostile_kind("minecraft:warden"));}
    #[test]fn hostile_kind_excludes_neutral_and_passive(){assert!(!hostile_kind("minecraft:enderman"));assert!(!hostile_kind("minecraft:piglin"));assert!(!hostile_kind("minecraft:bee"));assert!(!hostile_kind("minecraft:goat"));}
    #[test]fn choose_requires_all_conditions(){let mut f=good();f.confirmed_damage=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.hostile=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.visible=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.reach=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.alive=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.same_level=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.same_attacker=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.safe_environment=false;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.health_fraction=0.5;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.recent_hits=0;assert_eq!(choose(f,40,None),Action::Retreat);f=good();f.recent_hits=3;assert_eq!(choose(f,40,None),Action::Retreat);}
    #[test]fn cooldown_prevents_rapid_strikes(){assert_eq!(choose(good(),40,None),Action::Strike);assert_eq!(choose(good(),41,Some(40)),Action::Hold);assert_eq!(choose(good(),59,Some(40)),Action::Hold);assert_eq!(choose(good(),60,Some(40)),Action::Strike);}
}
