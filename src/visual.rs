//! Baked, rigid-skinned R08 geometry. No model allocation or parsing per frame.
use mod_api::*;
use std::sync::{Arc,RwLock};
use crate::animation::{Cue,Gesture};
struct Group {id:&'static str,offset:usize,count:usize,bone:usize,emissive:bool}
include!("mesh_generated.rs");
static MODELS:RwLock<Vec<ModelRef>>=RwLock::new(Vec::new());
#[cfg(not(mira_legacy_sdk_check))]
static CUES:RwLock<Option<AttachmentKey<Cue>>>=RwLock::new(None);
#[cfg(not(mira_legacy_sdk_check))]
static FRAMES:std::sync::Mutex<Option<std::collections::HashMap<u32,(Cue,f32,f32)>>>=std::sync::Mutex::new(None);
pub fn register_cues(r:&mut dyn Registrar){
    #[cfg(not(mira_legacy_sdk_check))]
    {
        let key=r.register_attachment_type(AttachmentDescriptor::new("mira:gesture_v1",Cue::default).sync(AttachmentSyncCodec::new(
            |c:&Cue,_,_|Ok(Some([("kind".into(),Tag::Int(c.gesture.code())),("tick".into(),Tag::Long(c.tick))].into())),
            |tag,_|match (tag.get(&"kind".into()),tag.get(&"tick".into())){
                (Some(Tag::Int(k)),Some(Tag::Long(t))) if *t>=0=>Gesture::from_code(*k).map(|gesture|Cue{gesture,tick:*t}).ok_or(AttachmentError::Decode),
                _=>Err(AttachmentError::Decode),
            }
        ))).ok();
        *CUES.write().unwrap_or_else(|e|e.into_inner())=key;
    }
    #[cfg(mira_legacy_sdk_check)]let _=r;
}
/// Presentation follows accepted actions. The sync attachment is deliberately
/// not persisted, so a world reload cannot resurrect a combat animation.
pub fn cue(host:&mut dyn ServerHost,e:EntityRef,gesture:Gesture){
    #[cfg(not(mira_legacy_sdk_check))]
    {
        let Some(key)=CUES.read().unwrap_or_else(|e|e.into_inner()).clone()else{return;};
        let Some(tick)=e.level(host).filter(|l|l.in_place(host)).and_then(|l|l.game_time(host)).filter(|&t|t>=0)else{return;};
        let holder=Holder::Entity(e.id());
        if key.get_existing(host,holder,|v|v.copied()).ok().flatten().is_some_and(|old|
            old.gesture==gesture&&tick>=old.tick&&tick-old.tick<gesture.duration()){return;}
        let _=key.set(host,holder,Cue{gesture,tick});
    }
    #[cfg(mira_legacy_sdk_check)]let _=(host,e,gesture);
}
pub fn expire(host:&mut dyn ServerHost,e:EntityRef,tick:i64){
    #[cfg(not(mira_legacy_sdk_check))]
    {
        let Some(key)=CUES.read().unwrap_or_else(|e|e.into_inner()).clone()else{return;};
        let holder=Holder::Entity(e.id());
        if key.get_existing(host,holder,|v|v.copied()).ok().flatten().is_some_and(|old|
            old.gesture!=Gesture::None&&(tick<old.tick||tick-old.tick>=old.gesture.duration())){
            let _=key.set(host,holder,Cue{gesture:Gesture::None,tick:tick.max(0)});
        }
    }
    #[cfg(mira_legacy_sdk_check)]let _=(host,e,tick);
}
pub fn reset_frames(){
    #[cfg(not(mira_legacy_sdk_check))]
    {FRAMES.lock().unwrap_or_else(|e|e.into_inner()).take();}
}
#[cfg(not(mira_legacy_sdk_check))]
fn frame_cue(e:&EntityRenderState)->(Gesture,f32,bool){
    let Some(key)=CUES.read().unwrap_or_else(|e|e.into_inner()).clone()else{return (Gesture::None,0.,false);};
    let Some(attachments)=e.attachments.as_ref()else{return (Gesture::None,0.,false);};
    let Ok(cue)=attachments.get(&key)else{return (Gesture::None,0.,false);};
    let cue=cue.copied().unwrap_or_default();
    let mut g=FRAMES.lock().unwrap_or_else(|e|e.into_inner());
    let cache=g.get_or_insert_with(std::collections::HashMap::new);
    if cue.gesture==Gesture::None{cache.remove(&e.id);return (Gesture::None,0.,true);}
    let age=if e.age.is_finite(){e.age.max(0.)}else{0.};
    if cache.len()>=64&&!cache.contains_key(&e.id){cache.clear();}
    let entry=cache.entry(e.id).or_insert((cue,age,age));
    if entry.0!=cue||age<entry.2{*entry=(cue,age,age);}
    entry.2=age;
    (cue.gesture,(age-entry.1).clamp(0.,cue.gesture.duration() as f32),true)
}
pub fn register_models(event:&mut StandaloneModelsEvent<'_>){
    for g in GROUPS { event.register_model(g.id); }
}
pub fn bake_complete(host:&mut dyn ClientHost){
    let models=GROUPS.iter().map(|g|host.render_assets().model(&Identifier::parse(g.id).unwrap())).collect::<Result<Vec<_>,_>>();
    *MODELS.write().unwrap_or_else(|e|e.into_inner())=models.unwrap_or_default();
}
struct MiraRenderer;
impl EntityRenderer for MiraRenderer {
    fn submit(&self,e:&EntityRenderState,draw:&mut dyn BlockEntityDrawContext)->Result<(),String>{
        let models=MODELS.read().unwrap_or_else(|e|e.into_inner());
        if models.len()!=GROUPS.len(){return Err("Mira: modelos não publicados".into());}
        let light=draw.light();
        let state=e.living.as_ref();
        let body=state.map_or(e.yaw,|s|s.body_rot);
        let mut input=crate::animation::Input{age:e.age,..Default::default()};
        if let Some(s)=state{
            input.walk_pos=s.walk_animation_pos;input.speed=s.walk_animation_speed;input.head_yaw=s.y_rot;input.head_pitch=s.x_rot;input.death=s.death_time;
            #[cfg(not(mira_legacy_sdk_check))]
            {input.swimming=s.is_in_water;input.hurt=s.has_red_overlay;}
        }
        #[cfg(not(mira_legacy_sdk_check))]
        {let (gesture,age,synced)=frame_cue(e);input.gesture=gesture;input.gesture_age=age;input.synced=synced;}
        let pose=crate::animation::sample(input);
        draw.push();
        draw.rotate_about([0.,1.,0.],-body,[0.;3]);
        draw.scale([pose.emerge;3]);
        draw.rotate_about([1.,0.,0.],pose.lean,PIVOTS[1]);
        draw.rotate_about([0.,0.,1.],pose.roll,PIVOTS[1]);
        draw.scale([1.,pose.breath,1.]);
        if let Some(s)=state{
            let k=s.scale*s.age_scale;
            if k.is_finite()&&k>0.{draw.scale([k;3]);}
            if s.death_time>0.{draw.rotate_about([0.,0.,1.],(s.death_time/20.).clamp(0.,1.)*90.,[0.;3]);}
        }
        for (g,m) in GROUPS.iter().zip(models.iter()){
            draw.push();
            if (2..=7).contains(&g.bone){
                draw.rotate_about([0.,1.,0.],-pose.head_yaw,PIVOTS[2]);
                draw.rotate_about([1.,0.,0.],pose.head_pitch,PIVOTS[2]);
                if g.bone>=3{draw.rotate_about([1.,0.,0.],pose.hair[g.bone-3],PIVOTS[g.bone]);}
            }else if (8..=11).contains(&g.bone){
                draw.rotate_about([1.,0.,0.],pose.limb[g.bone-8],PIVOTS[g.bone]);
            }
            draw.set_light(if g.emissive{0xf0f0}else{light});
            let result=draw.model(*m,if g.emissive{0xffffffff}else{pose.tint});
            draw.pop();
            if let Err(err)=result {
                draw.set_light(light);draw.pop();
                return Err(format!("Mira: {err:?}"));
            }
        }
        draw.set_light(light);draw.pop();
        Ok(())
    }
}
pub fn register_renderer(event:&mut RegisterEntityRenderersEvent<'_>){
    event.renderers.register("mira:mira".into(),Arc::new(MiraRenderer));
}
