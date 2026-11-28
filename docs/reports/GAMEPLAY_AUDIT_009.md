# Audit 009 — first beta.6 gameplay session and beta.7 texture correction

2026-11-28. Sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers.

## Beta.6 session

The operator ran published beta.6, exact clean application source `8b8eda142f50794ed128530377e5358eccbf8b4b`, executable SHA-256 `da81370952f59108f7b9d6bedd6c153f7ff35712dd86aa91923a1ab0edc24e2b`, with the same settings as the beta.4 reference: Series S, portable profile, FSR quality, texture room 80%, target reserve 3072 MiB, generation starting OFF, external tables configured. The session lasted approximately 274 seconds and closed normally with exit 0 when the operator quit. The running window caption was observed as exactly `GRAND THEFT AUTO 6 - BY BOGDY`.

Test machine class: a 6-core/12-thread Zen 2 desktop CPU and an RDNA4 Radeon. Whole-machine CPU median was approximately 75% during gameplay; working set approximately 20 GiB.

### Capture A — loading and cinematics (180 s requested and observed)

Started at the initial loading screens. Cinematic intervals (about 1,200–1,550 draws/frame) span 23.4–27.2 base FPS, consistent with the operator's report of 25–27 FPS in cinematics. The transition into the world briefly fell to 9.9–17.7 FPS. Loading/menu intervals with fewer than 500 draws are excluded from world metrics.

### Capture B — in-world gameplay (short)

The operator closed the game about 44 seconds into the requested 180-second capture, so it is short. A concurrent private log analysis also ran during part of it and added CPU load. Nine intervals at 2,998–3,072 draws/frame span 17.7–19.4 base FPS, median 18.6 (53.6 ms/frame). Preparing median 39.8 ms, copies 17.8 ms, copy-back 14.7 ms; descriptor sync median 18.37 ms. These overlap and must not be added.

The beta.4 configured-table reference (audit 007) reported a median of approximately 20.0 FPS at about 3,200 draws. Scene, camera, duration and background load differ, so this is **neither an established regression nor an improvement**. The very narrow 1.7 FPS range agrees with the operator's report that beta.6 felt the steadiest so far, but steadiness over a long session is not established.

Generation stayed OFF (0 on presents, 0 prepare failures). No ERROR or device-removal lines appeared. Warning classes over the whole session: 48 texture-by-index re-uploads after an untracked change, 29 calls to two unimplemented pipeline-deserialization methods (already answered `E_NOTIMPL`), one texture briefly waiting for card room, one texture read-back that could not be tiled.

## Where the frame time goes

The runtime's own per-frame telemetry, in-world:

- The submitting thread spends about 46.5 ms/frame in submissions. Meanwhile the card has nothing queued for about 22.7 ms/frame (about 56% busy). The title's threads wait about 18.5 ms/frame at presents. **The single submitting thread is the measured bottleneck.**
- Submitting-thread components: 14.7 ms refreshes of host copies (41 flushes, 8,344 refreshes of which 7,432 were known to copy nothing), 6.9 ms copies in card memory (about 22,855 uploaded ranges, 23.7 MB), 6.1 ms asking the write watch, 5.1 ms planning steps done on the card, 3.2 ms after sending, 2.9 ms putting title bytes under in-flight shader writes, 2.1 ms sending lists.
- The ~456 indirect executions per frame reported as "left out" are ray-tracing passes skipped on purpose because the structure builder is off by default. Most draws counted as "dropped without a host pipeline" are that builder's stages; no "dispatch without a host pipeline" event was logged.

Settings recommended by other forks (joined parts, threaded list translation, card rehash runs, joined copies, relay copy, indirect windows, write-combined outputs kept on the card) are **already enabled** in the portable profile, so they offer no further gain here.

## Discord Rich Presence in gameplay

The title-scoped helper started with the session. Discord accepted an activity request with artwork during gameplay (`AcknowledgedEver` and `ArtworkRequestedOnAck` true), and the activity was cleared when the title exited (`Stopped`). **Title acknowledgement is now verified.** Profile and artwork visibility still requires visual confirmation by the operator.

At launch, desktop Discord was running but exposed no local IPC pipe, so the helper reported `Unavailable` while retrying. After the operator restarted Discord, the acknowledgement arrived. Later in the session the pipe disappeared again. This is behavior of the Discord client, not a crash or a blocked render thread; the title was unaffected.

## Saves

No save write occurred in this short session. Save/reload remains unverified for beta.6.

## Beta.7 texture correction (source only)

A placed texture view made every older view stale whose memory began within 4 KiB of its own. The title packs its smallest textures back to back (256-byte colour tables, sixteen to a 4 KiB block), so writing one nulled its neighbours; according to the upstream author's run, far building walls take their tint from such tables and came out black. Views at address 0 describe no memory and also nulled one another.

Adapted from VIctory-NVIDIA `71add4c99cbc` (GPL-3.0-or-later): two views now clash only where one begins inside the other's head (its first 4 KiB, or all of it when shorter), and address-0 views are ignored. Both added regressions fail on the beta.6 base `33bd8c6` and pass with the change; all 66 descriptor tests pass, and both regressions are now part of required source validation. **No beta.7 application has been built or played yet**, so in-game visual improvement is not established.

## Reviewed and rejected for now

- A fork preset claiming +38.8% FPS: the gain comes from reduced LOD, culling, shadow resolution and variable-rate shading. Rejected because it lowers quality.
- A parallel-copy change from the NVIDIA fork: does not apply cleanly, has no regression tests and would save at most about 3 ms. Deferred.
- Coalescing of write-watch guard protection changes from the RDNA fork: guards are essentially unused in this workload, and checking only the first page's previous protection is unsafe. Rejected.
- Title memory opened in place at stage 2: unsafe with the relay's late waiting. Stage 1 remains a possible environment-only A/B.

## Limitations

Short, unmatched captures; interval summaries are not raw frame-time percentiles or generated display throughput. No 30-real-FPS result, complete HD texture loading, absence of flicker or long-term stability is established.
