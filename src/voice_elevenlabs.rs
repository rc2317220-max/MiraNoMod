//! One HTTPS request per complete utterance. No host calls or local neural model.
//! Never log credentials, text, HTTP bodies or raw provider errors.
use crate::voice::{Pcm,Speech,Synth,Tone};
use std::{collections::VecDeque,io::Read,path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};
const RATE:u32=24_000;
const CAP:usize=RATE as usize*crate::voice::MAX_SECONDS as usize*2;
const CACHE_CAP:usize=2*1024*1024;
const CACHE_COUNT:usize=8;
#[derive(PartialEq,Eq)]
struct Settings{key:String,voice:String}
fn read_small(path:&Path,cap:usize)->Result<String,&'static str>{
    let f=std::fs::File::open(path).map_err(|_|"ElevenLabs configuration missing")?;
    let mut text=String::new();
    f.take(cap as u64+1).read_to_string(&mut text).map_err(|_|"ElevenLabs configuration unreadable")?;
    if text.len()>cap{return Err("ElevenLabs configuration too large");}
    Ok(text.trim().to_owned())
}
fn settings(dir:&Path)->Result<Settings,&'static str>{
    if read_small(&dir.join("enabled.txt"),16)?!="true"{return Err("ElevenLabs disabled");}
    let key=read_small(&dir.join("api-key.txt"),512)?;
    let voice=read_small(&dir.join("voice-id.txt"),128)?;
    if key.is_empty()||!key.bytes().all(|b|b.is_ascii_graphic())||!valid_voice(&voice){return Err("ElevenLabs configuration invalid");}
    Ok(Settings{key,voice})
}
fn valid_voice(s:&str)->bool{(1..=128).contains(&s.len())&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')}
fn decode(bytes:&[u8])->Result<Pcm,&'static str>{
    if bytes.is_empty()||bytes.len()>CAP||bytes.len()%2!=0||bytes.starts_with(b"RIFF")||bytes.starts_with(b"ID3"){return Err("ElevenLabs invalid PCM");}
    let mut samples:Vec<i16>=bytes.chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])).collect();
    crate::voice::soften_edges(&mut samples,RATE);
    Pcm::new(RATE,samples).ok_or("ElevenLabs invalid PCM")
}
struct Cached{tone:Tone,text:String,pcm:Pcm}
pub struct ElevenLabs{dir:PathBuf,agent:Option<ureq::Agent>,active:Option<Settings>,cache:VecDeque<Cached>,retry_at:Option<Instant>}
impl ElevenLabs{
    pub fn new(dir:PathBuf)->Self{Self{dir,agent:None,active:None,cache:VecDeque::new(),retry_at:None}}
    fn cache_get(&mut self,s:&Speech)->Option<Pcm>{
        let i=self.cache.iter().position(|c|c.tone==s.tone&&c.text==s.text)?;
        let hit=self.cache.remove(i)?;let pcm=hit.pcm.clone();self.cache.push_back(hit);Some(pcm)
    }
    fn cache_put(&mut self,s:&Speech,pcm:&Pcm){
        let size=pcm.samples().len()*2+s.text.len();
        if size>CACHE_CAP{return;}
        while self.cache.len()>=CACHE_COUNT||self.cache.iter().map(|c|c.pcm.samples().len()*2+c.text.len()).sum::<usize>()+size>CACHE_CAP{
            if self.cache.pop_front().is_none(){return;}
        }
        self.cache.push_back(Cached{tone:s.tone,text:s.text.clone(),pcm:pcm.clone()});
    }
    fn agent(&mut self)->&ureq::Agent{
        self.agent.get_or_insert_with(||ureq::Agent::config_builder()
            .https_only(true).max_redirects(0).proxy(None)
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_global(Some(Duration::from_secs(15)))
            .build().into())
    }
}
impl Synth for ElevenLabs{
    fn on_idle(&mut self){self.cache.clear();self.active=None;self.agent=None;}
    fn on_scope_change(&mut self){self.cache.clear();}
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>{self.synthesize_cancellable(s,&AtomicBool::new(false))}
    fn synthesize_cancellable(&mut self,s:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let conf=match settings(&self.dir){Ok(c)=>c,Err(e)=>{self.cache.clear();self.active=None;return Err(e);}};
        if self.active.as_ref()!=Some(&conf){self.cache.clear();self.retry_at=None;self.active=Some(conf);}
        if let Some(pcm)=self.cache_get(s){return Ok(pcm);}
        if self.retry_at.is_some_and(|t|Instant::now()<t){return Err("ElevenLabs cooldown");}
        let conf=self.active.as_ref().ok_or("ElevenLabs not configured")?;
        let url=format!("https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=pcm_24000",conf.voice);
        let key=conf.key.clone();
        let started=Instant::now();
        let speed=match s.tone{Tone::Social=>0.96,Tone::Normal=>1.0,Tone::Alert=>1.10};
        let payload=serde_json::json!({"text":s.text,"model_id":"eleven_flash_v2_5","language_code":"pt","voice_settings":{"stability":0.5,"similarity_boost":0.75,"speed":speed}});
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        // No retries: a provider may have already charged a timed-out request.
        self.retry_at=Some(Instant::now()+Duration::from_secs(10));
        let mut response=match self.agent().post(&url).header("xi-api-key",&key).header("Accept","application/octet-stream").send_json(&payload){
            Ok(r)=>r,
            Err(ureq::Error::StatusCode(429))=>{self.retry_at=Some(Instant::now()+Duration::from_secs(60));return Err("ElevenLabs rate or quota limit");},
            Err(ureq::Error::StatusCode(401|403))=>{self.retry_at=Some(Instant::now()+Duration::from_secs(60));return Err("ElevenLabs authentication refused");},
            Err(_)=>return Err("ElevenLabs request failed"),
        };
        if response.status().as_u16()!=200{return Err("ElevenLabs unexpected status");}
        let content=response.headers().get("content-type").and_then(|v|v.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("").trim();
        if !matches!(content,"audio/pcm"|"audio/x-pcm"|"audio/raw"|"audio/l16"|"audio/L16"|"application/octet-stream"|"audio/mpeg"){return Err("ElevenLabs unexpected audio type");}
        // Provider uses a generic audio/mpeg response label on its TTS endpoint;
        // reject obvious encoded file headers, and request PCM explicitly.
        let mut bytes=Vec::new();
        let mut body=response.body_mut().as_reader().take(CAP as u64+1);
        let mut chunk=[0u8;8192];
        loop{
            if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
            let n=body.read(&mut chunk).map_err(|_|"ElevenLabs audio read failed")?;
            if n==0{break;}
            bytes.extend_from_slice(&chunk[..n]);
            if bytes.len()>CAP{return Err("ElevenLabs audio too large");}
        }
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let pcm=decode(&bytes)?;
        self.retry_at=None;self.cache_put(s,&pcm);
        eprintln!("[mira voice] ElevenLabs complete PCM: {}ms, {} frames",started.elapsed().as_millis(),pcm.samples().len());
        Ok(pcm)
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn voice_id_cannot_redirect(){for id in ["","../voice","a?x=y","a/b","a\nb","https://other"]{assert!(!valid_voice(id));}assert!(valid_voice("voice_123"));}
 #[test]fn pcm_rejects_bad_lengths(){assert!(decode(&[]).is_err());assert!(decode(&[1,2,3]).is_err());assert!(decode(b"RIFF1234").is_err());assert!(decode(b"ID3abc").is_err());}
 #[test]fn pcm_complete_frames(){let p=decode(&[1,0,255,255,0,128,255,127]).unwrap();assert_eq!(p.rate(),RATE);assert_eq!(p.samples().len(),4);}
}
