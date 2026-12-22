# Build EVE Screensaver (DirectX 11 PBR Screen Saver in Rust)
param(
    [switch]$Play,
    [switch]$Settings
)

$ErrorActionPreference = "Stop"

Write-Host "Building EVE Screensaver (Rust + DirectX 11 release)..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Force -Path Release | Out-Null
Copy-Item -Force target\release\EveScreensaver.exe Release\EveScreensaver.scr

$item = Get-Item Release\EveScreensaver.scr
Write-Host ("Built {0} ({1:N0} bytes)" -f $item.FullName, $item.Length) -ForegroundColor Green

if ($Play) {
    Start-Process Release\EveScreensaver.scr -ArgumentList "--play"
} elseif ($Settings) {
    Start-Process Release\EveScreensaver.scr -ArgumentList "/c"
}
