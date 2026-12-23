# Standalone client

The version of GW2RPC that runs on its own, written in Rust. See the [main readme](../README.md) for what it does and how to use it.

Only the program itself is here: the tray icon, `config.ini` and finding the game. Everything else is in the [core](../core), which the Nexus addon uses as well.

## Building

You need Windows, [Rust](https://rustup.rs) and [NSIS](https://nsis.sourceforge.io/Download). Run in this folder:

```
./build.ps1
```

This creates the programs, `gw2rpc.zip` and `gw2rpc_installer.exe` in `target\dist` of the repository. While developing, `cargo run` is enough. It uses the `config.ini` next to the program in `target\debug`, and creates it if there is none.

```
cargo test -p gw2rpc -p gw2rpc-core
cargo clippy -p gw2rpc -p gw2rpc-core --all-targets -- -D warnings
```

The tests also run on Linux. After a change to the dependencies, run `bash update-licenses.sh`.

## Releasing

GitHub Actions builds and tests every change, installs and starts the result, and attaches it to the run. To publish a release:

1. Set the new version in `Cargo.toml`, for example `3.1.0`, and run `cargo check`, which also updates `Cargo.lock`.
2. Update the bundled `blishhud/GW2RPC.BlishHud/Data/registry.json`, which all versions share, from <https://gw2rpc.info/api/v2/registry>.
3. Commit and push, then push a tag with the same version:

   ```
   git tag v3.1.0
   git push origin v3.1.0
   ```

4. When the release is available, set the new version in [`site/api/v2/build.json`](https://github.com/n1tr0-5urf3r/gw2rpc-site-rewrite/blob/master/site/api/v2/build.json) of the website. From then on, the client tells everyone about the update:

   ```json
   {"build": 3.0, "version": "3.1.0"}
   ```

   The client reads `version`. Version 2.55 and older only read `build`, which has to be a number above 2.55 for them, so it can stay the same after 3.0.0.

The versions follow [semantic versioning](https://semver.org).

## Structure

| File | Purpose |
|---|---|
| `src/main.rs`, `src/tray.rs` | Start and end of the program, and the icon in the system tray |
| `src/app.rs` | Watches the game in the background and updates everything |
| `src/windows.rs` | Everything that needs the API of Windows directly |
| `src/config.rs` | `config.ini` |
| `src/logging.rs` | `gw2rpc.log` |
| `src/version.rs` | Compares versions to find updates |
| `src/bin/launcher.rs` | `Launch_GW2_with_RPC.exe` |
