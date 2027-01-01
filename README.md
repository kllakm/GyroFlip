<p align="center">
  <img src="src-app/src-tauri/icons/icon.png" width="96" alt="OpenStation Logo" />
</p>

<h1 align="center">OpenStation for Vader 5 Pro</h1>

<p align="center">
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/latest">
    <img src="https://img.shields.io/github/v/release/kllakm/OpenStation-for-Vader-5-Pro?include_prereleases&style=for-the-badge&logo=github&label=Release&color=2563EB" alt="Latest Release" />
  </a>
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases">
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64)-0078D4?style=for-the-badge" alt="Platform Windows 10/11 (x64)" />
  </a>
  <a href="#why-openstation">
    <img src="https://img.shields.io/badge/Firmware-7.1.x%20%7C%207.2.x-107C41?style=for-the-badge" alt="Firmware 7.1.x and 7.2.x" />
  </a>
  <a href="#license">
    <img src="https://img.shields.io/badge/License-MIT-blue?style=for-the-badge" alt="License MIT" />
  </a>
  <a href="https://buymeacoffee.com/enufstyle">
    <img src="https://img.shields.io/badge/Support-Buy%20Me%20a%20Coffee-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Support OpenStation" />
  </a>
</p>

<p align="center">
  <strong>A fast, open-source, driver-free Windows configurator for the Flydigi Vader 5 Pro.</strong><br />
  Replace bloated vendor software with full onboard profile control, native gyro response curves, hardware gyro Y-axis inversion on 7.2.2.8, trigger turbo toggle, live XInput testing, and automatic backups.
</p>

<p align="center">
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/latest"><strong>Download Latest Release</strong></a>
  ·
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/issues"><strong>Report an Issue</strong></a>
  ·
  <a href="https://buymeacoffee.com/enufstyle"><strong>Buy Me a Coffee</strong></a>
</p>

---

## Why OpenStation?

Flydigi Space Station splits features across desktop and web apps, installs kernel drivers, and leaves gaps between firmware branches. **OpenStation** brings everything into one clean native Windows app that talks directly to your controller over standard HID (`0xFFA0`):

- **Zero kernel drivers required** — 100% user-mode Windows app (no ViGEmBus, no HidHide, no PawnIO).
- **Supports both official firmware branches** — automatically adapts between Legacy **7.1.x** (`layout 3.2`) and **7.2.x** (`XMUL v10` / `LGHT v2`).
- **Interchangeable with Space Station 5** — reads and writes the exact same onboard `XMUL v10` records, profile names, macros, and trigger-turbo mappings.
- **Hardware Gyro Y-Axis Inversion (on 7.2.2.8)** — flips gyro Y (or X) directly in the controller's onboard flash so it works across PC, Steam, and consoles with zero background software.
- **Native Gyro Response Curves & Live Stick Testing** — tune ramp-up speed with draggable 2-point curves (**Linear**, **Fast Ramp**, **Instant**, **Delayed**, **Custom**) and watch real XInput gyro-to-stick deflection live.
- **One-Click Official Firmware Upgrades** — SHA-256-verified official `7.1.5.4 -> 7.2.2.8` upgrade wizard with automatic SI backup first and separate wired/receiver steps.
- **Safe Backups & Auto Update Checks** — auto-backs up all 4 profiles on first connect and checks GitHub Releases for new OpenStation versions.

> [!WARNING]
> **Firmware Upgrade vs Rollback Status**
> The guided official firmware **upgrade (`7.1.5.4 -> 7.2.2.8`) has been hardware-tested** on a real Vader 5 Pro.
> Firmware **rollback (`7.2.2.8 -> 7.1.5.4`) has NOT yet been hardware-tested** — use rollback at your own risk, always use a direct USB-C port (no dock/hub), and keep your verified SI backup safe.

---

## Screenshots

| Button Mapping | Analog Sticks |
| :---: | :---: |
| ![Button Mapping](screenshots/01-openstation-buttons.png) | ![Analog Sticks](screenshots/02-openstation-sticks.png) |

| Triggers & Rumble | Official Firmware Wizard |
| :---: | :---: |
| ![Triggers](screenshots/03-openstation-triggers.png) | ![Firmware Wizard](screenshots/04-openstation-firmwareupdate.png) |

---

## How It Works

OpenStation communicates directly with the Vader 5 Pro's vendor configuration interface (USB cable or 2.4 GHz receiver). Every profile write is read back byte-for-byte from the controller and verified before reporting success. On firmware `7.2.2.8`, live testing reads standard Windows **XInput (`XInputGetStateEx`, including the Guide button)** so you see exactly what games receive — including remaps, turbo, and hardware gyro-to-stick output — with zero RF interference.

---

## Installation

1. Download **`OpenStation-Setup.exe`** from the [Releases](https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases) page *(recommended for normal use; includes Start Menu/Desktop shortcuts, optional tray autostart, and a clean uninstaller)*.
2. Standalone **`OpenStation.exe`** is also attached to releases for quick portable testing.
3. Close Flydigi Space Station before connecting if it holds exclusive access to the controller.

---

## Building from Source

Requires **Windows 10/11 (x64)**, **Node.js 20+**, and **Rust** (`stable-x86_64-pc-windows-gnu` with MinGW-w64 or `msvc`).

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

Outputs:
- `dist\OpenStation-Setup.exe` (dark-mode Rust installer & uninstaller)
- `dist\OpenStation.exe` (standalone portable binary)

---

## Credits

OpenStation builds on the protocol research and open-source documentation of:

- **[FilipVajgand/openvader](https://github.com/FilipVajgand/openvader)** — Vader 5 Pro protocol reverse engineering and profile layout knowledge.
- **[savely-krasovsky/flydigi-vader-5-pro-fw](https://github.com/savely-krasovsky/flydigi-vader-5-pro-fw)** — Vader 5 Pro firmware architecture, `XMUL v10` format, validation rules, and flasher research.
- **[savely-krasovsky/flydigi-vader-5-pro-flasher](https://github.com/savely-krasovsky/flydigi-vader-5-pro-flasher)** — Reference USB flasher, verification, and official firmware rollback implementation.
- **[AltMugen/Vader5-Control](https://github.com/AltMugen/Vader5-Control)** — `GPA6` / `7.2.2.8` compatibility insights and official firmware transition guidance.
- **[mkaliaha/openflydigi](https://github.com/mkaliaha/openflydigi)** — Foundational Flydigi HID protocol, stick-curve reverse engineering, and safe CDN download guidelines.

---

## Support

If OpenStation has been useful to you, consider supporting development:

[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Donate-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/enufstyle)

---

## License

MIT
