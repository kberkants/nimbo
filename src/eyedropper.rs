//! Ekrandan renk secici (GDI tabanli): tiklanan pikselin #RRGGBB kodunu panoya kopyalar.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{COLORREF, GlobalFree, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, COLORONCOLOR, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush, DIB_RGB_COLORS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FONT_CHARSET, FONT_CLIP_PRECISION,
    FONT_OUTPUT_PRECISION, FONT_QUALITY, FillRect, GetDC, HBITMAP, HDC, HGDIOBJ, InvalidateRect,
    PS_SOLID, ReleaseDC, RoundRect, SRCCOPY, SelectObject, SetBkMode, SetStretchBltMode,
    SetTextColor, StretchBlt, TRANSPARENT,
};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GWLP_USERDATA, IDC_CROSS, IsWindowVisible, LoadCursorW,
    MSG, PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SetForegroundWindow, SetWindowLongPtrW,
    ShowWindow, TranslateMessage, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE,
    WM_NCCREATE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

/// Son secilen renk (`0x00RRGGBB`); yoksa `u32::MAX`.
pub static SON_RENK: AtomicU32 = AtomicU32::new(u32::MAX);
static ACIK: AtomicBool = AtomicBool::new(false);

pub fn hex_bicim(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn piksel_oku(bgra: &[u8], w: u32, h: u32, x: i32, y: i32) -> Option<(u8, u8, u8)> {
    if x < 0 || y < 0 || x as u32 >= w || y as u32 >= h {
        return None;
    }
    let idx = (y as usize * w as usize + x as usize) * 4;
    let p = bgra.get(idx..idx + 3)?;
    Some((p[2], p[1], p[0]))
}

struct Durum {
    w: i32,
    h: i32,
    bgra: Vec<u8>,
    dib_dc: HDC,
    dib_bmp: HBITMAP,
    eski_dib: HGDIOBJ,
    arka_dc: HDC,
    arka_bmp: HBITMAP,
    eski_arka: HGDIOBJ,
    fare: (i32, i32),
    haber: fn(),
}

impl Drop for Durum {
    fn drop(&mut self) {
        unsafe {
            if !self.arka_dc.is_invalid() {
                SelectObject(self.arka_dc, self.eski_arka);
                let _ = DeleteObject(HGDIOBJ(self.arka_bmp.0));
                let _ = DeleteDC(self.arka_dc);
            }
            if !self.dib_dc.is_invalid() {
                SelectObject(self.dib_dc, self.eski_dib);
                let _ = DeleteObject(HGDIOBJ(self.dib_bmp.0));
                let _ = DeleteDC(self.dib_dc);
            }
        }
    }
}

pub fn baslat(ada_hwnd: isize, haber: fn()) {
    if ACIK.swap(true, Ordering::Acquire) {
        return;
    }
    let spawned = std::thread::Builder::new().name("renk-secici".into()).stack_size(256 * 1024).spawn(move || {
        let ada = HWND(ada_hwnd as *mut _);
        let gorunurdu = unsafe { IsWindowVisible(ada).as_bool() };
        unsafe {
            let _ = ShowWindow(ada, SW_HIDE);
        }
        std::thread::sleep(Duration::from_millis(70));
        pencere_ac(haber);
        if gorunurdu {
            unsafe {
                let _ = ShowWindow(ada, SW_SHOWNOACTIVATE);
            }
        }
        ACIK.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        ACIK.store(false, Ordering::Release);
    }
}

fn panoya_kopyala(metin: &str) -> bool {
    let u16: Vec<u16> = metin.encode_utf16().chain(Some(0)).collect();
    let bayt = u16.len() * 2;
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = match GlobalAlloc(GMEM_MOVEABLE, bayt) {
            Ok(h) => {
                let p = GlobalLock(h) as *mut u16;
                if p.is_null() {
                    let _ = GlobalFree(Some(h));
                    false
                } else {
                    std::ptr::copy_nonoverlapping(u16.as_ptr(), p, u16.len());
                    let _ = GlobalUnlock(h);
                    if SetClipboardData(13 /* CF_UNICODETEXT */, Some(windows::Win32::Foundation::HANDLE(h.0))).is_ok() {
                        true
                    } else {
                        let _ = GlobalFree(Some(h));
                        false
                    }
                }
            }
            Err(_) => false,
        };
        let _ = CloseClipboard();
        ok
    }
}

fn pencere_ac(haber: fn()) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return;
        }
        let ekran_dc = GetDC(None);
        let dib_dc = CreateCompatibleDC(Some(ekran_dc));
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: vw,
            biHeight: -vh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(dib_bmp) = CreateDIBSection(Some(ekran_dc), &bi, DIB_RGB_COLORS, &mut ptr, None, 0) else {
            let _ = DeleteDC(dib_dc);
            ReleaseDC(None, ekran_dc);
            return;
        };
        let eski_dib = SelectObject(dib_dc, HGDIOBJ(dib_bmp.0));
        let ok = BitBlt(dib_dc, 0, 0, vw, vh, Some(ekran_dc), vx, vy, SRCCOPY).is_ok();
        let mut bgra = Vec::new();
        if ok && !ptr.is_null() {
            bgra.extend_from_slice(std::slice::from_raw_parts(ptr as *const u8, vw as usize * vh as usize * 4));
        }
        let arka_dc = CreateCompatibleDC(Some(ekran_dc));
        let arka_bmp = CreateCompatibleBitmap(ekran_dc, vw, vh);
        let eski_arka = SelectObject(arka_dc, HGDIOBJ(arka_bmp.0));
        ReleaseDC(None, ekran_dc);
        if !ok || bgra.is_empty() {
            SelectObject(arka_dc, eski_arka);
            let _ = DeleteObject(HGDIOBJ(arka_bmp.0));
            let _ = DeleteDC(arka_dc);
            SelectObject(dib_dc, eski_dib);
            let _ = DeleteObject(HGDIOBJ(dib_bmp.0));
            let _ = DeleteDC(dib_dc);
            return;
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let durum = Box::into_raw(Box::new(Durum {
            w: vw,
            h: vh,
            bgra,
            dib_dc,
            dib_bmp,
            eski_dib,
            arka_dc,
            arka_bmp,
            eski_arka,
            fare: ((pt.x - vx).clamp(0, vw - 1), (pt.y - vy).clamp(0, vh - 1)),
            haber,
        }));

        let ornek = GetModuleHandleW(None).unwrap_or_default();
        let sinif_ad = w!("NimboRenkSecici");
        let sinif = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(isle),
            hInstance: ornek.into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: sinif_ad,
            ..Default::default()
        };
        let _ = RegisterClassW(&sinif);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            sinif_ad,
            w!(""),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            Some(ornek.into()),
            Some(durum as *const core::ffi::c_void),
        );
        let Ok(hwnd) = hwnd else {
            drop(Box::from_raw(durum));
            return;
        };
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        drop(Box::from_raw(durum));
    }
}

unsafe extern "system" fn isle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let cs = &*(lp.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Durum;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let d = &mut *ptr;
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE => {
                let x = (lp.0 as i16) as i32;
                let y = ((lp.0 >> 16) as i16) as i32;
                d.fare = (x.clamp(0, d.w - 1), y.clamp(0, d.h - 1));
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                if let Some((r, g, b)) = piksel_oku(&d.bgra, d.w as u32, d.h as u32, d.fare.0, d.fare.1) {
                    if panoya_kopyala(&hex_bicim(r, g, b)) {
                        SON_RENK.store(((r as u32) << 16) | ((g as u32) << 8) | (b as u32), Ordering::Release);
                        (d.haber)();
                    }
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN if wp.0 == 0x1B /* VK_ESCAPE */ => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
                ciz_arka(d);
                let _ = BitBlt(hdc, 0, 0, d.w, d.h, Some(d.arka_dc), 0, 0, SRCCOPY);
                let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn ciz_arka(d: &Durum) {
    unsafe {
        let dc = d.arka_dc;
        let _ = BitBlt(dc, 0, 0, d.w, d.h, Some(d.dib_dc), 0, 0, SRCCOPY);
        let (fx, fy) = d.fare;
        let (r, g, b) = piksel_oku(&d.bgra, d.w as u32, d.h as u32, fx, fy).unwrap_or((0, 0, 0));
        let (bw, bh) = (156, 86);
        let bx = if fx + 20 + bw <= d.w { fx + 20 } else { (fx - 20 - bw).max(4) };
        let by = if fy + 20 + bh <= d.h { fy + 20 } else { (fy - 20 - bh).max(4) };

        let arka_firca = CreateSolidBrush(COLORREF(0x161412));
        let kenar_kalem = CreatePen(PS_SOLID, 1, COLORREF(0x4a4845));
        let eski_firca = SelectObject(dc, HGDIOBJ(arka_firca.0));
        let eski_kalem = SelectObject(dc, HGDIOBJ(kenar_kalem.0));
        let _ = RoundRect(dc, bx, by, bx + bw, by + bh, 12, 12);

        // 7x7 buyutec (70x70 px)
        let (zx, zy, zs) = (bx + 8, by + 8, 70);
        let _ = SetStretchBltMode(dc, COLORONCOLOR);
        let _ = StretchBlt(dc, zx, zy, zs, zs, Some(d.dib_dc), fx - 3, fy - 3, 7, 7, SRCCOPY);
        let merkez_kalem = CreatePen(PS_SOLID, 1, COLORREF(0xffffff));
        SelectObject(dc, HGDIOBJ(merkez_kalem.0));
        let bos_firca = windows::Win32::Graphics::Gdi::GetStockObject(windows::Win32::Graphics::Gdi::NULL_BRUSH);
        SelectObject(dc, bos_firca);
        let _ = windows::Win32::Graphics::Gdi::Rectangle(dc, zx + 30, zy + 30, zx + 40, zy + 40);

        // secili renk ornegi
        let swatch_firca = CreateSolidBrush(COLORREF(((b as u32) << 16) | ((g as u32) << 8) | (r as u32)));
        let _ = FillRect(dc, &RECT { left: bx + 86, top: by + 10, right: bx + 146, bottom: by + 38 }, swatch_firca);

        // #RRGGBB ve R,G,B yazisi
        let font = CreateFontW(
            15,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            FONT_CHARSET(0),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(0),
            0,
            w!("Segoe UI"),
        );
        let eski_font = SelectObject(dc, HGDIOBJ(font.0));
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, COLORREF(0xffffff));
        let hex = hex_bicim(r, g, b);
        let mut hex_u16: Vec<u16> = hex.encode_utf16().collect();
        let mut r1 = RECT { left: bx + 86, top: by + 42, right: bx + 150, bottom: by + 62 };
        let _ = DrawTextW(dc, &mut hex_u16, &mut r1, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

        let rgb_str = format!("{r},{g},{b}");
        let mut rgb_u16: Vec<u16> = rgb_str.encode_utf16().collect();
        let _ = SetTextColor(dc, COLORREF(0xa8a8b0));
        let mut r2 = RECT { left: bx + 86, top: by + 60, right: bx + 150, bottom: by + 78 };
        let _ = DrawTextW(dc, &mut rgb_u16, &mut r2, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

        SelectObject(dc, eski_font);
        SelectObject(dc, eski_firca);
        SelectObject(dc, eski_kalem);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(swatch_firca.0));
        let _ = DeleteObject(HGDIOBJ(merkez_kalem.0));
        let _ = DeleteObject(HGDIOBJ(kenar_kalem.0));
        let _ = DeleteObject(HGDIOBJ(arka_firca.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_buyuk_harf() {
        assert_eq!(hex_bicim(255, 10, 0), "#FF0A00");
        assert_eq!(hex_bicim(0, 0, 0), "#000000");
    }

    #[test]
    fn piksel_okuma_ve_sinir() {
        // 2x2 BGRA: (10,20,30) ilk piksel, (1,2,3) son piksel
        let buf = vec![30, 20, 10, 255, 0, 0, 0, 255, 0, 0, 0, 255, 3, 2, 1, 255];
        assert_eq!(piksel_oku(&buf, 2, 2, 0, 0), Some((10, 20, 30)));
        assert_eq!(piksel_oku(&buf, 2, 2, 1, 1), Some((1, 2, 3)));
        assert_eq!(piksel_oku(&buf, 2, 2, -1, 0), None);
        assert_eq!(piksel_oku(&buf, 2, 2, 2, 0), None);
    }
}
