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
