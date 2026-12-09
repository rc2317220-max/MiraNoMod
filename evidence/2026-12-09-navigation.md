# Continuidade da navegação R16
Base: 2af803d2f3d5d0c49eec4fd0d549bed64ad30c62.
Leitura cruzada: Travel::route retornava false após recusa de move_to_path; lib descartava todo o objetivo de Roam e reiniciava Travel, perdendo a lista de células rejeitadas. Routine exigia distância mínima 2 também no retorno. Alterados apenas esses contratos, preservando limites e verificação de geometria.
Testes escritos: rejected_waypoint_retains_goal_with_alternate_path, return_can_use_single_adjacent_inward_step, exploration_still_requires_non_adjacent_goal. Não executados: rustc/SDK indisponíveis. Sem afirmação de execução nativa.
