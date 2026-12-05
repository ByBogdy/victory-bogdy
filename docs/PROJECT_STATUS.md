# Project status

## v0.2.0-beta.22 — 2026-12-05

The defaults are the tester's set `b22h` over the beta.21 defaults: the title's detail distance really set to its own 1.0 (the beta.18 to beta.21 value 0.5 only rewrote a scale the title had already turned into a distance), small far objects culled, far cars simpler, grass without shadows, and the title's texture, tree and far-tree quality levels at 2 instead of Series S's 1, 0 and 0. On the test PC (Ryzen 5 3600X + RX 9060 XT 16 GB, Series S + FSR quality + frame generation 2X, short runs) light scenes run as beta.21 and the busiest ones faster (13.6 against 9.3 real FPS above 8,000 draws), with 0 errors; the tester saw sharper far trees, much sharper with the Series X 1080p + FSR picture. Beta.22 also brings the F1 FPS limit, INTERIOR LIGHT and AMD FSR VERSION. Beta.22 becomes the recommended release in place of beta.21. Open: far trees still somewhat soft at 1280x720; 8 GB cards with the higher levels unverified. Details in [audit 026](reports/AUDIT_026_BETA22_SOURCE.md).


## v0.2.0-beta.21 — 2026-12-04

The defaults are the tester's set `b21m` over the beta.20 defaults: direct copy-back, write-watch asking cuts, safe diff sends and 4 KiB own-write notes, DirectStorage wake-one/oldest-first with a decoded cache, audio off the title's threads, 24 ms a frame for texture passes, the partial-texture clamp, the far-depth occlusion stand-in and the mouse camera. On the test PC (Ryzen 5 3600X + RX 9060 XT 16 GB, Series S + FSR quality + frame generation 2X, same route, short runs of about 3 minutes) the real FPS median was 19.8 against beta.20's 18.4, 19.2 against 16.3 at 4,000-6,000 draws, and CPU preparation about 24 ms a frame against about 30, with 0 errors. Beta.21 becomes the recommended release in place of beta.19. Open: some textures may still flicker or load late; the F1 FPS limiter is planned for beta.22; `VICTORY_GUARD_PAGES` stays off. Details in [audit 025](reports/AUDIT_025_BETA21_SOURCE.md). The beta.21 sections below are the history of the test sets.

## Beta.21 E isolated sharpness trial — 2026-12-04

Opt-in `b21d` keeps D's exact executable and texture-pass cap, changing only `VICTORY_FSR_MIP_BIAS` from its upscaled-scene default −0.5 to −1. The purpose is to test whether loaded levels can look sharper; it cannot force the title to stream higher mip levels. Launcher tests and `-InspectOnly` pass, gameplay/visual/FPS untested. D remains the local visual reference. The 4-KiB guard-page FPS lead in foxhound is a much larger write-watch change and is not included in E.

## Beta.21 C diagnostic session and D texture budget trial — 2026-12-04

Clean source `6c31dd3` passed full validation and produced an optimized application (SHA-256 `d878ee6c4da37d0a76e266307baf700cd9e0ab825093d886bd15a19f2be22d74`). A local C session used the same `b21b` settings as B, adding only queue telemetry. In 46 nonempty five-second queue samples, 45 had more due first-look slots than due retries; the first-look peak was 12,062. The card-room counter reached 8,010 held slots early, then stayed flat while first-look backlog continued. These are queue snapshots and cumulative counters, not a visual fix or FPS gain. Opt-in `b21c` changes only the combined texture-pass frame cap from 16 to 24 ms on top of B/C. In a short D session, the tester reported noticeably better texture loading, some blurry textures, no black textures seen and FPS feeling good. D ended with exit code 0 and no ERROR/panic/device-removed lines. Draw-binned log medians vary by load and route; no controlled FPS gain is established. Keep the existing public default until a matched route and remaining blur are reviewed.

## Beta.21 AMD source candidate — 2026-12-03

Local branch `perf/amd-beta21` carries the beta.20 baseline plus a bounded remap guard and experimental partial-texture mip clamp (`b21b`; `b21a` leaves the clamp off). Captured mouse motion now feeds the virtual camera stick; F1 releases the pointer and accepts row clicks, with camera speed and Y inversion choices. F1 also offers selectable assignments for the keyboard and controller A/B/X/Y buttons, saved for the next start; other controls keep their current layout. Source checks pass; no beta.21 application has yet been built or played, so texture, interior and FPS gains are unverified. The interior comparison and broader binding capture are still in progress. See the private beta.21 plan and `docs/PROVENANCE.md`.

## Beta.20 AMD — 2026-12-03

Texture passes get 16 ms a frame and two Darner pieces are on by default (set `b20i`). The tester saw no black textures in front, which beta.19 still showed, and played it for about 3.5 minutes with 0 errors: 23.1 / 17.1 FPS at 2,500 / 4,000 draws (41 lines). Some flicker remains. The F1 menu answers the mouse.

## Beta.19 AMD — 2026-12-03

The graphics heap twin (Darner), heap buffer spans and lazy lists (longroad) and the texture look backoff are on by default. The tester played the default set for about 9 minutes with 0 errors and liked it best of the round. Real FPS without frame generation, by a straight-line fit at 2,500 / 4,000 / 8,000 draws: 22.3 / 18.5 / 12.7 (89 lines), against 19.0 / 16.0 / 11.3 for beta.18 the same afternoon (97 lines) and 19.9 / 16.8 / 11.8 at noon (82); a short earlier session of the same set gave 18.3 / 16.3 / 12.6. Routes were not the same: an indication on one PC. One black texture was seen, cause unknown. `VICTORY_CBV_ALIGN` (flicker) is off, and ray tracing keeps the beta.18 switches. See [audit 023](reports/AUDIT_023_BETA19_SOURCE.md).

## Beta.18 AMD — 2026-12-03

The tester found textures and FPS better than beta.17's. Short sessions on the test PC, 0 errors: real FPS without frame generation, by a straight-line fit of frame time on draws over 5-second log lines: 18.8 / 16.7 / 12.8 at 2,500 / 4,000 / 8,000 draws per frame (16 lines), against 17.3 / 15.7 / 12.5 for beta.17 (6 lines); routes were not identical. The longest session lasted about 8 minutes. Textures ahead of a moving car still arrive late. See [audit 022](reports/AUDIT_022_BETA18_SOURCE.md).

## Beta.17 AMD — 2026-12-02

Lit interiors (ReVIctory's stand-in for the traced indirect light) and clearly better textures in the tester's opinion, now the defaults; short sessions, 0 errors, 18.8-19.9 real FPS at 2,000-2,700 draws. No real FPS gain over beta.16 demonstrated; exteriors, long sessions and 8 GB cards not verified. See [audit 021](reports/AUDIT_021_BETA17_SOURCE.md).

## Beta.16 AMD — 2026-12-01

Sharper textures (FSR mip bias, sharpening, 16x anisotropy), frame generation without double images of fast objects, shader and copy fixes from the forks, and the tester's best-of CPU/submission set as the default. Short sessions on the test PC: cutscenes 27.5 real FPS (peaks 29; beta.15 ~26), 19.7 in the world in one session; test build values (`b16-normal`) median 24.1 (beta.15 22.8), 17 frames > 100 ms (26); 0 errors. First cutscene laggy, bar flicker (`fg-bars`), first rt-lite start may compile live; 30 real FPS not reached. See [audit 020](reports/AUDIT_020_BETA16_SOURCE.md).

## Beta.15 AMD — 2026-12-01

Steadier FSR presentation (late presents from ~25 % to under 10 %), draw waits that end when the driver compile begins, six shader fixes and a capped read-back pool. Short sessions on the test PC: cutscenes ~26–26.5 real FPS (beta.14 24–26), 20–20.8 at 2,000–2,999 draws, submitting thread ~30.5 ms, 0 errors. rt-lite slower than beta.14 (beta.16 work). See [audit 019](reports/AUDIT_019_BETA15_SOURCE.md).

## Beta.14 AMD — 2026-11-30

Submissions sent by a thread of their own, lighter guarding, posted texture-queue notes, a BCPack decoder about twice as fast, texture flip and terrain fixes. Short sessions on the test PC: about 2 real FPS more than beta.13 at medium load (19.5 at 3,000–4,000 draws), submitting thread 31.9 ms (36.9), 0 errors; rt-lite also better. Long sessions and 30 real FPS not verified. See [audit 018](reports/AUDIT_018_BETA14_SOURCE.md).

## Beta.13 AMD — 2026-11-30

Real and generated FPS on the FPS line with frame generation, the beta.12 audit's bug fixes, a guard against AMD driver compiler crashes, two exact CPU cuts, ray tracing memory giving way to textures and BVH page reclaim, and many opt-in comparison sets; launcher 0.1.3. Short sessions: about 1 FPS more than beta.12 at medium load, 0 errors; long sessions and 30 real FPS not verified. See [audit 017](reports/AUDIT_017_BETA13_SOURCE.md).

## Beta.12 AMD — 2026-11-29

Sky pipelines made at first use (banded sky), RDNA 4 meshlet culls left out (cutscene device loss), heads' skin map made at creation, FSR 3 frame generation presenter sleeping instead of spinning, menu-blur history restart, write-watch and lock cuts, exact shader fixes; new `1080p-fsr` picture; opt-in ray tracing (`rt-lite`, `rt`) with preparation using the set's switches; launcher 0.1.2 with a ray tracing option, off by default. Same mode as beta.11 (Series S + FSR quality + FG x2): cutscenes 24–26 base FPS (22–25), 18.3 / 17.9 at 2–4k draws (17.3 / 17.2), heavy load about the same, submitting thread 36.4 ms (40.2), 0 errors; operator: best beta so far, better textures. Ray tracing costs about 5 FPS; `rt` full fills 89.7 % of the card budget. 30 real FPS not reached. See [audit 016](reports/AUDIT_016_BETA12_SOURCE.md).

## Beta.11 AMD — 2026-11-29

Texture correctness fixes on by default: slots count as uploaded only when their levels are staged, neighbouring textures re-upload instead of blanking, BC7/packed RGB footprints, BCPack lanes, out-of-memory retry, sampler LOD for no-mip filters, anisotropic point mips, shader a16/g16 and d16 fixes, cube queries; landings off the submitting thread. Sessions: 0 errors, no black surfaces reported, 14–16 FPS in heavy areas; the operator saw no visual difference against the opt-in texture set. The sky question moves to beta.12. See [audit 015](reports/AUDIT_015_BETA11_SOURCE.md).

## Beta.10 AMD — 2026-11-29

Lock cuts in list translation (RAZDA4A-XEN, VIctory-AMD-4K, VIctory-RDNA), card and copy paths (VIctory-NVIDIA #1322, #1345, #1637, #1561 part A), Zen 2 small copies (#2116) and the foxhound write-fault wait, all exact and on by default; riskier ideas opt-in. Same forest area: submitting thread 37.1 → 33.1 ms per frame, base FPS 18.6 / 17.4 at 3–4k / 4–5k draws (beta.9: 17.8 / 17.0); fewer worker threads and the opt-in set measured slower. 30 real FPS not reached. Next: texture room for areas whose textures wait for memory, the sky. See [audit 014](reports/AUDIT_014_BETA10_SOURCE.md).

## Beta.9 AMD release — 2026-11-29

Read-only GPU pages are no longer declared shader-writable (adapted from VIctory-NVIDIA PR #1014), the retired-object queue is split by thread (PR #139), and the launcher can run named comparison sets. One executable was played three times in the same forest area: the NVIDIA reference's defaults gave the lowest submitting-thread time (37.6 ms median against 41.2) and the best heavy-load intervals, and are beta.9's portable defaults; PR #1014 itself is about neutral on this machine. Released as `v0.2.0-beta.9` from signed `d80255b` (executable `91ad1e85…c338`; runtime identical to the played `128fa5b`, executable `f8ce6751…b993`) after a confirmation session (submitting thread 37.1 ms, 17.0–17.8 base FPS at 3,000–4,999 draws, 0 errors). 30 real FPS not reached. Next: beta.10 (list-translation lock cuts, Zen 2 items, sky). See [audit 013](reports/AUDIT_013_BETA9_SOURCE.md).

## Beta.8.1 AMD release — 2026-11-29

Released as `v0.2.0-beta.8.1` from source `55a367e` (executable SHA-256 `b127f504…3aca`), after one gameplay session: no forest flicker seen, 0 null raw twins, the F1 menu's save-and-restart verified, 16x filtering on without errors, base FPS 16.3 median at 4,000–4,999 draws and 10.8 at 7,000–7,999 at 1080p→1440p. Still CPU-bound on the submitting thread (about 39–57 ms/frame preparing). Beta.8 was not released separately. Next: beta.9, aimed at that thread's work (threads, refresh, pipelines). See the [release notes](releases/v0.2.0-beta.8.1.md) and [audit 012](reports/AUDIT_012_BETA8_SOURCE.md#beta81-gameplay).

## Beta.8.1 AMD source candidate — 2026-11-29

Beta.8 plus a whole-program optimized build (fat LTO), two small exact CPU cuts on the submitting path and an optional 16x anisotropic filter where the title already filters anisotropically (off unless chosen in the launcher or F1 menu). Built to be tested beside beta.8; see [audit 012](reports/AUDIT_012_BETA8_SOURCE.md#beta81-additions). No FPS or quality gain is claimed before that test.

## Beta.8 AMD source candidate — 2026-11-29

Beta.8 targets the beta.7 priorities: lower CPU use on the submitting thread, the forest texture flicker, an official 1440p option and an AMD-only settings menu. Details: [audit 012](reports/AUDIT_012_BETA8_SOURCE.md).

- Flicker: misaligned buffer views made in list-view slots keep a moved raw twin instead of a null one (about 600 nulls per frame were measured at the flicker moments); leaves whose texture is still coming are not drawn as gray quads.
- CPU: refresh compares run 32 bytes at a time; pending-write checks skip their lock when nothing is pending; parallel jobs finish with an atomic count.
- 1440p: `PLAY_AMD_1440P.cmd` / `-Picture 1080p-to-1440p` (Series X, the game's own 2560x1440 output) and `native-1440p`.
- F1 menu: picture, AMD FSR quality, frame generation, FPS line, stats panel, window and Discord options, saved and applied at the next start; save and restart closes the game like its close button.

Required source validation passes; an independent review's findings were fixed before any build. No beta.8 application has been built or played at this checkpoint; no FPS gain or flicker-free image is claimed.
## Beta.7 released and played — 2026-11-28

[v0.2.0-beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) is built from signed source `4cc8ccb` (executable SHA-256 `c85b30b9f53d8da6ec4df5b957867d302d51a6fd0bf7f990a795019221151079`). The operator reports much better, non-glitching textures and prefers it to every earlier beta; overall image quality is not yet full. In-world about 19–20 base FPS at typical load, 14–18 in heavy areas; normal exit. A private Series X 1080p→1440p experiment looked better at similar FPS for the same load and ran about 20 minutes without a crash. Forest texture flicker remains and is shown not to come from texture uploads. See [audit 011](reports/GAMEPLAY_AUDIT_011.md).

Next: an official 1440p launcher option, the forest flicker, and CPU submission work for more real FPS, without lowering quality.

## Beta.7 AMD source candidate — 2026-11-28

Beta.7 groups texture, shader, CPU-wait and security corrections, each with a regression that fails before and passes after (or a characterization test that passes on old and new code), an independent correctness review and a security review. Details: [audit 010](reports/AUDIT_010_BETA7_SOURCE.md).

- Textures: small back-to-back textures no longer null their neighbours (black far walls; NVIDIA 71add4c). Indexed textures are looked at again up to about three minutes after upload instead of about 20 seconds, so textures the title fills after loading screens are refreshed (vilocity 789261c). The long looks are parked outside the queue scan so they do not add CPU time on the submitting path.
- Shaders: on wave64 hosts (AMD), a scalar written under a per-lane branch is now the wave's value after the join (Marvisak PR #3593, issue #3562). A new native regression failed on an RX 9060 XT before the change and passes after; the full native shader suite passes on that card. The translator fingerprint changes, so the new executable needs a fresh preparation.
- CPU: a submission's write-watch asking holds its lock once instead of twice (VIopus e000e02).
- Security: players can turn Discord presence off from the launcher; the presence helper and .cmd launchers no longer run a pwsh from the current or runtime folder; the AMD upscaler is pinned by SHA-256 and failing SDK files are set aside; the publication privacy scan is wider.

No beta.7 application has been built or played at this checkpoint. No FPS gain, complete HD textures, flicker-free image or long-term stability is claimed. The operator's goal remains gradual real-FPS progress toward 30 with no loss of texture or shader quality.

## Beta.6 first gameplay and beta.7 texture source — 2026-11-28

The operator ran beta.6 (`8b8eda1`) with the beta.4 settings: normal exit after about 274 seconds, exact caption observed, cinematics 23.4–27.2 base FPS, and a short 44-second in-world capture of 17.7–19.4 base FPS, median 18.6 at about 3,000 draws. That is not matched to beta.4's ~20.0 median, so no regression or improvement is claimed; the operator reports beta.6 as the steadiest so far. Discord accepted the title's activity with artwork and cleared it at exit; profile visibility is still to be confirmed visually. Saves were not exercised. See [audit 009](reports/GAMEPLAY_AUDIT_009.md).

Measured bottleneck: one submitting thread at about 46.5 ms/frame while the card sits idle about 22.7 ms/frame, on a 6-core CPU at about 75% whole-machine use. Fork-recommended settings are already on in the portable profile. Quality-reducing presets are rejected. The operator's goal is gradual real-FPS progress toward 30 without any loss of texture or shader quality; 30 stable real FPS on this CPU is not established or promised.

Beta.7 source branch `perf/amd-beta7` adapts VIctory-NVIDIA `71add4c` so small back-to-back textures and address-0 views no longer make one another stale; both regressions fail on beta.6 and pass after the change and now run in required validation. Required source validation passed. No beta.7 application, preparation or gameplay yet.

## Beta.6 AMD source checkpoint — 2026-11-28

The operator requests beta.6 with steadier AMD FPS and correctly loaded, nonflickering textures; beta.4 remains their preferred observed reference. Beta.5 closed normally after about 244 seconds, but its changing-scene capture does not demonstrate a speedup:28 non-sparse intervals 12.5–25.8 base FPS, median 19.45, with substantially varying draw counts. Its stale-upload guard actually suppressed at least 16 claims; visual correctness remains unverified. See [audit 008](reports/GAMEPLAY_AUDIT_008.md).

New source `837a006` changes only queue storage, preserving existing write identities, metadata and ordering. The same seven-sample optimized lab measures scan median 60.4391→54.726 ms per 128 scans (−9.45%) and mixed updates 14.3168→1.7408 ms per 128000 operations (−87.84%). These are isolated CPU measurements, not FPS gains. Ordered-reference and service-order regressions pass, as do 47 existing descriptor cases; coverage overlaps and is not added twice.

Shader correction `322f081`, credited to NVIDIA a30a2281/VItoriaBr 18df163, removes nonspatial array coordinates from CalculateLOD. The actual synthetic pixel-shader/native-DXIL-validator regression first failed, then passed all five tested dimensions. Required source validation at `f925ab8` passed 97 selected Rust/twelve launcher cases. Eleven cases are explicitly ignored: nine external-format cases, one native LOD validator gate and one optimized timing lab. The latter two were explicitly executed locally and passed; they are not hosted native CI coverage. All nine native size/image cases passed again, including the AMD/WARP buffer-query compiler reproduction.

This is an AMD application using the existing official signed AMD FSR providers; upstream repository names do not select the runtime GPU/provider. Preserve AMD size-query protection, beta.5 stale-upload guard, exact requested caption/original icon, quality, old binaries/cache/saves and external-data boundary. Shader source changed: prepare the new translator fingerprint with the exact new executable before comparing. Clean application build/probes/preparation, signed CI, release publication and gameplay remain separate gates. Current main beta.5 documentation PR14 postmerge 46185251546 succeeded for validation and separate 0019 ES/EN notification requests.

Public Discord Application ID `1576336210010312704` and uploaded asset `logo` are now configured. Source `2f4c72f` implements optional title-scoped Rich Presence with an embedded hidden local helper, cleanup and explicit opt-out; no new crate or SDK dependency. Isolated protocol/lifetime/packet tests and a real connection-only handshake pass. Required validation now passes **99 selected Rust/twelve launcher cases**, eleven explicit omissions, plus the isolated presence suite. No activity was published for offline tests. Actual title acknowledgement and profile/artwork visibility remain pending gameplay. See [presence behavior and privacy](DISCORD_RICH_PRESENCE.md).

## Deferred texture candidate and configured beta.4 reference — 2026-11-28

Published beta.4 exact application source `a245251` remains the preferred operator reference. With external tables configured, the observed session exited normally after about 256 seconds; twelve later intervals report 19.1–20.3 base FPS, median approximately 19.95, at similar draw counts. The requested three-minute monitor stopped early after 121 seconds. This is neither matched-scene improvement nor long-term/complete-image proof. Generation was OFF. See [audit 007](reports/GAMEPLAY_AUDIT_007.md).

Local source `086fba0` adds the credited deferred-upload host-write recheck, default ON, with four passing focused regressions after a recorded pre-fix failure. The native readback fixture at `62e9a12` passes debug and optimized runs; its isolated median is 41.0683 ms per 512 synthetic readbacks. The gameplay `copying back` timer excludes these texture readbacks, so no parallel optimization or deduplication is adopted on that evidence. The batch helper is test-only. Required source validation at `31b7c3f` passed 89 selected Rust cases and twelve launcher cases, with nine external-format omissions. Native tests and a new application remain separate gates.

Preserve the AMD size-query optimizer protection, exact `GRAND THEFT AUTO 6 - BY BOGDY` caption/original VI icon, old binaries/caches/saves and external-data boundary. Conditional Discord presence remains unimplemented pending a public application ID. Save focused checkpoints approximately every three minutes during active work. Fifteen upstream heads were refreshed; broad NVIDIA merges require selective review rather than blind import. Next: finish required checks, review/publish the source, build/probe a traceable prerelease, then compare texture quality and sustained frame times in the same scene.

## Current beta.4 source checkpoint — 2026-11-28

Beta.3 is published at exact source `f2b591d`; the operator reported their best visual experience and peaks of 21–22 FPS, then flickering textures and an access violation after about 12m50s. It is not generally stable. [Audit 005](reports/GAMEPLAY_AUDIT_005.md) records two changing-scene captures, the repeated AMD compiler fault location, saved-data durability and limitations. Generation was OFF. The first capture's eleven interval summaries span 14.5–20.2 FPS, median 16.7; no controlled speedup, complete rendering or 30-real-FPS result is established.

Focused local code checkpoint `b0b8476` reproduces and repairs a synthetic size-query/load compiler fault on actual AMD hardware. The PR 2122 adaptation needed additional protection for the size-query index chain against REUSE, preserving other optimizer behavior. Both cache-only and handle-only attempts failed; the optimizer mask comparison and corrected fixture semantics are recorded in audit 005. All nine native size/image cases now pass on AMD and WARP. Required validation passed 85 selected Rust cases, twelve launcher cases and nine format omissions; the native window/child-caption test is included in the 85. The explicit GPU regression is separate and not claimed as hosted CI coverage.

New source enforces `GRAND THEFT AUTO 6 - BY BOGDY` on the game and launchers and embeds an original VI icon, preserving credits and old releases. Launcher texture/error labels are clarified. The clean optimized beta.4 artifact, exact-artifact probes, embedded-icon verification, preparation and gameplay are separate pending gates at this source checkpoint; do not claim published beta.3 already has this branding.

Upstream review at 13:32 UTC found the previous seven references unchanged; Marvisak, myokex and CuteBooty also unchanged, PR 2122 still open at `bf526d7`. Fxceless advanced to `368967f8`, a 40-file reset toward NVIDIA `959dcaf` plus ray-tracing/water settings. Selected descriptor changes remove ray-guide/livery diagnostics; no isolated AMD performance correction was selected. Do not import the whole change or enable RT for an unmeasured gain. Recheck during active experiments. Descriptor synchronization around 24–29 ms/frame remains the next measured profiling target after crash/texture validation.

Existing persistent saves wrote a committed version and a private hash-verified snapshot exists; Continue/reload remains unverified. Main's README is updated by merged docs-only PR #9, `d7a26f6`, with successful postmerge validation and separate ES/EN 0014 notifications. Experimental runtime remains on this branch. Preserve caches/older artifacts and compare the next candidate at identical scene/quality/reserve with generation OFF before changing another variable. [Beta.4 instructions](releases/v0.2.0-beta.4.md).

## Account-switch continuation checkpoint — 2026-11-28

The operator-tested peaks-near-20-FPS application is already published as [v0.2.0-beta.2](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.2), exact source `c620b6a`. Its incomplete textures and access-violation crash are recorded in audit 004. Beta.1 remains the more stable observed reference. Current development is on `experiment/amd-preload`; the default `main` branch's timestamp does not identify the latest experimental release.

New tested local code checkpoint `46de99b` over `d9b477a` fixes the shader IR scalar-code bounds panic and exposes the existing target reserve as `--texture-target-reserve-mb` / `-TextureTargetReserveMB` (0–8192 MiB; omitted preserves defaults). The upstream synthetic regression first failed at index 215/length128, then passed after expanding the table to 256. All eleven local IR tests pass; required validation passed 82 selected Rust cases and twelve launcher cases, nine format omissions. A first validation attempt caught an unavailable logging-crate reference; it was removed before the passing run. No new dependency, shader pass omission or global setting is introduced.

The latest texture log still reserved about 1.6 GiB for render targets while 2.7 GiB lay free inside texture blocks; the weighted queue crossed its explicit 80% line. Actual reported use was below the reported budget. This motivates a one-variable 3072-versus-2048-MiB target-reserve comparison with the same artifact, scene, quality, texture budget 80, profile recording and generation-ready OFF. This is a hypothesis; no new FPS/texture gain or crash fix has been measured. Separately test upscale-only with the same explicit budget/reserve to isolate the initialized generation swapchain.

Seven prior repo/SDK heads were rechecked unchanged. Five additional accessible sources were inspected (Marvisak, fxceless, CuteBooty, myokex, skornuta); Belobug's direct source lookup returned 404. The scalar fix selectively adapts fxceless `8ddcf358`; sampler ordering is already present through NVIDIA. Broad block-budget/ray-guide changes are not imported. Skornuta's newer head only removes licensing material; retain the existing reviewed pin/attribution.

Next after the operator changes account: verify the actual signed proposal/CI and this checkpoint, then build/probe a clean traceable next experimental application and prepare its shaders. A translator-source change requires a new cache fingerprint; retain old warmed entries/binaries and exclude warmup from FPS comparisons. No beta.3 binary, new gameplay result, active-generation benchmark or completed next release is claimed at this checkpoint. Private machine paths, dumps and raw logs remain outside public history.

## Current recommendation and beta.2 gameplay audit — 2026-11-28

Keep [v0.2.0-beta.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.1), executable source `1cf15ca`, as the more stable tested reference so far: the operator reported constant 15–16 FPS and that observed session closed normally. This is a relative recommendation, not a general stability or visual-completeness guarantee.

[v0.2.0-beta.2](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.2), exact clean executable source `c620b6af327e476b408baf041b4a149e6b3900e0`, is published and remains experimental. The operator reports playable peaks near 20 FPS and partly loaded textures, followed by a sudden crash. Eight pre-transition base-FPS interval summaries span 15.6–18.8 FPS, median 17.95. The scene then changed substantially; a later heavier interval fell to 8.8, with another later run interval at 7.8. Different drawing workloads and incomplete rendering prevent a controlled speedup claim. See [audit 004](reports/GAMEPLAY_AUDIT_004.md).

The process exited with `0xC0000005` after about 8m46s wall time. Generation stayed OFF in all 49 recorded generation-summary windows; callback/accepted/requested-output and prepare-failure counters were zero. Thus this session does not test active generation or establish the crash's cause. Do not promote beta.2 as the stable replacement or claim that callback absence proves the SDK swapchain unrelated. Preserve both binaries, caches and traceable release hashes.

The clean optimized beta.2 build, binary privacy scan, exact-artifact provider/inspection/binding checks and signed PR #6 validation passed. PR #6 merged as `d418ac4`; post-merge run [46141317667](https://github.com/ByBogdy/victory-bogdy/actions/runs/46141317667) passed validate and the separate Spanish/English 0011 notification requests. Next priority is crash/texture diagnosis with one variable at a time, followed by a matched-scene generation comparison after stability permits it. No global system tuning was performed.

## Current AMD comparison build work — 2026-11-28

The tested beta 1cf15ca and its warmed cache are preserved. A new source iteration integrates reviewed title-window and alias-copy lifetime fixes, adds accepted/failed AMD generation callback counters, and keeps visible FSR FPS as the base rate rather than nominal multiplication. It exposes equal texture-budget and generation-start-off controls, opt-in direct recording/asynchronous submission and supported immediate presentation with refusal fallback. Public -NoConsole drains both runtime streams directly to private files. Details/instructions: [beta.2 notes](releases/v0.2.0-beta.2.md).

Required local validation passed 80 selected Rust cases and ten synthetic launcher cases, nine explicit format omissions. A separately requested real D3D12 alias-source lifetime regression passed on Radeon. Final clean optimized build, exact-artifact SDK/inspection/binding checks and signed-source CI are separate pending gates at this source checkpoint. No new gameplay FPS gain, physical display doubling or image-completeness claim is made. All seven upstream heads were rechecked and unchanged since audit 003; this iteration selectively ports already-reviewed fixes, not an automatic wholesale update.

Next: publish the checked source through signed PR/CI, build/probe a clean traceable beta.2, then compare the same real scene with generation off/on and separately with recording/presentation experiments. Keep the old executable path/cache intact and do not run preparation/builds while benchmarking.

## Current gameplay audit and handoff — 2026-11-28

The operator reports 15–16 FPS constant in gameplay with the unchanged beta executable from clean source `1cf15ca`. A one-minute diagnostic capture contains eleven base-FPS interval summaries at 13.0–15.2 FPS, median 14.4; the scene/camera and image correctness were not independently observed. The native PC FSR path recorded actual upscale work and generation-enabled presents, with zero failed prepare calls in five inspected summary intervals. The displayed FSR multiplier remains nominal, so neither doubled display throughput nor 30 real FPS is verified. The operator closed the game; exit code 0. See [gameplay audit 003](reports/GAMEPLAY_AUDIT_003.md) for timings, memory, omissions, toggles and limitations.

Offline preparation is complete: 25,782 cached shader containers/203 unsupported; 83,585 PSO recipes visited, 83,515 processed results including five refusals, 70 isolated worker failures; 3,160/3,160 startup/slow pipelines in the host library. Preserve the tested executable path and warmed cache. A private direct-file-output launch bypassed a suspected console/Tee startup stall; the public launcher has not yet incorporated that bypass.

The three principal upstream references were checked: NVIDIA advanced to `63b902f` (one new commit since the last survey, 56 beyond the integrated base); DexNom and eikkapine are unchanged. Three other AMD references and the official AMD SDK are also unchanged. NVIDIA's memory defaults are review candidates; its new DLSS-coupled Series S resolution menu is not an AMD fix. No runtime code/default or released binary was changed by this audit.

Next: preserve this working baseline, implement/test optional console-independent launcher logging, investigate copy/readback cost and missing pipelines, and measure matched generation off/on arms with independent generated-frame telemetry. The full continuation state is maintained in this document and TEST_RESULTS; private raw evidence and local launch details stay outside public history.

## Published AMD FSR beta — 2026-11-28

The experimental application is published as [v0.2.0-beta.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.1), exact clean source `1cf15caa4c8e738b94e16c0395d5334eb1d84196`, executable SHA-256 `c73c6bd9795c6bfa85e507692d6444ebd6dc317ffb821da771b0cf0f82825f64`. Required validation passed: 71 selected Rust cases, seven synthetic launcher cases, nine explicit omissions. The optimized build, binary privacy scan and release inventory passed; the previous alpha remains available.

The exact optimized `fsr-check` passed on Radeon: PC upscaler 4.1.2, analytical generator 3.1.6 and swapchain 3.1.7. Hash-verified inspection passed. Binding with Series S/portable/FSR quality/generation requested also exited 0 with zero unresolved title/DLL imports, without executing title code. These checks establish provider initialization and binding, not interpolation correctness or gameplay performance.

Signed PR #3 merged into `experiment/amd-preload` at `cc59daae94dffca258442dfb8c26e4d257a600f9`. Post-merge [CI run 46101648680](https://github.com/ByBogdy/victory-bogdy/actions/runs/46101648680) passed validation and the separate Spanish/English notification requests. Protected branches remain protected; signed API commits and reviewed PRs were used.

Expanded preparation against the same final executable/profile found 34 supported carriers and eight oversized exclusions. It subsequently completed with the results in the current audit above; not all recipes produced a host pipeline. A stale local diagnostic consuming excessive memory was stopped before the successful optimized build; earlier FPS observations therefore need a fresh matched comparison. No global Windows or driver settings changed.

The later gameplay audit above supersedes this earlier initialization checkpoint. The bounded startup result remains in TEST_RESULTS. UI scene navigation and independent visual observation were unavailable; no isolated gameplay speedup, independent generated-frame count or visual correctness is established.

## Current AMD FSR development checkpoint — 2026-11-28

The previously pending texture diagnosis is now published through signed commit a400f86 and merged PR #2, merge commit 1ad8ffb. Both PR CI validation jobs passed. The merged-branch CI/paired-notification result must be checked separately.

The operator's subsequent no-wait runs still stalled (final transition intervals 1.4 and 1.2 FPS), although measured texture-memory lock waits fell to zero. New work adds optional portable submission/copy/texture settings, a signed AMD PC upscaler, optional analytical FSR 3 generation independent of DLSS, and an official pinned SDK installer. See [AMD FSR experiment](AMD_FSR_EXPERIMENT.md).

Development checks so far: two PC API layout/bounds tests and two CLI-contract tests passed; seven synthetic launcher cases passed. Real Radeon debug probes created FSR 4.1.2 at 1280x720 to 1920x1080 and loaded the frame-generation DLLs; the second selected analytical generator 3.1.6 and swapchain 3.1.7, exit 0. Required pinned-toolchain validation passed: 71 selected Rust cases, nine explicit external/benchmark omissions, seven synthetic launcher cases, privacy/parser/fmt/check/clippy, no failures. The optimized artifact remains a separate pending check. No new gameplay FPS or interpolation correctness is established. No new releasable binary yet at this checkpoint.

Next: finish analytical-provider probe and required validation, save focused source checkpoints, build/inspect a clean exact-commit application, and publish a traceable experimental package after signed PR/CI. Preserve the alpha, existing beta and privacy boundaries. No global tuning or driver changes.

## Latest diagnosis — 2026-11-28

The operator has now tested clean beta 610da42: menus about 30 FPS, game about 3–4 FPS. The latest private log corroborates 2.7–3.2 FPS in its final world-workload summaries and ends with host GPU device removal (0x887A0006). Texture-refresh aggregates show substantial title-memory waits. This supersedes older pending-title-test notes.

The AMD profile omits NVIDIA's nonblocking texture-refresh setting and 16 ms/no-catch-up staging configuration. Added optional `-TextureNoWait` to isolate the first setting, artifact-verified private launch metadata and five passing synthetic launcher cases. No new application binary or measured speedup. See [audit 002](reports/STARTUP_AUDIT_002.md).

The operator's NVIDIA 15 FPS used Series X and requested DLL/FG options. Exact binary, equivalent scene/output, provider activation and rendered-versus-generated FPS are unknown. This is not a matched baseline.

Next: compare the same beta/Series S/cache/scene with only TextureNoWait enabled, checking waits, FPS, textures and stability. Budget/submission changes, wider preparation, PSO replay and prerelease completion remain pending.


## Current experimental checkpoint — 2026-11-28 (supersedes older sections)

Branch: `experiment/amd-preload`, based on main `d4e7f09`. Runtime version 0.2.0. Coherent portable core, shader preparation and full-state graphics PSO recording/replay are integrated from the pinned NVIDIA reference at `64d4931b3dd90305134512b805fc98f04119fb6e`; preserve all upstream attribution. Bogdy retains external BCPack tables, inactive entitlement responses and canonical output safeguards. The frontend excludes the proprietary downloader and MFG unlocker. DLSS and frame generation are disabled.

Optimized application build and binary path scan passed. Selected validation: 54 tests passed, nine explicitly ignored external/reference/benchmark cases; runtime compilation, formatting, policy-library clippy and publication checks passed. Filtered imported tests are not claimed run; upstream warnings remain visible.

Actual first Radeon preparation completed: **25,701 shaders cached, 203 unsupported, 380 seconds; zero known full PSOs**. The 203 comprise 198 containers without a supported stage and five descriptor-read-as-data cases. Exit 0 means the preparation completed, not that every shader translated. No gameplay improvement is established. The previously tested alpha remains unchanged.

Automatic preparation now discovers supported carriers recursively, excludes links and files over 2 GiB, and keeps inventories/cache/logs private. Diagnostic: 33 eligible files, eight oversized files excluded. `PLAY_AMD.ps1` prepares before a beta run; `-SkipPreparation` skips the offline pass, while pipeline recording remains active. Beta helper defaults to Series S; use `-Console series-x` to retain the older console setting for comparison. Neither observed output resolution nor gameplay FPS is verified.

Next: build the clean checkpoint, inspect it, run the expanded automatic scan, then perform a monitored title test. A first title run must record full PSO recipes; run preparation again afterward to replay them. Use the same executable path for preparation and play because driver warmup is path-sensitive. Publish a traceable prerelease only after exact-commit CI passes. Update actual test counts, reports, paired public updates and these existing continuity documents. No caches, raw logs, game assets or credentials may be published.

The inspected GDKX folder is a signed Microsoft installer bundle; no SDK component was installed, imported or redistributed. No global system tuning was applied. FSR, frame generation and 30 real FPS in gameplay remain unverified. The following sections retain earlier alpha history.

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
