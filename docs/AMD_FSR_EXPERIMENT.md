# AMD PC FSR and portable performance experiment

Date: 2026-11-28. Experimental source; gameplay performance and interpolation correctness must be measured separately from SDK initialization.

## Findings from the latest runs

Two hash-identified runs of application 610da42 with the isolated texture no-wait switch still stalled. The final world-transition summaries were 1.4 FPS / 733.5 ms and 1.2 FPS / 811.4 ms, with 691 and 595 draws respectively. Their texture-refresh aggregates reported zero waiting for title-memory remapping. This removed the measured lock wait but did not establish a usable gameplay result. Copy/preparation work and missing draws remain. These changing workloads are not a matched benchmark.

The inherited NVIDIA bridge deliberately refuses FSR frame generation without DLSS because its guest-upscaler path had failed. Simply removing that guard is not an AMD integration. This experiment adds a signed PC FidelityFX upscaler on the ordered host-list path, replacing the guest upscale dispatch and retaining depth/motion inputs only after a successful SDK dispatch.

## Implementation and limits

- The next comparison iteration adds `-NoConsole`, `-FrameGenerationStartOff`, explicit `-TextureRoomPercent 80`, `-RecordingMode direct` and `-AllowTearing`; see [beta.2 instructions](releases/v0.2.0-beta.2.md). Baseline recording/presentation settings remain available; the direct/tearing paths are separate experiments with unverified gameplay benefit.
- Generation callback telemetry distinguishes accepted/failed SDK command recording, requested outputs and resets. Visible FSR rates remain base FPS; physical generated/display rate is unmeasured. The nominal multiplied labels described in historical audit 003 belong to beta.1.
- Default baseline behavior and the original executable/launchers remain available.
- `--performance-profile portable` opts into the pinned NVIDIA launcher's portable copy/submission/texture settings, including joined submissions/copies, GPU-side steps, prelude uploads, nonblocking refresh and a 16 ms staging budget without catch-up. No proprietary mod, DLSS provider, or shader-hash pass omission is enabled. This is a profile experiment, not proof of an individual setting's benefit.
- `run --fsr-upscale --fidelityfx-dir SDK` selects PC FSR without interpolation; `--fsr-framegen` additionally requests 2x interpolation. Quality, balanced and performance ratios are selectable with `--fsr-quality`.
- The PC upscaler uses tracked host textures, alias/upload/depth handling and the actual jitter, motion scale, exposure and camera parameters. The ABI and resource extents are checked. Context calls are serialized. Replaced contexts remain alive until submitted work has drained at title context destruction.
- The analytical FSR 3 generator/swapchain is selected explicitly on AMD. The ML frame-generation provider needs verified world-space camera inputs; it is not enabled with a fabricated pose.
- Startup rejects unavailable requested providers before title execution. A failed deferred SDK dispatch is a logged runtime failure, not a claim that interpolation succeeded.
- The SDK comes from AMD FidelityFX SDK v2.4.0, official commit `7539ae8b6568ad29ed78a753404351daf3b5cca7`. The installer verifies pinned DLL identities and AMD Authenticode signatures, saves AMD's license and a private SHA-256 inventory, and changes no drivers or global Windows settings. SDK DLLs are not included in source or release packages.

## Use

Run `scripts/INSTALL_AMD_FSR.ps1` once, or supply an existing matching signed SDK folder. It downloads the loader, PC upscaler and frame-generation DLL from AMD's pinned official repository. Read its saved license.

The source launcher supports:

```powershell
./scripts/PLAY_AMD.ps1 -Executable $runtimeExe -GameDirectory $gameFolder -Console series-s -PerformanceProfile portable -FsrFrameGeneration -FsrQuality quality -SkipPreparation
```

`-FsrUpscale` runs without generation, but that convenience profile requests texture budget 90 versus 80 with `-FsrFrameGeneration`; it is not an isolated generation comparison. For that comparison, keep generation available at startup and switch it off/on through F1 in the same session, holding executable path, budget, cache, scene/output and quality fixed. Use sufficiently long arms. `-FidelityFxDirectory` selects another SDK directory. Launch JSON records requests; runtime provider/swapchain/prepare counters determine actual activation. Do not call requested 2x interpolation doubled measured FPS.

`victory-amd fsr-check --fidelityfx-dir SDK` probes the signed libraries and an upscaler context without loading title code or generating frames. The first development probe created provider 4.1.2 on the Radeon host and loaded the frame-generation DLLs, exit 0. The second probe selected analytical generator 3.1.6 and swapchain 3.1.7, also exit 0. Required validation passed 71 selected Rust tests and seven launcher cases, with nine explicit omissions. Rendering quality, successful interpolation and a gameplay FPS increase remain unverified.

## Reference survey and attribution

Follow-up on 2026-11-28: [audit 003](reports/GAMEPLAY_AUDIT_003.md) records operator-reported gameplay at 15–16 FPS, captured base intervals at 13.0–15.2 FPS, actual PC upscale recording and generation-enabled presents. The inherited FSR displayed multiplier is nominal; generated throughput and visual correctness remain unverified. NVIDIA advanced one commit beyond the preceding survey to `63b902f`; the other six checked reference/SDK heads were unchanged. Its memory controls remain review candidates, with no new runtime defaults imported.

A GitHub metadata search found 35 Rust VIctory-related candidates; this is broad discovery, not an exhaustive review of every fork. Focused source/profile inspection covered the following relevant paths. Repository README FPS claims are not local benchmark evidence.

| Reference | Pinned basis / reviewed material | Result for this experiment |
| --- | --- | --- |
| [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) | `64d4931b3dd90305134512b805fc98f04119fb6e`, portable launcher and existing FSR bridge; newer main history also surveyed | Reuse existing ordered host submission/temporal-input bridge and reviewed portable profile; preserve attribution |
| [DexNom/VIctory](https://github.com/DexNom/VIctory) | `4ad869278a348826516e9c3255ff3fd5a947c7c7`, HLE PC FidelityFX layouts, context/query and bounds handling | PC upscaler API/layout and lifetime reference; no whole-backend transplant |
| [eikkapine/victory-amd](https://github.com/eikkapine/victory-amd) | `def438032d5ca49969d8f6fbac5c89ddc4080104`, fidelityfx.rs, framegen.rs and camera.rs | Explicit analytical-provider selection adapted; its ML camera path and alternate queue implementation are not imported |
| [MrSkelee/VIctory-MrSkele-AMD](https://github.com/MrSkelee/VIctory-MrSkele-AMD) | `edb370c34de799b7412c7dcc341a1e4737e2fbc0`, GPU/HLE ffx modules and README | Confirms a separate PC-FidelityFX integration route; incompatible renderer module not transplanted |
| [Victory-Grimkaaah](https://github.com/Grimkaaah/Victory-Grimkaaah) | `7dbe79318f5a3f624b917f1d6ab59b78a13250f8`, performance README | Copy-ahead, fill-forward, reaper and texture-readback ideas queued for measured review; not imported |
| [AMD Megafork](https://github.com/rorodev6/victory-megafork-amd) | `8e0002e38bec1120ed758741d84fe0648fb386cc`, README/integration queue | Provenance and recovery candidates surveyed; not imported |

The attempted public Belobug and AvatarManz repository lookups returned 404. Their code was not reconstructed from unofficial binary archives. Existing references and credits remain preserved. Reused source declares GPL-3.0; SDK libraries have their separate AMD license. Official API reference: [AMD FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX).
