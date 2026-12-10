//! One renderer in this experimental package: ElevenLabs, disabled by default at runtime.
//! The server sends only its own private Mira reply, never the player's raw chat.
//! No runtime download, raw chat speech, or automatic robotic fallback.
use mod_api::*;
use std::{sync::{Arc,Mutex},time::Instant};
use crate::voice::{self,Speech,Queue,Worker,Tone,StreamFeed};
const CHANNEL:&str="mira:voice_v1";
type Scope=(LevelRef,EntityRef);
#[derive(Clone)]
pub struct ClientVoice{state:Arc<Mutex<State>>}
struct Playing{handle:AudioStreamRef,scope:Scope,tone:Tone,feed:Arc<StreamFeed>,started:Instant}
struct Pending{job:voice::Job<Scope>,feed:Arc<StreamFeed>,submitted:u64}
struct State{clock:Instant,level:Option<LevelRef>,queue:Queue<Scope>,worker:Option<Worker<Scope>>,pending:Option<Pending>,playing:Option<Playing>,backend_failed:bool,retry_after:u64}
impl State{
    fn now(&self)->u64{self.clock.elapsed().as_millis().min(u128::from(u64::MAX)) as u64}
    fn reset(&mut self,level:Option<LevelRef>){if let Some(w)=&self.worker{w.cancel();}self.level=level;self.queue.reset();if let Some(p)=self.pending.take(){p.feed.abort();}if let Some(p)=self.playing.take(){p.feed.abort();}self.backend_failed=false;self.retry_after=0;}
}
impl Default for ClientVoice{fn default()->Self{Self{state:Arc::new(Mutex::new(State{clock:Instant::now(),level:None,queue:Queue::new(),worker:None,pending:None,playing:None,backend_failed:false,retry_after:0}))}}}
struct Source(voice::StreamClip);
impl AudioStream for Source{fn read(&mut self,pcm:&mut[i16])->usize{self.0.read(pcm)}}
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
        // Keep one bounded producer and one mixer stream. The latter can start
        // only after the entire PCM utterance has arrived and been validated.
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if state.level!=current{state.reset(current);}
        if current.is_none(){return;}
        let now=state.now();
        if let Some((scope,stopped))=state.playing.as_ref().map(|p|(p.scope,p.handle.state()!=AudioStreamState::Playing)){
            if stopped||!scope_valid(host,scope){if let Some(p)=state.playing.take(){eprintln!("[mira voice] mixer closed: {}ms, {} underrun frames",p.started.elapsed().as_millis(),p.feed.underrun_frames());p.feed.abort();}}
        }
        {let State{worker,queue,..}=&mut *state;if let Some(w)=worker.as_ref(){w.preempt(queue,now);}}
        if let Some((job,result))=state.worker.as_mut().and_then(Worker::poll){
            // Audio is already being fed to the mixer; never enqueue the full clip again.
            if let Err(reason)=result{if reason!="voice cancelled"{eprintln!("[mira voice] {reason}");}
                if state.pending.as_ref().is_some_and(|p|p.job.speech.serial==job.speech.serial){state.pending=None;}
            }
        }
        if let Some((job,feed))=state.pending.as_ref().map(|p|(p.job.clone(),p.feed.clone())){
            if feed.aborted()||!state.queue.live(&job,now)||!scope_valid(host,job.scope){
                feed.abort();state.pending=None;if let Some(w)=&state.worker{w.cancel();}
            }
        }
        if state.playing.is_none()&&state.pending.as_ref().is_some_and(|p|p.feed.ready()){
            let p=state.pending.take().expect("pending checked");drop(state);
            if !scope_valid(host,p.job.scope){p.feed.abort();return;}
            let spec=StreamSpec::new(SoundSource::Voice,1,voice::STREAM_RATE).with_placement(StreamPlacement::Entity(p.job.scope.1)).with_range(16.);
            match host.open_audio_stream(&spec,Box::new(Source(voice::StreamClip::new(p.feed.clone())))){Ok(handle)=>{
                let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
                if state.queue.live(&p.job,state.now())&&state.level==Some(p.job.scope.0){
                    eprintln!("[mira voice] mixer opened {} ms after submit",state.now().saturating_sub(p.submitted));
                    state.playing=Some(Playing{handle,scope:p.job.scope,tone:p.job.speech.tone,feed:p.feed,started:Instant::now()});
                }else{p.feed.abort();}
            },Err(reason)=>{p.feed.abort();eprintln!("[mira voice] mixer refused: {reason}");}}
            return;
        }
        if state.worker.as_ref().is_some_and(Worker::failed){
            state.worker=None;
            if let Some(p)=state.pending.take(){p.feed.abort();}
            state.backend_failed=true;state.retry_after=now.saturating_add(5_000);
            eprintln!("[mira voice] worker disconnected; recover after cooldown");
        }
        if state.backend_failed&&now>=state.retry_after{state.backend_failed=false;}
        if state.pending.is_some()||state.backend_failed{return;}
        if state.worker.as_ref().is_some_and(|w|!w.idle()){return;}
        let Some(job)=state.queue.take(now)else{return;};
        if !scope_valid(host,job.scope){return;}
        if state.worker.is_none(){
            let backend=crate::voice_elevenlabs::ElevenLabs::new(host.config_dir().join("mira/voice/elevenlabs.json"));
            match Worker::new(backend){Ok(w)=>state.worker=Some(w),Err(_)=>{state.backend_failed=true;state.retry_after=now.saturating_add(5_000);eprintln!("[mira voice] worker creation failed");return;}}
        }
        let feed=Arc::new(StreamFeed::new());
        if state.worker.as_mut().is_some_and(|w|w.submit_progressive(job.clone(),feed.clone())){
            state.pending=Some(Pending{job,feed,submitted:now});
        }else{state.backend_failed=true;state.retry_after=now.saturating_add(5_000);}
    }
}
pub fn send(host:&mut dyn ServerHost,p:PlayerRef,e:EntityRef,serial:u64,line:&str,tone:Tone){
    if host.player(p.uuid())!=Some(p)||p.entity().level(host)!=e.level(host)
        ||!crate::body::registered_identity(host,e).is_some_and(|id|id.owner==p.uuid()){return;}
    let Some(s)=voice::spoken_text(line).and_then(|text|Speech::new(serial,e.id(),tone,&text))else{return;};
    // A private negotiated clientbound message; never broadcast or accept C2S text.
    let _=p.send_payload(host,&PayloadId(CHANNEL.into()),PayloadBytes(s.encode()));
}
