//! Persistent first awakening (F01 candidate). One disk journal per save.
//! Never interpret a missing resident entity as a destroyed identity.
use mod_api::*;
use std::{ops::ControlFlow, sync::Arc};
use mod_api::client::widgets::Button;

const CHANNEL: &str = "mira:awaken";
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
pub fn register(registrar: &mut dyn Registrar) {
    registrar.payload_handlers().registrar("1").optional().play_to_server(
        PayloadId(CHANNEL.into()), Arc::new(Awaken));
}
struct Awaken;
impl IPayloadHandler for Awaken {
    fn handle(&self, payload: PayloadBytes, ctx: &mut dyn IPayloadContext)
        -> Result<(), PayloadHandleError>
    {
        if payload.0.as_slice() != [1] { return Ok(()); }
        let Ok(p) = ctx.player() else { return Ok(()); };
        let Ok(host) = ctx.server_host() else { return Ok(()); };
        // Server owns every argument. Client provides no UUID, coordinates or item.
        let outcome = first_wake(host, p);
        let _ = p.tell(host, Text::literal(outcome));
        Ok(())
    }
}

fn safe_site(host: &dyn ServerHost, level: LevelRef, p: PlayerRef) -> Option<[f64; 3]> {
    let at = p.entity().position(host)?;
    if !at.iter().all(|x| x.is_finite()) { return None; }
    let [x, y, z] = at.map(|x| x.floor() as i32);
    for [dx, dz] in [[2,0],[-2,0],[0,2],[0,-2],[2,1],[-2,1],[1,2],[1,-2]] {
        let b = [x.checked_add(dx)?, y, z.checked_add(dz)?];
        let floor = [b[0], y.checked_sub(1)?, b[2]];
        let above = [b[0], y.checked_add(1)?, b[2]];
        if level.entity_ticking(host, b) != Some(true) { continue; }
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

fn first_wake(host: &mut dyn ServerHost, p: PlayerRef) -> &'static str {
    if !p.is_singleplayer_owner(host) || p.is_spectator(host) != Some(false)
        || host.living(p.entity()).and_then(|l| l.alive(host)) != Some(true) {
        return "Sistema Mira: primeiro despertar disponível apenas ao anfitrião vivo.";
    }
    let Some(level) = p.entity().level(host) else { return "Sistema Mira: mundo indisponível."; };
    if level.dimension().id(host) != Some("minecraft:overworld") || !level.in_place(host) {
        return "Sistema Mira: primeiro despertar requer o Overworld ativo.";
    }
    let Some(world)=host.world_dir() else{return "Sistema Mira: diretório do mundo indisponível.";};
    let journal=Journal::new(&world);
    match journal.state() {
        Ok(State::Available) => {},
        Ok(State::Uninitialized) => return "Sistema Mira: mundo anterior à migração; despertar bloqueado até migração segura.",
        Ok(State::Reserved(_)|State::Recorded(_)) => return "Sistema Mira: identidade já reservada; não criarei outro corpo.",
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
    let result = host.transaction(|host, _| -> Result<(), ()> {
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
        Ok(())
    });
    if result.is_err() { return "Sistema Mira: despertar não confirmado; reserva mantida para reconciliação."; }
    // Request save; the API does not promise durable atomicity across files.
    let _ = level.request_save(host);
    "Sistema Mira: despertar solicitado. Verifique a presença do corpo antes de conversar."
}

pub fn screen(host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
    if event.screen.id == "paused" && host.has_channel(&PayloadId(CHANNEL.into())) {
        let [_, _, w, h] = event.screen.rect;
        if w<116.0||h<36.0{return;}
        event.widgets.add_button(Button::new(
            [w-108.0, 8.0_f32.min((h-22.0).max(0.0)), 100.0, 20.0],
            Text::literal("Mira"), |_, host| { host.mod_screen_open("mira"); },
        ));
    } else if host.mod_screen() == Some("mira") && host.has_channel(&PayloadId(CHANNEL.into())) {
        let [_, _, w, h] = event.screen.rect;
        if w<76.0||h<56.0{return;}
        let width = (w-16.0).clamp(60.0, 200.0);
        let x = (w-width)*0.5;
        let y = (h*0.5-26.0).max(4.0);
        event.widgets.add_button(Button::new(
            [x, y, width, 20.0], Text::literal("Primeiro despertar"),
            |_, host| {
                if host.send_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(vec![1])).is_ok() {
                    host.close_screen();
                }
            },
        ));
        event.widgets.add_button(Button::new(
            [x, y+24.0, width, 20.0], Text::literal("Voltar"),
            |_, host| { host.close_screen(); },
        ));
    }
}
