# Audit 026 — beta.22 source

Beta.22 is the set `b22h` over the beta.21 defaults (`scripts/PLAY_AMD.ps1`).

- **Its own switches:**
  - `VICTORY_LOD_SCALE=1`, which now writes the title's derived detail distance (`clamp(s,0,1)*950+50` m) and not only the scale;
  - `VICTORY_SMALL_CULL=1.35`;
  - `VICTORY_VEHICLE_LOD_BIAS=0.5`;
  - `VICTORY_GRASS_SHADOWS=0`;
  - `VICTORY_TITLE_QUALITY=textureQuality=2,treeQuality=2,imposterQuality=2`;
  - `VICTORY_TITLE_SETTINGS_PROBE=1`, which logs the live levels.
- **Also on:**
  - `VICTORY_RANGE_ALLOCATOR_FIX` (retail executable only);
  - `VICTORY_SEND_TRIM`;
  - `VICTORY_POOL_TIGHT_ALIGN` (inactive where the host reports tier 0);
  - the pipeline library saved on a timer and before a host failure;
  - a late texture upload kept dirty;
  - the river flow map copied back.
- **Selectable:** the F1 FPS limit, INTERIOR LIGHT (`VICTORY_AMBIENT_FLOOR`) and AMD FSR VERSION (`VICTORY_FSR_VERSION`).
- **Kept as they were:** ray tracing and the named sets (`b19*`, `b20*`, `b21*`, `b22*`) keep their own values. `b21m` now gets its 0.5 detail distance for real.
- **Release executable:** a new build of the signed source, so its SHA-256 differs from the test builds'.

## Sources

- VIctory-xmem `df5e808` (detail, cull, vehicle LOD) and `95966c7` (RAGE 9 switches: in the code, off), `48c465c`/`ba02ef7` (memory ports).
- ReVictory-RDNA3 `ee24708` (detail sites) and its PC_QUALITY values.
- ReVIctory `78d9dcb` (zeex64, title quality levels) and PR #84 (river flow map).

All of these are GPL-3.0-or-later. Nothing comes from withdrawn repositories, and `VICTORY_SERIES_S_LARGER` stays out. Credits are in [PROVENANCE.md](../PROVENANCE.md).

## Rules kept

- Every new piece is behind its own switch and off until a set names it.
- Each of the 20 new code sites is byte-compared with the retail executable 1.0.2.1 before it is written, and left alone otherwise. Each one logs a line.
- No HLSL, root-signature or shader-cache-key change in the defaults.

## Tests

- `scripts/VALIDATE_SOURCE.ps1` (rustfmt, privacy scan, selected library tests, launcher tests), run from a clean tree.
- `cargo test -p victory-loader`: 77 + 2 + 1 passed.
- 55 launcher-script cases pass, including that the default run equals `-Experiment b22h`.

## Sessions

2026-12-05, Ryzen 5 3600X + RX 9060 XT 16 GB, Series S + FSR quality + frame generation 2X, about 3 minutes each:

- `b22a`-`b22d` (texture queue and title priority): no visible or FPS change.
- The log showed that the beta.18 detail value 0.5 never reached the title's distance.
- `b22f` (detail 0.85, cull, vehicles, grass): real FPS per draw band 24.2 / 19.9 / 15.6 / 12.0 (1-3k / 3-5k / 5-8k / 8k+), against beta.21's 23.8 / 18.7 / 14.1 / 9.3. The tester said "FPS much better". The probe showed Series S running texture/tree/far-tree levels 1/0/0.
- `b22g` (levels 2/1/1): far trees still soft.
- `b22h` (detail 1, levels 2/2/2): 23.0 / 18.4 / 15.4 / 13.6, far trees "a bit better". With the Series X 1080p + FSR picture, far trees looked "much better", at 12.7 real FPS median.
- 0 errors in every run.

## Open

- Far trees are still somewhat soft at the Series S picture's 1280x720.
- The other RAGE 9 switches are unmeasured and stay off.
- The meaning of the title quality levels above those measured is unknown.

## Not verified

- Long sessions.
- 8 GB cards with the higher quality levels.
- NVIDIA and Intel cards.
- The generic build in game.
- Other PCs.
