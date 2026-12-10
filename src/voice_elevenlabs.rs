//! Isolated, opt-in network voice experiment. Never receives player raw chat,
//! never decides dialogue, never retries or falls back to a different voice.
use std::{fs::File,io::Read,path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering},time::Duration};
use ureq::{Agent,AgentBuilder};
use serde_json::{Value,json};
use crate::voice::{self,Pcm,Speech,Synth,Tone,performance::{Delivery,Performance,VocalEvent}};
const RATE:u32=24_000;
const MODEL:&str="eleven_flash_v2_5";
const MODELS:[&str;4]=["eleven_flash_v2_5","eleven_turbo_v2_5","eleven_multilingual_v2","eleven_v3"];
const MAX_PCM:usize=RATE as usize*voice::MAX_SECONDS as usize*2;
const MAX_CONFIG:u64=4096;
pub const DEFAULT_CONFIG:&str=r#"{
  "enabled": false,
  "api_key": "",
  "voice_id": "9nFKM6SjNjWa07yoBpLT",
  "session_char_limit": 3000,
  "model_id": "eleven_flash_v2_5",
  "test_performance": "auto"
}
"#;
struct Config { key:String, voice_id:String, limit:usize, preview:Option<Performance>, model:&'static str }
fn parse_config(bytes:&[u8])->Result<Config,&'static str>{
    if bytes.len() as u64>MAX_CONFIG{return Err("ElevenLabs config too large");}
    let v:Value=serde_json::from_slice(bytes).map_err(|_|"ElevenLabs config invalid")?;
    if v.get("enabled").and_then(Value::as_bool)!=Some(true){return Err("ElevenLabs disabled");}
    let id=v.get("voice_id").and_then(Value::as_str).ok_or("ElevenLabs voice_id missing")?;
    if id.is_empty()||id.len()>64||!id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){return Err("ElevenLabs voice_id invalid");}
    let key=v.get("api_key").and_then(Value::as_str).ok_or("ElevenLabs key missing")?;
    if key.is_empty()||key.len()>512||!key.bytes().all(|b|b.is_ascii_graphic()){return Err("ElevenLabs key invalid");}
    let key=key.to_owned();
    let limit=match v.get("session_char_limit"){
        None=>3000,
        Some(n)=>n.as_u64().filter(|n|(1..=10_000).contains(n)).ok_or("ElevenLabs character limit invalid")? as usize,
    };
    let preview=match v.get("test_performance"){
        None=>None,
        Some(n)=>match n.as_str(){Some("auto")=>None,Some(name)=>Some(Performance::preview(name).ok_or("ElevenLabs preview invalid")?),None=>return Err("ElevenLabs preview invalid")},
    };
    let model=match v.get("model_id"){None=>MODEL,Some(v)=>{let s=v.as_str().ok_or("ElevenLabs model invalid")?;*MODELS.iter().find(|m|**m==s).ok_or("ElevenLabs model unsupported")?}};
    Ok(Config{key,voice_id:id.into(),limit,preview,model})
}
fn read_config(path:&Path)->Result<Config,&'static str>{
    let file=File::open(path).map_err(|_|"ElevenLabs local config missing")?;
    let mut bytes=Vec::new();
    file.take(MAX_CONFIG+1).read_to_end(&mut bytes).map_err(|_|"ElevenLabs config unreadable")?;
    parse_config(&bytes)
}
fn render_text(s:&Speech,preview:Option<Performance>)->Result<String,&'static str>{
    let p=Performance::select(s.tone,preview);
    // Only the local performance adapter may introduce control tags.
    let clean=voice::normalize(&s.text).replace('[',"(").replace(']',")");
    let delivery=match p.delivery{
        Delivery::Neutral=>"",Delivery::Soft=>"[softly] ",Delivery::Happy=>"[happily] ",
        Delivery::Sad=>"[sad] ",Delivery::Whisper=>"[whispers] ",Delivery::Tired=>"[tired] ",Delivery::Worried=>"[worried] ",
    };
    let event=match p.event{VocalEvent::None=>"",VocalEvent::Laugh=>"[laughs] ",VocalEvent::Sigh=>"[sighs] ",VocalEvent::Gasp=>"[gasps] "};
    let text=format!("{event}{delivery}{clean}");
    if text.chars().count()>1000{return Err("ElevenLabs text too long");}
    Ok(text)
}
fn decode_pcm(bytes:&[u8])->Result<Pcm,&'static str>{
    if bytes.is_empty()||bytes.len()%2!=0||bytes.len()>MAX_PCM||bytes.starts_with(b"RIFF")||bytes.starts_with(b"ID3"){return Err("ElevenLabs invalid PCM length");}
    Pcm::new(RATE,bytes.chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])).collect()).ok_or("ElevenLabs invalid PCM")
}
struct Session { config:Config, client:Agent, remaining:usize, halted:bool, cache:std::collections::VecDeque<(String,Pcm)>, last:Option<(String,std::time::Instant)> }
impl Session {
    fn load(path:&Path)->Result<Self,&'static str>{
        let config=read_config(path)?;
        // Fixed HTTPS origin, verified TLS, no redirects, no proxy, no retries.
        let client=AgentBuilder::new().redirects(0).try_proxy_from_env(false)
            .timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(60))
            .build();
        let remaining=config.limit;
        Ok(Self{config,client,remaining,halted:false,cache:std::collections::VecDeque::new(),last:None})
    }
    fn render(&mut self,s:&Speech,cancel:&AtomicBool,feed:Option<&voice::StreamFeed>)->Result<Pcm,&'static str>{
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let text=if self.config.model=="eleven_v3"{render_text(s,self.config.preview)?}else{voice::normalize(&s.text)};
        // Exact rendered-text cache, scoped to the fixed session config. No disk or API charge.
        if let Some(i)=self.cache.iter().position(|(k,_)|k==&text){
            let entry=self.cache.remove(i).expect("cache index");let pcm=entry.1.clone();self.cache.push_back(entry);
            if let Some(feed)=feed{feed.publish(pcm.samples())?;}
            eprintln!("[mira voice] cache hit");return Ok(pcm);
        }
        if self.halted{return Err("ElevenLabs stopped for this session");}
        let cost=text.chars().count();
        if cost>self.remaining{self.halted=true;return Err("ElevenLabs local character limit reached");}
        // Charge attempts conservatively before network IO; this is a character
        // guard, not an authoritative provider credit balance.
        self.remaining-=cost;
        let url=format!("https://api.elevenlabs.io/v1/text-to-speech/{}/stream?output_format=pcm_24000",self.config.voice_id);
        let started=std::time::Instant::now();
        let timeout=60;
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let mut payload=json!({"text":&text,"model_id":self.config.model});
        // v3 uses performance tags. Other models use their supported controls.
        if self.config.model!="eleven_v3"{
            let (stability,speed,style)=match s.tone{Tone::Social=>(0.55,0.96,0.25),Tone::Normal=>(0.5,1.0,0.15),Tone::Alert=>(0.35,1.10,0.45)};
            let seed=text.bytes().fold(0x811c9dc5u32,|h,b|(h^u32::from(b)).wrapping_mul(0x01000193))%4_000_000_000;
            payload["seed"]=json!(seed);
            payload["voice_settings"]=json!({"stability":stability,"similarity_boost":0.75,"style":style,"use_speaker_boost":true,"speed":speed});
            if self.config.model.ends_with("_v2_5"){payload["language_code"]=json!("pt");}
            if let Some((p,_))=self.last.as_ref().filter(|(_,t)|t.elapsed()<Duration::from_secs(20)){payload["previous_text"]=json!(p);}
        }
        let body=payload.to_string();
        let response=match self.client.post(&url).set("xi-api-key",&self.config.key)
            .set("Content-Type","application/json").set("Accept","audio/pcm, application/octet-stream")
            .timeout(Duration::from_secs(timeout)).send_string(&body){
            Ok(response)=>response,
            Err(ureq::Error::Status(status,_))=>{
                if matches!(status,401|402|403|429){self.halted=true;return Err("ElevenLabs authorization, quota or rate limit; stopped");}
                return Err("ElevenLabs request refused");
            },
            Err(_)=>return Err("ElevenLabs network or timeout"),
        };
        if response.status()!=200{return Err("ElevenLabs request refused");}
        let kind=response.header("Content-Type").unwrap_or("").split(';').next().unwrap_or("").trim();
        if !matches!(kind,"audio/pcm"|"audio/x-pcm"|"audio/raw"|"application/octet-stream"){return Err("ElevenLabs unexpected audio format");}
        if response.header("Content-Length").and_then(|n|n.parse::<u64>().ok()).is_some_and(|n|n>MAX_PCM as u64){return Err("ElevenLabs audio too large");}
        let mut response=response.into_reader();
        let mut bytes=Vec::new();let mut buf=[0u8;8192];let mut published=0usize;
        loop{
            if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
            let n=response.read(&mut buf).map_err(|_|"ElevenLabs audio read failed")?;
            if n==0{break;}
            if bytes.len()+n>MAX_PCM{return Err("ElevenLabs audio too large");}
            if bytes.is_empty(){eprintln!("[mira voice] first PCM bytes {} ms",started.elapsed().as_millis());if buf[..n].starts_with(b"RIFF")||buf[..n].starts_with(b"ID3"){return Err("ElevenLabs unexpected encoded audio");}}
            bytes.extend_from_slice(&buf[..n]);
            let complete=bytes.len()/2*2;
            if let Some(feed)=feed{
                if complete>published{let samples:Vec<_>=bytes[published..complete].chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])).collect();feed.publish(&samples)?;published=complete;}
            }
        }
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let pcm=decode_pcm(&bytes)?;
        eprintln!("[mira voice] complete PCM {} ms",started.elapsed().as_millis());
        // At most 12 entries AND one million samples (about 2 MB PCM).
        while self.cache.len()>=12||self.cache.iter().map(|(_,p)|p.samples().len()).sum::<usize>()+pcm.samples().len()>1_000_000{if self.cache.pop_front().is_none(){break;}}
        self.last=Some((text.clone(),std::time::Instant::now()));self.cache.push_back((text,pcm.clone()));Ok(pcm)
    }
}
pub struct ElevenLabs { path:PathBuf, session:Option<Result<Session,&'static str>> }
impl ElevenLabs {
    pub fn new(path:PathBuf)->Self{Self{path,session:None}}
}
impl Synth for ElevenLabs{
    fn on_scope_change(&mut self){if let Some(Ok(s))=&mut self.session{s.cache.clear();s.last=None;}}
    fn on_idle(&mut self){self.on_scope_change();}
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>{self.synthesize_cancellable(s,&AtomicBool::new(false))}
    fn synthesize_cancellable(&mut self,s:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{self.render(s,cancel,None)}
    fn synthesize_progressive(&mut self,s:&Speech,cancel:&AtomicBool,feed:&voice::StreamFeed)->Result<Pcm,&'static str>{self.render(s,cancel,Some(feed))}
}
impl ElevenLabs{
    fn render(&mut self,s:&Speech,cancel:&AtomicBool,feed:Option<&voice::StreamFeed>)->Result<Pcm,&'static str>{
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let path=&self.path;
        // Missing/disabled configuration is not a permanent failure. Re-read on
        // a later utterance, without retrying any paid synthesis request.
        if self.session.as_ref().is_some_and(Result::is_err){self.session=None;}
        match self.session.get_or_insert_with(||Session::load(path)){
            Ok(session)=>{
                let current=read_config(path)?;
                if current.key!=session.config.key||current.voice_id!=session.config.voice_id||current.limit!=session.config.limit||current.preview!=session.config.preview||current.model!=session.config.model{
                    return Err("ElevenLabs configuration changed; restart game");
                }
                session.render(s,cancel,feed)
            },
            Err(reason)=>Err(*reason),
        }
    }
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn explicit_enable_and_valid_id(){
        assert!(parse_config(br#"{"api_key":"dummy","voice_id":"test"}"#).is_err());
        assert!(parse_config(br#"{"enabled":true,"api_key":"dummy","voice_id":"../bad"}"#).is_err());
        assert_eq!(parse_config(br#"{"enabled":true,"api_key":"dummy","voice_id":"test"}"#).unwrap().limit,3000);
    }
    #[test] fn limit_and_preview_validation(){
        assert!(parse_config(br#"{"enabled":true,"api_key":"dummy","voice_id":"test","session_char_limit":10001}"#).is_err());
        assert!(parse_config(br#"{"enabled":true,"api_key":"dummy","voice_id":"test","test_performance":"arbitrary"}"#).is_err());
    }
    #[test] fn local_tags_and_alert_priority(){
        let s=Speech::new(1,1,Tone::Normal,"Olá [shouts], 2 blocos.").unwrap();
        let t=render_text(&s,Performance::preview("laugh")).unwrap();
        assert!(t.starts_with("[laughs] [happily] "));assert!(!t.contains("[shouts]"));assert!(t.contains("dois"));
        let a=Speech::new(2,1,Tone::Alert,"Perigo!").unwrap();
        assert_eq!(render_text(&a,Performance::preview("whisper")).unwrap(),"[worried] Perigo!");
    }
    #[test] fn bounded_pcm(){
        let p=decode_pcm(&[1,0,255,255]).unwrap();assert_eq!(p.rate(),RATE);assert_eq!(p.samples(),&[1,-1]);
        assert!(decode_pcm(&[]).is_err());assert!(decode_pcm(&[0]).is_err());assert!(decode_pcm(&vec![0;MAX_PCM+2]).is_err());
    }
}
