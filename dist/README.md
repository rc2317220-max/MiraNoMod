# Mira Manus — Alpha.27

Install only Mira-Manus-Preview8-alpha27.smod; rebuild the instance in Starling Preview 8 / Minecraft 26.3. This is a source SMOD, not a validated native binary.

Alpha.27 removes the silent offline dialogue fallback; all addressed chat enters the remote queue, apart from first body awakening. Config uses the actual server config directory. Save both API settings with "Salvar tudo e voltar"; Testar API Manus is read-only and the result appears when pressed again. Set steps to 0 for no configured chain ceiling. In game, [Manus] API confirmou means the provider accepted the actual message. System errors are explicit, not fabricated Mira replies. Only the authorized owner is allowed; dedicated server requires server-owner.txt and server-side config. Voice waits for complete PCM, with a longer network timeout. Generic inventory, panoramas and registry block placement are implemented. Native action coverage remains incomplete.

No ARM64 compilation or live API test performed in this session; package integrity is verified separately. No credentials bundled.

Alpha.27 fixes E0499 in cloud_dispatch by computing the diagnostic before borrowing the server host for reply. No runtime or compiler validation performed in this environment.

Alpha.27: read-only recovery after confirmed delivery, fresh connections, smaller event pages, direct assistant JSON with matching nonce, endpoint-specific errors. No automatic resend or offline AI. Added regression tests, not executed here.

Alpha.27: generic panorama survey, dense rays, exact stop, queued requests, stale worker cleanup, uncertain-send nonce recovery, JSON in prose, adaptive event page size, voice worker recovery. No Rust compilation or runtime tests performed here.
