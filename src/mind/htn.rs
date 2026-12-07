//! HTN (estilo SHOP, implementação própria): decompõe projetos grandes em
//! tarefas primitivas. Cada método tem pré-condição sobre o estado projetado;
//! um validador (normalmente o GOAP) confirma e projeta cada `Achieve`, e a
//! decomposição faz backtracking para o próximo método quando falha.
use crate::construction::{Blueprint, Design, Material};
use crate::skills::{flag, Goal, Item, State, Store};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Project { BuildHouse(Design), MakeFarm { plots: u16 }, GoNether, Provision { food: u16 }, Arm }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    Compound(Project),
    /// Objetivo resolvido pelo GOAP.
    Achieve { label: &'static str, goal: Goal },
    /// Executado pelo planejador de construção R03, bloco a bloco.
    Construct(Design),
    /// Falta conhecimento: explorar até observar estes locais.
    Explore(u64),
    /// Precisa negociar com o dono (recurso, permissão, risco).
    Ask(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decomposition { pub tasks: Vec<Task>, pub methods: Vec<&'static str>, pub projected: State, pub explored: usize }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HtnError { NoMethod(Project), Infeasible, Budget, Depth }

fn food_count(s: &State) -> u16 { s.count(Item::Bread) + s.count(Item::CookedBeef) }
fn material_item(m: Material) -> Item { match m { Material::Oak => Item::Planks, Material::Cobble => Item::Cobblestone } }
pub fn house_materials(d: Design) -> Option<(Item, u16)> {
    let b = Blueprint::generate(d, 1, [0, 0, 0])?;
    let n: u32 = b.counts().values().sum();
    Some((material_item(d.material), n.min(u16::MAX as u32) as u16))
}
fn ach(label: &'static str, goal: Goal) -> Task { Task::Achieve { label, goal } }

/// Métodos em ordem de preferência: (nome, aplicável, subtarefas).
pub fn methods(p: Project, s: &State) -> Vec<(&'static str, bool, Vec<Task>)> {
    use Item::*;
    match p {
        Project::BuildHouse(d) => {
            let Some((item, n)) = house_materials(d) else { return vec![] };
            let in_chest = s.chest[item as usize] >= n && s.has(flag::CHEST_AUTH);
            let mut gather = vec![];
            if item == Cobblestone { gather.push(ach("picareta para pedra", Goal::item(WoodenPickaxe, 1))); }
            gather.push(ach("juntar material da casa", Goal::item(item, n)));
            gather.push(Task::Construct(d));
            vec![
                ("já tem material", s.count(item) >= n, vec![Task::Construct(d)]),
                ("material do baú", in_chest, vec![ach("pegar material do baú", Goal::item(item, n)), Task::Construct(d)]),
                ("coletar material", true, gather),
            ]
        }
        Project::MakeFarm { plots } => vec![
            ("farm com sementes", true, vec![
                ach("enxada e sementes", Goal::item(WoodenHoe, 1).and_item(Store::Inventory, Seeds, plots)),
                ach("arar e plantar", Goal::flags(flag::CROPS_PLANTED)),
            ]),
        ],
        Project::Provision { food } => vec![
            ("já tem comida", food_count(s) >= food, vec![]),
            ("assar carne", s.count(RawBeef) >= food, vec![ach("assar carne", Goal::item(CookedBeef, food))]),
            ("fazer pão", true, vec![ach("fazer pão", Goal::item(Bread, food))]),
            ("pedir comida", true, vec![Task::Ask("comida para a viagem")]),
        ],
        Project::Arm => vec![
            ("já armada", s.count(StoneSword) >= 1, vec![]),
            ("espada de pedra", true, vec![ach("espada de pedra", Goal::item(StoneSword, 1))]),
            ("seguir desarmada exige aval", true, vec![Task::Ask("seguir sem espada")]),
        ],
        Project::GoNether => {
            let tail = || vec![
                ach("isqueiro", Goal::item(FlintAndSteel, 1)),
                ach("moldura do portal", Goal::flags(flag::PORTAL_FRAME)),
                ach("acender portal", Goal::flags(flag::PORTAL_LIT)),
                ach("entrar no Nether", Goal::flags(flag::IN_NETHER)),
            ];
            let prep = || vec![Task::Compound(Project::Provision { food: 8 }), Task::Compound(Project::Arm)];
            let mut a = prep(); a.extend(tail());
            let mut b = prep(); b.push(ach("obsidiana moldada com balde", Goal::item(Obsidian, 10))); b.extend(tail());
            vec![
                ("já tem obsidiana", s.count(Obsidian) >= 10, a),
                ("moldar obsidiana", s.has(flag::LAVA_KNOWN | flag::WATER_KNOWN), b),
                ("explorar lava e água", true, vec![Task::Explore(flag::LAVA_KNOWN | flag::WATER_KNOWN)]),
            ]
        }
    }
}

/// Projeção otimista quando não há validador: assume o objetivo atingido.
pub fn optimistic(s: &State, g: &Goal) -> State {
    let mut n = *s;
    n.flags = (n.flags | g.flags_all) & !g.flags_none;
    for &(st, i, q) in &g.items {
        let slot = match st { Store::Inventory => &mut n.inv[i as usize], Store::Chest => &mut n.chest[i as usize], Store::Delivered => &mut n.delivered[i as usize] };
        *slot = (*slot).max(q);
    }
    n
}

pub struct Limits { pub max_depth: usize, pub max_nodes: usize }
impl Default for Limits { fn default() -> Self { Self { max_depth: 8, max_nodes: 256 } } }

/// Decompõe com backtracking. `validate` devolve o estado após o objetivo,
/// `Infeasible` (tenta outro método) ou `Budget` (aborta: falta de orçamento
/// não prova impossibilidade e não deve virar pergunta ao dono).
/// Tarefas `Explore`/`Ask` terminam a decomposição.
pub fn decompose(root: Project, s: &State, lim: &Limits, validate: &mut dyn FnMut(&State, &Goal) -> Result<State, HtnError>) -> Result<Decomposition, HtnError> {
    let mut out = Decomposition { tasks: vec![], methods: vec![], projected: *s, explored: 0 };
    let r = expand(&[Task::Compound(root)], *s, 0, lim, validate, &mut out);
    out.projected = r?;
    Ok(out)
}

fn expand(tasks: &[Task], s: State, depth: usize, lim: &Limits, validate: &mut dyn FnMut(&State, &Goal) -> Result<State, HtnError>, out: &mut Decomposition) -> Result<State, HtnError> {
    if depth > lim.max_depth { return Err(HtnError::Depth); }
    let Some((first, rest)) = tasks.split_first() else { return Ok(s) };
    out.explored += 1;
    if out.explored > lim.max_nodes { return Err(HtnError::Budget); }
    match first {
        Task::Compound(p) => {
            let mut last = HtnError::NoMethod(*p);
            for (name, ok, sub) in methods(*p, &s) {
                if !ok { continue; }
                let (tl, ml) = (out.tasks.len(), out.methods.len());
                out.methods.push(name);
                let mut seq = sub.clone(); seq.extend_from_slice(rest);
                match expand(&seq, s, depth + 1, lim, validate, out) {
                    Ok(st) => return Ok(st),
                    Err(HtnError::Budget) => return Err(HtnError::Budget),
                    Err(e) => { last = e; out.tasks.truncate(tl); out.methods.truncate(ml); }
                }
            }
            Err(last)
        }
        Task::Achieve { goal, .. } => {
            if goal.reached(&s) { return expand(rest, s, depth, lim, validate, out); }
            let next = validate(&s, goal)?;
            out.tasks.push(first.clone());
            expand(rest, next, depth, lim, validate, out)
        }
        Task::Construct(d) => {
            let Some((item, n)) = house_materials(*d) else { return Err(HtnError::Infeasible) };
            if s.count(item) < n { return Err(HtnError::Infeasible); }
            let mut next = s; next.inv[item as usize] -= n; next.flags |= flag::STRUCTURE_BUILT;
            out.tasks.push(first.clone());
            expand(rest, next, depth, lim, validate, out)
        }
        // Conhecimento ou aval faltando: parar aqui; replanejar depois.
        Task::Explore(_) | Task::Ask(_) => { out.tasks.push(first.clone()); Ok(s) }
    }
}
