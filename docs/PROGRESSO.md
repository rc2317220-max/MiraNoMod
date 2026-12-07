# Progresso permanente — Mira

## Fundação e documentação
- [x] Repositório oficial publicado: rc2317220-max/MiraNoMod, main.
- [x] Fontes Rust R01 e documentação inicial publicadas.
- [x] Pin de referência e infraestrutura documentados (autenticação SDK ainda pendente).
- [x] Plano Diretor V3.0 substitui versão anterior.
- [x] README, AGENTS, backlog e cobertura alinhados à especificação V3.0, sem promover pendências a concluídas.
- [ ] Completar importação remota: OBJ, atlas/texturas, GLB e editáveis R08, ferramentas e evidências ausentes.
- [ ] Autenticar SDK da revisão oficial (DNS bloqueou tentativa anterior).
- [ ] Reexecutar 19 testes históricos R01, validar build ARM64 e carregar no mundo descartável.

## Migração e próximos gates
- [ ] F00 — auditoria de template zombie, API real, identidade, inventário, chat, PCM e bridge; baseline e lista de bloqueios.
- [ ] F01 — corpo persistente e primeiro despertar gratuito por UI; sem duplicação.
- [ ] F02 — remover todos comandos do mod; filtro exato @Mira; linguagem e contexto.
- [ ] F03 — voz feminina offline e caminho PCM.
- [ ] F04 — receber ferramenta, coletar e entregar quantidade exata; inventário e transações reais.
- [ ] F05 — HP, fome, saturação, equipamentos, Token (nova receita e recuperação).
- [ ] F06 — memória longa, posições, relações e migração.
- [ ] F07–15 — navegação, habilidades, estratégia, combate, personalidade, engenharia, UI, multiplayer e validação conforme plano.

## Histórico e evidências
R01: 19 testes de núcleo registrados historicamente; não reexecutados nesta revisão. Check de API não equivale a build. Tentativa oficial SDK falhou no DNS. Sem SMOD ARM64 oficial ou teste in-game comprovado. A documentação anterior registrava importação de 65 arquivos e preservação R08 no pacote de origem; isso não prova presença integral no remoto. Preservar histórico Git e arquivos existentes.

V3.0: revisão normativa exclusivamente documental. O código legado (comandos /mira, receita antiga do Token, ausência de voz e de recuperação completa) não foi modificado. Nenhum teste novo ou implementação de gameplay declarada.

Próximo item concreto: F00 — localizar e completar arquivos R08 faltantes, conferir SDK/pin, auditar src/lib.rs e template de entidade, mapear operações reais de jogador, chat e áudio; registrar evidência antes de migrar corpo e comandos.
