# Project status

> **Current (2026-12-12):** [V2.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v2.1.0) is the only recommended release (AMD Radeon path tested in gameplay, NVIDIA GeForce path experimental and untested on NVIDIA hardware); older versions are pre-releases. The V2.1 ZIP includes the AMD FSR, `D3D12Core.dll` and SDL3 files and its scripts download a missing one with a pinned SHA-256. Known and not fixed: far-distance blur, especially trees. The sections below are the historical log.

## Beta.19 AMD released — 2026-12-03

[v0.2.0-beta.19](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.19) (signed `799bafc`, EXE `efadec7b…2693`, AMD ZIP `afbe5767…169a`, Intel ZIP `57547ba6…c032`): graphics heap twin, longroad pieces and texture look backoff as the defaults; ray tracing keeps the beta.18 values. The FPS figures are an indication, not a strict comparison; one black texture seen, cause unknown; long sessions, 8 GB cards, NVIDIA and Intel not verified. See [audit 023](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_023_BETA19_SOURCE.md).

## Beta.18 AMD released — 2026-12-03

[v0.2.0-beta.18](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.18) (signed `d64dcf7`, EXE `7d2266c0…28a8`, AMD ZIP `c5d22289…1a01`, Intel ZIP `d157c208…855f`): better textures in the tester's opinion, new F1 and F3, shorter distant detail. The FPS figures are an indication, not a strict comparison; textures ahead of a moving car still arrive late; long sessions and 8 GB cards not verified. See [audit 022](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_022_BETA18_SOURCE.md).

## Beta.17 AMD released — 2026-12-02

[v0.2.0-beta.17](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.17) (signed `d5dbc8c`, EXE `0ecb8200…b9b0`, ZIP `9b23d30a…5a4e`): lit interiors, sharper textures and no motion blur as the defaults. No FPS gain over beta.16 demonstrated; exteriors, long sessions and 8 GB cards not verified. See [audit 021](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_021_BETA17_SOURCE.md).

## Beta.16 AMD released — 2026-12-01

[v0.2.0-beta.16](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.16) (signed `4e1be9a`, EXE `35185cf5…9417`, ZIP `2062763e…bc49`): sharper textures (FSR mip bias −0.5, sharpening 0.4, anisotropy 16x), frame generation fed by depth and motion copied at the upscaling (no speedboat double image), the tester's best-of cutscene set as default, shader and copy fixes from the forks, RT preparation storing RT-only pipelines; 8 internal audit findings fixed. Release EXE on the test PC (Series S + FSR quality + FG x2): cutscenes about 27.5 real FPS (peaks 28–29; beta.15 about 26), 19.7–21.6 in the world, 0 errors, 0 device removals; `b16-normal` median 24.1 (beta.15 22.8). Launcher 0.1.5. Next: beta.17, stable 30 FPS in cutscenes, less CPU and RAM for mid-range PCs, RT preparation fix, first-cutscene lag, letterbox flicker fix, F1 keyboard fix.

## Launcher 0.1.5 released — 2026-12-01

[Launcher 0.1.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.5) (signed `8bc6774`, EXE `9b180955…7d66`): *My PC* analysis and recommendations, system check, auto-prepare per version and mode, FPS summary per beta with a *Performance* tab and one-click rollback, anonymous performance report (nothing sent automatically), profiles and *Free space*. Runtime unchanged (beta.15).

## Beta.15 AMD and launcher 0.1.4 released — 2026-12-01

[v0.2.0-beta.15](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.15) (signed `9245be8`, EXE `d79f66ed…d60d`): FSR presentation from the newest FidelityFX provider (late presents from about a quarter to under a tenth), draw waits that end when the driver compile begins, six shader fixes from VIctory-NVIDIA and a capped read-back pool. Release EXE on the test PC (Series S + FSR quality + FG x2): cutscenes about 26 real FPS (25.2–27; beta.14 24–26), 19–23 in the world, at most 1–2 frames over 100 ms per 5 s, 0 errors; `rt-lite` cutscenes about 20–21, 15–17 in the world, no black first start. [Launcher 0.1.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.4). Next: beta.16, sharper textures (render 1280×720 → 1080p), ray tracing speed back, dropped cutscene draws, more real FPS.

## Beta.14 AMD released — 2026-11-30

[v0.2.0-beta.14](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) (signed `c4dbea2`, EXE `95da4b80…a2e2`): submissions sent by a thread of their own, lighter guarding, posted texture-queue notes, a BCPack decoder about twice as fast, texture fixes. Release EXE on the test PC (Series S + FSR quality + FG x2): 19.2 / 19.6 real FPS at 2,000–4,000 draws (beta.13: 17.3 / 17.4), submitting thread 34.5 ms (36.9), cutscenes about 25–26, 0 errors; `rt-lite` 19.0 / 15.9, cutscenes about 22. Launcher 0.1.3 unchanged. Next: beta.15, fluid cutscenes, shaders and pipelines, textures.

## Beta.13 AMD and launcher 0.1.3 released — 2026-11-30

[v0.2.0-beta.13](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.13) (signed `34399c7`, EXE `23f52328…f4de`): real + generated FPS on the FPS line, the beta.12 audit fixes, a guard against AMD driver compiler crashes, exact CPU cuts, ray tracing memory giving way to textures. Release EXE on the test PC (Series S + FSR quality + FG x2): 17.4 real FPS at 3,000–4,000 draws, 16.6 at 4,000–5,000, submitting thread 36.9 ms, 0 errors; `rt-lite` 15.8 at 3,000–4,000 (beta.12: 13.0). [Launcher 0.1.3](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.3). Next: beta.14, more real FPS and cutscenes toward 30.

## Beta.12 AMD and launcher 0.1.2 released — 2026-11-29

[v0.2.0-beta.12](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.12): signed source `c911af088e3bacde56e3ac8b67b518491af4ada4`, executable SHA-256 `d598fa81e53cd8ba02779b8b0a62071c873d18b331adbd5091d63a4f11d87eb6`, ZIP SHA-256 `735d2d5acc55919dd57689e82b2a14e7e6382d9be6178be5fc180763c0d931f0`; all assets verified against the server's digests. [Launcher 0.1.2](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.2) adds the 1080p + AMD FSR picture and an optional ray tracing switch.

Beta.12 brings sky, cutscene, CPU and FSR frame generation changes from many public forks, shader/texture fixes and opt-in ray tracing (BackseatDrivers-Unbound/VIctory-AMD-RT). Same mode as beta.11 (Series S + FSR + FG x2): cutscenes 24–26 FPS (22–25), 17.9 at 3,000–3,999 draws (17.2), submitting thread 36.4 ms (40.2), 0 errors. Ray tracing (rt-lite) costs about 5 FPS. Next: beta.13 — more FPS, less CPU, lighter ray tracing. Audit: [016](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_016_BETA12_SOURCE.md).

## Beta.11 AMD released — 2026-11-29

[v0.2.0-beta.11](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.11): signed source `4dd0c9f54aae9d1bdcb2aab30466b1687dd44ff0`, executable SHA-256 `d917f07b7e126feddc351dec4d0b629ca343f0cca0592058ce725257536605fd`, ZIP SHA-256 `831f663f8ebfa477651e202cf843d5b7fcf1fce1e666f49423815afe67b3c0ac`; all assets verified against the server's digests.

Beta.11 fixes texture correctness (slots counted as uploaded without their near levels, blanked neighbours, BC7/packed RGB footprints, BCPack lanes, out-of-memory drops) and shader sampling (no-mip LOD, anisotropic point mips, a16/g16, d16, cube queries). Confirmation session: 18.5 base FPS at 3,000–3,999 draws, 16.6 at 4,000–4,999, 0 errors, no black surfaces reported. Next: beta.12 — steadier cutscenes (target 30 FPS), more FPS, less CPU, the sky. Audit: [015](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_015_BETA11_SOURCE.md).

## Beta.10 AMD released — 2026-11-29

[v0.2.0-beta.10](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.10): signed source `508e461c15d74f084e1cc87fe0cd3adeeb854db3`, executable SHA-256 `268ead94b103b4294371f30b14d8642e3f43e5e7fb3871373198c7d9fb80c12c`, ZIP SHA-256 `fae7c755db1716849d71c60d094f3155a46d10592857e2c45f9d3daa6f44ff69`; all assets verified against the server's digests.

Beta.10 cuts locks and work in list translation, the card compare path and the submitting thread (from VIctory-NVIDIA, RAZDA4A-XEN, VIctory-AMD-4K, VIctory-RDNA and foxhound, plus AMD's RDNA guidance) and avoids `rep movsb` for small copies on Zen 2. Same forest area: submitting thread 37.1 → 33.1 ms per frame, 18.6 / 17.4 base FPS at 3–4k / 4–5k draws, 0 errors. Next: beta.11 — texture quality (black surfaces at the texture room, sharpness), the sky and more CPU. Audit: [014](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_014_BETA10_SOURCE.md).

## Beta.9 AMD released — 2026-11-29

[v0.2.0-beta.9](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9): signed source `d80255b6a37cbe981f0b7e88ee052e11f3952230`, executable SHA-256 `91ad1e8539bd40871e24609724dd29154f35bd282373a29aa8f0f147eebec338`, ZIP SHA-256 `db942e9d31ba7b48c3c3991b37d2510d2cdc3369afd505f59b3895a045dba13e`; all five assets verified against the server's digests.

Beta.9 adopts the NVIDIA reference fork's portable defaults (the submitting thread 41.2 → 37.1 ms per frame in the same forest area), leaves read-only GPU pages out of shader write declarations (adapted from VIctory-NVIDIA PR #1014) and splits the retired-object queue by thread (PR #139). About 17–18 base FPS at 3,000–5,000 draws at 1080p→1440p, 0 errors, no forest flicker. Next: beta.10 — list-translation CPU, Zen 2 items and the blurry sky. Audit: [013](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_013_BETA9_SOURCE.md).

## Beta.8.1 AMD released — 2026-11-29

[v0.2.0-beta.8.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1): signed source `55a367e79b775930aa6915506e5fc79de71b5187`, executable SHA-256 `b127f504e3a3788d5ef786a4485a18f690936bf1fbf0c92d4847d580a7bb3aca`, ZIP SHA-256 `23ada9d8c4ef190a6165d5858c7c1c787d0687f99af11db7761d98df167840a7`. All five release assets were verified against the server's digests; the ZIP holds the expected twelve entries. Beta.8 was not released separately.

Beta.8.1 fixes the forest texture flicker (misaligned buffer views keep a working raw twin; 0 nulled in play, against about 600 per frame in beta.7), adds the official 1080p→1440p launcher, an AMD F1 settings menu with saved settings and an orderly save-and-restart, optional 16x anisotropic filtering, and cuts CPU work on the submitting path (32-byte compares, fewer locks, LTO build). One session at 1440p with 16x: no flicker seen, save-and-restart verified, about 16 base FPS at 3,000–5,000 draws and 11–13 in the heaviest places. Still CPU-bound on one submitting thread (about 40–57 ms/frame preparing).

Next: beta.9, aimed at that thread's work (threads, refreshes, pipelines). Audit: [012](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_012_BETA8_SOURCE.md).

## Beta.7 AMD released — 2026-11-28

[v0.2.0-beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7): signed source `4cc8ccbfd707bbbec6268dacdd6891d8180d4929`, executable SHA-256 `c85b30b9f53d8da6ec4df5b957867d302d51a6fd0bf7f990a795019221151079`, ZIP SHA-256 `3fdc250ddbb5565708d05e8d653776854affadc93e13622fe9df52d7912b7842`. All five release assets were verified against the server's digests; the ZIP holds the expected eleven entries.

Beta.7 fixes black far walls from small packed textures, refreshes textures the title fills after loading screens, corrects wave64 scalars after per-lane joins on AMD (native RX 9060 XT regression fails before, passes after), removes one CPU wait per submission and hardens launchers and the presence helper. The operator reports much better, non-glitching textures and prefers it to all earlier betas; in-world about 19–20 base FPS at typical load, 14–18 in heavy areas; normal exit. A Series X 1080p→1440p experiment looked better at similar FPS for the same load. Forest texture flicker remains and does not come from texture uploads.

Next beta: lower CPU usage for more real FPS (top priority), an official 1440p option and the forest flicker. Audits: [010](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_010_BETA7_SOURCE.md), [011](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_011.md).

## Beta.6 AMD application and optional shared presence — 2026-11-28

Exact clean application source 8b8eda142f50794ed128530377e5358eccbf8b4b; executable SHA-256 da81370952f59108f7b9d6bedd6c153f7ff35712dd86aa91923a1ab0edc24e2b. Optimized Rust 1.98.1/znver2 build passed in 3m31. Binary privacy scan, exact help, signed AMD provider/context probe, inspection, no-execute binding with zero missing imports, source-matching embedded VI icon, requested caption and opt-out CLI passed. Offline probes created no presence activity/status. Signed exact-tree PR15 merged normally as 33bd8c6ccfc159924290b328d9152f76340a19db after both proposal CI checks passed. Main remains documentation only; application-source test counts are not main's older-runtime coverage.

Beta.6 preserves complete texture-queue metadata/order while changing storage. Its isolated seven-sample lab shows 9.45% less scan time and 87.84% less mixed-update time, not gameplay FPS gains. Array LOD now meets the DXIL coordinate contract; the native validator failed before and passes five dimensions after. Required application validation passes99 selected Rust/twelve launcher cases, eleven explicit omissions and the isolated Discord suite. Nine native size/image cases pass again, including actual AMD/WARP compiler-regression output verification. [Audit 008](reports/GAMEPLAY_AUDIT_008.md).

Optional automatic Rich Presence is configured for every player using public application 1576336210010312704 and uploaded image key logo. It runs only during actual title execution; Discord desktop and user sharing/privacy settings apply. Isolated lifecycle/protocol tests and a real connection-only handshake pass; no offline activity was published. Actual title acknowledgement and visible profile/image are pending gameplay. [Presence behavior](DISCORD_RICH_PRESENCE.md). Preserve beta.4 as the operator-preferred reference and retain old binaries/caches/saves. Fresh shader preparation, actual release verification and gameplay remain separately recorded gates; do not infer 30 real FPS or flicker/crash-free HD.

## Beta.5 application candidate and configured beta.4 reference — 2026-11-28

Beta.5 exact clean application source `4ca00219f59998ecef8fea0366fffa7736de6052`, executable SHA-256 `cb4664745e57c92a93b9d99ecba926e4e25e8cd1c5b577fd124c69ce4bf83cf4`, is a new experimental deferred-upload comparison. Local required validation passed 89 selected Rust/twelve launcher cases, nine explicit external-format omissions; four prelude regressions are included. Native synthetic readback debug/release runs are separate. Optimized Rust 1.98.1/znver2 build, binary privacy scan, exact SDK/inspection/no-execute binding (zero missing imports), source-matching embedded VI icon and caption checks passed. These are application-source results, not main's older runtime coverage. Main remains documentation only. Signed PR13 merged as 377b025 after both proposal checks passed; the release tag targets the exact application source, all five server asset digests match local files and the ZIP contains exactly eleven reviewed files. ZIP SHA-256: b757a4fab42301c77d42530e1f24b4c75b4743ea83d7cb7740e06b67255e7d63.

The guard rechecks host-written identity before consuming stale CPU staging state, credited to NVIDIA 3f6ba011. It does not disable shaders or lower quality. The preferred operator reference remains beta.4 with correctly configured external tables: twelve later intervals 19.1–20.3 base FPS, median 19.95, short normal exit 0 session. Requested 180-second monitor ended early after 121 seconds. See [audit 007](reports/GAMEPLAY_AUDIT_007.md). No new beta.5 gameplay, complete HD image, prolonged stability, 30 real FPS or generated display throughput is verified.

The frame's 13–14 ms copying-back counter excludes texture landing; production readback remains serial. Preserve old binaries/caches/saves and exact caption/icon. Rich Presence awaits a public application ID and implementation. The EXE still requires the documented launcher/arguments; visible no-argument guidance remains pending. The records below are earlier checkpoints, not the current release status.

## Current beta.4 gameplay and beginner instructions — 2026-11-28

The operator reports substantially better performance around 20 FPS and delayed texture loading. The exact a245251 application closed normally after about 4m41s. Audit 006 records nine non-sparse intervals 15.3–25.5 FPS/median 20.9, variable drawing workload, two excluded two-draw transitions, texture time-limit/backlog evidence and a distinct missing external BCPack-table configuration. An existing private table file passed four explicit decoder/table-consistency cases after the unconfigured parser case failed; no table is redistributed. Gameplay with that configuration, complete textures, sustained 30 FPS, a controlled speedup and prolonged stability remain unverified.

Standalone no-argument execution reproduces help/exit code 2, consistent with testers reporting that the EXE opens and closes. English/Spanish quick-start guides show the full ZIP layout, separate original game directory, PowerShell 7/AMD SDK/table-file setup and the exact folder to enter. Release-page guidance is already updated without altering assets/hashes. A visible no-argument guide in a future binary is pending; no such change is claimed in beta.4. [Audit 006](reports/GAMEPLAY_AUDIT_006.md), [Spanish setup](QUICK_START.es.md), [English setup](QUICK_START.en.md).

Prior main PR #11 postmerge run 46174310122 completed successful validate and separate 0016 Spanish/English notification requests. This update remains documentation only; the experimental runtime is not promoted to main. Official Discord documentation confirms optional local Rich Presence is feasible; the maintainer's future rule awaits a public application ID and implementation, and current binaries have no presence integration.

## Beta.4 application landing update — 2026-11-28

Main documentation points to the compiled experimental beta.4 from exact clean source `a245251ca9823c50ac927db208227cd18181e339`, SHA-256 `5523750540c5f63da826407085163b51e958993eb2d536c060b605a4af885986`. PR #10 merged into the experimental branch as `2228176`. Both proposal checks passed; actual optimized build/probes/embedded-icon verification and bounded preparation completed. Nine native size/image cases passed on AMD and WARP; application-source validation passed 85 selected Rust/twelve launcher cases, nine omissions. These counts are not main's older-runtime test coverage. Main's runtime remains unchanged.

Beta.4's FPS, full-game stability, flicker and Continue/reload are unverified. Beta.3 retains the operator's best visual/21–22-peak report and later crash. [Experimental current records](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) and [actual release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) hold the separate source/application evidence. New application caption/icon are checked in source/native fixtures and the binary resource; visual gameplay observation is pending.

## Current published experiment — 2026-11-28

The latest application is v0.2.0-beta.3, exact source f2b591de777dd4de1ba188c152656eeeaa8ecdda on experiment/amd-preload. Main's runtime snapshot is older. Updated English/Spanish READMEs report all beta observations and preserve the distinction. Beta.3 had operator-reported peaks21–22 FPS/best visual experience, changing-workload interval measurements and a later access-violation crash after about12m50s; no stable release or sustained20 FPS claim. Current technical continuation remains in the experimental branch's PROJECT_STATUS/TEST_RESULTS; the records below describe the earlier main snapshot.

Project: VIctory Bogdy. Stage: experimental runtime build, loader checks and first prerelease preparation.

Source repository: https://github.com/ByBogdy/victory-bogdy

Local source checks passed: five Rust tests, rustfmt, clippy and publication hygiene. A repository-local post-commit hook now reruns the checks and pushes successful commits; no Windows startup task or global publisher was installed. GitHub Actions independently validates pushes. The Discord webhook is held as an encrypted GitHub Actions secret, not in the source.

Implemented: frame-time summary, dynamic-resolution controller, comparable-benchmark promotion gate, local source validation, CI and guarded source publishing.

Integrated experimentally: attributed DexNom runtime and D3D12 backend source, original frame-statistics CLI integration, external codec-table loading and inactive-entitlement responses. A Windows executable has compiled and passed help, inspection and binding smoke tests.

Title execution now reaches menus/loading. About 30 FPS there is followed by severe stalls during loading. Sustained gameplay, FSR, frame generation, reliable per-frame capture, full graphics PSO warmup and 30 real FPS in gameplay remain unverified. See reports/STARTUP_AUDIT_001.md.

The pinned DexNom source is included under runtime/ with provenance and preserved notices. Other references remain review sources. No prior installation or precompiled runtime is used. Texts for 85 registry dependency licenses are recorded. Undistributed codec tables remain an external dependency.

The private workspace contains system audit evidence, settings exports and three bounded CPU/RAM/SSD baseline trials. These results do not establish gameplay FPS. No global operating-system tuning has been applied.

## Continuation checkpoint — 2026-11-28

Repository publication and the post-commit automatic push were verified. Independent CI and both bilingual Discord notification requests passed in run 46088958891. The public community invite is https://discord.gg/Q2qbVBvW9c.

Installation and update guides are available in English and Spanish. Architecture, provenance, asset/license policies, contribution/issue templates and the changelog describe the actual early-stage implementation. `AGENTS.md` requires updating GitHub and the test record after meaningful experiments and publishing actual application builds as traceable Releases.

The tested alpha package is published as v0.1.0-alpha.1. Its source is bd71936; compiler path scanning and independent CI passed. Two startup attempts were observed; the detailed loading test was closed manually with process exit 0 after severe stalls. The report preserves the pipeline and memory evidence without raw logs.

Next concrete action: adapt the NVIDIA reference's shader preparation, known-PSO recording/replay and portable memory/descriptor paths into an AMD experimental version, preserving the tested alpha. Compare under equivalent conditions; do not confuse frame generation with higher base FPS or assert that 15 FPS from an older user-reported build is a reproduced benchmark.

Published artifact follow-up: five server digests/tag source and eleven ZIP entries verified. ZIP SHA-256: 5dcd3259e1b3634b7e8a15afddc57fe1c19f41001ab5d51479aa04287b20c171. Exact executable preparation completed: 25,782 cached/203 unsupported shaders in 288s, all 512 bounded used PSOs made in6s with zero refused/crashed workers in the batch. Old70bad markers retained; not full-library preparation. Actual beta.6 gameplay remains unverified.
