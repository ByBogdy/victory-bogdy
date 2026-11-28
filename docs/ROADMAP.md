# Roadmap

| Stage | State | Acceptance evidence |
| --- | --- | --- |
| System audit and bounded hardware baseline | Performed privately, with sensor/permission limits recorded | Saved audit, settings exports and three microbenchmark trials |
| Independent source repository and repeatable validation | Implemented | Local and GitHub checks passed |
| Installation, contribution and provenance documentation | Implemented for the current foundation | Build commands and local links checked against the current source |
| Reference runtime selection and integration | Experimental source integrated | Pinned DexNom source, 85 dependency license notices, application compilation |
| Console-image inspection and binding | Passed locally | Authorized executable inspected and bound with zero missing imports; no execution |
| Controlled title launch | Pending | Real startup logs and initialization/crash analysis |
| AMD graphics correctness and 1080p output | Pending | Actual frames and GPU timing, not menu-only FPS |
| FSR and shader/texture cache integration | Pending | Resource correctness, cold/warm runs, visual and timing evidence |
| CPU/RAM/VRAM optimizations | Pending | Comparable profiling and repeated measurements |
| 30 real FPS at 1080p | Not achieved | Comparable gameplay scenes, sustained timing and low-FPS results |
| Frame Generation | Pending after base performance | Real/generated/presented FPS and latency reported separately |

No date or performance guarantee is assigned before a functional runtime and real measurements exist. Failed experiments remain documented. Stable releases must be distinguishable from source-development checkpoints.
