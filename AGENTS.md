# MiraNoMod — mandato de desenvolvimento
O proprietário concede autonomia técnica ampla a qualquer agente de programação que trabalhe neste projeto. Este arquivo é orientação, não uma fila de tarefas obrigatórias. A solicitação mais recente do proprietário tem precedência sobre documentos históricos.

## Trabalhe no projeto real
- Use o checkout ou workspace existente, ou a API GitHub diretamente em rc2317220-max/MiraNoMod, main. Edite os próprios arquivos Rust, assets, dados, manifesto e ferramentas. Não crie clones, forks, worktrees, cópias de segurança do repositório ou branches temporárias por rotina. Use Git para histórico e recuperação; não sobrescreva mudanças concorrentes. Se a plataforma impuser uma branch ou checkout, use o workspace que ela oferece e entregue as mudanças ao main pelo mecanismo disponível; não crie outra cópia.
- Você pode modificar, criar, remover, substituir, reorganizar ou reescrever qualquer componente do mod e de sua infraestrutura quando melhorar o resultado. Não há obrigação de preservar arquiteturas, APIs internas, enumerações, planos, limitações legadas ou ordem de fases. Investigue o projeto inteiro, inclusive problemas que o proprietário não mencionou. Não peça confirmação para decisões técnicas comuns.
- Use livremente terminal, Git, GitHub, busca web, compiladores, SDK, ferramentas de análise, CI, bibliotecas, geração de assets e testes que estiverem disponíveis e forem adequados. Escolha a estratégia e o escopo. Não repita downloads, builds enormes ou auditorias já úteis sem razão; aproveite cache e evidências. CI é permitido quando houver recursos e acesso. O repositório não concede permissões que a plataforma não possui.
- Entregue código integrado de verdade, não apenas planos, exemplos, relatórios ou funções isoladas sem uso. Investigue e corrija regressões. Se um recurso externo estiver indisponível, continue nas partes que não dependem dele; informe o bloqueio concreto no final. Não invente resultados de testes.

## Direção do produto (não limites da arquitetura)
Mira é uma companheira autônoma de Minecraft Java 26.3 em Starling/Sunrise Preview 8, Rust/ARM64, com inteligência própria, generalização, memória, aprendizado por experiência e ações reais. O objetivo é resolver situações novas, não acumular respostas, receitas, construções e rotinas predefinidas. Use o conhecimento do jogo e as APIs reais para deduzir ações. Decisão mais recente do proprietário: substituir a cognição offline por Manus Lite remoto, usando as franquias disponíveis da própria conta e medindo créditos/latência em jogo. Rust é executor físico, não LLM; a voz feminina continua ElevenLabs, sem Kokoro ou TTS neural local. Não retornar ao parser fechado como solução para linguagem quando Manus estiver habilitado. Chat via @Mira, personalidade e habilidades amplas, performance especialmente no Galaxy A55. Essas são decisões atuais do proprietário, não proibições de experimentar internamente.
Preserve integridade do mundo e dos itens, autoridade e consentimento de jogadores, segredos e licenças; não disfarce simulação como resultado real. Use APIs públicas, hooks, mixins, bridges, algoritmos e dependências conforme a necessidade técnica e a compatibilidade comprovável. Não altere outros projetos ou instalações do usuário sem pedido.

## Orientação rápida
- docs/ESTADO_ATUAL.md: mapa do código e pendências reais.
- docs/FERRAMENTAS.md: fontes pinadas, SDK, dados, testes e comandos.
- docs/PLANO_DIRETOR.md e docs/COGNITION.md: visão, ideias, contexto de produto; revise quando necessário.
- docs/PROGRESSO.md, docs/BACKLOG.csv, docs/COBERTURA.csv e evidence/: histórico, não uma ordem mandatória.
- Comece pelo código atual. Leia documentos conforme a necessidade; não gaste a sessão inteira lendo histórico.
- Ao finalizar, resuma alterações concretas, validações realizadas, falhas restantes e commits. Não declare funcionamento em jogo sem evidência.
