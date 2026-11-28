# Verified test record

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

## Limitations

- No console executable has been loaded by this project.
- No gameplay, graphics correctness, FSR, Frame Generation, temperatures or game FPS has been verified.
- Private CPU/RAM/storage microbenchmarks are not game benchmarks and are not public machine reports.
- A compilation or green CI run does not establish a playable build.

Future entries must include the exact source basis, commands, scenario, duration, trial count, cache state, outcome and limitations. Record negative results; do not silently replace them with later successes. Public summaries must omit personal data and proprietary material.
