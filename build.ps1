<#
.SYNOPSIS
Builds the standalone client: gw2rpc.exe, the launcher, gw2rpc.zip and gw2rpc_installer.exe.

.DESCRIPTION
Needs Python 3.11 and NSIS (https://nsis.sourceforge.io). Everything ends up in the folder dist.
#>
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

function Invoke-Checked([string] $Program, [string[]] $Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE." }
}

$nsis = @(
    (Get-Command makensis -ErrorAction SilentlyContinue).Source
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    "$env:ProgramFiles\NSIS\makensis.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS was not found. Install it from https://nsis.sourceforge.io.' }

Write-Host '--- Installing the Python packages'
Invoke-Checked python @('-m', 'pip', 'install', '--quiet', '-r', 'requirements-build.txt')

Write-Host '--- Compiling the translations'
foreach ($file in Get-ChildItem locales -Recurse -Filter base.po) {
    Invoke-Checked python @('Tools/i18n/msgfmt.py', '-o', [IO.Path]::ChangeExtension($file.FullName, 'mo'), $file.FullName)
}

Write-Host '--- Building the programs'
Invoke-Checked python @('-m', 'PyInstaller', '--clean', '--noconfirm', 'gw2rpc.spec')
Copy-Item config.ini dist/config.ini -Force

Write-Host '--- Packing'
$files = 'config.ini', 'gw2rpc.exe', 'Launch_GW2_with_RPC.exe' | ForEach-Object { "dist/$_" }
Compress-Archive -Path $files -DestinationPath dist/gw2rpc.zip -Force
Invoke-Checked $nsis @('/V2', 'dist/installer.nsi')

Get-Item dist/gw2rpc.zip, dist/gw2rpc_installer.exe | Select-Object Name, Length
