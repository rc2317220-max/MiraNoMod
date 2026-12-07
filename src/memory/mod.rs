//! Memória episódica limitada e raciocínio baseado em casos (CBR).
//! Núcleo puro: persistência em disco fica para o adaptador (F06).
pub mod episodic;
pub mod cbr;

#[cfg(test)]
mod tests {
    use super::cbr::*;
    use super::episodic::*;
    use crate::mind::goap::{self, Config, CostModel, NoLearning};
    use crate::skills::{catalog, flag::*, Goal, Item, Registry, State};

    fn ep(tick: u64, kind: Kind, who: u128, salience: u8, pos: Option<[i32; 3]>) -> Episode {
        Episode { tick, kind, what: format!("{kind:?}"), place: pos.map(|p| Place { dim: 0, pos: p }), actors: vec![who], salience }
    }
    #[test] fn episodic_is_bounded_and_keeps_salient() {
        let mut m = Episodic::new(3, 1000);
        m.record(ep(0, Kind::Attacked, 1, 90, None));
        for t in 1..10 { m.record(ep(t, Kind::Met, 2, 5, None)); }
        assert_eq!(m.len(), 3);
        assert_eq!(m.of_kind(Kind::Attacked).count(), 1, "agressão marcante não é esquecida por trivialidades");
    }
    #[test] fn episodic_queries_by_actor_and_place() {
        let mut m = Episodic::new(16, 1000);
        m.record(ep(1, Kind::Gift, 7, 50, Some([10, 64, 10])));
        m.record(ep(2, Kind::Helped, 7, 50, Some([500, 64, 500])));
        m.record(ep(3, Kind::Attacked, 8, 80, Some([12, 64, 9])));
        assert_eq!(m.with_actor(7).count(), 2);
        assert_eq!(m.near(Place { dim: 0, pos: [11, 64, 10] }, 4).count(), 2);
        assert_eq!(m.near(Place { dim: 1, pos: [11, 64, 10] }, 4).count(), 0, "dimensão diferente");
        assert!(m.rapport(7) > 0 && m.rapport(8) < 0);
    }
    #[test] fn old_memories_fade() {
        let mut m = Episodic::new(1, 10);
        m.record(ep(0, Kind::TaskDone, 1, 60, None));
        m.record(ep(1000, Kind::Met, 1, 10, None));
        assert_eq!(m.of_kind(Kind::Met).count(), 1);
    }
    fn setup() -> (State, Goal, goap::Plan) {
        let s = State::default().with(SAFE | TREE_KNOWN);
        let g = Goal::item(Item::Planks, 8);
        let p = goap::plan(s, &g, &catalog::actions(), &Registry::all_for_simulation(), Config::default(), &NoLearning).unwrap();
        (s, g, p)
    }
    #[test] fn cbr_retrieves_similar_valid_case() {
        let (s, g, p) = setup();
        let mut cb = CaseBase::new(4);
        cb.retain_success(&s, &g, &p);
        cb.retain_success(&s, &g, &p);
        assert_eq!(cb.len(), 1);
        let similar = s.with(STONE_KNOWN);
        assert!(cb.retrieve(&similar, &g, 0.6).is_some());
        assert!(cb.retrieve(&State::default(), &g, 0.0).is_none(), "plano que não funciona aqui não é reaproveitado");
    }
    #[test] fn cbr_penalties_grow_and_decay() {
        let (_, _, p) = setup();
        let a = &p.steps[0].action;
        let mut cb = CaseBase::new(4);
        cb.decay_ticks = 100;
        cb.record_failure(a, 0); cb.record_failure(a, 0);
        assert_eq!(cb.at(0).extra(a), 40);
        assert_eq!(cb.at(100).extra(a), 20);
        cb.record_success(a, 0);
        assert_eq!(cb.penalty(a.label), 20);
    }
}
