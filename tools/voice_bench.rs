//! Run on the target architecture with the same synthesizer as the game.
//! cargo run --release --features voice-kokoro --example voice_bench -- MODEL_DIR [WAV_DIR]
#[path="../src/voice.rs"] mod voice;
#[path="../src/voice_kokoro.rs"] mod voice_kokoro;
use std::{path::PathBuf,time::Instant};
use voice::{Speech,Synth,Tone};

fn rss_kib(key:&str)->Option<u64>{
    let status=std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|l|l.strip_prefix(key).and_then(|s|s.split_whitespace().next()?.parse().ok()))
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let dir=PathBuf::from(args.next().ok_or("usage: voice_bench MODEL_DIR [WAV_DIR]")?);
    let wav=args.next().map(PathBuf::from);
    if args.next().is_some(){return Err("too many arguments".into());}
    if let Some(p)=&wav{std::fs::create_dir_all(p)?;}
    let phrases=[
        (Tone::Normal,"Estou aqui. O que você precisa?"),
        (Tone::Normal,"Encontrei 24 tábuas de carvalho."),
        (Tone::Alert,"Cuidado! Há um creeper atrás da montanha."),
        (Tone::Normal,"Estou nas coordenadas (-12, 64, 5)."),
        (Tone::Normal,"Uma plataforma 8x9 precisa de 72 blocos."),
        (Tone::Social,"Vamos descansar um pouco. Amanhã continuamos a construção."),
    ];
    let mut tts=voice_kokoro::Kokoro::new(dir);
    let mut times=Vec::new();let mut ratios=Vec::new();
    println!("sample,tone,latency_ms,duration_ms,rtf,rate,peak_i16,rms_i16,clipped,rss_kib,hwm_kib");
    for (i,(tone,text)) in phrases.iter().cycle().take(12).enumerate(){
        let speech=Speech::new(i as u64+1,1,*tone,text).ok_or("invalid bench phrase")?;
        let start=Instant::now();
        let pcm=tts.synthesize(&speech).map_err(std::io::Error::other)?;
        let elapsed=start.elapsed().as_secs_f64();
        let duration=pcm.samples().len()as f64/pcm.rate()as f64;
        let peak=pcm.samples().iter().map(|x|i32::from(*x).abs()).max().unwrap_or(0);
        let rms=(pcm.samples().iter().map(|x|f64::from(*x).powi(2)).sum::<f64>()/pcm.samples().len()as f64).sqrt();
        let clipped=pcm.samples().iter().filter(|x|i32::from(**x).abs()>=32767).count();
        if peak<100||!rms.is_finite(){return Err("invalid or silent synthesized output".into());}
        let ratio=elapsed/duration;
        if i>0{times.push(elapsed);ratios.push(ratio);}
        println!("{},{:?},{:.1},{:.1},{:.4},{},{},{:.1},{},{:?},{:?}",i+1,tone,elapsed*1000.,duration*1000.,ratio,pcm.rate(),peak,rms,clipped,rss_kib("VmRSS:"),rss_kib("VmHWM:"));
        if let Some(p)=&wav{std::fs::write(p.join(format!("mira_{:02}.wav",i+1)),pcm.wav())?;}
    }
    times.sort_by(f64::total_cmp);ratios.sort_by(f64::total_cmp);
    let p95=|n:usize|((n*95).div_ceil(100)).saturating_sub(1);
    eprintln!("warm samples={}, median_ms={:.1}, p95_ms={:.1}, p95_rtf={:.3}",times.len(),times[times.len()/2]*1000.,times[p95(times.len())]*1000.,ratios[p95(ratios.len())]);
    Ok(())
}
