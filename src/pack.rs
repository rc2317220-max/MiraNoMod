//! Experimental body inventory: native journal and persistence, not a second item ledger.
//! The old SDK has no compatible attachment contract.
use mod_api::*;
use crate::materials::{PackRequest,CraftProduct};
/// Immutable offer captured at authenticated chat receipt, never inferred from a
/// different held stack after the queued request runs.
pub struct StockOffer{slot:usize,stack:ItemStack,body_uuid:u128}
pub fn capture_stock(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:PackRequest)->Option<StockOffer>{
    let (id,n)=request.receive_spec()?;
    if !(1..=64).contains(&n)||!crate::handover::eligible(host,p,e)||!p.is_singleplayer_owner(host)||host.server_max_players().is_some(){return None;}
    let slot=p.selected_slot(host).filter(|&s|s<9)?;
    let place=ItemPlace::PlayerSlot{player:p.uuid(),slot:slot as i32};
    let stack=crate::handover::read_place(host,&place)??;
    if stack.item().id(host)!=Some(id)||stack.count()<n||stack.count()>64{return None;}
    Some(StockOffer{slot,stack,body_uuid:e.uuid(host)?})
}
#[cfg(not(mira_legacy_sdk_check))]
mod native {
    use super::*;
    use crate::{construction::Material,handover};
    use std::sync::Mutex;
    const SLOTS:usize=36;
    type Contents=StackList<ItemResource>;
    type Key=AttachmentKey<Contents>;
    #[derive(Default)]
    pub struct Inventory{key:Mutex<Option<Key>>,pending:Mutex<Option<Receipt>>}
    struct Receipt{player:PlayerRef,body:EntityRef,uuid:u128,level:LevelRef,tick:i64,deadline:u64,
        after:Contents,resource:ItemResource,expected:Destination,line:String}
    enum Destination{Hand(u32),MainHand(u32),PlayerSlot{slot:usize,count:u32},StorageOnly}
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
    fn material(host:&dyn Host,r:&ItemResource)->Option<Material>{
        let s=r.to_stack(1)?;
        match s.item().id(host)?{
            "minecraft:oak_planks"=>Some(Material::Oak),
            "minecraft:cobblestone"=>Some(Material::Cobble),
            _=>None,
        }
    }
    fn authorized(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
        host.player(p.uuid())==Some(p)&&p.is_singleplayer_owner(host)&&host.server_max_players().is_none()
            &&handover::eligible(host,p,e)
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
        }
        fn key(&self)->Option<Key>{self.key.lock().unwrap_or_else(|e|e.into_inner()).clone()}
        pub fn pending_for(&self,e:EntityRef)->bool{self.pending.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|p|p.body==e)}
        pub fn reset(&self){self.pending.lock().unwrap_or_else(|e|e.into_inner()).take();}
        pub fn total_stock(&self,host:&mut dyn ServerHost,e:EntityRef,kind:Material)->Option<u32>{
            if self.pending_for(e){return None;}
            let key=self.key()?;
            if !super::super::body::registered(host,e){return None;}
            let stored=read(&key,host,e)?;
            let mut total=handover::stock(host,e,kind)?;
            for (r,n) in stored.values(){if material(host,r)==Some(kind){total=total.checked_add(*n)?;}else if material(host,r).is_none()&&!is_log(host,r)&&!item_is(host,r,CraftProduct::Sticks.output_id())&&!item_is(host,r,CraftProduct::Table.output_id())&&!r.to_stack(1).and_then(|s|s.item().id(host)).is_some_and(crate::handover_contract::tool){return None;}}
            Some(total)
        }
        pub fn request(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,request:PackRequest,offer:Option<&StockOffer>,now:u64)->String{
            if !authorized(host,p,e){return "Mira: Só posso usar a mochila experimental perto do anfitrião, em sobrevivência e em segurança.".into();}
            let Some(key)=self.key()else{return "Mira: Inventário persistente indisponível.".into();};
            if self.pending.lock().unwrap_or_else(|e|e.into_inner()).is_some(){return "Mira: Estou verificando uma transferência da mochila.".into();}
            let Some(before)=read(&key,host,e)else{return "Mira: Não consegui ler a mochila; não vou sobrescrevê-la.".into();};
            if request==PackRequest::Status{
                let(mut oak,mut cobble,mut logs,mut sticks,mut tables,mut other)=(0u32,0u32,0u32,0u32,0u32,0u32);
                for (r,n) in before.values(){match material(host,r){Some(Material::Oak)=>oak+=*n,Some(Material::Cobble)=>cobble+=*n,None if is_log(host,r)=>logs+=*n,None if item_is(host,r,CraftProduct::Sticks.output_id())=>sticks+=*n,None if item_is(host,r,CraftProduct::Table.output_id())=>tables+=*n,None=>other+=*n}}
                return format!("Mira: Mochila: {}/36 espaços ocupados; {oak} tábuas de carvalho, {cobble} pedregulhos, {logs} troncos de carvalho, {sticks} gravetos, {tables} bancadas de trabalho e {other} outros itens. A mão secundária é separada.",before.len());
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
            if let PackRequest::CraftPlanks(n)=request{return self.craft(host,p,e,&key,before,CraftProduct::Planks,n,now);}
            if let PackRequest::CraftOther(product,n)=request{return self.craft(host,p,e,&key,before,product,n,now);}
            if let PackRequest::DeliverCrafted(product,n)=request{return self.deliver(host,p,e,&key,before,product.output_id(),product.label(),n,now);}
            if let PackRequest::Deliver(kind,n)=request{
                return self.deliver(host,p,e,&key,before,crate::materials::kind_id(kind),kind.label(),n,now);
            }
            let (store,res,n,hand_after,after,changes,line)=match request{
                PackRequest::Store=>{
                    let Some(s)=held.as_ref()else{return "Mira: Minha mão secundária está vazia.".into();};
                    let res=ItemResource::of(s);let n=s.count();
                    if material(host,&res).is_none()||!(1..=64).contains(&n){return "Mira: Nesta revisão guardo apenas tábuas de carvalho e pedregulho.".into();}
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
                PackRequest::Status|PackRequest::Deliver(_,_)|PackRequest::ReceiveLogs(_)|PackRequest::ReceiveMaterial(_,_)|PackRequest::CraftPlanks(_)|PackRequest::CraftOther(_,_)|PackRequest::DeliverCrafted(_,_)|PackRequest::Equip(_)|PackRequest::StowTool=>unreachable!(),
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
        fn receive_stock(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,id:&str,n:u32,offer:&StockOffer,now:u64)->String{
            if !(1..=64).contains(&n){return "Mira: Quantidade inválida.".into();}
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
        /// Bounded 2x2 crafting against the live engine recipe matcher.
        /// No player menu, advancement hook or simulated output.
        fn craft(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,key:&Key,before:Contents,product:CraftProduct,n:u32,now:u64)->String{
            let Some((inputs,sticks))=product.ingredients(n)else{return format!("Mira: Quantidade inválida para {}; cada lote rende {}.",product.label(),product.yield_count());};
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let station=if product.station(){
                let Some(at)=crate::survey::crafting_station(host,e,level)else{return "Mira: Preciso ver uma bancada de trabalho a até três blocos dos meus olhos.".into();};
                Some(at)
            }else{None};
            let Some((resource,after_primary,extractions))=before.values().filter(|(r,_)|item_is(host,r,product.input_id()))
                .find_map(|(r,_)|withdraw(&before,r,inputs).map(|(after,changes)|(r.clone(),after,changes)))
                else{return format!("Mira: Preciso de {inputs} unidades compatíveis do ingrediente na mochila.");};
            let Some(input)=resource.to_stack(1)else{return "Mira: Não consegui ler o ingrediente.".into();};
            let (after_input,secondary,secondary_extractions,stick_stack)=if sticks>0{
                let Some((r,after,changes))=after_primary.values().filter(|(r,_)|item_is(host,r,"minecraft:stick"))
                    .find_map(|(r,_)|withdraw(&after_primary,r,sticks).map(|(a,c)|(r.clone(),a,c)))
                    else{return format!("Mira: Preciso de {sticks} gravetos compatíveis na mochila.");};
                let Some(stack)=r.to_stack(1)else{return "Mira: Não consegui ler os gravetos.".into();};
                (after,Some(r),changes,Some(stack))
            }else{(after_primary.clone(),None,Vec::new(),None)};
            let Ok(kind)=Identifier::parse("minecraft:crafting")else{return "Mira: Receita indisponível.".into();};
            let side=if product.station(){3}else{2};
            let grid=RecipeInput::Crafting{width:side,height:side,slots:product.pattern().into_iter().map(|role|match role{1=>Some(input.clone()),2=>stick_stack.clone(),_=>None}).collect()};
            let Ok(Some(matched))=level.recipe_for(host,&kind,&grid)else{return "Mira: A receita não está disponível neste mundo.".into();};
            if matched.recipe.namespace()!="minecraft"||matched.recipe.path()!=product.recipe()
                ||matched.output.item().id(host)!=Some(product.output_id())||matched.output.count()!=product.yield_count()
                ||matched.remainders.len()!=(side*side) as usize||matched.remainders.iter().any(Option::is_some){
                return "Mira: A receita foi modificada ou possui sobras; esta fabricação ainda não é suportada.".into();
            }
            let out=ItemResource::of(&matched.output);
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let Some((after,insertions))=deposit(host,&slots,&after_input,&out,n)else{return "Mira: Não tenho espaço para o resultado da fabricação.".into();};
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||read(key,host,e).as_ref()!=Some(&before){return Err(());}
                if let Some(at)=station{if crate::survey::crafting_station(host,e,level)!=Some(at){return Err(());}}
                // A changed recipe, output component or remainder aborts everything.
                if level.recipe_for(host,&kind,&grid).ok().flatten().as_ref()!=Some(&matched){return Err(());}
                for &(i,c) in &extractions{if slots.extract_at(host,tx,i,&resource,c).map_err(|_|())?!=c{return Err(());}}
                if read(key,host,e).as_ref()!=Some(&after_primary){return Err(());}
                if let Some(r)=&secondary{
                    for &(i,c) in &secondary_extractions{if slots.extract_at(host,tx,i,r,c).map_err(|_|())?!=c{return Err(());}}
                }
                if read(key,host,e).as_ref()!=Some(&after_input){return Err(());}
                for &(i,c) in &insertions{if slots.insert_at(host,tx,i,&out,c).map_err(|_|())?!=c{return Err(());}}
                if read(key,host,e).as_ref()!=Some(&after){return Err(());}Ok(())
            });
            if result.is_err(){return "Mira: A fabricação foi recusada; não repetirei automaticamente.".into();}
            *self.pending.lock().unwrap_or_else(|e|e.into_inner())=Some(Receipt{
                player:p,body:e,uuid,level,tick,deadline:now.saturating_add(5000),after,resource:out,
                expected:Destination::StorageOnly,line:format!("Mira: Fabriquei {n} {} usando {inputs} unidades do ingrediente principal e {sticks} gravetos.",product.label())
            });
            "Mira: Estou conferindo o resultado da fabricação.".into()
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
            if !(1..=64).contains(&n){return "Mira: Quantidade inválida.".into();}
            let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return "Mira: Mundo indisponível.".into();};
            let Some(tick)=level.game_time(host)else{return "Mira: Tempo indisponível.".into();};
            let Some(uuid)=e.uuid(host)else{return "Mira: Identidade indisponível.".into();};
            let Some(slot)=p.selected_slot(host).filter(|&n|n<9)else{return "Mira: Selecione um espaço da barra rápida.".into();};
            let place=ItemPlace::PlayerSlot{player:p.uuid(),slot:slot as i32};
            let Some(held)=handover::read_place(host,&place)else{return "Mira: Não consegui verificar sua mão.".into();};
            let resource=if let Some(stack)=&held{
                let r=ItemResource::of(stack);
                if !item_is(host,&r,item_id){return "Mira: Sua mão contém outro item.".into();}
                r
            }else{
                let mut candidates=before.values().filter(|(r,_)|item_is(host,r,item_id));
                let Some((r,_))=candidates.next()else{return "Mira: Não tenho esse material na mochila.".into();};
                if candidates.any(|(s,_)|s!=r){return "Mira: Tenho variantes diferentes; segure o material que deseja receber.".into();}
                r.clone()
            };
            let Some((after,changes))=withdraw(&before,&resource,n)else{return "Mira: Não tenho a quantidade exata dessa variante.".into();};
            let slots=AttachedItems::new(key,Holder::Entity(e.id()),SLOTS,64,|_|true);
            let count=held.as_ref().map_or(0,|s|s.count());
            let limit=slots.capacity(host,0,Some(&resource)).min(64);
            let Some(total)=count.checked_add(n).filter(|&v|v<=limit)else{return "Mira: Não há espaço suficiente na sua mão.".into();};
            let result=host.transaction(|host,tx|->Result<(),()>{
                if !authorized(host,p,e)||e.uuid(host)!=Some(uuid)||e.level(host)!=Some(level)
                    ||p.selected_slot(host)!=Some(slot)||read(key,host,e).as_ref()!=Some(&before)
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
        pub fn reconcile(&self,host:&mut dyn ServerHost,level:LevelRef,tick:i64,now:u64){
            let pending={
                let mut g=self.pending.lock().unwrap_or_else(|e|e.into_inner());
                if !g.as_ref().is_some_and(|r|(r.level==level&&tick>r.tick)||now>=r.deadline){return;}g.take()
            };
            let Some(r)=pending else{return;};
            let confirmed=r.level==level&&tick>r.tick&&r.body.uuid(host)==Some(r.uuid)&&r.body.level(host)==Some(level)
                &&super::super::body::registered(host,r.body)
                &&self.key().is_some_and(|k|read(&k,host,r.body).as_ref()==Some(&r.after))
                &&match r.expected{
                    Destination::Hand(n)=>exact_place(host,&hand(r.body),&r.resource,n),
                    Destination::MainHand(n)=>exact_place(host,&main_hand(r.body),&r.resource,n),
                    Destination::StorageOnly=>true,
                    Destination::PlayerSlot{slot,count}=>host.player(r.player.uuid())==Some(r.player)
                        &&r.player.entity().level(host)==Some(level)
                        &&exact_place(host,&ItemPlace::PlayerSlot{player:r.player.uuid(),slot:slot as i32},&r.resource,count),
                };
            if host.player(r.player.uuid())==Some(r.player){
                super::super::reply(host,r.player,if confirmed{&r.line}else{"Mira: Não consegui confirmar a transferência. Confira os itens; não repetirei automaticamente."});
            }
        }
    }
}
#[cfg(not(mira_legacy_sdk_check))]
pub use native::Inventory;
#[cfg(mira_legacy_sdk_check)]
#[derive(Default)]
pub struct Inventory;
#[cfg(mira_legacy_sdk_check)]
impl Inventory{
    pub fn register(&self,_:&mut dyn Registrar){}
    pub fn pending_for(&self,_:EntityRef)->bool{false}
    pub fn reset(&self){}
    pub fn total_stock(&self,host:&mut dyn ServerHost,e:EntityRef,kind:crate::construction::Material)->Option<u32>{crate::handover::stock(host,e,kind)}
    pub fn request(&self,_:&mut dyn ServerHost,_:PlayerRef,_:EntityRef,_:PackRequest,_:Option<&StockOffer>,_:u64)->String{
        "Mira: Inventário persistente indisponível neste SDK legado.".into()
    }
    pub fn reconcile(&self,_:&mut dyn ServerHost,_:LevelRef,_:i64,_:u64){}
}
