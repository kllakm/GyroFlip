<#
.SYNOPSIS
    Builds GyroFlip (React UI, Rust Engine, and Custom Dark-Mode Setup/Uninstaller)
    and outputs dist\GyroFlip-Setup.exe.
#>
param(
    [switch]$SkipDriverDownload
)

$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$DistDir = Join-Path $Root "dist"
$PayloadDir = Join-Path $Root "src-installer\payload"
$DelayLibDir = Join-Path $Root "delaylib"

# Refresh PATH from registry so newly installed tools (Rust, WinLibs MinGW) are visible
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
$MachPath = [Environment]::GetEnvironmentVariable("Path", "Machine")
$env:PATH = "$UserPath;$MachPath"
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:PATH = "$CargoBin;$env:PATH"
}

Write-Host "=== [1/4] Building Main GyroFlip UI (src-ui) ===" -ForegroundColor Cyan
Push-Location (Join-Path $Root "src-ui")
if (-not (Test-Path "node_modules")) {
    npm install
}
npm run build
Pop-Location

Write-Host "=== [1.5/4] Preparing Delay-Load WebView2Loader Import Lib ===" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $DelayLibDir | Out-Null
$Wv2Src = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src" -Recurse -Filter "WebView2Loader.dll" -ErrorAction SilentlyContinue |
Where-Object { $_.FullName -match "\\x64\\" } |
Select-Object -First 1 -ExpandProperty FullName
if (-not $Wv2Src) {
    $Wv2Src = Join-Path $Root "src-engine\target\release\WebView2Loader.dll"
}
if (Test-Path $Wv2Src) {
    Copy-Item $Wv2Src (Join-Path $Root "src-engine\WebView2Loader.dll") -Force
    New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
    Copy-Item $Wv2Src (Join-Path $PayloadDir "WebView2Loader.dll") -Force
    $DefPath = Join-Path $DelayLibDir "WebView2Loader.def"
    $DelayLibPath = Join-Path $DelayLibDir "WebView2Loader.dll.lib"
    @"
LIBRARY "WebView2Loader.dll"
EXPORTS
CompareBrowserVersions
CreateCoreWebView2Environment
CreateCoreWebView2EnvironmentWithOptions
GetAvailableCoreWebView2BrowserVersionString
GetAvailableCoreWebView2BrowserVersionStringWithOptions
"@ | Set-Content -Path $DefPath -Encoding ASCII
    dlltool --input-def $DefPath --output-delaylib $DelayLibPath -m i386:x86-64
    $env:RUSTFLAGS = "-L native=$DelayLibDir"
}

Write-Host "=== [2/4] Building Rust Engine & Tauri App (src-engine) ===" -ForegroundColor Cyan
Push-Location (Join-Path $Root "src-engine")
cargo build --release --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "src-engine cargo build failed" }
$EngineExe = Join-Path $Root "src-engine\target\release\GyroFlip.exe"
$ServiceExe = Join-Path $Root "src-engine\target\release\GyroFlipService.exe"
if (-not (Test-Path $EngineExe)) {
    throw "Expected GyroFlip.exe at $EngineExe"
}
if (-not (Test-Path $ServiceExe)) {
    throw "Expected GyroFlipService.exe at $ServiceExe"
}
Pop-Location

Write-Host "=== [3/4] Fetching / Caching Signed Driver Installers ===" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
Copy-Item $EngineExe (Join-Path $PayloadDir "GyroFlip.exe") -Force
Copy-Item $ServiceExe (Join-Path $PayloadDir "GyroFlipService.exe") -Force

$VigemDest = Join-Path $PayloadDir "ViGEmBusSetup_x64.msi"
$HidHideDest = Join-Path $PayloadDir "HidHide_x64.exe"

if (-not $SkipDriverDownload) {
    if (-not (Test-Path $VigemDest)) {
        Write-Host "Fetching latest official ViGEmBus release from GitHub..." -ForegroundColor DarkGray
        $vigemRel = Invoke-RestMethod "https://api.github.com/repos/nefarius/ViGEmBus/releases/latest"
        $vigemAsset = $vigemRel.assets | Where-Object { $_.name -match "\.(msi|exe)$" } | Select-Object -First 1
        if (-not $vigemAsset) { throw "Could not locate ViGEmBus release asset." }
        Invoke-WebRequest -Uri $vigemAsset.browser_download_url -OutFile $VigemDest -UseBasicParsing
    }
    else {
        Write-Host "Using cached ViGEmBus installer." -ForegroundColor DarkGray
    }

    if (-not (Test-Path $HidHideDest)) {
        Write-Host "Fetching latest official HidHide release from GitHub..." -ForegroundColor DarkGray
        $hhRel = Invoke-RestMethod "https://api.github.com/repos/nefarius/HidHide/releases/latest"
        $hhAsset = $hhRel.assets | Where-Object { $_.name -match "x64\.exe$" } | Select-Object -First 1
        if (-not $hhAsset) { throw "Could not locate HidHide x64 release asset." }
        Invoke-WebRequest -Uri $hhAsset.browser_download_url -OutFile $HidHideDest -UseBasicParsing
    }
    else {
        Write-Host "Using cached HidHide_x64.exe." -ForegroundColor DarkGray
    }
}

Write-Host "=== [4/4] Building Custom Dark-Mode Installer (GyroFlip-Setup.exe) ===" -ForegroundColor Cyan
Push-Location (Join-Path $Root "src-installer\ui")
if (-not (Test-Path "node_modules")) {
    npm install
}
npm run build
Pop-Location

Push-Location (Join-Path $Root "src-installer")
cargo build --release --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "src-installer cargo build failed" }
$SetupExe = Join-Path $Root "src-installer\target\release\GyroFlip-Setup.exe"
if (-not (Test-Path $SetupExe)) {
    throw "Expected GyroFlip-Setup.exe at $SetupExe"
}
Pop-Location

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Copy-Item $SetupExe (Join-Path $DistDir "GyroFlip-Setup.exe") -Force
Copy-Item $EngineExe (Join-Path $DistDir "GyroFlip.exe") -Force

Write-Host ""
Write-Host "Build complete!" -ForegroundColor Green
Write-Host "  Installer : $DistDir\GyroFlip-Setup.exe" -ForegroundColor White
Write-Host "  App Binary: $DistDir\GyroFlip.exe" -ForegroundColor White
