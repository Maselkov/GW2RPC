# Building the standalone client

For the Blish HUD module, see the [readme](README.md#development).

## Releasing

GitHub Actions (`.github/workflows/standalone.yml`) builds the programs and the installer, installs and starts them as a test, and attaches the result to each run. To publish a release:

1. Set `VERSION` in `gw2rpc/gw2rpc.py`, for example to `2.56`.
2. Commit and push, then push a tag with the same version:

   ```
   git tag v2.56
   git push origin v2.56
   ```

This creates a GitHub release with `gw2rpc_installer.exe` and `gw2rpc.zip`, and marks it as the latest, which the download links point to.

3. When the release is available, raise the number in [`site/api/v2/build.json`](https://github.com/n1tr0-5urf3r/gw2rpc-site-rewrite/blob/master/site/api/v2/build.json) of the website. From then on, the client tells everyone about the update.

## Building on your own computer

You need Windows, Python 3.13 and [NSIS](https://nsis.sourceforge.io/Download). Run in PowerShell:

```
./build.ps1
```

This installs the required packages, compiles the translations and creates everything in the folder `dist`.

## Running without building

```
pip install -r requirements.txt
python Tools/i18n/msgfmt.py -o locales/en/LC_MESSAGES/base.mo locales/en/LC_MESSAGES/base.po
python run.py
```

Run it from the root folder of the project. Compile the other languages the same way if you want to use them. The tray icon appears when the program is running. To see more in `gw2rpc.log`, set `LogLevel = debug` in `config.ini`.

To test, run `python -m unittest discover tests`.
