$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location $PSScriptRoot

$dlltoolDir = Join-Path $PSScriptRoot "tools\dlltool\target\release"
if (-not (Test-Path (Join-Path $dlltoolDir "dlltool.exe"))) {
    Write-Host "0. Building local dlltool shim for GNU toolchain..."
    cargo build --release --manifest-path (Join-Path $PSScriptRoot "tools\dlltool\Cargo.toml")
}
$env:PATH = "$dlltoolDir;$env:PATH"

Write-Host "1. Building release binary..."
cargo build --release

Write-Host "2. Embedding logo.ico..."
& "$PSScriptRoot\embed-icon.ps1"

$distDir = Join-Path $PSScriptRoot "dist"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
$outExe = Join-Path $distDir "usagi-island.exe"
$oldExe = Join-Path $distDir "usagi-island.old"
if (Test-Path $oldExe) { Remove-Item $oldExe -Force -ErrorAction SilentlyContinue }
if (Test-Path $outExe) { Move-Item $outExe $oldExe -Force -ErrorAction SilentlyContinue }
Copy-Item "$PSScriptRoot\target\release\usagi-island.exe" $outExe -Force
Remove-Item $oldExe -Force -ErrorAction SilentlyContinue

Write-Host "Done! Local build ready for testing: $outExe"
