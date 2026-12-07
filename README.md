# MIRA — MiraNoMod

Companheira artificial autônoma para Minecraft, em Rust, destinada a Starling/Sunrise Preview 8.

**Especificação vigente: [Plano Diretor V3.0](docs/PLANO_DIRETOR.md).** O código remoto ainda é R01 / 0.1.0-alpha.1, não uma implementação da 3.0 nem SMOD validado. A árvore remota está parcialmente importada: recursos OBJ, texturas e fontes artísticas R08 ainda precisam ser importados do pacote integral.

## Produto-alvo
- Inteligência simbólica própria, 100% offline, sem LLM nem API externa.
- Conversa exclusivamente por chat com menção literal `@Mira`, resposta em texto e voz feminina PT-BR.
- Nenhum comando do mod. Autonomia, memória persistente, sobrevivência, inventário, navegação, combate, farms e habilidades vanilla.
- Único item novo: Token, para reativação/reconstrução. Primeiro despertar gratuito pela interface. Sem comunicador ou totem de memória.

## Legado R01 e migração
- `src/brain.rs`: decisões, sobrevivência, propriedade, GOAP limitado e memória.
- `src/lib.rs`: entidade provisória, Token de vínculo, modos, navegação e retirada.
- `src/visual.rs`: renderizador R08 com animação procedural inicial.
- `assets/` e `data/`: declarações e recursos parciais.
- Comandos /mira, receita de cobre e uso do Token para vínculo inicial são comportamento legado a substituir; não são parte do plano 3.0.
- Não há reativação, TTS ou cobertura integral de habilidades comprovada. Não utilizar em mundo importante.

## Evidências e reprodução
```sh
rustc --edition=2024 --test src/brain.rs -o /tmp/mira-brain-tests
/tmp/mira-brain-tests
cargo sunrise-mod check
cargo sunrise-mod build
```
19 testes de núcleo históricos; não reexecutados na revisão documental 3.0. A tentativa oficial anterior parou no DNS para autenticação SDK; sem linkagem ARM64 ou teste no mundo. Ver [base técnica](docs/PREVIEW8.md). Não confundir teste de núcleo com comportamento in-game. Antes de build, completar importação, autenticar SDK e validar pin. Exportação R08 histórica usa `python tools/export_mira.py art/mira_rig.glb art/mira_emissive.png` quando fontes/ferramenta estiverem presentes; Pillow/NumPy apenas no desenvolvimento.

## Documentação e continuidade
- [Plano Diretor V3.0](docs/PLANO_DIRETOR.md) — autoridade de produto/engenharia.
- [Backlog](docs/BACKLOG.csv) — IDs estáveis e gates; ordem de fases no plano.
- [Cobertura real](docs/COBERTURA.csv) — evidência histórica e pendências.
- [Progresso](docs/PROGRESSO.md) — estado efetivo e próximo item.
- [Protocolo](AGENTS.md) — regras de implementação e comprovação.
- [Fontes](docs/FONTES.md), [Preview 8](docs/PREVIEW8.md), [pins](config/versions.env), [repositório](docs/REPOSITORIO.md).

Nenhum código ou asset foi alterado pela revisão de planejamento V3.0.
