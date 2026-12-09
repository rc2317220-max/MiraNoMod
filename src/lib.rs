#![allow(dead_code)]
mod brain;
mod experience;
mod knowledge;
mod reference_knowledge;
mod slot_knowledge;
mod dynamic_craft;
mod craft_request;
mod strategy;
mod cognition;
mod live_recipe;
mod visual;
mod dialogue;
mod language;
mod semantics;
mod voice;
mod voice_elevenlabs;
mod voice_client;
mod voice_settings;
mod manus;
mod manus_settings;
mod manus_perception;
mod manus_motion;
mod construction;
mod engineering;
mod engineering_host;
mod resources;
mod crafting_plan;
mod identity;
mod body;
mod survival;
mod defense;
mod alerts;
mod perception;
mod handover_contract;
mod handover;
mod materials;
mod survey;
mod spatial;
mod landmarks;
mod navigation;
mod pending;
mod work;
mod pickup;
mod mining;
mod building;
mod pack;
mod storage;
mod storage_contract;
mod routine;
mod animation;
mod metabolism;
use brain::{Mode,Intent,Threat,Request,Decision};
use mod_api::*;
use std::{collections::HashMap, sync::Mutex, ops::ControlFlow, time::{Duration, Instant}};

const KIND:&str="mira:mira";
const TOKEN:&str="mira:token";
const OWNER:&str="mira:owner/";
const STAY:&str="mira:stay";
const FOLLOW:&str="mira:follow";
#[derive(Default)]
struct Runtime {
    next_plan:i64,
    last_threat:Option<(u32,i64)>,
    pending:Option<(u32,u8,f32)>,
    pressure:brain::Pressure,
    contact:Option<(u32,u128)>,
    last_seen:Option<(u128,u64,[f64;3])>,
    travel:perception::Travel,
    routine:routine::Routine,
    energy_position:Option<[f64;3]>,
    identity:Option<identity::Identity>,
    commitment:Option<brain::Commitment>,
    plan_level:Option<LevelRef>,
    last_sample:Option<i64>,
    last_execution:Option<Intent>,
    last_danger:Option<survival::Danger>,
    alerts:alerts::Alerts,
    last_defense:Option<i64>,
    iron_repair:metabolism::IronRepair,
}
struct MiraMod {
    runtime:Mutex<HashMap<EntityRef,Runtime>>,
    dialogue_rate:Mutex<HashMap<u128,Instant>>,
    dialogue_pending:Mutex<pending::Queue<u128,PendingDialogue>>,
    clock:Instant,
    context:Mutex<language::Store<(PlayerRef,LevelRef,u128)>>,

    manus:Mutex<manus::Brain<(PlayerRef,LevelRef,u128)>>,
    manus_motion:Mutex<Option<manus_motion::Motion>>,
    voice_client:voice_client::ClientVoice,
    voice_settings:voice_settings::Settings,
    voice_serial:std::sync::atomic::AtomicU64,
    work:Mutex<Option<pickup::Pickup>>,
    mining:Mutex<Option<mining::Job>>,
    goal:Mutex<Option<cognition::Run>>,
    building:Mutex<Option<building::Job>>,
    build_mark:Mutex<Option<building::Mark>>,
    pack:pack::Inventory,
    learning:Mutex<Learning>,
}
/// Verified task outcomes, persisted per world and owner. Only finished jobs teach;
/// cancellations and lost bodies are not evidence.
#[derive(Default)]
struct Learning{journal:Option<(u128,bool,experience::Experience)>,started:[Option<(experience::Key,u64)>;3]}
const LEARN_MINE:usize=0;const LEARN_BUILD:usize=1;const LEARN_COLLECT:usize=2;
fn learned_tasks()->[(experience::Key,&'static str);4]{
    use experience::{Key,family};
    [(Key::task(family::MINE,"wood"),"Minerar troncos"),(Key::task(family::MINE,"stone"),"Minerar pedra"),
     (Key::task(family::BUILD,"blueprint"),"Construir projetos"),(Key::task(family::COLLECT,"offered_stack"),"Recolher pilhas oferecidas")]
}
fn mine_key(kind:work::MineKind)->experience::Key{
    experience::Key::task(experience::family::MINE,match kind{work::MineKind::Wood=>"wood",work::MineKind::Stone=>"stone",_=>kind.drop_id()})
}
struct PendingDialogue{
    player:PlayerRef,
    level:LevelRef,
    intent:dialogue::Intent,
    ticket:Option<handover::Ticket>,
    stock_offer:Option<pack::StockOffer>,
    anchor:Option<building::Anchor>,
    container:Option<storage::Anchor>,
}
impl Default for MiraMod{
    fn default()->Self{
        Self{runtime:Mutex::new(HashMap::new()),dialogue_rate:Mutex::new(HashMap::new()),
            dialogue_pending:Mutex::new(pending::Queue::new(32)),clock:Instant::now(),context:Mutex::new(language::Store::new()),work:Mutex::new(None),mining:Mutex::new(None),building:Mutex::new(None),build_mark:Mutex::new(None),pack:pack::Inventory::default(),learning:Mutex::new(Learning::default()),
            goal:Mutex::new(None),
            manus:Mutex::new(manus::Brain::default()),
            manus_motion:Mutex::new(None),
            voice_client:voice_client::ClientVoice::default(),
            voice_settings:voice_settings::Settings::default(),
            voice_serial:std::sync::atomic::AtomicU64::new(1)}
    }
}

fn is_mira(host:&dyn Host,e:EntityRef)->bool {
    e.kind(host).and_then(|k|k.id(host)).is_some_and(|n|n.as_str()==KIND)
}
fn is_player(host:&dyn Host,e:EntityRef)->bool {
    e.kind(host).and_then(|k|k.id(host)).is_some_and(|n|n.as_str()=="minecraft:player")
}
fn tag(host:&dyn Host,e:EntityRef,t:&str)->bool{
    e.tags(host).is_some_and(|tags|tags.contains(t))
}
fn owner(host:&dyn Host,e:EntityRef)->Option<u128>{
    let tags=e.tags(host)?;
    let mut found=None;
    for t in tags.iter_utf16(){
        let Ok(t)=String::from_utf16(t)else{continue;};
        if let Some(id)=t.strip_prefix(OWNER){
            let id=u128::from_str_radix(id,16).ok().filter(|v|*v!=0)?;
            if found.replace(id).is_some(){return None;}
        }
    }
    found
}
fn mode(host:&dyn Host,e:EntityRef)->Mode{
    if tag(host,e,STAY){Mode::Stay}else if tag(host,e,FOLLOW){Mode::Follow}else{Mode::Autonomous}
}
fn dist(a:[f64;3],b:[f64;3])->f64{
    a.iter().zip(b).map(|(x,y)|(x-y).powi(2)).sum::<f64>().sqrt()
}
fn reply(host:&mut dyn ServerHost,p:PlayerRef,line:&str){
    let _=p.tell(host,Text::literal(line));
}
/// Persist only the desired mode; the next tick applies movement after danger checks.
fn set_mode(host:&mut dyn ServerHost,e:EntityRef,m:Mode)->bool{
    let _=e.remove_tag(host,STAY);
    let _=e.remove_tag(host,FOLLOW);
    match m{Mode::Stay=>{let _=e.add_tag(host,STAY);},Mode::Follow=>{let _=e.add_tag(host,FOLLOW);},Mode::Autonomous=>{}}
    // Confirm both flags. A failed write is not a successful request.
    let Some(tags)=e.tags(host) else{return false;};
    tags.contains(STAY)==(m==Mode::Stay) && tags.contains(FOLLOW)==(m==Mode::Follow)
}
fn block_is_air(host:&dyn Host,level:LevelRef,pos:[i32;3])->bool{
    level.block(host,pos).and_then(|k|k.id(host)).is_some_and(|n|matches!(n,"minecraft:air"|"minecraft:cave_air"|"minecraft:void_air"))
}
/// Conservative full-block whitelist until the collision/shape adapter is integrated.
fn safe_ground(host:&dyn Host,level:LevelRef,pos:[i32;3])->bool{
    level.block(host,pos).and_then(|k|k.id(host)).is_some_and(|n|matches!(n,
        "minecraft:stone"|"minecraft:grass_block"|"minecraft:dirt"|"minecraft:cobblestone"|
        "minecraft:deepslate"|"minecraft:oak_planks"|"minecraft:spruce_planks"|
        "minecraft:birch_planks"|"minecraft:bricks"|"minecraft:stone_bricks"|"minecraft:andesite"|
        "minecraft:granite"|"minecraft:diorite"|"minecraft:sandstone"))
}
/// Initial dialogue supports only already-integrated modes on a nearby, owned
/// body. Unknown/ambiguous requests cannot execute physical skills.
fn handle_dialogue(agent:&MiraMod,host:&mut dyn ServerHost,p:PlayerRef,intent:dialogue::Intent,ticket:Option<&handover::Ticket>,stock_offer:Option<&pack::StockOffer>,anchor:Option<&building::Anchor>,container:Option<&storage::Anchor>)->String{
    use dialogue::Intent as D;
    if intent==D::Summon{
        if let Some(e)=body::registered_nearby(host,p,24.){
            agent.admit_body(host,e);
            if agent.has_work(e)||!agent.ready_for_work(host,e){return "Mira: Estou ocupada ou em perigo. Vou me estabilizar primeiro.".into();}
        }
        return body::first_wake(host,p).into();
    }
    let Some(e)=body::registered_nearby(host,p,6.) else {
        return body::dialogue_diagnostic(host,p).into();
    };
    if !agent.admit_body(host,e){return "Sistema Mira: identidade ainda não reconciliada.".into();}
    let Some(l)=host.living(e) else{return "Sistema Mira: corpo indisponível.".into();};
    match intent{
        D::Work(request)=>return agent.request_work(host,p,e,request),
        D::MarkBuild=>return agent.mark_build(host,p,e,anchor),
        D::ExecuteBuild|D::ExecuteBuildWithGather=>return agent.begin_build(host,p,e,intent==D::ExecuteBuildWithGather),
        D::Storage(request)=>{
            if !agent.ready_for_work(host,e)||agent.has_work(e){return "Mira: Preciso terminar minha tarefa e estar em segurança antes de acessar um recipiente.".into();}
            return agent.pack.storage_request(host,p,e,request,container,agent.clock_ms());
        },
        D::Pack(materials::PackRequest::IronRepair)=>{
            if !agent.ready_for_work(host,e)||agent.has_work(e){return "Mira: Preciso terminar minha tarefa e estar em segurança antes de me reparar.".into();}
            if !agent.pack.has_plain_iron(host,e){return "Mira: Não tenho uma barra de ferro comum na mochila para o reparo.".into();}
            let (Some(h),Some(max),Some(tick))=(l.health(host),l.max_health(host),e.level(host).and_then(|lv|lv.game_time(host)).and_then(|t|u64::try_from(t).ok()))else{
                return "Mira: Não consegui confirmar minha vida e o tempo do mundo.".into();
            };
            let mut rt=agent.runtime.lock().unwrap_or_else(|e|e.into_inner());
            let Some(r)=rt.get_mut(&e)else{return "Mira: Estado do corpo indisponível.".into();};
            return match r.iron_repair.start(tick,h,max,true){
                Ok(())=>"Mira: Vou iniciar o reparo com uma barra de ferro (até 4 HP restaurados). Se surgir perigo ou nova tarefa, interrompo sem consumir o ferro.".into(),
                Err(msg)=>format!("Mira: {msg}"),
            };
        },
        D::DynamicCraft(request)=>{
            if !agent.ready_for_work(host,e)||agent.has_work(e){return "Mira: Preciso terminar minha tarefa e estar em segurança antes de fabricar.".into();}
            return agent.pack.dynamic_craft(host,p,e,&request,agent.clock_ms());
        },
        D::Pack(request)=>{
            if request!=materials::PackRequest::Status&&(!agent.ready_for_work(host,e)||agent.has_work(e)){return "Mira: Preciso terminar minha tarefa e estar em segurança antes de mover itens da mochila.".into();}
            return agent.pack.request(host,p,e,request,stock_offer,agent.clock_ms());
        },
        D::Refuse(kind)=>return match kind{
            dialogue::Refusal::SelfHarm=>"Mira: Não vou entrar na lava nem me ferir de propósito. Posso ajudar a contornar ou bloquear o perigo.".into(),
            dialogue::Refusal::AttackEntity=>"Mira: Não ataco jogadores, aldeões ou pacíficos sem autodefesa legítima e regras válidas.".into(),
            dialogue::Refusal::DestroyOrLoot=>"Mira: Não vou saquear baús nem destruir estruturas.".into(),
            dialogue::Refusal::ExcessiveDemand=>"Mira: Essa quantidade foge de uma tarefa realista. Posso minerar pequenos lotes visíveis por vez ou planejar uma etapa menor.".into(),
        },
        D::Attention=>return "Mira: Estou aqui. De que você precisa?".into(),
        D::Greeting=>return "Mira: Olá! Como posso ajudar?".into(),
        D::ReceiveTool|D::ReturnTool|D::Transfer(_)=>{
            if !agent.ready_for_work(host,e){return "Mira: Preciso me estabilizar antes de transferir itens.".into();}
            if agent.has_work(e){return "Mira: Termine ou cancele minha tarefa antes de transferir itens.".into();}
            return match ticket{
            Some(t)=>handover::move_tool(host,p,e,t),
            None=>"Mira: Não consegui verificar os itens no momento do pedido.".into(),
            };
        },
        D::Survey(goal)|D::Recall(goal)=>{
            agent.with_context(host,p,e,|c|c.resource(goal));
            return if matches!(intent,D::Survey(_)){survey::observe(host,e,goal)}else{survey::recall(host,e,goal)};
        },
        D::Landmark(request)=>return handle_landmark(host,p,e,request),
        D::FarmPlan(kind)=>return engineering_host::advise(host,e,kind,&agent.pack),
        D::PlantCane=>{
            if agent.has_work(e)||!agent.ready_for_work(host,e){return "Mira: Preciso estar em segurança e sem outra tarefa física.".into();}
            let Some(anchor)=anchor else{return "Mira: Olhe para o topo de um bloco de solo junto à água.".into();};
            return agent.pack.plant_cane(host,p,e,anchor,agent.clock_ms());
        },
        D::Build(design)=>{
            agent.with_context(host,p,e,|c|c.remember(design));
            return project_summary(agent,host,e,design);
        },
        D::Language(request)=>{
            use language::{Outcome as O,Query as Q};
            let Some(outcome)=agent.with_context(host,p,e,|c|c.apply(request)) else{return "Mira: Não consegui confirmar nosso contexto.".into();};
            let query=|q:Q,host:&mut dyn ServerHost|->String{
                let intent=match q{Q::Status=>D::Status,Q::Survey(s)=>D::Survey(s),Q::Recall(s)=>D::Recall(s),Q::Project=>D::Language(language::Request::Review),Q::Task=>D::Work(work::Request::Status)};
                handle_dialogue(agent,host,p,intent,None,None,None,None)
            };
            return match outcome{
                O::Ready(d)=>project_summary(agent,host,e,d),
                O::Compare(a,b)=>{
                    let counts=|d|construction::Blueprint::generate(d,1,[0;3]).map(|p|p.blocks.len()).unwrap_or(0);
                    let (x,y)=(counts(a),counts(b));
                    format!("Mira: O projeto atual usa {x} blocos de {}; a alternativa {} por {} usa {y} de {}. Diferença: {:+} blocos. Não alterei o projeto atual.",a.material.label(),b.width,b.depth,b.material.label(),y as i64-x as i64)
                },
                O::Advice(d)=>{
                    let a=agent.pack.total_stock(host,e,construction::Material::Oak);
                    let b=agent.pack.total_stock(host,e,construction::Material::Cobble);
                    format!("Mira: {}",language::advice(d,a,b).unwrap_or_else(||"Não consegui comparar os materiais.".into()))
                },
                O::Fit(d,hypothetical)=>{
                    let stock=hypothetical.or_else(||agent.pack.total_stock(host,e,d.material));
                    let Some(budget)=stock else{return "Mira: Não consegui confirmar a quantidade disponível.".into();};
                    let Some(next)=language::fit(d,budget) else{return format!("Mira: Com {budget} blocos não consigo manter essa forma. O mínimo é {}. Posso sugerir outra estrutura, mas não alterei o projeto.",language::min_cost(d.shape));};
                    if agent.with_context(host,p,e,|c|c.remember(next)).is_none(){return "Mira: O contexto mudou; não alterei o projeto.".into();}
                    let qualifier=if hypothetical.is_some(){"orçamento hipotético"}else{"estoque físico confirmado"};
                    format!("Mira: Ajustei apenas o rascunho para o {qualifier} de {budget} blocos. {}",project_summary(agent,host,e,next).trim_start_matches("Mira: "))
                },
                O::NeedMaterial=>"Mira: De qual material? Posso planejar com tábuas de carvalho ou pedregulho.".into(),
                O::NeedSize(shape)|O::InvalidSize(shape)=>format!("Mira: Preciso de dimensões válidas para esse projeto. {} Diga, por exemplo, @Mira, sete por cinco (ou 7 por 3 para muro).",match shape{construction::Shape::Shelter=>"Cada lado entre 5 e 12 blocos.",construction::Shape::Wall=>"Comprimento entre 1 e 12, altura entre 1 e 4.",construction::Shape::Platform=>"Cada lado entre 1 e 12."}),
                O::NoProject=>"Mira: Não tenho um projeto nesta conversa. Que estrutura você quer planejar?".into(),
                O::Forgot=>"Mira: Descartei o rascunho desta conversa, sem modificar o mundo.".into(),
                O::Resource(q)=>query(q,host),
                O::NoResource=>"Mira: De qual recurso você está falando, madeira ou pedra?".into(),
                O::Capabilities=>"Mira: Nesta revisão posso interpretar modos de movimento, consultar meu estado, planejar casas, muros e plataformas, observar e lembrar madeira e pedra, guardar e consultar lugares nomeados com persistência, tentar transferir ou recolher materiais oferecidos e usar a mochila experimental. Também posso tentar fabricar tábuas, gravetos e bancadas, e ferramentas de madeira e pedra perto de uma bancada real. Posso tentar equipá-las pela mochila e preparar um kit ou uma picareta fabricando ingredientes intermediários. A mineração experimental de carvalho e pedra em mundo local pode preparar ferramentas próprias. A construção exige marcar o terreno e confirmar o projeto; uma confirmação separada pode autorizar a extração de materiais visíveis fora da área protegida. Tudo depende de estoque, segurança e verificação real. A voz no Android ainda não está disponível.".into(),
                O::Batch(queries)=>{
                    let mut lines=Vec::new();
                    for q in queries.into_iter().flatten(){let line=query(q,host);lines.push(line.strip_prefix("Mira: ").unwrap_or(&line).to_owned());}
                    format!("Mira: {}",lines.join("\n"))
                },
            };
        },
        D::Experience=>return agent.experience_report(host,p.uuid()),
        D::Suggest(phrase)=>return format!("Mira: Acho que você quis dizer \u{201c}@Mira, {phrase}\u{201d}. Como isso muda o mundo, preciso que você escreva exatamente assim para eu agir."),
        D::Clarify=>return "Mira: Ainda não consigo interpretar esse pedido com segurança. Pode reformular?".into(),
        D::Status=>{
            let health=l.health(host);
            let max=l.max_health(host);
            let state=match mode(host,e){Mode::Stay=>"permanecer",Mode::Follow=>"acompanhar",Mode::Autonomous=>"autônomo"};
            return match (health,max){
                (Some(h),Some(m)) if h.is_finite()&&m.is_finite()&&m>0. =>
                    {
                        let physical=perception::observe(host,e,l).map(|(o,s)|{
                            let air=o.air.unwrap_or(0);
                            let danger=match s.danger(o.health_fraction(),false){
                                survival::Danger::Drowning=>"estou com pouco ar",
                                survival::Danger::Lava=>"estou na lava",
                                survival::Danger::Fire=>"estou em chamas",
                                survival::Danger::Fall=>"estou em queda perigosa",
                                survival::Danger::CriticalHealth=>"estou ferida gravemente",
                                _=>"não detectei emergência física imediata",
                            };
                            format!("Ar: {air} ticks; {danger}.")
                        }).unwrap_or_else(||"Não consegui verificar meu ambiente.".into());
                        let activity=agent.runtime.lock().unwrap_or_else(|e|e.into_inner()).get(&e)
                            .and_then(|r|r.routine.activity()).map(|a|format!(" Estou {}.",a.label())).unwrap_or_default();
                        let nutrition=agent.pack.energy(host,e).map(|v|format!(" Energia: {}/20.",v.bars())).unwrap_or_else(||" Energia indisponível.".into());
                        format!("Mira: Estou com {h:.1}/{m:.1} de vida. {physical}{nutrition} Meu objetivo de movimento é {state}.{activity}")
                    },
                _=>format!("Mira: Não consegui consultar minha vida. Meu objetivo de movimento é {state}."),
            };
        },
        _=>{}
    }
    let req=match intent{D::Follow=>Request::Follow,D::Stay=>Request::Stay,D::Autonomous=>Request::Free,_=>unreachable!()};
    let Some((o,_))=perception::observe(host,e,l) else{return "Mira: Não consegui verificar se estou em segurança.".into();};
    if !agent.ready_for_work(host,e){return "Mira: Preciso estabilizar minha situação antes de mudar meu objetivo de movimento.".into();}
    match brain::decide_request(req,true,&o){
        Decision::Accept(m)=>{
            if agent.work_issued(e)||agent.pack.pending_for(e){return "Mira: Preciso confirmar a operação atual antes de mudar meu objetivo de movimento.".into();}
            if !set_mode(host,e,m){return "Mira: Não consegui registrar essa mudança com segurança.".into();}
            agent.cancel_work(host,e);
            match m{
                Mode::Stay=>"Mira: Vou ficar por aqui, enquanto for seguro.",
                Mode::Follow=>"Mira: Vou tentar acompanhá-lo quando for seguro.",
                Mode::Autonomous=>"Mira: Vou explorar, observar e descansar por conta própria, sem abandonar minha segurança.",
            }.into()
        },
        Decision::Refuse(s)=>format!("Mira: {s}"),
        Decision::Adapt(_)=>"Mira: Preciso cuidar da minha segurança primeiro.".into(),
    }
}
fn handle_landmark(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,req:landmarks::Request)->String{
    let Some(id)=body::registered_identity(host,e) else{return "Mira: Não consegui confirmar minha identidade registrada.".into();};
    let Some(world)=host.world_dir() else{return "Mira: Diretório do mundo indisponível.".into();};
    let Some(level)=p.entity().level(host).filter(|l|l.in_place(host)) else{return "Mira: Mundo indisponível.".into();};
    let Some(dim)=level.dimension().id(host).map(|s|s.to_owned()) else{return "Mira: Não consegui confirmar a dimensão.".into();};
    let Some(tick)=level.game_time(host).and_then(|t|u64::try_from(t).ok()) else{return "Mira: Relógio do mundo indisponível.".into();};
    let Ok((mut mem,used_bak))=landmarks::PlaceMemory::load_with_backup(&world,id.owner) else{
        return "Mira: Minha memória de lugares não pôde ser lida com segurança; não vou sobrescrever o arquivo existente.".into();
    };
    let bak_note=if used_bak{" (Atenção: o arquivo principal falhou na leitura; carreguei o backup somente para leitura.)"}else{""};
    match req{
        landmarks::Request::Remember{name,overwrite}=>{
            let Some(raw_pos)=p.entity().position(host).filter(|v|v.iter().all(|x|x.is_finite()&&*x>=f64::from(i32::MIN)&&*x<=f64::from(i32::MAX))) else{
                return "Mira: Não consegui confirmar sua posição atual.".into();
            };
            let pos=raw_pos.map(|x|x.floor() as i32);
            let origin=if e.level(host)==Some(level)&&e.position(host).is_some_and(|m|dist(m,raw_pos)<=10.){
                landmarks::Origin::Observed
            }else{
                landmarks::Origin::PlayerClaim
            };
            match mem.remember(&name,&dim,pos,origin,p.uuid(),tick,tick,landmarks::Access::Shared,"",overwrite){
                landmarks::RememberOutcome::Saved|landmarks::RememberOutcome::Updated=>{
                    if mem.save(&world).is_err(){return "Mira: Não consegui gravar a memória de lugares sem risco aos dados existentes.".into();}
                    let [x,y,z]=pos;
                    format!("Mira: Registrei '{name}' em {x}, {y}, {z} ({dim}) como {}.{bak_note}",origin.label())
                }
                landmarks::RememberOutcome::Conflict(old)=>{
                    let [x,y,z]=old.pos;
                    format!("Mira: Já existe um lugar salvo como '{}' em {x}, {y}, {z} ({}). Se quiser substituir, diga @Mira, atualize o lugar {} para cá.{bak_note}",old.name,old.dim,old.name)
                }
                landmarks::RememberOutcome::Full=>"Mira: Minha memória de lugares atingiu o limite de 128 registros.".into(),
                landmarks::RememberOutcome::Denied=>"Mira: Você não tem permissão para alterar esse lugar salvo.".into(),
                landmarks::RememberOutcome::Invalid=>"Mira: Nome, dimensão ou coordenadas inválidas para salvar esse lugar.".into(),
            }
        }
        landmarks::Request::Recall(name)=>{
            if let Some(place)=mem.get(&name,p.uuid()){
                let [x,y,z]=place.pos;
                format!("Mira: '{}' está em {x}, {y}, {z} ({}). Origem: {}; confiança: {}; acesso: {}.{bak_note}",place.name,place.dim,place.origin.label(),place.confidence.label(),place.access.label())
            }else{
                format!("Mira: Não tenho nenhum lugar salvo como '{name}' disponível para você.{bak_note}")
            }
        }
        landmarks::Request::List=>{
            let places=mem.list(p.uuid());
            if places.is_empty(){return format!("Mira: Ainda não tenho lugares salvos disponíveis para você.{bak_note}");}
            let total=places.len();
            let shown:Vec<String>=places.into_iter().take(10).map(|pl|format!("{} ({}, {}, {} em {})",pl.name,pl.pos[0],pl.pos[1],pl.pos[2],pl.dim)).collect();
            format!("Mira: Lugares salvos ({total}): {}.{bak_note}",shown.join("; "))
        }
        landmarks::Request::Rename{old,new}=>{
            match mem.rename(&old,&new,p.uuid()){
                Ok(())=>if mem.save(&world).is_err(){"Mira: Não consegui gravar a renomeação sem risco aos dados.".into()}else{format!("Mira: Renomeei '{old}' para '{new}'.")},
                Err(landmarks::MutateError::NotFound)=>format!("Mira: Não encontrei o lugar '{old}'."),
                Err(landmarks::MutateError::Denied)=>"Mira: Você não tem permissão para renomear esse lugar.".into(),
                Err(landmarks::MutateError::DuplicateTarget)=>format!("Mira: Já existe um lugar salvo como '{new}'."),
                Err(landmarks::MutateError::InvalidName)=>"Mira: Nome inválido para o lugar.".into(),
            }
        }
        landmarks::Request::Forget(name)=>{
            match mem.forget(&name,p.uuid()){
                Ok(removed)=>if mem.save(&world).is_err(){"Mira: Não consegui gravar a remoção sem risco aos dados.".into()}else{format!("Mira: Esqueci o lugar '{}'.",removed.name)},
                Err(landmarks::MutateError::NotFound)=>format!("Mira: Não encontrei o lugar '{name}'."),
                Err(landmarks::MutateError::Denied)=>"Mira: Você não tem permissão para apagar esse lugar.".into(),
                Err(_)=>"Mira: Nome inválido para remover.".into(),
            }
        }
        landmarks::Request::SetAccess{name,access}=>{
            match mem.set_access(&name,access,p.uuid()){
                Ok(())=>if mem.save(&world).is_err(){"Mira: Não consegui gravar a permissão sem risco aos dados.".into()}else{format!("Mira: Defini o acesso de '{name}' como {}.",access.label())},
                Err(landmarks::MutateError::NotFound)=>format!("Mira: Não encontrei o lugar '{name}'."),
                Err(landmarks::MutateError::Denied)=>"Mira: Você não tem permissão para mudar o acesso desse lugar.".into(),
                Err(_)=>"Mira: Nome inválido para o lugar.".into(),
            }
        }
    }
}
fn project_summary(agent:&MiraMod,host:&mut dyn ServerHost,e:EntityRef,d:construction::Design)->String{
    let stock=agent.pack.total_stock(host,e,d.material);
    let Some(mut summary)=language::estimate(d,stock)else{return "Mira: Não consegui calcular esse projeto.".into();};
    if d.material==construction::Material::Oak{
        if let (Some(stock),Some(logs),Some(b))=(stock,agent.pack.plain_logs(host,e),construction::Blueprint::generate(d,1,[0;3])){
            let need=(b.blocks.len() as u32).saturating_sub(stock).div_ceil(4);
            summary.push_str(&format!(" Tenho {logs} troncos comuns na mochila; faltam {} troncos para suprir o déficit de tábuas, sem outras receitas.",need.saturating_sub(logs)));
        }
    }
    format!("Mira: {summary}")
}
fn tune_mob(host:&mut dyn ServerHost,e:EntityRef) {
    if let Some(m)=host.mob(e){
        // Remove inherited aggressive/default movement goals. Custom locomotion
        // uses the native navigation service, not direct position writes.
        if let Some(goals)=m.goals(host){for g in goals{let _=m.remove_goal(host,g.id);}}
        if let Some(goals)=m.target_goals(host){for g in goals{let _=m.remove_target_goal(host,g.id);}}
        let _=m.set_target(host,None);
        let _=m.set_persistence_required(host);
        let _=m.set_baby(host,false);
        let _=m.set_can_float(host,true);
        let _=m.set_can_open_doors(host,true);
        let _=m.set_can_pass_doors(host,true);
        // Don't collect loot until the ownership-aware inventory executor exists.
        let _=m.set_can_pick_up_loot(host,false);
        let _=m.add_goal(host,0,&GoalSpec::Float);
    }
    let _=e.set_custom_name(host,Some(Text::literal("Mira")));
}
impl MiraMod {
    fn cloud_decision(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,d:&manus::Decision)->String{
        use dialogue::Intent as D;
        if d.action=="say"{
            return if d.speech.trim().is_empty(){"Mira: Não recebi uma resposta utilizável.".into()}else{format!("Mira: {}",d.speech.trim())};
        }
        if body::registered_nearby(host,p,6.)!=Some(e){return "Mira: Preciso estar mais perto de você para executar esta ação.".into();}
        let intent=match d.action.as_str(){
            "follow"=>Some(D::Follow),"stay"=>Some(D::Stay),"autonomous"=>Some(D::Autonomous),
            "status"=>Some(D::Status),"inventory"=>Some(D::Pack(materials::PackRequest::Status)),"experience"=>Some(D::Experience),
            "cancel"=>Some(D::Work(work::Request::Cancel)),
            "observe"=>return format!("Observação real: {}",self.cloud_context(host,p,e)),
            "move_to"=>{
                if self.has_work(e)||!self.ready_for_work(host,e){return "Movimento indisponível: tarefa ativa ou perigo.".into();}
                let Some(target)=manus_motion::target(&d.item)else{return "Coordenadas inválidas.".into();};
                let Some(job)=manus_motion::Motion::start(host,p,e,target,self.clock_ms())else{return "Destino não confirmado como acessível dentro do alcance observado.".into();};
                if !set_mode(host,e,Mode::Stay){return "Não confirmei o modo de movimento.".into();}
                *self.manus_motion.lock().unwrap_or_else(|e|e.into_inner())=Some(job);
                return format!("Movimento iniciado para {target:?}; aguarde confirmação.");
            },
            "look_at"=>{
                if self.has_work(e)||!self.ready_for_work(host,e){return "Olhar indisponível: tarefa ativa ou perigo.".into();}
                let Some(target)=manus_motion::target(&d.item)else{return "Coordenadas inválidas.".into();};
                let point=target.map(|n|f64::from(n)+0.5);
                if !e.eye_position(host).is_some_and(|pos|dist(pos,point)<=12.){return "Alvo fora do alcance.".into();}
                let Some(mob)=host.mob(e)else{return "Corpo indisponível.".into();};
                if !set_mode(host,e,Mode::Stay){return "Não confirmei o modo de movimento.".into();}
                let _=mob.look_at(host,point);return "Rotação solicitada; a próxima observação mostrará o resultado.".into();
            },
            "store"=>Some(D::Pack(materials::PackRequest::Store)),
            "stow"=>Some(D::Pack(materials::PackRequest::StowTool)),
            "equip"=>materials::CraftProduct::ALL.into_iter().find(|k|k.output_id()==d.item.as_str()&&k.station()).map(|k|D::Pack(materials::PackRequest::Equip(k))),
            "survey"=>match d.item.as_str(){"minecraft:oak_log"=>Some(D::Survey(materials::Search::Wood)),"minecraft:cobblestone"=>Some(D::Survey(materials::Search::Stone)),_=>None},
            "break_block"=>{
                if self.has_work(e)||!self.ready_for_work(host,e){return "Quebra indisponível: tarefa ativa ou perigo.".into();}
                let Some(at)=manus_motion::target(&d.item)else{return "Coordenadas inválidas.".into();};
                let Some(job)=mining::Job::start_at(host,p,e,at,self.clock_ms())else{return "Alvo exato não confirmado: precisa ser visível, suportado e autorizado.".into();};
                *self.mining.lock().unwrap_or_else(|e|e.into_inner())=Some(job);
                return format!("Quebra iniciada em {at:?}; aguarde confirmação.");
            },
            "place_block"=>{
                if self.has_work(e)||!self.ready_for_work(host,e){return "Colocação indisponível: tarefa ativa ou perigo.".into();}
                let Some((id,coords))=d.item.split_once('@')else{return "Use id_do_bloco@x,y,z.".into();};
                let material=match id{"minecraft:oak_planks"=>construction::Material::Oak,"minecraft:cobblestone"=>construction::Material::Cobble,_=>return "Material de colocação ainda não suportado pelo executor.".into()};
                let Some(at)=manus_motion::target(coords)else{return "Coordenadas inválidas.".into();};
                let Some(job)=building::Job::start_at(host,p,e,at,material,self.clock_ms())else{return "Não confirmei uma célula vazia e acessível para colocar o bloco.".into();};
                *self.building.lock().unwrap_or_else(|e|e.into_inner())=Some(job);
                return format!("Colocação iniciada em {at:?}; aguarde confirmação.");
            },
            "mine" if (1..=16).contains(&d.count)=>knowledge::by_name(&d.item).map(|k|D::Work(work::Request::Mine(k,d.count))),
            "acquire" if (1..=64).contains(&d.count)=>{
                if let Some(item)=cognition::known_id(&d.item){Some(D::Work(work::Request::Acquire(cognition::Goal{item,count:d.count})))}
                else{cognition::LiveGoal::new(&d.item,d.count).map(|g|D::Work(work::Request::AcquireLive(g)))}
            },
            "deliver" if (1..=64).contains(&d.count)=>{
                if d.item=="minecraft:dirt"{Some(D::Pack(materials::PackRequest::DeliverFarm(materials::FarmItem::Dirt,d.count)))}
                else if let Some(k)=knowledge::by_name(&d.item){Some(D::Pack(materials::PackRequest::DeliverKnown(k,d.count)))}
                else if d.item=="minecraft:oak_planks"{Some(D::Pack(materials::PackRequest::Deliver(construction::Material::Oak,d.count)))}
                else{materials::CraftProduct::ALL.into_iter().find(|k|k.output_id()==d.item.as_str()).map(|k|D::Pack(materials::PackRequest::DeliverCrafted(k,d.count)))}
            },
            "craft"=>craft_request::parse(&format!("fabrique {} {}",d.count,d.item)).map(D::DynamicCraft),
            "collect"=>{
                if self.has_work(e)||!self.ready_for_work(host,e)||self.pack.pending_for(e){return "Mira: Estou ocupada ou não estou em condições de recolher os itens.".into();}
                let Some(job)=pickup::Pickup::start_id(host,p,e,&d.item,self.clock_ms())else{return "Mira: Não encontrei uma pilha sua disponível para recolher, ou minha mão secundária não tem espaço compatível.".into();};
                let mut w=self.work.lock().unwrap_or_else(|e|e.into_inner());
                if w.is_some(){return "Mira: Já tenho uma coleta ativa.".into();}
                *w=Some(job);drop(w);self.learn_start(LEARN_COLLECT,learned_tasks()[3].0);
                return "Mira: Vou buscar os itens que você deixou no chão.".into();
            },
            _=>None
        };
        match intent{
            Some(i)=>handle_dialogue(self,host,p,i,None,None,None,None),
            None=>"Mira: O Manus selecionou uma ação que meu corpo ainda não consegue executar.".into()
        }
    }
    fn cloud_context(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef)->String{
        let health=host.living(e).and_then(|l|l.health(host));
        let pos=e.position(host);let player_pos=p.entity().position(host);
        let movement=match mode(host,e){Mode::Stay=>"stay",Mode::Follow=>"follow",Mode::Autonomous=>"autonomous"};
        let inventory=self.pack.goal_stock(host,e);
        let energy=self.pack.energy(host,e).map(|n|n.bars());
        let safe=self.ready_for_work(host,e);
        let scene=manus_perception::snapshot(host,e);
        format!("Vida: {health:?}; energia: {energy:?}; posição Mira: {pos:?}; posição jogador: {player_pos:?}; modo: {movement}; mochila: {inventory:?}; condições seguras: {safe}; tarefa ativa: {}; percepção: {scene}",self.has_work(e))
    }
    fn cloud_feedback(&self,line:&str){
        self.manus.lock().unwrap_or_else(|e|e.into_inner()).record(line);
    }
    fn cloud_poll(&self,host:&mut dyn ServerHost,level:LevelRef){
        let result=self.manus.lock().unwrap_or_else(|e|e.into_inner()).poll(|scope|scope.1==level);
        if let Some((scope,result))=result{
            let (p,_,uuid)=scope;
            if host.player(p.uuid())!=Some(p)||p.entity().level(host)!=Some(level)||!body::private_world_owner(host,p){return;}
            let Some(e)=body::registered_nearby(host,p,24.)else{return;};
            if e.uuid(host)!=Some(uuid){return;}
            match result{
                Ok(d)=>{
                    let line=self.cloud_decision(host,p,e,&d);
                    self.cloud_feedback(&line);
                    if d.action=="say"{self.private_reply(host,p,e,&line,voice::Tone::Normal);}
                    else{
                        reply(host,p,&line);
                        if !d.speech.trim().is_empty(){self.private_reply(host,p,e,&format!("Mira: {}",d.speech.trim()),voice::Tone::Normal);}
                    }
                    if !self.manus.lock().unwrap_or_else(|e|e.into_inner()).schedule(scope,&d){reply(host,p,"Mira: Pausei a sequência de decisões; podemos retomar o objetivo.");}
                },
                Err(msg)=>reply(host,p,&format!("Mira: {msg}"))
            }
        }
        // No remote polling per game tick. Only a completed/idle executor can
        // request another deliberate decision for an existing authorized goal.
        let scope=self.manus.lock().unwrap_or_else(|e|e.into_inner()).continuation_scope();
        let Some(scope)=scope else{return;};let (p,l,uuid)=scope;
        if l!=level{return;}
        if host.player(p.uuid())!=Some(p)||p.entity().level(host)!=Some(level)||!body::private_world_owner(host,p){
            self.manus.lock().unwrap_or_else(|e|e.into_inner()).cancel();return;
        }
        let Some(e)=body::registered_nearby(host,p,24.)else{self.manus.lock().unwrap_or_else(|e|e.into_inner()).cancel();return;};
        if e.uuid(host)!=Some(uuid){self.manus.lock().unwrap_or_else(|e|e.into_inner()).cancel();return;}
        if self.has_work(e)||!self.ready_for_work(host,e){return;}
        let cfg=host.world_dir().and_then(|world|manus::Config::load(&world).ok().flatten());
        let Some(cfg)=cfg else{self.manus.lock().unwrap_or_else(|e|e.into_inner()).cancel();return;};
        let context=self.cloud_context(host,p,e);
        if let Err(msg)=self.manus.lock().unwrap_or_else(|e|e.into_inner()).continue_goal(scope,cfg,context){reply(host,p,&format!("Mira: {msg}"));}
    }
    fn admit_body(&self,host:&mut dyn ServerHost,e:EntityRef)->bool{
        let Some(id)=body::registered_identity(host,e)else{return false;};
        let mut guard=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        let rt=guard.entry(e).or_default();
        if rt.identity.is_some_and(|old|old!=id){*rt=Runtime::default();}
        rt.identity=Some(id);
        true
    }
    fn private_reply(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,line:&str,tone:voice::Tone){
        reply(host,p,line);

        if body::registered(host,e){
            let serial=self.voice_serial.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            voice_client::send(host,p,e,serial,line,tone);
        }

    }
    fn with_context<R>(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,f:impl FnOnce(&mut language::Context)->R)->Option<R>{
        let id=body::registered_identity(host,e)?;
        let level=e.level(host)?;
        if id.owner!=p.uuid()||p.entity().level(host)!=Some(level){return None;}
        let key=(p,level,id.body);
        let mut ctx=self.context.lock().unwrap_or_else(|e|e.into_inner());
        ctx.retain(|k|k.0.uuid()!=p.uuid()||*k==key);
        Some(ctx.with(key,self.clock_ms(),f))
    }
    fn ready_for_work(&self,host:&dyn Host,e:EntityRef)->bool{
        let Some(level)=e.level(host).filter(|l|l.in_place(host))else{return false;};
        let Some(l)=host.living(e)else{return false;};
        if l.alive(host)!=Some(true)||!perception::observe(host,e,l).is_some_and(|(o,s)|s.danger(o.health_fraction(),false)==survival::Danger::None){return false;}
        let Some(tick)=level.game_time(host)else{return false;};
        let rt=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        rt.get(&e).is_some_and(|r|r.plan_level==Some(level)&&r.last_sample.is_some_and(|t|tick>=t&&tick.saturating_sub(t)<=10)
            &&r.pending.is_none()&&r.last_threat.is_none_or(|(_,t)|tick>=t&&tick.saturating_sub(t)>200)
            &&r.last_danger==Some(survival::Danger::None)&&r.commitment.is_some_and(brain::permits_work))
    }
    fn mark_build(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,anchor:Option<&building::Anchor>)->String{
        let Some(anchor)=anchor else{return "Mira: Olhe para o topo de um bloco de chão próximo e marque novamente.".into();};
        let Some(language::Outcome::Ready(design))=self.with_context(host,p,e,|c|c.apply(language::Request::Review))else{return "Mira: Preciso de um projeto completo antes de marcar o terreno.".into();};
        let Some(mark)=building::Mark::create(host,p,e,anchor,design,self.clock_ms())else{return "Mira: Não consegui confirmar o terreno, a identidade ou os limites do projeto.".into();};
        let line=mark.description();*self.build_mark.lock().unwrap_or_else(|e|e.into_inner())=Some(mark);line
    }
    fn begin_build(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,gather:bool)->String{
        if self.has_work(e)||!self.ready_for_work(host,e){return "Mira: Preciso terminar minha tarefa e confirmar segurança antes de construir.".into();}
        let Some(language::Outcome::Ready(design))=self.with_context(host,p,e,|c|c.apply(language::Request::Review))else{return "Mira: O projeto atual não está completo.".into();};
        let mark=self.build_mark.lock().unwrap_or_else(|e|e.into_inner()).take();
        let Some(mark)=mark else{return "Mira: Primeiro olhe para o chão e diga @Mira, marque o local do projeto.".into();};
        let now=self.clock_ms();
        if !mark.valid(host,p,e,design,now){return "Mira: A marca expirou ou o projeto, o corpo ou o terreno mudou. Marque novamente.".into();}
        let Some(job)=building::Job::start(host,p,e,mark,now,gather)else{return "Mira: Não consegui iniciar a construção neste mundo.".into();};
        let mut g=self.building.lock().unwrap_or_else(|e|e.into_inner());
        if g.is_some(){return "Mira: Já existe uma construção ativa.".into();}
        *g=Some(job);drop(g);
        let key=learned_tasks()[2].0;self.learn_start(LEARN_BUILD,key);
        let hint=self.experience_hint(host,p.uuid(),key);
        let base:String=if gather{"Mira: Vou verificar a obra e o estoque, depois tentar obter apenas o déficit de materiais visíveis fora das células e apoios do projeto. Limite: 128 quebras nesta obra, em lotes de até 16. Não há garantia de encontrar todos os recursos.".into()}
        else{"Mira: Vou verificar o volume marcado, os materiais e as faces de apoio. Se faltarem tábuas, tentarei fabricá-las com os troncos comuns que já possuo. Não farei extração adicional sem autorização.".into()};
        base+&hint
    }
    fn building_active(&self,e:EntityRef)->bool{self.building.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e)}
    fn mining_active(&self,e:EntityRef)->bool{self.mining.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e)}
    fn goal_active(&self,e:EntityRef)->bool{
        {self.goal.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|g|g.body==e)}
    }
    fn goal_issued(&self,e:EntityRef)->bool{
        {self.goal.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|g|g.body==e&&g.receipt.is_some())}
    }
    fn work_issued(&self,e:EntityRef)->bool{
        self.goal_issued(e)||self.work.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e&&j.job.state==work::State::Issued)
            ||self.mining.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e&&j.issued())
            ||self.building.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e&&j.issued())
    }
    fn has_work(&self,e:EntityRef)->bool{self.manus_motion.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e)||self.goal_active(e)||self.pack.pending_for(e)||self.mining_active(e)||self.building_active(e)||self.work.lock().unwrap_or_else(|e|e.into_inner()).as_ref().is_some_and(|j|j.body==e)}
    fn cancel_work(&self,host:&mut dyn ServerHost,e:EntityRef)->bool{
        let pickup={let mut w=self.work.lock().unwrap_or_else(|e|e.into_inner());if w.as_ref().is_some_and(|j|j.body==e){w.take()}else{None}};
        let mining={let mut w=self.mining.lock().unwrap_or_else(|e|e.into_inner());if w.as_ref().is_some_and(|j|j.body==e){w.take()}else{None}};
        let building={let mut w=self.building.lock().unwrap_or_else(|e|e.into_inner());if w.as_ref().is_some_and(|j|j.body==e){w.take()}else{None}};
        let cancelled_goal={let mut g=self.goal.lock().unwrap_or_else(|e|e.into_inner());if g.as_ref().is_some_and(|g|g.body==e){g.take();true}else{false}};
        let motion={let mut j=self.manus_motion.lock().unwrap_or_else(|e|e.into_inner());if j.as_ref().is_some_and(|m|m.body==e){j.take().is_some()}else{false}};
        let cancelled=motion||cancelled_goal||pickup.is_some()||mining.is_some()||building.is_some();
        if let Some(mut j)=building{
            if j.issued()&&host.player(j.player.uuid())==Some(j.player){reply(host,j.player,"Mira: O projeto foi interrompido com uma operação ainda sem confirmação. Confira o mundo e a mochila.");}
            j.clear(host);
        }
        if let Some(mut j)=mining{if j.issued()&&host.player(j.player.uuid())==Some(j.player){reply(host,j.player,"Mira: A mineração foi interrompida com uma operação ainda sem confirmação. Confira a ferramenta e os itens; não repetirei a ação.");}j.clear(host);}
        if cancelled{if let Some(m)=host.mob(e){let _=m.stop(host);}}
        cancelled
    }
    fn with_journal<R>(&self,host:&dyn ServerHost,owner:u128,f:impl FnOnce(&mut experience::Experience,&mut bool)->R)->R{
        let mut l=self.learning.lock().unwrap_or_else(|e|e.into_inner());
        if !l.journal.as_ref().is_some_and(|(o,_,_)|*o==owner){
            // A corrupt or foreign journal is kept on disk untouched; learning stays in memory.
            let loaded=host.world_dir().map(|w|experience::Experience::load(&w,owner));
            l.journal=Some(match loaded{Some(Ok(e))=>(owner,true,e),_=>(owner,false,experience::Experience::default())});
        }
        let (_,persist,e)=l.journal.as_mut().expect("journal initialised");
        f(e,persist)
    }
    fn learn_start(&self,slot:usize,key:experience::Key){
        self.learning.lock().unwrap_or_else(|e|e.into_inner()).started[slot]=Some((key,self.clock_ms()));
    }
    fn learn_end(&self,host:&dyn ServerHost,slot:usize,owner:u128,success:bool){
        let Some((key,start))=self.learning.lock().unwrap_or_else(|e|e.into_inner()).started[slot].take()else{return;};
        let ticks=u32::try_from(self.clock_ms().saturating_sub(start)/50).unwrap_or(u32::MAX);
        let outcome=if success{experience::Outcome::ConfirmedSuccess}else{experience::Outcome::ConfirmedFailure};
        let world=host.world_dir();
        self.with_journal(host,owner,|e,persist|{
            e.observe(key,outcome,ticks);
            if *persist&&let Some(w)=world&&e.save(&w,owner).is_err(){*persist=false;}
        });
    }
    fn experience_hint(&self,host:&dyn ServerHost,owner:u128,key:experience::Key)->String{
        let label=learned_tasks().iter().find(|(k,_)|*k==key).map_or("Tarefa",|(_,l)|*l);
        self.with_journal(host,owner,|e,_|{
            let s=e.estimate(key);
            if s.samples()<2{return String::new();}
            let mut line=format!(" Pela minha experiência — {}",e.describe(key,label).unwrap_or_default());
            if s.successes()*3<s.samples(){line.push_str(" Costumo falhar nisso aqui; fique por perto.");}
            line
        })
    }
    fn experience_report(&self,host:&dyn ServerHost,owner:u128)->String{
        self.with_journal(host,owner,|e,persist|{
            let lines:Vec<String>=learned_tasks().iter().filter_map(|(k,l)|e.describe(*k,l)).collect();
            if lines.is_empty(){return "Mira: Ainda não terminei tarefas verificadas neste mundo, então não tenho experiência para relatar.".into();}
            format!("Mira: O que aprendi com resultados confirmados: {}{}",lines.join(" "),if *persist{""}else{" (Não consegui salvar esta memória no disco; ela vale só nesta sessão.)"})
        })
    }
    fn advance_build(&self,host:&mut dyn ServerHost,level:LevelRef){
        let mut j={
            let mut g=self.building.lock().unwrap_or_else(|e|e.into_inner());
            if !g.as_ref().is_some_and(|j|j.level==level){return;}
            g.take().unwrap()
        };
        let p=j.player;
        let Some(mob)=host.mob(j.body)else{
            j.clear(host);
            if host.player(p.uuid())==Some(p){reply(host,p,"Mira: Meu corpo não está disponível; confira a última operação do projeto.");}return;
        };
        let safe=self.ready_for_work(host,j.body);
        if let Some(line)=j.tick(host,&self.pack,mob,self.clock_ms(),safe){
            if safe{let _=mob.stop(host);}
            self.learn_end(host,LEARN_BUILD,p.uuid(),j.completed());
            self.cloud_feedback(&line);
            if host.player(p.uuid())==Some(p){reply(host,p,&line);}
        }else{
            let mut g=self.building.lock().unwrap_or_else(|e|e.into_inner());
            if g.is_none(){*g=Some(j);}
        }
    }
    fn advance_mining(&self,host:&mut dyn ServerHost,level:LevelRef){
        let mut j={
            let mut g=self.mining.lock().unwrap_or_else(|e|e.into_inner());
            if !g.as_ref().is_some_and(|j|j.level==level){return;}
            g.take().unwrap()
        };
        let now=self.clock_ms();
        let p=j.player;
        let Some(mob)=host.mob(j.body)else{
            j.clear(host);if host.player(p.uuid())==Some(p){reply(host,p,"Mira: Meu corpo não está disponível; a última ação pode não ter sido confirmada.");}return;
        };
        let safe=self.ready_for_work(host,j.body);
        if let Some(line)=j.tick(host,&self.pack,mob,now,safe){
            if safe{let _=mob.stop(host);}
            self.learn_end(host,LEARN_MINE,p.uuid(),j.completed());
            self.cloud_feedback(&line);
            {
                let mut g=self.goal.lock().unwrap_or_else(|e|e.into_inner());
                if let Some(run)=g.as_mut().filter(|run|run.body==j.body&&run.player==p&&run.mining){
                    if j.completed(){run.mining=false;run.breaks=run.breaks.saturating_add(j.confirmed_blocks());}
                    else{g.take();drop(g);if host.player(p.uuid())==Some(p){reply(host,p,&format!("Mira: Meta interrompida. {line}"));}return;}
                }
            }
            if host.player(p.uuid())==Some(p){reply(host,p,&line);}
        }else{
            let mut g=self.mining.lock().unwrap_or_else(|e|e.into_inner());
            if g.is_none(){*g=Some(j);}
        }
    }
    /// Replan against the real backpack after each verified native operation.
    /// No user chat strings are synthesized to drive another command.
    fn advance_goal(&self,host:&mut dyn ServerHost,level:LevelRef){
        let mut run={
            let mut g=self.goal.lock().unwrap_or_else(|e|e.into_inner());
            if !g.as_ref().is_some_and(|r|r.level==level){return;}g.take().unwrap()
        };
        let now=self.clock_ms();let (p,e)=(run.player,run.body);
        let finish=|host:&mut dyn ServerHost,msg:&str|{self.cloud_feedback(msg);if host.player(p.uuid())==Some(p){reply(host,p,msg);}};
        if let Some(receipt)=&run.receipt{
            match self.pack.verify_preparation(host,receipt,now){
                Some(true)=>{run.receipt=None;}
                None if now<run.deadline=>{*self.goal.lock().unwrap_or_else(|e|e.into_inner())=Some(run);return;}
                _=>{finish(host,"Mira: Não confirmei a fabricação. Interrompi a meta sem repetir a operação.");return;}
            }
        }
        if run.mining{
            if self.mining_active(e){*self.goal.lock().unwrap_or_else(|e|e.into_inner())=Some(run);}
            else{finish(host,"Mira: A etapa de extração desapareceu sem confirmação. Interrompi a meta.");}
            return;
        }
        if now>=run.deadline||host.player(p.uuid())!=Some(p)||p.entity().level(host)!=Some(level)
            ||e.level(host)!=Some(level)||!body::registered_identity(host,e).is_some_and(|id|id.owner==p.uuid()){
            finish(host,"Mira: Meta interrompida por prazo, limite ou mudança de identidade.");return;
        }
        if !self.ready_for_work(host,e){*self.goal.lock().unwrap_or_else(|e|e.into_inner())=Some(run);return;}
        let Some(have)=self.pack.live_goal_count(host,e,run.goal.id())else{finish(host,"Mira: Não consegui confirmar meu inventário; não vou adivinhar.");return;};
        let deficit=run.goal.count().saturating_sub(have);
        if deficit==0{finish(host,&format!("Mira: Meta confirmada: tenho {have} {} na mochila.",run.goal.label()));return;}
        if run.steps>=48{finish(host,"Mira: Atingi meu limite de etapas nesta meta.");return;}
        // Use the loaded table even for an item missing from the manual catalogue.
        match self.pack.prepare_live_goal(host,p,e,level,run.goal.id(),deficit,now){
            Ok(Some(receipt))=>{run.steps+=1;run.receipt=Some(receipt);*self.goal.lock().unwrap_or_else(|e|e.into_inner())=Some(run);return;}
            Ok(None)=>{}
            Err(reason)=>{finish(host,&format!("Mira: Fabricação interrompida. {reason}"));return;}
        }
        let cognition::Objective::Known(goal)=run.goal else{
            finish(host,&format!("Mira: Tenho {have}/{} unidades de {}. Não encontrei outra receita direta executável com meu estoque e estação.",run.goal.count(),run.goal.label()));return;
        };
        let Some(stock)=self.pack.goal_stock(host,e)else{finish(host,"Mira: Não consegui confirmar meu inventário; não vou adivinhar.");return;};
        let station=survey::crafting_station(host,e,level).is_some();
        let plan=match cognition::plan(goal,&stock,station){
            Ok(plan)=>plan,
            Err(cognition::Error::Station)=>{finish(host,"Mira: Preciso de uma bancada visível e acessível. Ainda não consigo instalar minha própria estação automaticamente.");return;}
            Err(_)=>{finish(host,"Mira: Não encontrei um plano executável dentro dos conhecimentos e limites atuais.");return;}
        };
        let Some(step)=plan.first().copied()else{
            finish(host,&format!("Mira: Meta confirmada: tenho {} {} na mochila.",stock.get(goal.item).copied().unwrap_or(0),run.goal.label()));return;
        };
        if run.steps>=48{finish(host,"Mira: Atingi meu limite de etapas nesta meta.");return;}
        run.steps+=1;
        match step{
            cognition::Action::Gather(kind,count)=>{
                let remaining=128u32.saturating_sub(run.breaks);
                if remaining==0{finish(host,"Mira: Atingi meu orçamento de extração para esta meta.");return;}
                let count=count.min(remaining);
                let Some(job)=mining::Job::start_goal(host,p,e,kind,count,now)else{finish(host,"Mira: Não consegui autorizar a extração necessária.");return;};
                let mut m=self.mining.lock().unwrap_or_else(|e|e.into_inner());if m.is_some(){return;}*m=Some(job);drop(m);run.mining=true;
                finish(host,&format!("Mira: Para avançar na meta, preciso obter {count} {}.",kind.label()));
            }
            cognition::Action::Craft(product,count)=>{
                match self.pack.prepare_goal_craft(host,p,e,level,product,count,now){
                    Ok(receipt)=>run.receipt=Some(receipt),
                    Err(reason)=>{finish(host,&format!("Mira: A etapa de fabricação foi interrompida. {reason}"));return;}
                }
            }
        }
        *self.goal.lock().unwrap_or_else(|e|e.into_inner())=Some(run);
    }
    fn request_work(&self,host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,r:work::Request)->String{
        match r{
            work::Request::Status=>{
                if let Some(g)=self.goal.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|g|g.body==e&&g.player==p){return format!("Mira: Minha meta é obter {} {}; {} etapas iniciadas.",g.goal.count(),g.goal.label(),g.steps);}
                if let Some(status)=self.building.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|j|j.body==e&&j.player==p).map(|j|j.status()){return format!("Mira: {status}");}
                if let Some(status)=self.mining.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|j|j.body==e&&j.player==p).map(|j|j.status()){return format!("Mira: {status}");}
                let w=self.work.lock().unwrap_or_else(|e|e.into_inner());
                w.as_ref().filter(|j|j.body==e&&j.player==p).map_or("Mira: Não tenho uma tarefa ativa.".into(),|j|format!("Mira: {}",j.status()))
            },
            work::Request::Cancel=>{
                if self.work_issued(e)||self.pack.pending_for(e){return "Mira: Uma ação já foi iniciada. Preciso verificar o resultado antes de cancelar.".into();}
                if self.cancel_work(host,e){"Mira: Cancelei a tarefa.".into()}else{"Mira: Não há tarefa ativa.".into()}
            },
            work::Request::AcquireLive(goal)=>{
                {
                    if self.has_work(e)||!self.ready_for_work(host,e){return "Mira: Preciso estar disponível e em segurança.".into();}
                    let Some(level)=e.level(host)else{return "Mira: Mundo indisponível.".into();};
                    let Some(have)=self.pack.live_goal_count(host,e,goal.id())else{return "Mira: Não consegui confirmar o estoque.".into();};
                    if have>=goal.count{return format!("Mira: Já tenho {have} unidades de {}.",goal.id());}
                    if !mining::authorized(host,p,e,level)||!mining::local_rules(host,level){return "Mira: Meta física indisponível nestas condições.".into();}
                    let mut g=self.goal.lock().unwrap_or_else(|e|e.into_inner());
                    if g.is_some(){return "Mira: Já tenho uma meta ativa.".into();}
                    *g=Some(cognition::Run{goal:cognition::Objective::Live(goal),body:e,player:p,level,deadline:self.clock_ms().saturating_add(240_000),steps:0,breaks:0,mining:false,receipt:None});
                    format!("Mira: Vou consultar as receitas reais para obter {} unidades de {} e confirmar o resultado.",goal.count,goal.id())
                }
            },
            work::Request::Acquire(goal)=>{
                {
                    if self.has_work(e)||!self.ready_for_work(host,e){return "Mira: Preciso estar disponível e em segurança antes de assumir a meta.".into();}
                    let Some(level)=e.level(host)else{return "Mira: Mundo indisponível.".into();};
                    if !mining::authorized(host,p,e,level)||!mining::local_rules(host,level){return "Mira: Meta física indisponível nestas condições.".into();}
                    let Some(stock)=self.pack.goal_stock(host,e)else{return "Mira: Não consegui ler minha mochila.".into();};
                    let station=survey::crafting_station(host,e,level).is_some();
                    if stock.get(goal.item).copied().unwrap_or(0)>=goal.count{return format!("Mira: Já tenho a quantidade solicitada de {} na mochila.",goal.label());}
                    let plan=cognition::plan(goal,&stock,station).ok();
                    let mut g=self.goal.lock().unwrap_or_else(|e|e.into_inner());
                    if g.is_some(){return "Mira: Já tenho uma meta ativa.".into();}
                    *g=Some(cognition::Run{goal:cognition::Objective::Known(goal),body:e,player:p,level,deadline:self.clock_ms().saturating_add(240_000),steps:0,breaks:0,mining:false,receipt:None});
                    format!("Mira: Minha meta é obter {} {}. Vou consultar as receitas do mundo e revisar meu plano conforme os resultados{}",goal.count,goal.label(),plan.map_or(".".into(),|p|format!(" ({} etapas projetadas).",p.len())))
                }
            },
            work::Request::Mine(kind,count)=>{
                if self.has_work(e)||!self.ready_for_work(host,e){return "Mira: Preciso terminar minha tarefa e confirmar condições seguras.".into();}
                let Some(j)=mining::Job::start(host,p,e,kind,count,self.clock_ms())else{
                    return "Mira: Não consegui iniciar uma busca autorizada de mineração neste mundo local.".into();
                };
                let mut g=self.mining.lock().unwrap_or_else(|e|e.into_inner());
                if g.is_some(){return "Mira: Já tenho uma mineração ativa.".into();}
                *g=Some(j);drop(g);
                self.learn_start(LEARN_MINE,mine_key(kind));
                format!("Mira: Vou tentar minerar {count} {} visíveis. Vou verificar e preparar minhas ferramentas se necessário e guardar os drops reais. Esta habilidade é experimental.{}",kind.label(),self.experience_hint(host,p.uuid(),mine_key(kind)))
            },
            work::Request::Collect(kind)=>{
                if self.goal_active(e)||self.mining_active(e)||self.building_active(e){return "Mira: Já tenho uma tarefa física ativa.".into();}
                if self.pack.pending_for(e){return "Mira: Preciso verificar a última movimentação da mochila.".into();}
                if !self.ready_for_work(host,e){return "Mira: Ainda não confirmei condições seguras para trabalhar.".into();}
                if self.work.lock().unwrap_or_else(|e|e.into_inner()).is_some(){return "Mira: Já tenho uma tarefa ativa.".into();}
                let Some(j)=pickup::Pickup::start(host,p,e,kind,self.clock_ms())else{return "Mira: Não encontrei uma pilha oferecida, visível e disponível, ou minha mão secundária está cheia ou contém itens incompatíveis. Esta coleta só está disponível ao anfitrião.".into();};
                let mut w=self.work.lock().unwrap_or_else(|e|e.into_inner());
                if w.is_some(){return "Mira: Já tenho uma tarefa ativa.".into();}
                *w=Some(j);drop(w);
                let key=learned_tasks()[3].0;self.learn_start(LEARN_COLLECT,key);
                format!("Mira: Vou tentar recolher a pilha que observei.{}",self.experience_hint(host,p.uuid(),key))
            }
        }
    }
    fn advance_work(&self,host:&mut dyn ServerHost,e:EntityRef,mob:MobRef,safe:bool,settling:bool)->bool{
        let mut w=self.work.lock().unwrap_or_else(|e|e.into_inner());
        if !w.as_ref().is_some_and(|j|j.body==e){return false;}
        if safe&&settling&&w.as_ref().is_some_and(|j|j.job.state!=work::State::Issued){drop(w);let _=mob.stop(host);return true;}
        let mut j=w.take().unwrap();drop(w);
        let terminal=j.tick(host,mob,self.clock_ms(),safe);
        if let Some(line)=terminal{
            if safe{let _=mob.stop(host);}
            self.learn_end(host,LEARN_COLLECT,j.player.uuid(),j.job.state==work::State::Complete);
            self.cloud_feedback(&line);
            if host.player(j.player.uuid())==Some(j.player){reply(host,j.player,&line);}
        }else{
            let mut w=self.work.lock().unwrap_or_else(|e|e.into_inner());
            if w.is_none(){*w=Some(j);}
        }
        safe
    }
    /// Only called after a literal mention and authenticated player resolution.
    /// No raw chat or identity is persisted; bounded short-lived rate control.
    fn admit_dialogue(&self,uuid:u128)->bool{
        let now=Instant::now();
        let mut recent=self.dialogue_rate.lock().unwrap_or_else(|e|e.into_inner());
        recent.retain(|_,t|now.saturating_duration_since(*t)<Duration::from_millis(1200));
        if recent.contains_key(&uuid)||recent.len()>=128{return false;}
        recent.insert(uuid,now);
        true
    }
    fn clock_ms(&self)->u64{self.clock.elapsed().as_millis().min(u128::from(u64::MAX)) as u64}
    fn tick_mira(&self,host:&mut dyn ServerHost,level:LevelRef,e:EntityRef,tick:i64){
        if !level.in_place(host){return;}
        let Some(l)=host.living(e)else{self.cancel_work(host,e);return;};let Some(mob)=host.mob(e)else{self.cancel_work(host,e);return;};
        if l.alive(host)!=Some(true){self.cancel_work(host,e);return;}
        let Some(pos)=e.position(host).filter(|p|p.iter().all(|x|x.is_finite()))else{let _=mob.stop(host);return;};
        let Ok(now)=u64::try_from(tick) else{let _=mob.stop(host);return;};
        let Some((mut o,sensors))=perception::observe(host,e,l) else{self.cancel_work(host,e);let _=mob.stop(host);return;};
        let mut guard=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        let rt=guard.entry(e).or_default();
        if rt.plan_level!=Some(level)||rt.last_sample.is_some_and(|t|tick<t){
            let first_sample=rt.plan_level.is_none()&&rt.last_sample.is_none();
            rt.plan_level=Some(level);rt.commitment=None;rt.last_execution=None;rt.last_danger=None;
            rt.last_threat=None;rt.pressure=brain::Pressure::default();rt.contact=None;rt.last_seen=None;rt.travel.clear();rt.routine.clear();rt.energy_position=None;
            if !first_sample{rt.pending=None;}rt.next_plan=tick;rt.alerts.clear();rt.last_defense=None;rt.iron_repair.cancel();
        }
        rt.last_sample=Some(tick);
        // Only the authoritative post-damage event records an attacker.
        let pending=rt.pending.take();
        rt.pressure.prune(now);
        if let Some((id,n,damage))=pending{
            rt.pressure.record(now,n,damage);
            if rt.contact.is_some_and(|(old,_)|old!=id){rt.contact=None;rt.last_seen=None;}
            rt.last_threat=Some((id,tick));
        }
        let next_plan=rt.next_plan;
        let prior=rt.commitment;
        let last_execution=rt.last_execution;
        let last_danger=rt.last_danger;
        let recent=rt.last_threat.filter(|(_,t)|tick>=*t&&tick.saturating_sub(*t)<=200);
        let (hits,severe_pressure)=rt.pressure.assessment(now,o.max_health);
        let mut contact=rt.contact;
        let mut last_seen=rt.last_seen;
        let admitted=rt.identity;
        drop(guard); // no host call while holding the runtime mutex
        let resolved=recent.and_then(|(id,_)|l.last_attacker(host).filter(|a|a.id()==id))
            .filter(|&a|a.level(host)==Some(level)&&host.living(a).and_then(|l|l.alive(host))==Some(true))
            .and_then(|a|a.uuid(host).map(|uuid|(a,uuid)));
        // Bind a stable identity only in the tick consuming an authoritative hit.
        // A reused network ID cannot become a new target without fresh evidence.
        if pending.is_some(){
            let next=resolved.map(|(a,uuid)|(a.id(),uuid));
            if next!=contact{last_seen=None;}
            contact=next;
        }
        if recent.is_none(){contact=None;last_seen=None;}
        let attacker=resolved.filter(|(a,uuid)|contact==Some((a.id(),*uuid)))
            .map(|(a,_)|a).filter(|&a|a.position(host).is_some_and(|p|dist(pos,p)<=16.));
        let Some(id)=admitted else{self.cancel_work(host,e);let _=mob.stop(host);return;};
        if e.uuid(host)!=Some(id.body)||owner(host,e)!=Some(id.owner){self.cancel_work(host,e);let _=mob.stop(host);return;}
        visual::expire(host,e,tick);
        let player=host.player(id.owner)
            .filter(|p|p.entity().level(host)==Some(level)&&p.is_spectator(host)==Some(false)
                &&host.living(p.entity()).and_then(|l|l.alive(host))==Some(true));
        let owner_pos=player.and_then(|p|p.entity().position(host));
        let owner_visible=player.is_some_and(|p|owner_pos.is_some_and(|p0|dist(pos,p0)<=24.)
            &&l.has_line_of_sight(host,p.entity())==Some(true));
        let approaching=perception::imminent(host,level,e,l);
        let threat=Threat{
            observed_attack:recent.is_some(),anticipated:approaching.is_some(),
            visible:attacker.is_some_and(|a|l.has_line_of_sight(host,a)==Some(true)),
            player:attacker.is_some_and(|a|is_player(host,a)),
            // Deliberately fail closed until verified PvP/attack executor.
            pvp_confirmed:false,allies_in_danger:false,recent_hits:hits,severe_pressure
        };
        let visible_attacker=attacker.filter(|_|threat.visible).and_then(|a|a.position(host))
            .filter(|p|p.iter().all(|x|x.is_finite()));
        if let (Some((_,uuid)),Some(at))=(contact,visible_attacker){last_seen=Some((uuid,now,at));}
        let retreat_from=visible_attacker.or_else(||last_seen.filter(|(uuid,t,_)|
            contact.is_some_and(|(_,u)|u==*uuid)&&now.checked_sub(*t).is_some_and(|age|age<=40)).map(|(_,_,at)|at)).or(approaching);
        o.owner_visible=owner_visible; o.distance_to_owner=owner_pos.map_or(0.,|p|dist(pos,p));o.threat=threat;
        let danger=sensors.danger(o.health_fraction(),recent.is_some()||approaching.is_some());
        let safe=danger==survival::Danger::None;
        let repair_safe=safe&&recent.is_none()&&approaching.is_none()&&player.is_some()&&!self.has_work(e);
        let repair_step={
            let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
            let Some(r)=g.get_mut(&e)else{return;};
            r.iron_repair.step(now,o.health,o.max_health,repair_safe)
        };
        match repair_step{
            metabolism::RepairStep::Interrupted(msg)=>{
                if let Some(p)=player{reply(host,p,&format!("Mira: {msg}"));}
            }
            metabolism::RepairStep::Ready=>{
                let ok=if let Some(p)=player{
                    match self.pack.iron_repair(host,p,e,self.clock_ms()){
                        Ok(())=>true,
                        Err(msg)=>{reply(host,p,&format!("Mira: {msg}"));false}
                    }
                }else{false};
                let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
                if let Some(r)=g.get_mut(&e){if ok{r.iron_repair.mark_completed(now);}else{r.iron_repair.cancel();}}
            }
            metabolism::RepairStep::Channeling|metabolism::RepairStep::Idle=>{}
        }
        let repair_inactive=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get(&e).is_some_and(|r|!r.iron_repair.active());
        if repair_safe&&o.health_fraction()<=0.6&&repair_inactive&&self.pack.has_plain_iron(host,e){
            if let Some(r)=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get_mut(&e){
                let _=r.iron_repair.start(now,o.health,o.max_health,true);
            }
        }
        let mode=mode(host,e);
        if tick%20==0{
            let moving={
                let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
                let Some(r)=g.get_mut(&e)else{return;};
                let moving=r.energy_position.is_some_and(|before|dist(before,pos)>0.25);
                r.energy_position=Some(pos);moving
            };
            self.pack.exert(host,e,moving,recent.is_some()||approaching.is_some()||sensors.danger(1.,false)!=survival::Danger::None);
            // Food and recovery never mutate the backpack during a physical job
            // or receipt; emergencies still retain first priority.
            let physically_safe=sensors.danger(1.,recent.is_some()||approaching.is_some())==survival::Danger::None;
            if physically_safe&&!self.has_work(e){
                if let Some(p)=player{
                    if self.pack.auto_meal(host,p,e,self.clock_ms()).is_some(){
                        let _=mob.stop(host);
                    }
                }
                if tick%100==0&&!self.pack.pending_for(e){let _=self.pack.recover(host,e);}
            }
        }
        let energy=self.pack.energy(host,e);
        // Reassess every five ticks; expensive navigation is throttled. A new hit
        // or changed live danger bypasses the throttle.
        let c=brain::choose_stable(mode,&o,prior,now,20);
        let execution=brain::executable(mode,&o,c);
        let settling=!brain::permits_work(c);
        let changed=pending.is_some()||prior!=Some(c)||last_execution!=Some(execution)||last_danger!=Some(danger);
        let (alert,should_plan)={
            let mut guard=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
            let Some(rt)=guard.get_mut(&e)else{return;};
            rt.commitment=Some(c);rt.last_execution=Some(execution);rt.last_danger=Some(danger);
            rt.contact=contact;rt.last_seen=last_seen;
            if mode!=Mode::Autonomous{rt.routine.clear();}else if !safe||settling{rt.routine.interrupt();}
            if changed{rt.travel.clear();}
            let alert=player.and_then(|_|rt.alerts.observe(danger,tick));
            let plan=tick>=next_plan||changed;
            if plan{rt.next_plan=tick.saturating_add(10);}
            (alert,plan)
        };
        if let (Some(p),Some(line))=(player,alert){self.private_reply(host,p,e,&format!("Mira: {line}"),voice::Tone::Alert);}
        // Active mining has its own per-tick executor; do not overwrite its path.
        if safe&&(self.goal_active(e)||self.mining_active(e)||self.building_active(e)||self.pack.pending_for(e)){
            if settling||self.pack.pending_for(e)||(self.goal_active(e)&&!self.mining_active(e)){let _=mob.stop(host);}
            if let Some(r)=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get_mut(&e){r.travel.clear();r.routine.interrupt();}
            return;
        }
        if let Some(mut job)={
            let mut g=self.manus_motion.lock().unwrap_or_else(|e|e.into_inner());
            if g.as_ref().is_some_and(|j|j.body==e){g.take()}else{None}
        }{
            if let Some(line)=job.tick(host,mob,self.clock_ms(),safe&&!settling){
                self.cloud_feedback(&line);
                if host.player(job.player.uuid())==Some(job.player){reply(host,job.player,&line);}
                if safe{let _=mob.stop(host);}
            }else{*self.manus_motion.lock().unwrap_or_else(|e|e.into_inner())=Some(job);return;}
        }
        if !should_plan{return;}
        if self.advance_work(host,e,mob,safe,settling){
            if let Some(r)=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get_mut(&e){r.travel.clear();r.routine.interrupt();}
            return;
        }
        let mut travel={
            let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
            let Some(r)=g.get_mut(&e)else{return;};std::mem::take(&mut r.travel)
        };
        let route_now=self.clock_ms();
        match execution {
            Intent::Idle if mode==Mode::Autonomous&&safe&&!settling=>{
                let mut routine={
                    let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
                    let Some(r)=g.get_mut(&e)else{return;};std::mem::take(&mut r.routine)
                };
                if let Some(cell)=perception::cell(pos){
                    let hp=if energy.is_some_and(|v|v.rest_needed()){0.5}else{o.health_fraction()};
                    let action=routine.decide(now,cell,hp,||perception::routine_candidates(host,level,e));
                    // An actual view, sampled at most every eight seconds of game time.
                    // Survey stores only first-hit observations, never authorizes harvesting.
                    if matches!(action,routine::Action::Observe(_))&&routine.scan_due(now){
                        let _=survey::observe(host,e,materials::Search::Wood);
                    }
                    match action{
                        routine::Action::Observe(i)=>{
                            travel.clear();let _=mob.stop(host);
                            let [dx,dz]=[[4.,0.],[0.,4.],[-4.,0.],[0.,-4.]][usize::from(i)];
                            let _=mob.look_at(host,[pos[0]+dx,pos[1]+1.4,pos[2]+dz]);
                        }
                        routine::Action::Roam(goal)|routine::Action::Return(goal)=>{
                            if !perception::roam(host,level,e,mob,goal,&mut travel,route_now){
                                routine.failed(goal,now);travel.clear();let _=mob.stop(host);
                            }else{let _=mob.look_at(host,perception::point(goal));}
                        }
                        routine::Action::Rest=>{travel.clear();let _=mob.stop(host);}
                    }
                }else{routine.interrupt();travel.clear();let _=mob.stop(host);}
                if let Some(r)=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get_mut(&e){r.routine=routine;}
            }
            Intent::Follow=>{
                if let Some(target)=owner_pos{
                    let _=mob.look_at(host,[target[0],target[1]+1.5,target[2]]);
                    let _=perception::follow(host,level,e,mob,target,&mut travel,route_now);
                }
            }
            Intent::Defend=>{
                // A native strike is attempted only after a real damage event, against its
                // currently visible hostile source in melee range. No pursuit or target AI.
                let mut handled=false;
                if let Some(a)=attacker{
                    let hostile=a.kind(host).and_then(|k|k.id(host)).is_some_and(|n|defense::hostile_kind(n.as_ref()));
                    let facts=defense::Facts{
                        confirmed_damage:recent.is_some(),hostile:hostile&&host.mob(a).is_some(),
                        visible:l.has_line_of_sight(host,a)==Some(true),reach:l.in_melee_range(host,a)==Some(true),
                        alive:host.living(a).and_then(|t|t.alive(host))==Some(true),
                        same_level:a.level(host)==Some(level),same_attacker:l.last_attacker(host)==Some(a),
                        safe_environment:sensors.danger(o.health_fraction(),false)==survival::Danger::None,
                        health_fraction:o.health_fraction(),recent_hits:hits,
                    };
                    let action={
                        let mut g=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
                        let Some(r)=g.get_mut(&e)else{return;};
                        let action=defense::choose(facts,tick,r.last_defense);
                        if action==defense::Action::Strike{r.last_defense=Some(tick);}
                        action
                    };
                    if action!=defense::Action::Retreat{
                        travel.clear();let _=mob.stop(host);
                        if let Some(p)=a.eye_position(host){let _=mob.look_at(host,p);}
                        handled=action==defense::Action::Hold||matches!(mob.do_hurt_target(host,a),Ok(true));
                        if handled&&action==defense::Action::Strike{visual::cue(host,e,animation::Gesture::Attack);}
                    }
                }
                if !handled{
                    let _=perception::flee(host,level,e,mob,retreat_from,danger,&mut travel,route_now);
                }
            }
            Intent::Retreat|Intent::SeekAir=>{
                let _=perception::flee(host,level,e,mob,retreat_from,danger,&mut travel,route_now);
            }
            _=>{travel.clear();let _=mob.stop(host);}
        }
        if let Some(r)=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).get_mut(&e){r.travel=travel;}
    }
}
#[mod_api::sunrise_mod]
impl Hooks for MiraMod {
    fn register(&self,r:&mut dyn Registrar,_cx:&RegistrationContext){
        self.pack.register(r);
        visual::register_cues(r);
        if let Err(err)=r.register_config(ConfigSpec::new(ConfigKind::Client,voice_elevenlabs::DEFAULT_CONFIG).file("mira/voice/elevenlabs.json"),None){
            eprintln!("[mira voice] config registration failed: {err}");
        }
        if let Err(err)=r.register_config(ConfigSpec::new(ConfigKind::Client,manus::DEFAULT_CONFIG).file(manus::LOCAL_FILE),None){eprintln!("[mira manus] config registration failed: {err}");}
        self.voice_client.register(r);
        self.voice_settings.register(r);
    }
    fn screen_init_post(&self,host:&dyn ClientHost,event:&mut ScreenInitPostEvent<'_>){
        self.voice_settings.init(host,event);
        // Independent entry point: even if the Mods list has no Config button,
        // the native Options screen can open Mira as a child and return to it.
        if event.screen.id=="options"{
            let [x,y,w,h]=event.screen.rect;
            if w>=160.&&h>=90.{
                event.widgets.add_button(Button::new([x+(w-104.).max(4.),y+4.,100.,20.],Text::literal("Mira | Config"),|button,host|{
                    if !host.mod_screen_open_child("mira"){button.message=Text::literal("Mira indisponível");}
                }));
            }
        }
    }
    fn screen_closing(&self,_host:&dyn ClientHost,event:&mut ScreenClosingEvent<'_>){if event.screen.mod_screen==Some("mira"){self.voice_settings.close();}}
    fn client_tick_post(&self,host:&mut dyn ClientHost,_event:&mut ClientTickPostEvent){

        manus::set_client_path(host.config_dir().join(manus::LOCAL_FILE));
        self.voice_client.tick(host);

    }
    fn client_level_unload(&self,_host:&mut dyn ClientHost,_event:&mut ClientLevelUnloadEvent<'_>){
        visual::reset_frames();

        self.voice_client.reset();
    }
    fn create_spawn_position(&self,host:&mut dyn ServerHost,_event:&mut CreateSpawnPositionEvent<'_>)->Flow{
        body::initialize(host);
        Flow::Continue
    }
    fn server_stopped(&self,_host:&mut dyn ServerHost,_event:&mut ServerStoppedEvent){
        self.runtime.lock().unwrap_or_else(|e|e.into_inner()).clear();
        self.dialogue_rate.lock().unwrap_or_else(|e|e.into_inner()).clear();
        self.manus.lock().unwrap_or_else(|e|e.into_inner()).reset();
        self.manus_motion.lock().unwrap_or_else(|e|e.into_inner()).take();
        self.dialogue_pending.lock().unwrap_or_else(|e|e.into_inner()).clear();
        self.context.lock().unwrap_or_else(|e|e.into_inner()).clear();
        self.pack.reset();
        *self.learning.lock().unwrap_or_else(|e|e.into_inner())=Learning::default();
        self.goal.lock().unwrap_or_else(|e|e.into_inner()).take();
        self.work.lock().unwrap_or_else(|e|e.into_inner()).take();
        self.mining.lock().unwrap_or_else(|e|e.into_inner()).take();
        self.building.lock().unwrap_or_else(|e|e.into_inner()).take();
        self.build_mark.lock().unwrap_or_else(|e|e.into_inner()).take();
    }
    fn entity_join_level(&self,host:&mut dyn ServerHost,event:&mut EntityJoinLevelEvent<'_>)->Flow{
        if event.kind==KIND{
            let entity=Some(event.subject);
            if let Some(e)=entity{
                tune_mob(host,e);
                if !self.admit_body(host,e){if let Some(m)=host.mob(e){let _=m.stop(host);}}
            }
        }
        Flow::Continue
    }
    fn living_conversion_pre(&self,_host:&mut dyn ServerHost,event:&mut LivingConversionPreEvent<'_>)->Flow{
        if event.kind==KIND {event.cancelled=true;return Flow::Cancel;}
        Flow::Continue
    }
    fn living_damage_post(&self,_host:&mut dyn HitHost,event:&mut LivingDamagePostEvent<'_>){
        let damage=event.container.health_damage();
        if event.kind!=KIND||event.source.causing<=0||!damage.is_finite()||damage<=0. {return;}
        let id=event.entity as u32;let cause=event.source.causing as u32;
        if id==cause{return;}
        let mut rt=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
        // IDs must resolve unambiguously to an entity tracked this session.
        let mut matching=rt.iter_mut().filter(|(e,_)|e.id()==id);
        let Some((_,r))=matching.next()else{return;};
        if matching.next().is_some(){return;}
        let (n,total)=r.pending.map_or((0u8,0f32),|(_,n,d)|(n,d));
        r.pending=Some((cause,n.saturating_add(1),(total+damage).min(f32::MAX)));
    }
    fn mob_despawn(&self,_host:&dyn Host,event:&mut MobDespawnEvent<'_>){
        if event.kind==KIND{*event.result=Despawn::Deny;}
    }
    fn living_change_target(&self,host:&dyn Host,event:&mut LivingChangeTargetEvent<'_>)->Flow{
        // No unsolicited vanilla targeting (the future combat adapter must
        // replace this guard with verified per-target authorization).
        if is_mira(host,event.mob.entity()) && event.new_target.is_some(){*event.new_target=None;}
        Flow::Continue
    }
    fn right_click_item(&self,host:HostSide,event:&mut RightClickItemEvent<'_>)->Flow{
        match host {
            HostSide::Server(host)=>{
                if event.click.stack.item().id(host)!=Some(TOKEN){return Flow::Continue;}
                if let Some(p)=host.player(event.click.player){reply(host,p,"Sistema Mira: recuperação ainda indisponível. Nenhum Token foi consumido.");}
                *event.cancellation_result=InteractionResult::SuccessServer;
                Flow::Cancel
            }
            HostSide::Client(host)=>{
                if event.click.stack.item().id(host)==Some(TOKEN){
                    *event.cancellation_result=InteractionResult::SuccessServer;Flow::Cancel
                }else{Flow::Continue}
            }
        }
    }
    fn entity_interact(&self,host:HostSide,event:&mut EntityInteractEvent<'_>)->Option<InteractionResult>{
        if event.kind!=KIND{return None;}
        // The profile screen is not implemented; report the actual binding
        // state rather than directing an unbound entity to an unusable dialogue.
        if let HostSide::Server(host)=host {
            if let Some(p)=host.players().acting_player(){
                let line=match body::registered_nearby(host,p,6.){
                    Some(e) if event.entity>0&&e.id()==event.entity as u32=>"Sistema Mira: corpo vinculado. Converse comigo pelo chat usando @Mira.",
                    Some(_)=>"Sistema Mira: este não é o corpo vinculado a você; sua Mira registrada está próxima.",
                    None=>body::dialogue_diagnostic(host,p),
                };
                reply(host,p,line);
            }
        }
        Some(InteractionResult::SuccessServer)
    }
    fn level_tick_post(&self,host:HostSide,event:&mut LevelTickPostEvent){
        let HostSide::Server(host)=host else{return;};
        let Some(tick)=event.level.game_time(host)else{return;};
        if tick%5!=0{
            if event.level.in_place(host){self.advance_mining(host,event.level);self.advance_build(host,event.level);}
            return;
        }
        // Dialogue callbacks are authenticated on receipt, but world mutation
        // occurs only when the corresponding server level is in place.
        if event.level.in_place(host){
            let now=self.clock_ms();
            self.pack.reconcile(host,event.level,tick,now);
            self.cloud_poll(host,event.level);
            let expired=self.work.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|j|(j.job.expired(now)&&j.job.state!=work::State::Issued)||j.job.receipt_timeout(now)).map(|j|(j.body,j.player,j.job.state));
            if let Some((body,player,state))=expired{
                self.cancel_work(host,body);
                if host.player(player.uuid())==Some(player){reply(host,player,if state==work::State::Issued{"Mira: A verificação expirou. Confira os materiais; não repetirei automaticamente."}else{"Mira: Interrompi a tarefa por tempo limite."});}
            }
            let (expired,pending)={
                let mut queue=self.dialogue_pending.lock().unwrap_or_else(|e|e.into_inner());
                let expired=queue.drain_expired(now);
                let pending=queue.take_matching(now,4,|d|d.level==event.level);
                (expired,pending)
            };
            for d in expired{
                if host.player(d.player.uuid())==Some(d.player){reply(host,d.player,"Sistema Mira: seu pedido expirou antes de ser processado; envie novamente.");}
            }
            for d in pending{
                if host.player(d.player.uuid())!=Some(d.player)||d.player.entity().level(host)!=Some(event.level){continue;}
                let tone=if matches!(d.intent,dialogue::Intent::Greeting|dialogue::Intent::Attention){voice::Tone::Social}else{voice::Tone::Normal};
                let line=handle_dialogue(self,host,d.player,d.intent,d.ticket.as_ref(),d.stock_offer.as_ref(),d.anchor.as_ref(),d.container.as_ref());
                if let Some(e)=body::registered_nearby(host,d.player,6.){
                    // A body adopted after entity_join_level did not have runtime
                    // identity then. Admit it now, before its first autonomous tick.
                    self.admit_body(host,e);
                    self.private_reply(host,d.player,e,&line,tone);
                }else{reply(host,d.player,&line);}
            }
        }
        let tracked:Vec<_>=self.runtime.lock().unwrap_or_else(|e|e.into_inner()).keys().copied().collect();
        let entities:Vec<_>=tracked.iter().copied()
            .filter(|e|e.level(host)==Some(event.level)).take(64).collect();
        for e in entities{self.tick_mira(host,event.level,e,tick);}
        if event.level.in_place(host){self.advance_mining(host,event.level);self.advance_build(host,event.level);
            self.advance_goal(host,event.level);
        }
        let expired_mining={
            let mut g=self.mining.lock().unwrap_or_else(|e|e.into_inner());
            if g.as_ref().is_some_and(|j|j.expired(self.clock_ms())){g.take()}else{None}
        };
        if let Some(mut j)=expired_mining{
            j.clear(host);if let Some(m)=host.mob(j.body){let _=m.stop(host);}
            if host.player(j.player.uuid())==Some(j.player){reply(host,j.player,"Mira: A mineração expirou; confira a última ação, não vou repeti-la.");}
        }
        let expired_build={
            let mut g=self.building.lock().unwrap_or_else(|e|e.into_inner());
            if g.as_ref().is_some_and(|j|j.expired(self.clock_ms())){g.take()}else{None}
        };
        if let Some(mut j)=expired_build{
            j.clear(host);if let Some(m)=host.mob(j.body){let _=m.stop(host);}
            if host.player(j.player.uuid())==Some(j.player){reply(host,j.player,"Mira: A construção expirou; confira a última operação.");}
        }
        if tick%100==0{
            {
                let stale=self.goal.lock().unwrap_or_else(|e|e.into_inner()).as_ref()
                    .filter(|g|g.level!=event.level&&(g.body.residency(host)==EntityResidency::Gone||host.player(g.player.uuid())!=Some(g.player)||g.player.entity().level(host)!=Some(g.level)))
                    .map(|g|g.body);
                if let Some(e)=stale{self.cancel_work(host,e);}
            }
            let active=self.work.lock().unwrap_or_else(|e|e.into_inner()).as_ref().map(|j|j.body);
            if let Some(body)=active{if body.residency(&*host)==EntityResidency::Gone{self.cancel_work(host,body);}}
            let gone:Vec<_>=tracked.into_iter().filter(|e|e.residency(&*host)==EntityResidency::Gone).collect();
            let mut rt=self.runtime.lock().unwrap_or_else(|e|e.into_inner());
            for e in gone{rt.remove(&e);}
        }
    }
    fn server_chat(&self,host:&mut dyn ServerHost,event:&mut ServerChatEvent<'_>)->Flow{
        // Only the authentic player-chat hook is used, not public delivery,
        // system messages, commands, books, signs or the mod's own replies.
        let parsed=dialogue::parse(event.raw_text);
        let cloud_address=dialogue::cloud_addressed(event.raw_text);
        if parsed.is_none()&&!cloud_address{return Flow::Continue;}
        let legacy_address=parsed.is_some();
        let intent=parsed.unwrap_or(dialogue::Intent::Clarify);
        let Some(p)=host.player(event.player) else{return Flow::Continue;};
        if event.player_id<=0 || p.entity().id()!=event.player_id as u32 {return Flow::Continue;}
        if !self.admit_dialogue(p.uuid()){
            event.replies.push(Text::literal("Sistema Mira: aguarde um instante antes de enviar outro pedido."));
            return Flow::Continue;
        }
        let Some(level)=p.entity().level(host) else{return Flow::Continue;};
        // The remote brain is opt-in per world. Explicit offers / looked-at targets
        // still use immediate native capture to preserve inventory and target identity.
        let native_capture=matches!(&intent,dialogue::Intent::Summon|dialogue::Intent::ReceiveTool|dialogue::Intent::ReturnTool|dialogue::Intent::Transfer(_)|dialogue::Intent::MarkBuild|dialogue::Intent::PlantCane|dialogue::Intent::Storage(_)|dialogue::Intent::Work(work::Request::Cancel))
            ||matches!(&intent,dialogue::Intent::Pack(request) if request.receive_spec().is_some());
        if native_capture&&body::private_world_owner(host,p){self.manus.lock().unwrap_or_else(|e|e.into_inner()).cancel();}
        if !native_capture&&cloud_address&&body::private_world_owner(host,p){
            if let Some(world)=host.world_dir(){
                match manus::Config::load(&world){
                    Err(msg)=>{event.replies.push(Text::literal(format!("Mira: {msg}")));return Flow::Continue;},
                    Ok(Some(cfg))=>{
                        let Some(e)=body::registered_nearby(host,p,24.)else{event.replies.push(Text::literal(body::dialogue_diagnostic(host,p)));return Flow::Continue;};
                        let Some(uuid)=e.uuid(host)else{return Flow::Continue;};
                        let context=self.cloud_context(host,p,e);
                        if let Err(msg)=self.manus.lock().unwrap_or_else(|e|e.into_inner()).submit((p,level,uuid),cfg,event.raw_text.to_owned(),context){
                            event.replies.push(Text::literal(format!("Mira: {msg}")));
                        }
                        return Flow::Continue;
                    },
                    Ok(None)=>{}
                }
            }
        }
        if !legacy_address{return Flow::Continue;}
        let transfer=match &intent{
            dialogue::Intent::ReceiveTool=>Some(materials::Transfer::Tool{give:true}),
            dialogue::Intent::ReturnTool=>Some(materials::Transfer::Tool{give:false}),
            dialogue::Intent::Transfer(t)=>Some(*t),
            _=>None,
        };
        // Every action that captures a target must resolve the same registered
        // body as dialogue dispatch, before recording inventory or block facts.
        let needs_capture=transfer.is_some()
            || matches!(&intent,dialogue::Intent::Pack(request) if request.receive_spec().is_some())
            || matches!(&intent,dialogue::Intent::MarkBuild|dialogue::Intent::PlantCane|dialogue::Intent::Storage(_));
        if needs_capture&&body::registered_nearby(host,p,6.).is_none(){
            event.replies.push(Text::literal(body::dialogue_diagnostic(host,p)));
            return Flow::Continue;
        }
        let ticket=if let Some(spec)=transfer{
            let Some(t)=body::registered_nearby(host,p,3.).and_then(|e|handover::capture(host,p,e,spec)) else{
                event.replies.push(Text::literal("Mira: Não consegui confirmar o corpo, os itens, a quantidade ou espaço compatível na mão de destino. Precisamos estar perto e em segurança."));
                return Flow::Continue;
            };
            Some(t)
        }else{None};
        let stock_offer=match &intent {
            dialogue::Intent::Pack(request) if request.receive_spec().is_some()=>{
                let Some(offer)=body::registered_nearby(host,p,3.).and_then(|e|pack::capture_stock(host,p,e,*request))else{
                    event.replies.push(Text::literal("Mira: Não consegui confirmar os materiais oferecidos na sua mão."));
                    return Flow::Continue;
                };
                Some(offer)
            }
            _=>None,
        };
        let anchor=if matches!(intent,dialogue::Intent::MarkBuild|dialogue::Intent::PlantCane){
            let Some(anchor)=body::registered_nearby(host,p,6.).and_then(|e|building::capture(host,p,e))else{
                event.replies.push(Text::literal("Mira: Não consegui confirmar o topo do bloco de chão para marcar o projeto."));return Flow::Continue;
            };
            Some(anchor)
        }else{None};
        let container=if let dialogue::Intent::Storage(request)=&intent{
            let Some(container)=body::registered_nearby(host,p,3.).and_then(|e|storage::capture(host,p,e,request.container))else{
                event.replies.push(Text::literal("Mira: Olhe diretamente para um recipiente simples, acessível e próximo de nós, sem bloqueios."));return Flow::Continue;
            };
            Some(container)
        }else{None};
        let pending=PendingDialogue{player:p,level,intent,ticket,stock_offer,anchor,container};
        if !self.dialogue_pending.lock().unwrap_or_else(|e|e.into_inner())
            .insert(p.uuid(),pending,self.clock_ms(),3000){
            event.replies.push(Text::literal("Mira: Ainda tenho um pedido pendente seu."));
        }
        Flow::Continue
    }
    fn standalone_models(&self,_cx:&RegistrationContext,event:&mut StandaloneModelsEvent<'_>){visual::register_models(event);}
    fn model_baking_completed(&self,host:&mut dyn ClientHost,_event:&mut ModelBakingCompletedEvent){visual::bake_complete(host);}
    fn register_entity_renderers(&self,_cx:&RegistrationContext,event:&mut RegisterEntityRenderersEvent<'_>){visual::register_renderer(event);}
}
