# Motor cognitivo aberto — decisão de arquitetura
Data: 2026-12-09. Complementa as seções III, IV, VI, VII e XVIII do Plano Diretor V3.0, sem substituir o contrato offline, físico e autorizado.

## Decisão
A implementação atual tem decisões condicionais em brain.rs, gramática fechada em dialogue.rs e catálogo de nove produtos em crafting_plan.rs. Estes são executores/contratos de base, não o limite do conhecimento. Não ampliar inteligência por milhares de scripts fixos, um intent por frase ou uma receita por item.

Arquitetura híbrida: conhecimento declarativo versionado + crenças situadas + planejador sobre ações parametrizadas + aprendizagem por resultados verificados. Não depender de LLM, treino pesado ou API externa. Segurança e mecânicas físicas permanecem restrições não aprendíveis.

## Conhecimento
1. Fonte preferencial: registros e receitas efetivamente carregados no servidor via API Sunrise pinada. Confirmar enumeração, tags, ingredientes, componentes, layouts, outputs, remainder, permissões e callbacks de reload no SDK; não pressupor endpoints.
2. Fallback: ingestão somente leitura, explícita e limitada de dados locais do jogo: data/<namespace>/recipe, tags/item, tags/block, loot_table, assets/<namespace>/lang/pt_br.json; processar ordem de packs e semântica de replace apenas quando conhecidas. Não ler regiões de save, seed, baús privados, logs privados ou arquivos arbitrários. Um catálogo local de JAR não comprova o estado do servidor remoto.
3. Dados de referência (Minecraft-data, Wiki, especificação da engine) completam conhecimento declarativo; manter fonte, versão, licença e hash. Nunca executar funções de datapack ou código extraído como instrução da IA.
4. Grafo tipado de itens, categorias, ações, requisitos, estações, efeitos e alternativas. ID namespaced e geração de catálogo. Cache invalidado no reload; receita conhecida não implica executor disponível nem acesso autorizado. Condições probabilísticas de loot não são garantias.
5. Gerar objetivos de aquisição a partir do resultado desejado. Resolver dependências e alternativas sob orçamento; preservar componentes, quantidades, sobras, ferramentas e combustível. Começar com crafting real e expandir para fundição e coleta física. Eliminar enumerações fechadas progressivamente, sem substituir executores comprovados por stubs.

## Aprendizagem
Unidade de ação: verbo físico parametrizado (observar, mover, usar, quebrar, colocar, transferir, craftar) com contrato de autorização, pré-condições e verificação. Sequências novas são planos de dados, não Rust/JS gerado e executado.
- Memória semântica: fatos, fonte, versão, confiança. Episódica: contexto, tentativa, duração, custo, efeito observado. Procedural: sequência parametrizada com pré-condições e estatísticas de sucesso. Espacial: somente descobertas legítimas.
- Aprender custos e probabilidades com evidência confirmada, incluindo falhas e mudança de ambiente; resultado incerto ou cancelamento não é fracasso causal. A identidade do mundo e a revisão do catálogo isolam evidências. Aprender um plano não altera permissões.
- Curiosidade escolhe hipóteses de baixo risco, com autorização e recursos disponíveis; priorizar observação e simulação simbólica, não gastar itens alheios, provocar mobs ou alterar construções por tentativa cega.
- Inferência de efeitos e pré-condições por traces: primeiro hipóteses, depois testes controlados, nunca sobrepor regra nativa. Planos reutilizáveis só depois de verificação; reaplicar com nova checagem de contexto. Nenhum código automodificável.
- Núcleo inicial experience.rs estima sucesso suavizado e duração por estratégia/contexto. Está isolado, sem persistência, sem adapter de recibos e sem escolha de ações no runtime. Ele é um componente, não a inteligência completa.

## Linguagem
Separar interpretação de objetivo e executor: léxico obtido dos registros/traduções, entidades referenciadas, quantidades, relações e restrições; parser composicional, diálogo de esclarecimento, geração por fatos. Aprender sinônimos confirmados pelo usuário sem aprender permissões. Sem LLM, conversa aberta arbitrária não é garantida; a meta é linguagem operacional extensível.

## Gates verificáveis
A. Receitas e tags reais: adicionar um item por datapack sem alterar código Mira; descobrir e planejar sua receita, invalidar plano após reload. Não alegar suporte a receita sem executor.
B. Generalização: objetivo inédito combina primitivas sem branch específica para o objetivo; verificar efeitos e conservação.
C. Aprendizagem: estratégias inicialmente equivalentes recebem experiências distintas; ranking muda com os resultados. Reversão de desempenho após mudança de cenário, isolamento de contexto/mundo, restart e dados corrompidos.
D. Skill library: generalizar sequência bem-sucedida por parâmetros, revalidar e executar em cenário diferente, sem hardcode por tarefa.
E. Android: medir p95 de tempo do tick, RSS, cache, temperatura; limitar busca e manutenção por orçamento. Sem declarar metas cumpridas antes de benchmark real. Evitar carregar corpus completo no tick; indexação incremental fora do loop crítico.

## Referências de pesquisa (sem incorporação de código)
- Voyager, Wang et al., arXiv:2305.16291: https://arxiv.org/abs/2305.16291 — currículo autônomo, biblioteca de habilidades e feedback. Não copiar dependência GPT-4 nem geração de código.
- MineDojo: https://github.com/MineDojo/MineDojo — escala de tarefas e base de conhecimento, não um runtime leve para Android.
- Mourão et al., Learning STRIPS Operators from Noisy and Incomplete Observations: https://proceedings.mlr.press/r10/mourao12a.html — inspiração para hipóteses de transição a partir de observações incompletas.
- Sutton & Barto, Reinforcement Learning: An Introduction, cap. 8 — Dyna integra experiência, modelo e planejamento; aqui começar por atualização tabular de custos, não alegar implementação de Dyna completo.
- PrismarineJS/minecraft-data: https://github.com/PrismarineJS/minecraft-data — referência de catálogo versionado.
- Minecraft Wiki, https://minecraft.wiki/w/Recipe_(Java_Edition) e https://minecraft.wiki/w/Tag_(Java_Edition) — formatos e categorias declarativas. Validar contra a engine alvo.

## Ingestão de referência
Ver [KNOWLEDGE_PACK.md](KNOWLEDGE_PACK.md): importador local e planejador por IDs arbitrários, isolados da autoridade nativa.
