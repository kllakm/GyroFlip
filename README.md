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
  <a href="#key-features">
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
  Everything in one crisp native app: unlimited local profiles with drag-and-drop slot swapping and visual mapping previews, onboard shift layers, native gyro curves &amp; hardware Y-axis inversion on 7.2.2.8, independent trigger haptics, real-time RGB preview, an all-in-one live controller tester, and smart backups.
</p>

<p align="center">
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/latest"><strong>Download Latest Release</strong></a>
  ·
  <a href="https://github.com/kllakm/OpenStation-for-Vader-5-Pro/issues"><strong>Report an Issue</strong></a>
  ·
  <a href="https://buymeacoffee.com/enufstyle"><strong>Buy Me a Coffee</strong></a>
</p>

---

## Key Features

**OpenStation** brings complete Vader 5 Pro configuration into one lightweight native Windows app that talks directly to your controller over standard HID (`0xFFA0`) — no background services, no web wrappers, and no kernel drivers:

- **Unlimited Local Profile Library & Drag-and-Drop Slot Manager** — move past the 4-slot onboard limit with ease. Save drafts or onboard slots to your PC, drag local profiles directly onto **Slots 1–4** (displaced slots are automatically archived to Local if not already saved so nothing is ever lost), drag between slots to reorder, search/rename/duplicate, and export or import individual `.ovprofile` files or a full PC-to-PC bundle (`openstation-profiles.json`).
- **Instant Visual Mapping Previews** — click the **Eye** icon on any profile in your local library to inspect every custom remap, macro, turbo flag, and shift layer directly on the Vader 5 Pro diagram — plus stick deadzones, gyro target, and lighting effect — before loading it onto your controller.
- **Onboard Shift Layers (`7.2.x`)** — add up to 3 color-coded shift layers (`Shift 1`–`Shift 3`) inside **Button Mapping** with **Hold to Shift** or **Toggle Layer** triggers, per-layer remaps & turbo, Base trigger indicators, and one-click jumping between layers.
- **Hardware Gyro Y-Axis Inversion & Native Response Curves (`7.2.2.8`)** — flip gyro Y (or X) directly in the controller's onboard flash so it works on PC, Steam, and consoles with zero background software, and shape ramp-up feel with draggable 2-point curves (**Linear**, **Fast Ramp**, **Instant**, **Delayed**, **Custom**).
- **Independent Trigger & Grip Vibration** — toggle **Follow Rumble (Wave)** on `7.2.2.8` with unpressed trigger vibration support and fire **Left Grip**, **Right Grip**, **Left Trigger**, and **Right Trigger** motors independently with instant response and no queued bursts.
- **Real-Time 10-LED RGB Arch Preview & All-in-One Live Tester** — watch smooth 60 fps lighting previews directly on the controller's bottom light bar, and test everything on a single unified panel overlaying live thumbstick vectors, `1x–10x` zoom, and 36-sector circularity directly onto the sticks — alongside borderless sculpted shoulder/paddle cutouts, `Mapping` / `Original` output switching, grip vibration testing, and true hardware XInput polling rate (`Hz`).
- **Driver-Free, Cross-Branch & Verified** — 100% user-mode Windows app (no ViGEmBus, no HidHide, no PawnIO) over USB-C or 2.4 GHz receiver. Automatically adapts between Legacy **7.1.x** (`layout 3.2`) and **7.2.x** (`XMUL v10` / `LGHT v2`), reading and writing native onboard records with byte-for-byte verification.
- **Smart Auto-Backups, Guided Official Firmware Wizard & Clean Updates** — auto-backups only trigger when onboard profiles change, keep a tidy rolling cap of 5 `auto-*` files (never deleting `manual-*` or `pre-fw-backup-*`), and display real profile names. Includes a SHA-256-verified official `7.1.5.4 -> 7.2.2.8` upgrade wizard with automatic SI backup, GitHub release update checks, and clean in-place Setup updates.

> [!WARNING]
> **Firmware Upgrade vs Rollback Status**
> The guided official firmware **upgrade (`7.1.5.4 -> 7.2.2.8`) has been hardware-tested** on a real Vader 5 Pro.
> Firmware **rollback (`7.2.2.8 -> 7.1.5.4`) has NOT yet been hardware-tested** — use rollback at your own risk, always use a direct USB-C port (no dock/hub), and keep your verified SI backup safe.

---

## Screenshots

| Button Mapping & Shift Layers | Analog Sticks |
| :---: | :---: |
| ![Button Mapping & Shift Layers](screenshots/01-openstation-buttons.png) | ![Analog Sticks](screenshots/02-openstation-sticks.png) |

| Triggers & Haptics | RGB Lighting Preview |
| :---: | :---: |
| ![Triggers & Haptics](screenshots/03-openstation-triggers.png) | ![RGB Lighting Preview](screenshots/04-openstation-lighting.png) |

| Live Controller Test | Profile Library & Drag-and-Drop Slot Manager |
| :---: | :---: |
| ![Live Controller Test](screenshots/05-openstation-test.png) | ![Profile Library & Drag-and-Drop Slot Manager](screenshots/06-openstation-library.png) |

| Visual Profile Mapping Preview | Official Firmware Upgrade & Rollback Wizard |
| :---: | :---: |
| ![Visual Profile Mapping Preview](screenshots/07-openstation-library-preview.png) | ![Official Firmware Upgrade & Rollback Wizard](screenshots/08-openstation-firmwareupdate.png) |

---

## How It Works

OpenStation communicates directly with the Vader 5 Pro's vendor configuration interface (USB cable or 2.4 GHz receiver). Every profile write is read back byte-for-byte from the controller and verified before reporting success. On firmware `7.2.2.8`, live testing reads standard Windows **XInput (`XInputGetStateEx`, including the Guide button)** so you see exactly what games receive — including remaps, turbo, and hardware gyro-to-stick output — with zero RF interference.

> [!TIP]
> **Testing Your Changes:** By design, OpenStation stages edits as a draft so you never accidentally overwrite a slot while tweaking settings. Click **Save** in the top-right title bar to write your stick, trigger, gyro, button, or lighting changes to the controller before testing them live. *(Live real-time preview with automatic revert on discard is planned for a future release.)*

---

## Installation

1. Download **`OpenStation-Setup-v<version>.exe`** from the [Releases](https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases) page *(recommended for normal use; includes Start Menu/Desktop shortcuts, optional tray autostart, clean uninstaller, and automatic in-place updates that preserve your backups, profiles, and preferences)*.
2. Standalone **`OpenStation-v<version>.exe`** is also attached to releases for quick portable testing.
3. Close any other controller configurator software before connecting if it holds exclusive HID access.

---

## Building from Source

Requires **Windows 10/11 (x64)**, **Node.js 20+**, and **Rust** (`stable-x86_64-pc-windows-gnu` with MinGW-w64 or `msvc`).

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

Outputs:
- `dist\OpenStation-Setup-v<version>.exe` (dark-mode Rust installer & uninstaller)
- `dist\OpenStation-v<version>.exe` (standalone portable binary)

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
