//! G2P PT-BR por regras (sem eSpeak, sem GPL): grafema → fonemas IPA com
//! acento lexical. Saída próxima ao inventário pt-BR do eSpeak usado pelo
//! Piper; a compatibilidade com o mapa de fonemas do modelo só é provada
//! quando o modelo real for testado.

pub const STRESS: &str = "ˈ";
/// Palavras átonas (artigos, preposições, pronomes oblíquos, conjunções).
const CLITICS: &[&str] = &["o", "a", "os", "as", "de", "do", "da", "dos", "das", "e", "que", "se", "me", "te", "lhe", "nos",
    "em", "no", "na", "nas", "um", "por", "com", "sem", "mas", "ou", "pra", "pro", "para", "ao", "aos"];

fn is_vowel(c: char) -> bool { matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'í' | 'ó' | 'ú' | 'â' | 'ê' | 'ô' | 'ã' | 'õ' | 'à' | 'y') }
fn accented(c: char) -> bool { matches!(c, 'á' | 'é' | 'í' | 'ó' | 'ú' | 'â' | 'ê' | 'ô') }
fn front(c: Option<&char>) -> bool { matches!(c, Some('e' | 'i' | 'é' | 'ê' | 'í' | 'y')) }

/// Índices dos núcleos vocálicos (cada núcleo = posição da vogal principal).
fn nuclei(w: &[char]) -> Vec<usize> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        // u mudo em gue/gui/que/qui; "qu"+a/o é semivogal.
        if c == 'u' && i > 0 && matches!(w[i - 1], 'q' | 'g') && i + 1 < w.len() && is_vowel(w[i + 1]) { i += 1; continue; }
        if is_vowel(c) {
            v.push(i);
            // Ditongo decrescente: vogal + i/u átono.
            if i + 1 < w.len() && matches!(w[i + 1], 'i' | 'u') && !matches!(c, 'i' | 'u') {
                let next_is_nasal_coda = i + 2 < w.len() && matches!(w[i + 2], 'm' | 'n' | 'r' | 'l' | 'z') && (i + 3 >= w.len() || !is_vowel(w[i + 3]));
                if !next_is_nasal_coda { i += 2; continue; }
            }
            if matches!((c, w.get(i + 1)), ('ã', Some('o' | 'e')) | ('õ', Some('e'))) { i += 2; continue; }
        }
        i += 1;
    }
    v
}

fn stressed(w: &[char], nuc: &[usize]) -> Option<usize> {
    if nuc.is_empty() { return None; }
    if let Some(&i) = nuc.iter().find(|&&i| accented(w[i])) { return Some(i); }
    if let Some(&i) = nuc.iter().find(|&&i| matches!(w[i], 'ã' | 'õ')) { return Some(i); }
    if nuc.len() == 1 { return Some(nuc[0]); }
    let s: String = w.iter().collect();
    let paroxytone = ["a", "e", "o", "as", "es", "os", "am", "em", "ens"].iter().any(|e| s.ends_with(e))
        && !["ei", "eis", "ai", "ais", "oi", "ois", "ui", "uis", "eu", "eus", "au", "aus"].iter().any(|e| s.ends_with(e));
    Some(if paroxytone { nuc[nuc.len() - 2] } else { nuc[nuc.len() - 1] })
}

/// Fonemas de uma palavra (minúscula, com acentos).
pub fn word(word: &str) -> Vec<String> {
    let w: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let nuc = nuclei(&w);
    let lower: String = w.iter().collect();
    let st = if CLITICS.contains(&lower.as_str()) { None } else { stressed(&w, &nuc) };
    let last_nuc = nuc.last().copied();
    let mut out: Vec<String> = Vec::new();
    let p = |s: &str, o: &mut Vec<String>| o.push(s.to_string());
    let n = w.len();
    let mut i = 0;
    // "e" final átono soa i; "o" final átono soa u (inclui -es / -os).
    let final_reduced = |i: usize| -> bool {
        Some(i) == last_nuc && Some(i) != st && (i + 1 == n || (i + 2 == n && w[i + 1] == 's'))
    };
    let i_sound_at = |j: usize| -> bool { j < n && (matches!(w[j], 'i' | 'í') || (w[j] == 'e' && final_reduced(j))) };
    while i < n {
        let c = w[i];
        let next = w.get(i + 1);
        let prev = if i > 0 { Some(w[i - 1]) } else { None };
        let coda = |j: usize| j + 1 >= n || !is_vowel(w[j + 1]);
        if Some(i) == st && is_vowel(c) { p(STRESS, &mut out); }
        match c {
            'a' | 'á' | 'à' | 'â' | 'ã' => {
                let nasal_mn = matches!(next, Some('m' | 'n')) && coda(i + 1) && c != 'ã';
                if c == 'ã' || nasal_mn {
                    if (c == 'ã' && next == Some(&'o')) || (nasal_mn && next == Some(&'m') && i + 2 == n) { p("ɐ̃w", &mut out); i += 2; continue; }
                    if c == 'ã' && next == Some(&'e') { p("ɐ̃j", &mut out); i += 2; continue; }
                    p("ɐ̃", &mut out); i += if nasal_mn { 2 } else { 1 }; continue;
                }
                if c == 'â' || (Some(i) == st && matches!(next, Some('m' | 'n')) ) { p("ɐ", &mut out); }
                else if Some(i) != st && (i + 1 == n || (i + 2 == n && w[i + 1] == 's')) { p("ɐ", &mut out); }
                else { p("a", &mut out); }
            }
            'e' | 'é' | 'ê' => {
                let nasal_mn = matches!(next, Some('m' | 'n')) && coda(i + 1);
                if nasal_mn {
                    if next == Some(&'m') && i + 2 == n || (next == Some(&'n') && w.get(i + 2) == Some(&'s') && i + 3 == n) { p("ẽj", &mut out); i += if i + 2 == n { 2 } else { 2 }; continue; }
                    p("ẽ", &mut out); i += 2; continue;
                }
                if c == 'é' { p("ɛ", &mut out); } else if final_reduced(i) { p("i", &mut out); } else { p("e", &mut out); }
            }
            'i' | 'í' | 'y' => {
                if matches!(next, Some('m' | 'n')) && coda(i + 1) { p("ĩ", &mut out); i += 2; continue; }
                let glide = i > 0 && prev.is_some_and(is_vowel) && !nuc.contains(&i);
                p(if glide { "j" } else { "i" }, &mut out);
            }
            'o' | 'ó' | 'ô' | 'õ' => {
                if c == 'õ' { if next == Some(&'e') { p("õj", &mut out); i += 2; } else { p("õ", &mut out); i += 1; } continue; }
                if matches!(next, Some('m' | 'n')) && coda(i + 1) { p("õ", &mut out); i += 2; continue; }
                if c == 'ó' { p("ɔ", &mut out); } else if final_reduced(i) { p("u", &mut out); } else { p("o", &mut out); }
            }
            'u' | 'ú' => {
                if i > 0 && matches!(prev, Some('q' | 'g')) && next.is_some_and(|x| is_vowel(*x)) {
                    if front(next) { i += 1; continue; } // gue/qui: mudo
                    p("w", &mut out); i += 1; continue;
                }
                if matches!(next, Some('m' | 'n')) && coda(i + 1) { p("ũ", &mut out); i += 2; continue; }
                let glide = i > 0 && prev.is_some_and(is_vowel) && !nuc.contains(&i);
                p(if glide { "w" } else { "u" }, &mut out);
            }
            'b' | 'f' | 'k' | 'p' | 'v' | 'w' => p(&c.to_string(), &mut out),
            'm' | 'n' => {
                if c == 'n' && next == Some(&'h') { p("ɲ", &mut out); i += 2; continue; }
                p(&c.to_string(), &mut out);
            }
            'c' => {
                if next == Some(&'k') { i += 1; continue; }
                if next == Some(&'h') { p("ʃ", &mut out); i += 2; continue; }
                if front(next) { p("s", &mut out); } else { p("k", &mut out); }
            }
            'ç' => p("s", &mut out),
            'g' => if front(next) { p("ʒ", &mut out); } else { p("g", &mut out); },
            'q' => p("k", &mut out),
            'h' => {}
            'j' => p("ʒ", &mut out),
            'l' => {
                if next == Some(&'h') { p("ʎ", &mut out); i += 2; continue; }
                if coda(i) { p("w", &mut out); } else { p("l", &mut out); }
            }
            'r' => {
                if next == Some(&'r') { p("x", &mut out); i += 2; continue; }
                if i == 0 || matches!(prev, Some('n' | 'l' | 's')) { p("x", &mut out); } else { p("ɾ", &mut out); }
            }
            's' => {
                if next == Some(&'s') { p("s", &mut out); i += 2; continue; }
                if next == Some(&'c') && front(w.get(i + 2)) { p("s", &mut out); i += 2; continue; }
                let between = prev.is_some_and(is_vowel) && next.is_some_and(|x| is_vowel(*x));
                p(if between { "z" } else { "s" }, &mut out);
            }
            'z' => p(if i + 1 == n { "s" } else { "z" }, &mut out),
            'x' => {
                // ex + vogal → z (exemplo); demais → ʃ.
                if i == 1 && w[0] == 'e' && next.is_some_and(|x| is_vowel(*x)) { p("z", &mut out); } else { p("ʃ", &mut out); }
            }
            't' => p(if i_sound_at(i + 1) { "tʃ" } else { "t" }, &mut out),
            'd' => p(if i_sound_at(i + 1) { "dʒ" } else { "d" }, &mut out),
            _ => {}
        }
        i += 1;
    }
    out
}

/// Frase inteira: palavras separadas por "_" e pausas por pontuação.
pub fn sentence(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split_whitespace() {
        let core: String = raw.chars().filter(|c| c.is_alphabetic() || *c == '-').collect();
        for part in core.split('-').filter(|p| !p.is_empty()) {
            if !out.is_empty() && out.last().map(|s: &String| s != ",").unwrap_or(false) && out.last().map(|s: &String| s != ".").unwrap_or(false) { out.push("_".into()); }
            out.extend(word(part));
        }
        if let Some(pc) = raw.chars().last().filter(|c| matches!(c, ',' | ';' | ':')) { let _ = pc; out.push(",".into()); }
        if let Some(pc) = raw.chars().last().filter(|c| matches!(c, '.' | '!' | '?')) { out.push(pc.to_string().replace('!', ".")); }
    }
    out
}
