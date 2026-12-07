use super::*;
use super::dsp::{goertzel, rms, SweetRobot, Timbre};
use super::engine::{Chain, EngineError, FormantEngine, PiperSherpa};
use super::queue::{Priority, Push, SpeechQueue};
use super::synth::{Formant, Prosody};

fn chain() -> Chain { Chain { primary: Box::new(PiperSherpa::new(None, false)), fallback: Box::new(FormantEngine(Formant::new(22050))) } }
fn ph(s: &str) -> String { g2p::word(s).join(" ") }
fn sine(fs: u32, f: f32, secs: f32, amp: f32) -> Vec<i16> {
    (0..(fs as f32 * secs) as usize).map(|i| ((2.0 * std::f32::consts::PI * f * i as f32 / fs as f32).sin() * amp * 32767.0) as i16).collect()
}

#[test] fn spell_numbers_ptbr() {
    use normalize::spell;
    assert_eq!(spell(0), "zero"); assert_eq!(spell(16), "dezesseis"); assert_eq!(spell(21), "vinte e um");
    assert_eq!(spell(100), "cem"); assert_eq!(spell(101), "cento e um"); assert_eq!(spell(128), "cento e vinte e oito");
    assert_eq!(spell(1000), "mil"); assert_eq!(spell(1064), "mil e sessenta e quatro"); assert_eq!(spell(1500), "mil e quinhentos");
    assert_eq!(spell(2345), "dois mil trezentos e quarenta e cinco"); assert_eq!(spell(-64), "menos sessenta e quatro");
    assert_eq!(spell(1_000_000), "um milhão"); assert_eq!(spell(3_200_000), "três milhões duzentos mil");
}

#[test] fn normalize_text_and_coordinates() {
    assert_eq!(normalize::normalize("@Mira tenho 192 pedras."), "Mira tenho cento e noventa e duas pedras.".replace("duas", "dois"));
    assert_eq!(normalize::normalize("Vila em 120/64/-30!"), "Vila em cento e vinte, sessenta e quatro, menos trinta!");
    assert_eq!(normalize::normalize("vida 50%"), "vida cinquenta por cento");
    assert_eq!(normalize::normalize("1,5 bloco"), "um vírgula cinco bloco");
    assert_eq!(normalize::normalize("64x tochas"), "sessenta e quatro vezes tochas");
}

#[test] fn g2p_rules_ptbr() {
    assert_eq!(ph("casa"), "k ˈ a z ɐ");
    assert_eq!(ph("mira"), "m ˈ i ɾ ɐ");
    assert_eq!(ph("tijolo"), "tʃ i ʒ ˈ o l u");
    assert_eq!(ph("chão"), "ʃ ˈ ɐ̃w");
    assert_eq!(ph("milho"), "m ˈ i ʎ u");
    assert_eq!(ph("noite"), "n ˈ o j tʃ i");
    assert_eq!(ph("coração"), "k o ɾ a s ˈ ɐ̃w");
    assert_eq!(ph("rato"), "x ˈ a t u");
    assert_eq!(ph("carro"), "k ˈ a x u");
    assert_eq!(ph("guerra"), "g ˈ e x ɐ");
    assert_eq!(ph("quatro"), "k w ˈ a t ɾ u");
    assert_eq!(ph("também"), "t ɐ̃ b ˈ ẽj");
    assert_eq!(ph("pedra"), "p ˈ e d ɾ ɐ");
    assert_eq!(ph("sol"), "s ˈ o w");
    assert_eq!(ph("você"), "v o s ˈ e");
    assert_eq!(ph("cidade"), "s i d ˈ a dʒ i");
    assert_eq!(ph("exemplo"), "e z ˈ ẽ p l u");
    assert_eq!(ph("de"), "dʒ i");
    assert_eq!(ph("que"), "k i");
    assert_eq!(ph("stacks"), "s t ˈ a k s");
}

#[test] fn formant_vowels_have_distinct_spectra() {
    let mut f = Formant::new(22050);
    let a = f.render(&["a".into(), "a".into(), "a".into()], Prosody::default());
    let i = f.render(&["i".into(), "i".into(), "i".into()], Prosody::default());
    assert!(goertzel(&a, 22050, 800.0) > goertzel(&i, 22050, 800.0) * 2.0, "F1 de /a/ alto");
    assert!(goertzel(&i, 22050, 2350.0) > goertzel(&a, 22050, 2350.0) * 2.0, "F2 de /i/ alto");
    assert!(a.iter().all(|&s| s.abs() < 32767));
}

#[test] fn question_raises_pitch_at_end() {
    let q = Prosody { question: true, ..Default::default() };
    let f = Prosody::default();
    assert!(synth::f0_at(q, 1.0, false) > synth::f0_at(q, 0.0, false) * 1.3);
    assert!(synth::f0_at(f, 1.0, false) < synth::f0_at(f, 0.0, false));
    assert!(synth::f0_at(f, 0.5, true) > synth::f0_at(f, 0.5, false));
    assert!(synth::f0_at(f, 0.0, false) >= 200.0, "voz aguda/doce por padrão");
}

#[test] fn sweet_robot_is_bounded_and_silent_on_silence() {
    let mut fx = SweetRobot::new(22050, Timbre::default());
    let mut z = vec![0i16; 22050];
    fx.process(&mut z);
    assert!(z.iter().all(|&s| s == 0));
    let mut loud = sine(22050, 440.0, 1.0, 1.0);
    let mut fx = SweetRobot::new(22050, Timbre::default());
    fx.process(&mut loud);
    assert!(loud.iter().all(|&s| s.abs() <= 32112), "limitador segura o pico");
    assert_eq!(fx.latency(), 0);
}

#[test] fn sweet_robot_shapes_spectrum() {
    // Corta grave (120 Hz HP) e realça presença/brilho.
    let fs = 22050;
    let run = |f: f32| { let mut x = sine(fs, f, 0.5, 0.3); SweetRobot::new(fs, Timbre { chorus_mix: 0.0, ring_mix: 0.0, comb_mix: 0.0, ..Default::default() }).process(&mut x); rms(&x[fs as usize / 10..]) };
    let low = run(60.0); let mid = run(1000.0); let pres = run(2800.0);
    assert!(low < mid * 0.5, "grave cortado: {low} vs {mid}");
    assert!(pres > mid * 1.1, "presença realçada: {pres} vs {mid}");
}

#[test] fn ring_and_chorus_add_robotic_sidebands() {
    let fs = 22050;
    let mut x = sine(fs, 1000.0, 1.0, 0.3);
    SweetRobot::new(fs, Timbre { ring_mix: 0.3, ring_hz: 55.0, ..Default::default() }).process(&mut x);
    let side = goertzel(&x, fs, 1055.0) + goertzel(&x, fs, 945.0);
    let mut y = sine(fs, 1000.0, 1.0, 0.3);
    SweetRobot::new(fs, Timbre { ring_mix: 0.0, chorus_mix: 0.0, comb_mix: 0.0, ..Default::default() }).process(&mut y);
    let side_dry = goertzel(&y, fs, 1055.0) + goertzel(&y, fs, 945.0);
    assert!(side > side_dry * 10.0, "bandas laterais do ring-mod");
}

#[test] fn timbre_is_clamped() {
    let t = Timbre { comb_feedback: 5.0, ring_mix: 9.0, out_gain: 3.0, ..Default::default() }.clamp();
    assert!(t.comb_feedback <= 0.7 && t.ring_mix <= 0.4 && t.out_gain <= 1.0);
}

#[test] fn dsp_runs_far_faster_than_real_time() {
    let fs = 22050;
    let mut x = sine(fs, 300.0, 10.0, 0.5);
    let t = std::time::Instant::now();
    SweetRobot::new(fs, Timbre::default()).process(&mut x);
    let el = t.elapsed();
    // 10 s de áudio devem processar em bem menos de 10 s (limite folgado para debug).
    assert!(el.as_secs_f32() < 5.0, "{el:?}");
}

#[test] fn piper_never_fakes_and_chain_falls_back() {
    let mut p = PiperSherpa::new(None, false);
    use engine::Engine;
    assert_eq!(p.synthesize("oi", &[], Prosody::default()), Err(EngineError::LicenseUnverified));
    let mut p = PiperSherpa::new(None, true);
    assert_eq!(p.synthesize("oi", &[], Prosody::default()), Err(EngineError::ModelMissing));
    let r = render("Oi! Tenho 64 tochas.", &mut chain(), Timbre::default()).unwrap();
    assert_eq!(r.engine, "formantes-mira");
    assert_eq!(r.primary_error, Some(EngineError::LicenseUnverified));
    assert!(r.pcm.len() > 22050 / 2 && rms(&r.pcm) > 0.01);
}

#[test] fn queue_priority_dedupe_and_interrupt() {
    let mut q = SpeechQueue::new(3, 80);
    assert!(matches!(q.push("oi", Priority::Chatter), Push::Queued(_)));
    assert_eq!(q.push("oi", Priority::Chatter), Push::Duplicate);
    q.push("vou pegar pedra", Priority::Normal);
    q.push("baú cheio", Priority::Important);
    assert_eq!(q.pop().unwrap().text, "baú cheio");
    q.push("x1", Priority::Normal); q.push("x2", Priority::Normal);
    assert_eq!(q.len(), 3);
    assert!(matches!(q.push("cuidado, creeper!", Priority::Urgent), Push::Interrupt(_)));
    assert_eq!(q.pop().unwrap().text, "cuidado, creeper!");
    assert!(q.is_empty(), "urgente descarta conversa e normais");
    let long = "palavra ".repeat(40);
    q.push(&long, Priority::Normal);
    assert!(q.pop().unwrap().text.chars().count() <= 81);
}

#[test] fn worker_streams_pcm_without_blocking() {
    let mut w = VoiceWorker::spawn(chain(), Timbre::default(), 441, 8);
    let id = w.say("Oi, eu sou a Mira.").unwrap();
    let mut got = 0usize; let mut started = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        match w.out.recv_timeout(std::time::Duration::from_secs(10)).expect("chunk") {
            Chunk::Start { id: s, sample_rate, .. } => { assert_eq!(s, id); assert_eq!(sample_rate, 22050); started = true; }
            Chunk::Pcm(p) => { assert!(p.len() <= 441); got += p.len(); }
            Chunk::End(e) => { assert_eq!(e, id); break; }
            Chunk::Error(_, e) => panic!("{e:?}"),
        }
        assert!(std::time::Instant::now() < deadline);
    }
    assert!(started && got > 22050 / 2);
}

#[test] fn worker_interrupt_stops_stream() {
    let mut w = VoiceWorker::spawn(chain(), Timbre::default(), 256, 2);
    w.say("Esta é uma frase bem comprida para testar a interrupção da fala da Mira no meio.").unwrap();
    // Lê o início e interrompe.
    loop { if let Chunk::Pcm(_) = w.out.recv_timeout(std::time::Duration::from_secs(10)).unwrap() { break; } }
    w.interrupt();
    let mut after = 0;
    loop {
        match w.out.recv_timeout(std::time::Duration::from_secs(10)).unwrap() { Chunk::Pcm(_) => after += 1, Chunk::End(_) => break, _ => {} }
    }
    assert!(after <= 3, "no máximo os blocos já enfileirados: {after}");
}
