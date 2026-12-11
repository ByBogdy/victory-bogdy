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
- `D3D12\D3D12Core.dll` (V2.1 on): Microsoft DirectX Agility SDK 1.620.2,
  unmodified x64 binary from the `Microsoft.Direct3D.D3D12` NuGet package
  (SHA-256 `70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0`),
  <https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2>. The
  package's `distributable files.txt` names it ("You may distribute the
  following files: D3D12Core.dll ..."), and its license
  (`licenses\DirectX-Agility-SDK-LICENSE.txt`) grants: "Distributables. You
  may copy and distribute the object code form of the software listed in the
  distributables file list in the software; and Third Party Distribution. You
  may permit distributors of your applications to copy and distribute any of
  this distributable code you elect to distribute with your applications."
  Its use stays subject to those Microsoft terms; Microsoft does not endorse
  this program.
- `fsr\amd_fidelityfx_loader_dx12.dll`, `fsr\amd_fidelityfx_upscaler_dx12.dll`,
  `fsr\amd_fidelityfx_framegeneration_dx12.dll` (V2.1 on): AMD FidelityFX SDK
  2.4.0 signed binaries (`Kits/FidelityFX/signedbin`), unmodified (SHA-256
  `e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb`,
  `aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace`,
  `e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6`),
  <https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/v2.4.0>.
  The SDK's `Kits/FidelityFX/docs/license.md` lists them under the MIT
  license: "Copyright (C) Advanced Micro Devices, Inc. All rights reserved.
  Permission is hereby granted, free of charge, to any person obtaining a copy
  of this software and associated documentation files (the "Software"), to
  deal in the Software without restriction, including without limitation the
  rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
  sell copies of the Software ... The above copyright notice and this
  permission notice shall be included in all copies or substantial portions
  of the Software." Full text: `licenses\AMD-FidelityFX-SDK-2.4.0-license.md`.
- NVIDIA DLSS runtime files are not shipped: the launcher downloads them from
  NVIDIA, under NVIDIA's own license.
- Microsoft Visual C++ runtime files, under Microsoft's redistribution
  terms (where a package ships them).

## Third-party code in the source

- mimalloc, Copyright (c) Microsoft Corporation, Daan Leijen, MIT license,
  <https://github.com/microsoft/mimalloc>: built into the program as its own
  code's heap since V1.2, through the `mimalloc` Rust crate (MIT).
- libdeflate 1.27, Copyright 2016 Eric Biggers, Copyright 2024 Google LLC, MIT
  license, <https://github.com/ebiggers/libdeflate>: its decompression sources
  in `third-party/libdeflate-1.27` (its `COPYING` beside them) are built into
  the program by the `bogdy-deflate` crate; used only with `BOGDY_LIBDEFLATE=1`.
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
