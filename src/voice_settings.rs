//! Client-only native Config screen. No network request or key in chat.
use mod_api::*;
use std::{fs,io::{Read,Write},path::{Path,PathBuf},sync::{Arc,Mutex}};
use serde_json::Value;
const FILE:&str="mira/voice/elevenlabs.json";
const MAX:u64=4096;
#[derive(Clone,Default)]
struct Draft{enabled:bool,key:String,stored:bool,voice:String,limit:String,remove:bool,valid:bool}
impl Draft{
    fn load(path:&Path)->Self{
        match read(path){
            Ok(v)=>Self{enabled:v.get("enabled").and_then(Value::as_bool)==Some(true),
                stored:v.get("api_key").and_then(Value::as_str).is_some_and(|k|!k.is_empty()),
                voice:v.get("voice_id").and_then(Value::as_str).unwrap_or("").into(),
                limit:v.get("session_char_limit").and_then(Value::as_u64).unwrap_or(3000).to_string(),
                valid:true,..Self::default()},
            Err(_)=>Self::default(),
        }
    }
}
fn read(path:&Path)->Result<Value,&'static str>{
    let mut bytes=Vec::new();
    match fs::File::open(path){
        Ok(f)=>{f.take(MAX+1).read_to_end(&mut bytes).map_err(|_|"Não consegui ler a configuração")?;},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>bytes=crate::voice_elevenlabs::DEFAULT_CONFIG.as_bytes().to_vec(),
        Err(_)=>return Err("Não consegui abrir a configuração"),
    }
    if bytes.len() as u64>MAX{return Err("Configuração excede o limite");}
    let v:Value=serde_json::from_slice(&bytes).map_err(|_|"JSON inválido; arquivo preservado")?;
    if !v.is_object(){return Err("Configuração inválida; arquivo preservado");}
    Ok(v)
}
fn valid_key(s:&str)->bool{!s.is_empty()&&s.len()<=512&&s.bytes().all(|b|b.is_ascii_graphic())}
fn valid_id(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')}
fn updated(mut v:Value,d:&Draft)->Result<Value,&'static str>{
    if !d.valid{return Err("Configuração inválida; arquivo preservado");}
    if !valid_id(&d.voice){return Err("ID de voz inválido");}
    let limit=d.limit.parse::<u64>().ok().filter(|n|(1..=10_000).contains(n)).ok_or("Limite: 1 a 10000")?;
    if !d.key.is_empty()&&!valid_key(&d.key){return Err("Chave inválida");}
    if d.remove&&!d.key.is_empty(){return Err("Escolha remover OU substituir");}
    let key=if d.remove{""}else if !d.key.is_empty(){d.key.as_str()}else{v.get("api_key").and_then(Value::as_str).unwrap_or("")};
    let enabled=d.enabled&&!d.remove;
    if enabled&&!valid_key(key){return Err("Insira uma chave válida");}
    let key=key.to_owned();
    let obj=v.as_object_mut().ok_or("Configuração inválida")?;
    obj.insert("enabled".into(),Value::Bool(enabled));
    obj.insert("api_key".into(),Value::String(key));
    obj.insert("voice_id".into(),Value::String(d.voice.clone()));
    obj.insert("session_char_limit".into(),Value::from(limit));
    Ok(v)
}
fn save(path:&Path,d:&Draft)->Result<(),&'static str>{
    let v=updated(read(path)?,d)?;
    let bytes=serde_json::to_vec_pretty(&v).map_err(|_|"Falha ao serializar")?;
    if bytes.len() as u64>MAX{return Err("Configuração excede o limite");}
    let parent=path.parent().ok_or("Pasta inválida")?;
    fs::create_dir_all(parent).map_err(|_|"Falha ao criar pasta")?;
    // A unique sibling created exclusively prevents following a preexisting
    // symlink. Rename only after successful write and sync; preserve old file on failure.
    let tmp=parent.join(format!(".elevenlabs-{}-{}.tmp",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"Relógio inválido")?.as_nanos()));
    let mut opts=fs::OpenOptions::new();opts.write(true).create_new(true);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
    let mut f=opts.open(&tmp).map_err(|_|"Falha ao abrir arquivo temporário")?;
    let result=(||{f.write_all(&bytes).map_err(|_|"Falha ao salvar")?;f.sync_all().map_err(|_|"Falha ao sincronizar")?;drop(f);fs::rename(&tmp,path).map_err(|_|"Falha ao substituir configuração")?;Ok(())})();
    if result.is_err(){let _=fs::remove_file(tmp);}
    result
}
#[derive(Clone,Default)]
pub struct Settings{draft:Arc<Mutex<Option<(PathBuf,Draft)>>>,manus:crate::manus_settings::Settings}
impl Settings{
    pub fn register(&self,r:&mut dyn Registrar){
        let state=self.draft.clone();
        let factory=move |host:&dyn ClientHost|{
            let path=host.config_dir().join(FILE);let draft=Draft::load(&path);
            *state.lock().unwrap_or_else(|e|e.into_inner())=Some((path,draft));true
        };
        match r.register_config_screen(Arc::new(factory)){Ok(())=>eprintln!("[mira config] native Config factory registered"),Err(err)=>eprintln!("[mira config] factory registration failed: {err:?}")}
    }
    pub fn close(&self){*self.draft.lock().unwrap_or_else(|e|e.into_inner())=None;self.manus.close();}
    pub fn init(&self,host:&dyn ClientHost,event:&mut ScreenInitPostEvent<'_>){
        if host.mod_screen()!=Some("mira"){return;}
        let mut guard=self.draft.lock().unwrap_or_else(|e|e.into_inner());
        if guard.is_none(){let path=host.config_dir().join(FILE);*guard=Some((path.clone(),Draft::load(&path)));}
        let Some((_,d))=guard.as_ref()else{return;};let d=d.clone();drop(guard);
        let width=event.screen.rect[2];let height=event.screen.rect[3];
        // Landscape Android uses two balanced columns. For a tall narrow
        // window, stack the two groups if there is sufficient height.
        let stacked=width<270.&&height>=366.;
        let w=if stacked{(width-12.).clamp(100.,280.)}else{((width-16.)/2.).clamp(80.,280.)};
        let x=if stacked{((width-w)/2.).max(2.)}else{((width-w*2.-8.)/2.).max(2.)};
        let y=if stacked{((height-366.)/2.).max(2.)}else{((height-182.)/2.).max(2.)};
        let (mx,my)=if stacked{(x,y+184.)}else{(x+w+8.,y)};
        self.manus.init(host,event,mx,my,w);
        event.widgets.add_widget(Box::new(StringWidget::new([x,y,w,12.],Text::literal("Mira | Voz - ElevenLabs"))));
        let state=self.draft.clone();
        event.widgets.add_widget(Box::new(Checkbox::new([x,y+15.,w,18.],Text::literal("Ativar voz online (consome créditos)"),d.enabled).on_change(move |v,_|{if let Some((_,d))=state.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.enabled=v;}})));
        let state=self.draft.clone();
        let hint=if !d.key.is_empty(){"Nova chave pronta para salvar"}else if d.stored{"Chave salva - colar para substituir"}else{"Colar chave API ElevenLabs"};
        // Use the clipboard only on explicit button press. No secret in a text widget,
        // its accessible narration, label, debug output, or initial value.
        event.widgets.add_button(Button::new([x,y+36.,w,20.],Text::literal(hint),move |button,host|{
            let Some(key)=host.clipboard_text()else{button.message=Text::literal("Área de transferência indisponível");return;};
            let key=key.trim();
            if !valid_key(key){button.message=Text::literal("Copie uma chave API válida primeiro");return;}
            if let Some((_,d))=state.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){
                d.key=key.into();button.message=Text::literal("Nova chave pronta para salvar");
            }
        }));
        let state=self.draft.clone();
        event.widgets.add_widget(Box::new(Checkbox::new([x,y+58.,w,17.],Text::literal("Remover chave salva e desativar"),d.remove).on_change(move |v,_|{if let Some((_,d))=state.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.remove=v;}})));
        let state=self.draft.clone();
        event.widgets.add_text_field(TextField::new([x,y+78.,w,20.],64).value(d.voice.clone()).hint(Text::literal("ID da voz"))
            .on_change(move |v,_|{if let Some((_,d))=state.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.voice=v.into();}}));
        let state=self.draft.clone();
        event.widgets.add_text_field(TextField::new([x,y+101.,w,20.],5).value(d.limit.clone()).hint(Text::literal("Limite de caracteres por sessão"))
            .on_change(move |v,_|{if let Some((_,d))=state.lock().unwrap_or_else(|e|e.into_inner()).as_mut(){d.limit=v.into();}}));
        event.widgets.add_widget(Box::new(StringWidget::new([x,y+124.,w,10.],Text::literal("Limite por sessão; reinicie após salvar."))));
        let state=self.draft.clone();let manus=self.manus.clone();
        event.widgets.add_button(Button::new([x,y+138.,w,20.],Text::literal("Salvar tudo e voltar"),move |button,host|{
            let result={let g=state.lock().unwrap_or_else(|e|e.into_inner());match g.as_ref(){Some((path,d))=>save(path,d),None=>Err("Reabra as configurações")}};
            match result.and_then(|_|manus.save_current()){Ok(())=>{host.mod_screen_close("mira");},Err(err)=>{button.message=Text::literal(err);}}
        }));
        event.widgets.add_button(Button::new([x,y+160.,w,20.],Text::literal("Cancelar"),|_,host|{host.mod_screen_close("mira");}));
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn draft()->Draft{Draft{valid:true,enabled:true,voice:"voice_1".into(),limit:"3000".into(),..Default::default()}}
    #[test]fn preserve_existing(){let v=serde_json::json!({"api_key":"dummy","test_performance":"laugh"});let n=updated(v,&draft()).unwrap();assert_eq!(n["api_key"],"dummy");assert_eq!(n["test_performance"],"laugh");}
    #[test]fn no_empty_enabled(){assert!(updated(serde_json::json!({}),&draft()).is_err());}
    #[test]fn removal_disables(){let mut d=draft();d.remove=true;let n=updated(serde_json::json!({"api_key":"dummy"}),&d).unwrap();assert_eq!(n["enabled"],false);assert_eq!(n["api_key"],"");}
    #[test]fn reject_invalid(){let mut d=draft();d.key="key\n".into();assert!(updated(serde_json::json!({}),&d).is_err());}
}
