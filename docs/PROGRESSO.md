# Progresso permanente — Mira

## Fundação e documentação
- [x] Repositório oficial publicado: rc2317220-max/MiraNoMod, main.
- [x] Fontes Rust R01 e documentação inicial publicadas.
- [x] Pin de referência e infraestrutura documentados (autenticação SDK ainda pendente).
- [x] Plano Diretor V3.0 substitui versão anterior.
- [x] README, AGENTS, backlog e cobertura alinhados à especificação V3.0, sem promover pendências a concluídas.
- [ ] Completar importação remota: OBJ, atlas/texturas, GLB e editáveis R08, ferramentas e evidências ausentes.
- [ ] Autenticar SDK da revisão oficial (DNS bloqueou tentativa anterior).
- [ ] Reexecutar 19 testes históricos R01, validar build ARM64 e carregar no mundo descartável.

## Migração e próximos gates
- [ ] F00 — auditoria de template zombie, API real, identidade, inventário, chat, PCM e bridge; baseline e lista de bloqueios.
- [ ] F01 — corpo persistente e primeiro despertar gratuito por UI; sem duplicação.
- [ ] F02 — remover todos comandos do mod; filtro exato @Mira; linguagem e contexto.
- [ ] F03 — voz feminina offline e caminho PCM.
- [ ] F04 — receber ferramenta, coletar e entregar quantidade exata; inventário e transações reais.
- [ ] F05 — HP, fome, saturação, equipamentos, Token (nova receita e recuperação).
- [ ] F06 — memória longa, posições, relações e migração.
- [ ] F07–15 — navegação, habilidades, estratégia, combate, personalidade, engenharia, UI, multiplayer e validação conforme plano.

## Histórico e evidências
R01: 19 testes de núcleo registrados historicamente; não reexecutados nesta revisão. Check de API não equivale a build. Tentativa oficial SDK falhou no DNS. Sem SMOD ARM64 oficial ou teste in-game comprovado. A documentação anterior registrava importação de 65 arquivos e preservação R08 no pacote de origem; isso não prova presença integral no remoto. Preservar histórico Git e arquivos existentes.

V3.0: revisão normativa exclusivamente documental. O código legado (comandos /mira, receita antiga do Token, ausência de voz e de recuperação completa) não foi modificado. Nenhum teste novo ou implementação de gameplay declarada.

Próximo item concreto: F00 — localizar e completar arquivos R08 faltantes, conferir SDK/pin, auditar src/lib.rs e template de entidade, mapear operações reais de jogador, chat e áudio; registrar evidência antes de migrar corpo e comandos.

## Migração inicial de comunicação (candidato, sem build)
- Removido registro de todos os comandos do mod e instruções de uso legadas.
- Adicionado filtro literal case-sensitive e gramática limitada; só server_chat de jogador autenticado, resposta privada, sem leitura/persistência de chat não endereçado além do filtro, sem contexto completo.
- Corrigido modo autônomo que seguia o dono indevidamente; confirmação de tags de modo; ambiguidade de dois corpos próximos recusada.
- Receita Token shaped V3.0. Desativado vínculo/spawn legado pelo Token; recuperação e primeiro despertar UI ainda não implementados. Não consome Token. Identidades existentes preservadas.
- Confirmado no fonte do pin que server_chat existe e oferece replies privadas; geração das assinaturas e build não verificados. PCM nativo confirmado na fonte; TTS não implementado.
- Testes adicionados (10 diálogo, 1 cérebro), não executados: terminal indisponível. Nenhum gate F00/F01/F02/F03 concluído.
- Próximo item concreto: completar importação R08, autenticar SDK, rodar baseline e testes da migração, verificar corpo e UI de despertar; depois validar chat real e contexto.

## Infraestrutura de transporte e testes
- Adicionados importador R08 conservador e configuração CircleCI opt-in. Não iniciados: não há conexão CircleCI nesta sessão, nem origem HTTPS externa confirmada para o ZIP. Materialização da Biblioteca retornou caminho, mas terminal não executa; hash e bytes não inspecionados. Não atualizar gate BASE-01 antes de importação e prova.
- F03: referências de voz PT-BR e caminho PCM documentados; nenhuma voz instalada ou sintetizada.

## Continuação F00/F01 — 2026-12-07
- Validação local efetiva: 20 testes brain.rs e 10 dialogue.rs da revisão cd522189 aprovados; 11 testes novos de identity.rs aprovados. Total 41/41 testes puros, não teste in-game.
- Rust 1.99.1, revisão 58cf8f9c35b355199727627d07ae34a4e2846d67. SDK local antigo: metadata check da revisão cd522189 aprovado; codec de persistência incompatível com API do pin Preview 8. Não declarar autenticação ABI nem build ARM64.
- ZIP R08 íntegro localmente: 17 OBJ, 4498 faces, índices válidos, atlas 512x512; importação GitHub ainda pendente. Hash fixado no CI.
- Núcleo de identidade persistente: UUID proprietário/corpo, schema, leitura inválida bloqueia criação, registro existente ou vínculo legado impede duplicação. Ainda não conectado à persistência no main.
- Próximo gate: adaptar despertar ao AttachmentDescriptor/AttachmentKey do pin, validar com SDK correto e executar testes de persistência e spawn em mundo descartável. Manter F00/F01 abertos.

## Persistência do primeiro despertar
- Registro em disco por mundo implementado em identity.rs, mantendo o núcleo anterior. Reserva exclusiva antecede a criação de corpo; tentativa interrompida permanece reservada e impede repetição. Só o hook inicial de mundo novo poderá habilitar o registro.
- Execução local final: cérebro 20/20, diálogo 10/10, identidade 21/21 (11 anteriores + 10 testes de sistema de arquivos). Total 51/51. Rust 1.99.1; validação não é in-game. Integração F01 ainda precisa do adaptador de UI e spawn.

## Integração candidata F01 — primeiro despertar
- Menu de pausa Mira → Primeiro despertar; payload de um byte, servidor verifica anfitrião vivo, Overworld ativo, solo, colisões e residência. Reserva em disco exclusiva antes da transação de spawn real. Sem Token, comandos ou teleporte. Só novo mundo criado com este mod; migração de mundos existentes bloqueada.
- Identidade de UUID estável, registro não equivale a corpo vivo, falhas/abortos mantêm reserva; não apaga vínculos antigos. Corpo sem registro não recebe objetivos; limpeza runtime ao encerrar servidor. Sem recuperação automática por ausência.
- Checagem de tipos da integração local passou com hook entity_join_level legado, não com a revisão exata. Fonte remoto usa event.subject do pin. Testes puros 51/51, sem teste no mundo.
- Template zombie continua provisório. Wandering trader é candidato não morto-vivo, mas possui timer de despawn em ai_step independente do hook genérico; não trocar sem provar que spawn customizado não inicializa o timer e que as metas de invisibilidade/leite são removidas. Não modificar saves anteriores silenciosamente.
- Próximo item: validar API gerada do pin e assinatura do SDK; concluir importação remota por branch, testar primeiro despertar, persistência e template em mundo descartável. Nenhum teste in-game ou SMOD ARM64 novo.
- Verificação final de hashes dos fontes e testes 51/51 registrados em evidence/2026-12-07-f01.md. Checagem exata contra SDK local retornou E0609 (subject), explicitamente bloqueada. R08-runtime.sha256 contém os hashes dos 18 arquivos de runtime ausentes. Próximo item concreto continua sendo SDK exato e importação, depois teste in-game de despertar.

## R03 — inteligência de projetos e recursos
- Blueprint paramétrico para abrigo (5–12 blocos de lado), muro e plataforma; piso, paredes, teto, abertura de entrada e espaço interno; contagem por material. Chat literal @Mira interpreta um subconjunto de pedidos e calcula um projeto, sem alegar execução.
- Planejador de construção puro: ordem de fases, escopo mundo/dimensão fornecido pelo futuro adaptador, observação com validade, autorização, estoque, faces alcançáveis, apoio real, prioridade por distância, até três falhas confirmadas por célula, pausa em emergência, confirmação de estado e consumo. Nenhum bloco é alterado pelo módulo.
- Planejador de recursos com receitas tipadas, estações autorizadas, lotes, excedentes e alternativas: beam de 12 estados e orçamento, ciclos/overflow bloqueados. Mantém alternativas para preservar ingrediente escasso para demandas futuras. Busca não completa/globalmente ótima; catálogo real e executor pendentes.
- Testes locais da árvore R03 completa, com R02 experimental: 114/114 (brain 21, identity 21, survival 17, handover_contract 4, pending 6, dialogue/construction 32, resources 13). Checagem de metadata da árvore local com SDK recuperado: exit 0. Não equivale a autenticação do SDK Preview 8 nem execução no jogo.
- Variante do parser do main (sem transferência R02 experimental): 31/31 testes de diálogo/construção, mais 13/13 resources; hashes conferidos. Código novo incorporado preservando assinatura do hook do pin. Não houve check completo do main nesta sessão.
- R02 local não estava integralmente publicada no main. Preservar pacote integral R03 (inclui R02, R08 e logs), não substituir pela árvore remota parcial. R10 permanece meta de primeira versão jogável; nenhuma fase encerrada por contagem de testes.
- Próximo item: reconciliar fontes R02 com SDK oficial, implementar primeira operação física de colocação/mineração com verificação de inventário e recibo, conectar observação por visibilidade e aquisição de recursos aos planejadores. Depois expandir tarefas e memória, sem atalhos.

## R04 — inventário e percepção (candidato local, importação parcial)
- Árvore local completa R04: 131 testes puros aprovados com Rust 1.99.1 (21 brain, 21 identity, 17 survival, 4 handover_contract, 6 pending, 49 dialogue/construction/materials, 13 resources). Checagem metadata do SDK antigo com cfg mira_legacy_sdk_check exit 0; sensor visual novo desabilitado e join legado nesse check. Sem build oficial ou runtime.
- Transferência local de ferramenta e 1–64 tábuas de carvalho/pedregulho por ItemPlace::Equipment e PlayerSlot, snapshot de ambos slots e UUID do corpo, verificação intra e pós-transação. Consulta de estoque da mão secundária pelo planejador. Não equivale a inventário de 36 slots; handover nativo não está conectado no main.
- Main: materials.rs, handover_contract.rs, survey.rs e integração inicial de reconhecimento visual somente leitura. Variante do parser remoto testada localmente, 47/47 (incluindo construção e contrato); blobs conferidos. API ClipOutcome/CollisionContext consultada no pin Preview 8. Sem checagem do sensor nativo contra SDK oficial. Campo de visão limitado; não varre chunks nem afirma ausência de recursos.
- O pacote completo Mira_R04_mod_projeto.zip preserva as alterações experimentais R02/R04 e a arte R08. Reconciliar a árvore remota sem apagar mudanças normativas nem promover candidato a release.
- Próximo: autenticar SDK oficial e validar despertar, transferência de materiais, persistência dos equipamentos, inventário completo e primeiro executor real de colocação/mineração com recibo e conservação. FakePlayer scoped não roda dentro de transação aberta e não é salvo; não usar cópia de item como atalho.

## R05 — coleta candidata e integração da árvore Rust
- Consolidada a árvore Rust local, inclusive R02/R04 experimentais, com os hashes dos 19 arquivos de src; preservados os docs normativos e o pin Preview 8. Recursos R08 continuam no pacote local completo, importação binária remota pendente.
- work.rs: tarefa com estado, prazo, autorização, replanejamento, BFS limitado e recibo; Dig puro sem ação de quebra.

## Cobertura de testes puros (2026-12-08) — expansão de casos de borda
- Adicionados ~200 novos testes unitários puros em 21 módulos src/, totalizando ~450+ testes abrangendo:
  - dialogue.rs: menção @mira minúscula para despertar, pedidos de mineração com contagem, armazenamento com container
  - work.rs: supply com logs ausentes, budget excedendo limite, sem permissão, job step requer autorização/segurança, receipt apenas de estado issued, alternatives limite, next_step altura
  - materials.rs: search parse/recall rejeita negação
  - language.rs: fit preserva material/forma, budget inválido, number rejeita valores grandes, dimensions/draft rejeita inválidos, context batch valida todas cláusulas
  - navigation.rs: navigator bloqueia células rejeitadas, orçamento horizontal, visit rastreia células únicas
  - spatial.rs: nearest retorna None para kind desconhecido, observe rejeita dimensão/coords inválidas, reconcile_clock remove entradas futuras
  - perception.rs: walk_cell/walk_edge rejeitam casos não-ar/vertical gap
  - routine.rs: prefere células não visitadas, raio Manhattan
  - survival.rs: prefere terreno mais alto, exclui sites atrás do atacante, flags de danger
  - defense.rs: hostile_kind inclui todos hostis vanilla, exclui neutros/passivos, todas condições requeridas, cooldown previne strikes rápidos
  - alerts.rs: cooldown independente por hazard, tick negativo rejeitado, clear reseta todos
  - handover_contract.rs: tool inclui todos materiais vanilla, exclui espadas/outros, admissible requer tool válido
  - pending.rs: insert rejeita TTL zero/limite, purge remove expirados, take_matching respeita max/preserva não-matching
  - crafting_plan.rs: supply_planks requer contagem exata de logs, more rejeita zero/excesso, kit inclui três ferramentas, product_key único
  - resources.rs: plan retorna vazio para requisitos atendidos, respeita disponibilidade de estação, largura do beam, preserva stock original
  - identity.rs: transições de estado em ordem, reserve/record requerem estados corretos, initialize_new_world apenas uma vez
  - storage_contract.rs: parse rejeita negação/container errado/zero/excesso, changes respeita limites de capacidade, kind parse reconhece variantes
  - survey.rs: kind mapeia Search para Kind espacial
  - construction.rs: blueprint contagens corretas para shelter/wall/platform, parse rejeita dimensões/material inválido, snapshot rastreia faces alcançáveis
  - animation.rs: emergence atinge 1.0, gesture duration correto, code roundtrip
  - voice.rs: spoken_text extrai primeira sentença, trata interrogação/exclamação, queue purge/clear, PCM valida taxa/amostras, speech encode/decode preserva tone
- Todos testes são puros (não requerem SDK, não são testes in-game). Executados localmente com rustc 1.99.1.

## R03 — inteligência de projetos e recursos
- Blueprint paramétrico para abrigo (5–12 blocos de lado), muro e plataforma; piso, paredes, teto, abertura de entrada e espaço interno; contagem por material. Chat literal @Mira interpreta um subconjunto de pedidos e calcula um projeto, sem alegar execução.
- Planejador de construção puro: ordem de fases, escopo mundo/dimensão fornecido pelo futuro adaptador, observação com validade, autorização, estoque, faces alcançáveis, apoio real, prioridade por distância, até três falhas confirmadas por célula, pausa em emergência, confirmação de estado e consumo. Nenhum bloco é alterado pelo módulo.
- Planejador de recursos com receitas tipadas, estações autorizadas, lotes, excedentes e alternativas: beam de 12 estados e orçamento, ciclos/overflow bloqueados. Mantém alternativas para preservar ingrediente escasso para demandas futuras. Busca não completa/globalmente ótima; catálogo real e executor pendentes.
- Testes locais da árvore R03 completa, com R02 experimental: 114/114 (brain 21, identity 21, survival 17, handover_contract 4, pending 6, dialogue/construction 32, resources 13). Checagem de metadata da árvore local com SDK recuperado: exit 0. Não equivale a autenticação do SDK Preview 8 nem execução no jogo.
- Variante do parser do main (sem transferência R02 experimental): 31/31 testes de diálogo/construção, mais 13/13 resources; hashes conferidos. Código novo incorporado preservando assinatura do hook do pin. Não houve check completo do main nesta sessão.
- R02 local não estava integralmente publicada no main. Preservar pacote integral R03 (inclui R02, R08 e logs), não substituir pela árvore remota parcial. R10 permanece meta de primeira versão jogável; nenhuma fase encerrada por contagem de testes.
- Próximo item: reconciliar fontes R02 com SDK oficial, implementar primeira operação física de colocação/mineração com verificação de inventário e recibo, conectar observação por visibilidade e aquisição de recursos aos planejadores. Depois expandir tarefas e memória, sem atalhos.

## R04 — inventário e percepção (candidato local, importação parcial)
- Árvore local completa R04: 131 testes puros aprovados com Rust 1.99.1 (21 brain, 21 identity, 17 survival, 4 handover_contract, 6 pending, 49 dialogue/construction/materials, 13 resources). Checagem metadata do SDK antigo com cfg mira_legacy_sdk_check exit 0; sensor visual novo desabilitado e join legado nesse check. Sem build oficial ou runtime.
- Transferência local de ferramenta e 1–64 tábuas de carvalho/pedregulho por ItemPlace::Equipment e PlayerSlot, snapshot de ambos slots e UUID do corpo, verificação intra e pós-transação. Consulta de estoque da mão secundária pelo planejador. Não equivale a inventário de 36 slots; handover nativo não está conectado no main.
- Main: materials.rs, handover_contract.rs, survey.rs e integração inicial de reconhecimento visual somente leitura. Variante do parser remoto testada localmente, 47/47 (incluindo construção e contrato); blobs conferidos. API ClipOutcome/CollisionContext consultada no pin Preview 8. Sem checagem do sensor nativo contra SDK oficial. Campo de visão limitado; não varre chunks nem afirma ausência de recursos.
- O pacote completo Mira_R04_mod_projeto.zip preserva as alterações experimentais R02/R04 e a arte R08. Reconciliar a árvore remota sem apagar mudanças normativas nem promover candidato a release.
- Próximo: autenticar SDK oficial e validar despertar, transferência de materiais, persistência dos equipamentos, inventário completo e primeiro executor real de colocação/mineração com recibo e conservação. FakePlayer scoped não roda dentro de transação aberta e não é salvo; não usar cópia de item como atalho.

## R05 — coleta candidata e integração da árvore Rust
- Consolidada a árvore Rust local, inclusive R02/R04 experimentais, com os hashes dos 19 arquivos de src; preservados os docs normativos e o pin Preview 8. Recursos R08 continuam no pacote local completo, importação binária remota pendente.
- work.rs: tarefa com estado, prazo, autorização, replanejamento, BFS limitado e recibo; Dig puro sem ação de quebra.
- pickup.rs: coleta de pilha oferecida pelo anfitrião offline, mão secundária vazia, navegação física, transferência de pilha real e confirmação no tick posterior. Sem retry ambíguo.
- 157/157 testes puros executados localmente, 26 novos em relação à R04. Check metadata com SDK antigo/cfg mira_legacy_sdk_check exit 0; check padrão com o SDK antigo incompatível. Nenhum teste no mundo, build oficial ou SMOD.
- FakePlayer da revisão alvo depende de LAN; não contornar com alterações diretas de bloco. Mineração e colocação continuam bloqueadas. Próximo: memória de observações e navegação ampliada, autenticação SDK e executor offline verificável. Ver docs/R05_TAREFAS.md.

## R06 — memória espacial, A* e histerese
- Reimplementado relatório de histerese fornecido pelo usuário sobre R05: 4 cenários descritos + 6 novos testes. Commitment integrado ao tick, duração provisória 20 ticks; intenção retida não autoriza ação obsoleta. Amostra a cada 5 ticks, alteração de perigo antecipa navegação. Mudança de nível/tempo reinicia compromisso.
- spatial.rs: memória de até 256 observações por proprietário/save/dimensão, histórico explicitamente marcado, persistência V1 limitada a 32 KiB, proteção contra leitura inválida e escrita interrompida. survey.rs alimenta somente primeiros hits; consulta @Mira, onde você viu madeira/pedra?; I/O apenas a pedido, ainda síncrono.
- navigation.rs: A* limitado a 120 verificações por busca, alternativas, penalidades, estagnação, até 4 falhas, revalidação de waypoint. Integração na coleta horizontal; transições verticais testadas só no núcleo. Sem retomada persistente de tarefas.
- 202/202 testes puros no Rust pinado (31 brain, 21 identity, 17 survival, 4 handover_contract, 6 pending, 78 dialogue_tests, 13 resources, 15 spatial, 17 navigation), 45 novos. Metadata legado exit 0; sem autenticação SDK alvo nem teste no jogo. Nove blobs alterados/novos conferidos. Ver docs/R06_MEMORIA.md e evidence/R06_LOCAL.md.
- Próximo: ampliar linguagem/contexto, voz local licenciada, verificação do executor e SDK oficial; gates de mineração/construção física ainda bloqueados. Não avançar release artificialmente.

## R07 — linguagem contextual, adaptação de projetos e voz experimental
- Contexto autenticado por sessão/jogador, corpo e dimensão, até 32 entradas e expiração de 120 s. Rascunhos de abrigo/muro/plataforma, slots faltantes, comparações sem mutação, revisão e descarte explícitos; cardinais compostos 0–99 e transferências 1–64. Até três cláusulas de consulta, validando todas antes de agir. Filtro literal @Mira preservado; não há comandos ou LLM.
- Busca exaustiva de dimensões dentro do orçamento, preservando forma/material; 588 verificações de contagem geométrica e 1260 casos de orçamento. Estoque real limitado à mão secundária, déficit explícito, sem executor de colocação.
- Alertas privados iniciados por perigo real, cooldown independente 200 ticks por categoria. Envelope/fila de voz, worker sem bloquear mixer, PCM espacial candidato Linux opt-in, sem áudio no build padrão/Android. 12 falas inéditas geradas pelo eSpeak local, inclusive cinco respostas do planejador; timbre provisório, não final. Modelo neural não baixado por DNS; licenças ainda precisam de verificação.
- 248 testes de núcleo + 1 teste de síntese host = 249 aprovados no Rust 1.99.1 pinado (47 novos). Logs brutos e hashes em evidence/r07; WAVs no pacote integral. Metadata legado exit 0 sem voz e com voz host opt-in. Check padrão no SDK antigo ainda falha nas APIs divergentes. Sem CI automático, SDK oficial, build ARM64 ou teste in-game.
- Fontes R07 reconciliados por hash; versões 0.1.0-alpha.7. R08 visual preservada no pacote. Não fechar gates F02/F03. Próximo: executor físico offline legítimo (mineração, colocação, fabricação), inventário, SDK oficial e validação. Ver docs/R07_LINGUAGEM_VOZ.md.

## R07 — importação de recursos gráficos
- Publicados os 17 OBJ e o atlas R08 de 512×512, sem alteração de bytes; 17 descritores de modelo reconciliados com a árvore local. Os 41 arquivos runtime de assets têm manifesto Git em evidence/r07/asset-hashes.json. A arte editável Blender/GLB permanece no ZIP integral, não é necessária para carregar os OBJ. Nenhuma validação de renderização dentro do jogo ou compilação ARM64 foi realizada. SDK alvo e ações físicas continuam pendentes.

## R08 — etapa 1: acumulação física de materiais (candidato)
- Handover e coleta nativos agora admitem pilhas de materiais com item e componentes idênticos. Coleta parcial até 64, preservando o restante na entidade original. Ferramentas continuam exigindo destino vazio. Snapshot dos dois lados e confirmação de contagens exatas, sem repetição automática de escrita incerta.
- Três testes Rust novos (conservação exaustiva, limites e coleta parcial), ainda não executados: ambiente desta sessão sem rustc e DNS GitHub direto indisponível. Nenhuma promoção de versão, teste in-game ou validação do SDK.
- Próximo: confirmar inserção em pilhas ocupadas e durabilidade do recibo no SDK Preview 8; inventário persistente e executor legítimo de mineração/colocação offline continuam abertos.

## R08 — etapa 2: mochila persistente (candidato Preview 8)
- `pack.rs`: 36 slots vinculados à entidade real via AttachmentKey + AttachedItems + ITEM_STACKS. Transferência entre mão secundária e armazenamento, componentes preservados, capacidade da engine, transação e snapshot integral; confirmação em tick posterior. Sem novo item. Leitura inválida bloqueia escrita. Apenas tábuas de carvalho/pedregulho nesta revisão; não equivale ao inventário completo de jogador.
- Chat: `@Mira, guarde os materiais na mochila`, `@Mira, retire quinze pedregulhos da mochila`, `@Mira, mostre seu inventário`. Movimentações bloqueadas durante outra tarefa ou recibo pendente. Somente anfitrião em sobrevivência, mundo integrado offline. SDK legado retorna indisponibilidade explícita.
- Fonte consultada no pin: crates/sunrise-mod-vocab/src/content/attached_storage.rs e src/parts/attachment_types.rs. Dois testes de parser acrescentados, não executados. Sem validação de persistência/reload/morte, ABI ou build ARM64; não usar em mundo importante. A perda do corpo ainda não possui restituição/drop de conteúdo da mochila implementado. Próximo gate: validar morte/recuperação e integrar estoque da mochila ao executor e UI; mineração/colocação offline continuam bloqueadas pelo ator nativo.

## R08 — etapa 3: estoque de construção conectado à mochila
- Estimativa, comparação de materiais e adaptação ao orçamento real passam a consultar mão secundária e attachment de inventário em conjunto. Estoque ilegível ou movimentação pendente não é convertido em zero; resposta indica ausência de confirmação. No SDK legado, somente a mão secundária é observada. Contagem por tipo de material não autoriza colocação e não substitui validação dos componentes/estado de bloco no executor.

## R08 — etapa 4: entrega direta de materiais da mochila
- Pedido `@Mira, me entregue quinze pedregulhos da mochila` (ou `me dê 64 tábuas de carvalho da mochila`) retira a quantidade exata de uma variante compatível, inclusive de múltiplos slots, e tenta inseri-la no slot selecionado do proprietário. Mesma dimensão, sobrevivência, alcance, identidade, estoque e slot revalidados dentro da transação. Sem entrega parcial ou substituição de componentes. Recibo posterior observa a mochila e o slot real do jogador, sem repetir escrita incerta.
- Teste de parser adicional e extensão do teste de endereçamento. Não executados nesta sessão: ambiente sem rustc e DNS direto GitHub indisponível. Operações nativas ainda não compiladas nem testadas no mundo.

## R08 — etapa 5: fabricação transacional de tábuas (candidato)
- `@Mira, receba dez troncos de carvalho da minha mão` transfere troncos físicos ao armazenamento; `@Mira, fabrique 40 tábuas de carvalho` consulta o matcher real `LevelRef::recipe_for` com grade 2×2 e um tronco, valida a receita vanilla ativa, consome dez troncos reais e insere quarenta tábuas na mesma transação. Revalida receita e estoque, preserva componentes e confirma o estado em tick posterior. Apenas múltiplos de quatro entre 4 e 64; receitas alteradas, sobras ou falta de espaço são recusadas.
- Não equivale à retirada de resultado pelo menu de jogador: hooks de crafting/estatísticas/avanços e animação continuam pendentes. A API documenta que recipe_for não consome insumos; este adaptador consome explicitamente os insumos do próprio corpo, não concede a saída gratuitamente. Fontes do pin: src/item/crafting.rs, src/host/level_datapacks.rs e sunrise-gameplay/src/game/modding/native_recipes_server.rs. Teste de parser escrito, não executado. Sem compilação ou runtime confirmado.

## R08 — etapa 6: autorização imutável de insumos
- Oferta de troncos capturada no hook autenticado de chat com slot, pilha completa e UUID do corpo. Troca de mão, quantidade, componentes, corpo ou jogador entre chat e execução invalida a operação. Seleção de matéria-prima de fabricação examina todas variantes disponíveis e escolhe uma com quantidade suficiente, sem misturá-las.
- Ainda sem teste executado ou compilação ARM64; não confundir o executor transacional de uma receita com cobertura geral de fabricação. Mineração e colocação dependem de ator próprio offline; API de escrita direta ou ações atribuídas ao dono não serão usadas como atalho.

## R08 — etapa 7: fabricação de gravetos e bancadas (candidato)
- Catálogo tipado 2×2: tábuas, gravetos e bancada de trabalho. Máscaras de ingredientes, rendimento por lote e quantidade total calculados antes da escrita. A fabricação consulta a receita ativa da engine, exige ID e rendimento esperados, recusa sobras, revalida a receita e faz extração/inserção na mesma transação. Os produtos são armazenados na mochila, contabilizados separadamente e podem ser entregues diretamente ao anfitrião. O estoque de construção não é invalidado pelos novos produtos conhecidos.
- Exemplos: `@Mira, fabrique oito gravetos` consome quatro tábuas; `@Mira, fabrique uma bancada de trabalho` consome quatro tábuas; `@Mira, me entregue uma bancada de trabalho da mochila` solicita entrega. Não coloca a bancada no mundo, não usa menu vanilla e não fabrica automaticamente ferramentas 3×3.
- Dois testes de núcleo escritos e teste de endereçamento ampliado. Não executados nesta sessão: rustc ausente; nenhuma compilação ou validação in-game. Os IDs e padrões são vanilla esperados e ainda precisam de confirmação no SDK alvo. Não promover release.

## R08 — etapa 8: abastecimento direto da mochila (candidato)
- Ofertas de tábuas/pedregulho com destino explícito à mochila agora usam o mesmo snapshot imutável dos troncos, sem depender da mão secundária ou de um segundo pedido. `@Mira, receba sessenta e quatro tábuas de carvalho da minha mão na mochila`. Captura no chat, validação de UUID, slot selecionado, item/componentes, quantidade e estado real antes da transação; recibo posterior. O pedido antigo sem destino mantém a transferência à mão secundária.
- Um teste de parser e especificação escrito, não executado. Sem SDK autenticado, compilação ou teste em mundo. Não promover release.

## R08 — etapa 9: ferramentas e receitas de múltiplos ingredientes (candidato)
- Seis receitas 3×3: picareta, machado e pá de madeira/pedra. Usa bancada real visível pelo corpo, carregada e a até três blocos, revalidada antes de escrever. Consome material principal e gravetos de variantes compatíveis, valida a receita e as sobras da engine e confirma inventário em tick posterior. Entrega existente aceita produtos novos. Ferramentas permanecem na mochila até entrega; equipar ainda pendente.
- Teste de padrões, quantidades e parser escrito. Sem rustc ou SDK autenticado neste ambiente, portanto nenhuma execução ou aprovação de compilação. Não representa menu vanilla ou mineração.

## R08 — etapa 10: equipamento físico da mochila (candidato)
- `@Mira, equipe uma picareta de pedra da mochila` move uma ferramenta física à mão principal; `@Mira, guarde sua ferramenta na mochila` devolve ao attachment. Componentes e durabilidade são preservados; mão ocupada, variantes divergentes, identidade alterada, falta de espaço ou perigo impedem a operação. Recibo no tick posterior verifica a mão principal e a mochila.
- Teste de parser escrito, não executado. Sem compilação/validação no jogo. O render de equipamentos e a mineração ainda precisam de integração.

## R08 — integração do planejamento ao executor: fabricação encadeada e preparação autônoma
- `crafting_plan.rs` conecta o planejador de recursos existente ao catálogo de 9 receitas admitidas. Um pedido para fabricar N unidades produz N adicionais; os objetivos de estoque reutilizam ferramentas prontas. Lotes intermediários são limitados a 64 itens e a sequência a 24 etapas. O catálogo é uma hipótese de planejamento, não uma validação: todas as grades concretas são consultadas no matcher real antes de qualquer alteração.
- `pack.rs` pré-calcula a sequência sobre snapshots de 36 slots, consulta receitas/ingredientes/variantes/capacidade, executa tudo num único journal nativo, revalida a bancada e cada receita e verifica recibo no tick seguinte. Falha em etapa posterior não deve deixar consumo parcial (contrato transacional da engine ainda não testado). Seleção de variantes tenta até 128 combinações por etapa, mas não é busca completa entre etapas.
- `@Mira, prepare uma picareta para minerar`: tenta uma picareta de pedra, depois madeira, reutiliza uma picareta equipada, guarda uma ferramenta suportada anterior se houver espaço, fabrica dependências e equipa a nova, sem iniciar mineração. `@Mira, prepare um kit de ferramentas`: objetivo de estoque de picareta, machado e pá, preferindo pedra. Uma bancada já armazenada não substitui a estação física.
- Estoque de construção passa a contar itens relevantes sem rejeitar outros itens legíveis. Preservada menção literal e bloqueio por perigo. Testes novos de planejamento, conservação, divisão de lotes, disponibilidade de bancada, parser e integração do endereço; não executados nesta sessão (rustc ausente, DNS direto indisponível). Sem compilação SDK/ARM64 ou teste no mundo. Mineração, colocação, vida autônoma e render ainda não concluídos; não promover versão.

## R08 — executor experimental de mineração física por entidade
- Novo caminho nativo de mob: `LevelRef::destroy_block` com a Mira real como fonte de loot/evento e ferramenta física, não fake player nem jogador dono. Decisão de arquitetura: restrito ao anfitrião em mundo integrado não aberto à LAN, `mob_griefing` verdadeiro, pedido explícito de 1–16 blocos, apenas carvalho/pedra/pedregulho observados. O caminho de mob não equivale aos hooks de proteção de jogador (nem foi demonstrada a emissão de living_destroy_block); não habilitar multiplayer ou alegar compatibilidade com claims.
- Executor observa primeiros hits, escolhe alvo visível e ferramenta correta, navega horizontalmente com A* existente, revalida alcance de 3 blocos, apoio, água, perigo, dimensão, estado, borda e identidade a cada tick. Sem quebrar o chão debaixo do corpo/dono, contêineres, minérios ocultos ou bloco com gravidade reconhecida em cima. Acumula progresso por tick real, usa dureza e velocidade da ferramenta da engine (modelo de mob, não a fórmula contextual de jogador), mostra rachaduras nativas e cancela em mudança de alvo/perigo.
- Journal une quebra nativa com drops retornados, depósito em mochila e desgaste nativo do item; só confirma no tick posterior após verificar bloco, mão e inventário. Falta de espaço/loot, mudança de estado ou resultado incerto interrompem, sem retry automático. `@Mira, minere oito blocos de pedra` e `@Mira, corte dois troncos de carvalho`. Não é prova de execução in-game; rollback real, API exata e semântica de desgaste precisam de testes. Construção física não implementada nesta etapa.
- Fontes do pin estudadas: host/level_blocks.rs, host/level_block_updates.rs, host/level_rules.rs, block/block_states.rs, item/item_stack_wear.rs e native_living_destroy_block.rs. Novos testes puros de parser e progresso escritos, não executados. Rust ausente nesta sessão e DNS direto GitHub falhou. Sem release ou build ARM64.

## R08 — integração da construção física ao planejador espacial
- Protocolo natural e explícito: planejar casa/muro/plataforma, olhar para o topo do bloco de chão, `@Mira, marque o local do projeto`, conferir origem/dimensões e `@Mira, execute o projeto marcado`. Marca captura o primeiro hit no chat autenticado, vincula corpo/jogador/dimensão/projeto, expira em 120 s e é invalidada por mudanças. Rascunhos nunca executam implicitamente.
- `building.rs` conecta Blueprint/Project/Snapshot reais: inspeção limitada a 128 células por tick na área marcada (não varre chunks), recusa conflitos inclusive blocos colocados por terceiros, verifica estoque total de materiais simples, fases piso/parede/teto, apoio por raio na face, estado, borda, entidade, sobrevivência e capacidade de movimentação. Navegação A* reutilizada com transições de 1 bloco de altura e verificação de espaço. Interrompe quando não há caminho/apoio, perigo ou prazo. Não promete completar todas as geometrias.
- `pack.rs` usa `LevelRef::place_block` para carvalho/pedregulho simples com consumo exato de um item da mão secundária/mochila no mesmo journal e recibo posterior de bloco e inventário. Recusa componentes personalizados, blocos especiais e substituição de estado existente. Este caminho de entidade não roda o ciclo inteiro de BlockItem.place de jogador, nem seus hooks de permissão, som ou avanço. Restrito a mundo local não aberto à LAN e mob_griefing=true, igual à mineração. Não alegar compatibilidade com claims ou execução como jogador.
- Corrigida a verificação de identidade da mineração no adaptador de leitura (registro persistente é revalidado na abertura e escrita; leitura por tick usa UUID/identidade corrente), proteção de apoio do dono por sobreposição e tempo inválido. Testes novos de geometria, endereçamento e navegação escritos, sem execução. Compilador/SDK/ARM64 e testes in-game continuam bloqueados; versão oficial não promovida.

## R09 — defesa física reativa e verificação final de obra
- Integrado `MobRef::do_hurt_target` (API do pin, host/mobs.rs): dano, arma, hooks, encantamentos e knockback nativos. A política exige dano registrado no hook, fonte atual, criatura hostil explicitamente admitida, vida >=60%, menos de três golpes recentes, visão, alcance melee nativo e ambiente sem emergência. Intervalo mínimo de 20 ticks mesmo em tentativa recusada. Sem PvP, perseguição, caça ou alvo a partir de chat. Entidades explosivas e alvos desconhecidos são excluídos. Sem swing visual específico; se a chamada não comprovar dano, recua.
- Construção passa a verificar estado exato dos blocos próprios, inclusive após a última colocação, antes de declarar o projeto verificado. Comparações de resultados sem exigir Eq nos tipos de erro, proteção contra overflow de altura e notificação de recibo incerto ao cancelar mineração.
- Quatro testes puros da política defensiva incluídos; não executados. API nativa, dano real e ARM64 ainda não compilados/testados neste ambiente. Nenhuma promoção de release.


## R10 — preparação integrada ao trabalho físico (candidato, sem compilação)
- Mineração escolhe alvos observados antes de fabricar: usa ferramenta compatível já equipada, prioriza ferramentas reais guardadas (preserva componentes), guarda ferramenta incompatível e tenta produzir picareta de pedra/madeira com receitas e ingredientes comuns. A preparação usa o mesmo journal de fabricação, com recibo próprio do trabalho e verificação posterior de estoque e mão. Madeira pode usar mão vazia; não troca item desconhecido. Não coloca bancadas ou coleta novos insumos automaticamente.
- Construção calcula déficit integral de tábuas depois de inspecionar o projeto; converte apenas troncos comuns já possuídos em lotes legais (excedente permanece na mochila). Pré-valida todas as receitas e capacidade, usa um único journal, confirma estoque no tick posterior e refaz o levantamento. Não minera implicitamente nem consome itens com componentes especiais.
- Mineração tenta até oito alvos alternativos após mudança, perda de visão ou falha de aproximação antes de uma quebra; resultados de quebra/colocação/preparação incertos continuam terminais. Pausa por perigo sem repetir operação já emitida; retoma após condições vivas, autorização e identidade revalidadas, dentro do prazo original. Mudanças de modo/cancelamento bloqueados durante recibo pendente.
- Testes puros adicionados para ordenação de ferramentas, orçamento de alternativas e conservação em fabricação de tábuas; não executados nesta rodada, por instrução explícita de não compilar. Sem promoção de gates, nem alteração no CircleCI. API nativa/rollback e execução no mundo não comprovados.
- Próximo item: ampliar cadeia autorizada de aquisição de insumos e estações, tratamento de caminhos verticais e continuidade de trabalho; validar depois da autorização para compilar. Voz Android, consumo real, baús, outras habilidades e runtime seguem pendentes.

## R11 — objetivos compostos de construção e aquisição (candidato)
- Confirmação separada via @Mira: executar projeto marcado pode usar materiais já possuídos; a variante explícita “execute o projeto marcado e extraia os materiais que faltarem” permite adquirir o déficit, até 128 quebras por obra, em lotes de até 16, sempre dentro das regras locais. Protege todas as células levantadas do projeto e os seus apoios adjacentes; isso não comprova origem natural dos blocos fora do perímetro. Na aquisição de pedra admite somente pedra, não pedregulho já colocado.
- Planejador de suprimentos usa tábuas/pedregulhos simples realmente disponíveis, troncos comuns guardados, autorização e orçamento. Se uma fase não tem apoio observado, não solicita coleta. Cada subobjetivo usa o executor físico de mineração e recibos reais de drops compatíveis, recontagem de estoque e revalidação do terreno antes de fabricar ou colocar. Não repete operações incertas ou lotes incompletos; não reinicia mineração se o estoque mudar após a preparação ou início da obra.
- Estado/cancelamento e limpeza do projeto incluem a subtarefa, sem concorrer com outros executores; estimativas usam o filtro de componentes da colocação e não confundem cálculo do projeto inteiro com progresso. Testes puros acrescentados para autorização, orçamento, convergência de lotes, suporte e filtro de menção. Não compilados/executados, conforme instrução. Sem mudanças no CircleCI, versão de manifesto ou assets.
- Limites: carvalho/pedra observados, alcance local, bancada física existente, 128 quebras, nenhuma exploração automática de área distante, proteção de propriedade genérica ainda não implementada, sem prova de ABI/rollback/runtime. Próximo gate: navegação e aquisição de ferramentas/estações, necessidades físicas e conhecimento operacional do registro.

## R12 — percepção e navegação integradas (candidato)
- A* multiobjetivo: uma busca e um orçamento de 120 observações de arestas para até 24 posições candidatas; prioriza custo de caminho em vez de distância em linha reta, preserva waypoint aceito enquanto ainda válido e revalida cada aresta. Mineração, construção e coleta usam a mesma verificação de chão, colisão, células carregadas, visibilidade e desnível de um bloco; no SDK atual inclui borda do mundo. Não é navegação global nem garante que a engine seguirá a trajetória sem desvio.
- Mineração pode iniciar sem alvo frontal; examina a direção real e solicita até quatro mudanças de olhar com intervalo de 500 ms. Só seleciona blocos a partir dos raios reais após a espera, sem varrer blocos ocultos. A busca termina se não observar fonte adequada. Construção usa esse mesmo executor na aquisição autorizada; não amplia orçamento ou área protegida.
- Coleta aceita posições próximas da pilha em vez de exigir sua célula exata. Verificação viva de perigo antes do trabalho; confirmação da coleta e finalização de tarefa não sobrescrevem o movimento defensivo quando inseguro. Transição de aquisição para construção interrompe o deslocamento residual se seguro.
- Três testes puros novos de busca multiobjetivo, preservação de rota e orçamento compartilhado. Revisão de fonte apenas; nenhuma compilação ou execução de testes nesta rodada, nenhuma alteração em CircleCI/manifesto.

## R13 — pressão real, identidade e deslocamento defensivo
- Janela móvel de golpes (200 ticks) e dano recente (60 ticks), agregada entre fontes; dano >=35% do HP máximo em 60 ticks provoca retirada mesmo com HP atual alto. Valores provisórios; não equivalem a calibração in-game. Memória social pura deixa de acumular golpes antigos indefinidamente.
- Identidade UUID vinculada somente no tick de evento de dano; IDs de rede reutilizados não autorizam contra-ataque. Ameaça oculta impede retomar seguimento/trabalho; último ponto visto vale até 40 ticks exclusivamente para retirada, nunca para ataque. Sem PvP confirmado.
- Seguimento e fuga usam candidatos observados, A* com orçamento compartilhado, penalidades e revalidação do próximo passo, persistência de progresso, bloqueio temporário de tentativas. Não existe recuperação de natação, lava profunda ou obstáculos sem rota observável; o mob não é teleportado.
- Mineração evita caminhos que sobem acima do bloco alvo e invalidam a própria autorização de quebra.
- Validação local 2026-12-07: rustc 1.99.1, scripts/test-core.sh aprovado (core 51 + diálogo/construção 153 + recursos 13 + ...). Nenhuma compilação SDK ARM64 ou teste in-game.
- Próximo item concreto: F04/TASK-01 — primeira coleta física completa (receber ferramenta, coletar 15, entregar exatamente), com validação in-game pendente.

## R14 — logística (registro restaurado)
Baú simples/barril: inspeção, transferência real com journal e recibo bilateral, sete tipos, 1–64 unidades, sem menu visual. R14 não tem validação ARM64/in-game.
## R15 — despertar pelo chat
@Mira, apareça ou @mira, apareca substitui o botão/payload de criação. Anfitrião local vivo, Overworld, posição livre e dentro da borda. Journal exclusivo; mundo sem registro pode inicializar mediante pedido explícito se não houver vínculo legado ou corpo próximo (não prova ausência de legado descarregado). Registro existente chama corpo próximo, sem teleporte ou duplicação. Testes escritos; não executados nesta revisão.

## R16 — ciclo de vida autônomo e animação
- Modo autônomo possui ciclo de observação, exploração de destinos locais, retorno a uma referência de sessão (14 blocos Manhattan), descanso entre viagens, memória curta de locais visitados e rejeitados. Objetivos persistem até chegada ou prazo; rotas usam A* e passos confirmados. Observa recursos reais e atualiza memória espacial em intervalos de 160 ticks. Não escava, rouba ou cria itens autonomamente. Trabalho explícito, recibos, risco e modos Stay/Follow prevalecem. Estado conversacional informa atividade. Retorno do corpo já existente permitido em outras dimensões ativas; primeiro spawn continua Overworld.
- Render dos 17 grupos preservados; curvas contínuas de emergência (24 ticks de idade de entidade), respiração, balanço, cabelo, natação por estado real, marcha e dano. Usa dados LivingRenderState do SDK pinado; animação de emergência pode repetir em recarga se idade visual reiniciar; sem animação específica de ataque/uso de ferramenta (campos não publicados nessa estrutura). Testes puros escritos, sem compilação nesta revisão.

## R17 — fisiologia própria e alimentação real
- Energia persistente por corpo (attachment tipado, codec com validação, 0–20.000 unidades); esforço amostrado em blocos de 20 ticks ativos, com custo maior por deslocamento observado e perigo. Sem penalidade acumulada durante unload, sem dano fictício por fome. Baixa energia restringe exploração autônoma, mas não impede receber itens ou pedir ações.
- Pão/filé assado comuns podem ser recebidos na mochila por oferta explícita ou logística R14. Refeição autônoma em ambiente seguro, sem tarefa/recibo pendente, retira uma unidade real e incrementa energia no mesmo journal. Confirmação bilateral posterior; nada é criado ou duplicado. É metabolismo do mod, não conclusão vanilla do uso de item de um mob. Não suporta efeitos/potions ou animação específica de consumo nesta revisão.
- Regeneração própria: a cada 100 ticks, em ambiente seguro sem tarefa, com energia suficiente, debita 800 unidades antes de chamar heal nativo para até 1 HP. Não afirma ganho sem leitura; restitui energia apenas em recusa explícita com HP inalterado. Se efeito ou restituição for incerto, não repete imediatamente. Testes puros escritos; SDK/Android não compilados ou testados.

## R18 — gestos de ações, antecipação e revisão cruzada
- Canal de animação por attachment sincronizado (não persistido), lido por snapshot do renderizador. Gestos com curvas e duração para ingresso confirmado, golpe nativo aceito, mineração em progresso, colocação emitida e refeição confirmada; cache visual limitado e limpo em unload. Não inventa golpes ou uso de item. Gestos de braços/cabeça não incluem modelos dos itens na mão. Fallback procedural se a engine não publicar attachments.
- Percepção antecipada de mobs hostis visíveis até 8 blocos cujo alvo nativo é Mira (48 entidades no máximo). Retirada, não autorização de ataque. Integra perigo, esforço e pausa de recuperação. Ainda sem busca global, PvP ou proteção ativa do proprietário.
- Confirma corpo residente após commit antes de declarar despertar; sem criar cópia. Refeição incerta bloqueia novas refeições automáticas nesta sessão, retomada explícita após conferência. Atualiza contrato do chat no README/plano/F01 e inclui testes novos no script de núcleo (não executado).

## F06 — memória longa de lugares nomeados (MEM-01 / MEM-02, candidato integrado)
- `src/landmarks.rs`: registro durável por mundo/proprietário (`MIRA-PLACES-V1`), até 128 lugares (64 KiB max), checksum FNV-1a, escrita atômica (`.pending` + `.bak`), bloqueio de sobrescrita em arquivo corrompido e leitura somente-leitura do backup quando o arquivo principal falha.
- Distingue `Origin::Observed` (corpo no mesmo nível e <=10 blocos) de `Origin::PlayerClaim` (`Unverified`), mantém autor, `world_time`, `observed_at`, confiança (`Confirmed`/`Unverified`/`Stale`), descrição e controle de acesso (`Private`/`Shared`).
- Diálogo PT-BR literal `@Mira`: `lembre desse lugar como ...`, `atualize o lugar ... para cá`, `quais as coordenadas ...`, `onde fica ...`, `liste os lugares salvos`, `renomeie o lugar ... para ...`, `esqueça o lugar ...`, `torne o lugar ... privado/compartilhado`. Integrado em `src/dialogue.rs` e `src/lib.rs` (sem compilação contra SDK Preview 8 / runtime).
- Testes locais puros (`scripts/test-core.sh`): 8/8 em `landmarks` + teste de diálogo em `dialogue_tests` aprovados com `rustc 1.99.1`. Sem validação in-game ou ARM64.

## F05 / F11 — autorreparo com ferro e recusas fundamentadas (BODY-04 / SOC-05, candidato integrado)
- `src/metabolism.rs`: máquina de estado `IronRepair` para autorreparo cronometrado (60 ticks contínuos em segurança, intervalo mínimo de 200 ticks, interrupção em perigo/combate/pausa/retrocesso de relógio/HP cheio sem consumo de item).
- `src/materials.rs` e `src/pack.rs`: aceitação explícita de barras de ferro na mochila (`@Mira, receba duas barras de ferro da minha mão na mochila`), pedido `@Mira, repare-se com ferro` e extração transacional de 1 `minecraft:iron_ingot` comum antes de `heal(4.0)` no corpo vivo.
- `src/dialogue.rs` e `src/lib.rs`: recusas explícitas e contextualizadas (`Intent::Refuse`) para autolesão/lava, ataque injustificado a jogadores/aldeões, saque/destruição de propriedade e pedidos excessivos (`>=1000` diamantes), mantendo bloqueio a comandos e preservação da negação/compostos anteriores.
- Testes locais puros (`scripts/test-core.sh`): 10/10 em `metabolism`, 217/217 em `dialogue_tests`, total 444 aprovados (1 ignorado de voz host) com `rustc 1.99.1`. SDK Preview 8, ARM64 e teste in-game permanecem pendentes.
- Próximo item concreto: autenticar SDK Preview 8 para `cargo sunrise-mod check/build`, validar `server_chat`, `landmarks`, `BODY-04` e `TOKEN-02` (estado durável e recuperação idempotente com 1/3 Tokens) em mundo descartável.

## R19 — engenharia de farms: avaliação de local e diagnóstico (BUILD-02 / BUILD-04 / PLAN-02)
- Núcleo independente `src/engineering.rs`: compara alternativas próximas ao chão/elevadas, utiliza extremos tridimensionais de toda plataforma e trajeto de mobs, cota calculada para isolamento de terreno, concorrência observada, jogadores adicionais e custo inferior de acesso. Sem sensor suficiente, registra incerteza; não calcula produção hipotética como fato.
- Geometria de ferro separada por aldeão; diagnóstico de geração, transporte, coleta e armazenamento por observação atribuída e ticks ativos.
- Adaptador de consulta `@Mira, planeje uma farm de mobs/pólvora/ferro` (texto literal, sem construção); pontos de apoio visíveis limitados, nenhum acesso a cavernas ocultas. Mostra alternativas provisórias; não escreve blocos.
- 13 testes de engenharia e um teste de parser adicionados; execução pendente por ausência de rustc neste ambiente, sem SDK, Actions, ARM64 ou teste in-game. Referências, limites e próximos gates em [ENGINEERING.md](ENGINEERING.md).
- Próximo item: levantamento incremental de volumes observados e desconhecidos, incluindo evidência de concorrência, cota de terreno, permissões e regras de simulação, seguido de composição de módulos funcionais e ordem física de construção.

## R20 — sensores de engenharia no mundo (candidato)
- Consulta de farm usa limites verticais e borda do nível, flags, limite natural e dificuldade. Pontos caminháveis visíveis com luz de céu e bloco zero entram como evidência parcial de concorrência. Sem leitura de cavernas ocultas ou presunção de ausência de concorrentes.
- Ferro: seleção geométrica de plataformas por aldeões reais vivos e visíveis, até 48 entidades examinadas, não por centro de vila hipotético. Interseção de regiões não comprova capacidade de produção. Duas provas unitárias escritas; sem execução.
- Próximo item: levantamento incremental com exploração física, regras de simulação e mapa de incerteza; depois componentes funcionais e recibos. Nenhuma construção liberada, sem check SDK/ARM64.

## R21 — projeto de irrigação por geometria e terreno (FARM-01 / BUILD-02)
- Gera distribuição de água e cultivo em terreno arbitrário, inclusive buracos e terraços quando fornecidos ao núcleo, compara ganho líquido de plantas por fonte e identifica áreas sem irrigação e iluminação insuficiente/desconhecida. Não usa um esquema fixo 9x9.
- Candidato de consulta no chat para trigo/cenoura/batata/beterraba, com levantamento até 49 células locais visíveis e duas fontes hipotéticas. Não coloca água, planta ou colhe.
- 4 testes escritos, nenhum executado nesta rodada. Próximo item: levantamento persistente por exploração, módulos físicos de água, arado, plantio, coleta e validação de crescimento, incluindo regras/permissões e armazenamento.

## Correção de regressão da base — BODY-04
- A revisão 4213f9a referenciava IronRepair/RepairStep/IRON_REPAIR_HP em lib/pack, mas o módulo metabolism publicado não continha as definições. Restaurado o contrato puro com 60 ticks, cooldown de 200, interrupção por perigo, saúde cheia, rewind ou lacuna de observação; emissão Ready única por tentativa. Corrigido acesso a campo de HashMap em lib (consulta pelo corpo); reparo automático só com proprietário disponível, mensagem distingue cura de aumento de HP máximo.
- 3 testes novos escritos; sem compilação. O adaptador de débito/curagem nativa ainda exige verificação explícita de resultado da cura, restituição quando recusada e testes de recibo, sem promover BODY-04.

## Voz neural — candidato opcional
- Backend Kokoro-82M/pf_dora em Rust/Candle no worker, assets verificados por SHA-256 e sem download no jogo; ligação ao canal PCM existente. Feature desativada por padrão. Ver docs/VOICE_NEURAL.md. Sem compilação ou síntese neural comprovada.

### Voz — preparação de teste
- Branch voice-kokoro-test ativa a feature por padrão; main continua opt-in. Preparador Python verificado: 2/2 testes com fixtures sintéticas e blobs exatos. Cinco amostras eSpeak host medidas; nenhum WAV neural. Cancelamento cooperativo, prazos de prioridade, cache de falas fixas e descarregamento ocioso implementados; benchmark com latência, RTF, RSS e clipping preparado. Sem rustc, download de modelo, Cargo.lock da feature, SDK/ARM64 ou execução in-game. Não promover a F03 como concluída.

## Ensaio isolado ElevenLabs — VOICE-01/02/03 (2026-12-08)
- Candidato de renderização remota provisória com voz única, ativação local explícita, direção vocal local e PCM espacial existente. Branch de ensaio, sem alteração da meta definitiva ou cognição offline. Sem build, teste, chamada API ou áudio real nesta rodada. Ver docs/VOICE_ELEVENLABS_TEST.md e evidence/voice-elevenlabs-test.md.

- Revisão de compatibilidade ElevenLabs: Voice ID de teste preenchido, configuração Client registrada (desabilitada e chave vazia), dependências TLS alinhadas ao Cargo.lock do pin oficial. Sem compilação ou teste. Main preservada.

- Alpha.8 laboratório: corrigida recusa previsível whole-game Compile (tabela [features] raiz proibida pelo serviço oficial). Dependências não opcionais, integração única sem cfg de feature, opt-in local preservado. Sem build executado.

- Corrigidas duas chamadas de residência de entidade na branch ElevenLabs: EntityRef::residency(host), conforme teste oficial do pin. Sem alterar semântica. E0308 pendentes de diagnóstico; sem build.

## Preview 8 — correção de tipos e residência (branch ElevenLabs)
- `engineering_host.rs`: compara o texto de `RegistryName` em vez de `Option<RegistryName>` com `Option<&str>`.
- `storage.rs`: consulta as três chaves NBT via `Compound::contains_key(&JavaString)`; mantém a recusa de recipientes com loot pendente, inclusive semente.
- `pickup.rs`: usa `EntityRef::residency(host)` no recibo posterior da coleta, mantendo a exigência de pilha integralmente recolhida e entidade Gone.
- Quatro incompatibilidades E0308 identificadas por inspeção do código exato, mais uma chamada residual E0599. Rust 1.99.1 recuperado; tentativa offline de resolução do SDK interrompida por dependências ausentes (`image`, `bytemuck_derive`). Sem compilação integral, pacote ou teste ARM64. Main e branch de pacote anteriores preservadas. Ver evidence/voice-elevenlabs-test.md.

R22: catálogo de engenharia técnica, seleção ambiental por evidência e posições de cana em margem; 39 métodos, 36 objetivos novos. Integração candidata, sem build/execução; ver docs/ENGINEERING.md.

R23: layout paramétrico candidato de cana, casca de mob trap e piso de ferro; 9 testes puros aprovados em Rust 1.99.1. Sem build integrado.

R24: tela nativa Config da Mira para voz ElevenLabs, chave visualmente mascarada, limite e remoção, persistência local atômica. Configuração de voz requer reinício; tentativa posterior à alteração/remoção é bloqueada. Sem teste SDK/in-game.

R25: botão Colar chave API, memória ambiental persistente de farms, geometria XP e volume inicial para spawners. 8/8 testes puros de memória. Integração candidata.

R26: primeiro plantio unitário marcado, componentes de farm transferidos por recibo e orçamento descontado da mochila. Candidato integrado, sem build SDK ou mundo.

## Hotfix Alpha.12 — E0502 na memória de farms
- Commit 260c888: `advise_technical` guarda flags de água/spawner e bioma próprios em vez de referências ao host; consulta identidade mutável antes de obter os dados de mundo/dimensão. Preserva observações positivas e negativas, limites e orçamento de materiais. Sincronizado na branch de ensaio (98fe0f6).
- Diff e blob remoto conferidos. Diagnóstico por inspeção estática, sem linha do compilador, Rust/SDK disponível neste ambiente ou build ARM64. Nenhuma Action disparada manualmente. Próximo gate: recompilar no Preview 8 e validar tela Config e plantio/recibo em mundo descartável; depois avançar execução física dos circuitos e colheita.

## Alpha.13 — auditoria preventiva e distribuição
- Base: Preview 8, commit 7a34d592d5da792abe8a003eaab564f2711a83fb. ZIP fonte da engine verificado com SHA-256 5879690d26a67b7613a694d3b42cfd04cb542ed18e9936854a852a5180c510ec. Inventário lexical do SMOD: 47 arquivos Rust, 9874 linhas (contagem por split de nova linha), 14 módulos com chamadas que recebem host e 176 nomes de método distintos (inclui métodos internos). Comparação lexical dos nomes com declarações/forwarders da engine, não prova de tipos ou ABI.
- Assinaturas consultadas: host/keys.rs, host/config.rs, host/level_blocks.rs, host/level_collision.rs, host/level_datapacks.rs, host/mobs.rs, host/entities.rs, host/players.rs, host/player_session.rs, host/audio.rs, host/client_input.rs, host/screens.rs, host/living.rs, parts/settings.rs e hooks/entity_join_level.rs. Revisão focada em engenharia, inventário, mineração, construção, storage, coleta, render, percepções, voz e registro de Config. Sem afirmar auditoria integral de todas as assinaturas geradas.
- E0502 (260c888): observações de farm agora guardam flags próprias, sem manter ID de bloco emprestado enquanto o host é acessado mutavelmente. A correção anterior de empréstimo entrou no pacote novo.
- BODY-04 (059a4d3): a implementação da engine native_living_refs.rs::living_heal pode retornar true mesmo se o hook cancela a cura. O mod agora observa HP real, tenta devolver exatamente a barra debitada somente se HP, identidade, nível e estoque conferem, e bloqueia novas tentativas no mundo corrente em caso de cura não confirmada. Recibo posterior ainda exigido. Sem comprovação in-game ou de atomicidade entre cura nativa e journal.
- Pacote fonte Alpha.13 (b030737): 2.039.260 bytes, blob Git 7745e90c8d3d167eb216220634d836637e99b111. Verificados CRC e Git blob SHA-1 das 96 entradas do pacote, incluindo correspondência com o checkout; somente engineering_host.rs, pack.rs e os dois manifestos de versão diferem da Alpha.12. Recursos R08 preservados byte a byte. Mantido o pacote anterior para histórico; não utilizar a Alpha.12 para testar as correções.
- CI (5ec266a): job manual check_preview8 e verificador de paridade de pacote. Nenhum job disparado nesta rodada, nenhum SDK assinado, Rust ou build Android disponível no ambiente atual (DNS Git remoto falha no container). Compilar no Starling e testar mundo descartável. Próximo gate: resultado do compilador Alpha.13, aba Config/voz real, memória e recibo de plantio/ferro. Automação integral de farms ainda pendente.

## Diagnóstico confirmado no compilador oficial (2026-12-09 UTC)
- Run https://github.com/starling-client/mod-builds/actions/runs/48199327777/job/147947279022 (00:49:35 UTC): E0502 em native-mods-build/mira/src/engineering_host.rs:271:110; empréstimo imutável em 219 (b.id(host)), uso posterior na iteração de hits em 276. 52 warnings, 1 erro.
- Hash SHA-256 calculado sobre os SMODs distribuídos: Alpha.12 a3aa7e96cdee21a75648a2bc2688dee852fbafcafd7c17f3861fcc4a06ee7eb0 (corresponde exatamente ao job que falhou); Alpha.13 17dd9ed16f240ce65d70278ae37821c8d4d8e45b3820412ae6d34073dd8d08ed (job diferente). No release público do Preview 8 consultado, apenas o primeiro possui resultado de falha; nenhum resultado da Alpha.13 encontrado também na listagem de runs consultada entre 00:00 e 02:25 UTC. Isso não comprova qual arquivo foi usado na tentativa mais recente do usuário, nem compilação bem-sucedida da Alpha.13.
- A correção 260c888 elimina precisamente a referência ao host no mapa hits; a Alpha.13 publicada em b030737 contém o blob corrigido 40e536362b8c7357ae3b695a352df3dc5c606e5b. Não criar uma nova versão por conjectura: reinstalar a Alpha.13 sem duplicata Alpha.12 e obter o resultado do job correspondente. Nenhuma Action acionada; somente leitura de logs existentes.

## alpha.14 — regressão observada no jogo (08/12/2026)
- Corrigido o veto indiscriminado a mundos LAN; proprietário integrado é verificado pela API do jogo, inclusive com LAN aberta. Em dedicado, UUID explícito em world/sunrise-mod-data/mira/server-owner.txt (arquivo do administrador, UUID com ou sem hífens); não concede posse por OP ou ordem de entrada.
- Despertar explícito pode vincular um único corpo sem marcas de vínculo a até seis blocos, se não existir registro ou vínculo anterior. Corpos marcados/ambíguos e reservas pendentes continuam bloqueados. Não recria, não apaga, não transfere dono. Consulta limitada a entidades residentes no raio de 32 blocos, não comprova ausência de legado descarregado.
- Chat resolve UUID registrado no journal, não qualquer corpo com tag de dono; admissão em runtime após vínculo tardio e mensagens coerentes na interação. Perfil visual continua pendente.
- Teste unitário de parsing de UUID escrito, não executado. Sem check/build ARM64 nem teste de jogo nesta rodada; reproduzir LAN, dedicado configurado, corpo invocado sem registro, reentrada, dois corpos e visitante não autorizado.

- Continuação alpha.14: removido o seletor antigo baseado apenas em tags; captura de transferências, estoque, construção e recipientes usa o mesmo UUID registrado. Interação com uma segunda entidade informa que não é o corpo registrado. Erro de alteração de modo não é mais confundido com corpo ausente.

## Alpha.15 — auditoria de identidade, chat, voz e distribuição
- O usuário esclareceu que a recusa aconteceu em singleplayer, não LAN. A causa exata em execução não está confirmada. A checagem anterior combinava modo de jogo, vida e autorização num único erro. Adicionado reconhecimento pelo UUID do perfil de lançamento da engine além do predicado nativo por nome, confirmação alternativa de vida e diagnóstico sem credenciais. O mesmo reconhecimento serve aos executores que antes dependiam apenas do predicado por nome. Restrições de multiplayer de ações físicas permanecem explícitas.
- O caminho de voz não depende mais do predicado singleplayer; verifica identidade persistente e audiência. Busca de corpo possui fallback de UUID verificado; runtime admite corpo antes de processar diálogo. Mensagens de limitação e expiração explícitas. Cargo e manifesto sincronizados.
- A documentação atual usa alpha.N; histórico preservado. Testes de política de identidade e fila adicionados, ainda não executados. Ver docs/ALPHA15_AUDIT.md para gates; não declarar mod integralmente jogável.

## Alpha.17 — terra e voz progressiva
- Feedback in-game do usuário na Alpha.16: voz audível porém com atraso; competências físicas muito limitadas, sem coleta de terra.
- 272551b: MineKind::Dirt admite terra e grama, mão vazia/pá, raios para solo, alvos até um bloco abaixo do pé excluindo suporte do ator/jogador e exigindo ar acima. Reutiliza progressão, journal, drops reais, mochila e recibo; entrega e oferta de terra no protocolo existente. Até 16 quebras por pedido. Somente mundo integrado fechado em sobrevivência, mob_griefing ativo. Não é coleta genérica ou escavação irrestrita.
- 94c1bea: endpoint HTTP /stream ElevenLabs mantendo eleven_v3 e voz configurada. Buffer PCM mono 24 kHz, append-only, atômico, limitado a 20 s; inicia com 250 ms de áudio disponível ou clipe curto concluído; silêncio temporário em subalimentação, EOF explícito, aborta em cancelamento. Cache em RAM de texto vocal exato, máximo 12 entradas e 1 milhão de amostras. Logs de primeira amostra/PCM completo/abertura, sem chave ou texto. Não medimos a latência real. Sem WebSocket ou troca de modelo.
- Fontes: https://elevenlabs.io/docs/api-reference/text-to-speech/stream e docs/modding/src/how-to/client/audio-streams.md do pin Preview 8. Testes de núcleo escritos (terra e buffer), não executados nesta sessão (rustc indisponível). Sem build SDK, chamada API, execução de CI ou teste Android. Possíveis pausas em rede lenta. Pacote 2057368 bytes, 96 entradas CRC/Git blob verificadas, blob 0c49237f18bf2ee46a911eccf4567210adb4caea. Assets preservados.

## Alpha.18 — núcleo cognitivo por metas e conhecimento declarativo
- be28183: base TSV de 19 recursos, alias PT-BR, fonte(s), família de ferramenta, mão e escavação superficial; mesmo executor físico, validação nativa dos blocos, ferramentas e drops. Não há executor universal de todas as mecânicas nem consulta automática de todos os registros do jogo.
- bff169d: planejador quantitativo retrocede por dependências de fabricação existentes (9 produtos), reutiliza estoque, decompõe metas em coleta e fabricação. Runtime replaneja após recibo nativo confirmado, não injeta frases ou comandos; termina só ao confirmar quantidade real. Bancada existente/visível exigida para ferramentas, não instala bancada automaticamente. Limites: 64 itens por meta, 48 etapas, 128 quebras e janela de 240 s para iniciar novas etapas; lotes até 16; sobrevivência local e mob_griefing mantidos. Sem garantia de encontrar recursos.
- 9e308fc: memória de extração por mundo/dono/dimensão, custo médio por unidade útil em alvos já confirmados, ranking de distância + custo, máximo 512 registros e 128 KiB. Não aprende novas ações, receitas ou causalidade sozinho; não atribui sucesso a operação incerta. Persistência ao terminar tarefa, não preserva meta em andamento após reinício.
- 4b1dd57: transferência genérica de recursos conhecidos, harness de testes puros e interlocks de metas. Voz progressiva Alpha.17 e recursos artísticos preservados.
- Testes escritos para planejamento, conservação, catálogo, memória e transferências; não executados nesta sessão, rustc/SDK não disponíveis. Inspeção estática e conferência ZIP/CRC e Git blob das 99 entradas concluídas; compilação Android e testes in-game pendentes; nenhuma Action/CI disparada. SMOD 2087280 bytes, blob 629b9da6aa5669d516c62d6aca7637be364a6df1.

## Candidato Alpha.19 — receitas do servidor
- ce1b1a7/de7f99c: descoberta genérica de receitas de fabricação em vigor, shaped/shapeless, alternativas de ingredientes com teste nativo e alocação conservativa; execução pela transação existente e confirmação pós-tick. Metas por ID arbitrário sintaticamente válido e quantidade 1..64, sem hardcode do produto. Só receitas com resultado padrão, sem remainders e com ganho líquido positivo. Busca limitada a 16384 receitas, 64 candidatas e 4096 tentativas de alocação. Fallback de dependências antigo apenas para objetivos conhecidos. Não é catálogo universal de mecânicas nem execução garantida. Fonte: starling pin 7a34d592d5da792abe8a003eaab564f2711a83fb, crates/sunrise-mod-vocab/src/host/recipes.rs, item/crafting.rs e host/level_datapacks.rs. Testes escritos; compilação e jogo pendentes.
- Empacotamento Alpha.19: 100 entradas, 2100624 bytes, blob a6cb9b82230a87314ba0d9b9665eb39dad7fa44b; CRC e correspondência de conteúdo com checkout verificados. Nenhum build/CI iniciado.
