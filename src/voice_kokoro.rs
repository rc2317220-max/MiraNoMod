//! Experimental offline neural TTS; no HTTP or external process.
use crate::voice::{Pcm,Speech,Synth,Tone};
use any_tts::{TtsConfig,ModelType,DeviceSelection,DType,SynthesisRequest,TtsModel};
use any_tts::models::kokoro::KokoroModel;
use sha2::{Digest,Sha256};
use std::{path::{Path,PathBuf},io::Read,sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};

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
pub struct Kokoro{dir:PathBuf,model:Option<KokoroModel>,retry_at:Option<Instant>}
impl Kokoro{
    pub fn new(dir:PathBuf)->Self{Self{dir,model:None,retry_at:None}}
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
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>{
        self.synthesize_cancellable(s,&AtomicBool::new(false))
    }
    fn synthesize_cancellable(&mut self,s:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{
        let started=Instant::now();
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        self.load()?;
        let model=self.model.as_ref().ok_or("voice model unavailable")?;
        let speed=match s.tone{Tone::Social=>0.96,Tone::Normal=>1.0,Tone::Alert=>1.10};
        let mut out=Vec::new();
        for part in crate::voice::split_speech(&s.text)?{
            if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
            let req=SynthesisRequest::new(part).with_language("pt-br").with_voice("pf_dora").with_speed(speed);
            let audio=model.synthesize(&req).map_err(|_|"neural synthesis failed")?;
            if audio.sample_rate!=RATE||audio.samples.len()>CAP-out.len()||audio.samples.is_empty()||audio.samples.iter().any(|s|!s.is_finite()){return Err("invalid neural PCM");}
            out.extend(audio.samples.into_iter().map(|x|(x.clamp(-1.0,1.0)*32767.0).round() as i16));
        }
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        let pcm=Pcm::new(RATE,out).ok_or("invalid neural PCM")?;
        eprintln!("[mira voice] synthesis {} ms, {} frames",started.elapsed().as_millis(),pcm.samples().len());
        Ok(pcm)
    }
}
