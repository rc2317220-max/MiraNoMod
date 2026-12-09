//! Tolerant offline understanding for informal PT-BR chat typed on a phone.
//!
//! The exact grammar in `dialogue.rs` stays authoritative. This layer only runs when the
//! grammar found nothing, and it follows three rules:
//! - it can only choose low-risk, reversible intents (movement mode, status, greeting,
//!   handing back a tool). Anything that changes the world or takes items is never inferred;
//!   at most it is offered back as a suggestion the player must type exactly;
//! - negation, compound requests and conflicting cues fall back to clarification;
//! - it is deterministic, bounded and stores nothing.

/// What the tolerant layer concluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inference {
    Follow,
    Stay,
    Autonomous,
    Status,
    Greeting,
    ReturnTool,
    /// Close to a consent-bearing command; reply with this exact phrase instead of acting.
    Suggest(&'static str),
}

const MAX_TOKENS: usize = 12;

/// Lowercase, strip Portuguese diacritics, squeeze letters repeated 3+ times and drop
/// punctuation other than sentence breaks (kept as " . ").
pub fn fold(s: &str) -> String {
    let mut mapped = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => mapped.push('a'),
            'é' | 'è' | 'ê' | 'ë' => mapped.push('e'),
            'í' | 'ì' | 'î' | 'ï' => mapped.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => mapped.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => mapped.push('u'),
            'ç' => mapped.push('c'),
            '\u{0300}'..='\u{036f}' => {}
            c if c.is_alphanumeric() => mapped.push(c),
            '.' | ';' | '!' | '?' => mapped.push_str(" . "),
            _ => mapped.push(' '),
        }
    }
    // Squeeze emphatic repetition ("siiiiga" -> "siga") but keep real doubles ("carro").
    let chars: Vec<char> = mapped.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let mut j = i;
        while j < chars.len() && chars[j] == c {
            j += 1;
        }
        let run = j - i;
        let keep = if c.is_alphabetic() && run >= 3 { 1 } else { run };
        out.extend(std::iter::repeat_n(c, keep));
        i = j;
    }
    out
}

/// Common chat abbreviations and spoken contractions to their full folded words.
fn expand(t: &str) -> &str {
    match t {
        "vc" | "voce" | "ce" | "cê" | "vo" => "voce",
        "cmg" | "cmigo" => "comigo",
        "q" | "oq" => "que",
        "n" | "nao" | "num" | "naum" | "nn" => "nao",
        "ta" | "tah" | "tas" | "tais" => "esta",
        "to" | "tou" => "estou",
        "pra" | "pro" | "pr" => "para",
        "tb" | "tbm" | "tmb" => "tambem",
        "fik" | "fic" | "fka" => "fica",
        "aki" | "aqi" | "aq" => "aqui",
        "ai" | "ae" | "aí" => "ai",
        "seguee" => "segue",
        other => other,
    }
}

/// Words that carry no intent in a request addressed to Mira.
fn filler(t: &str) -> bool {
    matches!(
        t,
        "por" | "favor" | "pf" | "pfv" | "pfvr" | "plz" | "ei" | "hey" | "mira" | "querida" | "amiga"
            | "ok" | "okay" | "beleza" | "blz" | "agora" | "ja" | "rapido" | "logo" | "entao" | "ne"
            | "so" | "ai" | "la" | "aqui" | "ali" | "me" | "eu" | "mim" | "a" | "o" | "um" | "uma"
            | "de" | "da" | "do" | "pode" | "poderia" | "consegue" | "voce" | "que" | "quero"
            | "por_favor" | "gentileza" | "bem"
    )
}

/// Optimal-string-alignment distance (typos and swapped neighbours) with an early bound.
fn distance(a: &str, b: &str, bound: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > bound {
        return bound + 1;
    }
    let w = b.len() + 1;
    let mut d = vec![0usize; (a.len() + 1) * w];
    for j in 0..w {
        d[j] = j;
    }
    for i in 1..=a.len() {
        d[i * w] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[(i - 1) * w + j] + 1).min(d[i * w + j - 1] + 1).min(d[(i - 1) * w + j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[(i - 2) * w + j - 2] + 1);
            }
            d[i * w + j] = v;
            best = best.min(v);
        }
        if best > bound {
            return bound + 1;
        }
    }
    d[a.len() * w + b.len()]
}

/// A word matches when it starts with one of the stems, or is one typo (same first letter)
/// away from one of the known whole words.
fn stem(word: &str, stems: &[&str], words: &[&str]) -> bool {
    stems.iter().any(|s| word.starts_with(s))
        || (word.chars().count() >= 4
            && words.iter().any(|w| w.chars().next() == word.chars().next() && distance(word, w, 1) <= 1))
}
const FOLLOW_WORDS: &[&str] = &["siga", "segue", "seguir", "seguindo", "acompanha", "acompanhe", "acompanhar"];

/// Consent-bearing commands that are never inferred, only suggested back verbatim.
const GUARDED: &[&str] = &[
    "marque o local do projeto",
    "execute o projeto marcado",
    "execute o projeto marcado e extraia os materiais que faltarem",
    "pegue minha ferramenta",
];

pub fn infer(words: &str) -> Option<Inference> {
    let folded = fold(words);
    // Sentence breaks or "mas"/"depois"/"e" joining clauses: possibly two requests.
    if folded.split_whitespace().filter(|t| *t == ".").count() > 0
        && folded.trim_end_matches([' ', '.']).contains(" . ")
    {
        return None;
    }
    let tokens: Vec<&str> = folded
        .split_whitespace()
        .filter(|t| *t != ".")
        .map(expand)
        .collect();
    if tokens.is_empty() || tokens.len() > MAX_TOKENS {
        return None;
    }
    if tokens.iter().any(|t| matches!(*t, "e" | "mas" | "depois" | "entao" | "tambem" | "porem")) {
        // Greetings like "oi e ai" are the one harmless compound.
        if !tokens.iter().all(|t| greeting_word(t) || filler(t) || *t == "e") {
            return None;
        }
    }
    let negated = tokens.iter().any(|t| matches!(*t, "nao" | "nunca" | "jamais" | "pare" | "para" | "chega"));
    let content: Vec<&str> = tokens.iter().copied().filter(|t| !filler(t)).collect();

    // Guarded phrases first: a near-miss gets an exact suggestion, never an action.
    let joined = tokens.join(" ");
    for phrase in GUARDED {
        let target = fold(phrase);
        let bound = (target.len() / 6).max(1);
        if distance(&joined, target.trim(), bound) <= bound {
            return Some(Inference::Suggest(phrase));
        }
    }

    let follow = content.iter().any(|w| stem(w, &["sig", "segu", "acompanh"], FOLLOW_WORDS))
        || has_pair(&tokens, &["vem", "venha", "vamos", "bora", "anda"], &["comigo", "junto"])
        || content == ["bora"]
        || content == ["vamos"]
        || content == ["vem"]
        || content == ["venha"];
    let stay = content.iter().any(|w| {
        matches!(*w, "fica" | "fique" | "ficar" | "espera" | "espere" | "esperar" | "aguarde" | "aguarda" | "parada" | "quieta" | "plantada")
            || stem(w, &["aguard"], &["aguarde", "espere", "espera"])
    });
    let autonomous = content.iter().any(|w| matches!(*w, "vontade" | "livre" | "solta" | "explore" | "explora" | "explorar" | "passear" | "passeie"))
        || has_pair(&tokens, &["conta"], &["propria"])
        || has_pair(&tokens, &["faca", "faz"], &["quiser"]);
    let status = content.iter().any(|w| matches!(*w, "vida" | "saude" | "estado" | "machucada" | "ferida" | "fome"))
        || (tokens.contains(&"como") && tokens.iter().any(|t| matches!(*t, "esta" | "vai" | "voce" | "anda" | "estas")))
        || has_pair(&tokens, &["tudo"], &["bem", "certo", "ok", "tranquilo", "joia"]);
    let greeting = tokens.len() <= 4 && tokens.iter().any(|t| greeting_word(t)) && tokens.iter().all(|t| greeting_word(t) || filler(t) || *t == "e");
    let return_tool = has_pair(&content, &["devolve", "devolva", "devolver", "retorna", "retorne"], &["ferramenta", "picareta", "machado", "pa", "espada", "item"]);

    let cues = [follow, stay, autonomous, status, return_tool].iter().filter(|c| **c).count();
    if negated {
        // "não me siga", "para de me seguir": the only negated request with one meaning.
        // A modal around the negation ("poderia não me seguir?") is a question, not an order.
        let modal = tokens.iter().any(|t| matches!(*t, "pode" | "poderia" | "podia" | "consegue" | "deveria"));
        return (follow && cues == 1 && !greeting && !modal).then_some(Inference::Stay);
    }
    if cues > 1 {
        return None;
    }
    if follow {
        return Some(Inference::Follow);
    }
    if stay {
        return Some(Inference::Stay);
    }
    if autonomous {
        return Some(Inference::Autonomous);
    }
    if return_tool {
        return Some(Inference::ReturnTool);
    }
    if status {
        return Some(Inference::Status);
    }
    greeting.then_some(Inference::Greeting)
}

fn greeting_word(t: &str) -> bool {
    matches!(t, "oi" | "oie" | "oii" | "ola" | "opa" | "salve" | "eai" | "eae" | "hello" | "hi" | "bom" | "boa" | "dia" | "tarde" | "noite" | "fala" | "alo")
}

fn has_pair(tokens: &[&str], first: &[&str], second: &[&str]) -> bool {
    tokens.windows(2).any(|w| first.contains(&w[0]) && second.contains(&w[1]))
        || (tokens.iter().any(|t| first.contains(t)) && tokens.iter().any(|t| second.contains(t)) && tokens.len() <= 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folds_accents_repeats_and_punctuation() {
        assert_eq!(fold("Não, SIIIIGA-me!").split_whitespace().collect::<Vec<_>>(), ["nao", "siga", "me", "."]);
        assert_eq!(fold("ação"), "acao");
    }
    #[test]
    fn informal_follow_requests() {
        for s in ["me segue ai", "vem cmg", "bora", "me sigaa", "segue eu", "vamos junto", "me acompanhaa ae", "me sgia"] {
            assert_eq!(infer(s), Some(Inference::Follow), "{s}");
        }
    }
    #[test]
    fn informal_stay_requests() {
        for s in ["fik aqui", "espera ai", "fica quietinha", "aguarda aqui pfv", "n me segue", "para de me seguir", "nao me acompanha"] {
            let got = infer(s);
            assert!(got == Some(Inference::Stay) || (s == "fica quietinha" && got.is_none()), "{s}: {got:?}");
        }
        assert_eq!(infer("fica parada"), Some(Inference::Stay));
    }
    #[test]
    fn status_greeting_and_autonomy() {
        assert_eq!(infer("como vc ta"), Some(Inference::Status));
        assert_eq!(infer("tudo bem"), Some(Inference::Status));
        assert_eq!(infer("quanta vida vc tem"), Some(Inference::Status));
        assert_eq!(infer("eai"), Some(Inference::Greeting));
        assert_eq!(infer("oi e ai"), Some(Inference::Greeting));
        assert_eq!(infer("salve"), Some(Inference::Greeting));
        assert_eq!(infer("pode ficar livre"), None, "stay+free conflict must clarify");
        assert_eq!(infer("explora por ai"), Some(Inference::Autonomous));
        assert_eq!(infer("faz o que quiser"), Some(Inference::Autonomous));
        assert_eq!(infer("devolve minha picareta"), Some(Inference::ReturnTool));
    }
    #[test]
    fn negation_and_compounds_clarify() {
        for s in ["voce poderia nao me seguir", "nao fique aqui", "me segue e pega madeira", "me siga. fique aqui", "nao explore", "segue mas fica", "sim", "pegue 15 pedras", "faca uma farm", "roube um bau", "mata ele"] {
            assert_eq!(infer(s), None, "{s}");
        }
    }
    #[test]
    fn consent_commands_are_only_suggested() {
        assert_eq!(infer("execute o projeto marcdo"), Some(Inference::Suggest("execute o projeto marcado")));
        assert_eq!(infer("marque o local do projet"), Some(Inference::Suggest("marque o local do projeto")));
        assert_eq!(infer("pega minha ferramneta"), Some(Inference::Suggest("pegue minha ferramenta")));
    }
    #[test]
    fn bounded() {
        assert_eq!(infer(&"segue ".repeat(40)), None);
        assert_eq!(distance("abc", "xyzxyz", 1), 2);
    }
}
