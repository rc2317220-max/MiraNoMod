//! Persistent first awakening (F01 candidate). One disk journal per save.
//! Never interpret a missing resident entity as a destroyed identity.
use mod_api::*;
use std::ops::ControlFlow;
const KIND: &str = "mira:mira";
const OWNER_PREFIX: &str = "mira:owner/";
const BODY_TAG: &str = "mira:body_v3";

use crate::identity::{Journal, Identity, State};

pub fn initialize(host: &mut dyn ServerHost) {
    if let Some(world) = host.world_dir() {
        // Only the initial world spawn hook calls this; existing saves remain uninitialized.
        let _ = Journal::new(&world).initialize_new_world();
    }
}
/// Admission is tied to the saved world + stable UUID, not a transient entity ID.
pub fn registered_identity(host:&mut dyn ServerHost,e:EntityRef)->Option<Identity> {
    if !super::is_mira(host,e)||!super::tag(host,e,BODY_TAG){return None;}
    let owner=super::owner(host,e)?;
    let uuid=e.uuid(host)?;
    let world=host.world_dir()?;
    match Journal::new(&world).state(){
        Ok(State::Recorded(id)) if id.matches(owner,uuid)=>Some(id),
        _=>None,
    }
}
pub fn registered(host:&mut dyn ServerHost,e:EntityRef)->bool {
    registered_identity(host,e).is_some()
}
fn safe_site(host: &dyn ServerHost, level: LevelRef, p: PlayerRef) -> Option<[f64; 3]> {
    let at = p.entity().position(host)?;
    if !at.iter().all(|x| x.is_finite()&&*x>=f64::from(i32::MIN)+4.&&*x<=f64::from(i32::MAX)-4.) { return None; }
    let [x, y, z] = at.map(|x| x.floor() as i32);
    for [dx, dz] in [[2,0],[-2,0],[0,2],[0,-2],[2,1],[-2,1],[1,2],[1,-2]] {
        let b = [x.checked_add(dx)?, y, z.checked_add(dz)?];
        let floor = [b[0], y.checked_sub(1)?, b[2]];
        let above = [b[0], y.checked_add(1)?, b[2]];
        if [floor,b,above].into_iter().any(|v|level.entity_ticking(host,v)!=Some(true)){continue;}
        #[cfg(not(mira_legacy_sdk_check))]
        {
            let [min_x,min_z,max_x,max_z]=level.world_border(host)?;
            if f64::from(b[0])<min_x||f64::from(b[2])<min_z||f64::from(b[0])+1.>max_x||f64::from(b[2])+1.>max_z{continue;}
        }
        if !super::safe_ground(host, level, floor)
            || !super::block_is_air(host, level, b)
            || !super::block_is_air(host, level, above) { continue; }
        let pos = [f64::from(b[0])+0.5, f64::from(y), f64::from(b[2])+0.5];
        let min = [pos[0]-0.31,pos[1],pos[2]-0.31];
        let max = [pos[0]+0.31,pos[1]+1.95,pos[2]+0.31];
        if level.has_collisions(host, [min[0],min[1],min[2],max[0],max[1],max[2]]) != Some(false) { continue; }
        let mut occupied = false;
        if level.visit_entities_in(host, min, max, &mut |_| {
            occupied = true;
            ControlFlow::Break(())
        }).is_err() || occupied { continue; }
        return Some(pos);
    }
    None
}

pub fn first_wake(host: &mut dyn ServerHost, p: PlayerRef) -> &'static str {
    if !p.is_singleplayer_owner(host) || host.server_max_players().is_some() || p.is_spectator(host) != Some(false)
        || host.living(p.entity()).and_then(|l| l.alive(host)) != Some(true) {
        return "Sistema Mira: primeiro despertar disponível apenas ao anfitrião vivo.";
    }
    let Some(level) = p.entity().level(host) else { return "Sistema Mira: mundo indisponível."; };
    if !level.in_place(host) {return "Sistema Mira: mundo indisponível."; }
    let Some(world)=host.world_dir() else{return "Sistema Mira: diretório do mundo indisponível.";};
    let journal=Journal::new(&world);
    let Some(tags)=p.entity().tags(host)else{return "Sistema Mira: vínculo indisponível.";};
    if !matches!(journal.state(),Ok(State::Recorded(_)))&&level.dimension().id(host)!=Some("minecraft:overworld"){return "Sistema Mira: primeiro despertar requer o Overworld ativo.";}
    if matches!(journal.state(),Ok(State::Uninitialized)){
        if tags.contains("mira:bonded"){return "Sistema Mira: vínculo anterior; migração necessária.";}
        let Some(pos)=p.entity().position(host)else{return "Sistema Mira: posição indisponível.";};
        if !pos.iter().all(|v|v.is_finite()){return "Sistema Mira: posição inválida.";}
        let mut existing=false;
        if level.visit_entities_in(host,pos.map(|v|v-32.),pos.map(|v|v+32.),&mut |e|{
            if super::is_mira(host,e){existing=true;ControlFlow::Break(())}else{ControlFlow::Continue(())}
        }).is_err()||existing{return "Sistema Mira: corpo anterior ou consulta indisponível; migração necessária.";}
        if journal.initialize_new_world().is_err(){return "Sistema Mira: não consegui iniciar o registro deste mundo.";}
    }
    match journal.state() {
        Ok(State::Available) => {},
        Ok(State::Uninitialized) => return "Sistema Mira: mundo anterior à migração; despertar bloqueado até migração segura.",
        Ok(State::Reserved(_)) => return "Sistema Mira: despertar anterior ainda não reconciliado; não criarei outro corpo.",
        Ok(State::Recorded(id))=>{
            if id.owner!=p.uuid(){return "Sistema Mira: este mundo já possui outro vínculo.";}
            if let Some(e)=super::nearby_owned(host,p,24.){
                if registered(host,e)&&super::set_mode(host,e,crate::brain::Mode::Follow){
                    return "Mira: Estou aqui. Vou tentar me aproximar quando for seguro.";
                }
            }
            return "Sistema Mira: Mira já existe neste mundo. Não encontrei o corpo próximo; não criarei uma cópia.";
        },
        Err(_) => return "Sistema Mira: registro indisponível ou inválido; nada foi alterado.",
    }
    // R01's binding persists independently from chunk residency. Do not erase it.
    let Some(tags) = p.entity().tags(host) else { return "Sistema Mira: vínculo indisponível."; };
    if tags.contains("mira:bonded") { return "Sistema Mira: vínculo anterior detectado; migração necessária."; }
    let Some(pos) = safe_site(host, level, p) else { return "Sistema Mira: não há espaço seguro próximo."; };
    let owner = p.uuid();
    if owner == 0 { return "Sistema Mira: identidade do anfitrião inválida."; }

    // Reserve on disk before spawning. Uncertain failures remain reserved.
    if journal.reserve(owner).is_err(){return "Sistema Mira: não foi possível reservar a identidade.";}
    // Engine writes participate in its journal; disk reservation deliberately survives abort.
    // A successful transaction is not proof that the deferred join was admitted.
    let result = host.transaction(|host, _| -> Result<EntityRef, ()> {
        if !matches!(journal.state(), Ok(State::Reserved(id)) if id==owner) { return Err(()); }
        let e = level.spawn_mob(host, KIND, pos, SpawnReason::Triggered).ok_or(())?;
        let uuid = e.uuid(host).ok_or(())?;
        if uuid == 0 { return Err(()); }
        if !e.add_tag(host, &format!("{OWNER_PREFIX}{owner:032x}")) || !e.add_tag(host, BODY_TAG) {
            return Err(());
        }
        let mob = host.mob(e).ok_or(())?;
        if !mob.set_persistence_required(host) { return Err(()); }
        // Legacy guard also protects the existing player's state during migration.
        if !p.entity().add_tag(host, "mira:bonded") { return Err(()); }
        journal.record(Identity { owner, body: uuid }).map_err(|_| ())?;
        Ok(e)
    });
    let Ok(e)=result else{return "Sistema Mira: despertar não confirmado; reserva mantida para reconciliação.";};
    if e.level(host)!=Some(level)||host.living(e).and_then(|l|l.alive(host))!=Some(true)||!registered(host,e){
        return "Sistema Mira: ingresso do corpo não confirmado; identidade preservada.";
    }
    crate::visual::cue(host,e,crate::animation::Gesture::Wake);
    // Request save; the API does not promise durable atomicity across files.
    let _ = level.request_save(host);
    "Mira: Estou aqui. Vou conhecer os arredores."
}
