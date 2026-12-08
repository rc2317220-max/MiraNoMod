//! Long-term spatial memory for named places/landmarks (MEM-01 / MEM-02).
//! Distinguishes Mira's confirmed observations from unverified player claims,
//! enforces per-place access control, and protects disk persistence with checksums and backups.

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub type Cell = [i32; 3];

pub const MAX_PLACES: usize = 128;
pub const MAX_BYTES: u64 = 64 * 1024;
const MAX_NAME_BYTES: usize = 48;
const MAX_DESC_BYTES: usize = 96;
const HEADER_PREFIX: &str = "MIRA-PLACES-V1 ";
const CHK_PREFIX: &str = "#CHK ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Observed,
    PlayerClaim,
}

impl Origin {
    fn code(self) -> &'static str {
        match self {
            Self::Observed => "obs",
            Self::PlayerClaim => "claim",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "obs" => Some(Self::Observed),
            "claim" => Some(Self::PlayerClaim),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "observação confirmada",
            Self::PlayerClaim => "relato de jogador (ainda não conferido)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Confirmed,
    Unverified,
    Stale,
}

impl Confidence {
    fn code(self) -> &'static str {
        match self {
            Self::Confirmed => "conf",
            Self::Unverified => "unv",
            Self::Stale => "stale",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "conf" => Some(Self::Confirmed),
            "unv" => Some(Self::Unverified),
            "stale" => Some(Self::Stale),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmado",
            Self::Unverified => "não verificado",
            Self::Stale => "desatualizado",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Private,
    Shared,
}

impl Access {
    fn code(self) -> &'static str {
        match self {
            Self::Private => "priv",
            Self::Shared => "shared",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "priv" => Some(Self::Private),
            "shared" => Some(Self::Shared),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Private => "privado",
            Self::Shared => "compartilhado",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub key: String,
    pub name: String,
    pub dim: String,
    pub pos: Cell,
    pub origin: Origin,
    pub author: u128,
    pub world_time: u64,
    pub observed_at: u64,
    pub confidence: Confidence,
    pub access: Access,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RememberOutcome {
    Saved,
    Updated,
    Conflict(Place),
    Invalid,
    Full,
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MutateError {
    NotFound,
    Denied,
    InvalidName,
    DuplicateTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceMemory {
    owner: u128,
    places: BTreeMap<String, Place>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid Mira landmark memory")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn valid_dim(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 96
        && d.split_once(':')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains(':'))
        && d.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b':' | b'_' | b'-' | b'.' | b'/'))
}

fn valid_cell(p: Cell) -> bool {
    p[0].unsigned_abs() <= 30_000_000
        && p[2].unsigned_abs() <= 30_000_000
        && p[1].unsigned_abs() <= 4096
}

fn sanitize_text(raw: &str, max_bytes: usize) -> Option<String> {
    if raw.chars().any(|c| c.is_control() || c == '\t') {
        return None;
    }
    let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() || clean.len() > max_bytes {
        return None;
    }
    Some(clean)
}

pub fn normalize_name(raw: &str) -> Option<(String, String)> {
    let display = sanitize_text(raw, MAX_NAME_BYTES)?;
    let key = display.to_lowercase();
    if key.split_whitespace().count() > 5 {
        return None;
    }
    if !key
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return None;
    }
    Some((key, display))
}

fn sanitize_description(raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        return Some(String::new());
    }
    sanitize_text(raw, MAX_DESC_BYTES)
}

impl PlaceMemory {
    pub fn new(owner: u128) -> io::Result<Self> {
        if owner == 0 {
            return Err(invalid());
        }
        Ok(Self {
            owner,
            places: BTreeMap::new(),
        })
    }

    pub fn owner(&self) -> u128 {
        self.owner
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    fn can_read(&self, place: &Place, requester: u128) -> bool {
        requester != 0
            && (requester == self.owner
                || requester == place.author
                || place.access == Access::Shared)
    }

    fn can_modify(&self, place: &Place, requester: u128) -> bool {
        requester != 0 && (requester == self.owner || requester == place.author)
    }

    pub fn remember(
        &mut self,
        raw_name: &str,
        dim: &str,
        pos: Cell,
        origin: Origin,
        author: u128,
        world_time: u64,
        observed_at: u64,
        access: Access,
        description: &str,
        overwrite: bool,
    ) -> RememberOutcome {
        let Some((key, name)) = normalize_name(raw_name) else {
            return RememberOutcome::Invalid;
        };
        if author == 0 || !valid_dim(dim) || !valid_cell(pos) {
            return RememberOutcome::Invalid;
        }
        let Some(desc) = sanitize_description(description) else {
            return RememberOutcome::Invalid;
        };
        let confidence = match origin {
            Origin::Observed => Confidence::Confirmed,
            Origin::PlayerClaim => Confidence::Unverified,
        };
        if let Some(existing) = self.places.get(&key) {
            if !self.can_modify(existing, author) {
                return RememberOutcome::Denied;
            }
            if !overwrite {
                return RememberOutcome::Conflict(existing.clone());
            }
            self.places.insert(
                key.clone(),
                Place {
                    key,
                    name,
                    dim: dim.to_owned(),
                    pos,
                    origin,
                    author,
                    world_time,
                    observed_at,
                    confidence,
                    access,
                    description: desc,
                },
            );
            return RememberOutcome::Updated;
        }
        if self.places.len() >= MAX_PLACES {
            return RememberOutcome::Full;
        }
        self.places.insert(
            key.clone(),
            Place {
                key,
                name,
                dim: dim.to_owned(),
                pos,
                origin,
                author,
                world_time,
                observed_at,
                confidence,
                access,
                description: desc,
            },
        );
        RememberOutcome::Saved
    }

    pub fn get(&self, raw_name: &str, requester: u128) -> Option<&Place> {
        let (key, _) = normalize_name(raw_name)?;
        if let Some(p) = self.places.get(&key).filter(|p| self.can_read(p, requester)) {
            return Some(p);
        }
        for prefix in ["nossa ", "nosso ", "a ", "o "] {
            if let Some(stripped) = key.strip_prefix(prefix) {
                if let Some(p) = self.places.get(stripped).filter(|p| self.can_read(p, requester)) {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn list(&self, requester: u128) -> Vec<&Place> {
        self.places
            .values()
            .filter(|p| self.can_read(p, requester))
            .collect()
    }

    pub fn rename(&mut self, old_raw: &str, new_raw: &str, requester: u128) -> Result<(), MutateError> {
        let Some((old_key, _)) = normalize_name(old_raw) else {
            return Err(MutateError::InvalidName);
        };
        let Some((new_key, new_name)) = normalize_name(new_raw) else {
            return Err(MutateError::InvalidName);
        };
        let Some(existing) = self.places.get(&old_key) else {
            return Err(MutateError::NotFound);
        };
        if !self.can_modify(existing, requester) {
            return Err(MutateError::Denied);
        }
        if new_key != old_key && self.places.contains_key(&new_key) {
            return Err(MutateError::DuplicateTarget);
        }
        let mut moved = self.places.remove(&old_key).ok_or(MutateError::NotFound)?;
        moved.key = new_key.clone();
        moved.name = new_name;
        self.places.insert(new_key, moved);
        Ok(())
    }

    pub fn forget(&mut self, raw_name: &str, requester: u128) -> Result<Place, MutateError> {
        let Some((key, _)) = normalize_name(raw_name) else {
            return Err(MutateError::InvalidName);
        };
        let Some(existing) = self.places.get(&key) else {
            return Err(MutateError::NotFound);
        };
        if !self.can_modify(existing, requester) {
            return Err(MutateError::Denied);
        }
        Ok(self.places.remove(&key).unwrap())
    }

    pub fn set_access(
        &mut self,
        raw_name: &str,
        access: Access,
        requester: u128,
    ) -> Result<(), MutateError> {
        let Some((key, _)) = normalize_name(raw_name) else {
            return Err(MutateError::InvalidName);
        };
        let Some(existing) = self.places.get(&key) else {
            return Err(MutateError::NotFound);
        };
        if !self.can_modify(existing, requester) {
            return Err(MutateError::Denied);
        }
        if let Some(p) = self.places.get_mut(&key) {
            p.access = access;
        }
        Ok(())
    }

    pub fn confirm_observed(&mut self, raw_name: &str, requester: u128, observed_at: u64) -> Result<(), MutateError> {
        let Some((key, _)) = normalize_name(raw_name) else {
            return Err(MutateError::InvalidName);
        };
        let Some(existing) = self.places.get(&key) else {
            return Err(MutateError::NotFound);
        };
        if !self.can_modify(existing, requester) {
            return Err(MutateError::Denied);
        }
        if let Some(p) = self.places.get_mut(&key) {
            p.origin = Origin::Observed;
            p.confidence = Confidence::Confirmed;
            p.observed_at = observed_at;
        }
        Ok(())
    }

    pub fn mark_stale(&mut self, raw_name: &str, requester: u128) -> Result<(), MutateError> {
        let Some((key, _)) = normalize_name(raw_name) else {
            return Err(MutateError::InvalidName);
        };
        let Some(existing) = self.places.get(&key) else {
            return Err(MutateError::NotFound);
        };
        if !self.can_modify(existing, requester) {
            return Err(MutateError::Denied);
        }
        if let Some(p) = self.places.get_mut(&key) {
            p.confidence = Confidence::Stale;
        }
        Ok(())
    }

    pub fn encode(&self) -> String {
        let mut body = format!("{HEADER_PREFIX}{:032x}\n", self.owner);
        for p in self.places.values() {
            body.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:032x}\t{}\t{}\t{}\t{}\t{}\n",
                p.key,
                p.name,
                p.dim,
                p.pos[0],
                p.pos[1],
                p.pos[2],
                p.origin.code(),
                p.author,
                p.world_time,
                p.observed_at,
                p.confidence.code(),
                p.access.code(),
                p.description
            ));
        }
        let chk = fnv1a_64(body.as_bytes());
        body.push_str(&format!("{CHK_PREFIX}{chk:016x}\n"));
        body
    }

    pub fn decode(text: &str, owner: u128) -> io::Result<Self> {
        if !text.ends_with('\n') {
            return Err(invalid());
        }
        let without_trailing = &text[..text.len() - 1];
        let (body_with_nl, chk_line) = match without_trailing.rsplit_once('\n') {
            Some((head, tail)) => (format!("{head}\n"), tail),
            None => return Err(invalid()),
        };
        let chk_hex = chk_line.strip_prefix(CHK_PREFIX).ok_or_else(invalid)?;
        if chk_hex.len() != 16 || !chk_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let declared_chk = u64::from_str_radix(chk_hex, 16).map_err(|_| invalid())?;
        if fnv1a_64(body_with_nl.as_bytes()) != declared_chk {
            return Err(invalid());
        }

        let mut mem = Self::new(owner)?;
        let mut lines = body_with_nl.lines();
        let expected_header = format!("{HEADER_PREFIX}{owner:032x}");
        if lines.next() != Some(expected_header.as_str()) {
            return Err(invalid());
        }
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            let [raw_key, raw_name, dim, xs, ys, zs, orig, auth, wt, obs, conf, acc, desc] =
                fields.as_slice()
            else {
                return Err(invalid());
            };
            let (key, _) = normalize_name(raw_key).ok_or_else(invalid)?;
            if key.as_str() != *raw_key {
                return Err(invalid());
            }
            let (nk, name) = normalize_name(raw_name).ok_or_else(invalid)?;
            if nk != key || !valid_dim(dim) {
                return Err(invalid());
            }
            let pos = [
                xs.parse().map_err(|_| invalid())?,
                ys.parse().map_err(|_| invalid())?,
                zs.parse().map_err(|_| invalid())?,
            ];
            if !valid_cell(pos) {
                return Err(invalid());
            }
            let origin = Origin::parse(orig).ok_or_else(invalid)?;
            if auth.len() != 32 || !auth.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid());
            }
            let author = u128::from_str_radix(auth, 16).ok().filter(|&v| v != 0).ok_or_else(invalid)?;
            let world_time = wt.parse().map_err(|_| invalid())?;
            let observed_at = obs.parse().map_err(|_| invalid())?;
            let confidence = Confidence::parse(conf).ok_or_else(invalid)?;
            let access = Access::parse(acc).ok_or_else(invalid)?;
            let description = sanitize_description(desc).ok_or_else(invalid)?;
            if mem.places.len() >= MAX_PLACES {
                return Err(invalid());
            }
            let place = Place {
                key: key.clone(),
                name,
                dim: (*dim).to_owned(),
                pos,
                origin,
                author,
                world_time,
                observed_at,
                confidence,
                access,
                description,
            };
            if mem.places.insert(key, place).is_some() {
                return Err(invalid());
            }
        }
        Ok(mem)
    }

    fn path(world: &Path) -> PathBuf {
        world.join("sunrise-mod-data/mira/memory/places.v1")
    }

    fn backup_path(world: &Path) -> PathBuf {
        world.join("sunrise-mod-data/mira/memory/places.v1.bak")
    }

    fn load_file(path: &Path, owner: u128) -> io::Result<Option<Self>> {
        let f = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut buf = Vec::new();
        f.take(MAX_BYTES + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > MAX_BYTES {
            return Err(invalid());
        }
        let text = std::str::from_utf8(&buf).map_err(|_| invalid())?;
        Self::decode(text, owner).map(Some)
    }

    pub fn load(world: &Path, owner: u128) -> io::Result<Self> {
        match Self::load_file(&Self::path(world), owner)? {
            Some(m) => Ok(m),
            None => Self::new(owner),
        }
    }

    /// Loads primary storage, or falls back to the verified backup read-only
    /// without overwriting a corrupt primary file.
    pub fn load_with_backup(world: &Path, owner: u128) -> io::Result<(Self, bool)> {
        match Self::load_file(&Self::path(world), owner) {
            Ok(Some(m)) => Ok((m, false)),
            Ok(None) => match Self::load_file(&Self::backup_path(world), owner)? {
                Some(bak) => Ok((bak, true)),
                None => Ok((Self::new(owner)?, false)),
            },
            Err(err) => match Self::load_file(&Self::backup_path(world), owner) {
                Ok(Some(bak)) => Ok((bak, true)),
                _ => Err(err),
            },
        }
    }

    fn atomic_write(dest: &Path, temp_name: &str, bytes: &[u8]) -> io::Result<()> {
        let dir = dest.parent().ok_or_else(invalid)?;
        fs::create_dir_all(dir)?;
        let temp = dir.join(temp_name);
        let mut f = OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, dest)?;
        File::open(dir)?.sync_all()
    }

    /// Refuses to overwrite a corrupt or mismatched primary file.
    pub fn save(&self, world: &Path) -> io::Result<()> {
        let dest = Self::path(world);
        if let Some(existing) = Self::load_file(&dest, self.owner)? {
            let bak_bytes = existing.encode();
            if bak_bytes.len() as u64 <= MAX_BYTES {
                Self::atomic_write(&Self::backup_path(world), "places.v1.bak.pending", bak_bytes.as_bytes())?;
            }
        }
        let bytes = self.encode();
        if bytes.len() as u64 > MAX_BYTES {
            return Err(invalid());
        }
        Self::atomic_write(&dest, "places.v1.pending", bytes.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Remember { name: String, overwrite: bool },
    Recall(String),
    List,
    Rename { old: String, new: String },
    Forget(String),
    SetAccess { name: String, access: Access },
}

fn has_forbidden_clause(s: &str) -> bool {
    s.contains(';')
        || s.starts_with("não ")
        || s.starts_with("nao ")
        || s.contains(" e ")
            && ["roube", "ataque", "destrua", "minere", "siga", "mate", "quebre", "jogue"]
                .iter()
                .any(|v| s.contains(v))
}

fn clean_place_fragment(s: &str) -> Option<String> {
    let trimmed = s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '?' | '!' | '.' | ',' | '"' | '\''));
    let (_, display) = normalize_name(trimmed)?;
    Some(display)
}

fn strip_pt_article_prep(s: &str) -> &str {
    for p in ["da ", "do ", "de ", "a ", "o "] {
        if let Some(rest) = s.strip_prefix(p) {
            return rest;
        }
    }
    s
}

pub fn parse(s: &str) -> Option<Request> {
    if has_forbidden_clause(s) {
        return None;
    }
    if matches!(
        s,
        "liste os lugares salvos"
            | "liste os lugares"
            | "quais lugares você lembra"
            | "quais lugares voce lembra"
            | "mostre os lugares salvos"
            | "quais lugares estão salvos"
            | "quais lugares estao salvos"
    ) {
        return Some(Request::List);
    }
    for prefix in [
        "lembre desse lugar como ",
        "lembre deste lugar como ",
        "salve esse lugar como ",
        "salve este lugar como ",
        "registre esse lugar como ",
        "registre este lugar como ",
        "marque esse lugar como ",
        "marque este lugar como ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let name = clean_place_fragment(rest)?;
            return Some(Request::Remember { name, overwrite: false });
        }
    }
    for prefix in ["atualize o lugar ", "corrija o lugar "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            for suffix in [" para cá", " para ca", " aqui"] {
                if let Some(raw) = rest.strip_suffix(suffix) {
                    let name = clean_place_fragment(raw)?;
                    return Some(Request::Remember { name, overwrite: true });
                }
            }
        }
    }
    for prefix in [
        "quais as coordenadas ",
        "quais são as coordenadas ",
        "quais sao as coordenadas ",
        "qual a coordenada ",
        "qual é a coordenada ",
        "qual e a coordenada ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let target = strip_pt_article_prep(rest);
            let name = clean_place_fragment(target)?;
            return Some(Request::Recall(name));
        }
    }
    for prefix in ["onde fica ", "onde está ", "onde esta "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let target = strip_pt_article_prep(rest);
            let name = clean_place_fragment(target)?;
            return Some(Request::Recall(name));
        }
    }
    if let Some(rest) = s.strip_prefix("renomeie o lugar ") {
        if let Some((old_raw, new_raw)) = rest.split_once(" para ") {
            let old = clean_place_fragment(old_raw)?;
            let new = clean_place_fragment(new_raw)?;
            return Some(Request::Rename { old, new });
        }
    }
    for prefix in ["esqueça o lugar ", "esqueca o lugar ", "apague o lugar ", "remova o lugar "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let name = clean_place_fragment(rest)?;
            return Some(Request::Forget(name));
        }
    }
    if let Some(rest) = s.strip_prefix("torne o lugar ") {
        if let Some(raw) = rest.strip_suffix(" privado") {
            let name = clean_place_fragment(raw)?;
            return Some(Request::SetAccess { name, access: Access::Private });
        }
        if let Some(raw) = rest.strip_suffix(" compartilhado") {
            let name = clean_place_fragment(raw)?;
            return Some(Request::SetAccess { name, access: Access::Shared });
        }
    }
    if let Some(rest) = s.strip_prefix("compartilhe o lugar ") {
        let name = clean_place_fragment(rest)?;
        return Some(Request::SetAccess { name, access: Access::Shared });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    const OW: u128 = 7;
    const OTHER: u128 = 99;
    const D: &str = "minecraft:overworld";
    const N: &str = "minecraft:the_nether";

    struct TempWorld(PathBuf);
    impl TempWorld {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "mira-places-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempWorld {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn remember_recall_and_conflict_require_explicit_overwrite() {
        let mut m = PlaceMemory::new(OW).unwrap();
        assert_eq!(
            m.remember("Portal Arruinado", D, [120, 64, -40], Origin::PlayerClaim, OW, 1000, 50, Access::Shared, "", false),
            RememberOutcome::Saved
        );
        let p = m.get("portal arruinado", OW).unwrap();
        assert_eq!(p.pos, [120, 64, -40]);
        assert_eq!(p.origin, Origin::PlayerClaim);
        assert_eq!(p.confidence, Confidence::Unverified);
        assert!(matches!(
            m.remember("portal arruinado", D, [0, 70, 0], Origin::PlayerClaim, OW, 2000, 60, Access::Shared, "", false),
            RememberOutcome::Conflict(_)
        ));
        assert_eq!(
            m.remember("portal arruinado", D, [0, 70, 0], Origin::Observed, OW, 2000, 60, Access::Shared, "", true),
            RememberOutcome::Updated
        );
        let p = m.get("portal arruinado", OW).unwrap();
        assert_eq!(p.pos, [0, 70, 0]);
        assert_eq!(p.confidence, Confidence::Confirmed);
    }

    #[test]
    fn lookup_resolves_possessive_nossa_base() {
        let mut m = PlaceMemory::new(OW).unwrap();
        assert_eq!(
            m.remember("base", D, [10, 65, 20], Origin::Observed, OW, 100, 10, Access::Shared, "", false),
            RememberOutcome::Saved
        );
        assert_eq!(m.get("nossa base", OW).unwrap().pos, [10, 65, 20]);
        assert_eq!(m.get("a base", OW).unwrap().pos, [10, 65, 20]);
    }

    #[test]
    fn access_control_protects_private_places_and_mutations() {
        let mut m = PlaceMemory::new(OW).unwrap();
        assert_eq!(
            m.remember("cofre secreto", D, [5, 64, 5], Origin::PlayerClaim, OW, 10, 1, Access::Private, "", false),
            RememberOutcome::Saved
        );
        assert!(m.get("cofre secreto", OTHER).is_none());
        assert_eq!(m.list(OTHER).len(), 0);
        assert_eq!(m.rename("cofre secreto", "meu cofre", OTHER), Err(MutateError::Denied));
        assert_eq!(m.forget("cofre secreto", OTHER), Err(MutateError::Denied));
        assert_eq!(m.set_access("cofre secreto", Access::Shared, OTHER), Err(MutateError::Denied));
        assert_eq!(m.set_access("cofre secreto", Access::Shared, OW), Ok(()));
        assert!(m.get("cofre secreto", OTHER).is_some());
        assert_eq!(m.forget("cofre secreto", OTHER), Err(MutateError::Denied));
    }

    #[test]
    fn rename_forget_and_confirm_observed() {
        let mut m = PlaceMemory::new(OW).unwrap();
        m.remember("vila", D, [200, 70, 300], Origin::PlayerClaim, OTHER, 500, 10, Access::Shared, "perto do rio", false);
        assert_eq!(m.confirm_observed("vila", OTHER, 200), Ok(()));
        assert_eq!(m.get("vila", OW).unwrap().confidence, Confidence::Confirmed);
        assert_eq!(m.rename("vila", "vila do rio", OW), Ok(()));
        assert!(m.get("vila", OW).is_none());
        assert_eq!(m.get("vila do rio", OW).unwrap().pos, [200, 70, 300]);
        assert!(m.forget("vila do rio", OW).is_ok());
        assert!(m.is_empty());
    }

    #[test]
    fn encode_decode_roundtrip_and_checksum_tamper_detection() {
        let mut m = PlaceMemory::new(OW).unwrap();
        m.remember("base", D, [1, 64, -2], Origin::Observed, OW, 10, 5, Access::Shared, "casa inicial", false);
        m.remember("fortaleza", N, [-50, 50, 80], Origin::PlayerClaim, OTHER, 20, 9, Access::Private, "", false);
        let encoded = m.encode();
        assert_eq!(PlaceMemory::decode(&encoded, OW).unwrap(), m);
        assert!(PlaceMemory::decode(&encoded, OTHER).is_err());
        let tampered = encoded.replace("casa inicial", "casa falsaaa");
        assert!(PlaceMemory::decode(&tampered, OW).is_err());
        assert!(PlaceMemory::decode(&encoded[..encoded.len() - 1], OW).is_err());
    }

    #[test]
    fn persistence_backup_recovery_and_corrupt_protection() {
        let w = TempWorld::new();
        let mut m = PlaceMemory::new(OW).unwrap();
        m.remember("base", D, [10, 64, 10], Origin::Observed, OW, 100, 1, Access::Shared, "", false);
        m.save(&w.0).unwrap();
        m.remember("mina", D, [40, 20, -10], Origin::PlayerClaim, OW, 200, 2, Access::Shared, "", false);
        m.save(&w.0).unwrap();

        let (loaded, used_bak) = PlaceMemory::load_with_backup(&w.0, OW).unwrap();
        assert!(!used_bak);
        assert_eq!(loaded, m);

        // Corrupt primary file: primary load fails, save refuses to overwrite,
        // and load_with_backup falls back to previous valid snapshot without erasing primary.
        fs::write(PlaceMemory::path(&w.0), b"corrupt-data").unwrap();
        assert!(PlaceMemory::load(&w.0, OW).is_err());
        assert!(m.save(&w.0).is_err());
        assert_eq!(fs::read(PlaceMemory::path(&w.0)).unwrap(), b"corrupt-data");
        let (bak, used_bak) = PlaceMemory::load_with_backup(&w.0, OW).unwrap();
        assert!(used_bak);
        assert!(bak.get("base", OW).is_some());
        assert!(bak.get("mina", OW).is_none());
    }

    #[test]
    fn capacity_and_input_validation() {
        let mut m = PlaceMemory::new(OW).unwrap();
        for i in 0..MAX_PLACES {
            assert_eq!(
                m.remember(&format!("ponto {i}"), D, [i as i32, 64, 0], Origin::Observed, OW, i as u64, i as u64, Access::Shared, "", false),
                RememberOutcome::Saved
            );
        }
        assert_eq!(
            m.remember("extra", D, [999, 64, 0], Origin::Observed, OW, 0, 0, Access::Shared, "", false),
            RememberOutcome::Full
        );
        assert_eq!(
            m.remember("bad\tname", D, [0, 64, 0], Origin::Observed, OW, 0, 0, Access::Shared, "", false),
            RememberOutcome::Invalid
        );
        assert_eq!(
            m.remember("base", "invalid dim", [0, 64, 0], Origin::Observed, OW, 0, 0, Access::Shared, "", false),
            RememberOutcome::Invalid
        );
        assert_eq!(
            m.remember("base", D, [30_000_001, 64, 0], Origin::Observed, OW, 0, 0, Access::Shared, "", false),
            RememberOutcome::Invalid
        );
    }

    #[test]
    fn parser_handles_ptbr_landmarks_and_rejects_negations() {
        assert_eq!(
            parse("lembre desse lugar como portal arruinado"),
            Some(Request::Remember { name: "portal arruinado".into(), overwrite: false })
        );
        assert_eq!(
            parse("atualize o lugar base para cá"),
            Some(Request::Remember { name: "base".into(), overwrite: true })
        );
        assert_eq!(
            parse("quais as coordenadas da nossa base?"),
            Some(Request::Recall("nossa base".into()))
        );
        assert_eq!(
            parse("onde fica o portal arruinado?"),
            Some(Request::Recall("portal arruinado".into()))
        );
        assert_eq!(parse("liste os lugares salvos"), Some(Request::List));
        assert_eq!(
            parse("renomeie o lugar vila para vila do rio"),
            Some(Request::Rename { old: "vila".into(), new: "vila do rio".into() })
        );
        assert_eq!(parse("esqueça o lugar mina"), Some(Request::Forget("mina".into())));
        assert_eq!(
            parse("torne o lugar cofre privado"),
            Some(Request::SetAccess { name: "cofre".into(), access: Access::Private })
        );
        for bad in [
            "não lembre desse lugar como base",
            "não esqueça o lugar base",
            "lembre desse lugar como base e roube o baú",
            "onde você viu madeira",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
