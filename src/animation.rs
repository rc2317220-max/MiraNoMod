//! Pure, continuous pose curves shared by all the baked rigid mesh groups.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Gesture{#[default] None,Wake,Attack,Mine,Place,Eat}
impl Gesture{
    pub fn code(self)->i32{match self{Self::None=>0,Self::Wake=>1,Self::Attack=>2,Self::Mine=>3,Self::Place=>4,Self::Eat=>5}}
    pub fn from_code(n:i32)->Option<Self>{Some(match n{0=>Self::None,1=>Self::Wake,2=>Self::Attack,3=>Self::Mine,4=>Self::Place,5=>Self::Eat,_=>return None})}
    pub fn duration(self)->i64{match self{Self::None=>0,Self::Wake=>24,Self::Attack=>10,Self::Mine=>10,Self::Place=>8,Self::Eat=>24}}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Cue{pub gesture:Gesture,pub tick:i64}
#[derive(Clone,Copy,Debug,Default)]
pub struct Input{
    pub age:f32,pub walk_pos:f32,pub speed:f32,pub head_yaw:f32,pub head_pitch:f32,
    pub swimming:bool,pub hurt:bool,pub death:f32,
    pub gesture:Gesture,pub gesture_age:f32,pub synced:bool,
}
#[derive(Clone,Copy,Debug)]
pub struct Pose{
    pub emerge:f32,pub lean:f32,pub roll:f32,pub breath:f32,pub head_yaw:f32,
    pub head_pitch:f32,pub hair:[f32;5],pub limb:[f32;4],pub tint:u32,
}
fn finite(v:f32)->f32{if v.is_finite(){v}else{0.}}
fn smooth(t:f32)->f32{let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
pub fn sample(i:Input)->Pose{
    let age=finite(i.age).max(0.);
    let speed=finite(i.speed).clamp(0.,1.);
    let death=smooth(finite(i.death)/20.);
    let live=1.-death;
    let phase=finite(i.walk_pos)*0.6662;
    let step=phase.cos()*speed*38.*live;
    let idle=(age*0.11).sin()*live;
    let swim=if i.swimming{1.}else{0.};
    let emergence_age=if i.synced{if i.gesture==Gesture::Wake{finite(i.gesture_age)}else{24.}}else{age};
    let emerge=0.05+0.95*smooth(emergence_age/24.);
    let stroke=(age*0.34).sin()*live;
    let mut limb=[-step,step,step,-step];
    if i.swimming{limb=[-55.*live+stroke*38.,-55.*live-stroke*38.,stroke*18.,-stroke*18.];}
    let settle=(1.-smooth(emergence_age/24.))*live;
    let hair=std::array::from_fn(|j|{
        ((age*0.14-j as f32*0.43).sin()*1.5+step*0.075+swim*stroke*4.)*live
    });
    let mut head_nod=0.;let mut action_lean=0.;
    if !i.swimming&&i.death<=0.&&i.gesture.duration()>0{
        let t=(finite(i.gesture_age)/i.gesture.duration() as f32).clamp(0.,1.);
        let envelope=(t*std::f32::consts::PI).sin().max(0.);
        let stroke=(t*std::f32::consts::PI*2.).sin();
        match i.gesture{
            Gesture::Attack=>{limb[0]=limb[0]*(1.-envelope)-95.*envelope;action_lean=12.*envelope;},
            Gesture::Mine=>{limb[0]=limb[0]*(1.-envelope)-80.*envelope-20.*stroke*envelope;action_lean=8.*envelope;},
            Gesture::Place=>{limb[0]=limb[0]*(1.-envelope)-65.*envelope;head_nod=6.*envelope;},
            Gesture::Eat=>{limb[0]=limb[0]*(1.-envelope)-105.*envelope+7.*stroke*envelope;head_nod=13.*envelope;},
            _=>{}
        }
    }
    Pose{
        emerge,lean:action_lean+(speed*6.+swim*55.)*live+settle*10.,
        roll:(phase.sin()*speed*2.5+idle*0.55)*live,
        breath:1.+idle*0.007*(1.-speed),
        head_yaw:finite(i.head_yaw).clamp(-75.,75.)*live,
        head_pitch:(finite(i.head_pitch).clamp(-55.,55.)+head_nod)*live,
        hair,limb,tint:if i.hurt{0xffffb3b3}else{0xffffffff},
    }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn emergence_monotonic(){let mut last=0.;for t in 0..30{let p=sample(Input{age:t as f32,..Default::default()});assert!(p.emerge>=last);last=p.emerge;}assert_eq!(last,1.);}
 #[test]fn walk_opposite_limbs(){let p=sample(Input{age:40.,speed:1.,..Default::default()});assert_eq!(p.limb[0],-p.limb[1]);assert_eq!(p.limb[0],p.limb[3]);}
 #[test]fn real_swim_and_hurt(){let p=sample(Input{age:40.,swimming:true,hurt:true,..Default::default()});assert!(p.lean>50.);assert_eq!(p.tint,0xffffb3b3);}
 #[test]fn invalid_floats_are_finite(){let p=sample(Input{age:f32::NAN,walk_pos:f32::INFINITY,speed:f32::NAN,..Default::default()});assert!(p.emerge.is_finite()&&p.limb.iter().all(|v|v.is_finite()));}
}

#[cfg(test)]mod gesture_tests{use super::*;#[test]fn synced_idle_does_not_respawn(){assert_eq!(sample(Input{synced:true,..Default::default()}).emerge,1.);}#[test]fn attack_and_food_are_distinct(){let p=sample(Input{age:40.,gesture:Gesture::Attack,gesture_age:5.,..Default::default()});let q=sample(Input{age:40.,gesture:Gesture::Eat,gesture_age:12.,..Default::default()});assert!(p.limb[0]< -80.&&q.limb[0]<p.limb[0]);}#[test]fn all_codes_roundtrip(){for i in 0..=5{assert_eq!(Gesture::from_code(i).unwrap().code(),i);}assert!(Gesture::from_code(6).is_none());}
#[test]fn emergence_reaches_one(){let p=sample(Input{age:30.,..Default::default()});assert_eq!(p.emerge,1.);}
#[test]fn gesture_duration_is_correct(){assert_eq!(Gesture::Wake.duration(),24);assert_eq!(Gesture::Attack.duration(),10);assert_eq!(Gesture::Mine.duration(),10);assert_eq!(Gesture::Place.duration(),8);assert_eq!(Gesture::Eat.duration(),24);assert_eq!(Gesture::None.duration(),0);}
#[test]fn gesture_code_roundtrip(){for i in 0..=5{assert_eq!(Gesture::from_code(i).unwrap().code(),i);}}
}
