# MiraNoMod — Alpha.19

Companheira autônoma experimental para Minecraft 26.3 / Starling Sunrise Preview 8. O mod é versão 0.1.0-alpha.19; Preview 19 é a forma curta. O Plano Diretor é uma especificação de produto, não o número de versão do mod.

**Branch de teste instalável por Compile:** voice-elevenlabs-package. A main é a linha de desenvolvimento offline; a síntese ElevenLabs é uma exceção de laboratório opcional nesta branch, não uma dependência da inteligência.

## Uso e limites
- Em mundo integrado, digite `@Mira, apareça` no Overworld. O primeiro despertar é gratuito; use local seguro. Se houver um único corpo sem vínculo próximo, o proprietário autorizado pode vinculá-lo pelo mesmo pedido. Não invoque cópias, não apague o journal. Se já existe um registro, o corpo original é preservado.
- Converse pelo chat `@Mira, olá`, `@Mira, como você está?`. O modelo físico foi observado no jogo; a versão anterior apresentou uma regressão de autorização e chat. A correção atual precisa de teste.
- Servidor dedicado: o administrador define o UUID real do proprietário em `<world>/sunrise-mod-data/mira/server-owner.txt`. Não confundir permissões de OP com propriedade. Certos executores de mineração, estoque e recipientes ainda são restritos a mundo integrado fechado até validar permissões multiplayer.
- Voz: Opções > Mods > Mira > Config, se a interface estiver exposta pelo cliente. Arquivo alternativo `<config_dir>/mira/voice/elevenlabs.json`, chave local e opt-in. O caminho absoluto depende da instalação. Nunca compartilhar chave ou inserir no SMOD. Texto independe de voz.
- A interface de perfil, recuperação pelo Token, todas as mecânicas vanilla, compatibilidade multiplayer completa e voz offline definitiva ainda não estão completas.

## Engenharia e validação
- [Plano Diretor](docs/PLANO_DIRETOR.md), [backlog](docs/BACKLOG.csv), [matriz de cobertura](docs/COBERTURA.csv), [auditoria Alpha.15](docs/ALPHA15_AUDIT.md), [progresso](docs/PROGRESSO.md), [protocolo](AGENTS.md).
- [CircleCI](docs/CIRCLECI.md): pipeline manual `run_core_tests=true` ou `check_preview8=true`. O segundo usa a revisão exata da engine. Nenhum GitHub Actions automático.
- [Pacotes](dist/README.md): apenas fonte; Compile no Starling e teste no mundo são gates separados.
- Documentação antiga usa identificadores históricos. Não os usar como versões atuais; preservar fontes, assets, saves, IDs e evidência.


## Cognição Alpha.19
Consulte docs/COGNITION.md. A fabricação passa a consultar as receitas do mundo, com confirmação nativa e estoque real; a aquisição recursiva de ingredientes desconhecidos permanece pendente.
