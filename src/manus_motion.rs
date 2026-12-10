//! Coordinate-based body movement selected by Manus. Local navigation is a
//! motor skill, not an independent planner of goals.
use mod_api::*;
pub fn target(s:&str)->Option<[i32;3]>{
    let mut fields=s.split(',');
    let mut p: [i32; 3] = [0; 3];
    for v in &mut p { *v = fields.next()?.trim().parse::<i32>().ok()?; }
    if fields.next().is_some()||p[0].unsigned_abs()>30_000_000||p[2].unsigned_abs()>30_000_000||!(-2048..=2048).contains(&p[1]){return None;}
    Some(p)
}
pub struct Motion{pub player:PlayerRef,pub body:EntityRef,pub level:LevelRef,goal:[i32;3],travel:crate::perception::Travel,deadline:u64,body_uuid:u128}
impl Motion{
    pub fn start(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,goal:[i32;3],now:u64)->Option<Self>{
        let level=e.level(host).filter(|l|l.in_place(host))?;
        let pos=e.position(host)?;let eye=e.eye_position(host)?;
        if crate::dist(pos,crate::perception::point(goal))>8.||!crate::perception::walk_cell(host,level,eye,goal,None){return None;}
        Some(Self{player:p,body:e,level,goal,travel:Default::default(),deadline:now.saturating_add(30_000),body_uuid:e.uuid(host)?})
    }
    pub fn tick(&mut self,host:&mut dyn ServerHost,mob:MobRef,now:u64,safe:bool)->Option<String>{
        let valid=host.player(self.player.uuid())==Some(self.player)&&self.player.entity().level(host)==Some(self.level)&&self.body.level(host)==Some(self.level)
            &&self.body.uuid(host)==Some(self.body_uuid)&&crate::body::registered_identity(host,self.body).is_some_and(|id|id.owner==self.player.uuid());
        if !valid||now>=self.deadline{let _=mob.stop(host);return Some("Movimento interrompido: prazo ou identidade.".into());}
        if !safe{self.travel.clear();return Some("Movimento interrompido por perigo; reavalie a rota.".into());}
        let Some(pos)=self.body.position(host)else{let _=mob.stop(host);return Some("Movimento interrompido: posição do corpo indisponível.".into());};
        if crate::perception::cell(pos)==Some(self.goal){let _=mob.stop(host);return Some(format!("Chegada confirmada em {:?}.",self.goal));}
        if !crate::perception::roam(host,self.level,self.body,mob,self.goal,&mut self.travel,now){let _=mob.stop(host);return Some("Movimento não confirmado: caminho ou destino inacessível.".into());}
        let _=mob.look_at(host,crate::perception::point(self.goal));None
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn coords(){assert_eq!(target("12,-3,44"),Some([12,-3,44]));assert_eq!(target("1,2,3,4"),None);assert_eq!(target("999999999,2,3"),None);assert_eq!(target("-2147483648,0,0"),None);assert_eq!(target("0,0,-2147483648"),None);assert_eq!(target("30000000,-2048,-30000000"),Some([30000000,-2048,-30000000]));assert_eq!(target("2147483648,0,0"),None);}}
