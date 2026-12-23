# Shared core

What the [standalone client](../client) and the [Nexus addon](../nexus) have in common: everything between the state of the game and what others see of it. A change here reaches both, so GitHub Actions builds and tests both of them.

| File | Purpose |
|---|---|
| `src/updater.rs` | Runs one update: takes the state of the game and the settings, and brings everything else up to date |
| `src/settings.rs`, `src/localization.rs` | What the user wants to share, and the translations |
| `src/game.rs`, `src/mumble.rs`, `src/api.rs`, `src/registry.rs` | Data from the game, its API and gw2rpc.info |
| `src/presence.rs`, `src/discord.rs` | What is shown on Discord, and the connection to it |
| `src/announcer.rs`, `src/live_map.rs` | Raid announcer and live map, including its privacy rules |
| `src/http.rs`, `src/transport.rs` | Web requests that can be interrupted |

## Rules

- **Never keep the program waiting.** The addon runs inside the game, which freezes or crashes if the addon cannot stop at once. So the core starts no threads, never waits for Discord, and all web requests go through `HttpClient`, which can be shut down.
- **Nothing about the live map without the player's consent.** `share_position` and `share_name` are off by default, and `live_map.rs` has a test for each promise in the [main readme](../README.md#live-map).
- **Never log secrets.** Webhook addresses and API keys do not belong in a log file.

What only one of the two programs needs belongs in its own folder. They tell the core who they are with `Client`.
