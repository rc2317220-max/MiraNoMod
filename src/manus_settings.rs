//! Native settings panel for the owner's already-trained Manus conversation.
//! Secrets are accepted from explicit clipboard gestures, never from chat.
use mod_api::*;
use serde_json::{Value,json};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},sync::{Arc,Mutex}};
const MAX:u64=8192;
#[derive(Clone,Default)]
struct Draft{enabled:bool,key:String,stored:bool,task:String,profile:String,chain:String,remove:bool,valid:bool}
fn read(path:&Path)->Result<Value,&'static str>{
    let mut bytes=Vec::new();
    match fs::File::open(path){
        Ok(f)=>{f.take(MAX+1).read_to_end(&mut bytes).map_err(|_|"Não consegui ler o Manus")?;},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>bytes=crate::manus::DEFAULT_CONFIG.as_bytes().to_vec(),
        Err(_)=>return Err("Não consegui abrir o Manus")
    }
    if bytes.len() as u64>MAX{return Err("Configuração muito grande");}
    let v:Value=serde_json::from_slice(&bytes).map_err(|_|"JSON Manus inválido")?;
    if !v.is_object(){return Err("Configuração inválida");}
    Ok(v)
}
fn valid_key(s:&str)->bool{!s.is_empty()&&s.len()<=512&&s.bytes().all(|b|b.is_ascii_graphic())}
impl Draft{
    fn load(path:&Path)->Self{
        match read(path){
            Ok(v)=>Self{enabled:v["enabled"].as_bool()==Some(true),stored:v["api_key"].as_str().is_some_and(valid_key),task:v["task_id"].as_str().unwrap_or("").into(),profile:v["agent_profile"].as_str().unwrap_or("lite").into(),chain:v["max_chain_steps"].as_u64().unwrap_or(0).to_string(),valid:true,..Self::default()},
            Err(_)=>Self::default()
        }
    }
}
fn updated(mut v:Value,d:&Draft)->Result<Value,&'static str>{
    if !d.valid{return Err("Configuração inválida; arquivo preservado");}
    if d.remove&&!d.key.is_empty(){return Err("Escolha remover OU substituir");}
    if !d.key.is_empty()&&!valid_key(&d.key){return Err("Chave inválida");}
    let key=if d.remove{""}else if !d.key.is_empty(){&d.key}else{v["api_key"].as_str().unwrap_or("")};
    let enabled=d.enabled&&!d.remove;
    if enabled&&!valid_key(key){return Err("Cole a chave Manus");}
    let task=if d.task.trim().is_empty()&&!enabled{String::new()}else{crate::manus::parse_task_link(&d.task).ok_or("Cole o link da Mira treinada")?};
    let profile=d.profile.trim().to_ascii_lowercase();
    if !["lite","standard","max","flex"].contains(&profile.as_str()){return Err("Perfil: lite, standard, max ou flex");}
    let chain=d.chain.parse::<u64>().ok().filter(|n|*n<=9999).ok_or("Etapas: 0 = sem teto")?;
    let key=key.to_owned();
    let o=v.as_object_mut().ok_or("Configuração inválida")?;
    o.insert("enabled".into(),json!(enabled));o.insert("api_key".into(),json!(key));o.insert("task_id".into(),json!(task));
    o.insert("agent_profile".into(),json!(profile));o.insert("max_chain_steps".into(),json!(chain));
    Ok(v)
}
fn save(path:&Path,d:&Draft)->Result<(),&'static str>{
    let bytes=serde_json::to_vec_pretty(&updated(read(path)?,d)?).map_err(|_|"Falha ao serializar")?;
    let dir=path.parent().ok_or("Pasta inválida")?;fs::create_dir_all(dir).map_err(|_|"Falha ao criar pasta")?;
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"Relógio inválido")?.as_nanos();
    let tmp=dir.join(format!(".manus-{}-{nonce}.tmp",std::process::id()));
    let mut opts=fs::OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    let mut f=opts.open(&tmp).map_err(|_|"Falha ao abrir temporário")?;
    let r=(||{f.write_all(&bytes).and_then(|_|f.sync_all()).map_err(|_|"Falha ao salvar")?;drop(f);fs::rename(&tmp,path).map_err(|_|"Falha ao substituir configuração")})();
    if r.is_err(){let _=fs::remove_file(&tmp);}r
}
#[derive(Clone,Default)]
pub struct Settings{draft:Arc<Mutex<Option<(PathBuf,Draft)>>>,check:Arc<Mutex<Option<Option<String>>>>}
impl Settings{
    pub fn close(&self){self.draft.lock().unwrap_or_else(|e|e.into_inner()).take();}
    pub fn save_current(&self)->Result<(),&'static str>{
        let mut g=self.draft.lock().unwrap_or_else(|e|e.into_inner());
        let Some((path,d))=g.as_mut()else{return Err("Reabra configuração Manus");};
        save(path,d)?;*d=Draft::load(path);Ok(())
    }
    pub fn init(&self,host:&dyn ClientHost,event:&mut ScreenInitPostEvent<'_>,x:f32,y:f32,w:f32){
        let path=host.config_dir().join(crate::manus::LOCAL_FILE);
        let mut g=self.draft.lock().unwrap_or_else(|e|e.into_inner());
        if g.is_none(){*g=Some((path.clone(),Draft::load(&path)));}
        let Some((_,d))=g.as_ref()else{return;};let d=d.clone();drop(g);
        event.widgets.add_widget(Box::new(StringWidget::new([x,y,w,12.],Text::literal("Mira | Inteligência Manus"))));
        let s=self.draft.clone();
        event.widgets.add_widget(Box::new(Checkbox::new([x,y+15.,w,18.],Text::literal("Ativar Manus (usa créditos)"),d.enabled).on_change(move|v,_|{if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.enabled=v;}})));
        let s=self.draft.clone();
        let hint=if !d.key.is_empty(){"Nova chave pronta"}else if d.stored{"Chave salva - substituir"}else{"Colar chave API Manus"};
        event.widgets.add_button(Button::new([x,y+36.,w,20.],Text::literal(hint),move|button,host|{
            let Some(k)=host.clipboard_text()else{button.message=Text::literal("Copie a chave primeiro");return;};let k=k.trim();
            if !valid_key(k){button.message=Text::literal("Chave inválida");return;}
            if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.key=k.into();button.message=Text::literal("Nova chave pronta");}
        }));
        let s=self.draft.clone();
        event.widgets.add_widget(Box::new(Checkbox::new([x,y+58.,w,17.],Text::literal("Remover chave e desativar"),d.remove).on_change(move|v,_|{if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.remove=v;}})));
        let s=self.draft.clone();
        event.widgets.add_text_field(TextField::new([x,y+78.,w,20.],160).value(d.task.clone()).hint(Text::literal("Link ou ID da sessão treinada")).on_change(move|v,_|{if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.task=v.into();}}));
        let s=self.draft.clone();
        event.widgets.add_text_field(TextField::new([x,y+101.,w*0.65-2.,20.],16).value(d.profile.clone()).hint(Text::literal("Perfil lite")).on_change(move|v,_|{if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.profile=v.into();}}));
        let s=self.draft.clone();
        event.widgets.add_text_field(TextField::new([x+w*0.65+2.,y+101.,w*0.35-2.,20.],4).value(d.chain.clone()).hint(Text::literal("Etapas")).on_change(move|v,_|{if let Some((_,d))=s.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.chain=v.into();}}));
        event.widgets.add_widget(Box::new(StringWidget::new([x,y+124.,w,10.],Text::literal("Perfil / etapas (0 = sem teto)"))));
        let s=self.draft.clone();
        event.widgets.add_button(Button::new([x,y+138.,w,20.],Text::literal("Salvar Manus"),move|button,_|{
            let mut g=s.lock().unwrap_or_else(|e|e.into_inner());
            let Some((path,d))=g.as_mut()else{button.message=Text::literal("Reabra configurações");return;};
            match save(path,d){Ok(())=>{*d=Draft::load(path);button.message=Text::literal("Manus salvo!");},Err(e)=>button.message=Text::literal(e)}
        }));
        let check=self.check.clone();let settings=self.clone();
        event.widgets.add_button(Button::new([x,y+160.,w,20.],Text::literal("Testar API Manus"),move|button,host|{
            {
                let mut result=check.lock().unwrap_or_else(|e|e.into_inner());
                match result.as_ref(){
                    Some(Some(msg))=>{button.message=Text::literal(msg.clone());*result=None;return;},
                    Some(None)=>{button.message=Text::literal("Testando... toque novamente");return;},
                    None=>{}
                }
            }
            if let Err(e)=settings.save_current(){button.message=Text::literal(e);return;}
            let dir=host.config_dir().to_path_buf();
            *check.lock().unwrap_or_else(|e|e.into_inner())=Some(None);
            let result=check.clone();
            if std::thread::Builder::new().name("mira-manus-check".into()).spawn(move||{
                let msg=crate::manus::verify_config(&dir).unwrap_or_else(|e|e);
                *result.lock().unwrap_or_else(|e|e.into_inner())=Some(Some(msg));
            }).is_err(){*check.lock().unwrap_or_else(|e|e.into_inner())=None;button.message=Text::literal("Falha ao iniciar teste");return;}
            button.message=Text::literal("Testando... toque novamente");
        }));
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn requires_trained_session(){let d=Draft{enabled:true,key:"dummy".into(),profile:"lite".into(),chain:"8".into(),valid:true,..Default::default()};assert!(updated(json!({}),&d).is_err());}
    #[test]fn saves_and_removes(){let mut d=Draft{enabled:true,key:"dummy".into(),task:"https://manus.im/app/abcdefghijklmnopqrstuv".into(),profile:"lite".into(),chain:"8".into(),valid:true,..Default::default()};let v=updated(json!({"other":1}),&d).unwrap();assert_eq!(v["task_id"],"abcdefghijklmnopqrstuv");assert_eq!(v["other"],1);d.key.clear();d.remove=true;let v=updated(v,&d).unwrap();assert_eq!(v["enabled"],false);assert_eq!(v["api_key"],"");}
}
