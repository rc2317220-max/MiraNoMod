//! Bounded dependency planning for the admitted recipes. No game I/O.
//! A projection is never a receipt: native code must match every concrete grid,
//! capacity and inventory snapshot before executing any planned stage.
use crate::{materials::CraftProduct as P,resources::{self,Stock,Recipe,Error}};
use std::collections::BTreeSet;

pub const PRODUCTS:[P;9]=[P::Planks,P::Sticks,P::Table,P::WoodPick,P::StonePick,P::WoodAxe,P::StoneAxe,P::WoodShovel,P::StoneShovel];
const LOG:u32=1;
const COBBLE:u32=2;
pub fn product_key(p:P)->u32{3+PRODUCTS.iter().position(|&q|q==p).expect("closed catalogue") as u32}
pub fn key(id:&str)->Option<u32>{
    match id {
        "minecraft:oak_log"=>Some(LOG),
        "minecraft:cobblestone"=>Some(COBBLE),
        _=>PRODUCTS.iter().find(|p|p.output_id()==id).map(|&p|product_key(p)),
    }
}
fn by_key(id:u32)->Option<P>{id.checked_sub(3).and_then(|i|PRODUCTS.get(i as usize)).copied()}
fn ingredients(p:P,n:u32)->Option<Stock>{
    let (primary,sticks)=p.ingredients(n)?;
    let mut s=Stock::from([(key(p.input_id())?,primary)]);
    if sticks>0{s.insert(product_key(P::Sticks),sticks);}
    Some(s)
}
fn catalogue()->Vec<Recipe>{
    PRODUCTS.into_iter().map(|p|Recipe{
        id:product_key(p),output:product_key(p),count:p.yield_count(),
        inputs:ingredients(p,p.yield_count()).expect("admitted recipe"),
        station:if p.station(){1}else{0},cost:1
    }).collect()
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Step{pub product:P,pub count:u32}
const MAX_STEPS:usize=24;
fn expand(plan:resources::Plan)->Result<Vec<Step>,Error>{
    let mut result=Vec::new();
    for step in plan.steps{
        let p=by_key(step.recipe).ok_or(Error::Invalid)?;
        let per=64/p.yield_count();
        let mut left=step.batches;
        while left>0{
            if result.len()>=MAX_STEPS{return Err(Error::Budget);}
            let batch=left.min(per);
            result.push(Step{product:p,count:batch*p.yield_count()});
            left-=batch;
        }
    }
    Ok(result)
}
fn solve(stock:&Stock,needed:&Stock,station:bool)->Result<Vec<Step>,Error>{
    let stations=if station{BTreeSet::from([0,1])}else{BTreeSet::from([0])};
    expand(resources::plan(stock,needed,&catalogue(),&stations,4096)?)
}
/// Explicit "craft N" means produce N additional units, even if some exist.
pub fn more(stock:&Stock,p:P,n:u32,station:bool)->Result<Vec<Step>,Error>{
    let req=ingredients(p,n).ok_or(Error::Invalid)?;
    if p.station()&&!station{return Err(Error::Missing);}
    let mut steps=solve(stock,&req,station)?;
    if steps.len()>=MAX_STEPS{return Err(Error::Budget);}
    steps.push(Step{product:p,count:n});
    Ok(steps)
}
/// Stock goal: reuse products already carried; only craft deficits.
pub fn ensure(stock:&Stock,goals:&[(P,u32)],station:bool)->Result<Vec<Step>,Error>{
    let mut req=Stock::new();
    for &(p,n) in goals{
        if n==0||n>64{return Err(Error::Invalid);}
        let total=req.entry(product_key(p)).or_insert(0);
        *total=total.checked_add(n).ok_or(Error::Overflow)?;
        if *total>64{return Err(Error::Invalid);}
    }
    solve(stock,&req,station)
}
/// Construction consumes whole blocks; vanilla planks arrive in groups of four.
/// Split the deficit into legal recipe batches, keeping surplus in storage.
/// Only admit the entire plan when the necessary plain logs are already owned.
pub fn supply_planks(missing:u32,plain_logs:u32)->Result<Vec<Step>,Error>{
    if missing==0{return Ok(Vec::new());}
    let logs=missing.checked_add(3).ok_or(Error::Overflow)?/4;
    if logs>plain_logs{return Err(Error::Missing);}
    let mut left=logs.checked_mul(4).ok_or(Error::Overflow)?;
    let mut steps=Vec::new();
    while left>0{
        if steps.len()>=MAX_STEPS{return Err(Error::Budget);}
        let count=left.min(64);
        steps.push(Step{product:P::Planks,count});
        left-=count;
    }
    Ok(steps)
}
pub fn kit(stone:bool)->[P;3]{
    if stone{[P::StonePick,P::StoneAxe,P::StoneShovel]}else{[P::WoodPick,P::WoodAxe,P::WoodShovel]}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn stock(items:&[(&str,u32)])->Stock{items.iter().map(|(id,n)|(key(id).unwrap(),*n)).collect()}
    // Independent forward simulator verifies dependency order and conservation.
    fn simulate(mut s:Stock,steps:&[Step],station:bool)->Stock{
        for step in steps{
            assert!(!step.product.station()||station);
            assert!(step.count<=64);
            for (id,n) in ingredients(step.product,step.count).unwrap(){
                let count=s.entry(id).or_default();assert!(*count>=n);*count-=n;
            }
            *s.entry(product_key(step.product)).or_default()+=step.count;
        }
        s
    }
    #[test]fn construction_supply_conserves_logs_and_rounds_up(){
        for n in 0..=418{
            let logs=(n+3)/4;
            let plan=supply_planks(n,logs).unwrap();
            let end=simulate(stock(&[("minecraft:oak_log",logs)]),&plan,false);
            assert_eq!(end[&LOG],0);
            assert_eq!(end.get(&product_key(P::Planks)).copied().unwrap_or(0),logs*4);
            if logs>0{assert_eq!(supply_planks(n,logs-1),Err(Error::Missing));}
        }
        assert_eq!(supply_planks(u32::MAX,u32::MAX),Err(Error::Overflow));
        assert_eq!(supply_planks(1537,500),Err(Error::Budget));
    }
    #[test]fn wood_pick_from_raw_logs(){
        let s=stock(&[("minecraft:oak_log",2)]);
        let plan=more(&s,P::WoodPick,1,true).unwrap();
        assert_eq!(plan.last(),Some(&Step{product:P::WoodPick,count:1}));
        let end=simulate(s,&plan,true);
        assert_eq!(end[&product_key(P::WoodPick)],1);
        assert_eq!(end[&product_key(P::Planks)],3);
        assert_eq!(end[&product_key(P::Sticks)],2);
    }
    #[test]fn stone_kit_from_cobble_and_logs(){
        let s=stock(&[("minecraft:oak_log",1),("minecraft:cobblestone",7)]);
        let goals=kit(true).map(|p|(p,1));
        let plan=ensure(&s,&goals,true).unwrap();
        let end=simulate(s,&plan,true);
        for p in kit(true){assert_eq!(end[&product_key(p)],1);}
        assert_eq!(end[&COBBLE],0);
        assert_eq!(end[&product_key(P::Sticks)],2);
    }
    #[test]fn station_required_only_for_missing_tools(){
        let s=stock(&[("minecraft:stone_pickaxe",1)]);
        assert_eq!(ensure(&s,&[(P::StonePick,1)],false),Ok(vec![]));
        assert_eq!(more(&s,P::StonePick,1,false),Err(Error::Missing));
        assert_eq!(ensure(&Stock::new(),&[(P::StonePick,1)],false),Err(Error::Missing));
    }
    #[test]fn existing_goal_is_not_recrafed(){
        let s=stock(&[("minecraft:wooden_pickaxe",1),("minecraft:oak_log",2)]);
        assert_eq!(ensure(&s,&[(P::WoodPick,1)],true),Ok(vec![]));
        let plan=more(&s,P::WoodPick,1,true).unwrap();
        assert_eq!(simulate(s,&plan,true)[&product_key(P::WoodPick)],2);
    }
    #[test]fn high_volume_is_split(){
        let s=stock(&[("minecraft:oak_log",64)]);
        let steps=more(&s,P::Table,64,false).unwrap();
        assert_eq!(steps.iter().filter(|s|s.product==P::Planks).count(),4);
        assert_eq!(simulate(s,&steps,false)[&product_key(P::Table)],64);
    }
    #[test]fn exhaustive_stock_conservation(){
        for logs in 0..=8{for planks in 0..=8{for sticks in 0..=8{for cobble in 0..=8{
            let s=stock(&[("minecraft:oak_log",logs),("minecraft:oak_planks",planks),("minecraft:stick",sticks),("minecraft:cobblestone",cobble)]);
            if let Ok(steps)=ensure(&s,&kit(true).map(|p|(p,1)),true){
                let end=simulate(s.clone(),&steps,true);
                for p in kit(true){assert!(end[&product_key(p)]>=1);}
            }
            if let Ok(steps)=more(&s,P::WoodPick,1,true){
                let end=simulate(s,&steps,true);assert_eq!(end[&product_key(P::WoodPick)],1);
            }
        }}}}
    }
    #[test]fn missing_and_invalid(){
        assert_eq!(more(&Stock::new(),P::StonePick,1,true),Err(Error::Missing));
        assert_eq!(more(&Stock::new(),P::Sticks,3,true),Err(Error::Invalid));
        assert_eq!(ensure(&Stock::new(),&[(P::WoodPick,64),(P::WoodPick,1)],true),Err(Error::Invalid));
    }
    #[test]fn supply_planks_requires_exact_log_count(){for n in 1..=100{let logs=(n+3)/4;assert_eq!(supply_planks(n,logs-1),Err(Error::Missing));}}
    #[test]fn more_rejects_zero_count(){assert_eq!(more(&Stock::new(),P::Planks,0,true),Err(Error::Invalid));}
    #[test]fn more_rejects_excess_count(){assert_eq!(more(&Stock::new(),P::Planks,65,true),Err(Error::Invalid));}
    #[test]fn kit_includes_all_three_tools(){let wood=kit(false);assert_eq!(wood.len(),3);assert!(wood.iter().any(|&p|p==P::WoodPick));assert!(wood.iter().any(|&p|p==P::WoodAxe));assert!(wood.iter().any(|&p|p==P::WoodShovel));let stone=kit(true);assert!(stone.iter().any(|&p|p==P::StonePick));assert!(stone.iter().any(|&p|p==P::StoneAxe));assert!(stone.iter().any(|&p|p==P::StoneShovel));}
    #[test]fn product_key_is_unique_and_stable(){let mut keys=std::collections::BTreeSet::new();for p in P::ALL{keys.insert(product_key(p));}assert_eq!(keys.len(),P::ALL.len());}
}
