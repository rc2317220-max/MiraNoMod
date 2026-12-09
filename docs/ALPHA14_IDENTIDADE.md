# Regressão alpha.13 — identidade e despertar

Relato in-game: anfitrião vivo rejeitado; /summon cria entidade visual sem identidade; interação informa perfil indisponível e chat não encontra corpo. O gate anterior combinava is_singleplayer_owner com server_max_players().is_some(), que exclui LAN; a API do pin documenta que abrir LAN não muda is_singleplayer_owner. Servidor dedicado sempre retorna false; exige UUID explicitamente definido pelo administrador em world/sunrise-mod-data/mira/server-owner.txt. Não usar nome, OP ou primeiro jogador como prova de posse.

Para teste integrado, aproxime-se do único corpo sem vínculo e envie @Mira, apareça. Se não existir corpo, use local seguro no Overworld. Um registro existente continua mandatório, reservas e marcas antigas permanecem protegidas. Não excluir arquivos do mundo para contornar falhas.

Fonte oficial: https://github.com/starling-client/starling/blob/7a34d592d5da792abe8a003eaab564f2711a83fb/crates/sunrise-mod-vocab/src/host/player_session.rs e host/players.rs, host/level_entities.rs. Sem compilação SDK/ARM64 nem teste de execução nesta alteração. O arquivo de progresso descreve os gates.
