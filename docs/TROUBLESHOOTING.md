# Common errors and fixes

[Español](TROUBLESHOOTING.es.md)

Known faults of the betas, with what to do about each. "Known" does not mean fixed.

## Starting the game

| What you see | Why | What to do |
| --- | --- | --- |
| `PLAY_AMD.ps1` is not digitally signed | You have the source code (**Code → Download ZIP**, folder `victory-bogdy-main`), which has no `victory-amd.exe`. | Use the launcher or the ZIP from Releases. If the release ZIP shows it: right-click the ZIP → Properties → Unblock, then extract it again. Do not change Windows' execution policy. |
| The program prints help and closes | `victory-amd.exe` was opened directly. | Start from the launcher or a `.cmd` file of the complete ZIP. |
| PowerShell 7 is required | PowerShell 7 is missing. | Install it and open a new terminal. |
| Selected runtime does not match its build manifest | Files of two versions are mixed. | Extract the release ZIP into an empty folder and keep `victory-amd.exe` and `build-info.json` together. |
| The required local title executable is missing | The game folder is wrong or the file was renamed. | Choose the right folder and keep the original file name. |
| AMD PC SDK is missing | The SDK step was skipped. | Repeat step 3 of the quick start guide. |
| External format tables are not configured / cannot be read | The BCPack file is missing or its path is wrong. | Check the path in the launcher's Settings or in `VICTORY_BCPACK_TABLES`. This project does not supply that file. |

## Picture and performance

| What you see | Why | What to do |
| --- | --- | --- |
| The first start takes long, or the first scenes stutter | Shaders and pipelines are being prepared. | Let the preparation finish. Do not compare FPS during it. |
| Black screen at the first ray-tracing start | Ray-tracing shaders are compiling. | It can take several minutes. Ray tracing is experimental and uses more VRAM. |
| Moving objects look double | Frame generation with a low real frame rate. | Turn frame generation off in the F1 menu. |
| Thin lines flicker in the cutscene bars | Known picture fault. | Try the `fg-bars` experiment and compare the same scene. |
| Blurred or missing textures | Known limit of the current betas. | Wait some seconds. If it stays, report the place, picture mode and beta. |

## Keyboard and controller

| What you see | Why | What to do |
| --- | --- | --- |
| The controller works, the keyboard does not | Being investigated; the cause is not confirmed. | Press F1 to check that the settings menu is closed: the game gets no keys while it is open. Click the game window. Then report the beta and what you changed. |
| Which keys stand in for the controller? | The keyboard also works as a controller. | WASD left stick, IJKL right stick, Enter A, Backspace B, X and Y, arrows D-pad, Q and E shoulders, Z and C triggers, Esc menu, Tab view. |

## Still failing?

[Open an issue](https://github.com/ByBogdy/victory-bogdy/issues) with the beta, CPU, GPU, driver and the exact error text. Never post raw logs, saves, game files or personal paths.
