# Common errors and fixes

[Español](TROUBLESHOOTING.es.md)

Known faults of V2.1, V2.0, V1 and the betas, with what to do about each. "Known" does not mean fixed.

## Supported graphics cards

V2.1 has an AMD Radeon path, tested in gameplay, and an experimental NVIDIA GeForce path (untested on NVIDIA hardware); the notes below are about AMD cards. The AMD path needs an **AMD Radeon RX 6000 (RDNA 2) or newer** card. RX 7000 (RDNA 3) and RX 9000 (RDNA 4) cards are supported too. On RX 6000 cards the game detects RDNA 2 by itself and applies fixes for it. They are not tested on our PC yet, and they share the in-world crash described below.

**RX 5000 cards (RDNA 1: RX 5500, 5600, 5700) are not supported.** They lack two things the game needs: mesh shaders, which draw part of the world, and D3D12 enhanced barriers. On these cards the game stops at startup with `the host device has no D3D12 enhanced barriers`, or parts of the world are missing. A settings change cannot fix this. Older cards (RX 500, Vega) are not supported either.

## Starting the game

| What you see | Why | What to do |
| --- | --- | --- |
| `PLAY_AMD.ps1` is not digitally signed | You have the source code (**Code → Download ZIP**, folder `victory-bogdy-main`), which has no `victory-amd.exe`. | Use the launcher or the ZIP from Releases. If the release ZIP shows it: right-click the ZIP → Properties → Unblock, then extract it again. Do not change Windows' execution policy. |
| The program prints help and closes | `victory-amd.exe` was opened directly. | Start from the launcher or with `scripts\PLAY_AMD.ps1` from the complete ZIP. |
| PowerShell 7 is required | PowerShell 7 is missing. | Install it and open a new terminal. |
| Selected runtime does not match its build manifest | Files of two versions are mixed. | Extract the release ZIP into an empty folder and keep `victory-amd.exe` and `build-info.json` together. |
| The required local title executable is missing | The game folder is wrong or the file was renamed. | Choose the right folder and keep the original file name. |
| Missing DLLs | An AMD FSR DLL (`fsr\`), `D3D12Core.dll` (`D3D12\`) or `SDL3.dll` is not beside `victory-amd.exe` (the V2.1 ZIP includes them; an antivirus or an incomplete extraction can remove them). | Run `scripts\PLAY_AMD.ps1` again: it downloads the missing file from its maker and checks a pinned SHA-256 (`VICTORY_NO_AUTO_DEPS=1` turns that off). Or extract the complete ZIP again. For V2.0, update to Launcher 1.4.1. |
| AMD PC SDK is missing (older betas) | The SDK step was skipped. | Use V2.1, or repeat that beta's SDK step. |
| The log names missing `libHttpClient.GDK.dll` functions (`HCInitialize`, `HCHttpCallRequestSetUrl`…) and the game exits with `0x80000003` | That library is one of the game's own files and is not in the selected game folder. The public Microsoft GDK does not provide it, and there is no extra dependency package. | Check that the folder is the one with `game_scarlett_master.exe`, that `libHttpClient.GDK.dll` is in it, and that your antivirus has not quarantined it. Restore it from your own copy; do not download it from other sites. |
| External format tables are not configured / cannot be read | The BCPack file is missing or its path is wrong. | Check the path in the launcher's Settings or in `VICTORY_BCPACK_TABLES`. This project does not supply that file. |

## Picture and performance

| What you see | Why | What to do |
| --- | --- | --- |
| The first start takes very long (about 40 minutes on the test PC), or the first scenes stutter | Shaders and pipelines are being prepared. It happens once; later starts are quick. | Let the preparation finish. Do not compare FPS during it. |
| **Known issue:** far-distance vision looks blurry, especially trees, trees appear late, roads at speed can look blurry in patches | Not fixed in V2.1. We investigated streaming, sampler bias, render resolution and detail distances without a fix yet. | Nothing in the settings fixes it (native render costs about 6 FPS and does not remove it). We keep working on it. [Known-issue thread](https://github.com/ByBogdy/victory-bogdy/issues/160). |
| Black screen at the first ray-tracing start | Ray-tracing shaders are compiling. | It can take several minutes. Ray tracing is experimental and uses more VRAM. |
| Moving objects look double | Frame generation with a low real frame rate. | Turn frame generation off in the F1 menu. |
| Thin lines flicker in the cutscene bars | Known picture fault. | Try the `fg-bars` experiment and compare the same scene. |
| Blurred or missing textures | Known limit of the current betas. | Wait some seconds. If it stays, report the place, picture mode and beta. |

## Keyboard and controller

| What you see | Why | What to do |
| --- | --- | --- |
| The controller works, the keyboard does not | Being investigated; the cause is not confirmed. | Press F1 to check that the settings menu is closed: the game gets no keys while it is open. Click the game window. Then report the beta and what you changed. |
| Which keys stand in for the controller? | The keyboard also works as a controller. | WASD left stick, IJKL right stick, Enter A, Backspace B, X and Y, arrows D-pad, Q and E shoulders, Z and C triggers, Esc menu, Tab view. |

## Crashes and exit codes (V1)

When V1 closes on its own, the reason is in the last lines of `%LOCALAPPDATA%\VIctoryBogdy\data\7952987A\crashes.log`. The full logs of each start are in `%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`. Paste the path into the File Explorer address bar to open it.

| What you see | Why | What to do |
| --- | --- | --- |
| Exit code `78`, message "graphics card not supported" | The card has no mesh shaders or enhanced barriers (RDNA 1, for example RX 5000). The engine needs them; lower textures do not help. | Use an RX 6000 (RDNA 2) card or newer. `BOGDY_ALLOW_UNSUPPORTED_GPU=1` skips the check but will probably crash. |
| `device removed` / `device hung` (`0x887A0005` or `0x887A0006`, exit `-2005270523`) | The graphics card stopped responding. Seen on RDNA 4 (RX 9060 XT, RX 9070) and RDNA 2 (RX 6750 XT) cards after 8 to 20 minutes in the world. Other AMD ports report it too, and none has a confirmed fix yet. | Use the newest version: v1.0.1 includes several fixes for this case and is still under test. Update the AMD Adrenalin driver and remove any GPU overclock or undervolt while you test. If it happens again, report it with the last lines of `crashes.log`. |
| Access violation in `amdxc64.dll` (`0xC0000005`, exit `-1073741819`) while shaders are prepared | The AMD shader compiler crashes on some shaders on RX 9060 XT, 9070 and 9070 XT. | **Fixed in V1:** shader translation is corrected, and the broken-glass shader `cad3ecfdcdcf2a7d` is skipped on AMD. If a new driver crashes again, delete `%LOCALAPPDATA%\VIctoryBogdy\bogdy-cache` and report the shader name from the log. `BOGDY_LEAVE_OUT=<16-character hash>` skips a single shader. |
| `WaterTarget: no host copy of the texture; stopping` (`0xC0000409`, exit `-1073740791`) | The game is running on the wrong graphics card (a laptop's integrated GPU), or the card is out of video memory. | Open **Windows Settings → System → Display → Graphics** and set `victory-amd.exe` to **High performance**. On 6 to 8 GB cards, choose the Series S picture mode. From v1.0.1 the log says if the card was lost first, and 6 to 8 GB cards get a smaller texture budget automatically. |
| Stops at startup with `0x80000003` (exit `-2147483645`) | An engine check failed. The address after `.dll+` in `crashes.log` tells you which one. | See the table below. |
| The window turns white and shows **Not responding** while entering the world | Many pipelines are prepared the first time you enter the world. | Wait: it is not frozen. v1.0.1 keeps the loading screen visible. The launcher prepares the pipelines in the background after each download. |

### Crash address in `crashes.log` (`0x80000003`)

The line looks like `unhandled exception 0x80000003 at ...dll+0x3e42541`. Match the `+0x...` part:

| Address | When | Cause | What to do |
| --- | --- | --- | --- |
| `+0x3e42541` | Seconds after the title screen | The game folder is missing `data\ttdb\graphics\ttdb_graphics.ttpf` (34,411,776 bytes). | Restore the file from your complete game copy. |
| `+0x2237178` / `+0x2237320` | Within 1 second of starting | `appdata0.rpf` is missing, renamed or damaged, or `game_scarlett_master.exe` is not in the same folder as the `.rpf` files. | Keep the executable next to `appdata0.rpf` and the other `.rpf` files, then select that folder again in the launcher. |
| `+0x1ce6e13` / `+0x29defb1` | During startup or 1 to 4 minutes into loading | Incomplete or damaged `.rpf` files, even when their size looks right. | Verify or restore your game files. |
| `+0x247af2d` | First frame, after changing the output resolution | The game's interface memory was too small for that resolution. | **Fixed in V1** for the retail game executable. With another executable, go back to the default resolution. From v1.0.1 the log warns about this. |
| `+0x2219650` | Boot screens, Series S picture mode | Series S mode does not support native resolution without upscaling. | Choose an FSR quality below *Native* in F1, or use the Series X picture mode. |
| `+0x2215c35` / `+0x23cf683` | After a freeze of about 30 seconds | The game's own hang check fired while shaders or the disk were busy. | Start again: prepared pipelines are kept, so the next start goes further. |
| `+0x19f4f58` | At startup, mostly RX 9060 XT | The AMD shader cache uses the low memory the game needs. | Delete `%LOCALAPPDATA%\AMD\DxcCache` and start again. |

## Still failing?

[Open an issue](https://github.com/ByBogdy/victory-bogdy/issues) with the version, CPU, GPU, driver version, picture mode and the exact error text. Add the last 10 to 20 lines of `crashes.log`, with your user name removed from any path. Never post saves, game files or full personal paths.
