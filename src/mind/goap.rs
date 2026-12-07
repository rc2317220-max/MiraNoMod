//! GOAP com A* sobre ações tipadas, orçamento de nós e busca retomável entre
//! ticks. Antes da busca, uma análise regressiva (relevância + demanda)
//! descarta ações inúteis e dimensiona lotes ("192 pedras" não vira 192 nós).
use crate::skills::{amount, Action, Goal, Item, Registry, SkillId, State, Store, ITEM_COUNT};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Ajuste de custo aprendido (CBR/falhas). Restrições duras nunca passam por aqui.
pub trait CostModel { fn extra(&self, _a: &Action) -> u32 { 0 } }
pub struct NoLearning;
impl CostModel for NoLearning {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step { pub action: Action, pub batches: u16 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan { pub steps: Vec<Step>, pub cost: u32, pub expanded: usize }
impl Plan {
    pub fn labels(&self) -> Vec<&'static str> { self.steps.iter().map(|s| s.action.label).collect() }
    /// Simula o plano a partir de `s`; usado para revalidar planos em cache.
    pub fn simulate(&self, s: &State) -> Option<State> {
        let mut cur = *s;
        for st in &self.steps { cur = st.action.apply(&cur, st.batches)?; }
        Some(cur)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// Orçamento esgotado: não prova impossibilidade.
    Budget,
    /// Existe plano, mas usa habilidades sem adaptador.
    Blocked(Vec<SkillId>),
    /// Faltam crenças (ex.: não sabe onde há ferro).
    Unknown(u64),
    Unreachable,
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub max_nodes: usize,
    /// true: heurística informada pela análise de demanda (rápida, quase
    /// ótima); false: heurística admissível (ótima, mais lenta).
    pub informed: bool,
    /// Poda lotes sem demanda; se falhar, a busca repete relaxada.
    pub strict: bool,
}
impl Default for Config { fn default() -> Self { Self { max_nodes: 4000, informed: true, strict: true } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poll { Pending, Done }

struct Node { state: State, parent: usize, action: usize, k: u16, g: u32 }

/// Busca A* retomável: `step` expande no máximo `budget` nós por chamada.
pub struct Search {
    actions: Vec<Action>,
    goal: Goal,
    nodes: Vec<Node>,
    open: BinaryHeap<Reverse<(u32, u32, usize)>>,
    best: HashMap<State, u32>,
    min_cost: u32,
    producer_cost: [(u32, u32, u32); ITEM_COUNT],
    cfg: Config,
    pub expanded: usize,
    result: Option<Result<Plan, PlanError>>,
}

/// Retro-encadeamento: quais ações podem contribuir para o objetivo.
pub fn relevant(goal: &Goal, init: &State, all: &[Action]) -> (Vec<Action>, [u32; ITEM_COUNT]) {
    let mut flags = goal.flags_all;
    let clear_needed = goal.flags_none & init.flags;
    let mut items = [false; ITEM_COUNT];
    let mut stores: Vec<(Store, Item)> = Vec::new();
    for &(st, i, _) in &goal.items { if st == Store::Inventory { items[i as usize] = true; } else { stores.push((st, i)); items[i as usize] = true; } }
    let mut keep = vec![false; all.len()];
    loop {
        let mut changed = false;
        for (ix, a) in all.iter().enumerate() {
            if keep[ix] { continue; }
            let useful = a.set & flags != 0 || a.clear & clear_needed != 0
                || a.produce.iter().any(|&(i, _)| items[i as usize])
                || a.transfer.is_some_and(|(_, to, i)| (to == Store::Inventory && items[i as usize]) || stores.contains(&(to, i)));
            if !useful { continue; }
            keep[ix] = true; changed = true;
            flags |= a.needs_all;
            for &(i, _) in a.tools.iter().chain(a.consume.iter()) { items[i as usize] = true; }
            if let Some(sc) = a.scale { if let Some((f, _)) = sc.fuel { items[f as usize] = true; } }
            if let Some((from, _, i)) = a.transfer { if from == Store::Inventory { items[i as usize] = true; } }
        }
        if !changed { break; }
    }
    let acts: Vec<Action> = all.iter().zip(keep).filter(|(_, k)| *k).map(|(a, _)| a.clone()).collect();
    let demand = demand(goal, init, &acts);
    (acts, demand)
}

/// Demanda total estimada por item no inventário (para dimensionar lotes e
/// guiar a heurística). Análise relaxada: segue o produtor mais barato de cada
/// item e a ação mais barata para cada fato exigido, sem ordem nem conflitos.
pub fn demand(goal: &Goal, init: &State, acts: &[Action]) -> [u32; ITEM_COUNT] {
    let mut need = [0u32; ITEM_COUNT];
    for &(st, i, q) in &goal.items {
        let have = amount(init, st, i) as u32;
        match st { Store::Inventory => need[i as usize] = need[i as usize].max(q as u32),
                   _ => need[i as usize] += (q as u32).saturating_sub(have) }
    }
    let missing = |a: &Action, need: &[u32; ITEM_COUNT]| {
        let flags = a.needs_all & !init.flags != 0;
        let items = a.consume.iter().chain(a.tools.iter()).filter(|&&(i, n)| (init.inv[i as usize] as u32) < (n as u32).max(need[i as usize].min(1))).count();
        (flags, items, a.cost)
    };
    let mut flags_needed = goal.flags_all;
    let mut flags_done = init.flags;
    let mut provided = [0u32; ITEM_COUNT];
    for bit in 0..64 {
        let f = 1u64 << bit;
        if goal.flags_none & init.flags & f == 0 { continue; }
        if let Some(a) = acts.iter().filter(|a| a.clear & f != 0).min_by_key(|a| missing(a, &need)) {
            flags_needed |= a.needs_all;
            for &(c, q) in &a.consume { need[c as usize] += q as u32; }
            for &(t, q) in &a.tools { need[t as usize] = need[t as usize].max(q as u32); }
        }
    }
    for _ in 0..48 {
        let mut changed = false;
        let open = flags_needed & !flags_done;
        for bit in 0..64 {
            let f = 1u64 << bit;
            if open & f == 0 { continue; }
            flags_done |= f; changed = true;
            let Some(a) = acts.iter().filter(|a| a.set & f != 0).min_by_key(|a| missing(a, &need)) else { continue };
            flags_needed |= a.needs_all;
            for &(c, q) in &a.consume { need[c as usize] += q as u32; }
            for &(t, q) in &a.tools { need[t as usize] = need[t as usize].max(q as u32); }
        }
        for i in 0..ITEM_COUNT {
            let deficit = need[i].saturating_sub(init.inv[i] as u32 + provided[i]);
            if deficit == 0 { continue; }
            let producer = acts.iter().filter(|a| a.produce.iter().any(|&(p, _)| p as usize == i))
                .min_by_key(|a| {
                    let fuel_missing = a.scale.and_then(|s| s.fuel).is_some_and(|(f, _)| init.inv[f as usize] == 0 && need[f as usize] == 0);
                    (fuel_missing, missing(a, &need).0, a.cost)
                });
            let Some(p) = producer else { continue };
            let out = p.produce.iter().find(|&&(x, _)| x as usize == i).map_or(1, |&(_, n)| n as u32).max(1);
            let batches = deficit.div_ceil(out);
            provided[i] += batches * out;
            flags_needed |= p.needs_all;
            for &(c, q) in &p.consume { need[c as usize] += batches * q as u32; }
            for &(t, q) in &p.tools { need[t as usize] = need[t as usize].max(q as u32); }
            if let Some((f, per)) = p.scale.and_then(|s| s.fuel) { need[f as usize] += batches.div_ceil(per as u32); }
            changed = true;
        }
        if !changed { break; }
    }
    need
}

/// Alcançabilidade relaxada (ignora consumo e ordem). Se o objetivo não é
/// alcançável nem assim, é impossível com estas ações e crenças: a busca nem
/// começa. É uma prova de impossibilidade, não de possibilidade.
pub fn relaxed_reachable(init: &State, goal: &Goal, acts: &[Action]) -> bool {
    let mut f = init.flags;
    let mut cleared = 0u64;
    let mut have = [[false; ITEM_COUNT]; 3];
    for i in 0..ITEM_COUNT { have[0][i] = init.inv[i] > 0; have[1][i] = init.chest[i] > 0; have[2][i] = init.delivered[i] > 0; }
    let ix = |s: Store| match s { Store::Inventory => 0, Store::Chest => 1, Store::Delivered => 2 };
    loop {
        let mut changed = false;
        for a in acts {
            if a.needs_all & !f != 0 { continue; }
            if !a.tools.iter().chain(a.consume.iter()).all(|&(i, _)| have[0][i as usize]) { continue; }
            if a.scale.and_then(|s| s.fuel).is_some_and(|(fu, _)| !have[0][fu as usize]) { continue; }
            if let Some((from, to, i)) = a.transfer {
                if !have[ix(from)][i as usize] { continue; }
                if !have[ix(to)][i as usize] { have[ix(to)][i as usize] = true; changed = true; }
            }
            if a.set & !f != 0 { f |= a.set; changed = true; }
            if a.clear & !cleared != 0 { cleared |= a.clear; changed = true; }
            for &(i, _) in &a.produce { if !have[0][i as usize] { have[0][i as usize] = true; changed = true; } }
        }
        if !changed { break; }
    }
    goal.flags_all & !f == 0 && goal.flags_none & init.flags & !cleared == 0
        && goal.items.iter().all(|&(st, i, q)| q == 0 || have[ix(st)][i as usize])
}

impl Search {
    pub fn new(init: State, goal: Goal, all: &[Action], registry: &Registry, cfg: Config) -> Self {
        let enabled: Vec<Action> = all.iter().filter(|a| registry.enabled(a.skill)).cloned().collect();
        let (actions, _) = relevant(&goal, &init, &enabled);
        let min_cost = actions.iter().map(|a| a.total_cost(1)).min().unwrap_or(1);
        // (custo base, custo por lote, produção por lote) do produtor mais barato.
        let mut producer_cost = [(0u32, 0u32, 1u32); ITEM_COUNT];
        for (i, pc) in producer_cost.iter_mut().enumerate() {
            if let Some((a, n)) = actions.iter().filter_map(|a| a.produce.iter().find(|p| p.0 as usize == i).map(|p| (a, p.1)))
                .min_by_key(|(a, _)| a.total_cost(1)) {
                *pc = (a.total_cost(1), a.scale.map_or(a.total_cost(1), |s| s.cost_per_batch as u32), n.max(1) as u32);
            }
        }
        let mut s = Self { actions, goal, nodes: vec![], open: BinaryHeap::new(), best: HashMap::new(), min_cost, producer_cost, cfg, expanded: 0, result: None };
        s.nodes.push(Node { state: init, parent: usize::MAX, action: usize::MAX, k: 0, g: 0 });
        s.best.insert(init, 0);
        let h = s.h(&init);
        s.open.push(Reverse((h, 0, 0)));
        if !relaxed_reachable(&init, &s.goal, &s.actions) { s.result = Some(Err(PlanError::Unreachable)); }
        s
    }
    fn h(&self, st: &State) -> u32 {
        let unmet = self.goal.unmet(st);
        if unmet == 0 { return 0; }
        if !self.cfg.informed { return self.min_cost; }
        // Demanda recalculada a partir do estado: intermediários já gastos não contam de novo.
        let demand = demand(&self.goal, st, &self.actions);
        let mut h = (self.goal.flags_all & !st.flags).count_ones() * self.min_cost;
        for &(store, i, q) in &self.goal.items {
            if store != Store::Inventory && amount(st, store, i) < q { h += self.min_cost; }
        }
        for i in 0..ITEM_COUNT {
            let deficit = demand[i].saturating_sub(st.inv[i] as u32);
            if deficit == 0 { continue; }
            let (base, per, out) = self.producer_cost[i];
            h += base + per * (deficit.div_ceil(out).saturating_sub(1));
        }
        h
    }
    fn batches(&self, a: &Action, st: &State, dem: &[u32; ITEM_COUNT]) -> u16 {
        let afford = a.affordable(st);
        if afford == 0 { return 0; }
        if a.scale.is_none() {
            let useless = self.cfg.strict && !a.produce.is_empty() && a.set == 0
                && a.produce.iter().all(|&(o, _)| dem[o as usize] <= st.inv[o as usize] as u32);
            return if useless { 0 } else { 1 };
        }
        let want = if let Some((from, to, item)) = a.transfer {
            let goal_q = self.goal.items.iter().filter(|g| g.0 == to && g.1 == item).map(|g| g.2 as u32).max();
            match (goal_q, to) {
                (Some(q), _) => q.saturating_sub(amount(st, to, item) as u32),
                (None, Store::Inventory) => dem[item as usize].saturating_sub(st.inv[item as usize] as u32),
                _ => 0,
            }.min(amount(st, from, item) as u32)
        } else if let Some(&(out, n)) = a.produce.first() {
            dem[out as usize].saturating_sub(st.inv[out as usize] as u32).div_ceil(n.max(1) as u32)
        } else { afford as u32 };
        if want == 0 && self.cfg.strict { return 0; }
        (want.max(1).min(afford as u32)) as u16
    }
    pub fn step(&mut self, budget: usize, learn: &dyn CostModel) -> Poll {
        if self.result.is_some() { return Poll::Done; }
        let mut spent = 0;
        while let Some(Reverse((_, g, ix))) = self.open.pop() {
            let st = self.nodes[ix].state;
            if self.best.get(&st).is_some_and(|&b| b < g) { continue; }
            if self.goal.reached(&st) { self.result = Some(Ok(self.extract(ix))); return Poll::Done; }
            if self.expanded >= self.cfg.max_nodes { self.result = Some(Err(PlanError::Budget)); return Poll::Done; }
            if spent >= budget { self.open.push(Reverse((g + self.h(&st), g, ix))); return Poll::Pending; }
            spent += 1; self.expanded += 1;
            let dem = demand(&self.goal, &st, &self.actions);
            for ai in 0..self.actions.len() {
                let a = &self.actions[ai];
                if !a.flags_ok(&st) || !a.tools_ok(&st) { continue; }
                let k = self.batches(a, &st, &dem);
                if k == 0 { continue; }
                let Some(next) = a.apply(&st, k) else { continue };
                if next == st { continue; }
                let ng = g.saturating_add(a.total_cost(k)).saturating_add(learn.extra(a));
                if self.best.get(&next).is_some_and(|&b| b <= ng) { continue; }
                self.best.insert(next, ng);
                self.nodes.push(Node { state: next, parent: ix, action: ai, k, g: ng });
                let f = ng.saturating_add(self.h(&next));
                self.open.push(Reverse((f, ng, self.nodes.len() - 1)));
            }
        }
        self.result = Some(Err(PlanError::Unreachable));
        Poll::Done
    }
    fn extract(&self, mut ix: usize) -> Plan {
        let cost = self.nodes[ix].g;
        let mut steps = Vec::new();
        while self.nodes[ix].parent != usize::MAX {
            let n = &self.nodes[ix];
            steps.push(Step { action: self.actions[n.action].clone(), batches: n.k });
            ix = n.parent;
        }
        steps.reverse();
        Plan { steps, cost, expanded: self.expanded }
    }
    pub fn take(&mut self) -> Option<Result<Plan, PlanError>> { self.result.take() }
}

/// Planejamento síncrono com diagnóstico honesto da falha.
pub fn plan(init: State, goal: &Goal, all: &[Action], registry: &Registry, cfg: Config, learn: &dyn CostModel) -> Result<Plan, PlanError> {
    let run = |c: Config| {
        let mut s = Search::new(init, goal.clone(), all, registry, c);
        while s.step(usize::MAX, learn) == Poll::Pending {}
        s.take().unwrap_or(Err(PlanError::Unreachable))
    };
    let mut r = run(cfg);
    if cfg.strict && matches!(r, Err(PlanError::Unreachable)) { r = run(Config { strict: false, ..cfg }); }
    match r {
        Err(PlanError::Unreachable) => Err(diagnose(init, goal, all, registry, cfg)),
        other => other,
    }
}

/// Explica por que não há plano: habilidade bloqueada ou crença ausente.
pub fn diagnose(init: State, goal: &Goal, all: &[Action], registry: &Registry, cfg: Config) -> PlanError {
    let everything = Registry::all_for_simulation();
    let attempt = |st: State, reg: &Registry| -> Option<Plan> {
        for c in [cfg, Config { strict: false, ..cfg }] {
            let mut s = Search::new(st, goal.clone(), all, reg, c);
            while s.step(usize::MAX, &NoLearning) == Poll::Pending {}
            if let Some(Ok(p)) = s.take() { return Some(p); }
        }
        None
    };
    if *registry != everything {
        if let Some(p) = attempt(init, &everything) {
            let mut blocked: Vec<SkillId> = p.steps.iter().map(|s| s.action.skill).filter(|k| !registry.enabled(*k)).collect();
            blocked.sort(); blocked.dedup();
            return PlanError::Blocked(blocked);
        }
    }
    use crate::skills::flag::*;
    let knowable = TREE_KNOWN | STONE_KNOWN | COAL_KNOWN | IRON_KNOWN | DIAMOND_KNOWN | WATER_KNOWN | LAVA_KNOWN
        | CHEST_KNOWN | FARM_SITE_KNOWN | PORTAL_SITE_KNOWN | OWNER_KNOWN | GRASS_KNOWN | GRAVEL_KNOWN | CROPS_GROWN;
    let (acts, _) = relevant(goal, &init, all);
    let needed = acts.iter().fold(0u64, |f, a| f | a.needs_all) & knowable & !init.flags;
    let all_acts: Vec<Action> = all.to_vec();
    let quick = |extra: u64| relaxed_reachable(&init.with(extra), goal, &all_acts);
    if needed != 0 && quick(needed) {
        // Minimiza pela relaxação (rápida) e confirma com busca real no fim.
        let mut min = needed;
        for bit in 0..64 {
            let b = 1u64 << bit;
            if min & b != 0 && quick(min & !b) { min &= !b; }
        }
        if attempt(init.with(min), &everything).is_some() { return PlanError::Unknown(min); }
        if attempt(init.with(needed), &everything).is_some() { return PlanError::Unknown(needed); }
    }
    PlanError::Unreachable
}
