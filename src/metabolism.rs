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
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Meal{Bread,Steak}
impl Meal{
    pub fn from_id(id:&str)->Option<Self>{match id{"minecraft:bread"=>Some(Self::Bread),"minecraft:cooked_beef"=>Some(Self::Steak),_=>None}}
    pub fn id(self)->&'static str{match self{Self::Bread=>"minecraft:bread",Self::Steak=>"minecraft:cooked_beef"}}
    pub fn label(self)->&'static str{match self{Self::Bread=>"pão",Self::Steak=>"filé assado"}}
    pub fn units(self)->u32{match self{Self::Bread=>5000,Self::Steak=>8000}}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn no_free_food(){assert_eq!(Energy::default().eat(Meal::Bread),None);assert_eq!(Energy::new(12000).unwrap().eat(Meal::Steak).unwrap().units(),MAX);}
 #[test]fn bounded_loaded_tick_cost(){let e=Energy::default();assert_eq!(e.drain(u32::MAX,true,true).units(),MAX-80);assert_eq!(Energy::new(1).unwrap().drain(20,false,false).units(),0);}
 #[test]fn energy_gates_regeneration(){assert_eq!(Energy::new(12799).unwrap().recovery(),None);assert_eq!(Energy::new(12800).unwrap().recovery().unwrap().units(),12000);}
 #[test]fn invalid_saved_value(){assert!(Energy::new(MAX+1).is_none());assert_eq!(Energy::new(0).unwrap().bars(),0);}
}
