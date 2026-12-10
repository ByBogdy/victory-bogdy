# Changelog

## Launcher 1.4.1 — not released yet (test build, fix for engine V2.0)

- **V2.0 starts without manual steps:** the published V2.0 ZIP lacks AMD's FSR libraries (`fsr\amd_fidelityfx_loader_dx12.dll`, `..._upscaler_dx12.dll`, `..._framegeneration_dx12.dll`) and Microsoft's `D3D12\D3D12Core.dll` (Agility SDK 1.620.2), so PLAY said "Missing DLLs". The launcher now fetches them from their makers right after installing V2.0, and again before PLAY (and before `--play`) if any is missing: AMD's from FidelityFX-SDK commit 7539ae8b, Microsoft's from NuGet `Microsoft.Direct3D.D3D12` 1.620.2; every file is checked against pinned SHA-256 values (the exact files V2.0 was tested with), written through a part file and never over an existing one. Only V2.0.0 is repaired this way; other versions keep their own packaging. If a download fails the old question is shown.

## Launcher 1.4.0 — not released yet (test build, for engine V2.0)

- **AMD / NVIDIA beside PLAY:** a two-way choice, pre-selected from the PC's own adapters (DXGI; the AMD or NVIDIA card with the most dedicated memory, so the discrete one on a hybrid laptop; Microsoft Basic Render is ignored) and kept in the launcher's settings. A choice that matches no card found shows a warning but is allowed. A start sends `GPU_VENDOR=AMD|NVIDIA` in `VICTORY_LAUNCHER_SWITCHES` only when the version's `PLAY_AMD.ps1` names `GPU_VENDOR`; with V1.8 and earlier the page and the start are exactly launcher 1.3.0's.
- **AMD profile:** Nitidez selects the tested sharper texture bias and disables convolution reverb for that start. Standard leaves both choices to the runtime. This control is available when the installed V2.0 start script supports it.
- **Vehicle camera:** the Play page can use the in-game setting or override it with Auto, On, or Off on supported V2.0 versions.
- **NVIDIA panel:** the AMD-only frame generator choice (AMD FSR / Intel XeSS) is replaced by NVIDIA's: the F1 menu's (default), Off, DLSS Frame Generation 2X (RTX 40 on), DLSS multi-frame 4X (RTX 50), or AMD FSR Frame Generation 2X on RTX 20/30 and older; sent as `FRAME_GENERATION` (and `FRAME_GENERATOR=fsr` only where the script takes that key). "Upscaler: DLSS / FSR" with the DLSS files' status; picture and quality labels say DLSS/FSR; Reflex is pointed to F1. HDR, ray tracing and Calidad/Rendimiento stay.
- **Download DLSS (NVIDIA):** after showing NVIDIA's licence, NVIDIA Streamline v2.14.16 is fetched from NVIDIA's own GitHub release (only the needed entries, by HTTP ranges, about 36 MB; the whole archive if ranges are refused): `nvngx_dlss.dll`, `nvngx_dlssg.dll`, the six `sl.*.dll` and both licence texts, each checked against a pinned size and SHA-256 before a staging folder replaces `<version>\dlss` by renames. Nothing of NVIDIA's is shipped by the project. After Androtim/MiniXS `get-dlss`.
- **Optimise NVIDIA driver (recommended) / Remove:** runs the version's own `nv-profile --mb 2048` / `nv-profile --remove` as administrator (Windows asks); shown only when the program names that command.
- **RTX 30 FG unlock (experimental):** on RTX 20/30, only where the script takes `MFG_UNLOCKER` and the player has placed the third-party `mfg\winmm.dll` himself (never downloaded or linked by the launcher); sends `MFG_UNLOCKER=1`.

### En español

- **AMD / NVIDIA junto a JUGAR:** elección de dos opciones, preseleccionada según las gráficas del PC (la dedicada en portátiles híbridos) y guardada. Si no coincide con ninguna gráfica encontrada se avisa, pero se permite. `GPU_VENDOR` solo se envía si el `PLAY_AMD.ps1` de la versión lo admite; con V1.8 todo queda como en el launcher 1.3.0.
- **Perfil AMD:** Nitidez selecciona el sesgo de textura probado y desactiva la reverberación por convolución para esa sesión. Estándar usa los ajustes del motor. El selector aparece con scripts de V2.0 compatibles.
- **Cámara del vehículo:** se puede respetar el ajuste de F1 o seleccionar Automático, Activado o Desactivado al iniciar una V2.0 compatible.
- **NVIDIA:** panel propio con generación de fotogramas DLSS (RTX 40), multi-frame 4X (RTX 50) o FSR (RTX 20/30), estado de DLSS, Reflex en F1, «Descargar DLSS (NVIDIA)» desde el GitHub oficial de NVIDIA con SHA-256 fijado y licencia antes de descargar, «Optimizar driver NVIDIA (recomendado)» / «Quitar» (nv-profile como administrador) y «Desbloqueo FG RTX 30 (experimental)» con un archivo que pone el propio jugador.

## Launcher 0.5.0 — not released yet (to be tested in game first)

- **Mod menu choice:** the Mods page offers one of **Off** (default), **Kerosene** (the original by ACDevkit, MIT) or **Bogdy Menu** (our fork, based on Kerosene by ACDevkit, MIT; github.com/ByBogdy/bogdy-menu). Each is installed from its own repo's latest release only, checked against the SHA-256 GitHub publishes for the asset (only that repo's release URLs, 64 MiB at most), and only its `mods\` and `licenses\` folders are unpacked. Each start puts the chosen menu in the version's `mods` folder and takes the other one out (its settings are kept in the launcher's copy); the player's own mods are never touched. A Kerosene install from launcher 0.4.x is moved over and stays chosen. For a local test, `VICTORY_BOGDY_MENU_ZIP` may name a Bogdy Menu zip with its `.sha256` beside it.
- **Credits and licences** of the menus (Kerosene, Bogdy Menu, ViceHook, MinHook, NativeDB, GTADB) on the Mods page in Spanish and English, with links and "View licences" for the texts that came in the zip.
- **Unsupported graphics card:** a Radeon RX 5000 / RDNA1, or any card Direct3D 12 says has no mesh shaders, is warned before PLAY ("Your GPU is not supported: RX 6000 (RDNA2) minimum"); the player may still play.
- **From 0.4.1+:** warnings before PLAY for a missing or wrong-size `ttdb_graphics.ttpf` and a missing `appdata0.rpf`.
- **Releases:** the list reads up to 500 releases (pages of 100) instead of the first 50.

## Launcher 0.4.1 — 2026-12-06

- **Fixed:** the launcher's questions (remove a version, reset settings, clean-up, restore saved games, the checks before PLAY) failed with "Command plugin:dialog|message not allowed by ACL", and, being promises, never stopped what they asked about. They are now awaited Yes/No windows (`dialog:allow-message` granted); a failed one counts as No. The profile name is asked in the launcher's own window instead of `prompt()`.
- **Tests:** every Tauri call of the window must have its permission in the capability, and no `confirm`/`alert`/`prompt` may be left; 126 launcher tests pass.

## Launcher 0.3.0 — 2026-12-05

- **Beta.22 settings:** every setting of the beta.22 F1 menu (pictures, AMD FSR quality and version, frame generation, interior light, FPS limit, mouse camera, keys, gamepad) with the same keys and values in the same file; a new test ties the launcher to the runtime's own menu. Older versions still get only what their script takes.
- **Recommended profile:** *My PC* gives a one-click preset by the card's VRAM (16 GB or more, 12 GB, 8 GB, under 8 GB) with notes for 32 GB and 16 GB of RAM or less. Only F1 menu keys and the texture room are written. A recommendation: measured only on the project's PC (Ryzen 5 3600X, RX 9060 XT 16 GB, 48 GB), where it equals the defaults.
- **Last session:** after the game closes, and from a button, the session's length, median real FPS, world and light-scene breakdown, slow moments, stutters, ERROR lines, and the comparison with the session before. Logs are streamed, colour codes removed.
- **Before PLAY:** warnings for the game folder, free disk, free RAM (under 6 GB), commit room (under 8 GB), preparation and graphics driver; only a game already running stops the start.
- **Sizes and clean-up:** shows what each cache takes; deletes, after asking and never while the game or a preparation runs, only versions not chosen, unfinished downloads, logs older than 30 days and preparation marks of versions that are gone. Shader and pipeline caches are shown and kept: which version a file belongs to cannot be told for certain. Saved games and settings are never touched.
- **Import saved games:** *Saved games → Import folder…* or *Import .zip…* brings saves from another PC or a friend (a `saves` folder or any folder holding `SARC0001~…` containers, up to 10 levels deep) into the copies as "Imported: <name>"; the player's own game settings are kept, links, names that leave the folder and archives over 1 GiB or 20,000 files are refused, and the current saves are not touched until a copy is chosen. *Play with this* on any copy puts it in the game (an automatic copy of the current saves first) and starts the chosen version.
- **Changed:** the recommendation no longer picks the 1080p + FSR picture for 8 cores and 16 GB (it is suggested as something to try); a start is refused while the game is already running.


## v0.2.0-beta.22 — 2026-12-05

- **Defaults:** the tester's set `b22h` over the beta.21 defaults. The title's detail distance is really set (`VICTORY_LOD_SCALE=1`; earlier betas only rewrote the scale), small far objects are culled (`VICTORY_SMALL_CULL=1.35`), far cars are simpler (`VICTORY_VEHICLE_LOD_BIAS=0.5`), grass casts no shadows, and the title's texture, tree and far-tree quality levels are 2 (`VICTORY_TITLE_QUALITY`; Series S ran 1, 0, 0). Ported from VIctory-xmem `df5e808`/`95966c7`, ReVictory-RDNA3 `ee24708` and ReVIctory `78d9dcb` (GPL-3.0-or-later). `-Experiment b21m` starts with the beta.21 values.
- **Also:** F1 FPS limit, mouse camera off switch, INTERIOR LIGHT and AMD FSR VERSION (also in the launcher settings); range allocator lock fix, idle upload buffers released, pipeline library saved on a timer and before a host failure, a late texture upload stays dirty, river flow map copied back; clearer failed starts.
- **Measured (one PC, Series S + FSR quality + frame generation 2X, short runs, real FPS per draw band):** 23.0/18.4/15.4/13.6 against beta.21's 23.8/18.7/14.1/9.3 at 1-3k/3-5k/5-8k/8k+ draws; sharper far trees reported, much sharper with the Series X 1080p + FSR picture (12.7 real FPS median).
- **Recommended:** beta.22 replaces beta.21 as the recommended release.
- **Known:** far trees are still somewhat soft at the Series S picture's 1280x720; 8 GB cards with the higher quality levels are not verified. See [audit 026](docs/reports/AUDIT_026_BETA22_SOURCE.md).


## v0.2.0-beta.21 — 2026-12-04

- **Defaults:** the tester's set `b21m` over the beta.20 defaults: direct copy-back fetched ahead, write-watch asking cuts (journal mirror after foxhound PR #527, own code), safe diff sends and 4 KiB own-write notes, DirectStorage wake-one/oldest-first (after ReVIctory `f49e421`) and a decoded cache, audio off the title's threads (after ReVIctory `71de60b2`, `04d9ff39`), 24 ms a frame for texture passes, partly mapped textures clamped to their first complete level (after foxhound), far-depth occlusion stand-in (after ReVIctory `cac3d3c7`), mouse camera with F1 row clicks, camera speed, Y inversion and A/B/X/Y assignments. `-Experiment b20i` starts with the beta.20 defaults.
- **Measured (one PC, Series S + FSR quality + frame generation 2X, short runs):** real FPS median 19.8 against beta.20's 18.4; 19.2 against 16.3 at 4,000-6,000 draws; CPU preparation about 24 ms a frame against about 30.
- **Recommended:** beta.21 replaces beta.19 as the recommended release.
- **Off:** `VICTORY_GUARD_PAGES`, `VICTORY_COMING_WAITS`, `VICTORY_PLACED_BY_VIEW`, `VICTORY_HELPER_PRIORITY_ONES`, `VICTORY_COPY_FILTER`, `VICTORY_TITLE_PRIORITY_MOST`, `VICTORY_WINDOW_LOOSE_READ`, `VICTORY_WINDOWS_BAR_MB`.
- **Known:** some textures may still flicker or load late; the F1 FPS limiter is planned for beta.22. See [audit 025](docs/reports/AUDIT_025_BETA21_SOURCE.md).

## v0.2.0-beta.20 — 2026-12-03

- **Defaults:** the tester's set `b20i` over the beta.19 defaults: 16 ms a frame for texture passes (no black textures in front in the tester's sessions), the heap twin joined and the decoder history kept (both after Darner). `-Experiment b19d` starts with the beta.19 defaults.
- **F1 menu:** left click is Enter, right click is Down.
- **Off:** `VICTORY_QUIET_WAITS` (grey screen), `VICTORY_TITLE_BOOST`, `VICTORY_PRESENT_RELEASE` (after MiniVI).
- **Known:** some flicker remains. See [audit 024](docs/reports/AUDIT_024_BETA20_SOURCE.md).

## v0.2.0-beta.19 — 2026-12-03

- **Defaults:** the tester's set `b19d` (`scripts/PLAY_AMD.ps1`) over the beta.18 defaults: the graphics heap twin after TrustNo1/Darner, heap buffer spans and lazy back lists after Lesloo/longroad, a list pool of 192 and the texture look backoff. `-Experiment b18m` starts with the beta.18 defaults.
- **Ray tracing** (`rt-lite`) keeps the beta.18 switches: textures flickered with the twin.
- **Off:** `VICTORY_CBV_ALIGN` (the whole picture flickered).
- **Known:** one black texture seen by the tester, cause unknown. Short sessions and one PC; see [audit 023](docs/reports/AUDIT_023_BETA19_SOURCE.md).

## v0.2.0-beta.18 — 2026-12-03

- **Defaults:** the tester's set `b18m` (`scripts/PLAY_AMD.ps1`): beta.17's textures and lit interiors without the changes beta.17 added from sources since withdrawn, plus memory, texture-queue and CPU changes. `b18-off` leaves them out; `lod-full` keeps them with the title's own distant detail.
- **Distant detail drops sooner** (`VICTORY_LOD_SCALE=0.5`): fewer draws for a CPU-bound PC.
- **F1 and F3 redesigned:** smooth text, painted only when something changes.
- **Keyboard:** the en-US layout is loaded when absent, scan codes follow the front window's layout, and a settings menu that cannot be painted closes. Meant for a report of a dead keyboard whose cause is not confirmed.
- **Ray tracing (`rt-lite`)** now runs with the beta.18 defaults, as it was played.
- **Motion blur is back** and the larger Series S budgets are gone: both went with those changes. Changes published up to beta.16 remain, with their credits.
- Short sessions; see [audit 022](docs/reports/AUDIT_022_BETA18_SOURCE.md).

## Launcher 0.1.7 — 2026-12-02

- **Frame generation that did not turn on:** pressing Play says when AMD's FSR files are missing and offers the version's own `INSTALL_AMD_FSR.ps1` (AMD's official repository, SHA-256 and signature checked), and when 2X is set with a picture without FSR and offers Series S + FSR.
- **Windows 10 below shader model 6.6:** offers Microsoft's `D3D12Core.dll` 1.614.1 (NuGet package and file against pinned SHA-256) in the version's own folder. Not tried on a Windows 10 PC.
- **Default:** Series S + FSR with 2X frame generation for new players, *Restore* and, once, for those on the old default or with an FSR picture and generation off. Below 30 real FPS fast objects can look double: set it to *Off*.
- 47 launcher tests pass. The dialogs at Play were not confirmed by a player.

## Launcher 0.1.6 — 2026-12-02

- **Saved games** tab: delete, keep copies, choose another, start from zero; an automatic copy before each change to the saves.
- **Preparation:** progress and time left in the pipeline stage (the bar stood still at about 25,000), cancel, play without waiting, exit code explained, the script's default switches, and output that is not UTF-8 no longer ends the reading.
- Picks the `znver2` or `generic` ZIP by processor; warns about a missing Visual C++ runtime. 42 launcher tests pass. Not tried on an Intel PC.

## Beta.17 AMD — 2026-12-02

- Defaults (set `b17-best`): stand-in for the traced indirect light and reflections (ReTerryDavis/ReVIctory), reported title memory use capped at 2048 MB, larger Series S render-target and transient budgets (mandy), motion blur left out (vilocity). `b17-off` removes them; `b17-tex` / `b17-light` are the halves.
- CPU ports from ReVIctory (pool jobs without a lock, partial selection of slots due); BC7 dictionary, unmapped-ends and bake page-write fixes. Four shader-translator ports opt-in.
- `PREPARE_AMD.ps1` accepts a comma in a switch value. No real FPS gain over beta.16 measured. See audit 021.

## Launcher 0.1.5 — 2026-12-01

- **Analyse my PC** (*My PC* tab): reads the CPU (model, cores, threads), graphics card (name, dedicated VRAM and driver version through DXGI), RAM, display mode, Resizable BAR / Smart Access Memory (D3D12 GPU upload heaps), hardware-accelerated GPU scheduling, Windows Game Mode and free space, and recommends picture, AMD FSR quality, frame generation, ray tracing and texture room from rules based on the test PC's measurements, each with a plain-language reason; *Apply* writes the same settings as the F1 menu (ray tracing is left as chosen).
- **System check** with how-to-fix texts: driver older than 2025, ReBAR off, HAGS off, Game Mode off, less than 30 GB free, missing BCPack tables.
- **Auto-prepare:** the first start of a version in a mode (normal, RT LITE or a test set) runs the runtime's own preparation (`victory-amd preload` with `PREPARE_AMD.ps1`'s files, folders and the mode's switches) with a progress bar and time left; a launcher marker per executable SHA-256 and mode skips it afterwards, and that start does not prepare again.
- **FPS summary** when the game closes, from the runtime's own log: median real FPS of light (cutscene-like) and world windows by draws per frame, frames over 100 ms and log errors, kept per version; **Performance** tab compares installed betas and plays one of them (one-click rollback, also on *Play*).
- **Performance report** without user name, paths or machine identifiers: *View*, *Copy* and *Open GitHub issue* (the performance template prefilled; the player submits it). Nothing is sent automatically.
- **Profiles** *Quality*, *Performance*, *Pretty RT* and the player's own; **Free space** lists versions not selected, unfinished downloads and logs older than 30 days and deletes the ticked ones after confirmation (never shader caches).
## Launcher 0.1.4 — 2026-11-30

- Finds the player's own BCPack tables: when none are set, it looks in the game folder, Downloads, Desktop and Documents (and OneDrive copies), two folders deep, checks a file by its exact size and frequency models, and copies a valid one to its usual place. *Find* button next to *Choose…*; a chosen file that is not a table file is reported; clear ES/EN message when none is found. The tables stay outside the project: nothing is downloaded or uploaded.

## Beta.16 AMD — 2026-12-01

- Textures, on: FSR mip bias −0.5 while upscaled, FSR sharpening 0.4, anisotropy 16 (set `tex-off`; launcher / F1 menu 16x or title).
- Frame generation, on: depth and motion copied at the upscaling, only while FSR 3 makes frames (VIctory-NVIDIA PR #3690; set `fg-nosnap`): no double image of fast objects.
- Defaults from the tester's best-of set, applied by `PLAY_AMD.ps1` and `PREPARE_AMD.ps1`: `BVH_SKIP` (not with RT sets), `ASK_FIRST`, `BATCH_TRUST`, `BATCH_EXACT`, `GUARD_REST=500`, `LOOP_GUARD=0` (eikkapine #58 / `803a301`, foxhound `1af17ab` / #138); set `b16-normal` restores the test build's values.
- Shader and copy fixes, on: packed stores (#4003), accumulator modifiers (foxhound #213), lane masks (Marvisak #3917), heap addresses as data (#1809), indirect mesh records (eikkapine), copy levels and boxes (#3062), placed-copy barriers (#4589). About twenty more ports opt-in (`fg-bars`, `fg-min28`, `map-aside`, `pace-free`, …). Audit 020: 8 findings fixed.

## Beta.15 AMD — 2026-12-01

- Presentation, on: FSR swap chain from the newest FidelityFX provider available (`VICTORY_FSR_PROVIDER` unset = auto; set `fsr-3` restores beta.14); providers and present cadence logged (VIctory-NVIDIA #3913, #3999).
- Pipelines, on: draw waits end when the driver compile begins, dispatches still wait in full (#2580, #2414; sets `pipe-wait`, `pipe-nowait-all`); out-of-memory refusals asked for again (#2616).
- Shader, on: fixed-trip loops, dword alignment, `v_cmp_class` bits, wave64 UAV order, mesh group stride, SCC carry (#3844, #3894, #2462, #2421, #2479, #2487; set `shader-legacy`).
- Textures, on: read-back pool capped at 64 buffers / 256 MiB (foxhound #116, audit F4), copies beside the guards without the lock (#4027). Opt-in `map-once` (#3850), RT sets `rt-lite-b15`, `rt-lite-geometry`, `rt-lite-b14rt` (victory-proton).

## Beta.14 AMD — 2026-11-30

- CPU, on: submissions sent by a thread of their own (foxhound `662ed959` = VIctory-NVIDIA #1418, #3881 before-hash snapshot), preludes recorded away (foxhound #89), batched guarding (foxhound `dd8c48ab`), guard spin 50 µs (#3523), posted texture-queue notes (#3476), spans lock skipped where exact (#3514). Set `b14-cpu-off` turns the new path off.
- Textures, on: BCPack decoder up to about twice as fast, byte-identical, Zen 2-safe (elaboratecl `88b714c2`); flips pinned to the uploaded record (#3840); terrain page table in time (foxhound `39e33eb0`). Opt-in: texture hash turns (foxhound #83), bounded sweep (#3858), reworked texture-room switches (#3754, #3711, cool_fox #166), backlog pass time (#3478), gray stand-ins for all kinds (#3780).
- New comparison sets for each change, RT A/Bs (`rt-lite-rays-off`, `rt-lite-water-off`) and `port-constants`.

## Launcher 0.1.3 — 2026-11-30

- Ray tracing preparations count only when they finish (a marker next to the executable), so an interrupted one is done again.
- PC FSR pictures fall back to the plain picture when the FidelityFX SDK is missing, instead of failing.
- The F1 menu shows the FSR quality you chose (no raw `ultra-quality`); `--rt` / `--no-rt` drive the real ray tracing switch.

## Beta.13 AMD — 2026-11-30

- FPS line and panel: real and generated FPS with FSR 3 frame generation (ReVIctory `81a5b56a`); panel "FRAME GEN OFF" fixed. More than x2 is not possible with FidelityFX SDK 2.4.0.
- Audit fixes: aliasing barriers only on pooled textures (ReVIctory `da9a8083`, foxhound `cdacce26`, KLBF `c58e7cbb`, plus the title-list site), CPU-answered BVH sizes kept out of the landing relay, no latency wait after a failed Present, present list before the latency object, checked range arithmetic in the BVH builder.
- Stability: live pipeline compiles guarded against driver compiler crashes (eikkapine/victory-amd `2b88c2e8`); XMA decoder thread time-critical; write-watch tests serialized.
- CPU, on: keep write-watch refusals (VIctory-NVIDIA #2834), present list alone (ReVIctory `57aa7d10`). Opt-in: WAIT_SPIN, SETTLE_UNLOCKED (klbf-lab `2ab64043`), PLACED_THROUGH (ReVIctory `5e22f833`), SCOPED_WRITES (#3109), TITLE_SUBMIT_MERGE (ReVIctory `59143e23`, `caaa1354`), REBAR_STAGING (vesper), UPLOAD_POOL.
- Ray tracing: textures before BVH arenas with an RT memory line, BVH page reclaim (vesper `23d3cc21`), box node page reuse (ReVIctory `d6b7c52d`); opt-in INVERTED_MISS (#3067), COHERENT_GLC and loop limits (#3063), LOADED_JOINS_DATA (#2993).
- Opt-in after play tests (textures loaded late): PC_HOLES (foxhound `97f379ee`), POOL_TIGHT_FIT and RESTING_NOT_ROOM (foxhound PR #54), COMMIT_GROWTH (#2392), WARM_BAD in play.
- New comparison sets: `fg-debug-pacing`, `cpu-b13-off`, `cpu-b13`, `cpu-b13-settle`, `rebar`, `heap-set-partial`, `upload-pool`, `guards-off`, `rt-textures-old`, `rt-lite-b13`, `rt-b13`, `b13-tex-old`, `b13-defaults-off`, `b13-tex-new`. Issue templates for bugs and performance reports.

## Launcher 0.1.2 — 2026-11-29

- Picture "1440p (1080p scene) + AMD FSR (+FG)" (`1080p-fsr`) where the version's script knows it.
- Settings "Ray tracing (experimental)", off by default: starts the version's `rt-lite` set, over the test mode; its first two starts of each version prepare first, even with shader preparation skipped.

## Beta.12 AMD — 2026-11-29

- Sky: pipelines of earlier runs made at first use, not at creation (cool_fox `f7b7da39`, Dathinel PR #53). RDNA 4: the two meshlet culls that lost the device in cutscenes left out (nazesaria `3b80921`, KLBF `7837a7d`); heads' blend-shape map made at creation (Marvisak via KLBF `de7b274`).
- FSR 3 frame generation: presenter sleeps instead of spinning (VIctory-NVIDIA #2371), history restarts under menu blur (#2746); new picture `1080p-fsr` (1080p scene upscaled to 1440p by AMD FSR at 1.33x); F1 menu entry.
- CPU: plane uploads without the mapping lock first (foxhound `4349ab5`), unguarded write-watch askings without the kernel (#2745), address hash for list maps (#2813). Opt-in: lean planning (#2812), open-wait spin (#2814), one gap asking (#2656), admission control (#2697), safe diff sends, XMA fast path and listed-batch ranges (crossducking), lane core (elaboratecl), CCD placement (KLBF), FPS cap and frame latency, real texture room (foxhound).
- Shaders: exact `v_cvt_rpi` (#2678), 3D sample z offsets (#2676), gathers at a level on arrays and past the edge, depth/stencil twin barrier, sampler word log (fixafail); opt-in compute LOD and cube arrays.
- Ray tracing, opt-in: BackseatDrivers-Unbound/VIctory-AMD-RT `9492b0dc` builder calls, CPU sizes, refit lengths, inputs, seam loads; `VICTORY_BVH_HELD_MB` cap. Preparation before play uses the `-Experiment` set's switches. 26 new comparison sets including `rt`, `rt-lite`, `fidelity-extra`.

## Launcher 0.1.1 — 2026-11-29

- Versions listed newest first by version number (GitHub's order put beta.9 before beta.11); LATEST badge; Play offers the newest version when it is not installed; release facts spaced.
- Test mode (advanced): the chosen version's own `-Experiment` sets, validated against that version's script.

## Beta.11 AMD — 2026-11-29

- Texture correctness: staged-level check for picked slots, neighbours re-uploaded instead of blanked (MTrv0), BC7/packed RGB footprints (#2411), BCPack lanes (#2648, #2649), out-of-memory retry (#2349).
- Sampling/shaders: no-mip LOD (#3715), anisotropic point mips (#2031), static bias clamp (#2465), a16/g16 and d16 (fixafail), cube queries (#3010, #1004).
- CPU: landings on the helper thread (#1298); timer/EcoQoS switches; ask-gap switch. Logs: VRAM budget, feature tiers. Opt-in texture and sky switches; launcher sets stale-old, stale-off, textures-extra, sky-sharp.

## Beta.10 AMD — 2026-11-29

- Exact lock and work cuts in list translation, the card compare and copy paths and the submitting thread, adapted from RAZDA4A-XEN, VIctory-AMD-4K, VIctory-RDNA, VIctory-NVIDIA (#1322, #1345, #1637, #1561, #2116) and foxhound; descriptor copies as `CopyDescriptorsSimple` runs (AMD RDNA guide).
- Opt-in: merge stripes, bury thread, title affinity, primed static-sampler pipelines, sky sampler log, forced linear filtering; launcher comparison sets.

## Launcher 0.1.0 — 2026-11-29

- New `launcher/` (Tauri): installs releases and betas from this repository after checking the ZIP against GitHub's SHA-256 digest and the EXE against its build manifest; F1-menu settings in the same file and allow-list; game folder and tables; starts a version's own `PLAY_AMD.ps1`; news, Discord and update notice. See `docs/LAUNCHER.md`.

## Beta.9 AMD — 2026-11-29 (released as v0.2.0-beta.9, source 128fa5b)

- Leave read-only GPU pages out of shader write declarations (adapted from VIctory-NVIDIA PR #1014); split the retired-object queue in 16 by thread (PR #139).
- `PLAY_AMD.ps1 -Experiment`: fixed, named comparison sets recorded in the launch metadata.
- Adopt the NVIDIA reference's portable defaults (CARD_AWAKE off, PLACED_ORDER, FAULT_UNLOCKED, PASSES_HOT, TEXSPK_PASS_MS 8); `-Experiment beta8-defaults` restores the earlier values.
- Record three same-place comparison sessions and the release confirmation in audit 013.

## Beta.8.1 AMD — 2026-11-29 (released as v0.2.0-beta.8.1, source 55a367e)

- Record beta.8.1 gameplay in audit 012 (no forest flicker seen, 0 null raw twins, save-and-restart verified); add beta.8.1 release notes; correct two native `indirect` test expectations to the default budget rule and add them to required validation.

- Release build with fat LTO and one codegen unit.
- Skip gathering ahead ranges when the submission's asking stands; read the ambient specular alpha switch once.
- Optional 16x anisotropic filtering where the title already filters anisotropically (`-Anisotropy 16`, F1 menu TEXTURE FILTERING).

## Beta.8 AMD — 2026-11-29 (source candidate)

- Move, not null, the raw twins of misaligned buffer views made in list-view slots (adapted from crossducking/RAZDA4A-XEN 75333d7); native regression fails before and passes after.
- Gray stand-in alpha 0x7F so alpha-tested leaves discard while their texture comes (elaboratecl 94a1aedfcf).
- Refresh and put-back compares 32 bytes at a time (VIctory-NVIDIA a296b0560c, 260e446162); pending-write lock skipped when nothing is pending (heayr 611101b60); atomic job count in wide() (heayr cd8a1f636).
- Official Series X 1440p launcher option and PLAY_AMD_1440P.cmd.
- New AMD F1 settings menu with saved settings the launcher applies; orderly save and restart.
## Beta.7 AMD — 2026-11-28 (released as v0.2.0-beta.7, source 4cc8ccb)

- Record beta.7 gameplay, a 1080p→1440p Series X quality experiment and the forest flicker diagnosis in audit 011; add beta.7 release notes.

- Keep small back-to-back textures and address-0 views from making one another stale (adapted from VIctory-NVIDIA 71add4c); regressions fail before and pass after, and run in required validation.
- Look at indexed textures again at 1200 and 3600 frames after upload (vilocity 789261c), parked outside the queue scan.
- Give every lane the wave's scalar after a per-lane join on wave64 (Marvisak PR #3593); native RX 9060 XT regression fails before, passes after.
- Hold the write-watch asking once per submission (VIopus e000e02).
- Security: launcher presence opt-out (`-NoDiscordPresence`, kept `VICTORY_DISCORD_PRESENCE=0`), absolute pwsh lookup, current-folder-safe .cmd launchers, SHA-256 upscaler pin with rejected files set aside, wider privacy scan.
- Record beta.6's first gameplay session in audit 009: normal exit, exact caption, cinematics 23.4–27.2 base FPS, short in-world median 18.6 (unmatched), Discord activity acknowledged with artwork and cleared at exit, and the measured submitting-thread bottleneck.

## Beta.6 AMD candidate — 2026-11-28

- Add optional automatic Discord Rich Presence for actual title sessions, using the public application and uploaded `logo`. Embedded local helper, bounded operations, process-exit cleanup, explicit opt-out and isolated protocol tests; real handshake passed, title/profile visibility still requires gameplay.

- Store texture queue records contiguously with sparse position lookup, preserving metadata, service/write order and held-slot behavior. Measured isolated CPU median reductions: 9.45% in scans and 87.84% in mixed updates; no gameplay FPS claim.
- Repair array CalculateLOD coordinates, credited to NVIDIA a30a2281/VItoriaBr 18df163. A synthetic pixel shader failed native DXIL validation before and passes five dimensions afterward.
- Pass 97 selected Rust/twelve launcher cases, 11 explicit omissions, plus explicit native LOD/lab gates and native nine size/image checks preserving the AMD compiler fix. Retain the stale-upload guard, original caption/icon and quality.
- Record beta.5's short normal closure, varying-workload median 19.45baseFPS and operator preference for beta.4 in audit 008. New application/gameplay checks remain separate.

## Deferred texture candidate — 2026-11-28

- Recheck host-written texture identity before claiming a deferred CPU upload, preserving staging state when the old upload would overwrite a newer GPU write; credit NVIDIA 3f6ba011.
- Reproduced the old decision failure; all four prelude regressions pass and are now required by source validation.
- Added an explicit native byte/padding/order/invalid-ticket readback test and seven-sample optimized baseline. Frame timer review does not support attributing its 13–14 ms to texture landing; production readback remains serial.
- Recorded the preferred configured-table beta.4 reference, approximately 20 base FPS with a short normal-exit session, in audit 007. Full quality, longer stability, new-gameplay gains and 30 real FPS remain unverified.

## Beta.4 source candidate — 2026-11-28

- Reproduced the AMD buffer-size/load compiler fault and preserved the query index/handle identity through REUSE; retained normal folding, reuse and dead-code elimination elsewhere.
- Passed all nine native size/image cases on AMD and WARP, two optimizer regressions and required 85 selected Rust/twelve launcher cases, with nine format omissions.
- Added the exact requested game/launcher caption and original embedded VI icon, preserving credits and historical binaries; clarified texture profile and native error output.
- Recorded beta.3's best-visual report, peaks 21–22 FPS, later flicker/crash and measured limitations in audit 005. No new gameplay gain or stable release claim; next optimized artifact/preparation/test remain separate gates.

## Next shader/texture source checkpoint — 2026-11-28

- Reproduced and repaired the shader IR scalar-code bounds panic using a credited synthetic upstream regression; eleven local IR cases passed.
- Added an explicit process-only render-target reserve comparison control, keeping defaults unchanged when omitted.
- Required checks passed 82 selected Rust and twelve launcher cases, with nine format omissions. No new application or measured FPS/texture/crash improvement yet.
- Preserved beta.2's published peaks-near-20-FPS experiment and beta.1's more stable observed reference; saved continuation state for an account switch.

## Beta.2 exploratory gameplay and retained reference — 2026-11-28

- Published the clean beta.2 application and verified its exact-artifact probes, signed CI and separate ES/EN notifications.
- Recorded operator-reported playable peaks near 20 FPS with incomplete textures, changing-workload base intervals and a later access-violation crash while generation remained off.
- Retained beta.1 as the more stable tested reference so far; preserved both releases and hashes. No controlled speedup, complete rendering or active-generation result is claimed.

## AMD generation comparison experiment — 2026-11-28

- Ported reviewed title-window selection and alias-source lifetime fixes, including native FSR inputs; added atomic/concurrent and real GPU lifetime checks.
- Added actual generation callback recording/failure counters and removed nominal doubled FSR FPS from the visible rate labels.
- Added explicit texture budget/start-off controls, optional direct recording and supported immediate presentation with fallback, preserving baseline settings.
- Added optional direct-file runtime logging and ten launcher cases, including full output pipes and failure/environment restoration.
- Validation: 80 selected Rust cases plus a separate passed GPU regression; nine format omissions. New gameplay gains and independent generated presentation rate remain unverified.

## Gameplay audit and continuation checkpoint — 2026-11-28

- Recorded operator-reported 15–16 FPS gameplay, a one-minute diagnostic capture and active native FSR/generation bridge evidence, with explicit rendering/presentation limits.
- Recorded completed offline preparation, isolated pipeline failures, a local console-output bypass and current upstream head comparisons.
- Preserved the tested beta binary/defaults; no new runtime or unmeasured upstream transplant in this documentation change.

## Native AMD FSR experiment — 2026-11-28

- Added optional signed PC FSR upscaling and analytical FSR 3 generation without DLSS, with SDK/provider probes and explicit failure paths.
- Added the reviewed portable copy/submission/texture profile and matching launcher/preparation settings; baseline preserved.
- Official pinned SDK installer verifies identities and AMD signatures; no SDK/game binaries distributed.
- Required validation: 71 selected Rust cases, seven launcher cases, nine explicit omissions; no gameplay FPS or interpolation improvement claimed.


## AMD texture-wait investigation — 2026-11-28

- Documented the beta gameplay slowdown, texture-memory waits and GPU failure.
- Added an isolated optional no-wait trial, verified private artifact metadata and five synthetic launcher cases.
- Preserved the binary/defaults; no measured FPS improvement.


## 0.2.0 experimental AMD preload — 2026-11-28

- Integrated credited portable NVIDIA-reference core and full graphics PSO capture/replay; preserved Bogdy licensing/data safeguards.
- Built the AMD application; 54 selected tests passed, nine explicit cases ignored. Binary path privacy scan passed.
- Actual preparation: 25,701 shaders cached, 203 unsupported, 380 seconds, zero recorded PSOs initially. No gameplay improvement claimed.
- Automatic local carrier discovery, standalone preparation and prelaunch preparation; 33 eligible files and eight oversized exclusions in diagnostic mode. Complete wider scan pending.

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
