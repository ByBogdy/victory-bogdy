# Audit 010 — beta.7 source: corrections, reviews and rejected candidates

2026-11-28. Source-level record; no title assets, tables, private logs or machine identifiers. Beta.6 gameplay that motivated it: [audit 009](GAMEPLAY_AUDIT_009.md).

## Why these changes

On a 6-core Zen 2 CPU with an RDNA4 Radeon, beta.6 in-world spends about 46.5 ms/frame on one submitting thread while the card waits about 22.7 ms/frame. Whole-machine CPU is about 75–80%. Reports from other forks on 6-core CPUs show no gain from moving work onto helper threads, so beta.7 favors removing work, removing waits and fixing visible errors. Settings other forks recommend (joined parts, threaded translation, card rehash runs, joined copies, relay copy, indirect windows, write-combined outputs kept on the card) were already enabled.

## Changes

| Change | Origin (GPL-3.0-or-later) | Evidence |
| --- | --- | --- |
| Small back-to-back placed textures and address-0 views no longer make one another stale (black far walls) | VIctory-NVIDIA `71add4c99cbc` | Two regressions fail on beta.6 base and pass |
| Indexed textures looked at again at 1200 and 3600 frames after upload | voidopcode/vilocity `789261c0d2e2` | Regression failed on the old 576-frame schedule; schedule walk test |
| Long looks parked outside the queue's census walk | This project, after an independent review | Two queue tests; 68 descriptor and queue tests pass |
| Scalars at per-lane joins take the wave's value on wave64 hosts | Marvisak/VIctory PR #3593 (`1dbf4f46c5b2`, issue #3562), ColorMeBoom | Native RX 9060 XT regression fails before, passes after; full native suite 293/0 |
| One write-watch asking hold per submission | edckis/VIopus `e000e02` (watch part only) | Characterization test passes on old and new code; debug self-wait check |

The joins change applies only where one host wave holds one console wave (wave64), not at loop headers, not past a loop between branch and join, and never to masks or EXEC; mesh programs are unchanged. Its author measured 59→108 of 151 hand-written wave64 cases exact on RDNA1 with no case worse; that is the author's figure. The upstream PR was still open when adapted, and our own native regression and full suite are the gate here.

## Security review outcome

Addressed: the launcher dropped a player's `VICTORY_DISCORD_PRESENCE=0` and had no opt-out switch (now `-NoDiscordPresence`); a bare `pwsh` could resolve to a file beside the runtime or in the current folder (now absolute PATH lookup and `NoDefaultCurrentDirectoryInExePath`); the AMD upscaler had only a SHA-1 Git blob pin and failing SDK files stayed in place (now SHA-256 pin and set aside); the privacy scan missed escaped paths, some host names, versioned webhooks, tokens and e-mail addresses (widened; no false positive over 391 files).

Found clean: the presence helper only substitutes a numeric PID, requires the pipe server to belong to the current user, bounds frames and records no account data; pull requests from forks get no secrets and never reach the notification job; the FidelityFX SDK download is pinned and verified before use; new unsafe code is test-only.

Deferred hardening (not exploitable without prior write access to the user's own profile): an AMD signer or hash check inside the runtime itself, and provenance attestations for release archives.

## Reviewed and not adopted

- A preset claiming +38.8% FPS: lower LOD, culling, shadow resolution and variable-rate shading. Rejected because it lowers quality.
- Implementing the two pipeline-deserialization methods: the title already falls back to normal creation when they answer `E_NOTIMPL`; a fork that implemented one saw dropped draws rise from 82 to 1,440 per frame and a black picture.
- Enabling the ray-tracing structure builder: forks report large FPS losses and device loss on AMD; not viable on this CPU-bound path.
- Moving refresh planning onto helper threads: measured as noise or worse on 6-core CPUs.
- Store-beside for guarded writes: its guards are essentially unused in this workload.
- A parallel copy rewrite and a write-watch protection coalescing change: one does not apply cleanly and has no tests; the other checks only the first page's previous protection.
- Title memory opened in place at stage 2: unsafe with the relay's late waiting.

## Watched in the next gameplay test

Queue size and texture-pass time against beta.6 (address-0 views now stay queued, as upstream); far-building walls and textures after loading screens; shader-heavy scenes; FPS in the same scene and settings as beta.4/beta.6; normal exit and saves.
