# Source provenance and credits

## Current original work

The initial `bogdy-performance` library, validation/publication scripts, CI configuration and project-specific documentation were developed for VIctory Bogdy. No precompiled compatibility executable was renamed or included.

The standard GNU GPL version 3 license text is preserved unchanged in `LICENSE`; it is not claimed as original project work. The package declares `GPL-3.0-or-later`.

## Mandatory technical references

These public source repositories were cloned for review on 2026-11-28:

| Repository | Reviewed checkout commit | License declared by that checkout | Integration state |
| --- | --- | --- | --- |
| [DexNom/VIctory](https://github.com/DexNom/VIctory) | `4ad869278a348826516e9c3255ff3fd5a947c7c7` | GPL-3.0-or-later | Source imported under `runtime/`; no binary tables imported |
| [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) | `64d4931b3dd90305134512b805fc98f04119fb6e` | GPL-3.0-or-later | Runtime not yet imported |
| [stellarr-studio/kelvaroq](https://github.com/stellarr-studio/kelvaroq) | `92606ea7f5da5bab74e4eee7f3045b060c7020a8` | GPL-3.0-or-later | Runtime not yet imported |

Credits belong to these projects and their upstream authors for the referenced compatibility, graphics and research work. VIctory Bogdy is independently maintained and does not imply their endorsement.

## Runtime import and Bogdy modifications

195 tracked text source/manifests/license files were imported from the pinned DexNom checkout: `crates/`, `apps/`, `xtask/`, synthetic fixtures and workspace configuration. Credit also belongs to VIctory's original upstream authors, including the Marvisak/VIctory project. No precompiled runtime, game file or binary format table was imported. Existing source notices are preserved.

Bogdy changes: Windows binary target/CLI branding `victory-amd`; integration of the original `bogdy-performance` library through the `frame-stats` command; external runtime loading of BCPack tables instead of embedding them; inactive/unverified store entitlement responses instead of an automatic ownership assertion; explicit external-data test annotations; a generic synthetic path comment sanitized without changing behavior; source formatting; build/path-remapping, launcher and release tooling.

The asset-policy helper additionally uses canonicalized source-tree markers at runtime instead of embedding the developer's workspace path. The original compiled-path helper is retained only for tests; all four policy regression cases passed.

The format tests that need undistributed tables are explicitly ignored by default, rather than reported as executed. No third-party author is removed or replaced by the Bogdy name. [Dependency license texts](THIRD_PARTY_NOTICES.md) cover the 85 resolved registry packages inventoried for this build.

Before importing a component, record its repository, exact commit, original path, notices, applicable license and any local modifications. Review provenance of data tables and SDK assets separately; a source repository's license must not be treated as proof that unrelated proprietary files are redistributable.

Official technical sources consulted include [AMD GPUOpen](https://gpuopen.com/), [AMD FSR SDK](https://gpuopen.com/amd-fsr-sdk/), [Microsoft Direct3D 12](https://learn.microsoft.com/windows/win32/direct3d12/direct3d-12-graphics) and [Rust](https://doc.rust-lang.org/). No SDK integration is claimed by listing these sources.

## V2.1 ports and credits

The engine source of V2.1 is on the [`engine/v1`](https://github.com/ByBogdy/victory-bogdy/tree/engine/v1) branch; its `docs/PROVENANCE.md` has one line per ported change (upstream, commit, switch) and its `NOTICE.md` lists the files shipped in the ZIP with their licences. Every port keeps its upstream authorship and licence (GPL-3.0 unless stated).

| Upstream | What V2.1 took |
| --- | --- |
| larp (larpcity/larp, "CNF" in the community) | #1642 pipeline drop per frame, #3330, #4169 packed slice copy, #4371 dstorage panic isolation, #4448 mip lock split, #5409 fill batch, #4620 heap retry, #5464 and #2004 ray-tracing checks, #5617 frame generation fallback, #4335, #5502, #5693 alias tiles (NVIDIA only, off by default), #5603 NVIDIA-only shader replacement set (off by default). Most are off by default or gated by vendor; see the engine provenance for each switch. |
| framepace (ByBogdy/victory-bogdy PRs) | #152 fixes (DLSS reactive mask is NVIDIA only, off by default), #153 submission package, #154, #155 and #157 shader translator improvements (AMD only), #156. Authorship kept in the commits. |
| vodka (skuza-oss/vodka) | CPU ports (queues, memoised spans, blob queue bound), credited per change. |
| DropItLikeItsHot ("DILIH") | AVX2 texture unpacking (`dilih-formats`) through larp. |
| Darner (tyr0nsur/Darner), jaxe | Ideas and ports credited per change in the engine provenance. |
| libdeflate 1.27 (Eric Biggers, Google LLC) | MIT; sources in `third-party/libdeflate-1.27`, used only with `BOGDY_LIBDEFLATE=1`. |

Files shipped beside the executable, each unmodified from its maker: AMD FidelityFX SDK 2.4.0 signed DLLs (MIT), Microsoft DirectX Agility SDK 1.620.2 `D3D12Core.dll` (redistributable under its licence), SDL3 3.4.22 (zlib) and the Microsoft Visual C++ runtime DLLs (app-local redistribution). NVIDIA DLSS files are never redistributed. The corresponding source of every release is in this repository, as the GPL requires.
