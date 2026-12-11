# Changelog

## V2.1.0 - 2026-12-12

- Engine V2.1.0 (build commit `252ecae0`, source release `a86d67cc`): the only recommended release; V2.0 and earlier are pre-releases.
- Measured on one PC (Ryzen 5 3600X + RX 9060 XT, 2560x1440, FSR 4.1), V2.0 -> V2.1: light 27.6-31.2 -> 32.8, medium 23.7-25.0 -> 28.3, dense 19.5-20.8 -> 25.2 (few windows), 8,000+ draws 17.1-17.3 -> 19.6 (few windows). Graphics memory peak 94-95% -> 65%. Frames over 50 ms 875-1,355 -> 170. 0 hangs, 0 errors; longest stable run 22 minutes. Not a promise for other PCs.
- CPU work: per-thread queues, dedicated main thread, larp #4169, #4371, #4448, #5409, #4620, vodka CPU ports, libdeflate 1.27, framepace #153.
- AMD-only shader improvements (framepace #154, #155, #157), VRAM control, HDR10, FSR 4.1 with frame generation.
- Automatic dependency check with pinned SHA-256 (`scripts\CHECK_DEPS_AMD.ps1`) and a self-contained ZIP; Bogdy Menu (F2) stays an optional launcher toggle.
- NVIDIA remains a separate experimental path, untested on NVIDIA hardware.
- Known: the first start prepares shaders and takes a long time (about 40 minutes on the test PC); far-distance blur (trees) is not fixed.
- Notes: https://github.com/ByBogdy/victory-bogdy/releases/tag/v2.1.0 and `docs/releases/v2.1.0.md`.

## Launcher 1.4.1 - 2026-12-10

- Fixes "Missing DLLs" when playing V2.0: after installing V2.0 and before Play, the launcher downloads the AMD FSR DLLs (official FidelityFX SDK, `fsr\`) from AMD and Microsoft's `D3D12Core.dll` (DirectX Agility SDK 1.620.2, `D3D12\`) from Microsoft, beside `victory-amd.exe`, and verifies them against pinned SHA-256 values.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.4.1

## V2.0 and Launcher 1.4

- AMD Radeon gameplay-tested path and an experimental NVIDIA GeForce path with GPU detection and manual selection.
- Live keyboard and controller prompts, configurable vehicle camera centering, and an optional AMD Nitidez profile.
- A Radeon route measured 23.05 V2.0 vs 20.88 V1.8 real FPS at 6,000–7,999 draws per frame. Both measured 19.56 at 8,000 or more. Distant tree detail remains open.
- A bilingual performance report form accepts sanitized text, logs and images.

## Launcher 1.3.0 - 2026-12-10

- Play page: HDR switch (automatic when Windows shows the display in HDR) and an Image quality choice (Performance with AMD FSR, Quality at native resolution), next to Frame generation and Ray tracing.
- From V1.8 the Play choices reach the game through `VICTORY_LAUNCHER_SWITCHES`; before, the start script cleared the frame generation choice.
- Audit fixes: Play controls only for versions that take them; settings the F1 menu owns hidden on V1.7/V1.8 with a note; unused texture sliders and profiles hidden; install/uninstall refused while the game runs; Latest badge and new-version banner use the newest recommended release; failed installs leave no partial folders; reset covers the new choices; tables file and game folder validated.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.3.0

## Launcher 1.1.0 - 2026-12-08

- New BY BOGDY logo as the launcher icon.
- Storage page: the game's caches (engine shaders/pipelines, preload, old) with size, open folder and safe delete (game closed, after confirming); saved games folder with open, backup to a ZIP (Documents\BY BOGDY Backups) and restore (current saves backed up first); the F1 settings folder.
- x86-64-v3 ZIPs (V1.4 and newer) installed, with a warning before PLAY if the processor lacks AVX2/BMI2/FMA; FPS cap shown only for versions that apply it; missing required DLL named before PLAY.
- 1.0.0 offers the update itself.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.1.0

## V1.8 (1.8.0) - 2026-12-10

- Recommended release with V1.7: the launcher lists only V1.8 and V1.7 under Releases; V1.6, V1.5 and older are Betas.
- Automatic HDR10 (when Windows shows the display in HDR; F1 "HDR" = off). Black screen fixed: the HDR scene plane is the base and FSR frame generation is told PQ.
- F1 "Upscaler mode" gets `native` (Quality picture mode). Default stays FSR.
- VRAM saving by default on 8 GB cards or less (kept mips 1024 MB, 88% target, texture heap best fit; `VICTORY_VRAM_SAVING=0/1`).
- FPS mode in F1 (off/on/max, off by default). Stability ports: larp #4630, #5006, #5007, scalar code panic, negative ray TMin.
- The launcher's Play choices reach the engine (`VICTORY_LAUNCHER_SWITCHES`); before, the start script cleared them.
- FPS same as V1.7 (RX 9060 XT + Ryzen 5 3600X): 19.4 at >8k objects (V1.7 18.9), ~29 in mid zones with FSR, 21-22.5 native.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.8.0

## V1.7 (1.7.0) - 2026-12-09

- Recommended release, with V1.6 and V1.5: all three are under Releases in the launcher.
- Intel XeSS frame generation as an optional generator (F1 "Frame generator" = `xess`, next start; F9 shows a FRAME GEN row). AMD FSR stays the default. 2x, the most AMD cards offer. Intel's `libxess_fg.dll` and `libxell.dll` ship unmodified in the package's `xess` folder with Intel's licence.
- F1 without NVIDIA-only rows (Reflex, NVAPI CVV, DLSS choices); FSR is the default upscaler and frame generator.
- Manual port of larp #4434: compile workers no longer start two pipelines with the same new shader at once (`BOGDY_COMPILE_DEDUP=0` off).
- RX 9060 XT + Ryzen 5 3600X, 1440p, max quality, FSR 4, 3-4 minute sessions: 48.4 / 27.8 / 24.7 / 22.6 / 18.9 FPS at <2.5k / 2.5-4.5k / 4.5-6k / 6-8k / >8k objects with FSR FG; 54.3 / 27.7 / 25.6 / 23.3 / 18.7 with XeSS FG. V1.6 (10 minutes, other route): 46.8 / 26.4 / 23.2 / 20.5 / 19.0.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.7.0

## V1.6 (1.6.0) - 2026-12-09

- Recommended release, with V1.5: both are under Releases in the launcher (V1.4, V1.3 and older stay under Betas).
- Title thread priority cap on by default (`BOGDY_TITLE_PRIO_CLAMP=0` = V1.5): frames over 50 ms 2% in a 4 minute test against 13-28% in the other variants.
- Object detail distance seed 1.5 (was 0.75): trees, objects and NPCs appear farther; costs FPS in empty streets (F1 "Object detail distance").
- Less CPU: cheaper title wait spin, global table recheck, DSP real FFT and silence skip (52.8 to 8.8 us a block), cheaper bind.
- larp ports #687, #1256, #3986, #1434 and the water shader; larp-amd compiler guard, atomic placement budget, tile mapping order, readback barriers (phone photos); MiniXS opt-in switches. larp bufobj rewrite tried and reverted. Credits in docs/PROVENANCE.md.
- RX 9060 XT + Ryzen 5 3600X, 1440p, max quality, RT on, FSR 4 quality + FSR FG, 10 minutes: 26.4 / 23.2 / 20.5 / 19.0 FPS at 2.5-4.5k / 4.5-6k / 6-8k / over 8k objects (V1.5: 25.1 / 22.3 / 15.0 from other sessions).
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.6.0

## V1.5 (1.5.0) - 2026-12-08

- Recommended release (since V1.6 it shares Releases with V1.6; V1.4, V1.3 and older are under Betas).
- AMD FSR 4 frame generation swap chain on by default on RX 9000 (larp-amd #622 flicker fix ported): frames shown late 5-6/s -> 0.
- Quad-mask pipeline variants kept only when drawn (about 16,500 fewer PSOs, -1.2 to -1.5 GB VRAM), smooth kept-texture trim, empty texture heaps released: no mass texture drops.
- larp ports #3700, #3571, #3568 (part; wide coalescing off), #3569 (opt-in), #3629 (opt-in), #2282, #3033, #3043 (part). Credits in docs/PROVENANCE.md.
- RX 9060 XT + Ryzen 5 3600X, 1440p, max quality, RT on, FSR 4 quality + FSR FG: stutters over 100 ms 0.9% -> about 0.2%; light scenes 22.2 -> 24-25 FPS, medium 18.8 -> 22-23; very dense traffic similar to V1.4.
- Bogdy Menu 0.3.0 (loads again, black and gold notifications, new logo). New logo on the website and README.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.5.0

## V1.4 (1.4.0) - 2026-12-08

- Recommended release. Object detail distance held for the whole session, 0.75 by default (larp #1937, VIctory-Hydra places); 0.85 and 0.9 added in F1.
- Less submit CPU work (larp #3570, #3326, #3035, #3072), frame generation pacing and the FSR flicker fixed, a DirectStorage store per build, shader and crash fixes from larp and larp-amd.
- Same traffic area on RX 9060 XT + Ryzen 5 3600X: 19.0 FPS average, p10 14.6 (V1.3: 16.5, 12.9).
- `x86-64-v3` ZIP: any Ryzen, Intel since Haswell.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.4.0

## Launcher 1.0.0 - 2026-12-07

- A new dark design on every screen; switches and the mod menu choice work from the keyboard. Same features as 0.5.0.
- Download: https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.0.0

## Bogdy Menu 0.2.0 - 2026-12-07

- Phone Remote (VIctory-AMD only): control the menu from a phone on the same Wi-Fi through a QR code. Off by default.
- Scenes and a Cinema Camera.
- Download: https://github.com/ByBogdy/bogdy-menu/releases/tag/v0.2.0

## V1.3 (v1.3.0) — 2026-12-07

Texture and picture release on V1.2. FPS about the same: one session of about 7 minutes, median 24.1 and p10 19.5 in a heavier scene (V1.2: 25.5 and 20.8). One session on one PC: not proven.

### Changed

- BCPack textures unpack with AVX2 (`LARP_BCPACK_SCALAR=1` goes back).
- Tree, imposter and small-object settings are no longer forced; the title's loading threads run below normal.
- Shadows and reflections default to medium, long shadows off (only for settings left at default; F1 raises them).
- CPU savings switched on by the start script, and further ports from larp.

### Added

- FPS caps of 120 and unlimited in F1; a message naming missing game libraries.

### Fixed

- Texture row reads, hair shadow masks, an AMD shader compiler crash, an RX 6000 world-entry crash (larp-amd; not tested by us). Credits in `docs/PROVENANCE.md` on `engine/v1`.

## V1.2 (v1.2.0) — 2026-12-07

Performance release on V1.1. Test PC (Ryzen 5 3600X + RX 9060 XT): one session of about 10 minutes, median 25.5 FPS and p10 20.8 (V1.1: 21.7 and 15.5 in a heavier scene). One session on one PC: not proven.

### Changed

- Recording, frame and submitting threads run above normal; the title's idle and lowest threads at highest (`LARP_RECORD_PRIORITY=0`, `LARP_TITLE_PRIORITIES=below` go back).
- mimalloc is the heap of our own code (`VICTORY_MIMALLOC=0` goes back).
- Less CPU work per frame: vector small copies, fewer clones and atomic counters, repeated fixed-function calls skipped, pipeline workers raised while a draw waits.

### Added

- Off-by-default switches for further testing, and a log line with the switches in effect. Credits in `docs/PROVENANCE.md` on `engine/v1`.

## V1.1 (v1.1.0) — 2026-12-06

Improvement update on v1.0.1. Test results: Test PC (Ryzen 5 3600X + RX 9060 XT, 16 GB): one 14-minute session in the world, no GPU hang, median 21.6 FPS and p10 15.5 (v1.0.1: 20.0 and 13.8). One session on one PC: not proven.

### Added

- Bogdy Menu 0.1.1 bundled in `mods\`; launcher 0.5.0 installs it from the version, with no download.
- Clear message and exit code 78 on graphics cards without mesh shaders or enhanced barriers (RDNA 1); set `BOGDY_ALLOW_UNSUPPORTED_GPU=1` to bypass.
- New default settings when no `settings.ini` exists: 2560x1440, full screen, FSR quality, sharpening 1, 60 FPS cap.

### Changed

- GPU residency priority is opt-in (`LARP_RESIDENCY_PRIORITY=1`); on by default it stopped the start on an RX 9060 XT. Placed-resource discard is opt-in too (`BOGDY_PLACED_DISCARD=1`).
- Product name BY BOGDY 6 PC EDITION in the window, F1 menu and launch banner.
- Ported fixes (credits in `docs/PROVENANCE.md`): particle interpolation, send-once per submission, views table lock, DStorage handles and staging, thread priorities, placed-view rebuild, kept-mips cap.

### Known

- The first start takes long again: shaders are translated again.

## v1.0.1 — 2026-12-06

Fix update for V1. Test results: Test PC (Ryzen 5 3600X + RX 9060 XT, 16 GB): one 23-minute session (about 18-20 min in the world), no GPU hang, normal exit, median 22.9 FPS. The in-world hang is not yet proven fixed with longer sessions. ZIP: victory-bogdy-v1.0.1-windows-x64-znver2.zip, SHA-256 64d040937742751065d91d8b2f4ba721cbf3e71911e53df2eda4c7dae396aec9.

### Fixed

- In-world GPU hang on RDNA 4 and RDNA 2 (`device removed` / `device hung`): on AMD, pixel programs read an unmarked heap index once per wave (compute programs keep each lane's own index); heap indices are marked non-uniform in one compute program on RDNA 2; sampler records in list slots get a null view; unfilled indirect records run empty and mesh dispatches are capped. Aims to stop the hang; not confirmed fixed.
- The window should no longer turn white with "Not responding" while pipelines are made; the loading screen stays visible.
- With the opt-in pipeline wait budget (`BOGDY_PIPELINE_WAIT_MS`), one-time lighting lookup passes and the characters' decoration pass are no longer lost for good when their pipeline is late. The default path is unchanged.
- Truncated pipeline stream descriptions are rejected instead of read.
- GPU readback keeps separate write ranges of a buffer apart, so it no longer overwrites bytes the CPU wrote between them.
- Keeps the last complete save when the newest one is torn, and the last complete texture when a mip upload fails.
- Native pipeline blobs are tied to the GPU and driver, so a driver or card change no longer reuses stale ones.
- On PCs with an integrated and a dedicated GPU, the game picks the high-performance card (`BOGDY_ADAPTER` overrides it).
- Panels in the overlay keep their shape on monitors that are not 16:9.

### Changed

- Cards with up to 8 GB get a smaller texture streaming budget automatically when the game is started with `scripts\PLAY_AMD.ps1` or the launcher (`VICTORY_STREAM_BUDGET_MB` overrides it).
- The first start after updating makes shader translations and driver pipeline blobs anew once, so it takes longer.
- Pipeline preparation runs compute pipelines first and uses more workers at the menu, capped by the PC's RAM.
- New dark look for the F1 menu, F9 overlay and pipelines card.
- The log now names the GPU removal reason, card, driver and memory, also before a `WaterTarget` stop, and warns that custom resolutions are unsafe on executables other than the supported one.

### Added

- Switches for testing: `BOGDY_TITLE_WATCHDOG=0`, `BOGDY_HEAP_NONUNIFORM`, `BOGDY_HEAP_FIRST_LANE`, `BOGDY_FSR_FG_VERSION`, `BOGDY_HEAP_MB` and others. See [troubleshooting](docs/TROUBLESHOOTING.md#crashes-and-exit-codes-v1).

## Easy startup and beta.4 gameplay audit — 2026-11-28

- Added English/Spanish beginner guides with separate runtime/game folder layouts, full ZIP download, PowerShell/SDK/external BCPack configuration and common error messages.
- Reproduced the no-argument EXE help/exit-2 behavior; published release-page instructions without changing historical binary assets.
- Recorded beta.4's operator around20-FPS report, normal 4m41s closure, variable-workload capture and delayed/missing-texture findings in audit 006. No complete-rendering or prolonged-stability claim.

## Beta.4 landing documentation — 2026-11-28

- Point the English/Spanish landing pages to beta.4's exact compiled source/hash and verified compiler reproduction, visible identity and preparation results.
- Preserve beta.3's separate gameplay/crash evidence and all unverified stability/FPS limits. No experimental runtime promotion to main.

## Current experimental README update — 2026-11-28

- Updated English/Spanish landing documentation with beta.1/2/3 releases, actual FPS observations, texture/stability limits and beta.3's later crash.
- Added save-write/preparation evidence, current experimental source links and paired public update0014. Main's runtime is unchanged; no new stable build or measured speedup.

## Unreleased — 2026-11-28

### Implemented

- Independent VIctory Bogdy source repository and GPL-3.0-or-later license.
- Dependency-free frame-time statistics, CPU-aware resolution policy and comparable-benchmark promotion logic.
- Five passing unit tests, format and lint checks.
- Source/privacy checks and PowerShell parsing before publication.
- Repository-local automatic publication after successful validation; independent GitHub Actions checks.
- Separate Spanish and English Discord notifications with mentions disabled and the webhook stored as an Actions secret.
- English/Spanish installation and update instructions, architecture, provenance, legal/asset policies, contribution templates and continuation rules.
- Public project Discord: <https://discord.gg/Q2qbVBvW9c>.

### Verified limits and resolved setup issues

- GitHub initially rejected workflow upload without `workflow` scope; authorization was corrected and the source push then succeeded.
- Independent validation and both Discord notification requests completed successfully in run `46088958891`.
- No playable runtime, FSR, Frame Generation or gameplay FPS result is claimed.

### Next

- Review and select a reference runtime, preserve its provenance and prepare the first reproducible runtime build and controlled launch test.

## Experimental runtime integration — 2026-11-28

- Imported attributed DexNom source at the pinned commit into a separate runtime workspace.
- Added the actual victory-amd Windows binary target and original frame-statistics command integration.
- Built the first optimized Zen 2 application; help, authorized image inspection and mapping/import binding returned success with zero missing imports. Title code was not executed.
- Removed embedded BCPack table data and automatic active-entitlement assertions. Added explicit external-data test annotations.
- Selected checks: original policy tests, 22 synthetic format tests, inactive-entitlement regression and command integration passed. Eight format tests remain explicitly omitted.
- Added traceable build/release scripts, private launcher logging and notices for 85 dependencies.
- Found an embedded developer workspace path in an unpublished draft binary; removed the production compile-time path and added binary path scanning and private symbol-path handling.
- Source-directory markers continue to protect game-derived output paths.
- Corrected a publication-guard false positive: reviewed Markdown notes under docs/releases are allowed; root binary-release folders and binary extensions remain blocked from source Git history.
- Actual gameplay, FSR/FG and FPS remain unverified. First distribution is an experimental prerelease.

## First actual startup audit

- Published v0.1.0-alpha.1 and preserved its clean source/build identity.
- Recorded menus/loading near 30 FPS followed by severe multi-second stalls, pipeline backlog and texture/memory pressure. Sustained gameplay was not verified.
- Added a sanitized report, explicit operator-observation limits and independent process-counter aggregates. No raw logs or personal paths are uploaded.
- Documented where release users and source builders specify the build directory, runtime executable and game directory.
- Prioritized NVIDIA-reference shader/PSO preparation and portable resource management for the next AMD experiment.
