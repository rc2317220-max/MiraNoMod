//! Experimental body inventory: native journal and persistence, not a second item ledger.
//! The old SDK has no compatible attachment contract.
use mod_api::*;
use crate::materials::{PackRequest,CraftProduct};
/// Immutable offer captured at authenticated chat receipt, never inferred from a
/// different held stack after the queued request runs.
pub struct StockOffer{slot:usize,stack:ItemStack,body_uuid:u128}
pub fn capture_stock(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:PackRequest)->Option<StockOffer>{
    let (id,n)=request.receive_spec()?;
    if !(1..=64).contains(&n)||!crate::handover::eligible(host,p,e)||!crate::body::private_world_owner(host,p){return None;}
    let slot=p.selected_slot(host).filter(|&s|s<9)?;
    let place=ItemPlace::PlayerSlot{player:p.uuid(),slot:slot as i32};
    let stack=crate::handover::read_place(host,&place)??;
    if stack.item().id(host)!=Some(id)||stack.count()<n||stack.count()>64{return None;}
    Some(StockOffer{slot,stack,body_uuid:e.uuid(host)?})
}
mod native {
    use super::*;
    use crate::{construction::Material,handover,crafting_plan};
    use std::sync::Mutex;
    const SLOTS:usize=36;
    type Contents=StackList<ItemResource>;
    type Key=AttachmentKey<Contents>;
    #[derive(Default)]
    pub struct Inventory{key:Mutex<Option<Key>>,energy:Mutex<Option<AttachmentKey<crate::metabolism::Energy>>>,meal_blocked:Mutex<Option<u128>>,repair_blocked:Mutex<std::collections::HashSet<u128>>,pending:Mutex<Option<Receipt>>}
    struct Receipt{player:PlayerRef,body:EntityRef,uuid:u128,level:LevelRef,tick:i64,deadline:u64,
        after:Contents,resource:ItemResource,expected:Destination,line:String}
    enum Destination{Hand(u32),MainHand(u32),PlayerSlot{slot:usize,count:u32},StorageOnly,Repair,FarmPlant{at:[i32;3]},RegistryPlacement{at:[i32;3],state:BlockState,hand:Option<ItemStack>},Container{anchor:crate::storage::Anchor,after:Vec<Option<ItemStack>>},Meal(crate::metabolism::Energy)}
    /// Owned by the active physical job, not the dialogue receipt queue.
    /// This prevents the next phase from starting merely because a string was returned.
    pub struct PreparationReceipt(Receipt);
    struct Stage{
        before:Contents,after:Contents,grid:RecipeInput,matched:RecipeMatch,
        station:bool,extracts:Vec<(usize,ItemResource,u32)>,inserts:Vec<(usize,u32)>,out:ItemResource,
    }
    struct HandStage{resource:ItemResource,changes:Vec<(usize,u32)>,after:Contents}
    struct Prepared{stow:Option<HandStage>,stages:Vec<Stage>,equip:Option<HandStage>,after:Contents,line:String}
    pub struct MineReceipt{
        body:EntityRef,uuid:u128,level:LevelRef,tick:i64,at:[i32;3],state:BlockState,
        after:Contents,tool:Option<ItemStack>,count:u32,usable:u32,
    }
    impl MineReceipt{
        pub fn count(&self)->u32{self.count}
        pub fn usable(&self)->u32{self.usable}
    }
    pub struct BuildReceipt{
        body:EntityRef,uuid:u128,level:LevelRef,tick:i64,at:[i32;3],state:BlockState,
        after:Contents,offhand:Option<ItemStack>,
    }
    fn main_hand(e:EntityRef)->ItemPlace{ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::MainHand}}
    fn hand(e:EntityRef)->ItemPlace{ItemPlace::Equipment{entity:e.id(),slot:EquipmentSlot::OffHand}}
    fn read(key:&Key,host:&mut dyn ServerHost,e:EntityRef)->Option<Contents>{
        let list=key.get_existing(host,Holder::Entity(e.id()),|v|v.cloned()).ok()?.unwrap_or_default();
        if list.iter().any(|(&i,(_,n))|i>=SLOTS||*n==0||*n>64){return None;}
        Some(list)
    }
    fn exact_place(host:&mut dyn ServerHost,place:&ItemPlace,r:&ItemResource,n:u32)->bool{
        match handover::read_place(host,place){
            Some(None)=>n==0,
            Some(Some(s))=>s.count()==n&&n>0&&ItemResource::of(&s)==*r,
            None=>false,
        }
    }
    fn is_log(host:&dyn Host,r:&ItemResource)->bool{
        r.to_stack(1).is_some_and(|s|s.item().id(host)==Some("minecraft:oak_log"))
    }
    fn item_is(host:&dyn Host,r:&ItemResource,id:&str)->bool{
        r.to_stack(1).is_some_and(|s|s.item().id(host)==Some(id))
    }
    fn plain(host:&dyn Host,r:&ItemResource,kind:Material)->bool{
        r.to_stack(1).is_some_and(|s|s.item().id(host)==Some(crate::materials::kind_id(kind))&&s.same_components(&ItemStack::of(s.item())))
    }
    fn material(host:&dyn Host,r:&ItemResource)->Option<Material>{
        let s=r.to_stack(1)?;
        match s.item().id(host)?{
            "minecraft:oak_planks"=>Some(Material::Oak),
            "minecraft:cobblestone"=>Some(Material::Cobble),
            _=>None,
        }
    }
    fn authorized(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
        host.player(p.uuid())==Some(p)&&crate::body::private_world_owner(host,p)
            &&crate::body::registered(host,e)&&crate::owner(host,e)==Some(p.uuid())
            &&p.is_spectator(host)==Some(false)&&e.level(host)==p.entity().level(host)
            &&e.level(host).is_some_and(|l|l.in_place(host))
            &&host.living(e).and_then(|l|l.alive(host))==Some(true)
    }
    fn deposit(host:&mut dyn ServerHost,slots:&AttachedItems,before:&Contents,r:&ItemResource,n:u32)
        ->Option<(Contents,Vec<(usize,u32)>)>{
        let mut after=before.clone();let mut changes=Vec::new();let mut left=n;
        for occupied in [true,false]{for i in 0..SLOTS{
            if left==0{break;}
            let have=match before.get(&i){
                Some((s,count)) if occupied&&s==r=>*count,
                None if !occupied=>0,_=>continue,
            };
            let moved=left.min(slots.capacity(host,i,Some(r)).min(64).saturating_sub(have));
            if moved==0{continue;}
            after.insert(i,(r.clone(),have+moved));changes.push((i,moved));left-=moved;
        }}
        (left==0).then_some((after,changes))
    }
    fn withdraw(before:&Contents,r:&ItemResource,n:u32)->Option<(Contents,Vec<(usize,u32)>)>{
        let mut after=before.clone();let mut changes=Vec::new();let mut left=n;
        for (&i,(s,have)) in before{
            if left==0{break;}if s!=r{continue;}
            let moved=left.min(*have);let remaining=*have-moved;
            if remaining==0{after.remove(&i);}else{after.insert(i,(r.clone(),remaining));}
            changes.push((i,moved));left-=moved;
        }
        (left==0).then_some((after,changes))
    }
    impl Inventory{
        pub fn register(&self,r:&mut dyn Registrar){
            let key=r.register_attachment_type(AttachmentDescriptor::new("mira:inventory_v1",StackList::new).serialize(ITEM_STACKS)).ok();
            *self.key.lock().unwrap_or_else(|e|e.into_inner())=key;
            let energy=r.register_attachment_type(AttachmentDescriptor::new("mira:energy_v1",crate::metabolism::Energy::default).serialize(AttachmentCodec::new(
                |e:&crate::metabolism::Energy,_|Ok(Some([("units".into(),Tag::Int(e.units() as i32))].into())),
                |tag,_|match tag.get(&"units".into()){
                    Some(Tag::Int(n))=>u32::try_from(*n).ok().and_then(crate::metabolism::Energy::new).ok_or(AttachmentError::Decode),
                    _=>Err(AttachmentError::Decode),
                }
            ))).ok();
            *self.energy.lock().unwrap_or_else(|e|e.into_inner())=energy;
        }
        fn energy_key(&self)->Option<AttachmentKey<crate::metabolism::Energy>>{
            self.energy.lock().unwrap_or_else(|e|e.into_inner()).clone()
        }
        pub fn energy(&self,host:&mut dyn ServerHost,e:EntityRef)->Option<crate::metabolism::Energy>{
            self.energy_key()?.get_existing(host,Holder::Entity(e.id()),|v|v.copied()).ok().map(|v|v.unwrap_or_default())
        }
        fn change_energy(&self,host:&mut dyn ServerHost,e:EntityRef,before:crate::metabolism::Energy,after:crate::metabolism::Energy)->bool{
            let Some(key)=self.energy_key()else{return false;};
            let Some(uuid)=e.uuid(host)else{return false;};
            if before==after{return true;}
            host.transaction(|host,_|->Result<(),()>{
                if e.uuid(host)!=Some(uuid)||self.energy(host,e)!=Some(before){return Err(());}
                key.set(host,Holder::Entity(e.id()),after).map_err(|_|())?;
                if self.energy(host,e)!=Some(after){return Err(());}Ok(())
            }).is_ok()&&self.energy(host,e)==Some(after)
        }
        /// Spend only bounded loaded-tick effort. No catch-up while unloaded.
        pub fn exert(&self,host:&mut dyn ServerHost,e:EntityRef,moving:bool,stress:bool){
            if self.pending_for(e){return;}
            if let Some(before)=self.energy(host,e){let _=self.change_energy(host,e,before,before.drain(20,moving,stress));}
        }
        /// A custom mob meal: remove one real ordinary food and store energy in
        /// the same native journal. Vanilla mobs have no player FoodData and
        /// their start_using_item does not finish autonomously.
        pub fn auto_meal(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,now:u64)->Option<crate::metabolism::Meal>{
            if self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some()
                ||!crate::body::private_world_owner(host,p)||host.player(p.uuid())!=Some(p)
                ||!crate::body::registered(host,e)||crate::owner(host,e)!=Some(p.uuid()){return None;}
            let level=e.level(host).filter(|l|l.in_place(host))?;if p.entity().level(host)!=Some(level){return None;}
            let tick=level.game_time(host)?;let uuid=e.uuid(host)?;
            if *self.meal_blocked.lock().unwrap_or_else(|e|e.into_inner())==Some(uuid){return None;}
            let l=host.living(e)?;
            if l.alive(host)!=Some(true)||l.item_use_remaining(host)!=Some(0){return None;}
            let key=self.key()?;let energy_key=self.energy_key()?;
            let before=read(&key,host,e)?;let energy=self.energy(host,e)?;
            let mut candidates:Vec<_>=before.values().filter_map(|(resource,_)|{
                let s=resource.to_stack(1)?;
                let meal=crate::metabolism::Meal::from_id(s.item().id(host)?)?;
                if !Self::default_components(host,resource){return None;}
                let next=energy.eat(meal)?;Some((meal,resource.clone(),next))
            }).collect();
            candidates.sort_by_key(|(meal,_,_)|std::cmp::Reverse(meal.units()));
            let (meal,resource,next)=candidates.into_iter().next()?;
            let (after,moves)=withdraw(&before,&resource,1)?;
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            if host.transaction(|host,tx|->Result<(),()>{
                if e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(&key,host,e).as_ref()!=Some(&before)||self.energy(host,e)!=Some(energy){return Err(());}
                if !crate::perception::observe(host,e,l).is_some_and(|(_,s)|s.danger(1.,false)==crate::survival::Danger::None){return Err(());}
                for &(i,n) in &moves{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                energy_key.set(host,Holder::Entity(e.id()),next).map_err(|_|())?;
                if read(&key,host,e).as_ref()!=Some(&after)||self.energy(host,e)!=Some(next){return Err(());}Ok(())
            }).is_err(){return None;}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,
                expected:Destination::Meal(next),line:String::new(),
            });
            Some(meal)
        }
        /// Direct healing is NOT journaled by the engine. Debit energy first,
        /// then use the native heal hook exactly once; no fake HP assignment.
        /// Refund only if the hook explicitly refuses and unchanged HP is verified.
        pub fn recover(&self,host:&mut dyn ServerHost,e:EntityRef)->bool{
            if self.pending_for(e)||!crate::body::registered(host,e){return false;}
            let Some(l)=host.living(e)else{return false;};
            let (Some(h),Some(max))=(l.health(host),l.max_health(host))else{return false;};
            if !h.is_finite()||!max.is_finite()||h<=0.||max-h<1.||l.alive(host)!=Some(true){return false;}
            let Some(before)=self.energy(host,e)else{return false;};
            let Some(after)=before.recovery()else{return false;};
            if !self.change_energy(host,e,before,after){return false;}
            let accepted=l.heal(host,1.);
            let observed=l.health(host);
            if !accepted&&observed==Some(h){let _=self.change_energy(host,e,after,before);}
            observed.is_some_and(|next|next.is_finite()&&next>h)
        }
        pub fn has_plain_iron(&self,host:&mut dyn ServerHost,e:EntityRef)->bool{
            if self.pending_for(e)||!crate::body::registered(host,e){return false;}
            if e.uuid(host).is_none_or(|uuid|self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).contains(&uuid)){return false;}
            let Some(key)=self.key()else{return false;};
            let Some(before)=read(&key,host,e)else{return false;};
            before.values().any(|(r,n)|*n>0&&item_is(host,r,"minecraft:iron_ingot")&&Self::default_components(host,r))
        }
        /// Consumes 1 plain iron ingot in a verified journal transaction, then invokes native heal (+4 HP max).
        pub fn iron_repair(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,now:u64)->Result<(),&'static str>{
            if !authorized(host,p,e)||!crate::body::registered(host,e){return Err("autorreparo indisponível fora das condições autorizadas.");}
            if self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some(){return Err("há uma movimentação pendente na mochila.");}
            let level=e.level(host).filter(|l|l.in_place(host)).ok_or("mundo indisponível.")?;
            if p.entity().level(host)!=Some(level){return Err("precisamos estar na mesma dimensão.");}
            let tick=level.game_time(host).ok_or("tempo indisponível.")?;
            let uuid=e.uuid(host).ok_or("identidade indisponível.")?;
            if self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).contains(&uuid){return Err("reparo bloqueado nesta sessão após resultado incerto; confira a mochila e a vida.");}
            let l=host.living(e).ok_or("corpo indisponível.")?;
            let (h,max)=(l.health(host).ok_or("vida indisponível.")?,l.max_health(host).ok_or("vida máxima indisponível.")?);
            if l.alive(host)!=Some(true)||!crate::metabolism::IronRepair::eligible(h,max){return Err("não preciso de reparo agora.");}
            let key=self.key().ok_or("mochila indisponível.")?;
            let before=read(&key,host,e).ok_or("não consegui ler a mochila.")?;
            let resource=before.values().find(|(r,n)|*n>0&&item_is(host,r,"minecraft:iron_ingot")&&Self::default_components(host,r)).map(|(r,_)|r.clone()).ok_or("não tenho uma barra de ferro comum na mochila.")?;
            let (after,moves)=withdraw(&before,&resource,1).ok_or("falha ao separar a barra de ferro.")?;
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            if host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)||read(&key,host,e).as_ref()!=Some(&before){return Err(());}
                if l.health(host)!=Some(h)||l.max_health(host)!=Some(max)||l.alive(host)!=Some(true){return Err(());}
                if !crate::perception::observe(host,e,l).is_some_and(|(_,s)|s.danger(1.,false)==crate::survival::Danger::None){return Err(());}
                for &(i,n) in &moves{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                if read(&key,host,e).as_ref()!=Some(&after){return Err(());}
                Ok(())
            }).is_err()||read(&key,host,e).as_ref()!=Some(&after){
                self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).insert(uuid);
                return Err("consumo de ferro não confirmado; reparo bloqueado nesta sessão.");
            }
            use crate::metabolism::{repair_outcome,HealOutcome,IRON_REPAIR_HP};
            let accepted=l.heal(host,IRON_REPAIR_HP);
            let observed=if e.uuid(host)==Some(uuid)&&e.level(host)==Some(level)&&l.alive(host)==Some(true)&&l.max_health(host)==Some(max){l.health(host)}else{None};
            let (expected_pack,line)=match repair_outcome(h,max,accepted,observed){
                HealOutcome::Applied(gain)=>(after,format!("Mira: Usei uma barra de ferro e recuperei {gain:.2} HP.")),
                HealOutcome::Refused=>{
                    // Restore only the exact original slots, only if the journal
                    // still equals the post-debit state and native heal refused.
                    let restored=host.transaction(|host,tx|->Result<(),()>{
                        if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                            ||l.health(host)!=Some(h)||l.max_health(host)!=Some(max)||l.alive(host)!=Some(true)
                            ||read(&key,host,e).as_ref()!=Some(&after){return Err(());}
                        for &(i,n) in &moves{if slots.insert_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                        if read(&key,host,e).as_ref()!=Some(&before){return Err(());}
                        Ok(())
                    }).is_ok()&&read(&key,host,e).as_ref()==Some(&before);
                    if !restored{
                        self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).insert(uuid);
                        return Err("a cura foi recusada e a restituição não foi confirmada; confira a mochila.");
                    }
                    (before,"Mira: A cura foi recusada; devolvi a barra de ferro à mochila.".into())
                }
                HealOutcome::Uncertain=>{
                    self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).insert(uuid);
                    return Err("resultado da cura incerto; não vou repor ferro nem repetir o reparo nesta sessão.");
                }
            };
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after:expected_pack,resource,
                expected:Destination::Repair,line,
            });
            Ok(())
        }
        fn key(&self)->Option<Key>{self.key.lock().unwrap_or_else(|e|e.into_inner()).clone()}
        pub fn pending_for(&self,e:EntityRef)->bool{self.pending.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|p|p.body==e)}
        pub fn reset(&self){self.pending.lock().unwrap_or_else(|e|e.into_inner()).take();self.meal_blocked.lock().unwrap_or_else(|e|e.into_inner()).take();self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).clear();}
        pub fn total_stock(&self,host:&mut dyn ServerHost,e:EntityRef,kind:Material)->Option<u32>{
            // The same component filter as the physical placement executor.
            self.plain_stock(host,e,kind)
        }
        pub fn plain_logs(&self,host:&mut dyn ServerHost,e:EntityRef)->Option<u32>{
            if self.pending_for(e)||!crate::body::registered(host,e){return None;}
            let key=self.key()?;let stored=read(&key,host,e)?;
            stored.values().filter(|(r,_)|is_log(host,r)&&Self::default_components(host,r))
                .try_fold(0u32,|n,(_,count)|n.checked_add(*count))
        }
        pub fn storage_request(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:crate::storage_contract::Request,anchor:Option<&crate::storage::Anchor>,now:u64)->String{
            use crate::storage_contract::{Action,Kind,Slot,changes};
            let Some(a)=anchor.filter(|a|a.kind==request.container)else{return "Mira: Recipiente não confirmado.".into();};
            if !authorized(host,p,e)||!a.valid(host,p,e){return "Mira: O recipiente, a distância ou a autorização mudou.".into();}
            if self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some(){return "Mira: Ainda estou verificando uma transferência.".into();}
            let Some(chest)=a.snapshot(host)else{return "Mira: Não consegui ler todos os espaços do recipiente.".into();};
            if request.action==Action::Inspect{
                let mut totals=[0u32;7];let mut other=0;
                for s in chest.iter().flatten(){
                    if s.same_components(&ItemStack::of(s.item())){
                        if let Some(i)=Kind::ALL.iter().position(|k|s.item().id(host)==Some(k.id())){totals[i]+=s.count();continue;}
                    }
                    other+=s.count();
                }
                let mut lines=Vec::new();
                for (i,k) in Kind::ALL.iter().enumerate(){if totals[i]>0{lines.push(format!("{} {}",totals[i],k.label()));}}
                if other>0{lines.push(format!("{other} outros itens ou variantes"));}
                return format!("Mira: {}: {}/27 espaços ocupados. {}.",a.kind.label(),chest.iter().flatten().count(),if lines.is_empty(){"Vazio".into()}else{lines.join(", ")});
            }
            let (kind,n,take)=match request.action{Action::Withdraw(k,n)=>(k,n,true),Action::Deposit(k,n)=>(k,n,false),Action::Inspect=>unreachable!()};
            if !(1..=64).contains(&n){return "Mira: Quantidade fora do limite.".into();}
            let Some(key)=self.key()else{return "Mira: Mochila indisponível.".into();};
            let Some(before)=read(&key,host,e)else{return "Mira: Não consegui ler a mochila.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let Some(tick)=a.level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let resource=if take{
                chest.iter().flatten().find(|s|s.item().id(host)==Some(kind.id())&&s.same_components(&ItemStack::of(s.item()))).map(ItemResource::of)
            }else{
                before.values().find(|(r,_)|item_is(host,r,kind.id())&&Self::default_components(host,r)).map(|(r,_)|r.clone())
            };
            let Some(resource)=resource else{return format!("Mira: Não encontrei {} comuns na origem.",kind.label());};
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let Some((after,pack_moves))=(if take{deposit(host,&slots,&before,&resource,n)}else{withdraw(&before,&resource,n)})
                else{return "Mira: A mochila não tem estoque ou espaço suficiente.".into();};
            let Some(handler)=a.handler(host)else{return "Mira: A capacidade nativa do recipiente mudou.".into();};
            let layout:Vec<_>=chest.iter().enumerate().map(|(i,s)|match s{
                None=>Slot::Empty{capacity:handler.capacity(host,i,Some(&resource)).min(64)},
                Some(s) if ItemResource::of(s)==resource=>Slot::Matching{count:s.count(),capacity:handler.capacity(host,i,Some(&resource)).min(64)},
                _=>Slot::Other,
            }).collect();
            let Some(chest_moves)=changes(&layout,n,take)else{return "Mira: O recipiente não tem quantidade ou espaço suficiente.".into();};
            let mut chest_after=chest.clone();
            for &(i,c) in &chest_moves{
                let have=chest[i].as_ref().map_or(0,|s|s.count());
                let Some(next)=(if take{have.checked_sub(c)}else{have.checked_add(c)})else{return "Mira: Contagem inválida.".into();};
                chest_after[i]=if next==0{None}else{
                    let Some(s)=resource.to_stack(next)else{return "Mira: Pilha inválida.".into();};Some(s)
                };
            }
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||!a.valid(host,p,e)
                    ||read(&key,host,e).as_ref()!=Some(&before)
                    ||!a.snapshot(host).is_some_and(|s|crate::storage::same(&s,&chest)){return Err(());}
                let h=a.handler(host).ok_or(())?;
                if take{
                    for &(i,c) in &chest_moves{if h.extract_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                    for &(i,c) in &pack_moves{if slots.insert_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                }else{
                    for &(i,c) in &pack_moves{if slots.extract_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                    for &(i,c) in &chest_moves{if h.insert_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                }
                if read(&key,host,e).as_ref()!=Some(&after)
                    ||!a.snapshot(host).is_some_and(|s|crate::storage::same(&s,&chest_after)){return Err(());}
                Ok(())
            });
            if result.is_err(){return "Mira: Transferência recusada. Confira os itens; não vou repetir uma operação incerta.".into();}
            let line=format!("Mira: {} {n} {} {} {}.",if take{"Retirei"}else{"Guardei"},kind.label(),if take{"do"}else{"no"},a.kind.label());
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level:a.level,tick,deadline:now.saturating_add(5000),after,resource,
                expected:Destination::Container{anchor:a.clone(),after:chest_after},line
            });
            "Mira: Estou conferindo a transferência nos dois inventários.".into()
        }
        pub fn request(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:PackRequest,offer:Option<&StockOffer>,now:u64)->String{
            if !authorized(host,p,e){return "Mira: Só posso usar a mochila experimental perto do anfitrião, em sobrevivência e em segurança.".into();}
            let Some(key)=self.key()else{return "Mira: Inventário persistente indisponível.".into();};
            if self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some(){return "Mira: Estou verificando uma transferência da mochila.".into();}
            let Some(before)=read(&key,host,e)else{return "Mira: Não consegui ler a mochila; não vou sobrescrevê-la.".into();};
            if request==PackRequest::ResumeMeals{
                if self.energy(host,e).is_none(){return "Mira: Minha energia ainda não pôde ser lida.".into();}
                self.meal_blocked.lock().unwrap_or_else(|e|e.into_inner()).take();
                return "Mira: Voltei a permitir refeições futuras com o estoque atual; não repetirei a operação antiga.".into();
            }
            if request==PackRequest::IronRepair{
                return "Mira: O autorreparo com ferro é iniciado pelo estado ativo do corpo.".into();
            }
            if request==PackRequest::Status{
                let(mut oak,mut cobble,mut logs,mut sticks,mut tables,mut iron,mut dirt,mut other)=(0u32,0u32,0u32,0u32,0u32,0u32,0u32,0u32);
                for (r,n) in before.values(){match material(host,r){Some(Material::Oak)=>oak+=*n,Some(Material::Cobble)=>cobble+=*n,None if is_log(host,r)=>logs+=*n,None if item_is(host,r,CraftProduct::Sticks.output_id())=>sticks+=*n,None if item_is(host,r,CraftProduct::Table.output_id())=>tables+=*n,None if item_is(host,r,"minecraft:iron_ingot")=>iron+=*n,None if item_is(host,r,"minecraft:dirt")=>dirt+=*n,None=>other+=*n}}
                return format!("Mira: Mochila: {}/36 espaços ocupados; {oak} tábuas de carvalho, {cobble} pedregulhos, {logs} troncos de carvalho, {sticks} gravetos, {tables} bancadas de trabalho, {iron} barras de ferro, {dirt} terras e {other} outros itens. A mão secundária é separada.",before.len());
            }
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo do mundo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let place=hand(e);
            let Some(held)=handover::read_place(host,&place)else{return "Mira: Não consegui verificar minha mão.".into();};
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            if let PackRequest::Equip(product)=request{
                return self.equip(host,p,e,&key,before,Some(product),now);
            }
            if request==PackRequest::StowTool{return self.equip(host,p,e,&key,before,None,now);}
            if let Some((id,n))=request.receive_spec(){
                let Some(offer)=offer else{return "Mira: Não consegui confirmar a oferta inicial de materiais.".into();};
                return self.receive_stock(host,p,e,&key,before,id,n,offer,now);
            }
            if matches!(request,PackRequest::PrepareMining|PackRequest::PrepareKit){
                return self.prepare_tools(host,p,e,&key,before,request==PackRequest::PrepareMining,now);
            }
            if let Some((product,n))=match request{PackRequest::CraftPlanks(n)=>Some((CraftProduct::Planks,n)),PackRequest::CraftOther(p,n)=>Some((p,n)),_=>None}{
                // Migrate ordinary crafting to the open catalogue whenever it
                // is installed. A failed native validation never falls back.
                if host.world_dir().is_some_and(|w|w.join("sunrise-mod-data/mira/knowledge/mc26-recipes.tsv").exists()){
                    return self.dynamic_craft(host,p,e,&crate::craft_request::Request{target:product.output_id().to_owned(),quantity:n},now);
                }
                return self.craft(host,p,e,&key,before,product,n,now);
            }
            if let PackRequest::DeliverCrafted(product,n)=request{return self.deliver(host,p,e,&key,before,product.output_id(),product.label(),n,now);}
            if let PackRequest::DeliverFarm(item,n)=request{return self.deliver(host,p,e,&key,before,item.id(),item.label(),n,now);}
            if let PackRequest::DeliverKnown(item,n)=request{return self.deliver(host,p,e,&key,before,item.drop_id(),item.label(),n,now);}
            if let PackRequest::Deliver(kind,n)=request{
                return self.deliver(host,p,e,&key,before,crate::materials::kind_id(kind),kind.label(),n,now);
            }
            let (store,res,n,hand_after,after,changes,line)=match request{
                PackRequest::Store=>{
                    let Some(s)=held.as_ref()else{return "Mira: Minha mão secundária está vazia.".into();};
                    let res=ItemResource::of(s);let n=s.count();
                    if !(1..=64).contains(&n){return "Quantidade inválida na mão secundária.".into();}
                    let Some((after,changes))=deposit(host,&slots,&before,&res,n)else{return "Mira: Não há espaço suficiente; mantive tudo na mão.".into();};
                    (true,res,n,0,after,changes,format!("Mira: Guardei {n} blocos na mochila."))
                }
                PackRequest::Take(kind,n)=>{
                    if !(1..=64).contains(&n){return "Mira: Quantidade inválida.".into();}
                    let res=if let Some(s)=held.as_ref(){
                        let r=ItemResource::of(s);
                        if material(host,&r)!=Some(kind){return "Mira: Minha mão contém outro material.".into();}r
                    }else{
                        let mut matching=before.values().filter(|(r,_)|material(host,r)==Some(kind));
                        let Some((r,_))=matching.next()else{return "Mira: Não tenho esse material na mochila.".into();};
                        if matching.any(|(other,_)|other!=r){return "Mira: Tenho variantes diferentes; não vou misturá-las.".into();}r.clone()
                    };
                    let count=held.as_ref().map_or(0,|s|s.count());
                    let limit=slots.capacity(host,0,Some(&res)).min(64);
                    let Some(total)=count.checked_add(n).filter(|v|*v<=limit)else{return "Mira: Não cabe essa quantidade na minha mão.".into();};
                    let Some((after,changes))=withdraw(&before,&res,n)else{return "Mira: Não tenho essa quantidade compatível na mochila.".into();};
                    (false,res,n,total,after,changes,format!("Mira: Retirei {n} blocos; agora tenho {total} na mão."))
                }
                PackRequest::Status|PackRequest::ResumeMeals|PackRequest::IronRepair|PackRequest::Deliver(_,_)|PackRequest::ReceiveLogs(_)|PackRequest::ReceiveMaterial(_,_)|PackRequest::ReceiveFood(_,_)|PackRequest::ReceiveIron(_)|PackRequest::ReceiveFarm(_,_)|PackRequest::DeliverFarm(_,_)|PackRequest::ReceiveKnown(_,_)|PackRequest::DeliverKnown(_,_)|PackRequest::CraftPlanks(_)|PackRequest::CraftOther(_,_)|PackRequest::DeliverCrafted(_,_)|PackRequest::Equip(_)|PackRequest::StowTool|PackRequest::PrepareMining|PackRequest::PrepareKit=>unreachable!(),
            };
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(&key,host,e).as_ref()!=Some(&before)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&held,&s)){return Err(());}
                if store{
                    if place.extract(host,tx,&res,n).map_err(|_|())?!=n{return Err(());}
                    for &(i,c) in &changes{if slots.insert_at(host,tx,i,&res,c).map_err(|_|())?!=c{return Err(());}}
                }else{
                    for &(i,c) in &changes{if slots.extract_at(host,tx,i,&res,c).map_err(|_|())?!=c{return Err(());}}
                    if place.insert(host,tx,&res,n).map_err(|_|())?!=n{return Err(());}
                }
                if read(&key,host,e).as_ref()!=Some(&after)||!exact_place(host,&place,&res,hand_after){return Err(());}Ok(())
            });
            if result.is_err(){return "Mira: A transação foi recusada. Não vou repeti-la automaticamente.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource:res,expected:Destination::Hand(hand_after),line});
            "Mira: Vou conferir a transferência da mochila no próximo tick.".into()
        }
        /// All registry items with real components; no local item-name catalogue.
        pub fn all_stock(&self,host:&mut dyn ServerHost,e:EntityRef)->Option<serde_json::Value>{
            if !crate::body::registered(host,e){return None;}
            let contents=read(&self.key()?,host,e)?;
            let mut entries=Vec::new();
            for (&slot,(r,n)) in &contents {
                let stack=r.to_stack(1)?;
                let id=stack.item().id(host)?;
                entries.push(serde_json::json!([slot,id,n]));
            }
            Some(serde_json::json!({"slots":entries,"capacity":SLOTS,"pending":self.pending_for(e)}))
        }
        pub fn deliver_id(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,id:&str,n:u32,now:u64)->String{
            if !authorized(host,p,e)||!handover::eligible(host,p,e){return "Entrega exige proximidade física do proprietário.".into();}
            if !crate::slot_knowledge::valid(id)||id=="minecraft:air"||self.pending_for(e){return "Item inválido ou transação pendente.".into();}
            let Some(key)=self.key()else{return "Mochila indisponível.".into();};
            let Some(before)=read(&key,host,e)else{return "Mochila não confirmada.".into();};
            self.deliver(host,p,e,&key,before,id,id,n,now)
        }
        fn receive_stock(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,id:&str,n:u32,offer:&StockOffer,now:u64)->String{
            if !(1..=64).contains(&n)||!handover::eligible(host,p,e){return "Oferta inválida ou distante.".into();}
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let slot=offer.slot;
            let place=ItemPlace::PlayerSlot{player:p.uuid(),slot:slot as i32};
            if uuid!=offer.body_uuid||p.selected_slot(host)!=Some(slot)
                ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&Some(offer.stack.clone()),&s)){
                return "Mira: Sua mão ou meu corpo mudou desde a oferta. Peça novamente.".into();
            }
            let stack=offer.stack.clone();
            let resource=ItemResource::of(&stack);
            if !item_is(host,&resource,id)||stack.count()<n||stack.count()>64{return "Mira: Preciso da quantidade solicitada do material oferecido.".into();}
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let Some((after,changes))=deposit(host,&slots,&before,&resource,n)else{return "Mira: Não tenho espaço suficiente.".into();};
            let left=stack.count()-n;
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||p.selected_slot(host)!=Some(slot)||read(key,host,e).as_ref()!=Some(&before)
                    ||!exact_place(host,&place,&resource,stack.count()){return Err(());}
                if place.extract(host,tx,&resource,n).map_err(|_|())?!=n{return Err(());}
                for &(i,c) in &changes{if slots.insert_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                if read(key,host,e).as_ref()!=Some(&after)||!exact_place(host,&place,&resource,left){return Err(());}Ok(())
            });
            if result.is_err(){return "Mira: A entrega dos materiais foi recusada; não repetirei.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,
                expected:Destination::PlayerSlot{slot,count:left},line:format!("Mira: Recebi {n} unidades na mochila.")
            });
            "Mira: Estou conferindo os materiais recebidos.".into()
        }
        fn default_components(host:&dyn Host,r:&ItemResource)->bool{
            r.to_stack(1).is_some_and(|s|s.item().id(host).is_some()&&s.same_components(&ItemStack::of(s.item())))
        }
        fn stock(host:&dyn Host,contents:&Contents,plain_only:bool)->Option<crate::resources::Stock>{
            let mut stock=crate::resources::Stock::new();
            for (r,n) in contents.values(){
                let stack=r.to_stack(1)?;let id=stack.item().id(host)?;
                if plain_only&&!Self::default_components(host,r){continue;}
                if let Some(key)=crafting_plan::key(id){
                    let total=stock.entry(key).or_default();*total=total.checked_add(*n)?;
                }
            }
            Some(stock)
        }
        fn variants(host:&dyn Host,contents:&Contents,id:&str,n:u32)->Vec<ItemResource>{
            let mut result=Vec::new();
            for (r,_) in contents.values(){
                if item_is(host,r,id)&&!result.contains(r)&&withdraw(contents,r,n).is_some(){result.push(r.clone());}
            }
            result
        }
        /// Preflight one concrete recipe against the engine and a projected inventory.
        /// Try alternative component variants, rather than blindly accepting the first.
        fn stage(host:&mut dyn ServerHost,level:LevelRef,slots:&AttachedItems,before:&Contents,step:crafting_plan::Step,plain_only:bool)->Option<Stage>{
            let product=step.product;let n=step.count;let (primary_count,stick_count)=product.ingredients(n)?;
            let kind=Identifier::parse("minecraft:crafting").ok()?;
            let side=if product.station(){3}else{2};
            let mut budget=128;
            for primary in Self::variants(host,before,product.input_id(),primary_count){
                if plain_only&&!Self::default_components(host,&primary){continue;}
                let Some(input)=primary.to_stack(1)else{continue;};
                let Some((after_primary,first))=withdraw(before,&primary,primary_count)else{continue;};
                let variants=if stick_count==0{vec![None]}else{
                    Self::variants(host,&after_primary,"minecraft:stick",stick_count).into_iter()
                        .filter(|r|!plain_only||Self::default_components(host,r)).map(Some).collect()
                };
                for secondary in variants{
                    if budget==0{return None;}budget-=1;
                    let (after_input,second,stick)=if let Some(r)=&secondary{
                        let Some((after,changes))=withdraw(&after_primary,r,stick_count)else{continue;};
                        let Some(stack)=r.to_stack(1)else{continue;};
                        (after,changes,Some(stack))
                    }else{(after_primary.clone(),Vec::new(),None)};
                    let grid=RecipeInput::Crafting{width:side,height:side,slots:product.pattern().into_iter()
                        .map(|role|match role{1=>Some(input.clone()),2=>stick.clone(),_=>None}).collect()};
                    let Ok(Some(matched))=level.recipe_for(host,&kind,&grid)else{continue;};
                    if matched.recipe.namespace()!="minecraft"||matched.recipe.path()!=product.recipe()
                        ||matched.output.item().id(host)!=Some(product.output_id())||matched.output.count()!=product.yield_count()
                        ||matched.remainders.len()!=(side*side) as usize||matched.remainders.iter().any(Option::is_some){continue;}
                    let out=ItemResource::of(&matched.output);
                    if plain_only&&!Self::default_components(host,&out){continue;}
                    let Some((after,inserts))=deposit(host,slots,&after_input,&out,n)else{continue;};
                    let mut extracts:Vec<_>=first.iter().map(|&(i,c)|(i,primary.clone(),c)).collect();
                    if let Some(r)=secondary{extracts.extend(second.into_iter().map(|(i,c)|(i,r.clone(),c)));}
                    return Some(Stage{before:before.clone(),after,grid,matched,station:product.station(),extracts,inserts,out});
                }
            }
            None
        }
        fn stages(host:&mut dyn ServerHost,level:LevelRef,slots:&AttachedItems,base:&Contents,steps:&[crafting_plan::Step],plain_only:bool)->Option<(Vec<Stage>,Contents)>{
            let mut stages=Vec::new();let mut current=base.clone();
            for &step in steps{
                let s=Self::stage(host,level,slots,&current,step,plain_only)?;
                current=s.after.clone();stages.push(s);
            }
            Some((stages,current))
        }
        /// Preflight and atomically manufacture prerequisites and requested output.
        fn craft(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,product:CraftProduct,n:u32,now:u64)->String{
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(stock)=Self::stock(host,&before,false)else{return "Mira: Não consegui ler meus ingredientes.".into();};
            let station=crate::survey::crafting_station(host,e,level);
            if product.station()&&station.is_none(){return "Mira: Preciso ver uma bancada real a até três blocos dos meus olhos.".into();}
            let Ok(steps)=crafting_plan::more(&stock,product,n,station.is_some())else{
                return "Mira: Não encontrei ingredientes suficientes para fabricar isso, inclusive considerando receitas intermediárias.".into();
            };
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let Some((stages,after))=Self::stages(host,level,&slots,&before,&steps,false)else{
                return "Mira: Não consegui validar a sequência de receitas, as variantes ou a capacidade da mochila. Não consumi ingredientes.".into();
            };
            let line=format!("Mira: Fabriquei {n} {} em {} etapas, incluindo os ingredientes intermediários necessários.",product.label(),stages.len());
            let prepared=Prepared{stow:None,stages,equip:None,after,line};
            self.commit_prepared(host,p,e,key,before,level,station,None,prepared,now)
        }
        /// Generic preflight. The catalogue proposes concrete grids;
        /// the live matcher supplies the result and confirms the recipe ID.
        fn dynamic_stage(host:&mut dyn ServerHost,level:LevelRef,slots:&AttachedItems,before:&Contents,step:&crate::dynamic_craft::Step<'_>)->Option<Stage>{
            let side=if step.table{3}else{2};
            let size=side as usize;
            let mut cells=vec![None;size*size];let mut current=before.clone();let mut extracts=Vec::new();
            for (i,id) in step.grid.iter().enumerate(){
                let Some(id)=id else{continue;};
                let pos=if step.width==0{i}else{(i/usize::from(step.width))*size+i%usize::from(step.width)};
                if pos>=cells.len(){return None;}
                let r=Self::variants(host,&current,id,1).into_iter().find(|r|Self::default_components(host,r))?;
                cells[pos]=Some(r.to_stack(1)?);
                let (after,changes)=withdraw(&current,&r,1)?;current=after;
                extracts.extend(changes.into_iter().map(|(i,n)|(i,r.clone(),n)));
            }
            let grid=RecipeInput::Crafting{width:side,height:side,slots:cells};
            let kind=Identifier::parse("minecraft:crafting").ok()?;
            let matched=level.recipe_for(host,&kind,&grid).ok()??;
            let (ns,path)=step.recipe.split_once(':')?;
            if matched.recipe.namespace()!=ns||matched.recipe.path()!=path||matched.output.item().id(host)!=Some(step.output)
                ||matched.output.count()!=step.count||matched.remainders.len()!=size*size||matched.remainders.iter().any(Option::is_some){return None;}
            let out=ItemResource::of(&matched.output);
            if !Self::default_components(host,&out){return None;}
            let (after,inserts)=deposit(host,slots,&current,&out,step.count)?;
            Some(Stage{before:before.clone(),after,grid,matched,station:step.table,extracts,inserts,out})
        }
        pub fn dynamic_craft(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:&crate::craft_request::Request,now:u64)->String{
            if !authorized(host,p,e)||!crate::body::registered(host,e)||self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some(){
                return "Mira: Não posso iniciar outra fabricação nessas condições.".into();
            }
            let Some(key)=self.key()else{return "Mira: Minha mochila está indisponível.".into();};
            let Some(before)=read(&key,host,e)else{return "Mira: Não consegui ler meus materiais.".into();};
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(world)=host.world_dir()else{return "Mira: Diretório do mundo indisponível.".into();};
            // Fixed operator-provisioned data path; chat cannot select files.
            let dir=world.join("sunrise-mod-data").join("mira").join("knowledge");
            let target=if crate::slot_knowledge::valid(&request.target){request.target.clone()}else{
                use std::io::Read;
                let Ok(file)=std::fs::File::open(dir.join("mc26-names.tsv"))else{return "Mira: Ainda não tenho meu catálogo de nomes em português.".into();};
                let mut names=String::new();
                if file.take(1024*1024+1).read_to_string(&mut names).is_err(){return "Mira: Não consegui ler o catálogo de nomes.".into();}
                let Ok(names)=crate::craft_request::Names::parse(&names)else{return "Mira: Catálogo de nomes inválido.".into();};
                match names.resolve(&request.target){
                    Ok(id)=>id,
                    Err(crate::craft_request::Resolve::Ambiguous(ids))=>return format!("Mira: Esse nome corresponde a mais de um item. Qual deles: {}?",ids.join(", ")),
                    Err(_)=>return "Mira: Não reconheci esse nome no catálogo. Pode dizer o nome exato ou o ID?".into(),
                }
            };
            let path=dir.join("mc26-recipes.tsv");
            let Ok(file)=std::fs::File::open(path)else{return "Mira: O catálogo de receitas ainda não foi instalado neste mundo.".into();};
            use std::io::Read;
            let mut data=String::new();
            if file.take(2*1024*1024+1).read_to_string(&mut data).is_err()||data.len()>2*1024*1024{return "Mira: Catálogo inválido ou grande demais.".into();}
            let Ok(catalogue)=crate::slot_knowledge::Catalogue::parse(&data)else{return "Mira: Não consegui interpretar o catálogo.".into();};
            let mut stock=crate::dynamic_craft::Stock::new();
            for (r,n) in before.values(){
                if !Self::default_components(host,r){continue;}
                let Some(stack)=r.to_stack(1)else{continue;};let Some(id)=stack.item().id(host)else{continue;};
                let total=stock.entry(id.to_owned()).or_default();*total=total.saturating_add(*n);
            }
            let station=crate::survey::crafting_station(host,e,level);
            let plan=match crate::dynamic_craft::more(&catalogue,&stock,&target,request.quantity,station.is_some()){
                Ok(p)=>p,
                Err(crate::slot_knowledge::Error::Budget)=>return "Mira: A busca atingiu seu limite; preciso dividir o objetivo em etapas menores.".into(),
                Err(_)=>return "Mira: Não encontrei uma sequência de fabricação com meus materiais e estações atuais.".into(),
            };
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let mut current=before.clone();let mut stages=Vec::new();
            for step in &plan.steps{
                let Some(stage)=Self::dynamic_stage(host,level,&slots,&current,step)else{return "Mira: A engine não confirmou a receita, seus componentes, sobras ou capacidade. Não consumi itens.".into();};
                current=stage.after.clone();stages.push(stage);
            }
            // Compare the actual preflight stock against the projected target.
            let mut amount=0u32;
            for (r,n) in current.values(){
                if Self::default_components(host,r)&&item_is(host,r,&target){amount=amount.saturating_add(*n);}
            }
            let amount=amount.saturating_sub(stock.get(&target).copied().unwrap_or(0));
            if amount<request.quantity||stages.is_empty(){return "Mira: A projeção não confirmou a quantidade adicional. Não consumi itens.".into();}
            let line=format!("Mira: Fabriquei {amount} de {} em {} etapas verificadas.",target,stages.len());
            let prepared=Prepared{stow:None,stages,equip:None,after:current,line};
            self.commit_prepared(host,p,e,&key,before,level,station,None,prepared,now)
        }
        /// A goal selects a feasible tier, reuses owned tools, produces missing
        /// prerequisites and optionally equips the pickaxe. No digging implied.
        fn prepare_tools(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,mining:bool,now:u64)->String{
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let station=crate::survey::crafting_station(host,e,level);
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let held=if mining{
                let Some(held)=handover::read_place(host,&main_hand(e))else{return "Mira: Não consegui ler minha ferramenta.".into();};
                held
            }else{None};
            if mining&&held.as_ref().is_some_and(|s|s.count()==1&&s.item().id(host).is_some_and(|id|
                crate::handover_contract::tool(id)&&id.ends_with("_pickaxe"))){
                return "Mira: Já tenho uma picareta equipada. Posso tentar minerar pedra visível mediante um pedido explícito.".into();
            }
            let stow=if let Some(s)=&held{
                if s.count()!=1||!s.item().id(host).is_some_and(crate::handover_contract::tool){
                    return "Mira: Minha mão principal tem um item que não posso guardar automaticamente.".into();
                }
                let resource=ItemResource::of(s);
                let Some((after,changes))=deposit(host,&slots,&before,&resource,1)else{return "Mira: Não há espaço para guardar minha ferramenta atual.".into();};
                Some(HandStage{resource,changes,after})
            }else{None};
            let base=stow.as_ref().map_or(&before,|s|&s.after);
            let Some(stock)=Self::stock(host,base,false)else{return "Mira: Não consegui ler meu estoque.".into();};
            for stone in [true,false]{
                let kit=crafting_plan::kit(stone);
                let goals=if mining{vec![(kit[0],1)]}else{kit.into_iter().map(|p|(p,1)).collect()};
                let Ok(steps)=crafting_plan::ensure(&stock,&goals,station.is_some())else{continue;};
                let Some((stages,mut after))=Self::stages(host,level,&slots,base,&steps,false)else{continue;};
                let equip=if mining{
                    let Some(resource)=Self::variants(host,&after,kit[0].output_id(),1).into_iter().next()else{continue;};
                    let Some((next,changes))=withdraw(&after,&resource,1)else{continue;};
                    after=next;
                    Some(HandStage{resource,changes,after:after.clone()})
                }else{None};
                let tier=if stone{"pedra"}else{"madeira"};
                if !mining&&stages.is_empty(){return format!("Mira: Já tenho picareta, machado e pá de {tier} na mochila.");}
                let line=if mining{format!("Mira: Preparei e equipei uma picareta de {tier}. Posso tentar minerar pedra visível mediante um pedido explícito.")}
                    else{format!("Mira: Preparei meu kit de {tier}: picareta, machado e pá na mochila.")};
                let prepared=Prepared{stow,stages,equip,after,line};
                return self.commit_prepared(host,p,e,key,before,level,station,held.as_ref(),prepared,now);
            }
            if station.is_none(){"Mira: Não encontrei um conjunto viável. Preciso de ferramentas prontas ou de uma bancada visível e ingredientes.".into()}
            else{"Mira: Não encontrei uma combinação viável de ingredientes, receitas e espaço para preparar as ferramentas. Não consumi itens.".into()}
        }
        /// One outer native journal for the entire sequence. A failed later
        /// step cannot leave the previous recipes or equipment movements committed.
        fn commit_prepared(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,level:LevelRef,
            station:Option<[i32;3]>,held:Option<&ItemStack>,prepared:Prepared,now:u64)->String{
            match self.run_prepared(host,p,e,key,before,level,station,held,prepared,now,false){
                Ok(r)=>{*self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(r);
                    "Mira: Estou conferindo a sequência completa no próximo tick.".into()}
                Err(line)=>format!("Mira: {line}"),
            }
        }
        fn run_prepared(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,level:LevelRef,
            station:Option<[i32;3]>,held:Option<&ItemStack>,prepared:Prepared,now:u64,task:bool)->Result<Receipt,String>{
            let tick=level.game_time(host).ok_or_else(||"Tempo indisponível.".to_string())?;
            let uuid=e.uuid(host).ok_or_else(||"Identidade indisponível.".to_string())?;
            let kind=Identifier::parse("minecraft:crafting").map_err(|_|"Receita indisponível.".to_string())?;
            // Identify the receipt before any mutation, including stow-only preparation.
            let (resource,expected)=if let Some(s)=&prepared.equip{(s.resource.clone(),Destination::MainHand(1))}
                else if let Some(s)=&prepared.stow{(s.resource.clone(),Destination::MainHand(0))}
                else if let Some(s)=prepared.stages.last(){(s.out.clone(),Destination::StorageOnly)}
                else{return Err("Nenhuma operação de preparação necessária.".into());};
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let place=main_hand(e);
            let touches_hand=prepared.stow.is_some()||prepared.equip.is_some();
            let expected_hand=held.cloned();
            let result=host.transaction(|host,tx|->Result<(),()>{
                let allowed=if task{crate::mining::authorized(host,p,e,level)&&crate::mining::local_rules(host,level)&&crate::body::registered(host,e)}
                    else{authorized(host,p,e)};
                if !allowed||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(key,host,e).as_ref()!=Some(&before){return Err(());}
                if touches_hand&&!handover::read_place(host,&place).is_some_and(|s|handover::same(&expected_hand,&s)){return Err(());}
                if let Some(s)=&prepared.stow{
                    if place.extract(host,tx,&s.resource,1).map_err(|_|())?!=1{return Err(());}
                    for &(i,n) in &s.changes{if slots.insert_at(host,tx,i,&s.resource,n).map_err(|_|())?!=n{return Err(());}}
                    if read(key,host,e).as_ref()!=Some(&s.after)||!exact_place(host,&place,&s.resource,0){return Err(());}
                }
                for stage in &prepared.stages{
                    if read(key,host,e).as_ref()!=Some(&stage.before){return Err(());}
                    if stage.station&&(station.is_none()||crate::survey::crafting_station(host,e,level)!=station){return Err(());}
                    if level.recipe_for(host,&kind,&stage.grid).ok().flatten().as_ref()!=Some(&stage.matched){return Err(());}
                    for (i,r,n) in &stage.extracts{if slots.extract_at(host,tx,*i,r,*n).map_err(|_|())?!=*n{return Err(());}}
                    for &(i,n) in &stage.inserts{if slots.insert_at(host,tx,i,&stage.out,n).map_err(|_|())?!=n{return Err(());}}
                    if read(key,host,e).as_ref()!=Some(&stage.after){return Err(());}
                }
                if let Some(s)=&prepared.equip{
                    for &(i,n) in &s.changes{if slots.extract_at(host,tx,i,&s.resource,n).map_err(|_|())?!=n{return Err(());}}
                    if place.insert(host,tx,&s.resource,1).map_err(|_|())?!=1{return Err(());}
                    if !exact_place(host,&place,&s.resource,1){return Err(());}
                }
                if read(key,host,e).as_ref()!=Some(&prepared.after){return Err(());}Ok(())
            });
            if result.is_err(){return Err("A sequência de fabricação ou equipamento foi recusada. Não vou repeti-la automaticamente.".into());}
            Ok(Receipt{player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after:prepared.after,
                resource,expected,line:prepared.line})
        }
        /// Physical work has already obtained local owner authorization. It can
        /// move its own equipment at the work radius without requiring a handover
        /// from the owner's selected slot. Never replace or consume an unknown item.
        pub fn prepare_mining(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,
            kind:crate::work::MineKind,now:u64)->Result<PreparationReceipt,String>{
            if self.pending_for(e)||!crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level){
                return Err("Não posso preparar ferramentas nessas condições.".into());
            }
            let key=self.key().ok_or_else(||"Inventário indisponível.".to_string())?;
            let before=read(&key,host,e).ok_or_else(||"Não consegui ler a mochila.".to_string())?;
            let held=handover::read_place(host,&main_hand(e)).ok_or_else(||"Não consegui verificar minha ferramenta.".to_string())?;
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let stow=if let Some(s)=&held{
                let id=s.item().id(host).ok_or_else(||"Item da mão desconhecido.".to_string())?;
                if s.count()!=1||!crate::handover_contract::tool(id)||kind.tool(Some(id)){
                    return Err("A ferramenta atual não é adequada ao bloco ou não pode ser trocada com segurança.".into());
                }
                let resource=ItemResource::of(s);
                let (after,changes)=deposit(host,&slots,&before,&resource,1).ok_or_else(||"Não há espaço para guardar minha ferramenta atual.".to_string())?;
                Some(HandStage{resource,changes,after})
            }else{None};
            let base=stow.as_ref().map_or(&before,|s|&s.after);
            let mut existing:Vec<_>=base.iter().filter_map(|(&slot,(r,n))|{
                if *n!=1{return None;}
                let stack=r.to_stack(1)?;
                Some((crate::work::tool_priority(kind,stack.item().id(host)?)?,slot,r.clone()))
            }).collect();
            existing.sort_by_key(|(rank,slot,_)|(std::cmp::Reverse(*rank),*slot));
            let station=crate::survey::crafting_station(host,e,level);
            let (stages,after,equip)=if let Some((_,_,r))=existing.into_iter().next(){
                let (after,changes)=withdraw(base,&r,1).ok_or_else(||"Ferramenta indisponível.".to_string())?;
                (Vec::new(),after.clone(),Some(HandStage{resource:r,changes,after}))
            }else if kind.tool(None){
                if stow.is_none(){return Err("Não consegui confirmar uma forma segura de cortar este bloco.".into());}
                (Vec::new(),base.clone(),None)
            }else{
                let stock=Self::stock(host,base,true).ok_or_else(||"Não consegui ler os ingredientes comuns.".to_string())?;
                let mut choice=None;
                for product in [CraftProduct::StonePick,CraftProduct::WoodPick]{
                    let Ok(steps)=crafting_plan::ensure(&stock,&[(product,1)],station.is_some())else{continue;};
                    let Some((stages,after))=Self::stages(host,level,&slots,base,&steps,true)else{continue;};
                    let Some(r)=Self::variants(host,&after,product.output_id(),1).into_iter().next()else{continue;};
                    let Some((after,changes))=withdraw(&after,&r,1)else{continue;};
                    choice=Some((stages,after.clone(),Some(HandStage{resource:r,changes,after})));break;
                }
                choice.ok_or_else(||"Preciso de uma picareta existente ou de uma bancada visível e ingredientes comuns suficientes.".to_string())?
            };
            let prepared=Prepared{stow,stages,equip,after,line:"Ferramenta de trabalho preparada.".into()};
            self.run_prepared(host,p,e,&key,before,level,station,held.as_ref(),prepared,now,true).map(PreparationReceipt)
        }
        /// Execute one dynamically selected crafting step through the same
        /// native matcher/journal and expose a receipt to the cognitive planner.
        pub fn prepare_goal_craft(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,
            product:CraftProduct,n:u32,now:u64)->Result<PreparationReceipt,String>{
            if self.pending_for(e)||!authorized(host,p,e)||!crate::mining::local_rules(host,level){
                return Err("Não posso fabricar nessas condições.".into());
            }
            let key=self.key().ok_or_else(||"Inventário indisponível.".to_string())?;
            let before=read(&key,host,e).ok_or_else(||"Não consegui ler a mochila.".to_string())?;
            let stock=Self::stock(host,&before,true).ok_or_else(||"Ingredientes indisponíveis.".to_string())?;
            let station=crate::survey::crafting_station(host,e,level);
            let steps=crafting_plan::more(&stock,product,n,station.is_some()).map_err(|_|"Ingredientes ou estação não confirmados.".to_string())?;
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let (stages,after)=Self::stages(host,level,&slots,&before,&steps,true).ok_or_else(||"Receita ou espaço não confirmado.".to_string())?;
            let prepared=Prepared{stow:None,stages,equip:None,after,line:"Etapa cognitiva de fabricação.".into()};
            self.run_prepared(host,p,e,&key,before,level,station,None,prepared,now,true).map(PreparationReceipt)
        }
        /// One native recipe stage using the live recipe table, including tag
        /// alternatives and datapack recipes. No world writes during search.
        fn live_stage(host:&mut dyn ServerHost,level:LevelRef,slots:&AttachedItems,before:&Contents,item:&str,need:u32,station:bool)->Option<Stage>{
            let recipes=host.recipes_of_type("minecraft:crafting");
            let kind=Identifier::parse("minecraft:crafting").ok()?;
            let mut variants:Vec<(ItemResource,ItemStack,u32)>=Vec::new();
            for (r,n) in before.values(){
                if !Self::default_components(host,r){continue;}
                if let Some(v)=variants.iter_mut().find(|v|&v.0==r){v.2=v.2.checked_add(*n)?;}
                else{variants.push((r.clone(),r.to_stack(1)?,*n));}
            }
            let available:Vec<_>=variants.iter().map(|v|v.2).collect();
            let mut budget=4096usize;let mut seen=0;
            for recipe in recipes.iter().take(16_384){
                let Some((layout,yield_count))=crate::live_recipe::candidate(recipe,host,item,station)else{continue;};
                seen+=1;if seen>64||budget==0{break;}
                let mut choices=Vec::new();
                for ingredient in &recipe.ingredients{
                    let candidates:Vec<_>=variants.iter().enumerate().filter_map(|(i,v)|ingredient.test(host,&v.1).then_some(i)).collect();
                    choices.push(candidates);
                }
                if choices.iter().any(Vec::is_empty){continue;}
                let max=need.div_ceil(yield_count).min(64/yield_count);
                for batches in (1..=max).rev(){
                    let Some(assignment)=crate::live_recipe::assign(&choices,&available,batches,&mut budget)else{continue;};
                    let grid=RecipeInput::Crafting{width:layout.side,height:layout.side,slots:layout.slots.iter().map(|i|i.map(|j|variants[assignment[j]].1.clone())).collect()};
                    let Ok(Some(matched))=level.recipe_for(host,&kind,&grid)else{continue;};
                    if format!("{}:{}",matched.recipe.namespace(),matched.recipe.path())!=recipe.id
                        ||matched.output.item().id(host)!=Some(item)||matched.output.count()!=yield_count
                        ||matched.remainders.len()!=layout.slots.len()||matched.remainders.iter().any(Option::is_some){continue;}
                    let out=ItemResource::of(&matched.output);if !Self::default_components(host,&out){continue;}
                    let mut after=before.clone();let mut extracts=Vec::new();let mut valid=true;
                    for index in assignment{
                        let r=&variants[index].0;
                        let Some((next,changes))=withdraw(&after,r,batches)else{valid=false;break;};
                        after=next;extracts.extend(changes.into_iter().map(|(i,c)|(i,r.clone(),c)));
                    }
                    if !valid{continue;}
                    let Some((after,inserts))=deposit(host,slots,&after,&out,batches*yield_count)else{continue;};
                    let count=|contents:&Contents|contents.values().filter(|(r,_)|item_is(host,r,item)&&Self::default_components(host,r)).map(|(_,n)|*n).sum::<u32>();
                    if count(&after)<=count(before){continue;}
                    return Some(Stage{before:before.clone(),after,grid,matched,station:layout.side==3,extracts,inserts,out});
                }
            }
            None
        }
        pub fn live_goal_count(&self,host:&mut dyn ServerHost,e:EntityRef,item:&str)->Option<u32>{
            self.farm_stock(host,e,item)
        }
        pub fn prepare_live_goal(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,item:&str,need:u32,now:u64)->Result<Option<PreparationReceipt>,String>{
            if !(1..=64).contains(&need)||self.pending_for(e)||!crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level){return Err("Condições de fabricação não autorizadas.".into());}
            let key=self.key().ok_or_else(||"Inventário indisponível.".to_string())?;
            let before=read(&key,host,e).ok_or_else(||"Mochila indisponível.".to_string())?;
            let station=crate::survey::crafting_station(host,e,level);
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let Some(stage)=Self::live_stage(host,level,&slots,&before,item,need,station.is_some())else{return Ok(None);};
            let prepared=Prepared{stow:None,after:stage.after.clone(),stages:vec![stage],equip:None,line:"Receita do mundo confirmada.".into()};
            self.run_prepared(host,p,e,&key,before,level,station,None,prepared,now,true).map(PreparationReceipt).map(Some)
        }
        pub fn goal_stock(&self,host:&mut dyn ServerHost,e:EntityRef)->Option<crate::cognition::Stock>{
            if self.pending_for(e)||!crate::body::registered(host,e){return None;}
            let contents=read(&self.key()?,host,e)?;
            let mut stock=crate::cognition::Stock::new();
            for (r,n) in contents.values(){
                if !Self::default_components(host,r){continue;}
                let stack=r.to_stack(1)?;let id=stack.item().id(host)?;
                if let Some(key)=crate::cognition::known_id(id){let count=stock.entry(key).or_default();*count=count.checked_add(*n)?;}
            }
            Some(stock)
        }
        /// Manufacture the full verified deficit from owned default-component
        /// logs. No implicit harvesting, no named/modified inputs, no partial
        /// manufacturing if the complete sequence cannot fit in the backpack.
        pub fn prepare_build_stock(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,
            missing:u32,now:u64)->Result<PreparationReceipt,String>{
            if self.pending_for(e)||!crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level){
                return Err("Não posso preparar materiais nessas condições.".into());
            }
            let key=self.key().ok_or_else(||"Inventário indisponível.".to_string())?;
            let before=read(&key,host,e).ok_or_else(||"Não consegui ler a mochila.".to_string())?;
            let logs=before.values().filter(|(r,_)|is_log(host,r)&&Self::default_components(host,r))
                .try_fold(0u32,|n,(_,count)|n.checked_add(*count)).ok_or_else(||"Estoque inválido.".to_string())?;
            let steps=crafting_plan::supply_planks(missing,logs).map_err(|_|format!("Faltam {missing} tábuas e não tenho troncos comuns suficientes para a sequência inteira."))?;
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let (stages,after)=Self::stages(host,level,&slots,&before,&steps,true)
                .ok_or_else(||"A receita real ou a capacidade da mochila não permite produzir todos os materiais.".to_string())?;
            let prepared=Prepared{stow:None,stages,equip:None,after,line:"Materiais de construção preparados.".into()};
            self.run_prepared(host,p,e,&key,before,level,None,None,prepared,now,true).map(PreparationReceipt)
        }
        pub fn verify_preparation(&self,host:&mut dyn ServerHost,r:&PreparationReceipt,now:u64)->Option<bool>{
            let r=&r.0;
            if now>=r.deadline{return Some(false);}
            let Some(tick)=r.level.game_time(host)else{return Some(false);};
            if tick==r.tick{return None;}
            Some(r.level.in_place(host)&&self.confirm_receipt(host,r,r.level,tick))
        }
        /// Move a physical tool between the backpack and the actual main hand.
        /// Occupied hands require an explicit stow first, never replace by ID.
        fn equip(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,product:Option<CraftProduct>,now:u64)->String{
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let place=main_hand(e);
            let Some(held)=handover::read_place(host,&place)else{return "Mira: Não consegui verificar minha mão principal.".into();};
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let (resource,after,changes,store,line)=if let Some(product)=product{
                if !product.station()||held.is_some(){return "Mira: Preciso guardar o item da minha mão principal antes de equipar outra ferramenta.".into();}
                let mut matches=before.values().filter(|(r,n)|*n==1&&item_is(host,r,product.output_id()));
                let Some((resource,_))=matches.next()else{return "Mira: Não tenho essa ferramenta na mochila.".into();};
                if matches.any(|(r,_)|r!=resource){return "Mira: Tenho ferramentas com componentes diferentes; não vou escolher uma variante sem confirmação.".into();}
                let Some((after,changes))=withdraw(&before,resource,1)else{return "Mira: Ferramenta indisponível.".into();};
                (resource.clone(),after,changes,false,format!("Mira: Equipei uma ferramenta: {}.",product.label()))
            }else{
                let Some(stack)=held.as_ref()else{return "Mira: Minha mão principal está vazia.".into();};
                if stack.count()!=1||!stack.item().id(host).is_some_and(crate::handover_contract::tool){return "Mira: Não reconheço esse item como ferramenta suportada.".into();}
                let resource=ItemResource::of(stack);
                let Some((after,changes))=deposit(host,&slots,&before,&resource,1)else{return "Mira: Não há espaço na mochila.".into();};
                (resource,after,changes,true,"Mira: Guardei minha ferramenta na mochila.".into())
            };
            let count=if store{0}else{1};
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(key,host,e).as_ref()!=Some(&before)
                    ||!handover::read_place(host,&place).is_some_and(|v|handover::same(&held,&v)){return Err(());}
                if store{
                    if place.extract(host,tx,&resource,1).map_err(|_|())?!=1{return Err(());}
                    for &(i,n) in &changes{if slots.insert_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                }else{
                    for &(i,n) in &changes{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                    if place.insert(host,tx,&resource,1).map_err(|_|())?!=1{return Err(());}
                }
                if read(key,host,e).as_ref()!=Some(&after)||!exact_place(host,&place,&resource,count){return Err(());}Ok(())
            });
            if result.is_err(){return "Mira: Não consegui mover a ferramenta; não repetirei a operação.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,
                expected:Destination::MainHand(count),line
            });
            "Mira: Estou conferindo minha ferramenta.".into()
        }
        /// An explicit handover from storage to the owner, with no intermediate
        /// item entity, no partial delivery and no substitution of components.
        fn deliver(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,item_id:&str,label:&str,n:u32,now:u64)->String{
            if !(1..=64).contains(&n)||!handover::eligible(host,p,e){return "Quantidade inválida ou proprietário distante.".into();}
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let mut candidates=before.values().filter(|(r,_)|item_is(host,r,item_id));
            let Some((r,_))=candidates.next()else{return "Item ausente na mochila; confira também a mão secundária.".into();};
            let resource=r.clone();
            let Some((after,changes))=withdraw(&before,&resource,n)else{return "Quantidade insuficiente de uma variante compatível.".into();};
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let limit=slots.capacity(host,0,Some(&resource)).min(64);
            let selected=p.selected_slot(host).filter(|&n|n<9);
            let mut chosen=None;
            for slot in selected.into_iter().chain(0usize..36){
                let place=ItemPlace::PlayerSlot{player:p.uuid(),slot:slot as i32};
                let Some(held)=handover::read_place(host,&place)else{continue;};
                if held.as_ref().is_some_and(|s|ItemResource::of(s)!=resource){continue;}
                let Some(total)=held.as_ref().map_or(0,|s|s.count()).checked_add(n).filter(|v|*v<=limit)else{continue;};
                chosen=Some((slot,place,held,total));break;
            }
            let Some((slot,place,held,total))=chosen else{return "Não há espaço compatível no inventário do jogador.".into();};
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||!handover::eligible(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(key,host,e).as_ref()!=Some(&before)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&held,&s)){return Err(());}
                for &(i,c) in &changes{
                    if slots.extract_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}
                }
                if place.insert(host,tx,&resource,n).map_err(|_|())?!=n{return Err(());}
                if read(key,host,e).as_ref()!=Some(&after)||!exact_place(host,&place,&resource,total){return Err(());}
                Ok(())
            });
            if result.is_err(){return "Mira: Não consegui entregar os materiais; a transação foi recusada.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,
                expected:Destination::PlayerSlot{slot,count:total},line:format!("Mira: Entreguei {n} unidades de {label}.")
            });
            "Mira: Estou conferindo a entrega.".into()
        }
        pub fn farm_stock(&self,host:&mut dyn ServerHost,e:EntityRef,id:&str)->Option<u32>{
            if self.pending_for(e)||!crate::body::registered(host,e){return None;}
            let contents=read(&self.key()?,host,e)?;
            let mut count=0u32;for (r,n) in contents.values(){if item_is(host,r,id)&&Self::default_components(host,r){count=count.checked_add(*n)?;}}
            Some(count)
        }
        /// One explicitly marked sugar cane, consumed from the real backpack.
        pub fn plant_cane(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,anchor:&crate::building::Anchor,now:u64)->String{
            if self.pending_for(e)||!authorized(host,p,e){return "Mira: Não posso plantar agora.".into();}
            let Some((level,at,state))=anchor.cane_target(host,p,e)else{return "Mira: Não confirmei solo, água, espaço e alcance. Olhe para um solo junto à água perto de mim.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Corpo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(key)=self.key()else{return "Mira: Mochila indisponível.".into();};
            let Some(before)=read(&key,host,e)else{return "Mira: Não consegui conferir a mochila.".into();};
            let Some((resource,after,changes))=before.values().filter(|(r,_)|item_is(host,r,"minecraft:sugar_cane")&&Self::default_components(host,r))
                .find_map(|(r,_)|withdraw(&before,r,1).map(|(a,c)|(r.clone(),a,c)))else{return "Mira: Preciso de uma cana comum na mochila.".into();};
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||anchor.cane_target(host,p,e)!=Some((level,at,state))||read(&key,host,e).as_ref()!=Some(&before){return Err(());}
                for &(i,n) in &changes{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                if !level.place_block(host,at,state,true).map_err(|_|())?||level.block_state(host,at)!=Some(state)||read(&key,host,e).as_ref()!=Some(&after){return Err(());}
                Ok(())
            });
            if result.is_err(){return "Mira: Colocação ou consumo recusados. Não repetirei automaticamente.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,expected:Destination::FarmPlant{at},line:format!("Mira: Plantei e conferi uma cana em ({}, {}, {}).",at[0],at[1],at[2])});
            "Mira: Estou conferindo o plantio.".into()
        }
        /// Place any matching normal block item at a reachable, supported cell.
        /// No generated items, replacement, arbitrary block NBT or hidden target.
        pub fn place_id(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,id:&str,at:[i32;3],now:u64)->String{
            let Some(level)=e.level(host)else{return "Mundo indisponível.".into();};
            if self.pending_for(e)||!crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level)
                ||!crate::body::registered(host,e)||!crate::slot_knowledge::valid(id){return "Corpo ou autorização indisponível.".into();}
            let Some(state)=host.block_states().key(id).and_then(|k|host.block_states().default_state(k).ok())else{return "Esse ID não corresponde a um bloco registrado.".into();};
            if !crate::building::valid_registry_placement(host,e,level,at,state){return "Posição fora do alcance, ocupada, sem apoio visível ou estado inadequado.".into();}
            let (Some(key),Some(uuid),Some(tick))=(self.key(),e.uuid(host),level.game_time(host))else{return "Identidade ou inventário indisponível.".into();};
            let Some(before)=read(&key,host,e)else{return "Mochila indisponível.".into();};
            let place=hand(e);let Some(held)=handover::read_place(host,&place)else{return "Mão indisponível.".into();};
            let use_hand=held.as_ref().is_some_and(|s|s.item().id(host)==Some(id)&&s.same_components(&ItemStack::of(s.item())));
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let (resource,after,changes,expected_hand)=if use_hand{
                let Some(s)=held.as_ref()else{return "Mão indisponível.".into();};let resource=ItemResource::of(s);
                let Some(left)=s.count().checked_sub(1)else{return "Pilha inválida.".into();};
                let expected=if left==0{None}else{let Some(stack)=resource.to_stack(left)else{return "Pilha inválida.".into();};Some(stack)};
                (resource,before.clone(),Vec::new(),expected)
            }else{
                let Some((r,after,changes))=before.values().filter(|(r,_)|item_is(host,r,id)&&Self::default_components(host,r))
                    .find_map(|(r,_)|withdraw(&before,r,1).map(|(a,c)|(r.clone(),a,c)))else{return "Bloco ausente no inventário.".into();};
                (r,after,changes,held.clone())
            };
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level)||!crate::body::registered(host,e)
                    ||e.uuid(host)!=Some(uuid)||!crate::building::valid_registry_placement(host,e,level,at,state)
                    ||read(&key,host,e).as_ref()!=Some(&before)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&held,&s)){return Err(());}
                if use_hand{if place.extract(host,tx,&resource,1).map_err(|_|())?!=1{return Err(());}}
                else{for &(i,n) in &changes{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}}
                if !level.place_block(host,at,state,true).map_err(|_|())?{return Err(());}
                if level.block_state(host,at)!=Some(state)||read(&key,host,e).as_ref()!=Some(&after)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&expected_hand,&s)){return Err(());}
                Ok(())
            });
            if result.is_err(){return "Colocação ou consumo não confirmados; não repita sem observar.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource,expected:Destination::RegistryPlacement{at,state,hand:expected_hand},line:format!("Coloquei {id} em {at:?}; estoque confirmado.")});
            "Colocação solicitada; aguardando confirmação.".into()
        }
        pub fn plain_stock(&self,host:&mut dyn ServerHost,e:EntityRef,kind:Material)->Option<u32>{
            if self.pending_for(e)||!crate::body::registered(host,e){return None;}
            let key=self.key()?;let stored=read(&key,host,e)?;
            let mut total=0u32;
            for (r,n) in stored.values(){
                r.to_stack(1)?;
                if plain(host,r,kind){total=total.checked_add(*n)?;}
            }
            if let Some(s)=handover::read_place(host,&hand(e))?{
                if plain(host,&ItemResource::of(&s),kind){total=total.checked_add(s.count())?;}
            }
            Some(total)
        }
        /// Native Level.place_block, with separate explicit survival, support,
        /// obstruction and item conservation gates. Plain full blocks only.
        pub fn place_build(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,a:crate::construction::Placement,state:BlockState)->Result<BuildReceipt,String>{
            let Some(key)=self.key()else{return Err("Inventário indisponível.".into());};
            if self.pending_for(e){return Err("Outra transferência está pendente.".into());}
            let Some(before)=read(&key,host,e)else{return Err("Não consegui ler a mochila.".into());};
            let Some(uuid)=e.uuid(host)else{return Err("Identidade indisponível.".into());};
            let Some(tick)=level.game_time(host)else{return Err("Tempo indisponível.".into());};
            let place=hand(e);
            let Some(held)=handover::read_place(host,&place)else{return Err("Não consegui ler a mão secundária.".into());};
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let use_hand=held.as_ref().is_some_and(|s|plain(host,&ItemResource::of(s),a.material));
            let (resource,after,changes,expected_hand)=if use_hand{
                let stack=held.as_ref().unwrap();let resource=ItemResource::of(stack);
                let left=stack.count().checked_sub(1).ok_or_else(||"Pilha inválida.".to_string())?;
                let expected=if left==0{None}else{Some(resource.to_stack(left).ok_or_else(||"Pilha inválida.".to_string())?)};
                (resource,before.clone(),Vec::new(),expected)
            }else{
                let Some((r,after,changes))=before.values().filter(|(r,_)|plain(host,r,a.material))
                    .find_map(|(r,_)|withdraw(&before,r,1).map(|(after,changes)|(r.clone(),after,changes)))
                    else{return Err("Não tenho um bloco simples compatível.".into());};
                (r,after,changes,held.clone())
            };
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level)||!crate::body::registered(host,e)
                    ||e.uuid(host)!=Some(uuid)||!crate::building::valid_placement(host,e,level,a,state)
                    ||read(&key,host,e).as_ref()!=Some(&before)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&held,&s)){return Err(());}
                if use_hand{
                    if place.extract(host,tx,&resource,1).map_err(|_|())?!=1{return Err(());}
                }else{
                    for &(i,n) in &changes{if slots.extract_at(host,tx,i,&resource,n).map_err(|_|())?!=n{return Err(());}}
                }
                if !level.place_block(host,a.target,state,true).map_err(|_|())?{return Err(());}
                if level.block_state(host,a.target)!=Some(state)||read(&key,host,e).as_ref()!=Some(&after)
                    ||!handover::read_place(host,&place).is_some_and(|s|handover::same(&expected_hand,&s)){return Err(());}Ok(())
            });
            if result.is_err(){return Err("A colocação ou o consumo não foram confirmados; não vou repetir a operação.".into());}
            Ok(BuildReceipt{body:e,uuid,level,tick,at:a.target,state,after,offhand:expected_hand})
        }
        pub fn verify_build(&self,host:&mut dyn ServerHost,r:&BuildReceipt)->Option<bool>{
            let Some(tick)=r.level.game_time(host)else{return Some(false);};if tick==r.tick{return None;}
            Some(tick>r.tick&&r.level.in_place(host)&&r.body.level(host)==Some(r.level)
                &&r.body.uuid(host)==Some(r.uuid)&&crate::body::registered(host,r.body)
                &&r.level.block_state(host,r.at)==Some(r.state)
                &&self.key().is_some_and(|k|read(&k,host,r.body).as_ref()==Some(&r.after))
                &&handover::read_place(host,&hand(r.body)).is_some_and(|s|handover::same(&r.offhand,&s)))
        }
        /// Native Level.destroyBlock with Mira as loot/event source. The body
        /// is not a player; player-specific permission hooks are not claimed.
        /// Journal block, native loot, tool durability and inventory together.
        pub fn mine(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,level:LevelRef,target:crate::mining::Target,tool:&Option<ItemStack>)->Result<MineReceipt,String>{
            let Some(key)=self.key()else{return Err("Inventário indisponível.".into());};
            if self.pending_for(e){return Err("Existe outra transferência pendente.".into());}
            let Some(before)=read(&key,host,e)else{return Err("Não consegui ler a mochila.".into());};
            let Some(uuid)=e.uuid(host)else{return Err("Identidade indisponível.".into());};
            let Some(tick)=level.game_time(host)else{return Err("Tempo indisponível.".into());};
            let place=main_hand(e);
            let slots=AttachedItems::new(&key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let mut receipt=None;
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !crate::mining::authorized(host,p,e,level)||!crate::mining::local_rules(host,level)||!crate::body::registered(host,e)
                    ||e.uuid(host)!=Some(uuid)||!crate::mining::valid(host,p,e,level,target)||!crate::mining::reachable(host,e,level,target)
                    ||read(&key,host,e).as_ref()!=Some(&before)
                    ||!crate::mining::tool_and_speed(host,e,level,target).is_some_and(|(actual,_)|handover::same(tool,&actual)){return Err(());}
                let drops=level.destroy_block(host,target.at,true,tool.as_ref(),Some(e),true).map_err(|_|())?.ok_or(())?;
                let state=level.block_state(host,target.at).ok_or(())?;
                if host.block_states().is_air(state)!=Some(true)||drops.is_empty()||drops.len()>36{return Err(());}
                let mut current=before.clone();let mut count=0u32;let mut usable=0u32;
                for stack in drops{
                    let n=stack.count();
                    if !(1..=64).contains(&n)||stack.item().id(host).is_none(){return Err(());}
                    count=count.checked_add(n).ok_or(())?;
                    let resource=ItemResource::of(&stack);
                    if stack.item().id(host)==Some(target.kind.drop_id())&&Self::default_components(host,&resource){
                        usable=usable.checked_add(n).ok_or(())?;
                    }
                    let (after,changes)=deposit(host,&slots,&current,&resource,n).ok_or(())?;
                    for (i,c) in changes{if slots.insert_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                    if read(&key,host,e).as_ref()!=Some(&after){return Err(());}
                    current=after;
                }
                let worn=if let Some(stack)=tool{
                    let worn=stack.hurt_and_break(host,level,1,None).map_err(|_|())?;
                    if worn.as_ref().is_some_and(|s|s.count()!=1||!s.same_item(stack)){return Err(());}
                    if !handover::same(tool,&worn){
                        let old=ItemResource::of(stack);
                        if place.extract(host,tx,&old,1).map_err(|_|())?!=1{return Err(());}
                        if let Some(s)=&worn{
                            let new=ItemResource::of(s);
                            if place.insert(host,tx,&new,1).map_err(|_|())?!=1{return Err(());}
                        }
                    }
                    worn
                }else{None};
                if !handover::read_place(host,&place).is_some_and(|s|handover::same(&worn,&s))
                    ||level.block_state(host,target.at)!=Some(state)||read(&key,host,e).as_ref()!=Some(&current){return Err(());}
                receipt=Some(MineReceipt{body:e,uuid,level,tick,at:target.at,state,after:current,tool:worn,count,usable});
                Ok(())
            });
            if result.is_err(){return Err("A quebra, os drops ou o desgaste não foram confirmados; não repetirei automaticamente.".into());}
            receipt.ok_or_else(||"Recibo de mineração indisponível; confira os itens.".into())
        }
        pub fn verify_mine(&self,host:&mut dyn ServerHost,r:&MineReceipt)->Option<bool>{
            let Some(tick)=r.level.game_time(host)else{return Some(false);};
            if tick==r.tick{return None;}
            Some(tick>r.tick&&r.level.in_place(host)&&r.body.level(host)==Some(r.level)
                &&r.body.uuid(host)==Some(r.uuid)&&crate::body::registered(host,r.body)
                &&r.level.block_state(host,r.at)==Some(r.state)
                &&self.key().is_some_and(|k|read(&k,host,r.body).as_ref()==Some(&r.after))
                &&handover::read_place(host,&main_hand(r.body)).is_some_and(|s|handover::same(&r.tool,&s)))
        }
        pub fn reconcile(&self,host:&mut dyn ServerHost,level:LevelRef,tick:i64,now:u64)->Option<String>{
            let pending={
                let mut g=self.pending.lock().unwrap_or_else(|e|e.into_inner());
                if !g.as_ref().is_some_and(|r|(r.level==level&&tick>r.tick)||now>=r.deadline){return None;}g.take()
            };
            let r=pending?;
            let confirmed=self.confirm_receipt(host,&r,level,tick);
            if matches!(&r.expected,Destination::Meal(_)){
                if confirmed{crate::visual::cue(host,r.body,crate::animation::Gesture::Eat);}
                else{*self.meal_blocked.lock().unwrap_or_else(|e|e.into_inner())=Some(r.uuid);}
            }
            if !confirmed&&matches!(&r.expected,Destination::Repair){
                self.repair_blocked.lock().unwrap_or_else(|e|e.into_inner()).insert(r.uuid);
            }
            let line=if confirmed{r.line}else{"Não consegui confirmar a transferência. Confira os itens; não repetirei automaticamente.".into()};
            if host.player(r.player.uuid())==Some(r.player)&&!line.is_empty(){super::super::reply(host,r.player,&format!("Corpo: {}",line.trim_start_matches("Mira: ")));}
            Some(if line.is_empty(){"Transação confirmada.".into()}else{line})
        }
        fn confirm_receipt(&self,host:&mut dyn ServerHost,r:&Receipt,level:LevelRef,tick:i64)->bool{
            r.level==level&&tick>r.tick&&r.body.uuid(host)==Some(r.uuid)&&r.body.level(host)==Some(level)
                &&super::super::body::registered(host,r.body)
                &&self.key().is_some_and(|k|read(&k,host,r.body).as_ref()==Some(&r.after))
                &&match &r.expected{
                    Destination::Hand(n)=>exact_place(host,&hand(r.body),&r.resource,*n),
                    Destination::MainHand(n)=>exact_place(host,&main_hand(r.body),&r.resource,*n),
                    Destination::StorageOnly|Destination::Repair=>true,
                    Destination::FarmPlant{at}=>level.block(host,*at).and_then(|b|b.id(host))==Some("minecraft:sugar_cane"),
                    Destination::RegistryPlacement{at,state,hand:expected}=>level.block_state(host,*at)==Some(*state)&&handover::read_place(host,&hand(r.body)).is_some_and(|s|handover::same(expected,&s)),
                    Destination::Meal(energy)=>self.energy(host,r.body)==Some(*energy),
                    Destination::Container{anchor,after}=>anchor.snapshot(host).is_some_and(|s|crate::storage::same(&s,after)),
                    Destination::PlayerSlot{slot,count}=>host.player(r.player.uuid())==Some(r.player)
                        &&r.player.entity().level(host)==Some(level)
                        &&exact_place(host,&ItemPlace::PlayerSlot{player:r.player.uuid(),slot:*slot as i32},&r.resource,*count),
                }
        }
    }
}
pub use native::{Inventory,MineReceipt,BuildReceipt,PreparationReceipt};

