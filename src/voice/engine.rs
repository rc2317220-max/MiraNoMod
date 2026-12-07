//! Interface trocável de motores de voz. O motor principal previsto é Piper
//! PT-BR via Sherpa-ONNX (v2.x, sem eSpeak embutido); o de reserva é o
//! sintetizador de formantes próprio. Nenhum motor finge sucesso.
use super::synth::{Formant, Prosody};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// Arquivo do modelo ausente (o modelo nunca vai para o Git).
    ModelMissing,
    /// Licença do modelo/voz ainda não verificada pelo responsável.
    LicenseUnverified,
    /// Adaptador nativo não ligado neste build.
    NotLinked(&'static str),
    Failed(&'static str),
}

pub trait Engine: Send {
    fn name(&self) -> &'static str;
    fn sample_rate(&self) -> u32;
    fn synthesize(&mut self, text: &str, phonemes: &[String], prosody: Prosody) -> Result<Vec<i16>, EngineError>;
}

/// Slot do Piper via Sherpa-ONNX. O binding nativo não é compilado aqui;
/// enquanto não for ligado e testado, devolve erro explícito.
pub struct PiperSherpa { pub model: Option<PathBuf>, pub license_verified: bool, pub sample_rate: u32 }
impl PiperSherpa {
    pub fn new(model: Option<PathBuf>, license_verified: bool) -> Self { Self { model, license_verified, sample_rate: 22050 } }
}
impl Engine for PiperSherpa {
    fn name(&self) -> &'static str { "piper-sherpa-onnx" }
    fn sample_rate(&self) -> u32 { self.sample_rate }
    fn synthesize(&mut self, _t: &str, _p: &[String], _pr: Prosody) -> Result<Vec<i16>, EngineError> {
        if !self.license_verified { return Err(EngineError::LicenseUnverified); }
        match &self.model { None => Err(EngineError::ModelMissing), Some(p) if !p.exists() => Err(EngineError::ModelMissing),
            Some(_) => Err(EngineError::NotLinked("binding sherpa-onnx ainda não integrado neste build")) }
    }
}

pub struct FormantEngine(pub Formant);
impl Engine for FormantEngine {
    fn name(&self) -> &'static str { "formantes-mira" }
    fn sample_rate(&self) -> u32 { self.0.fs }
    fn synthesize(&mut self, _t: &str, p: &[String], pr: Prosody) -> Result<Vec<i16>, EngineError> {
        let v = self.0.render(p, pr);
        if v.is_empty() { Err(EngineError::Failed("nada para falar")) } else { Ok(v) }
    }
}

/// Tenta o principal; se falhar, usa a reserva e informa qual motor falou.
pub struct Chain { pub primary: Box<dyn Engine>, pub fallback: Box<dyn Engine> }
impl Chain {
    pub fn synthesize(&mut self, t: &str, p: &[String], pr: Prosody) -> Result<(Vec<i16>, u32, &'static str, Option<EngineError>), EngineError> {
        match self.primary.synthesize(t, p, pr) {
            Ok(v) => Ok((v, self.primary.sample_rate(), self.primary.name(), None)),
            Err(e) => self.fallback.synthesize(t, p, pr).map(|v| (v, self.fallback.sample_rate(), self.fallback.name(), Some(e))),
        }
    }
}
