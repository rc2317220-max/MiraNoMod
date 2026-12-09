# Mapa atual de desenvolvimento (2026-12-09)
Base auditada: 64134cb84f99a434f96719bd182ae2eed1263563. Este mapa é ponto de partida, não certificação ou restrição. Leia o código vigente para confirmar cada comportamento.
| Área | Arquivos centrais | Situação / oportunidade |
|---|---|---|
| Integração Starling | src/lib.rs, body.rs, identity.rs | entidade customizada, hooks e identidade candidatos; validar ciclo de vida e APIs |
| Cognição | brain.rs, routine.rs, experience.rs, strategy.rs | decisões e experiência ainda parcialmente isoladas; integrar aprendizado, objetivos, habilidades composicionais |
| Linguagem | dialogue.rs, language.rs, craft_request.rs, materials.rs | parser contextual com legado fechado, vocabulário de crafting por dados; ampliar semântica |
| Conhecimento | knowledge.rs, slot_knowledge.rs, dynamic_craft.rs, knowledge/strategy.tsv | planejamento multietapas e alternativas; catálogo externo ainda necessário; API ativa/reload e desempenho pendentes |
| Ações e inventário | pack.rs, handover.rs, pickup.rs, mining.rs, building.rs, storage.rs, work.rs | caminhos físicos e transações candidatos; muitos materiais/ações ainda fixos |
| Percepção e navegação | perception.rs, survey.rs, spatial.rs, landmarks.rs, navigation.rs, survival.rs, defense.rs | observação e memória; ampliar cobertura e generalização |
| Engenharia | engineering.rs, engineering_host.rs, construction.rs | projetos paramétricos e hipóteses de farms; execução ampla pendente |
| Voz | voice.rs, voice_client.rs, voice_elevenlabs.rs, voice_text.rs | ElevenLabs PCM, worker, cache e prefetch; opt-in, voz/chave privadas; verificar TLS, tipo PCM, latência e engasgos |
| Visual | visual.rs, animation.rs, mesh_generated.rs, assets/, data/ | OBJ/texturas runtime presentes; melhorar animação, UI, equipamento e fidelidade |
| Testes | scripts/test-core.sh, src/*_tests.rs, tools/test_prepare_knowledge.py | evidências históricas, não resultado do HEAD; testar mudanças |
Os últimos avanços de crafting e voz não foram compilados no Android nesta sessão. Não existe evidência atual de build ARM64/SMOD funcionando. O SDK, NDK, fontes da engine e catálogos 26.3 não estão versionados; veja FERRAMENTAS.md. O arquivo de configuração ElevenLabs nunca deve conter credenciais no Git.
Prioridades sugeridas, não uma ordem: conseguir validação do código e corrigir erros; tornar dados e ações genéricos; integrar percepção/planejamento/aprendizado; melhorar voz e frametime; ampliar todas as habilidades. A autonomia técnica permite trabalhar em qualquer área e reorganizar todo o projeto.
