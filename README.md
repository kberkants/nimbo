<p align="center"><img src="icons/nimbo-256.png" width="128" alt="Nimbo"></p>

<h1 align="center">Nimbo</h1>

<p align="center">A small, native "dynamic island" for Windows, written in Rust.<br>
Music with synced lyrics, per-app volume, monitor brightness, wireless device batteries, clipboard &amp; local file converter, sticky notes, quick tools, screenshot editor, clock, weather and mini task manager in one strip at the top of your screen.</p>

<p align="center">
  <a href="https://github.com/kberkants/nimbo/releases/latest"><img src="https://img.shields.io/github/v/release/kberkants/nimbo?style=flat-square" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?style=flat-square" alt="Windows 10/11 x64">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/kberkants/nimbo?style=flat-square" alt="License"></a>
  <a href="https://github.com/kberkants/nimbo/releases"><img src="https://img.shields.io/github/downloads/kberkants/nimbo/total?style=flat-square" alt="Downloads"></a>
</p>

<p align="center"><a href="#install"><b>Install</b></a> · <a href="#features">Features</a> · <a href="#screenshots">Screenshots</a> · <a href="#privacy">Privacy</a> · <a href="#build-from-source">Build</a></p>

<p align="center"><b>~30 MB RAM</b> &nbsp;·&nbsp; <b>&lt;0.1% CPU</b> &nbsp;·&nbsp; <b>1.9 MB</b> main exe &nbsp;·&nbsp; native Win32 + Direct2D, no Electron, no WebView</p>

<p align="center"><img src="docs/nimbo-demo.gif" width="720" alt="Nimbo: music, sound, brightness, batteries, clipboard, file shelf, quick tools, clock, weather and system tabs"></p>

---

## What it is

Nimbo lives as a tiny strip at the top center of your screen. Hover it and it smoothly opens into a panel with 8 action tabs plus a compact `HH:MM · Temp°` Clock &amp; Weather chip in the top-right corner, remembering your last opened tab. Hold right-click or middle-click on the island and flick to trigger a customizable 4-way Quick Wheel. While music plays the strip turns into a mini player, and short alerts (low battery, timer done, song changed) pop out of it.

<sub>Memory: about 25–40 MB RAM (Task Manager / private memory) with the island open, music playing and synced lyrics loaded. CPU: under 0.1% with the mini player and waveform running, close to 0% when idle. Main exe: 1.9 MB. Measured on Windows 11.</sub>

## Install

1. Download `Nimbo-x.y.z-windows-x64.zip` from [Releases](https://github.com/kberkants/nimbo/releases/latest).
2. Unzip it anywhere (for example `Documents\Nimbo`) and run `nimbo.exe`.
3. On the first run a small setup window asks three things: desktop shortcut, start with Windows, show in the Start menu. "Start with Windows" can be changed later from the tray menu or Settings > General; "Cancel setup" closes Nimbo without saving anything. The setup and uninstall windows also work with the keyboard: Tab / arrow keys move the focus, Space switches an option or presses a button, Esc cancels. Enter confirms the setup window; in the uninstall window Enter never removes anything by itself (press Space on the button).
4. Hover the strip at the top of the screen. The gear opens Settings (General and Look); right-click the tray icon to pick the screen, tabs and language.

No installer and no admin rights are needed. Settings are kept in a `data` folder next to the exe. The only things outside it are the shortcuts and the "start with Windows" / app-list entries you chose in setup, and the optional temperature helper (in `Program Files\Nimbo`).

> [!NOTE]
> The exe is not code-signed yet, so Windows SmartScreen may ask once: "More info" > "Run anyway". To check your download, compare `Get-FileHash Nimbo-x.y.z-windows-x64.zip` (PowerShell) with the `.zip.sha256` file next to it in the release.

Requirements: Windows 10 or 11, 64-bit. Nimbo is developed and tested on Windows 11. It should also work on Windows 10 (icons fall back to the built-in Segoe MDL2 Assets font when Segoe Fluent Icons is missing), but that has not been tested on a real Windows 10 PC yet; reports are welcome.

### Uninstall

Right-click the tray icon > **Uninstall Nimbo…** (or Windows Settings > Apps > Installed apps > Nimbo, if you picked "Show in the Start menu" during setup). You can keep or delete your settings; if you installed the optional CPU temperature helper, Windows asks for permission once to remove it. Manual way: quit Nimbo, run `setup-temperature.ps1 -Remove` (if you installed the helper) and delete the Nimbo folder; then remove the shortcuts and turn Nimbo off under Settings > Apps > Startup if you had chosen them. The PawnIO driver installed by the temperature helper stays; remove it from Settings > Apps if you like.

### CPU temperature (optional)

<details>
<summary>Needs a separate admin helper (AMD Ryzen and Intel Core). Everything else works without it.</summary>

Windows does not let normal programs read the CPU temperature, so this part is a separate helper that needs a signed kernel driver ([PawnIO](https://pawnio.eu)). Nimbo itself never runs as admin.

Right-click `setup-temperature.ps1` in the Nimbo folder > **Run with PowerShell**. It asks for admin rights once, installs PawnIO if needed and registers `nimbo-temperature.exe` to start at log-on in `Program Files\Nimbo\`. To undo, run `powershell -ExecutionPolicy Bypass -File setup-temperature.ps1 -Remove` in the Nimbo folder (PawnIO itself stays installed). If winget is missing, install PawnIO from [pawnio.eu](https://pawnio.eu) first. AMD Ryzen and Intel Core CPUs are supported (Intel reads the CPU package sensor). If the temperature does not show up, please open an issue and attach `C:\Program Files\Nimbo\temperature.log`.

</details>

## Features

### Music
- Shows what is playing in any app that reports to Windows: Spotify, YouTube in a browser, desktop players and so on.
- Album art, play / pause / next / previous, drag the progress bar to seek, plus per-app volume control (`−` / slider / `+` / mute / mouse wheel) right in the Music tab.
- Synchronized lyrics via LRCLIB on the right side of the Music tab with a 5-line depth/blur effect and smooth 220 ms scrolling (can be toggled in Music settings).
- A live waveform under the song. It listens only to the app that plays the music, so Discord calls and notification sounds don't move it.
- Long titles scroll.
- One theme color for the whole island: it follows the album cover while music plays, or stays a calm blue-violet. You can pick your own color under Settings > Look.
- Click the album art to bring the playing app to the front; switch between multiple playing sources or pin one from the badge at the bottom of the cover.
- Per-app media ignore list (`muzik_dislanan` in Music settings): exclude specific apps from triggering the island or waveform.

### Sound
- System volume slider (drag or scroll the mouse wheel anywhere on the island), mute.
- Microphone mute with one click.
- Volume and mute for each app that is playing sound.
- Switch the output device (speakers, headset, monitor) without opening Windows settings.

### Brightness
- Change the brightness of external monitors right from the island over DDC/CI, the same way the monitor's own buttons do.
- One slider per monitor, shown with the monitor's real name, plus an "All" slider.
- Blue light filter per monitor (night mode, manual or automatic by sunset / schedule).

### Batteries
- Any Bluetooth device that reports its battery to Windows (headphones, mice, keyboards, controllers).
- Game controllers through Windows (Xbox and compatible).
- Laptop battery.
- Bluetooth LE devices whose battery Windows does not show: read from the device's battery service (cached value).
- Direct readers for wireless gear Windows can't read (only "what is your battery?" questions are sent, never settings):
  - Logitech: Unifying, Lightspeed and Bolt receivers and wired devices (HID++ 2.0).
  - Razer: wireless mice (Viper, DeathAdder, Basilisk, Naga, Cobra, Orochi, Pro Click...) and BlackShark V2 HyperSpeed.
  - CompX-family mice: ATK, VXE, VGN, Lamzu, Pulsar, Attack Shark, Scyrox, Incott... (by brand, not a fixed model list).
  - SteelSeries: Arctis Nova / Arctis headsets, Aerox, Prime and Rival wireless mice.
  - Corsair: Void / HS70 headsets and Bragi devices (HS80, Virtuoso, Slipstream mice and keyboards).
  - Lenovo Legion M410.
- Most of these were written from public protocol notes without the hardware at hand; if yours is missing or wrong, use "Generate battery diagnostic file" in the tray menu.
- **Custom device names:** click any device name in the Batteries tab to rename it inline (persisted in `data\settings.json`).
- Calm notifications at every 10% step (`90% → 20%`), low/critical alerts (`15, 10, 5, 4, 3, 2, 1%`), plus connect/full alerts and an optional post-game charging reminder.

### Clipboard, File Shelf & Local Converter
- Unified top bar: **All / Text / Images / Links · Shelf · Convert**.
- The last 50 texts you copied, plus the last 5 images (images can be turned off in Clipboard settings). Click one to copy it again; search, pin, drag pinned items to reorder, delete one or clear all, and auto-clear unpinned items after a set duration.
- Explorer-style hover preview card on every item, with aspect-ratio-preserving enlarged preview for images.
- Copies made in password managers (KeePass, KeePassXC, 1Password, Bitwarden, LastPass, Dashlane, Enpass) are not recorded; the program list is `pano_dislanan` in `data\settings.json`.
- **Drag-to-split:** dragging a file over the Clipboard tab splits the panel into **Shelf** (left) and **Convert** (right).
- **File shelf:** drop files to hold them temporarily, then drag them out anywhere (a folder, a chat window, an email). Programs, scripts and shortcuts (`exe`, `bat`, `ps1`, `lnk`…) are opened in Explorer instead of being executed.
- **Local Windows converter:** convert images (WIC + PDF), audio/video (WinRT `MediaTranscoder`), and documents (`PdfDocument` + Office COM / LibreOffice) completely offline, with a 15-second draggable output chip on the island when finished.

### Notes
- 6-color square sticky note cards in a 4-card scrollable layout; change any card's color directly from the card.
- One-line natural-language reminders (for example `18:30 call` or `20m break`), saved locally in `data\notes.json`, with optional sound when due.
- Click a note to copy it.

### Quick Tools & Customizable 4-Way Wheel
- 3×3 quick action grid: **Wi-Fi**, **Bluetooth**, **Do Not Disturb** (two-way synced with Windows 11 via COM), **Volume**, **Microphone**, **Screenshot**, **Color Picker**, **Lock Screen**, and **Sleep** (3-second double-click confirmation).
- **4-Way Quick Wheel:** hold right-click or middle-click on the island and flick in any direction (`↑`, `→`, `↓`, `←`) to run an action instantly; customize all 4 directions in **Quick wheel settings**.

### Screenshot & Color Picker
- **Screenshot:** select a region to copy it straight to the clipboard and show a 15-second draggable chip on the island with an optional **Edit** button (Pen, Highlighter, Line, Arrow, Box, Circle, Text, full HSV color palette, opacity slider, Shift-snap, Undo, Clear, Copy, Save).
- **Color Picker:** 7×7 magnifier loupe that copies `#RRGGBB` to the clipboard.

### Clock & Weather
- Open either view anytime from the top-right `HH:MM · Temp°` dual-zone chip.
- **Clock:** digital clock, stopwatch, countdown timer, Pomodoro presets and clickable calendar.
- **Weather:** current weather, hourly / 4-hour / daily forecast for any city (built-in search + "Find my location"), feels-like temperature, humidity, wind and optional °F / mph.

### System
- **Overview / Tasks** toggle: CPU, GPU, memory and network speed with 60-second graphs, GPU temperature, and CPU temperature with the [optional helper](#cpu-temperature-optional).
- **Mini task manager:** open apps sorted by RAM; first `×` sends `WM_CLOSE`, second `×` within 3 seconds force-closes.

## Screenshots

| <img src="docs/kisa.png" width="380" alt="Folded island as a mini player"><br>Folded: mini player | <img src="docs/huzme.png" width="380" alt="Thin light bar pulsing with music"><br>Thin light bar (closed, pulsing with music) |
| :---: | :---: |

<details>
<summary><b>View all screenshots</b></summary>
<br>

| | |
| :---: | :---: |
| <img src="docs/muzik.png" alt="Music"><br>Music | <img src="docs/ses.png" alt="Sound"><br>Sound |
| <img src="docs/parlaklik.png" alt="Brightness"><br>Brightness | <img src="docs/pil.png" alt="Batteries"><br>Batteries |
| <img src="docs/pano.png" alt="Clipboard"><br>Clipboard, Shelf &amp; Converter | <img src="docs/notlar.png" alt="Notes"><br>Notes |
| <img src="docs/sistem.png" alt="System"><br>System | <img src="docs/hizli.png" alt="Quick tools"><br>Quick tools |
| <img src="docs/saat.png" alt="Clock"><br>Timer, stopwatch, clock | <img src="docs/hava.png" alt="Weather"><br>Weather |
| <img src="docs/takvim.png" alt="Calendar"><br>Calendar (click the clock) | <img src="docs/pil-ayar.png" alt="Tab settings"><br>Settings inside each tab |
| <img src="docs/gorunus.png" alt="Colors"><br>Colors and transparency | |

</details>

## Privacy

- No account, no telemetry, no analytics.
- Network requests, and nothing else:
  - [Open-Meteo](https://open-meteo.com) for weather and city search (only the chosen city's coordinates).
  - `api.bigdatacloud.net`, only when you press "Find my location", to turn your coordinates into a city name.
  - [LRCLIB](https://lrclib.net), only when synchronized lyrics are enabled in Music settings, to fetch lyrics for the currently playing track.
  - GitHub, to check for a new Nimbo release. This can be turned off in **Settings > General**; an update is only installed when you click it, and its SHA-256 checksum is verified first.
- Clipboard text history is kept in memory; only pinned items are written to disk. Copied images are saved as temporary files in `data\clipboard-images` (up to 5; turn this off in Clipboard settings).
- All app data is stored next to the program in `data\`.

## Build from source

Requirements: [Rust](https://rustup.rs) 1.85 or newer. The Windows SDK is optional (only used to embed the icon).

```powershell
git clone https://github.com/kberkants/nimbo
cd nimbo
cargo build --release
powershell -File install.ps1            # copies the exe to program\, adds a Start menu shortcut and starts Nimbo
powershell -File install.ps1 -Autostart # same, and start with Windows
```

The source code comments and the file names under `src/island/` are in Turkish; the other file names are in English. `cargo build --release` also builds the temperature helper (`src/bin/nimbo-temperature.rs`). Brand readers live in `src/battery_*.rs` (Logitech, Razer, CompX, SteelSeries, Corsair); a one-off receiver can still be added as one entry in `src/battery_hid.rs`.

## Credits

- CPU temperature method based on [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor); modules from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) (LGPL-2.1+)
- Weather data: [Open-Meteo](https://open-meteo.com)
- Synced lyrics: [LRCLIB](https://lrclib.net)

## License

MIT, see [LICENSE](LICENSE). Third-party parts keep their own licenses, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
