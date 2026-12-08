# Ensaio temporário de voz — ElevenLabs
Exceção de laboratório solicitada em 2026-12-08: síntese remota opcional para testes pessoais in-game. Não altera a meta final de voz própria sustentável nem o cérebro offline. Branch isolada, não release; ElevenLabs é o único renderizador compilado nesta branch de ensaio, mas sem arquivo local explicitamente habilitado não há rede. Nenhum fallback audível.

## Preparar pelo celular
1. Conta gratuita em https://elevenlabs.io/ . Voice Design: criar e salvar uma única voz adulta feminina brasileira, doce, delicada, natural e sem caricatura. Usar voz própria criada, não voz comunitária (API free não permite Voice Library) nem clone sem autorização. O Voice ID já fornecido está no modelo local.
2. Criar chave API restrita a Text to Speech, com limite de créditos se a interface permitir. Não enviar a chave no chat, Git, CI, APK ou SMOD. Não habilitar cobrança/overage.
3. Copiar config/elevenlabs.example.json para o diretório de configuração real da instância (host.config_dir()/mira/voice/elevenlabs.json). Preencher localmente api_key e voice_id, enabled=true. O caminho absoluto Android depende da instalação e pode exigir acesso ao armazenamento privado do app; ainda não confirmado. Arquivo local contém segredo em texto simples; manter privado, não compartilhar backup. Revogar a chave se exposta.
4. Compilar esta branch com SDK Preview 8 autenticado e cargo sunrise-mod check/build; sem Actions automático. O pacote experimental está na branch voice-elevenlabs-package. Reiniciar o jogo após editar configuração.
5. Mundo descartável singleplayer, Mira registrada próxima: conversar via @Mira e observar texto, áudio espacial, alertas, FPS, latência, logs e mudança de mundo. Para testar interpretação manual, alterar test_performance para neutral, soft, happy, sad, whisper, tired, worried, laugh, sigh ou gasp e reiniciar. Voltar a auto para testes de autonomia. Alertas nunca recebem override. A interpretação automática atual deriva apenas do contexto social/normal/alerta; não é um modelo completo de emoção nem de fisiologia.

## Implementação e limites
- Um voice_id e um modelo eleven_v3 fixos por sessão. API HTTPS POST /v1/text-to-speech/{voice_id}?output_format=pcm_24000, language_code=pt, PCM16 LE mono. Escolha v3 pela API expressiva documentada; não alterna para v4/Flash. Português brasileiro e timbre precisam ser ouvidos.
- Cliente usa worker existente; PCM completo antes de reproduzir (não streaming incremental). Cancelamento cooperativo entre leituras, não aborta instantaneamente conexão bloqueada; timeout total 12 s, alerta 7 s. Fila e escopo existentes. Não envia chat bruto, mas envia a fala gerada pela Mira, que pode conter dados do mundo; serviço remoto pode armazenar solicitações. Não é modo offline.
- Sem retry, redirects, proxy ou fallback. Falhas de autorização/cota/rate limit interrompem novas requisições na sessão. Limite local padrão de 3000 caracteres tentados, configurável até 10000 por processo, não equivale a créditos e reinicia com o jogo. Cota real controlada pela conta; free 10000 créditos/mês, compartilhados com Voice Design. Uso pessoal não comercial, atribuição ElevenLabs quando aplicável. Não distribuir áudio do plano free comercialmente.
- Testes escritos: intenção local, configuração, tags, PCM. Não executados. SDK, dependências transitivas, TLS Android, build ARM64, acesso ao config_dir, formato retornado, API real, audição e desempenho não comprovados. Nenhuma chave ou chamada de síntese usada nesta alteração.
- Próximo gate: check/build manual com SDK autenticado, configuração local, uma frase real, medição e escuta. Pesquisa de renderizador próprio continua separada: AuK/Flash PT-BR e expressividade, depois requisitos de compute e especialização monofalante; não declarar solução definitiva.

## Referências
- https://elevenlabs.io/docs/api-reference/text-to-speech/convert
- https://elevenlabs.io/docs/overview/capabilities/text-to-speech
- https://elevenlabs.io/blog/v3-audiotags
- https://elevenlabs.io/pricing
- https://elevenlabs.io/voice-design
- ureq 2.12.1 (MIT/Apache-2.0), serde_json 1.0.151 (MIT/Apache-2.0); dependências pinadas diretas, sem Cargo.lock autenticado nesta rodada.

## Revisão de compatibilidade Preview 8
- Voice ID de laboratório fornecido pelo proprietário já está preenchido no modelo de configuração; chave vazia e enabled=false. O registro ConfigSpec Client cria o arquivo na primeira inicialização sem sobrescrever configuração existente. Não colocar a chave no pacote. Reiniciar após edição.
- Substituído reqwest por ureq 2.12.1 com TLS, e serde_json 1.0.151; ambos aparecem no Cargo.lock do pin oficial 7a34d592. Removidas dependências Kokoro desta branch de teste para evitar resolução de crates desnecessários. Main preservada. Isso reduz risco de falha no cache offline do compilador, mas não comprova que o serviço tenha o cache ou aceite o mod.
- AndroidManifest oficial declara INTERNET e importação .smod. O guia de mods nativos admite pacote fonte e o serviço Compile é separado do runtime. Não há compilador ARM64 conectado nesta sessão; não foi executado cargo check/build. O pacote fonte, se produzido, não é binário ARM64 e exige Compile no Starling.

## Correção alpha.8 — recusa whole-game Compile
O usuário relatou recusa whole-game Compile. O código oficial starling-client/mod-builds/scripts/mod_lib.py, função refusal, rejeita qualquer tabela [features] no crate raiz; tools/android_native_sdk.py, package_manifest, também não propaga essa tabela. Removidas as features raiz e optional das duas dependências já presentes no Cargo.lock do pin. A integração ElevenLabs agora compila sem cfg de feature e continua desabilitada por padrão na configuração. Nenhum fallback. Correção por inspeção estática, não executado compilador nem confirmado o texto completo do erro do usuário. Próximo gate: Compile no Preview 8 e eventual diagnóstico detalhado.

## Correção de API após alpha.8
O usuário reportou dois E0599 e quatro E0308 sem linhas/expected/found. A revisão oficial da release preview-2026.12.05 é 7a34d592d5da792abe8a003eaab564f2711a83fb. Em crates/sunrise-mod-vocab/src/host/entities.rs, entity_residency é método do backend oculto, não do ServerHost. Em entity/part_state.rs, o teste oficial chama EntityRef::residency(&host) e verifica InPlace, Busy, OtherLevel e Gone. Migradas as duas chamadas em src/lib.rs sem alterar cancelamento de tarefas, persistência ou descarte de cache. Quatro E0308 ainda não identificados com segurança. Nenhum cargo check/build executado. Não publicar novo pacote como validado.
