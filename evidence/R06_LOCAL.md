# R06 — resultados locais
Base R05: 600f59a29b9c1196506e45d117d41488d93a4d06.
Rust 1.99.1 / 58cf8f9c35b355199727627d07ae34a4e2846d67; edition 2024.
rustc --test e execução dos binários:
brain 31/31, identity 21/21, survival 17/17, handover_contract 4/4, pending 6/6, dialogue_tests 78/78, resources 13/13, spatial 15/15, navigation 17/17.
Total 202/202, 45 novos sobre 157 R05. O teste bounded_exhaustive_small_maps percorre 1024 máscaras 4x3 e compara o próximo passo A* com distância BFS independente.
Metadata: rustc --cfg mira_legacy_sdk_check --edition=2024 --crate-type cdylib --emit=metadata com SDK antigo recuperado: exit 0. Check padrão com o mesmo SDK: exit 1, oito erros (ClipFluid::Any, CollisionContext, ClipOutcome, assinatura de clip e event.subject). O sensor nativo do pin não foi compilado por esse SDK. Nenhuma execução no jogo, SDK assinado, CI ou build ARM64.
Hashes Git dos nove arquivos atualizados, conferidos ao publicar blobs:
702f3e77684f0e3bbdc6bee18af2bda912b651fc  src/brain.rs
7085adf168a3a6680a8edfbd3df9eb3f9ae98db5  src/dialogue.rs
0d2dbbf4a98720bf1728559b502584a2125d0f04  src/lib.rs
12ef0ff74435dd421287530e0e2ba976e12fe4f7  src/materials.rs
96a7be0fee1162c7f83ac288cc5ba0103501e96d  src/navigation.rs
02b39aea22661e51a9c3460d75ab8555675bd523  src/pickup.rs
ec97514a54a555e0fb845e9faeda8dfb567bcf38  src/spatial.rs
381e447091282113dc81a7e46a16a75f6f1e0c8b  src/survey.rs
5df05dfda3b3b9f2fa7bd188e1b4a2618cced32e  src/work.rs
Logs brutos no ZIP integral R06.
