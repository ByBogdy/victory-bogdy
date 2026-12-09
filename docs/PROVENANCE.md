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
