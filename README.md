<p align="center">
  <img src="docs/gyroflip-logo.png" width="96" alt="GyroFlip Logo" />
</p>

<h1 align="center">GyroFlip</h1>

A lightweight Windows desktop and system-tray utility for the **Flydigi Vader 5 Pro** that inverts **only** the gyro Y-axis while keeping the physical right thumbstick Y-axis completely un-inverted.

GyroFlip preserves Flydigi Space Station's native gyro-to-stick curve even when aiming with both the right thumbstick and gyro simultaneously.

![GyroFlip Dashboard](docs/gyroflip-ui.jpg)

---

## Recommended Setup (Works Across All Controller Profiles)

If you switch between different profiles on your controller (for example, one profile using `LT` Hold, another using `RB` Toggle, or another with always-on gyro), you do **not** need to match GyroFlip's button or Hold/Toggle setting to each profile:

1. **Run Calibration Once**: Open the **Calibration** tab and complete the two-step wizard (*Center right stick* -> *Push right stick straight up*).
2. **Select `Always Active (No Trigger Required)`**: In the **Activation** tab, click **Always Active (No Trigger Required)** below the controller diagram.
3. **Leave `Hold Mode` / `Toggle Mode` as-is**: When **Always Active** is selected, Hold Mode and Toggle Mode have no effect. GyroFlip automatically follows whatever Hold, Toggle, or button activation your active Space Station profile uses.

### Why This Works Automatically

- **When Space Station's gyro is OFF** (regardless of which profile or button Space Station uses to gate it), `combinedXInputRY` equals `rawStickY`, so `gyroY = 0` and `outputRY = rawStickY` (your physical thumbstick passes through unmodified).
- **When Space Station's gyro turns ON** (whether via Hold, Toggle, `LT`, `RB`, rear paddles, or Always-On), `combinedXInputRY` includes the gyro signal, so `gyroY` becomes non-zero and `outputRY = rawStickY - gyroY` inverts **only** the gyro.

> **When to use a specific button (`LT`, `RT`, `LB`, `RB`, `L3`, `R3`) + Hold/Toggle Mode:**
> Only needed if you want GyroFlip itself to apply an extra gate on top of Space Station (for example, if a Space Station profile has always-on gyro or applies a non-linear right-stick curve/deadzone that differs slightly from the raw HID stick when gyro is off).

---

## How It Works

Flydigi Space Station merges physical right thumbstick movement and gyro output into a single XInput axis (`sThumbRY`). Inverting `sThumbRY` directly would also invert the physical thumbstick.

GyroFlip isolates the two signals at **1000 Hz** (`timeBeginPeriod(1)`):

1. **Combined XInput Stream**: Reads `XINPUT_GAMEPAD` from the physical Vader 5 Pro XInput slot (automatically excluding the virtual ViGEmBus controller).
2. **Raw Vendor HID Stream**: Opens the controller's non-XInput vendor HID interface in shared read-only mode (`FILE_SHARE_READ | FILE_SHARE_WRITE`) so Flydigi Space Station is never blocked, reading `rawStickY` scaled to `-32768..32767`.
3. **Selective Subtraction & Inversion**:
   - `gyroY = combinedXInputRY - rawStickY`
   - `outputRY = clamp(rawStickY - gyroY, -32768, 32767)`
   - All other buttons, D-pad, triggers, left stick (`sThumbLX`, `sThumbLY`), and `sThumbRX` are mirrored 1:1 to a virtual Xbox 360 controller via **ViGEmBus**.
4. **HidHide Cloaking & Failsafe Recovery**: Automatically whitelists `GyroFlip.exe` and `Flydigi Space Station.exe` via `HidHideCLI.exe` and hides the physical XInput device from games to prevent double input. Failsafe handlers (`SetConsoleCtrlHandler`, `WM_QUERYENDSESSION`, panic hook, and tray exit) restore HidHide on exit, crash, or shutdown.

---

## Features

- **Minimalist Space Station-Inspired UI**: Dark matte-charcoal frameless window (`#1B1E23`) with electric-blue (`#1E90FF`) accents, interactive Vader 5 Pro diagram, and `Hold Mode` / `Toggle Mode` rail.
- **Flexible Activation**: Trigger inversion on `LT`, `RT`, `LB`, `RB`, `L3`, `R3`, or `Always Active (No Trigger Required)`, in either Hold or Toggle mode.
- **HID Calibration Wizard**: Guided two-step calibration (*Center right stick* -> *Push straight up*) that auto-detects VID/PID, Report ID, byte offset, endianness, and signed/unsigned format and saves them to `%APPDATA%\GyroFlip\config.json`.
- **Live 60 Hz Axis Monitor**: Real-time bars for `Combined XInput RY`, `Raw Physical Stick Y`, `Isolated Gyro Y`, and `Virtual Output RY`, plus polling rate telemetry.
- **System Tray & Global Hotkey**: Minimizes to the Windows system tray with quick toggles and `Ctrl+Alt+G` global bypass.
- **Custom Dark-Mode Installer & Uninstaller (`GyroFlip-Setup.exe`)**: Single-file elevated installer matching the main app's aesthetic. Silently installs ViGEmBus and HidHide only if missing, tracks added drivers in `installed_drivers.json`, and cleanly restores HidHide and removes only GyroFlip-installed drivers on uninstall.

---

## Project Structure

```text
GyroFlip/
├── src-engine/       # Modular Rust engine & Tauri v2 backend (XInput, HID, ViGEmBus, HidHide, Tray)
├── src-ui/           # Main GyroFlip React + TypeScript + Tailwind CSS dashboard
├── src-installer/    # Custom dark-mode Setup / Uninstaller (Tauri v2 + React)
└── build.ps1         # Full release build script (fetches signed drivers & builds dist/GyroFlip-Setup.exe)
```

---

## Building from Source

### Prerequisites

- **Windows 10 / 11 (x64)**
- **Node.js** (v20+)
- **Rust** (`stable-x86_64-pc-windows-msvc` with VS Build Tools, or `stable-x86_64-pc-windows-gnu` with MinGW-w64)

### Build Command

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

This builds `src-ui`, compiles `GyroFlip.exe`, downloads/caches the official signed ViGEmBus and HidHide installers into `src-installer/payload/`, and compiles `dist/GyroFlip-Setup.exe`.

---

## License

MIT
