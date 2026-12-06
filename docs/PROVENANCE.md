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
