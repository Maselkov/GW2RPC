# -*- mode: python ; coding: utf-8 -*-
# Builds gw2rpc.exe and Launch_GW2_with_RPC.exe. Run it with build.ps1.

client = Analysis(
    ["run.py"],
    datas=[("locales", "locales"), ("icon.ico", "."), ("RPC.ico", ".")],
    binaries=[("lib/discord_game_sdk.dll", "lib")],
    hiddenimports=["pkg_resources", "infi.systray"],
)
EXE(
    PYZ(client.pure), client.scripts, client.binaries, client.datas,
    name="gw2rpc",
    icon="RPC.ico",
    console=False,
    upx=False,  # Virus scanners tend to distrust packed programs
)

launcher = Analysis(["launch_gw2_with_rpc.py"])
EXE(
    PYZ(launcher.pure), launcher.scripts, launcher.binaries, launcher.datas,
    name="Launch_GW2_with_RPC",
    icon="RPC.ico",
    console=False,
    upx=False,
)
