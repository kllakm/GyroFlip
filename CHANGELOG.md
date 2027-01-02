# Changelog

All notable changes to **OpenStation for Vader 5 Pro** are documented in this file.

## [v0.1.6] - 2027-01-02

### Fixed
- **RGB Lighting Blank Grey Screen Crash:** Fixed an intermittent crash when selecting animated lighting effects (such as **Comet**) where a negative first `requestAnimationFrame` delta produced an out-of-bounds frame index (`frames[-1]`) and unmounted the React UI. Anchored animation timing to the first `requestAnimationFrame` timestamp, clamped/wrapped indices safely, and ignored stale async `previewLighting` responses on rapid clicks.
- **Global UI Error Boundary:** Added a top-level dark-mode `AppErrorBoundary` so any unexpected UI error displays a clean recovery prompt with a **Reload UI** button instead of a blank grey screen.

---

## [v0.1.5] - 2027-01-02

### Added
- **Onboard Shift Layers (`7.2.x` / `XMUL v10`):** Create up to **3 onboard shift layers** (`Shift 1`–`Shift 3`) directly inside **Button Mapping** with distinct color accents (Blue / Violet / Amber / Emerald), **Hold to Shift** (`ACTION_SHIFT`) and **Toggle Layer** (`ACTION_LAYER`) triggers, per-layer remaps & turbo fire, Base trigger indicator banner, one-click `Edit Shift N →` navigation, and clean layer removal.
- **Local Profile Library & Drag-and-Drop Slot Manager:** Unlimited local PC profiles (`.ovprofile`) with a new two-column **Profile Library** modal accessible from the top bar alongside a quick **Save Local** button.
  - Drag a local profile into **Onboard Slots 1–4** to swap it in while automatically archiving the displaced slot to Local (deduplicated).
  - Drag between onboard slots to swap/reorder them, or drag an onboard slot into Local to archive it.
  - Inline rename (updates embedded `XMUL` name on `7.2.x`), duplicate, delete, search, firmware compatibility badges (`7.2.x` / `7.1.x`), and an **Eye** mapping preview modal showing remapped keys, turbo flags, and shift layers directly on the Vader 5 Pro diagram.
- **PC-to-PC Library Export & Import:** Export your entire local profile library into a single self-contained `openstation-profiles.json` bundle (or export individual `.ovprofile` files) via native Windows Save dialogs, and import/merge onto another PC with automatic content deduplication.
- **Live Controller Test Overhaul (`LiveTestView`):** Redesigned single full-width tester centered around the real Vader 5 Pro controller image with **`Output: [ Mapping | Original ]`** toggle, pixel-aligned face-button highlights (`A`/`B`/`X`/`Y`/`C`/`Z`, D-Pad, `View`, `Menu`, `Guide`, `L3`/`R3`), borderless sculpted overlays for shoulder/rear buttons (`LT`/`LB`/`LM`/`RM`/`RT`/`RB`, `M1`–`M4`) with shape-clipped analog trigger fill, live thumbstick & 36-sector **Test circularity** overlays directly on the sticks with flanking 5-decimal coordinate pills & shared **1x–10x Zoom**, continuous **Grip vibration test** toggle, and a compact hardware **XInput Polling Rate (`Hz`)** pill.
- **Controller RGB Lighting Preview Overhaul (`LightingView`):** Split layout matching Buttons/Sticks/Triggers with a 4-layer pixel-accurate mask on the controller's bottom 10-LED arch (dark matte diffuser neutralizer, outer/tight ambient bloom, 10-LED gradient fill, and specular highlight sheen) and smooth 60 fps animation interpolation.
- **Backup Management:** Added per-backup **Delete** button and **Prune Old** cleanup button in **Controller Settings**.

### Fixed
- **Independent Trigger Vibration & Trigger Motor Tests (`7.2.2.8` / `GPA6`):** Fixed **Triggers → Test** doing nothing and **Vibration → Left/Right Trigger** only vibrating the grip motor. On `7.2.2.8`, trigger tests now isolate Left/Right Grip and Left/Right Trigger via cached `HAPT` + fast fire-and-forget `0x53` (`HapticMode`) routing + `0x12` (`Rumble`) — never entering factory mode (`0xFA`) — with an atomic busy guard so rapid clicks never queue up, and cleanly restore your saved `HAPT` block afterward; **Follow Rumble (Wave)** now uses `threshold = 0` so triggers vibrate on rumble even when unpressed, and the **Trigger Vibration** toggle stays unified across both **Triggers** and **Vibration** tabs.
- **Lighting "Steady" Preview Flashing:** Fixed `lighting_preview_frames()` iterating unused trailing `#000000` frames instead of `loop_start()..=loop_end()`; **Steady** now stays rock-solid on.
- **Smart Auto-Backup Deduplication & Retention:** Auto-backups on connect now skip writing when onboard profiles haven't changed, cap rolling `auto-*` backups at the latest **5** (never auto-deleting `manual-*` or `pre-fw-backup-*`), and record real `XMUL v10` profile names instead of generic `"Profile 1"`–`"Profile 4"`.
- **Frameless Maximize Stability (Windows):** Added a guarded native `toggle_maximize_window` command, isolated `data-tauri-drag-region` off window control buttons, and synced maximize/restore icon state on resize so clicking maximize never leaves the window hidden or unfocused.
- **Profile Manager Drag-and-Drop (Windows WebView2):** Disabled Tauri's native file-drop interceptor (`dragDropEnabled: false`) and hardened HTML5 `dataTransfer` handling so drag-and-drop between Local Library and Onboard Slots works reliably.

### Changed
- **Controller Stage Scaling Cap:** Added a shared upper bound (`900 × 562.5 px`) across Buttons, Sticks, Triggers, and Lighting views so the controller stays crisp and balanced when maximized on 1440p/4K displays while keeping identical cross-tab alignment.
- **Setup Installer Polish & Smart Upgrades:** Removed the `"Kernel Drivers Required: None"` row, streamlined the installer copy, added the Vader 5 Pro hero showcase image in a clean two-column layout, and added automatic detection of existing installs (displays **Update** / **Reinstall** mode and preserves your existing **Start with Windows** and Desktop shortcut choices).
- **Versioned Release Filenames:** `build.ps1` now outputs versioned release binaries (`OpenStation-Setup-v<version>.exe` and `OpenStation-v<version>.exe`), and the in-app updater matches versioned Setup assets automatically.

---

## [v0.1.0] - 2027-01-01

### Added
- Initial public release of **OpenStation for Vader 5 Pro** (replacing GyroFlip).
- Support for both official firmware branches: Legacy **7.1.x** (`layout 3.2`) and **7.2.x** (`XMUL v10` / `LGHT v2`).
- Interchangeable `XMUL v10` profile reading/writing with Space Station 5 (including 24-char names, trigger-turbo mappings, and macros).
- Hardware Gyro X/Y axis inversion and native gyro response curves on `7.2.2.8`.
- Live XInput testing (`XInputGetStateEx`, including Guide button), automatic first-connect backups, GitHub Releases update checks, and guided SHA-256-verified official `7.1.5.4 -> 7.2.2.8` firmware upgrade wizard.
- Dark-mode Rust installer (`OpenStation-Setup.exe`) and standalone portable binary (`OpenStation.exe`).
