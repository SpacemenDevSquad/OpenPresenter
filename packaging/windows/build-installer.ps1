# Builds OpenPresenter-<version>-Windows-Setup.exe in dist\ (ADR-0084):
# both programs, the fonts and the GStreamer they use, in an Inno Setup
# installer.
#
#   pwsh packaging\windows\build-installer.ps1 -Version 1.2.3-beta.1
#
# Needs: the official GStreamer (MSVC x86_64, runtime and development
# installers, all features), pkg-config, Python 3, and Inno Setup 6 (iscc).
param([Parameter(Mandatory = $true)][string]$Version)
$ErrorActionPreference = "Stop"

# The app reports this version (ADR-0093): 1.2.3, or 1.2.3-beta.1 for a
# pre-release (dots between the parts, so beta.10 sorts after beta.9).
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$') {
    throw "`"$Version`" isn't a version like 1.2.3 or 1.2.3-beta.1"
}
$env:OPENPRESENTER_VERSION = $Version

$root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $root
$gst = @("C:\Program Files\gstreamer\1.0\msvc_x86_64", "C:\gstreamer\1.0\msvc_x86_64") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $gst) { throw "GStreamer isn't installed where expected" }

cargo build --release --locked -p operator -p output
if ($LASTEXITCODE -ne 0) { throw "the build failed" }

$dist = Join-Path $root "dist"
$stage = Join-Path $dist "windows"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path "$stage\bin" | Out-Null
Copy-Item "target\release\openpresenter.exe", "target\release\openpresenter-output.exe" "$stage\bin"
Copy-Item "crates\slide-render\fonts" "$stage\bin\fonts" -Recurse
Copy-Item "LICENSE" "$stage\LICENSE"
# Its own files' icons (ADR-0095), which the installer registers.
New-Item -ItemType Directory -Force -Path "$stage\icons" | Out-Null
Copy-Item "packaging\file-icons\*.ico" "$stage\icons"

python packaging\bundle_gstreamer.py --system windows --gstreamer $gst --dest $stage `
    "$stage\bin\openpresenter.exe" "$stage\bin\openpresenter-output.exe"
if ($LASTEXITCODE -ne 0) { throw "bundling GStreamer failed" }

$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 isn't installed" }
& $iscc "/DAppVersion=$Version" "/DStage=$stage" "/DOutput=$dist" packaging\windows\openpresenter.iss
if ($LASTEXITCODE -ne 0) { throw "making the installer failed" }
