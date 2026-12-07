# R04 — inventário e percepção
O pacote local utiliza os slots físicos de equipamento, com transação de extração/inserção e verificação de quantidade/componentes dentro e depois. Mão principal ferramenta, secundária material; somente destino vazio. A importação remota ainda não contém o adaptador completo. Não declarar 36 slots ou execução de construção.

No main, o sensor de leitura usa 25 raios de até 8 blocos partindo dos olhos, campo amostrado de 75×50 graus, primeiro hit, sem leitura por trás de obstáculo ou busca de chunks. O pin documenta ClipOutcome::Unloaded; desconhecido não é ar. A checagem antiga não valida esta API. Raycast candidato deve ser validado in-game.

Referências no pin 7a34d592d5da792abe8a003eaab564f2711a83fb:
- crates/sunrise-mod-vocab/src/block/item_place.rs (ItemPlace::Equipment/PlayerSlot, rollback).
- crates/sunrise-mod-vocab/src/host/level_collision.rs (raycast, unloaded).
- docs/modding/src/how-to/entities/fake-players.md (ação vanilla, não salva inventário, sem escopo transacional externo).
Não executar colocação/mineração até resolver conservação e recuperação de falhas, especialmente entre a transação e a ação scoped.
