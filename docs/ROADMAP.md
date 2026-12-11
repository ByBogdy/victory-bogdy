# Roadmap

State as of beta.19 (2026-12-03). Every line links to measured evidence in the audits; nothing is dated or guaranteed. Since then V2.1 became the recommended release (V2.0 added an experimental NVIDIA GeForce path next to the AMD Radeon path); see the [README](../README.md).

| Stage | State | Evidence |
| --- | --- | --- |
| Independent repository, validation, signed PRs, CI and bilingual notices | Done | Signed PRs, CI on every push and pull request, separate ES/EN Discord updates |
| Controlled title launch on AMD | Done | Menus, cinematics and in-world play; normal exits in recent betas |
| AMD shader translation and pipeline preparation | Working | 25,782 shaders cached (203 unsupported); all used pipelines prepared; native wave64 regressions pass on RDNA4 |
| Texture streaming correctness | Much improved | Black far walls (beta.7), forest flicker (beta.8.1), black close-ups and blanked neighbours, BC7/BCPack data (beta.11) |
| AMD FSR 4 upscaling | Working | Official signed AMD SDK 2.4.0; FSR 4.1.2 provider |
| Higher output resolution (1080p scene at 1440p, Series X profile) | Done in beta.8.1 | `PLAY_AMD_1440P.cmd`; better image at similar FPS for the same load |
| AMD settings menu (F1) with saved settings and save-and-restart | Done in beta.8.1 | Verified in play |
| CPU submission cost (the FPS limit on 6-core CPUs) | Improving | Beta.9 41.2 → 37.1 ms/frame; beta.10 37.1 → 33.1 ms/frame with lock and work cuts from five forks |
| Forest texture flicker | Fixed in beta.8.1 | 0 nulled buffer views in play (beta.7: about 600 per frame); not seen by the tester |
| 20–25 stable real FPS | Not achieved | Beta.10 at 1440p: about 18.6 at 3,000–4,000 draws, 12–15 in heavy areas |
| 30 real FPS | Not achieved | Requires large CPU cost reductions on this class of CPU |
| Ray tracing | Not planned yet | Large FPS loss and instability reported on AMD by other forks |
| Frame generation | After base performance | Real, generated and presented FPS reported separately; generated frames never count |

Failed experiments remain documented. Quality-reducing presets are not used to gain FPS. Stable releases must be distinguishable from experimental prereleases.
