//! Pure, continuous pose curves shared by all the baked rigid mesh groups.
#[derive(Clone,Copy,Debug,Default)]
pub struct Input{
    pub age:f32,pub walk_pos:f32,pub speed:f32,pub head_yaw:f32,pub head_pitch:f32,
    pub swimming:bool,pub hurt:bool,pub death:f32,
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
    let emerge=0.05+0.95*smooth(age/24.);
    let stroke=(age*0.34).sin()*live;
    let mut limb=[-step,step,step,-step];
    if i.swimming{limb=[-55.*live+stroke*38.,-55.*live-stroke*38.,stroke*18.,-stroke*18.];}
    let settle=(1.-smooth(age/24.))*live;
    let hair=std::array::from_fn(|j|{
        ((age*0.14-j as f32*0.43).sin()*1.5+step*0.075+swim*stroke*4.)*live
    });
    Pose{
        emerge,lean:(speed*6.+swim*55.)*live+settle*10.,
        roll:(phase.sin()*speed*2.5+idle*0.55)*live,
        breath:1.+idle*0.007*(1.-speed),
        head_yaw:finite(i.head_yaw).clamp(-75.,75.)*live,
        head_pitch:finite(i.head_pitch).clamp(-55.,55.)*live,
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
