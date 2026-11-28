# Installation and updates

## Current package

The repository includes the policy library and an experimental Windows runtime. The application compiles and loader inspection/binding have passed; gameplay is not verified. Download published packages from [Releases](https://github.com/ByBogdy/victory-bogdy/releases), and follow the [runtime build/installation guide](BUILD_GUIDE.md). No game installer or game content is supplied. No game files are required for compilation or unit tests.

## Prerequisites for Windows x64

| Tool | Official source and requirement |
| --- | --- |
| Git | <https://git-scm.com/downloads/win> |
| Rust | <https://rust-lang.org/tools/install/>; pinned toolchain **1.98.1** |
| MSVC and Windows SDK | <https://visualstudio.microsoft.com/visual-cpp-build-tools/>; desktop C++/x64 components |
| PowerShell 7 | <https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows> |

An AMD GPU is not required for the current policy tests: they issue no graphics commands. GitHub CLI is optional, for maintainers who publish source.

## Clone, test and build

Run in a folder you own:

```powershell
git clone https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
rustc --version
cargo test --workspace --locked
cargo build --workspace --release --locked
```

The toolchain file selects Rust in this directory. `Cargo.lock` fixes package resolution; the current library has no external Rust-package dependencies. Release output is under `target/release/` and is a library rather than a playable application. The present suite has **five unit tests** with synthetic inputs. [Verified evidence](TEST_RESULTS.md).

Full validation on a clean committed checkout:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/VALIDATE_SOURCE.ps1
```

`RemoteSigned` is scoped to that PowerShell process; no global execution-policy change is needed. For reviewed uncommitted development work, add `-AllowDirty`. The publisher requires a clean commit.

## Update an existing clone

```powershell
git status --short
git pull --ff-only
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Keep local work before pulling. If Git refuses an update, inspect the difference; do not reset or delete local files. The current version does not alter Windows, game files, saved games or shader caches.

## Automatic publication — maintainers

Publishing needs write access to the destination. Install [official GitHub CLI](https://cli.github.com/), then:

```powershell
gh auth login --hostname github.com --git-protocol https --web --scopes workflow
gh auth setup-git --hostname github.com
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/ENABLE_AUTO_UPDATES.ps1
```

The repository-local post-commit hook runs format, tests, lint, PowerShell parsing and publication guards, then pushes the current branch to its configured GitHub origin. The destination must be named `victory-bogdy`. A failed validation or push keeps the commit locally. GitHub Actions independently checks every push.

Manual retry after fixing a failure:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/PUBLISH_UPDATE.ps1
```

Disable the hook for this clone:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/ENABLE_AUTO_UPDATES.ps1 -Disable
```

Only this clone's Git configuration changes. No Windows service, scheduled task, startup item or automatic binary installer is created. Reference runtimes are not automatically imported. Source validation does not establish gameplay stability or a performance improvement.

Optional Discord notifications use the Actions secret `BOGDY_DISCORD_WEBHOOK`; never commit its value. Successful validation of `main` triggers separate Spanish and English messages. Community: <https://discord.gg/Q2qbVBvW9c>.

## Troubleshooting

| Symptom | Action |
| --- | --- |
| Missing `git`, `rustup` or `cargo` | Complete the official installation and open a new terminal. |
| Missing `link.exe` or SDK libraries | Install/repair Microsoft C++ x64 components and Windows SDK. |
| Format check fails | Run `cargo fmt --all`, review and validate again. |
| Script execution blocked | Use the process-scoped invocation above; preserve Windows security settings. |
| Publisher reports dirty source | Review and commit intended source files; exclude private artifacts. |
| Workflow upload rejected | Refresh the CLI connection's `workflow` scope. |
| Push or CI fails | Inspect and fix the failure; the local commit is retained. |
| Only a library appears after the workspace build | Use `scripts/BUILD_AMD.ps1` for the separate runtime workspace; consult BUILD_GUIDE.md. Gameplay is still unverified. |

Use the issue template with sanitized text and the commit. Do not attach game files, raw system audits, credentials or personal paths.
