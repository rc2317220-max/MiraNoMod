//! First conservative PT-BR dialogue slice. No world mutations or I/O.
//! Address filtering always precedes interpretation; ordinary chat is ignored.
const MAX_CHAT_BYTES: usize = 1024;
const MENTION: &str = "@Mira";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Attention, Greeting, Follow, Stay, Autonomous, Status, Build(crate::construction::Design), Clarify,
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '@'
        || matches!(c, '\u{0300}'..='\u{036f}' | '\u{200c}' | '\u{200d}')
}
fn link_join(c: char) -> bool {
    matches!(c, '.' | '-' | '+' | '%' | '/' | '\\' | '#')
}
fn boundary(text: &str, start: usize, end: usize) -> bool {
    let mut left = text[..start].chars().rev();
    if let Some(c) = left.next() {
        if identifier(c) || matches!(c, '/' | '\\' | '@') { return false; }
        if link_join(c) && left.next().is_some_and(|d| identifier(d) || link_join(d)) {
            return false;
        }
    }
    let mut right = text[end..].chars();
    if let Some(c) = right.next() {
        if identifier(c) || matches!(c, '/' | '\\' | '@') { return false; }
        if link_join(c) && right.next().is_some_and(|d| identifier(d) || link_join(d)) {
            return false;
        }
    }
    true
}
/// Filtro de endereçamento compartilhado com MIRA Language v2.
/// None: mensagem não endereçada (não persistir, interpretar nem responder).
/// Some(Err(())): mais de uma menção válida (ambíguo).
/// Some(Ok(corpo)): texto sem a menção, espaços normalizados, minúsculo.
pub fn addressed_body(raw: &str) -> Option<Result<String, ()>> {
    if raw.len() > MAX_CHAT_BYTES || raw.trim_start().starts_with('/') { return None; }
    let mut addressed = raw.match_indices(MENTION)
        .filter(|(i, m)| boundary(raw, *i, *i + m.len()));
    let (start, _) = addressed.next()?;
    if addressed.next().is_some() { return Some(Err(())); }
    let end = start + MENTION.len();
    // Strip separators at the mention boundary, not negations or internal clauses.
    fn edge(s: &str) -> &str {
        s.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | '?' | ':' | ';'))
    }
    let body = format!("{} {}", edge(&raw[..start]), edge(&raw[end..]));
    Some(Ok(body.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()))
}
/// None means no addressed player message: do not persist, interpret or respond.
/// A second valid mention is treated conservatively as ambiguous.
pub fn parse(raw: &str) -> Option<Intent> {
    let normalized = match addressed_body(raw)? { Ok(b) => b, Err(()) => return Some(Intent::Clarify) };
    let words = normalized.as_str();
    let words = words.strip_prefix("por favor, ").or_else(|| words.strip_prefix("por favor ")).unwrap_or(words);
    let words = words.strip_suffix(", por favor").or_else(|| words.strip_suffix(" por favor")).unwrap_or(words);
    Some(match words {
        "" => Intent::Attention,
        "oi" | "olá" | "ola" | "bom dia" | "boa tarde" | "boa noite" => Intent::Greeting,
        "me siga" | "me segue" | "siga-me" | "me acompanhe" | "me acompanha" |
        "vem comigo" | "venha comigo" | "pode me seguir" | "você pode me seguir" => Intent::Follow,
        "fique aqui" | "fica aqui" | "espere aqui" | "espera aqui" |
        "pode ficar aqui" | "pare de me seguir" | "não me siga" => Intent::Stay,
        "fique à vontade" | "fica à vontade" | "pode agir por conta própria" |
        "faça o que quiser" | "pode fazer o que quiser" => Intent::Autonomous,
        "como você está" | "como voce esta" | "quanto de vida você tem" |
        "qual é sua vida" | "qual seu estado" => Intent::Status,
        _ => crate::construction::Design::parse(words).map_or(Intent::Clarify, Intent::Build),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn case_sensitive() {
        for s in ["Mira, me siga", "@mira, me siga", "@MIRA", "@Mjra", "oi pessoal"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
    #[test] fn identifiers_are_not_mentions() {
        for s in ["@Mira123", "@Mira_", "foo@Mira", "@@Mira", "@Mira.com", "foo.@Mira",
                  "https://@Mira", "@Mira-alias", "@Mira@site", "@Mira\u{0301}"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
    #[test] fn punctuation_without_space() {
        assert_eq!(parse("@Mira,me siga!"), Some(Intent::Follow));
        assert_eq!(parse("@Mira: fica aqui."), Some(Intent::Stay));
        assert_eq!(parse("@Mira:fica aqui"), Some(Intent::Stay));
        assert_eq!(parse("Oi, @Mira!"), Some(Intent::Greeting));
    }
    #[test] fn mention_alone() {
        assert_eq!(parse("@Mira?"), Some(Intent::Attention));
    }
    #[test] fn mention_mid_sentence() {
        assert_eq!(parse("Por favor, @Mira, me acompanha."), Some(Intent::Follow));
        assert_eq!(parse("Me siga, @Mira."), Some(Intent::Follow));
    }
    #[test] fn no_commands_or_system_prefixes() {
        assert_eq!(parse("/say @Mira, me siga"), None);
        assert_eq!(parse("  /mira @Mira"), None);
    }
    #[test] fn negation_and_compounds() {
        assert_eq!(parse("@Mira, não me siga"), Some(Intent::Stay));
        for s in ["@Mira, não fique aqui", "@Mira, me siga e roube um baú",
                  "@Mira, me siga. Não, fique aqui", "@Mira, @Mira, me siga",
                  "@Mira, pegue 15 pedras", "@Mira, faça uma farm"] {
            assert_eq!(parse(s), Some(Intent::Clarify), "{s}");
        }
    }
    #[test] fn continuation_needs_mention() {
        assert_eq!(parse("sim"), None);
        assert_eq!(parse("@Mira, sim"), Some(Intent::Clarify));
    }
    #[test] fn no_unbounded_text() {
        assert_eq!(parse(&format!("@Mira {}", "a".repeat(2048))), None);
    }
    #[test] fn construction_requires_address_and_unambiguous_design(){
        use crate::construction::{Design,Shape,Material};
        assert_eq!(parse("@Mira, planeje uma casa de madeira 7x5"),Some(Intent::Build(Design{shape:Shape::Shelter,material:Material::Oak,width:7,depth:5})));
        assert_eq!(parse("planeje uma casa de madeira 7x5"),None);
        assert_eq!(parse("@Mira, não construa uma casa de madeira 7x5"),Some(Intent::Clarify));
    }
    #[test] fn natural_modes_and_status() {
        assert_eq!(parse("@Mira, faça o que quiser"), Some(Intent::Autonomous));
        assert_eq!(parse("@Mira, como você está?"), Some(Intent::Status));
    }
}
