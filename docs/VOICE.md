# MIRA Voice — ElevenLabs (decisão vigente)
A partir de 2026-12-09, o proprietário solicitou explicitamente ElevenLabs e remoção de Kokoro. Cognição continua local; a única API externa de gameplay autorizada é a síntese de voz opcional. A voz não é necessária para jogar. Sem eSpeak/Kokoro no runtime. A feature voice-elevenlabs é padrão; --no-default-features desativa áudio.

## Configuração local
No diretório real retornado por ClientHost::config_dir(), criar mira/voice/elevenlabs/ e três arquivos de texto simples: enabled.txt (true), voice-id.txt (ID da voz escolhida na ElevenLabs), api-key.txt (chave restrita a TTS). Nunca incluir a chave no Git, ZIP do mod, log, chat ou enviar a terceiros. Use limite de créditos na chave. O diretório pode ser privado da instalação Android; o caminho exato precisa ser confirmado no Starling. Para desligar, trocar enabled.txt para false; reiniciar a sessão para interromper clips já preparados. API pode consumir créditos e reter texto conforme plano/termos. Só enviar falas de Mira autorizadas; não enviar chat bruto, mas respostas podem conter informações do mundo. Nenhuma chamada feita sem opt-in e configuração.

## Reprodução
POST https://api.elevenlabs.io/v1/text-to-speech/{voice_id}?output_format=pcm_24000, eleven_flash_v2_5, pt. Uma requisição por fala inteira; TLS, sem redirecionar, sem retry automático, timeouts e cooldown de falha. Resposta PCM16 mono integral e limitada a 20 s, preparada no worker e tocada pelo mixer nativo espacial; cache de até 8 falas/2 MiB em RAM, escopo de mundo e configuração; prefetch de uma fala enquanto toca outra. Não promete ausência de underrun da engine. Sem inferência local, MP3 ou FFmpeg. Em falha, manter chat. Não expor credenciais ou corpo de erros em logs.

Referências: https://elevenlabs.io/docs/api-reference/text-to-speech/convert/ ; https://elevenlabs.io/docs/eleven-api/guides/how-to/text-to-speech/migrate-from-openai ; https://docs.rs/ureq/3.1.4/ureq/ . Testes Rust e linkagem ARM64 pendentes; nenhuma API real chamada nesta sessão.

## Alpha.20 — configuração unificada
O formato vigente passa a ser config/mira/voice/elevenlabs.json, editável pela tela nativa de configuração do mod. enabled, api_key, voice_id, session_char_limit e model_id opcional (eleven_v3 padrão, flash/turbo v2.5 ou multilingual v2). Formato txt histórico não é lido nesta revisão. Não versionar credenciais. PCM progressivo com pré-buffer de 750ms, cache e contagem de underrun. Prosódia por tags no v3; demais modelos usam ajustes de tom, seed e contexto recente. Sem validação Android/API nesta fusão.
