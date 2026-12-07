# Inteligência de projetos R03
Complemento ao Plano Diretor V3.0; não altera requisitos.

Intenção tipada → Blueprint → demanda de materiais → observação e autorização → seleção de fase → apoio e face alcançável → pedido de colocação → verificação de bloco e consumo → replanejamento. Em situação insegura, pause; resultado incerto mantém operação pendente. Não remover estruturas existentes automaticamente. IA não conhece células não observadas. Executor desabilitado no runtime atual.

Receitas verificadas pelo futuro catálogo da engine. Busca recursiva limitada mantém até 12 alocações concorrentes, elimina estados equivalentes e reserva quantidades. Lotes e excedentes preservados; estações indisponíveis excluídas. Custo não é tempo real. Beam pode perder soluções; erro por orçamento não implica impossibilidade. Não suporta ainda receitas com restos/recipientes, ingredientes por tag, componentes ou múltiplos outputs; não admitir essas receitas até modelar conservação.

Estruturas básicas, sem porta instalada, iluminação, mobiliário, escadas ou telhado inclinado. Posições relativas; escopo deve derivar de save/dimensão pelo adaptador. Snapshot exige observações recentes de todas as células para evitar falsa conclusão; grandes projetos necessitarão planejamento incremental. Evidência de consumo deve derivar de transação real. Sem execução, inventário integrado ou aprendizado persistente.

Referências de método, sem copiar código:
- SHOP/SHOP2: https://www.cs.umd.edu/projects/shop/description.html
- Baritone BuilderProcess: https://github.com/cabaletta/baritone/blob/1.21.4/src/main/java/baritone/process/BuilderProcess.java
