# VIctory Bogdy V1 (1.0.0) — AMD, first stable version

GRAND THEFT AUTO 6 - BY BOGDY. A compatibility layer that runs the Xbox
Series version of the game natively on Windows, from files you supply.
Tuned for AMD Radeon and Ryzen.

**This repository contains no game files, code or assets.** You need your
own copy of the game. It is not affiliated with or endorsed by the game's
developer or publisher.

Español: [README.es.md](README.es.md). Credits and licenses:
[NOTICE.md](NOTICE.md).

## What V1 is

V1, the first stable version (developed as beta23), has a new engine base (see NOTICE.md) with the VIctory Bogdy layer
on top:

- Window title and icon, the F1 settings menu in the VIctory Bogdy colours.
- Picture modes in one pick (Series S + AMD FSR, Series S, Series X at
  1080p or native 1440p), FSR version, display mode, 16x anisotropy.
- Gamepad button remaps (Xbox and PlayStation pads; PlayStation pads need
  the shipped `SDL3.dll`), mouse sensitivity and inversion.
- AMD: no device loss in the opening cutscene on RX 9060/9070 (RDNA 4),
  no sampler-in-view-heap crash on Radeon, optional Anti-Lag 2.
- Pipelines: the ~1,000 large ray-tracing resolve programs no longer hold
  the start; `PREPARE_AMD.ps1` builds every pipeline before you play.
- Carried over from VIctory Bogdy betas 9-22: the title sees at most 2 GiB
  of its own memory (sharper textures), the beta22 picture defaults,
  faster BCPack decoding, audio decoded off the title's threads.
- Optional: skip the intro videos (launcher setting, off by default).

## Play

Use the VIctory Bogdy launcher (0.4.0 or later), or run
`scripts\PLAY_AMD.ps1` from the package. Your data and caches are in
`%LOCALAPPDATA%\VIctoryBogdy`.

## Switches

Every change above can be turned off with an environment variable
(`VICTORY_*`, or `BOGDY_*` for the engine's own options; the upstream
engine's switch names are still accepted). See
[docs/environment-variables.md](docs/environment-variables.md).

## Build

```powershell
scripts\BUILD_AMD.ps1 -CpuTarget znver2   # or generic
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md).
