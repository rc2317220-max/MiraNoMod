//! Voice boundary. Validated envelopes, bounded queue, isolated synthesis
//! and owned mono PCM. No world access, raw chat or mixer locks.
#[path="voice_performance.rs"] pub mod performance;
use std::{collections::VecDeque,sync::{mpsc,Arc,atomic::{AtomicBool,Ordering}},thread};
#[path="voice_text.rs"] mod voice_text;
pub use voice_text::normalize;
pub const MAX_TEXT:usize=512;
pub const MAX_SECONDS:u32=20;
pub const MAX_BYTES:usize=48_000*MAX_SECONDS as usize*2;
const MAX_QUEUE:usize=8;
const TTL:u64=30_000;
const ALERT_TTL:u64=8_000;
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
        let ttl=if speech.tone==Tone::Alert{ALERT_TTL}else{TTL};
        self.jobs.push_back(Job{speech,scope,epoch:self.epoch,deadline:now.saturating_add(ttl)});true
    }
    pub fn take(&mut self,now:u64)->Option<Job<K>>{
        self.purge(now);let tone=self.jobs.iter().map(|j|j.speech.tone).max()?;
        let index=self.jobs.iter().position(|j|j.speech.tone==tone)?;self.jobs.remove(index)
    }
    pub fn higher_than(&mut self,tone:Tone,now:u64)->bool{self.purge(now);self.jobs.iter().any(|j|j.speech.tone>tone)}
    pub fn interrupts(&mut self,tone:Tone,now:u64)->bool{self.purge(now);self.jobs.iter().any(|j|interrupt(tone,j.speech.tone))}
}
#[derive(Clone,Debug)]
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
/// Only critical alerts interrupt a spoken sentence. Normal dialogue waits.
pub fn interrupt(playing:Tone,queued:Tone)->bool{queued==Tone::Alert&&playing!=Tone::Alert}
/// A full immutable PCM clip: no allocations, locks, decoding or inference
/// in the shared pull worker. Return only complete frames; zero means EOF.
pub struct Clip{samples:Vec<i16>,cursor:usize}
impl Clip{
    pub fn new(p:Pcm)->Self{Self{samples:p.samples,cursor:0}}
    pub fn read(&mut self,out:&mut[i16])->usize{
        let n=out.len().min(self.samples.len()-self.cursor);
        out[..n].copy_from_slice(&self.samples[self.cursor..self.cursor+n]);
        self.cursor+=n;n
    }
}
/// Short edge ramps suppress discontinuities at independently synthesized
/// segments, without deleting phonemes or inserting gaps.
pub fn soften_edges(samples:&mut[i16],rate:u32){
    let n=(rate as usize/500).min(samples.len()/2);
    if n==0{return;}
    let len=samples.len();
    for i in 0..n{
        samples[i]=(i32::from(samples[i])*i as i32/n as i32) as i16;
        let j=len-1-i;samples[j]=(i32::from(samples[j])*i as i32/n as i32) as i16;
    }
}
/// Lower only this Linux/Android worker's scheduling priority. On Linux
/// nice is per thread; do not alter process-wide environment or pool settings.
#[cfg(any(target_os="android",target_os="linux"))]
fn lower_worker_priority(){
    unsafe extern "C"{fn setpriority(which:i32,who:u32,prio:i32)->i32;}
    // PRIO_PROCESS=0, who=0 selects the calling thread on Linux.
    let result=unsafe{setpriority(0,0,5)};
    if result!=0{eprintln!("[mira voice] could not lower synthesis worker priority");}
}
#[cfg(not(any(target_os="android",target_os="linux")))]
fn lower_worker_priority(){}

/// Single-producer append-only PCM buffer, bounded to a complete utterance.
/// Publication uses release/acquire; each slot is written exactly once.
/// The audio reader never locks, allocates, or waits for network data.
pub const STREAM_RATE:u32=24_000;
const STREAM_CAP:usize=STREAM_RATE as usize*MAX_SECONDS as usize;
pub struct StreamFeed{
    data:Box<[std::sync::atomic::AtomicI16]>,
    published:std::sync::atomic::AtomicUsize,
    done:AtomicBool,aborted:AtomicBool,
    underrun:std::sync::atomic::AtomicUsize,
}
impl StreamFeed{
    pub fn new()->Self{Self{data:(0..STREAM_CAP).map(|_|std::sync::atomic::AtomicI16::new(0)).collect::<Vec<_>>().into_boxed_slice(),
        published:std::sync::atomic::AtomicUsize::new(0),done:AtomicBool::new(false),aborted:AtomicBool::new(false),underrun:std::sync::atomic::AtomicUsize::new(0)}}
    pub fn publish(&self,samples:&[i16])->Result<(),&'static str>{
        if self.aborted(){return Err("voice cancelled");}
        let start=self.published.load(Ordering::Relaxed);
        let end=start.checked_add(samples.len()).filter(|&n|n<=self.data.len()).ok_or("voice stream overflow")?;
        for (slot,&sample) in self.data[start..end].iter().zip(samples){slot.store(sample,Ordering::Relaxed);}
        self.published.store(end,Ordering::Release);Ok(())
    }
    pub fn count(&self)->usize{self.published.load(Ordering::Acquire)}
    pub fn underrun_frames(&self)->usize{self.underrun.load(Ordering::Relaxed)}
    pub fn finished(&self)->bool{self.done.load(Ordering::Acquire)}
    pub fn aborted(&self)->bool{self.aborted.load(Ordering::Acquire)}
    pub fn abort(&self){self.aborted.store(true,Ordering::Release);}
    fn finish(&self,ok:bool){if !ok{self.abort();}self.done.store(true,Ordering::Release);}
    pub fn ready(&self)->bool{!self.aborted()&&(self.count()>=STREAM_RATE as usize*3/4||(self.finished()&&self.count()>0))}
}
pub struct StreamClip{feed:Arc<StreamFeed>,cursor:usize}
impl StreamClip{
    pub fn new(feed:Arc<StreamFeed>)->Self{Self{feed,cursor:0}}
    pub fn read(&mut self,out:&mut [i16])->usize{
        if self.feed.aborted(){return 0;}
        // Read completion first so an observed EOF also observes the final publication.
        let done=self.feed.finished();
        let n=out.len().min(self.feed.count().saturating_sub(self.cursor));
        for (dst,src) in out[..n].iter_mut().zip(&self.feed.data[self.cursor..self.cursor+n]){*dst=src.load(Ordering::Relaxed);}
        self.cursor+=n;
        if done{n}else{self.feed.underrun.fetch_add(out.len()-n,Ordering::Relaxed);out[n..].fill(0);out.len()}
    }
}
#[cfg(test)]mod stream_tests{
    use super::*;
    #[test]fn partial_reads_do_not_signal_eof(){
        let feed=Arc::new(StreamFeed::new());let mut c=StreamClip::new(feed.clone());
        let mut out=[0;4];feed.publish(&[3,4]).unwrap();
        assert_eq!(c.read(&mut out),4);assert_eq!(out,[3,4,0,0]);
        feed.publish(&[5]).unwrap();feed.finish(true);
        assert_eq!(c.read(&mut out),1);assert_eq!(out[0],5);assert_eq!(c.read(&mut out),0);
    }
    #[test]fn prebuffer_and_cancel(){
        let f=Arc::new(StreamFeed::new());f.publish(&vec![1;18000]).unwrap();assert!(f.ready());
        f.abort();assert!(!f.ready());assert!(f.publish(&[2]).is_err());assert_eq!(StreamClip::new(f).read(&mut[0;8]),0);
    }
}
/// Bound each neural inference request, without splitting UTF-8 words.
pub fn split_speech(text:&str)->Result<Vec<String>,&'static str>{
    let normalized=normalize(text);
    let mut parts=Vec::new();let mut words:Vec<&str>=Vec::new();let mut len=0;
    for word in normalized.split_whitespace(){
        if word.len()>96{return Err("voice word too long");}
        while !words.is_empty()&&len+1+word.len()>96{
            // Favor the latest clause ending, but avoid tiny fragments.
            let cut=words.iter().enumerate().rev().find(|(i,w)|*i+1>=words.len().div_ceil(2)&&w.chars().last().is_some_and(|c|matches!(c,'.'|'!'|'?'|';'|','|':'))).map(|(i,_)|i+1).unwrap_or(words.len());
            parts.push(words.drain(..cut).collect::<Vec<_>>().join(" "));
            len=words.iter().map(|w|w.len()).sum::<usize>()+words.len().saturating_sub(1);
            if parts.len()>12{return Err("voice text too long");}
        }
        if !words.is_empty(){len+=1;}
        len+=word.len();words.push(word);
    }
    if !words.is_empty(){parts.push(words.join(" "));}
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
pub trait Synth:Send+'static{
    fn synthesize(&mut self,s:&Speech)->Result<Pcm,&'static str>;
    fn on_idle(&mut self){}
    fn on_scope_change(&mut self){}
    fn synthesize_progressive(&mut self,s:&Speech,cancel:&AtomicBool,feed:&StreamFeed)->Result<Pcm,&'static str>{
        let pcm=self.synthesize_cancellable(s,cancel)?;
        if pcm.rate()!=STREAM_RATE{return Err("unexpected streaming rate");}
        feed.publish(pcm.samples())?;Ok(pcm)
    }
    fn synthesize_cancellable(&mut self,s:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{
        if cancel.load(Ordering::Relaxed){return Err("voice cancelled");}
        self.synthesize(s)
    }
}
/// Exactly one synthesis thread. No blocking send, wait or model calls on the client.
struct Flight{epoch:u64,deadline:u64,tone:Tone,cancel:Arc<AtomicBool>}
pub struct Worker<K>{
    tx:mpsc::SyncSender<(Job<K>,Arc<AtomicBool>,Option<Arc<StreamFeed>>)>,
    rx:mpsc::Receiver<(Job<K>,Result<Pcm,&'static str>)>,
    flight:Option<Flight>,failed:bool,
}
impl<K:Send+'static> Worker<K>{
    pub fn new(mut backend:impl Synth)->std::io::Result<Self>{
        let (tx,work)=mpsc::sync_channel::<(Job<K>,Arc<AtomicBool>,Option<Arc<StreamFeed>>)>(1);
        let (done,rx)=mpsc::sync_channel(1);
        thread::Builder::new().name("mira-tts".into()).spawn(move||{lower_worker_priority();let mut epoch=None;loop{
            let (job,cancel,feed)=match work.recv_timeout(std::time::Duration::from_secs(60)){
                Ok(job)=>job,
                Err(mpsc::RecvTimeoutError::Timeout)=>{
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(||backend.on_idle())).is_err(){break;}
                    continue;
                },
                Err(mpsc::RecvTimeoutError::Disconnected)=>break,
            };
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
                if epoch!=Some(job.epoch){backend.on_scope_change();epoch=Some(job.epoch);}
                match &feed{
                    Some(feed)=>backend.synthesize_progressive(&job.speech,&cancel,feed),
                    None=>backend.synthesize_cancellable(&job.speech,&cancel),
                }
            }));
            let panicked=result.is_err();
            let result=result.unwrap_or(Err("backend panic"));
            let result=if cancel.load(Ordering::Relaxed){Err("voice cancelled")}else{result};
            if let Some(feed)=feed{feed.finish(result.is_ok());}
            if done.send((job,result)).is_err()||panicked{break;}
        }})?;
        Ok(Self{tx,rx,flight:None,failed:false})
    }
    pub fn idle(&self)->bool{self.flight.is_none()&&!self.failed}
    pub fn failed(&self)->bool{self.failed}
    pub fn cancel(&self){if let Some(f)=&self.flight{f.cancel.store(true,Ordering::Relaxed);}}
    pub fn preempt(&self,queue:&mut Queue<K>,now:u64){
        if let Some(f)=&self.flight{
            if f.epoch!=queue.epoch()||now>=f.deadline||queue.interrupts(f.tone,now){self.cancel();}
        }
    }
    pub fn submit(&mut self,j:Job<K>)->bool{self.submit_inner(j,None)}
    pub fn submit_progressive(&mut self,j:Job<K>,feed:Arc<StreamFeed>)->bool{self.submit_inner(j,Some(feed))}
    fn submit_inner(&mut self,j:Job<K>,feed:Option<Arc<StreamFeed>>)->bool{
        if !self.idle(){return false;}
        let cancel=Arc::new(AtomicBool::new(false));
        let f=Flight{epoch:j.epoch,deadline:j.deadline,tone:j.speech.tone,cancel:cancel.clone()};
        match self.tx.try_send((j,cancel,feed)){Ok(())=>{self.flight=Some(f);true},Err(_)=>{self.failed=true;false}}
    }
    pub fn poll(&mut self)->Option<(Job<K>,Result<Pcm,&'static str>)>{
        match self.rx.try_recv(){
            Ok(r)=>{self.flight=None;Some(r)},
            Err(mpsc::TryRecvError::Empty)=>None,
            Err(mpsc::TryRecvError::Disconnected)=>{self.failed=true;self.flight=None;None}
        }
    }
}
impl<K> Drop for Worker<K>{
    fn drop(&mut self){if let Some(f)=&self.flight{f.cancel.store(true,Ordering::Relaxed);}}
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
 #[test]fn expiry_and_epoch(){let mut q=Queue::new();q.push(s(1,Tone::Normal),1,0);let j=q.take(1).unwrap();assert!(q.live(&j,29_999));assert!(!q.live(&j,30_000));q.reset();assert!(!q.live(&j,2));assert!(q.push(s(1,Tone::Normal),2,3));}
 #[test]fn wav_roundtrip(){let p=Pcm::new(24_000,vec![-32768,0,32767]).unwrap();let q=Pcm::from_wav(&p.wav(),false).unwrap();assert_eq!(q.samples,p.samples);assert_eq!(q.rate,p.rate);}
 #[test]fn wav_invalid(){let mut b=Pcm::new(24_000,vec![1,2,3]).unwrap().wav();b[22]=2;assert!(Pcm::from_wav(&b,false).is_none());b[22]=1;b.pop();assert!(Pcm::from_wav(&b,false).is_none());assert!(Pcm::new(48_001,vec![1]).is_none());assert!(Pcm::new(8000,vec![0;160001]).is_none());}
 #[test]fn ordinary_speech_never_interrupts(){assert!(!interrupt(Tone::Social,Tone::Normal));assert!(interrupt(Tone::Normal,Tone::Alert));assert!(!interrupt(Tone::Alert,Tone::Alert));}
 #[test]fn clip_variable_buffer_sizes_preserve_every_sample(){let samples=(0..4800).map(|v|v as i16).collect::<Vec<_>>();let mut c=Clip::new(Pcm::new(24000,samples.clone()).unwrap());let mut actual=vec![];for n in [1,17,256,1024,2048,4096]{let mut b=vec![0;n];let read=c.read(&mut b);actual.extend_from_slice(&b[..read]);}assert_eq!(samples,actual);assert_eq!(c.read(&mut[0;32]),0);}
 #[test]fn edge_ramp_keeps_duration_and_interior(){let mut a=vec![10000;2400];soften_edges(&mut a,24000);assert_eq!(a.len(),2400);assert_eq!(a[0],0);assert_eq!(a[2399],0);assert_eq!(a[48],10000);assert_eq!(a[1200],10000);}
 #[test]fn clip_no_lock_or_padding(){let mut c=Clip::new(Pcm::new(22050,vec![1,2,3]).unwrap());let mut a=[0;2];assert_eq!(c.read(&mut a),2);assert_eq!(a,[1,2]);assert_eq!(c.read(&mut a),1);assert_eq!(a[0],3);assert_eq!(c.read(&mut a),0);}
 struct Stub;impl Synth for Stub{fn synthesize(&mut self,_:&Speech)->Result<Pcm,&'static str>{Ok(Pcm::new(22050,vec![1]).unwrap())}}
 #[test]fn worker_nonblocking_and_stale(){let mut q=Queue::new();q.push(s(1,Tone::Normal),1,0);let mut w=Worker::new(Stub).unwrap();assert!(w.submit(q.take(0).unwrap()));assert!(!w.idle());q.reset();let start=std::time::Instant::now();loop{if let Some((j,r))=w.poll(){assert!(r.is_ok());assert!(!q.live(&j,0));break;}assert!(start.elapsed().as_secs()<3);thread::sleep(std::time::Duration::from_millis(1));}assert!(w.idle());}
  #[test]
  #[ignore="requires /usr/bin/espeak and /usr/bin/timeout; run in local voice lab"]
  fn real_backend_host_only(){let mut t=HostEspeak;let a=t.synthesize(&s(1,Tone::Normal)).unwrap();assert!(a.samples.iter().any(|x|x.abs_diff(0)>100));let b=t.synthesize(&Speech::new(2,1,Tone::Normal,"O projeto precisa de trinta e duas tábuas de carvalho.").unwrap()).unwrap();assert_ne!(a.samples,b.samples);}
  #[test]fn spoken_text_extracts_first_sentence(){let line=format!("Mira: Primeiro bloco. {}","Segundo bloco com detalhes extras. ".repeat(8));let s=spoken_text(&line).unwrap();assert_eq!(s,"Primeiro bloco. Os detalhes estão no chat.");}
  #[test]fn spoken_text_handles_question_and_exclamation(){let q=format!("Mira: Onde está a madeira? {}","Precisamos conferir o estoque antes. ".repeat(8));assert_eq!(spoken_text(&q).unwrap(),"Onde está a madeira? Os detalhes estão no chat.");let ex=format!("Mira: Cuidado ali! {}","Há uma ameaça perto da entrada. ".repeat(8));assert_eq!(spoken_text(&ex).unwrap(),"Cuidado ali! Os detalhes estão no chat.");}
  #[test]fn queue_purge_removes_expired(){let mut q=Queue::new();q.push(s(1,Tone::Normal),3,0);q.purge(30_000);assert!(q.take(30_000).is_none());}
  #[test]fn queue_clear_removes_all(){let mut q=Queue::new();q.push(s(1,Tone::Normal),3,0);q.clear_pending();assert!(q.take(0).is_none());}
  #[test]fn pcm_validates_rate_bounds(){assert!(Pcm::new(7999,vec![1]).is_none());assert!(Pcm::new(48001,vec![1]).is_none());assert!(Pcm::new(22050,vec![]).is_none());}
  #[test]fn pcm_validates_sample_count(){assert!(Pcm::new(22050,vec![0;48000*21]).is_none());}
  #[test]fn speech_encode_decode_preserves_tone(){for t in [Tone::Social,Tone::Normal,Tone::Alert]{let s=Speech::new(1,1,t,"teste").unwrap();assert_eq!(Speech::decode(&s.encode()).unwrap().tone,t);}}
}

#[cfg(test)]
mod cancellation_tests{
    use super::*;
    struct Waiting;
    impl Synth for Waiting{
        fn synthesize(&mut self,_:&Speech)->Result<Pcm,&'static str>{Err("unexpected path")}
        fn synthesize_cancellable(&mut self,_:&Speech,cancel:&AtomicBool)->Result<Pcm,&'static str>{
            let start=std::time::Instant::now();
            while !cancel.load(Ordering::Relaxed){
                if start.elapsed().as_secs()>=2{return Err("timeout");}
                thread::sleep(std::time::Duration::from_millis(1));
            }
            Err("voice cancelled")
        }
    }
    #[test]fn alert_cancels_lower_priority_inflight(){
        let mut q=Queue::new();let mut w=Worker::new(Waiting).unwrap();
        q.push(Speech::new(1,1,Tone::Normal,"Estou aqui.").unwrap(),1,0);
        assert!(w.submit(q.take(0).unwrap()));
        q.push(Speech::new(2,1,Tone::Alert,"Cuidado!").unwrap(),1,1);
        w.preempt(&mut q,1);
        let start=std::time::Instant::now();
        loop{if let Some((j,r))=w.poll(){assert_eq!(j.speech.serial,1);assert_eq!(r.unwrap_err(),"voice cancelled");break;}
            assert!(start.elapsed().as_secs()<3);thread::sleep(std::time::Duration::from_millis(1));}
        assert!(w.idle());assert_eq!(q.take(1).unwrap().speech.tone,Tone::Alert);
    }
    #[test]fn urgent_deadline(){let mut q=Queue::new();q.push(Speech::new(1,1,Tone::Alert,"Cuidado!").unwrap(),1,0);assert!(q.take(ALERT_TTL).is_none());}
}
