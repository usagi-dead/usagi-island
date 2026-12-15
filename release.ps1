$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location $PSScriptRoot

Write-Host "1. Building release binary..."
cargo build --release

Write-Host "2. Embedding logo.ico..."
& "$PSScriptRoot\embed-icon.ps1"

$distDir = Join-Path $PSScriptRoot "dist"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
$outExe = Join-Path $distDir "usagi-island.exe"
Copy-Item "$PSScriptRoot\target\release\usagi-island.exe" $outExe -Force

Write-Host "Done! Ready to upload to GitHub Releases: $outExe"
