# Third-party notices

Nimbo itself is MIT licensed (see [LICENSE](LICENSE)). These parts keep their own licenses:

- `modules/AMDFamily17.bin`, `modules/IntelMSR.bin`: PawnIO modules by namazso, from [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules), LGPL-2.1-or-later. See `modules/COPYING` (`LICENSE-PawnIO-module.txt` in the release zip).
- CPU temperature reading method based on [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) (MPL-2.0).
- Wireless battery query formats (`src/battery_*.rs`) were learned from [HaloBattery](https://github.com/HeyOkay/HaloBattery) (MIT), [m410-battery-monitor](https://github.com/Eart123/m410-battery-monitor) (MIT) and [BatTray](https://github.com/MertBak/battray) (MIT, notice below). Razer product ids come from [openrazer](https://github.com/openrazer/openrazer)'s device list (facts only, no code). No code from HeadsetControl or BatteryHub (GPL).

BatTray notice:

> MIT License
>
> Copyright (c) 2026 MertBak
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
