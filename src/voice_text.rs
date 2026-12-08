//! Deterministic Brazilian Portuguese number and game-term normalization.
const U:[&str;20]=["zero","um","dois","três","quatro","cinco","seis","sete","oito","nove","dez","onze","doze","treze","quatorze","quinze","dezesseis","dezessete","dezoito","dezenove"];
const T:[&str;10]=["","","vinte","trinta","quarenta","cinquenta","sessenta","setenta","oitenta","noventa"];
const H:[&str;10]=["","cento","duzentos","trezentos","quatrocentos","quinhentos","seiscentos","setecentos","oitocentos","novecentos"];
fn cardinal(n:u64)->String{
    if n<20{return U[n as usize].into();}
    if n<100{return if n%10==0{T[(n/10)as usize].into()}else{format!("{} e {}",T[(n/10)as usize],cardinal(n%10))};}
    if n==100{return "cem".into();}
    if n<1000{return if n%100==0{H[(n/100)as usize].into()}else{format!("{} e {}",H[(n/100)as usize],cardinal(n%100))};}
    let (base,one,many)=if n>=1_000_000_000{(1_000_000_000,"bilhão","bilhões")}else if n>=1_000_000{(1_000_000,"milhão","milhões")}else{(1000,"mil","mil")};
    let q=n/base;let r=n%base;
    let mut s=if base==1000&&q==1{"mil".into()}else{format!("{} {}",cardinal(q),if q==1{one}else{many})};
    if r>0{s.push_str(if r<100||r%100==0{" e "}else{" "});s.push_str(&cardinal(r));}
    s
}
fn number(raw:&str)->Option<String>{
    if raw.is_empty()||raw.len()>12{return None;}
    let (neg,raw)=if let Some(n)=raw.strip_prefix('-'){(true,n)}else{(false,raw)};
    let mut p=raw.split(['.',',']);
    let whole=p.next()?;
    if whole.is_empty()||!whole.bytes().all(|b|b.is_ascii_digit()){return None;}
    let n=whole.parse::<u64>().ok()?;
    if n>999_999_999_999{return None;}
    let mut out=if neg{format!("menos {}",cardinal(n))}else{cardinal(n)};
    if let Some(frac)=p.next(){
        if frac.is_empty()||!frac.bytes().all(|b|b.is_ascii_digit())||p.next().is_some(){return None;}
        out.push_str(" vírgula");
        for d in frac.bytes(){out.push(' ');out.push_str(U[(d-b'0') as usize]);}
    }
    Some(out)
}
fn alias(w:&str)->Option<&'static str>{match w{
    "HP"=>Some("agá pê"),"XP"=>Some("xis pê"),"AFK"=>Some("a efe cá"),
    "FPS"=>Some("efe pê esse"),"Y"=>Some("ípsilon"),"X"=>Some("xis"),"Z"=>Some("zê"),
    "creeper"|"Creeper"=>Some("críper"),"redstone"|"Redstone"=>Some("rédistone"),
    "chunk"|"Chunk"=>Some("tchânc"),_=>None}}
pub fn normalize(text:&str)->String{
    let chars:Vec<char>=text.chars().collect();let mut out=String::new();let mut i=0;
    while i<chars.len(){
        let c=chars[i];
        let digit=c.is_ascii_digit()||(c=='-'&&chars.get(i+1).is_some_and(char::is_ascii_digit));
        if digit&&(i==0||!chars[i-1].is_alphanumeric()||matches!(chars[i-1],'x'|'×')){
            let start=i;i+=1;
            while i<chars.len()&&(chars[i].is_ascii_digit()||(matches!(chars[i],'.'|',')&&chars.get(i+1).is_some_and(char::is_ascii_digit))){i+=1;}
            let raw:String=chars[start..i].iter().collect();
            if i==chars.len()||!chars[i].is_alphabetic()||chars[i]=='x'{out.push_str(&number(&raw).unwrap_or(raw));}else{out.push_str(&raw);}
        }else if matches!(c,'x'|'×')&&i>0&&chars[i-1].is_ascii_digit()&&chars.get(i+1).is_some_and(char::is_ascii_digit){out.push_str(" por ");i+=1;}
        else if c=='%'{out.push_str(" por cento");i+=1;}
        else if c.is_alphabetic(){
            let start=i;i+=1;while i<chars.len()&&chars[i].is_alphabetic(){i+=1;}
            let w:String=chars[start..i].iter().collect();out.push_str(alias(&w).unwrap_or(&w));
        }else{out.push(c);i+=1;}
    }
    out
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn coords(){assert_eq!(normalize("(-12, 64, 5)"),"(menos doze, sessenta e quatro, cinco)");}
    #[test]fn game_terms(){assert_eq!(normalize("8x9, 100 HP e 50%"),"oito por nove, cem agá pê e cinquenta por cento");}
    #[test]fn quantities(){assert_eq!(normalize("101, 2000, 3.05"),"cento e um, dois mil, três vírgula zero cinco");}
    #[test]fn safe_invalid(){assert_eq!(normalize("1.2.3"),"1.2.3");assert_eq!(normalize("abc123"),"abc123");}
}
