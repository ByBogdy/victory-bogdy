# Gameplay audit 006 — beta.4 and startup guidance

Exact released source `a245251ca9823c50ac927db208227cd18181e339`, executable SHA-256 `5523750540c5f63da826407085163b51e958993eb2d536c060b605a4af885986`. Series S / portable / FSR quality / texture room 80 / target reserve 3072 MiB / profile recording / generation ready but OFF / direct-file logging. The operator reports substantially better performance, around constant 20 FPS, with textures loading late, and then closes the game normally.

The observed process ran about 4m41s, exit 0. This is a successful short-session closure, not a prolonged-stability result or proof against the earlier roughly 12m50s crash. Continue/reload and independent visual correctness remain unverified.

## One-minute capture

51 process samples span 59.579 seconds. Eleven raw base-FPS interval summaries include two sparse two-draw transitions at 151.5 and 199.3 FPS, excluded explicitly from world-performance claims. The remaining nine intervals range 15.3–25.5 FPS, median 20.9, with 1051–5205 draws/frame. The workload varied; this is not a matched beta.3 comparison, sustained-FPS guarantee or per-frame percentile distribution. Missing host pipelines and omitted indirect passes remain, so complete rendering is not established.

57 one-second descriptor summaries within the window have medians of 19.38 ms synchronization, 9.82 making views, 3.80 reading/comparing, 3.21 asking and 1.55 waiting. These include transitions and overlap other preparation metrics; do not add them as independent frame costs. Process CPU median is 78.08% of machine capacity, resident set roughly 20625–21711 MiB. Generation counters total zero ON / 2245 OFF / zero prepare failures in their recorded windows, without inferring physical display throughput. No ERROR or device-removal line was observed in the inspected runtime log.

## Delayed textures: two distinct findings

Near closure the queue reports 8471 slots, 5175 due, oldest pending 36 frames, 218 waiting for memory, 25 partial and 1240 whole awaiting recheck. Its weighted memory test still reports room: 10726 MiB against the 11336-MiB line, with 2753 MiB free inside texture blocks. In the final five-second window, 164 of 166 texture passes stop at their time limit and zero at their byte limit. No slots are held back for lack of room. This supports investigating work/ordering under the time budget; it does not justify a blind VRAM increase. Remapped-range drops remain zero.

Separately, the runtime records that the external BCPack format tables are not configured. The same parser test fails without the required file. Textures needing BCPack cannot decode under that condition; this is distinct from a late but successful queue upload. An external file already present in the private reference checkout was located and passed four explicitly requested tests: table parsing, every entropy bucket versus a reference scan, payload steps versus the reference decoder and BC7 dictionary index consistency. These external-data tests are separate from hosted CI's format omissions. The file is not included in public source/releases and no data-license grant is inferred. A new comparison with configured tables is needed before tuning quality/performance around this incomplete baseline. Do not attribute every missing/late texture to one cause or claim a new gameplay result from decoder tests.

## EXE opens and closes

Other testers report opening only the standalone EXE and seeing it close. Invoking the exact beta.4 binary with no arguments reproduces help output and exit code 2. This is expected command-line usage behavior, not evidence that every tester has the same GPU/CPU failure. Use the complete ZIP and `PLAY_AMD_FSR.cmd`; the EXE, manifest and helper scripts stay together, while the complete game remains in its original directory. The guide covers PowerShell 7, the AMD SDK and external BCPack tables. Other errors still require their actual message and system specification.

[Español: cinco pasos y carpetas](../QUICK_START.es.md) · [English: five steps and folders](../QUICK_START.en.md). A more visible direct-EXE startup guide is planned for a later build; the current binary and hashes are unchanged. Roughly 20 FPS is one operator report; neither 30 real FPS nor complete HD rendering is verified.
