# Audit 012 — beta.8 source: CPU, forest flicker, 1440p and the AMD settings menu

2026-11-29. Source-level record; no title assets, tables, private logs or machine identifiers. Beta.7 gameplay that motivated it: [audit 011](GAMEPLAY_AUDIT_011.md).

## Why these changes

Beta.7 in-world stays CPU-bound: one submitting thread at about 46–59 ms/frame while the card waits about 22 ms/frame, on a 6-core Zen 2 CPU. Refreshing host copies from title memory alone costs about 15–19 ms/frame there. The operator's priorities for beta.8: lower CPU use for more real FPS, fix the forest texture flicker, an official 1440p option, and an AMD-only settings menu that can change and save the picture. At the forest flicker moments of the beta.7 1440p session the runtime made about 590–650 null raw twins of buffer views per frame, while texture uploads were idle (0 due, 0 re-uploads).

## Changes

| Change | Origin (GPL-3.0-or-later) | Evidence |
| --- | --- | --- |
| Misaligned buffer views made in the per-thread list-view slots get their raw twin moved instead of nulled | crossducking/RAZDA4A-XEN `75333d7` (VIctory-9060xt-v13 LIST_RAW_TWINS_FIX) | Native RX 9060 XT regression `a_raw_twin_in_a_list_slot_is_moved_not_nulled` failed before, passes after; another thread's slots are refused |
| Gray stand-in for a texture not yet uploaded has alpha 0x7F: alpha-tested leaves discard instead of drawing gray quads | elaboratecl `94a1aedfcf` | Compile-time check under one half; opaque surfaces ignore alpha |
| Pending-shader-write checks skip their lock when nothing is pending (`has_pending`) | heayr/victory_patch `611101b60` (that part only) | `has_pending_follows_what_pending_holds`; flag updated under the lock at both change sites |
| `wide()` counts finished jobs with an atomic, waits on a condition variable | heayr/victory_patch `cd8a1f636` (wide part only) | `all_jobs_run_before_wide_returns`, the 36 shadow tests |
| Refresh and put-back compares run 32 bytes at a time (existing AVX2 `word_runs`) | VIctory-NVIDIA `a296b0560c`, `260e446162` | Equivalence test, now also on an unaligned start |
| `-Picture 1080p-to-1440p` / `native-1440p` launcher option and `PLAY_AMD_1440P.cmd` | Runtime switches ported earlier from DexNom | Launcher tests: both modes reach the runtime alone; Series S and PC FSR combinations refused |
| AMD F1 settings menu saved to `%LOCALAPPDATA%\VIctoryBogdy\amd-settings.txt`, applied by the launcher from an allow-list; restart closes the game like its window's close button | This project | Menu tests 6, launcher tests 27, including the restart line run exactly as the menu runs it |

The menu lists only what this AMD build does: picture (Series S + AMD FSR, Series S without PC FSR, Series X 1080p→1440p, Series X native 1440p, Series X game default), AMD FSR quality, AMD frame generation off/2X (live when the run has it ready), FPS line and stats panel (live), fullscreen, mouse capture, English keyboard and Discord presence. DLSS, the MFG Unlocker mod line, the shader-preload line and the NVIDIA repository link are gone. "Save and restart" asks for a second Enter, then posts the close to the title's own window, so the title is suspended and can save and the pipeline cache is kept (the replaced menu ended the process at once). Progress after the game's last save is still lost, as with any close; the menu says so.

## Reviews

An independent correctness and security review of the whole diff found the Rust changes correct (memory ordering of `has_pending`, no lost wakeup in `wide()`, `word_runs` bounds and equivalence, `may_move_raw` thread scoping, stand-in bounds) and reproduced one high-severity launcher defect, fixed before any build:

- From a double-clicked `.cmd`, `-GameDirectory` is bound to an empty string. The restart ran through Windows PowerShell 5.1, which drops empty arguments to programs, so the relaunch stopped on a missing argument after the game had closed. A quoted folder with a space and a final `\` was split the same way. Now the launcher hands the menu its PowerShell 7 (`VICTORY_MENU_SHELL`), passes the folder and runtime it actually found, skips empty values and one-start-only switches, and doubles every character PowerShell reads as a single quote, typographic ones included.
- Medium: a second confirmed restart could start a second waiting console (two games). Now one restart per run.
- Medium: the close could go to a window of ours that is not the title's. Now only the hooked title window.
- Low: what the menu showed for a plain start (no PC FSR), frame generation saved alone, settings read case-insensitively. Fixed.

Kept on purpose: the warm-up restart and `victory-settings.txt` fallbacks serve the `victory play` entry point, which our launchers do not use.

## Reviewed and not adopted

- A lock-free `has_ranged`: under 0.2 ms/frame of uncontended locks at best.
- Moving `nothing_new` checks onto the submitting thread, and helper-thread moves on 6 cores: measured as no gain or worse in other forks.
- Replacing the title's own upscaler network with TAA for FPS: lowers quality.
- A Series S picture row down to 540p: lowers quality.
- Binary-only fixes from other forks: never used.

## Watched in the next gameplay test

Same scene and settings as beta.7 (generation off, texture room 80, reserve 3,072 MiB): null raw twins per frame (expected near 0), forest flicker, real FPS, submitting-thread ms, the F1 menu's save and save-and-restart. No FPS gain, flicker-free image, complete HD textures or 30 real FPS is claimed before that test.

## Beta.8.1 additions

Built on beta.8 for a side-by-side test; each change is independent and leaves the picture as it was unless the player asks for more.

| Change | Origin | Evidence |
| --- | --- | --- |
| Release build with fat LTO and one codegen unit (unwinding kept) | This project's performance audit | All 460 non-ignored `victory-gpu` library tests that pass in a debug build also pass compiled this way; FPS to be measured in play |
| `ask_ahead_held` checks that the submission's single asking stands before filtering and sorting ranges (about 70 flushes per submission) | This project's performance audit | Same result by construction (both steps have no side effects); 48 watch tests |
| The ambient specular alpha switch is read once instead of at every ambient-tagged dispatch | This project's performance audit | 14 draw tests |
| Optional 16x anisotropic filtering where the title already filters anisotropically (`-Anisotropy 16`, F1 menu TEXTURE FILTERING) | This project's texture audit | Only plain anisotropic filters (0x55/0x54) are raised; comparison, minimum/maximum, linear and point samplers never; one function for heap, console and static samplers and the static-sampler list; sampler test, launcher 29 cases |

The title was seen using 4x, 2x and 8x anisotropy; the card has spare GPU time, so 16x costs no CPU. Static samplers change with it, so the first run with 16x compiles its pipelines unless they were prepared with it.

Two native `indirect` tests (`host_list_budget_starts_empty_at_each_submission`, `warp_batch_charges_every_execution`) failed on this RX 9060 XT machine in debug and release, on beta.7 as on beta.8. Diagnosis: their expectations assumed the opt-in rule `VICTORY_INDIRECT_REST=1` (a record that does not fit takes the rest of the budget), while the default empties that record, charges nothing and lets later records that fit run. The runtime was right; the tests now compute their expectation with the active rule and run in required validation. Not adopted: keeping the deferred-step vectors' capacity between submissions (the structure also holds GPU objects and counters; unmeasured gain).

Texture audit finding for the next steps: the default Series S + AMD FSR picture renders 1280x720 and upscales to 1920x1080; the Series X 1080p→1440p picture is the larger quality step on a 1440p screen. The runtime never lowers the title's filtering or LOD bias.

## Beta.8.1 gameplay

Exact executable `b127f504…3aca` from `55a367e`, Series X 1080p→1440p, texture room 80%, reserve 3,072 MiB, generation off. The operator chose TEXTURE FILTERING 16X in the F1 menu and used SAVE AND RESTART NOW: the waiting console started after the running game closed and relaunched it with the same launcher options and the saved filter. About five minutes in-world through the forest, then closed by the operator.

- **Forest flicker:** not seen by the operator. 0 null raw twins in all 327 descriptor intervals, while 10,000–21,000 raw twins per frame were made and 110–490 of them began off 16 bytes (moved, not nulled).
- **Errors:** 0 errors, 0 device removals; 41 late texture re-uploads (beta.7: 129 in a longer session).
- **16x filtering:** at most 71 pipelines being made in one interval, then 0; no visible stall reported.
- **FPS (5 s intervals, base):**

| Draws/frame | Intervals | Median FPS | Median preparing ms/frame |
| --- | --- | --- | --- |
| 3,000–3,999 | 6 | 16.6 | 38.7 |
| 4,000–4,999 | 20 | 16.3 | 40.4 |
| 5,000–5,999 | 6 | 13.5 | 46.7 |
| 6,000–6,999 | 3 | 13.0 | 47.3 |
| 7,000–7,999 | 2 | 10.8 | 56.5 |

Against the beta.7 1080p→1440p experiment (about 14.6 at 4,000–5,000 draws, about 10 at 7,000–8,000) this is about the same to slightly higher, but the captures are short and unmatched: no gain is claimed. The card stays mostly idle; the submitting thread's preparing time still sets the frame rate, and frame rate still follows how much the scene draws. Beta.9 targets that work.
