//! Native container adapter, not a forced player menu.
use mod_api::*;
use crate::storage_contract::Container;
#[cfg(not(mira_legacy_sdk_check))]
mod native{
    use super::*;
    use std::ops::ControlFlow;
    #[derive(Clone)]
    pub struct Anchor{
        pub level:LevelRef,pub pos:[i32;3],state:BlockState,entity:BlockEntityRef,
        player:PlayerRef,body:u128,pub kind:Container,
    }
    fn local(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
        host.player(p.uuid())==Some(p)&&p.is_singleplayer_owner(host)&&host.server_max_players().is_none()&&crate::handover::eligible(host,p,e)
    }
    fn visible(host:&dyn Host,e:EntityRef,level:LevelRef,pos:[i32;3],reach:f64)->bool{
        let Some(eye)=e.eye_position(host)else{return false;};
        if !eye.iter().all(|x|x.is_finite()){return false;}
        [[0.5,0.5,0.5],[0.25,0.5,0.5],[0.75,0.5,0.5],[0.5,0.25,0.5],[0.5,0.5,0.25],[0.5,0.5,0.75]].iter().any(|offset|{
            let end=std::array::from_fn(|i|f64::from(pos[i])+offset[i]);
            let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e))else{return false;};
            !hit.miss&&!hit.inside&&!hit.world_border&&hit.block==pos&&crate::dist(eye,hit.location)<=reach
        })
    }
    pub fn capture(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,kind:Container)->Option<Anchor>{
        if !local(host,p,e){return None;}
        let level=e.level(host)?;let pe=p.entity();let eye=pe.eye_position(host)?;let [yaw,pitch]=pe.rotation(host)?;
        let end=*crate::materials::rays(eye,f64::from(yaw),f64::from(pitch))?.get(12)?;
        let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(pe))else{return None;};
        if hit.miss||hit.inside||hit.world_border||crate::dist(eye,hit.location)>4.5{return None;}
        let pos=hit.block;
        let a=Anchor{level,pos,state:level.block_state(host,pos)?,entity:host.block_entity(level,pos)?,player:p,body:e.uuid(host)?,kind};
        a.valid(host,p,e).then_some(a)
    }
    impl Anchor{
        fn resident(&self,host:&dyn Host)->bool{
            let l=self.level;let pos=self.pos;
            if !l.in_place(host)||l.entity_ticking(host,pos)!=Some(true)||l.block_state(host,pos)!=Some(self.state)
                ||host.block_entity(l,pos)!=Some(self.entity)||l.block(host,pos).and_then(|b|b.id(host))!=Some(self.kind.block()){return false;}
            let Some(data)=self.entity.data(host)else{return false;};
            if data.contains_key(&"LootTable".into())||data.contains_key(&"LootTableSeed".into())||data.contains_key(&"loot_table".into())
                ||self.entity.lock(host).is_some()||!self.entity.viewers(host).is_some_and(|v|v.is_empty()){return false;}
            if self.kind==Container::Chest{
                if l.block_property(host,pos,"type")!=Some("single"){return false;}
                let Some(y)=pos[1].checked_add(1)else{return false;};let above=[pos[0],y,pos[2]];
                if !crate::block_is_air(host,l,above){return false;}
                let min=above.map(f64::from);let max=min.map(|x|x+1.);
                let mut blocked=false;
                if l.visit_entities_in(host,min,max,&mut |_|{blocked=true;ControlFlow::Break(())}).is_err()||blocked{return false;}
            }
            true
        }
        pub fn valid(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
            self.player==p&&e.uuid(host)==Some(self.body)&&e.level(host)==Some(self.level)&&local(host,p,e)
                &&self.resident(host)&&visible(host,p.entity(),self.level,self.pos,4.5)&&visible(host,e,self.level,self.pos,3.)
        }
        pub fn handler(&self,host:&mut dyn ServerHost)->Option<Capability<dyn ResourceHandler<ItemResource>>>{
            if !self.resident(host){return None;}
            let h=self.level.capability(host,&ITEMS,self.pos,None)?;
            if h.owner()!="the game"||h.size(host)!=27{return None;}
            for i in 0..27{if h.backing(host,i)!=Some(StorageSlot{level:self.level,pos:self.pos,slot:i}){return None;}}
            Some(h)
        }
        pub fn snapshot(&self,host:&mut dyn ServerHost)->Option<Vec<Option<ItemStack>>>{
            let h=self.handler(host)?;let mut result=Vec::with_capacity(27);
            for i in 0..27{
                let n=h.amount(host,i);
                let stack=match (n,h.resource(host,i)){(0,None)=>None,(1..=64,Some(r))=>Some(r.to_stack(n)?),_=>return None};
                result.push(stack);
            }
            Some(result)
        }
    }
    pub fn same(a:&[Option<ItemStack>],b:&[Option<ItemStack>])->bool{
        a.len()==b.len()&&a.iter().zip(b).all(|(x,y)|crate::handover::same(x,y))
    }
}
#[cfg(not(mira_legacy_sdk_check))]
pub use native::*;
#[cfg(mira_legacy_sdk_check)]
pub struct Anchor;
#[cfg(mira_legacy_sdk_check)]
pub fn capture(_: &mut dyn ServerHost,_:PlayerRef,_:EntityRef,_:Container)->Option<Anchor>{None}
