<p align="center"><img src="icons/nimbo-256.png" width="128" alt="Nimbo"></p>

<h1 align="center">Nimbo</h1>

<p align="center">A small, native "dynamic island" for Windows, written in Rust.<br>
Music, volume, brightness, wireless device batteries (Logitech, Razer, SteelSeries, Corsair, Bluetooth...), clipboard, file shelf, timer, weather and system stats in one strip at the top of your screen.</p>

<p align="center">
  <a href="https://github.com/kberkants/nimbo/releases/latest"><img src="https://img.shields.io/github/v/release/kberkants/nimbo?style=flat-square" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?style=flat-square" alt="Windows 10/11 x64">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/kberkants/nimbo?style=flat-square" alt="License"></a>
  <a href="https://github.com/kberkants/nimbo/releases"><img src="https://img.shields.io/github/downloads/kberkants/nimbo/total?style=flat-square" alt="Downloads"></a>
</p>

<p align="center"><a href="#install"><b>Install</b></a> · <a href="#features">Features</a> · <a href="#screenshots">Screenshots</a> · <a href="#privacy">Privacy</a> · <a href="#build-from-source">Build</a></p>

<p align="center"><b>~20 MB RAM</b> &nbsp;·&nbsp; <b>&lt;0.1% CPU</b> &nbsp;·&nbsp; <b>1.6 MB</b> main exe &nbsp;·&nbsp; native Win32 + Direct2D, no Electron, no WebView</p>

<p align="center"><img src="docs/nimbo-demo.gif" width="720" alt="Nimbo: music, sound, brightness, batteries, clipboard, file shelf, clock, weather and system tabs"></p>

---

## What it is

Nimbo lives as a tiny strip at the top center of your screen. Hover it and it smoothly opens into a panel with tabs; move the mouse away and it folds back. While music plays the strip turns into a mini player, and short alerts (low battery, timer done, song changed) pop out of it.

<sub>Memory: about 20 MB RAM with the island open and music playing. CPU: under 0.1% with the mini player and waveform running, close to 0% when idle. Download: about 1 MB zipped. Measured on Windows 11.</sub>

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
- Album art, play / pause / next / previous, drag the progress bar to seek, mute button.
- A live waveform under the song. It listens only to the app that plays the music, so Discord calls and notification sounds don't move it.
- Long titles scroll.
- One theme color for the whole island: it follows the album cover while music plays, or stays a calm blue-violet. You can pick your own color under Settings > Look.
- Click the album art to bring the playing app to the front; switch between multiple playing sources or pin one.
- Per-app media ignore list (`muzik_dislanan` in Music settings): exclude specific apps from triggering the island or waveform.

### Sound
- System volume slider (drag or scroll the mouse wheel anywhere on the island), mute.
- Microphone mute with one click.
- Volume and mute for each app that is playing sound.
- Switch the output device (speakers, headset, monitor) without opening Windows settings.

### Brightness
- Change the brightness of external monitors right from the island over DDC/CI, the same way the monitor's own buttons do.
- One slider per monitor, shown with the monitor's real name, plus an "All" slider.
- Blue light filter per monitor (night mode).
- Quick toggles at the bottom for Wi-Fi, Bluetooth, Mute and Microphone Mute.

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
- Most of these were written from public protocol notes without the hardware at hand; if yours is missing or wrong, use "Request battery support" below.
- Alerts when a device connects, is full, gets low or critical. Optional reminder to charge low devices when you finish a game.

### Clipboard
- The last 50 texts you copied, plus the last 5 images (images can be turned off in the clipboard settings). Click one to copy it again; it stays in place.
- Search, filter by category (**All / Text / Images / Links**), pin important items, drag pinned items to reorder, delete one or clear all. Hover a long or multi-line item to see its full text.
- Optional: unpinned items clear themselves after a time you set (5 minutes up to 24 hours, in the clipboard settings).
- Copies made in password managers (KeePass, KeePassXC, 1Password, Bitwarden, LastPass, Dashlane, Enpass) are not recorded; the program list is `pano_dislanan` in `data\settings.json`.
- Text history stays in memory; only pinned items are saved. Copied images are kept as temporary files (see Privacy).

### Clock
- Timer: type the time, use the arrows or the mouse wheel. Can alert you even in full-screen games.
- Stopwatch.
- Pomodoro mode: focus, break and long break lengths are adjustable.
- Clock with date; click it for a month calendar.
- 24-hour or 12-hour (AM/PM) display, optional seconds.

### File shelf
- Drop a file on the island, then drag it out anywhere (a folder, a chat window, an email).
- Click a file to open it. Programs, scripts and shortcuts (exe, bat, ps1, lnk…) are never run from the shelf: clicking them shows the file in Explorer instead.

### Notes
- Local quick notes and one-line natural-language reminders (for example `18:30 call` or `20m break`), saved locally in `data\notes.json`.
- Click a note to copy it; reminders notify on the island with an optional sound when due.

### Weather
- Current weather and the next hours for any city in the world (built-in city search).
- Feels-like temperature, humidity and wind.
- Optional Fahrenheit and mph.
- Built-in "Find my location" and manual refresh buttons.

### System
- CPU, GPU and memory usage with a 60-second CPU graph.
- GPU temperature, and CPU temperature with the [optional helper](#cpu-temperature-optional) (AMD Ryzen and Intel).
- Live download and upload network speed with a 60-second graph, plus Nimbo's own RAM and CPU usage.

### Everything else
- Put the island on any monitor, or just drag it to another screen.
- Hides in full-screen games (optional), but still shows critical alerts.
- Short pop-ups for song changes, volume changes, Caps Lock / Num Lock, internet drops and returns, plus optional camera and microphone in-use lights.
- Pin button keeps the island open.
- Do not disturb (tray menu or Settings > General): silences pop-ups, song/volume/lock indicators and camera/microphone lights until you turn it off. Critical battery alerts still show. Resets when Nimbo restarts.
- Optional blue light schedule (Brightness tab > Blue light filter > Auto button, or tray menu): switches the filter on between sunset and sunrise at the weather location you chose (falls back to 21:00-07:00 without one), at the night strength you set with the blue light sliders while Auto is on. The Auto button cycles Off / by location / time range; in time-range mode the start and end times appear next to it (use the left/right arrows to move each by 30 minutes).
- "Request battery support (info file)" (tray menu) writes `data\nimbo-destek.txt` and opens its folder. It lists the batteries Nimbo reads, each connected HID device's VID/PID, name and usage pages, and your Bluetooth device names (no serial numbers or device ids; edit out any name you'd rather not share). Attach it to a [battery support request](https://github.com/kberkants/nimbo/issues/new?template=battery-support.yml) for a device Nimbo does not read yet.
- Change background, text and accent colors and the transparency (Settings > Look).
- Island size slider (75–150%, Settings > Look) on top of the automatic per-screen size.
- Optional "Follow Windows theme" (Settings > General): light island when Windows apps use the light theme. Your own colors are kept and come back when it is off.
- Optional thin light bar mode (Settings > General): replaces the folded strip with a minimal glowing edge bar that pulses with music.
- Every tab can be hidden, every feature can be turned off; settings that belong to a tab live inside that tab.
- 8 languages: English, Türkçe, 中文, हिन्दी, Español, العربية, Français, বাংলা. Follows the Windows language by default.
- Starts with Windows if you want (Settings > General).
- Tells you when a new version is out; it is only installed when you click it.

## Screenshots

<img src="docs/kisa.png" width="420" alt="Folded island as a mini player"><br>Folded: mini player

<details>
<summary><b>View all screenshots</b></summary>
<br>

| | |
| :---: | :---: |
| <img src="docs/muzik.png" alt="Music"><br>Music | <img src="docs/ses.png" alt="Sound"><br>Sound |
| <img src="docs/parlaklik.png" alt="Brightness"><br>Brightness | <img src="docs/pil.png" alt="Batteries"><br>Batteries |
| <img src="docs/pano.png" alt="Clipboard"><br>Clipboard | <img src="docs/saat.png" alt="Clock"><br>Timer, stopwatch, clock |
| <img src="docs/hava.png" alt="Weather"><br>Weather | <img src="docs/sistem.png" alt="System"><br>System |
| <img src="docs/takvim.png" alt="Calendar"><br>Calendar (click the clock) | <img src="docs/pil-ayar.png" alt="Tab settings"><br>Settings inside each tab |
| <img src="docs/gorunus.png" alt="Colors"><br>Colors and transparency | |

</details>

## Privacy

- No account, no telemetry, no analytics.
- Network requests, and nothing else:
  - [Open-Meteo](https://open-meteo.com) for weather and city search (only the chosen city's coordinates).
  - api.bigdatacloud.net, only when you press "Find my location", to turn your coordinates into a city name.
  - GitHub, to check for a new Nimbo release. This can be turned off in the System tab settings; an update is only installed when you click it, and its SHA-256 checksum is verified first.
- Clipboard text history is kept in memory; only pinned items are written to disk. Copied images are saved as temporary files in `data\clipboard-images` (up to 5; turn this off in the clipboard settings).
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

## License

MIT, see [LICENSE](LICENSE). Third-party parts keep their own licenses, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
