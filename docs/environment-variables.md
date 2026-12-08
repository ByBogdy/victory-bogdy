# CLI Commands & Environment Variables Reference

---

## 1. CLI Subcommands (`bogdy.exe`)

| Command | Description |
|---|---|
| `bogdy.exe run "<game_exe>" --execute [--console series-x\|series-s] [--stream-budget <MB>]` | Runs the title (normally invoked via `series-s.cmd` / `series-x.cmd`). |
| `bogdy.exe nv-profile` | Shows the current NVIDIA driver shader heap (`0x001ABC0F`) setting for `bogdy.exe` (no Admin needed). |
| `bogdy.exe nv-profile --mb 2048` *(or `1024`)* | Creates/updates the `"Bogdy (shader heap)"` NVIDIA driver profile (run from **Administrator** PowerShell/CMD). |
| `bogdy.exe nv-profile --remove` | Removes the `"Bogdy (shader heap)"` NVIDIA profile (requires Administrator). |
| `bogdy.exe zip-logs` | Bundles `logs/*.log`, `options.ini`, `controls.ini`, `crashes.log`, and `settings.ini` into `Bogdy\logs\bogdy-logs-<timestamp>.zip` with your Windows username stripped out. |
| `bogdy.exe config` | Displays active `BOGDY_GAME_DIR`, `BOGDY_CACHE_DIR`, and `BOGDY_DATA_DIR` paths. |

---

## 2. Environment Variables (`BOGDY_*`)

Set these in `Bogdy\bin\launch.ps1` (or in your shell before running `bogdy.exe run`):

### Input, Mouse & DualSense
| Variable | Values | Default | Description |
|---|---|---|---|
| `BOGDY_CONTROLS` | `auto`, `mnk`, `pad` | `auto` | `mnk` forces PC Mouse & Keyboard mode; `pad` disables Raw Input mouse capture; `auto` uses KB+M until a gamepad is used. |
| `BOGDY_MOUSE_SENS` | float (e.g. `1.0`, `1.5`) | `1.0` | Mouse look sensitivity multiplier (can also be set in `controls.ini`). |
| `BOGDY_MOUSE_INVERT_Y` | `0`, `1` | `0` | Inverts vertical mouse look when `1`. |
| `BOGDY_WHEEL_SCROLL_INVERT` | `0`, `1` | `0` | Inverts scroll-wheel weapon/radio cycling direction. |
| `BOGDY_VEHICLE_AUTO_CENTER` | `0`, `1` | `1` | Set `0` to disable camera auto-center nudge behavior. |
| `BOGDY_PROMPTS` | `auto`, `playstation`, `keys`, `xbox` | `auto` | In-game button icon style (`auto` = PlayStation symbols if DualSense/DS4 connected; `keys` = PC keyboard key caps). |
| `BOGDY_DS_TRIGGERS` | `0`, `1` | `0` (`1` in `launch.ps1`) | Enables DualSense adaptive triggers over USB & Bluetooth. |
| `BOGDY_DS_TRIGGER_RUMBLE` | `0`, `1` | `0` | Mirrors controller rumble onto DualSense triggers. |
| `BOGDY_DS_LIGHTBAR` | `RRGGBB` hex or `off` | blue | Custom DualSense LED lightbar color (e.g. `FF0080`) or `off`. |
| `VICTORY_PAD_<BUTTON>` (`A`, `B`, `X`, `Y`, `LB`, `RB`, `LS`, `RS`, `VIEW`, `MENU`, `UP`, `DOWN`, `LEFT`, `RIGHT`) | a button name (`A` ... `Right`, also `cross`, `start`, `dpad_up`, ...) | the button itself | Gamepad button remap: what the game gets for that button. Wins over the settings file / F1 menu (Controls page) and `controls.ini`'s `pad_<button>`. |
| `VICTORY_PAD_REMAP` | `0`, `1` | `1` | `0` turns every gamepad button remap off. |

### Display, HDR, Upscaling & Frame Generation
| Variable | Values | Default | Description |
|---|---|---|---|
| `BOGDY_DISPLAY_MODE` | `windowed`, `borderless`, `fullscreen` | `windowed` | Automatically enters Borderless or Exclusive Fullscreen at startup. |
| `BOGDY_DISPLAY_REFRESH` | `<Hz>` (`24..500`) | desktop | Target refresh rate when `BOGDY_DISPLAY_MODE=fullscreen`. |
| `BOGDY_DARK_TITLE` | `auto`, `1`, `0` | `auto` | Applies Windows 10/11 dark title bar (`auto` follows system theme). |
| `BOGDY_EXPOSURE` | `-2.0` .. `+2.0` | `0.0` | Live brightness offset in EV (also adjustable live in the `F10` menu). |
| `BOGDY_HDR` | `0`, `1` | `0` | Enables native HDR10 (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`) when Windows HDR is on. |
| `BOGDY_HDR_MAX_NITS` | `200..10000` | EDID | Overrides display peak luminance reported to the title in HDR10 mode. |
| `BOGDY_HDR_PAPER_WHITE` | `80..500` | `150` | SDR HUD / UI brightness in nits when `BOGDY_HDR=1`. |
| `BOGDY_MFG_UNLOCKER` | `0`, `1` | `0` | Loads `winmm.dll` from `mfg\` before D3D12/NGX init to unlock DLSS Frame Gen on RTX 30-series GPUs. |
| `BOGDY_MFG_UNLOCKER_DLL` | `<path>` | unset | Explicit path to MFGUnlocker `winmm.dll`. |
| `BOGDY_CVV` | `0`, `1`, `off`, `on` | `0` (`off`) | Opt-in NVIDIA NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 `GPU_UPLOAD` is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50; also toggleable in `F10` -> `nvapi_cvv`, applies on next start). |
| `VICTORY_ANTILAG2` | `0`, `1`, `off`, `on` | `0` (`off`) | AMD Radeon Anti-Lag 2 (latency only, no FPS gain): the driver waits before each game tick until the card can take the frame. AMD cards only (RX 5000 or newer, Adrenalin 24.7.1+); anywhere else, or on a build without the game tick hook, it stays off with one log line. Also the settings menu's `antilag2` row (takes effect at the next tick). Check with Adrenalin's latency monitor (Alt+Shift+L). |
| `VICTORY_ANTILAG2_MAX_FPS` | `0`..`1000` | `0` (none) | Anti-Lag 2's own frame limit, given to the driver with the mode. |
| `BOGDY_FG_HUDLESS` | `0`, `off`, `false`, `no` to disable | on | Frame generation excludes the title's interface (DLSS-G `HUDLess` / FSR `HUDLessColor`) by capturing the frame before the UI composite. Set to `0` only if that capture misbehaves; frame generation then works as before it existed. |
| `BOGDY_MOUSE_CAMERA` | `stick` to disable | direct (mouse & keyboard) | Direct 1:1 mouse camera (from Darner / larp); `stick` goes back to the emulated right stick. `BOGDY_MOUSE_CAMERA_SENS` sets radians per mouse count (default `0.0015`). |
| `BOGDY_MAP_MOUSE` | `0`, `wheel` | on (mouse & keyboard) | Mouse on the world map: click = waypoint, drag = pan, wheel = zoom, right click = back. |
| `BOGDY_FIRST_PERSON` | `0`, `1` | `0` | The title's own first-person view (also the `F10` `first_person` row and `F7` in game). Game build 1.0.2.1 only. |

### Mods, AMD Workarounds, Performance & Diagnostics
| Variable | Values | Default | Description |
|---|---|---|---|
| `BOGDY_NO_MODS` | `0`, `1` | `0` | Skips loading `.dll`/`.asi` files from `mods\` when `1`. |
| `BOGDY_HOST_NAME` | `<file name>` (e.g. `host.exe`) | unset | From the start of `run --execute` until the mods are loaded (a `winmm.dll` proxy beside `bogdy.exe`, MFG Unlocker, `mods\`; a library loaded early, such as NVIDIA's, can pull the proxy in on its own), the process' main module goes by this file name, in the same folder, for mods that only start in a host program they know (`GetModuleFileNameW(NULL)` in their `DllMain`). Put back right after, so bogdy's own path is unchanged. `winmm.dll` is delay-loaded, so a proxy beside `bogdy.exe` is loaded by full path at that point instead of at process start; the log and the run summary name the `winmm.dll` in use. |
| `BOGDY_TRAINER` | `0`, `1` | `0` | Maps Z-ROX shared controller-hold page at `0x5A52_4F58_0000`. |
| `BOGDY_AMD_GLASS_PREPASS` | `0`, `1` | `0` | Keeps breakable-glass shader `cad3ecfdcdcf2a7d` on AMD GPUs when `1` (skipped by default on AMD to prevent `amdxc64` crash). |
| `BOGDY_LEAVE_OUT` | `<hash1>,<hash2>` | unset | Comma-separated 16-hex-char shader hashes whose pipelines should be skipped. |
| `BOGDY_PRELOAD_THREADS` | `low`, `medium`, `high`, `max`, `<1..32>` | `high` (75%) | Worker thread count for background shader/pipeline compilation. |
| `BOGDY_PIPELINE_WAIT_MS` | `<ms>` (e.g. `8`) | `0` (off) | Opt-in per-frame wait budget (ms) for non-lasting graphics pipelines to eliminate shader-compilation hitches while driving. |
| `BOGDY_LANGUAGE` | `auto`, `en`, `de`, `fr`, `es`, `pl`, `pt-BR`, `tr`, `zh-CN`, `zh-TW` | `auto` (OS UI) | UI/overlay/CLI language (also switchable live in the `F10` menu or via `--lang`). |
| `BOGDY_DSTORAGE_WORKERS` | `<1..64>` | logical cores, capped by RAM (4 at <=16 GiB, 6 at <=24, 12 at <=32) | Worker thread count for DirectStorage decompression. On a 6-core/12-thread CPU try `4`-`6` (the title's own threads compete for the same cores). |
| `BOGDY_DSTORAGE_FILE_READS` | `<1..64>` | unset (worker count) | Opt-in (V1.4). Caps simultaneous DirectStorage archive reads apart from decompression (iceboerg00/larp-amd 40a2ad98). Try `4` on NVMe, `2` on a slow SSD or hard disk. |
| `BOGDY_DSTORAGE_STAGING_MB` | `<16..512>` | `32` | DirectStorage staging buffer size in MiB for fast NVMe drives. |
| `BOGDY_NO_ADVISOR` | `0`, `1` | `0` | Silences startup NVIDIA shader heap and XMP/EXPO RAM speed warnings. |
| `BOGDY_D3D12_DEBUG` | `0`, `1` | `0` | Enables the Windows D3D12 debug layer (requires Graphics Tools optional feature). |
| `BOGDY_D3D12_DRED` | `1` | unset | Device-removed extended data (page faults and breadcrumbs); also names the host objects and turns on the pass events below. Diagnostic: costs some CPU. |
| `BOGDY_PIX_EVENTS` | `0`, `1` | on with `BOGDY_D3D12_DRED` or a PIX capture | Begin/end events around each pass (stretch of one kind of work) in the host lists, read by DRED breadcrumbs, PIX and Radeon GPU Detective. `0` keeps them off even with DRED. Off by default: nothing is recorded. |
| `BOGDY_PLACED_DISCARD` | `0`, `1` | `0` | A render target, depth or unordered-access texture placed in the shared alias-pool heap gets a discard on its first use out of the undefined layout, as D3D12 requires for placed memory (AMD warns that uninitialized placed resources can hang the GPU). No picture change: the contents out of undefined are undefined anyway. Off by default: on an RX 9060 XT it removed the device with INVALID_CALL at start (v1.0.2 test); `1` turns it on for study. |
| `BOGDY_WORKERS_PHYSICAL` | `0`, `1` | `1` | With no `BOGDY_PRELOAD_THREADS` count, the pipeline workers that stay during gameplay are one per physical core (within the RAM cap); the menu hold still uses every logical processor. `0` keeps three quarters of the logical processors. `PLAY_AMD.ps1` asks `max`, which this does not change. |
| `BOGDY_WORKER_STACK_MB` | `0`, `1..64` | `8` | Stack of each pipeline worker thread (the driver compiles on it; AMD advises against small stacks). `0` keeps Rust's 2 MiB default. |
| `BOGDY_FORMAT_CAST` | `0` | unset (on where the card has relaxed format casting) | `0`: a texture read in another format (R32_UINT as R9G9B9E5) gets its own host copy instead of a castable shared texture. For testing a device removal on RDNA 2. |
| `BOGDY_RT_EMPTY_TOP` | `0` | unset | The stand-in empty top level holds one unreachable instance (RDNA 2 hung on one with none, RT off). `0` builds it with no instances, as before. |
| `BOGDY_RESIDENCY_PRIORITY` | `0`, `1`, `targets`, `heaps` | `0` (off; on removed the device at start on an RX 9060 XT) | High residency priority for the alias-pool heaps (render targets), shader-visible descriptor heaps and committed render target/depth textures, so the system moves other memory first when over budget. `targets`: only the render targets (alias pool, committed RT/depth); `heaps`: only the descriptor heaps. `0` leaves everything at normal. The fps line now shows card memory used/budget. |
| `BOGDY_FORMAT_CAST` | `0` | unset (on where the card has relaxed format casting) | `0`: a texture read in another format (R32_UINT as R9G9B9E5) gets its own host copy instead of a castable shared texture. For testing a device removal on RDNA 2. |
| `BOGDY_VRAM_TARGET_PCT` | `50..95` | unset | Card-memory target as a share of the budget (AMD advises <= 80%). Unset keeps the usual target (budget less 1/16); see `BOGDY_SMALL_CARD_TARGET`. A lower target drops cached mip textures sooner. |
| `BOGDY_DSTORAGE_SHARED_HANDLE` | `0`, `1` | `0` | Each DirectStorage worker reads an archive through its own handle (`ReOpenFile`), so reads of one file run in parallel. `1` reads every request through the one shared handle as before. |
| `BOGDY_READ_SPINS` | `<n>` | `2048` | Spins a descriptor-record reader makes before sleeping 1 ms while a write of its stripe runs. `32` is the old value. |
| `BOGDY_OWNERLESS_VIEWS` | `<n>` | `1048576` | Most table entries of placed views without a resource kept; the oldest are freed past it (stops the view table and frame time growing over long sessions). `0` keeps all, as before. |
| `BOGDY_QUAD_PREWARM` | `0`, `1` | `1` | Prewarms the quad-mask (dithered fade-in) variant of every depth-tested triangle pipeline during the menu hold and the world load, so trees and props fade in instead of popping while a 3-6 s variant compiles in world. Longer first preparation, more blobs. `0`: only variants seen in earlier runs. |
| `BOGDY_KEEP_WORLD_LOAD` | `0`, `1` | `1` | Pipelines the title creates during its world load are made and kept, so the first world frames do not make them again. `0`: made for their blob and released, as before. |
| `BOGDY_TITLE_PRIORITIES` | `0`, `1` | `1` | The title's threads set to idle or lowest priority (six, the streaming pager among them) run below normal, so loading is not starved when every processor is busy. `0`: as the title sets them. |
| `BOGDY_PROCESS_PRIORITY` | `above`, `normal` | `normal` | `above` runs the process at above-normal priority (larp's default; opt-in here until A/B tested with OBS/Discord). |
| `BOGDY_PIPELINE_LOWEST` | `0`, `1` | `1` | Pipeline workers wait at lowest priority outside the menu hold, below the title's streaming thread. `0`: below normal, as before. |
| `BOGDY_WORLD_WORKERS` | `half`, `<n>`, `0` | unset (all) | Pipeline workers that take work in world after the menu hold and world load; the rest wait parked and resume for the next load. `half` = half the physical cores (3 on a 3600X). Unset or `0`: every worker, as before. The menu hold, world load and preparation always use every worker. |
| `BOGDY_PIPELINE_NAME_ONCE` | `0`, `1` | `1` | A host list is told each bound pipeline's name once instead of at every pipeline change (a lock and a string lookup each time). `0`: as before. |
| `BOGDY_HEAP_COALESCE` | `0`, `1` | `1` | Small fed-heap writes (up to 4 KiB) are buffered and coalesced into sequential staging writes before upload, cutting CopyBufferRegion calls; larger writes flush them first. `0`: each write staged on its own, as before. |
| `BOGDY_WIDE_SMALL` | `0`, `1` | `1` | Calls of the copy-refresh threads are priced by their work: small ones run on the calling thread, larger ones wake only the threads they need (`notify_one`). `0`: every kept thread woken for every call of two or more jobs, as before. |
| `BOGDY_ALLOW_UNSUPPORTED_GPU` | `0`, `1` | `0` | On a card without mesh shaders at SM 6.6 or without enhanced barriers (AMD RX 5000/RDNA1 and older) a run shows a Spanish/English message and exits with code **78**. `1` goes on anyway (testing only). |
| `BOGDY_CORES` | `lane`, `ccx`, off | off | `ccx` (V1.4, opt-in): soft placement by L3 complex (Zen 2 CCX) through CPU Sets: the submitting thread and the layer's frame threads prefer one complex, the bulk workers (pipeline compiles, DirectStorage, textures ahead, audio) the other; the title's own threads are not placed. `BOGDY_CCX_HOT=first` picks the first complex (default last). Logged as `CORES=ccx` and `CORES_PLACED`. `lane`: | Experiment (v1.0.2): the thread that submits (the first to reach `Host::submit`) gets one physical core to itself through CPU Sets; every other thread without a set of its own is given the remaining processors. Needs at least 6 physical cores (a 3600X has 6; no CCX split). Logged as "the submitting thread has a core of its own". |
| `BOGDY_LANE_CORE` | `0`..`N` | last core | With `BOGDY_CORES=lane`: which core, by position in the processor's list of cores, the lane takes. |
| `BOGDY_LOCK_STATS` | `0`, `1` | `0` | Counts calls, contended calls, wait time and longest wait of four locks (buffer objects, shadow loose table, texture-event queue; the views table once wired) and logs "lock waits" every ~5 s. Off: no cost beyond a flag test. |
| `BOGDY_ASYNC_PIPELINES` | `1` / `true` / `on` | `0` (off) | Opt-in. Once the world is loaded, a draw goes on without a graphics pipeline still being made instead of waiting for it (effects may appear a few frames late). Compute and skin-bake pipelines are still waited for. |
| `BOGDY_STREAM_CATEGORIES` | `keep`, `scale` | `keep` | When the streaming pool budget is lowered (`--stream-budget`, or the automatic one with `BOGDY_AUTO_STREAM_BUDGET=1`), how the title's ten streaming category budgets follow. `keep` leaves them at the title's values (each capped at the new pool budget) and lowers only the pool. `scale` lowers each by the pool's ratio, as before; at 2000 MB that took the small categories (1 to 16 MB) to half and the map screen hung on its loading screen. |
| `BOGDY_RDNA4_F16` | `1` | off | Opt-in. Shader translation: an f32 narrowed to f16 is rounded exactly first and then goes through `legacyF32ToF16` instead of the long integer sequence (measured upstream on RDNA4). Changes the shader cache key. |
| `BOGDY_VEC_SBUFFER` | `1` | off | Opt-in. Shader translation: `s_buffer_load` of 2 to 16 dwords reads up to 4 with one raw load instead of one each. Changes the shader cache key. |
| `BOGDY_UNIFORM_LOADS` | `0`, `1` | `0` (opt-in) | Shader translation: in compute programs, a buffer or texture read at a place that is the same in every lane of the wave goes through `WaveReadLaneFirst`, so the AMD compiler keeps the value (and what is computed from it) in scalar registers as the console did. Fewer registers on AMD (for example 198 to 192 VGPRs, 7 to 8 waves). Exact: only where the translator proves the place is wave-uniform. Measured on an RX 7900 XT under Windows only, never under vkd3d-proton. Part of the shader cache key. |
| `BOGDY_NATIVE_F16_RNE` | `1` | off | Opt-in, **Cache: FULL** (changes the shader cache keys: every translated program is rebuilt). An f32 narrowed to f16 is rounded to nearest even with native half (SM 6.2: an f32 add/sub onto the f16 grid, then an exact `fptrunc`, ~18 operations) instead of the bit-by-bit sequence. Validated on RX 9060 XT only. |
| `BOGDY_NULL_RELEASED` | `1` | off | Opt-in (V1.4). Descriptor slots still showing released textures are made null (frees old render targets after a respawn or upscaler change). |
| `BOGDY_UNMAP_AFTER_COPIES` | `1` | off | Opt-in (V1.4). Sparse unmaps also wait for the copy queue. |
| `BOGDY_EARLY_UPLOADS` | `1` | off | Opt-in (V1.4). Copy-queue uploads are sent before the textures of the submission. |
| `BOGDY_RT_COUNTS_VRAM` | `0`, `1` | on (V1.4 FINAL) | Ray tracing counters in card memory (larp #2335: one RT pass 4.15 -> 0.19 ms upstream). `0` = shared buffer of V1.3. |
| `BOGDY_COALESCE_SENDS` | `0`, `1` | on (V1.4 FINAL) | Pre-submission graphics helper lists ride the submission's `ExecuteCommandLists` batch (larp #2581; measured upstream on a Ryzen 5 3600: ECL CPU -21 %). `0` = off. |
| `BOGDY_UPLOAD_AHEAD` | `0`, `1` | on (V1.4 FINAL) | Next upload arena and upload heap made ahead on a thread of their own (larp #2578; RX 9060 XT: frames over 100 ms 2-3 a run -> 0). `0` = off. |
| `BOGDY_UPLOAD_SINGLEFLIGHT` | `0`, `1` | on (V1.4 FINAL) | One thread makes a missing upload arena, the others wait for it (larp #2578). `0` = off. |
| `BOGDY_SUBMIT_COALESCE` | `0`, `1` | on | Held `Run` parts behind already-met waits go out with the part before them as one host submission, never across a signal, an unmet wait or a later other-queue dependency (larp #3570; upstream: prep -8.5 %, P99 -13 %). `0` = none joined, also the joining of `BOGDY_OPT_RELEASE_HELD`. |
| `BOGDY_OWNED_SLAB` | `1` | off | Opt-in (V1.4). Small GPU-owned host copies placed in shared heaps. |
| `BOGDY_BCPACK_REUSE` | `1` | off | Opt-in (V1.4). BCPack decode keeps its records buffer per thread. |
| `BOGDY_PIPELINE_BUMP` | `1` | off | Opt-in (V1.4). A pipeline a draw waits for jumps the compile queue. |
| `BOGDY_LEAN_STEPS` | `1` | off | Opt-in (V1.4). Leaner per-step submit path. |
| `BOGDY_OVERLAY_OFF_PRESENT` | `1` | off | Opt-in (V1.4). Performance panel made and drawn off the present thread. |
| `BOGDY_HIGH_QOS` | `1` | off | Opt-in (V1.4). The process opts out of EcoQoS. |
| `BOGDY_FTZ` | `1` | off | Opt-in (V1.4); 15 min of play showed no visual change, no measured gain. The layer's own frame threads (never the title's or the compilers) flush denormals to zero (MXCSR FTZ/DAZ). |
| `BOGDY_SUBMIT_TIMES` | `1` | off | Diagnostic. Every 300 frames, where `Host::submit`'s time goes, stage by stage (`textures` is split into `tex-mips`, `tex-drain`, `tex-flips`, `bufobj`). |
| `BOGDY_AUTO_STREAM_BUDGET` | `1` | off | Opt-in (V1.4). On cards under 10 GiB, an automatic streaming pool budget. |
| `BOGDY_SMALL_CARD_TARGET` | `1` | off | Opt-in (V1.4). 85% card-memory target on cards of 8 GB or less. |

- `BOGDY_FSR_FG_PROXY=1`: FSR frame generation presents and paces through AMD's FidelityFX swap chain. Since V1.4: swap chain 4.0.0 with frame generation 4.0.2 where the card offers FSR 4's frame generation (RX 9000), else 3.1 for both; the context is made for the back buffer's size with the scene's rectangle as generation rect, and the title's picture is presented on the thread that prepared it. `BOGDY_FSR_SWAPCHAIN_VERSION=3.1` / `BOGDY_FSR_FG_VERSION=3.1` pick the old versions. Since V1.5: on by default where the card offers FSR 4's frame generation (RX 9000; larpcity/larp #3624 has it on for AMD), off elsewhere; `BOGDY_FSR_FG_PROXY=0` = the layer's own pacer, as V1.4. The title's planes and the layer's panels (F1/F9) are drawn by AMD's present callback over the real and the generated picture, with the viewport of the frame they came with (larp-amd a4d98c24).
- `BOGDY_FG_CARD_BEHIND=N` (2 to 8): our frame pacer lets a generated picture go while N or more of its earlier shows have not run on the card yet (their Presents are still queued behind the title's work). Off by default (V1.5): the 5 s frame generation line counts such pictures per second, and gives our Present's median and p95 and the shown pictures' interval median and p95, to measure first.
- `BOGDY_SHADOW_AVX2=1`: the shadow copy compare uses AVX2. On by default at <=8 physical cores (V1.4 FINAL), else off; `0` = off.
- `BOGDY_RELAY_PRIORITY=1`: relay and late-wait threads above normal priority. Off by default.
- `BOGDY_MIP_PRECREATE=1`: host textures of mip changes made off the submit thread (larp #2694). Off by default.
- `BOGDY_HEAP_SCATTER=1`: fed graphics-heap copies scattered by a compute shader (larp #2456). Off by default.
- `BOGDY_ROOT_SPAN=1`: root constant updates limited to the changed words (larp #1065). Off by default.
- `BOGDY_REFRESH_COVERED=1`: a buffer refresh already covered by an earlier one of the same list (no title copy between) is not recorded again. Off by default.
- `BOGDY_AMD_COMPILE_CAP=1`: at most 8 default pipeline workers on AMD. Off by default.
- `BOGDY_SWAPCHAIN_WINDOW=0`: the swap chain takes the size of the title's largest plane, as before V1.4. On by default: it takes the window's client area in the monitor's pixels (a 3840x2160 interface plane on a 2560x1440 screen no longer makes a 4K swap chain that the system scales down).
- `BOGDY_SWAP_BUFFERS=2..4`: swap chain buffers (3 by default since V1.4; `2` = as before).
- `BOGDY_FG_PACER_ONLY=0`: the title's present shows the first generated picture itself (as before V1.4). On by default: only the frame pacer presents our pictures, never under the presenting lock.
- `BOGDY_FG_PACE_FRAMES=N`: frame generation paces by the mean of the title's last N frame steps (8; `0`/`1` = half the last step, as before V1.4).
- `BOGDY_FG_SPIN_US=N`: the pacer spins the last N µs of each wait (200 since V1.4 FINAL, was 1000, which kept a core of a 6-core CPU busy; `0` = sleep only).
- `BOGDY_FG_SMOOTH_MS=0`: FSR frame generation gets the last frame step as its frame time (default: the paced mean).
- `BOGDY_FG_CAMERA_MISSES=N`: frames in a row without a valid camera for which frame generation keeps the last good camera instead of presenting the frame as it is and resetting (8; `0` = as before V1.4). Render, motion-vector or picture size changes now reset the generation.
- `BOGDY_FG_SWITCH_SETTLE_MS=N`: a frame generator picked in the menu is taken only after it stayed picked N ms (750; `0` = at the next present, as before V1.4), so stepping past MVFG on the way to FSR makes no MVFG context (and no 0.3 s pass compile).
- `BOGDY_TRIM_ONCE=0`: the mip store is looked at (its lock taken) at every submission, as before. Default on: once per title frame (larp #3035); same trims, fewer lock waits.

### V1.4 FINAL: CPU defaults for processors with at most 8 physical cores

The switch set that won the 2026-12-08 same-route test on a Ryzen 5 3600X + RX 9060 XT (19.2 fps against 17.8 with none; frames over 50 ms 52 % against 65 %) is was the starting point; the regression hunt then found the whole set measured the same as none at 6-8k draws, so only the parts with a reason of their own are applied at start when the processor has at most 8 physical cores (`GetLogicalProcessorInformationEx`; unknown counts as small) and the variable is not set: `BOGDY_DSTORAGE_WORKERS=6`, `BOGDY_DSTORAGE_FILE_READS=4`, `BOGDY_WORLD_WORKERS=half`, `BOGDY_SHADOW_AVX2=1`. `NULL_RELEASED`, `CORES=ccx`, `HIGH_QOS`, `LEAN_STEPS` and `FTZ` stay opt-in. The log's first lines say what was applied (`V1.4 CPU defaults ...`).

- Any of them set by the user (or by its `LARP_*` name) keeps the user's value. `=0` turns a yes/no switch off; for `DSTORAGE_WORKERS`, `DSTORAGE_FILE_READS` and `WORLD_WORKERS`, `=0` means the engine's earlier default (the variable is removed).
- `BOGDY_CPU_DEFAULTS=0`: none of them is applied (as before V1.4 FINAL). `BOGDY_CPU_DEFAULTS=1`: applied on any processor.
### V1.4 FINAL: V1.3 -> V1.4 bisect switches (each `=0` brings back V1.3 8a22fbc behaviour)

- `BOGDY_V14_SHADER_RULES=0`: the shader rules by hash V1.4 added are left out (tiled shadow variants as lane pairs, `CS_GenerateShadowMasks*`, `CS_DeferredFallback_*`, `CS_Gather*`, `CS_ResolveVBuffer_Voxels`, `CS_ClusterLightsWorldSpaceIntensityBased` wave-wide, two `TV_Tiled` idle LDS reads) and the ten tiled shadow variants take V1.3's stripped form again. **Cache: those programs only** (their keys change). The V1.4 rules are correctness fixes (wave32 exactness); `0` is a bisect aid for GPU time in heavy scenes.
- `BOGDY_AMD_NO_WIDEN=0`: compute programs of one console wave are widened on AMD as in V1.3, instead of taking a non-uniform descriptor handle (larp-amd 9c7e9428 turned the widening off on AMD for an amdxc64 crash on RX 9000; `0` may bring that crash back while shaders are prepared). Part of the shader cache key.
- `BOGDY_FG_SKIP_LATE=0`: a late frame-generation pacer shows every due picture in turn, as V1.3, instead of skipping generated pictures already superseded.
- Already switchable from earlier V1.4 work: `BOGDY_FG_PACER_ONLY=0`, `BOGDY_SWAP_BUFFERS=2`, `BOGDY_FG_PACE_FRAMES=0`, `BOGDY_FG_SPIN_US=0`, `BOGDY_FG_SMOOTH_MS=0`, `BOGDY_FG_CAMERA_MISSES=0`, `BOGDY_FG_SWITCH_SETTLE_MS=0`, `LARP_FG_PACE_MADE=0`, `BOGDY_SWAPCHAIN_WINDOW=0`, `BOGDY_TRIM_ONCE=0`, `BOGDY_KEEP_QUAD=0`, `BOGDY_FORMAT_CAST=0`, `BOGDY_STREAM_CATEGORIES=scale`, `BOGDY_RT_EMPTY_TOP=0`, `BOGDY_WIDE_BALLOTS=0`, `BOGDY_CPU_DEFAULTS=0`.
- `BOGDY_SENDPREP=0`: the lists of a submission sent at once go as one group, as before V1.4 FINAL. On by default: a submission of 2+ lists and weight >= 32 is cut at up to two closed prefixes (no title-memory step, copy or read in the rest that depends on the prefix) and each group is sent as soon as it is prepared (larp #3326).
- `BOGDY_DSTORAGE_STORE_PER_BUILD=0`: one DirectStorage decode store in `<cache>\dstorage`, as before V1.4 FINAL. On by default: each decoder identity keeps its own folder `<cache>\dstorage\<16 hex>` (a store of the same identity left in `dstorage` is moved in; the two newest other identities are kept, older ones removed), so two builds run in turn no longer empty each other's store and start cold. V1.3 still uses the shared folder.
- `BOGDY_HEAP_FORGET=0`: a destroyed descriptor heap's buffer-view picks and run record stay for the run, as V1.3 (16b4475f off; bisect aid, the stale-cache bug comes back).
- `BOGDY_STAGE_SCRATCH=0`: `stage_lists` makes its two scratch vectors anew per call, as V1.3 (a9ace474 off; bisect aid).
- `BOGDY_FG_PICTURE_POOL=0`: one set of frame generation pictures, as before V1.4 FINAL. On by default: a small pool (two sets in practice, about 30 MB more card memory at 1440p) so a late title picture still waiting is never overwritten by the next frame (back-in-time judder at a low base frame rate); a late title picture is shown at once and the new frame's pictures are spaced after it (movrren/larped b8337245).

### V1.4 FINAL: ray-tracing preset (F1 > Picture > Ray tracing)

Ray tracing is never removed from the build; the preset changes how much of it runs, at once (When::Now), from the F1 menu or `VICTORY_RT_PRESET=off|lite|full` (the variable wins over the menu). Left at `custom`, each option stays as set (the title's own values by default).

- `off`: the title's `rt_directional_shadows` and `rt_local_shadows` at low, `rt_lod_light_shadows` and `rt_dynamic_shadows` off, `bvh_quality` low; the host refits moving bottom levels every other frame.
- `lite`: as `off` but the sun's ray-traced shadows at medium.
- `full`: the five title fields back to the title's own values; the host refits every frame (as before).
- `BOGDY_RT_REFIT_EVERY=N` (1-8): frames between two refits of one moving bottom level, over the preset (1 = every frame, the title's request). Each structure is refitted on one frame in N, staggered by its address; full builds, top levels and rehydrates always run. A skipped structure stays as last built (valid; a moving object's ray-traced shadow lags by up to N-1 frames). The 5-second `v1.2 counters` line counts the refits left for a later frame.
- Expected effect, from the code (not measured in game): with N=2 the GPU time of bottom-level refits and their copy writes is halved (refits only; builds are unchanged) and the host CPU time recording them drops alike. The title's `rt_*` fields are marked untested in the settings table: what each value saves in the title's own ray-traced shadow passes is not known from the code and must be measured on the same route (GPU busy was about 34 ms per frame with RT on in the V1.4 tests).

- `BOGDY_SLOT_REUSE_ALL=1`: every root slot's descriptor-table list is emptied at a command list's end, used or not, as before V1.4 FINAL. Default: only slots set or built since their last empty are emptied (larp #3072, per-list CPU). The same port skips the per-entry slot-view scan for programs that take no entry as a slot alone (same result, no switch).

### V1.5: card memory (VRAM) and kept-texture churn

- `BOGDY_KEEP_QUAD` (default unset = `drawn`): a quad mask variant made by the prewarm with nothing asking for it is made for its blob only and released, as V1.3; a draw's first ask for one waits up to 4 ms a frame, in its first 4 frames, for a worker to make it from that blob (the default `BOGDY_QUAD_HOLD` with this mode; `BOGDY_QUAD_HOLD=<ms>` or `0` overrides), and it is kept from then on. `BOGDY_KEEP_QUAD=all` brings back V1.4 (every one made is kept: the prewarm's ~16,500, +1.2-1.5 GB of the card at the menu); `BOGDY_KEEP_QUAD=0` V1.3 (no hold: a first draw is drawn whole until a worker makes it).
- `BOGDY_TRIM_SMOOTH=0`: kept mip textures are trimmed as V1.4 (the heaps' free space held at use + reserve - target from 87.5% of the budget, as many dropped in one frame as that takes). Default on: trimming starts when the card's use passes the target (budget less a sixteenth) and stops once it is back at the target less `BOGDY_TRIM_HYST_MB` (256); a frame drops at most `BOGDY_TRIM_FRAME_COUNT` (32) textures and `BOGDY_TRIM_FRAME_MB` (64), none kept fewer than `BOGDY_TRIM_MIN_AGE` (120) frames ago; past the target by half the reserve none of these limits holds (as V1.4).
- `BOGDY_TEX_FREE_EMPTY=0`: empty texture heaps are not given back while trimming. Default on (with `TRIM_SMOOTH`): every 30 frames while trimming, the pools' empty 64 MB heaps (the allocator keeps one a pool) and a heap made ahead are released, so the use can come down.
- Every 5 s the log has a `v1.5 memory (last 5 s):` line: VRAM used / budget / target, the texture heaps and their free space, kept textures (MB), kept textures dropped (count, MB), trims ended by the frame cap or a recently kept texture, empty heaps given back, and the live host pipelines (all, compute, quad mask variants; and those made for their blob and released). Menu VRAM after the prewarm should read ~1.7-2.0 GB with the default `BOGDY_KEEP_QUAD` against ~2.9-3.4 GB with `=all`.
