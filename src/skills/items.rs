//! Itens conhecidos pelo planejador. Lista explícita, não "qualquer item":
//! itens novos entram aqui com tamanho de stack real e nome PT-BR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Item {
    Log, Planks, Stick, CraftingTable, Chest, Cobblestone, Stone, StoneBricks, Coal, RawIron, IronIngot,
    Diamond, Obsidian, Flint, Gravel, Seeds, Wheat, Bread, RawBeef, CookedBeef, WoodenPickaxe, StonePickaxe,
    IronPickaxe, DiamondPickaxe, StoneSword, WoodenHoe, Bucket, WaterBucket, LavaBucket, FlintAndSteel,
    Torch, Furnace, Dirt, EnderPearl,
}
pub const ITEM_COUNT: usize = 34;
pub const ALL_ITEMS: [Item; ITEM_COUNT] = {
    use Item::*;
    [Log, Planks, Stick, CraftingTable, Chest, Cobblestone, Stone, StoneBricks, Coal, RawIron, IronIngot,
     Diamond, Obsidian, Flint, Gravel, Seeds, Wheat, Bread, RawBeef, CookedBeef, WoodenPickaxe, StonePickaxe,
     IronPickaxe, DiamondPickaxe, StoneSword, WoodenHoe, Bucket, WaterBucket, LavaBucket, FlintAndSteel,
     Torch, Furnace, Dirt, EnderPearl]
};
impl Item {
    /// Capacidade real de um slot; "stack" nunca é presumido 64.
    pub fn stack_size(self) -> u16 {
        use Item::*;
        match self {
            WoodenPickaxe | StonePickaxe | IronPickaxe | DiamondPickaxe | StoneSword | WoodenHoe
            | WaterBucket | LavaBucket | FlintAndSteel => 1,
            Bucket | EnderPearl => 16,
            _ => 64,
        }
    }
    pub fn name_pt(self) -> &'static str {
        use Item::*;
        match self {
            Log => "tronco", Planks => "tábua", Stick => "graveto", CraftingTable => "bancada", Chest => "baú",
            Cobblestone => "pedregulho", Stone => "pedra", StoneBricks => "tijolo de pedra", Coal => "carvão",
            RawIron => "ferro bruto", IronIngot => "barra de ferro", Diamond => "diamante", Obsidian => "obsidiana",
            Flint => "sílex", Gravel => "cascalho", Seeds => "semente", Wheat => "trigo", Bread => "pão",
            RawBeef => "carne crua", CookedBeef => "carne assada", WoodenPickaxe => "picareta de madeira",
            StonePickaxe => "picareta de pedra", IronPickaxe => "picareta de ferro", DiamondPickaxe => "picareta de diamante",
            StoneSword => "espada de pedra", WoodenHoe => "enxada de madeira", Bucket => "balde",
            WaterBucket => "balde de água", LavaBucket => "balde de lava", FlintAndSteel => "isqueiro",
            Torch => "tocha", Furnace => "fornalha", Dirt => "terra", EnderPearl => "pérola do ender",
        }
    }
    pub fn plural_pt(self) -> String {
        let n = self.name_pt();
        if let Some((head, tail)) = n.split_once(" de ") { return format!("{} de {}", plural_word(head), tail); }
        n.split(' ').map(plural_word).collect::<Vec<_>>().join(" ")
    }
    pub fn feminine(self) -> bool {
        use Item::*;
        matches!(self, Planks | CraftingTable | Stone | Seeds | RawBeef | CookedBeef | WoodenPickaxe | StonePickaxe
            | IronPickaxe | DiamondPickaxe | StoneSword | WoodenHoe | Obsidian | Torch | Furnace | Dirt | IronIngot
            | EnderPearl)
    }
    pub fn food_value(self) -> u8 { match self { Item::Bread => 5, Item::CookedBeef => 8, Item::RawBeef => 3, _ => 0 } }
}
fn plural_word(w: &str) -> String {
    match w { "pão" => return "pães".into(), "sílex" => return w.into(), _ => {} }
    if let Some(s) = w.strip_suffix("ão") { return format!("{s}ões"); }
    if let Some(s) = w.strip_suffix('l') { return format!("{s}is"); }
    if w.ends_with('r') || w.ends_with('z') || w.ends_with('s') { return format!("{w}es"); }
    format!("{w}s")
}
