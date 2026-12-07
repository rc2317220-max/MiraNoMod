# Primeiro despertar — F01, candidato experimental
## Contrato implementado no código
O pedido @mira, apareca ou @Mira, apareça no chat autenticado substitui o botão e o payload antigos. O servidor obtém a identidade do remetente pelo evento autenticado, nunca de coordenadas do cliente. Somente o anfitrião integrado vivo, não espectador, no Overworld ativo, pode solicitar o primeiro despertar. Nenhum comando ou Token é usado.

O hook create_spawn_position marca apenas mundos em criação. Em mundo antigo sem journal, o pedido explícito permite iniciar registro se não houver vínculo legado ou corpo detectado num raio de 32 blocos. Não prova ausência de legado descarregado; somente o UUID registrado é admitido. O registro em world_dir/sunrise-mod-data/mira/identity tem três arquivos de criação exclusiva: fresh.v1, claim.v1 (UUID proprietário), body.v1 (UUID proprietário e corpo). Dados inválidos, erro de leitura, registro existente ou reserva pendente bloqueiam. Não remove reserva em falha. A transação nativa cria o corpo e suas tags, pede persistência e grava a associação. O registro em disco não faz parte da transação da engine: uma queda entre writes pode deixar uma reserva ou UUID sem corpo. Isso é uma condição de reconciliação, nunca autorização automática de respawn. Não confundir pedido aceito com entidade admitida no commit.

A admissão no runtime verifica marcador, UUID persistente e proprietário; IDs transitórios não são identidade. O chat exige o corpo reconciliado. Não apagar ou recriar entidades legadas. A ausência de registro em mundo antigo não é prova de inexistência. Esta etapa ainda não inclui morte, inventário, recuperação, memória ou migração de saves.

## Evidência e limites
- Pin do fonte: 7a34d592d5da792abe8a003eaab564f2711a83fb.
- Fontes: docs/modding/src/how-to/mod-settings.md (world_dir), hooks/create_spawn_position.rs, hooks/entity_join_level.rs (v5 subject), host/level_spawning.rs, docs/modding/src/how-to/client/networking.md e exemplos de screen widgets.
- SDK binário recuperado diverge do pin: attachment API antiga e entity_join_level legado. Por isso o registro usa std::fs sob world_dir, e a variante local de checagem usa o campo entity antigo. O código remoto usa subject conforme a fonte pinada, ainda sem build desse SDK.
- O template zombie permanece candidato provisório. Fonte do pin permite wandering_trader, mas sunrise-sim/src/mobs/trader.rs possui despawn por contador em ai_step e metas que bebem invisibilidade/leite. Não declarar troca segura sem teste.
- Testar mundo novo e mundo antigo, primeiro pedido, pedidos repetidos, falha de spawn/join, saída/reentrada, chunk descarregado, restart, diretório inválido, mudança de dimensão, integridade do UUID e privacidade.
