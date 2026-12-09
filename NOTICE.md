# Notice and credits

VIctory Bogdy beta23 and later are built on the work of other people, under
the GNU General Public License, version 3 or later (see `LICENSE`).

## Upstream projects

- **larp**, by gamingwithhomie and its contributors:
  <https://github.com/gamingwithhomie/larp> (GPL-3.0-or-later).
  The runtime of VIctory Bogdy beta23 starts from larp's `amd-test` branch
  at commit `f0d4e50` (v1.1.0-amd). Its crates, files and settings were
  renamed to `bogdy`. The original `LARP_*` environment switches are still
  accepted.
- **VIctory**, by Marvisak and its contributors:
  <https://github.com/Marvisak/VIctory> (GPL-3.0-or-later), which larp
  itself modifies.
- **larp-amd**, by iceboerg00 and its contributors:
  <https://github.com/iceboerg00/larp-amd> (GPL-3.0-or-later): AMD fixes.
- **foxhound**, by Texbirds (readmet3xt-lab/foxhound), through
  RicerBoy/DropItLikeItsHot (GPL-3.0): the AVX2 texture unpacking of V1.3.
  `docs/PROVENANCE.md` lists each ported change.

## Changes in VIctory Bogdy

VIctory Bogdy adds its own layer on top: the F1 settings menu and its
palette, the window title and icon, the launcher integration, its AMD
build profile and tuning, and the improvements carried over from VIctory
Bogdy betas 9 to 22. The git history of this repository records each
change and its date.

The full source of every published build is available in this repository,
as the GPL requires.

## Third-party files shipped with the package

- `SDL3.dll`: Simple DirectMedia Layer 3, zlib license,
  <https://github.com/libsdl-org/SDL>.
- AMD FidelityFX (FSR) and NVIDIA DLSS runtime files, under their vendors'
  own licenses.
- Microsoft Visual C++ runtime files, under Microsoft's redistribution
  terms.

## Third-party code in the source

- mimalloc, Copyright (c) Microsoft Corporation, Daan Leijen, MIT license,
  <https://github.com/microsoft/mimalloc>: built into the program as its own
  code's heap since V1.2, through the `mimalloc` Rust crate (MIT).
- AMD Radeon Anti-Lag 2 SDK (`ffx_antilag2_dx12.h`), Copyright (c) 2024
  Advanced Micro Devices, Inc., MIT license,
  <https://github.com/GPUOpen-LibrariesAndSDKs/AntiLag2-SDK>: its interface
  id, structures and calls are rewritten in Rust in the GPU crate's
  `antilag.rs`. No AMD library is shipped for it; the driver's own
  `amdxc64.dll` provides it.
- Intel XeSS frame generation 1.3.1 (XeSS SDK 3.0.2): `libxess_fg.dll` and `libxell.dll`, Copyright (C) 2025 Intel
  Corporation, shipped unmodified in the package's `xess` folder under the Intel Simplified Software License
  (`xess\LICENSE.txt`; third-party notices in `xess	hird-party-programs.txt`),
  <https://github.com/intel/xess>. Loaded only when Intel XeSS is chosen as the frame generator.
