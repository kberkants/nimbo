//! Ekran goruntusu alma ve duzenleme araci (kalem, fosforlu, ok, kutu, metin, kopyala, kaydet).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetSystemMetrics, IDC_ARROW, IDC_CROSS, LoadCursorW, MSG, PostQuitMessage,
    RegisterClassW, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SetForegroundWindow, ShowWindow,
    TranslateMessage, WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_OVERLAPPEDWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};
use windows_numerics::Vector2;

use crate::i18n::m;
use crate::settings::gunluk;

static ACIK: AtomicBool = AtomicBool::new(false);

const RENKLER: [u32; 6] = [0xFF453A, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF, 0x1C1C1E];
const KALINLIKLAR: [f32; 3] = [2.0, 4.0, 8.0];
const ARAC_H: f32 = 46.0;
const DUZEN_MIN_W: i32 = 880;
const DUZEN_MIN_H: i32 = 380;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arac {
    Kalem,
    Fosfor,
    Ok,
    Kutu,
    Metin,
}

#[derive(Clone)]
enum Cizim {
    Kalem { noktalar: Vec<(f32, f32)>, renk: u32, kalinlik: f32 },
    Fosfor { noktalar: Vec<(f32, f32)>, renk: u32, kalinlik: f32 },
    Ok { bas: (f32, f32), son: (f32, f32), renk: u32, kalinlik: f32 },
    Kutu { bas: (f32, f32), son: (f32, f32), renk: u32, kalinlik: f32 },
    Metin { yer: (f32, f32), yazi: String, renk: u32, boyut: f32 },
}

struct Yakalanan {
    vx: i32,
    vy: i32,
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

fn renk_f(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        g: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a,
    }
}

fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn icinde(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

/// Tum sanal ekrani 32-bit BGRA olarak yakalar.
fn ekran_yakala() -> Option<Yakalanan> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return None;
        }
        let ekran_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(ekran_dc));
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
        let Ok(bmp) = CreateDIBSection(Some(ekran_dc), &bi, DIB_RGB_COLORS, &mut ptr, None, 0) else {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, ekran_dc);
            return None;
        };
        let eski = SelectObject(mem_dc, HGDIOBJ(bmp.0));
        let ok = BitBlt(mem_dc, 0, 0, vw, vh, Some(ekran_dc), vx, vy, SRCCOPY).is_ok();
        let mut bgra = Vec::new();
        if ok && !ptr.is_null() {
            let len = vw as usize * vh as usize * 4;
            bgra.extend_from_slice(std::slice::from_raw_parts(ptr as *const u8, len));
            // GDI BitBlt alfa baytini 0 birakabilir; Direct2D/PNG icin tam opak yap
            for p in bgra.chunks_exact_mut(4) {
                p[3] = 255;
            }
        }
        SelectObject(mem_dc, eski);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, ekran_dc);
        ok.then_some(Yakalanan { vx, vy, w: vw as u32, h: vh as u32, bgra })
    }
}

/// Yakalanan goruntuden (x, y, w, h) dikdortgenini kirpar.
pub fn kirp(src: &[u8], src_w: u32, src_h: u32, x: u32, y: u32, w: u32, h: u32) -> Option<(u32, u32, Vec<u8>)> {
    if w == 0 || h == 0 || x >= src_w || y >= src_h {
        return None;
    }
    let cw = w.min(src_w - x);
    let ch = h.min(src_h - y);
    let mut out = Vec::with_capacity(cw as usize * ch as usize * 4);
    for row in 0..ch {
        let start = ((y + row) as usize * src_w as usize + x as usize) * 4;
        let end = start + cw as usize * 4;
        out.extend_from_slice(&src[start..end]);
    }
    Some((cw, ch, out))
}

/// Ok ucunun iki kanat noktasini hesaplar.
pub fn ok_ucu(bas: (f32, f32), son: (f32, f32), kalinlik: f32) -> ((f32, f32), (f32, f32)) {
    let dx = son.0 - bas.0;
    let dy = son.1 - bas.1;
    let aci = dy.atan2(dx);
    let boy = (kalinlik * 3.8).clamp(11.0, 28.0);
    let kanat = 0.48;
    let p1 = (son.0 - boy * (aci - kanat).cos(), son.1 - boy * (aci - kanat).sin());
    let p2 = (son.0 - boy * (aci + kanat).cos(), son.1 - boy * (aci + kanat).sin());
    (p1, p2)
}

static ADA_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static SON_YAKALAMA: std::sync::Mutex<Option<(u32, u32, Vec<u8>)>> = std::sync::Mutex::new(None);

fn bgra_panoya_kopyala(w: u32, h: u32, px: &[u8]) -> bool {
    unsafe {
        let hdr_sz = size_of::<BITMAPINFOHEADER>();
        let satir = w as usize * 4;
        let toplam = hdr_sz + satir * h as usize;
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, toplam) else { return false };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            return false;
        }
        let hdr = BITMAPINFOHEADER {
            biSize: hdr_sz as u32,
            biWidth: w as i32,
            biHeight: h as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: (satir * h as usize) as u32,
            ..Default::default()
        };
        std::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, ptr, hdr_sz);
        let dst = std::slice::from_raw_parts_mut(ptr.add(hdr_sz), satir * h as usize);
        for y in 0..h as usize {
            let src_y = h as usize - 1 - y;
            dst[y * satir..(y + 1) * satir].copy_from_slice(&px[src_y * satir..(src_y + 1) * satir]);
        }
        let _ = GlobalUnlock(hmem);
        let mut ok = false;
        if OpenClipboard(None).is_ok() {
            let _ = EmptyClipboard();
            ok = SetClipboardData(8 /* CF_DIB */, Some(windows::Win32::Foundation::HANDLE(hmem.0))).is_ok();
            let _ = CloseClipboard();
        }
        ok
    }
}

/// Son yakalanan ekran goruntusu icin duzenleyici penceresini acar (15 sn cip uzerinden cagirilir).
pub fn duzenleyiciyi_ac_son() {
    let Some((w, h, bgra)) = SON_YAKALAMA.lock().ok().and_then(|g| g.clone()) else { return };
    if ACIK.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("ekran-duzenle".into()).stack_size(1024 * 1024).spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        duzenleyici_ac(w, h, bgra);
        ACIK.store(false, Ordering::Relaxed);
    });
    if spawned.is_err() {
        ACIK.store(false, Ordering::Relaxed);
    }
}

/// Adayi gecici gizleyip tum ekrani yakalar, sonra alan secimi ve duzenleyiciyi acar.
pub fn baslat(ada_hwnd: isize) {
    if ACIK.swap(true, Ordering::Relaxed) {
        return;
    }
    ADA_HWND.store(ada_hwnd, Ordering::Relaxed);
    let spawned = std::thread::Builder::new().name("ekran-goruntusu".into()).stack_size(1024 * 1024).spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let ada = HWND(ada_hwnd as *mut _);
        unsafe {
            let _ = ShowWindow(ada, SW_HIDE);
        }
        std::thread::sleep(Duration::from_millis(140));
        let yak = ekran_yakala();
        unsafe {
            let _ = ShowWindow(ada, SW_SHOWNOACTIVATE);
        }
        if let Some(y) = yak {
            if let Some((kw, kh, kbgra)) = secim_penceresi(&y) {
                drop(y);
                let _ = bgra_panoya_kopyala(kw, kh, &kbgra);
                if let Ok(mut g) = SON_YAKALAMA.lock() {
                    *g = Some((kw, kh, kbgra.clone()));
                }
                if let Ok(wic) = crate::convert::picture::factory() {
                    if let Ok(png) = crate::convert::picture::encode(&wic, kw, kh, &kbgra, crate::convert::picture::Format::Png) {
                        let yol = crate::island::refleks::gecici_png_yolu("nimbo-chip");
                        if std::fs::write(&yol, png).is_ok() {
                            crate::island::refleks::cip_gonder_duzen(ada_hwnd, yol, true, true);
                        }
                    }
                }
            }
        }
        ACIK.store(false, Ordering::Relaxed);
    });
    if let Err(e) = spawned {
        ACIK.store(false, Ordering::Relaxed);
        gunluk(&format!("ekran goruntusu baslatilamadi: {e}"));
    }
}

// ---------------- Alan Secimi ----------------

struct SecimDurum {
    yak: Yakalanan,
    d2d: ID2D1Factory,
    yazi: IDWriteTextFormat,
    rt: Option<ID2D1DCRenderTarget>,
    bmp: Option<ID2D1Bitmap>,
    firca: Option<ID2D1SolidColorBrush>,
    surukle: bool,
    bas: (i32, i32),
    son: (i32, i32),
    sonuc: Option<(u32, u32, Vec<u8>)>,
}

fn secim_penceresi(yak: &Yakalanan) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let yazi = dw
            .CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 13.0, w!("tr"))
            .ok()?;
        let _ = yazi.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
        let _ = yazi.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);

        let durum = Box::into_raw(Box::new(SecimDurum {
            yak: Yakalanan { vx: yak.vx, vy: yak.vy, w: yak.w, h: yak.h, bgra: yak.bgra.clone() },
            d2d,
            yazi,
            rt: None,
            bmp: None,
            firca: None,
            surukle: false,
            bas: (0, 0),
            son: (0, 0),
            sonuc: None,
        }));

        let ornek = GetModuleHandleW(None).unwrap_or_default();
        let sinif_ad = w!("NimboEkranSecim");
        let sinif = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(secim_islemi),
            hInstance: ornek.into(),
            lpszClassName: sinif_ad,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&sinif);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            sinif_ad,
            w!(""),
            WS_POPUP,
            yak.vx,
            yak.vy,
            yak.w as i32,
            yak.h as i32,
            None,
            None,
            Some(ornek.into()),
            Some(durum as *const _),
        ) else {
            drop(Box::from_raw(durum));
            return None;
        };
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let boxed = Box::from_raw(durum);
        boxed.sonuc
    }
}

unsafe extern "system" fn secim_islemi(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
    use windows::Win32::UI::WindowsAndMessaging::{GWLP_USERDATA, GetWindowLongPtrW, SetWindowLongPtrW};

    unsafe {
        if msg == 0x0081 /* WM_NCCREATE */ {
            let cs = &*(lp.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SecimDurum;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let d = &mut *ptr;
        match msg {
            0x0024 /* WM_GETMINMAXINFO */ => {
                let mmi = lp.0 as *mut windows::Win32::UI::WindowsAndMessaging::MINMAXINFO;
                if !mmi.is_null() {
                    (*mmi).ptMinTrackSize.x = DUZEN_MIN_W;
                    (*mmi).ptMinTrackSize.y = DUZEN_MIN_H;
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let x = (lp.0 & 0xffff) as i16 as i32;
                let y = ((lp.0 >> 16) & 0xffff) as i16 as i32;
                d.surukle = true;
                d.bas = (x, y);
                d.son = (x, y);
                SetCapture(hwnd);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE if d.surukle => {
                d.son = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONUP if d.surukle => {
                d.surukle = false;
                let _ = ReleaseCapture();
                let x0 = d.bas.0.min(d.son.0).max(0) as u32;
                let y0 = d.bas.1.min(d.son.1).max(0) as u32;
                let x1 = d.bas.0.max(d.son.0).min(d.yak.w as i32) as u32;
                let y1 = d.bas.1.max(d.son.1).min(d.yak.h as i32) as u32;
                let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
                if w >= 8 && h >= 8 {
                    d.sonuc = kirp(&d.yak.bgra, d.yak.w, d.yak.h, x0, y0, w, h);
                    let _ = DestroyWindow(hwnd);
                } else {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wp.0 == 0x1B /* VK_ESCAPE */ {
                    let _ = DestroyWindow(hwnd);
                } else if wp.0 == 0x0D /* VK_RETURN */ {
                    let pw = GetSystemMetrics(SM_CXSCREEN).max(1) as u32;
                    let ph = GetSystemMetrics(SM_CYSCREEN).max(1) as u32;
                    let px = (-d.yak.vx).max(0) as u32;
                    let py = (-d.yak.vy).max(0) as u32;
                    d.sonuc = kirp(&d.yak.bgra, d.yak.w, d.yak.h, px, py, pw, ph);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if d.rt.is_none() {
                    let props = D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        usage: D2D1_RENDER_TARGET_USAGE_NONE,
                        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
                    };
                    if let Ok(rt) = d.d2d.CreateDCRenderTarget(&props) {
                        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                        d.firca = rt.CreateSolidColorBrush(&renk_f(0xffffff, 1.0), None).ok();
                        let bp = D2D1_BITMAP_PROPERTIES {
                            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                            dpiX: 96.0,
                            dpiY: 96.0,
                        };
                        d.bmp = rt.CreateBitmap(D2D_SIZE_U { width: d.yak.w, height: d.yak.h }, Some(d.yak.bgra.as_ptr() as *const _), d.yak.w * 4, &bp).ok();
                        d.rt = Some(rt);
                    }
                }
                if let (Some(rt), Some(bmp), Some(f)) = (&d.rt, &d.bmp, &d.firca) {
                    let alan = RECT { left: 0, top: 0, right: d.yak.w as i32, bottom: d.yak.h as i32 };
                    if rt.BindDC(hdc, &alan).is_ok() {
                        rt.BeginDraw();
                        let tam = rect_f(0.0, 0.0, d.yak.w as f32, d.yak.h as f32);
                        rt.DrawBitmap(bmp, Some(&tam), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        f.SetColor(&renk_f(0x000000, 0.48));
                        rt.FillRectangle(&tam, f);
                        if d.surukle {
                            let x0 = d.bas.0.min(d.son.0) as f32;
                            let y0 = d.bas.1.min(d.son.1) as f32;
                            let x1 = d.bas.0.max(d.son.0) as f32;
                            let y1 = d.bas.1.max(d.son.1) as f32;
                            let sr = D2D_RECT_F { left: x0, top: y0, right: x1, bottom: y1 };
                            if x1 - x0 > 1.0 && y1 - y0 > 1.0 {
                                rt.DrawBitmap(bmp, Some(&sr), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&sr));
                                f.SetColor(&renk_f(0x8a8ff0, 1.0));
                                rt.DrawRectangle(&sr, f, 2.0, None::<&ID2D1StrokeStyle>);
                                let boyut = format!("{} × {}", (x1 - x0) as u32, (y1 - y0) as u32);
                                let br = rect_f(x0, (y0 - 28.0).max(8.0), 86.0, 22.0);
                                f.SetColor(&renk_f(0x0d0d0f, 0.88));
                                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: br, radiusX: 6.0, radiusY: 6.0 }, f);
                                f.SetColor(&renk_f(0xffffff, 1.0));
                                let u16s: Vec<u16> = boyut.encode_utf16().collect();
                                rt.DrawText(&u16s, &d.yazi, &br, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            }
                        } else {
                            let yazi_m = m("Alan seç · Enter: tam ekran · Esc: iptal");
                            let pw = GetSystemMetrics(SM_CXSCREEN).max(1) as f32;
                            let br = rect_f((-d.yak.vx) as f32 + pw / 2.0 - 160.0, (-d.yak.vy) as f32 + 28.0, 320.0, 30.0);
                            f.SetColor(&renk_f(0x0d0d0f, 0.88));
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: br, radiusX: 9.0, radiusY: 9.0 }, f);
                            f.SetColor(&renk_f(0xffffff, 0.92));
                            let u16s: Vec<u16> = yazi_m.encode_utf16().collect();
                            rt.DrawText(&u16s, &d.yazi, &br, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                        }
                        let _ = rt.EndDraw(None, None);
                    }
                }
                let _ = EndPaint(hwnd, &ps);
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

// ---------------- Duzenleyici ----------------

#[derive(Clone, Copy)]
enum Buton {
    AracSec(Arac),
    RenkSec(u32),
    KalinlikSec(f32),
    GeriAl,
    Temizle,
    Kopyala,
    Kaydet,
}

struct DuzenDurum {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    yazi_fmt: IDWriteTextFormat,
    rt: Option<ID2D1DCRenderTarget>,
    bmp: Option<ID2D1Bitmap>,
    firca: Option<ID2D1SolidColorBrush>,
    kalem_stil: Option<ID2D1StrokeStyle>,
    arac: Arac,
    renk: u32,
    kalinlik: f32,
    cizimler: Vec<Cizim>,
    aktif: Option<Cizim>,
    metin_giris: Option<((f32, f32), String)>,
    bolgeler: Vec<(D2D_RECT_F, Buton)>,
    tuval: D2D_RECT_F,
    fare: (f32, f32),
    durum: Option<(String, Instant)>,
}

impl DuzenDurum {
    fn ekle_veya_bitir_metin(&mut self) {
        if let Some((yer, yazi)) = self.metin_giris.take() {
            if !yazi.trim().is_empty() {
                self.cizimler.push(Cizim::Metin { yer, yazi, renk: self.renk, boyut: (self.kalinlik * 4.5 + 10.0).clamp(16.0, 42.0) });
            }
        }
    }

    fn pencere_to_resim(&self, px: f32, py: f32) -> (f32, f32) {
        let gw = (self.tuval.right - self.tuval.left).max(1.0);
        let gh = (self.tuval.bottom - self.tuval.top).max(1.0);
        (((px - self.tuval.left) / gw * self.w as f32).clamp(0.0, self.w as f32), ((py - self.tuval.top) / gh * self.h as f32).clamp(0.0, self.h as f32))
    }

    fn cizim_uygula(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, c: &Cizim, ox: f32, oy: f32, olcek: f32) {
        unsafe {
            let p = |pt: (f32, f32)| Vector2 { x: ox + pt.0 * olcek, y: oy + pt.1 * olcek };
            match c {
                Cizim::Kalem { noktalar, renk, kalinlik } | Cizim::Fosfor { noktalar, renk, kalinlik } => {
                    let fosfor = matches!(c, Cizim::Fosfor { .. });
                    let k = if fosfor { kalinlik * 3.5 } else { *kalinlik } * olcek;
                    f.SetColor(&renk_f(*renk, if fosfor { 0.35 } else { 1.0 }));
                    if noktalar.len() == 1 {
                        let pt = p(noktalar[0]);
                        rt.FillEllipse(&windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: pt, radiusX: k / 2.0, radiusY: k / 2.0 }, f);
                    } else {
                        for w in noktalar.windows(2) {
                            rt.DrawLine(p(w[0]), p(w[1]), f, k, self.kalem_stil.as_ref());
                        }
                    }
                }
                Cizim::Ok { bas, son, renk, kalinlik } => {
                    let k = kalinlik * olcek;
                    f.SetColor(&renk_f(*renk, 1.0));
                    rt.DrawLine(p(*bas), p(*son), f, k, self.kalem_stil.as_ref());
                    let (u1, u2) = ok_ucu(*bas, *son, *kalinlik);
                    rt.DrawLine(p(*son), p(u1), f, k, self.kalem_stil.as_ref());
                    rt.DrawLine(p(*son), p(u2), f, k, self.kalem_stil.as_ref());
                }
                Cizim::Kutu { bas, son, renk, kalinlik } => {
                    let (a, b) = (p(*bas), p(*son));
                    let r = D2D_RECT_F { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) };
                    f.SetColor(&renk_f(*renk, 1.0));
                    rt.DrawRectangle(&r, f, kalinlik * olcek, None::<&ID2D1StrokeStyle>);
                }
                Cizim::Metin { yer, yazi, renk, boyut } => {
                    if let Ok(fmt) = self.dw.CreateTextFormat(
                        w!("Segoe UI"),
                        None,
                        DWRITE_FONT_WEIGHT_SEMI_BOLD,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        (boyut * olcek).max(8.0),
                        w!("tr"),
                    ) {
                        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
                        let pt = p(*yer);
                        let r = D2D_RECT_F { left: pt.x, top: pt.y, right: pt.x + 2000.0, bottom: pt.y + 400.0 };
                        let u16s: Vec<u16> = yazi.encode_utf16().collect();
                        f.SetColor(&renk_f(0x000000, 0.45));
                        rt.DrawText(&u16s, &fmt, &D2D_RECT_F { left: r.left + 1.0, top: r.top + 1.0, ..r }, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                        f.SetColor(&renk_f(*renk, 1.0));
                        rt.DrawText(&u16s, &fmt, &r, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
        }
    }

    /// 1:1 cozunurlukte arka plan resmi + tum cizimleri birlestirip BGRA dondurur.
    fn birlestir(&self) -> Option<Vec<u8>> {
        unsafe {
            let ekran_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(ekran_dc));
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.w as i32,
                biHeight: -(self.h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(Some(ekran_dc), &bi, DIB_RGB_COLORS, &mut ptr, None, 0) else {
                let _ = DeleteDC(mem_dc);
                ReleaseDC(None, ekran_dc);
                return None;
            };
            let eski = SelectObject(mem_dc, HGDIOBJ(dib.0));
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let mut out = None;
            if let Ok(rt) = self.d2d.CreateDCRenderTarget(&props) {
                let bp = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                if let (Ok(bmp), Ok(f)) = (
                    rt.CreateBitmap(D2D_SIZE_U { width: self.w, height: self.h }, Some(self.bgra.as_ptr() as *const _), self.w * 4, &bp),
                    rt.CreateSolidColorBrush(&renk_f(0xffffff, 1.0), None),
                ) {
                    let alan = RECT { left: 0, top: 0, right: self.w as i32, bottom: self.h as i32 };
                    if rt.BindDC(mem_dc, &alan).is_ok() {
                        rt.BeginDraw();
                        let tam = rect_f(0.0, 0.0, self.w as f32, self.h as f32);
                        rt.DrawBitmap(&bmp, Some(&tam), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        for c in &self.cizimler {
                            self.cizim_uygula(&rt, &f, c, 0.0, 0.0, 1.0);
                        }
                        if rt.EndDraw(None, None).is_ok() && !ptr.is_null() {
                            let len = self.w as usize * self.h as usize * 4;
                            let mut px = std::slice::from_raw_parts(ptr as *const u8, len).to_vec();
                            for p in px.chunks_exact_mut(4) {
                                p[3] = 255;
                            }
                            out = Some(px);
                        }
                    }
                }
            }
            SelectObject(mem_dc, eski);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, ekran_dc);
            out
        }
    }

    fn panoya_kopyala(&mut self) {
        self.ekle_veya_bitir_metin();
        let Some(px) = self.birlestir() else { return };
        if bgra_panoya_kopyala(self.w, self.h, &px) {
            self.durum = Some((format!("{} ✓", m("Kopyalandı")), Instant::now()));
            if let Ok(wic) = crate::convert::picture::factory() {
                if let Ok(png) = crate::convert::picture::encode(&wic, self.w, self.h, &px, crate::convert::picture::Format::Png) {
                    let yol = crate::island::refleks::gecici_png_yolu("nimbo-chip");
                    if std::fs::write(&yol, png).is_ok() {
                        crate::island::refleks::cip_gonder(ADA_HWND.load(Ordering::Relaxed), yol, true);
                    }
                }
            }
        }
    }

    fn dosyaya_kaydet(&mut self) {
        self.ekle_veya_bitir_metin();
        let Some(px) = self.birlestir() else { return };
        let Ok(wic) = crate::convert::picture::factory() else { return };
        let Ok(png) = crate::convert::picture::encode(&wic, self.w, self.h, &px, crate::convert::picture::Format::Png) else { return };
        let klasor = kayit_klasoru();
        let _ = std::fs::create_dir_all(&klasor);
        let t = unsafe { GetLocalTime() };
        let ad = format!("nimbo-{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let yol = crate::convert::free_name(&klasor, &ad, "png", |p| p.exists());
        if std::fs::write(&yol, png).is_ok() {
            self.durum = Some((format!("{} ✓", m("Kaydedildi")), Instant::now()));
            crate::island::refleks::cip_gonder(ADA_HWND.load(Ordering::Relaxed), yol, false);
        }
    }
}

fn kayit_klasoru() -> PathBuf {
    if let Some(p) = std::env::var_os("USERPROFILE") {
        let res = PathBuf::from(p).join("Pictures").join("Nimbo");
        return res;
    }
    crate::settings::veri_klasoru().join("screenshots")
}

fn duzenleyici_ac(w: u32, h: u32, bgra: Vec<u8>) {
    unsafe {
        let d2d: ID2D1Factory = match D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) {
            Ok(f) => f,
            Err(_) => return,
        };
        let dw: IDWriteFactory = match DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) {
            Ok(f) => f,
            Err(_) => return,
        };
        let Ok(yazi_fmt) = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 12.0, w!("tr")) else { return };
        let _ = yazi_fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
        let _ = yazi_fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = yazi_fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        let kalem_stil = d2d
            .CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 2.0,
                    ..Default::default()
                },
                None,
            )
            .ok();

        let sw = GetSystemMetrics(SM_CXSCREEN).max(800);
        let sh = GetSystemMetrics(SM_CYSCREEN).max(600);
        let max_w = (sw as f32 * 0.88) as i32;
        let max_h = (sh as f32 * 0.85) as i32;
        let win_w = (w as i32 + 40).clamp(DUZEN_MIN_W.min(max_w), max_w);
        let win_h = (h as i32 + ARAC_H as i32 + 64).clamp(DUZEN_MIN_H.min(max_h), max_h);
        let win_x = (sw - win_w) / 2;
        let win_y = (sh - win_h) / 2;

        let durum = Box::into_raw(Box::new(DuzenDurum {
            w,
            h,
            bgra,
            d2d,
            dw,
            yazi_fmt,
            rt: None,
            bmp: None,
            firca: None,
            kalem_stil,
            arac: Arac::Kalem,
            renk: RENKLER[0],
            kalinlik: KALINLIKLAR[1],
            cizimler: Vec::new(),
            aktif: None,
            metin_giris: None,
            bolgeler: Vec::new(),
            tuval: rect_f(0.0, ARAC_H, 1.0, 1.0),
            fare: (-1.0, -1.0),
            durum: None,
        }));

        let ornek = GetModuleHandleW(None).unwrap_or_default();
        let sinif_ad = w!("NimboEkranDuzenle");
        let sinif = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(duzen_islemi),
            hInstance: ornek.into(),
            lpszClassName: sinif_ad,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&sinif);
        let baslik: Vec<u16> = format!("Nimbo · {}", m("Ekran görüntüsü")).encode_utf16().chain(Some(0)).collect();
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_APPWINDOW,
            sinif_ad,
            PCWSTR(baslik.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            win_x,
            win_y,
            win_w,
            win_h,
            None,
            None,
            Some(ornek.into()),
            Some(durum as *const _),
        ) else {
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

unsafe extern "system" fn duzen_islemi(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
    use windows::Win32::UI::WindowsAndMessaging::{GWLP_USERDATA, GetWindowLongPtrW, SetWindowLongPtrW};

    unsafe {
        if msg == 0x0081 /* WM_NCCREATE */ {
            let cs = &*(lp.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DuzenDurum;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let d = &mut *ptr;
        match msg {
            0x0024 /* WM_GETMINMAXINFO */ => {
                let mmi = lp.0 as *mut windows::Win32::UI::WindowsAndMessaging::MINMAXINFO;
                if !mmi.is_null() {
                    (*mmi).ptMinTrackSize.x = DUZEN_MIN_W;
                    (*mmi).ptMinTrackSize.y = DUZEN_MIN_H;
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let x = (lp.0 & 0xffff) as i16 as f32;
                let y = ((lp.0 >> 16) & 0xffff) as i16 as f32;
                if let Some(&(_, b)) = d.bolgeler.iter().find(|(r, _)| icinde(r, x, y)) {
                    match b {
                        Buton::AracSec(a) => {
                            d.ekle_veya_bitir_metin();
                            d.arac = a;
                        }
                        Buton::RenkSec(c) => d.renk = c,
                        Buton::KalinlikSec(k) => d.kalinlik = k,
                        Buton::GeriAl => {
                            if d.metin_giris.is_some() {
                                d.metin_giris = None;
                            } else {
                                d.cizimler.pop();
                            }
                        }
                        Buton::Temizle => {
                            d.metin_giris = None;
                            d.cizimler.clear();
                        }
                        Buton::Kopyala => d.panoya_kopyala(),
                        Buton::Kaydet => d.dosyaya_kaydet(),
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    return LRESULT(0);
                }
                if icinde(&d.tuval, x, y) {
                    let pt = d.pencere_to_resim(x, y);
                    if d.arac == Arac::Metin {
                        d.ekle_veya_bitir_metin();
                        d.metin_giris = Some((pt, String::new()));
                    } else {
                        d.ekle_veya_bitir_metin();
                        d.aktif = Some(match d.arac {
                            Arac::Kalem => Cizim::Kalem { noktalar: vec![pt], renk: d.renk, kalinlik: d.kalinlik },
                            Arac::Fosfor => Cizim::Fosfor { noktalar: vec![pt], renk: d.renk, kalinlik: d.kalinlik },
                            Arac::Ok => Cizim::Ok { bas: pt, son: pt, renk: d.renk, kalinlik: d.kalinlik },
                            Arac::Kutu => Cizim::Kutu { bas: pt, son: pt, renk: d.renk, kalinlik: d.kalinlik },
                            Arac::Metin => unreachable!(),
                        });
                        SetCapture(hwnd);
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lp.0 & 0xffff) as i16 as f32;
                let y = ((lp.0 >> 16) & 0xffff) as i16 as f32;
                d.fare = (x, y);
                if d.aktif.is_some() {
                    let pt = d.pencere_to_resim(x, y);
                    if let Some(c) = &mut d.aktif {
                        match c {
                            Cizim::Kalem { noktalar, .. } | Cizim::Fosfor { noktalar, .. } => {
                                if noktalar.last().is_none_or(|p| (p.0 - pt.0).hypot(p.1 - pt.1) >= 1.5) {
                                    noktalar.push(pt);
                                }
                            }
                            Cizim::Ok { son, .. } | Cizim::Kutu { son, .. } => *son = pt,
                            Cizim::Metin { .. } => {}
                        }
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if y <= ARAC_H {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if let Some(c) = d.aktif.take() {
                    let _ = ReleaseCapture();
                    d.cizimler.push(c);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some((_, yazi)) = &mut d.metin_giris {
                    let ch = char::from_u32(wp.0 as u32).unwrap_or('\0');
                    match ch {
                        '\r' => d.ekle_veya_bitir_metin(),
                        '\x08' => {
                            yazi.pop();
                        }
                        '\x1b' => {
                            d.metin_giris = None;
                        }
                        c if !c.is_control() => yazi.push(c),
                        _ => {}
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                if ctrl && wp.0 == 'Z' as usize {
                    if d.metin_giris.is_some() {
                        d.metin_giris = None;
                    } else {
                        d.cizimler.pop();
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if ctrl && wp.0 == 'C' as usize {
                    d.panoya_kopyala();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if ctrl && wp.0 == 'S' as usize {
                    d.dosyaya_kaydet();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if wp.0 == 0x1B && d.metin_giris.is_some() {
                    d.metin_giris = None;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let (cw, ch) = ((rc.right - rc.left).max(1) as f32, (rc.bottom - rc.top).max(1) as f32);
                if d.rt.is_none() {
                    let props = D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        usage: D2D1_RENDER_TARGET_USAGE_NONE,
                        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
                    };
                    if let Ok(rt) = d.d2d.CreateDCRenderTarget(&props) {
                        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                        d.firca = rt.CreateSolidColorBrush(&renk_f(0xffffff, 1.0), None).ok();
                        let bp = D2D1_BITMAP_PROPERTIES {
                            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                            dpiX: 96.0,
                            dpiY: 96.0,
                        };
                        d.bmp = rt.CreateBitmap(D2D_SIZE_U { width: d.w, height: d.h }, Some(d.bgra.as_ptr() as *const _), d.w * 4, &bp).ok();
                        d.rt = Some(rt);
                    }
                }
                if let (Some(rt), Some(bmp), Some(f)) = (&d.rt.clone(), &d.bmp.clone(), &d.firca.clone()) {
                    if rt.BindDC(hdc, &rc).is_ok() {
                        rt.BeginDraw();
                        rt.Clear(Some(&renk_f(0x141418, 1.0)));
                        // ust arac cubugu
                        f.SetColor(&renk_f(0x1e1e24, 1.0));
                        rt.FillRectangle(&rect_f(0.0, 0.0, cw, ARAC_H), f);
                        d.bolgeler.clear();
                        let mut bx = 10.0;
                        for (arac, ad) in [
                            (Arac::Kalem, m("Kalem")),
                            (Arac::Fosfor, m("Fosforlu")),
                            (Arac::Ok, m("Ok")),
                            (Arac::Kutu, m("Kutu")),
                            (Arac::Metin, m("Metin")),
                        ] {
                            let bw = (ad.chars().count() as f32 * 7.2 + 16.0).clamp(44.0, 96.0);
                            let r = rect_f(bx, 8.0, bw, 30.0);
                            let sec = d.arac == arac;
                            let ust = icinde(&r, d.fare.0, d.fare.1);
                            f.SetColor(&renk_f(if sec { 0x8a8ff0 } else { 0xffffff }, if sec { 0.35 } else if ust { 0.14 } else { 0.07 }));
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 7.0, radiusY: 7.0 }, f);
                            f.SetColor(&renk_f(0xffffff, if sec || ust { 1.0 } else { 0.72 }));
                            let u16s: Vec<u16> = ad.encode_utf16().collect();
                            rt.DrawText(&u16s, &d.yazi_fmt, &r, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            d.bolgeler.push((r, Buton::AracSec(arac)));
                            bx += bw + 5.0;
                        }
                        bx += 6.0;
                        for &c in &RENKLER {
                            let r = rect_f(bx, 13.0, 20.0, 20.0);
                            let sec = d.renk == c;
                            f.SetColor(&renk_f(c, 1.0));
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 10.0, radiusY: 10.0 }, f);
                            f.SetColor(&renk_f(0xffffff, if sec { 1.0 } else { 0.25 }));
                            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 10.0, radiusY: 10.0 }, f, if sec { 2.0 } else { 1.0 }, None::<&ID2D1StrokeStyle>);
                            d.bolgeler.push((rect_f(bx - 2.0, 8.0, 24.0, 30.0), Buton::RenkSec(c)));
                            bx += 24.0;
                        }
                        bx += 6.0;
                        for (k, nokta) in [(KALINLIKLAR[0], 3.0f32), (KALINLIKLAR[1], 5.0), (KALINLIKLAR[2], 8.0)] {
                            let r = rect_f(bx, 11.0, 24.0, 24.0);
                            let sec = (d.kalinlik - k).abs() < 0.1;
                            f.SetColor(&renk_f(0xffffff, if sec { 0.22 } else { 0.06 }));
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 6.0, radiusY: 6.0 }, f);
                            f.SetColor(&renk_f(0xffffff, if sec { 1.0 } else { 0.6 }));
                            rt.FillEllipse(&windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { point: Vector2 { x: bx + 12.0, y: 23.0 }, radiusX: nokta / 2.0, radiusY: nokta / 2.0 }, f);
                            d.bolgeler.push((r, Buton::KalinlikSec(k)));
                            bx += 27.0;
                        }
                        // sag dugmeler: Geri al, Temizle, Kopyala, Kaydet
                        let mut sx = cw - 10.0;
                        for (btn, ad, vurgu_mu) in [
                            (Buton::Kaydet, m("Kaydet"), true),
                            (Buton::Kopyala, m("Kopyala"), false),
                            (Buton::Temizle, m("Temizle"), false),
                            (Buton::GeriAl, m("Geri al"), false),
                        ] {
                            let bw = (ad.chars().count() as f32 * 7.2 + 18.0).clamp(52.0, 100.0);
                            sx -= bw;
                            let r = rect_f(sx, 8.0, bw, 30.0);
                            let ust = icinde(&r, d.fare.0, d.fare.1);
                            f.SetColor(&renk_f(if vurgu_mu { 0x8a8ff0 } else { 0xffffff }, if vurgu_mu { if ust { 1.0 } else { 0.85 } } else if ust { 0.16 } else { 0.08 }));
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 7.0, radiusY: 7.0 }, f);
                            f.SetColor(&renk_f(if vurgu_mu { 0x0d0d0f } else { 0xffffff }, 1.0));
                            let u16s: Vec<u16> = ad.encode_utf16().collect();
                            rt.DrawText(&u16s, &d.yazi_fmt, &r, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            d.bolgeler.push((r, btn));
                            sx -= 6.0;
                        }
                        if let Some((msg_t, t0)) = &d.durum {
                            if t0.elapsed() < Duration::from_secs(3) && sx > bx + 80.0 {
                                let sr = rect_f(bx + 8.0, 8.0, sx - bx - 12.0, 30.0);
                                f.SetColor(&renk_f(0x2fd6a0, 1.0));
                                let u16s: Vec<u16> = msg_t.encode_utf16().collect();
                                rt.DrawText(&u16s, &d.yazi_fmt, &sr, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                            }
                        }

                        // resim tuvali
                        let (pad, top_y) = (16.0, ARAC_H + 12.0);
                        let alan_w = (cw - pad * 2.0).max(1.0);
                        let alan_h = (ch - top_y - pad).max(1.0);
                        let olcek = (alan_w / d.w as f32).min(alan_h / d.h as f32).min(1.0);
                        let rw = d.w as f32 * olcek;
                        let rh = d.h as f32 * olcek;
                        let rx = (cw - rw) / 2.0;
                        let ry = top_y + (alan_h - rh) / 2.0;
                        d.tuval = rect_f(rx, ry, rw, rh);
                        rt.PushAxisAlignedClip(&d.tuval, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                        rt.DrawBitmap(bmp, Some(&d.tuval), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        for c in &d.cizimler {
                            d.cizim_uygula(rt, f, c, rx, ry, olcek);
                        }
                        if let Some(c) = &d.aktif {
                            d.cizim_uygula(rt, f, c, rx, ry, olcek);
                        }
                        if let Some((yer, yazi)) = &d.metin_giris {
                            let onizleme = Cizim::Metin { yer: *yer, yazi: format!("{yazi}|"), renk: d.renk, boyut: (d.kalinlik * 4.5 + 10.0).clamp(16.0, 42.0) };
                            d.cizim_uygula(rt, f, &onizleme, rx, ry, olcek);
                        }
                        rt.PopAxisAlignedClip();
                        let _ = rt.EndDraw(None, None);
                    }
                }
                let _ = EndPaint(hwnd, &ps);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kirpma_dogru_pikselleri_alir() {
        let mut src = vec![0u8; 4 * 4 * 4];
        // (2, 1) pikseli: kirmizi
        let idx = (1 * 4 + 2) * 4;
        src[idx..idx + 4].copy_from_slice(&[10, 20, 30, 255]);
        let (w, h, out) = kirp(&src, 4, 4, 2, 1, 2, 2).unwrap();
        assert_eq!((w, h, out.len()), (2, 2, 16));
        assert_eq!(&out[0..4], &[10, 20, 30, 255]);
        assert!(kirp(&src, 4, 4, 5, 0, 1, 1).is_none());
    }

    #[test]
    fn ok_ucu_simetrik_kanatlar_uretir() {
        let (p1, p2) = ok_ucu((0.0, 0.0), (100.0, 0.0), 4.0);
        assert!(p1.0 < 100.0 && p2.0 < 100.0);
        assert!((p1.0 - p2.0).abs() < 0.01);
        assert!((p1.1 + p2.1).abs() < 0.01);
    }
}
