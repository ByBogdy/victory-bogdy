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
| `BOGDY_MOUSE_CAMERA` | `direct`, `1`, `native` | unset (right stick) | Opt-in direct 1:1 mouse camera (no stick deadzone/smoothing) ported from Darner; `BOGDY_MOUSE_CAMERA_SENS` sets radians per mouse count (default `0.0015`). |
| `BOGDY_MAP_MOUSE` | `0` to disable | on (mouse & keyboard) | Mouse on the world map: click = waypoint, drag = pan, wheel = zoom, right click = back. |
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
| `BOGDY_DSTORAGE_WORKERS` | `<1..64>` | logical cores | Worker thread count for DirectStorage decompression. |
| `BOGDY_DSTORAGE_STAGING_MB` | `<16..512>` | `32` | DirectStorage staging buffer size in MiB for fast NVMe drives. |
| `BOGDY_NO_ADVISOR` | `0`, `1` | `0` | Silences startup NVIDIA shader heap and XMP/EXPO RAM speed warnings. |
| `BOGDY_D3D12_DEBUG` | `0`, `1` | `0` | Enables the Windows D3D12 debug layer (requires Graphics Tools optional feature). |
