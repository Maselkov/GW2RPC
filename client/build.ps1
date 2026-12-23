<#
.SYNOPSIS
Builds the standalone client: gw2rpc.exe, the launcher, gw2rpc.zip and gw2rpc_installer.exe.

.DESCRIPTION
Needs Rust (https://rustup.rs) and NSIS (https://nsis.sourceforge.io). Everything ends up in the
folder target\dist of the repository.

.PARAMETER Programs
A folder with programs that were already built. Only packs them.
#>
param([string] $Programs)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$nsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue).Source
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    "$env:ProgramFiles\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS was not found. Install it from https://nsis.sourceforge.io.' }

if (-not $Programs) {
    cargo build --release --locked -p gw2rpc
    if ($LASTEXITCODE -ne 0) { throw 'The programs could not be built.' }
    $Programs = '..\target\release'
}

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$dist = New-Item -ItemType Directory -Force ..\target\dist
$names = 'gw2rpc.exe', 'Launch_GW2_with_RPC.exe', 'config.ini', 'third-party-licenses.txt'
Copy-Item "$Programs\gw2rpc.exe", "$Programs\Launch_GW2_with_RPC.exe", ..\config.ini, third-party-licenses.txt $dist -Force

Compress-Archive -Path ($names | ForEach-Object { "$dist\$_" }) -DestinationPath "$dist\gw2rpc.zip" -Force
& $nsis /V2 /WX "/DFILES=$dist" "/DVERSION=$version" installer.nsi
if ($LASTEXITCODE -ne 0) { throw 'The installer could not be created.' }

Get-ChildItem $dist | Select-Object Name, Length
