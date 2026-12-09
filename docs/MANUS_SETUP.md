# Manus Lite — primeiro teste da Mira

## Configuração local (nenhuma chave no Git)
1. No Manus, abra Settings > Developers e crie uma API key pessoal, se sua conta oferecer esse recurso. Guia: https://open.manus.ai/docs/v2/authentication .
2. No diretório do mundo de teste usado pelo Starling, crie `sunrise-mod-data/mira/manus.json` (relativo ao caminho retornado por ServerHost::world_dir()). Exemplo:
```json
{
  "enabled": true,
  "api_key": "",
  "max_turns_per_session": 20
}
```
Preencha api_key **somente no arquivo local**. Nunca cole em chat, issues, Git ou arquivos de distribuição. Não habilite cobrança adicional para o teste. Se desejar desativar a integração, use enabled=false. A tela de configuração nativa do Manus ainda não foi adicionada.
3. Use uma versão compilada desta revisão no mundo de teste. Desperte o corpo com @Mira, apareça. Mantenha a configuração ElevenLabs já instalada; nenhum TTS local é introduzido.
4. Teste uma pergunta natural (ex.: "@Mira, consegue fazer oq?"), depois movimento, mineração e entrega. Aguarde o resultado de cada turno antes de mandar outro. Não confunda a resposta do agente com confirmação da ação.

## Medição
O cliente usa task.create, task.sendMessage, task.detail e task.listMessages da API v2 com perfil lite. A tarefa permanece privada e é reaproveitada na mesma sessão do mundo. A cada resposta válida o log registra [mira manus] latency_ms e credits_delta (diferença de credit_usage reportada pela API antes/depois). None significa que o serviço não informou a medida. Confira também a tarefa no aplicativo Manus; débitos podem ser contabilizados posteriormente. Não enviar chaves, coordenadas reais, identificadores de conta nem logs completos ao Git.

## Escopo e limites reais
- Nenhuma inferência local quando a opção remota está ativa para mensagens comuns do dono; operações nativas imediatas que dependem de captura de pilha/alvo, cancelamento explícito e despertar ainda têm o caminho legado. Se o arquivo não existir/estiver desabilitado, a implementação original permanece.
- Apenas anfitrião de mundo integrado privado; servidores multiplayer ainda não têm autorização e protocolo validados. A fala pode ser solicitada a até 24 blocos e as ações físicas exigem o alcance de 6 blocos. A voz depende do pipeline existente e do alcance sonoro.
- O Manus recebe o texto endereçado e dados de jogo (vida, posições no Minecraft, mochila, estado). Ao habilitar, o dono consente com esse envio; mensagens de outros jogadores não são enviadas. Sem conectores externos, sem pesquisa automática, sem execução arbitrária.
- Uma decisão por interação; aquisição de recursos pode acionar o planejador físico já existente. Não há ainda execução genérica de farms complexas, plano de várias ações Manus com feedback automático, persistência da conversa entre reinícios, nem iniciativa remota automática. Não é IA local.
- Coleta por ID de item usa a mesma transação e proteção de identidade do coletor antigo. Exige item realmente oferecido, visível, ao alcance e compatível com a mão secundária. Não recolhe pilhas de terceiros.
- Timeout de 150 s; sem reenvio automático e sem confirmação automática de solicitações externas. Uma tarefa remota em andamento pode continuar após sair do mundo. A saída antiga não executa ações no novo mundo.
- Limite inicial de 20 consultas por sessão, configurável entre 1 e 200; é um limite de número de turnos, NÃO um teto financeiro. Os limites e franquias do Manus são definidos pelo serviço. O consumo de ElevenLabs permanece separado.
- Este código ainda requer compilação oficial e teste real de API/Android. A conta e a chave do proprietário não foram usadas durante a implementação. Não há SMOD certificado desta revisão.

Documentação: https://open.manus.ai/docs/v2/task-lifecycle e https://open.manus.ai/docs/v2/structured-output .
