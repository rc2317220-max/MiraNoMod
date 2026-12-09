//! Bounded, deterministic retreat-site ranking. No world writes.
pub type Point = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Danger { Drowning, Lava, Fire, Fall, Attacker, CriticalHealth, None }

#[derive(Clone, Copy, Debug)]
pub struct Sensors {
    pub air: i32,
    pub lava: bool,
    pub burning: bool,
    pub falling: bool,
}
impl Sensors {
    pub fn danger(self, hp_fraction: f32, attacker: bool) -> Danger {
        if self.air <= 40 { Danger::Drowning }
        else if self.lava { Danger::Lava }
        else if self.falling { Danger::Fall }
        else if self.burning { Danger::Fire }
        else if attacker { Danger::Attacker }
        else if !hp_fraction.is_finite() || hp_fraction <= 0.25 { Danger::CriticalHealth }
        else { Danger::None }
    }
}
pub fn falling(on_ground: bool, distance: f64) -> Option<bool> {
    if !distance.is_finite() || distance < 0.0 {
        return None;
    }
    Some(!on_ground && distance >= 3.0)
}
fn finite(p: Point) -> bool { p.iter().all(|x| x.is_finite()) }
fn distance(a: Point, b: Point) -> f64 {
    (a[0]-b[0]).hypot(a[2]-b[2]).hypot(a[1]-b[1])
}

/// Candidate facts are established by the engine adapter, never guessed.
#[derive(Clone, Copy, Debug)]
pub struct Site { pub at: Point, pub loaded: bool, pub clear: bool, pub supported: bool, pub visible: bool }

pub fn ranked(origin: Point, attacker: Option<Point>, sites: &[Site]) -> Vec<Point> {
    ranked_limit(origin,attacker,sites,3)
}
pub fn ranked_limit(origin:Point,attacker:Option<Point>,sites:&[Site],limit:usize)->Vec<Point>{
    if !finite(origin) || attacker.is_some_and(|a| !finite(a)) { return Vec::new(); }
    let limit=limit.min(24);
    let mut best: Vec<(f64,Point)> = Vec::with_capacity(limit+1);
    // Hard cap guards any future callers, not only the current fixed-size scan.
    for site in sites.iter().take(72) {
        if !(site.loaded && site.clear && site.supported && site.visible && finite(site.at)) { continue; }
        let d=distance(origin,site.at);
        if !(1.0..=9.0).contains(&d) || (origin[1]-site.at[1]).abs()>1.0 {continue;}
        let gain = attacker.map_or(0.0, |a| distance(site.at,a)-distance(origin,a));
        if attacker.is_some() && gain<1.0 { continue; }
        let score=4.0*gain-d-2.0*(site.at[1]-origin[1]).abs();
        if best.iter().any(|(_,at)|*at==site.at){continue;}
        let i=best.partition_point(|(old,_)|*old>=score);
        if i<limit{best.insert(i,(score,site.at));best.truncate(limit);}
    }
    best.into_iter().map(|(_,at)|at).collect()
}
pub fn rank(origin: Point, attacker: Option<Point>, sites: &[Site]) -> Option<Point> {
    ranked(origin,attacker,sites).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    const O:Point=[0.,0.,0.];
    fn site(at:Point)->Site{Site{at,loaded:true,clear:true,supported:true,visible:true}}
    fn sensors()->Sensors{Sensors{air:300,lava:false,burning:false,falling:false}}
    #[test]fn air_preempts_threat(){assert_eq!(Sensors{air:10,lava:true,..sensors()}.danger(1.,true),Danger::Drowning);}
    #[test]fn lava_preempts_attack(){assert_eq!(Sensors{lava:true,..sensors()}.danger(1.,true),Danger::Lava);}
    #[test]fn fall_preempts_fire(){assert_eq!(Sensors{falling:true,burning:true,..sensors()}.danger(1.,true),Danger::Fall);}
    #[test]fn fire_preempts_attack(){assert_eq!(Sensors{burning:true,..sensors()}.danger(1.,true),Danger::Fire);}
    #[test]fn low_hp(){assert_eq!(sensors().danger(0.2,false),Danger::CriticalHealth);}
    #[test]fn healthy(){assert_eq!(sensors().danger(1.,false),Danger::None);}
    #[test]fn fall_sensor(){assert_eq!(falling(false,4.),Some(true));assert_eq!(falling(true,4.),Some(false));assert_eq!(falling(false,2.),Some(false));}
    #[test]fn invalid_sensor(){assert_eq!(falling(false,f64::NAN),None);assert_eq!(falling(false,-1.),None);}
    #[test]fn unsafe_sites_refused(){let s=site([2.,0.,0.]);assert_eq!(rank(O,None,&[Site{loaded:false,..s},Site{clear:false,..s},Site{supported:false,..s},Site{visible:false,..s}]),None);}
    #[test]fn no_downward_cliff(){assert_eq!(rank(O,None,&[site([2.,-2.,0.])]),None);}
    #[test]fn no_far_site(){assert_eq!(rank(O,None,&[site([10.,0.,0.])]),None);}
    #[test]fn nearest_dry_site(){assert_eq!(rank(O,None,&[site([6.,0.,0.]),site([2.,0.,0.])]),Some([2.,0.,0.]));}
    #[test]fn away_from_threat(){assert_eq!(rank(O,Some([2.,0.,0.]),&[site([1.,0.,0.]),site([-4.,0.,0.])]),Some([-4.,0.,0.]));}
    #[test]fn no_approaching_threat(){assert_eq!(rank(O,Some([3.,0.,0.]),&[site([2.,0.,0.])]),None);}
    #[test]fn nan_refused(){assert_eq!(rank(O,None,&[site([f64::NAN,0.,0.])]),None);}
    #[test]fn fallback_order_and_limit(){assert_eq!(ranked(O,None,&[site([6.,0.,0.]),site([2.,0.,0.]),site([3.,0.,0.]),site([2.,0.,0.]),site([4.,0.,0.])]),vec![[2.,0.,0.],[3.,0.,0.],[4.,0.,0.]]);}
    #[test]fn bounded_scan(){let mut s=vec![site([20.,0.,0.]);72];s.push(site([2.,0.,0.]));assert_eq!(rank(O,None,&s),None);}
    #[test]fn ranked_prefers_higher_ground_when_equal_distance(){let s=[site([2.,1.,0.]),site([2.,-1.,0.])];assert_eq!(rank(O,None,&s),Some([2.,1.,0.]));}
    #[test]fn ranked_excludes_sites_toward_attacker(){let s=[site([-2.,0.,0.]),site([2.,0.,0.])];assert_eq!(rank(O,Some([-3.,0.,0.]),&s),Some([2.,0.,0.]));assert_eq!(rank(O,Some([-3.,0.,0.]),&s[..1]),None);}
    #[test]fn danger_attacker_requires_attacker_flag(){assert_eq!(Sensors{air:300,lava:false,burning:false,falling:false}.danger(1.,true),Danger::Attacker);}
    #[test]fn danger_none_when_healthy_and_safe(){assert_eq!(Sensors{air:300,lava:false,burning:false,falling:false}.danger(1.,false),Danger::None);}
}
