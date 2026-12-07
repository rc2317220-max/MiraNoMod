//! F01 candidate for the exact Preview 8 source API, not yet ABI validated.
use mod_api::*;
use mod_api::client::widgets::Button;
use std::{ops::ControlFlow, sync::Arc};
use crate::identity::{self, Identity, WakeGate, SCHEMA};

const CHANNEL: &str = "mira:awaken";
const KIND: &str = "mira:mira";
const BODY_TAG: &str = "mira:body_v3";
pub type Key = AttachmentKey<Identity>;

fn encode(v: &Identity, _: &CodecContext) -> Result<Option<Compound>, AttachmentError> {
    if Identity::new(v.owner,v.body).is_none() { return Err(AttachmentError::Encode); }
    let mut c=Compound::new();
    c.insert("schema".into(),Tag::Int(SCHEMA));
    for (name,word) in ["owner_hi","owner_lo","body_hi","body_lo"].into_iter().zip(v.words()) {
        c.insert(name.into(),Tag::Long(word));
    }
    Ok(Some(c))
}
fn decode(c: &Compound, _: &CodecContext) -> Result<Identity, AttachmentError> {
    let Some(Tag::Int(schema))=c.get(&"schema".into()) else {return Err(AttachmentError::Decode);};
    let mut words=[0;4];
    for (i,name) in ["owner_hi","owner_lo","body_hi","body_lo"].into_iter().enumerate() {
        let Some(Tag::Long(word))=c.get(&name.into()) else {return Err(AttachmentError::Decode);};
        words[i]=*word;
    }
    Identity::from_words(*schema,words).ok_or(AttachmentError::Decode)
}
pub fn register(registrar: &mut dyn Registrar) -> Option<Key> {
    let descriptor=AttachmentDescriptor::new("mira:world_identity",||Identity{owner:0,body:0})
        .serialize(AttachmentCodec::new(encode,decode));
    let key=registrar.register_attachment_type(descriptor).ok()?;
    registrar.payload_handlers().registrar("1").optional().play_to_server(
        PayloadId(CHANNEL.into()),Arc::new(Awaken(key.clone())));
    Some(key)
}
struct Awaken(Key);
impl IPayloadHandler for Awaken {
    fn handle(&self,payload:PayloadBytes,ctx:&mut dyn IPayloadContext)->Result<(),PayloadHandleError>{
        if payload.0.as_slice()!=[1]{return Ok(());}
        let Ok(p)=ctx.player() else{return Ok(());};
        let Ok(host)=ctx.server_host() else{return Ok(());};
        let result=first_wake(host,p,&self.0);
        let _=p.tell(host,Text::literal(result));
        Ok(())
    }
}
fn overworld(host:&dyn ServerHost,level:LevelRef)->bool{
    level.in_place(host) && level.dimension().id(host)==Some("minecraft:overworld")
}
fn record(host:&mut dyn ServerHost,key:&Key)->Result<Option<Identity>,()>{
    key.get_existing(host,Holder::Level,|v|v.copied()).map_err(|_|())
}
pub fn registered_owner(host:&mut dyn ServerHost,key:&Key,e:EntityRef)->Option<u128>{
    let level=e.level(host)?;
    if !overworld(host,level)||!super::is_mira(host,e)||!super::tag(host,e,BODY_TAG){return None;}
    let r=record(host,key).ok()??;
    let uuid=e.uuid(host)?;
    (r.body==uuid && r.owner!=0 && super::owner(host,e)==Some(r.owner)).then_some(r.owner)
}
fn safe_site(host:&dyn ServerHost,level:LevelRef,p:PlayerRef)->Option<[f64;3]>{
    let at=p.entity().position(host)?;
    if !at.iter().all(|x|x.is_finite()){return None;}
    let [x,y,z]=at.map(|x|x.floor() as i32);
    for [dx,dz] in [[2,0],[-2,0],[0,2],[0,-2],[2,1],[-2,1],[1,2],[1,-2]]{
        let b=[x.checked_add(dx)?,y,z.checked_add(dz)?];
        let floor=[b[0],y.checked_sub(1)?,b[2]];
        let above=[b[0],y.checked_add(1)?,b[2]];
        if level.entity_ticking(host,b)!=Some(true){continue;}
        if !super::safe_ground(host,level,floor)||!super::block_is_air(host,level,b)
            ||!super::block_is_air(host,level,above){continue;}
        let pos=[f64::from(b[0])+0.5,f64::from(y),f64::from(b[2])+0.5];
        let min=[pos[0]-0.31,pos[1],pos[2]-0.31];
        let max=[pos[0]+0.31,pos[1]+1.95,pos[2]+0.31];
        if level.has_collisions(host,[min[0],min[1],min[2],max[0],max[1],max[2]])!=Some(false){continue;}
        let mut occupied=false;
        if level.visit_entities_in(host,min,max,&mut |_|{occupied=true;ControlFlow::Break(())}).is_err()||occupied{continue;}
        return Some(pos);
    }
    None
}
fn first_wake(host:&mut dyn ServerHost,p:PlayerRef,key:&Key)->&'static str{
    // Restrict the initial experiment to the integrated server owner.
    let authorized=p.is_singleplayer_owner(host)&&p.is_spectator(host)==Some(false)
        &&host.living(p.entity()).and_then(|l|l.alive(host))==Some(true)&&p.uuid()!=0;
    if !authorized{return "Sistema Mira: primeiro despertar disponível apenas ao anfitrião vivo.";}
    let Some(level)=p.entity().level(host) else{return "Sistema Mira: mundo indisponível.";};
    if !overworld(host,level){return "Sistema Mira: primeiro despertar requer o Overworld ativo.";}
    let Some(tags)=p.entity().tags(host) else{return "Sistema Mira: vínculo indisponível.";};
    let legacy=tags.contains("mira:bonded");
    match identity::gate(authorized,true,legacy,record(host,key)){
        WakeGate::Allowed=>{},
        WakeGate::Recorded=>return "Sistema Mira: identidade já registrada; não criarei outro corpo.",
        WakeGate::Legacy=>return "Sistema Mira: vínculo anterior detectado; migração necessária.",
        _=>return "Sistema Mira: registro indisponível; despertar recusado.",
    }
    let Some(pos)=safe_site(host,level,p) else{return "Sistema Mira: não há espaço seguro próximo.";};
    let owner=p.uuid();
    // Recheck authoritative state inside the native transaction. No Token cost.
    // The journal is not a proof of atomic durability across files or deferred hooks.
    let result=host.transaction(|host,_|->Result<(),()>{
        if !matches!(record(host,key),Ok(None)){return Err(());}
        let e=level.spawn_mob(host,KIND,pos,SpawnReason::Triggered).ok_or(())?;
        let r=Identity::new(owner,e.uuid(host).ok_or(())?).ok_or(())?;
        if !e.add_tag(host,&format!("mira:owner/{owner:032x}"))||!e.add_tag(host,BODY_TAG){return Err(());}
        let mob=host.mob(e).ok_or(())?;
        if !mob.set_persistence_required(host){return Err(());}
        if !p.entity().add_tag(host,"mira:bonded"){return Err(());}
        key.set(host,Holder::Level,r).map_err(|_|())?;
        Ok(())
    });
    if result.is_err(){return "Sistema Mira: despertar recusado; criação não confirmada.";}
    let _=level.request_save(host);
    "Sistema Mira: despertar solicitado. Verifique se o corpo está presente antes de conversar."
}
pub fn screen(host:&dyn ClientHost,event:&mut ScreenInitPostEvent<'_>){
    if event.screen.id=="paused"&&host.has_channel(&PayloadId(CHANNEL.into())){
        let [_,_,w,h]=event.screen.rect;
        if w<116.0||h<36.0{return;}
        event.widgets.add_button(Button::new([w-108.0,8.0,100.0,20.0],
            Text::literal("Mira"),|_,host|{host.mod_screen_open("mira");}));
    }else if event.screen.mod_screen==Some("mira"){
        let [_,_,w,h]=event.screen.rect;
        if w<76.0||h<56.0{return;}
        let width=(w-16.0).min(200.0);let x=(w-width)*0.5;let y=(h*0.5-26.0).max(4.0);
        event.widgets.add_button(Button::new([x,y,width,20.0],Text::literal("Primeiro despertar"),
            |_,host|{if host.send_payload_to_server(&PayloadId(CHANNEL.into()),PayloadBytes(vec![1])).is_ok(){host.close_screen();}}));
        event.widgets.add_button(Button::new([x,y+24.0,width,20.0],Text::literal("Voltar"),|_,host|{host.close_screen();}));
    }
}
