# Changelog

## Unreleased — 2026-11-28

### Implemented

- Independent VIctory Bogdy source repository and GPL-3.0-or-later license.
- Dependency-free frame-time statistics, CPU-aware resolution policy and comparable-benchmark promotion logic.
- Five passing unit tests, format and lint checks.
- Source/privacy checks and PowerShell parsing before publication.
- Repository-local automatic publication after successful validation; independent GitHub Actions checks.
- Separate Spanish and English Discord notifications with mentions disabled and the webhook stored as an Actions secret.
- English/Spanish installation and update instructions, architecture, provenance, legal/asset policies, contribution templates and continuation rules.
- Public project Discord: <https://discord.gg/Q2qbVBvW9c>.

### Verified limits and resolved setup issues

- GitHub initially rejected workflow upload without `workflow` scope; authorization was corrected and the source push then succeeded.
- Independent validation and both Discord notification requests completed successfully in run `46088958891`.
- No playable runtime, FSR, Frame Generation or gameplay FPS result is claimed.

### Next

- Review and select a reference runtime, preserve its provenance and prepare the first reproducible runtime build and controlled launch test.
