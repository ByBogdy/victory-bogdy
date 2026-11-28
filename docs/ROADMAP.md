# Roadmap

State as of beta.7 (2026-11-28). Every line links to measured evidence in the audits; nothing is dated or guaranteed.

| Stage | State | Evidence |
| --- | --- | --- |
| Independent repository, validation, signed PRs, CI and bilingual notices | Done | Signed PRs, CI on every push and pull request, separate ES/EN Discord updates |
| Controlled title launch on AMD | Done | Menus, cinematics and in-world play; normal exits in recent betas |
| AMD shader translation and pipeline preparation | Working | 25,782 shaders cached (203 unsupported); all used pipelines prepared; native wave64 regressions pass on RDNA4 |
| Texture streaming correctness | Much improved in beta.7 | Black far walls fixed, late-filled textures refreshed; forest flicker still open |
| AMD FSR 4 upscaling | Working | Official signed AMD SDK 2.4.0; FSR 4.1.2 provider |
| Higher output resolution (1080p scene at 1440p, Series X profile) | Experiment, next beta | Better image at similar FPS for the same load; about 20 minutes without a crash |
| CPU submission cost (the FPS limit on 6-core CPUs) | Next beta's top priority | One submitting thread at about 46–59 ms/frame while the GPU waits |
| Forest texture flicker | Under investigation | Shown not to come from texture uploads |
| 20–25 stable real FPS | Not achieved | About 19–20 at typical load, 14–18 in heavy areas |
| 30 real FPS | Not achieved | Requires large CPU cost reductions on this class of CPU |
| Ray tracing | Not planned yet | Large FPS loss and instability reported on AMD by other forks |
| Frame generation | After base performance | Real, generated and presented FPS reported separately; generated frames never count |

Failed experiments remain documented. Quality-reducing presets are not used to gain FPS. Stable releases must be distinguishable from experimental prereleases.
