# Manus Lite — primeiro teste da Mira

## Configuração local (nenhuma chave no Git)
1. No Manus, abra Settings > Developers e crie uma API key pessoal, se sua conta oferecer esse recurso. Guia: https://open.manus.ai/docs/v2/authentication .
2. No Starling, abra a tela de configurações do mod Mira. No painel Manus, copie a chave para a área de transferência, pressione "Colar chave API Manus", cole o link ou ID da conversa já treinada, ative Manus e pressione "Salvar Manus". O painel ElevenLabs continua separado na mesma tela. Alternativamente, um arquivo de configuração local `mira/manus.json` na pasta de configuração do cliente, ou a substituição por mundo `sunrise-mod-data/mira/manus.json`, pode usar:
```json
{
  "enabled": true,
  "api_key": "",
  "agent_profile": "lite",
  "task_id": "",
  "max_turns_per_session": 0,
  "max_chain_steps": 8
}
```
Preencha api_key **somente no arquivo local**. Para usar uma Mira que você já criou no Manus/Cue, configure task_id com o ID real da conversa principal privada (agent.list ou agent.detail; consulte https://open.manus.ai/docs/v2/agents-overview). O ID deve apontar para a conversa já treinada. Sem ID explícito ou identidade previamente salva, a integração recusa iniciar uma nova conversa. O protocolo compacto está em src/manus.rs; o manual de treinamento não é reenviado a cada decisão. Nunca cole em chat, issues, Git ou arquivos de distribuição. Não habilite cobrança adicional para o teste. Se desejar desativar a integração, use enabled=false. A tela nativa foi implementada; falta validá-la no Android.
3. Use uma versão compilada desta revisão no mundo de teste. Desperte o corpo com @Mira, apareça. Mantenha a configuração ElevenLabs já instalada; nenhum TTS local é introduzido.
4. Teste uma pergunta natural (ex.: "@Mira, consegue fazer oq?"), depois movimento, mineração e entrega. Aguarde o resultado de cada turno antes de mandar outro. Não confunda a resposta do agente com confirmação da ação.

## Medição
O fluxo normal usa task.sendMessage, task.detail e task.listMessages da API v2 na conversa existente com perfil lite. A tarefa permanece privada e é reaproveitada entre sessões do mundo. O perfil é configurável; lite é o padrão para medir a utilização dos 2.200 créditos informados pelo proprietário. A cada resposta válida o log registra [mira manus] latency_ms e credits_delta (diferença de credit_usage reportada pela API antes/depois). None significa que o serviço não informou a medida. Confira também a tarefa no aplicativo Manus; débitos podem ser contabilizados posteriormente. Não enviar chaves, coordenadas reais, identificadores de conta nem logs completos ao Git.

## Escopo e limites reais
- Nenhuma inferência local quando a opção remota está ativa para mensagens comuns do dono; operações nativas imediatas que dependem de captura de pilha/alvo, cancelamento explícito e despertar ainda têm o caminho legado. Se o arquivo não existir/estiver desabilitado, a implementação original permanece.
- Apenas anfitrião de mundo integrado privado; servidores multiplayer ainda não têm autorização e protocolo validados. A fala pode ser solicitada a até 24 blocos e as ações físicas exigem o alcance de 6 blocos. A voz depende do pipeline existente e do alcance sonoro.
- O Manus recebe o texto endereçado e dados de jogo (vida, posições no Minecraft, mochila, estado). Ao habilitar, o dono consente com esse envio; mensagens de outros jogadores não são enviadas. Sem conectores externos, sem pesquisa automática, sem execução arbitrária.
- Cada resposta pode escolher uma ação e manter um objetivo com continue_after=true. Após a operação ficar ociosa, o mod devolve fatos atualizados e resultados observados ao mesmo agente, sem repetir o pedido do jogador. Isso permite encadear aquisição, entrega e outras operações suportadas. Alpha.21 acrescenta visão de primeiros blocos atingidos pelos raios e entidades visíveis, equipamentos, navegação para coordenadas, rotação, quebra exata de blocos conhecidos e colocação individual de tábuas de carvalho ou pedregulho. Não há ainda execução genérica de farms complexas, iniciativa remota ociosa ou ferramentas físicas de todas as mecânicas. Não é IA local.
- Coleta por ID de item usa a mesma transação e proteção de identidade do coletor antigo. Exige item realmente oferecido, visível, ao alcance e compatível com a mão secundária. Não recolhe pilhas de terceiros.
- Timeout de 150 s; sem reenvio automático e sem confirmação automática de solicitações externas. Uma tarefa remota em andamento pode continuar após sair do mundo. A saída antiga não executa ações no novo mundo.
- max_turns_per_session=0 desativa o antigo limite arbitrário de consultas; se configurado com valor positivo, limita consultas na sessão. max_chain_steps=8 é o limite inicial configurável (1–64) para decisões encadeadas por objetivo, não um teto financeiro. A franquia de créditos é definida pelo Manus. ElevenLabs separado. O primeiro experimento não deve habilitar cobrança adicional.
- Este código ainda requer compilação oficial e teste real de API/Android. A conta e a chave do proprietário não foram usadas durante a implementação. Não há SMOD certificado desta revisão.

Documentação: https://open.manus.ai/docs/v2/task-lifecycle e https://open.manus.ai/docs/v2/structured-output .

## Empacotamento Alpha.21
No checkout real, execute `python3 scripts/package-source.py` para criar `dist/Mira-Manus-Preview8-alpha21.smod` e verificar cada entrada. Isso produz apenas o pacote de fontes, não comprova compilação. Execute `bash scripts/dev.sh apicheck`, `bash scripts/dev.sh unit` e o build oficial com SDK quando disponíveis. O pacote antigo Alpha.20 não contém as mudanças.
