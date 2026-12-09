//! Durable identity facts, independent of engine handles and chunk residency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity { pub owner: u128, pub body: u128 }
pub const SCHEMA: i32 = 1;
impl Identity {
    pub fn new(owner: u128, body: u128) -> Option<Self> {
        (owner != 0 && body != 0).then_some(Self { owner, body })
    }
    pub fn words(self) -> [i64; 4] {
        [(self.owner >> 64) as i64, self.owner as i64,
         (self.body >> 64) as i64, self.body as i64]
    }
    pub fn from_words(schema: i32, words: [i64; 4]) -> Option<Self> {
        if schema != SCHEMA { return None; }
        let join = |hi: i64, lo: i64| ((hi as u64 as u128) << 64) | (lo as u64 as u128);
        Self::new(join(words[0], words[1]), join(words[2], words[3]))
    }
    pub fn matches(self, owner: u128, body: u128) -> bool {
        self.owner != 0 && self.body != 0 && self.owner == owner && self.body == body
    }
}
/// Identity of the integrated host from the engine's launch profile is
/// authoritative even when the runtime name-based predicate is false.
pub fn integrated_owner(player:u128, profile:Option<u128>, native:bool)->bool {
    player!=0 && (native || profile==Some(player))
}
/// A positive alternative engine read can recover an unavailable living
/// adapter; an explicit dead result is never overridden.
pub fn alive(primary:Option<bool>, secondary:Option<bool>)->bool {
    primary!=Some(false)&&secondary!=Some(false)&&(primary==Some(true)||secondary==Some(true))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WakeGate { Allowed, Unauthorized, WrongLevel, Unavailable, Legacy, Recorded }
/// Absence of a resident entity is never an input to this decision.
pub fn gate(authorized: bool, overworld: bool, legacy: bool,
            record: Result<Option<Identity>, ()>) -> WakeGate {
    if !authorized { return WakeGate::Unauthorized; }
    if !overworld { return WakeGate::WrongLevel; }
    match record {
        Err(()) => WakeGate::Unavailable,
        Ok(Some(_)) => WakeGate::Recorded,
        Ok(None) if legacy => WakeGate::Legacy,
        Ok(None) => WakeGate::Allowed,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn record() -> Identity { Identity::new(u128::MAX, 1u128 << 127).unwrap() }
    #[test] fn round_trip_high_bits() { let r=record(); assert_eq!(Identity::from_words(SCHEMA,r.words()),Some(r)); }
    #[test] fn no_zero_owner() { assert!(Identity::new(0,1).is_none()); }
    #[test] fn no_zero_body() { assert!(Identity::new(1,0).is_none()); }
    #[test] fn reject_unknown_schema() { assert_eq!(Identity::from_words(2,record().words()),None); }
    #[test] fn owner_and_body_required() { let r=record(); assert!(r.matches(r.owner,r.body)); assert!(!r.matches(1,r.body)); assert!(!r.matches(r.owner,1)); }
    #[test] fn empty_world_allowed() { assert_eq!(gate(true,true,false,Ok(None)),WakeGate::Allowed); }
    #[test] fn unreadable_fails_closed() { assert_eq!(gate(true,true,false,Err(())),WakeGate::Unavailable); }
    #[test] fn legacy_not_replaced() { assert_eq!(gate(true,true,true,Ok(None)),WakeGate::Legacy); }
    #[test] fn existing_record_never_replaced() { assert_eq!(gate(true,true,false,Ok(Some(record()))),WakeGate::Recorded); }
    #[test] fn profile_uuid_rescues_false_native_owner() { assert!(integrated_owner(5,Some(5),false)); }
    #[test] fn guest_not_host() { assert!(!integrated_owner(7,Some(5),false)); }
    #[test] fn dedicated_not_implicitly_owned() { assert!(!integrated_owner(5,None,false)); }
    #[test] fn official_native_owner_still_recognized() { assert!(integrated_owner(5,None,true)); }
    #[test] fn zero_never_authorized() { assert!(!integrated_owner(0,Some(0),true)); }
    #[test] fn unavailable_living_adapter_can_use_entity() { assert!(alive(None,Some(true))); }
    #[test] fn dead_or_unknown_not_authorized() { for (a,b) in [(Some(false),Some(true)),(Some(true),Some(false)),(None,None),(Some(false),None)] { assert!(!alive(a,b)); } }
    #[test] fn unauthorized_refused() { assert_eq!(gate(false,true,false,Ok(None)),WakeGate::Unauthorized); }
    #[test] fn wrong_dimension_refused() { assert_eq!(gate(true,false,false,Ok(None)),WakeGate::WrongLevel); }
}

// World-scoped first-awakening journal. Never infer death from an absent body.
use std::{fs::{self, File, OpenOptions}, io::{self, Read, Write}, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Uninitialized, Available, Reserved(u128), Recorded(Identity) }

pub struct Journal { dir: PathBuf }
const FRESH: &str = "fresh.v1";
const CLAIM: &str = "claim.v1";
const BODY: &str = "body.v1";
const HEADER: &str = "MIRA-FIRST-WAKE-V1\n";

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "invalid Mira identity journal") }
fn blocked() -> io::Error { io::Error::new(io::ErrorKind::AlreadyExists, "Mira identity not available") }
fn parse_id(s: &str) -> io::Result<u128> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(invalid()); }
    u128::from_str_radix(s,16).ok().filter(|id| *id != 0).ok_or_else(invalid)
}
fn read(path: &Path) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind()==io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut data = Vec::new();
    file.take(129).read_to_end(&mut data)?;
    if data.len()>128 { return Err(invalid()); }
    String::from_utf8(data).map(Some).map_err(|_| invalid())
}
fn create(path: &Path, value: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(value.as_bytes())?;
    file.sync_all()?;
    // On Android/Linux, sync the directory entry too. Any error fails closed:
    // never delete even a partially written claim after a failed attempt.
    File::open(path.parent().ok_or_else(invalid)?)?.sync_all()
}
impl Journal {
    pub fn new(world: &Path) -> Self {
        Self { dir: world.join("sunrise-mod-data").join("mira").join("identity") }
    }
    /// Call only from the engine's initial-world-spawn event, not level load.
    pub fn initialize_new_world(&self) -> io::Result<()> {
        if self.state()? != State::Uninitialized { return Err(blocked()); }
        fs::create_dir_all(&self.dir)?;
        // Sync the newly created directory chain, including its entry in the world root.
        for dir in self.dir.ancestors().take(4) { File::open(dir)?.sync_all()?; }
        create(&self.dir.join(FRESH),HEADER)
    }
    pub fn state(&self) -> io::Result<State> {
        let fresh=read(&self.dir.join(FRESH))?;
        let claim=read(&self.dir.join(CLAIM))?;
        let body=read(&self.dir.join(BODY))?;
        if fresh.is_none() && claim.is_none() && body.is_none() { return Ok(State::Uninitialized); }
        if fresh.as_deref()!=Some(HEADER) { return Err(invalid()); }
        let Some(claim)=claim else {
            return if body.is_none(){Ok(State::Available)}else{Err(invalid())};
        };
        let owner=parse_id(claim.strip_prefix(HEADER).and_then(|s|s.strip_suffix('\n')).ok_or_else(invalid)?)?;
        let Some(body)=body else {return Ok(State::Reserved(owner));};
        let ids=body.strip_prefix(HEADER).and_then(|s|s.strip_suffix('\n')).ok_or_else(invalid)?;
        let (o,b)=ids.split_once('\n').ok_or_else(invalid)?;
        if parse_id(o)?!=owner {return Err(invalid());}
        Ok(State::Recorded(Identity{owner,body:parse_id(b)?}))
    }
    /// Exclusive disk claim precedes any world mutation. No automatic retry
    /// after uncertain outcomes, including crashes between engine and disk commits.
    pub fn reserve(&self, owner:u128)->io::Result<()> {
        if owner==0 || self.state()?!=State::Available {return Err(blocked());}
        create(&self.dir.join(CLAIM), &format!("{HEADER}{owner:032x}\n"))
    }
    /// A recorded UUID is an identity, NOT evidence that a spawn was admitted.
    pub fn record(&self, id:Identity)->io::Result<()> {
        if id.body==0 || self.state()?!=State::Reserved(id.owner) {return Err(blocked());}
        create(&self.dir.join(BODY), &format!("{HEADER}{:032x}\n{:032x}\n",id.owner,id.body))
    }
}
#[cfg(test)]
mod journal_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64,Ordering};
    static SEQ:AtomicU64=AtomicU64::new(0);
    struct TestWorld(PathBuf);
    impl TestWorld {
        fn new()->Self {
            let p=std::env::temp_dir().join(format!("mira-journal-{}-{}",std::process::id(),SEQ.fetch_add(1,Ordering::Relaxed)));
            fs::create_dir(&p).unwrap();Self(p)
        }
        fn journal(&self)->Journal{Journal::new(&self.0)}
    }
    impl Drop for TestWorld{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    #[test] fn existing_world_not_initialized(){let w=TestWorld::new();let j=w.journal();assert_eq!(j.state().unwrap(),State::Uninitialized);assert!(j.reserve(1).is_err());}
    #[test] fn first_wake_only_once(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();j.reserve(1).unwrap();assert!(j.reserve(2).is_err());assert!(j.initialize_new_world().is_err());}
    #[test] fn reservation_survives_reopen(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();j.reserve(u128::MAX).unwrap();assert_eq!(w.journal().state().unwrap(),State::Reserved(u128::MAX));}
    #[test] fn uuid_round_trip(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();j.reserve(1).unwrap();let id=Identity{owner:1,body:u128::MAX};j.record(id).unwrap();assert_eq!(w.journal().state().unwrap(),State::Recorded(id));assert!(j.reserve(1).is_err());}
    #[test] fn different_owner_cannot_record(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();j.reserve(1).unwrap();assert!(j.record(Identity{owner:2,body:3}).is_err());assert_eq!(j.state().unwrap(),State::Reserved(1));}
    #[test] fn zero_rejected(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();assert!(j.reserve(0).is_err());j.reserve(1).unwrap();assert!(j.record(Identity{owner:1,body:0}).is_err());}
    #[test] fn corrupt_claim_refuses(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();fs::write(j.dir.join(CLAIM),b"partial").unwrap();assert!(j.state().is_err());assert!(j.reserve(1).is_err());assert_eq!(fs::read(j.dir.join(CLAIM)).unwrap(),b"partial");}
    #[test] fn orphan_body_refuses(){let w=TestWorld::new();let j=w.journal();j.initialize_new_world().unwrap();fs::write(j.dir.join(BODY),b"orphan").unwrap();assert!(j.state().is_err());}
    #[test] fn worlds_independent(){let a=TestWorld::new();let b=TestWorld::new();a.journal().initialize_new_world().unwrap();a.journal().reserve(1).unwrap();b.journal().initialize_new_world().unwrap();assert_eq!(b.journal().state().unwrap(),State::Available);}
    #[test] fn exclusive_concurrent_claim(){let w=TestWorld::new();w.journal().initialize_new_world().unwrap();std::thread::scope(|s|{let a=s.spawn(||w.journal().reserve(1));let b=s.spawn(||w.journal().reserve(2));assert_ne!(a.join().unwrap().is_ok(),b.join().unwrap().is_ok());});assert!(matches!(w.journal().state().unwrap(),State::Reserved(1|2)));}
    #[test] fn reserve_requires_available_state(){let w=TestWorld::new();w.journal().initialize_new_world().unwrap();w.journal().reserve(1).unwrap();assert!(w.journal().reserve(2).is_err());}
    #[test] fn record_requires_reserved_state(){let w=TestWorld::new();w.journal().initialize_new_world().unwrap();assert!(w.journal().record(Identity{owner:1,body:2}).is_err());w.journal().reserve(1).unwrap();w.journal().record(Identity{owner:1,body:2}).unwrap();assert!(w.journal().record(Identity{owner:1,body:3}).is_err());}
    #[test] fn initialize_new_world_only_once(){let w=TestWorld::new();w.journal().initialize_new_world().unwrap();assert!(w.journal().initialize_new_world().is_err());}
    #[test] fn state_transitions_in_order(){let w=TestWorld::new();assert_eq!(w.journal().state().unwrap(),State::Uninitialized);w.journal().initialize_new_world().unwrap();assert_eq!(w.journal().state().unwrap(),State::Available);w.journal().reserve(1).unwrap();assert_eq!(w.journal().state().unwrap(),State::Reserved(1));w.journal().record(Identity{owner:1,body:2}).unwrap();assert_eq!(w.journal().state().unwrap(),State::Recorded(Identity{owner:1,body:2}));}
}
