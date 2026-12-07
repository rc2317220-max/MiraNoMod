# MIRA Voice — decisões técnicas V3.0 (F03)
Complementa, sem substituir, o Plano Diretor. Entrada de diálogo permanece exclusivamente chat digitado com @Mira literal. Nenhum microfone, STT, serviço remoto ou LLM nesta versão.

1. Servidor gera resposta semântica baseada em estado real e autoriza audiência. Payload tipado de fala: revisão de protocolo, ID de fala, ID de entidade em rede, texto UTF-8 limitado, prioridade, validade e audiência decidida no servidor. Cliente não interpreta mensagens públicas/forjadas para iniciar fala.
2. Cliente valida contexto/epoch/dimensão e tamanho antes de enfileirar. TTS local em worker, inicialmente um thread de inferência, sem bloquear tick, render ou worker de áudio. Texto normalizado em PT-BR (números, coordenadas, unidades, siglas e nomes de blocos). Sem download durante gameplay.
3. Prototipar Sherpa-ONNX + Piper PT-BR, por exemplo dii-high, comparando vozes e licença individual. Há exemplos e APKs de TTS oficiais para Android, mas isso não comprova linkagem ao SMOD. Avaliar modelo mais compacto e eSpeak NG como fallback explícito caso licença/desempenho impeçam a voz principal. Supertonic 3 é candidato secundário: upstream registra português único pt, sem controle distinto de pt-BR/pt-PT; pronúncia brasileira exige teste, não presumir.
4. Licenças: validar runtime, ONNX Runtime, fonemizador/dados, modelo, voz e consentimento/licença de redistribuição; registrar versões, arquivos, SHA256, avisos e tamanho antes de empacotar. Não clonar voz real nem distribuir modelo sem permissão. Não escolher timbre feminino definitivo sem audição.
5. PCM mono i16; usar SoundSource::Voice, StreamSpec::new(..., 1, sample_rate) e with_placement(StreamPlacement::Entity(entity)) no client thread. Distante: Flat somente ao destinatário autorizado conforme plano. Reter AudioStreamRef; drop/stop encerra. Em unload/dimensão interromper e invalidar falas antigas. Worker AudioStream::read retorna frames, zero só no EOF; buffer limitado, sem bloqueios nem chamadas Host no mixer. Não usar sons pré-gravados como substituto de síntese de frase inédita.
6. Metas iniciais a medir, não resultados: fila de até 8 mensagens, texto até 512 bytes, clip até 20 s, PCM/cache com limite ajustável de 8 MiB, nenhuma inferência no tick; alertas interrompem fala obsoleta, excesso descarta mensagens sociais antigas. Volume/mute, legenda privada, cancelamento, sem vazamento entre mundos.
7. Gates: executar frases inéditas com internet desligada, palavras brasileiras e números; ouvir timbre; medir tempo até primeiro áudio, fator de tempo real, p95, RAM, temperatura A55, underrun; validar posição, audiência, stop, reload, silêncio temporário e ausência de dispositivo. Não chamar F03 funcional até prova no jogo.

Fontes consultadas: 
- API exata Preview 8: docs/PREVIEW8.md; docs/modding/src/how-to/client/audio-streams.md no pin.
- https://k2-fsa.github.io/sherpa/onnx/tts/all/Portuguese/vits-piper-pt_BR-dii-high.html
- https://k2-fsa.github.io/sherpa/onnx/tts/apk-engine.html
- https://github.com/supertone-oss-archive/supertonic/issues/146
- https://github.com/supertone-oss-archive/supertonic
Status: pesquisa técnica; runtime e modelo ainda não selecionados/licenciados, sem TTS implementado ou testado.
