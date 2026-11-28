# VIctory Bogdy development rules

These instructions preserve the maintainer's requirements across sessions.

Power-loss continuity: checkpoint about every 3 minutes of active work in the existing project status documents and focused local commits. Label unfinished work and intentional pre-fix regression failures accurately; publish only reviewed passing source/application checkpoints. This supersedes the earlier 5–10 minute cadence. Keep private data outside public history and do not promise work or memory after power loss.

Conditional future Discord Rich Presence: official desktop support is verified. When a valid public application ID and original VI/Bogdy artwork are configured and desktop Discord is available, use application identity `GTA 6 BY BOGDY` and activity text `JUGANDO EN PC - GTA 6 BY BOGDY`, with the project logo. Discord controls the localized Playing header. Published beta.5 has no presence integration; record the exact new artifact that includes it before claiming availability. Keep it optional, bounded/nonblocking, off the render thread, harmless when Discord is absent, and scoped to the actual title session (not preparation/inspection); clear at session end. No account/bot token or client secret is needed for the requested local presence. Verify actual visibility before announcing it shipped. Public application ID 1576336210010312704 and uploaded Rich Presence asset key logo are configured. Beta.6 source includes the optional local helper; real handshake and isolated tests pass. Verify actual title acknowledgement and profile/artwork visibility separately.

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
