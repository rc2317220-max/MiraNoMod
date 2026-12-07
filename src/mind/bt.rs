//! Execução: Behavior Tree reativa no topo e máquina de fases por habilidade
//! Prepare → Approach → Act → Observe → Commit/Abort, com locks, timeout,
//! retry, cancelamento seguro e confirmação por evidência. Sem evidência
//! observada não há Commit: nada de sucesso fingido.
use super::goap::{Plan, Step};
use crate::skills::spec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status { Running, Success, Failure }

/// BT reativa: reavaliada da raiz a cada tick, de modo que um perigo novo
/// preempta a tarefa em andamento no mesmo tick.
pub enum Node<B> {
    Sequence(Vec<Node<B>>),
    Selector(Vec<Node<B>>),
    Condition(fn(&B) -> bool),
    Action(fn(&mut B) -> Status),
    Invert(Box<Node<B>>),
}
impl<B> Node<B> {
    pub fn tick(&self, bb: &mut B) -> Status {
        match self {
            Node::Sequence(ch) => { for c in ch { match c.tick(bb) { Status::Success => continue, s => return s } } Status::Success }
            Node::Selector(ch) => { for c in ch { match c.tick(bb) { Status::Failure => continue, s => return s } } Status::Failure }
            Node::Condition(f) => if f(bb) { Status::Success } else { Status::Failure },
            Node::Action(f) => f(bb),
            Node::Invert(c) => match c.tick(bb) { Status::Success => Status::Failure, Status::Failure => Status::Success, s => s },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Prepare, Approach, Act, Observe, Commit, Abort }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail { Precondition, Timeout, Interrupted, EvidenceMismatch, Host, LockBusy }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report { Running, Done, Failed(Fail) }

/// Adaptador do Host. Implementações reais vivem fora do núcleo; testes usam simulação.
pub trait Host {
    fn phase(&mut self, step: &Step, phase: Phase, now: u64) -> Report;
    /// Some(true) = evidência confirma o efeito; Some(false) = contradiz; None = ainda não observada.
    fn evidence(&mut self, step: &Step, now: u64) -> Option<bool>;
    /// Limpeza ao abortar/cancelar (soltar item, parar navegação). Sem reentrância.
    fn cleanup(&mut self, step: &Step);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locks(pub u8);
impl Locks {
    pub fn try_acquire(&mut self, m: u8) -> bool { if self.0 & m != 0 { false } else { self.0 |= m; true } }
    pub fn release(&mut self, m: u8) { self.0 &= !m; }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Running, Committed, Aborted(Fail) }

#[derive(Clone, Debug)]
pub struct SkillRun { pub step: Step, pub phase: Phase, started: u64, attempts: u8, held: u8, cancel: bool, fail: Option<Fail> }

impl SkillRun {
    pub fn new(step: Step, now: u64) -> Self { Self { step, phase: Phase::Prepare, started: now, attempts: 0, held: 0, cancel: false, fail: None } }
    pub fn cancel(&mut self) { self.cancel = true; }
    fn abort(&mut self, f: Fail) { self.fail = Some(f); self.phase = Phase::Abort; }
    pub fn tick(&mut self, host: &mut dyn Host, locks: &mut Locks, now: u64) -> Outcome {
        let sp = spec(self.step.action.skill);
        let timeout = sp.timeout_ticks as u64 * self.step.batches.max(1) as u64;
        if self.cancel && self.phase != Phase::Abort { self.abort(Fail::Interrupted); }
        if self.phase != Phase::Abort && now.saturating_sub(self.started) > timeout { self.abort(Fail::Timeout); }
        loop {
            match self.phase {
                Phase::Prepare => {
                    if self.held == 0 {
                        if !locks.try_acquire(sp.locks) { return Outcome::Running; }
                        self.held = sp.locks;
                    }
                    match host.phase(&self.step, Phase::Prepare, now) {
                        Report::Done => self.phase = Phase::Approach,
                        Report::Running => return Outcome::Running,
                        Report::Failed(f) => self.abort(f),
                    }
                }
                Phase::Approach | Phase::Act => match host.phase(&self.step, self.phase, now) {
                    Report::Done => self.phase = if self.phase == Phase::Approach { Phase::Act } else { Phase::Observe },
                    Report::Running => return Outcome::Running,
                    Report::Failed(f) => self.abort(f),
                },
                Phase::Observe => match host.evidence(&self.step, now) {
                    Some(true) => self.phase = Phase::Commit,
                    None => return Outcome::Running,
                    Some(false) => {
                        if self.attempts < sp.retries { self.attempts += 1; self.phase = Phase::Prepare; return Outcome::Running; }
                        self.abort(Fail::EvidenceMismatch);
                    }
                },
                Phase::Commit => { locks.release(self.held); self.held = 0; return Outcome::Committed; }
                Phase::Abort => {
                    host.cleanup(&self.step);
                    locks.release(self.held); self.held = 0;
                    return Outcome::Aborted(self.fail.unwrap_or(Fail::Host));
                }
            }
        }
    }
}

/// Executa um plano passo a passo; falha devolve índice para aprendizado.
#[derive(Clone, Debug)]
pub struct PlanRunner { pub plan: Plan, pub index: usize, run: Option<SkillRun> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanStatus { Running, Done, Failed { step: usize, fail: Fail } }

impl PlanRunner {
    pub fn new(plan: Plan) -> Self { Self { plan, index: 0, run: None } }
    pub fn current(&self) -> Option<&Step> { self.plan.steps.get(self.index) }
    pub fn cancel(&mut self) { if let Some(r) = &mut self.run { r.cancel(); } }
    pub fn tick(&mut self, host: &mut dyn Host, locks: &mut Locks, now: u64) -> PlanStatus {
        loop {
            let Some(step) = self.plan.steps.get(self.index) else { return PlanStatus::Done };
            let run = self.run.get_or_insert_with(|| SkillRun::new(step.clone(), now));
            match run.tick(host, locks, now) {
                Outcome::Running => return PlanStatus::Running,
                Outcome::Committed => { self.index += 1; self.run = None; }
                Outcome::Aborted(fail) => { self.run = None; return PlanStatus::Failed { step: self.index, fail }; }
            }
        }
    }
}
