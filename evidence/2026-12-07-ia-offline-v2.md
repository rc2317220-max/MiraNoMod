# Evidência — IA offline v2 (branch ia-offline-v2), 2026-12-07

Escopo: testes puros fora do jogo. Não é build Sunrise, ABI, SMOD nem teste in-game.

## Compilador
```
rustc 1.95.0 (59807616e 2026-04-14) (built from a source tarball)
binary: rustc
commit-hash: 59807616e1fa2540724bfbac14d7976d7e4a3860
commit-date: 2026-04-14
host: x86_64-unknown-linux-gnu
release: 1.95.0
LLVM version: 21.1.8
```
Pin do repositório: Rust 1.99.1 / 58cf8f9c35b355199727627d07ae34a4e2846d67 (diferente). scripts/test-core.sh oficial pararia em 'Rust revision mismatch'.

## Núcleo v2: rustc --edition=2024 --test src/core_v2_tests.rs
```

running 110 tests
test construction::tests::house_geometry ... ok
test construction::tests::disabled_executor ... ok
test construction::tests::no_breaking ... ok
test construction::tests::actual_completion ... ok
test construction::tests::exact_face_required ... ok
test construction::tests::observed_support_only ... ok
test construction::tests::conserve_materials ... ok
test construction::tests::incremental_confirmation ... ok
test construction::tests::cross_scope_confirmation_refused ... ok
test construction::tests::permission ... ok
test construction::tests::parse_language ... ok
test construction::tests::reach_required ... ok
test construction::tests::rejects_invalid ... ok
test construction::tests::stale_and_future ... ok
test construction::tests::retry_cap ... ok
test construction::tests::scope_and_emergency ... ok
test construction::tests::uncertain_result_stays_pending ... ok
test dialogue::tests::case_sensitive ... ok
test dialogue::tests::mention_alone ... ok
test construction::tests::unknown_is_not_air ... ok
test dialogue::tests::construction_requires_address_and_unambiguous_design ... ok
test dialogue::tests::negation_and_compounds ... ok
test dialogue::tests::no_unbounded_text ... ok
test dialogue::tests::identifiers_are_not_mentions ... ok
test dialogue::tests::continuation_needs_mention ... ok
test dialogue::tests::natural_modes_and_status ... ok
test dialogue::tests::mention_mid_sentence ... ok
test dialogue::tests::no_commands_or_system_prefixes ... ok
test dialogue::tests::punctuation_without_space ... ok
test language::tests::legacy_design_and_build ... ok
test language::tests::chained_requests_and_pronoun ... ok
test language::tests::answer_with_bricks_flips_composition ... ok
test language::tests::missing_info_becomes_questions_not_guesses ... ok
test language::tests::slang_typos_and_units ... ok
test language::tests::negation_and_modes ... ok
test language::tests::numbers_by_extenso ... ok
test language::tests::unaddressed_and_commands_are_ignored ... ok
test language::tests::plano_diretor_example ... ok
test language::tests::references_need_context ... ok
test memory::tests::episodic_is_bounded_and_keeps_salient ... ok
test memory::tests::episodic_queries_by_actor_and_place ... ok
test memory::tests::cbr_penalties_grow_and_decay ... ok
test memory::tests::cbr_retrieves_similar_valid_case ... ok
test memory::tests::old_memories_fade ... ok
test mind::tests::beliefs_are_bounded_and_forget_weakest ... ok
test mind::tests::belief_status_lifecycle ... ok
test mind::tests::confidence_decays ... ok
test mind::tests::curves_stay_in_unit_range ... ok
test mind::tests::critical_survival_breaks_commitment ... ok
test mind::tests::danger_selects_survival ... ok
test mind::tests::goap_budget_is_not_impossibility ... ok
test mind::tests::cache_reuses_valid_plans_without_search ... ok
test mind::tests::goap_builds_tool_chain_from_nothing ... ok
test mind::tests::goap_asks_for_missing_knowledge ... ok
test mind::tests::htn_house_prefers_existing_material ... ok
test mind::tests::hysteresis_prevents_flapping ... ok
test mind::tests::locks_serialize_conflicting_skills_and_cancel_cleans_up ... ok
test mind::tests::htn_house_collects_material_then_builds ... ok
test mind::tests::incremental_repair_detects_world_change ... ok
test construction::tests::no_overlap ... ok
test mind::tests::player_claim_does_not_override_fresh_perception ... ok
test mind::tests::mind_plans_executes_and_learns ... ok
test mind::tests::mind_reports_blocked_when_no_adapters ... ok
test mind::tests::htn_farm_requires_seeds_and_water ... ok
test mind::tests::learned_penalty_changes_choice ... ok
test mind::tests::goap_reports_blocked_skills_instead_of_pretending ... ok
test mind::tests::phases_run_in_order_and_commit_on_evidence ... ok
test mind::tests::reactive_tree_preempts ... ok
test mind::tests::mind_gives_up_honestly_after_repeated_failures ... ok
test mind::tests::mind_survival_preempts_running_skill ... ok
test mind::tests::tick_budget_adapts_to_measured_speed ... ok
test mind::tests::mind_adopts_projects ... ok
test mind::tests::timeout_aborts ... ok
test mind::tests::sliced_search_matches_synchronous ... ok
test mind::tests::vetoes_are_hard_constraints ... ok
test mind::tests::wrong_evidence_retries_then_aborts_with_cleanup ... ok
test personality::tests::mood_changes_tone ... ok
test personality::tests::blocked_skill_is_refused_honestly ... ok
test personality::tests::accept_describes_intent_not_success ... ok
test personality::tests::asks_ambiguity_and_keeps_constraint ... ok
test skills::tests::catalog_covers_every_requested_skill ... ok
test personality::tests::negotiates_when_hungry_and_defers_on_threat ... ok
test personality::tests::unknown_world_fact ... ok
test mind::tests::goap_scales_batches_for_three_stacks ... ok
test personality::tests::unsupported_is_dont_know ... ok
test personality::tests::variation_without_immediate_repeat ... ok
test skills::tests::smelting_fuel_rounds_up ... ok
test skills::tests::apply_respects_preconditions_and_conservation ... ok
test skills::tests::everything_blocked_by_default ... ok
test skills::tests::stack_sizes_are_item_specific ... ok
test voice::tests::queue_priority_dedupe_and_interrupt ... ok
test voice::tests::normalize_text_and_coordinates ... ok
test skills::tests::specs_are_indexed_by_id ... ok
test voice::tests::question_raises_pitch_at_end ... ok
test voice::tests::spell_numbers_ptbr ... ok
test voice::tests::g2p_rules_ptbr ... ok
test voice::tests::timbre_is_clamped ... ok
test voice::tests::formant_vowels_have_distinct_spectra ... ok
test language::tests::understood_goal_is_plannable ... ok
test construction::tests::complete_shelter_in_order ... ok
test mind::tests::goap_long_horizon_obsidian_is_fast ... ok
test voice::tests::sweet_robot_shapes_spectrum ... ok
test voice::tests::sweet_robot_is_bounded_and_silent_on_silence ... ok
test voice::tests::ring_and_chorus_add_robotic_sidebands ... ok
test voice::tests::worker_streams_pcm_without_blocking ... ok
test voice::tests::piper_never_fakes_and_chain_falls_back ... ok
test mind::tests::htn_nether_backtracks_between_methods ... ok
test voice::tests::dsp_runs_far_faster_than_real_time ... ok
test voice::tests::worker_interrupt_stops_stream ... ok
test mind::tests::goap_respects_permissions_for_chest ... ok

test result: ok. 110 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s

```

## Legados (mesmo compilador)
```
brain: test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
dialogue_tests: test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
identity: test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
resources: test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

## Desempenho observado (debug, não benchmark)
GOAP: madeira → 10 obsidianas, plano de 27 passos, 247 expansões, ~2,6–3 ms.

## Inteligibilidade da voz de reserva (formantes)
Frase: "Oi! Eu sou a Mira. Vou pegar três stacks de pedra. A stack do baú é de pedra ou de tijolos?"
Transcrição automática (ferramenta de avaliação de desenvolvimento, não usada pelo mod):
- fonte por impulso: "Soprattutto queste stati fetra, a stat au paume fetra on ficiouns."
- fonte Rosenberg: "情報はみな、そう語る下士官が、アスタックカウンターを引けたのを指示します。"
Conclusão: não inteligível. A voz real depende do Piper via Sherpa-ONNX.

## SHA256 dos fontes
```
6665ff5eba648a92d2915fafb98a3fde9224903d404f6116a85d394fbaf4d7ad src/core_v2_tests.rs
b99225fc27cb38c123dc633a925be8b139e7627b6343a02fc5b1f715d709b4e9 src/skills/catalog.rs
1429541106eec7ad9bf1c85dabb778ffc174235d6912e98fcfa601fa642849ee src/skills/items.rs
fd061d4794ee5499efe7ce996716c173a4edb2e7ad0faef66428f064cc4f83da src/skills/mod.rs
0c6bb62ad8fec5b8ec1a04df31d10e000cbe326ace52449f407a1fd7e39d7d2f src/mind/beliefs.rs
0876b21843908f61fe5b57ed125838b2aee53044a87191fd80377b23e3523b97 src/mind/bt.rs
e156fabf964b04a515fffd421b2e537d5624be4be5359bece1b1d940fd812256 src/mind/goap.rs
879d43a8ab2b36f4a8e02ed43a2889cc73e1a57a4a180411211e355884b8c309 src/mind/htn.rs
96eb3981d61723ebce7028e09b004d0405974d664d888eab526efd0e230dddac src/mind/mod.rs
2bb47d1dda76b6065ff4d20ee79283e978cabe98314b54e6d41a0956db621c2d src/mind/reasoning.rs
1c550f72505ead9054d8de1b9b503a0122b9a0d2b182b5164ae8a6b836f6418e src/mind/tests.rs
e71e995ade863c545c2853a85efab3bfbfc1f106f933f8dc786ec52521ae647b src/mind/utility.rs
7902054da49f1cebe7194772d0b2623ff890b87fcfe1afe6ba5c7768706ff576 src/memory/cbr.rs
bfa26eb38472fc8c5b19cf816c1ac130665581e7aa905475f520c38c0646c413 src/memory/episodic.rs
b1896b2136d79f78249afe3badc226e99d7f9d5028709be2209550b3eff98f19 src/memory/mod.rs
2feb9c349bc02111a049d6cc40e587bcf49b340e9aa68548f1c28a924ab16492 src/language/lexicon.rs
40ed10d05e0748c7e319fb58ce40977956a57301c221f00ad2b51fc4cb89c831 src/language/mod.rs
3d02ddcad32c7b60d7d297112f90b96287e1e335bcb75dd36f13303bcbe05449 src/language/tests.rs
e79787a1b8b571750fc91686a8c64c09fde74cb5c3302afc871406161beca73c src/language/text.rs
48c74b4194f330f7756ef3a58deb32c5bd844395bbdcdb1664082e8ccd0929af src/personality/mod.rs
875ac0df4e72a8bf5777b8a12219d782351aef186f5b040ad707134bd8611bbe src/voice/dsp.rs
a859fefd1f086aeb1b7ddde87f9ad770799626446e20ccadaaa57fda83295c82 src/voice/engine.rs
6c6d55bf63f589d2aec4ce7780383804c5c9841c309b0a2ad09fbf9a6c022110 src/voice/g2p.rs
d1ca3831f1ffb809c9b4efc1b5df423d5e37ae40422525e2962b5f9236f58dd1 src/voice/mod.rs
0b3a42271887bcd80afe230938e21982e23623a807eb740c821cb0ae3f373164 src/voice/normalize.rs
e098f325b20ebbdeb09e29ea4ebce500032826e567c0aedad0be87b4975ce399 src/voice/queue.rs
bcf1f97d3394b78c32f57fc3d60a5ec2551719100f697b00c2b469390700be67 src/voice/synth.rs
d8a4667b518fdda2737ce107ff3aff5a9df3b6fd4def80083845afd7c89ea69a src/voice/tests.rs
71355a10635d41c4e0cbe1b16903dbeeae54648b7144304e02e3a36c49eda8d2 src/dialogue.rs
```
