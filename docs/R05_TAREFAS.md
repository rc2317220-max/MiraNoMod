# R05 — tarefas físicas e integração de fontes

Base: pacote integral R04 e main bd7724b02a10830d5fe4e06c688e995d36d993e4. Plano V3.0 preservado.

## Comportamento candidato
- Apenas chat autêntico e menção literal @Mira, sem comandos. Fila limitada, TTL 3 s, resolução do jogador e nível novamente no tick.
- Pedidos: "pegue as tábuas que joguei no chão", "pegue o pedregulho que joguei no chão", "como está a tarefa", "pare a tarefa".
- Coleta exclusivamente do anfitrião em mundo integrado sem LAN, survival, pilha explicitamente oferecida, proprietário do drop verificado, sem alvo restrito, atraso de coleta zero, alcance visual de 6 blocos e mão secundária vazia. Seleciona uma pilha real inteira, conserva componentes e identifica corpo e alvo por UUID.
- BFS horizontal com 4 vizinhos e orçamento de 80 consultas. Só células observadas, carregadas, com apoio, espaço e colisão verificados. Não há teleporte. Reavalia a cada 10 ticks; 15 s de prazo, 3 s sem progresso interrompem.
- ItemPlace::ItemEntity -> ItemPlace::Equipment em transação, origem vazia e destino exato. Verifica novamente em tick posterior, pois o listener pode ter transação externa. Resultado ambíguo nunca gera repetição automática. Coleta direta por API de itens, não evento playerTouch vanilla completo.
- Integração das transferências da R02/R04, sensores de emergência, fila, identidade e estoque físico. Uma tarefa ativa por instância; tarefas em RAM, não retomam após restart.
- Dig puro acumula fração por tick, reinicia em perigo, mudança de ferramenta/bloco ou lacuna de ticks. Não é executor de mineração. Não destrói nem coloca blocos.

## Bloqueio técnico
No código da Preview 8 pinada, fake_player requer self.server.lan.as_ref()?; isso impede assumir disponibilidade em mundo integrado offline. Além disso, scoped player action não roda dentro de uma transação aberta. Não abrir LAN, usar set_block direto ou copiar pilhas para contornar. Precisamos de ator offline suportado, restituição/escrow de ferramenta e recibo reconciliável, ou outra API legítima de entidade.

## Verificação
Rust 1.99.1 pinado: 157 testes puros aprovados (brain 21, identity 21, survival 17, handover_contract 4, pending 6, dialogue_tests 75, resources 13). Check metadata antigo com cfg mira_legacy_sdk_check exit 0; raycast novo desativado e join antigo nesse check. O check padrão com SDK antigo falha por diferença de API. Sem SDK alvo autenticado, sem build ARM64, sem teste no jogo. Os testes puros não validam rollback nativo ou pickup em runtime.

## Cenários obrigatórios antes de liberar
Mundo descartável: despertar e recarregar identidade, drop do dono, drop de terceiro, pilha alterada, destino ocupado, obstrução, perigo, timeout, cancelamento, troca de dimensão, unload, rollback externo, reinício entre transferência e recibo. Medir conservação de itens, ausência de duplicação e comportamento visual. R10 só com execução comprovada. Próximo: memória de observações, navegação com altura e validação do executor offline, depois mineração e construção reais.
