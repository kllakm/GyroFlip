<p align="center">
  <img src="docs/gyroflip-logo.png" width="96" alt="GyroFlip Logo" />
</p>

<h1 align="center">GyroFlip</h1>

A lightweight Windows desktop and system-tray utility for the **Flydigi Vader 5 Pro** that inverts **only** the gyro Y-axis while keeping the physical right thumbstick Y-axis un-inverted, preserving Flydigi Space Station's native gyro-to-stick curve.

![GyroFlip Dashboard](docs/gyroflip-ui.jpg)

> [!IMPORTANT]
> **Controller not detected in certain games (e.g. *Silent Hill f*)?**
> Some games only read the **Player 1** XInput slot. If your Vader 5 Pro is already powered on when Windows boots, Windows assigns Player 1 to the physical controller before GyroFlip starts, putting GyroFlip's virtual Xbox 360 controller in Player 2.
> **Fix:** Keep your controller turned off when booting Windows, let GyroFlip start first, and then turn your controller on so the virtual Xbox 360 controller claims Player 1.

---

## Quick Setup (Works Across All Controller Profiles)

1. **Calibrate Once**: Open the **Calibration** tab and run the two-step wizard (*Keep right stick centered* -> *Hold right stick straight up*).
2. **Enable `Always Active (No Trigger Required)`**: On the **Activation** tab, toggle **Always Active** on. GyroFlip will automatically follow whatever Hold, Toggle, or button activation your active Space Station profile uses.
3. **Optional `Mouse-Like Gyro Response`**: Enable this in **System** to lift small gyro movements past game deadzones and reach full stick deflection faster.

> Only switch off **Always Active** if you want GyroFlip itself to gate inversion with a specific trigger or button (`LT`, `RT`, `LB`, `RB`, `L3`, `R3`) in Hold or Toggle mode.

---

## How It Works

Space Station merges physical right thumbstick and gyro input into a single XInput axis (`sThumbRY`). At **1000 Hz**, GyroFlip reads the combined XInput state alongside the controller's non-XInput vendor HID stream (`rawStickY`), subtracts the stick (`gyroY = combinedXInputRY - rawStickY`), and outputs `rawStickY - gyroY` to a virtual Xbox 360 controller via **ViGEmBus** while **HidHide** cloaks the physical pad from games.

---

## Key Features

- **1000 Hz Low-Latency Engine**: Rust backend with ViGEmBus output and automatic HidHide cloaking + failsafe restore on exit or shutdown.
- **Full Controller Navigation**: Navigate tabs (`LB`/`RB`), options (`D-Pad`), and confirm (`A`/`B`) directly with your controller.
- **System Tray & Hotkey**: Minimizes to the system tray with `Ctrl+Alt+G` global bypass.
- **Custom Setup & Uninstaller (`GyroFlip-Setup.exe`)**: Silently installs ViGEmBus and HidHide only if missing and cleanly restores HidHide on uninstall.

---

## Building from Source

Requires **Windows 10/11 (x64)**, **Node.js** (v20+), and **Rust** (`stable-x86_64-pc-windows-gnu` with MinGW-w64 or `msvc`).

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

Outputs `dist/GyroFlip.exe` and `dist/GyroFlip-Setup.exe`.

## License

MIT
