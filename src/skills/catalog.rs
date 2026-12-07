//! Catálogo inicial de ações tipadas (receitas vanilla verificadas em fonte
//! pública; cada uma precisa ser conferida no catálogo real do Host antes de
//! executar). Mover, minerar, colocar, fabricar, fundir, comer, baú,
//! plantar/colher, defender, entregar e usar item.
use super::{flag::*, Action, Item, Scale, SkillId, Store};
use Item::*;

fn act(skill: SkillId, label: &'static str) -> Action {
    Action { skill, label, needs_all: 0, needs_none: 0, tools: vec![], consume: vec![], produce: vec![], transfer: None,
        set: 0, clear: 0, cost: 1, risk: 0, scale: None }
}
fn batch(max: u16, per: u16) -> Option<Scale> { Some(Scale { max_batches: max, cost_per_batch: per, fuel: None }) }

pub fn actions() -> Vec<Action> {
    let mut v = Vec::new();
    // Mover: só para locais com crença válida (o mapa não é onisciente).
    let moves: [(&'static str, u64, u64, u16, u16); 15] = [
        ("ir até árvore", TREE_KNOWN, AT_TREE, 6, 0), ("ir até pedra", STONE_KNOWN, AT_STONE, 8, 1),
        ("ir até carvão", COAL_KNOWN, AT_COAL, 10, 1), ("ir até ferro", IRON_KNOWN, AT_IRON, 14, 2),
        ("ir até diamante", DIAMOND_KNOWN, AT_DIAMOND, 30, 5), ("ir até água", WATER_KNOWN, AT_WATER, 6, 0),
        ("ir até lava", LAVA_KNOWN, AT_LAVA, 16, 6), ("ir até bancada", TABLE_KNOWN, AT_TABLE, 4, 0),
        ("ir até fornalha", FURNACE_KNOWN, AT_FURNACE, 4, 0), ("ir até baú", CHEST_KNOWN, AT_CHEST, 4, 0),
        ("ir até a farm", FARM_SITE_KNOWN, AT_FARM, 6, 0), ("ir até local do portal", PORTAL_SITE_KNOWN, AT_PORTAL_SITE, 8, 1),
        ("ir até o dono", OWNER_KNOWN, AT_OWNER, 6, 0), ("ir até grama", GRASS_KNOWN, AT_GRASS, 4, 0),
        ("ir até cascalho", GRAVEL_KNOWN, AT_GRAVEL, 6, 0),
    ];
    for (label, known, at, cost, risk) in moves {
        let mut a = act(SkillId::Move, label);
        a.needs_all = known; a.needs_none = at | THREAT; a.clear = AT_ANY; a.set = at; a.cost = cost; a.risk = risk;
        v.push(a);
    }
    // Minerar: ferramenta mínima correta, um drop por lote.
    let mines: [(&'static str, u64, Option<Item>, Item, u16); 7] = [
        ("cortar tronco", AT_TREE, None, Log, 3), ("minerar pedra", AT_STONE, Some(WoodenPickaxe), Cobblestone, 2),
        ("minerar carvão", AT_COAL, Some(WoodenPickaxe), Coal, 3), ("minerar ferro", AT_IRON, Some(StonePickaxe), RawIron, 4),
        ("minerar diamante", AT_DIAMOND, Some(IronPickaxe), Diamond, 6), ("cavar cascalho", AT_GRAVEL, None, Gravel, 2),
        ("quebrar grama", AT_GRASS, None, Seeds, 3),
    ];
    for (label, at, tool, out, per) in mines {
        let mut a = act(SkillId::Mine, label);
        a.needs_all = at; a.needs_none = THREAT; a.produce = vec![(out, 1)]; a.cost = 4; a.scale = batch(256, per);
        if let Some(t) = tool { a.tools = vec![(t, 1)]; }
        v.push(a);
    }
    // Sílex sai de cascalho colocado e quebrado; modelado como um lote conservador.
    let mut a = act(SkillId::Mine, "peneirar cascalho por sílex"); a.consume = vec![(Gravel, 1)]; a.produce = vec![(Flint, 1)];
    a.needs_all = AT_GRAVEL; a.cost = 6; a.scale = batch(64, 6); v.push(a);
    // Fabricar (saída por lote, ingredientes por lote, bancada quando 3x3).
    let crafts: [(&'static str, &[(Item, u16)], Item, u16, bool); 16] = [
        ("fabricar tábuas", &[(Log, 1)], Planks, 4, false), ("fabricar gravetos", &[(Planks, 2)], Stick, 4, false),
        ("fabricar bancada", &[(Planks, 4)], CraftingTable, 1, false),
        ("fabricar tijolos de pedra", &[(Stone, 4)], StoneBricks, 4, false),
        ("fabricar picareta de madeira", &[(Planks, 3), (Stick, 2)], WoodenPickaxe, 1, true),
        ("fabricar picareta de pedra", &[(Cobblestone, 3), (Stick, 2)], StonePickaxe, 1, true),
        ("fabricar picareta de ferro", &[(IronIngot, 3), (Stick, 2)], IronPickaxe, 1, true),
        ("fabricar picareta de diamante", &[(Diamond, 3), (Stick, 2)], DiamondPickaxe, 1, true),
        ("fabricar espada de pedra", &[(Cobblestone, 2), (Stick, 1)], StoneSword, 1, true),
        ("fabricar enxada de madeira", &[(Planks, 2), (Stick, 2)], WoodenHoe, 1, true),
        ("fabricar fornalha", &[(Cobblestone, 8)], Furnace, 1, true),
        ("fabricar baú", &[(Planks, 8)], Chest, 1, true),
        ("fabricar balde", &[(IronIngot, 3)], Bucket, 1, true),
        ("fabricar isqueiro", &[(IronIngot, 1), (Flint, 1)], FlintAndSteel, 1, false),
        ("fabricar pão", &[(Wheat, 3)], Bread, 1, true),
        ("fabricar tochas", &[(Coal, 1), (Stick, 1)], Torch, 4, false),
    ];
    for (label, inputs, out, n, table) in crafts {
        let mut a = act(SkillId::Craft, label);
        a.consume = inputs.to_vec(); a.produce = vec![(out, n)]; a.cost = 2;
        if table { a.needs_all = AT_TABLE; }
        let tool = matches!(out, WoodenPickaxe | StonePickaxe | IronPickaxe | DiamondPickaxe | StoneSword | WoodenHoe | Bucket | FlintAndSteel | Furnace | Chest | CraftingTable);
        a.scale = if tool { None } else { batch(64, 1) };
        v.push(a);
    }
    // Fundir: 1 carvão por 8 itens; tábua 1 por item (conservador: vanilla rende 1,5).
    for (label, input, out) in [("pedregulho", Cobblestone, Stone), ("ferro bruto", RawIron, IronIngot), ("carne", RawBeef, CookedBeef)] {
        let (l1, l2): (&'static str, &'static str) = match label {
            "pedregulho" => ("fundir pedregulho com carvão", "fundir pedregulho com tábuas"),
            "ferro bruto" => ("fundir ferro com carvão", "fundir ferro com tábuas"),
            _ => ("assar carne com carvão", "assar carne com tábuas"),
        };
        for (lab, fuel, per) in [(l1, Coal, 8u16), (l2, Planks, 1u16)] {
            let mut a = act(SkillId::Smelt, lab);
            a.needs_all = AT_FURNACE; a.consume = vec![(input, 1)]; a.produce = vec![(out, 1)]; a.cost = 10;
            a.scale = Some(Scale { max_batches: 256, cost_per_batch: 2, fuel: Some((fuel, per)) });
            v.push(a);
        }
    }
    // Colocar estações (bloco real sai do inventário).
    for (label, item, known, at) in [("colocar bancada", CraftingTable, TABLE_KNOWN, AT_TABLE), ("colocar fornalha", Furnace, FURNACE_KNOWN, AT_FURNACE), ("colocar baú", Chest, CHEST_KNOWN | CHEST_AUTH, AT_CHEST)] {
        let mut a = act(SkillId::Place, label);
        a.consume = vec![(item, 1)]; a.needs_none = THREAT | if item == Chest { CHEST_KNOWN } else { 0 }; a.clear = AT_ANY; a.set = known | at; a.cost = 3;
        v.push(a);
    }
    let mut a = act(SkillId::Place, "montar moldura do portal"); a.needs_all = AT_PORTAL_SITE;
    a.consume = vec![(Obsidian, 10)]; a.set = PORTAL_FRAME; a.cost = 20; a.risk = 1; v.push(a);
    // Comer.
    for (label, food) in [("comer pão", Bread), ("comer carne assada", CookedBeef), ("comer carne crua", RawBeef)] {
        let mut a = act(SkillId::Eat, label);
        a.needs_all = HUNGRY | SAFE; a.consume = vec![(food, 1)]; a.clear = HUNGRY; a.cost = 3;
        if food == RawBeef { a.risk = 2; }
        v.push(a);
    }
    // Baú autorizado.
    for item in super::items::ALL_ITEMS {
        if item.stack_size() == 1 { continue; }
        let mut a = act(SkillId::ChestStore, "guardar no baú"); a.needs_all = AT_CHEST | CHEST_AUTH;
        a.transfer = Some((Store::Inventory, Store::Chest, item)); a.cost = 2; a.scale = batch(2304, 0); v.push(a);
        let mut a = act(SkillId::ChestTake, "pegar do baú"); a.needs_all = AT_CHEST | CHEST_AUTH;
        a.transfer = Some((Store::Chest, Store::Inventory, item)); a.cost = 2; a.scale = batch(2304, 0); v.push(a);
        let mut a = act(SkillId::Give, "entregar ao dono"); a.needs_all = AT_OWNER;
        a.transfer = Some((Store::Inventory, Store::Delivered, item)); a.cost = 2; a.scale = batch(2304, 0); v.push(a);
    }
    // Farm.
    let mut a = act(SkillId::Plant, "arar terra"); a.needs_all = AT_FARM | WATER_KNOWN; a.tools = vec![(WoodenHoe, 1)];
    a.set = FARMLAND_READY; a.cost = 6; v.push(a);
    let mut a = act(SkillId::Plant, "plantar sementes"); a.needs_all = AT_FARM | FARMLAND_READY; a.consume = vec![(Seeds, 1)];
    a.set = CROPS_PLANTED; a.cost = 2; a.scale = batch(128, 1); v.push(a);
    // Colheita só com crescimento observado; plantar não implica colher no mesmo plano.
    let mut a = act(SkillId::Harvest, "colher trigo"); a.needs_all = AT_FARM | CROPS_GROWN; a.produce = vec![(Wheat, 1), (Seeds, 1)];
    a.clear = CROPS_GROWN; a.cost = 2; a.scale = batch(128, 1); v.push(a);
    // Defender: proporcional, nunca com vida baixa.
    let mut a = act(SkillId::Defend, "defender com espada"); a.needs_all = THREAT; a.needs_none = LOW_HEALTH;
    a.tools = vec![(StoneSword, 1)]; a.clear = THREAT; a.cost = 10; a.risk = 4; v.push(a);
    let mut a = act(SkillId::Defend, "defender desarmada"); a.needs_all = THREAT; a.needs_none = LOW_HEALTH;
    a.clear = THREAT; a.cost = 14; a.risk = 9; v.push(a);
    // Usar item: baldes, obsidiana por moldagem, acender e atravessar portal.
    let mut a = act(SkillId::UseItem, "encher balde de água"); a.needs_all = AT_WATER; a.consume = vec![(Bucket, 1)];
    a.produce = vec![(WaterBucket, 1)]; a.cost = 2; v.push(a);
    let mut a = act(SkillId::UseItem, "moldar obsidiana com água"); a.needs_all = AT_LAVA; a.tools = vec![(WaterBucket, 1)];
    a.produce = vec![(Obsidian, 1)]; a.cost = 10; a.risk = 5; a.scale = batch(16, 8);
    // Moldar e minerar: o balde cria a obsidiana, só picareta de diamante a coleta.
    a.tools.push((DiamondPickaxe, 1)); v.push(a);
    let mut a = act(SkillId::UseItem, "acender portal"); a.needs_all = PORTAL_FRAME | AT_PORTAL_SITE;
    a.tools = vec![(FlintAndSteel, 1)]; a.set = PORTAL_LIT; a.cost = 2; v.push(a);
    let mut a = act(SkillId::Move, "atravessar portal"); a.needs_all = PORTAL_LIT | AT_PORTAL_SITE; a.needs_none = LOW_HEALTH | HUNGRY;
    a.clear = AT_ANY; a.set = IN_NETHER; a.cost = 5; a.risk = 8; v.push(a);
    v
}
