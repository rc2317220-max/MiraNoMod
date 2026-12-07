//! MIRA Language v2 — compreensão PT-BR offline, sem LLM.
//! Pipeline: filtro @Mira (dialogue.rs) → tokenização/normalização → léxico
//! → orações → frames tipados → resolução de referências e quantidades →
//! tarefas, restrições e perguntas. Nada aqui executa ações.
pub mod text;
pub mod lexicon;
#[cfg(test)]
mod tests;

use crate::skills::{Goal, Item, Store as Where};
use lexicon::{Act, PlaceNoun, Relation, Unit};
use std::collections::BTreeMap;
use text::Tok;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qty { Exact(u32), Stacks { num: u32, den: u32 }, Fraction { num: u32, den: u32 }, Rest, All }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deixis { None, This, That, Ours }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceRef { pub noun: PlaceNoun, pub deixis: Deixis, pub relation: Option<(Relation, PlaceNoun)> }

/// Frame tipado de uma oração.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub act: Option<Act>,
    pub negated: bool,
    pub qty: Option<Qty>,
    pub item: Option<Item>,
    pub pronoun: bool,
    pub into: Option<Item>,
    pub to_me: bool,
    pub me: bool,
    pub from_chest: bool,
    pub place: Option<PlaceRef>,
    pub unsupported: Option<&'static str>,
    pub unknown: Vec<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    Acquire { item: Item, count: u32 },
    Convert { from: Item, to: Item, input: u32, output: u32 },
    Store { item: Option<Item>, count: u32 },
    Take { item: Item, count: u32 },
    Deliver { items: Option<Vec<(Item, u32)>>, count: u32 },
    Follow, Stay, Free, Stop, Eat, Defend, Explore,
    Farm, GoNether, Build(crate::construction::Design), GoTo(PlaceRef),
    Remember(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Constraint { Avoid(PlaceRef), Preserve(Item) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// "A stack que vai pro baú é de pedra ou de tijolos?"
    WhichItem { count_by_item: Vec<(Item, u32)> },
    HowMany(Item),
    WhatItem(Act),
    WhichPlace(PlaceNoun),
    HowBig,
    /// Pedido negado sem alternativa clara ("não pega pedra" sozinho).
    Clarify,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Understanding {
    pub frames: Vec<Frame>,
    pub tasks: Vec<Task>,
    pub constraints: Vec<Constraint>,
    pub questions: Vec<Question>,
    pub unsupported: Vec<&'static str>,
    pub unknown: Vec<String>,
    pub greeting: bool,
    pub status: bool,
}

/// Contexto de conversa que expira (não guarda chat não endereçado).
#[derive(Clone, Debug, Default)]
pub struct Discourse {
    pub last_item: Option<Item>,
    pub places: Vec<(PlaceNoun, u64)>,
    pub pending: Option<(Understanding, u64)>,
    pub ttl: u64,
}
impl Discourse {
    pub fn new() -> Self { Self { ttl: 1200, ..Default::default() } }
    fn recent_place(&self, n: PlaceNoun, now: u64) -> bool {
        self.places.iter().any(|&(p, t)| p == n && now.saturating_sub(t) <= self.ttl)
    }
    fn last_place(&self, now: u64) -> Option<PlaceNoun> {
        self.places.iter().rev().find(|(p, t)| now.saturating_sub(*t) <= self.ttl && !matches!(p, PlaceNoun::La | PlaceNoun::Aqui)).map(|p| p.0)
    }
    pub fn expire(&mut self, now: u64) {
        let ttl = self.ttl;
        self.places.retain(|&(_, t)| now.saturating_sub(t) <= ttl);
        if self.pending.as_ref().is_some_and(|(_, t)| now.saturating_sub(*t) > ttl) { self.pending = None; }
    }
}

fn ambiguous_verb(words: &[&str], i: usize) -> bool {
    match words[i] {
        "de" | "da" => !(i > 0 && words[i - 1] == "me"),
        "para" => !(i == 0 && words.len() <= 2) || words.get(i + 1).is_some_and(|w| matches!(*w, "mim" | "o" | "a" | "os" | "as")),
        "vira" => true,
        "planta" => i > 0 && lexicon::verb(words[i - 1]).is_some(),
        _ => false,
    }
}
fn is_verb_at(words: &[&str], i: usize) -> bool { lexicon::verb(words[i]).is_some() && !ambiguous_verb(words, i) }

/// Divide em orações por pontuação e conjunções seguidas de verbo.
pub fn clauses(toks: &[Tok]) -> Vec<Vec<String>> {
    let mut chunks: Vec<Vec<String>> = vec![vec![]];
    for t in toks {
        match t {
            Tok::Punct(_) => chunks.push(vec![]),
            Tok::Num(n) => chunks.last_mut().unwrap().push(n.to_string()),
            Tok::Percent(n) => chunks.last_mut().unwrap().push(format!("{n}%")),
            Tok::Word(w) => chunks.last_mut().unwrap().push(w.clone()),
        }
    }
    let mut out = Vec::new();
    for c in chunks {
        let words: Vec<&str> = c.iter().map(|s| s.as_str()).collect();
        let mut cur: Vec<String> = Vec::new();
        let mut i = 0;
        while i < words.len() {
            let w = words[i];
            let hard = matches!(w, "mas" | "porem" | "depois" | "entao" | "e_depois");
            let soft = w == "e" && {
                let mut j = i + 1;
                while j < words.len() && matches!(words[j], "me" | "nao" | "tambem" | "depois" | "ai" | "entao") { j += 1; }
                j < words.len() && is_verb_at(&words, j)
            };
            if hard || soft {
                if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
                i += 1; continue;
            }
            cur.push(w.to_string()); i += 1;
        }
        if !cur.is_empty() { out.push(cur); }
    }
    out
}

pub fn frame(words: &[String]) -> Frame {
    let w: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
    let toks: Vec<Tok> = w.iter().map(|x| x.parse::<u32>().map(Tok::Num).unwrap_or_else(|_| Tok::Word((*x).to_string()))).collect();
    let mut f = Frame { text: w.join(" "), ..Default::default() };
    let mut deixis = Deixis::None;
    let mut i = 0;
    while i < w.len() {
        let x = w[i];
        if lexicon::is_filler(x) { i += 1; continue; }
        if f.act.is_none() && lexicon::is_negation(x) { f.negated = true; i += 1; continue; }
        if x == "me" { f.me = true; i += 1; continue; }
        if x == "para" && w.get(i + 1) == Some(&"mim") { f.to_me = true; i += 2; continue; }
        if x == "comigo" { f.me = true; i += 1; continue; }
        if f.act.is_none() && is_verb_at(&w, i) { f.act = lexicon::verb(x); i += 1; continue; }
        if let Some((k, n)) = lexicon::unsupported_at(&w, i) { f.unsupported = Some(k); i += n; continue; }
        if let Some((num, den, n)) = lexicon::fraction(&w, i) {
            if let Some(Unit::Stack) = w.get(i + n).and_then(|u| lexicon::unit(u)) { f.qty = Some(Qty::Stacks { num, den }); i += n + 1; }
            else { f.qty = Some(Qty::Fraction { num, den }); i += n; }
            continue;
        }
        if let Some(p) = x.strip_suffix('%').and_then(|d| d.parse::<u32>().ok()) { f.qty = Some(Qty::Fraction { num: p, den: 100 }); i += 1; continue; }
        if matches!(x, "resto" | "restante" | "sobra" | "sobrou") { f.qty = Some(Qty::Rest); i += 1; continue; }
        if matches!(x, "tudo" | "todos" | "todas") { f.qty = Some(Qty::All); i += 1; continue; }
        // Itens antes de números: "um" de "uma stack" não é item.
        if let Some((n, used)) = text::number(&toks, i) {
            let after = w.get(i + used).copied();
            // "um/uma" seguido de lugar ou item sem unidade é artigo, não quantidade, salvo com item.
            let article = matches!(x, "um" | "uma") && after.is_some_and(|a| lexicon::place(a).is_some() || matches!(a, "casa" | "farm" | "fazenda"));
            if !article {
                match after.and_then(lexicon::unit) {
                    Some(Unit::Stack) => { f.qty = Some(Qty::Stacks { num: n, den: 1 }); i += used + 1; }
                    Some(Unit::Dozen) => { f.qty = Some(Qty::Exact(n * 12)); i += used + 1; }
                    Some(Unit::Single) => { f.qty = Some(Qty::Exact(n)); i += used + 1; }
                    None => { f.qty = Some(Qty::Exact(n)); i += used; }
                }
                continue;
            }
        }
        if let Some(u) = lexicon::unit(x) {
            // "stack de pedra" sem número = 1 stack.
            if f.qty.is_none() { f.qty = Some(match u { Unit::Stack => Qty::Stacks { num: 1, den: 1 }, Unit::Dozen => Qty::Exact(12), Unit::Single => Qty::Exact(1) }); }
            i += 1; continue;
        }
        if let Some((it, n)) = lexicon::item_at(&w, i) {
            let after_em = i > 0 && w[i - 1] == "em";
            if f.item.is_some() || (after_em && matches!(f.act, Some(Act::Craft | Act::Smelt))) { f.into = Some(it); } else { f.item = Some(it); }
            i += n; continue;
        }
        match x {
            "isso" | "isto" | "aquilo" | "eles" | "elas" => { f.pronoun = true; i += 1; continue; }
            "esse" | "essa" | "este" | "esta" | "esses" | "essas" => { deixis = Deixis::This; i += 1; continue; }
            "aquele" | "aquela" | "aqueles" | "aquelas" => { deixis = Deixis::That; i += 1; continue; }
            "nosso" | "nossa" | "meu" | "minha" => { deixis = Deixis::Ours; i += 1; continue; }
            _ => {}
        }
        if let Some(p) = lexicon::place(x) {
            let from = i > 0 && w[i - 1] == "de";
            if f.place.is_none() {
                f.place = Some(PlaceRef { noun: p, deixis, relation: None });
                if p == PlaceNoun::Bau && from { f.from_chest = true; }
            } else if let Some(pl) = &mut f.place { if pl.relation.is_none() { pl.relation = Some((Relation::Near, p)); } }
            deixis = Deixis::None; i += 1;
            if let Some((r, n)) = lexicon::relation(&w, i) {
                let mut j = i + n;
                while j < w.len() && lexicon::is_determiner(w[j]) { j += 1; }
                if let (Some(pl), Some(target)) = (&mut f.place, w.get(j).and_then(|t| lexicon::place(t))) { pl.relation = Some((r, target)); i = j + 1; } else { i += n; }
            }
            continue;
        }
        if !lexicon::is_determiner(x) && !matches!(x, "e" | "o" | "a" | "voce" | "pode" | "poderia" | "consegue" | "quero" | "preciso" | "agora" | "logo" | "tambem" | "so" | "mais") {
            f.unknown.push(x.to_string());
        }
        i += 1;
    }
    f
}

fn convert_ratio(from: Item, to: Item) -> Option<(u32, u32)> {
    use Item::*;
    Some(match (from, to) {
        (Stone, StoneBricks) => (1, 1), (Log, Planks) => (1, 4), (Planks, Stick) => (1, 2), (Cobblestone, Stone) => (1, 1),
        (RawIron, IronIngot) => (1, 1), (RawBeef, CookedBeef) => (1, 1), (Wheat, Bread) => (3, 1),
        _ => return None,
    })
}
fn smelt_output(i: Item) -> Option<Item> {
    match i { Item::Cobblestone => Some(Item::Stone), Item::RawIron => Some(Item::IronIngot), Item::RawBeef => Some(Item::CookedBeef), _ => None }
}
fn scale(q: Qty, base: u32, stack: u32) -> u32 {
    match q {
        Qty::Exact(n) => n,
        Qty::Stacks { num, den } => num.saturating_mul(stack) / den.max(1),
        Qty::Fraction { num, den } => base.saturating_mul(num) / den.max(1),
        Qty::Rest | Qty::All => base,
    }
}

/// Interpreta uma mensagem crua. None = não endereçada à Mira.
pub fn understand(raw: &str, d: &mut Discourse, now: u64) -> Option<Understanding> {
    d.expire(now);
    let body = match crate::dialogue::addressed_body(raw)? {
        Ok(b) => b,
        Err(()) => return Some(Understanding { questions: vec![Question::Clarify], ..Default::default() }),
    };
    // Resposta a uma pergunta pendente.
    if let Some((pending, _)) = d.pending.take() {
        if let Some(u) = answer(&pending, &body) { if u.questions.is_empty() { d.pending = None; } else { d.pending = Some((u.clone(), now)); } return Some(u); }
        d.pending = Some((pending, now));
    }
    let u = interpret(&body, d, now);
    if !u.questions.is_empty() { d.pending = Some((u.clone(), now)); }
    Some(u)
}

pub fn interpret(body: &str, d: &mut Discourse, now: u64) -> Understanding {
    let toks = text::tokenize(body);
    let folded: Vec<String> = toks.iter().filter_map(|t| t.word().map(str::to_string)).collect();
    let mut u = Understanding::default();
    let joined = folded.join(" ");
    if matches!(joined.as_str(), "oi" | "ola" | "bom dia" | "boa tarde" | "boa noite" | "e ai" | "salve" | "opa") { u.greeting = true; return u; }
    if joined.contains("como voce esta") || joined.contains("qual seu estado") || joined.contains("sua vida") { u.status = true; return u; }
    let mut pool: BTreeMap<Item, u32> = BTreeMap::new();
    let mut pending_out: u32 = 0;
    let mut last_item = d.last_item;
    for words in clauses(&toks) {
        let f = frame(&words);
        if let Some(k) = f.unsupported { u.unsupported.push(k); }
        u.unknown.extend(f.unknown.iter().cloned());
        if let Some(p) = f.place {
            for n in [Some(p.noun), p.relation.map(|r| r.1)].into_iter().flatten() {
                let deictic = p.deixis == Deixis::That || p.deixis == Deixis::This;
                if n == p.noun && deictic && !d.recent_place(n, now) && !matches!(n, PlaceNoun::Bau | PlaceNoun::Casa | PlaceNoun::Base) {
                    u.questions.push(Question::WhichPlace(n));
                }
                if n == PlaceNoun::La && d.last_place(now).is_none() { u.questions.push(Question::WhichPlace(n)); }
                d.places.push((n, now));
            }
        }
        let item = f.item.or(if f.pronoun { last_item } else { None });
        let act = f.act;
        // Negação: restrições, não ações.
        if f.negated {
            match (act, f.place, item) {
                (Some(Act::Follow), _, _) => u.tasks.push(Task::Stay),
                (Some(Act::Touch | Act::Gather | Act::Go | Act::Build), Some(p), _) => u.constraints.push(Constraint::Avoid(p)),
                (Some(Act::Use | Act::Touch | Act::Store | Act::Deliver), None, Some(i)) => u.constraints.push(Constraint::Preserve(i)),
                (None, Some(p), None) => u.constraints.push(Constraint::Avoid(p)),
                _ => u.questions.push(Question::Clarify),
            }
            u.frames.push(f); continue;
        }
        match act {
            Some(Act::Gather) if f.from_chest => {
                let Some(i) = item else { u.questions.push(Question::WhatItem(Act::Take)); u.frames.push(f); continue };
                let Some(q) = f.qty else { u.questions.push(Question::HowMany(i)); u.frames.push(f); continue };
                let n = scale(q, 0, i.stack_size() as u32);
                u.tasks.push(Task::Take { item: i, count: n }); *pool.entry(i).or_default() += n; last_item = Some(i);
            }
            Some(Act::Gather) | Some(Act::Harvest) => {
                let Some(i) = item else { u.questions.push(Question::WhatItem(Act::Gather)); u.frames.push(f); continue };
                let Some(q) = f.qty else { u.questions.push(Question::HowMany(i)); u.frames.push(f); continue };
                let n = scale(q, pool.get(&i).copied().unwrap_or(0), i.stack_size() as u32);
                if n == 0 { u.questions.push(Question::HowMany(i)); } else {
                    u.tasks.push(Task::Acquire { item: i, count: n }); *pool.entry(i).or_default() += n; last_item = Some(i);
                }
            }
            Some(Act::Craft) | Some(Act::Smelt) => {
                if f.place.is_some_and(|p| p.noun == PlaceNoun::Farm) { u.tasks.push(Task::Farm); u.frames.push(f); continue; }
                if f.place.is_some_and(|p| p.noun == PlaceNoun::Casa) || f.text.contains("casa") {
                    match crate::construction::Design::parse(&f.text.replace("faca", "construa")) { Some(dz) => u.tasks.push(Task::Build(dz)), None => u.questions.push(Question::HowBig) }
                    u.frames.push(f); continue;
                }
                let (src, dst) = match (f.into, item, act) {
                    (Some(to), Some(from), _) => (Some(from), to),
                    (Some(to), None, _) => (last_item, to),
                    (None, Some(i), Some(Act::Smelt)) => match smelt_output(i) { Some(o) => (Some(i), o), None => { u.questions.push(Question::Clarify); u.frames.push(f); continue } },
                    (None, Some(i), _) => (None, i),
                    (None, None, _) => { u.questions.push(Question::WhatItem(Act::Craft)); u.frames.push(f); continue }
                };
                match src.and_then(|s| convert_ratio(s, dst).map(|r| (s, r))) {
                    Some((s, (a, b))) => {
                        let have = pool.get(&s).copied().unwrap_or(0);
                        let input = scale(f.qty.unwrap_or(Qty::All), have, s.stack_size() as u32);
                        let input = input - input % a;
                        let output = input / a * b;
                        if input == 0 { u.questions.push(Question::HowMany(s)); u.frames.push(f); continue; }
                        if have >= input { *pool.entry(s).or_default() -= input; }
                        *pool.entry(dst).or_default() += output;
                        u.tasks.push(Task::Convert { from: s, to: dst, input, output });
                        last_item = Some(dst);
                    }
                    None => {
                        let Some(q) = f.qty else { u.questions.push(Question::HowMany(dst)); u.frames.push(f); continue };
                        let n = scale(q, 0, dst.stack_size() as u32);
                        u.tasks.push(Task::Acquire { item: dst, count: n }); *pool.entry(dst).or_default() += n; last_item = Some(dst);
                    }
                }
            }
            Some(Act::Store) => {
                let q = f.qty.unwrap_or(Qty::All);
                let candidates: Vec<Item> = match item { Some(i) => vec![i], None => pool.iter().filter(|e| *e.1 > 0).map(|e| *e.0).collect() };
                if candidates.is_empty() { u.questions.push(Question::WhatItem(Act::Store)); u.frames.push(f); continue; }
                let counts: Vec<(Item, u32)> = candidates.iter().map(|&i| (i, scale(q, pool.get(&i).copied().unwrap_or(0), i.stack_size() as u32))).collect();
                if counts.len() == 1 {
                    let (i, n) = counts[0];
                    if let Some(v) = pool.get_mut(&i) { *v = v.saturating_sub(n); }
                    u.tasks.push(Task::Store { item: Some(i), count: n });
                } else {
                    let n = counts[0].1;
                    pending_out += n;
                    u.tasks.push(Task::Store { item: None, count: n });
                    u.questions.push(Question::WhichItem { count_by_item: counts });
                }
            }
            Some(Act::Deliver) | Some(Act::Take) if f.to_me || f.me || act == Some(Act::Deliver) => {
                let total: u32 = pool.values().sum::<u32>().saturating_sub(pending_out);
                match (item, f.qty) {
                    (Some(i), Some(q)) if !matches!(q, Qty::Rest) => {
                        let n = scale(q, pool.get(&i).copied().unwrap_or(0), i.stack_size() as u32);
                        if let Some(v) = pool.get_mut(&i) { *v = v.saturating_sub(n); }
                        u.tasks.push(Task::Deliver { items: Some(vec![(i, n)]), count: n });
                    }
                    (Some(i), None) if !pool.contains_key(&i) => u.questions.push(Question::HowMany(i)),
                    _ if total == 0 && item.is_none() => u.questions.push(Question::WhatItem(Act::Deliver)),
                    _ => {
                        let items = if pending_out == 0 { Some(pool.iter().filter(|e| *e.1 > 0).map(|(i, n)| (*i, *n)).collect()) } else { None };
                        let count = if let (Some(i), Some(Qty::Rest) | None) = (item, f.qty) { pool.get(&i).copied().unwrap_or(0) } else { total };
                        u.tasks.push(Task::Deliver { items, count });
                        if pending_out == 0 { pool.clear(); }
                    }
                }
            }
            Some(Act::Take) => {
                let Some(i) = item else { u.questions.push(Question::WhatItem(Act::Take)); u.frames.push(f); continue };
                let n = scale(f.qty.unwrap_or(Qty::Stacks { num: 1, den: 1 }), 0, i.stack_size() as u32);
                u.tasks.push(Task::Take { item: i, count: n }); *pool.entry(i).or_default() += n;
            }
            Some(Act::Follow) => u.tasks.push(Task::Follow),
            Some(Act::Stay) => u.tasks.push(Task::Stay),
            Some(Act::Free) => u.tasks.push(Task::Free),
            Some(Act::Stop) => u.tasks.push(Task::Stop),
            Some(Act::Eat) => u.tasks.push(Task::Eat),
            Some(Act::Defend) => u.tasks.push(Task::Defend),
            Some(Act::Explore) => u.tasks.push(Task::Explore),
            Some(Act::Plant) => u.tasks.push(Task::Farm),
            Some(Act::Go) => match f.place {
                Some(p) if p.noun == PlaceNoun::Nether => u.tasks.push(Task::GoNether),
                Some(p) => u.tasks.push(Task::GoTo(p)),
                None => u.questions.push(Question::WhichPlace(PlaceNoun::La)),
            },
            Some(Act::Build) => {
                if f.place.is_some_and(|p| p.noun == PlaceNoun::Farm) { u.tasks.push(Task::Farm); }
                else if f.place.is_some_and(|p| p.noun == PlaceNoun::Portal) { u.tasks.push(Task::GoNether); }
                else { match crate::construction::Design::parse(&f.text) { Some(dz) => u.tasks.push(Task::Build(dz)), None => u.questions.push(Question::HowBig) } }
            }
            Some(Act::Remember) => {
                let name = f.text.split_once(" como ").map(|(_, n)| n.to_string()).unwrap_or_default();
                if name.is_empty() { u.questions.push(Question::Clarify); } else { u.tasks.push(Task::Remember(name)); }
            }
            Some(Act::Touch) | Some(Act::Use) | Some(Act::Deliver) => u.questions.push(Question::Clarify),
            None => {
                if f.unsupported.is_none() && (item.is_some() || !f.unknown.is_empty()) { u.questions.push(Question::Clarify); }
                if words.iter().any(|w| matches!(w.as_str(), "segue" | "siga")) { u.tasks.push(Task::Follow); }
            }
        }
        u.frames.push(f);
    }
    if u.tasks.is_empty() && u.questions.is_empty() && u.constraints.is_empty() && u.unsupported.is_empty() { u.questions.push(Question::Clarify); }
    d.last_item = last_item;
    u
}

/// Aplica a resposta do jogador à pergunta pendente; None se não responde.
pub fn answer(prev: &Understanding, body: &str) -> Option<Understanding> {
    let toks = text::tokenize(body);
    let words: Vec<&str> = toks.iter().filter_map(|t| t.word()).collect();
    let pos = prev.questions.iter().position(|q| matches!(q, Question::WhichItem { .. }))?;
    let Question::WhichItem { count_by_item } = &prev.questions[pos] else { return None };
    let chosen = (0..words.len()).find_map(|i| lexicon::item_at(&words, i).map(|x| x.0)).filter(|i| count_by_item.iter().any(|c| c.0 == *i))?;
    let n = count_by_item.iter().find(|c| c.0 == chosen).map(|c| c.1)?;
    let mut u = prev.clone();
    u.questions.remove(pos);
    // Recalcula o pool com a escolha.
    let mut pool: BTreeMap<Item, u32> = BTreeMap::new();
    let mut tasks = Vec::new();
    for t in &prev.tasks {
        match t.clone() {
            Task::Acquire { item, count } | Task::Take { item, count } => { *pool.entry(item).or_default() += count; tasks.push(t.clone()); }
            Task::Convert { from, to, input, output } => { if let Some(v) = pool.get_mut(&from) { *v = v.saturating_sub(input); } *pool.entry(to).or_default() += output; tasks.push(t.clone()); }
            Task::Store { item: None, .. } => { if let Some(v) = pool.get_mut(&chosen) { *v = v.saturating_sub(n); } tasks.push(Task::Store { item: Some(chosen), count: n }); }
            Task::Store { item: Some(i), count } => { if let Some(v) = pool.get_mut(&i) { *v = v.saturating_sub(count); } tasks.push(t.clone()); }
            Task::Deliver { items: None, .. } => {
                let items: Vec<(Item, u32)> = pool.iter().filter(|e| *e.1 > 0).map(|(i, c)| (*i, *c)).collect();
                let count = items.iter().map(|x| x.1).sum();
                pool.clear();
                tasks.push(Task::Deliver { items: Some(items), count });
            }
            Task::Deliver { items: Some(v), count } => { for (i, c) in &v { if let Some(p) = pool.get_mut(i) { *p = p.saturating_sub(*c); } } tasks.push(Task::Deliver { items: Some(v), count }); }
            other => tasks.push(other),
        }
    }
    u.tasks = tasks;
    Some(u)
}

impl Understanding {
    /// Objetivo final para o GOAP quando tudo está resolvido: baú, entregas e
    /// o que deve sobrar no inventário. `base` é o estado atual observado.
    pub fn goal(&self, base: &crate::skills::State) -> Option<Goal> {
        if !self.questions.is_empty() { return None; }
        let mut pool: BTreeMap<Item, u32> = BTreeMap::new();
        let mut chest: BTreeMap<Item, u32> = BTreeMap::new();
        let mut given: BTreeMap<Item, u32> = BTreeMap::new();
        let mut any = false;
        for t in &self.tasks {
            match t {
                Task::Acquire { item, count } | Task::Take { item, count } => { *pool.entry(*item).or_default() += count; any = true; }
                Task::Convert { from, to, input, output } => { if let Some(v) = pool.get_mut(from) { *v = v.saturating_sub(*input); } *pool.entry(*to).or_default() += output; any = true; }
                Task::Store { item: Some(i), count } => { if let Some(v) = pool.get_mut(i) { *v = v.saturating_sub(*count); } *chest.entry(*i).or_default() += count; any = true; }
                Task::Deliver { items: Some(v), .. } => { for (i, c) in v { if let Some(p) = pool.get_mut(i) { *p = p.saturating_sub(*c); } *given.entry(*i).or_default() += c; } any = true; }
                Task::Store { item: None, .. } | Task::Deliver { items: None, .. } => return None,
                _ => {}
            }
        }
        if !any { return None; }
        let clamp = |n: u32| n.min(u16::MAX as u32) as u16;
        let mut g = Goal::default();
        for (i, n) in pool { if n > 0 { g.items.push((Where::Inventory, i, clamp(base.count(i) as u32 + n))); } }
        for (i, n) in chest { g.items.push((Where::Chest, i, clamp(base.chest[i as usize] as u32 + n))); }
        for (i, n) in given { g.items.push((Where::Delivered, i, clamp(base.delivered[i as usize] as u32 + n))); }
        Some(g)
    }
}
