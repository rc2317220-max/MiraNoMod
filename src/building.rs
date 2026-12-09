//! Candidate offline building by the real mob, using a marked, finite volume.
//! Only ordinary full-block materials; no player-attributed placement, overwrite or raw setBlock.
use mod_api::*;
use crate::construction::{Design,Material,Placement,Pos};

mod native{
    use super::*;
    use crate::{construction::{self,Blueprint,Project,Snapshot,Observation,Cell,Next},navigation,pack::{Inventory,BuildReceipt,PreparationReceipt},mining,work::{self,Supply}};
    use std::collections::{BTreeMap,BTreeSet};
    pub struct Anchor{level:LevelRef,body:u128,player:PlayerRef,ground:Pos,state:BlockState,origin:Pos}
    pub struct Mark{anchor:Anchor,design:Design,deadline:u64}
    pub struct Job{
        pub body:EntityRef,pub player:PlayerRef,pub level:LevelRef,
        uuid:u128,blueprint:Blueprint,project:Project,material:Material,
        survey:Vec<Pos>,cursor:usize,snapshot:Snapshot,built:BTreeSet<Pos>,
        receipt:Option<(Placement,BuildReceipt)>,nav:navigation::Navigator,deadline:u64,
        preparation:Option<PreparationReceipt>,supplied:bool,paused:bool,
        gather_allowed:bool,gather_job:Option<mining::Job>,harvested:u32,
    }
    fn center(p:Pos)->[f64;3]{p.map(|x|f64::from(x)+0.5)}
    fn foot(p:[f64;3])->Option<Pos>{
        let p=p.map(f64::floor);p.iter().all(|x|x.is_finite()&&*x>=f64::from(i32::MIN)&&*x<=f64::from(i32::MAX)).then(||p.map(|x|x as i32))
    }
    fn border(host:&dyn Host,level:LevelRef,p:Pos)->bool{
        let Some([a,b,c,d])=level.world_border(host)else{return false;};
        let x=f64::from(p[0]);let z=f64::from(p[2]);x>=a&&z>=b&&x+1.<=c&&z+1.<=d
    }
    pub fn state(host:&dyn Host,material:Material)->Option<BlockState>{
        let states=host.block_states();
        let key=states.key(crate::materials::kind_id(material))?;
        let state=states.default_state(key).ok()?;
        (states.collision_is_full_block(state)==Some(true)&&states.has_block_entity(state)==Some(false)).then_some(state)
    }
    pub fn capture(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->Option<Anchor>{
        let level=e.level(host)?;
        if !mining::authorized(host,p,e,level)||!mining::local_rules(host,level)||!crate::body::registered(host,e){return None;}
        let pe=p.entity();let eye=pe.eye_position(host)?;let [yaw,pitch]=pe.rotation(host)?;
        let end=*crate::materials::rays(eye,f64::from(yaw),f64::from(pitch))?.get(12)?;
        let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,end,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(pe))else{return None;};
        if hit.miss||hit.inside||hit.world_border||super::super::dist(eye,hit.location)>4.5{return None;}
        let ground=hit.block;
        if (hit.location[1]-(f64::from(ground[1])+1.)).abs()>0.02||level.entity_ticking(host,ground)!=Some(true){return None;}
        let state=level.block_state(host,ground)?;
        if host.block_states().collision_is_full_block(state)!=Some(true){return None;}
        let origin=[ground[0],ground[1].checked_add(1)?,ground[2]];
        if !border(host,level,origin)||!super::super::block_is_air(host,level,origin){return None;}
        Some(Anchor{level,body:e.uuid(host)?,player:p,ground,state,origin})
    }
    impl Anchor{
        pub fn cane_target(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->Option<(LevelRef,Pos,BlockState)>{
            if !self.valid(host,p,e)||!crate::body::registered(host,e)||!self.level.in_place(host)
                ||e.level(host)!=Some(self.level)||e.on_ground(host)!=Some(true)||e.is_in_water(host)!=Some(false)
                ||self.level.entity_ticking(host,self.origin)!=Some(true)
                ||!super::super::block_is_air(host,self.level,self.origin){return None;}
            let soil=self.level.block(host,self.ground).and_then(|b|b.id(host))?;
            if !matches!(soil,"minecraft:dirt"|"minecraft:grass_block"|"minecraft:sand"|"minecraft:red_sand"|"minecraft:mud"){return None;}
            let states=host.block_states();
            let state=states.default_state(states.key("minecraft:sugar_cane")?).ok()?;
            if !matches!(self.level.can_survive(host,self.origin,state),Ok(true))||!matches!(self.level.is_unobstructed(host,self.origin,state),Ok(true)){return None;}
            if !face_visible(host,e,self.level,e.eye_position(host)?,self.origin,self.ground){return None;}
            Some((self.level,self.origin,state))
        }
        fn valid(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->bool{
            self.player==p&&e.uuid(host)==Some(self.body)&&mining::authorized(host,p,e,self.level)&&mining::local_rules(host,self.level)
                &&level_ground(host,self.level,self.ground,self.state)&&border(host,self.level,self.origin)
        }
    }
    fn level_ground(host:&dyn Host,level:LevelRef,p:Pos,s:BlockState)->bool{
        level.entity_ticking(host,p)==Some(true)&&level.block_state(host,p)==Some(s)
    }
    impl Mark{
        pub fn create(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,anchor:&Anchor,d:Design,now:u64)->Option<Self>{
            if !anchor.valid(host,p,e){return None;}
            let b=Blueprint::generate(d,anchor.body,anchor.origin)?;
            if b.blocks.keys().chain(b.clearance.iter()).any(|&p|!border(host,anchor.level,p)){return None;}
            Some(Self{anchor:Anchor{level:anchor.level,body:anchor.body,player:anchor.player,ground:anchor.ground,state:anchor.state,origin:anchor.origin},design:d,deadline:now.saturating_add(120_000)})
        }
        pub fn description(&self)->String{
            let [x,y,z]=self.anchor.origin;
            let count=Blueprint::generate(self.design,self.anchor.body,self.anchor.origin).map_or(0,|b|b.blocks.len());
            format!("Mira: Marquei a origem em {x}, {y}, {z}, avançando em +X e +Z. O projeto {}×{} usará {count} blocos de {}. Ainda não alterei o terreno. Diga @Mira, execute o projeto marcado, se aprovar. Para autorizar também extração visível fora do projeto, diga @Mira, execute o projeto marcado e extraia os materiais que faltarem.",self.design.width,self.design.depth,self.design.material.label())
        }
        pub fn valid(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,d:Design,now:u64)->bool{
            now<self.deadline&&d==self.design&&self.anchor.valid(host,p,e)
        }
    }
    fn full(host:&dyn Host,level:LevelRef,p:Pos)->bool{
        level.entity_ticking(host,p)==Some(true)&&level.block_state(host,p).is_some_and(|s|host.block_states().collision_is_full_block(s)==Some(true))
    }
    fn face_visible(host:&dyn Host,e:EntityRef,level:LevelRef,eye:[f64;3],target:Pos,support:Pos)->bool{
        let Some((face,inner))=construction::support_face(target,support)else{return false;};
        if !eye.iter().all(|x|x.is_finite())||super::super::dist(eye,face)>3.0||!full(host,level,support){return false;}
        let Ok(ClipOutcome::Hit(hit))=level.clip(host,eye,inner,ClipBlock::Outline,ClipFluid::Any,CollisionContext::Entity(e))else{return false;};
        !hit.miss&&!hit.inside&&!hit.world_border&&hit.block==support&&super::super::dist(hit.location,face)<0.04
    }
    pub fn valid_registry_placement(host:&dyn Host,e:EntityRef,level:LevelRef,at:Pos,s:BlockState)->bool{
        if !level.in_place(host)||e.level(host)!=Some(level)||e.on_ground(host)!=Some(true)
            ||!border(host,level,at)||level.entity_ticking(host,at)!=Some(true)
            ||!super::super::block_is_air(host,level,at)
            ||host.block_states().has_block_entity(s)!=Some(false)
            ||!matches!(level.can_survive(host,at,s),Ok(true))||!matches!(level.is_unobstructed(host,at,s),Ok(true)){return false;}
        let Some(eye)=e.eye_position(host)else{return false;};
        construction::neighbors(at).any(|support|face_visible(host,e,level,eye,at,support))
    }
    pub fn valid_placement(host:&dyn Host,e:EntityRef,level:LevelRef,a:Placement,s:BlockState)->bool{
        if !level.in_place(host)||e.level(host)!=Some(level)||e.on_ground(host)!=Some(true)||e.is_in_water(host)!=Some(false)
            ||!border(host,level,a.target)||level.entity_ticking(host,a.target)!=Some(true)
            ||!super::super::block_is_air(host,level,a.target)||state(host,a.material)!=Some(s)
            ||!matches!(level.can_survive(host,a.target,s),Ok(true))||!matches!(level.is_unobstructed(host,a.target,s),Ok(true)){return false;}
        e.eye_position(host).is_some_and(|eye|face_visible(host,e,level,eye,a.target,a.support))
    }
    impl Job{
        /// A single explicit placement, using the same verified executor as a
        /// blueprint. No autonomous material gathering or replacement.
        pub fn start_at(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,at:Pos,material:Material,now:u64)->Option<Self>{
            let level=e.level(host)?;
            let uuid=e.uuid(host)?;
            if !mining::authorized(host,p,e,level)||!mining::local_rules(host,level)||!crate::body::registered(host,e)
                ||!border(host,level,at)||level.entity_ticking(host,at)!=Some(true)
                ||!super::super::block_is_air(host,level,at)||super::super::dist(e.eye_position(host)?,center(at))>8.0{return None;}
            let mut blocks=BTreeMap::new();blocks.insert(at,construction::Target{material,phase:construction::Phase::Foundation});
            let blueprint=Blueprint{scope:uuid,blocks,clearance:BTreeSet::new()};
            let survey=construction::survey_cells(&blueprint);
            Some(Self{body:e,player:p,level,uuid,blueprint,project:Project::default(),material,
                survey,cursor:0,snapshot:Snapshot::default(),built:BTreeSet::new(),receipt:None,
                nav:navigation::Navigator::default(),deadline:now.saturating_add(60_000),preparation:None,supplied:false,paused:false,gather_allowed:false,gather_job:None,harvested:0})
        }
        pub fn start(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,mark:Mark,now:u64,gather_allowed:bool)->Option<Self>{
            if !mark.valid(host,p,e,mark.design,now)||!crate::body::registered(host,e){return None;}
            let uuid=mark.anchor.body;let level=mark.anchor.level;
            let blueprint=Blueprint::generate(mark.design,uuid,mark.anchor.origin)?;
            let survey=construction::survey_cells(&blueprint);
            if survey.len()>1400{return None;}
            Some(Self{body:e,player:p,level,uuid,blueprint,project:Project::default(),material:mark.design.material,
                survey,cursor:0,snapshot:Snapshot::default(),built:BTreeSet::new(),receipt:None,
                nav:navigation::Navigator::default(),deadline:now.saturating_add(600_000),preparation:None,supplied:false,paused:false,gather_allowed,gather_job:None,harvested:0})
        }
        pub fn status(&self)->String{
            let phase=if let Some(j)=&self.gather_job{j.status()}else if self.receipt.is_some(){"Verificando a última colocação.".into()}else if self.preparation.is_some(){"Verificando materiais fabricados.".into()}else if self.paused{"Pausada por segurança.".into()}else{"Verificando terreno, apoio, estoque e caminho.".into()};
            format!("Construção: {}/{} blocos colocados e confirmados. {phase} Extração anterior: {} blocos.",self.built.len(),self.blueprint.blocks.len(),self.harvested)
        }
        pub fn issued(&self)->bool{self.receipt.is_some()||self.preparation.is_some()||self.gather_job.as_ref().is_some_and(mining::Job::issued)}
        pub fn clear(&mut self,host:&mut dyn ServerHost){if let Some(j)=&mut self.gather_job{j.clear(host);}}
        pub fn expired(&self,now:u64)->bool{now>=self.deadline}
        /// Every blueprint block placed and confirmed; used only for learning from outcomes.
        pub fn completed(&self)->bool{!self.blueprint.blocks.is_empty()&&self.built.len()==self.blueprint.blocks.len()}
        fn finish(&self,why:&str)->Option<String>{Some(format!("Mira: {why} {} de {} blocos do projeto foram colocados e confirmados; {} blocos extraídos em lotes confirmados.",self.built.len(),self.blueprint.blocks.len(),self.harvested))}
        fn scan(&mut self,host:&dyn Host,tick:u64)->Result<bool,String>{
            if self.cursor==0{self.snapshot=Snapshot{scope:self.uuid,now:tick,safe:true,executor:true,..Snapshot::default()};}
            let expected_state=state(host,self.material).ok_or_else(||"O material deixou de ser um bloco simples suportado.".to_string())?;
            let end=(self.cursor+128).min(self.survey.len());
            for &p in &self.survey[self.cursor..end]{
                let required=self.blueprint.blocks.contains_key(&p)||self.blueprint.clearance.contains(&p);
                let state=if border(host,self.level,p)&&self.level.entity_ticking(host,p)==Some(true){self.level.block_state(host,p)}else{None};
                let Some(state)=state else{
                    if required{return Err(format!("A célula {:?} não está carregada ou está fora dos limites.",p));}
                    continue;
                };
                let facts=host.block_states();
                let air=facts.is_air(state)==Some(true);
                let own=self.built.contains(&p);
                let expected=state==expected_state&&facts.collision_is_full_block(state)==Some(true);
                if required&&((own&&!expected)||(!own&&!air)){return Err(format!("Encontrei uma alteração ou obstáculo em {:?}. Não vou sobrescrever.",p));}
                let cell=if air{Cell::Air}else if expected&&facts.collision_is_full_block(state)==Some(true){Cell::Block(self.material)}
                    else if facts.collision_is_full_block(state)==Some(true){Cell::Solid}else{Cell::Obstruction};
                self.snapshot.cells.insert(p,Observation{cell,tick,allowed:required,reachable:false});
            }
            self.cursor=end;
            self.snapshot.now=tick;
            Ok(end==self.survey.len())
        }
        fn outstanding(&self,at:[f64;3])->Vec<Pos>{
            let phase=self.blueprint.blocks.iter().filter(|(p,_)|!self.built.contains(*p)).map(|(_,t)|t.phase).min();
            let mut result:Vec<_>=self.blueprint.blocks.iter().filter(|(p,t)|!self.built.contains(*p)&&Some(t.phase)==phase).map(|(&p,_)|p).collect();
            result.sort_by(|a,b|super::super::dist(at,center(*a)).total_cmp(&super::super::dist(at,center(*b))));
            result
        }
        fn faces(&mut self,host:&dyn Host,actor:[f64;3],eye:[f64;3],s:BlockState){
            for p in self.outstanding(actor).into_iter().filter(|p|super::super::dist(eye,center(*p))<=3.9).take(64){
                if !matches!(self.level.is_unobstructed(host,p,s),Ok(true))||!matches!(self.level.can_survive(host,p,s),Ok(true)){continue;}
                for support in construction::neighbors(p){
                    if face_visible(host,self.body,self.level,eye,p,support){
                        self.snapshot.reachable_faces.insert((p,support));
                        if let Some(o)=self.snapshot.cells.get_mut(&p){o.reachable=true;}
                    }
                }
            }
        }
        fn waypoint(&mut self,host:&dyn Host,pos:[f64;3],eye:[f64;3],now:u64)->Option<navigation::Step>{
            let feet=foot(pos)?;let height=eye[1]-pos[1];if !(0.5..=2.5).contains(&height){return None;}
            let mut candidates=Vec::new();let mut seen=BTreeSet::new();let level=self.level;let body=self.body;
            for target in self.outstanding(pos).into_iter().take(8){
                let supports:Vec<_>=construction::neighbors(target).filter(|&p|full(host,level,p)).collect();
                if supports.is_empty(){continue;}
                for dy in [0,1,-1]{for dx in -2..=2{for dz in -2..=2{
                    let (Some(x),Some(y),Some(z))=(target[0].checked_add(dx),feet[1].checked_add(dy),target[2].checked_add(dz))else{continue;};
                    let at=[x,y,z];
                    if at==feet||(x==target[0]&&z==target[2]&&y<=target[1]&&i64::from(target[1])-i64::from(y)<=1)||!crate::perception::walk_cell(host,level,eye,at,Some(target)){continue;}
                    let from=[f64::from(x)+0.5,f64::from(y)+height,f64::from(z)+0.5];
                    if supports.iter().any(|&s|face_visible(host,body,level,from,target,s))&&seen.insert(at){
                        candidates.push((super::super::dist(pos,from),at));
                    }
                    if candidates.len()>=24{break;}
                }if candidates.len()>=24{break;}}if candidates.len()>=24{break;}}
                if candidates.len()>=24{break;}
            }
            candidates.sort_by(|a,b|a.0.total_cmp(&b.0));
            self.nav.visit(pos);
            let goals:Vec<_>=candidates.into_iter().map(|(_,at)|at).collect();
            self.nav.plan_to_any(pos,&goals,now,true,|a,b|crate::perception::walk_edge(host,level,eye,a,b,None))
        }
        pub fn tick(&mut self,host:&mut dyn ServerHost,pack:&Inventory,mob:MobRef,now:u64,safe:bool)->Option<String>{
            if let Some(mut job)=self.gather_job.take(){
                // One executor owns movement and inventory at a time. Never start
                // a new acquisition after an uncertain receipt, even if stock appears sufficient.
                if let Some(line)=job.tick(host,pack,mob,now,safe&&!self.expired(now)){
                    self.harvested=self.harvested.saturating_add(job.confirmed_blocks());
                    if !job.completed(){return self.finish(line.trim_start_matches("Mira: "));}
                    if safe{let _=mob.stop(host);}
                    self.cursor=0;self.nav=navigation::Navigator::default();
                }else{
                    if self.expired(now){
                        job.clear(host);self.harvested=self.harvested.saturating_add(job.confirmed_blocks());
                        return self.finish("O prazo do projeto expirou durante a extração; confira a última operação.");
                    }
                    self.gather_job=Some(job);return None;
                }
            }
            if let Some(receipt)=&self.preparation{
                match pack.verify_preparation(host,receipt,now){
                    None if !self.expired(now)=>return None,
                    Some(true)=>{self.preparation=None;self.cursor=0;}
                    _=>return self.finish("Não consegui confirmar os materiais preparados. Confira a mochila; não repetirei a operação."),
                }
            }
            if let Some((placement,receipt))=&self.receipt{
                match pack.verify_build(host,receipt){
                    None if !self.expired(now)=>return None,
                    Some(true)=>{
                        let Some(tick)=self.level.game_time(host).and_then(|t|u64::try_from(t).ok())else{return self.finish("O tempo do mundo não pôde ser verificado.");};
                        let mut s=Snapshot{scope:self.uuid,now:tick,..Snapshot::default()};
                        s.cells.insert(placement.target,Observation{cell:Cell::Block(placement.material),tick,allowed:true,reachable:true});
                        if !self.project.confirm(&s,self.uuid,Some(1)){return self.finish("O recibo não corresponde ao plano.");}
                        self.built.insert(placement.target);self.receipt=None;self.cursor=0;self.nav=navigation::Navigator::default();
                    }
                    _=>return self.finish("Não consegui confirmar a última colocação. Não vou repeti-la."),
                }
            }
            if self.expired(now)||self.body.uuid(host)!=Some(self.uuid)||self.body.level(host)!=Some(self.level)
                ||host.player(self.player.uuid())!=Some(self.player)||self.player.entity().level(host)!=Some(self.level)
                ||!mining::local_rules(host,self.level){return self.finish("Interrompi a construção por prazo, identidade ou autorização.");}
            if !safe{
                self.paused=true;self.cursor=0;self.nav=navigation::Navigator::default();
                return None;
            }
            self.paused=false;
            if !mining::authorized(host,self.player,self.body,self.level){return self.finish("As condições de trabalho ou a autorização mudaram.");}
            let Some(tick)=self.level.game_time(host).and_then(|t|u64::try_from(t).ok())else{return self.finish("Tempo do mundo indisponível.");};
            match self.scan(host,tick){Ok(false)=>return None,Err(line)=>return self.finish(&line),Ok(true)=>{}}
            let Some(pos)=self.body.position(host)else{return self.finish("Minha posição não pôde ser confirmada.");};
            let Some(actor)=foot(pos)else{return self.finish("Minha posição é inválida.");};
            let Some(eye)=self.body.eye_position(host)else{return self.finish("Minha visão não pôde ser confirmada.");};
            let Some(s)=state(host,self.material)else{return self.finish("O material deixou de ser um bloco simples suportado.");};
            self.snapshot.stock=pack.plain_stock(host,self.body,self.material).map(|n|BTreeMap::from([(self.material,n)]));
            self.faces(host,pos,eye,s);
            let next=self.project.next(&self.blueprint,&self.snapshot,actor);
            match next{
                Next::Place(a)=>{
                    if !valid_placement(host,self.body,self.level,a,s){self.cursor=0;return None;}
                    let _=mob.stop(host);let _=mob.look_at(host,center(a.target));
                    if !self.project.begin(&self.blueprint,&self.snapshot,actor,a){return self.finish("O plano mudou antes da colocação.");}
                    match pack.place_build(host,self.player,self.body,self.level,a,s){
                        Ok(receipt)=>{self.receipt=Some((a,receipt));crate::visual::cue(host,self.body,crate::animation::Gesture::Place);},
                        Err(line)=>return self.finish(&line),
                    }
                }
                Next::Approach=>{
                    let Some(step)=self.waypoint(host,pos,eye,now)else{return self.finish("Não encontrei caminho seguro para a próxima face de apoio.");};
                    if step.issue{
                        let [x,y,z]=step.cell;let at=[f64::from(x)+0.5,f64::from(y),f64::from(z)+0.5];
                        if mob.move_to_path(host,vec![PathNode::new(at)],0.85).is_ok(){self.nav.accepted(step.cell);}
                        else{self.nav.rejected(step.cell,now);if !self.nav.can_retry(){return self.finish("Esgotei as tentativas de navegação.");}}
                    }
                }
                Next::Need(kind,n)=>{
                    let _=mob.stop(host);
                    if self.supplied||!self.built.is_empty(){
                        return self.finish(&format!("O estoque mudou após a preparação ou início da obra; faltam {n} blocos. Não vou extraí-los novamente sem um novo pedido."));
                    }
                    let logs=if kind==Material::Oak{pack.plain_logs(host,self.body)}else{None};
                    let remaining=work::PROJECT_HARVEST_LIMIT.saturating_sub(self.harvested);
                    match work::supply(kind,n,logs,self.gather_allowed,remaining){
                        Supply::CraftPlanks(missing)=>{
                            match pack.prepare_build_stock(host,self.player,self.body,self.level,missing,now){
                                Ok(receipt)=>{self.preparation=Some(receipt);self.supplied=true;}
                                Err(line)=>return self.finish(&line),
                            }
                        }
                        Supply::Gather(raw,count)=>{
                            let protected=self.survey.iter().copied().collect();
                            let Some(job)=mining::Job::start_supply(host,self.player,self.body,raw,count,now,protected)else{
                                return self.finish("Não consegui iniciar a busca autorizada de materiais fora das células e apoios protegidos do projeto.");
                            };
                            self.gather_job=Some(job);
                        }
                        Supply::NoPermission(raw,count)=>return self.finish(&format!("Faltam {count} {}. A confirmação atual não autoriza extração adicional.",raw.label())),
                        Supply::Budget(raw,count)=>return self.finish(&format!("Faltam {count} {}; restam apenas {remaining} quebras autorizadas nesta obra.",raw.label())),
                        Supply::Unknown=>return self.finish("Não consegui confirmar o estoque de troncos comuns."),
                        Supply::Ready=>return self.finish("O plano e o estoque não concordam; não vou modificar o mundo."),
                    }
                },
                Next::StockUnknown=>return self.finish("Não consegui verificar os materiais."),
                Next::Unsupported=>return self.finish("Não encontrei apoio real para a próxima fase."),
                Next::Complete=>return self.finish("Projeto verificado."),
                Next::Conflict(p)|Next::Permission(p)|Next::Survey(p)=>return self.finish(&format!("Não consegui confirmar a célula {:?}.",p)),
                _=>return self.finish("O plano não permite outra colocação segura."),
            }
            self.cursor=0;None
        }
    }
}
pub use native::{Anchor,Mark,Job,capture,valid_placement,valid_registry_placement};

