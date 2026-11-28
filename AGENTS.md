# VIctory Bogdy development rules

These instructions preserve the maintainer's requirements across sessions.

Standing user requirement: future playable builds must keep the game window caption exactly `GRAND THEFT AUTO 6 - BY BOGDY`, including updates while rendering, and use the project's original VI/Bogdy icon. Preserve every upstream copyright/license/provenance notice; do not replace historical release binaries. Verify which compiled artifact includes this change before claiming the branding is visible.

Apply this identity to all newly compiled betas/prereleases and their launchers. Recheck upstream heads at experiment boundaries and every15–20 minutes during active work, record exact pins/timestamps, and review/test selected changes. Do not imply continuous unattended monitoring.

1. Read `docs/PROJECT_STATUS.md`, `docs/TEST_RESULTS.md` and the changelog before continuing. Verify the actual Git state and working-tree changes.
2. After every meaningful test or experiment, record its purpose, source commit or working-tree basis, commands, relevant conditions, measured outcome and limitations. Record failures and regressions too.
3. Update installation, architecture and status documentation when verified behavior changes. Add matching public Spanish and English entries under `docs/updates/` for significant results.
4. Save focused local commits and publish reviewed updates after source checks pass. Check the remote commit and CI; a failed push is not a published update. Preserve the tested history.
5. Keep raw audits, registry exports, power plans, game files, converted assets, caches, crash dumps, credentials and machine identifiers outside public Git history. Never publish a webhook value or personal machine paths.
6. Use `https://discord.gg/Q2qbVBvW9c` as the project community link. Notifications must be separate Spanish and English messages, with mentions disabled and sanitized content.
7. Never invent FPS, compatibility, FSR support or release readiness. Library tests are not gameplay benchmarks. Generated frames do not count toward the 30-real-FPS objective.
8. Preserve licenses, notices and pinned provenance of reused code. Review components before integrating or executing them. Do not distribute proprietary material or implement access-protection bypasses.
9. BIOS, voltages, clocks, drivers, global Windows settings and security protections require specific authorization before changes, with backups and a reversal method.
10. Maintain concise, verified continuation state in the existing project status documents. Do not copy transcripts or secrets into memory. End a session with the actual checkpoint and next concrete action.
11. Publish each actual application build to GitHub Releases with its source commit, version, SHA-256, dependencies, test results and known issues. Mark unverified gameplay builds as prereleases. Never present a unit-test executable or library build as the playable application. Keep binaries out of source Git history.

The maintainer environment can require RTK for interactive commands. CI and public end-user scripts must not require RTK.
