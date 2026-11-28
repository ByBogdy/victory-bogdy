# Validated updates

Local development, GitHub source updates and stable releases are separate states.

1. Commit a focused implementation with its tests and public changelog.
2. Run `scripts/VALIDATE_SOURCE.ps1`. It rejects missing license material, untracked source, forbidden artifacts, credentials and personal machine paths.
3. `scripts/PUBLISH_UPDATE.ps1` validates the clean commit and pushes only the current branch to its configured GitHub repository. It does not create a commit, force-push, tag, install anything or change Windows.
4. GitHub Actions reruns tests on each push. A failed check is not a verified version.
5. Stable-performance promotion needs repeated gameplay captures with the same scene, settings, duration, cache state and measurement method, linked to exact commits. Generated frames must be recorded separately. The `bogdy-performance` gate requires three or more comparable trials, at least 5% median real-FPS improvement and no more than 2% regression in median 1% lows. This is a screening rule, not proof of universal stability or 30 FPS in every scene.

The automated gate never changes the installed version or overwrites saved games. Source validation alone cannot establish that a game works. No unattended scheduled publisher is installed; publication runs during development or when the user invokes the script.

Discord updates are two separate messages (Spanish and English). Only explicitly prepared public text may be sent. Raw logs, audit exports, paths, hardware identifiers, game content and webhook credentials are excluded.
