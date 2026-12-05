# Verified test record

## 2026-12-05 — beta.22 release source (`b22h` defaults)

- `scripts/tests/PLAY_AMD.Tests.ps1`: 55 synthetic cases passed; the run without a set equals `-Experiment b22h` and carries the detail, cull and title quality switches. `cargo test -p victory-loader`: 77 + 2 + 1 passed (24 new, detail/RAGE 9/title quality parsing). `scripts/VALIDATE_SOURCE.ps1` passed from a clean tree. All 20 new code sites byte-checked against the retail executable 1.0.2.1.
- Gameplay, test PC (Ryzen 5 3600X + RX 9060 XT 16 GB), Series S + FSR quality + frame generation 2X, about 3 minutes each, medians of 5-second log lines in real frames per draw band (1-3k / 3-5k / 5-8k / 8k+): beta.21 `b21m` 23.8 / 18.7 / 14.1 / 9.3; `b22f` (detail, cull, no quality levels) 24.2 / 19.9 / 15.6 / 12.0; `b22h` 23.0 / 18.4 / 15.4 / 13.6. The log probe showed the levels applied (texture, tree, far tree 2). Series X 1080p + FSR ultra quality with `b22h`: 12.7 real FPS median, 0 pipelines made while playing. 0 errors in every beta.22 run. The tester reported sharper far trees, much sharper with the Series X picture. Short runs on one PC: an indication, not a strict benchmark. Long sessions, other PCs, 8 GB cards and the generic build in game are not verified. See [audit 026](reports/AUDIT_026_BETA22_SOURCE.md).


## 2026-12-05 — beta.22 picture work (`work/b22-pic`, source checks only)

- `VICTORY_AMBIENT_FLOOR` (off unless set) and the FSR version texts: `cargo check --offline --locked -p victory-gpu -p victory -j 4` finished without errors (12 warnings, none in the changed code); `cargo test --offline --locked -p victory-gpu --lib -j 4`: 767 passed, 0 failed, 43 ignored, including the stand-in's passes compiled by the system compiler and built on the test PC's device, the floor's rule, its values, and the notice and F3 panel texts. No game session: how unlit interiors look with `low`/`medium`/`high`, and what an RX 6000/7000 card's FidelityFX names as its upscaler, are not verified.

## 2026-12-04 — beta.21 release source (`b21m` defaults)

- `scripts/tests/PLAY_AMD.Tests.ps1`: 53 synthetic cases passed; the run without a set equals `-Experiment b21m`, and `b20i` and `b21a`-`b21d` stay without the beta.21 defaults. `cargo fmt --check` clean on both workspaces; `scripts/VALIDATE_SOURCE.ps1` passed from a clean tree.
- Gameplay, test PC (Ryzen 5 3600X + RX 9060 XT 16 GB), Series S + FSR quality + frame generation 2X, same route, about 3 minutes each, medians of 5-second log lines in real frames: `b21m` 19.8 FPS against `b20i` 18.4; 2,000-4,000 draws 20.4 against about 18.5; 4,000-6,000 draws 19.2 against 16.3; CPU preparation 23.9 ms a frame against about 30. 0 errors in the `b21m` runs. Short runs on one PC: an indication, not a strict benchmark. Long sessions, other PCs and the generic build in game are not verified. See [audit 025](reports/AUDIT_025_BETA21_SOURCE.md).

## 2026-12-04 — beta.21 E launcher-only trial prepared

- `scripts/tests/PLAY_AMD.Tests.ps1`: 53 synthetic cases passed. `-InspectOnly` confirmed `b21d` has D's 24-ms texture-pass cap and partial-mip clamp with explicit FSR mip bias −1. It points to the same application SHA-256 as C/D. No E gameplay, sharpness or FPS result exists yet; first-run pipeline compilation may affect frame time because sampler bias changes static samplers.

## 2026-12-04 — beta.21 C diagnostic gameplay and `b21c` launcher trial

- `6c31dd3` passed full `scripts/VALIDATE_SOURCE.ps1`; optimized `znver2` application SHA-256 `d878ee6c4da37d0a76e266307baf700cd9e0ab825093d886bd15a19f2be22d74`. Local C used `b21b`, portable profile, 85% texture room, 3072 MiB reserve, saved F1 picture and frame generation. It ended normally and the private runtime log has no ERROR, panic or device-removed lines; visual result and matched-route FPS comparison have not been recorded.
- C queue telemetry: 54 snapshots, 46 nonempty; first-look due exceeded retry due in 45/46; first-look peak 12,062, median 783.5 over active samples; retry peak 1,310, median 8.5. Snapshot sums are not unique texture counts. The cumulative card-room holds reached 8,010 early and did not rise later, while first-look peaks persisted. These observations prioritize first-load throughput over retry ordering, without proving causality for visible black surfaces.
- `scripts/tests/PLAY_AMD.Tests.ps1` passed 53 synthetic launcher cases after adding opt-in `b21c`. It changes only `VICTORY_TEXSPK_PASS_MS` 16 to 24 on B's switches. In a short D gameplay run the tester reported noticeably better texture loading, some remaining blur, no black textures seen and FPS feeling good. D exited 0 with no ERROR/panic/device-removed lines. Queue snapshots: 33 total, 26 nonempty, 24/26 with first-look due above retry due; first-look peak 4,491 and active-snapshot median 638.5. C had a higher peak, but startup and routes differ, so this is not a controlled queue improvement measure.
- Draw-binned five-second frame-line medians: C, 2,000–3,999 draws 53.7 ms/18.6 real FPS (12 samples), 4,000–5,999 draws 70.7 ms/14.1 FPS (11), 6,000–7,999 draws 81.5 ms/12.3 FPS (8); D, 2,000–3,999 draws 56.1 ms/17.8 FPS (6), 4,000–5,999 draws 63.1 ms/15.8 FPS (12), 6,000–7,999 draws 64.0 ms/15.6 FPS (1). Scenes and duration differ; neither a measured FPS gain nor a clear regression can be claimed from these bins. D's last texture census found 0 host copies below the levels requested by the title's views, while 6,600 title views were below their own top level by 2.24 mips on average; this points to title streaming/selection as a lead for remaining blur, not proof of the specific visible cause.

## 2026-12-03 — beta.21 source candidate (local `perf/amd-beta21`)

- `cargo check --offline --locked -p victory-gpu -p victory-hle -j 4` passed. Focused library tests: gpu menu 10 passed/1 ignored, partial mip 1 passed, HLE GameInput 26 passed/1 ignored, guard watch 62 passed. These checks cover source logic only; no beta.21 game session or FPS comparison exists yet.
- After the first source commit, `scripts/VALIDATE_SOURCE.ps1` passed with a clean tree. The subsequent selectable A/B/X/Y assignments passed 27 GameInput tests (1 ignored) and the F1 menu's 10 tests (1 ignored); full validation is due again after that change is committed.

## 2026-12-03 — beta.20 source and sessions

- The gpu, hle and formats library tests and 51 launcher-script cases pass; nine test sets played on the test PC, 0 ERROR lines in the default set's sessions; details in [audit 024](reports/AUDIT_024_BETA20_SOURCE.md).

## 2026-12-03 — beta.19 source and sessions (runtime `5946f5b`, test build `beta19c`)

- The formats, gpu, hle, shader and loader library tests passed on `5946f5b`; 51 launcher-script cases pass on the release scripts.
- Six sessions (one of them beta.18) on the test PC, every exit code 0, 0 ERROR lines, no panic or device-removed line; details and limits in [audit 023](reports/AUDIT_023_BETA19_SOURCE.md).

## 2026-12-03 — beta.18 source and sessions (runtime `73a55da`, test build `18N`)

- 715 `victory-gpu` library tests and the 51 launcher-script cases passed on `73a55da`, with the formats, hle, shader and loader library tests of the same chain; 5,232 of 5,232 recorded pipelines prepared.
- Nine short sessions (one of them beta.17), every exit code 0, no panic or device-removed line; details and limits in [audit 022](reports/AUDIT_022_BETA18_SOURCE.md).

## 2026-12-02 — beta.17 source and sessions (runtime `5996c0b`, test build `BETA17A`)

- `victory-gpu` 693, `victory-hle` 204, `victory-formats` 51, `victory-shader` 330 and `victory-loader` 49 library tests passed on the merged tree, run before `5996c0b` made four translator ports opt-in. The launcher script cases pass with the new defaults.
- Short sessions, 0 errors, 0 device removals; details and limits in [audit 021](reports/AUDIT_021_BETA17_SOURCE.md) and the release notes.

## 2026-12-01 — beta.16 source and sessions (runtime `97097db`, test build `BETA16B`; final source `perf/amd-beta16`)

- Required source validation passes; `victory-gpu` 678, `victory-hle` 202, `victory-shader` 326, `victory-loader` 46, `victory-formats` 50 library tests pass; launcher script 51 cases (beta.16 defaults in run and preparation, `b16-normal`, `b16-best`, RT sets without `BVH_SKIP`, `PREPARE_AMD.ps1` alone); Discord presence tests pass.
- Sessions (Series S + FSR quality + FG x2, room 80 %), 0 errors, 0 device removals each: `BETA16B` median 41.5 ms = 24.1 real FPS, p95 70.9 ms, 17 frames > 100 ms, cutscenes ~27 (peaks 27–29); beta.15 release same mode 43.9 ms = 22.8, p95 70.7, 26 > 100 ms, cutscenes ~26; best-of set (`b16-best`, now the default) cutscenes 27.5 (peaks 29), world 19.7 (possibly another area), 36 > 100 ms. See [audit 020](reports/AUDIT_020_BETA16_SOURCE.md).

## 2026-12-01 — beta.15 source and sessions (test build `e3da0d56`; final source `perf/amd-beta15`)

- Required source validation passes; `victory-gpu` 625, `victory-hle` 197, `victory-shader` 316, `victory-loader` 46, `victory-formats` 49 library tests pass; launcher script 42 cases; Discord presence tests pass.
- Same-mode A/B sessions (Series S + FSR quality + FG x2, room 80 %), 0 errors each: test-build defaults cutscenes 25.6, 19.6 / 19.4 at 2k / 3k, 30.7 ms; FSR auto 25.3 (late presents 8/103), 20.8 / 20.2, 31.0 ms; waits end at compile 26.5, 20.0 / 18.5, 30.4 ms; rt-lite ~20.2, 17.8 / 16.9, 43.5 ms; rt-lite-b15 ~20.7, 9.8 at 2k (stays opt-in). The two improvements became the defaults. See [audit 019](reports/AUDIT_019_BETA15_SOURCE.md).

## 2026-11-30 — beta.14 source and sessions (test executable `a084954d…f5f2`, local `44051f2`)

- Required source validation passes; `victory-gpu` 607, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 49 library tests pass; `victory-gpu` also with the split, posted notes, preludes away and batched guards set; launcher script 42 cases. Exact-executable probes pass.
- Same-mode sessions (Series S + FSR quality + FG x2, room 80 %), 0 errors and 0 device removals each: first defaults 17.3 / 16.5 real FPS at 2k / 3k draws, submitting 40.3 ms; split 17.7 at 3k, 35.4 ms; split-all 20.0 / 19.5, 31.9 ms; split-all + rt-lite 16.4 / 16.5, 44.3 ms, cutscenes 21–23. Split-all without texture turns became the default. See [audit 018](reports/AUDIT_018_BETA14_SOURCE.md).

## 2026-11-30 — beta.13 source and sessions (test executable `d8943b64…5523`, local `5c59617`)

- Required source validation passes; `victory-gpu` 583, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 41 library tests pass; launcher app 7 tests; launcher script 42 cases. Exact-executable probes pass.
- Same-mode sessions (Series S + FSR + FG x2, room 80 %), 0 errors and 0 device removals each: as first built, with FSR balanced, textures showed late (queue up to 18,770 slots due) and fine detail flickered; with the texture-room switches off (`b13-tex-old`, now the default) textures loaded in time; with FSR quality there was no flicker. That last session: 18.9 real FPS at 3,000–3,999 draws (beta.12 17.9), 17.6 at 2,000–2,999 (18.3), 15.1 at 4,000–4,999 (15.4). See [audit 017](reports/AUDIT_017_BETA13_SOURCE.md).

## 2026-11-29 — beta.12 source and sessions (executable `435105b7…ff5b`, local `3949086`)

- Required source validation passes; `victory-gpu` 558, `victory-hle` 196, `victory-shader` 302 (intermittent only in parallel, passes rerun), `victory-formats` 41 library tests pass; launcher script 42 cases after the preparation change (scripts only, runtime unchanged); launcher app 6 tests. Exact-executable probes and used-pipeline preparation pass (25,782 shaders, 203 untranslatable).
- Same-mode sessions (Series S + FSR quality + FG x2, room 80 %, same cutscene and forest), 0 errors and 0 device removals each: as built (submitting thread 36.4 ms; beta.11 40.2), `rt-lite` (first start made about 1,000 ray tracing pipelines during play), `rt` prepared beforehand (none made during play; 89.7 % of the card budget). Details in [audit 016](reports/AUDIT_016_BETA12_SOURCE.md).

## 2026-11-29 — beta.11 source and sessions (executable `44e5ab3a…69ff`, local `8bbeb05`)

- Required source validation passes; `victory-gpu` 510, `victory-hle` 191, `victory-shader` 294, `victory-formats` 39 library tests pass; launcher 31 cases; independent review: no blocking bug (follow-up applied: the anisotropic point-mip check never opens the device itself).
- Sessions in the forest area, 0 errors each: as built (submitting thread 41.4 ms, heavier route), `textures-extra` (35.8 ms); `sky-sharp` made about 700 pipelines at once and is not a default. Details in [audit 015](reports/AUDIT_015_BETA11_SOURCE.md).

## 2026-11-29 — beta.10 source and same-place comparisons (executable `7cacec84…8e71`, local `d4c290d`)

- Required source validation passes; `victory-gpu` 489 and `victory-hle` 190 library tests pass; launcher 31 cases; independent review of all ported changes: no correctness bug (one 4-byte tail write made whole after review). Three `watch` tests are intermittent only in parallel runs, on beta.9 as well; serial runs pass.
- Three sessions in the same forest area, 0 errors each: submitting thread 33.1 ms (as built), 38.4 ms (`fewer-threads`), 36.3 ms (`beta10-extra`); base FPS by load in [audit 014](reports/AUDIT_014_BETA10_SOURCE.md).

## 2026-11-29 — beta.9 release candidate (exact executable `f8ce6751…b993`, source `128fa5b`)

- Required source validation passes; `victory-gpu` library 466 passed, 0 failed; launcher 30 cases. Exact-executable probes and used-pipeline preparation pass.
- Confirmation session (Series X 1080p→1440p, 16x, generation off): submitting thread 37.1 ms median, base FPS 17.8 (3,000–3,999 draws), 17.0 (4,000–4,999), 10.2 (5,000–5,999, 2 intervals); 0 errors, 0 device removals, 0 null raw twins.

## 2026-11-29 — beta.9 source and same-place comparisons (exact executable `c5100a72…40be`, source `3d2b1de`)

- Required source validation passes; `victory-gpu` library 466 passed, 0 failed, 39 ignored; 4 new read-only GPU page tests; launcher 30 cases. Exact-executable probes: game file unchanged, no offline Discord activity, VI icon and exact caption; used-pipeline preparation complete.
- Three sessions in the same forest area (Series X 1080p→1440p, 16x, generation off), 0 errors, 0 device removals, 0 null raw twins in each. Submitting thread median 41.2 ms (as built), 37.6 ms (NVIDIA reference defaults), 40.7 ms (PR #1014 off); base FPS by load in [audit 013](reports/AUDIT_013_BETA9_SOURCE.md). Short and unmatched; no gain claimed.

## 2026-11-29 — beta.8.1 gameplay (exact executable `b127f504…3aca`, source `55a367e`)

- One session, Series X 1080p→1440p, 16x filtering chosen in the F1 menu, texture room 80%, reserve 3,072 MiB, generation off. The menu's save-and-restart closed the running game and started it again with the same launcher options and the saved filter (launch metadata: `Anisotropy 16`, `MenuSettingsApplied VICTORY_ANISOTROPY`).
- About five minutes in-world; the operator closed the game. 0 errors, 0 device removals, **0 null raw twins in all 327 descriptor intervals** (beta.7: about 590–650 per frame at its flicker moments). The operator saw no forest flicker.
- Base FPS medians by load: 16.6 (3,000–3,999 draws), 16.3 (4,000–4,999), 13.5 (5,000–5,999), 13.0 (6,000–6,999), 10.8 (7,000–7,999). Submitting thread preparing 38.7–56.5 ms/frame across those groups. Short and unmatched against beta.7's 1440p experiment (about 14.6 at 4,000–5,000 draws); no gain claimed.
- Two native `indirect` test expectations corrected to the default budget rule (`VICTORY_INDIRECT_REST` unset): test code only, now in required validation.

## 2026-11-29 — beta.8.1 source

- `victory-gpu` library compiled with release + fat LTO: 460 passed, 39 ignored, 2 failed; the same two native `indirect` tests fail in a debug build and on beta.7 on this machine (not in required validation; recorded in audit 012).
- `only_plain_anisotropic_samplers_are_raised`, sampler 6, menu 6, pipeline 25, descriptor 69, watch 48, draw 14 pass; launcher 29 cases.

## 2026-11-29 — beta.8 source regressions and reviews

- `a_raw_twin_in_a_list_slot_is_moved_not_nulled` (native, RX 9060 XT): failed before the list-slot change, passes after.
- `has_pending_follows_what_pending_holds`, `all_jobs_run_before_wide_returns` and the 36 shadow tests pass; `word_runs_are_the_dword_runs` also covers an unaligned start.
- Menu: 6 tests (every line fits and has its letters, the link stays under the note, the restart waits for the process and quotes the launcher, every value the menu saves is one the launcher allows). Title-window selection tests pass.
- Launcher: 27 synthetic cases (13 new: both 1440p modes, refused combinations, saved settings with an allow-list, `-IgnoreSavedSettings`, missing SDK fallback, frame generation saved alone, and the restart line run exactly as the menu runs it with an empty `-GameDirectory` and a log folder ending in `\`).
- Required source validation passes. Independent review: Rust changes correct; one high and two medium launcher/menu restart defects reproduced and fixed (audit 012).

No beta.8 application build, preparation or gameplay yet.
## 2026-11-28 — beta.7 application, preparation and gameplay

- Clean optimized build of signed `4cc8ccb` (Rust 1.98.1, znver2, 74 s), executable SHA-256 `c85b30b9…1079`, source paths remapped. Signed PR #18 CI passed for push and pull request; merged as `48d2959`; post-merge validation and the separate 0023 ES/EN notifications succeeded.
- Exact-executable probes: help, FSR provider check (upscaler 4.1.2, generation 3.1.6/3.1.7, signatures valid), inspection and no-execute binding (0 unresolved imports) exit 0; game file unchanged; no offline Discord activity; embedded VI icon identical to the source icon; exact caption present.
- Preparation: 33 carriers, 25,782 shaders cached, 203 unsupported (same as beta.6), 363 s; all 2,740 recorded used pipelines made in 25 s with 0 refusals and 0 worker failures.
- Gameplay: about six minutes, exit 0; cinematics 22.2–25.9, in-world 19.1–20.1 at about 3,000 draws, 14.2–17.9 at 3,500–4,500; 0 errors, 0 device removals. Private 1080p→1440p experiment: about 20 minutes, exit 0, a save written. [Audit 011](reports/GAMEPLAY_AUDIT_011.md).

## 2026-11-28 — beta.7 source regressions, native shaders and reviews

- `rechecks_reach_past_the_loading_screens` failed on the old schedule (last look 576 frames after upload) and passes; `the_looks_again_end_after_the_last_wait` walks the seven waits (5,376 frames).
- `a_scalar_a_lane_branch_writes_is_the_waves_after_the_join` (native wave64 on an RX 9060 XT): failed before the joins change (lane 0 read 0x5555 instead of 45) and passes after. Full native `victory-shader` suite on the same card: 293 passed, 0 failed; of six explicitly ignored cases, the same two documented alternatives (strict joins, flush-to-zero conversion) fail as before.
- `parked_recheck_tests` (two cases): far looks leave the census walk and return as parked; a parked slot written, changed or taken out never returns stale.
- `the_one_asking_holds_everything_once` passes on the old and new `ask_once`; debug builds now panic if a thread holding every asking asks again. 48 watch, 10 draw and 68 descriptor tests pass.
- Launcher tests: 14 cases (two new presence opt-out cases). Presence: policy/CLI/pwsh-lookup Rust tests and the isolated pipe suite pass. FSR installer: genuine copies verify, a one-byte-altered copy is rejected and set aside.
- Release build: 11 inherited warnings, none in beta.7 lines; clippy reports none on the 165 changed lines. Independent correctness review: no defects; its cost and test findings were addressed. Security review findings addressed as listed in audit 010.

No application build, preparation or gameplay for beta.7 yet.

## 2026-11-28 — beta.6 gameplay and beta.7 texture-staleness regressions

Beta.6 exact `8b8eda1`/`da81370…` gameplay, operator-closed, exit 0 after about 274 s. Capture A (180 s from loading) cinematic intervals 23.4–27.2 base FPS. Capture B in-world, only 44 s observed: nine intervals 17.7–19.4, median 18.6, ~3,000 draws; concurrent private analysis added CPU load. Generation OFF, 0 ERROR/device-removal lines. Presence: activity acknowledged with artwork during the title session and cleared at exit; profile visibility unconfirmed. No save write. Unmatched against beta.4; see [audit 009](reports/GAMEPLAY_AUDIT_009.md).

Beta.7 source: `small_neighbours_stay` and `views_of_no_memory_take_no_place` fail on base `33bd8c6` (exit 101) and pass after the adapted NVIDIA `71add4c` change; all 66 `descriptor::` tests pass. Required source validation at `879c54d` passed (launcher 12 cases, presence suite, selected Rust cases); `810a6fc` adds both regressions to required validation and they pass there. No application build, native GPU gate or gameplay for beta.7 yet.

## 2026-11-28 — beta.6 optional Rich Presence

Source `2f4c72f` passes required validation: 99 selected Rust/twelve launcher cases, eleven explicit omissions, plus the isolated local-pipe presence suite. The additional Rust cases verify title-only policy and explicit run-only CLI opt-out. Script integration tests exercise the same embedded invocation as the application and the standalone source helper: public application ID/image identity, fragmented READY, successful acknowledgement, rejected-image text fallback, PING/PONG, clearing after mock-title exit, unavailable/silent service, oversized/unknown-opcode rejection and absence of synthetic private user data in saved state. Tests never connect to real Discord or publish an actual activity.

A separate real-desktop connection-only probe with application 1576336210010312704 reached `Ready`, without setting activity. This does not establish title activity acknowledgement, profile visibility or image rendering. The maintainer supplied asset key `logo`; no bot/token/client secret is used. Code is isolated from rendering, bounded at connection/write/handshake/packet boundaries, watches the parent process and preserves previous acknowledgement evidence after exit. [Presence contract](DISCORD_RICH_PRESENCE.md). New executable/gameplay verification remains pending.

## 2026-11-28 — beta.6 queue experiment and array LOD correction

Required validation at `f925ab8` passed privacy/parser/fmt/check/clippy, 97 selected Rust and twelve synthetic launcher cases. Eleven explicit omissions: nine external-data format cases, one native DXIL array-LOD validation case and one optimized queue lab. The latter two were explicitly run and passed locally; omission from default CI is intentional. Existing runtime warnings remain. All 47 existing descriptor cases also passed on the local host; these overlap selected queue coverage and are not 47 additional unique tests.

Optimized native test binary, Rust 1.98.1/release/znver2, baseline 646d6e9 versus candidate 837a006: 12000 slots, 128 scans and 128000 mixed updates, seven samples. Scan median 60.4391→54.726 ms (−9.45%); updates14.3168→1.7408ms (−87.84%). Both runs pass three cases, including ordered-reference replacement/removal and deterministic service order. [Audit008](reports/GAMEPLAY_AUDIT_008.md) records ranges and limits. No FPS extrapolation.

Native DXIL regression 50d8fe5 fails before the shader correction with 1DArray's extra defined coordinate. Source 322f081 passes native validation for 1DArray, 2DArray, 1D, 2D, 3D, each exporting both clamped/unclamped LOD. The validator is required, never silently skipped. Separately, all nine native size/image cases pass after the correction; the buffer-query fixture explicitly requires AMD hardware and WARP and verifies all output. No title shaders/assets are included.

Beta.5 actual capture: requested 180 seconds/observed 152.610 seconds/136 process samples, normal exit 0. One two-draw 338.5 FPS transition excluded; 28 remaining intervals 12.5–25.8 base FPS, median 19.45, variable workload. Generation OFF, 5114 off/0 on/0 prepare failures; 0 ERROR/device-removal lines. Stale-upload counter reaches at least 16; visual repair and matched beta.4 comparison are not established. No beta.6 gameplay result yet.

## 2026-11-28 — deferred texture correctness and measured readback baseline

The stale deferred-upload regression failed before the guard (`c796dc0`, expected no claim, received first-upload claim). Source `086fba0` passes all four prelude cases, including unchanged staging flags when a newer host write suppresses the stale upload and ordinary/explicit-legacy behavior. Required validation at `31b7c3f` passed privacy/parser/fmt/check/clippy, 89 selected Rust cases and twelve launcher cases, with nine explicit external-format omissions. The four prelude cases are included in the 89. Existing runtime warnings remain; no all-runtime warning-free claim.

Native synthetic D3D12 copy/readback/tiling case passed in debug and optimized builds, with complete output/padding verification, four disjoint destinations, ordered repeated writes and a later invalid ticket. Source `62e9a12`, Rust 1.98.1/release/znver2 lab: seven samples 40.6012/43.5744/41.8985/41.2811/40.2473/40.3998/41.0683 ms per 512 readbacks; median 41.0683. This ignored native case is not hosted CI or gameplay coverage. Production readback ordering is unchanged; `land_many` is test-only.

Configured external-table beta.4 run: approximately 256 seconds, normal exit 0, partial requested capture 121.063 seconds/109 samples. Twelve late comparable-draw intervals 19.1–20.3 base FPS; generation OFF. Four explicit external-format tests passed locally; tables remain external/unpublished. Warning absence is not complete-image proof. See [audit 007](reports/GAMEPLAY_AUDIT_007.md) for transition exclusions, timer scope, evidence and limitations. No verified new-gameplay gain is claimed.

## 2026-11-28 — beta.4 compiler identity and branding source

Shader checkpoint `b0b8476` over merged `106ea214`: a synthetic size-query/load shader crashed the native AMD compiler before the correction. Dedicated size handles alone and identity protection of only handle calls still failed. Mask bisect isolated REUSE bit 4; disassembly showed a shared index chain. Scoping protection to the new size-query index/handle instructions now passes on both AMD hardware and WARP with default optimization and all fixture output verified. WARP first caught an expected-byte-count versus record-count mismatch; the fixture now expects forty four-byte records under existing fork semantics. Two pure regressions verify unrelated reuse and unused-query dead-code elimination. All nine size/image cases passed explicitly with `--include-ignored --test-threads=1`; hardware availability is required, no silent pass.

Required `VALIDATE_SOURCE.ps1 -AllowDirty` passed privacy/parser/fmt/check/clippy, 85 selected Rust cases, twelve launcher cases and nine explicit external-format omissions. An earlier full run before adding the window case passed 84; it is not a second independent coverage total. The native window case verifies the exact top-level caption after a title update and preserves a child label. The source generates an original ICO and embeds its resource through the Windows SDK, without new dependencies. Final optimized artifact/resource check and gameplay remain separate pending checks at this checkpoint.

Beta.3's actual crash, interval statistics, save-write snapshot and limitations are in [audit 005](reports/GAMEPLAY_AUDIT_005.md). No new FPS gain, flicker repair or full-game crash resolution is claimed. Default-main README PR #9 postmerge run 46149666316 succeeded for validate and separate ES/EN 0014 notification requests; it promoted documentation only.

## 2026-11-28 — shader scalar bounds and texture comparison checkpoint

Code checkpoint `46de99b` over published `d9b477a`. Added the synthetic fxceless `8ddcf358` scalar-code regression before changing the table: it failed with index 215 against 128 entries. Expanded the scalar-code tracking table to 256; all eleven `ir::tests` then passed. This proves that synthetic panic is repaired, not that this title's shaders, texture completeness or driver crash are fixed.

Required `VALIDATE_SOURCE.ps1 -AllowDirty` subsequently passed privacy/parser/fmt/check/clippy, 82 selected Rust tests and twelve synthetic launcher cases, nine explicit format omissions. New CLI/launcher coverage includes reserve omission, zero, 2048, bounds and forwarding/metadata while preserving inherited process state. The initial full check failed on a new reference to an unavailable logging crate; explicit CLI output fixed it before the successful run. No new dependency was added. No real GPU case was rerun for this source checkpoint.

No optimized application, exact-artifact probes, cache preparation, new gameplay measurement or next-version release was completed at this checkpoint. Beta.2's existing application and audit 004 remain the actual peaks-near-20-FPS observation, including its texture issues/crash. Proposed equal-budget reserve tests remain pending operator-controlled gameplay.

## 2026-11-28 — beta.2 release and exploratory gameplay, audit 004

Exact clean executable source `c620b6af327e476b408baf041b4a149e6b3900e0`, SHA-256 `063503f3c5ea59fce49174a9dfb854716a364aa3323c5260c5483c8378639543`. Optimized Rust 1.98.1/znver2 build and binary privacy scan passed. The exact executable passed help, official provider probe (upscaler 4.1.2, analytical generator 3.1.6, swapchain 3.1.7), hash-verified no-console inspection and no-execute binding with zero missing imports. Source validation remains 80 selected Rust cases/ten launcher cases/nine format omissions, plus one separately passed real D3D12 alias-lifetime case. Signed PR #6 and post-merge validate/paired 0011 notifications passed. Release ZIP SHA-256 `d1bd2dc883c48690cb8c9245f5d2983eff8a20e7cee9f0b5677cc2693c9347b6`; eleven entries verified, no private/game/SDK payload.

Actual user-driven Series S/portable/quality/budget 80/profile-recording run, generation-ready but initially OFF, direct file output. Operator reports playable peaks near 20 FPS, incomplete textures and a sudden crash. A requested 60-second read-only capture contains 43 process samples spanning 59.764 seconds and 12 FPS interval summaries. The first eight, before a large workload transition, span 15.6–18.8 FPS with median 17.95; the whole capture is not a fixed-scene benchmark. Later sparse-drawing intervals at 26.3/202.9/378.8 FPS are excluded from world-performance claims, and the final heavier interval fell to 8.8. A subsequent pre-crash interval reached 7.8. Different drawing workload from beta.1 prevents attributing the observed peaks to the code changes.

All 49 recorded generation summaries are OFF (23,938 off presents, zero on, zero prepare failures); 49 callback summaries report zero calls/accepted/requested outputs/failures. Process exit at 11:55:44 UTC is `-1073741819` (`0xC0000005`), not successful closure. No ERROR/device-removal line was observed in this runtime log. This does not identify the invalid access or prove any component uninvolved. Raw crash context, dumps and logs stay private. See [audit 004](reports/GAMEPLAY_AUDIT_004.md). Beta.1 remains the more stable observed reference; no stable-beta.2, complete-texture, 30-real-FPS or independently measured generated-display-rate claim.

## 2026-11-28 — AMD comparison source validation

Working basis work/amd-generation-next over 5b67b9, with focused correctness checkpoint 2b53dcd. Required validation passed privacy/parser/fmt/check/clippy, 80 selected Rust cases and ten synthetic launcher cases; nine explicit format omissions. Added coverage includes four title-window choices, reference zero/overflow/concurrent balance, pinned SDK generation descriptor layout and concurrent recording telemetry, plus CLI comparison prerequisites/ranges. Direct-file launch tests fill both pipes beyond their buffers and check exit/error metadata and inherited-environment restoration. An initial helper leaked asynchronous VoidTaskResult objects into its return value; the synthetic case caught it and explicit suppression fixed it before success.

Separately executed `cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib an_alias_source_is_held_after_the_title_releases_it -- --ignored --test-threads=1`: one actual D3D12 GPU case passed, host availability required. It proves the alias source remains alive after the title releases it and is freed after the held reference drops. The explicitly ignored hardware test is not silently counted as hosted-CI execution.

This checks source/contracts and GPU resource lifetime, not a new gameplay benchmark. Generation callback counts are successful SDK recording requests, not independently measured presented frames. Optimized exact-artifact and scene results remain separate. The previous operator-tested executable/cache remain intact.

## 2026-11-28 — first gameplay/active-FSR observation, audit 003

Same clean released artifact `1cf15caa4c8e738b94e16c0395d5334eb1d84196`, hash `c73c6bd9795c6bfa85e507692d6444ebd6dc317ffb821da771b0cf0f82825f64`; Series S/portable/native FSR quality/generation requested. The operator reports constant 15–16 FPS in gameplay. A read-only 60-second monitor ran 60.340 seconds and collected 45 process samples; eleven approximately five-second runtime FPS summaries within the timestamp span ranged 13.0–15.2, median 14.4. These are interval-summary statistics, not raw frame percentiles. The exact scene/camera was not observed and FG toggled briefly during the window.

Actual PC upscale recording and generation-enabled presents now appear. Five generation summaries timestamped within the capture total 727 on/68 off/zero prepare failures; their windows do not exactly align with capture boundaries. The FSR display multiplier in source is nominal two while on, not independent generated-throughput telemetry. No 30 real FPS, proven doubling or image-correctness claim. Median host preparation 52.3 ms/frame, copy preparation 30.3 ms, readback 20.1 ms; nested/overlapping timing components must not be summed. Missing pipelines and deliberately omitted indirect/ray-tracing draws remain. No fatal ERROR/device-removal entries in the inspected run; operator closure returned 0. Details and sanitized memory/counter limitations: [audit 003](reports/GAMEPLAY_AUDIT_003.md).

The overnight offline pass completed, exit 0: 25,782 shader containers cached/203 unsupported; 83,585 PSO recipes visited, 83,515 results including five without host pipelines, 70 isolated worker crashes; host library 3,160/3,160. A same-artifact direct-file-output diagnostic bypassed the earlier visible-console output stall and reached the reported session. It did not modify Windows settings and has not been shipped as a public launcher. No new application was built for this audit. Seven upstream heads/pins were checked; only NVIDIA changed since the preceding review. Required publication checks are recorded separately from runtime evidence.

This documentation checkpoint passed `VALIDATE_SOURCE.ps1 -AllowDirty`: privacy/PowerShell parsing, fmt/check/clippy, 71 selected Rust tests and seven synthetic launcher cases; nine explicit omissions. Existing imported warnings remain. Runtime code, defaults and the released executable were not changed.

## 2026-11-28 — exact optimized AMD FSR artifact and publication

Clean source `1cf15caa4c8e738b94e16c0395d5334eb1d84196`, Rust 1.98.1, Windows x64 MSVC/znver2. Optimized application build and ASCII/UTF-16 developer-path privacy scan passed. Executable SHA-256: `c73c6bd9795c6bfa85e507692d6444ebd6dc317ffb821da771b0cf0f82825f64`. Release asset digest matches. Package ZIP SHA-256: `d46759beb614d7556dbd980ade4db77ac33c9d64d324dbe5565617a275ef40f7`; inventory contains the application, manifest, licenses/notices and launcher/preparation/SDK-install helpers, without SDK DLLs, game files, caches, symbols or raw logs.

Required source validation passed again during guarded release publication: 71 selected Rust tests, seven synthetic launcher cases, nine explicit omissions, privacy/parser/fmt/check/clippy. [PR #3](https://github.com/ByBogdy/victory-bogdy/pull/3) validation and [post-merge CI/paired notification requests](https://github.com/ByBogdy/victory-bogdy/actions/runs/46101648680) succeeded. The prerelease targets the exact tested signed source, rather than the later merge commit.

One exact optimized `fsr-check --fidelityfx-dir <private SDK directory>` exited 0: real PC upscaler context 4.1.2 at 1280x720 to 1920x1080; analytical generator 3.1.6 and swapchain 3.1.7 selected. This creates/destroys an unused upscaler context and initializes providers; it does not dispatch or present generated frames. One hash-verified launcher `-InspectOnly` run passed. One `run` without `--execute`, Series S/portable/quality/native FSR generation requested, exited 0 with zero unresolved imports across the title and supplied DLLs. No title code executed in either inspection/binding case.

Two preceding optimized build attempts failed from allocation/LLVM OOM, including a single-Cargo-job attempt. A stale private diagnostic with excessive memory consumption was identified and stopped; the third single-job build then passed. No global memory/driver/Windows setting was altered. Earlier FPS observations were under different memory pressure and cannot serve as a controlled before/after performance comparison.

Expanded preparation: 34 supported local carriers, eight files over 2 GiB excluded; 25,782 shader containers cached, 203 unsupported, shader phase 330 seconds. Unsupported reasons remain 198 without a supported stage and five descriptor-read-as-data cases. It found 83,585 full PSO recipes from prior title runs; replay is still in progress. Cached shader counts do not represent rendered frames or completed driver pipelines.

One bounded actual-startup smoke ran for 120 seconds with Series S/portable/native FSR quality/generation requested. AMD's 1920x1080 interpolation swapchain was created. No fatal-error/device-removal entry was observed before the deliberately enforced timeout; the launcher and its own title child were then stopped, not a natural successful exit. Counters reported zero presents with generation on and zero PC temporal-upscale records. Thus loaded libraries and a real interpolation swapchain still did not establish active interpolation. Existing unsupported pipeline-method warnings remained. No UI navigation or gameplay scene was observed. Two idle-priority offline pipeline workers continued concurrently, so interval frame-rate counters from this startup are not a benchmark and are not promoted as gameplay FPS. A pipeline replay worker later failed with access violation; replay isolated that recipe and continued.

## 2026-11-28 — native AMD PC FSR development checkpoint

Basis: work/amd-fsr-performance over local c8cde62, before final source publication. Two PC FSR SDK layout/bounds tests passed; two CLI tests passed (explicit SDK required, baseline/interpolation-off default). Seven synthetic launcher cases passed, including SDK/profile/FG argument forwarding and missing-SDK rejection. These fixtures do not execute title code or load their synthetic DLL files.

An initial debug `fsr-check --fidelityfx-dir` run on the local Radeon created AMD PC upscaler provider 4.1.2 (1280x720 to 1920x1080), destroyed the unused context and initialized the signed FG libraries, exit 0. A second debug probe after explicit analytical selection also exited 0 and selected generator 3.1.6 and swapchain 3.1.7. Neither probe loaded title code or generated frames. Required pinned Rust validation subsequently passed: 71 selected Rust cases (54 existing, two CLI cases, 15 bridge/ABI/temporal-input cases), nine explicit format omissions, seven synthetic launcher cases, privacy/parser/fmt/check/clippy. Existing imported warnings remain. The final optimized artifact is still separate.

SDK v2.4.0 official commit 7539ae8b6568ad29ed78a753404351daf3b5cca7 was downloaded privately. Three file identities and valid AMD Authenticode signatures passed; AMD's license and a private hash inventory were saved. Current Windows-target cargo metadata has 82 registry dependencies, all already covered by the existing 85-package notice inventory. No DLL or raw log is added to public source.

## 2026-11-28 — beta gameplay slowdown

Existing clean application `610da42` reused. Operator reports about 30 FPS in menus, 3–4 in game. The later beta log records final world-workload summaries of 2.7, 2.7 and 3.2 FPS, memory-remapping waits and GPU device removal 0x887A0006. These are changing-workload interval averages, not a controlled benchmark. NVIDIA's reported 15 FPS requested Series X/DLL/FG options with effective frame type unknown. See [audit 002](reports/STARTUP_AUDIT_002.md).

`pwsh -NoProfile -File scripts/tests/PLAY_AMD.Tests.ps1`: five synthetic cases passed: baseline isolation/restoration, isolated no-wait switch, manifest mismatch rejection, failure restoration, and unknown identity without a manifest. No title/GPU workload ran. Actual post-change gameplay is pending. Private monitor metadata now verifies the running artifact instead of hardcoding alpha.



Validation completed: `scripts/VALIDATE_SOURCE.ps1 -AllowDirty` exited 0: privacy/PowerShell parsing, policy fmt/clippy, runtime fmt/check, 54 selected Rust tests passed with nine explicit format cases ignored, plus five synthetic launcher cases. Existing imported warnings remain. The actual 610da42 artifact also passed hash-verified `PLAY_AMD.ps1 -InspectOnly -SkipPreparation -Console series-s -TextureNoWait` (exit 0); inspection only, no title execution or GPU workload.

## 2026-11-28 — AMD preload experiment

Working tree on `experiment/amd-preload` over `d4e7f09`, runtime 0.2.0. Selected checks: **54 passed, nine explicitly ignored**, no failures: original library 5; formats 38/9 ignored; source-output policy 4; inactive entitlement 1; frame statistics 1; worker validation 1; full-state PSO roundtrip/torn writes 2; shader cache reuse/damage 2. Runtime compilation, formatting, policy-library clippy and source privacy passed. This is not the entire imported test suite.

Optimized application and binary path privacy scan passed. First actual Radeon preparation of the shader archive and executable completed with 25,701 unique containers cached, 203 unsupported, 380 seconds, zero known full PSOs and exit 0. Unsupported cases: 198 without a supported stage, five descriptor-read-as-data cases. No gameplay improvement measured. A long progress-message gap ended normally; no compiler hang was established. The first helper failed before engine execution due to a reserved PowerShell variable; the corrected helper completed.

Expanded automatic discovery diagnostic subsequently found 33 eligible files and excluded eight over 2 GiB. It did not change the cache. Its full run, a clean checkpoint build, actual title test and subsequent PSO replay remain separate pending checks. Use the same executable path for prepare/play. Shader counts include new and reusable translations, not driver pipelines or rendered frames.

## 2026-11-28 — initial performance foundation

Source implementation commit: `9303966`. Independently validated source/documentation checkpoint: [`1178024`](https://github.com/ByBogdy/victory-bogdy/commit/1178024277ce31ed48f3fbc5f245e00b1b9969f6).

Local environment: Windows x64 with the pinned Rust 1.98.1 MSVC toolchain. CI: GitHub-hosted `windows-2025`, same pinned Rust. No game data or GPU workload is used by these tests.

| Check | Observed result |
| --- | --- |
| `cargo test --workspace --locked` | 5 passed, 0 failed, 0 ignored |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --workspace --locked -- -D warnings` | Passed |
| PowerShell parsing and publication hygiene | Passed |
| Automatic source push after commit | Verified by matching local and remote commit |
| Independent CI validation | Passed: [run 46088958891](https://github.com/ByBogdy/victory-bogdy/actions/runs/46088958891) |
| Bilingual Discord workflow | Both Spanish and English notification requests completed successfully in the same run |

The five unit tests cover duration-based FPS calculation, invalid frame data, CPU-bottleneck behavior, bounded GPU-driven scale control/hysteresis and rejection of incomparable or regressing benchmark candidates.

## 2026-11-28 — experimental runtime source and first application

Working-tree implementation is based on the documented DexNom checkout and Bogdy changes; the final source commit is recorded by the build manifest and prerelease. The first local application was built with Rust 1.98.1, Windows x64 MSVC, `target-cpu=znver2`.

Observed checks:

- Runtime workspace compilation check: 90 packages compiled successfully.
- First optimized application compilation: completed successfully.
- `--help`: passed; the application exposes the actual inspect/census/translate/warm/run/config/frame-stats commands.
- `inspect` on the authorized local executable: exit 0.
- `run` without `--execute`: exit 0, title and supplied DLL imports bound with zero unresolved imports. No title code executed.
- Format/texture tests: 22 passed, 0 failed, 8 explicitly ignored. Four require external format tables; the remainder are benchmarks/reference-file tests.
- Offline store regression: passed; no active game entitlement is fabricated.
- Application frame-statistics integration: 1 passed.
- Original five performance-policy tests, format and library lint: passed.
- Four source-directory policy regression tests passed after removing the production build-path literal. The selected suite totals 33 passed and 8 explicitly ignored format cases; other filtered tests are not claimed as executed.

The first draft binary's privacy scan found an embedded source-workspace path in the imported asset-policy helper. That binary was not uploaded. The production helper was changed to rely on canonicalized source markers, and the builder now checks both ASCII and UTF-16 data for actual developer paths before producing a publishable manifest. Symbol files and raw build logs are excluded from release packages. The follow-up policy checks and final build scan are recorded with the published manifest/checkpoint.

## Limitations

- The original smoke tests only inspected/bound the image. Subsequent actual startup tests reached menus/loading and then severe stalls; see reports/STARTUP_AUDIT_001.md. Sustained gameplay remains unverified.
- No gameplay, graphics correctness, FSR, Frame Generation, temperatures or game FPS has been verified.
- Private CPU/RAM/storage microbenchmarks are not game benchmarks and are not public machine reports.
- A compilation or green CI run does not establish a playable build.

Future entries must include the exact source basis, commands, scenario, duration, trial count, cache state, outcome and limitations. Record negative results; do not silently replace them with later successes. Public summaries must omit personal data and proprietary material.
