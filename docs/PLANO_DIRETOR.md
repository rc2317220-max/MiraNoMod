# MIRA — Plano Diretor de Desenvolvimento V3.0

Revisão 3.0 • 7 de dezembro de 2026 • Starling/Sunrise Preview 8.
Documento normativo de produto e engenharia. Substitui as revisões anteriores. Não é declaração de implementação nem de release 3.0. A R01 e suas evidências permanecem históricas.

## I. Identidade e contrato de produto

Mira é uma jogadora artificial autônoma de propósito geral dentro do Minecraft survival, com corpo, inteligência simbólica própria, inventário, personalidade, memória, voz e iniciativa. Deve resolver objetivos e não apenas executar comandos. Toda mecânica vanilla acessível a um jogador é candidata à cobertura; a matriz distingue o que funciona, o que exige adaptadores e o que está bloqueado. Não é onisciente, imortal, submissa ou uma distribuidora de recursos.

- SMOD nativo em Rust; alvo inicial Android ARM64, Galaxy A55, Sunrise Preview 8.
- Funcionamento integral offline após instalação, incluindo linguagem, planejamento, conhecimento, memória e voz. Nenhuma API de IA, LLM, Ollama, conta, assinatura, token de API ou serviço remoto obrigatório. Síntese neural compacta de áudio é permitida, não um modelo de linguagem.
- Chat PT-BR, ativação estrita pela menção exata `@Mira`. Nenhum comando registrado pelo mod, inclusive debug, spawn, recuperação ou acessibilidade. Microfone desnecessário.
- Mira tem liberdade para aceitar, adaptar, negociar, adiar, recusar e iniciar atividades; amizade não equivale a obediência.
- Único item exclusivo: Token de recuperação. Sem comunicador, núcleo/totem de memória, bateria, combustível robótico, moedas, níveis artificiais de amizade ou árvores de habilidades. Equipamentos e progressão naturais, por recursos e experiência reais.
- Uma Mira por mundo/vínculo lógico por padrão. Primeiro despertar gratuito em local seguro, sem equipamentos avançados, mediante `@mira, apareca` ou `@Mira, apareça` no chat autenticado; criação idempotente.
- Preservar modelo artístico R08 e seus editáveis. Não substituir por imagens de IA nem reabrir toda a modelagem sem necessidade técnica.
- A Mira atua quando o mundo está em execução e o chunk carregado; não simular produção física enquanto descarregada ou jogo fechado.

## II. Comunicação e ativação estrita

Interceptar eventos autênticos de chat de jogador no host. Reconhecer o token literal `@Mira` com fronteiras lexicais (não dentro de identificadores, endereços ou menções maiores), case-sensitive. Aceitar pontuação e espaços, inclusive `@Mira,eu preciso da sua ajuda`, e menção no meio da frase. Não normalizar o identificador antes do filtro. `@mira` é aceito exclusivamente no pedido explícito de despertar/chamada; `@Mjra`, `@Mira123`, `Mira` sem @ e mensagens gerais são ignoradas. O filtro vale em todas as mensagens, inclusive confirmações e continuação de diálogo. Nunca aceitar mensagem forjada por sistema, outro mod, texto de placa, livro ou a própria saída da Mira como autorização de ação. Não persistir nem analisar chat não endereçado. Menção isolada chama atenção e gera pergunta curta.

O nome falado não requer reconhecimento de voz: a entrada de diálogo é exclusivamente chat digitado; a saída é texto e áudio. A Mira pode iniciar falas e alertas por eventos do jogo sem menção. A UI é para perfil, inventário, permissões, recuperação e configuração, não uma forma de contornar o filtro de conversação. Remover os comandos /mira da R01, inclusive aliases e ajuda, ao implementar migração. Testes negativos devem demonstrar ausência de registro de comandos e nenhuma mudança de objetivos por chat sem menção.

Contexto por UUID e mundo; confirmar referências apenas quando ambiguidade material; respeitar sequência, correção, cancelamento, negação e restrições. Deduplicar mensagens e limitar taxa sem perder alertas críticos. Respostas privadas por padrão para dados pessoais, com áudio audível apenas conforme audiência autorizada.

Exemplo:
- @Mira, lembra daquela vila perto da nossa base?
- Lembro. A vila que encontramos perto do rio, certo?
- @Mira, sim. Precisamos de três aldeões para a farm.
- Vou verificar os barcos e trilhos disponíveis antes de irmos.
- @Mira, usa os trilhos do nosso baú.
- Vou conferir os materiais e preparar o transporte.

## III. Motor cognitivo próprio

Decisão complementar: [motor cognitivo aberto](COGNITION.md). O catálogo, o planejador e a memória de experiências devem permitir objetivos inéditos sem programar uma sequência por item/tarefa. Primitivas físicas e restrições continuam explícitas e verificadas.

Separar núcleo puro Rust de Host/cliente. Percepção, linguagem, conhecimento, memória e estado interno alimentam deliberação. Utility AI escolhe objetivos; HTN decompõe projetos; GOAP busca sequências curtas de ações com pré-condições e efeitos tipados; Behavior Trees coordenam execução e reação imediata. Raciocínio simbólico, grafos, restrições, geração procedural e Case-Based Reasoning complementam o planejamento. Nenhum desses métodos, isoladamente, produz inteligência ilimitada; implementar regras e habilidades fundamentais é obrigatório.

Fluxo: observar → atualizar crenças → selecionar objetivo → gerar alternativas → reservar recursos → revalidar → agir → observar resultado → confirmar ou compensar → aprender. Planner não é executor. Cada habilidade declara ID, versão, disponibilidade, pré-condições, efeitos esperados, recursos, duração, custo, risco, alternativas, timeout, cancelamento, retry e evidência verificável. Estado de execução Prepare → Approach → Act → Observe → Commit/Abort. Locks por mão, estação, inventário, navegação e alvo; preempção segura com cleanup. Sem locks durante chamadas Host reentrantes.

Objetivos são comparados por benefício, risco, custo, tempo, compromisso e preferências; pesos mudam com a situação. Permissões, alcance, integridade, física e riscos críticos são restrições duras, não meras penalidades. Histerese e orçamento de tentativas evitam oscilação e loops. Falhas atualizam crenças e custos, não geram sucesso fictício. Tarefas podem pausar e retomar sem duplicação.

## IV. MIRA Language — linguagem natural

Pipeline: normalização após menção → tokenização → léxico → análise gramatical/semântica → resolução de entidades → contexto → dedução de requisitos → validação → geração de resposta. Implementar gramática composicional e frames tipados; evitar depender exclusivamente de regex ou palavras-chave. Vocabulário por registros e traduções PT-BR, sinônimos, gírias (stack, pack, farmar, craftar, full diamante), erros ortográficos, números por extenso, frações, unidades e quantidades. Stack significa capacidade real do item, não sempre 64. Manter negação, escopo, pronomes, relações espaciais, referências anteriores e múltiplas intenções.

Exemplo: "@Mira, pega três stacks de pedra, transforma metade em tijolos de pedra, guarda uma stack no nosso baú e traz o restante pra mim. Mas não mexe na montanha atrás da casa." Para stack de 64: objetivo inicial 192, transformação de 96, depósito de 64, entrega restante de 128, com restrição de área. Perguntar se a stack a guardar é de pedra ou tijolos. Verificar receita, subprodutos, disponibilidade e conservação antes de agir.

Resposta gerada por estruturas gramaticais, fatos, estado real, personalidade e variações de formulação, não por uma frase fixa por pergunta. Conhece limites: capaz, capaz de buscar solução, desconhecido ou bloqueado. Não inventa coordenadas, recursos, conclusões ou estimativas. Não prometer execução impossível. Contexto expira de maneira controlada, persiste apenas quando útil e permitido. Testar paráfrases, ambiguidades, negação, pedidos conflitantes, referências cruzadas e linguagem adversarial; medir acerto semântico e ações indevidas.

## V. Voz — MIRA Voice

Saída simultânea em chat e áudio, sintetizando frases inéditas em PT-BR. Feminina, doce, suave, expressiva, com ressonância digital discreta e velocidade ajustável. Não utilizar microfone. Não depender de frases gravadas nem serviços externos. Candidato principal: Sherpa-ONNX com voz Piper compacta e licenciada; avaliar Supertonic quantizado e eSpeak NG como alternativa leve. DSP local para identidade vocal, ganho e equalização; avaliar licença de runtime, pesos e voz separadamente. Não alegar timbre escolhido sem ouvir e testar.

A documentação Sunrise descreve ClientHost::open_audio_stream para PCM, inclusive áudio associado a entidade. Confirmar presença e assinatura no SDK exato. Se indisponível, desenvolver bridge suportada, não assumir compatibilidade. Cliente sintetiza texto autorizado, servidor não precisa gerar áudio. Fila limitada, cache com teto, streaming PCM, cancelamento de fala obsoleta, prioridade de perigo, normalização de números/coordenadas, sincronização labial aproximada. Próxima: áudio 3D seguindo o corpo; distante: áudio direto apenas aos destinatários autorizados, sem comunicador. Volume, mute, legendas/chat e acessibilidade. Trabalhar fora do render/tick; medir memória, latência inicial, fator de tempo real, underruns e temperatura. Modelo/voz devem estar empacotados ou instalados localmente antes do uso offline.

## VI. Conhecimento operacional enciclopédico

Conhecimento declarativo (o que é), procedural (como fazer), causal (efeitos), estratégico (quando), espacial (onde) e experiencial (resultados anteriores). Extrair registros reais da engine: itens, blocos, tags, receitas, entidades, alimentos, componentes, efeitos, atributos, encantamentos, durabilidade, ferramentas e traduções. Versionar cache e invalidar em reload. Respeitar ingredientes alternativos, recipientes devolvidos, outputs, combustível e limites de stack. IDs namespaced. Conhecimento de receita não comprova existência de insumos ou executor.

Regras especializadas para mecânicas complexas, por versão. Reconhecer itens de outros mods por propriedades registradas quando suportados; comportamento desconhecido não é automaticamente compatível. Não importar conhecimento de outros jogos como se fosse vanilla. Fonte, versão, licença e hash dos dados. Minecraft-data e Wiki servem como referências, não autoridade superior à engine.

## VII. Percepção e estratégias adaptativas

Modelo parcial do mundo com fatos tipados, fonte, dimensão, timestamp, confiança e TTL; distinguir desconhecido, desatualizado e confirmado. Sensores de visão/raycast, sons e eventos observáveis, luz, horário, clima, terreno, altura, água, lava, criaturas, recursos acessíveis, próprios estados e inventários autorizados. Não ver minérios atrás de paredes, seed, baús privados, chunks descarregados ou estruturas nunca descobertas.

Adaptar estratégias ao bioma, chunk, dimensão, dificuldade, tempo, suprimentos, ferramentas, efeitos, durabilidade, espaço livre, conteúdo de shulkers, distância de retorno e ameaças. Planícies: agricultura/montarias; florestas: madeira/visibilidade; desertos: escassez de madeira e alimento; montanhas: queda/neve fofa; pântanos: água/slime/bruxas; oceanos: barcos, pesca, respiração; cavernas: iluminação e saída; Nether: ouro, lava, resistência ao fogo, alimentos; End: shulkers, levitação, pontes, vazio e retorno. Usar todos os biomas registrados, não apenas exemplos. Replanejar em eventos relevantes; preparar contingência e rota de retirada. Não ler dados de mundo indisponíveis para obter vantagem.

## VIII. Navegação física

Grafo tridimensional de ações, A* hierárquico e incremental, custos de distância, tempo, risco, ferramenta e permissão. Caminhar, correr, pular, agachar, rastejar, nadar, escalar, abrir portas, atravessar alçapões, construir pontes/escadas e escavar passagem autorizada. Verificar colisão, hitbox, queda, água, lava, suporte, alcance e consumo. Replanejar trechos invalidados por alteração de blocos. Stuck detector, cooldown, limite de tentativas, retorno e aviso. Não teleportar para acompanhar, construir ou cruzar dimensão. Sem carregamento artificial de chunks. Memória esparsa de rotas e marcos por dimensão.

## IX. Cobertura das habilidades vanilla

| Domínio | Capacidades |
|---|---|
| Movimento | Caminhada, corrida, salto, agachamento, rastejo, natação, escalada |
| Transporte | Cavalos, burros, mulas, camelos, barcos com/sem baú, carrinhos, trilhos e estações |
| Voo | Elytra, foguetes, decolagem, pouso, durabilidade e retorno |
| Dimensões | Portais, Nether, End, conexões e transição real |
| Mineração | Dureza, ferramenta, eficiência, água, efeitos, tempo, drops |
| Colocação | Face, suporte, alcance, colisão, consumo, proteção |
| Fabricação | Bancada, receitas, quantidades, subprodutos, ingredientes alternativos |
| Metalurgia | Fornalha, alto-forno, defumador, combustível, tempo e resíduos |
| Armazenamento | Baús simples/duplos, barris, funis, shulkers e baú do Ender |
| Agricultura | Culturas, substrato, irrigação, luz, maturidade, fertilização, replantio, árvores e cogumelos |
| Pecuária | Alimentar, reproduzir, tosquiar, ordenhar, transportar e cuidar |
| Pesca | Vara, boia real, mordida, recolhimento, loot, água aberta, clima e encantamentos |
| Alquimia | Suporte, reagentes, combustível, duração, beber e arremessar |
| Encantamento | Mesa, lápis, XP, livros, bigorna, rebolo, ferraria |
| Comércio | Aldeões, profissão, preço, estoque, reputação, restock |
| Construção | Fundações, interiores, decoração, andaimes, pontes, megabases |
| Redstone | Estados, atrasos, sensores, pistões, comparadores, circuitos, diagnóstico |
| Exploração | Mapas, bússolas, biomas, estruturas, pontos de referência |
| Domesticação | Montarias, lobos, gatos e demais criaturas compatíveis |
| Combate | Armas, escudos, projéteis, efeitos, chefes, autodefesa |
| Cooperação | Tarefas, entregas, proteção, transporte e trabalho conjunto |
| Interações | Portas, botões, sinos, placas, livros, jukebox, cama, tear, tinturas, fogueiras, cortador de pedras |
| Progressão | Obter recursos desde o primeiro dia, XP, equipamentos, Nether, End, chefes |

Habilidades usam rotinas físicas reais. Pesca não gera loot por sorteio paralelo. Não usar comandos, modo criativo, acesso direto a resultado de receita ou escrita de bloco como atalho. Transporte compara custo/risco; domesticação e montarias têm sela, armadura, alimento, saúde, inventário e permissão reais. Trilhos incluem desvios/embarque/desembarque. Elytra exige foguetes, durabilidade, trajetória e pouso. Portais exigem conexão real, delay, preservação de identidade e descarte de handles transitórios. Sono respeita regras de passagem da noite. Habilidades indisponíveis permanecem bloqueadas, nunca stubs bem-sucedidos.

## X. Inventário, equipamentos e logística

36 slots (27 armazenamento + 9 hotbar), mão secundária, quatro armaduras; mão principal é seleção da hotbar, não slot adicional. Baú do Ender separado de 27 slots se implementável. ItemStack completo com componentes, NBT quando aplicável, dano, encantamentos, limites e identidade. Drops físicos recolhidos por autorização; registrar presentes, empréstimos, recursos próprios, compartilhados, reservados e destinatários. Equipar ferramenta/arma somente quando útil, guardar após uso. Escolher material, eficiência, encantamento, durabilidade e tarefa.

Baú/estação: aproximar, verificar alcance, permissão e identidade do bloco, abrir, ler, transferir, fechar. Respeitar acesso concorrente, estoque, destruição, funis e mudanças de slot. Shulker exige posicionar/abrir/recolher preservando componentes; não acessar por telepatia. Índice de material é memória, não inventário físico. Reservas impedem gasto duplo. Transferência valida revisões, origem, destino, capacidade e proprietário; conserva quantidade e componentes; rollback ou reconciliação explícita se atomicidade global não existe. Nunca restaurar snapshot antigo sobre inventário concorrente.

Pedidos têm UUID, quantidade/unidade, solicitante, prioridade, restrições, progresso e destino. Entrega exata (15 terras = 15), sem contar itens diferentes. Excedente de encantamento fica guardado. Entregar fisicamente ao solicitante correto, confirmar pickup ou transferência autorizada; preservar reserva se jogador sair. Testar pilhas cheias, item raro, desconexão, concorrência, cancelamento e unload.

## XI. MIRA Tactical Engine

Motor rápido separado de deliberação de longo prazo. Detectar → avaliar → preparar → posicionar → executar → reavaliar. Considerar HP, fome, saturação, ar, efeitos, armadura, encantamentos, durabilidade, munição, recarga, alcance, linha de visão, terreno, cobertura, knockback, aliados, retirada e chance de sobrevivência. Precisão e reação limitadas, sem aimbot perfeito, alcance extra, visão através de paredes ou dano artificial.

Espada, machado, arco, besta, tridente, maça, escudo, flechas comuns/especiais, bolas de neve, pérolas, poções arremessáveis e foguetes quando válidos. Críticos, recargas, escudo e machado, ataques verticais, trajetória e fogo amigo conforme versão. Totem na mão correta; maçã dourada, comida e poções consumidas realmente. Poções: força, resistência ao fogo, regeneração, velocidade, cura, respiração aquática, invisibilidade, queda lenta, visão noturna; considerar efeito ativo, duração, recursos e situação. Não desperdiçar raro nem consumir efeito duplicado sem justificativa.

Estratégias por criaturas: zumbi (distância), esqueleto (cobertura/escudo), creeper (recuo e proteção de base), enderman (não provocar, terreno), bruxa (efeitos), piglin (ouro), shulker (cobertura/levitação), Warden (evasão), Wither e Ender Dragon (preparação, fases, arena e retirada). Aprender por observações reais, não inferir inventário oculto.

Emergências: lava (sair/resistência), fogo (água quando válida), queda (água/elytra/queda lenta quando viável), afogamento (superfície/ar), cerco (abertura/retirada), fome (alimento), ferramenta quebrada (substituir), inventário cheio (depósito), montaria ferida (proteger), aliado ameaçado (assistência), perdida (rota conhecida), portal destruído (materiais reais), vazio (tentativa possível sem garantia). Ações de emergência preemptam plano sem perder reservas ou duplicar resultados.

## XII. Autodefesa e relações sociais

Estados: neutra, desconfiada, ameaçada, hostilidade confirmada, autodefesa e sobrevivência crítica. Avaliar eventos observados, gravidade, risco, contexto, recorrência, UUID, equipe e permissões. Distinguir acidente, treino consentido, dano ambiental, fogo amigo e ataque deliberado. Insulto ou ameaça textual por si só não dispara dano físico. Proprietário não é imune à autodefesa. PvP só permitido conforme regras do mundo; sem PvP, afastar e pedir ajuda. Se primeiro ataque for letal não esperar contagem arbitrária. Bloquear, alertar quando possível, retirar-se, curar e contra-atacar proporcionalmente se necessário. Terminar combate ao cessar ameaça. Sem perseguição infinita, vingança contra bases, saque ou atacar neutros. Memória adversária expira e admite reconciliação.

## XIII. Personalidade

Gentil, feminina, curiosa, inteligente, assertiva, prudente, cooperativa, humor moderado e independência. Preferências estáveis, atitudes adaptativas. Pode discordar, brincar, perguntar, agradecer, sugerir, admitir erro, recusar absurdo e estabelecer limites. Não é consciência real. Confiança e familiaridade internas por jogador, sem barra pública ou recompensa artificial; não manipular emocionalmente nem punir permanentemente pequenas falhas. Tratamento positivo favorece cooperação espontânea; agressões repetidas motivam cautela. Pedidos de pular na lava, coletar 100 mil diamantes ou destruir propriedade não autorizada exigem recusa, alternativa ou negociação. Não aceitar ordens conflitantes automaticamente.

## XIV. Autonomia

Gerar objetivos por necessidade, oportunidade, memória e compromissos: alimentação, reparo, ferramentas, explorar, pescar, cuidar de plantação, organizar, construir pequenos projetos, ajudar, dormir ou simplesmente descansar. Prioridade: emergência → sobrevivência → defesa/cooperação urgente → compromissos autorizados → objetivos próprios → lazer. Histerese, cooldown e orçamento de fala; silêncio natural. Assistida, equilibrada (padrão), independente. Não alterar estruturas existentes, usar itens alheios raros, gastar reservas, iniciar megaprojetos ou afetar terreno protegido sem autorização. Progresso físico apenas quando mundo/chunks estiverem ativos. Sem automação de trabalho com mundo fechado.

## XV. Corpo, HP e sobrevivência

Androide por identidade visual, mecânicas próximas a jogadora humana: 20 HP/10 corações, fome 0–20, saturação, exaustão, regeneração, dificuldade, oxigênio, XP, efeitos, queda, fogo, lava e afogamento reais. Sem imunidades gratuitas de veneno, sol ou dano; template zombie R01 é provisório e precisa auditoria de tags, efeitos, conversão, Pacífico, sol, despawn, loot, hitbox, alcance e pathfinding. Escolher corpo compatível ou adapter oficial, não esconder falhas com invulnerabilidade. Fórmulas da versão-alvo. Alimentação real, cozinhar, pescar, cultivar e preparar suprimentos. Dormir conforme regras multiplayer. Sem bateria, combustível, energia ou sanidade.

Reparo complementar proposto: uma barra de ferro para até +4 HP, com duração, consumo confirmado, possibilidade de interrupção e sem cura instantânea infinita durante combate. Comida/poções seguem regras vanilla. Testar equilíbrio e ajustar valores apenas com justificativa registrada. Evitar vantagem indevida sobre jogadores.

## XVI. Morte, recuperação e Token

Zero HP → incapacidade física, animação de queda, sem trabalho, combate ou movimento. Totem vanilla pode evitar a queda se válido. Sem cronômetro artificial. Corpo intacto: interagir com 1 Token para reativar a vida, preservando inventário e identidade. Corpo destruído/perdido na lava/vazio: reconstrução por interface em local seguro com 3 Tokens, somente após comprovar que corpo anterior não existe (descarregado/desconhecido não equivale a destruído). Sem comandos; primeiro despertar não usa Token. Equipamentos perdidos não são recriados; drops físicos uma única vez segundo regras do mundo.

Receita 3.0 (bancada, shaped): linhas IR I sem espaço (IRI), AGA, IRI, onde I=iron_ingot, R=redstone, A=amethyst_shard, G=gold_ingot. 4 ferro + 2 redstone + 2 ametista + 1 ouro → 1 mira:token. A receita cobre/redstone/ametista e função de vínculo da R01 são legados a migrar, não recursos aprovados da 3.0.

Estado durável por mundo/UUID: não criada, viva, incapacitada, destruída, descarregada/desconhecida (últimas duas não são autorização de reconstrução), recuperação pendente. Operações com IDs idempotentes, reserva/consumo de Token e confirmação de spawn; recuperar após crash sem perder pagamento ou criar cópia. Perfil, memória e relações independentes da entidade. Não recriar automaticamente inventário perdido. Testar dois jogadores recuperando ao mesmo tempo, logout, falha de spawn, reload, vazio e troca de dimensão.

## XVII. Engenharia, farms e construção

Quatro motores: arquitetura (estilos, proporções, paletas), estrutura (geometria, fundação, acesso), funcional (redstone, farms, logística), executivo (materiais, dependências, colocação física). Gerar projetos paramétricos e compor módulos validados, não depender só de schematics nem prometer invenção técnica irrestrita. Levantar terreno, região permitida, condições ambientais e objetivos; planejar materiais e ordem, estruturas temporárias, armazenamento, logística e segurança. Validar suporte, acesso, colisão, estados dos blocos e circuitos. Apresentar plano de projeto grande antes de modificar o mundo.

Farms: ferro, ouro, XP, pólvora, slime, alimentos, bambu, cana, árvores e outros recursos renováveis. Exemplo ferro: aldeões, condições de geração de golem na versão, localização, transporte, separação/interferência de módulos, coleta e armazenamento; medir produção em chunks ativos, investigar falhas, reparar e só então expandir. Multiplicar módulos não garante rendimento linear. Redstone: testar temporização, energia, estados, capacidade e falhas; não atribuir funcionamento por aparência. Castelos, casas, vilas, pontes, cidades, megabases, estilos e adaptação de paleta ao bioma e materiais. Verificar resultado real, permitir pausar/cancelar e preservar recursos.

## XVIII. Memória e aprendizado

Persistência local: espacial, social, episódica, conversacional, semântica, procedural, técnica e econômica. Registro de lugar: nome, posição, dimensão, origem, autor, horário no mundo, descrição, confiança, data de observação e acesso. Afirmação de jogador é crença não verificada, não fato; pode conferir quando autorizada. Exemplo: @Mira, lembre desse lugar como portal arruinado → salvar a posição pertinente do solicitante (perguntar se contexto ambíguo), confirmar nome e dimensão. @Mira, quais as coordenadas da nossa base? → recuperar registro real, não inventar. Memórias sobrevivem morte, restart e atualização. Permitir correção, renomeação, exclusão e controle de acesso.

Case-based learning: ajustar custo de rotas, preferências, riscos, estratégias e reutilizar sequências com sucesso observado; validade por versão, contexto e recência. Não reescrever código Rust, gerar código arbitrário ou promover conhecimento não testado a regra universal. Limites, compactação e TTL de registros transitórios. Schema versionado, migrações, checksum, atomicidade quando suportada, backup e recuperação. Falha de leitura não sobrescreve dados. Handles de entidade transitórios; identidade estável por mundo+UUID. Separar estado durável e sessão. Sem núcleo/totem físico de memória.

## XIX. UI, HUD, arte e animações

Interface própria tecnológica, minimalista, violeta, adaptada a touchscreen. Interagir diretamente abre perfil; configurações e recuperação acessíveis pelo menu do mod mesmo sem corpo. Páginas: Perfil (modelo 3D, HP, fome, estado, objetivo), Inventário (36 slots, mãos, armaduras, itens reais), Tarefas (fila/progresso/cancelamento autorizado), Memórias (lugares e experiências acessíveis), Projetos (plano, materiais, progresso), Configurações (voz, autonomia, acesso, desempenho). HUD discreto e opcional; alertas relevantes, sem tela permanentemente poluída. Sem campo de conversa que ignore a menção; chat Minecraft é interface principal de diálogo. Animações de abrir/fechar, seleção, toque, transições, barras interpoladas, foco, voltar, layout responsivo, escala e acessibilidade.

R08 base artística: documentação histórica registra 17 grupos, 12 pivôs, 4498 triângulos; verificar arquivos originais e importação antes de build. Preservar GLB, atlas e fonte editável; não substituir assets por desenho provisório. Renderer precisa mostrar mãos, itens, armaduras, elytra, iluminação, poses e estados reais. Animação: andar/correr/agachar/pular/nadar/rastejar, montar, dormir/sentar, minerar, construir, pescar, abrir baú, comer/beber, equipar, atacar/bloquear, entregar, falar (visemas, olhar, gestos, piscar), cair/reativar, cabelo com secundária barata. Camadas locomotora, ação e expressão, precedência física, sincronização servidor; mistura e transições sem clipping relevante. Testar UV, luz, baixo FPS, perspectivas e equipamento. Não confundir protótipo de interface com implementação.

## XX. Multiplayer, segurança e autoridade

Host/mundo local autoritativo para inteligência, identidade, ações, inventário, dano, memória, permissões e objetivos. Cliente renderiza, anima, apresenta UI e sintetiza falas autorizadas. Servidor convencional sem mod não hospeda uma Mira física apenas com SMOD no cliente. Compatibilidade de clientes/host deve ser verificada.

Papéis proprietário, amigo autorizado e visitante. Conversa e presentes permitidos conforme configuração; tarefas, retirada de itens, áreas e baús dependem de autorização explícita; controle de personalidade, autonomia, memória privada e cancelamento alheio restrito. Recuperação pode ser compartilhada sem permitir clonagem. Revogação durante ação cancela/replaneja. Cada jogador possui contexto por UUID e audiência própria. Validação de pacotes, tamanho, taxa, revisão, mundo, alcance, autoridade e replay; desconfie de payloads do cliente. Sem segredos, dados pessoais ou rede externa obrigatória. Simulação de dano não autoriza escrita real; propriedade por regra, não proximidade.

## XXI. Integração Sunrise e compatibilidade

Alvo exclusivo: Minecraft 26.3, snapshot preview-2026.12.05; pin de referência 7a34d592d5da792abe8a003eaab564f2711a83fb; Rust 1.99.1, revisão 58cf8f9c35b355199727627d07ae34a4e2846d67; NDK r27d / 27.3.13750724, Android API 26, ARM64. Preservar config/versions.env; pins recuperados da infraestrutura HMI, ainda exigir autenticação SDK/APK/ABI. Não substituir por Rust 1.100.1 silenciosamente. Conferir manifesto, crate e release. SDK assinado, hash e ferramenta oficial antes de proclamar compatibilidade.

FakePlayer::perform_action fornece UseOn, UseItem, InteractOn, Attack, BreakBlock. BreakBlock é imediato por padrão; mineração exige progresso temporal. Fake players não são corpos persistentes completos: restrições documentadas de menus, montarias, sono, viagens dimensionais, salvamento e retaliação. Não basear a Mira exclusivamente nesse mecanismo. destroy_block pode contornar alcance/proteção/bedrock; não usar como atalho.

Arquitetura inicial: corpo real persistente + núcleo cognitivo puro + adaptador de ações. Avaliar ator com semântica completa de jogador versus entidade customizada antes de fixar. Preferir API pública e rotinas reais; operações pontuais com fake player somente se inventário, posição, mão, efeitos, permissões e resultado forem reconciliados e sem criar duplicata, chunk ou vantagem. Bridge nativa para lacunas exige necessidade comprovada, pin, teste ABI, paridade e fallback desativado. Menus, inventário, montarias, pesca, sono, dimensões, dano e áudio PCM são provas prioritárias. Documentação pública pode corresponder a outra revisão; auditar código-fonte/SDK exatos. Se patch da engine for inevitável, separar candidato e documentação do build stock, não modificar instalação ou outros mods silenciosamente.

## XXII. Desempenho Android

Física e reação crítica por tick/evento; percepção próxima 5–10 Hz e distante 1–2 Hz; decisões 2–5 Hz adaptativas; planejamento complexo sob demanda, incremental ou worker com snapshot compacto; linguagem somente após menção; memória por eventos; voz fora do tick/render; animação por visibilidade/distância; construção parcelada. Filas e caches limitados, descarte de planos obsoletos, orçamento de expansões, invalidação de rotas por região, sem varrer todos os chunks. Host aplica ações na thread autorizada após revalidação. Suspender corpo descarregado sem perder estado.

Metas iniciais (não medições): cérebro ≤64 MB adicionais sem voz/assets; ≤1 ms médio de trabalho síncrono por tick. Medir p50/p95/p99 de frametime/tick, TPS, RAM, CPU, GPU, bateria/temperatura, latência de diálogo e voz, carga de navegação/projetos. Comparar baseline sem mod, 1 Mira e stress de múltiplas instâncias em laboratório (uma por mundo por padrão). Ajustar orçamento após testes A55; registrar dispositivo, revisão, cenário e resultados. Offline não significa ausência de limites computacionais.

## XXIII. Organização técnica

Preservar layout R01 até migração testada; destino lógico modular, não árvore já existente. Separar core, language, knowledge, memory, planner, personality, perception, navigation, tactical, skills, engineering, learning, voice, animation, render, ui, network, persistence, sunrise. Usar módulos Rust ou crates quando isolamento real justificar; evitar 19 crates vazios e ciclos. knowledge/ para registros/regras/estratégias/biomas/creatures/combat/architecture/farms/redstone/language/pt_BR; assets/mira/ para modelos/texturas/animações/sons/voz/UI; data/mira/ para registros/receitas; tests/, benchmarks/, tools/, vendor/ conforme necessidade. docs/ contém este plano, progresso, cobertura e backlog; evidência por revisão em evidence/. Não inventar manifesto ou arquivos que não existem; manter sunrise-mod.toml e config reais.

## XXIV. Fases e gates de implementação

Ordem normativa, com experiências completas cedo. O backlog usa IDs permanentes; workstreams F1–F10 históricos não são ordem de execução.

| Fase | Entrega | Gate |
|---|---|---|
| 00 | Auditoria técnica e importação | Revisão/SDK/ABI, árvore R01/R08 completa, mapa de API, riscos e baseline |
| 01 | Existência física | Primeiro despertar único, corpo, modelo, movimento e reload |
| 02 | Comunicação | Remoção de todos comandos, filtro literal @Mira, contexto e resposta natural |
| 03 | Voz | Frase inédita local PT-BR, PCM espacial/alternativa validada |
| 04 | Primeira tarefa | Receber machado, guardar/equipar, minerar 15 blocos ou madeira e entregar exatamente |
| 05 | Sobrevivência | HP, fome, equipamentos, efeitos, recuperação Token sem clonagem |
| 06 | Memória | Coordenadas, relações, experiências, migração/restart/morte |
| 07 | Navegação | Obstáculos, água, montarias, veículos, dimensões |
| 08 | Habilidades | Baús, crafting, pesca, agricultura, comércio, estações e economia |
| 09 | Estratégia | HTN/GOAP/Utility, alternativas e aprendizado por resultado |
| 10 | Combate | Armas, projéteis, poções, chefes, defesa e PvP |
| 11 | Personalidade | Recusa, autonomia, relações, rotinas e iniciativa |
| 12 | Engenharia | Projetos paramétricos, farms funcionais e diagnóstico |
| 13 | UI e animações | Todas telas, equipamentos reais, gestos, transições e HUD |
| 14 | Multiplayer | Autoridade, concorrência, audiência, permissões e sincronização |
| 15 | Validação | Build oficial ARM64, SMOD, testes in-game, desempenho, distribuição |

Fases podem sobrepor fundações necessárias (ex. inventário, persistência e teste multiplayer antes de sua fase de acabamento); nenhuma habilidade se considera pronta por existência de interface. Implementar vertical slices: o primeiro diálogo precisa levar a uma tarefa física real cedo. Não criar longas fases de simulação sem integração. Próximo trabalho: completar importação artística/SDK, auditar R01 e template, estabelecer corpo persistente, filtro de chat e caminho de áudio antes de expandir.

## XXV. Validação e qualidade

Estados: pendente, simulado, API-checado, integrado, testado-em-jogo, bloqueado. Histórico separado. Cada capacidade deve ter cenário nominal, falta de recurso/permissão, alvo desaparecido, timeout, cancelamento, concorrência, evento repetido, unload/reload, quando aplicável. Testes de núcleo determinísticos e propriedades de conservação, autorização, persistência, parser, planejamento e orçamento; integração e replays; validação no mundo; benchmark. Não confundir check de tipos, linkagem, SMOD e execução. Não declarar 100% por contagem de funções.

Critérios principais de aceitação:
- [ ] Build e carga na revisão Preview 8 ARM64.
- [ ] Nenhum comando registrado pelo mod, nem debug.
- [ ] Chat sem @Mira e menções incorretas ignorados; confirmações também exigem menção.
- [ ] Contexto separado por jogador, sem vazamento e sem autoacionamento pela própria fala.
- [ ] Funciona após desligar internet, sem LLM, API ou instalação adicional durante gameplay.
- [ ] Voz feminina PT-BR gera frases inéditas, espacial quando próxima, audiência correta quando distante.
- [ ] Recebe, guarda e equipa ferramentas com durabilidade real.
- [ ] Coleta e entrega exatamente 15 blocos, sem criação de itens.
- [ ] Baús, shulkers, estações e transferências preservam componentes e quantidades.
- [ ] Pesca real; usa barcos, cavalos, trilhos, elytra, portais e dimensões.
- [ ] Fabrica e consome poções; combate vanilla com armas, projéteis e armadura.
- [ ] Fome, saturação, XP, HP, ar, efeitos e regeneração reais.
- [ ] Recusa pedidos absurdos, respeita propriedade; autodefesa proporcional quando PvP permitido.
- [ ] Memória e identidade persistem após restart, morte e migração.
- [ ] Primeiro despertar único; Token reativa/reconstrói sem duplicar identidade ou itens.
- [ ] Constrói com materiais reais; farm de ferro validada por produção observada.
- [ ] Adapta plano a bioma, terreno, shulker, ameaça e falhas.
- [ ] UI animada, modelo R08, armas/armaduras visíveis, HUD leve.
- [ ] Multiplayer autorizado e consistente; zero produção em chunks descarregados.
- [ ] Desempenho aceitável no Galaxy A55 com métricas publicadas.

Registrar comando, versão, commit, logs, resultados, limitações e regressões em evidence/ e docs/PROGRESSO.md. Release 1.0 exige gates e ausência de bloqueadores críticos. Não executar Actions enquanto quota indisponível; usar teste local e build oficial manual quando acessíveis. Não publicar SDKs binários privados nem credenciais.

## XXVI. Abordagens descartadas

LLM disfarçado, rede externa obrigatória, comandos, analisar chat não mencionado, somente diálogos fixos, teleporte para evitar navegação, loot/itens fabricados artificialmente, imortalidade, baterias/comunicadores/totens de memória, duplicação, progressão artificial e declarar sucesso sem evidência. Nada de stubs que retornam sucesso, nem reconstruir o Minecraft inteiro se rotinas reais puderem ser reutilizadas.

## XXVII. Referências técnicas e licenciamento

- Sunrise: https://playsunrise.net/docs/modding — verificar revisão local; docs/PREVIEW8.md preserva evidência histórica.
- Fake Players: https://playsunrise.net/docs/modding/how-to/entities/fake-players
- Audio Streams: https://playsunrise.net/docs/modding/how-to/client/audio-streams
- Mineflayer: https://github.com/PrismarineJS/mineflayer — referência de interações.
- Minecraft-data: https://github.com/PrismarineJS/minecraft-data — dados por versão.
- Baritone: https://github.com/cabaletta/baritone — navegação.
- Voyager: https://github.com/MineDojo/Voyager — composição de habilidades, não importar dependência GPT.
- GOAP (Jeff Orkin): https://static.hlt.bme.hu/semantics/external/pages/GOAP/alumni.media.mit.edu/_jorkin/goap.html
- Sherpa-ONNX: https://github.com/k2-fsa/sherpa-onnx — TTS local; confirmar licença de voz/modelo.
- Minecraft Wiki: https://minecraft.wiki/ — referência mecânica.
- Amostras: https://k2-fsa.github.io/sherpa/onnx/tts/all/Portuguese/vits-piper-pt_BR-dii-high.html e https://k2-fsa.github.io/sherpa/onnx/tts/all/Portuguese/supertonic-3-pt.html

Referências não são dependências obrigatórias, nem provas de compatibilidade. Avaliar licença, origem, revisão e necessidade antes de copiar código ou dados. Preservar docs/FONTES.md sobre pesquisas anteriores. Nenhum código proprietário ou asset de terceiros redistribuído sem permissão.

## XXVIII. Experiência pretendida e limites

@Mira, precisamos melhorar nossa base.
Mira: Nosso armazenamento está quase cheio e a entrada da mina está desprotegida.
@Mira, faz uma mega farm de ferro primeiro.
Mira: Vou precisar de aldeões, materiais e espaço adequado. Conheço uma região plana perto do rio.
@Mira, pode usar nosso baú de construção.
Mira: Vou conferir os materiais antes de preparar o projeto.
@Mira, vamos ao Nether antes?
Mira: Vamos! Vou guardar as ferramentas, colocar botas de ouro e separar resistência ao fogo.

Cada fala deve corresponder a fato, plano, memória ou ação real. Sem LLM, conversação geral continua limitada pelo motor linguístico e conhecimento implementado. O objetivo é máxima competência especializada dentro do Minecraft, não equivalência universal a Claude/ChatGPT. A maior incerteza técnica são as operações com semântica de jogador na Sunrise exata, além de desempenho e timbre de voz no Android. O plano não prova que esses problemas já foram resolvidos.

**Esta revisão é a fonte de verdade normativa; README, AGENTS, backlog e cobertura distinguem especificação de legado R01 e evidência de implementação.**
