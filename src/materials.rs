//! Bounded PT-BR material transfer requests. No inventory mutations.
use crate::construction::Material;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfer {
    Tool { give: bool },
    Material { give: bool, kind: Material, count: u32 },
}
impl Transfer {
    pub fn give(self)->bool {
        match self { Self::Tool{give}|Self::Material{give,..}=>give }
    }
    pub fn count(self)->u32 {
        match self { Self::Tool{..}=>1,Self::Material{count,..}=>count }
    }
    pub fn admits(self,id:&str,available:u32)->bool {
        match self {
            Self::Tool{..}=>available==1&&crate::handover_contract::tool(id),
            Self::Material{kind,count,..}=>count>0&&count<=64&&available>=count
                &&available<=64&&kind_id(kind)==id,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FarmItem{Cane,Piston,Observer,Redstone,Hopper,Chest,Dirt}
impl FarmItem{
    pub fn id(self)->&'static str{match self{Self::Cane=>"minecraft:sugar_cane",Self::Piston=>"minecraft:piston",Self::Observer=>"minecraft:observer",Self::Redstone=>"minecraft:redstone",Self::Hopper=>"minecraft:hopper",Self::Chest=>"minecraft:chest",Self::Dirt=>"minecraft:dirt"}}
    pub fn label(self)->&'static str{match self{Self::Cane=>"canas-de-açúcar",Self::Piston=>"pistões",Self::Observer=>"observadores",Self::Redstone=>"pós de redstone",Self::Hopper=>"funis",Self::Chest=>"baús",Self::Dirt=>"blocos de terra"}}
    pub fn parse(s:&str)->Option<Self>{Some(match s{
        "cana"|"canas"|"cana-de-açúcar"|"canas-de-açúcar"|"cana de açúcar"=>Self::Cane,
        "pistão"|"pistao"|"pistões"|"pistoes"=>Self::Piston,"observador"|"observadores"=>Self::Observer,
        "redstone"|"pó de redstone"|"pós de redstone"=>Self::Redstone,
        "funil"|"funis"=>Self::Hopper,"baú"|"bau"|"baús"|"baus"=>Self::Chest,"terra"|"terras"|"bloco de terra"|"blocos de terra"=>Self::Dirt,_=>return None,
    })}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackRequest { Status, ResumeMeals, IronRepair, Store, Take(Material,u32), Deliver(Material,u32), ReceiveLogs(u32), ReceiveMaterial(Material,u32), ReceiveFood(crate::storage_contract::Kind,u32), ReceiveIron(u32), ReceiveFarm(FarmItem,u32), DeliverFarm(FarmItem,u32), ReceiveKnown(crate::knowledge::Resource,u32), DeliverKnown(crate::knowledge::Resource,u32), CraftPlanks(u32), CraftOther(CraftProduct,u32), DeliverCrafted(CraftProduct,u32), Equip(CraftProduct), StowTool, PrepareMining, PrepareKit }

impl PackRequest {
    /// Explicit offers bind to the selected real source stack at chat receipt.
    pub fn receive_spec(self)->Option<(&'static str,u32)>{
        match self {
            Self::ReceiveLogs(n)=>Some(("minecraft:oak_log",n)),
            Self::ReceiveMaterial(kind,n)=>Some((kind_id(kind),n)),
            Self::ReceiveFood(kind,n) if matches!(kind,crate::storage_contract::Kind::Bread|crate::storage_contract::Kind::CookedBeef)=>Some((kind.id(),n)),
            Self::ReceiveIron(n)=>Some(("minecraft:iron_ingot",n)),
            Self::ReceiveFarm(item,n)=>Some((item.id(),n)),
            Self::ReceiveKnown(item,n)=>Some((item.drop_id(),n)),
            _=>None
        }
    }
}

/// Small, explicit 2x2 recipe catalogue. The live engine matcher remains
/// authoritative; this specification only defines admitted recipes and quantities.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CraftProduct { Planks, Sticks, Table, WoodPick, StonePick, WoodAxe, StoneAxe, WoodShovel, StoneShovel }
impl CraftProduct {
    pub const ALL: [Self; 9] = [Self::Planks, Self::Sticks, Self::Table, Self::WoodPick, Self::StonePick, Self::WoodAxe, Self::StoneAxe, Self::WoodShovel, Self::StoneShovel];
    pub fn input_id(self)->&'static str { match self {Self::Planks=>"minecraft:oak_log",Self::StonePick|Self::StoneAxe|Self::StoneShovel=>"minecraft:cobblestone",_=>"minecraft:oak_planks"} }
    pub fn output_id(self)->&'static str { match self {Self::Planks=>"minecraft:oak_planks",Self::Sticks=>"minecraft:stick",Self::Table=>"minecraft:crafting_table",Self::WoodPick=>"minecraft:wooden_pickaxe",Self::StonePick=>"minecraft:stone_pickaxe",Self::WoodAxe=>"minecraft:wooden_axe",Self::StoneAxe=>"minecraft:stone_axe",Self::WoodShovel=>"minecraft:wooden_shovel",Self::StoneShovel=>"minecraft:stone_shovel"} }
    pub fn recipe(self)->&'static str { match self {Self::Planks=>"oak_planks",Self::Sticks=>"stick",Self::Table=>"crafting_table",Self::WoodPick=>"wooden_pickaxe",Self::StonePick=>"stone_pickaxe",Self::WoodAxe=>"wooden_axe",Self::StoneAxe=>"stone_axe",Self::WoodShovel=>"wooden_shovel",Self::StoneShovel=>"stone_shovel"} }
    pub fn label(self)->&'static str { match self {Self::Planks=>"tábuas de carvalho",Self::Sticks=>"gravetos",Self::Table=>"bancadas de trabalho",Self::WoodPick=>"picaretas de madeira",Self::StonePick=>"picaretas de pedra",Self::WoodAxe=>"machados de madeira",Self::StoneAxe=>"machados de pedra",Self::WoodShovel=>"pás de madeira",Self::StoneShovel=>"pás de pedra"} }
    pub fn mask(self)->[bool;4] { match self {Self::Planks=>[true,false,false,false],Self::Sticks=>[true,false,true,false],Self::Table=>[true,true,true,true],_=>[false;4]} }
    pub fn yield_count(self)->u32 { match self {Self::Planks|Self::Sticks=>4,_=>1} }
    pub fn station(self)->bool{!matches!(self,Self::Planks|Self::Sticks|Self::Table)}
    /// Row-major grid roles: 0 empty, 1 primary ingredient, 2 stick.
    pub fn pattern(self)->Vec<u8>{
        match self{
            Self::WoodPick|Self::StonePick=>vec![1,1,1,0,2,0,0,2,0],
            Self::WoodAxe|Self::StoneAxe=>vec![1,1,0,1,2,0,0,2,0],
            Self::WoodShovel|Self::StoneShovel=>vec![0,1,0,0,2,0,0,2,0],
            _=>self.mask().into_iter().map(u8::from).collect(),
        }
    }
    pub fn ingredients(self,n:u32)->Option<(u32,u32)>{
        let y=self.yield_count();
        if n==0||n>64||n%y!=0{return None;}
        let batches=n/y;let pattern=self.pattern();
        Some((batches.checked_mul(pattern.iter().filter(|&&x|x==1).count() as u32)?,
            batches.checked_mul(pattern.iter().filter(|&&x|x==2).count() as u32)?))
    }
    pub fn input_count(self,n:u32)->Option<u32>{
        self.ingredients(n).map(|(primary,_)|primary)
    }
    pub(crate) fn from_name(s:&str)->Option<Self>{match s{
        "graveto"|"gravetos"=>Some(Self::Sticks),
        "bancada de trabalho"|"bancadas de trabalho"|"mesa de trabalho"|"mesas de trabalho"=>Some(Self::Table),
        "picareta de madeira"|"picaretas de madeira"=>Some(Self::WoodPick),
        "picareta de pedra"|"picaretas de pedra"=>Some(Self::StonePick),
        "machado de madeira"|"machados de madeira"=>Some(Self::WoodAxe),
        "machado de pedra"|"machados de pedra"=>Some(Self::StoneAxe),
        "pá de madeira"|"pás de madeira"=>Some(Self::WoodShovel),
        "pá de pedra"|"pás de pedra"=>Some(Self::StoneShovel),
        _=>None
    }}
}
pub fn parse_pack(s:&str)->Option<PackRequest>{
    match s{
        "o que você tem na mochila"|"como está seu inventário"|"mostre seu inventário"=>return Some(PackRequest::Status),
        "retome sua alimentação"|"retome sua alimentacao"=>return Some(PackRequest::ResumeMeals),
        "repare-se com ferro"|"use uma barra de ferro para se reparar"|"faça autorreparo com ferro"|"faca autorreparo com ferro"=>return Some(PackRequest::IronRepair),
        "guarde os materiais na mochila"|"guarde os materiais da sua mão"=>return Some(PackRequest::Store),
        "guarde sua ferramenta na mochila"|"guarde a ferramenta na mochila"=>return Some(PackRequest::StowTool),
        "prepare uma picareta para minerar"|"se prepare para minerar"|"prepare-se para minerar"|"prepare uma picareta"=>return Some(PackRequest::PrepareMining),
        "prepare ferramentas para mineração"|"prepare suas ferramentas"|"prepare um kit de ferramentas"=>return Some(PackRequest::PrepareKit),
        _=>{}
    }
    if let Some(rest)=s.strip_prefix("equipe ").and_then(|s|s.strip_suffix(" da mochila")){
        let name=rest.strip_prefix("uma ").or_else(||rest.strip_prefix("um ")).or_else(||rest.strip_prefix("a ")).or_else(||rest.strip_prefix("o ")).unwrap_or(rest);
        let product=CraftProduct::from_name(name)?;
        return product.station().then_some(PackRequest::Equip(product));
    }
    if let Some(rest)=s.strip_prefix("receba ").and_then(|s|s.strip_suffix(" da minha mão na mochila")){
        for (i,_) in rest.match_indices(' '){
            if let Some(item)=FarmItem::parse(&rest[i+1..]){let n=crate::language::number(&rest[..i])?;return (1..=64).contains(&n).then_some(PackRequest::ReceiveFarm(item,n));}
            if matches!(&rest[i+1..],"barra de ferro"|"barras de ferro"){
                let n=crate::language::number(&rest[..i])?;
                return (1..=64).contains(&n).then_some(PackRequest::ReceiveIron(n));
            }
            let food=match &rest[i+1..]{"pão"|"pães"=>crate::storage_contract::Kind::Bread,"filé assado"|"filés assados"|"carne assada"=>crate::storage_contract::Kind::CookedBeef,_=>continue};
            let n=crate::language::number(&rest[..i])?;
            return (1..=64).contains(&n).then_some(PackRequest::ReceiveFood(food,n));
        }
        for (i,_) in rest.match_indices(' '){
            let kind=match &rest[i+1..]{
                "tábua de carvalho"|"tábuas de carvalho"=>Material::Oak,
                "pedregulho"|"pedregulhos"=>Material::Cobble,
                _=>continue
            };
            let n=crate::language::number(&rest[..i])?;
            return (1..=64).contains(&n).then_some(PackRequest::ReceiveMaterial(kind,n));
        }
        for (i,_) in rest.match_indices(' '){if let Some(item)=crate::knowledge::by_name(&rest[i+1..]){let n=crate::language::number(&rest[..i])?;return (1..=64).contains(&n).then_some(PackRequest::ReceiveKnown(item,n));}}
    }
    if let Some(n)=s.strip_prefix("receba ").and_then(|s|s.strip_suffix(" troncos de carvalho da minha mão").or_else(||s.strip_suffix(" tronco de carvalho da minha mão"))).and_then(crate::language::number){
        return (1..=64).contains(&n).then_some(PackRequest::ReceiveLogs(n));
    }
    if let Some(n)=s.strip_prefix("fabrique ").and_then(|s|s.strip_suffix(" tábuas de carvalho")).and_then(crate::language::number){
        return (4..=64).contains(&n).then_some(n).filter(|n|n%4==0).map(PackRequest::CraftPlanks);
    }
    if let Some(rest)=s.strip_prefix("fabrique "){
        for (i,_) in rest.match_indices(' '){
            if let Some(product)=CraftProduct::from_name(&rest[i+1..]){
                let n=crate::language::number(&rest[..i])?;
                return product.input_count(n).map(|_|PackRequest::CraftOther(product,n));
            }
        }
    }
    let (s,deliver)=if let Some(s)=s.strip_prefix("retire "){(s,false)}
        else if let Some(s)=s.strip_prefix("me entregue ").or_else(||s.strip_prefix("me dê ")){(s,true)}
        else{return None;};
    let s=s.strip_suffix(" da mochila")?;
    for (idx,_) in s.match_indices(' '){
        if deliver {
            if let Some(item)=FarmItem::parse(&s[idx+1..]){let n=crate::language::number(&s[..idx])?;return (1..=64).contains(&n).then_some(PackRequest::DeliverFarm(item,n));}
            if let Some(product)=CraftProduct::from_name(&s[idx+1..]){
                let n=crate::language::number(&s[..idx])?;
                return (1..=64).contains(&n).then_some(PackRequest::DeliverCrafted(product,n));
            }
        }
        let kind=match &s[idx+1..]{
            "tábua de carvalho"|"tábuas de carvalho"=>Material::Oak,
            "pedregulho"|"pedregulhos"=>Material::Cobble,
            _=>continue
        };
        let n=crate::language::number(&s[..idx])?;
        return (1..=64).contains(&n).then_some(if deliver{PackRequest::Deliver(kind,n)}else{PackRequest::Take(kind,n)});
    }
    if deliver{
        for (i,_) in s.match_indices(' '){if let Some(item)=crate::knowledge::by_name(&s[i+1..]){let n=crate::language::number(&s[..i])?;return (1..=64).contains(&n).then_some(PackRequest::DeliverKnown(item,n));}}
    }
    None
}
pub fn kind_id(k:Material)->&'static str {
    match k { Material::Oak=>"minecraft:oak_planks",Material::Cobble=>"minecraft:cobblestone" }
}
pub fn parse(s:&str)->Option<Transfer> {
    let (verb,rest)=s.split_once(' ')?;
    let give=match verb {"pegue"|"pega"|"receba"=>true,"devolva"|"devolve"=>false,_=>return None};
    // Explicit offer from the held slot only; never infer a permission to harvest.
    let rest=if give {rest.strip_suffix(" da minha mão")?} else {rest};
    let mut found=None;
    for (idx,_) in rest.match_indices(' ') {
        let name=&rest[idx+1..];
        let kind=match name {
            "tábua de carvalho"|"tábuas de carvalho"|"tabua de carvalho"|"tabuas de carvalho"=>Material::Oak,
            "pedregulho"|"pedregulhos"=>Material::Cobble,_=>continue,
        };
        let Some(count)=crate::language::number(&rest[..idx]) else{continue;};
        if !(1..=64).contains(&count){return None;}
        if found.replace((kind,count)).is_some(){return None;}
    }
    let (kind,count)=found?;
    Some(Transfer::Material{give,kind,count})
}
/// Expected counts after moving exactly n; destination must have been empty.
/// Returns None for invalid or insufficient quantities.
pub fn conservation(source:u32,destination:u32,n:u32)->Option<(u32,u32)> {
    if n==0||n>64||source>64||destination!=0||source<n{return None;}
    Some((source-n,n))
}
/// Plan an exact merge of identical material stacks. The native insert remains
/// authoritative for component-specific capacity; a refusal rolls back both slots.
pub fn merge_counts(source:u32,destination:u32,n:u32,compatible:bool)->Option<(u32,u32)> {
    if source==0||source>64||destination>64||n==0||n>source
        ||(destination!=0&&!compatible){return None;}
    let total=destination.checked_add(n)?;
    (total<=64).then_some((source-n,total))
}
/// Pick up as much as fits without destroying the remainder.
pub fn pickup_counts(source:u32,destination:u32,compatible:bool)->Option<(u32,u32,u32)> {
    let n=source.min(64u32.checked_sub(destination)?);
    let (left,total)=merge_counts(source,destination,n,compatible)?;
    Some((n,left,total))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn farm_stock_requires_explicit_offer(){
        assert_eq!(parse_pack("receba 5 canas da minha mão na mochila").and_then(PackRequest::receive_spec),Some(("minecraft:sugar_cane",5)));
        assert_eq!(parse_pack("me entregue 2 observadores da mochila"),Some(PackRequest::DeliverFarm(FarmItem::Observer,2)));
        assert_eq!(parse_pack("receba 4 pistões do baú na mochila"),None);
        assert_eq!(parse_pack("me entregue 5 blocos de terra da mochila"),Some(PackRequest::DeliverFarm(FarmItem::Dirt,5)));
        let sand=crate::knowledge::by_name("areia").unwrap();assert_eq!(parse_pack("me entregue 5 blocos de areia da mochila"),Some(PackRequest::DeliverKnown(sand,5)));
        assert_eq!(parse_pack("receba 3 blocos de areia da minha mão na mochila").and_then(PackRequest::receive_spec),Some(("minecraft:sand",3)));
    }
    #[test]fn explicit_give(){assert_eq!(parse("pegue 15 tábuas de carvalho da minha mão"),Some(Transfer::Material{give:true,kind:Material::Oak,count:15}));}
    #[test]fn exact_return(){assert_eq!(parse("devolva quinze pedregulhos"),Some(Transfer::Material{give:false,kind:Material::Cobble,count:15}));}
    #[test]fn no_implicit_permission(){for x in ["pegue 15 pedregulhos","pegue 15 pedregulhos do baú","não pegue 15 pedregulhos da minha mão"]{assert_eq!(parse(x),None);}}
    #[test]fn refuses_ambiguous(){for x in ["pegue 0 pedregulhos da minha mão","pegue 65 pedregulhos da minha mão","pegue 15 pedras da minha mão","pegue 15 pedregulhos e 2 tábuas da minha mão","devolva -1 pedregulho","devolva 1.5 pedregulho","devolva 1 stack"]{assert_eq!(parse(x),None);}}
    #[test]fn exact_id(){let t=parse("devolva 15 pedregulhos").unwrap();assert!(t.admits("minecraft:cobblestone",16));assert!(!t.admits("minecraft:stone",16));assert!(!t.admits("minecraft:cobblestone",14));}
    #[test]fn split_conserves(){for s in 1..=64{for n in 1..=s{let (a,b)=conservation(s,0,n).unwrap();assert_eq!(a+b,s);assert_eq!(b,n);}}}
    #[test]fn invalid_counts(){for (s,d,n) in [(10,1,5),(10,0,11),(10,0,0),(65,0,1),(64,0,65),(0,0,1)]{assert_eq!(conservation(s,d,n),None);}}
    #[test]fn pack_requests_are_explicit(){
        assert_eq!(parse_pack("guarde os materiais na mochila"),Some(PackRequest::Store));
        assert_eq!(parse_pack("retire quinze pedregulhos da mochila"),Some(PackRequest::Take(Material::Cobble,15)));
        assert_eq!(parse_pack("mostre seu inventário"),Some(PackRequest::Status));
        for s in ["não guarde os materiais na mochila","retire 0 pedregulho da mochila","retire 65 pedregulhos da mochila","retire 15 diamantes da mochila","retire 15 pedregulhos do baú","retire 15 pedregulhos da mochila e jogue fora"]{
            assert_eq!(parse_pack(s),None);
        }
    }
    #[test]fn craft_requests_are_bounded(){
        assert_eq!(parse_pack("receba dez troncos de carvalho da minha mão"),Some(PackRequest::ReceiveLogs(10)));
        assert_eq!(parse_pack("fabrique sessenta e quatro tábuas de carvalho"),Some(PackRequest::CraftPlanks(64)));
        for s in ["fabrique 0 tábuas de carvalho","fabrique 5 tábuas de carvalho","fabrique 68 tábuas de carvalho","receba 65 troncos de carvalho da minha mão","receba 2 troncos de carvalho do baú","não fabrique 4 tábuas de carvalho"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn direct_stock_offers_require_explicit_destination(){
        assert_eq!(parse_pack("receba sessenta e quatro tábuas de carvalho da minha mão na mochila"),Some(PackRequest::ReceiveMaterial(Material::Oak,64)));
        assert_eq!(parse_pack("receba quinze pedregulhos da minha mão na mochila").and_then(PackRequest::receive_spec),Some(("minecraft:cobblestone",15)));
        assert_eq!(parse_pack("receba duas barras de ferro da minha mão na mochila"),Some(PackRequest::ReceiveIron(2)));
        assert_eq!(PackRequest::ReceiveIron(2).receive_spec(),Some(("minecraft:iron_ingot",2)));
        assert_eq!(parse_pack("repare-se com ferro"),Some(PackRequest::IronRepair));
        assert_eq!(PackRequest::ReceiveLogs(8).receive_spec(),Some(("minecraft:oak_log",8)));
        assert_eq!(PackRequest::Status.receive_spec(),None);
        for s in ["receba 15 pedregulhos da minha mão","receba 15 pedregulhos do baú na mochila","receba 65 pedregulhos da minha mão na mochila","não receba 15 pedregulhos da minha mão na mochila"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn autonomous_crafting_goals(){
        assert_eq!(parse_pack("prepare uma picareta para minerar"),Some(PackRequest::PrepareMining));
        assert_eq!(parse_pack("prepare um kit de ferramentas"),Some(PackRequest::PrepareKit));
        for s in ["não prepare uma picareta para minerar","prepare uma picareta para minerar e destrua a casa","prepare ferramentas do baú"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn equipment_requests_require_real_tool_and_source(){
        assert_eq!(parse_pack("equipe uma picareta de pedra da mochila"),Some(PackRequest::Equip(CraftProduct::StonePick)));
        assert_eq!(parse_pack("guarde sua ferramenta na mochila"),Some(PackRequest::StowTool));
        for s in ["equipe uma bancada de trabalho da mochila","equipe uma picareta de pedra","não equipe uma picareta de pedra da mochila","equipe duas picaretas de pedra da mochila"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn tool_ingredients_and_station(){
        for p in [CraftProduct::WoodPick,CraftProduct::StonePick,CraftProduct::WoodAxe,CraftProduct::StoneAxe]{
            assert!(p.station());assert_eq!(p.ingredients(3),Some((9,6)));assert_eq!(p.pattern().len(),9);
        }
        assert_eq!(CraftProduct::StoneShovel.ingredients(2),Some((2,4)));
        assert_eq!(CraftProduct::WoodPick.ingredients(0),None);
        assert_eq!(CraftProduct::StonePick.ingredients(65),None);
        assert_eq!(parse_pack("fabrique uma picareta de pedra"),Some(PackRequest::CraftOther(CraftProduct::StonePick,1)));
        assert_eq!(parse_pack("me entregue um machado de madeira da mochila"),Some(PackRequest::DeliverCrafted(CraftProduct::WoodAxe,1)));
    }
    #[test]fn recipe_grid_and_counts(){
        assert_eq!(CraftProduct::Sticks.mask(),[true,false,true,false]);
        assert_eq!(CraftProduct::Table.mask(),[true;4]);
        for n in 0..=65 {
            assert_eq!(CraftProduct::Planks.input_count(n),if n>0&&n<=64&&n%4==0{Some(n/4)}else{None});
            assert_eq!(CraftProduct::Sticks.input_count(n),if n>0&&n<=64&&n%4==0{Some(n/2)}else{None});
            assert_eq!(CraftProduct::Table.input_count(n),if n>0&&n<=64{Some(n*4)}else{None});
        }
        assert_eq!(CraftProduct::Table.input_count(u32::MAX),None);
    }
    #[test]fn additional_crafting_and_delivery(){
        assert_eq!(parse_pack("fabrique oito gravetos"),Some(PackRequest::CraftOther(CraftProduct::Sticks,8)));
        assert_eq!(parse_pack("fabrique uma bancada de trabalho"),Some(PackRequest::CraftOther(CraftProduct::Table,1)));
        assert_eq!(parse_pack("me entregue três gravetos da mochila"),Some(PackRequest::DeliverCrafted(CraftProduct::Sticks,3)));
        assert_eq!(parse_pack("me dê uma bancada de trabalho da mochila"),Some(PackRequest::DeliverCrafted(CraftProduct::Table,1)));
        for s in ["fabrique 3 gravetos","fabrique 0 bancadas de trabalho","fabrique 65 bancadas de trabalho","não fabrique 4 gravetos","me entregue 2 gravetos","me entregue 2 gravetos do baú","retire 2 gravetos da mochila"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn delivery_requires_exact_explicit_source(){
        assert_eq!(parse_pack("me entregue quinze pedregulhos da mochila"),Some(PackRequest::Deliver(Material::Cobble,15)));
        assert_eq!(parse_pack("me dê 64 tábuas de carvalho da mochila"),Some(PackRequest::Deliver(Material::Oak,64)));
        for s in ["me entregue 65 pedregulhos da mochila","me entregue 0 pedregulho da mochila","me entregue 15 pedregulhos","não me entregue 15 pedregulhos da mochila","me entregue 15 pedregulhos do baú"]{assert_eq!(parse_pack(s),None);}
    }
    #[test]fn merged_counts_exhaustive(){
        for s in 1..=64 {for d in 0..=64 {for n in 1..=s {
            let result=merge_counts(s,d,n,true);
            assert_eq!(result.is_some(),d+n<=64);
            if let Some((left,total))=result{assert_eq!(left+total,s+d);}
        }}}
    }
    #[test]fn partial_pickup_preserves_remainder(){
        assert_eq!(pickup_counts(32,48,true),Some((16,16,64)));
        assert_eq!(pickup_counts(16,48,true),Some((16,0,64)));
        assert_eq!(pickup_counts(16,64,true),None);
        assert_eq!(pickup_counts(16,1,false),None);
        assert_eq!(pickup_counts(16,0,false),Some((16,0,16)));
    }
    #[test]fn refuses_invalid_merge(){
        for (s,d,n) in [(0,0,0),(65,0,1),(1,65,1),(1,0,2),(1,0,0),(u32::MAX,1,1)]{
            assert_eq!(merge_counts(s,d,n,true),None);
        }
        assert_eq!(merge_counts(12,1,1,false),None);
    }
    #[test]fn tool_unchanged(){let t=Transfer::Tool{give:true};assert!(t.admits("minecraft:iron_axe",1));assert!(!t.admits("minecraft:iron_axe",2));assert!(!t.admits("minecraft:oak_planks",1));}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Search { Wood, Stone }
impl Search {
    pub fn recall(s:&str)->Option<Self>{match s{
        "onde você viu madeira"|"onde voce viu madeira"|"lembra onde viu madeira"=>Some(Self::Wood),
        "onde você viu pedra"|"onde voce viu pedra"|"lembra onde viu pedra"=>Some(Self::Stone),_=>None,
    }}
    pub fn parse(s:&str)->Option<Self>{
        match s{
            "procure madeira"|"procure carvalho"|"tem madeira por aqui"|"você vê madeira" =>Some(Self::Wood),
            "procure pedra"|"tem pedra por aqui"|"você vê pedra" =>Some(Self::Stone),
            _=>None,
        }
    }
    pub fn matches(self,id:&str)->bool{
        match self{Self::Wood=>matches!(id,"minecraft:oak_log"|"minecraft:oak_wood"),
            Self::Stone=>matches!(id,"minecraft:stone"|"minecraft:cobblestone")}
    }
    pub fn label(self)->&'static str{match self{Self::Wood=>"carvalho",Self::Stone=>"pedra"}}
}
/// A 75-degree horizontal and 50-degree vertical sample of the current field of view.
/// All 25 rays have the same maximum length; first hits only.
pub fn rays(eye:[f64;3],yaw:f64,pitch:f64)->Option<Vec<[f64;3]>>{
    if !eye.iter().all(|x|x.is_finite())||!yaw.is_finite()||!pitch.is_finite(){return None;}
    let mut out=Vec::with_capacity(25);
    for dy in [-37.5,-18.75,0.,18.75,37.5] {
        for dp in [-25.,-12.5,0.,12.5,25.] {
            let y=(yaw+dy).to_radians();
            let p=(pitch+dp).clamp(-89.,89.).to_radians();
            out.push([eye[0]-8.*y.sin()*p.cos(),eye[1]-8.*p.sin(),eye[2]+8.*y.cos()*p.cos()]);
        }
    }
    Some(out)
}
#[cfg(test)]
mod survey_tests{
    use super::*;
    #[test]fn recall_is_distinct_from_scan(){assert_eq!(Search::recall("onde você viu madeira"),Some(Search::Wood));assert_eq!(Search::recall("procure madeira"),None);assert_eq!(Search::recall("não lembra onde viu madeira"),None);}
    #[test]fn range_and_count(){let eye=[0.,64.,0.];let a=rays(eye,0.,0.).unwrap();assert_eq!(a.len(),25);for t in a{let d=t.into_iter().zip(eye).map(|(x,y)|(x-y).powi(2)).sum::<f64>().sqrt();assert!((d-8.).abs()<1e-9);}}
    #[test]fn facing_matches_minecraft(){let a=rays([0.;3],90.,0.).unwrap();assert!((a[12][0]+8.).abs()<1e-9);assert!(a[12][2].abs()<1e-9);}
    #[test]fn invalid_pose_refused(){assert!(rays([0.;3],f64::NAN,0.).is_none());assert!(rays([0.,f64::INFINITY,0.],0.,0.).is_none());}
    #[test]fn exact_observation(){assert!(Search::Wood.matches("minecraft:oak_log"));assert!(!Search::Wood.matches("minecraft:oak_planks"));assert!(!Search::Stone.matches("minecraft:diamond_ore"));assert!(Search::parse("não procure madeira").is_none());}
    #[test]fn search_parse_rejects_negation(){assert_eq!(Search::parse("não procure pedra"),None);assert_eq!(Search::parse("não tem madeira por aqui"),None);}
    #[test]fn search_recall_rejects_negation(){assert_eq!(Search::recall("não lembra onde viu pedra"),None);}
}

#[cfg(test)]mod food_tests{use super::*;#[test]fn receive_food_exact(){assert_eq!(parse_pack("receba 2 pães da minha mão na mochila").and_then(PackRequest::receive_spec),Some(("minecraft:bread",2)));assert!(parse_pack("receba 2 pães do baú na mochila").is_none());}}
