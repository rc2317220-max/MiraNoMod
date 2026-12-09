//! Optional offline neural voice, or the explicit Linux host baseline.
//! The server sends only its own private Mira reply, never the player's raw chat.
//! No runtime download, raw chat speech, or automatic robotic fallback.
use mod_api::*;
use std::{sync::{Arc,Mutex,atomic::{AtomicUsize,Ordering}},time::Instant};
use crate::voice::{self,Speech,Queue,Worker,Pcm,Tone};
const CHANNEL:&str="mira:voice_v1";
type Scope=(LevelRef,EntityRef);
#[derive(Clone)]
pub struct ClientVoice{state:Arc<Mutex<State>>}
struct Playing{handle:AudioStreamRef,scope:Scope,tone:Tone,started:Instant,frames:usize,rate:u32,pulled:Arc<AtomicUsize>}
impl Playing{
    fn report(&self,reason:&str){
        let delivered=self.pulled.load(Ordering::Relaxed);
        eprintln!("[mira voice] playback {reason}: elapsed={}ms nominal={}ms pulled={delivered}/{} frames",self.started.elapsed().as_millis(),self.frames as u64*1000/u64::from(self.rate),self.frames);
    }
}
struct State{clock:Instant,level:Option<LevelRef>,queue:Queue<Scope>,worker:Option<Worker<Scope>>,ready:Option<(voice::Job<Scope>,Pcm)>,playing:Option<Playing>,backend_failed:bool}
impl State{
    fn now(&self)->u64{self.clock.elapsed().as_millis().min(u128::from(u64::MAX)) as u64}
    fn reset(&mut self,level:Option<LevelRef>){if let Some(w)=&self.worker{w.cancel();}self.level=level;self.queue.reset();self.ready=None;self.playing=None;self.backend_failed=false;}
}
impl Default for ClientVoice{fn default()->Self{Self{state:Arc::new(Mutex::new(State{clock:Instant::now(),level:None,queue:Queue::new(),worker:None,ready:None,playing:None,backend_failed:false}))}}}
struct Source{clip:voice::Clip,pulled:Arc<AtomicUsize>}
impl AudioStream for Source{fn read(&mut self,pcm:&mut[i16])->usize{let n=self.clip.read(pcm);self.pulled.fetch_add(n,Ordering::Relaxed);n}}
fn level(host:&dyn ClientHost)->Option<LevelRef>{host.local_player()?.entity().level(host)}
fn scope_valid(host:&dyn ClientHost,scope:Scope)->bool{
    let (l,e)=scope;
    level(host)==Some(l)&&host.entity(e.id())==Some(e)&&e.level(host)==Some(l)&&super::is_mira(host,e)
}
impl IPayloadHandler for ClientVoice{
    fn handle(&self,payload:PayloadBytes,ctx:&mut dyn IPayloadContext)->Result<(),PayloadHandleError>{
        let Some(speech)=Speech::decode(&payload.0)else{return Ok(());};
        let Ok(host)=ctx.client_host()else{return Ok(());};
        let Some(l)=level(host)else{return Ok(());};
        let Some(e)=host.entity(speech.emitter)else{return Ok(());};
        let scope=(l,e);
        if !scope_valid(host,scope){return Ok(());}
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if state.level!=Some(l){state.reset(Some(l));}
        let now=state.now();let _=state.queue.push(speech,scope,now);
        Ok(())
    }
}
impl ClientVoice{
    pub fn register(&self,r:&mut dyn Registrar){r.payload_handlers().registrar("1").optional().play_to_client(PayloadId(CHANNEL.into()),Some(Arc::new(self.clone())));}
    pub fn reset(&self){self.state.lock().unwrap_or_else(|e|e.into_inner()).reset(None);}
    pub fn tick(&self,host:&dyn ClientHost){
        let current=level(host);
        // No engine host calls inside the synthesis worker. The mixer receives
        // an owned clip; no lock or IO inside AudioStream::read.
        let playing_scope={let s=self.state.lock().unwrap_or_else(|e|e.into_inner());s.playing.as_ref().map(|p|p.scope)};
        let still_tracked=playing_scope.is_some_and(|s|scope_valid(host,s));
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if state.level!=current{state.reset(current);}
        if current.is_none(){return;}
        let now=state.now();
        if let Some(p)=state.playing.as_ref(){
            let tone=p.tone;let stopped=p.handle.state()!=AudioStreamState::Playing;
            if stopped||!still_tracked||state.queue.interrupts(tone,now){
                if let Some(p)=state.playing.take(){p.report(if stopped{"stopped"}else if !still_tracked{"untracked"}else{"alert preemption"});}
            }
        }
        {
            let State{worker,queue,..}=&mut *state;
            if let Some(w)=worker.as_ref(){w.preempt(queue,now);}
        }
        if let Some((job,result))=state.worker.as_mut().and_then(Worker::poll){
            match result{
                Ok(pcm) if state.queue.live(&job,now)&&!state.queue.interrupts(job.speech.tone,now)=>state.ready=Some((job,pcm)),
                Err("voice cancelled")=>{},
                Err(reason)=>eprintln!("[mira voice] {reason}"),
                _=>{}
            }
        }
        if state.ready.as_ref().is_some_and(|(j,_)|!state.queue.live(j,now)){state.ready=None;}
        let ready_tone=state.ready.as_ref().map(|(j,_)|j.speech.tone);
        if ready_tone.is_some_and(|t|state.queue.interrupts(t,now)){state.ready=None;}
        if state.playing.is_none()&&state.ready.is_some(){
            let (job,pcm)=state.ready.take().unwrap();drop(state);
            if !scope_valid(host,job.scope){return;}
            let rate=pcm.rate();let frames=pcm.samples().len();let pulled=Arc::new(AtomicUsize::new(0));
            let spec=StreamSpec::new(SoundSource::Voice,1,rate).with_placement(StreamPlacement::Entity(job.scope.1)).with_range(16.);
            match host.open_audio_stream(&spec,Box::new(Source{clip:voice::Clip::new(pcm),pulled:pulled.clone()})){Ok(handle)=>{
                let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
                if state.queue.live(&job,state.now())&&state.level==Some(job.scope.0){state.playing=Some(Playing{handle,scope:job.scope,tone:job.speech.tone,started:Instant::now(),frames,rate,pulled});}
            },Err(reason)=>eprintln!("[mira voice] mixer refused: {reason}")}
            return;
        }
        if state.worker.as_ref().is_some_and(Worker::failed){state.worker=None;state.backend_failed=true;eprintln!("[mira voice] worker disconnected");}
        // Protect the shared mixer from neural CPU contention while audio plays.
        // An alert first interrupts ordinary playback, then starts synthesis.
        if state.playing.is_some()||state.ready.is_some()||state.backend_failed{return;}
        // At most one in-flight job. Create a worker only when there is speech.
        if state.worker.as_ref().is_some_and(|w|!w.idle()){return;}
        let Some(job)=state.queue.take(now)else{return;};
        if state.worker.is_none(){
            #[cfg(feature="voice-kokoro")]
            let backend=crate::voice_kokoro::Kokoro::new(host.config_dir().join("mira/voice/kokoro"));
            #[cfg(not(feature="voice-kokoro"))]
            let backend=voice::HostEspeak;
            match Worker::new(backend){Ok(w)=>state.worker=Some(w),Err(_)=>{state.backend_failed=true;eprintln!("[mira voice] worker creation failed");return;}}
        }
        if !state.worker.as_mut().is_some_and(|w|w.submit(job)){state.backend_failed=true;}
    }
}
pub fn send(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,serial:u64,line:&str,tone:Tone){
    if !p.is_singleplayer_owner(host)||p.entity().level(host)!=e.level(host)||super::owner(host,e)!=Some(p.uuid()){return;}
    let Some(s)=voice::spoken_text(line).and_then(|text|Speech::new(serial,e.id(),tone,&text))else{return;};
    // A private negotiated clientbound message; never broadcast or accept C2S text.
    let _=p.send_payload(host,&PayloadId(CHANNEL.into()),PayloadBytes(s.encode()));
}
