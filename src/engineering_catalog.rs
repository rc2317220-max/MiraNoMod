//! Offline technical farm selection. General Java mechanics are hypotheses until
//! calibrated against the pinned engine. Positive local evidence is not proof
//! of a complete survey, permissions, buildability, or production.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Xp, Cane, Bamboo, Cactus, Kelp, Trees, Mushrooms, Honey, Wool, Food,
    Gold, Slime, Guardians, Endermen, Blaze, WitherSkeleton, Raid, Shulker,
    Spawner, Bones, String, Copper, Emerald, Barter, Stone, Basalt, Obsidian,
    Dripstone, Moss, Snow, Ice, Eggs, Ink, GunpowderXp, Villagers, Lava,
}
pub fn parse(s:&str)->Option<Goal>{
    use Goal::*;
    Some(match s {
        "xp"|"experiência"|"experiencia"=>Xp,
        "cana"|"cana-de-açúcar"|"cana de açúcar"|"cana-de-acucar"=>Cane,
        "bambu"=>Bamboo,"cacto"|"cactos"=>Cactus,"algas"|"kelp"=>Kelp,
        "árvores"|"arvores"|"madeira"=>Trees,"cogumelos"=>Mushrooms,
        "mel"|"favo"|"favos"=>Honey,"lã"|"la"=>Wool,"comida"|"alimentos"=>Food,
        "ouro"=>Gold,"slime"|"slimes"|"bola de slime"=>Slime,
        "guardiões"|"guardioes"|"prismarina"=>Guardians,
        "enderman"|"endermans"|"pérolas"|"perolas"=>Endermen,
        "blaze"|"blazes"=>Blaze,"wither skeleton"|"esqueletos do wither"=>WitherSkeleton,
        "raid"|"raids"|"totens"|"totem"=>Raid,"shulker"|"shulkers"=>Shulker,
        "spawner"|"spawners"=>Spawner,"ossos"|"esqueletos"=>Bones,
        "linha"|"linhas"|"aranhas"=>String,"cobre"=>Copper,"esmeraldas"|"esmeralda"=>Emerald,
        "trocas com piglins"|"bartering"=>Barter,"pedra"|"pedregulho"=>Stone,
        "basalto"=>Basalt,"obsidiana"=>Obsidian,"estalactites"|"espeleotemas"=>Dripstone,
        "musgo"=>Moss,"neve"=>Snow,"gelo"=>Ice,"ovos"=>Eggs,"tinta"|"lulas"=>Ink,
        "xp e pólvora"|"pólvora e xp"|"xp e polvora"|"polvora e xp"=>GunpowderXp,
        "aldeões"|"aldeoes"=>Villagers,"lava"=>Lava,_=>return None,
    })
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Dimension{Overworld,Nether,End,Unknown}
impl Dimension{
    pub fn parse(id:Option<&str>)->Self{match id{
        Some("minecraft:overworld")=>Self::Overworld,Some("minecraft:the_nether")=>Self::Nether,
        Some("minecraft:the_end")=>Self::End,_=>Self::Unknown,
    }}
    pub fn label(self)->&'static str{match self{Self::Overworld=>"Overworld",Self::Nether=>"Nether",Self::End=>"End",Self::Unknown=>"dimensão desconhecida"}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Terrain{Ocean,Plains,Swamp,Cave,Mountain,Cold,Other,Unknown}
impl Terrain{
    pub fn from_biome(id:Option<&str>)->Self{
        match id{
            Some("minecraft:ocean"|"minecraft:deep_ocean"|"minecraft:warm_ocean"|"minecraft:lukewarm_ocean"|"minecraft:deep_lukewarm_ocean"|"minecraft:cold_ocean"|"minecraft:deep_cold_ocean"|"minecraft:frozen_ocean"|"minecraft:deep_frozen_ocean")=>Self::Ocean,
            Some("minecraft:plains"|"minecraft:sunflower_plains")=>Self::Plains,
            Some("minecraft:swamp"|"minecraft:mangrove_swamp")=>Self::Swamp,
            Some("minecraft:lush_caves"|"minecraft:dripstone_caves"|"minecraft:deep_dark")=>Self::Cave,
            Some("minecraft:jagged_peaks"|"minecraft:frozen_peaks"|"minecraft:stony_peaks"|"minecraft:windswept_hills"|"minecraft:windswept_gravelly_hills"|"minecraft:meadow"|"minecraft:grove"|"minecraft:snowy_slopes")=>Self::Mountain,
            Some("minecraft:snowy_plains"|"minecraft:ice_spikes"|"minecraft:snowy_taiga")=>Self::Cold,
            Some(_)=>Self::Other,None=>Self::Unknown,
        }
    }
    pub fn label(self)->&'static str{match self{Self::Ocean=>"oceano",Self::Plains=>"planície",Self::Swamp=>"pântano",Self::Cave=>"bioma subterrâneo",Self::Mountain=>"montanha",Self::Cold=>"bioma frio",Self::Other=>"outro bioma",Self::Unknown=>"bioma desconhecido"}}
}
#[derive(Clone,Copy,Debug)]
pub struct Environment{
    pub dimension:Dimension,pub terrain:Terrain,
    pub dark_cells:usize,pub water_cells:usize,pub supports:usize,
    pub spawners:usize,pub cane_sites:usize,pub monsters_blocked:bool,pub peaceful:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Preference{None,Ocean,Ground,Elevated,Water,Swamp,Cave,Spawner,Cold,Cane}
#[derive(Clone,Copy,Debug)]
pub struct Method{
    pub name:&'static str,pub goals:&'static [Goal],
    /// None means potentially dimension-independent, not universally legal.
    pub dimension:Option<Dimension>,pref:Preference,
    pub natural_hostile:bool,pub complexity:u8,pub checks:&'static str,
}
use Goal::*;
use Dimension::{Overworld,Nether,End};
use Preference::{None as Neutral,Ocean,Ground,Elevated,Water,Swamp,Cave,Spawner as NearSpawner,Cold,Cane as Shore};
macro_rules! method{($name:literal,[$($g:ident),+],$dim:expr,$pref:expr,$hostile:expr,$cost:expr,$checks:literal)=>{
    Method{name:$name,goals:&[$($g),+],dimension:$dim,pref:$pref,natural_hostile:$hostile,complexity:$cost,checks:$checks}
}}
pub static METHODS:&[Method]=&[
    method!("mob trap elevada", [Xp,Bones,String,GunpowderXp],Some(Overworld),Elevated,true,3,"confirmar distância AFK, cap, teto escuro, seleção de espécies, fluxo e abate com crédito de XP"),
    method!("mob trap de superfície",[Xp,Bones,String,GunpowderXp],Some(Overworld),Ground,true,2,"mapear e iluminar superfícies concorrentes e cavernas; separar aranhas e verificar abate com crédito de XP"),
    method!("mob trap oceânica",[Xp,Bones,String,GunpowderXp],Some(Overworld),Ocean,true,3,"verificar oceano real, cavernas e afogados; altura AFK, transporte e crédito de XP"),
    method!("spawner convencional",[Xp,Spawner,Bones,String],Some(Overworld),NearSpawner,false,1,"identificar espécie e ativação por jogador; validar sala, fluxo e limite de entidades; esqueletos para ossos ou aranhas para linha"),
    method!("endermans no End",[Xp,Endermen],Some(End),Elevated,true,3,"confirmar acesso ao End, isolamento, atração segura, altura da queda e abate com crédito"),
    method!("guardiões em monumento",[Xp,Guardians],Some(Overworld),Ocean,true,4,"localizar monumento e volume válido, confirmar água e transporte; proteger contra fadiga e definir abate"),
    method!("piglins zumbificados no Nether",[Gold,Xp],Some(Nether),Neutral,true,4,"confirmar bioma, plataforma adequada, geração e abate com crédito; não presumir XP por morte automática"),
    method!("blazes de fortaleza",[Xp,Blaze],Some(Nether),NearSpawner,false,3,"localizar spawner de blaze, validar ativação, proteção contra fogo e transporte sem água"),
    method!("esqueletos do wither",[WitherSkeleton,Bones],Some(Nether),Neutral,true,4,"localizar volume de fortaleza, confirmar bioma, plataformas, altura e abate"),
    method!("slimes de pântano",[Slime],Some(Overworld),Swamp,true,2,"confirmar altura, fase lunar, luz, concorrência e transporte"),
    method!("slimes de chunk",[Slime],Some(Overworld),Cave,true,4,"identificar chunk por observação legítima ou informação autorizada; verificar altura, espaço e concorrência"),
    method!("raid por aldeia",[Raid,Emerald],Some(Overworld),Ground,false,4,"confirmar aldeão e ponto de interesse, frascos ominosos, regras de raid e segurança; não reutilizar regras antigas"),
    method!("duplicação natural de shulkers",[Shulker],None,Neutral,false,4,"obter shulkers, testar teleporte e reprodução por projétil; validar versão e não gerar entidades artificialmente"),
    method!("cana em margem",[Cane],Some(Overworld),Shore,false,1,"verificar substrato, água adjacente, altura livre e random ticks; colher acima da base"),
    method!("cana modular irrigada",[Cane],Some(Overworld),Ground,false,3,"projetar canais contidos, solo, observers/pistões e coleta; confirmar materiais e permissão"),
    method!("bambu vertical modular",[Bamboo],None,Ground,false,2,"confirmar substrato, luz, altura, random ticks e colheita sem destruir base"),
    method!("cactos com quebra por vizinho",[Cactus],None,Ground,false,2,"confirmar areia, espaço lateral, bloco de quebra e coleta sem destruir itens"),
    method!("algas com colheita e água",[Kelp,Xp],Some(Overworld),Water,false,2,"confirmar coluna de água, colheita, fluxo e combustível; XP somente por fundição/retirada apropriada"),
    method!("fundição com cactos",[Xp],None,Ground,false,3,"obter cactos e combustível, armazenar XP do forno e retirar manualmente; verificar regras da versão"),
    method!("árvores replantáveis",[Trees],None,Ground,false,2,"confirmar espécie, substrato, luz, altura e espaço; coletar mudas e replantar"),
    method!("cogumelos em área controlada",[Mushrooms],None,Cave,false,2,"confirmar substrato, luz, espaço e método de multiplicação"),
    method!("colmeias com coleta",[Honey],Some(Overworld),Ground,false,3,"localizar abelhas e flores, proteger colmeia, confirmar dispenser e coleta"),
    method!("ovelhas e tosquia",[Wool],Some(Overworld),Ground,false,2,"localizar ovelhas, grama renovável, tosquia e coleta"),
    method!("cultivo irrigado",[Food],Some(Overworld),Water,false,1,"confirmar sementes, solo, água, iluminação e colheita"),
    method!("criação de animais",[Food],Some(Overworld),Ground,false,1,"confirmar animais, alimento, espaço seguro e coleta"),
    method!("afogados",[Copper],Some(Overworld),Water,true,3,"confirmar geração ou conversão, bioma, condições de drop de cobre e crédito de abate"),
    method!("trocas com aldeões",[Emerald],Some(Overworld),Ground,false,2,"confirmar aldeões, profissões, estoques e recursos renováveis para troca"),
    method!("trocas com piglins",[Barter],Some(Nether),Neutral,false,2,"confirmar piglins adultos, contenção, ouro e coleta; evitar piglins zumbificados"),
    method!("gerador de pedregulho/pedra",[Stone],Some(Overworld),Water,false,2,"confirmar contato correto de lava e água, contenção, coleta e mineração real"),
    method!("gerador de basalto",[Basalt],None,Neutral,false,2,"confirmar lava, gelo azul, terra das almas e geometria; minerar realmente"),
    method!("obsidiana de fontes de lava",[Obsidian],Some(Overworld),Water,false,3,"confirmar fontes renováveis de lava, água, picareta adequada e contenção; sem duplicação"),
    method!("espeleotema renovável",[Dripstone],Some(Overworld),Cave,false,2,"confirmar água acima, bloco de suporte e espaço de crescimento"),
    method!("lava por gotejamento",[Lava],Some(Overworld),Neutral,false,2,"confirmar lava fonte, bloco, espeleotema pontiagudo e caldeirão; não presumir taxa"),
    method!("musgo e farinha de osso",[Moss],Some(Overworld),Ground,false,3,"confirmar substratos convertíveis, suprimento de farinha de osso e coleta"),
    method!("neve de golem",[Snow],Some(Overworld),Cold,false,1,"confirmar temperatura e regra de deposição, proteger golem e usar ferramenta"),
    method!("gelo renovável",[Ice],Some(Overworld),Cold,false,2,"confirmar temperatura e exposição ao céu, luz, fonte de água e toque suave"),
    method!("galinhas e ovos",[Eggs,Food],Some(Overworld),Ground,false,1,"confirmar galinhas, contenção e coleta; criação sem superlotação"),
    method!("lulas em água",[Ink],Some(Overworld),Water,false,3,"confirmar bioma, altura, volume de água, geração e coleta; distinguir lula brilhante"),
    method!("reprodução de aldeões",[Villagers],Some(Overworld),Ground,false,2,"confirmar aldeões, camas válidas, comida, espaço e transporte"),
];
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Status{Local,Investigate,Travel,Blocked}
impl Status{pub fn label(self)->&'static str{match self{Self::Local=>"candidato local",Self::Investigate=>"investigar",Self::Travel=>"outra dimensão",Self::Blocked=>"bloqueado pelas condições atuais"}}}
#[derive(Clone,Copy,Debug)]
pub struct Ranked{pub method:&'static Method,pub status:Status,pub score:i32,pub reason:&'static str}
fn local_fit(p:Preference,e:&Environment)->(i32,&'static str){match p{
    Neutral=>(0,"nenhum requisito ambiental específico confirmado"),
    Ocean if e.terrain==Terrain::Ocean=>(5,"bioma oceânico observado; cavernas submersas continuam desconhecidas"),
    Ground if e.terrain==Terrain::Plains&&e.supports>=4&&e.dark_cells==0=>(4,"apoios na planície; cavernas não examinadas"),
    Elevated if e.dark_cells>0||e.terrain==Terrain::Mountain=>(5,"elevação pode reduzir interferência observada; calcular volume AFK"),
    Water if e.water_cells>0=>(4,"água vista localmente; volume e fluxo ainda incertos"),
    Swamp if e.terrain==Terrain::Swamp=>(5,"bioma de pântano observado; verificar condições de slime"),
    Cave if e.terrain==Terrain::Cave||e.dark_cells>0=>(3,"ambiente subterrâneo ou escuro observado; investigar geometria e espécie"),
    NearSpawner if e.spawners>0=>(6,"spawner visto; espécie e ativação ainda desconhecidas"),
    Cold if e.terrain==Terrain::Cold||e.terrain==Terrain::Mountain=>(3,"bioma frio ou montanhoso; temperatura local ainda precisa ser confirmada"),
    Shore if e.cane_sites>0=>(6,"substrato com água adjacente e duas células livres observadas"),
    Elevated=>(1,"elevação é alternativa geométrica; concorrência desconhecida"),
    Ground if e.dark_cells>0=>(-2,"pontos escuros concorrentes observados; verificar iluminação"),
    Ocean|Swamp|Cold|NearSpawner|Shore|Water|Cave=>(-1,"pré-condição ambiental ainda não observada"),
    Ground=>(0,"espaço e acesso completos ainda não confirmados"),
}}
pub fn rank(goal:Goal,e:&Environment)->Vec<Ranked>{
    let mut out=Vec::new();
    for m in METHODS.iter().filter(|m|m.goals.contains(&goal)){
        let (fit,reason)=local_fit(m.pref,e);
        let (status,score,reason)=if e.dimension==Dimension::Unknown {
            (Status::Investigate,0,"dimensão desconhecida")
        }else if m.dimension.is_some_and(|d|d!=e.dimension){
            (Status::Travel,0,"requer acesso a outra dimensão; destino não confirmado")
        }else if (m.natural_hostile&&e.monsters_blocked)||(e.peaceful&&(m.natural_hostile||matches!(m.name,"spawner convencional"|"blazes de fortaleza"|"raid por aldeia"|"duplicação natural de shulkers"))){
            (Status::Blocked,0,"geração ou permanência de monstros bloqueada")
        }else{
            (if fit>0{Status::Local}else{Status::Investigate},fit*4-i32::from(m.complexity),reason)
        };
        out.push(Ranked{method:m,status,score,reason});
    }
    out.sort_by_key(|r|(r.status,std::cmp::Reverse(r.score),r.method.name));
    out
}
pub type Pos=[i32;3];
/// Only coordinates that were actually hit by a visibility ray may be supplied.
pub fn cane_sites(soil:&[Pos],water:&[Pos],mut free:impl FnMut(Pos)->bool)->Vec<Pos>{
    let mut out=Vec::new();
    for &p in soil.iter().take(128){
        if !water.iter().take(128).any(|w|w[1]==p[1]&&u64::from(w[0].abs_diff(p[0]))+u64::from(w[2].abs_diff(p[2]))==1){continue;}
        let (Some(y),Some(y2))=(p[1].checked_add(1),p[1].checked_add(2))else{continue;};
        let base=[p[0],y,p[2]];
        if free(base)&&free([p[0],y2,p[2]])&&!out.contains(&base){out.push(base);}
    }
    out.sort_unstable();out
}
#[cfg(test)]
mod tests{
    use super::*;
    fn env(terrain:Terrain)->Environment{Environment{dimension:Overworld,terrain,dark_cells:0,water_cells:0,supports:8,spawners:0,cane_sites:0,monsters_blocked:false,peaceful:false}}
    #[test] fn ocean_changes_xp_choice(){let e=env(Terrain::Ocean);assert_eq!(rank(Xp,&e)[0].method.name,"mob trap oceânica");}
    #[test] fn plains_changes_xp_choice(){let e=env(Terrain::Plains);assert_eq!(rank(Xp,&e)[0].method.name,"mob trap de superfície");}
    #[test] fn cave_competition_changes_xp_choice(){let mut e=env(Terrain::Plains);e.dark_cells=3;assert_eq!(rank(Xp,&e)[0].method.name,"mob trap elevada");}
    #[test] fn visible_spawner_beats_costly_mob_trap(){let mut e=env(Terrain::Cave);e.spawners=1;assert_eq!(rank(Xp,&e)[0].method.name,"spawner convencional");}
    #[test] fn disabled_monsters_never_local(){let mut e=env(Terrain::Ocean);e.monsters_blocked=true;assert!(rank(Xp,&e).iter().filter(|r|r.method.natural_hostile&&r.method.dimension==Some(Overworld)).all(|r|r.status==Status::Blocked));}
    #[test] fn peaceful_blocks_hostile_spawners(){let mut e=env(Terrain::Cave);e.spawners=1;e.peaceful=true;assert_eq!(rank(Xp,&e).iter().find(|r|r.method.name=="spawner convencional").unwrap().status,Status::Blocked);}
    #[test] fn no_spawner_inferred_from_cave(){let e=env(Terrain::Cave);assert_eq!(rank(Xp,&e).iter().find(|r|r.method.name=="spawner convencional").unwrap().status,Status::Investigate);}
    #[test] fn end_xp_requires_access(){let e=env(Terrain::Plains);assert_eq!(rank(Endermen,&e)[0].status,Status::Travel);}
    #[test] fn unknown_dimension_never_local(){let mut e=env(Terrain::Ocean);e.dimension=Dimension::Unknown;assert!(rank(Xp,&e).iter().all(|r|r.status==Status::Investigate));}
    #[test] fn slime_swamp_not_seed_claim(){let e=env(Terrain::Swamp);assert_eq!(rank(Slime,&e)[0].method.name,"slimes de pântano");}
    #[test] fn cane_requires_cardinal_water_and_clearance(){let soil=[[0,63,0],[2,63,0],[3,63,1],[5,63,0],[0,64,1]];let water=[[1,63,0],[4,63,0]];assert_eq!(cane_sites(&soil,&water,|p|p!=[2,65,0]),vec![[0,64,0],[5,64,0]]);}
    #[test] fn parser_preserves_negation_and_exact_scope(){assert_eq!(parse("xp e pólvora"),Some(GunpowderXp));assert_eq!(parse("cana de açúcar"),Some(Cane));assert_eq!(parse("xp e roube um baú"),None);assert_eq!(parse("não xp"),None);}
    #[test] fn catalogue_has_no_empty_requirements(){assert!(METHODS.iter().all(|m|!m.goals.is_empty()&&!m.checks.is_empty()));}
}
