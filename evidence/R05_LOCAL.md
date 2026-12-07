# R05 — evidência local
Rust 1.99.1 pinado. Testes de núcleo executados:
brain 21/21; identity 21/21; survival 17/17; handover_contract 4/4; pending 6/6; dialogue_tests 75/75; resources 13/13. Total 157/157.
Metadata: rustc --cfg mira_legacy_sdk_check --edition=2024 --crate-type cdylib --emit=metadata com SDK recuperado antigo: exit 0. Check padrão com mesmo SDK: exit 1 (API incompatível).
Nenhuma execução no jogo, ARM64, SDK alvo ou Actions. Logs completos no pacote local R05.
Hashes Git dos módulos atualizados (conferidos ao carregar blobs):
34ea58c9d76f32d68c7c23b686b15b2d3d7110f7  src/body.rs
c1148bb6b478c163187644a5b654cb87ead3e02e  src/brain.rs
8388c29542e119a9e1dca8ee41551babeeedb89a  src/dialogue.rs
16c2395c214f4d6584774ff702540362ab4c877c  src/dialogue_tests.rs
6cd3e069cb3dd732f7109c15a936f205c522fe70  src/pending.rs
15d26594aeb2ea751d34e0a49776fc77decb6f3a  src/perception.rs
b2a9d82bf44134c607b2228f944c2071b2cf01cd  src/survival.rs
ee736a1160b72df1da42015f58c11c7f0624da48  src/handover.rs
23f353106444932ffa8555011bc5fba3200cd32d  src/pickup.rs
1df515b20c94045715e23ee0fa82c965131a79ad  src/work.rs
56cd91db15f160de3858b3680117a32beca1ad4e  src/lib.rs
