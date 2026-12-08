//! Mira's own physiology, not the vanilla player FoodData.
pub const MAX:u32=20_000;
pub const MEAL_AT:u32=12_000;
pub const REST_AT:u32=4_000;
pub const RECOVERY_COST:u32=800;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Energy(u32);
impl Default for Energy{fn default()->Self{Self(MAX)}}
impl Energy{
    pub fn new(value:u32)->Option<Self>{(value<=MAX).then_some(Self(value))}
    pub fn units(self)->u32{self.0}
    pub fn bars(self)->u32{self.0.div_ceil(1000)}
    pub fn drain(self,ticks:u32,moving:bool,stress:bool)->Self{
        let cost=if stress{4}else if moving{3}else{1};
        Self(self.0.saturating_sub(ticks.min(20)*cost))
    }
    pub fn eat(self,meal:Meal)->Option<Self>{
        if self.0>MEAL_AT||MAX-self.0<meal.units(){return None;}
        Some(Self(self.0+meal.units()))
    }
    pub fn rest_needed(self)->bool{self.0<=REST_AT}
    pub fn recovery(self)->Option<Self>{
        (self.0>=MEAL_AT+RECOVERY_COST).then(||Self(self.0-RECOVERY_COST))
    }
}
/// Food items Mira can receive and consume for her own physiology.
/// Values are proportional to real vanilla hunger points * 1 000 to keep the
/// 0–20 000 energy scale consistent without matching vanilla saturation exactly.
/// Only cooked/processed foods that survive realistic survival play are listed;
/// raw meats are excluded because Mira cannot guarantee cooking access in every
/// context, and spider eyes / rotten flesh cause negative effects.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Meal{
    Bread,          // 5 hunger → 5 000
    Steak,          // 8 hunger → 8 000
    CookedChicken,  // 6 hunger → 6 000
    CookedPork,     // 8 hunger → 8 000
    CookedMutton,   // 6 hunger → 6 000
    CookedCod,      // 5 hunger → 5 000
    CookedSalmon,   // 6 hunger → 6 000
    Apple,          // 4 hunger → 4 000
    Carrot,         // 3 hunger → 3 000
    BakedPotato,    // 5 hunger → 5 000
    MushroomStew,   // 6 hunger → 6 000
    PumpkinPie,     // 8 hunger → 8 000
    GoldenApple,    // 4 hunger → 4 000  (also grants regeneration II; tracked separately)
    SweetBerries,   // 2 hunger → 2 000
    DriedKelp,      // 1 hunger → 1 000
}
impl Meal{
    pub fn from_id(id:&str)->Option<Self>{
        match id{
            "minecraft:bread"=>Some(Self::Bread),
            "minecraft:cooked_beef"=>Some(Self::Steak),
            "minecraft:cooked_chicken"=>Some(Self::CookedChicken),
            "minecraft:cooked_porkchop"=>Some(Self::CookedPork),
            "minecraft:cooked_mutton"=>Some(Self::CookedMutton),
            "minecraft:cooked_cod"=>Some(Self::CookedCod),
            "minecraft:cooked_salmon"=>Some(Self::CookedSalmon),
            "minecraft:apple"=>Some(Self::Apple),
            "minecraft:carrot"=>Some(Self::Carrot),
            "minecraft:baked_potato"=>Some(Self::BakedPotato),
            "minecraft:mushroom_stew"=>Some(Self::MushroomStew),
            "minecraft:pumpkin_pie"=>Some(Self::PumpkinPie),
            "minecraft:golden_apple"=>Some(Self::GoldenApple),
            "minecraft:sweet_berries"=>Some(Self::SweetBerries),
            "minecraft:dried_kelp"=>Some(Self::DriedKelp),
            _=>None,
        }
    }
    pub fn id(self)->&'static str{
        match self{
            Self::Bread=>"minecraft:bread",
            Self::Steak=>"minecraft:cooked_beef",
            Self::CookedChicken=>"minecraft:cooked_chicken",
            Self::CookedPork=>"minecraft:cooked_porkchop",
            Self::CookedMutton=>"minecraft:cooked_mutton",
            Self::CookedCod=>"minecraft:cooked_cod",
            Self::CookedSalmon=>"minecraft:cooked_salmon",
            Self::Apple=>"minecraft:apple",
            Self::Carrot=>"minecraft:carrot",
            Self::BakedPotato=>"minecraft:baked_potato",
            Self::MushroomStew=>"minecraft:mushroom_stew",
            Self::PumpkinPie=>"minecraft:pumpkin_pie",
            Self::GoldenApple=>"minecraft:golden_apple",
            Self::SweetBerries=>"minecraft:sweet_berries",
            Self::DriedKelp=>"minecraft:dried_kelp",
        }
    }
    pub fn label(self)->&'static str{
        match self{
            Self::Bread=>"pão",
            Self::Steak=>"filé assado",
            Self::CookedChicken=>"frango assado",
            Self::CookedPork=>"costeleta assada",
            Self::CookedMutton=>"carneiro assado",
            Self::CookedCod=>"bacalhau assado",
            Self::CookedSalmon=>"salmão assado",
            Self::Apple=>"maçã",
            Self::Carrot=>"cenoura",
            Self::BakedPotato=>"batata assada",
            Self::MushroomStew=>"ensopado de cogumelo",
            Self::PumpkinPie=>"torta de abóbora",
            Self::GoldenApple=>"maçã dourada",
            Self::SweetBerries=>"frutas silvestres",
            Self::DriedKelp=>"alga seca",
        }
    }
    /// Energy units restored (proportional to vanilla hunger points × 1 000).
    pub fn units(self)->u32{
        match self{
            Self::Bread|Self::CookedCod|Self::BakedPotato=>5_000,
            Self::Steak|Self::CookedPork|Self::PumpkinPie=>8_000,
            Self::CookedChicken|Self::CookedMutton|Self::CookedSalmon|Self::MushroomStew=>6_000,
            Self::Apple|Self::GoldenApple=>4_000,
            Self::Carrot=>3_000,
            Self::SweetBerries=>2_000,
            Self::DriedKelp=>1_000,
        }
    }
    /// Whether the item is a high-priority food worth seeking before the energy
    /// threshold drops to REST_AT. Meager snacks are accepted but not preferred.
    pub fn is_filling(self)->bool{self.units()>=5_000}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn no_free_food(){assert_eq!(Energy::default().eat(Meal::Bread),None);assert_eq!(Energy::new(12000).unwrap().eat(Meal::Steak).unwrap().units(),MAX);}
 #[test]fn bounded_loaded_tick_cost(){let e=Energy::default();assert_eq!(e.drain(u32::MAX,true,true).units(),MAX-80);assert_eq!(Energy::new(1).unwrap().drain(20,false,false).units(),0);}
 #[test]fn energy_gates_regeneration(){assert_eq!(Energy::new(12799).unwrap().recovery(),None);assert_eq!(Energy::new(12800).unwrap().recovery().unwrap().units(),12000);}
 #[test]fn invalid_saved_value(){assert!(Energy::new(MAX+1).is_none());assert_eq!(Energy::new(0).unwrap().bars(),0);}
 #[test]fn all_meals_have_valid_roundtrip(){
     let ids=["minecraft:bread","minecraft:cooked_beef","minecraft:cooked_chicken",
              "minecraft:cooked_porkchop","minecraft:cooked_mutton","minecraft:cooked_cod",
              "minecraft:cooked_salmon","minecraft:apple","minecraft:carrot",
              "minecraft:baked_potato","minecraft:mushroom_stew","minecraft:pumpkin_pie",
              "minecraft:golden_apple","minecraft:sweet_berries","minecraft:dried_kelp"];
     for id in ids{let m=Meal::from_id(id).unwrap_or_else(||panic!("missing: {id}"));assert_eq!(m.id(),id);}
 }
 #[test]fn unknown_items_rejected(){
     assert!(Meal::from_id("minecraft:raw_chicken").is_none());
     assert!(Meal::from_id("minecraft:rotten_flesh").is_none());
     assert!(Meal::from_id("minecraft:spider_eye").is_none());
     assert!(Meal::from_id("minecraft:coal").is_none());
 }
 #[test]fn filling_flag_matches_units(){
     for m in [Meal::Bread,Meal::Steak,Meal::CookedChicken,Meal::BakedPotato,Meal::MushroomStew,Meal::PumpkinPie]{assert!(m.is_filling(),"{m:?} should be filling");}
     for m in [Meal::Carrot,Meal::SweetBerries,Meal::DriedKelp]{assert!(!m.is_filling(),"{m:?} should not be filling");}
 }
 #[test]fn stew_and_pie_nutrition(){assert_eq!(Meal::MushroomStew.units(),6_000);assert_eq!(Meal::PumpkinPie.units(),8_000);}
 #[test]fn golden_apple_same_as_apple_nutrition(){assert_eq!(Meal::GoldenApple.units(),Meal::Apple.units());}
 #[test]fn labels_are_non_empty_and_unique(){
     use std::collections::HashSet;let mut seen=HashSet::new();
     for m in [Meal::Bread,Meal::Steak,Meal::CookedChicken,Meal::CookedPork,Meal::CookedMutton,
               Meal::CookedCod,Meal::CookedSalmon,Meal::Apple,Meal::Carrot,Meal::BakedPotato,
               Meal::MushroomStew,Meal::PumpkinPie,Meal::GoldenApple,Meal::SweetBerries,Meal::DriedKelp]{
         let l=m.label();assert!(!l.is_empty());assert!(seen.insert(l),"{l} label is duplicated");
     }
 }
}
