# Audit 021 — beta.17 source

Runtime code is the tested `5996c0b`, reformatted with `cargo fmt` (no code change); after it only the start scripts, their tests and documentation change. The release executable is a new build, so its SHA-256 differs from the tested one. Beta.17 is the set `b17-best` as the defaults.

- **Sessions (2026-12-02, test build of `5996c0b`):** beta.16 best-of for reference, 17A defaults twice, `b17-tex`, `b17-light` and `b17-best`; 0 errors, 0 device removals, every exit code 0. The numbers and their limits are in the release notes: no real FPS gain over beta.16 was demonstrated.
- **Cold start:** the first 17A run held about 3 FPS for 27 s on entering; the repeat ran at 9.3 at the same load (beta.16: 8.9). First use of the executable is suspected, not proven.
- **Scripts:** the new defaults are not in the shader cache key. `PREPARE_AMD.ps1` accepts a comma in a switch value (`VICTORY_AMBIENT_SETTLE=250,3`); otherwise every preparation with the defaults would be refused. Ray tracing, beta.16 and ambient sets keep their own values.
- **Provenance (checked 2026-12-02 through the GitHub API):** ReTerryDavis/ReVIctory, ProjectLeonida/mandy and DoubleGhosty/cool_fox were accessible. voidopcode/vilocity, TaynanGT/Vice-Tay and fxceless/victory-fork answer HTTP 451 (DMCA, 2026-12-01). Changes from or after them: `25b1662` (opt-in translator ports), `168bcee`, `fed2c53` and `90ac131`. The maintainer was told and decided to publish the tested build as it is; from the next beta on these sources are excluded.
