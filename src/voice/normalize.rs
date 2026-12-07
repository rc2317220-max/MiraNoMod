//! Normalização de texto PT-BR para fala: números por extenso, coordenadas,
//! sinais, porcentagens, abreviações e remoção do que não se fala.

const UNITS: [&str; 20] = ["zero", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez", "onze",
    "doze", "treze", "catorze", "quinze", "dezesseis", "dezessete", "dezoito", "dezenove"];
const TENS: [&str; 10] = ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
const HUNDREDS: [&str; 10] = ["", "cento", "duzentos", "trezentos", "quatrocentos", "quinhentos", "seiscentos", "setecentos", "oitocentos", "novecentos"];

fn below_thousand(n: u32) -> String {
    debug_assert!(n < 1000);
    if n == 100 { return "cem".into(); }
    let (h, r) = (n / 100, n % 100);
    let rest = if r < 20 { if r == 0 { String::new() } else { UNITS[r as usize].into() } } else {
        let (t, u) = (r / 10, r % 10);
        if u == 0 { TENS[t as usize].into() } else { format!("{} e {}", TENS[t as usize], UNITS[u as usize]) }
    };
    match (h, rest.is_empty()) { (0, _) => rest, (_, true) => HUNDREDS[h as usize].into(), _ => format!("{} e {}", HUNDREDS[h as usize], rest) }
}

/// Cardinal por extenso (pt-BR), com sinal.
pub fn spell(n: i64) -> String {
    if n < 0 { return format!("menos {}", spell(-n)); }
    let n = n as u64;
    if n == 0 { return "zero".into(); }
    if n >= 1_000_000_000_000 { return n.to_string().chars().map(|c| UNITS[c.to_digit(10).unwrap() as usize]).collect::<Vec<_>>().join(" "); }
    let groups = [(1_000_000_000u64, "bilhão", "bilhões"), (1_000_000, "milhão", "milhões"), (1000, "mil", "mil")];
    let mut parts: Vec<String> = Vec::new();
    let mut rest = n;
    for (scale, one, many) in groups {
        let g = rest / scale; rest %= scale;
        if g == 0 { continue; }
        if scale == 1000 && g == 1 { parts.push("mil".into()); }
        else { parts.push(format!("{} {}", below_thousand(g as u32), if g == 1 { one } else { many })); }
    }
    if rest > 0 { parts.push(below_thousand(rest as u32)); }
    // "e" antes do último grupo quando ele é < 100 ou centena redonda.
    if parts.len() > 1 {
        let last = rest;
        let joiner = last > 0 && (last < 100 || last % 100 == 0);
        let tail = parts.pop().unwrap();
        let head = parts.join(" ");
        return if joiner { format!("{head} e {tail}") } else if last == 0 { format!("{head} {tail}") } else { format!("{head} {tail}") };
    }
    parts.pop().unwrap()
}

fn spell_token(tok: &str) -> Option<String> {
    let (neg, digits) = match tok.strip_prefix('-') { Some(d) => (true, d), None => (false, tok) };
    if digits.is_empty() { return None; }
    // Decimal com vírgula ou ponto: "1,5" → "um vírgula cinco".
    if let Some((a, b)) = digits.split_once([',', '.']) {
        if !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) && b.len() <= 3 {
            let a: i64 = a.parse().ok()?;
            let frac = if b.starts_with('0') { b.chars().map(|c| UNITS[c.to_digit(10).unwrap() as usize]).collect::<Vec<_>>().join(" ") } else { spell(b.parse().ok()?) };
            return Some(format!("{}{} vírgula {}", if neg { "menos " } else { "" }, spell(a), frac));
        }
    }
    if !digits.bytes().all(|c| c.is_ascii_digit()) || digits.len() > 15 { return None; }
    let v: i64 = digits.parse().ok()?;
    Some(spell(if neg { -v } else { v }))
}

/// Normaliza uma frase para o motor de voz.
pub fn normalize(text: &str) -> String {
    let mut s = text.replace("@Mira", "Mira");
    for (a, b) in [("km/h", " quilômetros por hora"), ("%", " por cento"), ("&", " e "), ("+", " mais "), ("=", " igual a "),
        ("x:", "xis "), ("y:", "ípsilon "), ("z:", "zê "), ("vc", "você"), ("pfv", "por favor"), ("tb", "também")] {
        s = s.replace(a, b);
    }
    let mut out: Vec<String> = Vec::new();
    for raw in s.split_whitespace() {
        // Separa pontuação final para preservar a prosódia.
        let trail: String = raw.chars().rev().take_while(|c| matches!(c, ',' | '.' | '!' | '?' | ';' | ':' | ')')).collect::<Vec<_>>().into_iter().rev().collect();
        let core = raw[..raw.len() - trail.len()].trim_start_matches('(');
        // Coordenadas "120/64/-30" ou "(120, 64, -30)".
        if core.contains('/') && core.split('/').all(|p| spell_token(p).is_some()) {
            let p: Vec<String> = core.split('/').filter_map(spell_token).collect();
            out.push(p.join(", ")); out.push(trail); continue;
        }
        let w = match core {
            "x" => "xis".into(), "y" => "ípsilon".into(), "z" => "zê".into(),
            "Dr." | "dr." => "doutor".into(), "Sr." => "senhor".into(), "Sra." => "senhora".into(),
            _ => {
                // "64x" → "sessenta e quatro vezes"; "3ª" → ordinal simples.
                if let Some(n) = core.strip_suffix('x').and_then(spell_token) { format!("{n} vezes") }
                else if let Some(n) = spell_token(core) { n }
                else { core.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '\'')).collect() }
            }
        };
        if !w.is_empty() { out.push(w); }
        if !trail.is_empty() { out.push(trail); }
    }
    let mut r = String::new();
    for w in out.into_iter().filter(|w| !w.is_empty()) {
        let punct = w.chars().all(|c| matches!(c, ',' | '.' | '!' | '?' | ';' | ':' | ')'));
        if !r.is_empty() && !punct { r.push(' '); }
        r.push_str(&w);
    }
    r
}
