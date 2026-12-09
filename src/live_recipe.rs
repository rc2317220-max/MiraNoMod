//! Read the actual recipe table in force, not a list of guessed recipes.
use mod_api::*;
use serde_json::Value;
/// A layout contains ingredient indices, not guessed item identities.
#[derive(Debug,PartialEq,Eq)]
pub struct Layout{pub side:u32,pub slots:Vec<Option<usize>>}
fn layout(json:&Value,count:usize,station:bool)->Option<Layout>{
    if !(1..=9).contains(&count){return None;}
    let serializer=json.get("type")?.as_str()?;
    let mut cells=Vec::new();
    let (w,h)=match serializer{
        "minecraft:crafting_shaped"|"crafting_shaped"=>{
            let rows=json.get("pattern")?.as_array()?;
            let h=rows.len();if !(1..=3).contains(&h){return None;}
            let w=rows.first()?.as_str()?.chars().count();if !(1..=3).contains(&w){return None;}
            let mut idx=0;
            for row in rows{
                let row=row.as_str()?;if row.chars().count()!=w{return None;}
                for c in row.chars(){if c==' '{cells.push(None);}else{cells.push(Some(idx));idx+=1;}}
            }
            if idx!=count{return None;}(w,h)
        }
        "minecraft:crafting_shapeless"|"crafting_shapeless"=>{
            let w=if count<=4{2}else{3};let h=count.div_ceil(w);
            cells.extend((0..w*h).map(|i|(i<count).then_some(i)));(w,h)
        }
        _=>return None,
    };
    let side=if w<=2&&h<=2{2}else if station{3}else{return None;};
    let mut slots=vec![None;side*side];
    for y in 0..h{for x in 0..w{slots[y*side+x]=cells[y*w+x];}}
    Some(Layout{side:side as u32,slots})
}
pub fn candidate(recipe:&Recipe,host:&dyn Host,item:&str,station:bool)->Option<(Layout,u32)>{
    if recipe.kind!="minecraft:crafting"||recipe.rule.is_some()||recipe.results.len()!=1{return None;}
    let out=&recipe.results[0];
    if out.item().id(host)!=Some(item)||!(1..=64).contains(&out.count())||!out.same_components(&ItemStack::of(out.item())){return None;}
    Some((layout(&recipe.json,recipe.ingredients.len(),station)?,out.count()))
}
/// Deterministic bounded assignment. Each occupied cell consumes one actual
/// resource per batch; a shared inventory balance prevents double allocation.
pub fn assign(choices:&[Vec<usize>],available:&[u32],batches:u32,budget:&mut usize)->Option<Vec<usize>>{
    if choices.is_empty()||choices.len()>9||available.len()>36||batches==0{return None;}
    let mut order:Vec<_>=(0..choices.len()).collect();
    order.sort_by_key(|&i|(choices[i].len(),i));
    let mut left=available.to_vec();let mut result=vec![0;choices.len()];
    fn search(depth:usize,order:&[usize],choices:&[Vec<usize>],left:&mut[u32],out:&mut[usize],batches:u32,budget:&mut usize)->bool{
        if depth==order.len(){return true;}
        let i=order[depth];
        for &j in &choices[i]{
            if *budget==0{return false;}*budget-=1;
            if left.get(j).copied().unwrap_or(0)<batches{continue;}
            left[j]-=batches;out[i]=j;
            if search(depth+1,order,choices,left,out,batches,budget){return true;}
            left[j]+=batches;
        }
        false
    }
    search(0,&order,choices,&mut left,&mut result,batches,budget).then_some(result)
}
#[cfg(test)]mod tests{
    use super::*;use serde_json::json;
    #[test]fn layout_uses_actual_shape(){
        let j=json!({"type":"minecraft:crafting_shaped","pattern":["AA"," B"]});
        assert_eq!(layout(&j,3,false),Some(Layout{side:2,slots:vec![Some(0),Some(1),None,Some(2)]}));
        let j=json!({"type":"minecraft:crafting_shaped","pattern":["AAA"," B "," B "]});
        assert!(layout(&j,5,false).is_none());assert_eq!(layout(&j,5,true).unwrap().side,3);
    }
    #[test]fn assignment_conserves_and_backtracks(){
        assert_eq!(assign(&[vec![0,1],vec![0]],&[2,2],2,&mut 100),Some(vec![1,0]));
        assert!(assign(&[vec![0],vec![0]],&[1],1,&mut 100).is_none());
        assert!(assign(&[vec![0]],&[1],1,&mut 0).is_none());
    }
}
