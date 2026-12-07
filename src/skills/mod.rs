//! Registro tipado de habilidades da Mira (núcleo puro, sem SDK).
//!
//! Cada habilidade declara ID, versão, pré-condições, efeitos, custo, risco,
//! timeout, retry, locks e evidência verificável. Uma habilidade só entra num
//! plano executável quando o adaptador do Host declara que ela existe; sem
//! adaptador ela fica `Blocked` e o planejador explica o bloqueio em vez de
//! fingir sucesso. Nada aqui altera o mundo.
pub mod items;
pub mod catalog;

pub use items::{Item, ITEM_COUNT};

/// Fatos booleanos do estado simbólico (crenças já filtradas pela mente).
pub mod flag {
    pub const SAFE: u64 = 1 << 0;
    pub const HUNGRY: u64 = 1 << 1;
    pub const THREAT: u64 = 1 << 2;
    pub const LOW_HEALTH: u64 = 1 << 3;
    pub const TREE_KNOWN: u64 = 1 << 4;
    pub const STONE_KNOWN: u64 = 1 << 5;
    pub const COAL_KNOWN: u64 = 1 << 6;
    pub const IRON_KNOWN: u64 = 1 << 7;
    pub const DIAMOND_KNOWN: u64 = 1 << 8;
    pub const WATER_KNOWN: u64 = 1 << 9;
    pub const LAVA_KNOWN: u64 = 1 << 10;
    pub const TABLE_KNOWN: u64 = 1 << 11;
    pub const FURNACE_KNOWN: u64 = 1 << 12;
    pub const CHEST_KNOWN: u64 = 1 << 13;
    pub const CHEST_AUTH: u64 = 1 << 14;
    pub const FARM_SITE_KNOWN: u64 = 1 << 15;
    pub const PORTAL_SITE_KNOWN: u64 = 1 << 16;
    pub const OWNER_KNOWN: u64 = 1 << 17;
    pub const GRASS_KNOWN: u64 = 1 << 18;
    pub const GRAVEL_KNOWN: u64 = 1 << 19;
    // Localização atual (exclusivas: mover limpa todas).
    pub const AT_TREE: u64 = 1 << 24;
    pub const AT_STONE: u64 = 1 << 25;
    pub const AT_COAL: u64 = 1 << 26;
    pub const AT_IRON: u64 = 1 << 27;
    pub const AT_DIAMOND: u64 = 1 << 28;
    pub const AT_WATER: u64 = 1 << 29;
    pub const AT_LAVA: u64 = 1 << 30;
    pub const AT_TABLE: u64 = 1 << 31;
    pub const AT_FURNACE: u64 = 1 << 32;
    pub const AT_CHEST: u64 = 1 << 33;
    pub const AT_FARM: u64 = 1 << 34;
    pub const AT_PORTAL_SITE: u64 = 1 << 35;
    pub const AT_OWNER: u64 = 1 << 36;
    pub const AT_GRASS: u64 = 1 << 37;
    pub const AT_GRAVEL: u64 = 1 << 38;
    pub const AT_ANY: u64 = 0x7F << 24 | 0xFF << 31;
    // Resultados de mundo.
    pub const FARMLAND_READY: u64 = 1 << 44;
    pub const CROPS_PLANTED: u64 = 1 << 45;
    pub const CROPS_GROWN: u64 = 1 << 46;
    pub const PORTAL_FRAME: u64 = 1 << 47;
    pub const PORTAL_LIT: u64 = 1 << 48;
    pub const IN_NETHER: u64 = 1 << 49;
    pub const STRUCTURE_BUILT: u64 = 1 << 50;
}

/// Estado simbólico compacto e hashável usado pelo GOAP.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct State {
    pub flags: u64,
    pub inv: [u16; ITEM_COUNT],
    /// Conteúdo observado do baú autorizado (não do mundo inteiro).
    pub chest: [u16; ITEM_COUNT],
    /// Quantidade já entregue ao dono durante a tarefa.
    pub delivered: [u16; ITEM_COUNT],
}
impl Default for State {
    fn default() -> Self { Self { flags: 0, inv: [0; ITEM_COUNT], chest: [0; ITEM_COUNT], delivered: [0; ITEM_COUNT] } }
}
impl State {
    pub fn has(&self, f: u64) -> bool { self.flags & f == f }
    pub fn count(&self, i: Item) -> u16 { self.inv[i as usize] }
    pub fn with(mut self, f: u64) -> Self { self.flags |= f; self }
    pub fn give(mut self, i: Item, n: u16) -> Self { self.inv[i as usize] = self.inv[i as usize].saturating_add(n); self }
    pub fn in_chest(mut self, i: Item, n: u16) -> Self { self.chest[i as usize] = self.chest[i as usize].saturating_add(n); self }
}

/// Onde uma quantidade é medida.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Store { Inventory, Chest, Delivered }

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Goal {
    pub flags_all: u64,
    pub flags_none: u64,
    pub items: Vec<(Store, Item, u16)>,
}
impl Goal {
    pub fn flags(f: u64) -> Self { Self { flags_all: f, ..Default::default() } }
    pub fn item(i: Item, n: u16) -> Self { Self { items: vec![(Store::Inventory, i, n)], ..Default::default() } }
    pub fn and_item(mut self, s: Store, i: Item, n: u16) -> Self { self.items.push((s, i, n)); self }
    pub fn and_flags(mut self, f: u64) -> Self { self.flags_all |= f; self }
    pub fn unmet(&self, s: &State) -> u32 {
        let mut n = (self.flags_all & !s.flags).count_ones() + (self.flags_none & s.flags).count_ones();
        for &(st, i, q) in &self.items {
            if amount(s, st, i) < q { n += 1; }
        }
        n
    }
    pub fn reached(&self, s: &State) -> bool { self.unmet(s) == 0 }
}
fn slot(st: &mut State, w: Store, ix: usize) -> &mut u16 {
    match w { Store::Inventory => &mut st.inv[ix], Store::Chest => &mut st.chest[ix], Store::Delivered => &mut st.delivered[ix] }
}
pub fn amount(s: &State, st: Store, i: Item) -> u16 {
    match st { Store::Inventory => s.inv[i as usize], Store::Chest => s.chest[i as usize], Store::Delivered => s.delivered[i as usize] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkillId { Move, Mine, Place, Craft, Smelt, Eat, ChestStore, ChestTake, Plant, Harvest, Defend, Give, UseItem }
pub const ALL_SKILLS: [SkillId; 13] = [SkillId::Move, SkillId::Mine, SkillId::Place, SkillId::Craft, SkillId::Smelt,
    SkillId::Eat, SkillId::ChestStore, SkillId::ChestTake, SkillId::Plant, SkillId::Harvest, SkillId::Defend,
    SkillId::Give, SkillId::UseItem];

/// Prova que o executor deve observar antes de confirmar o efeito.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence { PositionReached, BlockRemovedAndDropCollected, BlockPlaced, InventoryDelta, ContainerDelta, VitalsChanged, ThreatCleared, DimensionChanged, HandoverReceipt }

pub mod lock {
    pub const HANDS: u8 = 1;
    pub const STATION: u8 = 2;
    pub const INVENTORY: u8 = 4;
    pub const NAVIGATION: u8 = 8;
    pub const TARGET: u8 = 16;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillSpec {
    pub id: SkillId,
    pub version: u16,
    pub name_pt: &'static str,
    pub timeout_ticks: u32,
    pub retries: u8,
    pub locks: u8,
    pub evidence: Evidence,
    pub cancellable: bool,
}

pub const SPECS: [SkillSpec; 13] = {
    use lock::*;
    const fn s(id: SkillId, name_pt: &'static str, timeout_ticks: u32, retries: u8, locks: u8, evidence: Evidence) -> SkillSpec {
        SkillSpec { id, version: 1, name_pt, timeout_ticks, retries, locks, evidence, cancellable: true }
    }
    [
        s(SkillId::Move, "mover", 1200, 2, NAVIGATION, Evidence::PositionReached),
        s(SkillId::Mine, "minerar", 400, 2, HANDS | TARGET | NAVIGATION, Evidence::BlockRemovedAndDropCollected),
        s(SkillId::Place, "colocar bloco", 100, 2, HANDS | TARGET | INVENTORY, Evidence::BlockPlaced),
        s(SkillId::Craft, "fabricar", 100, 1, HANDS | STATION | INVENTORY, Evidence::InventoryDelta),
        s(SkillId::Smelt, "fundir", 6000, 1, STATION | INVENTORY, Evidence::InventoryDelta),
        s(SkillId::Eat, "comer", 80, 1, HANDS | INVENTORY, Evidence::VitalsChanged),
        s(SkillId::ChestStore, "guardar no baú", 100, 1, HANDS | STATION | INVENTORY, Evidence::ContainerDelta),
        s(SkillId::ChestTake, "pegar do baú", 100, 1, HANDS | STATION | INVENTORY, Evidence::ContainerDelta),
        s(SkillId::Plant, "arar e plantar", 400, 2, HANDS | TARGET | INVENTORY, Evidence::BlockPlaced),
        s(SkillId::Harvest, "colher", 400, 2, HANDS | TARGET, Evidence::BlockRemovedAndDropCollected),
        s(SkillId::Defend, "defender", 600, 0, HANDS | TARGET | NAVIGATION, Evidence::ThreatCleared),
        s(SkillId::Give, "entregar", 200, 1, HANDS | INVENTORY | TARGET, Evidence::HandoverReceipt),
        s(SkillId::UseItem, "usar item", 200, 1, HANDS | TARGET | INVENTORY, Evidence::InventoryDelta),
    ]
};
pub fn spec(id: SkillId) -> &'static SkillSpec { &SPECS[id as usize] }

/// Disponibilidade declarada pelo adaptador real.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability { Available, Blocked(&'static str) }

/// Registro de adaptadores. Padrão: tudo bloqueado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry { adapters: u32 }
impl Registry {
    pub fn none() -> Self { Self::default() }
    /// Somente o adaptador do Host deve chamar isto, depois de provar a operação.
    pub fn register_adapter(&mut self, id: SkillId) { self.adapters |= 1 << id as u32; }
    pub fn with(mut self, ids: &[SkillId]) -> Self { for &i in ids { self.register_adapter(i); } self }
    pub fn all_for_simulation() -> Self { Self::none().with(&ALL_SKILLS) }
    pub fn availability(&self, id: SkillId) -> Availability {
        if self.adapters & (1 << id as u32) != 0 { Availability::Available } else { Availability::Blocked("sem adaptador verificado no Host") }
    }
    pub fn enabled(&self, id: SkillId) -> bool { self.availability(id) == Availability::Available }
}

/// Escala de uma ação repetível: k lotes multiplicam consumo e produção.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale { pub max_batches: u16, pub cost_per_batch: u16, pub fuel: Option<(Item, u16)> }

/// Ação concreta, instância tipada de uma habilidade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub skill: SkillId,
    pub label: &'static str,
    pub needs_all: u64,
    pub needs_none: u64,
    /// Itens exigidos mas não consumidos (ferramentas).
    pub tools: Vec<(Item, u16)>,
    /// Consumo por lote (inventário).
    pub consume: Vec<(Item, u16)>,
    /// Produção por lote (inventário).
    pub produce: Vec<(Item, u16)>,
    /// Transferências por lote entre inventário e baú/entrega.
    pub transfer: Option<(Store, Store, Item)>,
    pub set: u64,
    pub clear: u64,
    pub cost: u16,
    pub risk: u16,
    pub scale: Option<Scale>,
}

impl Action {
    pub fn tools_ok(&self, s: &State) -> bool { self.tools.iter().all(|&(i, n)| s.count(i) >= n) }
    pub fn flags_ok(&self, s: &State) -> bool { s.flags & self.needs_all == self.needs_all && s.flags & self.needs_none == 0 }
    /// Maior número de lotes possível com os recursos atuais.
    pub fn affordable(&self, s: &State) -> u16 {
        let max = self.scale.map_or(1, |sc| sc.max_batches);
        let mut k = max;
        for &(i, n) in &self.consume { if n > 0 { k = k.min(s.count(i) / n); } }
        if let Some((from, _, item)) = self.transfer { k = k.min(amount(s, from, item)); }
        if let Some(sc) = self.scale { if let Some((fuel, per)) = sc.fuel {
            let f = s.count(fuel) as u32 * per as u32; k = k.min(f.min(u16::MAX as u32) as u16);
        } }
        k
    }
    /// Aplica k lotes. Devolve None se pré-condições falham.
    pub fn apply(&self, s: &State, k: u16) -> Option<State> {
        if k == 0 || !self.flags_ok(s) || !self.tools_ok(s) || self.affordable(s) < k { return None; }
        let mut n = *s;
        for &(i, q) in &self.consume { n.inv[i as usize] -= q * k; }
        if let Some(sc) = self.scale { if let Some((fuel, per)) = sc.fuel {
            n.inv[fuel as usize] -= k.div_ceil(per);
        } }
        for &(i, q) in &self.produce {
            n.inv[i as usize] = n.inv[i as usize].saturating_add(q.saturating_mul(k));
        }
        if let Some((from, to, item)) = self.transfer {
            let ix = item as usize;
            *slot(&mut n, from, ix) -= k;
            let t = slot(&mut n, to, ix); *t = t.saturating_add(k);
        }
        n.flags = (n.flags & !self.clear) | self.set;
        Some(n)
    }
    pub fn total_cost(&self, k: u16) -> u32 {
        let per = self.scale.map_or(0, |s| s.cost_per_batch as u32);
        self.cost as u32 + per * k.saturating_sub(1) as u32 + 4 * self.risk as u32 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everything_blocked_by_default() {
        let r = Registry::none();
        for id in ALL_SKILLS { assert!(matches!(r.availability(id), Availability::Blocked(_))); }
    }
    #[test] fn specs_are_indexed_by_id() {
        for id in ALL_SKILLS { assert_eq!(spec(id).id, id); assert!(spec(id).timeout_ticks > 0); }
    }
    #[test] fn catalog_covers_every_requested_skill() {
        let acts = catalog::actions();
        for id in ALL_SKILLS { assert!(acts.iter().any(|a| a.skill == id), "{id:?}"); }
    }
    #[test] fn apply_respects_preconditions_and_conservation() {
        let a = catalog::actions().into_iter().find(|a| a.label == "fabricar tábuas").unwrap();
        let s = State::default().give(Item::Log, 3);
        assert!(a.apply(&State::default(), 1).is_none());
        let n = a.apply(&s, 3).unwrap();
        assert_eq!((n.count(Item::Log), n.count(Item::Planks)), (0, 12));
        assert!(a.apply(&s, 4).is_none());
    }
    #[test] fn smelting_fuel_rounds_up() {
        let a = catalog::actions().into_iter().find(|a| a.label == "fundir pedregulho com carvão").unwrap();
        let s = State::default().with(flag::AT_FURNACE).give(Item::Cobblestone, 9).give(Item::Coal, 2);
        let n = a.apply(&s, 9).unwrap();
        assert_eq!((n.count(Item::Stone), n.count(Item::Coal)), (9, 0));
    }
    #[test] fn stack_sizes_are_item_specific() {
        assert_eq!(Item::Stone.stack_size(), 64);
        assert_eq!(Item::EnderPearl.stack_size(), 16);
        assert_eq!(Item::WaterBucket.stack_size(), 1);
        assert_eq!(Item::Bucket.stack_size(), 16);
    }
}
