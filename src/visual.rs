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
        let step=state.map_or(0.,|s|(s.walk_animation_pos*0.6662).cos()*s.walk_animation_speed.clamp(0.,1.)*38.);
        draw.push();
        draw.rotate_about([0.,1.,0.],-body,[0.;3]);
        if let Some(s)=state{
            let k=s.scale*s.age_scale;
            if k.is_finite()&&k>0.{draw.scale([k;3]);}
            if s.death_time>0.{draw.rotate_about([0.,0.,1.],(s.death_time/20.).clamp(0.,1.)*90.,[0.;3]);}
        }
        for (g,m) in GROUPS.iter().zip(models.iter()){
            draw.push();
            if (2..=7).contains(&g.bone){
                if let Some(s)=state{
                    draw.rotate_about([0.,1.,0.],-s.y_rot.clamp(-75.,75.),PIVOTS[2]);
                    draw.rotate_about([1.,0.,0.],s.x_rot.clamp(-55.,55.),PIVOTS[2]);
                }
                if g.bone>=3{
                    let sway=step*0.08+(e.age*0.13).sin()*1.25;
                    draw.rotate_about([1.,0.,0.],sway,PIVOTS[g.bone]);
                }
            }else if g.bone>=8{
                let angle=match g.bone{8|11=>-step,9|10=>step,_=>0.};
                draw.rotate_about([1.,0.,0.],angle,PIVOTS[g.bone]);
            }
            draw.set_light(if g.emissive{0xf0f0}else{light});
            let result=draw.model(*m,0xffffffff);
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
