# Roadmap

State as of beta.9 (2026-11-29). Every line links to measured evidence in the audits; nothing is dated or guaranteed.

| Stage | State | Evidence |
| --- | --- | --- |
| Independent repository, validation, signed PRs, CI and bilingual notices | Done | Signed PRs, CI on every push and pull request, separate ES/EN Discord updates |
| Controlled title launch on AMD | Done | Menus, cinematics and in-world play; normal exits in recent betas |
| AMD shader translation and pipeline preparation | Working | 25,782 shaders cached (203 unsupported); all used pipelines prepared; native wave64 regressions pass on RDNA4 |
| Texture streaming correctness | Much improved | Black far walls fixed (beta.7), late-filled textures refreshed; forest flicker fixed in beta.8.1 |
| AMD FSR 4 upscaling | Working | Official signed AMD SDK 2.4.0; FSR 4.1.2 provider |
| Higher output resolution (1080p scene at 1440p, Series X profile) | Done in beta.8.1 | `PLAY_AMD_1440P.cmd`; better image at similar FPS for the same load |
| AMD settings menu (F1) with saved settings and save-and-restart | Done in beta.8.1 | Verified in play |
| CPU submission cost (the FPS limit on 6-core CPUs) | Improving; beta.10's top priority | Beta.9: submitting thread 41.2 → 37.1 ms/frame with the NVIDIA reference defaults; list translation (~390 ms CPU/frame across threads) next |
| Forest texture flicker | Fixed in beta.8.1 | 0 nulled buffer views in play (beta.7: about 600 per frame); not seen by the tester |
| 20–25 stable real FPS | Not achieved | Beta.9 at 1440p: about 17–18 at 3,000–5,000 draws, 10–15 in heavy areas |
| 30 real FPS | Not achieved | Requires large CPU cost reductions on this class of CPU |
| Ray tracing | Not planned yet | Large FPS loss and instability reported on AMD by other forks |
| Frame generation | After base performance | Real, generated and presented FPS reported separately; generated frames never count |

Failed experiments remain documented. Quality-reducing presets are not used to gain FPS. Stable releases must be distinguishable from experimental prereleases.
