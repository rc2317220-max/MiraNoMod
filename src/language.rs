//! R07: typed semantic grammar and scoped short-term conversation memory.
//! Never stores raw chat, grants permissions or executes world mutations.
use crate::{construction::{Design,Material,Shape,Blueprint,Phase},materials::Search};
use std::collections::VecDeque;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Draft {pub shape:Shape,pub material:Option<Material>,pub size:Option<(u8,u8)>}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Patch {pub material:Option<Material>,pub size:Option<(u8,u8)>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Query {Status,Survey(Search),Recall(Search),Project,Task}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Request {Draft(Draft),Revise(Patch),Compare(Patch),Review,Advice,FitActual,FitBudget(u32),Forget,RecallLast,SurveyLast,Capabilities,Batch([Option<Query>;3])}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Outcome {Ready(Design),Compare(Design,Design),Advice(Design),Fit(Design,Option<u32>),NeedMaterial,NeedSize(Shape),NoProject,InvalidSize(Shape),Forgot,Resource(Query),NoResource,Capabilities,Batch([Option<Query>;3])}

fn mat(s:&str)->Option<Material>{match s{"madeira"|"carvalho"|"tábuas de carvalho"|"tabuas de carvalho"=>Some(Material::Oak),"pedregulho"=>Some(Material::Cobble),_=>None}}
fn shape(s:&str)->Option<Shape>{match s{"casa"|"abrigo"=>Some(Shape::Shelter),"muro"=>Some(Shape::Wall),"plataforma"=>Some(Shape::Platform),_=>None}}
/// Exact cardinal words, including compound Portuguese numbers. No signs, decimals, estimates.
pub fn number(s:&str)->Option<u32>{
    if !s.is_empty()&&s.len()<=2&&s.bytes().all(|c|c.is_ascii_digit()){return s.parse().ok();}
    let unit=|s:&str|Some(match s{"um"|"uma"=>1,"dois"|"duas"=>2,"três"|"tres"=>3,"quatro"=>4,"cinco"=>5,"seis"=>6,"sete"=>7,"oito"=>8,"nove"=>9,_=>return None});
    let direct=match s{"zero"=>Some(0),"dez"=>Some(10),"onze"=>Some(11),"doze"=>Some(12),"treze"=>Some(13),"catorze"|"quatorze"=>Some(14),"quinze"=>Some(15),"dezesseis"=>Some(16),"dezessete"=>Some(17),"dezoito"=>Some(18),"dezenove"=>Some(19),_=>unit(s)};
    if direct.is_some(){return direct;}
    let (t,u)=s.split_once(" e ").map_or((s,None),|(t,u)|(t,Some(u)));
    let tens=match t{"vinte"=>20,"trinta"=>30,"quarenta"=>40,"cinquenta"=>50,"sessenta"=>60,"setenta"=>70,"oitenta"=>80,"noventa"=>90,_=>return None};
    Some(tens+match u{None=>0,Some(x)=>unit(x)?})
}
fn dimensions(s:&str)->Option<(u8,u8)>{
    let s=s.strip_suffix(" blocos").unwrap_or(s);
    let (a,b)=s.split_once(" por ").or_else(||s.split_once('×')).or_else(||s.split_once('x'))?;
    Some((u8::try_from(number(a.trim())?).ok()?,u8::try_from(number(b.trim())?).ok()?))
}
fn patch(s:&str)->Option<Patch>{
    let s=s.strip_prefix("de ").unwrap_or(s);
    if let Some(m)=mat(s){return Some(Patch{material:Some(m),size:None});}
    if let Some(size)=dimensions(s){return Some(Patch{material:None,size:Some(size)});}
    if let Some((size,name))=s.split_once(" de "){
        if let (Some(size),Some(material))=(dimensions(size),mat(name)){return Some(Patch{material:Some(material),size:Some(size)});}
    }
    // Match known material prefixes, then require the entire remainder to be dimensions.
    for name in ["tábuas de carvalho","tabuas de carvalho","madeira","carvalho","pedregulho"] {
        if let Some(tail)=s.strip_prefix(name).and_then(|x|x.strip_prefix(' ')){
            return Some(Patch{material:mat(name),size:Some(dimensions(tail)?)});
        }
    }
    None
}
fn draft(s:&str)->Option<Draft>{
    let rest=["quero construir ","me ajude a planejar ","gostaria de planejar ","planeje ","projete ","construa ","preciso de ","faça um projeto de ","faça "]
        .iter().find_map(|p|s.strip_prefix(p))?;
    let rest=rest.strip_prefix("uma ").or_else(||rest.strip_prefix("um ")).unwrap_or(rest);
    let (first,tail)=rest.split_once(' ').unwrap_or((rest,""));
    let shape=shape(first)?;
    if tail.is_empty(){return Some(Draft{shape,material:None,size:None});}
    let p=patch(tail)?;
    Some(Draft{shape,material:p.material,size:p.size})
}
fn query(s:&str)->Option<Query>{
    let s=s.trim_matches(|c:char|c.is_whitespace()||matches!(c,','|'.'|'?'|'!'));
    let s=s.strip_prefix("me diga ").unwrap_or(s);
    if matches!(s,"como você está"|"como voce esta"|"qual é sua vida"|"quanto de vida você tem"){return Some(Query::Status);}
    if matches!(s,"quanto falta"|"quantos blocos preciso"|"quanto material preciso"|"quanto custa o projeto"|"mostre o projeto"){return Some(Query::Project);}
    if matches!(s,"como está a tarefa"|"como vai a tarefa"){return Some(Query::Task);}
    Search::parse(s).map(Query::Survey).or_else(||Search::recall(s).map(Query::Recall))
}
pub fn parse(s:&str)->Option<Request>{
    if let Some(d)=draft(s){return Some(Request::Draft(d));}
    for prefix in ["e se fosse ","e se fosse de ","compare com "] {
        if let Some(t)=s.strip_prefix(prefix){return patch(t).map(Request::Compare);}
    }
    for prefix in ["mude para ","troque para ","faça de ","use ","aumente para ","reduza para "] {
        if let Some(t)=s.strip_prefix(prefix){return patch(t).map(Request::Revise);}
    }
    if let Some(p)=patch(s){return Some(Request::Revise(p));}
    if let Some(n)=s.strip_prefix("adapte o projeto para ").and_then(|s|s.strip_suffix(" blocos")){
        let n=number(n).or_else(||if n.len()<=4&&n.bytes().all(|b|b.is_ascii_digit()){n.parse().ok()}else{None})?;
        return (1..=1024).contains(&n).then_some(Request::FitBudget(n));
    }
    match s{
        "qual material você recomenda"|"compare os materiais"|"qual material falta menos"=>return Some(Request::Advice),
        "adapte o projeto ao seu estoque"|"adapte ao que você tem"=>return Some(Request::FitActual),
        "quanto falta"|"quantos blocos preciso"|"quanto material preciso"|"quanto custa o projeto"|"mostre o projeto"=>return Some(Request::Review),
        "esqueça o projeto"|"esqueca o projeto"|"descarte o projeto"=>return Some(Request::Forget),
        "onde você viu isso"|"onde voce viu isso"|"onde era mesmo"=>return Some(Request::RecallLast),
        "procure novamente"|"procure isso de novo"=>return Some(Request::SurveyLast),
        "o que você sabe fazer"|"o que voce sabe fazer"|"o que você consegue fazer"=>return Some(Request::Capabilities),
        _=>{}
    }
    // Entire clause sequence must be supported and read-only. No partial execution.
    // The query grammar is separate from the mutation grammar, so a forbidden
    // second clause cannot be hidden behind a recognized first clause.
    let normalized=s.replace(" e depois ",";").replace(" e ",";");
    if !normalized.contains(';'){return None;}
    let mut queries=[None;3];let mut n=0;
    for part in normalized.split(';'){
        if n==3{return None;}
        queries[n]=Some(query(part)?);n+=1;
    }
    (n>=2).then_some(Request::Batch(queries))
}

#[derive(Clone,Copy,Debug,Default)]
pub struct Context {draft:Option<Draft>,last_resource:Option<Search>}
impl Context{
    pub fn remember(&mut self,d:Design){self.draft=Some(Draft{shape:d.shape,material:Some(d.material),size:Some((d.width,d.depth))});}
    pub fn resource(&mut self,s:Search){self.last_resource=Some(s);}
    fn outcome(d:Draft)->Outcome{
        if let Some((width,depth))=d.size {
            if Blueprint::generate(Design{shape:d.shape,material:Material::Oak,width,depth},1,[0;3]).is_none(){return Outcome::InvalidSize(d.shape);}
        }
        let Some(m)=d.material else{return Outcome::NeedMaterial;};
        let Some((width,depth))=d.size else{return Outcome::NeedSize(d.shape);};
        let d=Design{shape:d.shape,material:m,width,depth};
        if Blueprint::generate(d,1,[0;3]).is_none(){Outcome::InvalidSize(d.shape)}else{Outcome::Ready(d)}
    }
    pub fn apply(&mut self,r:Request)->Outcome{
        match r{
            Request::Draft(d)=>{let o=Self::outcome(d);if !matches!(o,Outcome::InvalidSize(_)){self.draft=Some(d);}o},
            Request::Revise(p)|Request::Compare(p)=>{
                let Some(old)=self.draft else{return Outcome::NoProject;};
                let d=Draft{shape:old.shape,material:p.material.or(old.material),size:p.size.or(old.size)};
                let result=Self::outcome(d);
                if matches!(r,Request::Compare(_)){
                    return match (Self::outcome(old),result){(Outcome::Ready(a),Outcome::Ready(b))=>Outcome::Compare(a,b),(Outcome::Ready(_),o)=>o,(o,_)=>o};
                }
                if !matches!(result,Outcome::InvalidSize(_)){self.draft=Some(d);}result
            },
            Request::Review=>self.draft.map_or(Outcome::NoProject,Self::outcome),
            Request::Advice=>match self.draft.map_or(Outcome::NoProject,Self::outcome){Outcome::Ready(d)=>Outcome::Advice(d),o=>o},
            Request::FitActual|Request::FitBudget(_)=>match self.draft.map_or(Outcome::NoProject,Self::outcome){
                Outcome::Ready(d)=>Outcome::Fit(d,if let Request::FitBudget(n)=r{Some(n)}else{None}),o=>o,
            },
            Request::Forget=>{self.draft=None;Outcome::Forgot},
            Request::RecallLast=>self.last_resource.map_or(Outcome::NoResource,|s|Outcome::Resource(Query::Recall(s))),
            Request::SurveyLast=>self.last_resource.map_or(Outcome::NoResource,|s|Outcome::Resource(Query::Survey(s))),
            Request::Capabilities=>Outcome::Capabilities,
            Request::Batch(q)=>Outcome::Batch(q),
        }
    }
}
/// Context is scoped to the authenticated session, world/level and body UUID.
/// Expiry is wall-clock, not an advancing world clock. No raw utterances stored.
pub struct Store<K>{entries:VecDeque<(K,Context,u64)>}
impl<K:Eq> Store<K>{
    pub fn new()->Self{Self{entries:VecDeque::new()}}
    pub fn clear(&mut self){self.entries.clear();}
    pub fn retain(&mut self,mut f:impl FnMut(&K)->bool){self.entries.retain(|(k,_,_)|f(k));}
    pub fn with<R>(&mut self,key:K,now:u64,f:impl FnOnce(&mut Context)->R)->R{
        self.entries.retain(|(_,_,t)|now>=*t&&now-*t<120_000);
        let mut c=self.entries.iter().position(|(k,_,_)|k==&key).and_then(|i|self.entries.remove(i)).map_or(Context::default(),|(_,c,_)|c);
        let out=f(&mut c);
        if self.entries.len()>=32{self.entries.pop_front();}
        self.entries.push_back((key,c,now));out
    }
}
/// Analytical count of a valid blueprint, cross-checked exhaustively against its geometry.
fn count(d:Design)->Option<u32>{
    let (w,h)=(u32::from(d.width),u32::from(d.depth));
    match d.shape{
        Shape::Shelter if (5..=12).contains(&w)&&(5..=12).contains(&h)=>Some(2*w*h+6*(w+h)-14),
        Shape::Wall if (1..=12).contains(&w)&&(1..=4).contains(&h)=>Some(w*h),
        Shape::Platform if (1..=12).contains(&w)&&(1..=12).contains(&h)=>Some(w*h),
        _=>None,
    }
}
/// Search bounded dimensions without generating hundreds of block meshes.
/// Maximize useful area, then minimize distortion relative to the original
/// proportions. Never enlarge or change shape/material without permission.
pub fn fit(d:Design,budget:u32)->Option<Design>{
    count(d)?;
    let mut best:Option<((u32,std::cmp::Reverse<u32>,u8,u8),Design)>=None;
    for width in 1..=d.width{for depth in 1..=d.depth{
        let c=Design{width,depth,..d};let Some(n)=count(c)else{continue;};if n>budget{continue;}
        let area=u32::from(width)*u32::from(depth);
        let distortion=(u32::from(width)*u32::from(d.depth)).abs_diff(u32::from(depth)*u32::from(d.width));
        let rank=(area,std::cmp::Reverse(distortion),width,depth);
        if best.as_ref().is_none_or(|(old,_)|rank>*old){best=Some((rank,c));}
    }}
    best.map(|(_,d)|d)
}
pub fn min_cost(shape:Shape)->u32{match shape{Shape::Shelter=>96,Shape::Wall|Shape::Platform=>1}}
pub fn advice(d:Design,oak:Option<u32>,cobble:Option<u32>)->Option<String>{
    let n=count(d)?;
    let (Some(o),Some(c))=(oak,cobble)else{return Some("Não posso recomendar um material sem confirmar ambos os estoques.".into());};
    let (a,b)=(n.saturating_sub(o),n.saturating_sub(c));
    let conclusion=if a<b{"Carvalho exige menos blocos adicionais."}else if b<a{"Pedregulho exige menos blocos adicionais."}else{"Ambos exigem a mesma quantidade adicional; mantenho o material atual até termos mais informações."};
    Some(format!("A geometria exige {n} blocos em qualquer material. Pelo estoque físico confirmado, faltam {a} tábuas de carvalho ou {b} pedregulhos. {conclusion} Não confirmei custos de coleta, resistência ou disponibilidade externa; não alterei o projeto."))
}
/// Pure quantities from actual blueprint, never a claim of completed work.
pub fn estimate(d:Design,stock:Option<u32>)->Option<String>{
    let b=Blueprint::generate(d,1,[0;3])?;
    let count=b.blocks.len() as u32;
    let phases=[Phase::Foundation,Phase::Walls,Phase::Roof].map(|p|b.blocks.values().filter(|t|t.phase==p).count());
    let supply=match stock{Some(s)=>format!("Tenho {s} blocos desse material no estoque físico confirmado. Faltam {} para partir do zero.",count.saturating_sub(s)),None=>"Não confirmei o estoque físico.".into()};
    let logs=if d.material==Material::Oak{format!(" Se todas as tábuas forem feitas de troncos de carvalho, são {} troncos para o projeto inteiro, sem outras receitas.",count.div_ceil(4))}else{String::new()};
    Some(format!("Projeto {} por {}: {count} blocos de {} (piso/base {}, paredes {}, teto {}). {supply}{logs} Este cálculo do projeto inteiro não comprova colocação nem progresso de obra. Consulte o estado da tarefa para ver o andamento.",d.width,d.depth,d.material.label(),phases[0],phases[1],phases[2]))
}

#[cfg(test)] mod tests{
 use super::*;
 fn r(s:&str)->Request{parse(s).unwrap()}
 fn ready(o:Outcome)->Design{if let Outcome::Ready(d)=o{d}else{panic!("{o:?}")}}
 #[test]fn numbers(){for (s,n) in [("uma",1),("quatorze",14),("vinte e três",23),("sessenta e quatro",64),("99",99)]{assert_eq!(number(s),Some(n));}for s in ["-1","1.5","dez e um","20 e dois","vinte e zero","100","uns dez"]{assert_eq!(number(s),None);}}
 #[test]fn slots(){let mut c=Context::default();assert_eq!(c.apply(r("quero construir uma casa")),Outcome::NeedMaterial);assert_eq!(c.apply(r("de madeira")),Outcome::NeedSize(Shape::Shelter));let d=ready(c.apply(r("sete por cinco")));assert_eq!((d.width,d.depth,d.material),(7,5,Material::Oak));}
 #[test]fn full_natural(){let mut c=Context::default();let d=ready(c.apply(r("me ajude a planejar um abrigo de carvalho 7 por 5 blocos")));assert_eq!(d.shape,Shape::Shelter);}
 #[test]fn flexible_slot_order(){let mut c=Context::default();let d=ready(c.apply(r("faça uma casa 7x5 de madeira")));assert_eq!((d.width,d.depth,d.material),(7,5,Material::Oak));}
 #[test]fn dimensions_first(){let mut c=Context::default();assert_eq!(c.apply(r("planeje uma casa 7x5")),Outcome::NeedMaterial);assert_eq!(ready(c.apply(r("de pedregulho"))).material,Material::Cobble);}
 #[test]fn revise_preserves(){let mut c=Context::default();let a=ready(c.apply(r("planeje uma casa de madeira 7x5")));let b=ready(c.apply(r("mude para pedregulho")));assert_eq!((a.width,a.depth,a.shape),(b.width,b.depth,b.shape));assert_eq!(b.material,Material::Cobble);}
 #[test]fn compare_does_not_mutate(){let mut c=Context::default();let a=ready(c.apply(r("planeje uma casa de madeira 7x5")));let Outcome::Compare(old,new)=c.apply(r("e se fosse de pedregulho 8x6"))else{panic!()};assert_eq!(old,a);assert_eq!(new.width,8);assert_eq!(ready(c.apply(Request::Review)),a);}
 #[test]fn invalid_keeps_previous(){let mut c=Context::default();let a=ready(c.apply(r("planeje uma casa de madeira 7x5")));assert_eq!(c.apply(r("reduza para 1x1")),Outcome::InvalidSize(Shape::Shelter));assert_eq!(ready(c.apply(Request::Review)),a);}
 #[test]fn invalid_incomplete_draft(){let mut c=Context::default();assert_eq!(c.apply(r("planeje uma casa 1x1")),Outcome::InvalidSize(Shape::Shelter));assert_eq!(c.apply(Request::Review),Outcome::NoProject);}
 #[test]fn comparison_requires_complete_baseline(){let mut c=Context::default();c.apply(r("planeje uma casa"));assert_eq!(c.apply(r("e se fosse de madeira 7x5")),Outcome::NeedMaterial);assert_eq!(c.apply(Request::Review),Outcome::NeedMaterial);}
 #[test]fn no_context(){let mut c=Context::default();assert_eq!(c.apply(r("de madeira")),Outcome::NoProject);assert_eq!(c.apply(r("onde era mesmo")),Outcome::NoResource);}
 #[test]fn forget_only_draft(){let mut c=Context::default();c.apply(r("planeje uma casa de madeira 7x5"));c.resource(Search::Stone);assert_eq!(c.apply(Request::Forget),Outcome::Forgot);assert_eq!(c.apply(Request::Review),Outcome::NoProject);assert_eq!(c.apply(Request::RecallLast),Outcome::Resource(Query::Recall(Search::Stone)));}
 #[test]fn references(){let mut c=Context::default();c.resource(Search::Wood);assert_eq!(c.apply(r("procure novamente")),Outcome::Resource(Query::Survey(Search::Wood)));c.resource(Search::Stone);assert_eq!(c.apply(r("onde você viu isso")),Outcome::Resource(Query::Recall(Search::Stone)));}
 #[test]fn read_batch(){assert_eq!(r("procure madeira e depois me diga como você está"),Request::Batch([Some(Query::Survey(Search::Wood)),Some(Query::Status),None]));}
 #[test]fn no_partial_or_mutating_batch(){for s in ["procure madeira e roube um baú","procure madeira e me siga","como você está; pegue 2 tábuas de carvalho da minha mão","não procure madeira e procure pedra","procure madeira;procure pedra;como você está;quanto falta","planeje uma casa de madeira 7x5 e destrua a base","use madeira e pegue minha ferramenta"]{assert_eq!(parse(s),None,"{s}");}}
 #[test]fn isolated_sessions(){let mut s=Store::new();s.with((1,2,3),0,|c|c.resource(Search::Wood));assert_eq!(s.with((1,2,4),1,|c|c.apply(Request::RecallLast)),Outcome::NoResource);assert_eq!(s.with((2,2,3),2,|c|c.apply(Request::RecallLast)),Outcome::NoResource);assert_eq!(s.with((1,2,3),3,|c|c.apply(Request::RecallLast)),Outcome::Resource(Query::Recall(Search::Wood)));}
 #[test]fn expiration_and_rewind(){let mut s=Store::new();s.with(1,10,|c|c.resource(Search::Wood));assert_eq!(s.with(1,120_010,|c|c.apply(Request::RecallLast)),Outcome::NoResource);s.with(1,120_011,|c|c.resource(Search::Wood));assert_eq!(s.with(1,5,|c|c.apply(Request::RecallLast)),Outcome::NoResource);}
 #[test]fn bounded_and_clear(){let mut s=Store::new();for k in 0..100{s.with(k,k,|c|c.resource(Search::Wood));}assert_eq!(s.entries.len(),32);s.clear();assert_eq!(s.with(99,101,|c|c.apply(Request::RecallLast)),Outcome::NoResource);}
 #[test]fn analytical_matches_all_blueprints(){for shape in [Shape::Shelter,Shape::Wall,Shape::Platform]{for width in 0..=13{for depth in 0..=13{let d=Design{shape,material:Material::Oak,width,depth};assert_eq!(count(d),Blueprint::generate(d,1,[0;3]).map(|b|b.blocks.len() as u32),"{d:?}");}}}}
 #[test]fn budget_preserves_shape(){let d=Design{shape:Shape::Shelter,material:Material::Oak,width:12,depth:12};assert!(fit(d,95).is_none());assert_eq!(fit(d,96).unwrap(),Design{width:5,depth:5,..d});assert_eq!(fit(d,1000),Some(d));}
 #[test]fn budget_search_is_optimal(){for shape in [Shape::Shelter,Shape::Wall,Shape::Platform]{let d=Design{shape,material:Material::Cobble,width:12,depth:if shape==Shape::Wall{4}else{12}};for budget in 1..=420{let got=fit(d,budget);let best=(1..=d.width).flat_map(|w|(1..=d.depth).map(move|h|Design{width:w,depth:h,..d})).filter(|x|count(*x).is_some_and(|n|n<=budget)).map(|x|u32::from(x.width)*u32::from(x.depth)).max();assert_eq!(got.map(|x|u32::from(x.width)*u32::from(x.depth)),best);}}}
 #[test]fn budget_request_not_assumed_stock(){let mut c=Context::default();let d=ready(c.apply(r("planeje uma casa de madeira 7x5")));assert_eq!(c.apply(r("adapte o projeto para 96 blocos")),Outcome::Fit(d,Some(96)));assert_eq!(c.apply(r("adapte ao que você tem")),Outcome::Fit(d,None));assert_eq!(ready(c.apply(Request::Review)),d);}
 #[test]fn recommendation_grounded(){let d=Design{shape:Shape::Shelter,material:Material::Cobble,width:5,depth:5};assert!(advice(d,Some(64),Some(0)).unwrap().contains("Carvalho exige menos"));assert!(advice(d,Some(0),Some(64)).unwrap().contains("Pedregulho exige menos"));assert!(advice(d,None,Some(64)).unwrap().contains("sem confirmar"));}
  #[test]fn estimate_truthful(){let d=Design{shape:Shape::Shelter,material:Material::Oak,width:5,depth:5};let s=estimate(d,Some(64)).unwrap();assert!(s.contains("96 blocos"));assert!(s.contains("Faltam 32"));assert!(s.contains("24 troncos"));assert!(s.contains("não comprova colocação"));assert!(estimate(d,None).unwrap().contains("Não confirmei"));}
  #[test]fn fit_preserves_material_and_shape(){let d=Design{shape:Shape::Wall,material:Material::Oak,width:10,depth:3};let f=fit(d,20).unwrap();assert_eq!(f.material,Material::Oak);assert_eq!(f.shape,Shape::Wall);assert!(f.width<=d.width && f.depth<=d.depth);}
  #[test]fn fit_rejects_invalid_budget(){let d=Design{shape:Shape::Shelter,material:Material::Oak,width:5,depth:5};assert_eq!(fit(d,95),None);}
  #[test]fn number_rejects_large_values(){assert_eq!(number("cem"),None);assert_eq!(number("cento e um"),None);}
  #[test]fn dimensions_rejects_non_numeric(){assert_eq!(dimensions("sete por cinco"),Some((7,5)));assert_eq!(dimensions("muitos por poucos"),None);assert_eq!(dimensions("abc por def"),None);}
  #[test]fn draft_rejects_invalid_shape(){assert_eq!(draft("quero construir uma torre de madeira 7x5"),None);}
  #[test]fn draft_rejects_invalid_material(){assert_eq!(draft("quero construir uma casa de diamante 7x5"),None);}
  #[test]fn context_batch_validates_all_clauses(){let mut c=Context::default();c.apply(r("planeje uma casa de madeira 7x5"));assert_eq!(c.apply(r("procure madeira e depois me diga como você está e quanto falta")),Outcome::Batch([Some(Query::Survey(Search::Wood)),Some(Query::Status),Some(Query::Project)]));}
  #[test]fn context_batch_rejects_mutating_clause(){let mut c=Context::default();c.apply(r("planeje uma casa de madeira 7x5"));assert_eq!(parse("procure madeira e me siga"),None);}
}
