//! Private, evidence-based notifications. Independent cooldown per hazard prevents
//! flicker between two hazards from flooding chat or the voice queue.
use crate::survival::Danger;
#[derive(Default)]pub struct Alerts{last:[Option<i64>;6]}
impl Alerts{
    pub fn clear(&mut self){self.last=[None;6];}
    pub fn observe(&mut self,danger:Danger,tick:i64)->Option<&'static str>{
        if tick<0{return None;}
        let (i,text)=match danger{
            Danger::Drowning=>(0,"Estou ficando sem ar! Preciso procurar uma saída."),
            Danger::Lava=>(1,"Estou na lava! Preciso sair daqui."),
            Danger::Fire=>(2,"Estou pegando fogo. Vou priorizar minha segurança."),
            Danger::Fall=>(3,"Estou em uma queda perigosa!"),
            Danger::Attacker=>(4,"Fui atingida recentemente. Vou interromper o trabalho enquanto avalio o perigo."),
            Danger::CriticalHealth=>(5,"Minha vida está muito baixa. Preciso me proteger."),
            Danger::None=>return None,
        };
        if self.last[i].is_some_and(|t|tick>=t&&tick-t<200){return None;}
        self.last[i]=Some(tick);Some(text)
    }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn no_danger_no_alert(){assert!(Alerts::default().observe(Danger::None,0).is_none());}
 #[test]fn repeated_danger_debounced(){let mut a=Alerts::default();assert!(a.observe(Danger::Lava,0).is_some());assert!(a.observe(Danger::Lava,199).is_none());assert!(a.observe(Danger::Lava,200).is_some());}
 #[test]fn new_hazard_immediate(){let mut a=Alerts::default();assert!(a.observe(Danger::Fire,0).is_some());assert!(a.observe(Danger::Drowning,1).is_some());assert!(a.observe(Danger::Fire,2).is_none());}
 #[test]fn flicker_does_not_reset(){let mut a=Alerts::default();a.observe(Danger::Fall,0);a.observe(Danger::None,1);assert!(a.observe(Danger::Fall,2).is_none());}
    #[test]fn reset_allows_new_world(){let mut a=Alerts::default();a.observe(Danger::Fire,10);a.clear();assert!(a.observe(Danger::Fire,0).is_some());assert!(a.observe(Danger::Lava,-1).is_none());}
    #[test]fn each_hazard_has_independent_cooldown(){let mut a=Alerts::default();assert!(a.observe(Danger::Lava,0).is_some());assert!(a.observe(Danger::Fire,1).is_some());assert!(a.observe(Danger::Lava,1).is_none());assert!(a.observe(Danger::Fire,1).is_none());}
    #[test]fn negative_tick_rejected(){assert!(Alerts::default().observe(Danger::Lava,-1).is_none());}
    #[test]fn clear_resets_all_cooldowns(){let mut a=Alerts::default();a.observe(Danger::Lava,0);a.observe(Danger::Fire,0);a.clear();assert!(a.observe(Danger::Lava,0).is_some());assert!(a.observe(Danger::Fire,0).is_some());}
}
