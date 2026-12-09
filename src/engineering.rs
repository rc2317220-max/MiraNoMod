//! Read-only farm engineering. Pure geometry, constrained alternatives and
//! diagnostics. No Host, world edits, fake spawn, or permission grants.
#[path = "engineering_catalog.rs"]
pub mod catalog;
#[path = "engineering_layout.rs"]
pub mod layout;
#[path = "engineering_memory.rs"]
pub mod memory;
pub type Pos = [i32; 3];
const MAX_SITES: usize = 16;
const MAX_COMPETITORS: usize = 128;
const MAX_PLAYERS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop { Wheat, Carrot, Potato, Beetroot }
impl Crop {
    pub fn label(self)->&'static str {match self{
        Self::Wheat=>"trigo",Self::Carrot=>"cenoura",Self::Potato=>"batata",Self::Beetroot=>"beterraba",
    }}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Farm { Hostile, Gunpowder, Iron, Crop(Crop), Technical(catalog::Goal) }
pub fn parse(s: &str) -> Option<Farm> {
    let rest = ["planeje uma farm de ", "projete uma farm de ", "planeje uma fazenda de ", "projete uma fazenda de ", "preciso de uma farm de ", "precisamos de uma farm de ", "quero uma farm de "]
        .into_iter().find_map(|p| s.strip_prefix(p))?;
    match rest {
        "mobs" | "monstros" => Some(Farm::Hostile),
        "pólvora" | "polvora" | "creepers" => Some(Farm::Gunpowder),
        "ferro" => Some(Farm::Iron),
        "trigo" => Some(Farm::Crop(Crop::Wheat)),
        "cenoura" | "cenouras" => Some(Farm::Crop(Crop::Carrot)),
        "batata" | "batatas" => Some(Farm::Crop(Crop::Potato)),
        "beterraba" | "beterrabas" => Some(Farm::Crop(Crop::Beetroot)),
        _ => catalog::parse(rest).map(Farm::Technical),
    }
}

/// Inclusive block-coordinate bounds. All math uses i128 for hostile inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds { min: Pos, max: Pos }
impl Bounds {
    pub fn new(min: Pos, max: Pos) -> Option<Self> {
        (0..3).all(|i| min[i] <= max[i]).then_some(Self { min, max })
    }
    pub fn min(self) -> Pos { self.min }
    pub fn max(self) -> Pos { self.max }
    pub fn intersects(self, b: Self) -> bool {
        (0..3).all(|i| self.min[i] <= b.max[i] && b.min[i] <= self.max[i])
    }
    /// Distance extrema over the *whole* box, not its center.
    pub fn distance2(self, p: Pos) -> (i128, i128) {
        let mut near = 0;
        let mut far = 0;
        for i in 0..3 {
            let a = i128::from(self.min[i]) - i128::from(p[i]);
            let b = i128::from(self.max[i]) - i128::from(p[i]);
            let n = if a <= 0 && b >= 0 { 0 } else { a.abs().min(b.abs()) };
            let f = a.abs().max(b.abs());
            near += n*n; far += f*f;
        }
        (near, far)
    }
    fn offset(p: Pos, lo: Pos, hi: Pos) -> Option<Self> {
        Self::new(
            [p[0].checked_add(lo[0])?,p[1].checked_add(lo[1])?,p[2].checked_add(lo[2])?],
            [p[0].checked_add(hi[0])?,p[1].checked_add(hi[1])?,p[2].checked_add(hi[2])?],
        )
    }
}

/// Model only the geometry of common natural hostile spawning in Java.
/// Values are deliberately supplied by a versioned rules adapter. The
/// runtime must separately check biome, light, world spawn, cap, gamerules,
/// exact simulation distance, ticking chunks, and actual real players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub min_y: i32,
    pub max_y_exclusive: i32,
    pub min_distance: u16,
    pub max_distance: u16,
}
impl Rules {
    pub const JAVA_OVERWORLD_HYPOTHESIS: Self = Self {
        min_y: -64, max_y_exclusive: 320, min_distance: 24, max_distance: 128,
    };
    fn valid(self) -> bool {
        self.min_y < self.max_y_exclusive && self.min_distance < self.max_distance
            && self.max_distance <= 512
    }
    fn contains(self, p: Pos) -> bool {
        (self.min_y..self.max_y_exclusive).contains(&p[1])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind { NearGround, Elevated }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub kind: SiteKind,
    pub anchor: Pos,
    pub spawn: Bounds,
    pub mob_path: Bounds,
    pub afk: Pos,
    pub observed_competitors: usize,
    /// Proof only that a supplied, verified terrain ceiling is below range.
    /// Never means the mob cap is empty or that the farm will work.
    pub terrain_isolated: bool,
    pub competition_unknown: bool,
    /// Lower bound on vertical access, NOT a material bill or usable route.
    pub access_height: u32,
}
pub struct Survey<'a> {
    /// Confirmed visible, safe standing cells for possible construction access.
    pub anchors: &'a [Pos],
    /// Observed potential competing spawn volumes, in this same dimension.
    pub competitors: &'a [Bounds],
    /// True only for complete, fresh survey of competing spawn surfaces.
    pub competition_complete: bool,
    /// A verified upper bound across the entire relevant external terrain,
    /// including overhangs, trees and structures. Not a single height sample.
    pub terrain_ceiling: Option<i32>,
    /// Positions of other real players in a scenario, not fake players.
    pub other_players: &'a [Pos],
    pub rules: Rules,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError { InvalidRules, Budget, NoSite }

fn candidate(s: &Survey<'_>, a: Pos, y: i32, afk_offset: i32, half: i32)
    -> Option<Candidate>
{
    let center = [a[0], y, a[2]];
    let afk = [a[0], y.checked_add(afk_offset)?, a[2]];
    let spawn = Bounds::offset(center, [-half,0,-half], [half,1,half])?;
    // Envelope for transport and collection, NOT a finished kill chamber.
    let mob_path = Bounds::offset(center, [-half,-8,-half], [half,1,half])?;
    let roof = [a[0], y.checked_add(2)?, a[2]];
    let afk_head = [afk[0], afk[1].checked_add(1)?, afk[2]];
    let lower = [a[0], y.checked_sub(9)?, a[2]];
    if y < a[1] || ![a,lower,roof,afk,afk_head,mob_path.min(),mob_path.max()]
        .into_iter().all(|p| s.rules.contains(p)) { return None; }
    let near = i128::from(s.rules.min_distance).pow(2);
    let far = i128::from(s.rules.max_distance).pow(2);
    let (dmin, _) = spawn.distance2(afk);
    let (_, dmax) = mob_path.distance2(afk);
    // Conservative strict margin at both boundaries, full volumes.
    if dmin <= near || dmax >= far { return None; }
    if s.other_players.iter().any(|&p| spawn.distance2(p).0 <= near) { return None; }
    let observed_competitors = s.competitors.iter().filter(|v| {
        v.distance2(afk).0 <= far && v.distance2(afk).1 >= near
    }).count();
    let terrain_isolated = s.terrain_ceiling.is_some_and(|top|
        i64::from(afk[1]) - i64::from(top) > i64::from(s.rules.max_distance));
    let competition_unknown = !s.competition_complete && !terrain_isolated
        || !s.other_players.is_empty();
    Some(Candidate {
        kind: if y == a[1].checked_add(12)? { SiteKind::NearGround } else { SiteKind::Elevated },
        anchor: a, spawn, mob_path, afk, observed_competitors, terrain_isolated,
        competition_unknown, access_height: afk[1].abs_diff(a[1]),
    })
}

/// Generate alternatives from real anchor heights and competing volumes.
/// Search bounded: at most 16 sites × 3 AFK heights × 5 elevations.
/// Never fills missing survey evidence with a zero-competition assumption.
pub fn rank(s: &Survey<'_>, half: u8) -> Result<Vec<Candidate>, SearchError> {
    if !s.rules.valid() || !(2..=12).contains(&half) { return Err(SearchError::InvalidRules); }
    if s.anchors.len()>MAX_SITES || s.competitors.len()>MAX_COMPETITORS
        || s.other_players.len()>MAX_PLAYERS { return Err(SearchError::Budget); }
    let competitor_top = s.competitors.iter().map(|v| v.max()[1]).max();
    let mut out = Vec::new();
    for &a in s.anchors {
        for offset in [32_i32, 48, 64] {
            let top = s.terrain_ceiling.into_iter().chain(competitor_top).max().unwrap_or(a[1]);
            let isolate_y = i64::from(top)+i64::from(s.rules.max_distance)+1-i64::from(offset);
            let elevations = [
                a[1].checked_add(12), a[1].checked_add(32), a[1].checked_add(96),
                i32::try_from(isolate_y.max(i64::from(a[1])+13)).ok(),
                i32::try_from(isolate_y.max(i64::from(a[1])+13)+8).ok(),
            ];
            for y in elevations.into_iter().flatten() {
                if let Some(c) = candidate(s,a,y,offset,i32::from(half)) {
                    if !out.contains(&c) { out.push(c); }
                }
            }
        }
    }
    // Prefer less observed interference, then less uncertainty, then cheaper
    // access. Complete zero-competition survey makes expensive elevation unnecessary.
    out.sort_by_key(|c| (c.observed_competitors,c.competition_unknown,c.access_height,c.afk,c.spawn.min()));
    if out.is_empty() { Err(SearchError::NoSite) } else { Ok(out) }
}

/// Java iron farms use villager-centered spawn regions, not hostile mob
/// 24/128 rules. These are candidate geometric checks, not eligibility or yield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IronGeometry { pub villagers_with_platform: usize, pub competing_pairs: usize }
pub fn iron_geometry(villagers: &[Pos], platform: Bounds, external: &[Bounds]) -> Option<IronGeometry> {
    if villagers.is_empty() || villagers.len()>32 || external.len()>MAX_COMPETITORS {return None;}
    let mut result=IronGeometry{villagers_with_platform:0,competing_pairs:0};
    for &v in villagers {
        let area=Bounds::offset(v,[-8,-6,-8],[8,6,8])?;
        if area.intersects(platform) {result.villagers_with_platform+=1;}
        result.competing_pairs+=external.iter().filter(|b|area.intersects(**b)).count();
    }
    Some(result)
}

/// Candidate platform for the villagers already observed. A different height
/// or footprint is considered only as geometry; moving villagers requires
/// its own authorized physical transport skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IronCandidate { pub platform: Bounds, pub geometry: IronGeometry }
pub fn rank_iron(villagers: &[Pos], external: &[Bounds], rules: Rules) -> Result<Vec<IronCandidate>,SearchError> {
    if !rules.valid() {return Err(SearchError::InvalidRules);}
    if villagers.len()>32 || external.len()>MAX_COMPETITORS {return Err(SearchError::Budget);}
    let mut result=Vec::new();
    for &v in villagers {
        for dy in [-4_i32,0,4] {
            let Some(y)=v[1].checked_add(dy) else{continue;};
            for half in [4_i32,8] {
                let Some(platform)=Bounds::offset([v[0],y,v[2]],[-half,0,-half],[half,0,half])else{continue;};
                let Some(top)=y.checked_add(3)else{continue;};
                if !rules.contains(platform.min())||!rules.contains([v[0],top,v[2]]) {continue;}
                // A planned platform replaces only its own volume; do not
                // erase partially overlapping observed competitor volumes.
                let remaining:Vec<_>=external.iter().copied().filter(|b|{
                    !(0..3).all(|i|b.min()[i]>=platform.min()[i]&&b.max()[i]<=platform.max()[i])
                }).collect();
                let Some(geometry)=iron_geometry(villagers,platform,&remaining) else{continue;};
                let c=IronCandidate{platform,geometry};
                if !result.contains(&c){result.push(c);}
            }
        }
    }
    result.sort_by_key(|c| (std::cmp::Reverse(c.geometry.villagers_with_platform),
        c.geometry.competing_pairs,
        c.platform.min()[0].abs_diff(c.platform.max()[0]),
        c.platform.min()));
    if result.is_empty(){Err(SearchError::NoSite)}else{Ok(result)}
}

/// Farmland hydration geometry: up to four blocks horizontally, including
/// diagonals, with water at the same level or one above. Water continuity,
/// fluid containment, actual hydration, random ticks and light are separate.
pub fn hydrates(soil:Pos,water:Pos)->bool {
    soil[0].abs_diff(water[0])<=4 && soil[2].abs_diff(water[2])<=4
        && (i64::from(water[1])-i64::from(soil[1])==0
            || i64::from(water[1])-i64::from(soil[1])==1)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Soil {
    pub at:Pos,
    /// Block light at the future plant; none = unknown.
    pub block_light:Option<u8>,
    /// Candidate for water only if a separate sensor confirms containment
    /// and modification authorization, or as a clearly marked hypothesis.
    pub water_candidate:bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropPlan {
    pub new_water:Vec<Pos>,
    pub planting:Vec<Pos>,
    pub unserved:Vec<Pos>,
    pub lighting_needed:Vec<Pos>,
    pub lighting_unknown:Vec<Pos>,
}
/// Bounded greedy coverage on an arbitrary observed plot, including holes
/// and terraces. Maximizes net additional hydrated crop cells per source;
/// never assumes an unknown/protected cell is available. No world mutation.
pub fn irrigate(soil:&[Soil],existing_water:&[Pos],max_sources:u8)->Result<CropPlan,SearchError> {
    use std::collections::{BTreeMap,BTreeSet};
    if soil.len()>256 || existing_water.len()>64 || max_sources>16 {return Err(SearchError::Budget);}
    let mut cells=BTreeMap::new();
    for &s in soil {
        if s.block_light.is_some_and(|v|v>15)||cells.insert(s.at,s).is_some(){return Err(SearchError::InvalidRules);}
    }
    let existing:BTreeSet<_>=existing_water.iter().copied().collect();
    if existing.len()!=existing_water.len()||existing.iter().any(|p|cells.contains_key(p)){
        return Err(SearchError::InvalidRules);
    }
    let mut sources=existing.clone();
    let mut new_water=Vec::new();
    let mut covered:BTreeSet<_>=cells.keys().copied().filter(|p|sources.iter().any(|&w|hydrates(*p,w))).collect();
    for _ in 0..max_sources {
        let best=cells.values().filter(|s|s.water_candidate&&!sources.contains(&s.at))
            .filter_map(|s|{
                let newly=cells.keys().filter(|&&p|p!=s.at&&!sources.contains(&p)
                    &&!covered.contains(&p)&&hydrates(p,s.at)).count();
                let lost=usize::from(covered.contains(&s.at));
                let gain=newly.saturating_sub(lost);
                (gain>0).then_some((std::cmp::Reverse(gain),s.at))
            }).min();
        let Some((_,p))=best else{break;};
        sources.insert(p);new_water.push(p);
        covered.remove(&p);
        covered.extend(cells.keys().copied().filter(|q|!sources.contains(q)&&hydrates(*q,p)));
    }
    if covered.is_empty(){return Err(SearchError::NoSite);}
    let planting:Vec<_>=covered.iter().copied().collect();
    let unserved=cells.keys().copied().filter(|p|!sources.contains(p)&&!covered.contains(p)).collect();
    let lighting_needed=planting.iter().copied().filter(|p|cells[p].block_light.is_some_and(|v|v<9)).collect();
    let lighting_unknown=planting.iter().copied().filter(|p|cells[p].block_light.is_none()).collect();
    Ok(CropPlan{new_water,planting,unserved,lighting_needed,lighting_unknown})
}

/// Commissioning only counts attributed native events/receipts during actual
/// active ticks. A chest's raw delta is not proof of production.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub active_ticks: u64,
    pub expected_events_observed: u64,
    pub arrived: u64,
    pub output_units: u64,
    pub storage_full: bool,
    pub evidence_complete: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagnosis { NeedEvidence, NeedMoreTime, StorageBlocked, InvestigateGeneration, InvestigateTransport, InvestigateCollection, ProductionObserved }
impl Window {
    pub fn diagnose(self) -> Diagnosis {
        if !self.evidence_complete { return Diagnosis::NeedEvidence; }
        if self.storage_full { return Diagnosis::StorageBlocked; }
        if self.active_ticks < 2400 { return Diagnosis::NeedMoreTime; }
        if self.expected_events_observed==0 { return Diagnosis::InvestigateGeneration; }
        if self.arrived==0 { return Diagnosis::InvestigateTransport; }
        if self.output_units==0 { return Diagnosis::InvestigateCollection; }
        Diagnosis::ProductionObserved
    }
    /// Units per hour of active simulation at nominal 20 TPS, not wall clock.
    pub fn units_per_active_hour(self) -> Option<f64> {
        (self.evidence_complete && self.active_ticks>0)
            .then(|| self.output_units as f64 * 72_000. / self.active_ticks as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn survey<'a>(a:&'a [Pos], c:&'a [Bounds])->Survey<'a> {
        Survey{anchors:a,competitors:c,competition_complete:false,terrain_ceiling:None,
            other_players:&[],rules:Rules::JAVA_OVERWORLD_HYPOTHESIS}
    }
    #[test] fn geometry_extrema() {
        let b=Bounds::new([-3,-4,-5],[3,4,5]).unwrap();
        assert_eq!(b.distance2([0,0,0]),(0,50));
        assert_eq!(b.distance2([4,0,0]),(1,90));
        assert!(Bounds::new([1,0,0],[0,0,0]).is_none());
    }
    #[test] fn extremes_do_not_overflow() {
        let b=Bounds::new([i32::MIN;3],[i32::MAX;3]).unwrap();
        assert_eq!(b.distance2([i32::MAX;3]).0,0);
        assert!(b.distance2([i32::MAX;3]).1>i128::from(u64::MAX));
    }
    #[test] fn caves_change_the_choice() {
        let a=[[0,64,0]];
        let cave=Bounds::new([-12,40,-12],[12,63,12]).unwrap();
        let v=rank(&survey(&a,&[cave]),4).unwrap();
        assert_eq!(v[0].kind,SiteKind::Elevated);
        assert_eq!(v[0].observed_competitors,0);
        assert!(v.iter().any(|c|c.kind==SiteKind::NearGround&&c.observed_competitors>0));
    }
    #[test] fn no_cave_evidence_is_not_a_clear_survey() {
        let a=[[0,64,0]];
        let v=rank(&survey(&a,&[]),4).unwrap();
        assert_eq!(v[0].kind,SiteKind::NearGround);
        assert!(v[0].competition_unknown);
    }
    #[test] fn surveyed_clear_ground_is_cheaper() {
        let a=[[0,64,0]];
        let mut s=survey(&a,&[]);s.competition_complete=true;s.terrain_ceiling=Some(64);
        assert_eq!(rank(&s,4).unwrap()[0].kind,SiteKind::NearGround);
    }
    #[test] fn ceiling_is_not_local_height() {
        let a=[[0,64,0]];
        let mut s=survey(&a,&[]);s.terrain_ceiling=Some(101);
        let v=rank(&s,4).unwrap();
        assert!(v[0].terrain_isolated);
        assert!(v[0].afk[1]>229);
        assert!(!v[0].competition_unknown);
    }
    #[test] fn high_terrain_can_block_sky_isolation() {
        let a=[[0,290,0]];
        assert_eq!(rank(&survey(&a,&[]),4),Err(SearchError::NoSite));
    }
    #[test] fn all_boxes_in_shell_and_height() {
        let a=[[0,-30,0],[120,101,-40]];
        let s=survey(&a,&[]);
        for c in rank(&s,12).unwrap() {
            assert!(c.spawn.distance2(c.afk).0>24*24);
            assert!(c.mob_path.distance2(c.afk).1<128*128);
            assert!(c.afk[1]+1<320&&c.mob_path.min()[1]>=-64);
        }
    }
    #[test] fn additional_player_can_exclude_a_platform() {
        let a=[[0,64,0]];
        let mut s=survey(&a,&[]);s.other_players=&[[0,76,0]];
        let v=rank(&s,4).unwrap();
        assert!(!v.iter().any(|c|c.kind==SiteKind::NearGround));
        assert!(v.iter().all(|c|c.competition_unknown));
    }
    #[test] fn rejects_invalid_or_over_budget() {
        assert_eq!(rank(&survey(&[[0,64,0];17],&[]),4),Err(SearchError::Budget));
        assert_eq!(rank(&survey(&[[0,64,0]],&[]),0),Err(SearchError::InvalidRules));
    }
    #[test] fn iron_geometry_is_local_to_villagers() {
        let platform=Bounds::new([-4,60,-4],[4,60,4]).unwrap();
        let outside=Bounds::new([8,70,8],[9,70,9]).unwrap();
        let r=iron_geometry(&[[0,64,0],[50,64,0]],platform,&[outside]).unwrap();
        assert_eq!(r,IronGeometry{villagers_with_platform:1,competing_pairs:1});
    }
    #[test] fn iron_platform_adapts_to_separated_villagers(){
        let villagers=[[0,70,0],[12,70,0],[14,70,0]];
        let r=rank_iron(&villagers,&[],Rules::JAVA_OVERWORLD_HYPOTHESIS).unwrap();
        assert_eq!(r[0].geometry.villagers_with_platform,3);
        assert!(r.iter().any(|c|c.geometry.villagers_with_platform<3));
    }
    #[test] fn iron_ranking_preserves_partial_competitor_volume(){
        let villagers=[[0,70,0]];
        let outside=Bounds::new([-10,66,0],[0,66,0]).unwrap();
        let r=rank_iron(&villagers,&[outside],Rules::JAVA_OVERWORLD_HYPOTHESIS).unwrap();
        assert!(r.iter().all(|c|c.geometry.competing_pairs==1));
    }
    #[test] fn diagnoses_distinct_failure_stages() {
        let w=Window{active_ticks:2400,expected_events_observed:0,arrived:0,output_units:0,
            storage_full:false,evidence_complete:true};
        assert_eq!(w.diagnose(),Diagnosis::InvestigateGeneration);
        let w=Window{expected_events_observed:2,..w};
        assert_eq!(w.diagnose(),Diagnosis::InvestigateTransport);
        let w=Window{arrived:1,..w};
        assert_eq!(w.diagnose(),Diagnosis::InvestigateCollection);
        let w=Window{output_units:10,..w};
        assert_eq!(w.diagnose(),Diagnosis::ProductionObserved);
        assert_eq!(w.units_per_active_hour(),Some(300.));
        assert_eq!(Window{evidence_complete:false,..w}.diagnose(),Diagnosis::NeedEvidence);
        assert_eq!(Window{storage_full:true,..w}.diagnose(),Diagnosis::StorageBlocked);
        assert_eq!(Window{active_ticks:2399,..w}.diagnose(),Diagnosis::NeedMoreTime);
    }
    #[test] fn irrigation_covers_full_nine_by_nine_with_one_source(){
        let cells:Vec<_>=(-4..=4).flat_map(|x|(-4..=4).map(move |z|Soil{
            at:[x,64,z],block_light:Some(10),water_candidate:true
        })).collect();
        let plan=irrigate(&cells,&[],1).unwrap();
        assert_eq!(plan.new_water,vec![[0,64,0]]);
        assert_eq!(plan.planting.len(),80);
        assert!(plan.unserved.is_empty());
        assert!(plan.planting.iter().all(|&p|hydrates(p,plan.new_water[0])));
    }
    #[test] fn irrigation_adapts_to_hole_and_terrace(){
        let soil=[
            Soil{at:[0,64,0],block_light:Some(0),water_candidate:false},
            Soil{at:[1,63,0],block_light:None,water_candidate:false},
            Soil{at:[6,64,0],block_light:Some(12),water_candidate:true},
            Soil{at:[7,64,0],block_light:Some(8),water_candidate:false},
            Soil{at:[9,66,0],block_light:Some(15),water_candidate:false},
        ];
        let plan=irrigate(&soil,&[[0,64,1]],1).unwrap();
        assert_eq!(plan.new_water,vec![[6,64,0]]);
        assert_eq!(plan.planting.len(),3);
        assert_eq!(plan.unserved,vec![[9,66,0]]);
        assert_eq!(plan.lighting_needed,vec![[0,64,0],[7,64,0]]);
        assert_eq!(plan.lighting_unknown,vec![[1,63,0]]);
        assert!(!hydrates([0,66,0],[0,64,0]));
        assert!(!hydrates([0,62,0],[0,64,0]));
    }
    #[test] fn no_water_budget_never_marks_dry_soil_as_planted(){
        let cells=[Soil{at:[0,0,0],block_light:Some(15),water_candidate:true}];
        assert_eq!(irrigate(&cells,&[],0),Err(SearchError::NoSite));
        assert_eq!(irrigate(&cells,&[],1),Err(SearchError::NoSite));
    }
    #[test] fn duplicate_soil_and_existing_water_conflict_rejected(){
        let s=Soil{at:[0,0,0],block_light:None,water_candidate:true};
        assert_eq!(irrigate(&[s,s],&[],1),Err(SearchError::InvalidRules));
        assert_eq!(irrigate(&[s],&[s.at],1),Err(SearchError::InvalidRules));
    }
    #[test] fn parsing_never_implies_construction() {
        assert_eq!(parse("planeje uma farm de pólvora"),Some(Farm::Gunpowder));
        for s in ["construa uma farm de ferro","não planeje uma farm de ferro","planeje uma farm de ferro e roube um baú","faça uma farm"] {
            assert_eq!(parse(s),None);
        }
    }
}
