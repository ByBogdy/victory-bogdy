# Verified test record

## 2026-12-03 — beta.19 application release

Source validation, the library tests and 51 launcher-script cases pass. Release EXE `efadec7b…2693` (znver2) and `9718e516…` (generic) from signed `799bafc`, ZIPs `afbe5767…169a` and `57547ba6…c032` (digests verified on GitHub). The sessions were played with the test build of `5946f5b` (same runtime code), not with these executables. Details: [audit 023](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_023_BETA19_SOURCE.md).

## 2026-12-03 — beta.18 application release

Source validation, 715 graphics library tests and 51 launcher-script cases pass. Release EXE `7d2266c0…28a8` (znver2) and `d34c4a1b…` (generic) from signed `d64dcf7`, ZIPs `c5d22289…1a01` and `d157c208…855f` (digests verified on GitHub). The sessions were played with the test build of `73a55da` (same runtime code), not with these executables.

## 2026-12-02 — beta.17 application release

Source validation and 51 launcher-script cases pass. Release EXE `0ecb8200…b9b0` from signed `d5dbc8c`, ZIP `9b23d30a…5a4e` (digests verified on GitHub). The sessions were played with the test build of `5996c0b` (same runtime code before `cargo fmt`), not with this executable: 18.8–19.9 base FPS at about 2,000–2,700 draws, 16.0–16.7 at 3,300–4,500, 0 errors. Details: [audit 021](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_021_BETA17_SOURCE.md).

## 2026-12-01 — beta.16 application release

Required source validation, 1,302 runtime library tests and 51 launcher-script cases pass. Release EXE `35185cf5…9417` from signed `4e1be9a` (byte-identical to the tested build), ZIP `2062763e…bc49` (digests verified on GitHub): play on the test PC (Series S + AMD FSR quality + FG x2, room 80 %, short sessions) cutscenes about 27.5 real FPS (peaks 28–29; beta.15 about 26), 19.7–21.6 in the world depending on the area, 0 errors, 0 device removals; `b16-normal` median 41.5 ms = 24.1 real FPS (beta.15 43.9 ms = 22.8), p95 70.9 ms (70.7), 17 frames over 100 ms (26), cutscenes about 27. Details: [audit 020](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_020_BETA16_SOURCE.md).

## 2026-12-01 — beta.15 application release and launcher 0.1.4

Required source validation and 1,233 runtime library tests pass (`victory-gpu` 625, `victory-hle` 197, `victory-shader` 316, `victory-loader` 46, `victory-formats` 49); launcher script 42 cases. Release EXE `d79f66ed…d60d` from signed `9245be8`, ZIP `816649e3…8d89` (digests verified on GitHub): play on the test PC (Series S + AMD FSR quality + FG x2) cutscenes about 26 real FPS (25.2–27), 19–23 in the world, at most 1–2 frames over 100 ms per 5 s, 0 errors; `rt-lite` cutscenes about 20–21, 15–17 in the world, no black first start; `rt-lite-b14rt` about 20.2. Details: [audit 019](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_019_BETA15_SOURCE.md).

## 2026-11-30 — beta.14 application release

Required source validation and 1,204 runtime library tests pass (`victory-gpu` 607, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 49); launcher script 42 cases. Release EXE `95da4b80…a2e2` from signed `c4dbea2`: exact probes pass; play on the test PC (Series S + AMD FSR quality + FG x2, about 3 minutes) 19.2 / 19.6 / 16.0 real FPS at 2k / 3k / 4k draws, median 18.8, submitting thread 34.5 ms, cutscenes about 25.6, 0 errors, 0 device removals; `rt-lite` (about 4.5 minutes) 19.0 / 15.9, cutscenes about 22, card memory 82.8 %, 0 errors. Asset digests verified on GitHub. Details: [audit 018](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_018_BETA14_SOURCE.md).

## 2026-11-30 — beta.13 application release and launcher 0.1.3

Required source validation and 1,172 runtime library tests pass (`victory-gpu` 583, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 41); launcher script 42 cases; launcher app 7 tests. Release EXE `23f52328…f4de` from signed `34399c7`: exact probes pass; play on the test PC (Series S + AMD FSR quality + FG x2, about 5 minutes) 17.3 / 17.4 / 16.6 / 15.0 real FPS at 2k / 3k / 4k / 5k draws, submitting thread 36.9 ms, 0 errors, 0 device removals, no flicker in cutscenes; `rt-lite` (about 6 minutes) 15.8 at 3k draws, card memory 84.5 %, 0 errors. Asset digests verified on GitHub. Details: [audit 017](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_017_BETA13_SOURCE.md).

## 2026-11-29 — beta.12 application release and launcher 0.1.2

Required source validation and 1,097 runtime library tests pass (`victory-gpu` 558, `victory-hle` 196, `victory-shader` 302, `victory-formats` 41); launcher script 42 cases; launcher 6 tests. Signed PR #34 passed CI and was merged; the release and the launcher are built from signed `c911af0` and their assets were verified against server digests. Gameplay sessions on the test PC with the tested build: normal, rt-lite and rt, 0 errors. Details: [audit 016](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_016_BETA12_SOURCE.md).

## 2026-11-29 — beta.11 application release

Required source validation and 1,034 library tests pass (`victory-gpu` 510, `victory-hle` 191, `victory-shader` 294, `victory-formats` 39); launcher 31 cases; independent review: no blocking bug. Signed PR #31 passed CI and was merged; the release is built from signed `4dd0c9f` and its assets were verified against server digests. Confirmation session with that executable: 18.5 / 16.6 base FPS at 3–4k / 4–5k draws, 0 errors. Details: [audit 015](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_015_BETA11_SOURCE.md).

## 2026-11-29 — beta.10 application release

Required source validation, 489 `victory-gpu` and 190 `victory-hle` library tests and 31 launcher cases pass; independent review of every ported change found no correctness bug. Signed PR #29 passed CI and was merged; the release is built from signed `508e461` and its assets were verified against server digests. Same-place sessions and the release confirmation: [audit 014](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_014_BETA10_SOURCE.md).

## 2026-11-29 — beta.9 application release

Required source validation and 466 `victory-gpu` library tests pass on the release tree; launcher 30 cases. Exact-executable probes and used-pipeline preparation pass. Signed PRs #25 and #26 passed CI and were merged; the release is built from signed `d80255b` (executable `91ad1e85…c338`, runtime identical to the played `128fa5b`); release assets verified against server digests. Launcher 0.1.0 (PR #27): 2 tests; installs and starts releases on the test PC. Confirmation session: submitting thread 37.1 ms median, 17.8 / 17.0 base FPS at 3,000–3,999 / 4,000–4,999 draws, 0 errors, 0 device removals. Details: [audit 013](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_013_BETA9_SOURCE.md).

## 2026-11-29 — beta.8.1 application release

Source validation on the exact release tree passes; the `victory-gpu` library built with release + fat LTO passes 460 tests. Clean optimized znver2 build; exact-executable probes: game file unchanged, no offline Discord activity, embedded VI icon and exact caption verified; preparation of all 3,289 used pipelines with 0 failures. Signed PRs #21, #22 and #23 passed CI and were merged; release assets verified against server digests. Gameplay (one session, 1080p→1440p, 16x): 0 errors, 0 device removals, 0 null raw twins, F1 save-and-restart verified, base FPS medians 16.3 at 4,000–4,999 draws and 10.8 at 7,000–7,999. Details: [audit 012](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_012_BETA8_SOURCE.md).

## 2026-11-28 — beta.7 application release

Source validation on the exact release tree: 113 selected Rust cases, 14 launcher cases and the isolated Discord suite. Native shader suite on an RX 9060 XT: 293 passed, 0 failed. Clean optimized znver2 build; exact-executable help, FSR provider (4.1.2; generation 3.1.6/3.1.7), inspection and no-execute binding (0 unresolved imports) passed; game file unchanged; no offline Discord activity; embedded VI icon and exact caption verified. Preparation: 25,782 shaders (203 unsupported), all 2,740 used pipelines with 0 failures. Signed PRs #18 and #19 passed CI and were merged; release assets verified against server digests. Gameplay observations: [audit 011](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_011.md).

## 2026-11-28 — beta.6 application landing

Documentation-only main update. Actual clean application source 8b8eda1 passed99 selected Rust/twelve launcher cases, eleven explicit omissions (nine external-format cases, one native LOD gate, one optimized timing lab), plus isolated local-IPC tests. Native gates executed separately: five pixel-program dimensions validate after the LOD correction; all nine size/image cases pass, preserving the required AMD/WARP query regression. Existing descriptor checks overlap coverage and are not added twice. Main's own validation/test counts remain separate.

Optimized Rust 1.98.1/znver2 build 3m31, binary privacy scan, help, signed AMD SDK/context, inspection, no-execute binding 0 missing, original VI icon resource byte match and requested caption checks passed. Exact EXE SHA-256 da81370952f59108f7b9d6bedd6c153f7ff35712dd86aa91923a1ab0edc24e2b. Original game hash unchanged; offline probes do not publish presence. PR15 signed exact-tree checks pass and merge 33bd8c6 is verified. [Audit 008](reports/GAMEPLAY_AUDIT_008.md) records the synthetic CPU baseline/comparison and beta.5 changing-scene results without claiming new gameplay FPS.

Presence tests use isolated fake pipes for fragments, identity/logo, acknowledgement, rejected-image text fallback, ping, parent-exit cleanup, unavailable/silent service and malformed packets. No real activity is set during tests; a real Discord handshake-only probe reaches READY. Actual gameplay acknowledgement/profile/artwork verification is pending. [Presence contract](DISCORD_RICH_PRESENCE.md).

## 2026-11-28 — beta.5 exact application and audit 007 landing

Documentation-only main update. Exact beta.5 application source 4ca0021 passed required 89 selected Rust/twelve launcher/nine explicit omissions, including four prelude regressions after the old stale-upload decision failed its new regression. Separate native synthetic D3D12 tests verify all pixel/padding bytes, copy order and invalid-ticket handling in debug/release. The optimized native baseline median 41.0683 ms per 512 readbacks is not a frame-time result; the gameplay copying-back timer excludes texture landing. No production readback parallelism/deduplication is imported.

Optimized clean application, private-path scan, exact executable help, signed AMD upscaler 4.1.2/analytical generator 3.1.6/swapchain 3.1.7 probe, inspection, no-execute binding (zero missing imports) and original embedded VI icon byte match passed. Original game hash unchanged. SHA-256 cb4664745e57c92a93b9d99ecba926e4e25e8cd1c5b577fd124c69ce4bf83cf4. No beta.5 gameplay test yet; main's own CI counts stay separate.

Configured-table beta.4 preferred reference: about 256 seconds, normal exit 0; partial capture 121.063 seconds/109 samples, twelve late intervals 19.1–20.3 base FPS, generation OFF. Explicit sparse/transition outliers excluded. No matched-scene speedup or complete-image claim. Four external-format tests passed locally; data stays external and is not redistributed. [Audit007](reports/GAMEPLAY_AUDIT_007.md).

## 2026-11-28 — no-argument startup and beta.4 audit 006

Invoking the unchanged released a245251 binary with no arguments prints command-line help and exits 2. The documented ZIP includes the required eleven files; its existing server digests remain unchanged after bilingual setup instructions were added to the release page. Setup steps were checked against the actual launcher/provider scripts, including the required game filename and external-table environment variable. No new startup-guide executable is claimed.

The user-run beta.4 session exits 0 after about 4m41s. Audit 006 describes the minute's interval/sample limits, operator roughly20-FPS report, delayed textures, time-budget backlog and the separate missing-table warning. The existing external-table parser test explicitly fails without a configured table file. The previously pending main postmerge run 46174310122 succeeded for validate and separate 0016 ES/EN notify. This main documentation change is separate from future runtime modifications and hardware compatibility testing.

After locating an existing local external file, four explicitly requested format cases passed with process-scoped configuration: `the_shipped_tables_parse`, `bucket_lookup_matches_a_scan_of_the_starts`, `payload_step_matches_the_reference_decode`, `bc7_dictionary_indices_line_up`. The absent-table parser test had failed first. No fixture/title payload is published; these four cases are not counted as hosted CI execution or proof of game image/FPS improvement. The table remains external and is not assigned the source repository's license.

## 2026-11-28 — beta.4 landing documentation

This main update changes documentation only. The experimental application at exact source `a245251` passed its required 85 selected Rust/twelve launcher cases and nine explicit omissions; separate native AMD/WARP size/image cases, optimized build/privacy/probes/icon and bounded preparation results are attributed to that branch/application, not main's older code. Signed PR #10 proposal checks passed. No new gameplay/FPS/texture correctness result is inferred. The release manifest and asset digests identify the shipped application.

Additional exact-artifact replay completed 70/70 recipes from the earlier failed-worker list on the actual hardware, each in its own process, zero host-pipeline refusals, crashes or timeouts. Maximum timeout was 180 seconds per child; the safety stop after three failures was not reached. Wall time about 4m49s. The original exclusion file's SHA-256 still matches its before-beta.4 backup; no global exclusion reset or title execution. This primes driver caches without claiming complete host-library persistence, image correctness, a new FPS result or a single cause for all earlier worker failures. Bounded preparation separately completed 512 used PSOs/zero refusals/crashes; all 33 selected carriers produced 25782 cached shaders/203 unsupported in 285 seconds.

## Current experimental application pointer — 2026-11-28

README update records actual beta.3 results from experiment/amd-preload/f2b591d; it changes no runtime on main. Beta.3's required82 selected Rust/12 launcher cases and later changing-scene gameplay are distinct from validation of this older main branch. Operator peaks21–22 FPS, first capture14.5–20.2/median16.7 and later crash are described in both READMEs. No new application or gameplay gain is produced by these documentation changes.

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

Published artifact follow-up: five server digests/tag source and eleven ZIP entries verified. ZIP SHA-256: 5dcd3259e1b3634b7e8a15afddc57fe1c19f41001ab5d51479aa04287b20c171. Exact executable preparation completed: 25,782 cached/203 unsupported shaders in 288s, all 512 bounded used PSOs made in6s with zero refused/crashed workers in the batch. Old70bad markers retained; not full-library preparation. Actual beta.6 gameplay remains unverified.
