# CircleCI — transporte R08 e validação do núcleo

O CircleCI não lê a Biblioteca do ChatGPT nem possui acesso a caminhos /mnt/data. Artifacts são saídas de jobs, e workspaces ligam jobs da mesma pipeline; não substituem uma origem de arquivos acessível. O HMI-Port já demonstra um padrão de CI aproveitável, mas não concede automaticamente credenciais a este repositório.

## Entrada e execução manual
- Opção 1: em uma branch de entrada (não main), enviar o ZIP original `MiraNoMod-arquivos-pendentes.zip` para `imports/MiraNoMod-arquivos-pendentes.zip`. O job usa checkout para ler o ZIP.
- Opção 2: em Project Settings do CircleCI, fornecer `MIRA_R08_BUNDLE_URL` (HTTPS acessível ao runner) e `MIRA_R08_BUNDLE_SHA256` (hash de origem). Não enviar credenciais no chat nem commitar URLs assinadas/segredos.
- Conectar MiraNoMod no CircleCI e acionar manualmente pipeline com `import_r08=true`. Para publicar branch de importação, `publish_import_branch=true` e credencial de escrita restrita a este repositório, previamente configurada no checkout. Sem escrita, deixar false: relatório e patch binário ficam em artifacts.
- `run_core_tests=true` executa testes Rust do cérebro e do parser; não compila a engine. Todos parâmetros false por padrão: nenhum job automático.
- A importação parte de uma worktree separada de origin/main; não carrega o commit do ZIP bruto para main. O importador aceita apenas caminhos e extensões de assets, arte e ferramentas próprias; não executa scripts do arquivo, nem sobrescreve arquivos existentes. Confere 17 grupos / 4498 faces, atlas e presença dos editáveis; conflito runtime é bloqueador. Revisar relatório e branch antes de merge.
- O pacote original foi verificado localmente; o hash e a lista de hashes individuais dos assets estão fixados no CI. Nenhum transporte, pipeline ou importação foi executado. Não declarar R08 importada.

## Evidências esperadas
`circle-evidence/import.json`, `archive-sha256.txt`, `base-commit.txt`, `r08-import.patch`, opcional `published-branch.txt`; para núcleo, `core-tests.log` com pin Rust, commit e resultados.

Referências: https://circleci.com/docs/guides/optimize/artifacts/ ; https://circleci.com/docs/guides/orchestrate/workspaces/ ; https://circleci.com/docs/guides/orchestrate/pipeline-variables/ . Infraestrutura HMI: https://github.com/rc2317220-max/HMI-Port/blob/main/.circleci/config.yml .


## Verificação local 2026-12-07
ZIP original localizado e validado em Python: 3025588 bytes, SHA-256 `f8b2e3faf5ce4703f5afb239a0a92d6eb673654277524ef88765dff9ab511eb5`. 17 OBJ / 4498 faces, atlas 512x512; não houve publicação dos binários. CI agora exige esse hash também no arquivo de entrada da branch. `import/r08-input` ainda precisa receber o ZIP. A execução do CircleCI continua não comprovada.
- O job verifica os 18 arquivos de runtime com evidence/R08-runtime.sha256 antes de gerar o patch. O ZIP continua pendente na branch de entrada.

## Preview 8 — validação de tipos e pacote (Alpha.13)
- Na branch `voice-elevenlabs-package`, acione manualmente `check_preview8=true`. O job instala o Rust fixado, obtém o commit exato da engine, carrega os patches oficiais e executa `cargo check --lib --tests` com o código real. Não usa cfg de SDK legado, não altera o manifesto distribuído, não gera binário Android e não dispara GitHub Actions.
- Artifacts: `source-commit.txt`, `engine-commit.txt`, `rustc.txt`, `check-Cargo.toml`, `check-Cargo.lock`, `cargo-check.log`, `exit-code.txt` e `package-verification.log`. A primeira resolução de Cargo pode atualizar a cópia do lock da engine; a cópia resultante é guardada. Falhas de obtenção/compilação não são sucesso.
- Verificação independente de distribuição: `python3 scripts/verify-source-package.py`. Compara cada entrada do SMOD com o checkout, versões e CRC; não compila. Em mudanças de código, a divergência do pacote antigo é esperada até empacotar a nova revisão. A pipeline continua manual, todos os parâmetros false por padrão. Não executada nesta rodada.
