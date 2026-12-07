//! Reproducible Linux lab: real local synthesis of novel generated replies.
//! rustc --cfg mira_host_voice --edition=2024 -O tools/voice_lab.rs -o /tmp/mira-voice-lab
//! /tmp/mira-voice-lab <output directory>
#![allow(dead_code)]
#[path="../src/voice.rs"] mod voice;
#[path="../src/construction.rs"] mod construction;
#[path="../src/materials.rs"] mod materials;
#[path="../src/handover_contract.rs"] mod handover_contract;
#[path="../src/language.rs"] mod language;
#[path="../src/work.rs"] mod work;
#[path="../src/dialogue.rs"] mod dialogue;
use voice::{Speech,Synth,Tone};
use std::{fs,path::PathBuf,time::Instant};
fn main(){
    let out=PathBuf::from(std::env::args_os().nth(1).expect("output directory"));fs::create_dir_all(&out).unwrap();
    let mut context=language::Context::default();
    let mut cases=Vec::new();
    for line in ["@Mira, quero construir uma casa", "@Mira, de madeira", "@Mira, sete por cinco", "@Mira, adapte o projeto para 96 blocos", "@Mira, troque para pedregulho"]{
        use language::Outcome as O;
        let d=dialogue::parse(line).unwrap();
        let result=match d{dialogue::Intent::Language(r)=>context.apply(r),dialogue::Intent::Build(d)=>{context.remember(d);O::Ready(d)},_=>panic!("unexpected parser output")};
        let reply=match result{
            O::NeedMaterial=>"De qual material? Posso planejar com tábuas de carvalho ou pedregulho.".to_owned(),
            O::NeedSize(_)=>"Qual deve ser a largura e o comprimento da casa?".to_owned(),
            O::Ready(d)=>language::estimate(d,Some(64)).unwrap(),
            O::Fit(d,Some(b))=>{let d=language::fit(d,b).unwrap();context.remember(d);language::estimate(d,Some(64)).unwrap()},
            _=>panic!("unexpected context outcome {result:?}"),
        };cases.push((format!("Mira: {reply}"),Tone::Normal));
    }
    for (line,tone) in [
        ("Estou ficando sem ar! Preciso procurar uma saída.",Tone::Alert),
        ("Minha ferramenta é de ferro, mas ainda não confirmei a durabilidade.",Tone::Normal),
        ("Lembro de uma árvore em vinte e três, sessenta e quatro, menos oito.",Tone::Normal),
        ("Não tenho autorização para abrir esse baú.",Tone::Normal),
        ("Olá! Que tal planejarmos um abrigo?",Tone::Social),
        ("Recebi trinta e duas tábuas. Ainda faltam sessenta e quatro.",Tone::Normal),
        ("A ameaça passou, mas preciso confirmar se o caminho continua seguro.",Tone::Normal),
    ]{cases.push((format!("Mira: {line}"),tone));}
    let mut log=String::from("id\ttext\trate\tsamples\tduration_s\twall_ms\trtf\tpeak\n");let mut backend=voice::HostEspeak;
    for (i,(line,tone)) in cases.iter().enumerate(){
        let text=voice::spoken_text(line).unwrap();let speech=Speech::new(i as u64+1,1,*tone,&text).unwrap();
        let start=Instant::now();let pcm=backend.synthesize(&speech).expect("local synthesis failed");let elapsed=start.elapsed().as_secs_f64();
        let duration=pcm.samples().len() as f64/f64::from(pcm.rate());let peak=pcm.samples().iter().map(|s|s.unsigned_abs()).max().unwrap_or(0);
        assert!(peak>100&&duration>0.&&duration<=20.);let path=out.join(format!("speech-{:02}.wav",i+1));fs::write(path,pcm.wav()).unwrap();
        log.push_str(&format!("{}\t{}\t{}\t{}\t{duration:.6}\t{:.3}\t{:.6}\t{peak}\n",i+1,text,pcm.rate(),pcm.samples().len(),elapsed*1000.,elapsed/duration));
    }
    fs::write(out.join("metrics.tsv"),&log).unwrap();print!("{log}");
}
