//! Read-only engineering entry point. No permission to construct is granted.
use mod_api::*;
use crate::engineering::{self,Farm,Survey,Rules,SiteKind};

pub fn advise(host:&dyn Host,e:EntityRef,kind:Farm)->String {
    let Some(level)=e.level(host).filter(|l|l.in_place(host)) else{
        return "Mira: Não consegui verificar o mundo para planejar a farm.".into();
    };
    if level.dimension().id(host)!=Some("minecraft:overworld") {
        return "Mira: Ainda não tenho regras de engenharia verificadas para esta dimensão.".into();
    }
    let Some(origin)=e.position(host).and_then(crate::perception::cell) else{
        return "Mira: Minha posição não foi confirmada.".into();
    };
    let Some(eye)=e.eye_position(host) else{return "Mira: Minha visão não foi confirmada.".into();};
    // Bounded, visible walking cells only. A local surface sample is never
    // a terrain ceiling or evidence that no cave exists below.
    let mut anchors=Vec::new();
    for (dx,dz) in [(0,0),(2,0),(-2,0),(0,2),(0,-2),(4,0),(-4,0),(0,4),(0,-4)] {
        for dy in [0,1,-1] {
            let (Some(x),Some(y),Some(z))=(origin[0].checked_add(dx),origin[1].checked_add(dy),origin[2].checked_add(dz)) else {continue;};
            let p=[x,y,z];
            if crate::perception::walk_cell(host,level,eye,p,None) {
                anchors.push(p);break;
            }
        }
    }
    if anchors.is_empty(){return "Mira: Não encontrei um ponto de acesso seguro e visível. Preciso levantar o terreno antes de propor uma farm.".into();}
    if kind==Farm::Iron {
        return format!("Mira: Encontrei {} pontos de acesso locais. Para ferro preciso localizar aldeões, camas, superfícies concorrentes na região de cada aldeão e verificar sono, pânico ou socialização e remoção de golems. A altura deve eliminar interferência, não seguir a regra de mobs comuns. Ainda não observei esses dados; não vou marcar a farm como viável.",anchors.len());
    }
    let survey=Survey{anchors:&anchors,competitors:&[],competition_complete:false,
        terrain_ceiling:None,other_players:&[],rules:Rules::JAVA_OVERWORLD_HYPOTHESIS};
    let Ok(ranked)=engineering::rank(&survey,4) else{
        return "Mira: Não encontrei alternativa geométrica dentro do modelo de altura e distância. Preciso examinar outro local.".into();
    };
    let describe=|c:&engineering::Candidate| {
        let [x,y,z]=c.spawn.min();let [ax,ay,az]=c.afk;
        format!("plataforma desde ({x}, {y}, {z}), ponto AFK ({ax}, {ay}, {az}), desnível de acesso {} blocos",c.access_height)
    };
    let mut line=format!("Mira: Comparei {} alternativas geométricas a partir de {} pontos visíveis. Opção inicial: {}.",ranked.len(),anchors.len(),describe(&ranked[0]));
    if let Some(other)=ranked.iter().find(|c|c.kind!=ranked[0].kind) {
        let label=if other.kind==SiteKind::Elevated{"elevada"}else{"próxima ao chão"};
        line.push_str(&format!(" Alternativa {label}: {}.",describe(other)));
    }
    if kind==Farm::Gunpowder{line.push_str(" Para pólvora ainda preciso projetar seleção de creepers e coleta.");}
    line.push_str(" São hipóteses, não projetos liberados: não conheço as cavernas ocultas, a altura máxima do terreno, a distância de simulação, os outros jogadores nem as permissões de construção. Preciso verificar esses dados e o transporte/coleta; não alterei o mundo.");
    line
}
