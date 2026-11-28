# Audit 007 — external texture data and deferred uploads

2026-11-28. Sanitized aggregates only; private logs, title assets, codec tables and saves are excluded.

## Published application reference

The operator now prefers beta.4, exact executable source `a245251ca9823c50ac927db208227cd18181e339`, and reports approximately 20 FPS. A configured external-table session ended normally after approximately 256 seconds. A requested 180-second capture ended when the operator closed the title: 121.063 seconds observed, 109 process samples. It is not a completed three-minute capture or long-term stability test.

The final twelve approximately five-second intervals had 3,181–3,243 draws/frame and 19.1–20.3 base FPS, median approximately 19.95. Earlier two-draw intervals at 237.8/318.8 FPS and a 166-draw transition at 96 FPS are not world-performance results. This was not a matched-scene comparison against the earlier tableless run. Generation remained OFF; no generated-display-rate result is inferred.

External BCPack tables had not been configured in the earlier run. A locally available external provider was configured only for the owned launch process and passed four explicit format/decoder tests. The new runtime log has no missing-table/failure warning, versus one missing-table warning previously. That is not a decoded-success byte count or proof that every texture is visually correct. No table data is redistributed, and source licensing does not grant a license to external data.

No ERROR/device-removal message was observed; normal exit does not establish that the earlier longer-session crash is fixed. Texture completeness, flicker, Continue/reload and prolonged stability require operator verification.

## New source correctness experiment

A deferred CPU upload can be recorded before another list writes the host texture. Consuming that old upload later can overwrite the newer GPU result with stale title bytes. The selected NVIDIA `3f6ba0116fd1bce95f78e66b5ad00558768a0501` correction rechecks host-written identity at submission before consuming either staging flag. The default enables the recheck; `VICTORY_PRELUDE_RECHECK=0` retains the old decision for a process-only diagnostic comparison.

The new regression first failed against the previous decision, then passed with the guard. Four prelude tests pass, including ordinary uploads, legacy comparison behavior, first-upload consumption and existing changing/video staging behavior. No new dependency, shader omission, quality reduction or global Windows change is introduced. This repairs the synthetic stale-upload decision; actual gameplay texture/FPS improvement remains unverified.

## Readback investigation

A new explicitly ignored native D3D12 test uses owned synthetic GPU buffers, then checks every tiled pixel and padding byte. Four disjoint destinations, repeated writes with last-valid-write order, and a later invalid ticket are verified. Debug and optimized native runs passed. The native test requires an actual host and does not silently skip; it is separate from hosted CI.

Optimized source `62e9a1296e4521b6ab677d47aac94f7af15f56de`, Rust 1.98.1, release/znver2: seven timings for 128 rounds of four 256×256 R32Float readbacks, 262,144 bytes each, after eight warmups. Samples: 40.6012, 43.5744, 41.8985, 41.2811, 40.2473, 40.3998, 41.0683 ms. Median 41.0683 ms per 512 readbacks, approximately 80.2 microseconds per readback. This is an isolated synthetic CPU landing measurement after GPU completion, not a frame-time benchmark.

Code review established that the frame line's approximately 13–14 ms `copying back` counter ends **before** `read_backs` and texture landing. It covers `card_back`, `hand_back` and card cleanup. Therefore it cannot justify attributing those milliseconds to texture readbacks or claiming their parallelization would recover them. Production readback ordering remains unchanged; the serial batch helper is test-only. Allocation-based deduplication is not adopted because a later invalid copy must not suppress an earlier valid write.

## Upstream and remaining gates

Fifteen upstream heads were rechecked during active development. NVIDIA advanced from `32ecacfa` to `923e38cc8c92cd1c42090076382138538f2bb487`; its compare includes 188 commits, requiring selective review. The broad optimizer rewrite is not imported: the existing AMD size-query identity correction must be preserved. Klbf-lab advanced to `34a6704059e41b25fe47fd494d10126d34b6de96`, a README badge change. The other thirteen heads were unchanged. Required source validation at `31b7c3f` passed 89 selected Rust cases, twelve launcher cases and nine explicit external-format omissions. Exact new application/build checks and new gameplay remain separate gates. No 30-real-FPS, complete 1080p or stable-release claim.

Published application follow-up: beta.5 exact source 4ca00219f59998ecef8fea0366fffa7736de6052, executable SHA-256 cb4664745e57c92a93b9d99ecba926e4e25e8cd1c5b577fd124c69ce4bf83cf4, ZIP SHA-256 b757a4fab42301c77d42530e1f24b4c75b4743ea83d7cb7740e06b67255e7d63. Both signed-proposal CI runs passed; PR13 merged normally as 377b025e03590532879178a69a80198739841fff. Clean optimized build, exact SDK/inspect/no-execute binding and source-matching icon checks passed. Five uploaded asset digests and all eleven ZIP entries were verified; tag targets the exact application source. This completes the new application publication gates described above, not gameplay validation.
