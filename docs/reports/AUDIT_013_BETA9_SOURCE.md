# Audit 013 — beta.9 in progress: read-only GPU pages, the retired queue and same-place comparisons

2026-11-29. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Machine class: 6-core/12-thread Zen 2 CPU, RDNA4 Radeon (RX 9060 XT 16 GB). Starting point: beta.8.1 ([audit 012](AUDIT_012_BETA8_SOURCE.md)), CPU-bound on one submitting thread while the card is idle most of the frame.

## Where the CPU goes (beta.8.1 session, about 4,300 draws/frame)

- Submitting thread about 47 ms/frame preparing: refreshes 16.6 ms (8,163 a frame, 7,219 of them known to copy nothing), copies in the card's memory 6.7, asking the write watch 6.1, planning steps done on the card 5.0.
- List translation (`VICTORY_THIN`, eight translator threads) about 393 ms of CPU across all threads per frame; descriptor heap mirroring about 23 ms. With the title's own threads this saturates the 12 hardware threads.
- Other 6-core, non-X3D reports on either vendor (public fork issues and READMEs) are in the same 8–20 base FPS range; the same RX 9060 XT is reported near 18 FPS with a 6-core Zen 3 and near 31 with an 8-core X3D part. The CPU's cache and latency set the limit.

## Changes

| Change | Origin (GPL-3.0-or-later) | Evidence |
| --- | --- | --- |
| Read-only GPU page protections from `XMemVirtualAlloc` (with `MEM_REPLACE_PLACEHOLDER`) and `VirtualProtect` are recorded and subtracted from root, table and small-buffer shader write declarations (`VICTORY_GPU_RO_SKIP`, on unless `0`; `VICTORY_GPU_RO_CHECK=1` warns on any merge into such a range) | trustno1-coder/VIctory-NVIDIA PR #1014 (mikael-jarvinen; merge `2d53cf8e`), eight hunks applied by hand | 4 new tests in required validation; in play about 310–340 MB/frame of declarations clipped, steps done on the card 2,096 → about 190 fills/frame, their planning 2.2 → 0.8 ms; 0 check warnings |
| The retired-object queue is split in 16 by thread; each part drains in order, so nothing is dropped earlier than before | VIctory-NVIDIA PR #139 (dcastell1; merge `9c2ed178`) | 466 `victory-gpu` library tests pass |
| `PLAY_AMD.ps1 -Experiment <name>`: one fixed, named group of runtime switches for comparison runs, recorded in the launch metadata; the portable profile keeps a value the launcher chose | This project | Launcher tests 30; see [performance comparison runs](../PERFORMANCE_EXPERIMENTS.md) |

Not taken: NVIDIA PR #1587 (card copies from 1 MiB on 16 GB cards) — the portable profile already sets `VICTORY_CARD_BUFFERS_MIN_KB=64`. A cut that skips the second "blocked by flights" walk of each submission was rejected: the present's copy can add declared writes from another thread between the two walks, so skipping is not provably exact.

## Same-place comparisons (one executable, three sessions)

Executable `c5100a72…40be` from `3d2b1de`, Series X 1080p→1440p, 16x filtering, texture room 80%, reserve 3,072 MiB, generation off; about three minutes each in the same forest area. Base FPS medians of 5-second intervals:

| Draws/frame | `none` (beta.9 as built) | NVIDIA reference defaults | `ro-off` (PR #1014 off) |
| --- | --- | --- | --- |
| 3,000–3,999 | 16.6 | 17.5 | 17.1 |
| 4,000–4,999 | 17.1 | 16.0 (3 intervals) | 17.0 |
| 5,000–5,999 | 11.8 (2 intervals) | 15.3 (3 intervals) | 15.4 |
| Submitting thread, median ms | 41.2 | 37.6 | 40.7 |
| Errors / device removals / null raw twins | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |

"NVIDIA reference defaults" are values the reference fork ships that differed from ours: `VICTORY_CARD_AWAKE=0` (ours was 1), `VICTORY_PLACED_ORDER=1`, `VICTORY_FAULT_UNLOCKED=1`, `VICTORY_PASSES_HOT=1`, `VICTORY_TEXSPK_PASS_MS=8`. The operator rated that session and the `ro-off` one the best for detail and FPS. Reading:

- The NVIDIA reference defaults gave the lowest submitting-thread time and the best heavy-load intervals; they become beta.9's portable defaults (next PR), with `-Experiment beta8-defaults` restoring the earlier values.
- PR #1014 is about neutral on this machine: it removes most steps done on the card, but part of that work returns as CPU refreshes (24.5 ms in one interval against 16.6 before), as its author warned for setups whose flights are rarely waited for. It stays on, as in the reference, and is measured again with the new defaults.
- Short, unmatched sessions: no FPS gain is claimed. 30 real FPS is not reached.

## Released as beta.9

The portable profile now carries the NVIDIA reference's values (`-Experiment beta8-defaults` restores the earlier ones; launcher tests 30). Release candidate `128fa5b` (played; executable `f8ce6751…b993`), released from the signed `d80255b` with the same runtime, scripts and launchers (executable `91ad1e85…c338`, probes and preparation pass): required validation and 466 library tests pass; exact-executable probes (game file unchanged, no offline Discord activity, VI icon and exact caption) and used-pipeline preparation pass. Confirmation session in the same forest area: submitting thread 37.1 ms median (37.6 in the comparison run), base FPS 17.8 at 3,000–3,999 draws and 17.0 at 4,000–4,999, 0 errors, 0 device removals, 0 null raw twins.

One library test (`watch::tests::what_the_kernel_writes_through_is_not_guarded_for_another_view`) failed once in four full parallel runs on a later tree and passes alone and in its suite; it is being watched as a test-isolation issue.

## Moved to beta.10

Exact-output cuts of lock traffic in list translation adapted from crossducking/RAZDA4A-XEN `032732a`/`eb3057f7` and elaboratecl/VIctory-AMD-4K `7ecfaf90`/`1fa1d591`/`39ed628d`, still under independent review. Candidates from public reports and official documentation: small copies on Zen 2, constants read in place on the card, thread placement by CCX, fewer pipeline workers during play. The operator also reports a blocky, blurry sky, to be investigated.