# Base local de conhecimento — KNOW-01 (candidato)
A engine ativa é a autoridade. A ferramenta offline prepara conhecimento declarativo de um JAR Java instalado (arquivo interno que contém data/) ou ZIP de dados gerados, não lê mundos e não executa funções de datapacks. Exemplo:

    python tools/prepare_knowledge.py /caminho/26.3.jar --version 26.3 --out knowledge-local
    python -m unittest discover -s tools -p test_prepare_knowledge.py

Saídas locais não redistribuídas: reference.json (receitas, tags de blocos/itens, loot tables, biomas e traduções presentes), recipes.tsv (projeção de receitas shaped/shapeless de ingredientes concretos, sem componentes no resultado). Não resolve tags, alternativas, retornos de recipientes, receitas especiais ou sobreposição de datapacks. A versão é declarada pelo operador; o SHA256 identifica a origem, não autentica a versão. Nenhum corpus externo foi baixado. O módulo knowledge.rs consulta o TSV por nomes arbitrários e reutiliza o planejador quantitativo; somente projeções, nenhum acesso Host nem ação. Não carrega automaticamente no jogo. A API de registros/receitas efetivas do Preview 8 continua o próximo gate.

## Fontes candidatas
- Minecraft-data: https://github.com/PrismarineJS/minecraft-data — suporte 26.3 ainda listado em https://github.com/PrismarineJS/minecraft-data/issues/1299; não usar catálogo antigo como verdade.
- Misode mcmeta: https://github.com/misode/mcmeta/tree/26.3-data — dados de jogo gerados, revisão específica; referência, não presumir direito de redistribuir conteúdo Mojang.
- mc26-data: https://github.com/mj41/mc26-data — registros 26.3; verificar origem e licença dos dados antes de distribuição.
- MineDojo: https://minedojo.org/knowledge_base — textos/tutoriais históricos, corpus Wiki CC BY-NC-SA 3.0 com exceções; usar consulta local/licenciamento apropriado, não incluir corpus inteiro no Git.
- Odyssey: https://ijcai.org/proceedings/2025/22 — primitivas parametrizadas, não runtime Sunrise.
- Formatos Java: https://minecraft.wiki/w/Recipe_(Java_Edition) e https://minecraft.wiki/w/Data_pack.

Farms: compilar conhecimento causal em restrições de luz, dimensão, distância, água, aldeões, capacidade e coleta; validar pela engine, não copiar projetos estáticos como verdade universal. Cavernas próximas: descobrir por raycast, exploração de entradas e memória espacial observada; dados de worldgen descrevem distribuição, não coordenadas reais. Combate: propriedades registradas, sensores de inimigo e experiências de alcance/dano/retirada; sem ler entidades ocultas. A leitura de um corpus não concede habilidades.

Próximo gate: API Preview 8 para catálogo ativo, alternativas/tags, geração de catálogo e invalidação em reload; integração de receita com match real e recibo. Não distribuir JAR, dados Mojang ou Wiki sem condições de licença verificadas.

## Guias estratégicos fornecidos
Ver [STRATEGIC_KNOWLEDGE.md](STRATEGIC_KNOWLEDGE.md) para o grafo de referências e divergências; não confundir com catálogo de receitas ativas.
