use super::beliefs::{Belief, Beliefs, Source, Status as Bs};
use super::bt::{Fail, Locks, Node, Outcome, Phase, Report, SkillRun, Status, Host};
use super::goap::{self, Config, NoLearning, PlanError, Poll, Search};
use super::htn::{self, Project, Task};
use super::reasoning::*;
use super::utility::*;
use super::*;
use crate::construction::{Design, Material, Shape};
use crate::skills::{flag::*, Item::*, *};

fn sim() -> Registry { Registry::all_for_simulation() }
fn acts() -> Vec<Action> { catalog::actions() }
fn base() -> State { State::default().with(SAFE | TREE_KNOWN | STONE_KNOWN | COAL_KNOWN) }

// ---------- crenças ----------
#[test] fn belief_status_lifecycle() {
    let mut b: Beliefs<&str, i32> = Beliefs::new(8);
    assert_eq!(b.status(&"ferro", 0), Bs::Unknown);
    b.observe("ferro", 3, 10, 100);
    assert_eq!(b.status(&"ferro", 50), Bs::Confirmed);
    assert_eq!(b.status(&"ferro", 200), Bs::Stale);
    assert!(b.claim("base", 1, 7, 10, 0));
    assert_eq!(b.status(&"base", 10), Bs::Unverified);
    assert_eq!(b.confirmed(&"base", 10), None);
}
#[test] fn player_claim_does_not_override_fresh_perception() {
    let mut b: Beliefs<&str, i32> = Beliefs::new(8);
    b.observe("baú", 5, 0, 100);
    assert!(!b.claim("baú", 64, 9, 1, 100));
    assert_eq!(b.confirmed(&"baú", 1), Some(&5));
    b.refute(&"baú");
    assert_eq!(b.status(&"baú", 1), Bs::Unknown);
}
#[test] fn beliefs_are_bounded_and_forget_weakest() {
    let mut b: Beliefs<u32, u8> = Beliefs::new(4);
    for i in 0..4 { b.observe(i, 0, 100, 1000); }
    b.claim(99, 1, 1, 100, 1000);
    assert_eq!(b.len(), 4);
    b.observe(7, 0, 100, 1000);
    assert_eq!(b.len(), 4);
    assert_eq!(b.status(&99, 100), Bs::Unknown, "afirmação não verificada é a primeira a sair");
}
#[test] fn confidence_decays() {
    let b = Belief { value: 1, source: Source::Perception, confidence: 100, observed_tick: 0, ttl: 100 };
    assert_eq!(b.effective_confidence(50), 50);
    assert_eq!(b.effective_confidence(100), 0);
}

// ---------- utility ----------
#[test] fn curves_stay_in_unit_range() {
    let cs = [Curve::Linear { m: 2.0, b: -0.5 }, Curve::Power { n: 3 }, Curve::InversePower { n: 2 },
        Curve::Sigmoid { mid: 0.5, width: 0.2 }, Curve::Step { at: 0.3 }, Curve::Constant(4.0)];
    for c in cs { for i in -2..=12 { let v = c.eval(i as f32 / 10.0); assert!((0.0..=1.0).contains(&v), "{c:?}"); } assert_eq!(c.eval(f32::NAN), c.eval(0.0)); }
    let s = Curve::Sigmoid { mid: 0.5, width: 0.4 };
    assert!(s.eval(0.2) < 0.1 && s.eval(0.8) > 0.9 && (s.eval(0.5) - 0.5).abs() < 1e-6);
}
#[test] fn danger_selects_survival() {
    let mut sel = Selector::default();
    let c = Context { danger: 0.9, owner_request: 1.0, owner_trust: 1.0, ..Default::default() };
    assert_eq!(sel.choose(&c, 0, &[]).objective, Objective::Survive);
}
#[test] fn hysteresis_prevents_flapping() {
    let mut sel = Selector::default();
    let work = Context { task_pending: 1.0, task_progress: 0.5, social_need: 0.2, ..Default::default() };
    assert_eq!(sel.choose(&work, 0, &[]).objective, Objective::Work);
    // Leve aumento social depois do compromisso mínimo não deve trocar.
    let tempt = Context { social_need: 0.95, ..work };
    let ch = sel.choose(&tempt, 100, &[]);
    assert_eq!(ch.objective, Objective::Work, "{:?}", ch.ranking);
    assert!(!ch.switched);
}
#[test] fn critical_survival_breaks_commitment() {
    let mut sel = Selector::default();
    let work = Context { task_pending: 1.0, ..Default::default() };
    sel.choose(&work, 0, &[]);
    let ch = sel.choose(&Context { danger: 1.0, ..work }, 1, &[]);
    assert_eq!(ch.objective, Objective::Survive);
    assert!(ch.switched);
}
#[test] fn vetoes_are_hard_constraints() {
    let mut sel = Selector::default();
    let c = Context { owner_request: 1.0, owner_trust: 1.0, ..Default::default() };
    assert_ne!(sel.choose(&c, 0, &[Objective::Help]).objective, Objective::Help);
}

// ---------- GOAP ----------
#[test] fn goap_builds_tool_chain_from_nothing() {
    let p = goap::plan(base(), &Goal::item(WoodenPickaxe, 1), &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    let end = p.simulate(&base()).unwrap();
    assert!(end.count(WoodenPickaxe) == 1);
    assert_eq!(p.steps[0].action.label, "ir até árvore");
    assert!(p.labels().contains(&"colocar bancada"));
}
#[test] fn goap_scales_batches_for_three_stacks() {
    let s = base().give(Coal, 0);
    let goal = Goal::item(Stone, 192);
    let p = goap::plan(s, &goal, &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    let end = p.simulate(&s).unwrap();
    assert!(end.count(Stone) >= 192);
    assert!(p.steps.len() < 25, "{:?}", p.labels());
    assert!(p.expanded < 3000, "expandiu {}", p.expanded);
}
#[test] fn goap_reports_blocked_skills_instead_of_pretending() {
    let reg = Registry::none().with(&[SkillId::Move, SkillId::Mine, SkillId::Craft, SkillId::Place]);
    let s = base().give(Cobblestone, 10).give(Coal, 2);
    let r = goap::plan(s, &Goal::item(Stone, 8), &acts(), &reg, Config::default(), &NoLearning);
    assert_eq!(r, Err(PlanError::Blocked(vec![SkillId::Smelt])));
    let none = goap::plan(s, &Goal::item(Stone, 8), &acts(), &Registry::none(), Config::default(), &NoLearning);
    assert!(matches!(none, Err(PlanError::Blocked(_))));
}
#[test] fn goap_asks_for_missing_knowledge() {
    let s = base().give(StonePickaxe, 1).give(Stick, 4).give(Coal, 4).with(TABLE_KNOWN | FURNACE_KNOWN);
    let r = goap::plan(s, &Goal::item(IronPickaxe, 1), &acts(), &sim(), Config::default(), &NoLearning);
    assert_eq!(r, Err(PlanError::Unknown(IRON_KNOWN)));
}
#[test] fn goap_budget_is_not_impossibility() {
    let r = goap::plan(base(), &Goal::item(WoodenPickaxe, 1), &acts(), &sim(), Config { max_nodes: 2, ..Config::default() }, &NoLearning);
    assert_eq!(r, Err(PlanError::Budget));
}
#[test] fn goap_respects_permissions_for_chest() {
    let s = base().with(CHEST_KNOWN).in_chest(Bread, 5).with(HUNGRY);
    let r = goap::plan(s, &Goal { flags_none: HUNGRY, ..Default::default() }, &acts(), &sim(), Config::default(), &NoLearning);
    assert!(r.is_err(), "sem CHEST_AUTH não pega comida do baú");
    let ok = goap::plan(s.with(CHEST_AUTH), &Goal { flags_none: HUNGRY, ..Default::default() }, &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    assert_eq!(ok.labels(), vec!["ir até baú", "pegar do baú", "comer pão"]);
}
#[test] fn sliced_search_matches_synchronous() {
    let goal = Goal::item(WoodenPickaxe, 1);
    let sync = goap::plan(base(), &goal, &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    let mut s = Search::new(base(), goal, &acts(), &sim(), Config::default());
    let mut ticks = 0;
    while s.step(3, &NoLearning) == Poll::Pending { ticks += 1; }
    assert!(ticks > 1);
    assert_eq!(s.take().unwrap().unwrap().cost, sync.cost);
}
#[test] fn learned_penalty_changes_choice() {
    let s = base().give(Cobblestone, 8).give(Coal, 1).give(Planks, 8).with(FURNACE_KNOWN);
    let goal = Goal::item(Stone, 8);
    let p1 = goap::plan(s, &goal, &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    let used = p1.steps.iter().find(|x| x.action.skill == SkillId::Smelt).unwrap().action.clone();
    let mut cb = crate::memory::cbr::CaseBase::new(8);
    for _ in 0..5 { cb.record_failure(&used, 0); }
    let p2 = goap::plan(s, &goal, &acts(), &sim(), Config::default(), &cb.at(0)).unwrap();
    let used2 = p2.steps.iter().find(|x| x.action.skill == SkillId::Smelt).unwrap().action.label;
    assert_ne!(used.label, used2);
}

// ---------- HTN ----------
fn validator() -> impl FnMut(&State, &Goal) -> Result<State, htn::HtnError> {
    let a = acts();
    move |s: &State, g: &Goal| match goap::plan(*s, g, &a, &sim(), Config::default(), &NoLearning) {
        Ok(p) => p.simulate(s).ok_or(htn::HtnError::Infeasible),
        Err(PlanError::Budget) => Err(htn::HtnError::Budget),
        Err(_) => Err(htn::HtnError::Infeasible),
    }
}
#[test] fn htn_house_collects_material_then_builds() {
    let d = Design { shape: Shape::Shelter, material: Material::Cobble, width: 5, depth: 5 };
    let (item, n) = htn::house_materials(d).unwrap();
    assert_eq!(item, Cobblestone); assert!(n > 50);
    let r = htn::decompose(Project::BuildHouse(d), &base(), &htn::Limits::default(), &mut validator()).unwrap();
    assert_eq!(r.methods, vec!["coletar material"]);
    assert!(matches!(r.tasks.last(), Some(Task::Construct(_))));
    assert!(r.projected.has(STRUCTURE_BUILT));
}
#[test] fn htn_house_prefers_existing_material() {
    let d = Design { shape: Shape::Wall, material: Material::Oak, width: 4, depth: 2 };
    let (item, n) = htn::house_materials(d).unwrap();
    let s = base().give(item, n);
    let r = htn::decompose(Project::BuildHouse(d), &s, &htn::Limits::default(), &mut validator()).unwrap();
    assert_eq!(r.methods, vec!["já tem material"]);
}
#[test] fn htn_nether_backtracks_between_methods() {
    let lim = htn::Limits::default();
    // Sem lava/água conhecidas: precisa explorar.
    let r = htn::decompose(Project::GoNether, &base().give(Bread, 8), &lim, &mut validator()).unwrap();
    assert!(matches!(r.tasks.last(), Some(Task::Explore(_))), "{:?}", r.tasks);
    // Com lava, água, ferro e diamante conhecidos: molda obsidiana.
    let rich = base().give(Bread, 8).with(LAVA_KNOWN | WATER_KNOWN | IRON_KNOWN | DIAMOND_KNOWN | GRAVEL_KNOWN | PORTAL_SITE_KNOWN);
    let r = htn::decompose(Project::GoNether, &rich, &lim, &mut validator()).unwrap();
    assert!(r.methods.contains(&"moldar obsidiana"), "{:?}", r.methods);
    assert!(r.projected.has(IN_NETHER));
    assert!(!r.tasks.iter().any(|t| matches!(t, Task::Ask(_))), "não pergunta quando há plano");
    // Orçamento insuficiente aborta em vez de virar pergunta ou outro método.
    let mut tiny = |_: &State, _: &Goal| -> Result<State, htn::HtnError> { Err(htn::HtnError::Budget) };
    assert_eq!(htn::decompose(Project::GoNether, &rich, &lim, &mut tiny), Err(htn::HtnError::Budget));
}
#[test] fn goap_long_horizon_obsidian_is_fast() {
    let rich = base().with(LAVA_KNOWN | WATER_KNOWN | IRON_KNOWN | DIAMOND_KNOWN);
    let p = goap::plan(rich, &Goal::item(Obsidian, 10), &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    assert!(p.steps.len() >= 20, "{:?}", p.labels());
    assert!(p.expanded < 1500, "expandiu {}", p.expanded);
    assert!(p.simulate(&rich).unwrap().count(Obsidian) >= 10);
}
#[test] fn htn_farm_requires_seeds_and_water() {
    let s = base().with(GRASS_KNOWN | FARM_SITE_KNOWN | WATER_KNOWN);
    let r = htn::decompose(Project::MakeFarm { plots: 9 }, &s, &htn::Limits::default(), &mut validator()).unwrap();
    assert!(r.projected.has(CROPS_PLANTED));
    let dry = base().with(GRASS_KNOWN | FARM_SITE_KNOWN);
    assert!(htn::decompose(Project::MakeFarm { plots: 9 }, &dry, &htn::Limits::default(), &mut validator()).is_err());
}

// ---------- execução ----------
#[derive(Default)]
struct SimHost { state: State, phases: Vec<Phase>, cleanups: u32, bad_evidence: u32, slow_ticks: u32, fail_label: Option<&'static str> }
impl Host for SimHost {
    fn phase(&mut self, step: &goap::Step, phase: Phase, _now: u64) -> Report {
        self.phases.push(phase);
        if self.slow_ticks > 0 { self.slow_ticks -= 1; return Report::Running; }
        if phase == Phase::Act {
            if self.fail_label == Some(step.action.label) { return Report::Failed(Fail::Host); }
            match step.action.apply(&self.state, step.batches) { Some(n) => self.state = n, None => return Report::Failed(Fail::Precondition) }
        }
        Report::Done
    }
    fn evidence(&mut self, _s: &goap::Step, _now: u64) -> Option<bool> {
        if self.bad_evidence > 0 { self.bad_evidence -= 1; Some(false) } else { Some(true) }
    }
    fn cleanup(&mut self, _s: &goap::Step) { self.cleanups += 1; }
}
fn one_step(label: &str, k: u16) -> goap::Step {
    goap::Step { action: acts().into_iter().find(|a| a.label == label).unwrap(), batches: k }
}
#[test] fn phases_run_in_order_and_commit_on_evidence() {
    let mut h = SimHost { state: State::default().give(Log, 1), ..Default::default() };
    let mut locks = Locks::default();
    let mut r = SkillRun::new(one_step("fabricar tábuas", 1), 0);
    assert_eq!(r.tick(&mut h, &mut locks, 0), Outcome::Committed);
    assert_eq!(h.phases, vec![Phase::Prepare, Phase::Approach, Phase::Act]);
    assert_eq!(h.state.count(Planks), 4);
    assert_eq!(locks, Locks::default());
}
#[test] fn wrong_evidence_retries_then_aborts_with_cleanup() {
    let mut h = SimHost { state: State::default().give(Log, 4), bad_evidence: 10, ..Default::default() };
    let mut locks = Locks::default();
    let mut r = SkillRun::new(one_step("fabricar tábuas", 1), 0);
    let mut out = Outcome::Running;
    for t in 0..10 { out = r.tick(&mut h, &mut locks, t); if out != Outcome::Running { break; } }
    assert_eq!(out, Outcome::Aborted(Fail::EvidenceMismatch));
    assert_eq!(h.cleanups, 1);
    assert_eq!(locks.0, 0);
}
#[test] fn locks_serialize_conflicting_skills_and_cancel_cleans_up() {
    let mut h = SimHost { state: State::default().give(Log, 4), slow_ticks: 100, ..Default::default() };
    let mut locks = Locks::default();
    let mut a = SkillRun::new(one_step("fabricar tábuas", 1), 0);
    let mut b = SkillRun::new(one_step("fabricar tábuas", 1), 0);
    assert_eq!(a.tick(&mut h, &mut locks, 0), Outcome::Running);
    let n = h.phases.len();
    assert_eq!(b.tick(&mut h, &mut locks, 0), Outcome::Running);
    assert_eq!(h.phases.len(), n, "b espera o lock sem chamar o Host");
    a.cancel();
    assert_eq!(a.tick(&mut h, &mut locks, 1), Outcome::Aborted(Fail::Interrupted));
    assert_eq!((h.cleanups, locks.0), (1, 0));
}
#[test] fn timeout_aborts() {
    let mut h = SimHost { slow_ticks: u32::MAX, ..Default::default() };
    let mut locks = Locks::default();
    let mut r = SkillRun::new(one_step("comer pão", 1), 0);
    assert_eq!(r.tick(&mut h, &mut locks, 0), Outcome::Running);
    assert_eq!(r.tick(&mut h, &mut locks, 10_000), Outcome::Aborted(Fail::Timeout));
}
#[test] fn reactive_tree_preempts() {
    struct Bb { danger: bool, worked: u32, fled: u32 }
    let tree: Node<Bb> = Node::Selector(vec![
        Node::Sequence(vec![Node::Condition(|b| b.danger), Node::Action(|b| { b.fled += 1; Status::Running })]),
        Node::Action(|b| { b.worked += 1; Status::Running }),
    ]);
    let mut bb = Bb { danger: false, worked: 0, fled: 0 };
    tree.tick(&mut bb); bb.danger = true; tree.tick(&mut bb);
    assert_eq!((bb.worked, bb.fled), (1, 1));
}

// ---------- raciocínio rápido ----------
#[test] fn cache_reuses_valid_plans_without_search() {
    let mut d = Deliberator::new(Config::default(), TickBudget::new(1_000_000));
    let g = Goal::item(WoodenPickaxe, 1);
    let first = loop { match d.tick(&base(), &g, &acts(), &sim(), &NoLearning) { Deliberation::Ready(p) => break p, Deliberation::Thinking => {}, e => panic!("{e:?}") } };
    assert!(first.expanded > 0);
    assert!(matches!(d.tick(&base(), &g, &acts(), &sim(), &NoLearning), Deliberation::Ready(_)));
    assert_eq!(d.cache.hits, 1);
    // Plano em cache não é usado com habilidade desabilitada.
    let reg = Registry::none().with(&[SkillId::Move, SkillId::Mine]);
    assert!(d.cache.lookup(&g, &base(), &reg).is_none());
}
#[test] fn incremental_repair_detects_world_change() {
    let g = Goal::item(WoodenPickaxe, 1);
    let p = goap::plan(base(), &g, &acts(), &sim(), Config::default(), &NoLearning).unwrap();
    assert!(still_valid(&p, 0, &base(), &g));
    assert!(!still_valid(&p, 0, &State::default(), &g));
}
#[test] fn tick_budget_adapts_to_measured_speed() {
    let mut b = TickBudget::new(2_000);
    let n0 = b.nodes();
    for _ in 0..20 { b.report(100, 2_000); } // 20 µs por nó: máquina lenta
    assert!(b.nodes() < n0);
    assert!(b.nodes() >= b.min_nodes);
}

// ---------- mente completa ----------
fn work_ctx() -> Context { Context { task_progress: 0.5, ..Default::default() } }
#[test] fn mind_plans_executes_and_learns() {
    let mut m = Mind::new(sim());
    let mut h = SimHost { state: base(), ..Default::default() };
    m.enqueue("picareta", Goal::item(WoodenPickaxe, 1));
    let mut last = Directive::Idle;
    for t in 0..200 { last = m.tick(t, &work_ctx(), &h.state.clone(), &mut h); if matches!(last, Directive::TaskDone(_)) { break; } }
    assert_eq!(last, Directive::TaskDone("picareta"));
    assert_eq!(h.state.count(WoodenPickaxe), 1);
    assert_eq!(m.cases.len(), 1);
    assert_eq!(m.episodes.len(), 1);
}
#[test] fn mind_survival_preempts_running_skill() {
    let mut m = Mind::new(sim());
    let mut h = SimHost { state: base(), slow_ticks: 1000, ..Default::default() };
    m.enqueue("picareta", Goal::item(WoodenPickaxe, 1));
    for t in 0..5 { m.tick(t, &work_ctx(), &h.state.clone(), &mut h); }
    assert!(m.runner.is_some());
    let d = m.tick(6, &Context { danger: 1.0, ..work_ctx() }, &h.state.clone(), &mut h);
    assert_eq!(d, Directive::Survive);
    assert!(m.runner.is_none());
    assert_eq!(h.cleanups, 1);
    assert_eq!(m.agenda.len(), 1, "tarefa pausada, não perdida");
}
#[test] fn mind_gives_up_honestly_after_repeated_failures() {
    let mut m = Mind::new(sim());
    let mut h = SimHost { state: base(), fail_label: Some("cortar tronco"), ..Default::default() };
    m.enqueue("picareta", Goal::item(WoodenPickaxe, 1));
    let mut last = Directive::Idle;
    for t in 0..300 { last = m.tick(t, &work_ctx(), &h.state.clone(), &mut h); if matches!(last, Directive::TaskFailed(_)) { break; } }
    assert_eq!(last, Directive::TaskFailed("picareta"));
    assert_eq!(h.state.count(WoodenPickaxe), 0);
    assert!(m.cases.penalty("cortar tronco") > 0);
}
#[test] fn mind_reports_blocked_when_no_adapters() {
    let mut m = Mind::new(Registry::none());
    let mut h = SimHost { state: base(), ..Default::default() };
    m.enqueue("picareta", Goal::item(WoodenPickaxe, 1));
    let mut last = Directive::Idle;
    for t in 0..50 { last = m.tick(t, &work_ctx(), &h.state.clone(), &mut h); if !matches!(last, Directive::Thinking) { break; } }
    assert!(matches!(last, Directive::Blocked(ref v) if v.contains(&SkillId::Craft)), "{last:?}");
    assert_eq!(h.state, base(), "nada mudou no mundo");
}
#[test] fn mind_adopts_projects() {
    let mut m = Mind::new(sim());
    let methods = m.adopt(Project::MakeFarm { plots: 4 }, &base().with(GRASS_KNOWN | FARM_SITE_KNOWN | WATER_KNOWN), 0).unwrap();
    assert_eq!(methods, vec!["farm com sementes"]);
    assert_eq!(m.agenda.len(), 2);
    let mut m2 = Mind::new(Registry::none());
    assert!(matches!(m2.adopt(Project::MakeFarm { plots: 4 }, &base().with(GRASS_KNOWN | FARM_SITE_KNOWN | WATER_KNOWN), 0), Err(AdoptError::Blocked(_))));
}
