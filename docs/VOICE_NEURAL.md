# Voz neural experimental

Kokoro-82M v1.0, voz feminina pf_dora, modelo publicado sob Apache-2.0. Configuração numérica reconstruída de https://huggingface.co/hexgrad/Kokoro-82M/blob/4a34baf/config.json (sem pesos no Git). any-tts 0.2.0 (MIT/Apache-2.0), Candle CPU, sem feature download. Fonte consultada: https://github.com/Rheosoph/any-tts/tree/39154d2174185665c7b7e8e47eec7063e5a09b7e . O fonemizador português é aproximado; pronúncia brasileira ainda exige escuta.

Ativar com feature voice-kokoro. Arquivos em config/mira/voice/kokoro da instância: kokoro-v1_0.pth e voices/pf_dora.pt. SHA-256 conferido antes da inferência. Os arquivos oficiais estão em https://huggingface.co/hexgrad/Kokoro-82M/tree/main ; não são baixados pelo mod. O modelo ocupa 327 MB em disco, e RAM e latência de inferência precisam ser medidas no A55. Modelo inicializado no worker, PCM mono 24 kHz, fila e audiência existentes. Sem compilação ARM64, execução ou audição realizadas. Dependências transitivas e compatibilidade do SDK ainda não validadas. A feature não é padrão.

## Preparação e ensaio

- Em PC ou Termux, se Python tiver acesso ao diretório real da instância: `python tools/prepare_voice.py --instance CAMINHO --download` (download explícito). Alternativa: `--source-dir CAMINHO_DOS_ARQUIVOS`, preservando voices/pf_dora.pt. `--check` verifica tudo sem rede. O caminho real depende da instalação Android; não confundir armazenamento externo e sandbox privado do app.
- A branch de ensaio será `voice-kokoro-test`, com a feature padrão ativada, para compiladores que não aceitam argumentos Cargo personalizados. Na main, a feature permanece opcional. O compilador ainda precisa resolver dependências Cargo; não há Cargo.lock autenticado para a feature nesta rodada.
- Depois de compilar, desligar rede e entrar num mundo descartável. Testar @Mira com perguntas inéditas (inventário, madeira, terreno, coordenadas, alerta). Observar logs [mira voice], geração do PCM, tempo da primeira fala e das seguintes, audição, FPS/RAM, mudança de dimensão e cancelamento. A ausência de modelo, arquivo adulterado ou erro de inferência não deve derrubar o jogo nem disparar eSpeak sem consentimento.
- A resposta completa permanece no chat. A normalização de voz converte números, decimais, dimensões e siglas selecionadas; números com vírgula sem espaço são lidos como decimais. O texto no chat permanece intacto.
- Testes unitários Rust escritos, ainda não executados. Teste do preparador: `python tools/test_prepare_voice.py` (dados sintéticos, não prova síntese). Dois testes executados com sucesso no host, com hashes Git conferidos; ver evidence/voice-neural-host.txt.

- Cancelamento cooperativo: alertas, mudança de mundo e expiração sinalizam o worker. Kokoro interrompe entre segmentos; uma operação interna Candle já iniciada não é interrompida à força. Fala normal expira em 30 s e alerta em 8 s; a prioridade é preservar relevância, não prometer latência. Um panic encerra o worker para não reutilizar estado potencialmente corrompido.

## Benchmark real

`cargo run --release --features voice-kokoro --example voice_bench -- CAMINHO_MODELO CAMINHO_WAVS` executa exatamente o backend do jogo sem host. Se o SDK estiver preparado, mede 12 falas (6 inéditas no primeiro ciclo, 6 repetições), latência fria e aquecida, RTF, picos, RMS, clipping e memória residente/pico quando /proc/self/status estiver disponível. A primeira amostra inclui carregamento; p95 aquecido não inclui a primeira. O diretório WAV é opcional. A execução offline e o áudio dos WAVs são gates, não resultados presumidos.

Comparação host executada nesta sessão (eSpeak 1.48.15, pt-br+f3, 5 frases diferentes, subprocesso local): 9,0–15,1 ms por clipe, 22.050 Hz, duração 3,176–5,180 s, pico absoluto 21.467–23.425. Isso é apenas referência do sintetizador antigo no ambiente Linux, não desempenho do Kokoro nem do A55. O download de pf_dora.pt foi tentado e falhou; nenhum WAV neural foi produzido.

- Política de memória: descarrega pesos após 60 segundos sem trabalho no worker; cache até oito falas fixas e 2 MiB, sem nomes, coordenadas ou inventário. Sem cache persistente. Segmentação prioriza pontuação quando o limite de 96 bytes é atingido. O descarregamento pode aumentar a latência fria e o backend Candle pode manter alocadores internos. Não há limite de threads efetivo comprovado; não altera variáveis globais do processo Starling. Quantização/NNAPI/LiteRT e limite de paralelismo dependem de medição e integração posterior.
