//! Efeito "doce e robótica" em Rust puro, tempo real, PCM mono i16.
//! Cadeia: EQ (corta grave, presença suave, brilho) → ressonância metálica
//! curta (comb) → chorus de 2 vozes → ring-mod sutil → limitador suave.
//! Todos os parâmetros têm limites; nenhum estado cresce sem limite.

#[derive(Clone, Copy, Debug)]
pub struct Biquad { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32 }
impl Biquad {
    fn from(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    /// RBJ cookbook.
    pub fn highpass(fs: f32, f: f32, q: f32) -> Self {
        let w = 2.0 * core::f32::consts::PI * f / fs; let (s, c) = w.sin_cos(); let a = s / (2.0 * q);
        Self::from((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    pub fn lowpass(fs: f32, f: f32, q: f32) -> Self {
        let w = 2.0 * core::f32::consts::PI * f / fs; let (s, c) = w.sin_cos(); let a = s / (2.0 * q);
        Self::from((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    pub fn peak(fs: f32, f: f32, q: f32, db: f32) -> Self {
        let g = 10f32.powf(db / 40.0); let w = 2.0 * core::f32::consts::PI * f / fs; let (s, c) = w.sin_cos(); let a = s / (2.0 * q);
        Self::from(1.0 + a * g, -2.0 * c, 1.0 - a * g, 1.0 + a / g, -2.0 * c, 1.0 - a / g)
    }
    pub fn high_shelf(fs: f32, f: f32, db: f32) -> Self {
        let g = 10f32.powf(db / 40.0); let w = 2.0 * core::f32::consts::PI * f / fs; let (s, c) = w.sin_cos();
        let a = s / 2.0 * (2.0f32).sqrt(); let sg = 2.0 * g.sqrt() * a;
        Self::from(g * ((g + 1.0) + (g - 1.0) * c + sg), -2.0 * g * ((g - 1.0) + (g + 1.0) * c), g * ((g + 1.0) + (g - 1.0) * c - sg),
            (g + 1.0) - (g - 1.0) * c + sg, 2.0 * ((g - 1.0) - (g + 1.0) * c), (g + 1.0) - (g - 1.0) * c - sg)
    }
    #[inline] pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1; self.z1 = self.b1 * x - self.a1 * y + self.z2; self.z2 = self.b2 * x - self.a2 * y; y
    }
}

/// Parâmetros do timbre. A escolha final só depois de ouvir (fora do escopo).
#[derive(Clone, Copy, Debug)]
pub struct Timbre {
    pub presence_db: f32,
    pub air_db: f32,
    pub comb_ms: f32,
    pub comb_feedback: f32,
    pub comb_mix: f32,
    pub chorus_mix: f32,
    pub chorus_depth_ms: f32,
    pub ring_hz: f32,
    pub ring_mix: f32,
    pub out_gain: f32,
}
impl Default for Timbre {
    fn default() -> Self {
        Self { presence_db: 3.0, air_db: 2.5, comb_ms: 4.5, comb_feedback: 0.35, comb_mix: 0.22, chorus_mix: 0.28,
            chorus_depth_ms: 1.8, ring_hz: 55.0, ring_mix: 0.10, out_gain: 0.9 }
    }
}
impl Timbre {
    pub fn clamp(mut self) -> Self {
        self.presence_db = self.presence_db.clamp(-6.0, 6.0); self.air_db = self.air_db.clamp(-6.0, 6.0);
        self.comb_ms = self.comb_ms.clamp(1.0, 12.0); self.comb_feedback = self.comb_feedback.clamp(0.0, 0.7);
        self.comb_mix = self.comb_mix.clamp(0.0, 0.6); self.chorus_mix = self.chorus_mix.clamp(0.0, 0.6);
        self.chorus_depth_ms = self.chorus_depth_ms.clamp(0.0, 4.0); self.ring_hz = self.ring_hz.clamp(10.0, 200.0);
        self.ring_mix = self.ring_mix.clamp(0.0, 0.4); self.out_gain = self.out_gain.clamp(0.0, 1.0); self
    }
}

pub struct SweetRobot {
    fs: f32, t: Timbre,
    hp: Biquad, presence: Biquad, air: Biquad, lp: Biquad,
    comb: Vec<f32>, comb_i: usize,
    chorus: Vec<f32>, ch_w: usize, lfo: [f32; 2], ring_phase: f32,
}
impl SweetRobot {
    pub fn new(fs: u32, t: Timbre) -> Self {
        let t = t.clamp(); let fsf = fs as f32;
        let comb_len = ((t.comb_ms / 1000.0) * fsf).round().max(1.0) as usize;
        let chorus_len = ((0.025 * fsf) as usize).max(8);
        Self { fs: fsf, t, hp: Biquad::highpass(fsf, 120.0, 0.707), presence: Biquad::peak(fsf, 2800.0, 1.0, t.presence_db),
            air: Biquad::high_shelf(fsf, 6000.0_f32.min(fsf * 0.4), t.air_db), lp: Biquad::lowpass(fsf, (fsf * 0.45).min(9500.0), 0.707),
            comb: vec![0.0; comb_len], comb_i: 0, chorus: vec![0.0; chorus_len], ch_w: 0, lfo: [0.0, 0.37], ring_phase: 0.0 }
    }
    /// Latência algorítmica (amostras): a cadeia é causal e sem lookahead.
    pub fn latency(&self) -> usize { 0 }
    fn read_frac(&self, delay: f32) -> f32 {
        let len = self.chorus.len();
        let d = delay.clamp(1.0, (len - 2) as f32);
        let pos = self.ch_w as f32 + len as f32 - d;
        let i0 = pos.floor() as usize % len; let i1 = (i0 + 1) % len; let fr = pos - pos.floor();
        self.chorus[i0] * (1.0 - fr) + self.chorus[i1] * fr
    }
    #[inline] pub fn sample(&mut self, x: f32) -> f32 {
        let t = self.t;
        let mut y = self.hp.run(x);
        y = self.presence.run(y);
        y = self.air.run(y);
        // Ressonância metálica curta (comb com realimentação limitada).
        let d = self.comb[self.comb_i];
        let fb = y + d * t.comb_feedback;
        self.comb[self.comb_i] = fb;
        self.comb_i = (self.comb_i + 1) % self.comb.len();
        y = y * (1.0 - t.comb_mix) + d * t.comb_mix;
        // Chorus de duas vozes com LFOs defasados.
        self.chorus[self.ch_w] = y; self.ch_w = (self.ch_w + 1) % self.chorus.len();
        let base = 0.010 * self.fs; let depth = t.chorus_depth_ms / 1000.0 * self.fs;
        let mut wet = 0.0;
        for (k, rate) in [0.9f32, 1.3].iter().enumerate() {
            self.lfo[k] = (self.lfo[k] + rate / self.fs).fract();
            let m = (2.0 * core::f32::consts::PI * self.lfo[k]).sin();
            wet += self.read_frac(base + depth * m);
        }
        y = y * (1.0 - t.chorus_mix) + wet * 0.5 * t.chorus_mix;
        // Ring-mod sutil: brilho robótico sem destruir a inteligibilidade.
        self.ring_phase = (self.ring_phase + t.ring_hz / self.fs).fract();
        let carrier = (2.0 * core::f32::consts::PI * self.ring_phase).sin();
        y = y * (1.0 - t.ring_mix) + y * carrier * t.ring_mix;
        y = self.lp.run(y) * t.out_gain;
        // Limitador suave (tanh racional): nunca estoura i16.
        let a = y.abs();
        if a > 0.6 { y = y.signum() * (0.6 + (a - 0.6) / (1.0 + ((a - 0.6) / 0.4).powi(2))).min(0.98); }
        y
    }
    pub fn process(&mut self, pcm: &mut [i16]) {
        for s in pcm.iter_mut() {
            let y = self.sample(*s as f32 / 32768.0);
            *s = (y * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
        }
    }
}

/// Energia de uma frequência (Goertzel) para testes e medição.
pub fn goertzel(x: &[i16], fs: u32, f: f32) -> f32 {
    let w = 2.0 * core::f32::consts::PI * f / fs as f32; let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &v in x { let s = v as f32 / 32768.0 + c * s1 - s2; s2 = s1; s1 = s; }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0) / x.len().max(1) as f32
}
pub fn rms(x: &[i16]) -> f32 { (x.iter().map(|&v| { let f = v as f32 / 32768.0; f * f }).sum::<f32>() / x.len().max(1) as f32).sqrt() }
