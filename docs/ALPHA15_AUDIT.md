# Auditoria Alpha.15 — estado de aceitação
Base: Alpha.14 no commit 491058846ec5dec05120b4743a3285b78ee463af. Alvo Starling 7a34d592d5da792abe8a003eaab564f2711a83fb.
Relato: corpo visual pode aparecer; usuário sozinho não é reconhecido; diálogo e interação não convergem. LAN não explica o relato. A causa exata deve ser confirmada com logs.

## Corrigido por inspeção
- A API player_is_singleplayer_owner usa nome, enquanto Players::singleplayer_profile expõe o UUID de lançamento. O mod aceita o predicado nativo ou o UUID da engine; não deduz propriedade por OP, ordem de entrada ou nome digitado. O registro existente não é transferido. A leitura EntityRef::is_alive complementa LivingRef::alive, sem ignorar resultado negativo.
- Identidade persistente é usada por diálogo, captura de ações, admissão runtime e voz. A voz valida o destinatário vinculado, inclusive em dedicado autorizado. Ações de mundo/estoque com restrição local continuam bloqueadas no multiplayer, deliberadamente, até validar permissões e atomicidade.
- Mensagens de rate limit e expiração não afirmam que a ação ocorreu. A interface de perfil permanece pendente; configuração de voz usa factory nativa registrada e JSON alternativo. Ausência do botão no cliente ainda sem causa demonstrada.
- Versão única em ambos manifestos e nomenclatura de produto. Assets originais e IDs persistentes preservados.

## Matriz de testes de aceitação
| Área | Teste necessário | Estado |
|---|---|---|
| Identidade | mundo novo e existente, dono sem cheats, nome diferente mas UUID idêntico, convidado, LAN, dedicado explicitamente autorizado | testes puros escritos; integração pendente |
| Corpo | aparecimento, associação de corpo existente, UUID após sair/entrar, reinício, morte, dois corpos, chunk ausente, reserva interrompida | modelo observado; vínculo e recuperação pendentes |
| Chat | @Mira olá, status, menção isolada, pedido repetido/expirado, chat sem menção | parser histórico testado; runtime pendente |
| UI | botão Config no Android, colar chave, salvar, reabrir, arquivo inválido, tela pequena, perfil | código parcial; botão relatado ausente |
| Voz | chave desativada, habilitada, erro 401/429, PCM espacial, troca de dimensão | sem ensaio real nesta revisão |
| Inventário | mãos, estoque, componentes, limites, transferências, unload, ausência de duplicação | adaptadores candidatos |
| Autonomia | follow/stay, sobrevivência, comida, defesa, navegação, cancelamento | núcleo histórico; integração pendente |
| Construção/engenharia | planejamento, seleção, execução física, custo real, proteção, confirmação | adaptadores candidatos; não é cobertura total |
| Token | recuperação com preservação de identidade e inventário | não implementado |
| Plataforma | Cargo check pinado, testes, Compile ARM64 e execução | não executados nesta revisão |

## Evidências e reprodução
Fonte SDK: [Players service](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/crates/sunrise-mod-vocab/src/host/services.rs), [Player session](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/crates/sunrise-mod-vocab/src/host/player_session.rs), [Entity lifetime](https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/crates/sunrise-mod-vocab/src/host/entity_lifetime.rs).
CI manual com run_core_tests e check_preview8. Não usar credenciais de voz, não executar GitHub Actions. Um pacote fonte verificado não é prova de build.
