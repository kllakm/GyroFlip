<#
.SYNOPSIS
    Builds OpenStation for Vader 5 Pro (React UI + Tauri v2 App + Dark-Mode Rust Installer)
    and outputs dist\OpenStation.exe and dist\OpenStation-Setup.exe.
#>

$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$UiDir = Join-Path $Root "src-app\src-ui"
$TauriDir = Join-Path $Root "src-app\src-tauri"
$InstallerDir = Join-Path $Root "src-installer"
$InstallerUiDir = Join-Path $InstallerDir "ui"
$PayloadDir = Join-Path $InstallerDir "payload"
$DistDir = Join-Path $Root "dist"
$DelayLibDir = Join-Path $Root "delaylib"

# Refresh PATH from registry so Rust and WinLibs MinGW are visible
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
$MachPath = [Environment]::GetEnvironmentVariable("Path", "Machine")
$env:PATH = "$UserPath;$MachPath"
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:PATH = "$CargoBin;$env:PATH"
}

Write-Host "=== [1/4] Building OpenStation UI (src-app/src-ui) ===" -ForegroundColor Cyan
Push-Location $UiDir
if (-not (Test-Path "node_modules")) {
    npm install
    if ($LASTEXITCODE -ne 0) { throw "OpenStation UI npm install failed" }
}
npm run build
if ($LASTEXITCODE -ne 0) { throw "OpenStation UI build failed" }
Pop-Location

Write-Host "=== [2/4] Preparing Delay-Load WebView2Loader Library ===" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
$Wv2Src = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src" -Recurse -Filter "WebView2Loader.dll" -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "\\x64\\" } |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $Wv2Src) {
    $Wv2Src = Join-Path $TauriDir "WebView2Loader.dll"
}
if (Test-Path $Wv2Src) {
    Copy-Item $Wv2Src (Join-Path $TauriDir "WebView2Loader.dll") -Force
    Copy-Item $Wv2Src (Join-Path $PayloadDir "WebView2Loader.dll") -Force
}
if (Test-Path (Join-Path $DelayLibDir "WebView2Loader.dll.lib")) {
    $env:RUSTFLAGS = "-L native=$DelayLibDir"
}

Write-Host "=== [3/4] Building OpenStation Desktop App (src-app/src-tauri) ===" -ForegroundColor Cyan
Push-Location $TauriDir
cargo build --release --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "src-app/src-tauri cargo build failed" }
$AppExe = Join-Path $TauriDir "target\release\OpenStation.exe"
if (-not (Test-Path $AppExe)) {
    throw "Expected OpenStation.exe at $AppExe"
}
Pop-Location

Copy-Item $AppExe (Join-Path $PayloadDir "OpenStation.exe") -Force

Write-Host "=== [4/4] Building Dark-Mode Rust Installer (OpenStation-Setup.exe) ===" -ForegroundColor Cyan
Push-Location $InstallerUiDir
if (-not (Test-Path "node_modules")) {
    npm install
    if ($LASTEXITCODE -ne 0) { throw "Installer UI npm install failed" }
}
npm run build
if ($LASTEXITCODE -ne 0) { throw "Installer UI build failed" }
Pop-Location

Push-Location $InstallerDir
cargo build --release --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "src-installer cargo build failed" }
$SetupExe = Join-Path $InstallerDir "target\release\OpenStation-Setup.exe"
if (-not (Test-Path $SetupExe)) {
    throw "Expected OpenStation-Setup.exe at $SetupExe"
}
Pop-Location

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Copy-Item $AppExe (Join-Path $DistDir "OpenStation.exe") -Force
Copy-Item $SetupExe (Join-Path $DistDir "OpenStation-Setup.exe") -Force

Write-Host ""
Write-Host "Build complete!" -ForegroundColor Green
Write-Host "  Installer : $DistDir\OpenStation-Setup.exe" -ForegroundColor White
Write-Host "  Standalone: $DistDir\OpenStation.exe" -ForegroundColor White
