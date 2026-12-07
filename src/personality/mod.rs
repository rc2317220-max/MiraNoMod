//! Personalidade e respostas: modelos gramaticais + estado real + humor.
//! A Mira aceita, negocia, adia ou recusa, e diz quando não sabe ou não pode.
//! Nenhuma frase afirma sucesso: só descreve intenção, pergunta ou motivo.
use crate::language::{Constraint, Question, Task, Understanding};
use crate::language::lexicon::{Act, PlaceNoun};
use crate::mind::goap::PlanError;
use crate::skills::{flag, Item, SkillId};

/// Humor contínuo e limitado; muda por eventos, decai para o neutro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mood { pub valence: i8, pub energy: i8, pub rapport: i8 }
impl Default for Mood { fn default() -> Self { Self { valence: 20, energy: 60, rapport: 0 } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event { Thanked, Insulted, TaskDone, TaskFailed, Hurt, Ate, Slept, Greeted }

impl Mood {
    pub fn on(&mut self, e: Event) {
        let (v, en, r): (i16, i16, i16) = match e {
            Event::Thanked => (12, 0, 6), Event::Insulted => (-20, 0, -10), Event::TaskDone => (8, -4, 2),
            Event::TaskFailed => (-10, -4, 0), Event::Hurt => (-15, -8, 0), Event::Ate => (5, 15, 0),
            Event::Slept => (5, 40, 0), Event::Greeted => (4, 0, 3),
        };
        let c = |a: i8, d: i16| (a as i16 + d).clamp(-100, 100) as i8;
        self.valence = c(self.valence, v); self.energy = c(self.energy, en); self.rapport = c(self.rapport, r);
    }
    /// Decaimento por minuto de jogo em direção ao neutro.
    pub fn decay(&mut self) {
        let toward = |x: i8, t: i8| if x > t { x - 1 } else if x < t { x + 1 } else { x };
        self.valence = toward(self.valence, 20);
    }
    pub fn tone(&self) -> Tone {
        if self.energy < 20 { Tone::Tired } else if self.valence < -30 { Tone::Hurt } else if self.valence > 50 || self.rapport > 40 { Tone::Warm } else { Tone::Neutral }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone { Warm, Neutral, Tired, Hurt }

/// Estado real relevante para decidir (vem das crenças, nunca inventado).
#[derive(Clone, Debug, Default)]
pub struct Situation {
    pub threat: bool,
    pub low_health: bool,
    pub hungry: bool,
    pub busy_with: Option<&'static str>,
    /// Resultado do planejador para o objetivo entendido, quando houver.
    pub plan: Option<Result<usize, PlanError>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Accept,
    /// Aceita com contraproposta (ex.: primeiro comer, depois trabalhar).
    Negotiate(&'static str),
    Defer(&'static str),
    Refuse(String),
    Ask(Question),
    DontKnow(String),
    Greet,
    Status,
}

pub fn decide(u: &Understanding, s: &Situation) -> Decision {
    if u.greeting { return Decision::Greet; }
    if u.status { return Decision::Status; }
    if let Some(k) = u.unsupported.first() { return Decision::DontKnow(format!("conheço \"{k}\", mas ainda não sei fazer isso de verdade")); }
    if let Some(q) = u.questions.first() { return Decision::Ask(q.clone()); }
    let only_modes = u.tasks.iter().all(|t| matches!(t, Task::Follow | Task::Stay | Task::Free | Task::Stop | Task::Defend | Task::Eat));
    if s.threat && !only_modes { return Decision::Defer("tem perigo aqui; primeiro preciso ficar segura"); }
    if s.low_health && !only_modes { return Decision::Negotiate("estou com pouca vida; vou me recuperar antes e depois começo"); }
    if s.hungry && !only_modes { return Decision::Negotiate("estou com fome; como algo rapidinho e já começo"); }
    match &s.plan {
        Some(Err(PlanError::Blocked(skills))) => Decision::Refuse(format!("ainda não consigo de verdade: falta {} no jogo", skills_pt(skills))),
        Some(Err(PlanError::Unknown(f))) => Decision::DontKnow(format!("não sei {}", missing_pt(*f))),
        Some(Err(PlanError::Unreachable)) => Decision::Refuse("não vejo um jeito de fazer isso com o que existe".into()),
        Some(Err(PlanError::Budget)) => Decision::Defer("é um plano grande; vou pensar mais um pouco antes de prometer"),
        _ => if let Some(b) = s.busy_with { Decision::Negotiate(b) } else { Decision::Accept },
    }
}

fn skill_pt(s: SkillId) -> &'static str {
    use SkillId::*;
    match s {
        Move => "andar", Mine => "minerar", Place => "colocar blocos", Craft => "fabricar", Smelt => "usar a fornalha",
        Eat => "comer", ChestStore => "guardar no baú", ChestTake => "pegar do baú", Plant => "plantar", Harvest => "colher",
        Defend => "me defender", Give => "entregar itens", UseItem => "usar itens",
    }
}
fn list_pt(v: &[&str]) -> String {
    match v.len() { 0 => String::new(), 1 => v[0].into(), n => format!("{} e {}", v[..n - 1].join(", "), v[n - 1]) }
}
pub fn skills_pt(s: &[SkillId]) -> String {
    let names: Vec<&str> = s.iter().map(|x| skill_pt(*x)).collect();
    format!("a habilidade de {}", list_pt(&names))
}
pub fn missing_pt(f: u64) -> String {
    let table: [(u64, &str); 12] = [
        (flag::TREE_KNOWN, "onde tem árvore"), (flag::STONE_KNOWN, "onde tem pedra"), (flag::COAL_KNOWN, "onde tem carvão"),
        (flag::IRON_KNOWN, "onde tem ferro"), (flag::DIAMOND_KNOWN, "onde tem diamante"), (flag::WATER_KNOWN, "onde tem água"),
        (flag::LAVA_KNOWN, "onde tem lava"), (flag::CHEST_KNOWN, "qual baú usar"), (flag::CHEST_AUTH, "se posso mexer no baú"),
        (flag::FARM_SITE_KNOWN, "onde fazer a farm"), (flag::PORTAL_SITE_KNOWN, "onde montar o portal"), (flag::OWNER_KNOWN, "onde você está"),
    ];
    let v: Vec<&str> = table.iter().filter(|(b, _)| f & b != 0).map(|x| x.1).collect();
    if v.is_empty() { "o que falta".into() } else { list_pt(&v) }
}

/// Gerador determinístico (xorshift) para variação sem repetir a última frase.
#[derive(Clone, Debug)]
pub struct Voice { seed: u64, last: u64 }
impl Voice {
    pub fn new(seed: u64) -> Self { Self { seed: seed | 1, last: u64::MAX } }
    fn pick<'a>(&mut self, opts: &[&'a str]) -> &'a str {
        let mut x = self.seed; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.seed = x;
        let mut i = (x % opts.len() as u64) as usize;
        let key = opts.as_ptr() as u64 ^ i as u64;
        if key == self.last && opts.len() > 1 { i = (i + 1) % opts.len(); }
        self.last = opts.as_ptr() as u64 ^ i as u64;
        opts[i]
    }
}

fn qty_item(n: u32, i: Item) -> String {
    let st = i.stack_size() as u32;
    let name = if n == 1 { i.name_pt().to_string() } else { i.plural_pt() };
    if st > 1 && n >= st && n % st == 0 { let k = n / st; format!("{k} stack{} de {}", if k > 1 { "s" } else { "" }, i.plural_pt()) }
    else { format!("{n} {name}") }
}
fn place_pt(p: PlaceNoun) -> String { format!("{} {}", if p.feminine() { "a" } else { "o" }, p.pt()) }

pub fn question_pt(q: &Question) -> String {
    match q {
        Question::WhichItem { count_by_item } => {
            let opts: Vec<String> = count_by_item.iter().map(|(i, _)| i.plural_pt()).collect();
            let o: Vec<&str> = opts.iter().map(|s| s.as_str()).collect();
            let n = count_by_item.first().map(|c| c.1).unwrap_or(0);
            let alt = if o.len() == 2 { format!("{} ou {}", o[0], o[1]) } else { list_pt(&o) };
            format!("A stack que vai pro baú ({n}) é de {alt}?")
        }
        Question::HowMany(i) => format!("Quantas {} você quer?", i.plural_pt()),
        Question::WhatItem(a) => match a {
            Act::Store => "O que eu guardo?".into(), Act::Deliver => "O que eu te entrego?".into(),
            Act::Craft => "O que eu fabrico?".into(), _ => "De qual item você está falando?".into(),
        },
        Question::WhichPlace(PlaceNoun::La) => "Lá onde? Me mostra ou fala o nome do lugar.".into(),
        Question::WhichPlace(p) => format!("Qual {}? Ainda não sei de qual você está falando.", p.pt()),
        Question::HowBig => "De que tamanho e material? Tipo: construa uma casa de madeira 7x5.".into(),
        Question::Clarify => "Não entendi direito. Pode falar de outro jeito?".into(),
    }
}

fn plan_summary(u: &Understanding) -> String {
    let mut parts: Vec<String> = Vec::new();
    for t in &u.tasks {
        parts.push(match t {
            Task::Acquire { item, count } => format!("pegar {}", qty_item(*count, *item)),
            Task::Convert { to, output, .. } => format!("transformar em {}", qty_item(*output, *to)),
            Task::Store { item: Some(i), count } => format!("guardar {} no baú", qty_item(*count, *i)),
            Task::Store { item: None, count } => format!("guardar {count} no baú"),
            Task::Take { item, count } => format!("tirar {} do baú", qty_item(*count, *item)),
            Task::Deliver { count, .. } => format!("te entregar {count} itens"),
            Task::Follow => "te seguir".into(), Task::Stay => "ficar aqui".into(), Task::Free => "andar livre".into(),
            Task::Stop => "parar o que estou fazendo".into(), Task::Eat => "comer".into(), Task::Defend => "te defender".into(),
            Task::Explore => "explorar".into(), Task::Farm => "planejar a farm".into(), Task::GoNether => "preparar a ida ao Nether".into(),
            Task::Build(_) => "planejar a construção".into(), Task::GoTo(p) => format!("ir até {}", place_pt(p.noun)),
            Task::Remember(n) => format!("lembrar deste lugar como \"{n}\""),
        });
    }
    let refs: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
    list_pt(&refs)
}
fn constraints_pt(u: &Understanding) -> Option<String> {
    let v: Vec<String> = u.constraints.iter().map(|c| match c {
        Constraint::Avoid(p) => match p.relation { Some((_, r)) => format!("não mexo n{} {} perto d{} {}", if p.noun.feminine() { "a" } else { "o" }, p.noun.pt(), if r.feminine() { "a" } else { "o" }, r.pt()),
            None => format!("não mexo n{} {}", if p.noun.feminine() { "a" } else { "o" }, p.noun.pt()) },
        Constraint::Preserve(i) => format!("não uso {}", i.plural_pt()),
    }).collect();
    if v.is_empty() { None } else { Some(v.join("; ")) }
}

/// Frase final. Fala intenção ("vou"), nunca conclusão.
pub fn respond(d: &Decision, u: &Understanding, mood: &Mood, v: &mut Voice) -> String {
    let tone = mood.tone();
    match d {
        Decision::Greet => v.pick(match tone {
            Tone::Warm => &["Oi! Que bom te ver.", "Oii! Tô aqui.", "Olá! Bora fazer alguma coisa juntos?"],
            Tone::Tired => &["Oi... tô meio cansada, mas tô aqui.", "Oi. Preciso descansar daqui a pouco."],
            Tone::Hurt => &["Oi.", "Oi... tô um pouco chateada."],
            Tone::Neutral => &["Oi!", "Olá!", "Oi, precisa de algo?"],
        }).into(),
        Decision::Status => match tone {
            Tone::Tired => "Tô cansada. Um descanso cairia bem.".into(),
            Tone::Hurt => "Já estive melhor.".into(),
            _ => v.pick(&["Tô bem, pronta pra ajudar.", "Tudo certo por aqui!"]).into(),
        },
        Decision::Ask(q) => {
            let mut s = String::new();
            if !u.tasks.is_empty() && matches!(q, Question::WhichItem { .. }) {
                s.push_str(v.pick(&["Entendi o plano. ", "Certo, quase tudo claro. ", "Beleza. "]));
            }
            s.push_str(&question_pt(q));
            if let Some(c) = constraints_pt(u) { s.push_str(&format!(" E pode deixar: {c}.")); }
            s
        }
        Decision::DontKnow(why) => format!("{}{}.", v.pick(&["Hmm, ", "Desculpa, ", "Sinceramente, "]), why),
        Decision::Refuse(why) => format!("{} {}.", v.pick(&["Não dá agora:", "Vou ser honesta:", "Ainda não:"]), why),
        Decision::Defer(why) => format!("{} {}.", v.pick(&["Espera um pouco:", "Calma:", "Só um instante:"]), why),
        Decision::Negotiate(why) => format!("{} {}; depois vou {}.", v.pick(&["Pode ser, mas", "Combinado, só que", "Tá, porém"]), why, plan_summary(u)),
        Decision::Accept => {
            let head = v.pick(match tone {
                Tone::Warm => &["Deixa comigo!", "Bora!", "Claro!"],
                Tone::Tired => &["Tá bom, vou fazer.", "Ok... vou nessa."],
                Tone::Hurt => &["Tá.", "Certo."],
                Tone::Neutral => &["Ok!", "Certo!", "Entendido."],
            });
            let mut s = format!("{head} Vou {}.", plan_summary(u));
            if let Some(c) = constraints_pt(u) { s.push_str(&format!(" E {c}.")); }
            s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{understand, Discourse};

    fn say(raw: &str, s: &Situation) -> String {
        let mut d = Discourse::new();
        let u = understand(raw, &mut d, 0).unwrap();
        respond(&decide(&u, s), &u, &Mood::default(), &mut Voice::new(7))
    }

    #[test] fn asks_ambiguity_and_keeps_constraint() {
        let r = say("@Mira, pega três stacks de pedra, transforma metade em tijolos de pedra, guarda uma stack no nosso baú e traz o restante pra mim. Mas não mexe na montanha atrás da casa.", &Situation::default());
        assert!(r.contains("A stack que vai pro baú (64) é de pedras ou tijolos de pedra?"), "{r}");
        assert!(r.contains("não mexo na montanha perto da casa"), "{r}");
    }
    #[test] fn accept_describes_intent_not_success() {
        let r = say("@Mira pega 10 troncos", &Situation { plan: Some(Ok(3)), ..Default::default() });
        assert!(r.contains("Vou pegar 10 troncos"), "{r}");
        for bad in ["peguei", "pronto", "feito", "consegui"] { assert!(!r.to_lowercase().contains(bad)); }
    }
    #[test] fn blocked_skill_is_refused_honestly() {
        let s = Situation { plan: Some(Err(PlanError::Blocked(vec![SkillId::Mine, SkillId::Smelt]))), ..Default::default() };
        let r = say("@Mira pega 10 troncos", &s);
        assert!(r.contains("falta a habilidade de minerar e usar a fornalha"), "{r}");
    }
    #[test] fn unknown_world_fact() {
        let s = Situation { plan: Some(Err(PlanError::Unknown(flag::IRON_KNOWN))), ..Default::default() };
        assert!(say("@Mira pega 5 barras de ferro", &s).contains("não sei onde tem ferro"));
    }
    #[test] fn negotiates_when_hungry_and_defers_on_threat() {
        let r = say("@Mira pega 10 troncos", &Situation { hungry: true, ..Default::default() });
        assert!(r.contains("fome") && r.contains("depois vou pegar 10 troncos"), "{r}");
        let r = say("@Mira pega 10 troncos", &Situation { threat: true, ..Default::default() });
        assert!(r.contains("perigo"), "{r}");
        // Modo de proteção não é adiado pela ameaça.
        let r = say("@Mira me segue", &Situation { threat: true, ..Default::default() });
        assert!(r.contains("te seguir"), "{r}");
    }
    #[test] fn unsupported_is_dont_know() {
        assert!(say("@Mira faz full diamante", &Situation::default()).contains("ainda não sei fazer isso de verdade"));
    }
    #[test] fn variation_without_immediate_repeat() {
        let mut v = Voice::new(3);
        let opts = ["a", "b", "c"];
        let mut prev = "";
        for _ in 0..50 { let x = v.pick(&opts); assert_ne!(x, prev); prev = x; }
    }
    #[test] fn mood_changes_tone() {
        let mut m = Mood::default();
        assert_eq!(m.tone(), Tone::Neutral);
        for _ in 0..4 { m.on(Event::Thanked); }
        assert_eq!(m.tone(), Tone::Warm);
        for _ in 0..8 { m.on(Event::Insulted); }
        assert_eq!(m.tone(), Tone::Hurt);
        m.energy = 10; assert_eq!(m.tone(), Tone::Tired);
    }
}
