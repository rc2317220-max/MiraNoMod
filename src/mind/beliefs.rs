//! Crenças tipadas com fonte, confiança e validade. A Mira não é onisciente:
//! o que não foi observado é `Unknown`; observação velha é `Stale`; afirmação
//! de jogador é `Unverified` até ser conferida.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { Perception, Player(u128), Memory, Inference }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status { Unknown, Stale, Unverified, Confirmed }

#[derive(Clone, Debug, PartialEq)]
pub struct Belief<V> {
    pub value: V,
    pub source: Source,
    /// 0..=100.
    pub confidence: u8,
    pub observed_tick: u64,
    /// Validade em ticks; 0 = não expira (ex.: receita verificada).
    pub ttl: u64,
}

impl<V> Belief<V> {
    pub fn status(&self, now: u64) -> Status {
        if self.ttl != 0 && now.saturating_sub(self.observed_tick) > self.ttl { return Status::Stale; }
        match self.source {
            Source::Player(_) | Source::Inference => Status::Unverified,
            Source::Memory if self.confidence < 70 => Status::Unverified,
            _ => Status::Confirmed,
        }
    }
    /// Confiança efetiva decai linearmente até a validade.
    pub fn effective_confidence(&self, now: u64) -> u8 {
        if self.ttl == 0 { return self.confidence; }
        let age = now.saturating_sub(self.observed_tick);
        if age >= self.ttl { return 0; }
        ((self.confidence as u64 * (self.ttl - age)) / self.ttl) as u8
    }
}

/// Base de crenças limitada. Percepção substitui afirmações; afirmações não
/// sobrescrevem percepção recente confirmada.
#[derive(Clone, Debug)]
pub struct Beliefs<K: Ord + Clone, V: Clone> { map: BTreeMap<K, Belief<V>>, cap: usize }

impl<K: Ord + Clone, V: Clone + PartialEq> Beliefs<K, V> {
    pub fn new(cap: usize) -> Self { Self { map: BTreeMap::new(), cap: cap.max(1) } }
    pub fn len(&self) -> usize { self.map.len() }
    pub fn is_empty(&self) -> bool { self.map.is_empty() }
    pub fn tell(&mut self, key: K, b: Belief<V>, now: u64) -> bool {
        if let Some(old) = self.map.get(&key) {
            let old_strong = old.status(now) == Status::Confirmed && old.source == Source::Perception;
            let new_weak = !matches!(b.source, Source::Perception);
            if old_strong && new_weak { return false; }
        }
        if !self.map.contains_key(&key) && self.map.len() >= self.cap {
            // Esquece a crença menos útil: menor confiança efetiva, depois a mais antiga.
            if let Some(victim) = self.map.iter()
                .min_by_key(|(_, v)| (v.effective_confidence(now), v.observed_tick)).map(|(k, _)| k.clone()) {
                self.map.remove(&victim);
            }
        }
        self.map.insert(key, b);
        true
    }
    pub fn observe(&mut self, key: K, value: V, now: u64, ttl: u64) {
        self.tell(key, Belief { value, source: Source::Perception, confidence: 100, observed_tick: now, ttl }, now);
    }
    pub fn claim(&mut self, key: K, value: V, player: u128, now: u64, ttl: u64) -> bool {
        self.tell(key, Belief { value, source: Source::Player(player), confidence: 60, observed_tick: now, ttl }, now)
    }
    pub fn get(&self, key: &K) -> Option<&Belief<V>> { self.map.get(key) }
    pub fn status(&self, key: &K, now: u64) -> Status { self.map.get(key).map_or(Status::Unknown, |b| b.status(now)) }
    /// Valor apenas se confirmado (para decisões que exigem certeza).
    pub fn confirmed(&self, key: &K, now: u64) -> Option<&V> {
        self.map.get(key).filter(|b| b.status(now) == Status::Confirmed).map(|b| &b.value)
    }
    /// Falha observada invalida a crença em vez de mantê-la.
    pub fn refute(&mut self, key: &K) { self.map.remove(key); }
    pub fn prune(&mut self, now: u64) { self.map.retain(|_, b| b.status(now) != Status::Stale); }
    pub fn iter(&self) -> impl Iterator<Item = (&K, &Belief<V>)> { self.map.iter() }
}
