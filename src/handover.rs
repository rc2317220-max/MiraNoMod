//! Native handover for tools and building materials. ItemPlace::Equipment and PlayerSlot both
/// journal mutations; do not substitute LivingRef::set_equipment.
use mod_api::*;

pub(crate) fn project(host:&mut dyn ServerHost,place:&ItemPlace)->Option<ItemStack>{
    place.with_stack(host,|s|s.project()).flatten()
}
pub(crate) fn eligible(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
    if p.is_creative(host)!=Some(false)||p.has_infinite_materials(host)!=Some(false)
        ||p.is_spectator(host)!=Some(false){return false;}
    if !super::is_mira(host,e)||super::owner(host,e)!=Some(p.uuid())||!super::body::registered(host,e){return false;}
    let Some(level)=e.level(host) else{return false;};
    if p.entity().level(host)!=Some(level)||!level.in_place(host){return false;}
    let (Some(a),Some(b))=(e.position(host),p.entity().position(host)) else{return false;};
    if !(super::dist(a,b)<=3.0){return false;}
    let (Some(l),Some(pl))=(host.living(e),host.living(p.entity())) else{return false;};
    if l.alive(host)!=Some(true)||pl.alive(host)!=Some(true)
        ||l.has_line_of_sight(host,p.entity())!=Some(true)
        ||l.item_use_remaining(host)!=Some(0)||pl.item_use_remaining(host)!=Some(0){return false;}
    crate::perception::observe(host,e,l)
        .is_some_and(|(o,s)|s.danger(o.health_fraction(),false)==crate::survival::Danger::None)
}


use crate::materials::{self,Transfer};
pub struct Ticket {
    slot:usize, player:Option<ItemStack>, body:Option<ItemStack>, body_uuid:u128, spec:Transfer,
}
fn selected(host:&dyn Host,p:PlayerRef,slot:usize)->Option<Option<ItemStack>>{
    p.with_inventory(host,|view| match view.get(slot as u32){
        None=>Some(None), Some(v)=>v.project().map(Some),
    }).flatten()
}
pub(crate) fn same(expected:&Option<ItemStack>,actual:&Option<ItemStack>)->bool{
    match (expected,actual){
        (None,None)=>true,
        (Some(a),Some(b))=>a.count()==b.count()&&a.same_item(b)&&a.same_components(b),
        _=>false,
    }
}
pub(crate) fn compatible(a:&ItemStack,b:&ItemStack)->bool{
    a.same_item(b)&&a.same_components(b)
}
fn transfer_counts(spec:Transfer,source:&ItemStack,destination:&Option<ItemStack>)->Option<(u32,u32)>{
    let d=destination.as_ref().map_or(0,|s|s.count());
    match spec{
        Transfer::Tool{..}=>materials::conservation(source.count(),d,1),
        Transfer::Material{count,..}=>materials::merge_counts(source.count(),d,count,
            destination.as_ref().is_none_or(|s|compatible(source,s))),
    }
}
fn equipment(e:EntityRef,spec:Transfer)->ItemPlace{
    ItemPlace::Equipment{entity:e.id(),slot:match spec{
        Transfer::Tool{..}=>EquipmentSlot::MainHand,
        Transfer::Material{..}=>EquipmentSlot::OffHand,
    }}
}
/// A projection failure on a nonempty stack must not be mistaken for an empty slot.
pub(crate) fn read_place(host:&mut dyn ServerHost,place:&ItemPlace)->Option<Option<ItemStack>>{
    let n=place.amount(host);
    if n==0 {return Some(None);}
    let s=project(host,place)?;
    (s.count()==n).then_some(Some(s))
}
pub fn capture(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,spec:Transfer)->Option<Ticket>{
    if !eligible(host,p,e){return None;}
    let slot=p.selected_slot(host).filter(|&n|n<9)?;
    let player=selected(host,p,slot)?;
    let body=read_place(host,&equipment(e,spec))?;
    let (src,dst)=if spec.give(){(&player,&body)}else{(&body,&player)};
    let stack=src.as_ref()?;
    if !spec.admits(stack.item().id(host)?,stack.count())||transfer_counts(spec,stack,dst).is_none(){return None;}
    Some(Ticket{slot,player,body,body_uuid:e.uuid(host)?,spec})
}
impl Ticket {
    fn still_valid(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
        e.uuid(host)==Some(self.body_uuid)&&p.selected_slot(host)==Some(self.slot)
            &&selected(host,p,self.slot).is_some_and(|a|same(&self.player,&a))
            &&read_place(host,&equipment(e,self.spec)).is_some_and(|a|same(&self.body,&a))
    }
}
pub(crate) fn matches_count(host:&mut dyn ServerHost,place:&ItemPlace,before:&ItemStack,n:u32)->bool{
    if n==0{return place.amount(host)==0;}
    project(host,place).is_some_and(|s|s.count()==n&&s.same_item(before)&&s.same_components(before))
}
pub fn move_tool(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,ticket:&Ticket)->String{
    if !eligible(host,p,e){return "Mira: Precisamos estar perto, em segurança, sem ações nas mãos e sem modo criativo.".into();}
    if !ticket.still_valid(host,p,e){return "Mira: A mão ou o corpo mudou desde o pedido. Peça novamente.".into();}
    let spec=ticket.spec;
    let player=ItemPlace::PlayerSlot{player:p.uuid(),slot:ticket.slot as i32};
    let body=equipment(e,spec);
    let (src,dst)=if spec.give(){(&player,&body)}else{(&body,&player)};
    let Some(before)=project(host,src) else{return "Mira: Não encontrei o item.".into();};
    let Some(id)=before.item().id(host).map(str::to_owned) else{return "Mira: Não reconheci o item.".into();};
    let n=spec.count();
    let Some(destination)=read_place(host,dst)else{return "Mira: Não consegui ler o destino.".into();};
    let Some((left,received))=transfer_counts(spec,&before,&destination) else{return "Mira: Quantidade insuficiente ou pilha de destino incompatível/cheia.".into();};
    if !spec.admits(&id,before.count()){return "Mira: O item não corresponde ao pedido.".into();}
    let result=host.transaction(|host,tx|->Result<(),()>{
        if !eligible(host,p,e)||!ticket.still_valid(host,p,e){return Err(());}
        let now=project(host,src).ok_or(())?;
        if now.count()!=before.count()||!compatible(&now,&before)||!read_place(host,dst).is_some_and(|v|same(&destination,&v)){return Err(());}
        let resource=ItemResource::of(&now);
        if src.extract(host,tx,&resource,n).map_err(|_|())?!=n{return Err(());}
        if dst.insert(host,tx,&resource,n).map_err(|_|())?!=n{return Err(());}
        if !matches_count(host,src,&before,left)||!matches_count(host,dst,&before,received){return Err(());}
        Ok(())
    });
    if result.is_err(){return "Mira: A transferência não foi confirmada. Não vou repetir automaticamente.".into();}
    if !matches_count(host,src,&before,left)||!matches_count(host,dst,&before,received){
        return "Mira: O jogo mudou os itens após a transferência. Confira os slots; não repetirei automaticamente.".into();
    }
    let verb=if spec.give(){"Recebi"}else{"Devolvi"};
    match spec{
        Transfer::Tool{..}=>format!("Mira: {verb} a ferramenta."),
        Transfer::Material{kind,count,..}=>format!("Mira: {verb} {count} blocos de {}.",kind.label()),
    }
}
/// Only the physical offhand is supported, not a fictitious 36-slot inventory.
pub fn stock(host:&mut dyn ServerHost,e:EntityRef,kind:crate::construction::Material)->Option<u32>{
    let place=ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand};
    match read_place(host,&place)?{
        None=>Some(0),
        Some(s)=>Some(if s.item().id(host)?==materials::kind_id(kind){s.count()}else{0}),
    }
}
