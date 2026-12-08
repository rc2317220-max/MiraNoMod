# Evidência — ensaio ElevenLabs
Base main: 3b38cd67dc5aaf41c0ba08c187d4e197837d95a0. Pin Preview 8 preservado.
Inspeção de código remoto: Cargo.toml, lib.rs, voice.rs, voice_client.rs, documentação de produto e API. Alterações propostas em branch isolada. 3 testes de performance e 4 de adaptador escritos; nenhum executado. Nenhuma chave, requisição de síntese, WAV, build, SDK autenticado, execução ARM64 ou teste no jogo. Não houve uso de Actions/Codespaces. Próximo item: compilação oficial manual e teste de uma frase com configuração local.

Revisão: inspeção do Cargo.lock oficial, configs.rs, AndroidManifest.xml e guia de instalação no pin 7a34d592. ureq 2.12.1 e serde_json 1.0.151 presentes; reqwest ausente. Nenhum compilador disponível nesta sessão. Não executados testes nem chamadas ElevenLabs.

Alpha.8: inspeção da função refusal em https://github.com/starling-client/mod-builds/blob/main/scripts/mod_lib.py e package_manifest em https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/tools/android_native_sdk.py. Tabela [features] raiz removida e cfg de feature eliminado dos pontos de integração. Verificação textual das alterações; sem cargo check/build, sem chamadas de voz.

## Correção de API após alpha.8
O usuário reportou dois E0599 e quatro E0308 sem linhas/expected/found. A revisão oficial da release preview-2026.12.05 é 7a34d592d5da792abe8a003eaab564f2711a83fb. Em crates/sunrise-mod-vocab/src/host/entities.rs, entity_residency é método do backend oculto, não do ServerHost. Em entity/part_state.rs, o teste oficial chama EntityRef::residency(&host) e verifica InPlace, Busy, OtherLevel e Gone. Migradas as duas chamadas em src/lib.rs sem alterar cancelamento de tarefas, persistência ou descarte de cache. Quatro E0308 ainda não identificados com segurança. Nenhum cargo check/build executado. Não publicar novo pacote como validado.
