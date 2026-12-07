//! Mente em camadas da Mira (núcleo puro, sem SDK):
//! crenças → Utility (objetivo) → HTN (projeto) → GOAP (ações) → BT/fases
//! (execução com evidência) → memória/CBR (aprendizado).
//! Nada aqui altera o mundo; o Host aplica ações reais e devolve evidência.
pub mod beliefs;
pub mod utility;
pub mod htn;
pub mod goap;
pub mod bt;
pub mod reasoning;
#[cfg(test)]
mod tests;

use crate::memory::cbr::CaseBase;
use crate::memory::episodic::{Episode, Episodic, Kind};
use crate::skills::{catalog, Action, Goal, Registry, SkillId, State};
use bt::{Host, Locks, PlanRunner, PlanStatus};
use goap::{Config, PlanError};
use htn::{HtnError, Project, Task};
use reasoning::{Deliberation, Deliberator, TickBudget};
use std::collections::VecDeque;
use utility::{Context, Objective, Selector};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Directive {
    Idle,
    /// Reflexos de sobrevivência (núcleo legado brain::choose) têm prioridade.
    Survive,
    Thinking,
    Executing(&'static str),
    Construct(crate::construction::Design),
    Explore(u64),
    Ask(&'static str),
    Blocked(Vec<SkillId>),
    NeedKnowledge(u64),
    TaskDone(&'static str),
    TaskFailed(&'static str),
    Socialize,
    Rest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdoptError { Htn(HtnError), Blocked(Vec<SkillId>), NeedKnowledge(u64) }

pub struct Mind {
    pub selector: Selector,
    pub deliberator: Deliberator,
    pub registry: Registry,
    pub agenda: VecDeque<Task>,
    pub runner: Option<PlanRunner>,
    pub locks: Locks,
    pub cases: CaseBase,
    pub episodes: Episodic,
    actions: Vec<Action>,
    failures: u8,
    pub max_failures: u8,
    cfg: Config,
}

impl Mind {
    pub fn new(registry: Registry) -> Self {
        let cfg = Config::default();
        Self { selector: Selector::default(), deliberator: Deliberator::new(cfg, TickBudget::new(2_000)), registry,
            agenda: VecDeque::new(), runner: None, locks: Locks::default(), cases: CaseBase::new(64),
            episodes: Episodic::new(256, 72_000), actions: catalog::actions(), failures: 0, max_failures: 3, cfg }
    }
    pub fn actions(&self) -> &[Action] { &self.actions }

    /// Aceita um projeto: decompõe via HTN validando cada passo com GOAP.
    pub fn adopt(&mut self, p: Project, s: &State, now: u64) -> Result<Vec<&'static str>, AdoptError> {
        let (acts, reg, cfg) = (self.actions.clone(), self.registry.clone(), self.cfg);
        let learn = self.cases.at(now);
        let mut last_err = None;
        let mut validate = |st: &State, g: &Goal| match goap::plan(*st, g, &acts, &reg, cfg, &learn) {
            Ok(plan) => plan.simulate(st).ok_or(HtnError::Infeasible),
            Err(PlanError::Budget) => Err(HtnError::Budget),
            Err(e) => { last_err = Some(e); Err(HtnError::Infeasible) }
        };
        let r = htn::decompose(p, s, &htn::Limits::default(), &mut validate);
        match r {
            Ok(d) => { self.agenda.extend(d.tasks); self.failures = 0; Ok(d.methods) }
            Err(e) => Err(match last_err {
                Some(PlanError::Blocked(b)) => AdoptError::Blocked(b),
                Some(PlanError::Unknown(k)) => AdoptError::NeedKnowledge(k),
                _ => AdoptError::Htn(e),
            }),
        }
    }
    /// Objetivo simples vindo da linguagem (ex.: "pega 192 pedras").
    pub fn enqueue(&mut self, label: &'static str, goal: Goal) { self.agenda.push_back(Task::Achieve { label, goal }); }
    pub fn cancel_all(&mut self) {
        if let Some(r) = &mut self.runner { r.cancel(); }
        self.agenda.clear(); self.deliberator.abandon();
    }

    pub fn tick(&mut self, now: u64, ctx: &Context, s: &State, host: &mut dyn Host) -> Directive {
        let mut c = *ctx;
        c.task_pending = if self.agenda.is_empty() { 0.0 } else { 1.0 };
        let choice = self.selector.choose(&c, now, &[]);
        match choice.objective {
            Objective::Survive => {
                // Preempção segura: cancela a habilidade atual com cleanup.
                if let Some(r) = &mut self.runner { r.cancel(); let _ = r.tick(host, &mut self.locks, now); }
                self.runner = None;
                return Directive::Survive;
            }
            Objective::Socialize => return Directive::Socialize,
            Objective::Rest if self.agenda.is_empty() => return Directive::Rest,
            Objective::Explore if self.agenda.is_empty() => return Directive::Explore(0),
            _ => {}
        }
        let Some(task) = self.agenda.front().cloned() else { return Directive::Idle };
        match task {
            Task::Compound(p) => {
                self.agenda.pop_front();
                return match self.adopt(p, s, now) {
                    Ok(_) => Directive::Thinking,
                    Err(AdoptError::Blocked(b)) => Directive::Blocked(b),
                    Err(AdoptError::NeedKnowledge(k)) => Directive::NeedKnowledge(k),
                    Err(AdoptError::Htn(_)) => Directive::TaskFailed("projeto sem método viável"),
                };
            }
            Task::Construct(d) => { self.agenda.pop_front(); return Directive::Construct(d); }
            Task::Explore(k) => { self.agenda.pop_front(); return Directive::Explore(k); }
            Task::Ask(q) => { self.agenda.pop_front(); return Directive::Ask(q); }
            Task::Achieve { label, goal } => {
                if let Some(r) = &mut self.runner {
                    if !reasoning::still_valid(&r.plan, r.index, s, &goal) {
                        // O mundo mudou: cancela com cleanup e replaneja (incremental via cache).
                        r.cancel(); let _ = r.tick(host, &mut self.locks, now);
                        self.runner = None;
                    }
                }
                if self.runner.is_none() {
                    let learn = self.cases.at(now);
                    match self.deliberator.tick(s, &goal, &self.actions, &self.registry, &learn) {
                        Deliberation::Thinking => return Directive::Thinking,
                        Deliberation::Failed(PlanError::Blocked(b)) => { self.agenda.pop_front(); return Directive::Blocked(b); }
                        Deliberation::Failed(PlanError::Unknown(k)) => { self.agenda.pop_front(); return Directive::NeedKnowledge(k); }
                        Deliberation::Failed(_) => { self.agenda.pop_front(); return Directive::TaskFailed(label); }
                        Deliberation::Ready(p) if p.steps.is_empty() => { self.agenda.pop_front(); return Directive::TaskDone(label); }
                        Deliberation::Ready(p) => self.runner = Some(PlanRunner::new(p)),
                    }
                }
                let r = self.runner.as_mut().unwrap();
                let before = r.index;
                let status = r.tick(host, &mut self.locks, now);
                for st in &r.plan.steps[before..r.index] { self.cases.record_success(&st.action, now); }
                match status {
                    PlanStatus::Running => Directive::Executing(r.current().map_or(label, |s| s.action.label)),
                    PlanStatus::Done => {
                        let plan = self.runner.take().unwrap().plan;
                        self.cases.retain_success(s, &goal, &plan);
                        self.episodes.record(Episode { tick: now, kind: Kind::TaskDone, what: label.into(), place: None, actors: vec![], salience: 30 });
                        self.agenda.pop_front(); self.failures = 0;
                        Directive::TaskDone(label)
                    }
                    PlanStatus::Failed { step, .. } => {
                        let plan = self.runner.take().unwrap().plan;
                        let failed = &plan.steps[step].action;
                        self.cases.record_failure(failed, now);
                        self.deliberator.cache.invalidate_skill(failed.skill);
                        self.failures += 1;
                        if self.failures >= self.max_failures {
                            self.episodes.record(Episode { tick: now, kind: Kind::TaskFailed, what: label.into(), place: None, actors: vec![], salience: 60 });
                            self.agenda.pop_front(); self.failures = 0;
                            return Directive::TaskFailed(label);
                        }
                        Directive::Thinking
                    }
                }
            }
        }
    }
}
