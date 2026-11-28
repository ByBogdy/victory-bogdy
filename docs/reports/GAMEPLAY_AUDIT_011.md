# Audit 011 — beta.7 gameplay, a 1440p quality experiment and forest flicker

2026-11-28. Sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Machine class: 6-core/12-thread Zen 2 CPU, RDNA4 Radeon (RX 9060 XT).

## Beta.7 session (release settings)

Exact source `4cc8ccb`, executable SHA-256 `c85b30b9…1079`, Series S, portable profile, FSR quality, texture room 80%, target reserve 3072 MiB, generation starting OFF, external tables configured, all 2,740 used pipelines prepared. About six minutes; the operator closed the game and it exited with code 0; the caption was exact.

The operator reports **much better textures than any earlier beta and nothing glitching**, while overall image quality is still not full. One capture of about 294 s, from cinematics into moving exploration:

| Part | Draws/frame | Base FPS |
| --- | --- | --- |
| Cinematics | about 1,400–1,900 | 22.2–25.9 |
| In-world, typical load | about 2,950–3,070 | 19.1–20.1 (median about 19.4) |
| Exploring heavier areas | about 3,500–4,500 | 14.2–17.9 |

Generation OFF, 0 errors, 0 device removals. Whole-machine CPU median about 82%. At comparable load beta.6 gave 17.7–19.4 in a short capture with background load, so no regression is seen and no gain is claimed.

The new late texture looks act during play: 129 "texture changed after its upload, uploaded again" events (48 in the shorter beta.6 session). The texture queue holds more entries (about 7,200 including parked looks, against about 1,650 in beta.6), but the time the pass holds the queue lock to collect due slots averaged 46 ms per 5 s (beta.6: 14–28 ms) in a heavier scene, about 0.5 ms per frame on the texture thread; total waits by the title's threads for that lock stayed similar (about 375 ms per 5 s). The parking works as intended.

## Experiment: Series X image, 1080p scene shown at 1440p

A private launcher ran the same beta.7 executable with the Series X profile and `VICTORY_RENDER_1080P=1`: the title draws its scene at 1920×1080 and its own temporal pass presents 2560×1440 (no PC FSR). A no-execute binding first confirmed that the retail image patch applies (stock bytes verified). The operator rates it **the best-looking and most pleasant build so far, at about 18–19 FPS where they played**. One session lasted about 20 minutes and exited normally, the longest observed for beta.7; the title wrote a save during it.

In a new forest area the scene drew a median of 7,223 draws/frame (up to 11,022), with a median of 11.3 base FPS. Grouped by load, FPS at 4,000–5,000 draws (14.6) matches the Series S session at similar load, falling to about 10 at 7,000–8,000 and about 9 at 9,000–10,000 draws. **The higher resolution costs little; frame rate follows how much the scene draws.** Whether the Series X profile itself draws more than Series S in the same place is not yet separated. Working set peaked at about 25.6 GB.

## Forest texture flicker

The operator sees textures in some forest areas flicker intermittently, in both experiments.

- With the default `VICTORY_KEEP_SHOWN=1`, 35,271 slots that showed a texture were rewritten with a different texture of the same dimension and showed nothing until the new one was made. A second experiment with `VICTORY_KEEP_SHOWN=2` (keep the old texture meanwhile) **did not stop the forest flicker**, while FPS stayed similar.
- At a moment the operator reported flicker, the texture queue had 0 slots due and there were 0 re-upload events in the preceding 40 seconds. **The flicker is therefore not caused by texture uploads or re-uploads.**
- Draws dropped per frame vary widely in these areas (54–433 per interval). Candidates for the next beta: intermittently dropped draws, a foliage-flicker fix in another RX 9060 XT fork, pixel wave operations and helper lanes, and the ordering of vegetation's indirect draws. None is established yet.

## Discord and saves

Discord did not acknowledge the activity in the beta.7 session (no local IPC connection was available to the helper); the activity was cleared at exit. The title wrote a new save during the 1440p experiment; save/reload itself was not separately verified.

## Limitations

Short, unmatched captures; interval summaries are not raw frame-time percentiles. The experiments used a private launcher and are not part of the beta.7 release. No 30-real-FPS, complete-HD, flicker-free or long-term-stability result is established.
