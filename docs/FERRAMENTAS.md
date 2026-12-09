# Ferramentas e referências de desenvolvimento
Use o diretório atual do MiraNoMod. Não clone ou copie o mod para fazer alterações. O script abaixo é opcional; não bloqueia trabalho de código.
```sh
bash scripts/dev.sh status
bash scripts/dev.sh core
bash scripts/dev.sh check
bash scripts/dev.sh build
```
O check oficial baixa e verifica o SDK do pin quando necessário. O build oficial pode empacotar uma SMOD; não é prova de link ARM64 nem execução no APK. O script não instala Rust, não cria checkout, não aciona CI e não faz download automático no status. Use os recursos do ambiente a critério do agente.
## Engine
- [Fonte exata Starling/Sunrise Preview 8](https://github.com/starling-client/starling/tree/7a34d592d5da792abe8a003eaab564f2711a83fb).
- [Documentação da API](https://github.com/starling-client/starling/tree/7a34d592d5da792abe8a003eaab564f2711a83fb/docs/modding/src).
- [Vocab/assinaturas e hooks](https://github.com/starling-client/starling/tree/7a34d592d5da792abe8a003eaab564f2711a83fb/crates/sunrise-mod-vocab).
- [SDK: comandos](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/docs/modding/src/reference/sdk/05-commands.md).
- [SDK: projeto e cache](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/docs/modding/src/reference/sdk/03-in-a-project.md).
- [Ferramenta oficial Android SDK](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/tools/android_native_sdk.py).
- [HMI-Port: referência de build stock ARM64](https://github.com/rc2317220-max/HMI-Port/blob/main/scripts/build-stock-arm64.sh) — adaptar apenas etapas relevantes; não usar passos específicos de HMI sem necessidade.
Leia arquivos específicos via GitHub/HTTP ou SDK local. Se realmente precisar da fonte inteira da engine, obtenha o pin como dependência em .work/ (não uma cópia do MiraNoMod). Rust/NDK/pin em config/versions.env. O caminho .sunrise/sdk/api/crates/sunrise-mod-api é exigido pelo SDK oficial; não invente API substituta. Consulte cargo sunrise-mod hooks após check, ou fontes pinadas se SDK indisponível. CircleCI manual existe; pode adaptá-lo conforme recursos.
## Dados
- [mc26-data](https://github.com/mj41/mc26-data), [Misode 26.3](https://github.com/misode/mcmeta/tree/26.3-data), [Minecraft-data](https://github.com/PrismarineJS/minecraft-data), [MineDojo](https://github.com/MineDojo/MineDojo), [Minecraft Wiki](https://minecraft.wiki).
- Recebidos anteriormente: mc26-data-0.263.1.zip, mcmeta-26.3-data.zip, wiki_samples.zip, minecraft-data-3.119.0.zip. Arquivos externos não presentes no checkout; não presumir acesso a anexos de outros chats. Hashes: evidence/mc26-reference-2026-12-09.json e evidence/prismarine-3.119.0.json.
- tools/import_mc26.py, tools/import_prismarine.py, tools/prepare_knowledge.py transformam arquivos locais. Ver docs/KNOWLEDGE_PACK.md. Verificar licenças e origem antes de redistribuir. Registros ativos da engine prevalecem.
- tools/import_mc26.py produz mc26-recipes.tsv e mc26-names.tsv para o diretório do mundo sunrise-mod-data/mira/knowledge/. O pacote completo não está no Git; é necessário fornecer ou obter entradas antes de testar esses caminhos.
## Voz
docs/VOICE.md define ElevenLabs. Sem chave no repo, sem Kokoro. Testar pipeline por PCM de fixture e mock quando possível, sem gastar créditos por rotina.
