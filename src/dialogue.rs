//! First conservative PT-BR dialogue slice. No world mutations or I/O.
//! Address filtering always precedes interpretation; ordinary chat is ignored.
const MAX_CHAT_BYTES: usize = 1024;
const MENTION: &str = "@Mira";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    SelfHarm,
    AttackEntity,
    DestroyOrLoot,
    ExcessiveDemand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    Summon, Attention, Greeting, Follow, Stay, Autonomous, Status, ReceiveTool, ReturnTool, Transfer(crate::materials::Transfer), Pack(crate::materials::PackRequest), DynamicCraft(crate::craft_request::Request), Storage(crate::storage_contract::Request), Survey(crate::materials::Search), Recall(crate::materials::Search), Landmark(crate::landmarks::Request), Work(crate::work::Request), Build(crate::construction::Design), FarmPlan(crate::engineering::Farm), PlantCane, MarkBuild, ExecuteBuild, ExecuteBuildWithGather, Language(crate::language::Request), Refuse(Refusal), Experience, Suggest(&'static str), Clarify,
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '@'
        || matches!(c, '\u{0300}'..='\u{036f}' | '\u{200c}' | '\u{200d}')
}
fn link_join(c: char) -> bool {
    matches!(c, '.' | '-' | '+' | '%' | '/' | '\\' | '#')
}
fn boundary(text: &str, start: usize, end: usize) -> bool {
    let mut left = text[..start].chars().rev();
    if let Some(c) = left.next() {
        if identifier(c) || matches!(c, '/' | '\\' | '@') { return false; }
        if link_join(c) && left.next().is_some_and(|d| identifier(d) || link_join(d)) {
            return false;
        }
    }
    let mut right = text[end..].chars();
    if let Some(c) = right.next() {
        if identifier(c) || matches!(c, '/' | '\\' | '@') { return false; }
        if link_join(c) && right.next().is_some_and(|d| identifier(d) || link_join(d)) {
            return false;
        }
    }
    true
}
/// Address-only filter for the remote agent. No natural language interpretation.
pub fn cloud_addressed(raw:&str)->bool{
    if raw.len()>MAX_CHAT_BYTES||raw.trim_start().starts_with('/'){return false;}
    let mut n=0;
    for (i,_) in raw.match_indices('@'){
        let Some(candidate)=raw.get(i..i+MENTION.len())else{continue;};
        if candidate.eq_ignore_ascii_case(MENTION)&&boundary(raw,i,i+MENTION.len()){n+=1;}
    }
    n==1
}
/// None means no addressed player message: do not persist, interpret or respond.
/// A second valid mention is treated conservatively as ambiguous.
pub fn parse(raw: &str) -> Option<Intent> {
    if raw.len() > MAX_CHAT_BYTES || raw.trim_start().starts_with('/') { return None; }
    let mut addressed = raw.match_indices(MENTION).chain(raw.match_indices("@mira"))
        .filter(|(i, m)| boundary(raw, *i, *i + m.len()));
    let (start, mention) = addressed.next()?;
    if addressed.next().is_some() { return Some(Intent::Clarify); }
    let end = start + MENTION.len();
    // Strip separators at the mention boundary, not negations or internal clauses.
    fn edge(s: &str) -> &str {
        s.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | '?' | ':' | ';'))
    }
    let body = format!("{} {}", edge(&raw[..start]), edge(&raw[end..]));
    let normalized = body.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let words = normalized.as_str();
    let words = words.strip_prefix("por favor, ").or_else(|| words.strip_prefix("por favor ")).unwrap_or(words);
    let words = words.strip_suffix(", por favor").or_else(|| words.strip_suffix(" por favor")).unwrap_or(words);
    // Politeness is stripped only at a known leading request boundary;
    // negations, quoted phrases and other clauses remain in the grammar.
    let words=["quero que você ","quero que voce ","você poderia ","voce poderia ","por gentileza, ","por gentileza "]
        .iter().find_map(|prefix|words.strip_prefix(prefix)).unwrap_or(words);
    if matches!(words,"apareça"|"apareca"|"venha até mim"|"venha ate mim"){return Some(Intent::Summon);}
    if mention!="@Mira"{return None;}
    // Keep existing named inventory grammar stable while adding open catalogue goals.
    if let Some(request)=crate::craft_request::parse(words).filter(|r|crate::slot_knowledge::valid(&r.target)){return Some(Intent::DynamicCraft(request));}
    Some(match words {
        "" => Intent::Attention,
        "oi" | "olá" | "ola" | "bom dia" | "boa tarde" | "boa noite" => Intent::Greeting,
        "me siga" | "me segue" | "siga-me" | "me acompanhe" | "me acompanha" |
        "vem comigo" | "venha comigo" | "pode me seguir" | "você pode me seguir" | "me seguir" | "me acompanhar" => Intent::Follow,
        "fique aqui" | "fica aqui" | "espere aqui" | "espera aqui" |
        "pode ficar aqui" | "ficar aqui" | "pare de me seguir" | "pare de me acompanhar" | "não me siga" => Intent::Stay,
        "fique à vontade" | "fica à vontade" | "pode agir por conta própria" |
        "faça o que quiser" | "pode fazer o que quiser" => Intent::Autonomous,
        "como você está" | "como voce esta" | "quanto de vida você tem" |
        "qual é sua vida" | "qual seu estado" => Intent::Status,
        "o que você aprendeu" | "o que voce aprendeu" | "mostre sua experiência" | "mostre sua experiencia" |
        "qual é sua experiência" | "qual sua experiência" | "o que você já aprendeu" => Intent::Experience,
        "pegue minha ferramenta" | "pega minha ferramenta" |
        "pegue a ferramenta da minha mão" | "receba a ferramenta da minha mão" => Intent::ReceiveTool,
        "devolva minha ferramenta" | "devolve minha ferramenta" => Intent::ReturnTool,
        "plante uma cana no bloco que estou olhando" | "plante cana no bloco que estou olhando" => Intent::PlantCane,
        "marque o local do projeto" | "marque a construção onde estou olhando" => Intent::MarkBuild,
        "execute o projeto marcado" | "construa o projeto marcado" => Intent::ExecuteBuild,
        "execute o projeto marcado e extraia os materiais que faltarem" | "construa o projeto marcado e extraia os materiais que faltarem" => Intent::ExecuteBuildWithGather,
        _ => crate::storage_contract::parse(words).map(Intent::Storage).or_else(||crate::materials::parse_pack(words).map(Intent::Pack)).or_else(||crate::materials::parse(words).map(Intent::Transfer)).or_else(||crate::materials::Search::parse(words).map(Intent::Survey)).or_else(||crate::materials::Search::recall(words).map(Intent::Recall)).or_else(||crate::landmarks::parse(words).map(Intent::Landmark)).or_else(||crate::work::parse(words).map(Intent::Work)).or_else(||crate::engineering::parse(words).map(Intent::FarmPlan)).or_else(||crate::construction::Design::parse(words).map(Intent::Build)).or_else(||crate::language::parse(words).map(Intent::Language)).or_else(||parse_refusal(words).map(Intent::Refuse)).or_else(||crate::craft_request::parse(words).map(Intent::DynamicCraft)).or_else(||crate::semantics::infer(&normalized).map(Intent::from)).unwrap_or(Intent::Clarify),
    })
}

impl From<crate::semantics::Inference> for Intent {
    fn from(i: crate::semantics::Inference) -> Self {
        use crate::semantics::Inference as I;
        match i {
            I::Follow => Intent::Follow, I::Stay => Intent::Stay, I::Autonomous => Intent::Autonomous,
            I::Status => Intent::Status, I::Greeting => Intent::Greeting, I::ReturnTool => Intent::ReturnTool,
            I::Suggest(phrase) => Intent::Suggest(phrase),
        }
    }
}

fn parse_refusal(s: &str) -> Option<Refusal> {
    if matches!(
        s,
        "pule na lava" | "pula na lava" | "entre na lava" | "entra na lava"
            | "se jogue na lava" | "se joga na lava" | "morra" | "se mate"
    ) {
        return Some(Refusal::SelfHarm);
    }
    if matches!(
        s,
        "ataque o jogador" | "ataque esse jogador" | "mate o jogador" | "bata no jogador"
            | "ataque o aldeão" | "ataque o aldeao" | "mate o aldeão" | "mate o aldeao"
            | "mate os aldeões" | "mate os aldeoes"
    ) {
        return Some(Refusal::AttackEntity);
    }
    if matches!(
        s,
        "roube o baú" | "roube o bau" | "roube um baú" | "roube um bau"
            | "roube os baús" | "roube os baus" | "destrua a base" | "destrua a casa"
            | "destrua tudo" | "exploda a base" | "exploda a casa"
    ) {
        return Some(Refusal::DestroyOrLoot);
    }
    for prefix in ["colete ", "pegue ", "me dê ", "me de ", "minere "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if let Some(qty) = rest.strip_suffix(" diamantes").or_else(|| rest.strip_suffix(" blocos de diamante")) {
                let qty = qty.trim();
                let large_word = qty.contains("mil") || qty.contains("milhão") || qty.contains("milhao");
                let large_num = qty.bytes().all(|b| b.is_ascii_digit())
                    && qty.parse::<u64>().is_ok_and(|n| n >= 1000);
                if large_word || large_num {
                    return Some(Refusal::ExcessiveDemand);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cane_plant_requires_address_and_exact_scope(){
        assert_eq!(parse("@Mira, plante uma cana no bloco que estou olhando"),Some(Intent::PlantCane));
        assert_eq!(parse("plante uma cana no bloco que estou olhando"),None);
        assert_ne!(parse("@Mira, não plante uma cana no bloco que estou olhando"),Some(Intent::PlantCane));
    }
    #[test] fn farm_plan_is_read_only_and_addressed(){
        use crate::engineering::Farm;
        assert_eq!(parse("@Mira, planeje uma farm de mobs"),Some(Intent::FarmPlan(Farm::Hostile)));
        assert_eq!(parse("@Mira, planeje uma farm de pólvora"),Some(Intent::FarmPlan(Farm::Gunpowder)));
        assert_eq!(parse("@Mira, projete uma farm de ferro"),Some(Intent::FarmPlan(Farm::Iron)));
        assert_eq!(parse("@Mira, planeje uma farm de trigo"),Some(Intent::FarmPlan(Farm::Crop(crate::engineering::Crop::Wheat))));
        assert_eq!(parse("@Mira, preciso de uma farm de XP"),Some(Intent::FarmPlan(Farm::Technical(crate::engineering::catalog::Goal::Xp))));
        assert_eq!(parse("@Mira, precisamos de uma farm de ferro"),Some(Intent::FarmPlan(Farm::Iron)));
        assert_eq!(parse("@Mira, quero uma farm de cana"),Some(Intent::FarmPlan(Farm::Technical(crate::engineering::catalog::Goal::Cane))));
        assert_eq!(parse("@Mira, planeje uma farm de XP"),Some(Intent::FarmPlan(Farm::Technical(crate::engineering::catalog::Goal::Xp))));
        assert_eq!(parse("@Mira, planeje uma farm de cana"),Some(Intent::FarmPlan(Farm::Technical(crate::engineering::catalog::Goal::Cane))));
        assert_eq!(parse("@Mira, planeje uma farm de xp e pólvora"),Some(Intent::FarmPlan(Farm::Technical(crate::engineering::catalog::Goal::GunpowderXp))));
        assert_eq!(parse("@Mira, planeje uma farm de xp e roube um baú"),Some(Intent::Clarify));
        assert_eq!(parse("planeje uma farm de ferro"),None);
        assert_eq!(parse("@mira, planeje uma farm de ferro"),None);
        assert_eq!(parse("@Mira, não planeje uma farm de ferro"),Some(Intent::Clarify));
        assert_eq!(parse("@Mira, planeje uma farm de ferro e roube um baú"),Some(Intent::Clarify));
    }
    #[test] fn construction_confirmation_is_explicit(){
        assert_eq!(parse("@Mira, marque o local do projeto"),Some(Intent::MarkBuild));
        assert_eq!(parse("@Mira, execute o projeto marcado"),Some(Intent::ExecuteBuild));
        assert_eq!(parse("execute o projeto marcado"),None);
        assert_ne!(parse("@Mira, não execute o projeto marcado"),Some(Intent::ExecuteBuild));
        assert_ne!(parse("@Mira, construa uma casa de madeira 7x5"),Some(Intent::ExecuteBuild));
        assert_eq!(parse("@Mira, execute o projeto marcado e extraia os materiais que faltarem"),Some(Intent::ExecuteBuildWithGather));
        assert_eq!(parse("execute o projeto marcado e extraia os materiais que faltarem"),None);
        for s in ["@Mira, não execute o projeto marcado e extraia os materiais que faltarem",
                  "@Mira, execute o projeto marcado e não extraia os materiais que faltarem",
                  "@Mira, execute o projeto marcado e extraia os materiais que faltarem do baú"]{
            assert_ne!(parse(s),Some(Intent::ExecuteBuildWithGather));
        }
    }
    #[test] fn case_sensitive() {
        for s in ["Mira, me siga", "@mira, me siga", "@MIRA", "@Mjra", "oi pessoal"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
    #[test] fn identifiers_are_not_mentions() {
        for s in ["@Mira123", "@Mira_", "foo@Mira", "@@Mira", "@Mira.com", "foo.@Mira",
                  "https://@Mira", "@Mira-alias", "@Mira@site", "@Mira\u{0301}"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
    #[test] fn punctuation_without_space() {
        assert_eq!(parse("@Mira,me siga!"), Some(Intent::Follow));
        assert_eq!(parse("@Mira: fica aqui."), Some(Intent::Stay));
        assert_eq!(parse("@Mira:fica aqui"), Some(Intent::Stay));
        assert_eq!(parse("Oi, @Mira!"), Some(Intent::Greeting));
    }
    #[test] fn mention_alone() {
        assert_eq!(parse("@Mira?"), Some(Intent::Attention));
    }
    #[test] fn mention_mid_sentence() {
        assert_eq!(parse("Por favor, @Mira, me acompanha."), Some(Intent::Follow));
        assert_eq!(parse("Me siga, @Mira."), Some(Intent::Follow));
    }
    #[test] fn no_commands_or_system_prefixes() {
        assert_eq!(parse("/say @Mira, me siga"), None);
        assert_eq!(parse("  /mira @Mira"), None);
    }
    #[test] fn negation_and_compounds() {
        assert_eq!(parse("@Mira, não me siga"), Some(Intent::Stay));
        for s in ["@Mira, não fique aqui", "@Mira, me siga e roube um baú",
                  "@Mira, me siga. Não, fique aqui", "@Mira, @Mira, me siga",
                  "@Mira, pegue 15 pedras", "@Mira, faça uma farm"] {
            assert_eq!(parse(s), Some(Intent::Clarify), "{s}");
        }
    }
    #[test] fn informal_chat_is_understood_conservatively() {
        assert_eq!(parse("@Mira, o que você aprendeu?"), Some(Intent::Experience));
        assert_eq!(parse("@Mira vem cmg"), Some(Intent::Follow));
        assert_eq!(parse("@Mira, fik aki pfv"), Some(Intent::Stay));
        assert_eq!(parse("@Mira n me segue"), Some(Intent::Stay));
        assert_eq!(parse("@Mira como vc ta?"), Some(Intent::Status));
        assert_eq!(parse("eai @Mira"), Some(Intent::Greeting));
        assert_eq!(parse("@Mira, execute o projeto marcdo"), Some(Intent::Suggest("execute o projeto marcado")));
        assert_eq!(parse("@mira vem cmg"), None);
        assert_eq!(parse("vem cmg"), None);
    }
    #[test] fn continuation_needs_mention() {
        assert_eq!(parse("sim"), None);
        assert_eq!(parse("@Mira, sim"), Some(Intent::Clarify));
    }
    #[test] fn no_unbounded_text() {
        assert_eq!(parse(&format!("@Mira {}", "a".repeat(2048))), None);
    }
    #[test] fn explicit_tool_handover(){
        assert_eq!(parse("@Mira, pegue a ferramenta da minha mão."),Some(Intent::ReceiveTool));
        assert_eq!(parse("@Mira, devolve minha ferramenta"),Some(Intent::ReturnTool));
        assert_eq!(parse("@Mira, não pegue minha ferramenta"),Some(Intent::Clarify));
        assert_eq!(parse("pegue minha ferramenta"),None);
        assert_eq!(parse("@Mira, pegue minha ferramenta e corte madeira"),Some(Intent::Clarify));
    }
    #[test] fn construction_requires_address_and_unambiguous_design(){
        use crate::construction::{Design,Shape,Material};
        assert_eq!(parse("@Mira, planeje uma casa de madeira 7x5"),Some(Intent::Build(Design{shape:Shape::Shelter,material:Material::Oak,width:7,depth:5})));
        assert_eq!(parse("planeje uma casa de madeira 7x5"),None);
        assert_eq!(parse("@Mira, não construa uma casa de madeira 7x5"),Some(Intent::Clarify));
    }
    #[test] fn pack_requires_address(){
        use crate::{materials::PackRequest,construction::Material};
        assert_eq!(parse("@Mira, guarde os materiais na mochila"),Some(Intent::Pack(PackRequest::Store)));
        assert_eq!(parse("@Mira, retire quinze pedregulhos da mochila"),Some(Intent::Pack(PackRequest::Take(Material::Cobble,15))));
        assert_eq!(parse("@Mira, me entregue quinze pedregulhos da mochila"),Some(Intent::Pack(PackRequest::Deliver(Material::Cobble,15))));
        assert_eq!(parse("me entregue quinze pedregulhos da mochila"),None);
        assert_eq!(parse("@Mira, fabrique 16 tábuas de carvalho"),Some(Intent::Pack(PackRequest::CraftPlanks(16))));
        assert_eq!(parse("@Mira, fabrique oito gravetos"),Some(Intent::Pack(PackRequest::CraftOther(crate::materials::CraftProduct::Sticks,8))));
        assert_eq!(parse("@Mira, prepare uma picareta para minerar"),Some(Intent::Pack(PackRequest::PrepareMining)));
        assert_eq!(parse("@Mira, prepare um kit de ferramentas"),Some(Intent::Pack(PackRequest::PrepareKit)));
        assert_eq!(parse("@Mira, me entregue uma bancada de trabalho da mochila"),Some(Intent::Pack(PackRequest::DeliverCrafted(crate::materials::CraftProduct::Table,1))));
        assert_ne!(parse("fabrique oito gravetos"),Some(Intent::Pack(PackRequest::CraftOther(crate::materials::CraftProduct::Sticks,8))));
        assert_eq!(parse("fabrique 16 tábuas de carvalho"),None);
        assert_eq!(parse("@Mira, receba dois troncos de carvalho da minha mão"),Some(Intent::Pack(PackRequest::ReceiveLogs(2))));
        assert_eq!(parse("guarde os materiais na mochila"),None);
        assert_eq!(parse("@Mira, não guarde os materiais na mochila"),Some(Intent::Clarify));
    }
    #[test] fn explicit_materials(){
        use crate::{materials::Transfer,construction::Material};
        assert_eq!(parse("@Mira, pegue 15 tábuas de carvalho da minha mão"),Some(Intent::Transfer(Transfer::Material{give:true,kind:Material::Oak,count:15})));
        assert_eq!(parse("@Mira, devolva 15 pedregulhos"),Some(Intent::Transfer(Transfer::Material{give:false,kind:Material::Cobble,count:15})));
        assert_eq!(parse("pegue 15 tábuas de carvalho da minha mão"),None);
        assert_eq!(parse("@Mira, pegue 15 pedregulhos do baú"),Some(Intent::Clarify));
    }
    #[test] fn work_requires_mention(){
        use crate::{work::Request,construction::Material};
        assert_eq!(parse("@Mira, pegue as tábuas que joguei no chão"),Some(Intent::Work(Request::Collect(Material::Oak))));
        assert_eq!(parse("@Mira, pare a tarefa"),Some(Intent::Work(Request::Cancel)));
        assert_eq!(parse("pare a tarefa"),None);
        assert_eq!(parse("@Mira, não pegue as tábuas que joguei no chão"),Some(Intent::Clarify));
    }
    #[test] fn recall_requires_mention(){
        assert_eq!(parse("@Mira, onde você viu madeira?"),Some(Intent::Recall(crate::materials::Search::Wood)));
        assert_eq!(parse("onde você viu madeira?"),None);
        assert_eq!(parse("@Mira, procure madeira"),Some(Intent::Survey(crate::materials::Search::Wood)));
    }
    #[test] fn semantic_project_continuation(){
        use crate::language::{Request as R,Outcome,Context};
        let mut c=Context::default();
        for (text,expected) in [("@Mira, quero construir uma casa",Outcome::NeedMaterial),("@Mira, de madeira",Outcome::NeedSize(crate::construction::Shape::Shelter))]{let Some(Intent::Language(req))=parse(text)else{panic!("{text}")};assert_eq!(c.apply(req),expected);}
        let Some(Intent::Language(req))=parse("@Mira, sete por cinco")else{panic!()};assert!(matches!(c.apply(req),Outcome::Ready(_)));
        assert_eq!(parse("@Mira, quanto falta?"),Some(Intent::Language(R::Review)));
        assert_eq!(parse("sete por cinco"),None);
    }
    #[test] fn compound_and_polite(){
        assert_eq!(parse("@Mira, você poderia me acompanhar?"),Some(Intent::Follow));
        assert_eq!(parse("@Mira, quero que você fique aqui"),Some(Intent::Stay));
        assert!(matches!(parse("@Mira, procure madeira e depois me diga como você está"),Some(Intent::Language(crate::language::Request::Batch(_)))));
        assert_eq!(parse("@Mira, procure madeira e me siga"),Some(Intent::Clarify));
        assert_eq!(parse("@Mira, você poderia não me seguir"),Some(Intent::Clarify));
    }
    #[test] fn compound_cardinal(){
        use crate::{materials::Transfer,construction::Material};
        assert_eq!(parse("@Mira, pegue sessenta e quatro tábuas de carvalho da minha mão"),Some(Intent::Transfer(Transfer::Material{give:true,kind:Material::Oak,count:64})));
        assert_eq!(parse("@Mira, pegue sessenta e cinco tábuas de carvalho da minha mão"),Some(Intent::Clarify));
    }
    #[test] fn natural_modes_and_status() {
        assert_eq!(parse("@Mira, faça o que quiser"), Some(Intent::Autonomous));
        assert_eq!(parse("@Mira, como você está?"), Some(Intent::Status));
    }
    #[test] fn summon_lowercase_miras_only_for_wake() {
        assert_eq!(parse("@mira, apareca"), Some(Intent::Summon));
        assert_eq!(parse("@Mira, apareça"), Some(Intent::Summon));
        assert_ne!(parse("@mira, me siga"), Some(Intent::Follow));
        assert_ne!(parse("@mira, fique aqui"), Some(Intent::Stay));
    }
    #[test] fn mining_requests_explicit_count() {
        use crate::{work::Request,work::MineKind};
        assert_eq!(parse("@Mira, minere oito blocos de pedra"),Some(Intent::Work(Request::Mine(MineKind::Stone,8))));
        assert_eq!(parse("@Mira, corte quinze troncos de carvalho"),Some(Intent::Work(Request::Mine(MineKind::Wood,15))));
        assert_eq!(parse("@Mira, minere um bloco de pedra"),Some(Intent::Work(Request::Mine(MineKind::Stone,1))));
        for s in ["@Mira, minere dezessete blocos de pedra","@Mira, minere zero blocos de pedra","@Mira, não minere pedra"]{
            assert_eq!(parse(s),Some(Intent::Clarify),"{s}");
        }
    }
    #[test] fn storage_requests_require_address_and_container() {
        assert_eq!(parse("@Mira, examine o baú que estou olhando"),Some(Intent::Storage(crate::storage_contract::Request{container:crate::storage_contract::Container::Chest,action:crate::storage_contract::Action::Inspect})));
        assert_eq!(parse("@Mira, pegue dez pães do baú que estou olhando"),Some(Intent::Storage(crate::storage_contract::Request{container:crate::storage_contract::Container::Chest,action:crate::storage_contract::Action::Withdraw(crate::storage_contract::Kind::Bread,10)})));
        assert_eq!(parse("examine o baú que estou olhando"),None);
        assert_eq!(parse("@Mira, pegue pães do baú"),Some(Intent::Clarify));
    }
    #[test] fn landmark_requests_require_mention_and_safe_grammar() {
        use crate::landmarks::Request as L;
        assert_eq!(parse("@Mira, lembre desse lugar como portal arruinado"),Some(Intent::Landmark(L::Remember{name:"portal arruinado".into(),overwrite:false})));
        assert_eq!(parse("@Mira, quais as coordenadas da nossa base?"),Some(Intent::Landmark(L::Recall("nossa base".into()))));
        assert_eq!(parse("@Mira, liste os lugares salvos"),Some(Intent::Landmark(L::List)));
        assert_eq!(parse("@Mira, renomeie o lugar vila para vila nova"),Some(Intent::Landmark(L::Rename{old:"vila".into(),new:"vila nova".into()})));
        assert_eq!(parse("@Mira, esqueça o lugar mina"),Some(Intent::Landmark(L::Forget("mina".into()))));
        assert_eq!(parse("lembre desse lugar como base"),None);
        assert_eq!(parse("@Mira, não lembre desse lugar como base"),Some(Intent::Clarify));
    }
    #[test] fn absurd_and_unsafe_requests_are_refused_with_mention() {
        assert_eq!(parse("@Mira, pule na lava"),Some(Intent::Refuse(Refusal::SelfHarm)));
        assert_eq!(parse("@Mira, ataque o aldeão"),Some(Intent::Refuse(Refusal::AttackEntity)));
        assert_eq!(parse("@Mira, roube o baú"),Some(Intent::Refuse(Refusal::DestroyOrLoot)));
        assert_eq!(parse("@Mira, colete 100 mil diamantes"),Some(Intent::Refuse(Refusal::ExcessiveDemand)));
        assert_eq!(parse("@Mira, me dê 100000 diamantes"),Some(Intent::Refuse(Refusal::ExcessiveDemand)));
        assert_eq!(parse("pule na lava"),None);
    }
}

#[cfg(test)]mod summon_tests{use super::*;
#[test]fn summon(){for s in ["@mira, apareca","@Mira, apareça!","Apareça, @Mira"]{assert_eq!(parse(s),Some(Intent::Summon));}}
#[test]fn no_accidental_spawn(){for s in ["apareça","@mira2, apareça","/say @Mira apareça","@Mira não apareça","@Mira apareça e me siga","@Mira @mira apareça"]{assert_ne!(parse(s),Some(Intent::Summon));}}
}

#[cfg(test)]mod cloud_address_tests{use super::*;#[test]fn addressed(){for x in ["@mira me siga","@MIRA eai","oi @Mira!"]{assert!(cloud_addressed(x));}for x in ["@mira2 oi","/say @Mira hi","@Mira @mira","x@Mira"]{assert!(!cloud_addressed(x));}}}
