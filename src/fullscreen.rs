//! Oyun ya da tam ekran algilama.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect};

/// Baslik cubugu olan pencere (buyutulmus tarayici vb.) oyun degildir; tam ekran oyunlarda baslik cubugu olmaz.
const WS_CAPTION: u32 = 0x00C0_0000;

const MASAUSTU: &[&str] = &["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// On plandaki pencere (buyutulmus ya da tam ekran) adanin ekranini kapliyor mu? Masaustu sayilmaz.
pub fn ekrani_kapliyor(kendi: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, IsZoomed};
    unsafe {
        let on = GetForegroundWindow();
        if on.0.is_null() || on == kendi || !IsWindowVisible(on).as_bool() || IsIconic(on).as_bool() {
            return false;
        }
        let mut ad = [0u16; 64];
        let n = GetClassNameW(on, &mut ad);
        let ad = String::from_utf16_lossy(&ad[..n.max(0) as usize]);
        if MASAUSTU.contains(&ad.as_str()) {
            return false;
        }
        let m = MonitorFromWindow(on, MONITOR_DEFAULTTONEAREST);
        if m != MonitorFromWindow(kendi, MONITOR_DEFAULTTONEAREST) {
            return false;
        }
        if IsZoomed(on).as_bool() {
            return true;
        }
        let mut r = RECT::default();
        if GetWindowRect(on, &mut r).is_err() {
            return false;
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut mi).as_bool() {
            return false;
        }
        let e = mi.rcWork;
        r.left <= e.left + 8 && r.top <= e.top + 8 && r.right >= e.right - 8 && r.bottom >= e.bottom - 8
    }
}

/// Tam ekran bir oyun ya da uygulama on planda mi?
pub fn tam_ekranda_mi(kendi: HWND) -> bool {
    unsafe {
        if let Ok(d) = SHQueryUserNotificationState() {
            if d == QUNS_BUSY || d == QUNS_RUNNING_D3D_FULL_SCREEN || d == QUNS_PRESENTATION_MODE {
                return true;
            }
        }
        let on = GetForegroundWindow();
        if on.0.is_null() || on == kendi {
            return false;
        }
        let mut ad = [0u16; 64];
        let n = GetClassNameW(on, &mut ad);
        let ad = String::from_utf16_lossy(&ad[..n.max(0) as usize]);
        if MASAUSTU.contains(&ad.as_str()) {
            return false;
        }
        if GetWindowLongW(on, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(on, &mut r).is_err() {
            return false;
        }
        let m = MonitorFromWindow(on, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut mi).as_bool() {
            return false;
        }
        let e = mi.rcMonitor;
        r.left <= e.left && r.top <= e.top && r.right >= e.right && r.bottom >= e.bottom
    }
}
