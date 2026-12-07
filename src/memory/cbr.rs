//! Case-Based Reasoning: recupera planos que funcionaram em problemas
//! parecidos (revalidados antes do uso) e aprende custo extra para ações
//! que falharam, com decaimento para não punir para sempre.
use crate::mind::goap::{CostModel, Plan};
use crate::skills::{Action, Goal, State};
use std::collections::BTreeMap;

/// Assinatura do problema: fatos e itens relevantes resumidos em bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features { pub flags: u64, pub items: u64, pub goal: u64 }
impl Features {
    pub fn of(s: &State, g: &Goal) -> Self {
        let mut items = 0u64;
        for (i, &n) in s.inv.iter().enumerate() { if n > 0 { items |= 1 << (i % 64); } }
        let mut goal = g.flags_all.rotate_left(7) ^ g.flags_none;
        for &(st, i, _) in &g.items { goal |= 1 << ((i as u64 * 3 + st as u64) % 64); }
        Self { flags: s.flags, items, goal }
    }
    /// Similaridade ponderada de Jaccard; objetivo pesa mais.
    pub fn similarity(&self, o: &Self) -> f32 {
        let j = |a: u64, b: u64| { let u = (a | b).count_ones(); if u == 0 { 1.0 } else { (a & b).count_ones() as f32 / u as f32 } };
        0.5 * j(self.goal, o.goal) + 0.3 * j(self.flags, o.flags) + 0.2 * j(self.items, o.items)
    }
}

#[derive(Clone, Debug)]
pub struct Case { pub features: Features, pub goal: Goal, pub plan: Plan, pub successes: u16, pub failures: u16 }

#[derive(Clone, Debug)]
pub struct CaseBase { cases: Vec<Case>, cap: usize, penalties: BTreeMap<&'static str, (u32, u64)>, pub decay_ticks: u64 }

impl CaseBase {
    pub fn new(cap: usize) -> Self { Self { cases: vec![], cap: cap.max(1), penalties: BTreeMap::new(), decay_ticks: 24_000 } }
    pub fn len(&self) -> usize { self.cases.len() }
    pub fn is_empty(&self) -> bool { self.cases.is_empty() }
    pub fn retain_success(&mut self, s: &State, g: &Goal, plan: &Plan) {
        let f = Features::of(s, g);
        if let Some(c) = self.cases.iter_mut().find(|c| c.goal == *g && c.plan.labels() == plan.labels()) {
            c.successes = c.successes.saturating_add(1); return;
        }
        if self.cases.len() >= self.cap {
            if let Some(ix) = self.cases.iter().enumerate().min_by_key(|(_, c)| c.successes as i32 - 2 * c.failures as i32).map(|(i, _)| i) { self.cases.remove(ix); }
        }
        self.cases.push(Case { features: f, goal: g.clone(), plan: plan.clone(), successes: 1, failures: 0 });
    }
    /// Recupera o caso mais parecido cujo plano ainda funciona agora.
    pub fn retrieve(&self, s: &State, g: &Goal, min_sim: f32) -> Option<&Case> {
        let f = Features::of(s, g);
        self.cases.iter()
            .filter(|c| c.successes > c.failures)
            .map(|c| (c.features.similarity(&f), c))
            .filter(|(sim, c)| *sim >= min_sim && c.plan.simulate(s).is_some_and(|end| g.reached(&end)))
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal))
            .map(|(_, c)| c)
    }
    /// Falha real: aumenta custo da ação e marca o caso.
    pub fn record_failure(&mut self, action: &Action, now: u64) {
        let d = self.decay_ticks;
        let e = self.penalties.entry(action.label).or_insert((0, now));
        e.0 = (decay(e.0, e.1, now, d) + 20).min(400); e.1 = now;
        for c in &mut self.cases { if c.plan.steps.iter().any(|s| s.action.label == action.label) { c.failures = c.failures.saturating_add(1); } }
    }
    pub fn record_success(&mut self, action: &Action, now: u64) {
        let d = self.decay_ticks;
        if let Some(e) = self.penalties.get_mut(action.label) { e.0 = decay(e.0, e.1, now, d) / 2; e.1 = now; }
    }
    fn decayed(&self, p: u32, at: u64, now: u64) -> u32 { decay(p, at, now, self.decay_ticks) }
    pub fn penalty(&self, label: &str) -> u32 { self.penalties.get(label).map_or(0, |e| e.0) }
    /// Visão para o GOAP num instante.
    pub fn at(&self, now: u64) -> Learned<'_> { Learned { base: self, now } }
}

fn decay(p: u32, at: u64, now: u64, every: u64) -> u32 {
    let halvings = (now.saturating_sub(at) / every.max(1)).min(31) as u32;
    p >> halvings
}

pub struct Learned<'a> { base: &'a CaseBase, now: u64 }
impl CostModel for Learned<'_> {
    fn extra(&self, a: &Action) -> u32 { self.base.penalties.get(a.label).map_or(0, |e| self.base.decayed(e.0, e.1, self.now)) }
}
