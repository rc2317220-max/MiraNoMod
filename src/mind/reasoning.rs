//! Raciocínio rápido: cache de planos com revalidação por simulação, reparo
//! incremental (mantém o sufixo ainda válido), busca fatiada entre ticks e
//! orçamento adaptativo (ex.: 2 ms por tick) medido pelo adaptador.
use super::goap::{Config, CostModel, Plan, PlanError, Poll, Search};
use crate::skills::{Action, Goal, Registry, State};
use std::collections::VecDeque;

/// Orçamento adaptativo: converte tempo-alvo em nós usando média móvel do
/// custo por nó informado pelo Host (o núcleo não lê relógio).
#[derive(Clone, Copy, Debug)]
pub struct TickBudget { pub target_us: u32, ns_per_node: u32, pub min_nodes: usize, pub max_nodes: usize }
impl TickBudget {
    pub fn new(target_us: u32) -> Self { Self { target_us, ns_per_node: 2_000, min_nodes: 8, max_nodes: 20_000 } }
    pub fn nodes(&self) -> usize {
        let n = (self.target_us as u64 * 1000 / self.ns_per_node.max(1) as u64) as usize;
        n.clamp(self.min_nodes, self.max_nodes)
    }
    /// Informa o tempo real gasto expandindo `nodes` (EWMA 1/4).
    pub fn report(&mut self, nodes: usize, elapsed_us: u32) {
        if nodes == 0 { return; }
        let sample = ((elapsed_us as u64 * 1000) / nodes as u64).clamp(1, 10_000_000) as u32;
        self.ns_per_node = ((self.ns_per_node as u64 * 3 + sample as u64) / 4) as u32;
    }
}

/// Cache LRU limitado de planos por objetivo.
#[derive(Clone, Debug)]
pub struct PlanCache { entries: VecDeque<(Goal, Plan)>, cap: usize, pub hits: u32, pub misses: u32 }
impl PlanCache {
    pub fn new(cap: usize) -> Self { Self { entries: VecDeque::new(), cap: cap.max(1), hits: 0, misses: 0 } }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    /// Reaproveita só se o plano ainda funciona a partir do estado atual e
    /// usa apenas habilidades habilitadas agora.
    pub fn lookup(&mut self, goal: &Goal, s: &State, reg: &Registry) -> Option<Plan> {
        let pos = self.entries.iter().position(|(g, p)| g == goal
            && p.steps.iter().all(|st| reg.enabled(st.action.skill))
            && p.simulate(s).is_some_and(|end| goal.reached(&end)));
        match pos {
            Some(i) => { let e = self.entries.remove(i).unwrap(); let p = e.1.clone(); self.entries.push_front(e); self.hits += 1; Some(p) }
            None => { self.misses += 1; None }
        }
    }
    pub fn store(&mut self, goal: Goal, plan: Plan) {
        self.entries.retain(|(g, _)| *g != goal);
        self.entries.push_front((goal, plan));
        self.entries.truncate(self.cap);
    }
    pub fn invalidate_skill(&mut self, skill: crate::skills::SkillId) {
        self.entries.retain(|(_, p)| p.steps.iter().all(|s| s.action.skill != skill));
    }
}

/// Reparo incremental: se o restante do plano ainda leva ao objetivo, mantém.
pub fn still_valid(plan: &Plan, from: usize, s: &State, goal: &Goal) -> bool {
    let mut cur = *s;
    for st in &plan.steps[from.min(plan.steps.len())..] {
        match st.action.apply(&cur, st.batches) { Some(n) => cur = n, None => return false }
    }
    goal.reached(&cur)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Deliberation { Thinking, Ready(Plan), Failed(PlanError) }

/// Deliberador fatiado: uma busca por vez, retomada a cada tick.
pub struct Deliberator { pub cache: PlanCache, pub budget: TickBudget, job: Option<(Goal, Search)>, cfg: Config }
impl Deliberator {
    pub fn new(cfg: Config, budget: TickBudget) -> Self { Self { cache: PlanCache::new(32), budget, job: None, cfg } }
    pub fn busy(&self) -> bool { self.job.is_some() }
    pub fn abandon(&mut self) { self.job = None; }
    pub fn tick(&mut self, s: &State, goal: &Goal, actions: &[Action], reg: &Registry, learn: &dyn CostModel) -> Deliberation {
        if goal.reached(s) { self.job = None; return Deliberation::Ready(Plan { steps: vec![], cost: 0, expanded: 0 }); }
        if self.job.as_ref().is_some_and(|(g, _)| g != goal) { self.job = None; }
        if self.job.is_none() {
            if let Some(p) = self.cache.lookup(goal, s, reg) { return Deliberation::Ready(p); }
            self.job = Some((goal.clone(), Search::new(*s, goal.clone(), actions, reg, self.cfg)));
        }
        let (_, search) = self.job.as_mut().unwrap();
        match search.step(self.budget.nodes(), learn) {
            Poll::Pending => Deliberation::Thinking,
            Poll::Done => {
                let (g, mut search) = self.job.take().unwrap();
                match search.take().unwrap_or(Err(PlanError::Unreachable)) {
                    Ok(p) => { self.cache.store(g, p.clone()); Deliberation::Ready(p) }
                    Err(PlanError::Unreachable) => Deliberation::Failed(super::goap::diagnose(*s, &g, actions, reg, self.cfg)),
                    Err(e) => Deliberation::Failed(e),
                }
            }
        }
    }
}
