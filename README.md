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
- 📍 **Closest point of interest:** shown when hovering over the map image, with a button that lets friends copy its chat code
- 🐉 **Bosses:** the raid or fractal boss you are fighting, with its own artwork and timer
- 🔷 **Commander tag:** when you are leading a squad
- 👥 **Party or squad size:** such as "3 of 5", in the Nexus addon
- ⚔️ **Combat:** when you are in a fight
- 🌍 **Region:** NA or EU

**And also**

- 📣 **[Raid announcer](#raid-announcer):** posts to your Discord server when you tag up
- 🌐 **[Live map](#live-map):** appear on a map of Tyria with other players, if you choose to
- 💬 **Five languages:** English, German, French, Spanish and Portuguese
- 🔒 **You decide what is shared:** guild tag, commander tag, mount and closest point of interest can each be turned off, and the live map is opt-in

The guild tag and region need a [Guild Wars 2 API key](https://account.arena.net/applications).

## Which version is for me?

GW2RPC comes in three versions that show the same status: a module for [Blish HUD](https://blishhud.com), an addon for [Raidcore Nexus](https://raidcore.gg/Nexus) and a program of its own. Use only **one of them** at once.

| | Blish HUD module | Raidcore Nexus addon | Standalone client |
|---|---|---|---|
| **Best if you** | already use Blish HUD | already use Nexus, or play on Linux | use neither of them |
| **Runs as** | part of Blish HUD | part of the game | its own program in the system tray |
| **Settings** | in Blish HUD, applied right away | in Nexus, applied right away | `config.ini` |
| **API keys** | managed by Blish HUD | in the addon's settings | `config.ini` |
| **Several games at once** | follows the game Blish HUD is attached to | each game has its own | follows the game you are using |
| **Live map** | in the module's settings, with a hotkey to stop | in the addon's options | tray menu or `config.ini` |
| **Party or squad size** | – | with the addon [RealTime API](https://raidcore.gg/gw2/addons/rtapi) | – |
| **Updates** | with one click in Blish HUD | by itself | tells you about them |

## Installation

All versions need the [Discord desktop app](https://discord.com/download).

### Blish HUD module

You need Blish HUD 1.2.0 or newer.

1. In Blish HUD's settings, open **Module Repo**, search for `GW2RPC` and click **Install**.
2. Open **Manage Modules** and select **GW2RPC - Discord Rich Presence**.
3. *Optional:* allow the `account` and `characters` permissions to show your guild tag and region. This also needs an API key, which you add in Blish HUD's settings.
4. Click **Enable Module**. Your status appears on Discord within a few seconds.

> [!IMPORTANT]
> Close the standalone client and disable the older *Discord Rich Presence* module. Otherwise they compete for your Discord status.

You can also look at the module on [blishhud.com](https://blishhud.com/modules/?module=gw2rpc.richpresence).

**Updating:** Blish HUD tells you about new versions. Open **Module Repo** and click **Update**.

**Installing by hand:** download `GW2RPC.BlishHud.bhm` from the [releases](https://github.com/Maselkov/GW2RPC/releases), move it to `Documents\Guild Wars 2\addons\blishhud\modules` without unzipping it, and restart Blish HUD.

### Raidcore Nexus addon

You need [Raidcore Nexus](https://raidcore.gg/Nexus), which loads addons directly into the game. Our addon is new, so please [tell us](#questions) about any problems.

1. In the game, open Nexus and go to **Addons** > **Library**.
2. Click **Install** next to **GW2RPC**. If it is not active yet, click **Load** under **Installed**. Your status appears on Discord within a few seconds.
3. *Optional:* open the addon's options and enter an API key with the `account` and `characters` permissions to show your guild tag and region.

> [!IMPORTANT]
> Only one addon or program can show your Discord status. If you use Discordant for its voice overlay, turn off its Rich Presence. Also turn off GW2WvWPresence or any other addon that shows a status.

You can also look at the addon on [raidcore.gg](https://raidcore.gg/gw2/addons/190).

**Updating:** Nexus updates the addon by itself.

**Installing by hand:** download `gw2rpc_nexus.dll` from the [releases](https://github.com/Maselkov/GW2RPC/releases), move it to the `addons` folder inside your Guild Wars 2 folder and load it in Nexus.

The settings are stored in `addons\GW2RPC\settings.json`. This file contains your API key and webhook URLs, so do not share it.

#### Linux

The same `.dll` works with Proton. Discord cannot be reached from there directly, but the bridge to it is built into **GE-Proton 11-1 or newer** and recent versions of Proton-CachyOS. You can install GE-Proton with [ProtonUp-Qt](https://github.com/DavidoTek/ProtonUp-Qt).

**Lutris:** right-click the game, click **Configure** and turn on **Advanced**.

1. *Runner options:* choose GE-Proton as the Wine version.
2. *System options:* add two environment variables:

   | Key | Value |
   |---|---|
   | `PROTON_DISCORD_BRIDGE` | `1` |
   | `WINEDLLOVERRIDES` | `d3d11=n,b` |

**Steam:** open the properties of the game.

1. *Compatibility:* choose GE-Proton.
2. *Launch options:*

   ```
   PROTON_DISCORD_BRIDGE=1 WINEDLLOVERRIDES="d3d11=n,b" %command%
   ```

The first variable turns on the bridge, the second one lets the game load Nexus. Start Discord before the game.

**Not connected?** The addon's options show whether it has found Discord. If it has not:

- Lutris or Steam from Flatpak needs access to Discord, for example with `flatpak override --user --filesystem=xdg-run/discord-ipc-0 net.lutris.Lutris`.
- Discord from Snap can be out of reach for the bridge. Try the `.deb` from [Discord's website](https://discord.com/download) instead.
- With another version of Wine or Proton, install [rpc-bridge](https://github.com/EnderIce2/rpc-bridge) as described on its page.

### Standalone client

1. Download and run the [installer](https://github.com/Maselkov/GW2RPC/releases/latest/download/gw2rpc_installer.exe). Alternatively, extract `gw2rpc.zip` from the [latest release](https://github.com/Maselkov/GW2RPC/releases/latest).
2. Start `gw2rpc.exe`. It runs in your system tray and has to stay open for your status to work.
3. *Optional:* enter your API key in the `config.ini` in the program's folder.

**Starting it automatically:** `launch_gw2_with_rpc.exe` starts both the game and GW2RPC, so you can use it in place of your normal Guild Wars 2 shortcut. It has to be in `GW2FOLDER\addons\gw2rpc`. You can also add a shortcut to `gw2rpc.exe` to your autorun, so that it starts with Windows.

**Updating:** run the new installer, or replace the files with those from the new `gw2rpc.zip`. To get the newest configuration file, delete your old one. It is created again at the next start.

## Settings

All versions share these options. In the standalone client they are in `config.ini`, in Blish HUD on the module's page, and in Nexus in the addon's options, with the same names as in Blish HUD.

| Blish HUD and Nexus | Default | `config.ini` | What it does |
|---|:---:|---|---|
| **Presence** | | **`[Settings]`** | |
| Language | Same as Blish HUD (Nexus: English) | `Lang` | The language of your status |
| Show guild tag | On | `DisplayGuildTag` | Needs an API key |
| Show commander tag | On | `HideCommanderTag` ¹ | Shows that you are leading a squad |
| Show mount | On | `HideMounts` ¹ | Shows which mount you are riding |
| **Points of interest** | | **`[PointsOfInterest]`** | |
| Show closest point of interest | On | `DisableCompletely` ¹ | Shows roughly where you are on the map |
| Also show it in WvW | On | `DisableInWvW` ¹ | Turn off to keep your position in WvW private. The map is still shown. |
| Show chat code button | On | `HidePoiButton` ¹ | Lets others copy the chat code |
| **Live map** | | **`[LiveMap]`** | |
| Share my in-game position on the live map | **Off** | `SharePosition` | See [Live map](#live-map) |
| Include my character name | **Off** | `ShareName` | Lets everyone search for you there |
| Hotkey to stop sharing | None | – | Only in Blish HUD. Turns off sharing your in-game position, and never turns it on |
| **Raid announcer** | | **`[Webhooks]`** | |
| Announce when I tag up | On | `AnnounceRaid` | Does nothing until you add a webhook |
| Also announce in WvW | On | `DisableInWvW` ¹ | Turn off to only announce outside of WvW |
| Discord webhook URLs | Empty | `WebHook` | Separate several URLs with commas |

¹ Works the other way round in `config.ini`: `True` turns the feature off.

Nexus has two more:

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
LogLevel = info                 ; Use debug to see more in gw2rpc.log

[PointsOfInterest]
DisableInWvW = False
DisableCompletely = False
HidePoiButton = False           ; Don't show the copy and paste button for the PoI if True

[LiveMap]
SharePosition = False           ; Show your in-game position on gw2rpc.info/map if True
ShareName = False               ; Also show your character name there if True

[Webhooks]
WebHook = https://discord.com/api/webhooks/887....b3bfdyCiz7y
AnnounceRaid = True
DisableInWvW = False
```

Restart GW2RPC after changing the file.

</details>

## Raid announcer

<img align="right" width="380" alt="Discord message: Nèevo tagged up in Seitung Province" src="https://gw2rpc.info/static/img/announce_example.png">

Let your guild know when you start a squad. Each time you tag up, GW2RPC posts your map, the closest point of interest and the command to join you.

1. Create a [Discord webhook](https://support.discord.com/hc/en-us/articles/228383668-Intro-to-Webhooks) for your channel.
2. Paste its URL into **Discord webhook URLs** in Blish HUD or Nexus, or after `WebHook =` in `config.ini`.

To pause it, turn off **Announce when I tag up** in Blish HUD or Nexus, or right-click the tray icon of the standalone client and click **Announce raids**.

Keep the URL to yourself: anyone who has it can post to your channel.

<br clear="right">

## Live map

On [gw2rpc.info/map](https://gw2rpc.info/map) you can see where other players are exploring Tyria, and appear there yourself. It is about the position of your character in the game, never about where you really are. **This is off by default. As long as you do not turn it on, GW2RPC sends nothing to the map.**

Turn on **Share my in-game position on the live map** in Blish HUD or Nexus, or click **Share in-game position on gw2rpc.info/map** in the tray menu of the standalone client.

**What others can see then**

- The position of your character in the game, about 30 seconds late and rounded to about 30 metres in the game world
- Your specialization, your mount and whether you are a commander
- Your character name, only if you turn that on as well

**What is never sent**

- Your account name, your guild and your API key
- Anything while you are in WvW, PvP, instances or guild halls

When you turn it off, enter one of these places or close the game, you are removed right away, or after 90 seconds at the latest if the server cannot be reached. Positions are only kept in the server's memory, and never stored. The [source code of the server](https://github.com/n1tr0-5urf3r/gw2rpc-site-rewrite/tree/master/live) is public.

## Questions

**My status does not show up.**
Check that the Discord desktop app is running and that activity sharing is turned on in Discord's settings. After a restart of Discord, it can take about a minute until your status is back. If you use the Nexus addon on Linux, you also need a [bridge](#linux).

**My guild tag is missing.**
Your API key needs the `account` and `characters` permissions. In Blish HUD, also allow the permissions on the module's page. The tag is that of the guild you represent. After changing guilds, it can take 20 minutes or longer to update.

**A boss is not recognized, or something else is wrong.**
Tell us on our [Discord server](https://discord.gg/SSqkNrM) or [open an issue](https://github.com/Maselkov/GW2RPC/issues). A log file helps us find the cause: `gw2rpc.log` in the standalone client's folder, the newest file in `Documents\Guild Wars 2\addons\blishhud\logs`, or `addons\Nexus\Nexus.log` in your Guild Wars 2 folder.

## Development

The standalone client (`client`) and the Nexus addon (`nexus`) are written in Rust and share most of their code (`core`). The Blish HUD module (`blishhud`) is written in C#. All of them use the same Discord application, the translations in `locales` (`base.pot` is the template for a new language), and the registry of maps and bosses on gw2rpc.info.

**Standalone client:** see [its readme](client/README.md).

**Shared Rust core:** see [its readme](core/README.md).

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

This creates a GitHub release with the `.bhm` and its SHA-256 hash. It is deliberately not marked as "latest", because the installer links here and on gw2rpc.info point to the latest release and must keep leading to the standalone client. Submitting the version to Blish HUD is a separate step, and only then do players get the update.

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
| `Live` | Live map, including its privacy rules |

</details>

<details>
<summary><b>Nexus addon: building</b></summary>
<br>

You need [Rust](https://rustup.rs) 1.91 or newer. On Windows, run in the main folder:

```
cargo test -p gw2rpc_nexus -p gw2rpc-core
cargo build --release -p gw2rpc_nexus
```

The addon is written to `target\release\gw2rpc_nexus.dll`. The tests are part of the core and also run on other systems. Those that use the real APIs are skipped, unless you run `cargo test -- --ignored`.

You can check the code on Linux with `cargo clippy --target x86_64-pc-windows-gnu` and MinGW. Do not publish a `.dll` built that way, as it needs further files that players do not have.

</details>

<details>
<summary><b>Nexus addon: releasing</b></summary>
<br>

GitHub Actions builds and tests every change to the addon or the core and attaches the `.dll` to each run. To publish a release:

1. Set the new version in `nexus/Cargo.toml` and run `cargo check`, which updates `Cargo.lock`.
2. Commit and push, then push a tag with the same version:

   ```
   git tag nexus-v0.1.0
   git push origin nexus-v0.1.0
   ```

This creates a GitHub release with the `.dll`, which is not marked as "latest" for the same reason as the module. The same file is copied to [GW2RPC-Nexus](https://github.com/Maselkov/GW2RPC-Nexus) as release `v0.1.0`. That repository has nothing but the releases of the addon, and Nexus looks there for updates and new installations. It picks the release with the highest version, which would always be the standalone client in this repository. Nothing has to be changed on raidcore.gg.

The workflow needs the secret `NEXUS_RELEASE_TOKEN` in this repository: a [fine-grained token](https://github.com/settings/personal-access-tokens/new) that has access to only `GW2RPC-Nexus`, with read and write permission for *Contents*. Replace it before it expires.

The addon contains the module's `Data\registry.json` as a fallback. The bindings for Nexus, [nexus-rs](https://github.com/Zerthox/nexus-rs), are pinned to a commit in `nexus/Cargo.toml`. A new version of them may be needed when Nexus changes its addon API or ImGui.

</details>

## Credits

By [Maselkov](https://github.com/Maselkov) and N1tR0. Icons by Zebban, website by Penemue. Translations by Seshu (German), TheRaytheone (Spanish), z0n3g (French) and Komashi (Portuguese).

This project is done in our free time by volunteers. If you want to support us, a donation is highly appreciated!

[![Donate with PayPal](https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif)](https://www.paypal.com/cgi-bin/webscr?cmd=_s-xclick&hosted_button_id=UEBHM63V547KN)

Licensed under the [GNU GPL v3](LICENSE). This is a fan project and not affiliated with ArenaNet, Discord, Blish HUD or Raidcore.

<sub>© ArenaNet LLC. All rights reserved. NCSOFT, ArenaNet, Guild Wars, Guild Wars 2, GW2, Heart of Thorns, Path of Fire, End of Dragons, Secrets of the Obscure, Janthir Wilds, Visions of Eternity, and all associated logos, designs, and composite marks are trademarks or registered trademarks of NCSOFT Corporation. All other trademarks are the property of their respective owners.</sub>
