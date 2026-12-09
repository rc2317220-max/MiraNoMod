//! Read-only engineering entry point; no permission to construct is granted.
use mod_api::*;
use crate::engineering::{self,Farm};

#[cfg(not(mira_legacy_sdk_check))]
pub fn advise(host:&mut dyn ServerHost,e:EntityRef,kind:Farm,pack:&crate::pack::Inventory)->String {
    use crate::engineering::{Bounds,Survey,Rules,SiteKind};
    use std::ops::ControlFlow;
    let Some(level)=e.level(host).filter(|l|l.in_place(host)) else{
        return "Mira: Não consegui verificar o mundo para planejar a farm.".into();
    };
    if let Farm::Technical(goal)=kind {return advise_technical(host,e,level,goal,pack);}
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
        let mut reply=format!("Mira: Observei {} aldeões e comparei plataformas. A candidata ({x}, {y}, {z}) até ({xx}, {y}, {zz}) cruza a região de geração de {} deles; {} pares de superfícies locais ainda podem competir. São apenas hipóteses geométricas: preciso confirmar espaço para golems, camas, sono, pânico ou socialização, transporte, coleta e autorização. Não construí nada.",villagers.len(),best.geometry.villagers_with_platform,best.geometry.competing_pairs);
        if let Some(floor)=engineering::layout::platform(best.platform.min(),best.platform.max(),false){
            if floor.blocks.iter().all(|p|p.at[1]>=min_y&&p.at[1]<max_y_exclusive&&Bounds::new(p.at,p.at).is_some_and(within)){
                reply.push_str(&format!(" Orçamento geométrico inicial do piso abaixo do plano de spawn: {} blocos. Ainda não inclui transporte, aldeões, camas, proteção e coleta.",floor.blocks.len()));
            }
        }
        return reply;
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
    let biome=level.biome_at(host,origin);
    let terrain=engineering::catalog::Terrain::from_biome(biome.as_deref());
    let mut line=format!("Mira: Comparei {} alternativas a partir de {} apoios visíveis. Detectei {} pontos cobertos sem luz de bloco ou céu ({} leituras incertas). Minha hipótese inicial é {}.",ranked.len(),anchors.len(),competitors.len(),uncertain_light,describe(best));
    if let Some(other)=ranked.iter().find(|c|c.kind!=best.kind) {
        let label=if other.kind==SiteKind::Elevated{"elevada"}else{"próxima ao chão"};
        line.push_str(&format!(" Alternativa {label}: {}.",describe(other)));
    }
    line.push_str(&format!(" Bioma local: {}. {}",terrain.label(),match terrain{
        engineering::catalog::Terrain::Ocean=>"Considerarei o oceano como alternativa, mas cavernas submersas e afogados precisam ser verificados.",
        engineering::catalog::Terrain::Plains=>"Compararei o custo da plataforma elevada com iluminação de superfícies e cavernas.",
        engineering::catalog::Terrain::Mountain=>"Avaliarei o desnível natural e possíveis superfícies concorrentes.",
        _=>"Amostra de bioma não prova isolamento.",
    }));
    if let Some(shell)=engineering::layout::platform(best.spawn.min(),[best.spawn.max()[0],best.spawn.min()[1],best.spawn.max()[2]],true){
        // Include the extra one-block perimeter in the border check. These
        // coordinates are geometric only, not confirmed clear/authorized.
        let inside=|p|Bounds::new(p,p).is_some_and(within)&&p[1]>=min_y&&p[1]<max_y_exclusive;
        if shell.blocks.iter().all(|p|inside(p.at))&&shell.reserved.iter().copied().all(inside){
            use engineering::layout::Part;
            let bill=shell.bill();let count=|p|bill.get(&p).copied().unwrap_or(0);
            line.push_str(&format!(" Casca candidata: {} blocos de piso, {} de teto, {} de parede e {} células internas reservadas. Faltam canais, abate, controle de luz, proteção anti-spawn, acesso, coleta e espaço confirmado; não é uma farm pronta.",count(Part::Floor),count(Part::Roof),count(Part::Wall),shell.reserved.len()));
        }
    }
    if kind==Farm::Gunpowder{line.push_str(" Para pólvora ainda preciso projetar seleção de creepers e coleta.");}
    line.push_str(" Não conheço todas as cavernas, a cota máxima do terreno, a distância de simulação, os demais jogadores nem as permissões. Preciso verificar esses dados e a geometria completa; não alterei o mundo.");
    line
}
#[cfg(mira_legacy_sdk_check)]
pub fn advise(_host:&mut dyn ServerHost,_e:EntityRef,_kind:Farm,_pack:&crate::pack::Inventory)->String {
    "Mira: Sensores de engenharia indisponíveis no SDK legado.".into()
}

/// Local observations only. No chunk loads, hidden-block enumeration, seed reads
/// or world edits. The ray returns the first intersected block or water cell.
/// The result is deliberately incomplete and expires after the advice.
#[cfg(not(mira_legacy_sdk_check))]
fn advise_technical(host:&mut dyn ServerHost,e:EntityRef,level:LevelRef,goal:engineering::catalog::Goal,pack:&crate::pack::Inventory)->String {
    use engineering::catalog::{self,Dimension,Environment,Terrain,Goal,Status};
    let Some(origin)=e.position(host).and_then(crate::perception::cell)else{return "Mira: Minha posição não foi confirmada.".into();};
    let Some(eye)=e.eye_position(host)else{return "Mira: Minha visão não foi confirmada.".into();};
    let dimension=Dimension::parse(level.dimension().id(host));
    // Keep an owned biome snapshot across later mutable host operations.
    let biome=level.biome_at(host,origin).map(|id|id.to_string());
    let terrain=Terrain::from_biome(biome.as_deref());
    let mut supports=0;
    let mut dark_cells=0;
    let mut anchors=Vec::new();
    let mut lighting=Vec::new();
    let mut competitors=Vec::new();
    let mut unknown_light=0;
    for dx in [-4_i32,-2,0,2,4]{
        for dz in [-4_i32,-2,0,2,4]{
            for dy in [0_i32,-1,1]{
                let (Some(x),Some(y),Some(z))=(origin[0].checked_add(dx),origin[1].checked_add(dy),origin[2].checked_add(dz))else{continue;};
                let p=[x,y,z];
                if !crate::perception::walk_cell(host,level,eye,p,None){continue;}
                supports+=1;
                if anchors.len()<16{anchors.push(p);}
                match (level.brightness(host,LightLayer::Block,p),level.brightness(host,LightLayer::Sky,p)){
                    (Some(0),Some(0))=>{dark_cells+=1;lighting.push((p,true));if let Some(b)=engineering::Bounds::new(p,p){competitors.push(b);}},
                    (Some(_),Some(_))=>lighting.push((p,false)),
                    _=>unknown_light+=1,
                }
                break;
            }
        }
    }
    // At most 147 rays. Probe nearby ground and eye-level surfaces; only the
    // first hit is inspected. Seeing water or a spawner is positive evidence,
    // while seeing none is not evidence of absence.
    let mut water=Vec::new();
    let mut soil=Vec::new();
    let mut spawners=Vec::new();
    let mut ray_unknown=0usize;
    let mut hits=std::collections::BTreeMap::new();
    for dx in -3_i32..=3{
        for dz in -3_i32..=3{
            for dy in [-1_i32,0,1]{
                let (Some(x),Some(y),Some(z))=(origin[0].checked_add(dx),origin[1].checked_add(dy),origin[2].checked_add(dz))else{continue;};
                let target=[f64::from(x)+0.5,f64::from(y)+0.5,f64::from(z)+0.5];
                match level.clip(host,eye,target,ClipBlock::Outline,ClipFluid::Water,CollisionContext::Empty){
                    Ok(ClipOutcome::Hit(hit)) if !hit.miss&&!hit.inside&&!hit.world_border=>{
                        let id=level.block(host,hit.block).and_then(|b|b.id(host));
                        // Store observations, never registry strings borrowed from host.
                        if let Some(id)=id{hits.insert(hit.block,(id=="minecraft:water",id=="minecraft:spawner"));}
                        match id{
                        Some("minecraft:water")=>{if !water.contains(&hit.block){water.push(hit.block);}},
                        Some("minecraft:sand"|"minecraft:red_sand"|"minecraft:dirt"|"minecraft:grass_block"|"minecraft:mud")=>{if !soil.contains(&hit.block){soil.push(hit.block);}},
                        Some("minecraft:spawner")=>{if !spawners.contains(&hit.block){spawners.push(hit.block);}},
                        None=>ray_unknown+=1,
                        _=>{},
                    }},
                    Ok(ClipOutcome::Miss)=>{},
                    _=>ray_unknown+=1,
                }
            }
        }
    }
    // Cane needs actual cardinal-adjacent water at the substrate height.
    // Limit proposals to loaded, visible air inside known world bounds.
    let bounds=level.world_border(host).filter(|b|b.iter().all(|v|v.is_finite()));
    let vertical=level.height(host).and_then(|(min,h)|min.checked_add(h).map(|max|(min,max)));
    let mut known_air=std::collections::BTreeMap::new();
    let mut clearance_budget=320usize;
    let mut clear=|p:[i32;3]| {
            if let Some(&v)=known_air.get(&p){return v;}
            if clearance_budget==0{return false;}
            clearance_budget-=1;
            let result=(||{
            let Some(b)=bounds else{return false;};
            let Some((min,max))=vertical else{return false;};
            let [x,y,z]=p;
            y>=min&&y<max&&f64::from(x)>=b[0]&&f64::from(z)>=b[1]
                &&f64::from(x)+1.<=b[2]&&f64::from(z)+1.<=b[3]
                &&matches!(level.block(host,p).and_then(|k|k.id(host)),Some("minecraft:air"|"minecraft:cave_air"))
                &&level.line_of_sight(host,eye,p.map(|v|f64::from(v)+0.5))==Some(true)
            })();
            known_air.insert(p,result);
            result
    };
    let sites=if goal==Goal::Cane&&dimension==Dimension::Overworld{
        catalog::cane_sites(&soil,&water,&mut clear)
    }else{Vec::new()};
    let automatic=if goal==Goal::Cane{
        engineering::layout::cane_automatic(&sites,&mut clear)
    }else{engineering::layout::Draft::default()};
    let peaceful=level.difficulty(host)==Some("peaceful");
    let monsters_blocked=peaceful||level.spawn_flags(host).is_some_and(|f|!f.monsters)
        ||level.spawn_limits(host).is_some_and(|f|f.monster==0)
        ||matches!(level.game_rule(host,"minecraft:spawn_mobs"),Ok(Some(GameRuleValue::Bool(false))));
    let env=Environment{dimension,terrain,dark_cells,water_cells:water.len(),supports,spawners:spawners.len(),cane_sites:sites.len(),monsters_blocked,peaceful};
    let ranked=catalog::rank(goal,&env);
    // Store only observed cells. Historical hints are never passed to the
    // current ranking, clearance or permission checks.
    let mut memory_note=String::new();
    // Identity lookup needs &mut ServerHost. Finish it before borrowing registry
    // or world data; the observations above contain only owned coordinates/flags.
    let owner=crate::body::registered_identity(host,e).map(|id|id.owner);
    if let (Some(world),Some(owner),Some(dim),Some(tick))=(host.world_dir(),owner,level.dimension().id(host),level.game_time(host).and_then(|t|u64::try_from(t).ok())){
        use engineering::memory::{Memory,Kind};
        match Memory::load(&world,owner){
            Ok(mut m)=>{
                let before=m.clone();m.rewind(dim,tick);
                for (&p,&(is_water,is_spawner)) in &hits{
                    m.observe(dim,p,Kind::Water,is_water,tick);
                    m.observe(dim,p,Kind::Spawner,is_spawner,tick);
                }
                for &(p,dark) in &lighting{m.observe(dim,p,Kind::Dark,dark,tick);}
                let dark:Vec<_>=lighting.iter().filter_map(|(p,d)|d.then_some(*p)).collect();
                for (kind,excluded,label) in [(Kind::Spawner,&spawners,"um spawner"),(Kind::Water,&water,"água"),(Kind::Dark,&dark,"uma superfície escura coberta")]{
                    if let Some(h)=m.nearest(dim,origin,kind,tick,excluded){
                        let [x,y,z]=h.at;
                        memory_note.push_str(&format!(" Lembro de ter visto {label} em ({x}, {y}, {z}) há {} ticks; preciso revisitar para confirmar.",h.age));
                    }
                }
                if m!=before{
                    if m.save(&world).is_ok(){memory_note.push_str(" Registrei as novas observações nesta dimensão.");}
                    else{memory_note.push_str(" Não consegui salvar a memória de farms.");}
                }
            },
            Err(_)=>memory_note.push_str(" Memória de farms indisponível; não sobrescrevi o arquivo."),
        }
    }
    let mut out=format!("Mira: Estou no {} ({}, bioma {}). Observei {supports} apoios acessíveis, {dark_cells} pontos escuros cobertos, {} células de água e {} spawners visíveis. {unknown_light} leituras de luz e {ray_unknown} raios inconclusivos. Comparei {} métodos; o levantamento é local e incompleto.",
        dimension.label(),terrain.label(),biome.as_deref().unwrap_or("desconhecido"),water.len(),spawners.len(),ranked.len());
    for (i,r) in ranked.iter().take(3).enumerate(){
        out.push_str(&format!(" {}. {} ({}): {}. Preciso {}.",i+1,r.method.name,r.status.label(),r.reason,r.method.checks));
    }
    // XP, bones, string and hybrid objectives now use the actual bounded
    // 24/128 geometry solver, not just a list of method names.
    if dimension==Dimension::Overworld&&!monsters_blocked&&matches!(goal,Goal::Xp|Goal::GunpowderXp|Goal::Bones|Goal::String){
        if let (Some((min_y,max_y_exclusive)),Some(b))=(vertical,bounds){
            let rules=engineering::Rules{min_y,max_y_exclusive,..engineering::Rules::JAVA_OVERWORLD_HYPOTHESIS};
            let survey=engineering::Survey{anchors:&anchors,competitors:&competitors,competition_complete:false,terrain_ceiling:None,other_players:&[],rules};
            let within=|p:[i32;3]|p[1]>=min_y&&p[1]<max_y_exclusive&&f64::from(p[0])>=b[0]&&f64::from(p[2])>=b[1]&&f64::from(p[0])+1.<=b[2]&&f64::from(p[2])+1.<=b[3];
            if let Ok(candidates)=engineering::rank(&survey,4){
                for c in candidates{
                    if ![c.mob_path.min(),c.mob_path.max(),c.afk].into_iter().all(within){continue;}
                    let lo=c.spawn.min();let hi=c.spawn.max();
                    let Some(shell)=engineering::layout::platform(lo,[hi[0],lo[1],hi[2]],true)else{continue;};
                    if !shell.blocks.iter().all(|p|within(p.at))||!shell.reserved.iter().copied().all(within){continue;}
                    let [x,y,z]=lo;let [ax,ay,az]=c.afk;
                    out.push_str(&format!(" Alternativa geométrica natural: piso de spawn a partir de ({x}, {y}, {z}), AFK ({ax}, {ay}, {az}), {} blocos na casca candidata e {} pontos escuros observados concorrentes. Não inclui abate, XP, canais ou filtro de espécie.",shell.blocks.len(),c.observed_competitors));
                    break;
                }
            }
        }
    }
    if matches!(goal,Goal::Xp|Goal::Spawner|Goal::Bones|Goal::String|Goal::Blaze)&&!peaceful{
        if let Some(&[x,y,z])=spawners.first(){
            if let (Some(lo),Some(hi),Some(bottom),Some(top),Some(zlo),Some(zhi),Some((min,max)))=(x.checked_sub(4),x.checked_add(4),y.checked_sub(2),y.checked_add(2),z.checked_sub(4),z.checked_add(4),vertical){
                if bottom>=min&&top<max&&bounds.is_some_and(|b|f64::from(lo)>=b[0]&&f64::from(zlo)>=b[1]&&f64::from(hi)+1.<=b[2]&&f64::from(zhi)+1.<=b[3]){
                    out.push_str(&format!(" Spawner observado em ({x}, {y}, {z}): investigaria um volume inicial de 9×5×9, de ({lo}, {bottom}, {zlo}) a ({hi}, {top}, {zhi}). A espécie, paredes e remoções de terreno ainda precisam ser verificadas. Não escavarei o spawner."));
                }
            }
        }
    }
    if !ranked.iter().any(|r|r.status==Status::Local){out.push_str(" Ainda não tenho evidência positiva suficiente para recomendar um candidato local.");}
    if !sites.is_empty(){
        let coords=sites.iter().take(6).map(|[x,y,z]|format!("({x}, {y}, {z})")).collect::<Vec<_>>().join(", ");
        out.push_str(&format!(" Para cana, gerei {} posições iniciais junto à água existente: {coords}. Verificarei altura final, sobrevivência do bloco e acesso antes de plantar.",sites.len()));
        if automatic.modules>0{
            use engineering::layout::Part;
            let bill=automatic.bill();
            let count=|p|bill.get(&p).copied().unwrap_or(0);
            out.push_str(&format!(" Para automatizar parte da margem, projetei {} módulos sem sobreposição, com {} canas, {} pistões, {} observadores, {} blocos sólidos e {} pós de redstone. A coleta e a alimentação de materiais ainda não fazem parte desse orçamento.",automatic.modules,count(Part::Cane),count(Part::Piston),count(Part::Observer),count(Part::Solid),count(Part::Dust)));
            let mut deficits=Vec::new();let mut known=true;
            for (part,id,label) in [(Part::Cane,"minecraft:sugar_cane","canas"),(Part::Piston,"minecraft:piston","pistões"),(Part::Observer,"minecraft:observer","observadores"),(Part::Dust,"minecraft:redstone","redstone"),(Part::Solid,"minecraft:cobblestone","pedregulhos")]{
                match pack.farm_stock(host,e,id){
                    Some(n)=>{let missing=count(part).saturating_sub(n as usize);if missing>0{deficits.push(format!("{missing} {label}"));}},
                    None=>{known=false;},
                }
            }
            if known{if deficits.is_empty(){out.push_str(" A mochila contém os componentes listados (pedregulho como sólido).");}else{out.push_str(&format!(" Déficit na mochila para esses módulos: {}.",deficits.join(", ")));}}
            else{out.push_str(" Estoque ainda não confirmado.");}
            if let Some(p)=automatic.blocks.iter().find(|p|p.part==Part::Piston){
                if let Some([dx,_,dz])=p.facing{let [x,y,z]=p.at;out.push_str(&format!(" Primeiro pistão em ({x}, {y}, {z}) voltado para ({dx}, 0, {dz})."));}
            }
            out.push_str(" O circuito de colheita é hipótese: validar pulsos, suporte, quedas de itens e acesso antes de executar.");
        }else{
            out.push_str(" Não consegui confirmar espaço livre para um módulo automático; manteria colheita manual ou examinaria outra margem.");
        }
    }
    if goal==Goal::Cane&&!sites.is_empty(){out.push_str(" Posso tentar plantar uma cana da minha mochila no solo que você indicar perto de mim. Olhe para o topo do solo e diga: @Mira, plante uma cana no bloco que estou olhando.");}
    out.push_str(&memory_note);
    out.push_str(" Não confirmei cavernas ocultas, estruturas completas, mob cap, jogadores reais, materiais, permissões ou rendimento. Não construí nada.");
    out
}
