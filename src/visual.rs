//! Baked, rigid-skinned R08 geometry. No model allocation or parsing per frame.
use mod_api::*;
use std::sync::{Arc,RwLock};
struct Group {id:&'static str,offset:usize,count:usize,bone:usize,emissive:bool}
include!("mesh_generated.rs");
static MODELS:RwLock<Vec<ModelRef>>=RwLock::new(Vec::new());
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
