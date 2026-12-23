# Standalone client

The version of GW2RPC that runs on its own, written in Rust. See the [main readme](../README.md) for what it does and how to use it.

## Building

You need Windows, [Rust](https://rustup.rs) and [NSIS](https://nsis.sourceforge.io/Download). Run in this folder:

```
./build.ps1
```

This creates the programs, `gw2rpc.zip` and `gw2rpc_installer.exe` in `target\dist`. While developing, `cargo run` is enough. It uses the `config.ini` next to the program in `target\debug`, and creates it if there is none.

```
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests also run on Linux. After a change to the dependencies, run `bash update-licenses.sh`.

## Releasing

GitHub Actions builds and tests every change, installs and starts the result, and attaches it to the run. To publish a release:

1. Set the new version in `Cargo.toml`, for example `3.1.0`, and run `cargo check`, which also updates `Cargo.lock`.
2. Update the bundled `assets/registry.json` from <https://gw2rpc.info/api/v2/registry>.
3. Commit and push, then push a tag with the first two numbers of the version:

   ```
   git tag v3.1
   git push origin v3.1
   ```

4. When the release is available, raise the number in [`site/api/v2/build.json`](https://github.com/n1tr0-5urf3r/gw2rpc-site-rewrite/blob/master/site/api/v2/build.json) of the website. From then on, the client tells everyone about the update. It is a decimal number, so 3.9 has to be followed by 4.0 and not by 3.10.

## Structure

| File | Purpose |
|---|---|
| `src/main.rs`, `src/tray.rs` | Start and end of the program, and the icon in the system tray |
| `src/app.rs` | Watches the game in the background and updates everything |
| `src/windows.rs` | Everything that needs the API of Windows directly |
| `src/game.rs`, `src/gw2api.rs`, `src/registry.rs` | Data from the game, its API and gw2rpc.info |
| `src/presence.rs`, `src/discord.rs` | What is shown on Discord, and the connection to it |
| `src/announcer.rs`, `src/live_map.rs` | Raid announcer and live map, including its privacy rules |
| `src/config.rs`, `src/locale.rs` | `config.ini` and translations |
| `src/bin/launcher.rs` | `Launch_GW2_with_RPC.exe` |
