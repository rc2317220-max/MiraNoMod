//! Parametric, read-only construction drafts. Coordinates are block cells.
//! No executor, permission, simulated drops or redstone success is implied.
use std::collections::{BTreeMap,BTreeSet};
pub type Pos=[i32;3];
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Part{Cane,Piston,Observer,Solid,Dust,Floor,Roof,Wall}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Placement{pub at:Pos,pub part:Part,pub facing:Option<Pos>}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct Draft{pub blocks:Vec<Placement>,pub reserved:BTreeSet<Pos>,pub modules:usize}
impl Draft{
    pub fn bill(&self)->BTreeMap<Part,usize>{let mut out=BTreeMap::new();for p in &self.blocks{*out.entry(p.part).or_insert(0)+=1;}out}
}
fn offset(p:Pos,dx:i32,dy:i32,dz:i32)->Option<Pos>{Some([p[0].checked_add(dx)?,p[1].checked_add(dy)?,p[2].checked_add(dz)?])}
fn cane_module(base:Pos,dx:i32,dz:i32)->Option<Draft>{
    let front=[-dx,0,-dz];
    let blocks=vec![
        Placement{at:base,part:Part::Cane,facing:None},
        Placement{at:offset(base,dx,1,dz)?,part:Part::Piston,facing:Some(front)},
        Placement{at:offset(base,dx,2,dz)?,part:Part::Observer,facing:Some(front)},
        Placement{at:offset(base,2*dx,1,2*dz)?,part:Part::Solid,facing:None},
        Placement{at:offset(base,2*dx,2,2*dz)?,part:Part::Dust,facing:None},
    ];
    let mut reserved=BTreeSet::from([offset(base,0,1,0)?,offset(base,0,2,0)?,offset(base,dx,0,dz)?]);
    // Reserve the support height behind piston and the accessible front cell.
    reserved.insert(offset(base,-dx,0,-dz)?);
    Some(Draft{blocks,reserved,modules:1})
}
/// Each base was already validated for substrate and adjacent water. Every
/// new block and every reserved air cell must independently pass evidence.
/// Try four orientations; choose a deterministic non-overlapping subset.
/// No collection system included; circuit requires actual in-game validation.
pub fn cane_automatic(bases:&[Pos],mut free:impl FnMut(Pos)->bool)->Draft{
    let bases:BTreeSet<_>=bases.iter().take(128).copied().collect();
    let mut options=Vec::new();
    for &base in &bases{
        for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1)]{
            let Some(m)=cane_module(base,dx,dz)else{continue;};
            if m.blocks.iter().any(|p|p.at!=base&&bases.contains(&p.at))||m.reserved.iter().any(|p|bases.contains(p)){continue;}
            if m.blocks.iter().all(|p|free(p.at))&&m.reserved.iter().all(|&p|free(p)){options.push((base,m));}
        }
    }
    // Most constrained bases first; then deterministic orientations.
    let mut counts=BTreeMap::new();for (b,_) in &options{*counts.entry(*b).or_insert(0usize)+=1;}
    options.sort_by_key(|(b,m)|(counts[b],*b,m.blocks[1].at));
    let mut used=BTreeSet::new();let mut planted=BTreeSet::new();let mut draft=Draft::default();
    for (base,m) in options{
        if planted.contains(&base)||m.blocks.iter().any(|p|used.contains(&p.at))||m.reserved.iter().any(|p|used.contains(p)){continue;}
        used.extend(m.blocks.iter().map(|p|p.at));used.extend(m.reserved.iter().copied());planted.insert(base);
        draft.blocks.extend(m.blocks);draft.reserved.extend(m.reserved);draft.modules+=1;
    }
    draft
}
/// A single rectangular floor candidate with optional two-high walls and roof.
/// Spawn interior is reserved; the enclosing shell is not a complete farm.
/// Input is inclusive interior corners at the standing-cell height.
pub fn platform(min:Pos,max:Pos,enclosed:bool)->Option<Draft>{
    if min[1]!=max[1]||min[0]>max[0]||min[2]>max[2]||min[0].abs_diff(max[0])>24||min[2].abs_diff(max[2])>24{return None;}
    let lo=offset(min,-1,-1,-1)?;let hi=offset(max,1,2,1)?;
    let mut d=Draft{modules:1,..Draft::default()};
    for x in lo[0]..=hi[0]{for z in lo[2]..=hi[2]{
        let inside=(min[0]..=max[0]).contains(&x)&&(min[2]..=max[2]).contains(&z);
        if enclosed||inside{d.blocks.push(Placement{at:[x,lo[1],z],part:Part::Floor,facing:None});}
        if enclosed{
            d.blocks.push(Placement{at:[x,hi[1],z],part:Part::Roof,facing:None});
            for y in min[1]..hi[1]{if inside{d.reserved.insert([x,y,z]);}else{d.blocks.push(Placement{at:[x,y,z],part:Part::Wall,facing:None});}}
        }
    }}
    Some(d)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn cane_bill(){let d=cane_automatic(&[[0,64,0]],|_|true);assert_eq!(d.modules,1);assert_eq!(d.bill().len(),5);assert!(d.bill().values().all(|&n|n==1));}
    #[test]fn rejects_unknown(){assert_eq!(cane_automatic(&[[0,64,0]],|p|p[1]!=66).modules,0);}
    #[test]fn adapts_orientation(){let d=cane_automatic(&[[0,64,0]],|p|p[0]>=0);assert_eq!(d.modules,1);assert!(d.blocks.iter().all(|p|p.at[0]>=0));}
    #[test]fn conflict_free(){let d=cane_automatic(&[[0,64,0],[1,64,0],[2,64,0],[0,64,1]],|_|true);assert!(d.modules>0);let placed:BTreeSet<_>=d.blocks.iter().map(|p|p.at).collect();assert_eq!(placed.len(),d.blocks.len());assert!(placed.is_disjoint(&d.reserved));}
    #[test]fn duplicate_bases(){assert_eq!(cane_automatic(&[[0,64,0];5],|_|true).modules,1);}
    #[test]fn overflow_safe(){assert_eq!(cane_automatic(&[[0,i32::MAX,0]],|_|true).modules,0);assert!(platform([i32::MIN,64,0],[i32::MIN,64,0],true).is_none());}
    #[test]fn shell_bill(){let d=platform([0,64,0],[8,64,8],true).unwrap();let b=d.bill();assert_eq!(b[&Part::Floor],121);assert_eq!(b[&Part::Roof],121);assert_eq!(b[&Part::Wall],80);assert_eq!(d.reserved.len(),162);let p:BTreeSet<_>=d.blocks.iter().map(|p|p.at).collect();assert_eq!(p.len(),d.blocks.len());assert!(p.is_disjoint(&d.reserved));}
    #[test]fn iron_floor_only(){let d=platform([0,64,0],[8,64,8],false).unwrap();assert_eq!(d.bill()[&Part::Floor],81);assert_eq!(d.blocks.len(),81);}
    #[test]fn rejects_invalid_bounds(){assert!(platform([0,64,0],[25,64,0],true).is_none());assert!(platform([0,64,0],[1,65,1],true).is_none());}
}
