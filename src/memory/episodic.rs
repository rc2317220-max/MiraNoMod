//! Memória episódica: o que aconteceu, onde, quando e com quem. Capacidade
//! fixa; ao lotar, esquece o episódio de menor saliência ajustada pela idade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind { TaskDone, TaskFailed, Attacked, Helped, Gift, Met, PlaceFound, Promise, Refused }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place { pub dim: u8, pub pos: [i32; 3] }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Episode {
    pub tick: u64,
    pub kind: Kind,
    pub what: String,
    pub place: Option<Place>,
    pub actors: Vec<u128>,
    /// 0..=100: quanto importa lembrar.
    pub salience: u8,
}

#[derive(Clone, Debug)]
pub struct Episodic { items: Vec<Episode>, cap: usize, half_life: u64 }

impl Episodic {
    pub fn new(cap: usize, half_life_ticks: u64) -> Self { Self { items: Vec::new(), cap: cap.max(1), half_life: half_life_ticks.max(1) } }
    pub fn len(&self) -> usize { self.items.len() }
    pub fn is_empty(&self) -> bool { self.items.is_empty() }
    fn weight(&self, e: &Episode, now: u64) -> u64 {
        let age = now.saturating_sub(e.tick);
        let halvings = (age / self.half_life).min(16) as u32;
        ((e.salience as u64 + 1) << 16) >> halvings
    }
    pub fn record(&mut self, e: Episode) {
        let now = e.tick;
        if self.items.len() >= self.cap {
            if let Some((ix, w)) = self.items.iter().enumerate().map(|(i, x)| (i, self.weight(x, now))).min_by_key(|&(i, w)| (w, i)) {
                if w > self.weight(&e, now) { return; }
                self.items.remove(ix);
            }
        }
        self.items.push(e);
    }
    pub fn with_actor(&self, id: u128) -> impl Iterator<Item = &Episode> { self.items.iter().rev().filter(move |e| e.actors.contains(&id)) }
    pub fn of_kind(&self, k: Kind) -> impl Iterator<Item = &Episode> { self.items.iter().rev().filter(move |e| e.kind == k) }
    pub fn near(&self, p: Place, radius: i32) -> impl Iterator<Item = &Episode> {
        self.items.iter().rev().filter(move |e| e.place.is_some_and(|q| q.dim == p.dim
            && (0..3).all(|i| (q.pos[i] as i64 - p.pos[i] as i64).abs() <= radius as i64)))
    }
    /// Relação simples com um jogador: ajudas e presentes contra agressões.
    pub fn rapport(&self, id: u128) -> i32 {
        self.with_actor(id).map(|e| match e.kind {
            Kind::Helped | Kind::Gift => 2, Kind::TaskDone | Kind::Met => 1, Kind::Attacked => -4, Kind::Refused => -1, _ => 0,
        }).sum()
    }
}
