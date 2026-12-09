# Fontes e reaproveitamento
## Importações reais
- `Mira_Mod_R01.zip`: todos os 65 arquivos originais preservados, incluindo Cargo.toml, src, assets, data, manifesto e evidências.
- `Mira_R08_projeto_e_auditoria.zip`: seleção de fontes Blender, scripts, texturas, rig e auditoria em art/source-r08. O runtime permanece em assets.
- `starling-preview-2026.12.05.zip`: consultado diretamente; arquivo completo mantido na Biblioteca, não duplicado no repositório. SHA256 esperado 5879690d26a67b7613a694d3b42cfd04cb542ed18e9936854a852a5180c510ec. Consulte também .sunrise/sdk/api local após preparar.
## Repositórios do usuário consultados
- [HMI-Port: versões](https://github.com/rc2317220-max/HMI-Port/blob/main/scripts/versions.env), blob 0cc9640ccdcf9e014da549cb3afa13ee309ed7db. Pins de Rust, NDK, engine, APK.
- [HMI-Port: build stock ARM64](https://github.com/rc2317220-max/HMI-Port/blob/main/scripts/build-stock-arm64.sh), blob c13a4139e9916da7e93c203243187af00e21ba52. Reaproveitar sequência de stage, SDK, check, link e ABI; não copiar etapas específicas de HMI/JAR.
- [Claude-rpg: protocolo](https://github.com/rc2317220-max/Claude-rpg/blob/main/AI_AGENT_PROTOCOL.md), blob ca2c93e4d748bba50cec9f80b03ce97d27ba9cb8. Adaptação original em AGENTS.md.
- [R.RustPG](https://github.com/rc2317220-max/R.RustPG/blob/main/README.md), blob 10e597e7f7925d1a206564eea35dd2172c7f22f4. Separação de código/assets, pin e seleção de recursos. Versão antiga não serve como ABI Preview 8.
- [mod-builds](https://github.com/rc2317220-max/mod-builds/blob/main/README.md), blob 58cb62a4e8d366347fca5c596a11b91358911041. Sandbox de compilação, cache por revisão/ABI, verificação e publicação separadas. Validar serviço atual antes de usar.
- [HandOfGod-Port](https://github.com/rc2317220-max/HandOfGod-Port/blob/main/README.md), blob dc1fe970c0797e2326107313842ee1f38aa173c7. Projeto com restrição de redistribuição; não importar código ou assets.
- focused-work-sessions: app Lovable não pertinente ao runtime. horizon-seedcrackerx: não pertinente à percepção legítima da Mira; não importar.
## SDK consultado diretamente
`docs/modding/src/how-to/entities/fake-players.md`: ações vanilla, limitações de menus, sono, montarias, salvamento e retaliar.
`docs/modding/src/how-to/entities/breaking-as-a-player.md`: destroy_block pode ignorar alcance, proteção e bedrock; usar caminho contextual e tempo real.
`docs/modding/src/how-to/entities/riding-a-player.md`: distinguir start_riding, ride_player, restrições de jogador e eventos de mount.
`docs/modding/src/how-to/client/entity-renderers.md`: substituição de renderer, estado, modificadores e desenho por frame.
`docs/modding/src/how-to/world/block-entities.md`: transação de item/bloco não é snapshot global; escopo de rollback.
Nenhum código funcional de outro mod foi transplantado nesta rodada. Referências técnicas e pins foram incorporados; novos adaptadores serão escritos para o alvo real.

## Inteligência aberta
Pesquisa externa e limites de reaproveitamento documentados em [COGNITION.md](COGNITION.md). Nenhum código ou corpus de terceiros incorporado.

## Catálogo de referência local
[KNOWLEDGE_PACK.md](KNOWLEDGE_PACK.md) registra fontes por versão, limitações e licenças. Não redistribuídos dados externos.

## Arquivos externos fornecidos em 2026-12-09
Minecraft-data 3.119.0 (SHA256 em evidence/prismarine-3.119.0.json); índices Reddit e YouTube (metadados e hashes em KNOWLEDGE_PACK.md). Importador local, sem redistribuição do corpus nem execução de dados.
