//! Read-only engineering entry point; no permission to construct is granted.
use mod_api::*;
use crate::engineering::{self,Farm};

#[cfg(not(mira_legacy_sdk_check))]
pub fn advise(host:&dyn Host,e:EntityRef,kind:Farm)->String {
    use crate::engineering::{Bounds,Survey,Rules,SiteKind};
    use std::ops::ControlFlow;
    let Some(level)=e.level(host).filter(|l|l.in_place(host)) else{
        return "Mira: Não consegui verificar o mundo para planejar a farm.".into();
    };
    if level.dimension().id(host)!=Some("minecraft:overworld") {
        return "Mira: Ainda não tenho regras de engenharia verificadas para esta dimensão.".into();
    }
    let Some((min_y,height))=level.height(host)else{
        return "Mira: Não consegui confirmar os limites verticais do mundo.".into();
    };
    let Some(max_y_exclusive)=min_y.checked_add(height).filter(|&y|y>min_y)else{
        return "Mira: Limite vertical inválido.".into();
    };
    let rules=Rules{min_y,max_y_exclusive,..Rules::JAVA_OVERWORLD_HYPOTHESIS};
    let Some(border)=level.world_border(host).filter(|b|b.iter().all(|v|v.is_finite()))else{
        return "Mira: Não consegui confirmar a borda do mundo.".into();
    };
    let within=|b:Bounds| {
        let [x,_,z]=b.min().map(f64::from);
        let [xx,_,zz]=b.max().map(f64::from);
        x>=border[0]&&z>=border[1]&&xx+1.<=border[2]&&zz+1.<=border[3]
    };
    let Some(origin)=e.position(host).and_then(crate::perception::cell) else{
        return "Mira: Minha posição não foi confirmada.".into();
    };
    let Some(eye)=e.eye_position(host) else{return "Mira: Minha visão não foi confirmada.".into();};
    let Some(living)=host.living(e)else{return "Mira: Meu corpo não está disponível.".into();};
    if let Farm::Crop(crop)=kind {
        // At most 49 columns, same level and visible safe walking cells.
        // A crop is planted on the soil below the walking cell. We only
        // propose water locations: containment and permission remain unknown.
        let mut soil=Vec::new();
        for dx in -3_i32..=3 {
            for dz in -3_i32..=3 {
                let (Some(x),Some(z),Some(y))=(origin[0].checked_add(dx),origin[2].checked_add(dz),origin[1].checked_sub(1))else{continue;};
                let floor=[x,y,z];let feet=[x,origin[1],z];
                if !crate::perception::walk_cell(host,level,eye,feet,None){continue;}
                if !matches!(level.block(host,floor).and_then(|b|b.id(host)),Some("minecraft:dirt"|"minecraft:grass_block")){continue;}
                let light=level.brightness(host,LightLayer::Block,feet)
                    .and_then(|v|u8::try_from(v).ok()).filter(|v|*v<=15);
                soil.push(engineering::Soil{at:floor,block_light:light,water_candidate:true});
            }
        }
        let Ok(plan)=engineering::irrigate(&soil,&[],2)else{
            return format!("Mira: Examinei {} células de solo visível, mas ainda não encontrei uma disposição irrigável para {}. Preciso de mais área ou água.",soil.len(),crop.label());
        };
        let sources=plan.new_water.iter().map(|[x,y,z]|format!("({x}, {y}, {z})")).collect::<Vec<_>>().join(", ");
        return format!("Mira: Para {}, encontrei uma disposição com {} plantas, {} fontes de água propostas em {sources} e {} células sem irrigação. Preciso de {} itens para plantar, uma enxada e água. {} pontos precisam de verificação de luz noturna ou iluminação suplementar e {} têm luz desconhecida. Ainda preciso confirmar água, contenção, hidratação real, proteção, luz e ticks de crescimento. Não alterei nada.",
            crop.label(),plan.planting.len(),plan.new_water.len(),plan.unserved.len(),plan.planting.len(),plan.lighting_needed.len(),plan.lighting_unknown.len());
    }
    // Bounded visible walking cells only. A local surface sample is never
    // a terrain ceiling or evidence that no cave exists below.
    let mut anchors=Vec::new();
    let mut competitors=Vec::new();
    let mut uncertain_light=0usize;
    for (dx,dz) in [(0,0),(2,0),(-2,0),(0,2),(0,-2),(4,0),(-4,0),(0,4),(0,-4)] {
        for dy in [0,1,-1] {
            let (Some(x),Some(y),Some(z))=(origin[0].checked_add(dx),origin[1].checked_add(dy),origin[2].checked_add(dz)) else {continue;};
            let p=[x,y,z];
            if crate::perception::walk_cell(host,level,eye,p,None) {
                anchors.push(p);
                if kind!=Farm::Iron {
                    // Stored sky light zero distinguishes covered darkness
                    // from merely being outdoors at night. It is a possible
                    // competing cell, not proof that the engine spawns here.
                    match (level.brightness(host,LightLayer::Block,p),level.brightness(host,LightLayer::Sky,p)) {
                        (Some(0),Some(0))=>competitors.push(Bounds::new(p,p).expect("point bounds")),
                        (Some(_),Some(_))=>{},
                        _=>uncertain_light+=1,
                    }
                }
                break;
            }
        }
    }
    if anchors.is_empty(){return "Mira: Não encontrei um ponto de acesso seguro e visível. Preciso levantar o terreno antes de propor uma farm.".into();}
    if kind==Farm::Iron {
        let mut villagers=Vec::new();
        let mut remaining=48usize;
        let min=eye.map(|x|x-8.);let max=eye.map(|x|x+8.);
        let scan=level.visit_entities_in(host,min,max,&mut |other|{
            if remaining==0{return ControlFlow::Break(());}
            remaining-=1;
            if other.kind(host).and_then(|k|k.id(host)).is_some_and(|id|id.as_str()=="minecraft:villager")
                &&host.living(other).and_then(|l|l.alive(host))==Some(true)
                &&living.has_line_of_sight(host,other)==Some(true) {
                if let Some(p)=other.position(host).filter(|p|crate::dist(eye,*p)<=8.)
                    .and_then(crate::perception::cell){villagers.push(p);}
            }
            ControlFlow::Continue(())
        });
        if scan.is_err()||villagers.is_empty(){
            return format!("Mira: Encontrei {} pontos de acesso, mas nenhum aldeão vivo visível confirmado. Preciso localizar aldeões, camas e áreas de geração antes de projetar a farm de ferro.",anchors.len());
        }
        let external:Vec<_>=anchors.iter().filter_map(|&p|Bounds::new(p,p)).collect();
        let Ok(ranked)=engineering::rank_iron(&villagers,&external,rules)else{
            return "Mira: Não encontrei plataforma de ferro candidata dentro dos limites observados.".into();
        };
        let Some(best)=ranked.iter().find(|c|within(c.platform))else{
            return "Mira: As plataformas candidatas ultrapassam a borda do mundo.".into();
        };
        let [x,y,z]=best.platform.min();let [xx,_,zz]=best.platform.max();
        return format!("Mira: Observei {} aldeões e comparei plataformas. A candidata ({x}, {y}, {z}) até ({xx}, {y}, {zz}) cruza a região de geração de {} deles; {} pares de superfícies locais ainda podem competir. São apenas hipóteses geométricas: preciso confirmar espaço para golems, camas, sono, pânico ou socialização, transporte, coleta e autorização. Não construí nada.",villagers.len(),best.geometry.villagers_with_platform,best.geometry.competing_pairs);
    }
    // These are native read-only gates, not permission to spawn anything.
    if level.difficulty(host)==Some("peaceful")
        ||level.spawn_flags(host).is_some_and(|f|!f.monsters)
        ||level.spawn_limits(host).is_some_and(|f|f.monster==0)
        ||matches!(level.game_rule(host,"minecraft:spawn_mobs"),Ok(Some(GameRuleValue::Bool(false)))) {
        return "Mira: As condições atuais bloqueiam a geração natural de monstros. Uma farm convencional não produziria nessas condições; não vou propor uma construção como funcional.".into();
    }
    let survey=Survey{anchors:&anchors,competitors:&competitors,competition_complete:false,
        terrain_ceiling:None,other_players:&[],rules};
    let Ok(ranked)=engineering::rank(&survey,4) else{
        return "Mira: Não encontrei alternativa geométrica dentro dos limites de altura e distância. Preciso examinar outro local.".into();
    };
    let ranked:Vec<_>=ranked.into_iter().filter(|c|within(c.mob_path)
        &&Bounds::new(c.afk,c.afk).is_some_and(within)).collect();
    let Some(best)=ranked.first()else{return "Mira: As alternativas ultrapassam a borda do mundo.".into();};
    let describe=|c:&engineering::Candidate| {
        let [x,y,z]=c.spawn.min();let [ax,ay,az]=c.afk;
        format!("plataforma desde ({x}, {y}, {z}), AFK ({ax}, {ay}, {az}), acesso vertical {} blocos, {} pontos escuros observados na faixa de concorrência",c.access_height,c.observed_competitors)
    };
    let mut line=format!("Mira: Comparei {} alternativas a partir de {} apoios visíveis. Detectei {} pontos cobertos sem luz de bloco ou céu ({} leituras incertas). Minha hipótese inicial é {}.",ranked.len(),anchors.len(),competitors.len(),uncertain_light,describe(best));
    if let Some(other)=ranked.iter().find(|c|c.kind!=best.kind) {
        let label=if other.kind==SiteKind::Elevated{"elevada"}else{"próxima ao chão"};
        line.push_str(&format!(" Alternativa {label}: {}.",describe(other)));
    }
    if kind==Farm::Gunpowder{line.push_str(" Para pólvora ainda preciso projetar seleção de creepers e coleta.");}
    line.push_str(" Não conheço todas as cavernas, a cota máxima do terreno, a distância de simulação, os demais jogadores nem as permissões. Preciso verificar esses dados e a geometria completa; não alterei o mundo.");
    line
}
#[cfg(mira_legacy_sdk_check)]
pub fn advise(_host:&dyn Host,_e:EntityRef,_kind:Farm)->String {
    "Mira: Sensores de engenharia indisponíveis no SDK legado.".into()
}
