# Base técnica e evidências

Alvo solicitado: Starling Preview 8 (snapshot 2026.12.05), Minecraft 26.3.
Pin usado: `7a34d592d5da792abe8a003eaab564f2711a83fb`, extraído do manifesto
[HMI-Port](https://github.com/rc2317220-max/HMI-Port/blob/main/hmi/preview5/project/mod/sunrise-stock.toml).
A correspondência entre o SDK binário recuperado e esse pin não pôde ser
autenticada: a ferramenta oficial falhou no download do SHA256SUMS assinado por DNS.

## Arquivos realmente estudados
- `docs/modding/src/how-to/entities/fake-players.md`: ações vanilla, limitações de fake players
  (menus, sono, montarias, dimensões, alvo de retaliação).
- `docs/modding/src/how-to/content-mods.md`: formato de manifesto, registros, validação e empacotamento.
- `crates/sunrise-mod-package/src/content/entity_type.rs`, `entity_sounds.rs`: declaração da entidade.
- `crates/sunrise-mod-vocab/src/hooks/living_damage_post.rs`, `living_conversion_pre.rs`: evento pós-dano e conversão.
- `crates/sunrise-assets/src/model.rs`, `obj.rs`, `resolve.rs`: caminho de modelos OBJ, MTL e UV.
- API local: `src/client/entity_renderers.rs`, `src/host/draw.rs`, `src/host/services.rs`:
  renderização, luz e modelos baked.

SHA256 do ZIP de código-fonte: `5879690d26a67b7613a694d3b42cfd04cb542ed18e9936854a852a5180c510ec`
SHA256 de libmod_api.rmeta local: `38a9067360c83d5154e03bbe4ae67f9aee65afe04ec746d6ba4e4ee431d0e327`

## Decisões
A entidade persistente é um mob customizado de template zombie, sem metas
agressivas, com navegação real. Isso é uma base provisória, não uma jogadora
vanilla. Queimar ao sol, conversões, tags de morto-vivo, atributos, equipamentos,
dificuldade Pacífico, sincronização, colisão e morte/reload precisam ser testados
na engine. A conversão foi bloqueada pelo hook; a segurança do template ao sol
não foi demonstrada. Não compensar com imunidade artificial.

O caminho de fake player é uma opção para operações vanilla pontuais,
não uma solução universal. Nunca transformar acesso direto de escrita de
inventário/blocos em simulação de habilidade sem custo, alcance, tempo,
permissão e confirmação.

A malha R08 foi particionada por pesos rígidos, preservando a geometria de origem
e UVs. Cada triângulo tornou-se uma quad com um ponto médio de aresta (duas
metades coplanares). 17 modelos OBJ, material e atlas comuns. Máscara emissiva
aproximada por centro UV por face; a emissão em jogo ainda não foi testada.
Altura de render proposta: 1,95 blocos; compatibilidade com hitbox ainda não verificada.
O modelo substitui a camada vanilla; itens, armaduras e elytra não são desenhados
por esta primeira versão. A animação é procedural: não é uma biblioteca de animações completa.

## Evidência
- `evidence/brain-tests.txt`: testes executados (Rust 1.99.1).
- `evidence/rust-api-check.txt`: checagem local de tipos/metadata Rust, não linkagem nativa.
- `evidence/sunrise-check.txt`: tentativa oficial; conteúdo admitido até a etapa SDK; saída 1.
- `evidence/mesh.json` e `obj-validation.json`: contagem e validação estrutural dos recursos.
- `docs/COBERTURA.csv`: estados separados entre teste de núcleo, API e pendência.

Sem build ARM64, sem teste no mundo, sem `.smod` oficial nesta rodada.
