# Mapa atual de desenvolvimento (2026-12-09)
Base auditada: 64134cb84f99a434f96719bd182ae2eed1263563. Este mapa é ponto de partida, não certificação ou restrição. Leia o código vigente para confirmar cada comportamento.
| Área | Arquivos centrais | Situação / oportunidade |
|---|---|---|
| Integração Starling | src/lib.rs, body.rs, identity.rs | entidade customizada, hooks e identidade candidatos; validar ciclo de vida e APIs |
| Cognição | brain.rs, routine.rs, experience.rs, strategy.rs | decisões e experiência ainda parcialmente isoladas; integrar aprendizado, objetivos, habilidades composicionais |
| Linguagem | dialogue.rs, language.rs, craft_request.rs, materials.rs | parser contextual com legado fechado, vocabulário de crafting por dados; ampliar semântica |
| Conhecimento | knowledge.rs, slot_knowledge.rs, dynamic_craft.rs, knowledge/strategy.tsv | planejamento multietapas e alternativas; catálogo externo ainda necessário; API ativa/reload e desempenho pendentes |
| Ações e inventário | pack.rs, handover.rs, pickup.rs, mining.rs, building.rs, storage.rs, work.rs | caminhos físicos e transações candidatos; muitos materiais/ações ainda fixos |
| Percepção e navegação | perception.rs, survey.rs, spatial.rs, landmarks.rs, navigation.rs, survival.rs, defense.rs | observação e memória; ampliar cobertura e generalização |
| Engenharia | engineering.rs, engineering_host.rs, construction.rs | projetos paramétricos e hipóteses de farms; execução ampla pendente |
| Voz | voice.rs, voice_client.rs, voice_elevenlabs.rs, voice_text.rs | ElevenLabs PCM, worker, cache e prefetch; opt-in, voz/chave privadas; verificar TLS, tipo PCM, latência e engasgos |
| Visual | visual.rs, animation.rs, mesh_generated.rs, assets/, data/ | OBJ/texturas runtime presentes; melhorar animação, UI, equipamento e fidelidade |
| Testes | scripts/test-core.sh, src/*_tests.rs, tools/test_prepare_knowledge.py | evidências históricas, não resultado do HEAD; testar mudanças |
Os últimos avanços de crafting e voz não foram compilados no Android nesta sessão. Não existe evidência atual de build ARM64/SMOD funcionando. O SDK, NDK, fontes da engine e catálogos 26.3 não estão versionados; veja FERRAMENTAS.md. O arquivo de configuração ElevenLabs nunca deve conter credenciais no Git.
Prioridades sugeridas, não uma ordem: conseguir validação do código e corrigir erros; tornar dados e ações genéricos; integrar percepção/planejamento/aprendizado; melhorar voz e frametime; ampliar todas as habilidades. A autonomia técnica permite trabalhar em qualquer área e reorganizar todo o projeto.

## Sessão autônoma de 2026-12-09 (commits 791a467 → 0b8a3c0)
Evidência: `cargo check` (com e sem features) contra a fonte exata da engine pinada via `scripts/dev.sh apicheck`, e `scripts/dev.sh unit` (508 testes de host passando, 1 ignorado) com Rust 1.95, não o 1.99.1 pinado. Nada disso é teste ARM64/Sunrise em jogo.
- **Build**: o `main` não compilava contra o Preview 8 (residency, chaves NBT, `RegistryName`); corrigido. Ramos do SDK legado removidos. 3 testes errados corrigidos.
- **Linguagem**: `semantics.rs` entende chat informal (abreviações, acentos, letras repetidas, erros de digitação) só depois que a gramática exata falha. Infere apenas intenções reversíveis; negação com modal, pedidos compostos e pistas conflitantes continuam pedindo esclarecimento. Comandos com consentimento nunca são inferidos: uma digitação quase certa recebe a frase exata a digitar (`Intent::Suggest`).
- **Aprendizagem**: `experience.rs` agora tem um diário por mundo e dono (`sunrise-mod-data/mira/memory/experience.v1`) alimentado pelos resultados finais de mineração, construção e coleta. Ao iniciar uma tarefa, Mira cita o próprio histórico e avisa quando costuma falhar. Novo pedido: `@Mira, o que você aprendeu?`.
- **Autonomia**: `routine.rs` aprende por setor da bússola quais direções são alcançáveis e passa a preferir as que funcionam depois que as rejeições temporárias expiram.
- **Voz**: o ElevenLabs passou a ajustar a entrega pelo tom, enviar `previous_text` para dar continuidade, usar uma seed estável por texto e aceitar o `model-id.txt` opcional (lista permitida).
Próximos passos: validar em jogo; ligar `experience` à escolha de alvos de mineração e de estratégias; ampliar a defesa (hoje só fuga ranqueada).

## Alpha.20 — consolidação de main e Alpha.19
Integração por merge de três vias; preservadas correções do main, linguagem tolerante, diário de experiência, exploração adaptativa, aquisição genérica/receitas ativas, recursos/farms, configuração nativa e streaming ElevenLabs. Catálogo de referência V1/V2 agora em reference_knowledge.rs, catálogo de aquisição em knowledge.rs. Voz usa configuração JSON Alpha.19 (model_id opcional), 750 ms de prebuffer e contagem de underrun. Nenhum teste do merge foi executado; compilação ARM64 e integração em jogo pendentes. Os 508 testes anteriores não certificam esta revisão. Sem CI ou branches novas.

## Manus — revisão experimental posterior à Alpha.20
Cliente HTTP v2 em worker separado, conversa persistente durante a sessão do mundo, saída estruturada com nonce, consultas de estado/créditos, despacho de ações reais pelo hook de chat, coleta genérica por ID, voz ElevenLabs preservada. Sem teste de compilação ou integração in-game nesta sessão. Ver docs/MANUS_SETUP.md. A exigência histórica de cognição offline foi substituída por decisão do proprietário.

## Manus como identidade da Mira
Decisão do proprietário: o agente Manus é Mira, Rust é corpo/executor. Manual ampliado em MANUS_BRAIN.md. Cliente aceita conversa dedicada existente e registra a nova conversa privada no disco; laço de decisões com retorno de resultados e observações, configuração de perfil, encadeamento e cancelamento. Sem build ou validação de conta/API nesta sessão; capacidades físicas continuam limitadas. Nenhuma cobrança realizada pelo agente de desenvolvimento.

## Alpha.21 — corpo Manus
Configuração nativa integrada à tela ElevenLabs; chave colada explicitamente e mantida em arquivo local; link/ID obrigatório da conversa treinada. Protocolo compacto substitui include_str de docs (fora do SMOD). Novos sensores visuais, equipamento, operações de guardar/equipar, mover/olhar coordenadas e quebrar/colocar blocos exatos com executores existentes. Colocação limitada a tábuas de carvalho/pedregulho, sem promessa de farms completas. Empacotador de fontes criado e manifestos elevados a 0.1.0-alpha.21. Não executados neste ambiente: cargo check, testes, empacotamento e validação Android/API; terminal sem Rust e sem resolução DNS de GitHub. Não há artefato Alpha.21 gerado ainda.

## Alpha.24 — regressão de integração
Relato in-game do proprietário: Alpha.23 compila, mas diálogo antigo ainda ativo, nenhum evento na conversa Manus, coleta de terra falha e áudio interrompe. Causas no código: fallback silencioso, precedência de config do mundo, autenticação por server_max_players, execução antes de tick residente, estoque fechado, reprodução PCM antes de EOF e preempção por alertas. Novo caminho: chat endereçado -> fila de tick residente -> config_dir do servidor -> task.detail -> task.sendMessage -> confirmação explícita -> resultado estruturado -> executor -> recibos. Sem criação de outra sessão nem retorno à linguagem offline. Config nativa com salvar ambas e teste read-only. Autoridade vinculada ao dono (inclusive LAN; dedicado requer configuração explícita). Visão 360, terreno, inventário completo, guardar/entregar por ID e colocação de bloco por registro. Reflexos físicos permanecem; mineração/crafting/navegação e ações vanilla ainda não abrangem todas as mecânicas. Voz só inicia após PCM completo. Novos testes não executados; sem compilação ARM64, sem uso da conta do proprietário. Pacote fonte Alpha.24 é candidato de teste, não certificação.
