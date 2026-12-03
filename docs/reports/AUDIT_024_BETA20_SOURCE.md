# Audit 024 — beta.20 source

Beta.20 is the set `b20i` over the beta.19 defaults: `VICTORY_TEXSPK_PASS_MS=16`, `VICTORY_TWIN_JOIN=1`, `VICTORY_BC_HISTORY_REUSE=1`. Ray tracing and the named sets keep their own values. The release executable is a new build of the signed source, so its SHA-256 differs from the test builds'.

- **Sources:** Darner `ef01f05`, `bfc8c50`; MiniVI `80c97d4f`, `405926d6` (in part, off). Credits in [PROVENANCE.md](../PROVENANCE.md).
- **Tests:** the formats, gpu, hle, shader and loader library tests of the release chain, 51 launcher-script cases, and a unit test for the F1 menu's mouse buttons.
- **Sessions (2026-12-03, Ryzen 5 3600X + RX 9060 XT 16 GB):** `b20a` and `b20b` (grey screen at load: `VICTORY_QUIET_WAITS` dropped), `b20c` (better textures, some black buildings), `b20d`, `b20e`, `b20f` (black textures in front), `b20e` with texture room 88 (black textures unchanged; the room is not the cause), `b20h` (streaming threads at normal priority: flicker, black textures unchanged), `b20i` twice (no black textures seen).
- **FPS** (fit at 2,500 / 4,000 / 8,000 draws): `b20i` 23.1 / 17.1 / — (41 lines, under 4,700 draws) and 17.4 / 15.9 / 13.0 (12 lines); beta.19 defaults 22.3 / 18.5 / 12.7 (89 lines). Different routes.
- **F1 mouse:** written after a player's report, covered by a unit test, not played.
- **Open:** some flicker; texture room above 90 % filled a player's 16 GB card.
- **Not verified:** long sessions, NVIDIA and Intel cards, the generic build, other PCs.
