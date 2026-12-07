//! Exact local container requests; pure slot planning.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Container{Chest,Barrel}
impl Container{
    pub fn block(self)->&'static str{match self{Self::Chest=>"minecraft:chest",Self::Barrel=>"minecraft:barrel"}}
    pub fn label(self)->&'static str{match self{Self::Chest=>"baú",Self::Barrel=>"barril"}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Logs,Planks,Cobble,Stick,Bread,CookedBeef,Iron}
impl Kind{
    pub const ALL:[Self;7]=[Self::Logs,Self::Planks,Self::Cobble,Self::Stick,Self::Bread,Self::CookedBeef,Self::Iron];
    pub fn id(self)->&'static str{match self{Self::Logs=>"minecraft:oak_log",Self::Planks=>"minecraft:oak_planks",Self::Cobble=>"minecraft:cobblestone",Self::Stick=>"minecraft:stick",Self::Bread=>"minecraft:bread",Self::CookedBeef=>"minecraft:cooked_beef",Self::Iron=>"minecraft:iron_ingot"}}
    pub fn label(self)->&'static str{match self{Self::Logs=>"troncos de carvalho",Self::Planks=>"tábuas de carvalho",Self::Cobble=>"pedregulhos",Self::Stick=>"gravetos",Self::Bread=>"pães",Self::CookedBeef=>"filés assados",Self::Iron=>"barras de ferro"}}
    fn parse(s:&str)->Option<Self>{match s{
        "tronco de carvalho"|"troncos de carvalho"=>Some(Self::Logs),"tábua de carvalho"|"tábuas de carvalho"=>Some(Self::Planks),
        "pedregulho"|"pedregulhos"=>Some(Self::Cobble),"graveto"|"gravetos"=>Some(Self::Stick),"pão"|"pães"=>Some(Self::Bread),
        "filé assado"|"filés assados"|"carne assada"=>Some(Self::CookedBeef),"barra de ferro"|"barras de ferro"=>Some(Self::Iron),_=>None
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Inspect,Withdraw(Kind,u32),Deposit(Kind,u32)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Request{pub container:Container,pub action:Action}
pub fn parse(s:&str)->Option<Request>{
    for (label,container) in [("baú",Container::Chest),("barril",Container::Barrel)]{
        if s==format!("examine o {label} que estou olhando")||s==format!("o que tem no {label} que estou olhando"){return Some(Request{container,action:Action::Inspect});}
        for (verb,prep,take) in [("pegue ","do",true),("retire ","do",true),("guarde ","no",false),("deposite ","no",false)]{
            let suffix=format!(" {prep} {label} que estou olhando");
            let Some(body)=s.strip_prefix(verb).and_then(|v|v.strip_suffix(suffix.as_str()))else{continue;};
            for (i,_) in body.match_indices(' '){
                let Some(kind)=Kind::parse(&body[i+1..])else{continue;};
                let n=crate::language::number(&body[..i])?;
                if !(1..=64).contains(&n){return None;}
                return Some(Request{container,action:if take{Action::Withdraw(kind,n)}else{Action::Deposit(kind,n)}});
            }
        }
    }
    None
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Slot{Empty{capacity:u32},Matching{count:u32,capacity:u32},Other}
pub fn changes(slots:&[Slot],n:u32,take:bool)->Option<Vec<(usize,u32)>>{
    if !(1..=64).contains(&n)||slots.len()>54{return None;}
    let mut left=n;let mut result=Vec::new();
    for pass in [0,1]{for (i,s) in slots.iter().enumerate(){
        if left==0{break;}
        let available=match (*s,pass,take){
            (Slot::Matching{count,..},0,true)=>count,
            (Slot::Matching{count,capacity},0,false)=>capacity.saturating_sub(count),
            (Slot::Empty{capacity},1,false)=>capacity,_=>0,
        }.min(64);
        let amount=left.min(available);if amount>0{result.push((i,amount));left-=amount;}
    }}
    (left==0).then_some(result)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn explicit(){
        assert_eq!(parse("pegue 15 pedregulhos do baú que estou olhando"),Some(Request{container:Container::Chest,action:Action::Withdraw(Kind::Cobble,15)}));
        assert_eq!(parse("guarde 4 pães no barril que estou olhando"),Some(Request{container:Container::Barrel,action:Action::Deposit(Kind::Bread,4)}));
        for s in ["pegue 0 pães do baú que estou olhando","pegue 65 pães do baú que estou olhando","pegue 2 pães do baú","pegue 2 diamantes do baú que estou olhando"]{assert_eq!(parse(s),None);}
    }
    #[test]fn fill_existing(){
        let s=[Slot::Empty{capacity:64},Slot::Other,Slot::Matching{count:60,capacity:64}];
        assert_eq!(changes(&s,7,false),Some(vec![(2,4),(0,3)]));assert_eq!(changes(&s,61,true),None);assert_eq!(changes(&s,60,true),Some(vec![(2,60)]));
    }
    #[test]fn exact_or_nothing(){
        assert_eq!(changes(&[Slot::Matching{count:3,capacity:64},Slot::Matching{count:5,capacity:64}],7,true),Some(vec![(0,3),(1,4)]));
        assert_eq!(changes(&[Slot::Empty{capacity:1}],2,false),None);assert_eq!(changes(&[Slot::Other],1,true),None);
    }
}
