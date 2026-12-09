//! Persistent first awakening (F01 candidate). One disk journal per save.
//! Never interpret a missing resident entity as a destroyed identity.
use mod_api::*;
use std::{ops::ControlFlow, fs::File, io::Read, path::Path};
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

// Integrated owner is authoritative even when the game is opened to LAN.
// A dedicated server has no singleplayer owner; require explicit server-side UUID.
// Never infer ownership from operator status, client names, or join order.
pub fn integrated_owner(host:&dyn ServerHost,p:PlayerRef)->bool{
    crate::identity::integrated_owner(p.uuid(),
        host.players().singleplayer_profile().map(|profile|profile.uuid),
        p.is_singleplayer_owner(host))
}
/// Physical actions requiring an isolated world retain the restriction until
/// multiplayer transactions and permissions have passed in-game tests.
pub fn private_world_owner(host:&dyn ServerHost,p:PlayerRef)->bool{
    integrated_owner(host,p)&&host.server_max_players().is_none()
}
fn authorized(host:&dyn ServerHost,p:PlayerRef,world:&Path)->bool {
    if integrated_owner(host,p){return true;}
    if host.players().singleplayer_profile().is_some(){return false;}
    let path=world.join("sunrise-mod-data").join("mira").join("server-owner.txt");
    let Ok(file)=File::open(path)else{return false;};
    let mut text=String::new();
    if file.take(80).read_to_string(&mut text).is_err(){return false;}
    configured_owner(&text)==Some(p.uuid())
}
fn configured_owner(text:&str)->Option<u128>{
    let id=text.trim();
    let normalized=if id.len()==36 {
        if ![8,13,18,23].iter().all(|&i|id.as_bytes()[i]==b'-'){return None;}
        id.replace('-',"")
    }else{id.to_owned()};
    if normalized.len()!=32||!normalized.bytes().all(|b|b.is_ascii_hexdigit()){return None;}
    u128::from_str_radix(&normalized,16).ok().filter(|v|*v!=0)
}
/// Find the unique resident candidate. Never bind a body with any ownership
/// marker or replace a recorded identity. Nonresident entities are not loaded.
fn wake_candidate(host:&dyn ServerHost,level:LevelRef,p:PlayerRef)->Result<Option<EntityRef>,()>{
    let pos=p.entity().position(host).ok_or(())?;
    if !pos.iter().all(|v|v.is_finite()){return Err(());}
    let mut found=None;
    let mut conflict=false;
    level.visit_entities_in(host,pos.map(|v|v-32.),pos.map(|v|v+32.),&mut |e|{
        if !super::is_mira(host,e){return ControlFlow::Continue(());}
        if found.is_some(){conflict=true;return ControlFlow::Break(());}
        found=Some(e);
        ControlFlow::Continue(())
    }).map_err(|_|())?;
    if conflict{return Err(());}
    let Some(e)=found else{return Ok(None);};
    let tags=e.tags(host).ok_or(())?;
    if tags.contains(BODY_TAG)||tags.iter_utf16().any(|t|
        String::from_utf16(t).map_or(true,|s|s.starts_with(OWNER_PREFIX))){
        return Err(());
    }
    if host.living(e).and_then(|l|l.alive(host))!=Some(true)
        ||!e.position(host).is_some_and(|a|super::dist(a,pos)<=6.){return Err(());}
    Ok(Some(e))
}
pub fn registered_nearby(host:&mut dyn ServerHost,p:PlayerRef,r:f64)->Option<EntityRef>{
    let world=host.world_dir()?;
    let State::Recorded(id)=Journal::new(&world).state().ok()? else{return None;};
    if id.owner!=p.uuid(){return None;}
    let level=p.entity().level(host)?;
    let pos=p.entity().position(host)?;
    let e=if let Some(e)=level.entity_by_uuid(host,EntityUuid(id.body)){e}else{
        // Fallback for a resident custom entity not yet visible in the UUID
        // lookup. Collect handles under shared access, then verify UUID with
        // the mutable host; never choose by a tag alone.
        let mut candidates=Vec::new();
        let bounds=level.visit_entities_in(host,pos.map(|v|v-r),pos.map(|v|v+r),&mut |e|{
            if super::is_mira(host,e)&&super::owner(host,e)==Some(id.owner){
                if candidates.len()>=16{return ControlFlow::Break(());}
                candidates.push(e);
            }
            ControlFlow::Continue(())
        });
        if !matches!(bounds,Ok(ControlFlow::Continue(()))){return None;}
        let mut exact=candidates.into_iter().filter(|&e|e.uuid(host)==Some(id.body));
        let e=exact.next()?;
        if exact.next().is_some(){return None;}
        e
    };
    if e.level(host)!=Some(level)||host.living(e).and_then(|l|l.alive(host))!=Some(true)
        ||!e.position(host).is_some_and(|a|super::dist(a,pos)<=r){return None;}
    (registered_identity(host,e)==Some(id)).then_some(e)
}
pub fn dialogue_diagnostic(host:&mut dyn ServerHost,p:PlayerRef)->&'static str{
    let Some(world)=host.world_dir()else{return "Sistema Mira: diretório do mundo indisponível.";};
    match Journal::new(&world).state(){
        Ok(State::Recorded(id)) if id.owner!=p.uuid()=> "Sistema Mira: Mira está vinculada a outro jogador.",
        Ok(State::Recorded(_)) if registered_nearby(host,p,24.).is_some()=> "Sistema Mira: aproxime-se até 6 blocos para conversar.",
        Ok(State::Recorded(_))=> "Sistema Mira: o corpo registrado está distante, descarregado ou com vínculo inconsistente. Nenhuma cópia será criada.",
        Ok(State::Reserved(_))=> "Sistema Mira: despertar anterior pendente de reconciliação.",
        Ok(State::Available|State::Uninitialized) if authorized(host,p,&world)=> "Sistema Mira: ainda não existe vínculo. Envie @Mira, apareça perto de um único corpo sem dono ou em local seguro.",
        Ok(State::Available|State::Uninitialized)=> "Sistema Mira: ainda não existe vínculo; somente o anfitrião autorizado pode iniciá-lo.",
        Err(_)=> "Sistema Mira: registro de identidade indisponível ou inválido.",
    }
}
#[cfg(test)]
mod owner_tests{
    use super::*;
    #[test]fn explicit_uuid_only(){
        assert_eq!(configured_owner("00000000-0000-0000-0000-000000000001\n"),Some(1));
        assert_eq!(configured_owner("00000000000000000000000000000001"),Some(1));
        for s in ["","YLove","00000000-0000-0000-0000-000000000000","00000000+0000-0000-0000-000000000001","1"]{assert_eq!(configured_owner(s),None);}
    }
}
pub fn first_wake(host: &mut dyn ServerHost, p: PlayerRef) -> &'static str {
    if p.is_spectator(host)!=Some(false){return "Sistema Mira: despertar indisponível no modo espectador ou modo não confirmado.";}
    if !crate::identity::alive(host.living(p.entity()).and_then(|l|l.alive(host)),p.entity().is_alive(host)){
        return "Sistema Mira: não consegui confirmar que seu jogador está vivo.";
    }

    let Some(level) = p.entity().level(host) else { return "Sistema Mira: mundo indisponível."; };
    if !level.in_place(host) {return "Sistema Mira: mundo indisponível."; }
    let Some(world)=host.world_dir() else{return "Sistema Mira: diretório do mundo indisponível.";};
    let journal=Journal::new(&world);
    let state=journal.state();
    if !matches!(state,Ok(State::Recorded(_)))&&!authorized(host,p,&world){
        eprintln!("[mira identity] wake denied: native_owner={}, profile_present={}, profile_uuid_matches={}, open_server={}, player_resolved={}",
            p.is_singleplayer_owner(host),host.players().singleplayer_profile().is_some(),
            host.players().singleplayer_profile().is_some_and(|profile|profile.uuid==p.uuid()),
            host.server_max_players().is_some(),host.player(p.uuid())==Some(p));
        return "Sistema Mira: não consegui confirmar que você é o dono deste mundo. Veja [mira identity] no log; em dedicado configure o UUID no servidor.";
    }
    let Some(tags)=p.entity().tags(host)else{return "Sistema Mira: vínculo indisponível.";};
    if !matches!(journal.state(),Ok(State::Recorded(_)))&&level.dimension().id(host)!=Some("minecraft:overworld"){return "Sistema Mira: primeiro despertar requer o Overworld ativo.";}
    if matches!(journal.state(),Ok(State::Uninitialized)){
        if tags.contains("mira:bonded"){return "Sistema Mira: vínculo anterior; migração necessária.";}
        if wake_candidate(host,level,p).is_err(){return "Sistema Mira: corpos ambíguos, distantes ou com vínculo anterior; nada foi alterado.";}
        if journal.initialize_new_world().is_err(){return "Sistema Mira: não consegui iniciar o registro deste mundo.";}
    }
    match journal.state() {
        Ok(State::Available) => {},
        Ok(State::Uninitialized) => return "Sistema Mira: mundo anterior à migração; despertar bloqueado até migração segura.",
        Ok(State::Reserved(_)) => return "Sistema Mira: despertar anterior ainda não reconciliado; não criarei outro corpo.",
        Ok(State::Recorded(id))=>{
            if id.owner!=p.uuid(){return "Sistema Mira: este mundo já possui outro vínculo.";}
            if let Some(e)=registered_nearby(host,p,24.){
                if super::set_mode(host,e,crate::brain::Mode::Follow){
                    return "Mira: Estou aqui. Vou tentar me aproximar quando for seguro.";
                }
                return "Sistema Mira: encontrei o corpo registrado, mas não consegui alterar o modo de movimento.";
            }
            return "Sistema Mira: Mira já existe neste mundo. Não encontrei o corpo próximo; não criarei uma cópia.";
        },
        Err(_) => return "Sistema Mira: registro indisponível ou inválido; nada foi alterado.",
    }
    // Legacy binding persists independently from chunk residency. Do not erase it.
    let Some(tags) = p.entity().tags(host) else { return "Sistema Mira: vínculo indisponível."; };
    if tags.contains("mira:bonded") { return "Sistema Mira: vínculo anterior detectado; migração necessária."; }
    let candidate=match wake_candidate(host,level,p){
        Ok(e)=>e,
        Err(())=>return "Sistema Mira: corpos ambíguos, distantes ou com vínculo anterior; nada foi alterado.",
    };
    let pos=if candidate.is_none(){
        let Some(pos)=safe_site(host,level,p)else{return "Sistema Mira: não há espaço seguro próximo.";};
        Some(pos)
    }else{None};
    let owner = p.uuid();
    if owner == 0 { return "Sistema Mira: identidade do anfitrião inválida."; }

    // Reserve on disk before spawning. Uncertain failures remain reserved.
    if journal.reserve(owner).is_err(){return "Sistema Mira: não foi possível reservar a identidade.";}
    // Engine writes participate in its journal; disk reservation deliberately survives abort.
    // A successful transaction is not proof that the deferred join was admitted.
    let result = host.transaction(|host, _| -> Result<EntityRef, ()> {
        if !matches!(journal.state(), Ok(State::Reserved(id)) if id==owner) { return Err(()); }
        let e=match candidate{
            Some(e) if wake_candidate(host,level,p)==Ok(Some(e))=>e,
            Some(_)=>return Err(()),
            None=>level.spawn_mob(host,KIND,pos.ok_or(())?,SpawnReason::Triggered).ok_or(())?,
        };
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
    if e.level(host)!=Some(level)||!e.added_to_level(host)||host.living(e).and_then(|l|l.alive(host))!=Some(true)||!registered(host,e){
        return "Sistema Mira: ingresso do corpo não confirmado; identidade preservada.";
    }
    crate::visual::cue(host,e,crate::animation::Gesture::Wake);
    // Request save; the API does not promise durable atomicity across files.
    let _ = level.request_save(host);
    if candidate.is_some(){"Mira: Agora reconheço você. Meu corpo existente foi vinculado."}
    else{"Mira: Estou aqui. Vou conhecer os arredores."}
}
