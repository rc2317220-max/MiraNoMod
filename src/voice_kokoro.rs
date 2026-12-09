//! Experimental offline neural TTS; no HTTP or external process.
use crate::voice::{Pcm,Speech,Synth,Tone};
use any_tts::{TtsConfig,ModelType,DeviceSelection,DType,SynthesisRequest,TtsModel};
use any_tts::models::kokoro::KokoroModel;
use sha2::{Digest,Sha256};
use std::{collections::VecDeque,path::{Path,PathBuf},io::Read,sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};

const WEIGHT_HASH:&str="496dba118d1a58f5f3db2efc88dbdc216e0483fc89fe6e47ee1f2c53f18ad1e4";
const VOICE_HASH:&str="07e4ff987c5d5a8c3995efd15cc4f0db7c4c15e881b198d8ab7f67ecf51f5eb7";
const CONFIG:&[u8]=include_bytes!("voice_kokoro_config.json");
const RATE:u32=24_000;
const CAP:usize=RATE as usize*crate::voice::MAX_SECONDS as usize;

fn checked(path:&Path,cap:usize,expected:&str)->Result<Vec<u8>,&'static str>{
    let f=std::fs::File::open(path).map_err(|_|"voice asset missing")?;
    let size=f.metadata().map_err(|_|"voice asset metadata failed")?.len();
    if size==0||size>cap as u64{return Err("voice asset size invalid");}
    let mut bytes=Vec::new();
    bytes.try_reserve_exact(size as usize).map_err(|_|"voice asset memory unavailable")?;
    f.take(cap as u64+1).read_to_end(&mut bytes).map_err(|_|"voice asset read failed")?;
    if bytes.len()!=size as usize||format!("{:x}",Sha256::digest(&bytes))!=expected{return Err("voice asset hash mismatch");}
    Ok(bytes)
}
const CACHE_BYTES:usize=2*1024*1024;
const CACHE_COUNT:usize=8;
struct Cached{tone:Tone,text:String,pcm:Pcm}
pub struct Kokoro{dir:PathBuf,model:Option<KokoroModel>,retry_at:Option<Instant>,cache:VecDeque<Cached>}
impl Kokoro{
    pub fn new(dir:PathBuf)->Self{Self{dir,model:None,retry_at:None,cache:VecDeque::new()}}
    fn cacheable(s:&Speech)->bool{
        // Only fixed non-personal replies. Dynamic coordinates, inventory,
        // player names, landmarks and arbitrary messages are never cached.
        matches!(s.text.as_str(),
            "Estou aqui. De que você precisa?"|"Olá! Como posso ajudar?"|
            "Estou ficando sem ar! Preciso procurar uma saída."|
            "Estou na lava! Preciso sair daqui."|
            "Estou pegando fogo. Vou priorizar minha segurança."|
            "Estou em uma queda perigosa!"|
            "Fui atingida recentemente. Vou interromper o trabalho enquanto avalio o perigo."|
            "Minha vida está muito baixa. Preciso me proteger.")
    }
    fn cache_get(&mut self,s:&Speech)->Option<Pcm>{
        if !Self::cacheable(s){return None;}
        let i=self.cache.iter().position(|c|c.tone==s.tone&&c.text==s.text)?;
        let hit=self.cache.remove(i)?;
        let pcm=hit.pcm.clone();self.cache.push_back(hit);Some(pcm)
    }
    fn cache_put(&mut self,s:&Speech,pcm:&Pcm){
        if !Self::cacheable(s){return;}
        let bytes=pcm.samples().len()*2+s.text.len();
        if bytes>CACHE_BYTES{return;}
        while self.cache.len()>=CACHE_COUNT||self.cache.iter().map(|c|c.pcm.samples().len()*2+c.text.len()).sum::<usize>()+bytes>CACHE_BYTES{
            if self.cache.pop_front().is_none(){return;}
        }
        self.cache.push_back(Cached{tone:s.tone,text:s.text.clone(),pcm:pcm.clone()});
    }
    fn load(&mut self)->Result<(),&'static str>{
        if self.model.is_some(){return Ok(());}
        if self.retry_at.is_some_and(|t|Instant::now()<t){return Err("voice model retry cooldown");}
        self.retry_at=Some(Instant::now()+Duration::from_secs(30));
        let voice=checked(&self.dir.join("voices/pf_dora.pt"),1_048_576,VOICE_HASH)?;
        let weights=checked(&self.dir.join("kokoro-v1_0.pth"),340_000_000,WEIGHT_HASH)?;
        let config=TtsConfig::new(ModelType::Kokoro)
            .with_device(DeviceSelection::Cpu).with_dtype(DType::F32)
            .with_config_bytes(CONFIG.to_vec())
            .with_weight_bytes("kokoro-v1_0.pth",weights)
            .with_voice_bytes("pf_dora",voice);
        let model=KokoroModel::load(config).map_err(|_|"neural model initialization failed")?;
        if model.sample_rate()!=RATE{return Err("unexpected model sample rate");}
        self.model=Some(model);self.retry_at=None;
        Ok(())
    }
}
impl Synth for Kokoro{
    fn on_idle(&mut self){if self.model.take().is_some(){eprintln!("[mira voice] idle model released");}}
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>{
        self.synthesize_cancellable(s,&AtomicBool::new(false))
    }
    fn synthesize_cancellable(&mut self,s:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{
        let started=Instant::now();
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        if let Some(pcm)=self.cache_get(s){eprintln!("[mira voice] cached fixed reply");return Ok(pcm);}
        self.load()?;
        let model=self.model.as_ref().ok_or("voice model unavailable")?;
        let speed=match s.tone{Tone::Social=>0.96,Tone::Normal=>1.0,Tone::Alert=>1.10};
        let mut out=Vec::new();
        for part in crate::voice::split_speech(&s.text)?{
            if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
            let req=SynthesisRequest::new(part).with_language("pt-br").with_voice("pf_dora").with_speed(speed);
            let audio=model.synthesize(&req).map_err(|_|"neural synthesis failed")?;
            if audio.sample_rate!=RATE||audio.samples.len()>CAP-out.len()||audio.samples.is_empty()||audio.samples.iter().any(|s|!s.is_finite()){return Err("invalid neural PCM");}
            let start=out.len();
            out.extend(audio.samples.into_iter().map(|x|(x.clamp(-1.0,1.0)*32767.0).round() as i16));
            crate::voice::soften_edges(&mut out[start..],RATE);
        }
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let pcm=Pcm::new(RATE,out).ok_or("invalid neural PCM")?;
        self.cache_put(s,&pcm);
        let ms=started.elapsed().as_millis();let audio_ms=pcm.samples().len() as u128*1000/u128::from(RATE);
        eprintln!("[mira voice] synthesis {ms}ms, audio {audio_ms}ms, RTF {:.3}",ms as f64/audio_ms.max(1) as f64);
        Ok(pcm)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn cache_is_fixed_and_tone_specific(){
        let mut k=Kokoro::new(PathBuf::new());
        let a=Speech::new(1,1,Tone::Social,"Olá! Como posso ajudar?").unwrap();
        let b=Speech::new(2,1,Tone::Alert,"Olá! Como posso ajudar?").unwrap();
        let private=Speech::new(3,1,Tone::Normal,"Estou em 12, 64, 9.").unwrap();
        let pcm=Pcm::new(RATE,vec![1;240]).unwrap();
        k.cache_put(&a,&pcm);k.cache_put(&private,&pcm);
        assert_eq!(k.cache.len(),1);assert!(k.cache_get(&a).is_some());assert!(k.cache_get(&b).is_none());assert!(k.cache_get(&private).is_none());
    }
}
