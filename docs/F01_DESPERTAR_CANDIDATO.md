# F01 — candidato de primeiro despertar

Branch experimental, NÃO instalar em mundos existentes. Base main 514df2e. Não substituir o main antes de validar SDK exato e runtime.

Implementação: AttachmentDescriptor e AttachmentKey no pin 7a34d592d5da792abe8a003eaab564f2711a83fb; ledger no Overworld, UUID do dono e corpo, schema NBT. Nenhum Token ou comando. UI de pausa com ação Primeiro despertar, canal autenticado pelo contexto do servidor, nenhuma posição/UUID fornecida pelo cliente. Apenas anfitrião vivo do servidor integrado, Overworld ativo, terreno carregado e colisão negativa. Transação nativa, registro existente ou leitura inválida recusa criação, marca legado mantida. Chat e rotina do corpo só atuam sobre a identidade confirmada. Não recupera ou duplica corpo ausente. Pedido de save não garante atomicidade durável entre arquivos.

Template candidato wandering_trader em lugar de zombie para eliminar propriedades herdadas de morto-vivo. A IA padrão é removida por tune_mob, mas verificar no jogo efeitos, equipamento, ofertas e timer de despawn. Não presumir que a troca está aprovada.

Gate obrigatório: SDK oficial autenticado; cargo sunrise-mod check e ARM64; R08 integral; mundo novo descartável; comparar dois cliques, jogador não autorizado, posição insegura, chunk descarregado, save/reload, mudança de dimensão, crash entre journal/save, body join vetado, registro corrompido, UUID legado. Verificar colisão visual do botão no Android. O registro por dimensão ainda não suporta transferência dimensional ou recuperação; nenhuma alteração de mundos legados autorizada. Morte, inventário, fome, áudio e migração real continuam pendentes.

O SDK binário local anterior não suporta AttachmentDescriptor/AttachmentKey do pin. Este código foi escrito após inspeção do fonte exato; NÃO foi compilado com SDK alvo. Os 41 testes de núcleo do main não comprovam integração desta branch.
