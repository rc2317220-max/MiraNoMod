//! Utility AI: curvas de resposta, considerações multiplicativas com fator de
//! compensação, vetos duros e histerese para não oscilar entre objetivos.
//! Só usa aritmética básica de f32 (sem exp/pow), amigável a `no_std`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear { m: f32, b: f32 },
    /// x^n, n inteiro pequeno.
    Power { n: u8 },
    /// 1-(1-x)^n: cresce rápido no começo.
    InversePower { n: u8 },
    /// Logística aproximada por smoothstep centrada em `mid` com largura `width`.
    Sigmoid { mid: f32, width: f32 },
    Step { at: f32 },
    Constant(f32),
}

fn clamp01(x: f32) -> f32 { if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) } }
fn powi(x: f32, n: u8) -> f32 { let mut r = 1.0; for _ in 0..n { r *= x; } r }

impl Curve {
    pub fn eval(self, x: f32) -> f32 {
        let x = clamp01(x);
        clamp01(match self {
            Curve::Linear { m, b } => m * x + b,
            Curve::Power { n } => powi(x, n),
            Curve::InversePower { n } => 1.0 - powi(1.0 - x, n),
            Curve::Sigmoid { mid, width } => {
                let w = if width <= 0.0 { 1e-3 } else { width };
                let t = clamp01((x - (mid - w / 2.0)) / w);
                t * t * (3.0 - 2.0 * t)
            }
            Curve::Step { at } => if x >= at { 1.0 } else { 0.0 },
            Curve::Constant(c) => c,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Objective { Survive, Help, Work, Explore, Socialize, Rest }
pub const OBJECTIVES: [Objective; 6] = [Objective::Survive, Objective::Help, Objective::Work, Objective::Explore, Objective::Socialize, Objective::Rest];

/// Entradas normalizadas 0..1 vindas das crenças (nunca valores inventados:
/// desconhecido entra como pior caso relevante pelo adaptador).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Context {
    pub danger: f32,
    pub health: f32,
    pub hunger: f32,
    pub owner_request: f32,
    pub owner_trust: f32,
    pub task_pending: f32,
    pub task_progress: f32,
    pub unknown_nearby: f32,
    pub boredom: f32,
    pub social_need: f32,
    pub night: f32,
    pub fatigue: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input { Danger, Health, Hunger, OwnerRequest, OwnerTrust, TaskPending, TaskProgress, UnknownNearby, Boredom, SocialNeed, Night, Fatigue }
impl Input {
    fn read(self, c: &Context) -> f32 {
        match self {
            Input::Danger => c.danger, Input::Health => c.health, Input::Hunger => c.hunger,
            Input::OwnerRequest => c.owner_request, Input::OwnerTrust => c.owner_trust,
            Input::TaskPending => c.task_pending, Input::TaskProgress => c.task_progress,
            Input::UnknownNearby => c.unknown_nearby, Input::Boredom => c.boredom,
            Input::SocialNeed => c.social_need, Input::Night => c.night, Input::Fatigue => c.fatigue,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Consideration { pub input: Input, pub curve: Curve }

#[derive(Clone, Debug, PartialEq)]
pub struct Option_ { pub objective: Objective, pub weight: f32, pub considerations: Vec<Consideration> }

impl Option_ {
    /// Produto com compensação (Dave Mark): evita que muitas considerações
    /// derrubem a nota só por serem muitas.
    pub fn score(&self, c: &Context) -> f32 {
        let n = self.considerations.len();
        if n == 0 { return 0.0; }
        let mut s = 1.0;
        let mod_factor = 1.0 - 1.0 / n as f32;
        for k in &self.considerations {
            let v = k.curve.eval(k.input.read(c));
            let make_up = (1.0 - v) * mod_factor;
            s *= v + make_up * v;
            if s == 0.0 { break; }
        }
        clamp01(s) * self.weight
    }
}

pub fn default_options() -> Vec<Option_> {
    use Curve::*; use Input::*;
    let k = |input, curve| Consideration { input, curve };
    vec![
        Option_ { objective: Objective::Survive, weight: 1.0, considerations: vec![
            // Perigo, vida baixa ou fome alta, o que for maior, é avaliado pelo adaptador em `danger`.
            k(Danger, Sigmoid { mid: 0.35, width: 0.5 }) ] },
        Option_ { objective: Objective::Help, weight: 0.95, considerations: vec![
            k(OwnerRequest, Step { at: 0.01 }), k(OwnerTrust, Linear { m: 0.6, b: 0.4 }), k(Danger, Linear { m: -1.0, b: 1.0 }) ] },
        Option_ { objective: Objective::Work, weight: 0.7, considerations: vec![
            k(TaskPending, Step { at: 0.01 }), k(TaskProgress, Linear { m: 0.4, b: 0.6 }), k(Fatigue, Linear { m: -0.8, b: 1.0 }) ] },
        Option_ { objective: Objective::Explore, weight: 0.5, considerations: vec![
            k(UnknownNearby, InversePower { n: 2 }), k(Boredom, Linear { m: 0.7, b: 0.3 }), k(Night, Linear { m: -0.9, b: 1.0 }) ] },
        Option_ { objective: Objective::Socialize, weight: 0.4, considerations: vec![
            k(SocialNeed, Power { n: 2 }), k(Danger, Linear { m: -1.0, b: 1.0 }) ] },
        Option_ { objective: Objective::Rest, weight: 0.3, considerations: vec![
            k(Fatigue, Linear { m: 0.8, b: 0.2 }), k(Night, Linear { m: 0.5, b: 0.5 }) ] },
    ]
}

/// Seletor com histerese: o objetivo atual ganha bônus de inércia, a troca
/// exige margem mínima e tempo mínimo de compromisso; sobrevivência crítica
/// interrompe qualquer compromisso.
#[derive(Clone, Debug)]
pub struct Selector {
    pub options: Vec<Option_>,
    pub current: Option<Objective>,
    since: u64,
    pub momentum: f32,
    pub margin: f32,
    pub min_commit_ticks: u64,
    pub critical: f32,
}
impl Default for Selector {
    fn default() -> Self { Self { options: default_options(), current: None, since: 0, momentum: 1.15, margin: 0.08, min_commit_ticks: 40, critical: 0.75 } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub objective: Objective, pub score: f32, pub switched: bool, pub ranking: Vec<(Objective, f32)> }

impl Selector {
    /// `vetoed` são restrições duras (ex.: sem permissão para ajudar esse jogador).
    pub fn choose(&mut self, c: &Context, now: u64, vetoed: &[Objective]) -> Choice {
        let mut ranking: Vec<(Objective, f32)> = self.options.iter()
            .filter(|o| !vetoed.contains(&o.objective))
            .map(|o| (o.objective, o.score(c))).collect();
        ranking.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
        let Some(&(best, best_score)) = ranking.first() else {
            return Choice { objective: Objective::Rest, score: 0.0, switched: false, ranking };
        };
        let cur = self.current.filter(|o| !vetoed.contains(o));
        let keep = cur.and_then(|o| ranking.iter().find(|r| r.0 == o).copied()).and_then(|(o, s)| {
            let boosted = s * self.momentum;
            let committed = now.saturating_sub(self.since) < self.min_commit_ticks;
            let survival_break = best == Objective::Survive && best_score >= self.critical && o != Objective::Survive;
            if survival_break { return None; }
            if o == best || committed && s > 0.0 || boosted + self.margin >= best_score { Some((o, s)) } else { None }
        });
        let (objective, score) = keep.unwrap_or((best, best_score));
        let switched = self.current != Some(objective);
        if switched { self.current = Some(objective); self.since = now; }
        Choice { objective, score, switched, ranking }
    }
}
