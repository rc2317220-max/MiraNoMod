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
    #[test] fn unauthorized_refused() { assert_eq!(gate(false,true,false,Ok(None)),WakeGate::Unauthorized); }
    #[test] fn wrong_dimension_refused() { assert_eq!(gate(true,false,false,Ok(None)),WakeGate::WrongLevel); }
}
