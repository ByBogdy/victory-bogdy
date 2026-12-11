# Provenance of ported code

Code taken from other GPL-3.0 projects into this GPL-3.0 engine (owner's authorisation, 2026-12-06). Each ported block carries a credit comment with repo and commit. Never taken: mandy, Marvisak/VIctory, XaviFortes/VIctory-RDNA (DMCA-blocked), Vesper (closed licence, ideas only).

| Where | Source (repo, commit, licence) | What | Changed |
|---|---|---|---|
| crates/bogdy-gpu/src/cores.rs cpu_sets, plan (from one_core) | ReTerryDavis/ReVIctory crates/victory-gpu/src/cores.rs @ 190cc364379fbda7ad6311bb936f08110d581b7e, GPL-3.0; the function bodies are fxceless/victory-fork 0b0074e0, GPL-3.0-or-later | Reading the system's CPU Sets; choosing one physical core and the rest | Trimmed to group/core/class; lane claimed by the first submitting thread; no L3 complex split, no priorities, no fast-class logic |
| crates/bogdy-gpu/src/cores.rs (idea: lane core) | Darner c506bd24 (tyr0nsur/Darner, GPL-3.0), idea only | A core of its own for the submit lane | Not read line by line; nothing copied |
| crates/bogdy-gpu/src/lockwait.rs | VIctoryART f0916ba3 (Arthiyart/VIctoryART, GPL-3.0), idea only (VICTORY_LOCK_STATS) | Counting lock waits | Own code, nothing copied |

Not ported: U2 (indirect clamp batching, Darner indirect/batch.rs a3c19c86): see logs/v102-progress.md (nothing to batch in this tree).
# Provenance of ported upstream changes

Ports from GPL-3.0 upstreams (owner-authorised). One line per port: change, upstream, switch.

| Change | Upstream | Switch (default) |
|--------|----------|------------------|
| `v_interp_p2_f16` honours omod, clamp and the high half (`crates/bogdy-shader/src/emit/lower.rs`) | gamingwithhomie/larp PR #600 / Darner e29391f | `BOGDY_F16_HIGH_INTERP` (on; `0` = old) |
| Placed-view slot rebuilt at the title's create (`crates/bogdy-gpu/src/descriptor.rs` `placed_record`) | gamingwithhomie/larp a398502a (#939) | `BOGDY_PLACED_REMAKE` (on; `0` = old) |
| Cap on the kept mip store (`crates/bogdy-gpu/src/mips.rs` `Store::trim`, `kept_cap`) | gamingwithhomie/larp 65f63e3b (#889) | `BOGDY_KEPT_MIPS_MB=<MiB>` (unset = no cap) |
| Log line for a pipeline wait of 250 ms or more in play (`crates/bogdy-gpu/src/pipeline/make.rs`) | gamingwithhomie/larp 5850c546 (#855) | `BOGDY_PIPELINE_WAIT_LOG` (on; `0` = off) |
| Spare slots after the DirectStorage queue methods (`crates/bogdy-hle/src/modules/dstorage.rs`) | gamingwithhomie/larp b2e41355 (#940) | none (log-only stubs) |
| DRED on non-submit failures | gamingwithhomie/larp 1072b960 (#1048) | already present in our tree (larp #811 form, `host.rs` `fail`); no change |
| BC7 dictionary index words read as 32 from pixel 0 (`crates/bogdy-formats/src/bcpack.rs` `parse_with`; store identity in `store.rs`) | gamingwithhomie/larp PR #218 (7aecddd0) / iceboerg00/larp-amd 7d850ae9, from their public description; own code | `BOGDY_BC7_DICT_FIX` (OFF until checked in game; `1` = on) |
| Host copies of buffer objects placed in heaps of ours, first upload whole with zero tail, committed fallback (`shadow.rs` `uploaded_copy`/`upload_len`/`lookup`, `host.rs` `uav_buffer_copy`) | gamingwithhomie/larp PR #604 (Luislariosss, open), from its public description; own code on this tree's `heaps.rs` (no new slab allocator; LARP_MATCH_MONITOR part NOT taken: our default output is already 2560x1440) | `BOGDY_COPY_SLAB=1` (OFF until tested in game) |
| SSE2/vector small-copy routine for title-memory reads under 1 KiB (`crates/bogdy-gpu/src/safecopy.rs` `bogdy_read_small`, vectored-handler range) | ReTerryDavis/ReVIctory PR #173 (from Darner small-copy, GPL-3.0): idea and the Zen 2 measurement only; routine written here | `BOGDY_SMALL_COPY_SSE2` (on; `0` = rep movsb as before), `BOGDY_SMALL_COPY_BYTES` (1024) |
| Pipeline workers at normal priority while a draw waits (`pipeline/boost.rs`, `make.rs`) | none: own idea from the V1.1 session log (logs/v12-cpu-audit.md F6) | `BOGDY_COMPILE_BOOST` (on; `0` = off) |
| Item 1/3/4 hot-path changes (`draw.rs` Memo::with, Striped counters, indirect lean; `host.rs` PlanMap) | own code from logs/v12-cpu-audit.md sec 3 | `BOGDY_MEMO_BORROW`, `BOGDY_DRAW_COUNTERS=shared`, `BOGDY_INDIRECT_LEAN`, `BOGDY_PLANNED_FASTHASH` (all on; `0` = old) |
| TAA seed 0 as an experiment (`crates/bogdy-hle/src/settings.rs` `with_taa_bypass`) | gamingwithhomie/larp b76c36ce / iceboerg00/larp-amd 798bcfd4 (idea: no double temporal smoothing under an upscaler); own code, a settings seed not tied to the upscaler | `BOGDY_TAA_BYPASS=1` (OFF) |
| DirectStorage worker priority (`dstorage.rs` `worker_priority`) | none: own, from logs/v12-cpu-audit.md item 15 | `BOGDY_DSTORAGE_PRIORITY=below/lowest` (unset = normal) |
| Low-4 GiB stretch tried smaller if it cannot be reserved whole; DxcCache folder size line (`crates/bogdy-hle/src/modules/xmem.rs` `low_window_sizes`, `log_dxc_cache`) | gamingwithhomie/larp 151d91fa / PR #713 (idea and the cause, GPL-3.0); our kept stretch (`reserve_low_window`) already did the reserve and release; own code | `BOGDY_LOW4G_CUSHION` (on; `0` = one size), `BOGDY_DXC_CACHE_LOG` (on; `0` = off) |
| Priority of the recording threads, the layer's frame threads and the submitting thread (`crates/bogdy-hle/src/modules/placement.rs` `RecordPriority`, `crates/bogdy-gpu/src/host.rs` `on_submit_thread`); `TITLE_PRIORITIES=highest/cap` | iceboerg00/larp-amd PR #248 (GPL-3.0; the idea and its trace finding); bymsec/victory-rx580 (idea of a cap on the title's highest-priority threads, from its description only); own code | `BOGDY_RECORD_PRIORITY` (above since V1.2; `0` = off), `BOGDY_TITLE_PRIORITIES` (highest since V1.2; `below` = as V1.1) |
| Fixed-function state dedupe and one QueryInterface per list for depth bounds (`crates/bogdy-gpu/src/draw.rs` `State::set_viewports` and kin, `ff_known`; `host.rs` `HostList::list1`) | gamingwithhomie/larp PR #1557 (idea and its call counts, GPL-3.0); own code | `BOGDY_FF_DEDUPE` (on; `0` = old) |
| Mesh indirect record (x,0,0) read as x groups (`crates/bogdy-gpu/src/indirect.rs` `MESH_X_ONLY`) | bymsec/victory-rx580 b8db4067 (idea from its description only; that repo is derived partly from DMCA-blocked code: nothing read or copied); own code on this tree's clamp | `BOGDY_MESH_INDIRECT_FIX=1` (OFF) |
| First interpolation half read as data lowered on its own (`crates/bogdy-shader/src/io.rs` `lone_halves`) | gamingwithhomie/larp PR #1353 (CKDenni, open; port of Darner e29391f; GPL-3.0): the idea from its description; own code | `BOGDY_IO_HALF_FIX=1` (OFF; in `SWITCHES`) |
| Reach of a window of title memory made for a root view without a length (`crates/bogdy-gpu/src/shadow.rs` `reached_end`) | bymsec/victory-rx580 831fbada `VICTORY_ROOT_REACH_KB` (idea from its description only; derived partly from DMCA-blocked code: nothing read or copied); own code | `BOGDY_ROOT_REACH_KB=<KiB>` (OFF) |

## V1.3

Ported from GPL-3.0 upstreams, one line per change (`larp` = gamingwithhomie/larp, also published as larpcity/larp; open pull requests are marked PR). Reverted attempts are not listed.

- perf(gpu): slotfree stamped-prefix cursor, one lock in defer (larp #1576, GPL-3.0)
- perf(gpu): defer cross-queue Touch construction and trim submit overhead (larp #1447, GPL-3.0)
- perf(gpu): opt-in texture heaps made ahead and faster heap pass (larp #1718, GPL-3.0)
- fix(gpu): split indirect dispatches in four parts, no stale tiles above 1440p (larp #716, GPL-3.0)
- fix(shader): a descriptor joined after a per-lane skip takes the skip wave-wide (larp #1347, GPL-3.0)
- fix(shader): hair shadow masks use waves of 64 on cards that have them (larp #386)
- perf(hle): opt-in worker wait polling (larp #1629)
- perf: opt-in per-thread texture_at cache (larp #1279); DirectStorage staging fairness and worker cap (larp #1549)
- perf(gpu): lock-free RangeSet for WC/coherent/committed heap queries and ANY_TAKEN cleanup [larp 0a931de4]
- perf(dstorage): reuse store read/write scratch buffers and fix error/recovery bugs [larp 072ad729]
- perf(host): borrow release ranges until merge (#778) [larp 4775a577]
- perf(rt): build live holds without intermediate clones (#768) [larp 33d3e0e4]
- perf(gpu): compact table byte-slot indices (#809) [larp 5ecd196a]
- perf(gpu): borrow full mip layout during whole detiling (#1096) [larp 8c337474]
- perf(gpu): cache stencil-twin copyable footprints in Twin (#1188) [larp 77e48106]
- perf(gpu): hoist invariant D3D12 state setup out of depth-twin plane pass loop (#1041) [larp dd93db68]
- perf(rt): use RwLock for RT structure map reads and cache immutable empty/counts GPU VAs (#1202) [larp da4376ef]
- perf(gpu): skip query mutex in query::drawn when idle and gate halves diagnostic atomics (#1200) [larp de3ab300]
- perf(gameinput): gate input stats collection on DEBUG logging [larp ff772f36]
- perf(formats): optimize 3D thick mip-chain tiling and cache block log2 (#1436) [larp e108d247]
- perf(gpu): shard HostHeap::made, skip redundant null_for & WC strides flush (LARP_OPT_VIEW_MIRROR) [larp b65a2f4e]
- perf(gpu): unify disjoint copy_send, coalesce contiguous copies, and use enhanced barriers across runs (LARP_OPT_COPY_BATCH) [larp e9daac5b]
- perf(gpu): non-blocking release_held, Held::Run coalescing, and background COM reaper (LARP_OPT_RELEASE_HELD) [larp 45002a13]
- perf(gpu/pager): reuse resting block vector capacity (#1683) [larp c8cbcec7]
- fix(rt): trace a light record's heap slot only when it shows a structure (RDNA 2 world-entry crash) [iceboerg00/larp-amd 67fafdba]
- perf(gpu): count heap span bytes only for debug logs [larp PR #1481]
- perf(gpu): reuse mip detile scratch vectors across slices [larp PR #1662]
- perf(hle/dstorage): reuse per-worker thread-local scratch buffers for source reads and zlib staging [larp PR #1544]
- perf(gpu/object): lock-free empty checks, O(log N) private-data cleanup, SetName fast-path, and NAMED leak fix [larp PR #1765]
- perf(gpu): use read-first RwLock for descriptor::stage SHARED shards … [larp PR #1733]
- perf(gpu/barriers): deduplicate and subsume redundant global barriers per Barrier call [larp PR #1485]
- perf(pipeline): cache GraphicsState::describe and share Translated binding Plan via Arc [larp PR #1713]
- perf(formats/texture): macro-tile cache-line coalesced detile/tile and static swizzle LUTs [larp PR #1716]
- Preserve placed texture bytes for CPU row reads [larpcity/larp 57e94fd2]
- fix(hle/dstorage): notify mips::landed(false) when dropping unrun mip reads (#2231) [larpcity/larp 21c1c03e]
- fix(gpu): saturate sparse buffer range arithmetic (#2197) [larpcity/larp 555f4531]
- fix(gpu/fence): block on ID3D12Fence::SetEventOnCompletion(NULL) (#2201) (#2215) [larpcity/larp 1a285779]
- perf(gpu/regions): lock-free seqlock fast paths for owned, execute-read, and graphics-heap queries (#1526) [larpcity/larp 9a119007]
- perf(gpu/indirect): eliminate per-thread global atomics and CAS retry loop in argument clamp shader (#1477) [larpcity/larp 81f6c0ec]
- perf(gpu/finals): per-class live seqlock bounds, zero-alloc probes, and in-place interval merge (#1566) [larpcity/larp 0db921c3]
- perf(gpu): look up a mapped view's aliases in one pass (#1926) [larpcity/larp b217c7ea]
- perf(gpu): retain command allocator list capacity (#2158) [larpcity/larp 09f94395]
- perf(gpu): retain closed query vector capacity (#2159) [larpcity/larp 13e71fe8]
- perf(gpu/rt): scan instance tables with sorted cursor (#2167) [larpcity/larp d30dae38]
- perf(frame): avoid a second clock lock per wait [larp PR #2402]
- perf(gpu): allocate depth UAV backing on first use [larp PR #2420]
- perf(xmem): join placeholders without splitting an end known to be one [larp PR #2392]
- perf(formats): BCPack lanes on AVX2 (BOGDY_BCPACK_SCALAR=1 turns it off)
- perf(gpu): signal copy fence immediately after submission uploads to overlap with prep (#1161) [larpcity/larp 04020574]

The BCPack AVX2 lanes come from RicerBoy/DropItLikeItsHot (`bcpack/avx2.rs`), which ported DropItLikeItsHot e4d8ad75c, itself from readmet3xt-lab/foxhound 2262afb by Texbirds (GPL-3.0).

## v14 keyboard and mouse

From gamingwithhomie/larp (GPL-3.0), whose input code descends from TrustNo1's Darner (GPL-3.0): `gameinput/mouse.rs` (live `controls.ini`, Classic PC layout, keyboard driving), `vehicle.rs`, the `mousehook.rs` changes (direct camera on by default) and `PadActivity`. The F1 **Keys & mouse** page is our own.
## V1.4

Ported from GPL-3.0 upstreams (`larp` = gamingwithhomie/larp / larpcity/larp; many are open pull requests), adapted by hand; several are opt-in here.

- perf(gpu): start copy-queue uploads ahead of texture_send in Host::submit [larp #2253]
- perf(gpu): coalesce pre-submission GRAPHICS helper lists into ExecuteCommandLists batch [larp #2581]
- perf(rt): allocate RT counts buffer in DEFAULT VRAM for non-diagnostics builds [larp #2335]
- perf(gpu/overlay): make and draw the perf panel off the present thread [larp #2505]
- perf(gpu): place small GPU-owned host copies in shared heaps [larp #1717]
- perf(gpu): opt-in upload heaps made ahead (LARP_UPLOAD_AHEAD, LARP_UPLOAD_SINGLEFLIGHT, LARP_UPLOAD_PRERESERVE) [larp #2578]
- perf(dstorage): opt-in prefetch of recorded reads into the OS file cache (BOGDY_DSTORAGE_PREFETCH_MB), stats with BOGDY_DSTORAGE_STATS=1 [larp #2582]
- fix(shader): keep a wave32 program's own lane number below 32 on 64-lane host waves [larp #2257, covers the v_mbcnt part of xmem #344]
- perf(pipeline): opt-in BOGDY_ASYNC_PIPELINES builds graphics pipelines off the render thread after world load [larp #2673]
- feat(pager): automatic stream budget on cards under 10 GiB [larp a0864080 #1122]
- fix(pager): keep the title's streaming category budgets when the pool is lowered (BOGDY_STREAM_CATEGORIES=scale for the old way) [larp #2689]
- fix(pager): floor the automatic stream budget at 1536 MiB [larp #2136, floor only]
- perf(shader): opt-in BOGDY_UNIFORM_LOADS keeps wave-uniform loads scalar in compute programs [larp #1001, from cool_fox 1e316adbe]
- perf(shader): opt-in BOGDY_RDNA4_F16 narrows f16 through f32tof16 of an exact value [larp #2580]
- perf(shader): opt-in BOGDY_NATIVE_F16_RNE narrows f32 to f16 with native half [larp #2575]
- perf(shader): opt-in BOGDY_VEC_SBUFFER vectorizes s_buffer_load x2-x16 [larp #2691]
- Null raw slot shift order: Androtim/MiniVI 0c335c92 (GPL-3.0), ordering only
- fix(audio): XMA carry host-side (#722) [larp 29ba7abf]
- fix(shader): exact wave32 reflection/probe/shadow passes and Shade widening [larp 3782be1c]
- fix(pipeline): quad mask variant stays made (#1640) [larp d241fd1]; the no-wait half was already here (BOGDY_QUAD_WAIT)
- 85% card-memory target on <=8 GB cards and BOGDY_RESIDENCY_PRIORITY=targets/heaps: own code (v14 local code audit P5, P10)
- BOGDY_FORMAT_CAST=0 (formatviews.rs): the report that motivates it is JustNowaa/JustCity e8e761ea/7b4e8883 (Darner lineage, GPL-3.0, user-approved); own code, nothing copied
- fix(gpu): empty top level holds one unreachable instance (RDNA 2 hang with RT off) [TrinityForever15/larp-amd-rdna2 8d0b95e2, GPL-3.0]; BOGDY_RT_EMPTY_TOP=0 = old

- Slots of released textures made null (opt-in BOGDY_NULL_RELEASED): iceboerg00/larp-amd 88c323fc (GPL-3.0)
- Sparse unmaps after copy-queue writes (opt-in): larp #2378 (GPL-3.0)
- Reallocated big block entry dropped before the realloc: larp #2537 (GPL-3.0)

Performance and memory-placement items are off by default in V1.4 (docs/environment-variables.md).
- fix(shader): on AMD a descriptor joined after a per-lane skip stays non-uniform (RX 9000 amdxc64 crash) and five pixel programs take the safer form [iceboerg00/larp-amd 9c7e9428 (PR 419, DanOSG), 1b44bb3d, a36fdaf6]; per-wave heap index on all AMD was already here
- opt-in BOGDY_FSR_FG_PROXY=1: FSR frame generation through AMD's FidelityFX swap chain (3.1 unless asked) [iceboerg00/larp-amd 72e34e07, 2d8dbefa, 7c64f489, 7fdb03ca, from larp-linux]; b4cab91f (rework of our own pacer) not taken
- opt-in BOGDY_SHADOW_AVX2=1: AVX2 shadow compare [iceboerg00/larp-amd 4215f136, from gamingwithhomie/larp v1.1.9]. The rest of that set (buffer once per submission, lock-free ranges, DirectStorage scratch reuse, title TAA bypass as BOGDY_TAA_BYPASS) was already here
- opt-in BOGDY_RELAY_PRIORITY=1 [lobomfz/VIctory-xmem PR #369, commit 678716c8, GPL-3.0]. Not taken: #369 memo fast path (its invalidation epoch assumes xmem's memory.rs; stale-copy risk), UM residency knobs (Linux), shader loop elision (shader output risk), jobs/thin parts (no such modules here); #364 (pool.rs absent), #368 (1200-line rewrite of a diverged shadow.rs), #381 (no clean-guard path here), #713 (no meshlet upload path); 443cac05 b6bfb707 d50eae9d (built on xmem's descriptor stand-ins and ahead-upload, high texture risk), cd7ed51a (waits.rs/enhanced-barrier scheme absent)
- several keys per movement direction in controls.ini [gamingwithhomie/larp #2045, RussianSanta12 / vanya890]
- first V1.4 batch brought back (same-scene A/B showed no regression): larp #2694, #1065, #1836, #1064, #1735, #2456, draw scratch reuse, shader #2096/#2207/#2586; #2694, #1065 and #2456 now opt-in
- opt-in BOGDY_REFRESH_COVERED: own code (v14 item 6b)
- opt-in BOGDY_AMD_COMPILE_CAP [iceboerg00/larp-amd 76d0bb80, from gamingwithhomie/larp #208]. XeSS frame generation (larp-amd e1a7de8a) not taken: needs Intel's proprietary XeSS DLLs shipped or downloaded
- BOGDY_SUBMIT_TIMES also times the title's own calls and what follows each execute (stage E0, own code). P3 inline small copies not done: later copy-queue writes and compute readers would need new cross-queue ordering (stale-data risk)

## V1.4 frame generation (feat/v14-fg2)

- release-log FG lines every 5 s: shown-picture intervals (<8 ms, >25 ms, median, p95) for our pacer, AMD's swap chain callback and our Presents into it, plus counters: own code; idea of the release `line()` from iceboerg00/larp-amd b4cab91f (GPL-3.0), interval metric from iceboerg00/larp-amd issue #5 (PresentMon numbers)
- swap chain sized to the window's client area (DPI-aware, at most the monitor), picture boxed to its own aspect (`BOGDY_SWAPCHAIN_WINDOW`, on; `0` = largest plane): idea from iceboerg00/larp-amd PR #218 (GPL-3.0), own code
- frame generation: only the pacer presents, 3 swap chain buffers, no Present under the presenting lock (`SHOWING`), late title picture kept for the pacer, GPU timestamps and Present/wait times in the 5 s line: iceboerg00/larp-amd b4cab91f (from missionaryj PR 384), GPL-3.0; anchor taken when the first generated picture is shown and Anti-Lag 2 frame type paired with the Present: adapted here. Switches `BOGDY_SWAP_BUFFERS` (3), `BOGDY_FG_PACER_ONLY` (on)
- pacer: mean of 8 frame steps, spun last 1 ms, smoothed FSR frame time: own code after AMD's frame-interpolation-swap-chain.md (moving average, busy wait) and ReTerryDavis/ReVIctory PR #262 (idea: smoothed frame_ms, GPL-3.0). Switches `BOGDY_FG_PACE_FRAMES` (8), `BOGDY_FG_SPIN_US` (200 since V1.4 FINAL, was 1000), `BOGDY_FG_SMOOTH_MS` (on)
- frame generation keeps the last good camera for up to 8 frames without one, no clip-to-clip step after them, reset on render/motion-vector/picture size change: gamingwithhomie/larp 6b3e6c00 (#590) and ReTerryDavis/ReVIctory 02baf5cd (fallback camera, generation never stops), GPL-3.0; adapted (last good camera, not a fixed one). Switch `BOGDY_FG_CAMERA_MISSES` (8)
- AMD swap chain (opt-in `BOGDY_FSR_FG_PROXY=1`) redone: context sized to the back buffer, generation rect = scene viewport, reset on rect change or new context, configure/prepare/Present serialised on the title thread, generation paused (configured off + presents waited for) for aside frames, generator switch, resize and context change, title planes rewritten only after AMD's presents that draw them: iceboerg00/larp-amd PR #622 (2629ebfe, open), GPL-3.0; layer panels in AMD's callback and proxy hudless copy not taken (hudless stays off for FSR). 4.0.0 swap chain + FG 4.0.2 by default where the runtime offers FG 4.x (RX 9000), 3.1 otherwise: from iceboerg00/larp-amd issue #5 (measured) and AMD's frame-interpolation docs
- perf(mips): BOGDY_TRIM_ONCE (default on, 0 = old): the mip store's trim lock taken once per title frame, not per submission [gamingwithhomie/larp PR #3035, GPL-3.0]
- perf(dstorage): opt-in BOGDY_DSTORAGE_FILE_READS caps concurrent archive reads [iceboerg00/larp-amd 40a2ad98, pull request 323, GPL-3.0]
- perf(gpu): large late submissions sent in closed groups while the rest is prepared (`host/sendprep.rs`, `BOGDY_SENDPREP`, on; `0` = one group as before) [larpcity/larp PR #3326 by larping-clanker, GPL-3.0; ported near verbatim, kill switch added]
- fix(fg): picture pool (each waiting picture names its own set, a new frame never writes over a late title picture still waiting), catch-up keeps only the newest late title picture due now, new pictures spaced after it (`BOGDY_FG_PICTURE_POOL`, on; `0` = one set) [movrren/larped b8337245, GPL-3.0; adapted to our pacer (skip-late, anchor, 8-frame mean); its HDR10 part not taken]
- perf(gpu/submit): held `Held::Run` parts behind met waits joined into one host submission (`BOGDY_SUBMIT_COALESCE`, on; `0` = none joined), copyback visits list writes in place, `SMALL_LISTS` leases let go outside the lock, lock-free empty checks in `texevents::take`/`take_objects` and `mips::take` [larpcity/larp PR #3570 (open), GPL-3.0; adapted: its review's `HAS_OPS` fix for `exchange`/`hand_out_loaded` included; its `sent_objects`, `mips::submission`, diagnostics-only `bytes` and `retire_release` hunks not taken (different or missing here)]

- V1.4 FINAL: `crates/bogdy-gpu/src/draw.rs` `SlotTable::used`/`reuse` and the `takes_slots` skip are ported from larp PR #3072 (muffincobra, gamingwithhomie/larp), adapted to this tree; kill switch `BOGDY_SLOT_REUSE_ALL=1`. The PR's `is_texture` caching in descriptor/stage.rs was not taken.
- feat(hle): world LOD scale held at the `lod_scale` option (default 0.75 in V1.4): place and globals from ToLIManl/VIctory-Hydra ecbd78be7, code ported from larpcity/larp 58a733cb (#1937, deebsy), GPL-3.0
- perf(gpu): copyback dedupe without a scratch Vec [larpcity/larp 3e6c00c0, GPL-3.0]

## V1.5 frame generation (feat/v15-fg)

- fix(fsr-fg): rest of the AMD swap chain flicker fix: the layer's panels (F1 menu, F9) prepared once per frame (`overlay::prepare`, `PreparedPanels`) and copied by AMD's present callback over the real and the generated picture instead of into the real one only; the title's planes drawn there with the viewport snapshot of their frame (`planes::record_to` takes the viewport); `finish_interface` waits for AMD's presents also when the panels change; the interface is handed over only once our list ran [iceboerg00/larp-amd a4d98c24 (amd-4.6.1, squash of PR #622 2629ebfe, whose geometry part is f9a7a680), GPL-3.0; its proxy hudless copy not taken: hudless stays off for FSR under the proxy]
- feat(fsr-fg): AMD's swap chain on by default on cards with FSR 4's frame generation (RX 9000), `BOGDY_FSR_FG_PROXY=0` = own pacer [idea and measurements: larpcity/larp PR #3624 by LeoooChen (default-on on native Windows AMD), GPL-3.0; not its code]
- feat(fg): 5 s line gains our Present median/p95, the shown intervals' median/p95 and the count of generated pictures shown with the card two or more of our shows behind; opt-in `BOGDY_FG_CARD_BEHIND=N` lets those go: own code
- V1.5 perf(d3d12ma): a texture heap with no room refuses without walking its free list (TLSF list indices start at the list count, VulkanMemoryAllocator 59734bb) (`BOGDY_TLSF_QUICK_REFUSE`, on; `0` = as before) [larpcity/larp PR #3700 (1b7272e6), GPL-3.0; the vendored D3D12MA is MIT; its test shim not taken]
- V1.5 perf(heaps): extra empty PC memory heaps (upload, read-back, shared) held `BOGDY_HEAP_HOLD_S` seconds (60; `0` = released at once as before), newest empty kept, released by put_back or the host's sweep; one heap making per kind with a second look under the lock (`BOGDY_HEAP_MAKE_ONE`, on); texture events' arena and pieces' upload buffer 16 MiB (`BOGDY_UPLOAD_ARENA_MB`, 16; `32` = as before) [larpcity/larp PR #3571 (929487d8), GPL-3.0; adapted to our prereserve floor and upload-ahead heaps; its texevents BOUND 256 -> 128 MiB and generic Pool<H> test refactor not taken]
- V1.5 perf(heapfeed): small fed-heap writes up to 4 KiB apart (gap outside the card's own ranges) join one copy, each block at most 2 MiB, overlaps always join (`BOGDY_HEAP_COALESCE_WIDE`, on; `0` = 512-byte gaps, no bound); long title-memory copies by an AVX2 routine with the same fault return (`BOGDY_COPY_AVX2`, on where the CPU has AVX2; `0` = rep movsb) [larpcity/larp PR #3568 (f2d20c99), GPL-3.0; routine ported with our names; its deferred dirty-range snapshot at submission (copy outside the feed lock) not taken: our feed takes the bytes at the announcement (#1602-style scratch); #3753 not taken (built on larp's push_queued, which we lack)]
- V1.5 perf(barriers): opt-in `BOGDY_TARGETED_BARRIERS=1` (off by default until a debug-layer/in-game A/B): buffer barriers on the two buffers around `list::copy_owned`'s copies instead of global ones, and UAV barriers naming each shadow buffer before the readback-object, late-fill, constants and read-back copies [larpcity/larp PR #3569 (ce3feb53), GPL-3.0; adapted; its depth-twin global skip, `read_back`/`owned_footprint_source` sites (a texture side not barriered) and title-group dedupe (ours: `coalesce_globals`) not taken]
- V1.5 perf(dstorage): zlib-only requests kept in and served from the decoded store too, keyed apart from BCPack ones (`BOGDY_DSTORAGE_STORE_ZLIB`, on; `0` = BCPack only as before) [larpcity/larp PR #3629 (89e27235), GPL-3.0]
- V1.5 fix(rt): a packed index buffer's length from all its block records, not the first 4096 (`BOGDY_BVH_ALL_RECORDS`, on; `0` = old cap) [larpcity/larp e94d3ce2 (#2282), GPL-3.0]
- V1.5 fix(queue): held fence waits/signals and late signals keep a reference to their fence (`crate::fence::FenceRef`) until drained, settled or dropped (`BOGDY_FENCE_HOLD`, on; `0` = address only as before) [larpcity/larp 6e1c82a2 (#3033, egemego), GPL-3.0; adapted, tests ours]
- V1.5 perf(draw): a title address's offset in its host copy from `Shadow::offset` instead of a `GetGPUVirtualAddress` COM call at root views, view bias and copies (`BOGDY_SHADOW_OFFSET`, on; `0` = as before) [larpcity/larp PR #3043 (61de739d), GPL-3.0; its borrowed command signature and held args buffer were already here; its prepare_with and stack user-data parts not taken]

## V1.6 ports from MiniXS (feat/v16-ww)

- V1.6 perf(hle/placement): `BOGDY_TITLE_PRIO_CLAMP` (default on since V1.6; `=0` off) holds the title's thread priorities at above normal at most, time critical kept (`placement.rs` `clamped_title_priority`) [Androtim/MiniXS b33d725 (#501, v2.1.0-rc.4, `LARP_TITLE_PRIORITY_MAX` default 1 in larp-hle `kernel.rs`), GPL-3.0-or-later; adapted to our placement HLE as an opt-in switch; its dstorage NORMAL change not taken (ours: `BOGDY_DSTORAGE_PRIORITY`)]
- V1.6 fix(shaders): replacement for the water tile generator `shaders/replace/1aa247ed3653b616.compute.hlsl` (water_shading CS_TransmissionVolumetrics_GenerateTiles: each tile takes its list slot with its own atomic, no wave ops, so water lit by local lights is not dark) and its include `shaders/replace/view_heap_layout.hlsli` (null slot 999,999, heap view 606,783 for our 1,000,000-view heap, same as our other replacements' constants) [larpcity/larp e7267f56 (Bruno Magalhaes) and 9c0d435c, taken byte-identical from larp main 4cca8375, GPL-3.0; MiniXS ships the same shader but it was not taken from there]. No switch: the build compiles it into `target\shader-replace`, which BUILD_AMD copies to the package's `shader-replace` folder; removing that one .dxil from the package turns it off.
- V1.6 perf(gpu/mips): opt-in `BOGDY_MIPS_CONTENT_INDEX=1` drops coarser kept mip sets of a texture for a finer one and does not keep a coarser set while a finer one is stored (`mips.rs` `ContentIndex`, `Store::drop_coarser_kept`, `release_at`); the store made generic over a `StoreTexture` trait for device-free tests [larpcity/larp PR #3634 (e1737a80, open; from Androtim/MiniXS), GPL-3.0-or-later; rewritten: a u32 bitmask a content instead of a `Vec` a content and two `Vec`s a move (the allocation churn its review flagged), kill switch, tests adapted]

## V1.7 (feat/v17-xess)

- Intel XeSS frame generation (`xefg.rs`, hooks in `dlssfg.rs`, `host.rs`, `antilag.rs`): port of larp-amd e1a7de8a (MrEikka / jaxe, GPL-3.0), with XeLL latency reduction enabled, which XeSS FG needs; F9 row and F1 choice added here.
- Pipeline workers kept off a new shader another worker is compiling (`pipeline/make.rs`): manual port of larp #4434 (aptenstudio, GPL-3.0) into our queue (idle lane, compute first).
- F1: NVIDIA-only rows (Reflex, NVAPI CVV, DLSS choices) removed; FSR is the default upscaler and frame generator.

## V2.1 CPU feed (feat/v21-cpu-feed)

- V2.1 perf(gpu/heapfeed): opt-in `BOGDY_FEED_QUEUES=1`, a fed-heap queue per announcing thread, copies numbered from one counter and sent in number order (`heapfeed.rs` `written_own`, `drain_queues`, `Local`; `staging.rs` `Staging::with_arena`) [luannzin/port-gellhorn release 0.8.0, commit d7835946 (`patches/larp-rx7600.patch`, `crates/larp-gpu/src/heapfeed.rs`: `SEQ`, `Local`, `written_own`, `take_for_send`), GPL-3.0; adapted: our small-write coalescer kept (joined at the submission across threads by number), their dedup/`DEDUP_SPANS` and `extend_current` not taken, their 'fed heap by blocks' (2dbcd854) not taken]
- V2.1 perf(gpu/heapfeed): opt-in `BOGDY_FEED_GAP_VODKA=1`, 2 KiB gap / 256 KiB block / 1 MiB bridged budget for the small-write coalescer [vodka `crates/larp-gpu/src/heapfeed.rs` COALESCE_GAP, MAX_SPAN_BYTES, MAX_BRIDGED_GAP_BYTES (commits 45c0aaf, 82fd387), GPL-3.0]
- V2.1 perf(hooks): opt-in `BOGDY_HEAVY_PHASES_FIRST=1`, the recording threads take the two heaviest queued render phases first (`apps/bogdy/src/hooks.rs` `heavy`, `render_phases`; `bogdy-game` `PhaseQueue`) [luannzin/port-gellhorn release 0.8.5, commit c4dd2f22 (`patches/larp-rx7600.patch`, `apps/larp/src/hooks.rs` `take_locked`/`heaviest_first`, `crates/larp-game/src/hooks.rs` `PhaseQueue`), GPL-3.0; offsets re-checked against our title image; adapted: the lock call's four argument registers passed on, queue numbers range-checked, a phase number past the table stops the look]
## V2.1 cpu-pack (feat/v21-cpu-pack)

- V2.1 feat(hle): `BOGDY_CPU_REPORT=1` per-thread CPU report every 5 s and at exit (`crates/bogdy-hle/src/cpureport.rs`) [larpcity/larp PR #5406 (branch github-pr/5406, commit 77eb0a36, SnakeD), GPL-3.0; renamed switches; heavy scene = our `HEAVY_SCENE_SEEN` (first slow descriptor pass), larp's 3000-draw mark not taken]
- V2.1 fix(gpu/rt): `BOGDY_RT_BUILD_BARRIERS` (default `hazards` on AMD, `0` off, `all` every build) UAV barriers between overlapping ray-tracing structure builds of one call (`rt.rs` `hazard`) [idea from MrEikka/jaxe v2026.12.10.1/.2 (https://git.gtahub.st/MrEikka/jaxe, `JAXE_RT_BUILD_BARRIERS`), GPL-3.0; written for our build loop, no code copied]
- V2.1 fix(gpu/antilag): `BOGDY_ANTILAG_WITH_FG` (default 0) pauses Anti-Lag 2 while frame generation runs [idea from LovelyCrybaby/thanos-larp v5.6.0-rc3 CHANGELOG (commit 23ea36d6), GPL-3.0; no code copied]
- V2.1 perf(gpu): `BOGDY_PREFETCH_TABLES=1` (off by default) prefetches the stage-table entry four entries ahead in `draw.rs` `State::stand` (`descriptor/stage.rs` `prefetch`) [anxity-stack/larp-amd-zen3-perf 3b60cc76 (Max), GPL-3.0; switch renamed, default off here]
- V2.1 perf(gpu): `BOGDY_RECYCLE_CLEAN=1` (off by default) skips the second `State::clear` of an untouched recycled spare draw state (`draw.rs` `clear_for_recycle`/`mark_used`, `list.rs` `with_state_raw`) [larpcity/larp PR #4219 (merged 44bb96fb, commit 3731ec2a, Neptune), GPL-3.0; behind a switch here, test adapted]
- V2.1 perf(gpu): zero-allocation write-watch range scans (`watch.rs` `asked_any`, `writes_into`; `shadow.rs` `with_watch_scratch`; always on, no behaviour change) and `BOGDY_CARD_DIRTY_FAST=1` (off by default) lock-free `card_dirty` hints [larpcity/larp PR #5646 (b99238c7, modeape), GPL-3.0; adapted to our Mutex journal (no RwLock journal here), tests adapted]
- V2.1 perf(gpu): `BOGDY_SAME_TARGETS_SKIP=1` (off by default) skips a title `OMSetRenderTargets` naming the same views and host textures on the same host list (`draw.rs` `State::same_targets`) [idea from skuza-oss/vodka `draw.rs` `set_targets` (v0.5.x) and Androtim/MiniXS v2.1 rc.8, GPL-3.0; written for our state (host list id + host texture check added)]
- V2.1 fix(gpu): coalesced prelude sends never ride `execute_own` (present copies); `BOGDY_COALESCE_OWN=1` restores V2.0 [skuza-oss/vodka f9be808, GPL-3.0]

## V2.1 (feat/v21-defaults)

- V2.1 feat(gpu/memhook): opt-in `BOGDY_MEM_OWNERS=1` patches the device's resource/heap creation and Release vtable slots and logs every 30 s the live D3D12 memory by heap type and by creation stack (exe offsets); `BOGDY_MEM_LINE=1` (also implied by `BOGDY_MEM_OWNERS`) writes `hostmem`'s account line at info level; PLAY_AMD `-MemoryLog` turns both on with `bogdy_gpu::hostmem=debug` [vi-gilante/vigilante `crates/larp-gpu/src/memhook.rs` + `hostmem.rs` `said_at_info` at 6554c8d (`LARP_MEM_OWNERS` / `LARP_MEM_LINE`), from Darner e362d69, GPL-3.0; renamed, otherwise byte-for-byte]
- V2.1 fix(gpu/pipeline): `BOGDY_BUDGET_NEWEST` (default on; `=0` old behaviour): the pipeline wait budget belongs to the newest frame; a thread still recording an older frame waits nothing instead of resetting the count and waiting a whole budget again (up to 2x the budget a frame) (`make.rs` `take_frame_budget`) [larpcity/larp #4283 (a17f1384, jfm1894), fixes larp #4270, GPL-3.0; kept our `(u64, Duration)` count with `u64::MAX` as no frame, tests rewritten for the pure function]
- V2.1 perf(gpu/scratch): opt-in `BOGDY_SCRATCH_PACK=1`: descriptor list words packed at 4-byte alignment in command-list scratch (`HostList::scratch_words`, `draw.rs` `State::place`; CBVs keep 256) [larpcity/larp #2776 (717ed750, Anon0ne), GPL-3.0] and a 1 MiB middle scratch chunk between the 256 KiB first and the 4 MiB ones (`scratch_chunk_size`) [larpcity/larp #4914 (7b20d9c9, Tevan Carrell), GPL-3.0]; both under one switch, off = byte-identical reservations
- V2.1 perf(gpu/blobs): opt-in `BOGDY_BLOB_QUEUE_MB=<n>` bounds the bytes of pipeline blobs waiting for the writer thread; a blob past it is not kept (made again by a later run), no thread waits; counts line gains `queue_mb`/`queue_dropped` [idea from skuza-oss/vodka v0.5.2 (9ce1d88, from its PR #153 by NAJEMWEHBE), GPL-3.0; rewritten without vodka's Condvar backpressure, since a title thread can be the maker here]
- V2.1 perf(gpu/draw): `BOGDY_BYTE_VIEWS_CACHE` (vodka 2d1dc51) was added on feat/v21-cpu3 and removed at its merge with feat/v21: framepace PR #153 `Built::byte_views` caches the same views per list with an owed-work check, so a second cache was not kept
- V2.1 perf(gpu/host): opt-in `BOGDY_USES_MRU=1` (or `BOGDY_VODKA_CPU=1`): 8 lock-free MRU places (host copy + state wanted) in `HostList::uses` return a repeated texture use before the `named` Mutex; `clear` skips the `named` lock for a list that named nothing (dirty flag for `named` only; the other fields' locks at clear are ~40 us/frame, not worth 30 marking sites) [skuza-oss/vodka 45c0aaf (`host.rs` `used_lately_*`, `DIRTY_*`), GPL-3.0; places written empty-first under the lock and read copy/state/copy, so a reader never pairs two uses]
- V2.1 perf(gpu/draw): opt-in `BOGDY_STAND_FAST=1` (or `BOGDY_VODKA_CPU=1`): a bind whose table list stands (same part/list/live/heap/writes/counts) with nothing owed by the entries its stage reads is found before `State::stand` (`draw.rs` `standing_fast`), counting Found/Skipped as `stand` would [skuza-oss/vodka 6ccc959 + 2d1dc51 (`draw.rs` standing-table fast path), GPL-3.0; the hoisted per-draw list context (R4) and `own_table_cache` were not taken: they change when `now` is read between stages]
- V2.1 perf(gpu/draw): opt-in `BOGDY_INPUT_DEDUP=1` (or `BOGDY_VODKA_CPU=1`): a title vertex/index buffer set that leaves the views as they were keeps `input_vertex`/`input_index` (the host list's IASet* recording, still checked by its key at the draw) (`draw.rs` `set_vertex_buffers`, `clear_vertex_buffers`, `set_index_buffer`) [skuza-oss/vodka 2d1dc51, GPL-3.0]
- V2.1 perf(gpu/descriptor): opt-in `BOGDY_MAKE_FROM_FAST=1` (or `BOGDY_VODKA_CPU=1`): `HostHeap::made_ready` publishes (Release) a slot's key once its making is done, emptied under the stripe before any change of `made` (`unready`); a draw whose record has that key returns the view with no stripe lock (`descriptor/host.rs` `make_from`) [skuza-oss/vodka 43d60e8 (`descriptor/host.rs` `made_ready`), GPL-3.0]
- V2.1 perf(gpu/draw): opt-in `BOGDY_MEMO_SPANS=1` (or `BOGDY_VODKA_CPU=1`): the draw state's `Memo` keeps 16 MRU `(from, until, end)` spans of copies found with `shadow::find_with_span` (new; the read-locked `holding_span` answer of a made, non-object copy), so another offset into the same buffer is answered with no find; all emptied at every told change (`stage::seq`, also under #153's ranged `Memo::forget`) and frame [skuza-oss/vodka 8d16ed3 + 6ccc959 (`draw.rs` `Memo` range MRU, `shadow.rs` `find_with_span`), GPL-3.0]
- V2.1 perf(gpu/cores): `BOGDY_CORE_THREADS=busiest` (off by default; `main` unchanged): the T2 watcher measures the title threads' CPU (`GetThreadTimes`) over 10 s windows and moves the core of its own to the busiest one when it used 15 % more than the holder (and at least 10 % of a processor); the thread that leaves gets its old CPU Set back (`cores.rs` `busiest_pick`, `title_cpu`) [own code, from the engines-deep 2026-12-11 finding that title-main waits ~95 %]
- V2.1 perf(gpu/shadow): opt-in `BOGDY_COLD_SKIP=1|alt` (not in the umbrella): the write journal marks each 2 MiB chunk at every page noted (`watch.rs` `Journal::note`, marks taken under the journal lock with the writes); a copy keeps per chunk the mark + 1 of a walk that left the whole chunk fresh, and `Shadow::copy_stale` passes over chunks marked no later (`coldskip.rs` `plan`; same runs and pages noted as the full walk: 20k-op equivalence test). Release builds only [skuza-oss/vodka `crates/larp-gpu/src/shadow/cold_skip.rs` (7bb2154, `LARP_COLD_SKIP`), GPL-3.0; rewritten for our single journal, no sub-page bits]
- V2.1 perf(hle/dstorage): opt-in `BOGDY_LIBDEFLATE=1`: zlib requests inflated whole-buffer by libdeflate 1.27 (new crate `crates/bogdy-deflate`, built by `cc` from `third-party/libdeflate-1.27`, one decompressor per worker thread); any refusal falls back to zlib-rs (`dstorage.rs` `inflate_libdeflate`) [skuza-oss/vodka 682324b (`crates/larp-deflate`, `third-party/libdeflate-1.27`, `larp-hle dstorage.rs`), GPL-3.0; libdeflate by Eric Biggers, MIT, COPYING kept beside its sources]

## V2.1 test3 (feat/v21-test3)

- V2.1 perf(gpu/mips): `BOGDY_MIP_LOCK_SPLIT` (default on; `=0` old behaviour): a reader's image of a loaded level still in upload memory is copied out after the global mip lock is let go, the upload buffer kept alive by a clone (`mips.rs` `level_image`, `upload_footprints`, `Unsent::buffer`); same bytes, shorter lock [larpcity/larp #4448 (13d9b4f1, merged 2026-12-11, owsware), GPL-3.0; test ported]
- V2.1 feat(gpu): opt-in `BOGDY_STREAM_STATS=1` release-build mip change latency (open -> exchange) and sampler filter counts every 5 s (`streamstats.rs`) [own work, from the road-trees research C1; no code copied]
- V2.1 perf(gpu/finals): scoped range eviction, `SmallFinals`, batched marks in `finals.rs` `refresh` (always on, same results) [larpcity/larp d6310f96 (SteamEngineAmur), GPL-3.0; applied as is]
- V2.1 perf(gpu): `BOGDY_FILL_BATCH=1` (off by default) table constant fills at a list's close checked once per source span (`fillclose.rs` `source_bounds`) [larpcity/larp #5409 (ce8bda10, SnakeD), GPL-3.0; off = the per-fill path as before]
- V2.1 fix(gpu/descriptor): the dynamic descriptor free-run search also finds a run across its start [larpcity/larp #5930 (a06698e2, Yahia Kemari), GPL-3.0; ported, then superseded by the framepace PR #153 bitset (`FreeSlots::alloc`/`find_run`, which sees runs across `next`); switch `BOGDY_FREE_RUN_ACROSS` removed]
- V2.1 external contributor PRs on ByBogdy/victory-bogdy by framepace (GPL-3.0), cherry-picked with authorship kept (`-x` trailers name the PR commits): #152 fixes (12 of 14; a235a8a6 and b7f9a855 not taken: they change `crates/bogdy-shader` and the translator cache key; 71ace7e4's BLAS-before-TLAS split merged with our `BOGDY_RT_BUILD_BARRIERS` hazard barriers), #153 CPU/submission (21 of 22; 83fa8a11 heapfeed pending_small not taken: conflicts with our `BOGDY_FEED_QUEUES`; 0e44eb06's dynamic-slot bitset supersedes our larp #5930 port), #156 ultrawide output sizes (4 of 4). #154 (bogdy-shader) and #155 (tool) not taken.
- V2.1 fix(gpu/pipeline): `BOGDY_COMPILE_RAM_GUARD=1` (off by default) pipeline workers past the first two wait while available physical memory or commit headroom is under 2 GiB, until both are above 3 GiB (`make.rs` `ram_guard_holds`) [idea from skuza-oss/vodka v0.5.4 (901ec6c, #239), GPL-3.0; written for our worker loop (we have no commit-headroom throttle), no code copied]
- V2.1 fix(gpu/heaps): `BOGDY_HEAP_RETRY=1` (off by default) an out-of-memory failure to make a placed-buffer heap pauses that kind 1 s instead of committing it for good; other refusals stay for good (`heaps.rs` `refused_now`, `Pool::cooling_until`) [larpcity/larp #4620 (f6c29944, cjt42554-crypto), GPL-3.0; logic adapted to our diverged pool (no generic Heap<T>, no epochs), test rewritten]
- V2.1 fix(gpu/rt): `BOGDY_RT_UPDATE_CHECK=1` (off by default) an in-place `PERFORM_UPDATE` is built whole unless the structure there has the same build flags and geometry/instance layout (`rt.rs` `update_compatible`, `geom_signature`, `Structure::build_flags/geom_sig`) [larpcity/larp #5464 (86ae4598, gsucristo), GPL-3.0; its intra-batch overlap barriers not taken: our `BOGDY_RT_BUILD_BARRIERS` hazards (default on AMD) already put them; larp #5484 (7d8c67e1) not needed: our structure copy is behind a global UAV barrier, not a targeted one]
- V2.1 fix(gpu/rt): `BOGDY_RT_MESHLET_BOUNDS=1` (off by default) bounds-checked packed-index decode and NaN/Inf/huge positions made inactive before BLAS builds (`rt.rs` `DECODE`, `POSITIONS`, `DECODE_ROOT` 5 constants; V2.0 passes kept as `DECODE_V20`/`POSITIONS_V20` for off) [larpcity/larp #2004 (c5f9a1d1, egemego), GPL-3.0; applied as is, tests included; our own compute passes compiled with D3DCompile, not the translator]
- V2.1 perf(gpu/barriers): `BOGDY_AMD_KEEP_DCC=1` (off by default, AMD cards only) title SHADER_RESOURCE/GENERIC_READ barriers keep the title's layout, access and sync (DCC/HTILE kept); frame generation's input copies and non-castable alias copies bracket their source to COPY_SOURCE (`barriers.rs` `keep_dcc`, `bracket_in_list`, `is_read_layout`; `host.rs` `layouts_for_read_copy`; `dlssfg.rs` `dispatched`; `texture.rs` `alias`) [larpcity/larp PR #5502 (open, e8606f65, author larp-local), GPL-3.0; every change gated by the switch and the vendor, so NVIDIA and switch-off are as before; its diagnostics-only test of side() not taken]
- V2.1 fix(gpu/fsrfg): `BOGDY_FSR_FG_FALLBACK=1` (off by default) when the FSR frame generation context cannot be made with the newest (or pinned) version, the older offered versions are tried newest first (`fsrfg.rs` `older_versions`) [idea of larpcity/larp #5617 (e674cb49, LouisBunt), GPL-3.0; our pin (`BOGDY_FSR_FG_VERSION`) and unpinned retry were already there, only the fallback loop added]
- V2.1 fix(gpu/hudless): `BOGDY_FSR_HUDLESS=1` (off by default, AMD cards with FSR frame generation only) captures the colour without the interface for FSR (not under AMD's swap chain), grows the copy ring 4 -> 6, leases a copy FSR reads until the present's list has run (`hudless::hold`) and lets go of a reset list's pending copy (`hudless::cancel`) [FSR side of larpcity/larp PR #4335 (92aab2f5 + 02ad9ca9, Naitan), GPL-3.0; DLSS/NVIDIA path unchanged: no lease, 4 textures, its `run_own`/`Drop` changes not taken]
- V2.1 perf(gpu/poolheap): `BOGDY_NV_ALIAS_TILES=1` (off by default, NVIDIA cards only, not Wine) the alias pool's host copies are reserved resources whose 64 KiB tiles are mapped as the title maps its pages (`poolheap.rs` `tile_layout`, `map`, `send`; `resource.rs`, `shadow.rs`, `host.rs`) [larpcity/larp PR #5693 (94f9df93, MrHumanRebel), GPL-3.0; upstream gate kept (not AMD, not Wine) plus the switch and an NVIDIA vendor check]
- V2.1 audit fix: framepace 9a5d357e (presented textures in GENERIC_READ) now behind `BOGDY_PRESENT_GENERIC_READ=1`, off by default, AMD only; COMMON as before otherwise.
- V2.1 audit fix: framepace #152 adcad0f9 (DLSS reactive mask forward) now behind `BOGDY_DLSS_REACTIVE=1`, off by default, NVIDIA only.

## V2.1 shaders (feat/v21-shaders, experimental)

External contributor PRs by framepace (GitHub), base engine/v1 (ByBogdy/victory-bogdy), cherry-picked with authorship kept (`-x` records the source commit). Reviewed before merging: no network, process spawning, build.rs or dependency changes.

- PR #154 (8e614f6e, fb0050a1, c035fd74, db2f9544, 8c883986, 720b6eb3, ea8776e7, c34819e0): SKIP_PROCEDURAL_PRIMITIVES on RayQuery sites, BOGDY_BARRIER_GROUP_UAV, BOGDY_SPLIT_WAVE64, BOGDY_VEC_SBUFFER default on, native f16 math/RNE (BOGDY_NATIVE_F16_MATH / BOGDY_NATIVE_F16_RNE), BOGDY_ACCESS_CLAMP.
- PR #155 (9f167605): offline `translate` honours BOGDY_HOST_AMD and BOGDY_CARD_MAX_WAVE.
- PR #157 (97361c3a, b72080e3): BOGDY_LIMIT_EXITS loop-limit exit fold on compute.
- V2.1 vendor gate (own work, feat/v21-gate): the switches of these PRs (NATIVE_F16_MATH/RNE, LIMIT_EXITS, VEC_SBUFFER, SPLIT_WAVE64, and SKIP_PROCEDURAL, new switch) are on by default on an AMD host only; NVIDIA/other keep the V2.0 translation unless a tester sets `1`.
- Measured by the author on RDNA 3 (RX 7900 XTX) only; RDNA 4 unmeasured. Experimental: changes the shader cache key (full re-translation).

- V2.1 fix(gpu/pipeline): `BOGDY_PIPELINE_DROP_FRAME=1` (off by default) a pipeline a budgeted wait dropped this frame returns at once on a repeat ask in the same frame (`pipeline/make.rs` `dropped_once` now holds the frame) [larpcity/larp #1642 (ebd92b72), GPL-3.0; https://github.com/larpcity/larp/pull/1642; only the make.rs part, not the lock-free `peek_host_pipeline` probes]
- V2.1 fix(gpu/barriers): `BOGDY_EXEC_SCOPES=1` (off by default) host lists are sent in `ExecuteCommandLists` scopes cut where a texture is named again after SyncAfter NONE / before SyncBefore NONE (debug layer ID 1417), a defined terminal after-side stays accessible (`barriers.rs` `scope_cut`, `after_side`; `host/scopes.rs`; `copyback::behind` returns its sources) [larpcity/larp #3330 (3bd694ac), GPL-3.0; https://github.com/larpcity/larp/pull/3330; without its hardware test and its twin-comment change; works with BOGDY_SUBMIT153/SKIP_EMPTY_LISTS: skipped lists add no names]
- V2.1 feat(gpu/shader_replace): `BOGDY_NVIDIA_REPLACE=1` (off by default, NVIDIA host device only) reads `shader-replace\nvidia\<hash>.<stage>.dxil` (built from `shaders/replace-nvidia/*.hlsl` by `apps/bogdy/build.rs`) in place of the main file's code when it binds the same; AMD and every other card never open the folder. First member: `191ecaed66eea3b1` (CS_ShadowRenderTiledCascades) structured -O3 HLSL, compact DXIL (<= 80,000 bytes) avoiding the Blackwell 616-620 `ptxas` out-of-memory, which then also lifts the V2.0 skip of that replacement on those drivers [larpcity/larp #5603 (9e7b1c3c489285cd, shaders/replace/191ecaed66eea3b1.compute.hlsl and the size-ceiling rule in `shader_replace.rs`), GPL-3.0; https://github.com/larpcity/larp/pull/5603]. Untested on NVIDIA hardware.
- V2.1 perf(formats/texture): `BOGDY_PACKED_SLICE_COPY` (default on, `0` disables; output byte-identical to the row loop, verified by `packed_linear_slice_copy_is_byte_identical_to_row_copy`) a linear slice of up to 64 KiB with tight rows on both sides is copied in one run in `Layout::walk` [larpcity/larp #4169, GPL-3.0; https://github.com/larpcity/larp/pull/4169; larp reports detile -31.8 %, tile -26.1 % on 64x256 RGBA8]
- V2.1 fix(hle/dstorage): a panicking request fails with E_FAIL as its status via `catch_unwind` instead of killing its streaming worker (always on, no switch; only the panic path changes) [larpcity/larp #4371 (4c51d532), GPL-3.0; https://github.com/larpcity/larp/pull/4371]
- Assessed, not ported: larp #5119 (uploaded copies from card heaps) is already `BOGDY_COPY_SLAB` (larp #604 idea, `Host::uav_buffer_copy`); larp #1025 (finals refresh) is already in `finals.rs` (scoped refresh + SmallFinals).

## V2.1 trees (feat/v21-trees)

- V2.1 feat(gpu/streamstats): `stream stats: mip classes` line (exchanges by block format and full size: count, share at level 0, mean first level, latency) under `BOGDY_STREAM_STATS=1` [own work].
- V2.1 feat(bogdy/hooks): `BOGDY_LOD_SCALE_MULTS` single-index multipliers and `BOGDY_LOD_SCALES_LOG` read-only dump of the title's 32 LOD scales, on the existing LOD-scales hook (victory-rx580 WORLD menu, GPL-3.0, as `BOGDY_TREE_LOD_MULT`).
- V2.1 feat(gpu/mip_bias): `BOGDY_AMD_TREE_SAMPLER_BIAS` (off by default, AMD only): the static-sampler bias of `BOGDY_AMD_STATIC_SAMPLER_BIAS` restricted to the tree-imposter pipelines. The four imposter pixel-program hashes come from the "Distant trees and shadows" notes of Zetsukae/Northstar-AMD (public notes, data only, no code).
