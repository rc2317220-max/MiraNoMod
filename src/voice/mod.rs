//! MIRA Voice — fala offline no cliente. Texto → normalização PT-BR → G2P
//! próprio → motor (Piper/Sherpa quando ligado; formantes de reserva) →
//! efeito "doce e robótica" → blocos PCM mono i16 para `open_audio_stream`
//! (assinatura a confirmar no SDK). Roda em thread própria com filas limitadas.
pub mod normalize;
pub mod g2p;
pub mod dsp;
pub mod synth;
pub mod engine;
pub mod queue;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Prepara uma fala completa (sem thread), útil para testes e para o worker.
pub fn render(text: &str, chain: &mut engine::Chain, timbre: dsp::Timbre) -> Result<Rendered, engine::EngineError> {
    let norm = normalize::normalize(text);
    let ph = g2p::sentence(&norm);
    let prosody = synth::Prosody { question: norm.trim_end().ends_with('?'), ..Default::default() };
    let (mut pcm, fs, used, primary_error) = chain.synthesize(&norm, &ph, prosody)?;
    dsp::SweetRobot::new(fs, timbre).process(&mut pcm);
    Ok(Rendered { pcm, sample_rate: fs, engine: used, primary_error })
}

#[derive(Debug)]
pub struct Rendered { pub pcm: Vec<i16>, pub sample_rate: u32, pub engine: &'static str, pub primary_error: Option<engine::EngineError> }

#[derive(Debug)]
pub enum Chunk { Start { id: u64, sample_rate: u32, engine: &'static str }, Pcm(Vec<i16>), End(u64), Error(u64, engine::EngineError) }

/// Worker de voz: recebe falas, entrega blocos PCM com contrapressão.
pub struct VoiceWorker { tx: Option<SyncSender<(u64, String)>>, pub out: Receiver<Chunk>, cancel: Arc<AtomicBool>, handle: Option<JoinHandle<()>>, next: u64 }

impl VoiceWorker {
    /// `chunk` em amostras (~20 ms a 22,05 kHz = 441). `depth` limita blocos pendentes.
    pub fn spawn(mut chain: engine::Chain, timbre: dsp::Timbre, chunk: usize, depth: usize) -> Self {
        let (tx, rx) = sync_channel::<(u64, String)>(4);
        let (otx, orx) = sync_channel::<Chunk>(depth.max(2));
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        let handle = std::thread::Builder::new().name("mira-voice".into()).spawn(move || {
            while let Ok((id, text)) = rx.recv() {
                c2.store(false, Ordering::SeqCst);
                match render(&text, &mut chain, timbre) {
                    Err(e) => { let _ = otx.send(Chunk::Error(id, e)); }
                    Ok(r) => {
                        if otx.send(Chunk::Start { id, sample_rate: r.sample_rate, engine: r.engine }).is_err() { return; }
                        for c in r.pcm.chunks(chunk.max(64)) {
                            if c2.load(Ordering::SeqCst) { break; }
                            if otx.send(Chunk::Pcm(c.to_vec())).is_err() { return; }
                        }
                        if otx.send(Chunk::End(id)).is_err() { return; }
                    }
                }
            }
        }).expect("thread de voz");
        Self { tx: Some(tx), out: orx, cancel, handle: Some(handle), next: 1 }
    }
    /// Não bloqueia o tick do jogo: se a fila do worker estiver cheia, recusa.
    pub fn say(&mut self, text: &str) -> Option<u64> {
        let id = self.next;
        match self.tx.as_ref()?.try_send((id, text.to_string())) { Ok(()) => { self.next += 1; Some(id) } Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => None }
    }
    /// Interrompe a fala atual (o bloco em andamento termina; os próximos não saem).
    pub fn interrupt(&self) { self.cancel.store(true, Ordering::SeqCst); }
}
impl Drop for VoiceWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.tx.take();
        while self.out.try_recv().is_ok() {}
        if let Some(h) = self.handle.take() {
            // Esvazia o canal enquanto o worker termina, para não travar em send().
            while !h.is_finished() { while self.out.try_recv().is_ok() {} std::thread::yield_now(); }
            let _ = h.join();
        }
    }
}
