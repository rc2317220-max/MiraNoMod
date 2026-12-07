# Mira — repositório em importação

**Estado remoto:** plano, fontes Rust e documentação publicados; recursos OBJ, texturas e arquivos artísticos da R08 ainda precisam ser importados do pacote integral. Não tentar compilar esta árvore parcial como se fosse a entrega completa.

# Mira — R01 / 0.1.0-alpha.1

Primeira implementação independente, offline, destinada à Sunrise/Starling Preview 8.
Esta é uma **entrega de código-fonte**, não um mod já instalável ou validado no jogo.

## Implementação
- `src/brain.rs`: decisões, sobrevivência, ética de propriedade, GOAP limitado, memória.
- `src/lib.rs`: entidade, Token, modos, navegação, dano observado e retirada.
- `src/visual.rs`: renderizador R08, movimentos de membros/cabeça/cabelo.
- `assets/` e `data/`: recursos e declarações, incluindo a receita do único item especial.
- `art/`: GLB R08 e atlas originais; `tools/export_mira.py` reproduz os modelos de jogo.

## Fluxo previsto no mundo (ainda não testado)
1. Fabricar o Token com fragmento de ametista, lingote de cobre e redstone.
2. Usar o Token perto de espaço livre, sobre piso seguro: criar o vínculo.
3. `/mira seguir`, `/mira ficar`, `/mira livre`, `/mira estado`.
4. O Token consulta Mira próxima. Não invoca de novo se o vínculo estiver salvo,
   nem teleporta, nem ressuscita. Se Mira morrer, a resolução do vínculo é uma
   funcionalidade futura; não use este alpha num mundo importante.

## Reproduzir testes
```
rustc --edition=2024 --test src/brain.rs -o /tmp/mira-brain-tests
/tmp/mira-brain-tests
cargo sunrise-mod check
cargo sunrise-mod build
```
A ferramenta oficial deve recuperar o SDK assinado correspondente ao manifesto.
A última tentativa local parou no DNS; não houve linkagem ou produção de SMOD.
Para reproduzir o mesh:
```
python tools/export_mira.py art/mira_rig.glb art/mira_emissive.png
```
Requer Pillow e NumPy apenas para desenvolvimento; não são dependências do mod.

## Critérios antes de ativar num mundo real
- Build oficial para Preview 8 / ARM64 com pin verificado.
- Validar spawn, reload, morte, duplicações, sol, água, Pacífico, dimensão.
- Verificar UVs, luz, pose, equipamentos, colisão e uso do Token na tela.
- Conferir comandos, permissões, alcance e identificação do agressor.
- Confirmar navegação e carga no Galaxy A55.
- Testar em cópia descartável do mundo.

Os 19 testes atuais são do núcleo puro. A checagem API Rust não prova
comportamento do jogo. Consulte `docs/PREVIEW8.md` e `docs/COBERTURA.csv`.

## Plano e continuidade
- [Plano diretor](docs/PLANO_DIRETOR.md)
- [Backlog de capacidades e gates](docs/BACKLOG.csv)
- [Protocolo de agentes](AGENTS.md)
- [Progresso permanente](docs/PROGRESSO.md)
- [Fontes e reutilização](docs/FONTES.md)
- [Pins](config/versions.env)
- [Preparação do repositório](docs/REPOSITORIO.md)

A fundação não altera o comportamento da R01. Fontes artísticas R08 em `art/source-r08/`.
