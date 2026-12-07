//! Normalização e tokenização PT-BR: minúsculas, contrações, abreviações de
//! chat, dobra de acentos para consulta ao léxico e números por extenso.

/// Remove acentos para comparação (o texto original é preservado no token).
pub fn fold(s: &str) -> String {
    s.chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' | 'ë' => 'e', 'í' | 'î' | 'ì' | 'ï' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o', 'ú' | 'û' | 'ù' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c,
    }).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok { Word(String), Num(u32), Percent(u32), Punct(char) }

impl Tok {
    pub fn word(&self) -> Option<&str> { if let Tok::Word(w) = self { Some(w) } else { None } }
    pub fn is(&self, w: &str) -> bool { self.word() == Some(w) }
}

/// Abreviações e gírias de chat (já dobradas).
fn expand(w: &str) -> &[&str] {
    match w {
        "vc" | "voce" | "cê" | "ce" => &["voce"], "tb" | "tbm" => &["tambem"], "q" | "oq" => &["que"],
        "n" | "ñ" | "nao" => &["nao"], "pra" | "pa" => &["para"], "pro" => &["para", "o"],
        "pros" => &["para", "os"], "pras" => &["para", "as"], "ta" | "tá" => &["esta"], "to" | "tô" => &["estou"],
        "blz" => &["beleza"], "pfv" | "pf" | "pls" => &["por_favor"], "dps" => &["depois"], "msm" => &["mesmo"],
        "mto" | "mt" => &["muito"], "cade" => &["onde", "esta"], "aki" => &["aqui"], "la" => &["la"],
        "no" => &["em", "o"], "na" => &["em", "a"], "nos" => &["em", "os"], "nas" => &["em", "as"],
        "do" => &["de", "o"], "da" => &["de", "a"], "dos" => &["de", "os"], "das" => &["de", "as"],
        "num" => &["em", "um"], "numa" => &["em", "uma"], "dum" => &["de", "um"], "duma" => &["de", "uma"],
        "pelo" => &["por", "o"], "pela" => &["por", "a"], "neste" | "nesse" => &["em", "esse"],
        "nesta" | "nessa" => &["em", "essa"], "naquele" => &["em", "aquele"], "naquela" => &["em", "aquela"],
        "daquele" => &["de", "aquele"], "daquela" => &["de", "aquela"], "disso" => &["de", "isso"],
        "nisso" => &["em", "isso"], "daqui" => &["de", "aqui"], "dali" => &["de", "la"], "ali" | "lá" => &["la"],
        _ => &[],
    }
}

pub fn tokenize(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<Tok>| {
        if cur.is_empty() { return; }
        let w = fold(&cur.to_lowercase());
        cur.clear();
        if let Some(n) = w.strip_suffix('%').and_then(|d| d.parse::<u32>().ok()) { out.push(Tok::Percent(n)); return; }
        if w.bytes().all(|b| b.is_ascii_digit()) { if let Ok(n) = w.parse() { out.push(Tok::Num(n)); return; } }
        // "64x" / "x64" multiplicadores e "-me" enclíticos.
        let w = w.strip_suffix("-me").map(|b| { out.push(Tok::Word("me".into())); b.to_string() }).unwrap_or(w);
        let ex = expand(&w);
        if ex.is_empty() { out.push(Tok::Word(w)); } else { for e in ex { out.push(Tok::Word((*e).into())); } }
    };
    for c in s.chars() {
        if c.is_alphanumeric() || c == '%' || c == '-' || c == '_' { cur.push(c); }
        else {
            flush(&mut cur, &mut out);
            if matches!(c, ',' | '.' | ';' | '!' | '?' | ':') { out.push(Tok::Punct(c)); }
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn unit(w: &str) -> Option<u32> {
    Some(match w {
        "zero" => 0, "um" | "uma" => 1, "dois" | "duas" => 2, "tres" => 3, "quatro" => 4, "cinco" => 5, "seis" => 6,
        "sete" => 7, "oito" => 8, "nove" => 9, "dez" => 10, "onze" => 11, "doze" => 12, "treze" => 13,
        "catorze" | "quatorze" => 14, "quinze" => 15, "dezesseis" => 16, "dezessete" => 17, "dezoito" => 18,
        "dezenove" => 19, "vinte" => 20, "trinta" => 30, "quarenta" => 40, "cinquenta" => 50, "sessenta" => 60,
        "setenta" => 70, "oitenta" => 80, "noventa" => 90, "cem" | "cento" => 100, "duzentos" | "duzentas" => 200,
        "trezentos" | "trezentas" => 300, "quatrocentos" | "quatrocentas" => 400, "quinhentos" | "quinhentas" => 500,
        "seiscentos" | "seiscentas" => 600, "setecentos" | "setecentas" => 700, "oitocentos" | "oitocentas" => 800,
        "novecentos" | "novecentas" => 900,
        _ => return None,
    })
}

/// Lê um número por extenso ou em dígitos a partir de `i`. Devolve (valor, tokens consumidos).
pub fn number(t: &[Tok], i: usize) -> Option<(u32, usize)> {
    match t.get(i)? {
        Tok::Num(n) => return Some((*n, 1)),
        Tok::Word(w) if w == "mil" => {
            let (rest, used) = number_after_thousand(t, i + 1);
            return Some((1000 + rest, 1 + used));
        }
        Tok::Word(w) if unit(w).is_some() => {}
        _ => return None,
    }
    let mut total = 0u32;
    let mut j = i;
    let mut last_was_value = false;
    while let Some(tok) = t.get(j) {
        let w = match tok.word() { Some(w) => w, None => break };
        if let Some(v) = unit(w) {
            if last_was_value { break; }
            total += v; last_was_value = true; j += 1;
        } else if w == "e" && last_was_value && t.get(j + 1).and_then(|x| x.word()).and_then(unit).is_some() {
            last_was_value = false; j += 1;
        } else if w == "mil" && last_was_value {
            total = total.max(1) * 1000; j += 1;
            let (rest, used) = number_after_thousand(t, j);
            total += rest; j += used; break;
        } else { break; }
    }
    if j == i { None } else { Some((total, j - i)) }
}
fn number_after_thousand(t: &[Tok], j: usize) -> (u32, usize) {
    if t.get(j).is_some_and(|x| x.is("e")) {
        if let Some((v, n)) = number(t, j + 1) { return (v, n + 1); }
    }
    (0, 0)
}
