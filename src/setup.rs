//! Ilk acilista cikan kurulum penceresi: koyu, Nimbo gorunumunde; masaustu kisayolu, Windows ile baslama, Baslat menusu.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, HBRUSH, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, GetKeyState, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx, GetClientRect, GetMessageW, GetSystemMetrics, IDC_ARROW,
    IDC_HAND, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, LoadCursorW, LoadImageW, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SetCursor,
    SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_CAPTION, WS_EX_TOPMOST, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, Copy)]
pub struct Secim {
    pub masaustu: bool,
    pub baslangic: bool,
    pub baslat: bool,
}

/// Pencerenin icerigi: baslik, kartlar (acma-kapama), iki dugme. Kurulum ve kaldirma ayni gorunumu kullanir.
struct Icerik {
    pencere: &'static str,
    baslik: &'static str,
    alt: &'static str,
    kartlar: Vec<(&'static str, &'static str)>,
    not: &'static str,
    iptal: &'static str,
    tamam: &'static str,
    tehlike: bool,
}

// pencerenin mantiksal genisligi (96 dpi)
const G: f32 = 560.0;

fn dugme_y(n: usize, not: bool) -> f32 {
    132.0 + n as f32 * 88.0 + if not { 44.0 } else { 0.0 }
}

fn yukseklik(n: usize, not: bool) -> f32 {
    dugme_y(n, not) + 54.0
}

const WM_MOUSELEAVE: u32 = 0x02A3;

// renkler
const ZEMIN: u32 = 0x121217;
const KART: u32 = 0x1c1c24;
const KART_UST: u32 = 0x24242e;
const BEYAZ: u32 = 0xf4f4f8;
const GRI: u32 = 0x9a9aa8;
const VURGU: u32 = 0x6f7dff;
const KAPALI: u32 = 0x3b3b48;

struct Durum {
    d2d: ID2D1Factory,
    baslik: IDWriteTextFormat,
    alt: IDWriteTextFormat,
    not: IDWriteTextFormat,
    kart_baslik: IDWriteTextFormat,
    kart_alt: IDWriteTextFormat,
    dugme: IDWriteTextFormat,
}

thread_local! {
    static DURUM: RefCell<Option<Durum>> = const { RefCell::new(None) };
    static SECIM: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    static ICERIK: RefCell<Option<Icerik>> = const { RefCell::new(None) };
    static IPTAL: Cell<bool> = const { Cell::new(true) };
    static KAPANDI: Cell<bool> = const { Cell::new(false) };
    static UZERINDE: Cell<i32> = const { Cell::new(-1) };
    static IZLE: Cell<bool> = const { Cell::new(false) };
    static BASILAN: Cell<i32> = const { Cell::new(-1) };
    /// Klavyeyle secili oge (kartlar, sonra Iptal ve Tamam); -1: yok
    static ODAK: Cell<i32> = const { Cell::new(-1) };
}

fn renk(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((c >> 16) & 0xff) as f32 / 255.0, g: ((c >> 8) & 0xff) as f32 / 255.0, b: (c & 0xff) as f32 / 255.0, a }
}

fn dik(x: f32, y: f32, g: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + g, bottom: y + h }
}

fn icinde(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

/// Tiklanabilir alanlar (mantiksal px): 0..n-1 secenek kartlari, n iptal, n+1 tamam.
fn alanlar() -> Vec<D2D_RECT_F> {
    let (n, not) = ICERIK.with(|i| i.borrow().as_ref().map(|c| (c.kartlar.len(), !c.not.is_empty())).unwrap_or((0, false)));
    let mut v: Vec<D2D_RECT_F> = (0..n).map(|i| dik(36.0, 132.0 + i as f32 * 88.0, G - 72.0, 76.0)).collect();
    let y = dugme_y(n, not);
    v.push(dik(36.0, y, 190.0, 40.0));
    v.push(dik(G - 36.0 - 150.0, y, 150.0, 40.0));
    v
}

fn bicim(dw: &IDWriteFactory, kalinlik: DWRITE_FONT_WEIGHT, boyut: f32, hiza: DWRITE_TEXT_ALIGNMENT, sarma: bool) -> Option<IDWriteTextFormat> {
    unsafe {
        let f = dw
            .CreateTextFormat(
                w!("Segoe UI"),
                None,
                kalinlik,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                boyut,
                &HSTRING::from(crate::i18n::DILLER[crate::i18n::su_an()].0),
            )
            .ok()?;
        if !sarma {
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
        }
        f.SetTextAlignment(hiza).ok()?;
        if !sarma {
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER).ok()?;
        }
        Some(f)
    }
}

fn kur() -> Option<Durum> {
    unsafe {
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        Some(Durum {
            baslik: bicim(&dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, 27.0, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            alt: bicim(&dw, DWRITE_FONT_WEIGHT_NORMAL, 14.5, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
            not: bicim(&dw, DWRITE_FONT_WEIGHT_NORMAL, 12.5, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
            kart_baslik: bicim(&dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, 16.0, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            kart_alt: bicim(&dw, DWRITE_FONT_WEIGHT_NORMAL, 13.0, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            dugme: bicim(&dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, 15.0, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
            d2d,
        })
    }
}

unsafe fn ciz(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let olcek = (GetDpiForWindow(hwnd) as f32 / 96.0).max(1.0);
        DURUM.with(|d| {
            let d = d.borrow();
            let Some(d) = d.as_ref() else { return };
            let ozellik = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0 * olcek,
                dpiY: 96.0 * olcek,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let Ok(rt) = d.d2d.CreateDCRenderTarget(&ozellik) else { return };
            let mut alan = RECT::default();
            let _ = GetClientRect(hwnd, &mut alan);
            if rt.BindDC(hdc, &alan).is_err() {
                return;
            }
            let Ok(f) = rt.CreateSolidColorBrush(&renk(BEYAZ, 1.0), None) else { return };
            let secim = SECIM.with(|s| s.borrow().clone());
            let ust = UZERINDE.get();
            let a = alanlar();
            let ic = ICERIK.with(|i| i.borrow().as_ref().map(|c| (c.baslik, c.alt, c.kartlar.clone(), c.not, c.iptal, c.tamam, c.tehlike)));
            let Some((c_baslik, c_alt, kartlar, c_not, c_iptal, c_tamam, tehlike)) = ic else { return };
            let n = kartlar.len();

            let yaz = |rt: &ID2D1DCRenderTarget, s: &str, b: &IDWriteTextFormat, r: D2D_RECT_F, c: u32| {
                f.SetColor(&renk(c, 1.0));
                let t: Vec<u16> = s.encode_utf16().collect();
                rt.DrawText(&t, b, &r, &f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            };
            let dolu = |rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, c: u32| {
                f.SetColor(&renk(c, 1.0));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, &f);
            };

            rt.BeginDraw();
            rt.Clear(Some(&renk(ZEMIN, 1.0)));

            // ust: ikon yeri (GDI ile sonra cizilir), baslik ve aciklama
            yaz(&rt, c_baslik, &d.baslik, dik(112.0, 30.0, G - 148.0, 40.0), BEYAZ);
            yaz(&rt, c_alt, &d.alt, dik(112.0, 74.0, G - 148.0, 44.0), GRI);

            // secenek kartlari
            for (i, (baslik, alt)) in kartlar.iter().enumerate() {
                let r = a[i];
                dolu(&rt, r, 14.0, if ust == i as i32 { KART_UST } else { KART });
                yaz(&rt, baslik, &d.kart_baslik, dik(r.left + 22.0, r.top + 14.0, r.right - r.left - 110.0, 26.0), BEYAZ);
                yaz(&rt, alt, &d.kart_alt, dik(r.left + 22.0, r.top + 42.0, r.right - r.left - 110.0, 22.0), GRI);
                // anahtar
                let acik = secim[i];
                let (tg, th) = (48.0, 26.0);
                let tr = dik(r.right - 22.0 - tg, r.top + (r.bottom - r.top - th) / 2.0, tg, th);
                dolu(&rt, tr, th / 2.0, if acik { VURGU } else { KAPALI });
                let kx = if acik { tr.right - th / 2.0 } else { tr.left + th / 2.0 };
                f.SetColor(&renk(0xffffff, 1.0));
                rt.FillEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { x: kx, y: tr.top + th / 2.0 }, radiusX: 9.5, radiusY: 9.5 }, &f);
            }

            if !c_not.is_empty() {
                yaz(&rt, c_not, &d.not, dik(40.0, 132.0 + n as f32 * 88.0 + 2.0, G - 80.0, 38.0), GRI);
            }

            // dugmeler
            let iptal = a[n];
            dolu(&rt, iptal, 12.0, if ust == n as i32 { KART_UST } else { KART });
            yaz(&rt, c_iptal, &d.dugme, iptal, if ust == n as i32 { BEYAZ } else { GRI });
            let bitir = a[n + 1];
            let (r0, r1) = if tehlike { (0xe5484d, 0xf06a6e) } else { (VURGU, 0x8793ff) };
            dolu(&rt, bitir, 12.0, if ust == n as i32 + 1 { r1 } else { r0 });
            yaz(&rt, c_tamam, &d.dugme, bitir, 0xffffff);

            // klavye odagi: secili ogenin etrafinda ince halka
            let odak = ODAK.get();
            if odak >= 0 && (odak as usize) < a.len() {
                f.SetColor(&renk(0xffffff, 0.85));
                let r = a[odak as usize];
                let yc = if (odak as usize) < n { 14.0 } else { 12.0 };
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dik(r.left - 2.0, r.top - 2.0, r.right - r.left + 4.0, r.bottom - r.top + 4.0), radiusX: yc + 2.0, radiusY: yc + 2.0 }, &f, 2.0, None);
            }

            let _ = rt.EndDraw(None, None);

            // ikon (GDI): exe'nin kendi simgesi
            let ornek = GetModuleHandleW(None).unwrap_or_default();
            let boy = (64.0 * olcek) as i32;
            if let Ok(h) = LoadImageW(Some(ornek.into()), PCWSTR(1 as *const u16), IMAGE_ICON, boy, boy, LR_DEFAULTCOLOR | LR_SHARED) {
                let _ = DrawIconEx(hdc, (36.0 * olcek) as i32, (30.0 * olcek) as i32, windows::Win32::UI::WindowsAndMessaging::HICON(h.0), boy, boy, 0, None, DI_NORMAL);
            }
        });
        let _ = EndPaint(hwnd, &ps);
    }
}

fn tamam(iptal: bool) {
    IPTAL.set(iptal);
}

unsafe extern "system" fn islem(hwnd: HWND, mesaj: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let olcek = (GetDpiForWindow(hwnd) as f32 / 96.0).max(1.0);
        let (x, y) = (((lp.0 & 0xffff) as i16) as f32 / olcek, (((lp.0 >> 16) & 0xffff) as i16) as f32 / olcek);
        let altinda = |x: f32, y: f32| alanlar().iter().position(|r| icinde(r, x, y)).map(|i| i as i32).unwrap_or(-1);
        match mesaj {
            WM_PAINT => {
                ciz(hwnd);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            0x02E0 => {
                // WM_DPICHANGED: baska olcekli bir ekrana tasindi; Windows'un onerdigi konum ve boyutu uygula, yeniden ciz
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if !IZLE.get() {
                    IZLE.set(true);
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let yeni = altinda(x, y);
                if yeni != UZERINDE.get() {
                    UZERINDE.set(yeni);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                IZLE.set(false);
                if UZERINDE.get() != -1 {
                    UZERINDE.set(-1);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let imlec = if UZERINDE.get() >= 0 { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(None, imlec).ok());
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                BASILAN.set(altinda(x, y));
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                // basilan ve birakilan yer ayniysa tikla (baska yerden surukleyip birakma sayilmaz)
                if BASILAN.replace(-1) != altinda(x, y) {
                    return LRESULT(0);
                }
                let n = SECIM.with(|s| s.borrow().len()) as i32;
                let i = altinda(x, y);
                if i >= 0 && i < n {
                    SECIM.with(|s| {
                        let mut s = s.borrow_mut();
                        s[i as usize] = !s[i as usize];
                    });
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if i == n {
                    tamam(true);
                    let _ = DestroyWindow(hwnd);
                } else if i == n + 1 {
                    tamam(false);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let tehlike = ICERIK.with(|i| i.borrow().as_ref().is_some_and(|c| c.tehlike));
                let n = SECIM.with(|s| s.borrow().len()) as i32;
                let odak = ODAK.get();
                let tus = wp.0;
                let (sekme, yukari, asagi) = (tus == VK_TAB.0 as usize, tus == VK_UP.0 as usize, tus == VK_DOWN.0 as usize);
                if sekme || yukari || asagi {
                    // Tab / Shift+Tab / oklar: kartlar ve iki dugme arasinda gez
                    let geri = yukari || (sekme && GetKeyState(VK_SHIFT.0 as i32) < 0);
                    let toplam = n + 2;
                    let yeni = if odak < 0 { if geri { toplam - 1 } else { 0 } } else if geri { (odak + toplam - 1) % toplam } else { (odak + 1) % toplam };
                    ODAK.set(yeni);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if tus == VK_SPACE.0 as usize && odak >= 0 {
                    if odak < n {
                        SECIM.with(|s| {
                            let mut s = s.borrow_mut();
                            s[odak as usize] = !s[odak as usize];
                        });
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    } else {
                        tamam(odak == n);
                        let _ = DestroyWindow(hwnd);
                    }
                } else if tus == VK_RETURN.0 as usize && odak == n {
                    // Iptal dugmesi secili iken Enter iptal eder
                    tamam(true);
                    let _ = DestroyWindow(hwnd);
                } else if tus == VK_RETURN.0 as usize && !tehlike {
                    tamam(false);
                    let _ = DestroyWindow(hwnd);
                } else if tus == VK_ESCAPE.0 as usize {
                    tamam(true);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                tamam(true);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                KAPANDI.set(true);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, mesaj, wp, lp),
        }
    }
}

/// Kurulum penceresi. Bitir -> Some(secim); iptal / kapatma -> None (Nimbo hic kurulmadan kapanir).
pub fn goster(baslangic: Secim) -> Option<Secim> {
    let m = crate::i18n::m;
    let ic = Icerik {
        pencere: m("Nimbo kurulumu"),
        baslik: m("Nimbo'ya hoş geldin"),
        alt: m("Birkaç seçim yap ve bitir."),
        kartlar: vec![
            (m("Masaüstüne kısayol ekle"), m("Nimbo simgesi masaüstünde de dursun")),
            (m("Windows ile birlikte başlasın"), m("Bilgisayarı açınca Nimbo da açılsın")),
            (m("Başlat menüsünde göster"), m("Başlat'a \"nimbo\" yazınca bulunsun")),
        ],
        not: "",
        iptal: m("Kurulumu iptal et"),
        tamam: m("Bitir"),
        tehlike: false,
    };
    match pencere(ic, vec![baslangic.masaustu, baslangic.baslangic, baslangic.baslat], false) {
        Some(s) => Some(Secim { masaustu: s[0], baslangic: s[1], baslat: s[2] }),
        None => None,
    }
}

/// Kaldirma penceresi. Kaldir -> Some(ayarlar da silinsin mi); vazgec / kapatma -> None.
pub fn kaldir_sor() -> Option<bool> {
    let m = crate::i18n::m;
    let ic = Icerik {
        pencere: m("Nimbo'yu kaldır"),
        baslik: m("Nimbo'yu kaldır"),
        alt: m("Nimbo bu bilgisayardan kaldırılacak."),
        kartlar: vec![(m("Ayarlarımı da sil"), m("Kayıtlı ayarların da silinsin, hiçbir iz kalmasın"))],
        not: m("CPU sıcaklık yardımcısı kurulduysa, onu kaldırmak için Windows bir kez izin isteyecek."),
        iptal: m("Vazgeç"),
        tamam: m("Kaldır"),
        tehlike: true,
    };
    pencere(ic, vec![true], true).map(|s| s[0])
}

/// hatada_iptal: pencere acilamazsa iptal say (kaldirmada onaysiz silme olmasin); degilse varsayilan secimle devam et (kurulum).
fn pencere(ic: Icerik, ilk: Vec<bool>, hatada_iptal: bool) -> Option<Vec<bool>> {
    let hata = |ilk: Vec<bool>| if hatada_iptal { None } else { Some(ilk) };
    let n = ic.kartlar.len();
    let yuk = yukseklik(n, !ic.not.is_empty());
    let baslik = HSTRING::from(ic.pencere);
    SECIM.with(|s| *s.borrow_mut() = ilk.clone());
    ICERIK.with(|i| *i.borrow_mut() = Some(ic));
    UZERINDE.set(-1);
    IZLE.set(false);
    BASILAN.set(-1);
    ODAK.set(-1);
    IPTAL.set(true);
    KAPANDI.set(false);
    let Some(durum) = kur() else {
        ICERIK.with(|i| *i.borrow_mut() = None);
        return hata(ilk);
    };
    DURUM.with(|d| *d.borrow_mut() = Some(durum));
    unsafe {
        let ornek = GetModuleHandleW(None).unwrap_or_default();
        let sinif = WNDCLASSW {
            lpfnWndProc: Some(islem),
            hInstance: ornek.into(),
            lpszClassName: w!("NimboKurulum"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            ..Default::default()
        };
        RegisterClassW(&sinif);

        let stil = WS_CAPTION | WS_SYSMENU;
        let dpi = windows::Win32::UI::HiDpi::GetDpiForSystem();
        let olcek = dpi as f32 / 96.0;
        let mut r = RECT { left: 0, top: 0, right: (G * olcek) as i32, bottom: (yuk * olcek) as i32 };
        let _ = AdjustWindowRectExForDpi(&mut r, stil, false, WS_EX_TOPMOST, dpi);
        let (g, y) = (r.right - r.left, r.bottom - r.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - g) / 2;
        let yy = (GetSystemMetrics(SM_CYSCREEN) - y) / 2;
        let Ok(pencere) = CreateWindowExW(WS_EX_TOPMOST, w!("NimboKurulum"), &baslik, stil, x, yy, g, y, None, None, Some(ornek.into()), None) else {
            DURUM.with(|d| *d.borrow_mut() = None);
            ICERIK.with(|i| *i.borrow_mut() = None);
            return hata(ilk);
        };
        let koyu: i32 = 1;
        let _ = DwmSetWindowAttribute(pencere, DWMWA_USE_IMMERSIVE_DARK_MODE, &koyu as *const i32 as *const _, 4);
        let _ = ShowWindow(pencere, SW_SHOW);
        let _ = SetForegroundWindow(pencere);
        let mut ms = MSG::default();
        while GetMessageW(&mut ms, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&ms);
            DispatchMessageW(&ms);
        }
        if !KAPANDI.get() {
            let _ = DestroyWindow(pencere);
            PostQuitMessage(ms.wParam.0 as i32);
        }
    }
    DURUM.with(|d| *d.borrow_mut() = None);
    ICERIK.with(|i| *i.borrow_mut() = None);
    if IPTAL.get() { None } else { Some(SECIM.with(|s| s.borrow().clone())) }
}
