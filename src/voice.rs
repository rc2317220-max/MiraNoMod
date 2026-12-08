//! Offline voice boundary. Validated envelopes, bounded queue, isolated synthesis
//! and owned mono PCM. No world access, remote service, raw chat or mixer locks.
use std::{collections::VecDeque,sync::mpsc,thread};
#[path="voice_text.rs"] mod voice_text;
pub use voice_text::normalize;
pub const MAX_TEXT:usize=512;
pub const MAX_SECONDS:u32=20;
pub const MAX_BYTES:usize=48_000*MAX_SECONDS as usize*2;
const MAX_QUEUE:usize=8;
const TTL:u64=12_000;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Tone{Social,Normal,Alert}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Speech{pub serial:u64,pub emitter:u32,pub tone:Tone,pub text:String}
impl Speech{
    pub fn new(serial:u64,emitter:u32,tone:Tone,text:&str)->Option<Self>{
        if serial==0||emitter==0||text.len()>MAX_TEXT||text.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){return None;}
        let text=text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty()||text.len()>MAX_TEXT{return None;}
        Some(Self{serial,emitter,tone,text})
    }
    pub fn from_reply(serial:u64,emitter:u32,line:&str)->Option<Self>{
        Self::new(serial,emitter,Tone::Normal,&spoken_text(line)?)
    }
    pub fn encode(&self)->Vec<u8>{
        let mut b=Vec::with_capacity(14+self.text.len());b.push(1);b.extend(self.serial.to_le_bytes());b.extend(self.emitter.to_le_bytes());b.push(self.tone as u8);b.extend(self.text.as_bytes());b
    }
    pub fn decode(b:&[u8])->Option<Self>{
        if !(15..=14+MAX_TEXT).contains(&b.len())||b[0]!=1{return None;}
        Self::new(u64::from_le_bytes(b[1..9].try_into().ok()?),u32::from_le_bytes(b[9..13].try_into().ok()?),match b[13]{0=>Tone::Social,1=>Tone::Normal,2=>Tone::Alert,_=>return None},std::str::from_utf8(&b[14..]).ok()?)
    }
}
/// Long answers stay intact in chat. Speech uses a complete factual sentence
/// plus an explicit pointer to the text, never an arbitrary byte truncation.
pub fn spoken_text(line:&str)->Option<String>{
    let raw=line.strip_prefix("Mira: ")?;
    if raw.len()>4096||raw.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){return None;}
    let t=raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty(){return None;}
    if t.len()<=220&&t.split_whitespace().count()<=30{return Some(t);}
    for (i,c) in t.char_indices(){
        if matches!(c,'.'|'?'|'!')&&t[i+c.len_utf8()..].starts_with(' '){
            let sentence=&t[..i+c.len_utf8()];
            if sentence.len()<=180&&sentence.split_whitespace().count()<=25{return Some(format!("{sentence} Os detalhes estão no chat."));}
            break;
        }
    }
    Some("Confira minha resposta completa no chat.".into())
}
#[derive(Clone,Debug)]
pub struct Job<K>{pub speech:Speech,pub scope:K,pub epoch:u64,pub deadline:u64}
pub struct Queue<K>{jobs:VecDeque<Job<K>>,epoch:u64,last:u64}
impl<K> Queue<K>{
    pub fn new()->Self{Self{jobs:VecDeque::new(),epoch:1,last:0}}
    pub fn reset(&mut self){self.jobs.clear();self.epoch=self.epoch.wrapping_add(1);self.last=0;}
    pub fn epoch(&self)->u64{self.epoch}
    pub fn clear_pending(&mut self){self.jobs.clear();}
    pub fn live(&self,j:&Job<K>,now:u64)->bool{j.epoch==self.epoch&&now<j.deadline}
    fn purge(&mut self,now:u64){self.jobs.retain(|j|now<j.deadline);}
    pub fn push(&mut self,speech:Speech,scope:K,now:u64)->bool{
        self.purge(now);
        if speech.serial<=self.last{return false;}
        // A dropped message is not replayable. Alerts supersede older social speech.
        self.last=speech.serial;
        if speech.tone==Tone::Alert{self.jobs.retain(|j|j.speech.tone==Tone::Alert);}
        if self.jobs.len()>=MAX_QUEUE{
            let Some(i)=self.jobs.iter().enumerate().filter(|(_,j)|j.speech.tone<=speech.tone).min_by_key(|(_,j)|j.speech.tone).map(|(i,_)|i)else{return false;};self.jobs.remove(i);
        }
        self.jobs.push_back(Job{speech,scope,epoch:self.epoch,deadline:now.saturating_add(TTL)});true
    }
    pub fn take(&mut self,now:u64)->Option<Job<K>>{
        self.purge(now);let tone=self.jobs.iter().map(|j|j.speech.tone).max()?;
        let index=self.jobs.iter().position(|j|j.speech.tone==tone)?;self.jobs.remove(index)
    }
    pub fn higher_than(&mut self,tone:Tone,now:u64)->bool{self.purge(now);self.jobs.iter().any(|j|j.speech.tone>tone)}
}
#[derive(Debug)]
pub struct Pcm{rate:u32,samples:Vec<i16>}
impl Pcm{
    pub fn rate(&self)->u32{self.rate}
    pub fn samples(&self)->&[i16]{&self.samples}
    pub fn new(rate:u32,samples:Vec<i16>)->Option<Self>{
        if !(8_000..=48_000).contains(&rate)||samples.is_empty()||samples.len()>rate as usize*MAX_SECONDS as usize{return None;}
        Some(Self{rate,samples})
    }
    pub fn wav(&self)->Vec<u8>{
        let n=(self.samples.len()*2) as u32;let mut b=Vec::with_capacity(n as usize+44);
        b.extend(b"RIFF");b.extend((n+36).to_le_bytes());b.extend(b"WAVEfmt ");b.extend(16u32.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(self.rate.to_le_bytes());b.extend((self.rate*2).to_le_bytes());b.extend(2u16.to_le_bytes());b.extend(16u16.to_le_bytes());b.extend(b"data");b.extend(n.to_le_bytes());for x in &self.samples{b.extend(x.to_le_bytes());}b
    }
    /// Strict PCM16 mono; only the explicitly selected eSpeak host prototype
    /// may use its documented stdout placeholder length. No generic truncation.
    pub fn from_wav(b:&[u8],espeak_stream:bool)->Option<Self>{
        if b.len()<44||b.len()>MAX_BYTES+4096||&b[..4]!=b"RIFF"||&b[8..12]!=b"WAVE"{return None;}
        let word=|i:usize|->Option<u32>{Some(u32::from_le_bytes(b.get(i..i+4)?.try_into().ok()?))};
        let riff:u32=word(4)?;
        let streamed=espeak_stream&&riff==0x7ffff024;
        if !streamed&&(riff as usize).checked_add(8)!=Some(b.len()){return None;}
        let mut pos=12;let mut rate=None;let mut data=None;
        while pos+8<=b.len(){
            let kind=&b[pos..pos+4];let declared=word(pos+4)?;pos+=8;
            let n=if streamed&&kind==b"data"&&declared==0x7ffff000{b.len()-pos}else{declared as usize};
            let end=pos.checked_add(n)?;let c=b.get(pos..end)?;
            match kind{
                b"fmt "=>{if rate.is_some()||n<16||c[0..4]!=[1,0,1,0]||c[12..16]!=[2,0,16,0]{return None;}let r=u32::from_le_bytes(c[4..8].try_into().ok()?);if u32::from_le_bytes(c[8..12].try_into().ok()?)!=r.checked_mul(2)?{return None;}rate=Some(r);},
                b"data"=>{if data.is_some()||n%2!=0||n>MAX_BYTES{return None;}data=Some(c);},_=>{}
            }
            pos=end.checked_add(n%2)?;
        }
        if pos!=b.len(){return None;}
        Self::new(rate?,data?.chunks_exact(2).map(|x|i16::from_le_bytes([x[0],x[1]])).collect())
    }
}
pub struct Clip(std::vec::IntoIter<i16>);
impl Clip{pub fn new(p:Pcm)->Self{Self(p.samples.into_iter())}pub fn read(&mut self,out:&mut [i16])->usize{let mut n=0;for (o,s) in out.iter_mut().zip(self.0.by_ref()){*o=s;n+=1;}n}}
/// Bound each neural inference request, without splitting UTF-8 words.
pub fn split_speech(text:&str)->Result<Vec<String>,&'static str>{
    let mut parts=Vec::new();let mut part=String::new();
    let normalized=normalize(text);
    for word in normalized.split_whitespace(){
        if word.len()>96{return Err("voice word too long");}
        if !part.is_empty()&&part.len()+1+word.len()>96{parts.push(std::mem::take(&mut part));}
        if !part.is_empty(){part.push(' ');}
        part.push_str(word);
    }
    if !part.is_empty(){parts.push(part);}
    if parts.is_empty()||parts.len()>12{return Err("voice text too long");}
    Ok(parts)
}
#[test]fn neural_parts_bounded(){
    let s="madeira ".repeat(40);
    let parts=split_speech(&s).unwrap();
    assert!(parts.iter().all(|p|p.len()<=96));
    assert_eq!(parts.join(" "),s.trim());
    assert!(split_speech(&"a".repeat(97)).is_err());
}
pub trait Synth:Send+'static{fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>;}
/// Exactly one synthesis thread. No blocking send, wait or model calls on the client.
pub struct Worker<K>{tx:mpsc::SyncSender<Job<K>>,rx:mpsc::Receiver<(Job<K>,Result<Pcm,&'static str>)>,busy:bool,failed:bool}
impl<K:Send+'static> Worker<K>{
    pub fn new(mut backend:impl Synth)->std::io::Result<Self>{
        let (tx,work)=mpsc::sync_channel::<Job<K>>(1);let (done,rx)=mpsc::sync_channel(1);
        thread::Builder::new().name("mira-tts".into()).spawn(move||while let Ok(job)=work.recv(){
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||backend.synthesize(&job.speech))).unwrap_or(Err("backend panic"));
            if done.send((job,result)).is_err(){break;}
        })?;Ok(Self{tx,rx,busy:false,failed:false})
    }
    pub fn idle(&self)->bool{!self.busy&&!self.failed}
    pub fn failed(&self)->bool{self.failed}
    pub fn submit(&mut self,j:Job<K>)->bool{
        if !self.idle(){return false;}match self.tx.try_send(j){Ok(())=>{self.busy=true;true},Err(_)=>{self.failed=true;false}}
    }
    pub fn poll(&mut self)->Option<(Job<K>,Result<Pcm,&'static str>)>{match self.rx.try_recv(){Ok(r)=>{self.busy=false;Some(r)},Err(mpsc::TryRecvError::Empty)=>None,Err(mpsc::TryRecvError::Disconnected)=>{self.failed=true;self.busy=false;None}}}
}
/// Host-only experimental backend. Never built into Android/default SMOD.
/// A fixed local binary and explicit timeout; no shell, URLs or user-supplied paths.
#[cfg(any(test,all(target_os="linux",mira_host_voice)))]
pub struct HostEspeak;
#[cfg(any(test,all(target_os="linux",mira_host_voice)))]
impl Synth for HostEspeak{
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>{
        use std::{process::{Command as Process,Stdio},io::{Read,Write}};
        let (speed,pitch)=match s.tone{Tone::Social=>("148","48"),Tone::Normal=>("155","46"),Tone::Alert=>("175","52")};
        let mut child=Process::new("/usr/bin/timeout").args(["--kill-after=1s","8s","/usr/bin/espeak","-v","pt-br+f3","-s",speed,"-p",pitch,"--stdout","--stdin"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_|"local backend unavailable")?;
        let input=child.stdin.take().ok_or("stdin").and_then(|mut w|w.write_all(s.text.as_bytes()).map_err(|_|"stdin"));
        let mut b=Vec::new();let read=child.stdout.take().ok_or("stdout").and_then(|r|r.take((MAX_BYTES+4097) as u64).read_to_end(&mut b).map_err(|_|"stdout"));
        if input.is_err()||read.is_err()||b.len()>MAX_BYTES+4096{let _=child.kill();let _=child.wait();return Err("invalid synthesis output");}
        if !child.wait().map_err(|_|"wait")?.success(){return Err("synthesis refused or timed out");}
        Pcm::from_wav(&b,true).ok_or("invalid PCM or utterance too long")
    }
}

#[cfg(test)]mod tests{
 use super::*;
 fn s(n:u64,t:Tone)->Speech{Speech::new(n,1,t,"Olá, estou aqui.").unwrap()}
 #[test]fn envelope_roundtrip(){let s=s(1,Tone::Normal);assert_eq!(Speech::decode(&s.encode()),Some(s));}
 #[test]fn envelope_bad(){for b in [vec![],vec![1;600],vec![2;15],vec![1;14]]{assert!(Speech::decode(&b).is_none());}let mut b=s(1,Tone::Normal).encode();b[13]=5;assert!(Speech::decode(&b).is_none());b[13]=1;b[14]=255;assert!(Speech::decode(&b).is_none());}
 #[test]fn text_bounds(){assert!(Speech::new(0,1,Tone::Normal,"oi").is_none());assert!(Speech::new(1,0,Tone::Normal,"oi").is_none());assert!(Speech::new(1,1,Tone::Normal,"\0").is_none());assert!(Speech::new(1,1,Tone::Normal,&"á".repeat(257)).is_none());assert!(Speech::new(1,1,Tone::Normal,"  ").is_none());}
 #[test]fn only_character_reply(){assert!(Speech::from_reply(1,1,"Sistema Mira: indisponível").is_none());assert_eq!(Speech::from_reply(1,1,"Mira: Oi.\nTudo bem?").unwrap().text,"Oi. Tudo bem?");}
 #[test]fn long_reply_complete_sentence(){let line=format!("Mira: O projeto exige 96 blocos. {}", "O terreno ainda precisa de verificação. ".repeat(10));let s=spoken_text(&line).unwrap();assert_eq!(s,"O projeto exige 96 blocos. Os detalhes estão no chat.");assert!(spoken_text(&format!("Mira: {}", "á".repeat(210))).unwrap().contains("chat"));}
 #[test]fn no_silent_eviction_of_high_priority(){let mut q=Queue::new();q.push(s(1,Tone::Normal),3,0);for i in 2..=8{q.push(s(i,Tone::Social),3,0);}q.push(s(9,Tone::Normal),3,0);assert_eq!(q.take(0).unwrap().speech.serial,1);assert_eq!(q.take(0).unwrap().speech.serial,9);assert_eq!(q.take(0).unwrap().speech.serial,3);}
 #[test]fn queue_replay_and_bound(){let mut q=Queue::new();for i in 1..=20{assert!(q.push(s(i,Tone::Normal),3,0));}assert_eq!(q.jobs.len(),8);assert!(!q.push(s(19,Tone::Alert),3,0));assert_eq!(q.take(0).unwrap().speech.serial,13);}
 #[test]fn priority(){let mut q=Queue::new();q.push(s(1,Tone::Social),3,0);q.push(s(2,Tone::Alert),3,1);assert!(q.higher_than(Tone::Normal,1));assert_eq!(q.take(1).unwrap().speech.serial,2);assert!(q.take(1).is_none());}
 #[test]fn alert_not_evicted(){let mut q=Queue::new();for i in 1..=8{q.push(s(i,Tone::Alert),3,0);}assert!(!q.push(s(9,Tone::Normal),3,0));assert_eq!(q.take(0).unwrap().speech.serial,1);}
 #[test]fn expiry_and_epoch(){let mut q=Queue::new();q.push(s(1,Tone::Normal),1,0);let j=q.take(1).unwrap();assert!(q.live(&j,11_999));assert!(!q.live(&j,12_000));q.reset();assert!(!q.live(&j,2));assert!(q.push(s(1,Tone::Normal),2,3));}
 #[test]fn wav_roundtrip(){let p=Pcm::new(24_000,vec![-32768,0,32767]).unwrap();let q=Pcm::from_wav(&p.wav(),false).unwrap();assert_eq!(q.samples,p.samples);assert_eq!(q.rate,p.rate);}
 #[test]fn wav_invalid(){let mut b=Pcm::new(24_000,vec![1,2,3]).unwrap().wav();b[22]=2;assert!(Pcm::from_wav(&b,false).is_none());b[22]=1;b.pop();assert!(Pcm::from_wav(&b,false).is_none());assert!(Pcm::new(48_001,vec![1]).is_none());assert!(Pcm::new(8000,vec![0;160001]).is_none());}
 #[test]fn clip_no_lock_or_padding(){let mut c=Clip::new(Pcm::new(22050,vec![1,2,3]).unwrap());let mut a=[0;2];assert_eq!(c.read(&mut a),2);assert_eq!(a,[1,2]);assert_eq!(c.read(&mut a),1);assert_eq!(a[0],3);assert_eq!(c.read(&mut a),0);}
 struct Stub;impl Synth for Stub{fn synthesize(&mut self,_:&Speech)->Result<Pcm,&'static str>{Ok(Pcm::new(22050,vec![1]).unwrap())}}
 #[test]fn worker_nonblocking_and_stale(){let mut q=Queue::new();q.push(s(1,Tone::Normal),1,0);let mut w=Worker::new(Stub).unwrap();assert!(w.submit(q.take(0).unwrap()));assert!(!w.idle());q.reset();let start=std::time::Instant::now();loop{if let Some((j,r))=w.poll(){assert!(r.is_ok());assert!(!q.live(&j,0));break;}assert!(start.elapsed().as_secs()<3);thread::sleep(std::time::Duration::from_millis(1));}assert!(w.idle());}
  #[test]
  #[ignore="requires /usr/bin/espeak and /usr/bin/timeout; run in local voice lab"]
  fn real_backend_host_only(){let mut t=HostEspeak;let a=t.synthesize(&s(1,Tone::Normal)).unwrap();assert!(a.samples.iter().any(|x|x.abs_diff(0)>100));let b=t.synthesize(&Speech::new(2,1,Tone::Normal,"O projeto precisa de trinta e duas tábuas de carvalho.").unwrap()).unwrap();assert_ne!(a.samples,b.samples);}
  #[test]fn spoken_text_extracts_first_sentence(){let line=format!("Mira: Primeiro bloco. {}","Segundo bloco com detalhes extras. ".repeat(8));let s=spoken_text(&line).unwrap();assert_eq!(s,"Primeiro bloco. Os detalhes estão no chat.");}
  #[test]fn spoken_text_handles_question_and_exclamation(){let q=format!("Mira: Onde está a madeira? {}","Precisamos conferir o estoque antes. ".repeat(8));assert_eq!(spoken_text(&q).unwrap(),"Onde está a madeira? Os detalhes estão no chat.");let ex=format!("Mira: Cuidado ali! {}","Há uma ameaça perto da entrada. ".repeat(8));assert_eq!(spoken_text(&ex).unwrap(),"Cuidado ali! Os detalhes estão no chat.");}
  #[test]fn queue_purge_removes_expired(){let mut q=Queue::new();q.push(s(1,Tone::Normal),3,0);q.purge(20_000);assert!(q.take(20_000).is_none());}
  #[test]fn queue_clear_removes_all(){let mut q=Queue::new();q.push(s(1,Tone::Normal),3,0);q.clear_pending();assert!(q.take(0).is_none());}
  #[test]fn pcm_validates_rate_bounds(){assert!(Pcm::new(7999,vec![1]).is_none());assert!(Pcm::new(48001,vec![1]).is_none());assert!(Pcm::new(22050,vec![]).is_none());}
  #[test]fn pcm_validates_sample_count(){assert!(Pcm::new(22050,vec![0;48000*21]).is_none());}
  #[test]fn speech_encode_decode_preserves_tone(){for t in [Tone::Social,Tone::Normal,Tone::Alert]{let s=Speech::new(1,1,t,"teste").unwrap();assert_eq!(Speech::decode(&s.encode()).unwrap().tone,t);}}
}
