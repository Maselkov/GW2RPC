<p align="center"><img alt="GW2RPC logo" src="https://gw2rpc.info/static/img/logo.png" height="96"></p>

<h1 align="center">Guild Wars 2 RPC</h1>

<p align="center">Show your friends on Discord what you are up to in Guild Wars 2.<br>
Your character, your map, the boss you are fighting: always up to date.</p>

<p align="center">
  <a href="https://github.com/Maselkov/GW2RPC/releases"><b>Download</b></a> ・
  <a href="#installation"><b>Installation</b></a> ・
  <a href="#settings"><b>Settings</b></a> ・
  <a href="https://discord.gg/SSqkNrM"><b>Support</b></a> ・
  <a href="https://gw2rpc.info"><b>Website</b></a> ・
  <a href="https://www.paypal.com/donate/?hosted_button_id=KXMYX49C6MLLN"><b>Donate</b></a>
</p>

<table align="center">
  <tr>
    <td align="center" valign="top"><img width="220" alt="Discord status of a commander fighting Deimos" src="https://gw2rpc.info/static/img/showcases/n1tr0_1.png"></td>
    <td align="center" valign="top"><img width="220" alt="Discord status of a player on a raptor in Grothmar Valley" src="https://gw2rpc.info/static/img/showcases/n1tr0_2.png"></td>
    <td align="center" valign="top"><img width="220" alt="Discord status with a German map name" src="https://gw2rpc.info/static/img/showcases/n1tr0_3.png"></td>
  </tr>
  <tr>
    <td align="center"><b>Bosses</b><br>with a timer for each fight</td>
    <td align="center"><b>Maps and mounts</b><br>with the closest point of interest</td>
    <td align="center"><b>Your language</b><br>including map names</td>
  </tr>
</table>

## Features

**On your Discord status**

- 🧙 **Character:** name, race, profession or elite specialization, and guild tag
- 🗺️ **Map:** with its own artwork, your mount, and how long you have been there
- 📍 **Closest point of interest:** shown when hovering over the map image
- 🐉 **Bosses:** the raid or fractal boss you are fighting, with its own artwork and timer
- 🔷 **Commander tag:** when you are leading a squad
- ⚔️ **Combat:** when you are in a fight
- 🌍 **Region:** NA or EU

**And also**

- 📣 **[Raid announcer](#raid-announcer):** posts to your Discord server when you tag up
- 💬 **Five languages:** English, German, French, Spanish and Portuguese
- 🔒 **You decide what is shared:** guild tag, commander tag, mount and closest point of interest can each be turned off

The guild tag and region need a [Guild Wars 2 API key](https://account.arena.net/applications).

## Which version is for me?

GW2RPC comes in three versions that show the same status. Use only **one of them** at once.

| | Standalone client | Blish HUD module | Nexus addon |
|---|---|---|---|
| **Best if you** | want nothing but the Discord status | already use [Blish HUD](https://blishhud.com) | already use [Nexus](https://raidcore.gg/Nexus), or play on Linux |
| **Runs as** | its own program in the system tray | part of Blish HUD | part of the game |
| **Settings** | `config.ini` | in Blish HUD, applied right away | in Nexus, applied right away |
| **API keys** | `config.ini` | managed by Blish HUD | in the addon's settings |
| **Several games at once** | follows the game you are using | follows the game Blish HUD is attached to | each game has its own |
| **Chat code button** | – | lets friends copy the closest point of interest | same as Blish HUD |

## Installation

All versions need the [Discord desktop app](https://discord.com/download).

### Standalone client

1. Download and run the [installer](https://github.com/Maselkov/GW2RPC/releases/latest/download/gw2rpc_installer.exe). Alternatively, extract `gw2rpc.zip` from the [latest release](https://github.com/Maselkov/GW2RPC/releases/latest).
2. Start `gw2rpc.exe`. It runs in your system tray and has to stay open for your status to work.
3. *Optional:* enter your API key in the `config.ini` in the program's folder.

**Starting it automatically:** `launch_gw2_with_rpc.exe` starts both the game and GW2RPC, so you can use it in place of your normal Guild Wars 2 shortcut. It has to be in `GW2FOLDER\addons\gw2rpc`. You can also add a shortcut to `gw2rpc.exe` to your autorun, so that it starts with Windows.

**Updating:** run the new installer, or replace the files with those from the new `gw2rpc.zip`. To get the newest configuration file, delete your old one. It is created again at the next start.

### Blish HUD module

You need Blish HUD 1.2.0 or newer.

1. Download `GW2RPC.BlishHud.bhm` from the [module releases](https://github.com/Maselkov/GW2RPC/releases?q=blishhud).
2. Move it to `Documents\Guild Wars 2\addons\blishhud\modules`. Do not unzip it.
3. Restart Blish HUD, open **Manage Modules** in its settings and select **GW2RPC - Discord Rich Presence**.
4. *Optional:* allow the `account` and `characters` permissions to show your guild tag and region. This also needs an API key, which you add in Blish HUD's settings.
5. Click **Enable**. Your status appears on Discord within a few seconds.

> [!IMPORTANT]
> Close the standalone client and disable the older *Discord Rich Presence* module. Otherwise they compete for your Discord status.

**Updating:** replace the `.bhm` file with the new one and restart Blish HUD.

### Nexus addon

You need [Nexus](https://raidcore.gg/Nexus). The addon is new, so please [tell us](#questions) about any problems.

1. Download `gw2rpc_nexus.dll` from the [addon releases](https://github.com/Maselkov/GW2RPC-Nexus/releases/latest).
2. Move it to the `addons` folder inside your Guild Wars 2 folder.
3. In the game, open Nexus and load **GW2RPC**. Your status appears on Discord within a few seconds.
4. *Optional:* open the addon's options and enter an API key with the `account` and `characters` permissions to show your guild tag and region.

> [!IMPORTANT]
> Only one addon or program can show your Discord status. If you use Discordant for its voice overlay, turn off its Rich Presence. Also turn off GW2WvWPresence or any other addon that shows a status.

**Updating:** Nexus updates the addon by itself.

The settings are stored in `addons\GW2RPC\settings.json`. This file contains your API key and webhook URLs, so do not share it.

#### Linux

The same `.dll` works with Proton and Wine, but Discord cannot be reached from there directly. [rpc-bridge](https://github.com/enderice2/rpc-bridge) connects the two:

- **GE-Proton 11-1 or newer, or a recent Proton-CachyOS:** the bridge is built in. Add `PROTON_DISCORD_BRIDGE=1` to the launch options of the game.
- **Anything else:** install the bridge as described on its page.

In Steam, the launch options could look like this. The second part is for Nexus itself, and recent versions of Proton often work without it.

```
PROTON_DISCORD_BRIDGE=1 WINEDLLOVERRIDES="d3d11=n,b" %command%
```

If you use the Flatpak version of Steam or Lutris, it also needs access to Discord's socket. See the page of rpc-bridge.

The addon's options show whether it is connected to Discord.

## Settings

All versions share these options. In the standalone client they are in `config.ini`, in Blish HUD on the module's page, and in Nexus in the addon's options, with the same names as in Blish HUD.

| Blish HUD | Default | `config.ini` | What it does |
|---|:---:|---|---|
| **Presence** | | **`[Settings]`** | |
| Language | Same as Blish HUD (Nexus: English) | `Lang` | The language of your status |
| Show guild tag | On | `DisplayGuildTag` | Needs an API key |
| Show commander tag | On | `HideCommanderTag` ¹ | Shows that you are leading a squad |
| Show mount | On | `HideMounts` ¹ | Shows which mount you are riding |
| **Points of interest** | | **`[PointsOfInterest]`** | |
| Show closest point of interest | On | `DisableCompletely` ¹ | Shows roughly where you are on the map |
| Also show it in WvW | On | `DisableInWvW` ¹ | Turn off to keep your position in WvW private. The map is still shown. |
| Show chat code button | On | `HidePoiButton` ¹ ² | Lets others copy the chat code |
| **Raid announcer** | | **`[Webhooks]`** | |
| Announce when I tag up | On | `AnnounceRaid` | Does nothing until you add a webhook |
| Also announce in WvW | On | `DisableInWvW` ¹ | Turn off to only announce outside of WvW |
| Discord webhook URLs | Empty | `WebHook` | Separate several URLs with commas |

¹ Works the other way round in `config.ini`: `True` turns the feature off.<br>
² Currently has no effect in the standalone client, which does not show the button.

The Nexus addon has two more:

| Nexus | Default | What it does |
|---|:---:|---|
| Show my status on Discord | On | Turn off to hide your status. The raid announcer keeps working. |
| Show party or squad size | On | Shows how many players are in your group, such as "3 of 5". Needs the Nexus addon [RealTime API](https://raidcore.gg/gw2/addons/rtapi). |

If you switch to the module, your `config.ini` is not imported. `APIKey`, `CloseWithGw2` and `LogLevel` have no counterpart there, because Blish HUD takes care of them.

<details>
<summary><b>Example <code>config.ini</code></b></summary>
<br>

```ini
[API]
APIKey =                        ; ABCDE-FFFF-12345-.... Separate several keys with commas

[Settings]
CloseWithGw2 = False            ; Exit gw2rpc if GW2 exits
DisplayGuildTag = True
HideCommanderTag = False        ; Don't show the active commander tag if True
HideMounts = False              ; Don't show the mount if True
Lang = en                       ; One of en, es, fr, de, pt-br
LogLevel = info                 ; One of debug, info, warning, critical

[PointsOfInterest]
DisableInWvW = False
DisableCompletely = False
HidePoiButton = False           ; Don't show the copy and paste button for the PoI if True

[Webhooks]
WebHook = https://discord.com/api/webhooks/887....b3bfdyCiz7y
AnnounceRaid = True
DisableInWvW = False
```

The comments are only for explanation. Leave them out of your own file.

</details>

## Raid announcer

<img align="right" width="380" alt="Discord message: Nèevo tagged up in Seitung Province" src="https://gw2rpc.info/static/img/announce_example.png">

Let your guild know when you start a squad. Each time you tag up, GW2RPC posts your map, the closest point of interest and the command to join you.

1. Create a [Discord webhook](https://support.discord.com/hc/en-us/articles/228383668-Intro-to-Webhooks) for your channel.
2. Paste its URL into **Discord webhook URLs** in Blish HUD or Nexus, or after `WebHook =` in `config.ini`.

To pause it, turn off **Announce when I tag up** in Blish HUD or Nexus, or right-click the tray icon of the standalone client and click **Announce raids**.

Keep the URL to yourself: anyone who has it can post to your channel.

<br clear="right">

## Questions

**My status does not show up.**
Check that the Discord desktop app is running and that activity sharing is turned on in Discord's settings. After a restart of Discord, it can take about a minute until your status is back. If you use the Nexus addon on Linux, you also need a [bridge](#linux).

**My guild tag is missing.**
Your API key needs the `account` and `characters` permissions, and for the standalone client also `builds`. In Blish HUD, also allow the permissions on the module's page. The tag is that of the guild you represent. After changing guilds, it can take 20 minutes or longer to update.

**A boss is not recognized, or something else is wrong.**
Tell us on our [Discord server](https://discord.gg/SSqkNrM) or [open an issue](https://github.com/Maselkov/GW2RPC/issues). A log file helps us find the cause: `gw2rpc.log` in the standalone client's folder, the newest file in `Documents\Guild Wars 2\addons\blishhud\logs`, or `addons\Nexus\Nexus.log` in your Guild Wars 2 folder.

## Development

The standalone client is written in Python (`gw2rpc`), the Blish HUD module in C# (`blishhud`), the Nexus addon in Rust (`nexus`). They share the same Discord application, the translations in `locales`, and the registry of maps and bosses on gw2rpc.info.

**Standalone client:** see the [build instructions](BUILD.md).

<details>
<summary><b>Blish HUD module: building</b></summary>
<br>

You need the .NET SDK 8 or newer. Run in the `blishhud` folder:

```
dotnet build GW2RPC.BlishHud -c Release
dotnet test GW2RPC.BlishHud.Tests -c Release
```

The module is written to `GW2RPC.BlishHud\bin\Release\net472\GW2RPC.BlishHud.bhm`. You can ignore the warning about a missing `ref` folder. Tests in the category `Live` use the real APIs; skip them with `--filter Category!=Live`.

</details>

<details>
<summary><b>Blish HUD module: releasing</b></summary>
<br>

GitHub Actions builds and tests every change to the module and attaches the `.bhm` to each run. To publish a release:

1. Set the new version in both `GW2RPC.BlishHud.csproj` and `manifest.json`.
2. Update the bundled `Data\registry.json` from <https://gw2rpc.info/api/v2/registry>.
3. Commit and push, then push a tag with the same version:

   ```
   git tag blishhud-v0.1.0
   git push origin blishhud-v0.1.0
   ```

This creates a GitHub release with the `.bhm` and its SHA-256 hash. It is deliberately not marked as "latest", because the installer links here and on gw2rpc.info point to the latest release and must keep leading to the standalone client. Submitting the version to Blish HUD is a separate step.

</details>

<details>
<summary><b>Blish HUD module: project structure</b></summary>
<br>

| Path | Purpose |
|---|---|
| `Gw2RpcModule.cs` | Life cycle, reads the game state once a second |
| `ModuleSettings.cs` | Settings shown in Blish HUD |
| `PresenceUpdater.cs` | Runs one update from game state to Discord |
| `Game`, `Data` | Game state, map geometry and the registry |
| `Presence` | Decides which texts and images to show |
| `Api` | Guild Wars 2 API |
| `Discord` | Discord connection and raid announcer |

</details>

<details>
<summary><b>Nexus addon: building</b></summary>
<br>

You need [Rust](https://rustup.rs) 1.91 or newer. On Windows, run in the `nexus` folder:

```
cargo test
cargo build --release
```

The addon is written to `target\release\gw2rpc_nexus.dll`. The tests also run on other systems. Those that use the real APIs are skipped, unless you run `cargo test -- --ignored`.

You can check the code on Linux with `cargo clippy --target x86_64-pc-windows-gnu` and MinGW. Do not publish a `.dll` built that way, as it needs further files that players do not have.

</details>

<details>
<summary><b>Nexus addon: releasing</b></summary>
<br>

GitHub Actions builds and tests every change to the addon and attaches the `.dll` to each run. To publish a release:

1. Set the new version in `Cargo.toml` and run `cargo check`, which updates `Cargo.lock`.
2. Commit and push, then push a tag with the same version:

   ```
   git tag nexus-v0.1.0
   git push origin nexus-v0.1.0
   ```

This creates the release `v0.1.0` in [GW2RPC-Nexus](https://github.com/Maselkov/GW2RPC-Nexus), a repository that has nothing but the releases of the addon. Nexus looks there for updates. It picks the release with the highest version, which would always be the standalone client in this repository.

The workflow needs the secret `NEXUS_RELEASE_TOKEN` in this repository: a [fine-grained token](https://github.com/settings/personal-access-tokens/new) that has access to only `GW2RPC-Nexus`, with read and write permission for *Contents*. Replace it before it expires.

The addon contains the module's `Data\registry.json` as a fallback. The bindings for Nexus, [nexus-rs](https://github.com/Zerthox/nexus-rs), are pinned to a commit in `Cargo.toml`. A new version of them may be needed when Nexus changes its addon API or ImGui.

</details>

## Credits

By [Maselkov](https://github.com/Maselkov) and N1tR0. Icons by Zebban, website by Penemue. Translations by Seshu (German), TheRaytheone (Spanish), z0n3g (French) and Komashi (Portuguese).

This project is done in our free time by volunteers. If you want to support us, a donation is highly appreciated!

[![Donate with PayPal](https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif)](https://www.paypal.com/cgi-bin/webscr?cmd=_s-xclick&hosted_button_id=UEBHM63V547KN)

Licensed under the [GNU GPL v3](LICENSE). This is a fan project and not affiliated with ArenaNet or Discord.
