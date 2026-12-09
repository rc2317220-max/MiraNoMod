# MIRA — MiraNoMod

> **Direção atual: Manus Lite remoto + Rust + ElevenLabs.** Veja [configuração e teste](docs/MANUS_SETUP.md). O cliente e as ações integradas estão em revisão experimental, ainda sem SMOD validado. A antiga especificação offline abaixo é histórica quando contradiz a direção atual.

Companheira artificial autônoma para Minecraft, em Rust, destinada a Starling/Sunrise Preview 8.

**Especificação vigente: [Plano Diretor V3.0](docs/PLANO_DIRETOR.md).** O código remoto é uma migração experimental da R01 para o contrato V3.0, ainda sem SMOD validado. Os recursos OBJ e texturas runtime R08 estão versionados; fontes artísticas editáveis, SDK e catálogos completos são externos.

## Comece aqui
[Estado atual](docs/ESTADO_ATUAL.md) · [Ferramentas e fontes](docs/FERRAMENTAS.md) · [AGENTS.md](AGENTS.md) · [CLAUDE.md](CLAUDE.md). Trabalhe diretamente no projeto existente. As seções R01–R18 abaixo são histórico, não estado atual.

## Produto-alvo
- Cognição Manus Lite remota opt-in, executor físico Rust e voz ElevenLabs. O legado simbólico permanece como compatibilidade de instalações não configuradas.
- Conversa exclusivamente por chat com menção literal `@Mira`, resposta em texto e voz feminina PT-BR.
- Nenhum comando do mod. Autonomia, memória persistente, sobrevivência, inventário, navegação, combate, farms e habilidades vanilla.
- Único item novo: Token, para reativação/reconstrução. Primeiro despertar gratuito pelo chat: `@mira, apareca`. Sem comunicador ou totem de memória.

## Legado R01 e migração
- `src/brain.rs`: decisões, sobrevivência, propriedade, GOAP limitado e memória.
- `src/lib.rs`: entidade provisória, modos, navegação, retirada e candidato de hook server_chat.
- `src/dialogue.rs`: primeiro filtro literal e gramática restrita, ainda sem contexto ou tarefas compostas.
- `src/visual.rs`: renderizador R08 com animação procedural inicial.
- `assets/` e `data/`: declarações e recursos parciais.
- Registro de comandos e criação por Token removidos do código nesta migração; receita shaped V3.0 adicionada. Recuperação indisponível. Primeiro despertar gratuito pelo chat é candidato F01, ainda sem validação no mundo. Vínculos anteriores não são apagados.
- Não há reativação, TTS ou cobertura integral de habilidades comprovada. Não utilizar em mundo importante.

## Evidências e reprodução
```sh
rustc --edition=2024 --test src/brain.rs -o /tmp/mira-brain-tests
/tmp/mira-brain-tests
rustc --edition=2024 --test src/dialogue_tests.rs -o /tmp/mira-dialogue-tests
/tmp/mira-dialogue-tests
cargo sunrise-mod check
cargo sunrise-mod build
```
19 testes de núcleo históricos; não reexecutados na revisão documental 3.0. A tentativa oficial anterior parou no DNS para autenticação SDK; sem linkagem ARM64 ou teste no mundo. Ver [base técnica](docs/PREVIEW8.md). Não confundir teste de núcleo com comportamento in-game. Para build, preparar SDK e validar pin; os assets runtime estão presentes. Exportação R08 histórica usa `python tools/export_mira.py art/mira_rig.glb art/mira_emissive.png` quando fontes/ferramenta estiverem presentes; Pillow/NumPy apenas no desenvolvimento.

## Documentação e continuidade
- [Plano Diretor V3.0](docs/PLANO_DIRETOR.md) — autoridade de produto/engenharia.
- [Backlog](docs/BACKLOG.csv) — IDs estáveis e gates; ordem de fases no plano.
- [Cobertura real](docs/COBERTURA.csv) — evidência histórica e pendências.
- [Progresso](docs/PROGRESSO.md) — estado efetivo e próximo item.
- [Protocolo](AGENTS.md) — regras de implementação e comprovação.
- [Fontes](docs/FONTES.md), [Preview 8](docs/PREVIEW8.md), [pins](config/versions.env), [repositório](docs/REPOSITORIO.md).

A revisão documental V3.0 permanece normativa. A migração de comunicação posterior altera código; compilação/teste do candidato ainda pendentes.

- [CircleCI — transporte e testes manuais](docs/CIRCLECI.md)
- [Voz ElevenLabs — configuração F03](docs/VOICE.md)

- [Primeiro despertar e identidade por mundo](docs/F01_CORPO.md) — candidato experimental; não é build instalável.

## R03 — planejamento de projetos
- `src/construction.rs`: desenho paramétrico e escolha de próxima colocação a partir de fatos observados.
- `src/resources.rs`: planejamento de receitas e alocação de recursos; não fabrica itens.
- `@Mira, planeje uma casa de madeira 7x5`: calcula quantidade de blocos; não constrói no mundo nesta revisão.
- A árvore remota mantém o contrato do SDK-alvo. O pacote local R03 inclui R02 experimental ainda não reconciliada. Ver `docs/PROGRESSO.md`.
- Teste do parser: `rustc --edition=2024 --test src/dialogue_tests.rs` ou `bash scripts/test-core.sh`.

## R04 — percepção e materiais
- O main contém contratos quantitativos de materiais e candidato de sensor visual baseado no primeiro hit do raycast. `@Mira, procure madeira` / `@Mira, procure pedra` consultam apenas a direção atual e recursos visíveis, sem mineração.
- Transferência nativa e estoque da mão secundária estão na árvore local R04 completa, ainda não integrados ao main. Consulte docs/PROGRESSO.md. Nenhuma validação oficial/in-game nesta revisão.

## R05 — tarefas e fontes integradas
A árvore Rust inclui a coleta candidata de pilhas oferecidas pelo anfitrião, transferências de mão, percepção e controlador de tarefas. Sem comandos; use @Mira no chat. Consulte [R05_TAREFAS](docs/R05_TAREFAS.md). 157 testes puros locais aprovados; não é SMOD instalável. Recursos R08 binários ainda pendentes no remoto. Mineração, colocação e runtime alvo não comprovados.

## R06 — memória e estabilidade
- @Mira, onde você viu madeira? / onde você viu pedra? consultam histórico espacial; não garantem presença atual.
- Compromisso de intenção integrado ao tick, com validação de condição viva antes da ação; A* com tentativas limitadas na coleta.
- 202 testes puros locais aprovados. Sem SMOD instalável, teste no jogo ou SDK alvo autenticado. [Detalhes R06](docs/R06_MEMORIA.md).

## R07 — linguagem e voz
- Rascunhos contextuais, quantidades por extenso, adaptação ao orçamento e consultas compostas de leitura. Exemplos: "@Mira, quero construir uma casa"; "@Mira, de madeira"; "@Mira, sete por cinco"; "@Mira, adapte o projeto para 96 blocos". Planejamento, não construção física.
- 249 testes locais aprovados (248 núcleo + 1 síntese experimental host). Voz PCM candidata Linux opt-in; não habilitada no Android. Logs: evidence/r07; WAVs no ZIP integral local.
- Revisão 0.1.0-alpha.7. Não é SMOD instalável. [Detalhes R07](docs/R07_LINGUAGEM_VOZ.md).

## R07 — importação de recursos gráficos
- Publicados os 17 OBJ e o atlas R08 de 512×512, sem alteração de bytes; 17 descritores de modelo reconciliados com a árvore local. Os 41 arquivos runtime de assets têm manifesto Git em evidence/r07/asset-hashes.json. A arte editável Blender/GLB permanece no ZIP integral, não é necessária para carregar os OBJ. Nenhuma validação de renderização dentro do jogo ou compilação ARM64 foi realizada. SDK alvo e ações físicas continuam pendentes.

## R08 — armazenamento de materiais (candidato)
- Acumulação em pilhas compatíveis e coleta parcial de materiais oferecidos, com conferência posterior.
- Mochila experimental de 36 slots por corpo, por attachment persistente da engine, para tábuas de carvalho/pedregulho. `@Mira, guarde os materiais na mochila`; `@Mira, retire quinze pedregulhos da mochila`; `@Mira, mostre seu inventário`. Não usar com itens importantes: morte e recuperação ainda não reconciliadas, e a integração não foi compilada/testada nesta rodada. Sem novo item ou comando.

- R08.4–R08.6: entrega exata da mochila ao proprietário e fabricação transacional experimental de tábuas por receita ativa da engine. Exemplos: `@Mira, receba dez troncos de carvalho da minha mão`, `@Mira, fabrique 40 tábuas de carvalho`, `@Mira, me entregue 40 tábuas de carvalho da mochila`. A oferta é vinculada à pilha original. Sem validação no SDK alvo ou mundo; não são uma release instalável. Mineração/colocação não implementadas.

## R10–R11 — cadeia de trabalho experimental
- Mineração de carvalho/pedra observados pode preparar ferramenta própria, usar alternativas antes de uma quebra e pausar em perigo. Construção marcada pode fabricar tábuas com troncos comuns já possuídos. @Mira, execute o projeto marcado e extraia os materiais que faltarem autoriza também aquisição local limitada fora do projeto (128 quebras, lotes de até 16); a confirmação simples não autoriza extração. Material útil, equipamento, estoque e mundo são verificados antes de avançar.
- A origem natural dos blocos fora da área protegida não é comprovada. Nenhuma dessas alterações foi compilada ou testada no jogo; não é uma release instalável. Consulte docs/PROGRESSO.md.

## R15–R18 — vida autônoma (candidatos)
- `@mira, apareca`: cria o primeiro corpo em posição segura, ou chama o corpo registrado próximo sem teleportar. `@Mira, faça o que quiser`: exploração local, observação, descanso, memória, retorno à referência e retirada diante de perigo. `@Mira, receba 2 pães da minha mão na mochila`: oferta real, alimentação própria quando necessário. `@Mira, como você está?`: vida e energia.
- Render dos grupos existentes com movimentos contínuos; gestos vinculados a eventos de despertar, mineração, colocação, defesa e refeição confirmada. Sem validação in-game.
