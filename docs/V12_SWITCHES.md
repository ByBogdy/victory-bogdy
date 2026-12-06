# V1.2 switches and A/B recipes

Every change of v1.2 sits behind an environment switch. Defaults never lower the picture. A switch that changes a translated shader would have to be in `SWITCHES` (shader cache key): none of the v1.2 ones does.

`scripts/PLAY_AMD.ps1` deletes every `BOGDY_*` variable at its start, so a `set BOGDY_X=1` in a .cmd before it is lost. Use the `LARP_` spelling instead (`set LARP_COPY_SLAB=1`): the engine copies each `LARP_*` to its `BOGDY_*` twin at start (`apps/bogdy/src/main.rs`). The `PLAY_V12_*.cmd` files do this. Check that a switch reached the game from the line named under "Confirms" in `%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`.

## Defaults in the V1.2 release

The V1.2 release turns on by default what test M had: `BOGDY_RECORD_PRIORITY` above (`0` off), `BOGDY_TITLE_PRIORITIES` highest (`below` = as V1.1), mimalloc (`VICTORY_MIMALLOC=0` off). The tables below describe the test builds.

## New in v1.2

| Switch | Default | Off / on | What |
|---|---|---|---|
| `BOGDY_BC7_DICT_FIX` | OFF | `1` on | BC7 BCPack dictionary read as 32 index words from pixel 0 (larp #218 reading). Lead for "trees load wrong". OFF because no reference decode is available offline. The decoded DirectStorage store is rebuilt once per setting. |
| `BOGDY_COPY_SLAB` | OFF | `1` on | Host copies of buffer objects are pieces of placed heaps (`heaps.rs`), not committed buffers. Metric: frames over 50 ms. |
| `BOGDY_SMALL_COPY_SSE2` | ON | `0` off | Vector moves for title-memory reads up to `BOGDY_SMALL_COPY_BYTES` (1024). |
| `BOGDY_MEMO_BORROW` | ON | `0` off | Kept host copies handed to root views and constants by reference. |
| `BOGDY_DRAW_COUNTERS` | striped | `shared` = one counter | DRAWN/DROPPED/DISPATCHED per thread stripe. |
| `BOGDY_INDIRECT_LEAN` | ON | `0` off | ExecuteIndirect borrows the command signature and arguments buffer. |
| `BOGDY_PLANNED_FASTHASH` | ON | `0` off | Submission plan map uses the pointer mixer, not SipHash. |
| `BOGDY_COMPILE_BOOST` | ON | `0` off | Pipeline workers at normal priority while a draw waits for a pipeline, restored after. |
| `BOGDY_TAA_BYPASS` | OFF | `1` on | The title's own TAA seeded to 0 (a file or menu value wins). For the smear behind a car. |
| `BOGDY_DSTORAGE_PRIORITY` | unset (normal) | `below`, `lowest` or `above` | DirectStorage worker threads' priority. `above` (v1.2 test 2): reads and decoding of streamed assets win the processor over the recording threads; untested, costs frame time in bursts. |
| `BOGDY_TITLE_PRIORITIES` | idle and lowest at below normal | `normal` (test 2): the title's idle and lowest threads (the streaming pager is one) at normal; `0`: as the title sets them | Streamed objects that appear late: the pager thread ran at below normal beside recording threads at normal on a saturated 6C/12T. |
| `BOGDY_QUAD_HOLD` | unset (off) | `<ms>`, e.g. `4` | A draw that asks for a quad mask variant still being made waits up to that many ms per frame (workers only) for it, in the variant's first 4 frames, instead of drawing the object whole (a hard pop in place of the dithered fade). Pipelines are prewarmed, so this should rarely fire: see the counter below. |

## New in v1.2 batch 2 (test 3)

| Switch | Default | Off / on | What |
|---|---|---|---|
| `BOGDY_LOW4G_CUSHION` | ON | `0` off | The address space kept below 4 GiB at the start for the title's 32-bit graphics heap (`BOGDY_LOW_WINDOW_MB`, 256; reserved, never committed; already in v1.2 test 2) is tried at three quarters of its size if it cannot be reserved whole, never below 192 MiB (the heap is 185 MiB). Reservation only; a failed try is logged and the next size is tried; if none fits the run goes on as before. Own version of the idea in larp PR #713 (the reserve before the device is already ours). Also one info line `AMD DxcCache: size at start` (files, MB; `BOGDY_DXC_CACHE_LOG=0` off): the AMD driver maps its `%LOCALAPPDATA%\AMD\DxcCache` files and a very large folder can fill the space below 4 GiB. The heap-placed line now carries the low-space map. |
| `BOGDY_RECORD_PRIORITY` | OFF | `above` or `highest` | The title's recording threads (the ones it places on console processors 8 to 12; the added ones too), the layer's frame threads (relay, lander, shadow refresh, texture, pacer) and the thread that submits the lists run at above normal / highest. Only raised, never lowered; the title's own later SetThreadPriority cannot take a raised recording thread below the level. Idea: larp-amd PR #248 (recording threads were ready without a processor ~25% of the time; +10% fps measured there on 8C/16T). Risk on 6C/12T: audio and other programs get less CPU; watch frames over 50 ms. The switches line shows how many threads were raised. |
| `BOGDY_TITLE_PRIORITIES` `highest` / `cap` | OFF | `highest`, `cap` | New values (batch 2). `highest`: the title's idle and lowest threads (the streaming pager) at highest. `cap`: as the default, plus the threads the title sets to highest or time critical held at normal (the rx580 idea: busy-polling job threads starving the pager on CPUs with few cores). |
| `BOGDY_FF_DEDUPE` | ON | `0` off | Fixed-function calls (viewports, scissors, blend factor, stencil reference, depth bounds, topology) that repeat what the host list already holds are skipped (21.8% of the calls in the larp #1557 measurement); the depth-bounds call finds its `ID3D12GraphicsCommandList1` once per list instead of a QueryInterface per call. Skipped only when this host list was given that exact value (bit for bit) by a call of this title list, with no pass of the layer's own pending on it; a cut, a reset and the layer's passes make the next calls go through. Proof: `draw::ff_dedupe_tests` (ignored, needs D3D12: `cargo test -p bogdy-gpu --lib ff_dedupe -- --ignored`) records 6 x 3000 random steps with the switch on and off and compares what the host list holds at every draw. Counter `fixed-function calls skipped N of M` in the 5 s line. |
| `BOGDY_MESH_INDIRECT_FIX` | OFF | `1` on | Mesh indirect records: the argument clamp (`indirect.rs`) turns a record `(x, 0, 0)` into `x` groups (it was `min(y,1)` = no groups), as the title's mesh programs read it (x alone, see `by_hash/code.rs`). Not confirmed as a live bug: the one known writer of `(x,0,0)` (CalcChunkOffsets) is already fixed by its code replacement, and no other writer was found; a record with x set and y/z zero by chance of unwritten memory would now draw. Idea from the rx580 review (item 1; that repo's own fix, not read). Needs a hardware A/B (terrain/arena holes) before any default change. |
| `BOGDY_IO_HALF_FIX` | OFF | `1` on | **Shader-affecting (in `SWITCHES`: the translated-shader cache is keyed by it).** A first half of an interpolation (`v_interp_p1_f32`, `v_interp_p1ll_f16`) that no second half completes and whose result is read as data is lowered on its own (P0 + i P10) instead of failing the translation. Idea of larp PR #1353 (particles: squares, opaque smoke/fire). Needs a particle capture on the RX 9060 XT. Note: any edit to `bogdy-shader` sources re-keys the cache, so the first run of test 3 retranslates every shader. |
| `BOGDY_ROOT_REACH_KB` | OFF (unset/0) | KiB, e.g. `1024` (at most 4096) | A window of title memory made for a root view asked for without a length ends on the 4 MiB line; a read that starts near the line and runs across it read zeros past the copy. With a reach, such an ask whose first `reach` KiB cross the line gets a window that runs on into the next cell (8 MiB; more RAM and copy per such window: watch the memory line). Gap confirmed by reading `shadow.rs` `loose` (a sized ask is unaffected). Idea: rx580 "root reach" (black truck panels); needs a hardware A/B. |

## What the log says (v1.2 test 2)

Two info lines (`%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`):

- `v1.2 switches (resolved): ...` at the start and again whenever a value changes (the settings file's, the title's own threads' and the recording threads' values arrive after the device): BC7_DICT_FIX, COPY_SLAB, SMALL_COPY_SSE2, PLANNED_FASTHASH, DRAW_COUNTERS, INDIRECT_LEAN, MEMO_BORROW, COMPILE_BOOST, TAA_BYPASS, DSTORAGE_PRIORITY, DSTORAGE_WORKERS, SUBRENDER_WORKERS, TITLE_PRIORITIES, QUAD_HOLD, QUAD_WAIT, KEPT_MIPS_MB, KEEP_WORLD_LOAD, QUAD_PREWARM, WORLD_WORKERS, CORES. The values come from the functions that decide them. `pending` = its owner has not resolved it yet (the title has not set a thread priority, say).
- `v1.2 counters (last 5 s): ...` every 5 s: copy slab taken / committed instead; BC7 blocks decoded through the dictionary (the blocks the dict fix changes); quad variants drawn whole (draws that went on with the base pipeline because the variant was not made: the hard pop); kept textures dropped; stream loads refused for the title's budget / for room in the arena; the title's stream pool now / most / budget in MB.

## Switches from v1.0.2 / v1.1 to A/B

| Switch | Values | Confirms (log line) |
|---|---|---|
| `BOGDY_SUBRENDER_WORKERS` | `5` (the title's own), `6`, `7`, `8` (default 8) | `recording threads: N` |
| `BOGDY_CORES` | `lane` = the submitting thread claims one physical core (default off); `BOGDY_LANE_CORE=<n>` picks core n (default: the last) | `the submitting thread has a core of its own (BOGDY_CORES=lane)` |
| `BOGDY_LOCK_STATS` | `1` | `lock waits, last interval` every ~5 s (sites: objects-read/-write, loose, texture-queue; a 0 only means those sites) |
| `BOGDY_KEPT_MIPS_MB` | MiB cap of the kept-mips store, unset = none (try 1024, 2048) | the memory line; less kept-mip memory |
| `BOGDY_DSTORAGE_WORKERS` | 1..64, default = logical processors (12 on a 3600X) | `dstorage: workers` at debug (`BOGDY_LOG=info,bogdy_hle::modules::dstorage=debug`) |

## Recipe (same route every time)

3 min warm-up discarded, 4 min measured, 3 runs per setting, one change per run, two control runs first (noise between identical sessions was above 10 % in v1.1). Summarise with `logs\v12-fps-summary.ps1 -f <log>`: median fps, p10, p1, frames over 50 ms and over 100 ms per draw bucket.

| Run | Variables | Look at |
|---|---|---|
| A (control) x2 | none | noise |
| B | `BOGDY_BC7_DICT_FIX=1` | tree and foliage screenshots, same spot, A against B (first run rebuilds the decoded store) |
| C | `BOGDY_COPY_SLAB=1` | frames over 50 ms and 100 ms, driving fast |
| D | B + C + `BOGDY_SUBRENDER_WORKERS=6` | median fps, jitter |
| W5 / W6 / W8 | `BOGDY_SUBRENDER_WORKERS=5` / `6` / `8` | median fps, p1 (8 is the control) |
| L1 | `BOGDY_CORES=lane` (also `BOGDY_LANE_CORE=0`) | p1, prep ms |
| K1 | `BOGDY_LOCK_STATS=1` | the lock waits lines, in the scene that drops to ~10 fps |
| M1 | `BOGDY_KEPT_MIPS_MB=2048` | memory, white textures after minutes |
| S4 / S6 | `BOGDY_DSTORAGE_WORKERS=4` / `6` | pop-in against frames over 100 ms |
| S6p | `BOGDY_DSTORAGE_WORKERS=6` + `BOGDY_DSTORAGE_PRIORITY=below` | the same |
| T1 | `BOGDY_TAA_BYPASS=1` with frame generation OFF | smear behind the car rear; then with FG on |
| X | each ON-by-default switch set to its off value, one per run | to find a regression: `BOGDY_SMALL_COPY_SSE2=0`, `BOGDY_MEMO_BORROW=0`, `BOGDY_DRAW_COUNTERS=shared`, `BOGDY_INDIRECT_LEAN=0`, `BOGDY_PLANNED_FASTHASH=0`, `BOGDY_COMPILE_BOOST=0` |

`PLAY_V12_A.cmd` = defaults, `PLAY_V12_B.cmd` = A + BC7 fix + copy slab, `PLAY_V12_C.cmd` = B + 6 recording threads, `PLAY_V12_D.cmd` = B + TAA bypass.

Test 2 (pop-in of trees and props that appear in front with a fade): `PLAY_V12_E.cmd` = B + `QUAD_HOLD=4` + `TITLE_PRIORITIES=normal`; `PLAY_V12_F.cmd` = E + `VICTORY_TITLE_DEFAULTS` with `lod_scale>=1.5` added to the defaults (the title's own object detail distance, seeded where the file leaves it at default; costs draws, which are the frame-time limit). Read the `v1.2 counters` line: `quad variants drawn whole` above 0 in world means the quad path is what pops; 0 means it is not (see logs\v102-progress.md, v12pop lines, for what the 2026-12-06 logs could and could not show). To tell the title's own fade from the upscaler's: the same route with the picture mode `native-1440p`.

## Not done / skipped in v1.2

- `used_pipeline` (audit item 6): v1.1 already tells each pipeline pointer once per list; nothing left to save.
- PR #604's `LARP_MATCH_MONITOR`: our default output is already 2560x1440.
- Everything flagged legal in `logs\v12-fork-survey.md` (#1386, ReVIctory loader fixes, Darner bench kit), and anything from the DMCA-blocked repositories.
- Batch 2, audit items 5, 7, 8, 9, 10, 12 (`logs\v12-cpu-audit.md` sec. 3), read again against the code and left alone: 8 (`stage_lists` `viewed`/`kinds`): a `collect()` of an empty iterator allocates nothing, only a bind with named or twin entries pays one; 9 (`input_buffers` `used_by`): `note_used` is one load and stores only when the tenth of a second changes; 10 (`heap_of` per table dword): two heaps, a range check each, nanoseconds; 12 (epoch of three atomic loads): the memo keys would change shape for ~0.02 us; 5 (coalescing `Step::Copy`) and 7 (the deferred mutex) change the order of copies, watch and journal and need a profile first. No switch was added for them.
- Batch 2, UAV view against a resource being destroyed (the amdxc64 crash idea of the rx580 review): our CreateUnorderedAccessView sites take the resource from a caller that holds a COM reference for the call, so the title's release cannot free it mid-call; no gap could be reproduced in our code, nothing added.
