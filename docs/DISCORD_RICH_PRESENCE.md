# Optional Discord Rich Presence

Starting with the beta.6 source candidate, actual title execution starts an optional local presence helper. Every player uses the same public application ID `1576336210010312704`; no bot, login, account token or client secret is requested. Discord desktop must be open under the same Windows user. PowerShell 7 is already required by the launchers. If it or Discord is unavailable, the title continues.

Requested activity: Playing, details `JUGANDO EN PC - GTA 6 BY BOGDY`, state `AMD - Beta experimental`, original artwork asset key `logo`. The application name and uploaded artwork are configured by the maintainer in Discord's developer portal. The player does not need to create an application or configure the ID. Discord controls the localized Playing header, activity visibility and each user's privacy settings. The port does not force sharing.

Presence starts only after the title's main thread is launched. Inspection, import binding without execution, shader/pipeline preparation and SDK checks do not publish activity. The helper watches the title process and clears its activity at exit/disconnect, including abrupt termination. It does not participate in rendering or wait for Discord on the render thread. `run --no-discord-presence` explicitly disables the feature; direct executable launches also respect process-only `VICTORY_DISCORD_PRESENCE=0`. From beta.7, `scripts/PLAY_AMD.ps1 -NoDiscordPresence` turns it off for one launch, and the launcher keeps a `VICTORY_DISCORD_PRESENCE=0` the player has set (beta.6 launchers cleared it). The helper starts PowerShell 7 by its absolute path on PATH, never a `pwsh` lying beside the runtime or in the current folder.

Desactivar (ES): añade `-NoDiscordPresence` a la línea de `PLAY_AMD.ps1` de tu lanzador, o define `VICTORY_DISCORD_PRESENCE=0` antes de abrirlo.

From beta.18 the activity has two buttons: `PLAY` opens the project's GitHub releases and `DISCORD` its Discord invite. Discord shows them to other users, not on the player's own profile.

If Discord rejects an artwork-bearing request, the helper attempts it without the artwork, then without the buttons. An acknowledged activity request does not independently prove that the image or profile entry is visible. The actual profile appearance must be checked during gameplay; other applications and Discord settings can affect it.

For local diagnosis, `%LOCALAPPDATA%\VIctoryBogdy\presence\status-<runtime-pid>.json` records only bounded aggregate state: application ID, phase, whether a request was acknowledged, whether it requested artwork and timestamp. It never records raw Discord replies, user/account data or credentials. Keep this local file out of public reports. `Ready` proves only the connection handshake. `AcknowledgedEver` proves Discord accepted an activity request in that session. Neither proves displayed artwork or FPS performance.

The embedded helper needs no additional file beside the released EXE. Source tests use isolated synthetic named pipes, covering fragmented input, activity identity/image, rejection fallback, pings, cleanup, unavailable/silent peers, frame bounds and exclusion of private READY data from diagnostics. A real desktop handshake with the configured application passed without publishing an offline/test activity. Actual title/profile verification remains separate.

Official references: [unauthenticated local Rich Presence](https://github.com/discord/discord-api-docs/blob/main/developers/discord-social-sdk/development-guides/setting-rich-presence.mdx), [Discord's original IPC framing/serialization reference](https://github.com/discord/discord-rpc). The implementation is original project code; no Discord SDK/DLL or third-party RPC implementation is redistributed.
