// Nimbo (eski adi Ada): ekranin ust ortasinda acilip kapanan kucuk bir serit ("dinamik ada").
// Pil uyarilari, cihaz pilleri ve calan muzik. Tamamen Rust; tarayici motoru yok.
#![windows_subsystem = "windows"]

mod ada;
mod ayarlar;
mod cihazlar;
mod dalga;
mod dil;
mod genel;
mod parlaklik;
mod hava;
mod muzik;
mod oyun;
mod pano;
mod pil;
mod saat;
mod ses;
mod sistem;
mod tepsi;

use ada::Ada;
use ayarlar::{Ayarlar, gunluk};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use tepsi::Tepsi;
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IDC_ARROW, KillTimer, LoadCursorW, MA_NOACTIVATE,
    MSG, PBT_APMRESUMEAUTOMATIC, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, TranslateMessage,
    WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

const WM_PIL: u32 = WM_APP + 1;
const WM_MUZIK: u32 = WM_APP + 2;
const WM_HAVA: u32 = WM_APP + 4;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const WM_DENEME: u32 = WM_APP + 3;
static DENEME: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
const WM_MOUSELEAVE: u32 = 0x02A3;
const ZAMAN_ONE_AL: usize = 4;
const WM_COPYDATA: u32 = 0x004A;

/// Deneme kapisi: baska bir programdan WM_COPYDATA ile menu komutu ("muzik", "ekran:...") ya da
/// "goster:<saniye>" gonderilebilir. Menu ile ayni isi yapar.
#[repr(C)]
struct KopyaVeri {
    dw_data: usize,
    cb_data: u32,
    lp_data: *const u8,
}

static PENCERE: AtomicIsize = AtomicIsize::new(0);

fn haber(mesaj: u32) {
    let h = PENCERE.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), mesaj, WPARAM(0), LPARAM(0));
        }
    }
}

struct Uygulama {
    ayar: Ayarlar,
    ada: Ada,
    tepsi: Tepsi,
}

thread_local! {
    static UYG: RefCell<Option<Uygulama>> = const { RefCell::new(None) };
}

/// Uygulama durumuna erisir; baska bir cagri onu kullaniyorsa (ic ice mesaj) hicbir sey yapmaz.
fn ile<R>(f: impl FnOnce(&mut Uygulama) -> R) -> Option<R> {
    UYG.with(|u| match u.try_borrow_mut() {
        Ok(mut b) => b.as_mut().map(f),
        Err(_) => None,
    })
}

impl Uygulama {
    fn ayarlari_uygula(&mut self) {
        pil::SINIR.store(self.ayar.dusuk_sinir, Ordering::Relaxed);
        muzik::ACIK.store(self.ayar.muzik, Ordering::Relaxed);
        self.ada.ayar_uygula(&self.ayar);
    }

    /// Ada icinden degisen gorunus ayarlarini kaydet.
    /// Adada hava icin yeni bir yer secildiyse ayara yaz ve havayi yenile.
    fn konum_kaydet(&mut self) {
        if let Some(k) = self.ada.secilen_konum.take() {
            gunluk(&format!("hava yeri: {}", k.ad));
            self.ayar.hava_konum = Some(k.clone());
            self.ayar.kaydet();
            hava::sehir_sec(Some(k));
        }
    }

    fn gorunus_kaydet(&mut self) {
        if !self.ada.gorunus_degisti {
            return;
        }
        self.ada.gorunus_degisti = false;
        let g = self.ada.gorunus;
        let a = &mut self.ayar;
        a.zemin_renk = g.zemin_renk;
        a.saydamlik = g.zemin_saydam;
        a.yazi_renk = g.yazi_renk;
        a.yazi_saydamlik = g.yazi_saydam;
        a.vurgu = g.vurgu;
        a.acik_kalsin = g.acik_kalsin;
        self.ayar.kaydet();
        self.tepsi.isaretleri_esitle(&self.ayar, &ada::ekranlar());
        self.ada.guncelle(&self.ayar);
    }

    fn simgeleri_guncelle(&mut self) {
        let cihazlar = pil::kilit(&pil::CIHAZLAR).clone();
        if self.tepsi.guncelle(&self.ayar, &cihazlar) {
            unsafe {
                SetTimer(Some(self.ada.hwnd), ZAMAN_ONE_AL, 3000, None);
            }
        }
    }

    fn menu_secildi(&mut self, id: &str) {
        let a = &mut self.ayar;
        let mut yerlestir = false;
        match id {
            "goster" => {
                self.ada.bes_saniye_goster(&self.ayar);
                return;
            }
            "oku" => {
                pil::simdi_oku();
                return;
            }
            "cik" => {
                unsafe { PostQuitMessage(0) };
                return;
            }
            "simgeler" => a.sag_alt_simgeler = !a.sag_alt_simgeler,
            "bildirim" => a.pil_bildirim = !a.pil_bildirim,
            "muzik" => {
                a.muzik = !a.muzik;
                muzik::komut(muzik::Komut::Yenile);
            }
            "sarki" => a.sarki_degisince = !a.sarki_degisince,
            "cizgi" => a.ince_cizgi = !a.ince_cizgi,
            "oyun" => a.oyunda_gizle = !a.oyunda_gizle,
            "baslangic" => {
                a.baslangicta = !a.baslangicta;
                ayarlar::baslangic_ayarla(a.baslangicta);
            }
            "hatirlat" => a.sarj_hatirlat = !a.sarj_hatirlat,
            "zaman_oyun" => a.zaman_oyunda = !a.zaman_oyunda,
            _ => {
                if let Some(s) = id.strip_prefix("sinir:").and_then(|s| s.parse().ok()) {
                    a.dusuk_sinir = s;
                } else if let Some(s) = id.strip_prefix("saydam:").and_then(|s| s.parse::<u8>().ok()) {
                    a.saydamlik = s.clamp(30, 100);
                } else if let Some(k) = id.strip_prefix("sekme:") {
                    if a.gizli_sekmeler.iter().any(|g| g == k) {
                        a.gizli_sekmeler.retain(|g| g != k);
                    } else if ada::Sekme::bul(k).is_some() {
                        a.gizli_sekmeler.push(k.to_string());
                    }
                } else if let Some(m) = id.strip_prefix("pano+:") {
                    // deneme kapisi: panoya dokunmadan listeye ekle
                    self.ada.pano.deneme_ekle(m);
                    self.ada.ciz();
                    return;
                } else if let Some(k) = id.strip_prefix("git:").and_then(ada::Sekme::bul) {
                    // deneme kapisi: sekmeye gec
                    self.ada.sekme_sec(k);
                    self.ada.ciz();
                    return;
                } else if let Some(k) = id.strip_prefix("dil:") {
                    a.dil = k.to_string();
                    dil::ayarla(k);
                    // menu ve ipuclari yeni dille bastan kurulur (eski simgeler kaldirilir)
                    self.tepsi = tepsi::Tepsi::yeni(&self.ayar, &ada::ekranlar());
                } else if let Some(e) = id.strip_prefix("ekran:") {
                    a.ekran = Some(e.to_string());
                    yerlestir = true;
                } else {
                    return;
                }
            }
        }
        gunluk(&format!("menu: {id}"));
        self.ayar.kaydet();
        self.ayarlari_uygula();
        self.tepsi.isaretleri_esitle(&self.ayar, &ada::ekranlar());
        self.simgeleri_guncelle();
        if yerlestir {
            self.ada.yerlestir(&self.ayar);
        }
        self.ada.guncelle(&self.ayar);
    }
}

unsafe extern "system" fn pencere_islemi(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let x = (lp.0 & 0xffff) as i16 as i32;
    let y = ((lp.0 >> 16) & 0xffff) as i16 as i32;
    let sonuc = match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => ile(|u| u.ada.fare_hareket(x, y, &u.ayar)),
        WM_MOUSELEAVE => ile(|u| u.ada.fare_cikti()),
        WM_LBUTTONDOWN => ile(|u| u.ada.bas(x, y)),
        WM_LBUTTONUP => ile(|u| {
            if !u.ada.birak() {
                u.ada.tiklandi(x, y, &u.ayar);
            }
            // adadan bir ayar degistirildi: menuden secilmis gibi isle
            if let Some(i) = u.ada.istek.take() {
                u.menu_secildi(&i);
                u.ada.ciz();
            }
            u.konum_kaydet();
            // ada surukleyip baska ekrana birakildi: o ekrani sec (ayni ekrandaysa yerine geri oturur)
            if let Some(e) = u.ada.birakilan_ekran.take() {
                u.menu_secildi(&format!("ekran:{e}"));
            }
            u.gorunus_kaydet();
        }),
        WM_MOUSEWHEEL => ile(|u| u.ada.tekerlek(((wp.0 >> 16) & 0xffff) as u16 as i16)),
        WM_CLIPBOARDUPDATE => ile(|u| u.ada.pano_degisti()),
        0x0102 /* WM_CHAR */ => ile(|u| {
            u.ada.tus(wp.0 as u32, &u.ayar);
            u.konum_kaydet();
        }),
        0x0008 /* WM_KILLFOCUS */ => ile(|u| {
            u.ada.duzen_bitir();
            u.ada.odak_gitti();
            u.ada.guncelle(&u.ayar);
        }),
        WM_HAVA => ile(|u| u.ada.guncelle(&u.ayar)),
        WM_TIMER => ile(|u| match wp.0 {
            ada::ZAMAN_ANIM => u.ada.anim_adim(),
            ada::ZAMAN_KAPAT => u.ada.kapat_zamani(&u.ayar),
            ada::ZAMAN_SANIYE => u.ada.saniye(&u.ayar),
            ada::ZAMAN_CANLI => u.ada.canli_adim(&u.ayar),
            ZAMAN_ONE_AL => {
                unsafe {
                    let _ = KillTimer(Some(hwnd), ZAMAN_ONE_AL);
                }
                tepsi::simgeleri_one_al();
            }
            _ => {}
        }),
        WM_PIL => ile(|u| {
            let olaylar: Vec<pil::Olay> = pil::kilit(&pil::OLAYLAR).drain(..).collect();
            for o in &olaylar {
                gunluk(&format!("pil olayi: {:?} {} %{}", o.tur, o.ad, o.seviye));
                u.ada.pil_olayi(o, &u.ayar);
            }
            u.simgeleri_guncelle();
            u.ada.guncelle(&u.ayar);
        }),
        WM_MUZIK => ile(|u| {
            if muzik::DEGISTI.swap(false, Ordering::Relaxed) {
                u.ada.sarki_degisti(&u.ayar);
            }
            u.ada.guncelle(&u.ayar);
        }),
        WM_DISPLAYCHANGE | WM_DPICHANGED => ile(|u| {
            let liste = ada::ekranlar();
            u.tepsi.ekranlari_kur(&u.ayar, &liste);
            u.ada.yerlestir(&u.ayar);
            u.ada.guncelle(&u.ayar);
        }),
        WM_SETTINGCHANGE => ile(|u| {
            if u.tepsi.tema_degisti() {
                u.simgeleri_guncelle();
            }
        }),
        WM_POWERBROADCAST => {
            if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                gunluk("uykudan uyandi");
                pil::simdi_oku();
                muzik::komut(muzik::Komut::Yenile);
            }
            None
        }
        WM_COPYDATA => {
            let v = unsafe { &*(lp.0 as *const KopyaVeri) };
            if v.lp_data.is_null() || v.cb_data > 1024 {
                return LRESULT(0);
            }
            let bayt = unsafe { std::slice::from_raw_parts(v.lp_data, v.cb_data as usize) };
            let komut = String::from_utf8_lossy(bayt).trim_end_matches('\0').to_string();
            // Mesaj gonderen programi bekletmemek icin isi kuyruga at
            if let Ok(mut k) = DENEME.lock() {
                k.push(komut);
            }
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_DENEME, WPARAM(0), LPARAM(0));
            }
            return LRESULT(1);
        }
        WM_DENEME => ile(|u| {
            let liste: Vec<String> = DENEME.lock().map(|mut k| k.drain(..).collect()).unwrap_or_default();
            for komut in liste {
                gunluk(&format!("deneme komutu: {komut}"));
                if let Some(sn) = komut.strip_prefix("goster:").and_then(|s| s.parse().ok()) {
                    u.ada.goster(sn, &u.ayar);
                } else if !komut.is_empty() {
                    u.menu_secildi(&komut);
                }
            }
        }),
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            None
        }
        _ => None,
    };
    if msg == WM_DPICHANGED || msg == WM_MOUSEMOVE || msg == WM_TIMER || msg >= WM_APP {
        if sonuc.is_some() {
            return LRESULT(0);
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn main() {
    unsafe {
        // Tek kopya
        let _kilit = CreateMutexW(None, true, w!("Local\\AdaTekKopya"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        gunluk("Nimbo basladi");
        let mut ayar = Ayarlar::ac();
        dil::ayarla(&ayar.dil);
        // eski surumun sabit listeden secilen sehri -> konum
        if ayar.hava_konum.is_none() {
            ayar.hava_konum = ayar.hava_sehir.take().and_then(|a| hava::eski_sehir(&a));
        }
        // Baslangic kaydi elle silinmis ya da exe tasinmis olabilir: ayara uydur
        if ayar.baslangicta != ayarlar::baslangicta_mi() {
            ayarlar::baslangic_ayarla(ayar.baslangicta);
        }

        let ornek = GetModuleHandleW(None).unwrap_or_default();
        let sinif = WNDCLASSW {
            lpfnWndProc: Some(pencere_islemi),
            hInstance: ornek.into(),
            lpszClassName: w!("AdaPencere"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&sinif);
        let hwnd = match CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("AdaPencere"),
            w!("Nimbo"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(ornek.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                gunluk(&format!("pencere acilamadi: {e}"));
                return;
            }
        };
        PENCERE.store(hwnd.0 as isize, Ordering::Relaxed);

        let mut ada = match Ada::yeni(hwnd, &ayar) {
            Ok(a) => a,
            Err(e) => {
                gunluk(&format!("cizim kurulamadi: {e}"));
                return;
            }
        };
        let liste = ada::ekranlar();
        let tepsi = Tepsi::yeni(&ayar, &liste);
        ada.yerlestir(&ayar);
        let mut u = Uygulama { ayar: std::mem::take(&mut ayar), ada, tepsi };
        u.ayarlari_uygula();
        u.simgeleri_guncelle();
        u.ada.guncelle(&u.ayar);
        UYG.with(|k| *k.borrow_mut() = Some(u));

        SetTimer(Some(hwnd), ada::ZAMAN_SANIYE, 1000, None);
        pil::baslat(|| haber(WM_PIL));
        muzik::baslat(|| haber(WM_MUZIK));
        dalga::baslat();
        parlaklik::baslat(|| haber(WM_HAVA));
        let sehir = UYG.with(|k| k.borrow().as_ref().and_then(|u| u.ayar.hava_konum.clone()));
        hava::baslat(sehir, || haber(WM_HAVA));
        // Pano gecmisi icin: pano her degistiginde WM_CLIPBOARDUPDATE gelsin
        if let Err(e) = windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd) {
            gunluk(&format!("pano dinlenemiyor: {e}"));
        }

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            olaylari_isle();
        }
        gunluk("Nimbo kapandi");
        // son bakilan sekmeyi hatirla
        UYG.with(|k| {
            if let Some(u) = k.borrow_mut().as_mut() {
                u.ayar.son_sekme = u.ada.sekme.kimlik().to_string();
                u.ayar.kaydet();
            }
        });
        // Simgeler ve pencere kapanirken temizlensin
        UYG.with(|k| k.borrow_mut().take());
    }
}

/// Sag alt simgelerden ve menuden gelen olaylar (ayni is parcaciginda uretilir).
fn olaylari_isle() {
    while let Ok(o) = TrayIconEvent::receiver().try_recv() {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = o {
            ile(|u| u.ada.bes_saniye_goster(&u.ayar));
        }
    }
    while let Ok(o) = MenuEvent::receiver().try_recv() {
        let id = o.id.0.clone();
        ile(|u| u.menu_secildi(&id));
    }
}
