# Agente de engenharia da Mira

Dois adaptadores para o mesmo objetivo de desenvolvimento, fora do runtime Android:

- GitHub Copilot: `.github/agents/mira-cognition.agent.md` (leitura, busca, edição e terminal). O perfil deve estar na branch padrão para aparecer no seletor de agentes; este commit está na branch de integração. Copilot cloud agent/automations exigem conta elegível, habilitação e créditos. Não foi iniciada uma sessão, nem alterada a branch main.
- OpenCode: `scripts/run-mira-agent.sh` usa um modelo real escolhido pelo operador e o modo não interativo. Cria checkout descartável, executa rodadas consecutivas, valida caminhos e registra commits locais e patches. Não é uma automação de horário. Não é uma hospedagem: requer servidor Linux/Codespace ativo, CLI OpenCode compatível e modelo autorizado. Não envia patches ao remoto automaticamente.

## Executar

Em um host dedicado sem credenciais de escrita GitHub ou segredos de outros projetos, com git, python3, GNU timeout e OpenCode instalado (https://opencode.ai/docs/), abra um checkout limpo da branch voice-elevenlabs-package. Escolha um modelo disponível com `opencode models`; confirme preço, limites, privacidade e autorização para enviar o código ao provedor antes de iniciar.

```bash
export MIRA_AGENT_MODEL='provider/model'
export MIRA_AGENT_OUTPUT="$HOME/mira-candidates"
export MIRA_AGENT_ROUNDS=4
export MIRA_AGENT_TIMEOUT=1200
bash scripts/run-mira-agent.sh
```

O exemplo não é um ID de modelo real; substitua pelo modelo autorizado. O script não escolhe modelo pago ou configura chaves. Cada sessão trabalha sobre os commits da anterior, sem aguardar uma hora. Para evitar despesas ou loops improdutivos, há limite de 12 rodadas por invocação, timeout de até 3600 s por rodada e parada sem mudanças/erro. A política do worker permite ferramentas de arquivos e nega shell ao modelo, por isso ele não compila sozinho nessa modalidade; use o Copilot com terminal ou valide o patch separadamente pelo CI existente. A política é defesa em profundidade, não sandbox de segurança: use uma máquina isolada sem segredos. Verifique se a versão instalada respeita OPENCODE_PERMISSION antes de fornecer código privado.

O resultado é `candidate.patch` / `candidate.mbox` e logs por rodada, em diretório separado. Revise os diffs, execute validação com o pin real da engine e aplique somente a uma branch candidata. O agente não altera main, não publica SMOD e não inicia Actions. Não considere logs de modelo evidência de teste. Se a execução parar antes de criar candidato, confira o status e os logs; arquivos não commitados não são aprovados.

## Hospedagem

Codespaces e CircleCI têm cotas e duração de sessão/job. Não são servidores gratuitos infinitos. Um servidor persistente pode invocar o worker repetidamente por um supervisor com orçamento e interrupção explícitos, depois de revisão das permissões. Não configurei nem iniciei um servidor nesta alteração. A automação recorrente do ChatGPT continua separada.

Referências: https://opencode.ai/docs/cli/commands/ ; https://opencode.ai/docs/permissions ; https://docs.github.com/en/copilot/how-tos/copilot-on-github/customize-copilot/customize-cloud-agent/create-custom-agents
