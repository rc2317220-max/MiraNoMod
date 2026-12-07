use super::*;
use crate::skills::{Item, State};

fn u(s: &str) -> Understanding { let mut d = Discourse::new(); understand(s, &mut d, 0).expect("addressed") }

#[test]
fn numbers_by_extenso() {
    let t = text::tokenize("cento e vinte e oito duzentos mil e quinhentos 64");
    assert_eq!(text::number(&t, 0), Some((128, 5)));
    assert_eq!(text::number(&t, 5), Some((200_500, 4)));
    let m = text::tokenize("mil e quinhentos");
    assert_eq!(text::number(&m, 0), Some((1500, 3)));
    assert_eq!(text::number(&t, 9), Some((64, 1)));
}

#[test]
fn unaddressed_and_commands_are_ignored() {
    let mut d = Discourse::new();
    assert!(understand("pega três stacks de pedra", &mut d, 0).is_none());
    assert!(understand("/mira pega pedra", &mut d, 0).is_none());
    assert!(understand("@mira pega pedra", &mut d, 0).is_none());
    assert_eq!(understand("@Mira e @Mira", &mut d, 0).unwrap().questions, vec![Question::Clarify]);
}

/// Exemplo normativo do Plano Diretor: 192 / 96 / 64 / 128 + ambiguidade + restrição.
#[test]
fn plano_diretor_example() {
    let mut d = Discourse::new();
    let raw = "@Mira, pega três stacks de pedra, transforma metade em tijolos de pedra, guarda uma stack no nosso baú e traz o restante pra mim. Mas não mexe na montanha atrás da casa.";
    let r = understand(raw, &mut d, 10).unwrap();
    assert_eq!(r.tasks[0], Task::Acquire { item: Item::Stone, count: 192 });
    assert_eq!(r.tasks[1], Task::Convert { from: Item::Stone, to: Item::StoneBricks, input: 96, output: 96 });
    assert_eq!(r.tasks[2], Task::Store { item: None, count: 64 });
    assert_eq!(r.tasks[3], Task::Deliver { items: None, count: 128 });
    assert_eq!(r.questions, vec![Question::WhichItem { count_by_item: vec![(Item::Stone, 64), (Item::StoneBricks, 64)] }]);
    assert_eq!(r.constraints, vec![Constraint::Avoid(PlaceRef { noun: PlaceNoun::Montanha, deixis: Deixis::None, relation: Some((Relation::Behind, PlaceNoun::Casa)) })]);
    assert!(r.goal(&State::default()).is_none(), "não planeja com ambiguidade aberta");
    // Resposta curta resolve a pendência.
    let a = understand("@Mira de pedra", &mut d, 20).unwrap();
    assert!(a.questions.is_empty());
    assert_eq!(a.tasks[2], Task::Store { item: Some(Item::Stone), count: 64 });
    assert_eq!(a.tasks[3], Task::Deliver { items: Some(vec![(Item::Stone, 32), (Item::StoneBricks, 96)]), count: 128 });
    assert_eq!(a.constraints.len(), 1, "restrição sobrevive à resposta");
    let g = a.goal(&State::default()).unwrap();
    assert!(g.items.contains(&(crate::skills::Store::Chest, Item::Stone, 64)));
    assert!(g.items.contains(&(crate::skills::Store::Delivered, Item::StoneBricks, 96)));
    assert!(g.items.contains(&(crate::skills::Store::Delivered, Item::Stone, 32)));
    assert!(d.pending.is_none());
}

#[test]
fn answer_with_bricks_flips_composition() {
    let mut d = Discourse::new();
    understand("@Mira pega 3 stacks de pedra, transforma metade em tijolos, guarda uma stack no baú e traz o resto pra mim", &mut d, 0).unwrap();
    let a = understand("@Mira os tijolos", &mut d, 5).unwrap();
    assert_eq!(a.tasks[3], Task::Deliver { items: Some(vec![(Item::Stone, 96), (Item::StoneBricks, 32)]), count: 128 });
}

#[test]
fn slang_typos_and_units() {
    let r = u("@Mira farma 2 packs de madera pfv");
    assert_eq!(r.tasks, vec![Task::Acquire { item: Item::Log, count: 128 }]);
    let r = u("@Mira crafta meia stack de tochas");
    assert_eq!(r.tasks, vec![Task::Acquire { item: Item::Torch, count: 32 }]);
    let r = u("@Mira junta duas dúzias de pão");
    assert_eq!(r.tasks, vec![Task::Acquire { item: Item::Bread, count: 24 }]);
    let r = u("@Mira minera cinco dimas");
    assert_eq!(r.tasks, vec![Task::Acquire { item: Item::Diamond, count: 5 }]);
}

#[test]
fn chained_requests_and_pronoun() {
    let r = u("@Mira pega 10 troncos e transforma tudo em tábuas e me dá isso");
    assert_eq!(r.tasks[0], Task::Acquire { item: Item::Log, count: 10 });
    assert_eq!(r.tasks[1], Task::Convert { from: Item::Log, to: Item::Planks, input: 10, output: 40 });
    assert_eq!(r.tasks[2], Task::Deliver { items: Some(vec![(Item::Planks, 40)]), count: 40 });
    assert!(r.questions.is_empty());
}

#[test]
fn negation_and_modes() {
    assert_eq!(u("@Mira me segue").tasks, vec![Task::Follow]);
    assert_eq!(u("@Mira não me segue mais").tasks, vec![Task::Stay]);
    assert_eq!(u("@Mira fica aqui").tasks, vec![Task::Stay]);
    let r = u("@Mira não usa os diamantes");
    assert_eq!(r.constraints, vec![Constraint::Preserve(Item::Diamond)]);
    assert!(r.tasks.is_empty());
    assert_eq!(u("@Mira vamos pro nether").tasks, vec![Task::GoNether]);
    assert_eq!(u("@Mira faz uma farm").tasks, vec![Task::Farm]);
}

#[test]
fn references_need_context() {
    let mut d = Discourse::new();
    let r = understand("@Mira vai para aquela vila", &mut d, 0).unwrap();
    assert_eq!(r.questions, vec![Question::WhichPlace(PlaceNoun::Vila)]);
    let mut d = Discourse::new();
    d.places.push((PlaceNoun::Vila, 0));
    let r = understand("@Mira vai para aquela vila", &mut d, 100).unwrap();
    assert!(r.questions.is_empty());
    assert!(matches!(r.tasks[0], Task::GoTo(PlaceRef { noun: PlaceNoun::Vila, deixis: Deixis::That, .. })));
    // Referência expira.
    let r = understand("@Mira vai para aquela vila", &mut d, 100 + 5000).unwrap();
    assert_eq!(r.questions, vec![Question::WhichPlace(PlaceNoun::Vila)]);
}

#[test]
fn missing_info_becomes_questions_not_guesses() {
    assert_eq!(u("@Mira pega pedra").questions, vec![Question::HowMany(Item::Stone)]);
    assert_eq!(u("@Mira pega uma stack").questions, vec![Question::WhatItem(Act::Gather)]);
    assert_eq!(u("@Mira blablabla xpto").questions, vec![Question::Clarify]);
    let r = u("@Mira faz full diamante");
    assert_eq!(r.unsupported, vec!["full diamante"]);
}

#[test]
fn legacy_design_and_build() {
    let r = u("@Mira construa uma casa de madeira 7x5");
    assert!(matches!(r.tasks.as_slice(), [Task::Build(_)]));
    assert_eq!(u("@Mira constrói uma casa").questions, vec![Question::HowBig]);
}

#[test]
fn understood_goal_is_plannable() {
    let mut d = Discourse::new();
    understand("@Mira pega 3 stacks de pedra, transforma metade em tijolos de pedra, guarda uma stack no nosso baú e traz o restante pra mim", &mut d, 0);
    let a = understand("@Mira pedra", &mut d, 1).unwrap();
    let g = a.goal(&State::default()).unwrap();
    use crate::skills::flag::*;
    let start = State::default().with(SAFE | TREE_KNOWN | STONE_KNOWN | COAL_KNOWN | CHEST_KNOWN | CHEST_AUTH | OWNER_KNOWN);
    let reg = crate::skills::Registry::all_for_simulation();
    let r = crate::mind::goap::plan(start, &g, &crate::skills::catalog::actions(), &reg, crate::mind::goap::Config { max_nodes: 20000, ..Default::default() }, &crate::mind::goap::NoLearning);
    assert!(r.is_ok(), "{r:?}");
}
