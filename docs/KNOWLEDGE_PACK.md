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

## Importação do Minecraft-data 3.119.0 fornecido pelo proprietário

    python tools/import_prismarine.py minecraft-data-3.119.0.zip --version 26.1 --out knowledge-local

O ZIP real contém Java até 26.1. A conversão para 26.1 produziu 1.684 projeções de receitas sem rejeições, referentes a 887 produtos, e 14 categorias declarativas (mais version). A tentativa de escolher 26.3 é recusada explicitamente. blockLoot/entityLoot são herdados de 1.20; não presumir precisão atual. IDs numéricos são resolvidos no catálogo de origem; IDs de receitas gerados têm namespace prismarine:reference e NÃO existem necessariamente na engine. Saídas locais reference-only, sem carregamento automático; manifest registra versão e caminhos. README upstream declara MIT com ressalva sobre dados provenientes de terceiros; preservar dados apenas localmente até verificar redistribuição. Evidência em evidence/prismarine-3.119.0.json.

## Índices MineDojo fornecidos
- reddit.json: SHA256 f7406a602a38dd06e20d3b08fcce0c36857697474dae47c01161a116a59f0f19; 345.876 registros id/type, sem corpo de publicação (227.452 imagens, 54.590 vídeos, 50.684 textos, 13.150 links).
- youtube_full.json: SHA256 e0b84b491daee6d91ca4ae6de6ad4f7146d32b1fd54b4575509061b488a1a216; 736.940 registros id/title/link/view_count/like_count/duration/fps, sem transcrição ou vídeo. Títulos não são evidência de procedimentos ou regras; nenhum conteúdo desses índices foi importado para o grafo cognitivo.

## Pacote expandido 26.3 enviado pelo proprietário (2026-12-09)
Arquivo validado localmente: 27/27 hashes e tamanhos do manifesto, 1.684 receitas V2 estruturalmente válidas e 1.684/1.684 equivalentes à projeção V1. SHA256 e contagens em evidence/knowledge-expanded-26.3.json. A base integral continua Java 26.1; a camada 26.3 inclui documentação, âncoras de nomes, protocolo e metadados, não um dump completo. Afirmações externas do pacote não foram verificadas nesta etapa. Não importar wildcards como IDs reais, não reetiquetar receitas ou loot 1.20. O parser knowledge.rs aceita V1 e V2, valida dimensões/capacidade/estação e preserva geometria descritiva. Não contém layout de ingredientes, componentes ou execução nativa. Usar a projeção apenas como referência e confirmar com recipe_for na engine. Não redistribuímos o ZIP nem seus dados brutos. Três testes Rust adicionais escritos, ainda não executados.

## Referências Java 26.3 reais — mc26-data 0.263.1
`python tools/import_mc26.py mc26-data-0.263.1.zip --wiki wiki_samples.zip --out knowledge-local` gera dados locais. Metadados: protocolo 777, data version 5023. 2.042 receitas totais, 1.185 projeções de crafting shaped/shapeless com células e alternativas, 198 com alternativas, 17 resultados com componentes excluídos da projeção simples e preservados em JSON original. Resolução recursiva de 236 tags de item, sem inventar IDs. 1.658 itens, 1.286 blocos, 161 entidades, 67 biomas, 95 registros, 8.562 traduções PT-BR. O formato MIRA-SLOT-REFERENCE-V1 conserva a geometria e alternativas; slot_knowledge.rs indexa por objetivo e atribui estoque a uma grade candidata sem duplicar itens. Não faz planejamento multietapas, execução, ou validação nativa. Quatro testes Rust escritos, ainda não executados. Python convertido e 1.185 pares JSON/TSV validados localmente. Os dados mcmeta e mc26 têm 8.365/8.369 JSON comuns semanticamente iguais; quatro presets de mundo plano divergem, não mesclados. Amostra MineDojo: 10 páginas de 2022, 1.206 blocos de texto; extração histórica local, não fatos atuais nem interpretação automática. Nenhum corpus de terceiros no Git. Evidência: evidence/mc26-reference-2026-12-09.json. Engine ativa continua autoridade.

## Fabricação dinâmica — instalação manual e teste candidato
Extrair mc26-recipes.tsv do pacote de referência no diretório do mundo sunrise-mod-data/mira/knowledge/mc26-recipes.tsv. O arquivo não é embutido neste repositório. Exemplo: @Mira fabrique 2 minecraft:iron_pickaxe ou @Mira crafte demo:part se o catálogo incluir essa receita e o registro ativo corresponder. A operação usa estoque comum da mochila e bancada realmente acessível; o planejador gera até 24 etapas e a engine confirma cada grade, resultado, quantidade e ausência de sobras. Componentes especiais e remainders recusados nesta versão. O caminho legado de nove produtos continua até migração validada. Arquivo lido sob limite de 2 MiB por pedido; cache e enumeração efetiva pendentes. Não compilado nem executado no Preview 8.

O importador agora gera mc26-names.tsv a partir do componente item_name e das traduções PT-BR. Instalar ao lado de mc26-recipes.tsv. Exemplos candidatos: @Mira fabrique duas picaretas de ferro; @Mira produza um escudo (artigos um/uma tratados como quantidade). Nomes desconhecidos e ambíguos não executam ações. A flexão portuguesa é limitada; IDs namespaced permanecem alternativa exata. Com catálogo instalado, pedidos legados de fabricação usam o mesmo planejador aberto; funções de mineração/kit ainda têm caminhos legados.
