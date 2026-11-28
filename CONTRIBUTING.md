# Contributing

Read the [current status](docs/PROJECT_STATUS.md), [development rules](AGENTS.md) and [asset policies](docs/LEGAL_AND_ASSETS.md) before changing code.

Keep a contribution focused on a concrete problem. Describe the trigger, resulting behavior, affected contracts and actual checks. Do not claim a feature from the presence of a flag or configuration field.

```powershell
cargo fmt --all
cargo test --workspace --locked
cargo clippy --workspace --locked -- -D warnings
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/VALIDATE_SOURCE.ps1 -AllowDirty
```

Record results in `docs/TEST_RESULTS.md` and update the relevant installation, architecture and changelog entries. Significant experiments need matching Spanish and English public summaries in `docs/updates/`. Include failures and limitations. Do not replace an earlier negative result without preserving its context.

Performance contributions need matching scene, configuration, resolution, driver/environment, cache state, capture duration and repeated trials, with exact commits. Separate rendered, generated and presented FPS. Synthetic library tests and loading-screen FPS do not demonstrate open-world performance.

New third-party code requires its source URL, commit, original paths, license/notices and a description of modifications in the provenance record. Contributions must be compatible with the project's GPL-3.0-or-later terms. Do not copy game code or upload proprietary assets.

The automatic publication hook is optional and only useful with write access. Contributors can use normal branches and pull requests without enabling it. Never put credentials or raw private diagnostics in a pull request.

Community: <https://discord.gg/Q2qbVBvW9c>.
