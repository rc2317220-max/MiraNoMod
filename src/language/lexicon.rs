//! Léxico PT-BR (formas dobradas, sem acento): verbos → atos, nomes → itens
//! e lugares, unidades, frações, gírias. Tolerância a erro de digitação por
//! distância de edição 1 em palavras longas.
use crate::skills::Item;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Act {
    Gather, Craft, Smelt, Store, Take, Deliver, Follow, Stay, Free, Build, Go, Touch, Defend, Eat, Explore,
    Remember, Stop, Plant, Harvest, Use,
}

pub fn verb(w: &str) -> Option<Act> {
    use Act::*;
    Some(match w {
        "pega" | "pegue" | "pegar" | "pegando" | "coleta" | "colete" | "coletar" | "junta" | "junte" | "juntar"
        | "minera" | "minere" | "minerar" | "farma" | "farme" | "farmar" | "consegue" | "consiga" | "arruma"
        | "arrume" | "busca" | "busque" | "buscar" | "corta" | "corte" | "cortar" | "extrai" | "extraia" => Gather,
        "transforma" | "transforme" | "transformar" | "converte" | "converta" | "converter" | "faz" | "faca"
        | "fazer" | "fabrica" | "fabrique" | "fabricar" | "crafta" | "crafte" | "craftar" | "craft" | "produz"
        | "produza" | "vira" => Craft,
        "funde" | "funda" | "fundir" | "derrete" | "derreta" | "derreter" | "cozinha" | "cozinhe" | "assa"
        | "asse" | "assar" | "queima" | "queime" => Smelt,
        "guarda" | "guarde" | "guardar" | "deposita" | "deposite" | "depositar" | "armazena" | "armazene"
        | "coloca" | "coloque" | "poe" | "ponha" | "bota" | "bote" => Store,
        "tira" | "tire" | "retira" | "retire" | "saca" => Take,
        "traz" | "traga" | "trazer" | "entrega" | "entregue" | "entregar" | "da" | "de" | "dar" | "manda"
        | "mande" | "passa" | "passe" | "devolve" | "devolva" => Deliver,
        "segue" | "siga" | "seguir" | "acompanha" | "acompanhe" | "acompanhar" | "vem" | "venha" => Follow,
        "fica" | "fique" | "ficar" | "espera" | "espere" | "esperar" | "aguarda" | "aguarde" => Stay,
        "constroi" | "construa" | "construir" | "planeja" | "planeje" | "projeta" | "projete" | "monta" | "monte"
        | "ergue" | "erga" => Build,
        "vai" | "va" | "ir" | "vamos" | "anda" | "ande" => Go,
        "mexe" | "mexa" | "mexer" | "quebra" | "quebre" | "quebrar" | "destroi" | "destrua" | "cava" | "cave"
        | "toca" | "toque" | "encosta" | "encoste" | "estraga" | "estrague" => Touch,
        "defende" | "defenda" | "protege" | "proteja" | "proteger" | "defender" => Defend,
        "come" | "coma" | "comer" => Eat,
        "explora" | "explore" | "explorar" | "procura" | "procure" => Explore,
        "lembra" | "lembre" | "salva" | "salve" | "marca" | "marque" | "anota" | "anote" => Remember,
        "para" | "pare" | "cancela" | "cancele" | "esquece" | "esqueca" => Stop,
        "planta" | "plante" | "plantar" | "semeia" | "semeie" => Plant,
        "colhe" | "colha" | "colher" => Harvest,
        "usa" | "use" | "usar" | "gasta" | "gaste" | "gastar" | "consome" | "consuma" => Use,
        _ => return None,
    })
}

/// Itens por expressão (até 4 palavras), maior correspondência primeiro.
const ITEMS: &[(&str, Item)] = &[
    ("tijolos de pedra", Item::StoneBricks), ("tijolo de pedra", Item::StoneBricks), ("stone bricks", Item::StoneBricks),
    ("stone brick", Item::StoneBricks), ("tijolos", Item::StoneBricks), ("tijolo", Item::StoneBricks),
    ("barras de ferro", Item::IronIngot), ("barra de ferro", Item::IronIngot), ("lingotes de ferro", Item::IronIngot),
    ("lingote de ferro", Item::IronIngot), ("ferro bruto", Item::RawIron), ("minerio de ferro", Item::RawIron),
    ("pedra lisa", Item::Stone), ("pedras", Item::Stone), ("pedra", Item::Stone), ("stone", Item::Stone),
    ("pedregulhos", Item::Cobblestone), ("pedregulho", Item::Cobblestone), ("cobblestone", Item::Cobblestone), ("cobble", Item::Cobblestone),
    ("madeira", Item::Log), ("troncos", Item::Log), ("tronco", Item::Log), ("logs", Item::Log), ("log", Item::Log),
    ("tabuas", Item::Planks), ("tabua", Item::Planks), ("planks", Item::Planks),
    ("gravetos", Item::Stick), ("graveto", Item::Stick), ("sticks", Item::Stick), ("stick", Item::Stick),
    ("carvoes", Item::Coal), ("carvao", Item::Coal), ("ferro", Item::IronIngot), ("diamantes", Item::Diamond),
    ("diamante", Item::Diamond), ("dimas", Item::Diamond), ("dima", Item::Diamond), ("obsidianas", Item::Obsidian),
    ("obsidiana", Item::Obsidian), ("obsidian", Item::Obsidian), ("trigo", Item::Wheat), ("sementes", Item::Seeds),
    ("semente", Item::Seeds), ("paes", Item::Bread), ("pao", Item::Bread), ("carne crua", Item::RawBeef),
    ("carne assada", Item::CookedBeef), ("carne", Item::CookedBeef), ("tochas", Item::Torch), ("tocha", Item::Torch),
    ("baldes de agua", Item::WaterBucket), ("balde de agua", Item::WaterBucket), ("baldes", Item::Bucket), ("balde", Item::Bucket),
    ("isqueiro", Item::FlintAndSteel), ("perolas do ender", Item::EnderPearl), ("perola do ender", Item::EnderPearl),
    ("perolas", Item::EnderPearl), ("perola", Item::EnderPearl), ("terra", Item::Dirt), ("fornalha", Item::Furnace),
    ("bancada", Item::CraftingTable), ("silex", Item::Flint), ("cascalho", Item::Gravel),
    ("picareta de diamante", Item::DiamondPickaxe), ("picareta de ferro", Item::IronPickaxe),
    ("picareta de pedra", Item::StonePickaxe), ("picareta de madeira", Item::WoodenPickaxe),
    ("espada de pedra", Item::StoneSword), ("enxada", Item::WoodenHoe),
];
/// Termos conhecidos que ainda não têm suporte no catálogo (resposta honesta).
const KNOWN_UNSUPPORTED: &[&str] = &["full diamante", "full dima", "armadura", "elytra", "redstone", "encantamento"];

pub fn item_at(words: &[&str], i: usize) -> Option<(Item, usize)> {
    for n in (1..=4).rev() {
        if i + n > words.len() { continue; }
        let phrase = words[i..i + n].join(" ");
        if let Some(&(_, it)) = ITEMS.iter().find(|(k, _)| *k == phrase) { return Some((it, n)); }
    }
    // Erro de digitação: uma edição em palavra com 5+ letras.
    let w = words.get(i)?;
    if w.chars().count() >= 5 {
        if let Some(&(_, it)) = ITEMS.iter().find(|(k, _)| !k.contains(' ') && edit1(k, w)) { return Some((it, 1)); }
    }
    None
}
pub fn unsupported_at(words: &[&str], i: usize) -> Option<(&'static str, usize)> {
    for n in (1..=2).rev() {
        if i + n > words.len() { continue; }
        let phrase = words[i..i + n].join(" ");
        if let Some(k) = KNOWN_UNSUPPORTED.iter().find(|k| **k == phrase) { return Some((k, n)); }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit { Stack, Dozen, Single }
pub fn unit(w: &str) -> Option<Unit> {
    Some(match w {
        "stack" | "stacks" | "pack" | "packs" | "pilha" | "pilhas" => Unit::Stack,
        "duzia" | "duzias" => Unit::Dozen,
        "unidade" | "unidades" | "bloco" | "blocos" | "peca" | "pecas" => Unit::Single,
        _ => return None,
    })
}
/// Frações faladas: (numerador, denominador, tokens).
pub fn fraction(words: &[&str], i: usize) -> Option<(u32, u32, usize)> {
    let w = *words.get(i)?;
    let next = words.get(i + 1).copied();
    match (w, next) {
        ("metade", _) => Some((1, 2, 1)),
        ("meia", _) => Some((1, 2, 1)),
        ("um" | "uma", Some("terco")) => Some((1, 3, 2)),
        ("dois" | "duas", Some("tercos")) => Some((2, 3, 2)),
        ("um" | "uma", Some("quarto")) => Some((1, 4, 2)),
        ("tres", Some("quartos")) => Some((3, 4, 2)),
        ("um" | "uma", Some("quinto")) => Some((1, 5, 2)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PlaceNoun { Casa, Base, Bau, Montanha, Vila, Mina, Portal, Rio, Lago, Caverna, Floresta, Farm, Aqui, La, Nether }
pub fn place(w: &str) -> Option<PlaceNoun> {
    use PlaceNoun::*;
    Some(match w {
        "casa" | "casinha" => Casa, "base" => Base, "bau" | "baus" => Bau, "montanha" | "morro" | "montanhas" => Montanha,
        "vila" | "vilarejo" | "aldeia" => Vila, "mina" => Mina, "portal" => Portal, "rio" => Rio, "lago" => Lago,
        "caverna" => Caverna, "floresta" | "mata" => Floresta, "farm" | "fazenda" | "plantacao" | "horta" => Farm,
        "aqui" => Aqui, "la" => La, "nether" => Nether,
        _ => return None,
    })
}
impl PlaceNoun {
    pub fn pt(self) -> &'static str {
        use PlaceNoun::*;
        match self { Casa => "casa", Base => "base", Bau => "baú", Montanha => "montanha", Vila => "vila", Mina => "mina",
            Portal => "portal", Rio => "rio", Lago => "lago", Caverna => "caverna", Floresta => "floresta", Farm => "farm",
            Aqui => "aqui", La => "lá", Nether => "Nether" }
    }
    pub fn feminine(self) -> bool { use PlaceNoun::*; matches!(self, Casa | Base | Montanha | Vila | Mina | Caverna | Floresta | Farm) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Relation { Behind, Near, Beside, Front, Inside, Below, Above }
/// Relação espacial e tokens consumidos (inclui a preposição seguinte).
pub fn relation(words: &[&str], i: usize) -> Option<(Relation, usize)> {
    let w = *words.get(i)?;
    let (r, mut n) = match (w, words.get(i + 1).copied()) {
        ("atras", _) => (Relation::Behind, 1), ("perto", _) => (Relation::Near, 1), ("proximo" | "proxima", _) => (Relation::Near, 1),
        ("ao", Some("lado")) => (Relation::Beside, 2), ("em", Some("frente")) => (Relation::Front, 2),
        ("dentro", _) => (Relation::Inside, 1), ("embaixo" | "debaixo", _) => (Relation::Below, 1),
        ("em", Some("cima")) => (Relation::Above, 2), _ => return None,
    };
    while matches!(words.get(i + n).copied(), Some("de" | "a" | "o" | "do" | "da")) { n += 1; }
    Some((r, n))
}

pub fn is_negation(w: &str) -> bool { matches!(w, "nao" | "nunca" | "jamais" | "nem") }
pub fn is_filler(w: &str) -> bool {
    matches!(w, "por_favor" | "por" | "favor" | "ai" | "entao" | "tipo" | "ne" | "ok" | "beleza" | "mira" | "eh" | "ei" | "hey" | "vai_la")
}
pub fn is_determiner(w: &str) -> bool { matches!(w, "o" | "a" | "os" | "as" | "um" | "uma" | "uns" | "umas" | "de" | "em" | "para" | "com") }

pub fn edit1(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b { return true; }
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 { return false; }
    let (mut i, mut j, mut diff) = (0, 0, 0);
    while i < la && j < lb {
        if a[i] == b[j] { i += 1; j += 1; continue; }
        diff += 1; if diff > 1 { return false; }
        if la > lb { i += 1; } else if lb > la { j += 1; } else {
            // transposição conta como uma edição
            if i + 1 < la && j + 1 < lb && a[i] == b[j + 1] && a[i + 1] == b[j] { i += 2; j += 2; } else { i += 1; j += 1; }
        }
    }
    diff + (la - i) + (lb - j) <= 1
}
