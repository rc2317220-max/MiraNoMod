//! Raiz de testes do núcleo IA offline v2 (sem SDK): `rustc --test`.
#![allow(dead_code)]
#[path = "construction.rs"] mod construction;
#[path = "skills/mod.rs"] mod skills;
#[path = "mind/mod.rs"] mod mind;
#[path = "memory/mod.rs"] mod memory;
#[path = "dialogue.rs"] mod dialogue;
#[path = "language/mod.rs"] mod language;
#[path = "personality/mod.rs"] mod personality;
#[path = "voice/mod.rs"] mod voice;
