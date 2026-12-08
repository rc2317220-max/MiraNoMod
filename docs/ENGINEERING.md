# Engenharia adaptativa — primeiro recorte
Base: 4213f9ad4e52f0ec75a5d5e396db8b93ac55ad30; alvo Preview 8 (Minecraft 26.3). Pesquisa de regras Java gerais, ainda não autenticadas contra a engine do pin. Não confundir geometria candidata com farm construída.

## Raciocínio implementado
- `engineering.rs` compara caixas tridimensionais inteiras, distâncias mínima/máxima ao ponto AFK, concorrentes observados, limite vertical e custo inferior de acesso. Gera alternativas derivadas dos pontos de apoio e da cota necessária para separar uma região concorrente, não uma altura universal. Usa aritmética i128 para distância, limites de entradas e operações verificadas.
- Modelo de mobs naturais: 24/128 blocos (margem estrita), plataforma e envelope de coleta; isso não modela mob cap, heightmap, dificuldade, luz, bioma, world spawn, distância de simulação, regras por espécie ou a dinâmica de jogadores. Uma cota de terreno só pode ser fornecida se for um limite verificado da região inteira, não uma leitura local. Outras pessoas não equivalem a um fake player.
- Farm de ferro: função pura separada compara a região de tentativa em torno de cada aldeão (±8 X/Z, ±6 Y) com plataforma e volumes concorrentes. Não assume as distâncias de monstros; ainda precisa de sensores de aldeões, sono, pânico/socialização, golems, espaço, simulação e transporte. Não prova geração.
- Diagnóstico por janela de ticks ativos, eventos atribuídos, transporte, coleta e estoque; taxa por hora de simulação nominal, não inventada. Sem evidência completa não há diagnóstico de sucesso. 2400 ticks é uma janela experimental mínima, não prazo vanilla nem prova de produção zero.
- Entrada candidata no chat: @Mira, planeje uma farm de mobs / pólvora / ferro. O adaptador só procura até 9 pontos de apoio visíveis e ativos com o verificador de navegação existente (até 27 consultas), não lê cavernas ocultas. Sem observação completa, não declara isolamento ou viabilidade; apresenta hipóteses e não executa ações. Não há persistência desse rascunho nem ligação a ExecuteBuild.

## Próximos gates
1. Levantamento espacial incremental por dimensão, com volume observado e desconhecido, pontos de apoio, altura comprovada, região autorizada, jogadores reais, regras e distância de simulação.
2. Projeto composicional de plataformas, teto, iluminação, proteção anti-spawn, transporte, câmara de coleta e armazenamento; orçamento de materiais e sequência de andaimes/escadas com revalidação. Para pólvora, seleção de espécie com altura/colisão real; ferro, módulo de aldeões e superfícies concorrentes. Não usar blueprint de casa como farm.
3. Integrar blocos funcionais, água, itens, redstone, estações, aquisição de materiais e montagem ao executor com recibos reais e sem spawn forçado.
4. Instrumentação de eventos nativos e relógio de simulação: atribuir produção ao módulo, medir, diagnosticar causa, testar alternativa de reparo e medir novamente. Nenhuma ação corretiva automática sem autorização.
5. Comparar projeto de superfície, elevado, oceânico e subterrâneo em mundos descartáveis; registrar produção, custo, perda, tempo e falhas. Adicionar testes com outros jogadores, unload, mudanças de blocos, limites da versão e permissões.
6. Comparar cérebros usando mesmas observações e executores: não adotar V2 por nome. Engenharia é módulo independente; seleção cognitiva só depois de benchmark.

## Referências consultadas
- https://minecraft.wiki/w/Mob_spawning — regras naturais, condições e cap.
- https://minecraft.wiki/w/Simulation_distance — alcance de simulação distinto da distância de spawn.
- https://minecraft.wiki/w/Iron_Golem — geração por aldeão.
- https://gendesignmc.wikidot.com/wiki:2026-settlement-generation-competition — adaptação ao terreno e funcionalidade.
- https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/docs/modding/src/how-to/entities/fake-players.md — fake players não participam da geração natural.
Nenhum código externo copiado; implementação Rust original.

## Evidência
13 testes unitários escritos no núcleo, mais um caso de diálogo; script inclui o módulo. Não executados nesta sessão: rustc ausente no ambiente, resolução de github.com indisponível no terminal; publicação via conector GitHub. Sem Actions, SDK autenticado, ARM64 ou mundo. A revisão base possui regressões conhecidas de IronRepair em metabolism/lib que devem ser corrigidas separadamente antes do build integral.

## R20 — evidência real candidata no adaptador
- O pin da engine declara leituras de altura real, luz de bloco/céu, dificuldade, limites e flags naturais de spawn. O adaptador passa a usar essas leituras e a borda real; em Pacífico ou bloqueio confirmado de monstros, não recomenda uma farm natural como viável.
- Pontos locais cobertos com luz de céu e bloco iguais a zero são considerados concorrência possível, não prova de spawn; nenhuma leitura de espaço oculto. Candidatos elevados podem passar à frente quando eliminam pontos escuros observados da faixa prevista. Um levantamento local nunca vira prova de cota regional.
- Ferro: visita limitada a 48 entidades em raio de 8 blocos, aldeões vivos e visíveis. Gera plataformas alternativas a partir das posições reais, compara número de regiões de geração intersectadas e superfícies concorrentes observadas. Não captura aldeões, não confirma sono, pânico, colisão de golem ou produção.
- 2 testes puros adicionais de geometria de ferro escritos; não executados. Assinaturas consultadas no fonte pinado, ainda sem check SDK: `crates/sunrise-mod-vocab/src/host/level_light.rs`, `level_dimension.rs`, `level_spawning.rs`, `level_rules.rs`, `level_entities.rs` e `world/types.rs`. A regra de distância permanece modelo Java geral não calibrado na engine. Não houve Actions.

## R21 — geração de plantação irrigada
- A cobertura de hidratação usa a geometria de até quatro blocos horizontais, inclusive diagonais, no mesmo Y ou com água um bloco acima. Pesquisa: https://minecraft.wiki/w/Farmland e https://minecraft.wiki/w/Tutorial%3ACrop_farming. Não se assume que a iluminação do céu atual garanta crescimento noturno.
- Algoritmo guloso de cobertura por fontes de água, considerando ganho líquido de células plantáveis, buracos, terraços e fonte existente (entrada futura do sensor). Limites de 256 solos, 64 fontes existentes e 16 novas. Não cria água ou solo, não ocupa célula desconhecida/protegida fornecida ao núcleo, não marca como plantável terra não coberta. Retorna posições de água, cultivo, falta de irrigação e requisitos de luz.
- Chat: @Mira, planeje uma farm de trigo/cenoura/batata/beterraba. Adaptador examina até 49 colunas visíveis no mesmo nível, terra/grama com acesso verificado, luz de bloco atual e duas fontes propostas. Água existente, terraços observados, contenção, autorização, colheita e replantio ainda não integrados. Fonte proposta não é permissão de escavar; nenhuma escrita no mundo.
- Quatro testes puros adicionais e caso de parser escritos (não executados). Total escrito do módulo: 19. Nenhum build ou Actions.
