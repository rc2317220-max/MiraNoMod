//! Motor de reserva: sintetizador de formantes em Rust puro (estilo Klatt
//! simplificado). Não usa eSpeak (GPL) nem rede. Soa robótico por natureza;
//! inteligibilidade ainda não avaliada por ouvido humano.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Vowel { f: [f32; 3], nasal: bool }, Glide([f32; 3]), Nasal(f32), Liquid([f32; 3]), Fric { center: f32, voiced: bool }, Stop { burst: f32, voiced: bool }, Pause(f32) }

fn kind(p: &str) -> Option<Kind> {
    use Kind::*;
    let v = |a, b, c| Vowel { f: [a, b, c], nasal: false };
    let n = |a, b, c| Vowel { f: [a, b, c], nasal: true };
    Some(match p {
        "a" => v(800.0, 1350.0, 2700.0), "ɐ" => v(650.0, 1300.0, 2600.0), "e" => v(450.0, 2100.0, 2850.0), "ɛ" => v(600.0, 1950.0, 2750.0),
        "i" => v(300.0, 2350.0, 3100.0), "o" => v(450.0, 850.0, 2600.0), "ɔ" => v(600.0, 950.0, 2600.0), "u" => v(320.0, 800.0, 2500.0),
        "ɐ̃" => n(600.0, 1300.0, 2600.0), "ẽ" => n(450.0, 2050.0, 2800.0), "ĩ" => n(300.0, 2300.0, 3000.0), "õ" => n(450.0, 850.0, 2600.0), "ũ" => n(320.0, 800.0, 2500.0),
        "j" => Glide([300.0, 2300.0, 3000.0]), "w" => Glide([320.0, 750.0, 2400.0]),
        "m" => Nasal(250.0), "n" => Nasal(280.0), "ɲ" => Nasal(300.0),
        "l" => Liquid([380.0, 1100.0, 2600.0]), "ʎ" => Liquid([300.0, 2000.0, 2900.0]), "ɾ" => Liquid([450.0, 1400.0, 2200.0]),
        "s" => Fric { center: 6500.0, voiced: false }, "z" => Fric { center: 6000.0, voiced: true }, "ʃ" => Fric { center: 3200.0, voiced: false },
        "ʒ" => Fric { center: 3000.0, voiced: true }, "f" => Fric { center: 5000.0, voiced: false }, "v" => Fric { center: 4500.0, voiced: true },
        "x" => Fric { center: 1800.0, voiced: false },
        "p" => Stop { burst: 900.0, voiced: false }, "b" => Stop { burst: 900.0, voiced: true }, "t" => Stop { burst: 4000.0, voiced: false },
        "d" => Stop { burst: 3500.0, voiced: true }, "k" => Stop { burst: 2000.0, voiced: false }, "g" => Stop { burst: 1800.0, voiced: true },
        "tʃ" => Fric { center: 3400.0, voiced: false }, "dʒ" => Fric { center: 3100.0, voiced: true },
        "_" => Pause(0.02), "," => Pause(0.18), "." => Pause(0.32), "?" => Pause(0.32),
        _ => return None,
    })
}

/// Ressonador de 2ª ordem (Klatt).
#[derive(Clone, Copy, Default)]
struct Reson { a: f32, b: f32, c: f32, y1: f32, y2: f32 }
impl Reson {
    fn set(&mut self, fs: f32, f: f32, bw: f32) {
        let r = (-core::f32::consts::PI * bw / fs).exp();
        self.c = -r * r; self.b = 2.0 * r * (2.0 * core::f32::consts::PI * f / fs).cos(); self.a = 1.0 - self.b - self.c;
    }
    #[inline] fn run(&mut self, x: f32) -> f32 { let y = self.a * x + self.b * self.y1 + self.c * self.y2; self.y2 = self.y1; self.y1 = y; y }
}

#[derive(Clone, Copy, Debug)]
pub struct Prosody { pub f0: f32, pub rate: f32, pub question: bool }
impl Default for Prosody { fn default() -> Self { Self { f0: 225.0, rate: 1.0, question: false } } }

/// Contorno de F0: declinação em afirmação, subida final em pergunta.
pub fn f0_at(pr: Prosody, t: f32, stressed: bool) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let tail = if pr.question { t.powi(3) * 0.35 } else { -t * 0.12 };
    pr.f0 * (1.0 + tail + if stressed { 0.06 } else { 0.0 })
}

pub struct Formant { pub fs: u32, seed: u32 }
impl Formant {
    pub fn new(fs: u32) -> Self { Self { fs, seed: 0x1234_5678 } }
    fn noise(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0 }

    pub fn render(&mut self, phonemes: &[String], pr: Prosody) -> Vec<i16> {
        let fs = self.fs as f32;
        let mut segs: Vec<(Kind, f32, bool)> = Vec::new();
        let mut stress = false;
        for p in phonemes {
            if p == super::g2p::STRESS { stress = true; continue; }
            if let Some(k) = kind(p) {
                let base = match k { Kind::Vowel { .. } => 0.085, Kind::Glide(_) => 0.05, Kind::Nasal(_) => 0.06, Kind::Liquid(_) => 0.045,
                    Kind::Fric { .. } => 0.085, Kind::Stop { .. } => 0.07, Kind::Pause(d) => d };
                let d = base * if stress && matches!(k, Kind::Vowel { .. }) { 1.45 } else { 1.0 } / pr.rate.clamp(0.5, 2.0);
                segs.push((k, d, stress)); if matches!(k, Kind::Vowel { .. }) { stress = false; }
            }
        }
        let total: f32 = segs.iter().map(|s| s.1).sum();
        let mut out = Vec::with_capacity((total * fs) as usize + 16);
        let (mut r1, mut r2, mut r3, mut rn, mut rf) = (Reson::default(), Reson::default(), Reson::default(), Reson::default(), Reson::default());
        let mut cur = [500.0f32, 1500.0, 2500.0];
        let mut phase = 0.0f32;
        let mut t_global = 0.0f32;
        for (k, dur, st) in segs {
            let n = (dur * fs) as usize;
            let (target, voiced, nasal_amt, noise_amt, noise_c, amp) = match k {
                Kind::Vowel { f, nasal } => (f, 1.0, if nasal { 0.35 } else { 0.0 }, 0.0, 0.0, if st { 1.0 } else { 0.8 }),
                Kind::Glide(f) => (f, 0.9, 0.0, 0.0, 0.0, 0.6),
                Kind::Liquid(f) => (f, 0.8, 0.0, 0.0, 0.0, 0.5),
                Kind::Nasal(f) => ([f, 1200.0, 2500.0], 0.6, 0.8, 0.0, 0.0, 0.5),
                Kind::Fric { center, voiced } => (cur, if voiced { 0.35 } else { 0.0 }, 0.0, 0.5, center, 0.5),
                Kind::Stop { burst, voiced } => (cur, if voiced { 0.25 } else { 0.0 }, 0.0, 0.0, burst, 0.6),
                Kind::Pause(_) => (cur, 0.0, 0.0, 0.0, 0.0, 0.0),
            };
            rf.set(fs, noise_c.max(200.0).min(fs * 0.45), noise_c.max(200.0) * 0.4);
            rn.set(fs, 270.0, 100.0);
            for i in 0..n {
                let prog = i as f32 / n.max(1) as f32;
                // Transição de formantes suave (~15 ms).
                let alpha = (1.0 / (0.015 * fs)).min(1.0);
                for j in 0..3 { cur[j] += (target[j] - cur[j]) * alpha; }
                r1.set(fs, cur[0], 90.0); r2.set(fs, cur[1], 120.0); r3.set(fs, cur[2], 180.0);
                // F0 doce: alto, declinação leve, sobe no fim se pergunta.
                let f0 = f0_at(pr, t_global / total.max(0.01), st);
                phase += f0 / fs;
                if phase >= 1.0 { phase -= 1.0; }
                // Fonte glotal Rosenberg (derivada do fluxo): mais doce que impulso.
                let (op, cl) = (0.4f32, 0.16f32);
                let g = if phase < op { let x = phase / op; core::f32::consts::PI / op * (core::f32::consts::PI * x).sin() * 0.5 }
                    else if phase < op + cl { let x = (phase - op) / cl; -core::f32::consts::PI / (2.0 * cl) * (core::f32::consts::PI * x / 2.0).sin() }
                    else { 0.0 };
                let src = g / fs * 40.0 * voiced;
                let env = (prog * n as f32 / (0.005 * fs)).min(1.0) * ((1.0 - prog) * n as f32 / (0.005 * fs)).min(1.0);
                let mut y = 0.0;
                if voiced > 0.0 {
                    let v = r3.run(r2.run(r1.run(src * 6.0)));
                    y += v * (1.0 - nasal_amt) + rn.run(src * 4.0) * nasal_amt;
                }
                if noise_amt > 0.0 { y += rf.run(self.noise()) * noise_amt; }
                if let Kind::Stop { .. } = k { if prog > 0.7 && prog < 0.85 { y += rf.run(self.noise()) * 0.6; } }
                t_global += 1.0 / fs;
                out.push(y * amp * env);
            }
        }
        // Normaliza para pico de -3 dBFS.
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let g = if peak > 1e-6 { 0.7 / peak } else { 0.0 };
        out.into_iter().map(|v| (v * g * 32767.0).clamp(-32767.0, 32767.0) as i16).collect()
    }
}
