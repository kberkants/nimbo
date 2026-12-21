// Nimbo (eski adi Ada): ekranin ust ortasinda acilip kapanan kucuk bir serit ("dinamik ada").
// Pil uyarilari, cihaz pilleri ve calan muzik. Tamamen Rust; tarayici motoru yok.
#![windows_subsystem = "windows"]

mod island;
mod network;
mod settings;
mod setup;
mod battery_hid;
mod battery_hid_std;
mod battery_sony;
mod battery_hyperx;
mod battery_logitech;
mod battery_razer;
mod battery_compx;
mod battery_steelseries;
mod battery_corsair;
mod visualizer;
mod i18n;
mod battery_generic;
mod updater;
mod privacy;
mod brightness;
mod sounds;
mod weather;
mod blue_light;
mod media;
mod lyrics;
mod convert;
mod eyedropper;
mod screenshot;
mod fullscreen;
mod clipboard;
mod shelf;
mod notes;
mod radio;
mod battery;
mod clock;
mod audio;
mod system;
mod tray;
mod uninstall;

use island::Ada;
use settings::{Ayarlar, gunluk};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use tray::Tepsi;
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IDC_ARROW, KillTimer, LoadCursorW, MA_NOACTIVATE,
    MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
    TranslateMessage, WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WTS_SESSION_UNLOCK,
};
use windows::core::w;

static MAVI_OTO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Verilen konumda gunes su an ufkun altinda mi? (NOAA'nin sade gunes konumu formulu, saat dilimi gerekmez.)
fn gunes_alcakta(enlem: f64, boylam: f64) -> bool {
    use windows::Win32::System::SystemInformation::GetSystemTime;
    let t = unsafe { GetSystemTime() };
    // yilin gunu ve UTC saat
    let ay_gun = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let artik = (t.wYear % 4 == 0 && t.wYear % 100 != 0) || t.wYear % 400 == 0;
    let mut gun: f64 = (0..(t.wMonth as usize - 1)).map(|i| ay_gun[i] as f64).sum::<f64>() + t.wDay as f64;
    if artik && t.wMonth > 2 {
        gun += 1.0;
    }
    let saat = t.wHour as f64 + t.wMinute as f64 / 60.0;
    let g = 2.0 * std::f64::consts::PI / 365.0 * (gun - 1.0 + (saat - 12.0) / 24.0);
    let denklem = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let sapma = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos() + 0.00148 * (3.0 * g).sin();
    let gercek_dk = saat * 60.0 + denklem + 4.0 * boylam;
    let saat_acisi = (gercek_dk / 4.0 - 180.0).to_radians();
    let en = enlem.to_radians();
    let yukseklik = (en.sin() * sapma.sin() + en.cos() * sapma.cos() * saat_acisi.cos()).clamp(-1.0, 1.0).asin().to_degrees();
    // -0.833: ufuk (kirilma ve gunes yaricapi)
    yukseklik < -0.833
}

/// Otomatik mavi isik su an acik olmali mi?
fn mavi_oto_aktif(a: &Ayarlar) -> bool {
    if a.mavi_oto == 0 {
        return false;
    }
    let z = clock::simdi();
    let dk = z.saat as u32 * 60 + z.dakika as u32;
    if a.mavi_oto == 1 {
        // once konumdan hesapla: gunes ufkun altindaysa gece
        if let Some(k) = &a.hava_konum {
            return gunes_alcakta(k.enlem, k.boylam);
        }
    }
    let aralikta = if a.mavi_bas <= a.mavi_bit { dk >= a.mavi_bas && dk < a.mavi_bit } else { dk >= a.mavi_bas || dk < a.mavi_bit };
    if a.mavi_oto == 1 {
        // gun batimi: havadan gelen gunduz/gece bilgisi; veri yoksa saat araligina bak
        if let Some(h) = weather::HAVA.lock().ok().and_then(|h| h.as_ref().map(|h| h.gunduz)) {
            return !h;
        }
    }
    aralikta
}

const WM_PIL: u32 = WM_APP + 1;
const WM_MUZIK: u32 = WM_APP + 2;
const WM_HAVA: u32 = WM_APP + 4;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
#[cfg(feature = "deneme")]
const WM_DENEME: u32 = WM_APP + 3;
const WM_SES: u32 = WM_APP + 6;
const WM_SES_CIHAZ: u32 = WM_APP + 7;
const WM_GIZLILIK: u32 = WM_APP + 8;
const WM_AG: u32 = WM_APP + 9;
const WM_PARLAKLIK: u32 = WM_APP + 10;
const WM_GUNCELLEME: u32 = WM_APP + 11;
const WM_TELSIZ: u32 = WM_APP + 14;
const WM_SOZ: u32 = WM_APP + 15;
const WM_DONUSTUR: u32 = WM_APP + 16;
const WM_RENK: u32 = WM_APP + 17;
const WM_KALDIR: u32 = WM_APP + 30;
const WM_INPUT: u32 = 0x00FF;
#[cfg(feature = "deneme")]
static DENEME: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
const WM_MOUSELEAVE: u32 = 0x02A3;
const ZAMAN_KILIT: usize = 7;
#[cfg(feature = "deneme")]
const WM_COPYDATA: u32 = 0x004A;

/// Deneme kapisi: baska bir programdan WM_COPYDATA ile menu komutu ("muzik", "ekran:...") ya da
/// "goster:<saniye>" gonderilebilir. Menu ile ayni isi yapar.
#[cfg(feature = "deneme")]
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

pub fn telsiz_haber() {
    haber(WM_TELSIZ);
}

pub fn soz_haber() {
    haber(WM_SOZ);
}

pub fn donustur_haber() {
    haber(WM_DONUSTUR);
}

pub fn renk_haber() {
    haber(WM_RENK);
}

struct Uygulama {
    ayar: Ayarlar,
    ada: Ada,
    tepsi: Tepsi,
    mavi_deneme: u8,
    mavi_sayac: u8,
}

thread_local! {
    static SES_IZLE: RefCell<Option<audio::SesIzleyici>> = const { RefCell::new(None) };
    /// Caps Lock / Num Lock: (acik mi, su an basili mi)
    static KILITLER: std::cell::Cell<[(bool, bool); 2]> = const { std::cell::Cell::new([(false, false); 2]) };
    /// Caps/Num Lock: (dinleme acik mi, hizli 40 ms kontrol bekleniyor mu, oyunda seyrek mi yoklaniyor)
    static KILIT_IZLE: std::cell::Cell<(bool, bool, bool)> = const { std::cell::Cell::new((false, false, false)) };
}

/// Caps/Num Lock gostergesi kapaliyken klavye dinlenmez ve yoklama durur; acilinca baslar.
fn kilit_izle(hwnd: HWND, acik: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices};
    if KILIT_IZLE.with(|c| c.get().0) == acik {
        return;
    }
    KILIT_IZLE.with(|c| c.set((acik, false, false)));
    unsafe {
        if acik {
            // simdiki hali baslangic say: acilir acilmaz bos yere gosterge cikmasin
            KILITLER.with(|c| c.set([(GetKeyState(0x14) & 1 != 0, false), (GetKeyState(0x90) & 1 != 0, false)]));
            let klavye = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
            if let Err(e) = RegisterRawInputDevices(&[klavye], std::mem::size_of::<RAWINPUTDEVICE>() as u32) {
                gunluk(&format!("klavye dinlenemiyor: {e}"));
            }
        } else {
            let _ = KillTimer(Some(hwnd), ZAMAN_KILIT);
            let klavye = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() };
            let _ = RegisterRawInputDevices(&[klavye], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        }
    }
}

/// Ham klavye girdisinde Caps Lock / Num Lock tusuna basildi mi (tuslara dokunmaz, sadece dinler).
fn klavye_girdisi(lp: LPARAM) -> bool {
    use windows::Win32::UI::Input::{GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTHEADER, RID_INPUT, RIM_TYPEKEYBOARD};
    let mut ham = RAWINPUT::default();
    let mut boy = std::mem::size_of::<RAWINPUT>() as u32;
    let n = unsafe { GetRawInputData(HRAWINPUT(lp.0 as _), RID_INPUT, Some(&mut ham as *mut _ as *mut _), &mut boy, std::mem::size_of::<RAWINPUTHEADER>() as u32) };
    if n == u32::MAX || n == 0 || ham.header.dwType != RIM_TYPEKEYBOARD.0 {
        return false;
    }
    let k = unsafe { ham.data.keyboard };
    matches!(k.VKey, 0x14 | 0x90) && k.Flags & 1 == 0 // RI_KEY_BREAK degil: basis
}

/// Windows'un gercek Caps/Num Lock durumunu oku; degisen varsa (caps mi, acik mi) dondur.
fn kilit_degisimi() -> Option<(bool, bool)> {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
    let gercek = unsafe { [GetKeyState(0x14) & 1 != 0, GetKeyState(0x90) & 1 != 0] };
    let mut d = KILITLER.with(|c| c.get());
    let mut sonuc = None;
    for i in 0..2 {
        if d[i].0 != gercek[i] {
            d[i].0 = gercek[i];
            sonuc = Some((i == 0, gercek[i]));
        }
    }
    KILITLER.with(|c| c.set(d));
    sonuc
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
        battery::SINIR.store(self.ayar.dusuk_sinir, Ordering::Relaxed);
        media::ACIK.store(self.ayar.muzik, Ordering::Relaxed);
        {
            let yeni: Vec<String> = self.ayar.muzik_dislanan.iter().map(|s| s.to_lowercase()).collect();
            let mut d = battery::kilit(&media::DISLANAN);
            if *d != yeni {
                *d = yeni;
                drop(d);
                media::komut(media::Komut::Yenile);
            }
        }
        self.mavi_uygula(true);
        updater::ACIK.store(self.ayar.guncelleme_bildirim, Ordering::Relaxed);
        privacy::MIK_ACIK.store(self.ayar.mik_isigi, Ordering::Relaxed);
        if self.ayar.mik_isigi {
            privacy::konusma_uyandir();
        }
        network::BILDIRIM.store(self.ayar.ag_bildirim, Ordering::Relaxed);
        network::uyandir();
        self.ada.ayar_uygula(&self.ayar);
        kilit_izle(self.ada.hwnd, self.ayar.kilit_gostergesi);
    }

    /// Mavi isik: elle verilen guc + otomatik (gun batimi / saat araligi) birlikte.
    fn mavi_uygula(&mut self, zorla: bool) {
        let oto = mavi_oto_aktif(&self.ayar);
        let onceki = MAVI_OTO.swap(oto as u8, Ordering::Relaxed) == 1;
        if !zorla && onceki == oto {
            return;
        }
        if self.mavi_deneme >= 5 {
            return;
        }
        let taban = if oto { self.ayar.mavi_oto_guc.clamp(1, 100) } else { 0 };
        let bos = std::collections::BTreeMap::new();
        let ok = if self.ayar.mavi_oto != 0 {
            blue_light::uygula_oto(&bos, taban)
        } else {
            blue_light::uygula_oto(&self.ayar.mavi, 0)
        };
        if ok {
            self.mavi_deneme = 0;
        } else {
            self.mavi_deneme += 1;
        }
        MAVI_OTO.store((oto && ok) as u8, Ordering::Relaxed);
    }

    /// Ada icinden degisen gorunus ayarlarini kaydet.
    /// Adada hava icin yeni bir yer secildiyse ayara yaz ve havayi yenile.
    fn konum_kaydet(&mut self) {
        if let Some(k) = self.ada.secilen_konum.take() {
            gunluk(&format!("hava yeri: {}", k.ad));
            self.ayar.hava_konum = Some(k.clone());
            self.ayar.kaydet();
            weather::sehir_sec(Some(k));
        }
    }

    fn gorunus_kaydet(&mut self) {
        if !self.ada.gorunus_degisti {
            return;
        }
        self.ada.gorunus_degisti = false;
        let g = self.ada.gorunus;
        let a = &mut self.ayar;
        // acik Windows temasinda renkler gecici: kayitli renkleri bozma
        if !self.ada.tema_acik {
            a.zemin_renk = g.zemin_renk;
            a.saydamlik = g.zemin_saydam;
            a.yazi_renk = g.yazi_renk;
            a.yazi_saydamlik = g.yazi_saydam;
        }
        a.vurgu = g.vurgu;
        a.acik_kalsin = g.acik_kalsin;
        let boyut_degisti = a.ada_boyut != g.boyut;
        a.ada_boyut = g.boyut;
        self.ayar.kaydet();
        if boyut_degisti {
            self.ada.yerlestir(&self.ayar);
        }
        self.tepsi.isaretleri_esitle(&self.ayar, &island::ekranlar());
        self.ada.guncelle(&self.ayar);
    }

    fn simgeleri_guncelle(&mut self) {
        let cihazlar = battery::kilit(&battery::CIHAZLAR).clone();
        self.tepsi.guncelle(&self.ayar, &cihazlar);
    }

    fn menu_secildi(&mut self, id: &str) {
        let a = &mut self.ayar;
        let mut yerlestir = false;
        match id {
            "goster" => {
                self.ada.bes_saniye_goster(&self.ayar);
                return;
            }
            "gorunum_ayar" if cfg!(feature = "deneme") => {
                self.ada.gorunum_ac();
                self.ada.goster(20, &self.ayar);
                return;
            }
            "genel_ayar" => {
                self.ada.genel_ac();
                self.ada.goster(20, &self.ayar);
                return;
            }
            "oku" => {
                battery::simdi_oku();
                return;
            }
            "tara" => {
                battery::tara_istegi();
                return;
            }
            "denetle" => {
                updater::denetle(|| haber(WM_GUNCELLEME));
                return;
            }
            "guncelle" => {
                let v = battery::kilit(&updater::YENI).clone();
                if let Some(v) = v {
                    updater::uygula(v, || haber(WM_GUNCELLEME));
                }
                return;
            }
            "kaldir" => {
                // onay penceresi kendi mesaj dongusunu acar: uygulama kilidi birakildiktan sonra, ayri bir mesajla acilir
                haber(WM_KALDIR);
                return;
            }
            "cik" => {
                blue_light::sifirla();
                unsafe { PostQuitMessage(0) };
                return;
            }
            "bildirim" => a.pil_bildirim = !a.pil_bildirim,
            "muzik" => {
                a.muzik = !a.muzik;
                media::komut(media::Komut::Yenile);
            }
            "sarki" => a.sarki_degisince = !a.sarki_degisince,
            "cizgi" => a.ince_cizgi = !a.ince_cizgi,
            "oyun" => a.oyunda_gizle = !a.oyunda_gizle,
            "gecir" => a.tikla_gecir = !a.tikla_gecir,
            "huzme" => a.huzme = !a.huzme,
            "ortala" => {
                a.ada_yer = None;
                yerlestir = true;
            }
            "baslangic" => {
                a.baslangicta = !a.baslangicta;
                settings::baslangic_ayarla(a.baslangicta);
            }
            "hatirlat" => a.sarj_hatirlat = !a.sarj_hatirlat,
            "zaman_oyun" => a.zaman_oyunda = !a.zaman_oyunda,
            "pil_ses" => {
                a.pil_ses = !a.pil_ses;
                if a.pil_ses {
                    sounds::cal(sounds::Ses::Azaldi);
                }
            }
            "tema_izle" => {
                a.tema_izle = !a.tema_izle;
                self.ada.ayar_uygula(&self.ayar);
            }
            "hava_f" => a.hava_f = !a.hava_f,
            "hava_mph" => a.hava_mph = !a.hava_mph,
            "guncelleme_bildirim" => a.guncelleme_bildirim = !a.guncelleme_bildirim,
            "saat_12" => a.saat_12 = !a.saat_12,
            "saat_saniye" => a.saat_saniye = !a.saat_saniye,
            "rahatsiz" => {
                a.rahatsiz = !a.rahatsiz;
                radio::dnd_ayarla(a.rahatsiz, telsiz_haber);
                // acik bildirimler hemen kalksin
                self.ada.bildirimleri_temizle();
            }
            "mavi_oto_dongu" => {
                a.mavi_oto = (a.mavi_oto + 1) % 3;
                if a.mavi_oto != 0 {
                    // ekran listesi bos olabilir (sekme hic acilmadiysa): tara, liste gelince filtre uygulanir
                    brightness::tara();
                }
            }
            // saat araligi: her tikta 30 dakika ileri (gece yarisini asinca basa doner)
            "mavi_bas_ileri" => a.mavi_bas = (a.mavi_bas + 30) % 1440,
            "mavi_bit_ileri" => a.mavi_bit = (a.mavi_bit + 30) % 1440,
            "mavi_bas_geri" => a.mavi_bas = (a.mavi_bas + 1440 - 30) % 1440,
            "mavi_bit_geri" => a.mavi_bit = (a.mavi_bit + 1440 - 30) % 1440,
            "pano_sure_ac" => {
                a.pano_sure_acik = !a.pano_sure_acik;
                if a.pano_sure_acik && a.pano_sure_dk == 0 {
                    a.pano_sure_dk = 60;
                }
            }
            "hid_tani" => {
                self.ada.hid_tani_yaz(&self.ayar);
                return;
            }
            "ses_gosterge" => a.ses_gostergesi = !a.ses_gostergesi,
            "kilit_gosterge" => a.kilit_gostergesi = !a.kilit_gostergesi,
            "ag_bildirim" => a.ag_bildirim = !a.ag_bildirim,
            "kamera_isigi" => a.kamera_isigi = !a.kamera_isigi,
            "mik_isigi" => a.mik_isigi = !a.mik_isigi,
            "pano_resim" => a.pano_resim = !a.pano_resim,
            "buyutulmus_ince" => a.buyutulmus_ince = !a.buyutulmus_ince,
            s if s.starts_with("cark:") => {
                if let Ok(idx) = s[5..].parse::<usize>() {
                    if idx < 4 {
                        a.cark_eylemler[idx] = island::cark::sonraki_eylem(&a.cark_eylemler[idx]).to_string();
                    }
                }
            }
            "sarki_sozleri" => {
                a.sarki_sozleri = !a.sarki_sozleri;
                if !a.sarki_sozleri {
                    lyrics::temizle();
                    self.ada.sozler_guncellendi();
                } else if let Some(s) = battery::kilit(&media::SARKI).clone() {
                    lyrics::iste(s.baslik, s.sanatci, s.album, s.sure_ms, soz_haber);
                }
            }
            "zaman_ses" => {
                a.zaman_ses = !a.zaman_ses;
                if a.zaman_ses {
                    sounds::cal(sounds::Ses::SureDoldu);
                }
            }
            _ => {
                if let Some(s) = id.strip_prefix("mavi_oto:").and_then(|s| s.parse::<u8>().ok()) {
                    a.mavi_oto = s.min(2);
                    if a.mavi_oto != 0 {
                        brightness::tara();
                    }
                } else if let Some(s) = id.strip_prefix("pano_sure:").and_then(|s| s.parse::<u32>().ok()) {
                    a.pano_sure_dk = s.min(1440);
                    a.pano_sure_acik = s > 0;
                } else if let Some(s) = id.strip_prefix("hava_aralik:").and_then(|s| s.parse::<u8>().ok()) {
                    a.hava_aralik = if matches!(s, 1 | 4 | 24) { s } else { 1 };
                } else if let Some((k, d)) = id.strip_prefix("adim:").and_then(|s| s.rsplit_once(':')).and_then(|(k, d)| Some((k, d.parse::<i32>().ok()?))) {
                    let ayar_u32 = |v: u32, d: i32, en: u32, cok: u32| (v as i32 + d).clamp(en as i32, cok as i32) as u32;
                    match k {
                        "pomo_calisma" => a.pomo_calisma = ayar_u32(a.pomo_calisma, d, 1, 180),
                        "pomo_mola" => a.pomo_mola = ayar_u32(a.pomo_mola, d, 1, 60),
                        "pomo_uzun" => a.pomo_uzun = ayar_u32(a.pomo_uzun, d, 1, 120),
                        "pano_saat" | "pano_dak" => {
                            // saat 0..24, dakika 0..55 (5'er); ikisi birbirinden bagimsiz, sonda basa doner
                            let (mut sa, mut dk) = (a.pano_sure_dk as i32 / 60, a.pano_sure_dk as i32 % 60 / 5 * 5);
                            if k == "pano_saat" {
                                sa = (sa + d.signum()).rem_euclid(25);
                            } else {
                                dk = (dk + 5 * d.signum()).rem_euclid(60);
                            }
                            if sa == 24 {
                                dk = 0;
                            }
                            // 0 sa 0 dk anlamsiz (anahtar acik ama hicbir sey silinmez): asagi inerken 24 saate, yukari cikarken 5 dakikaya gec
                            if sa == 0 && dk == 0 {
                                if d < 0 {
                                    sa = 24;
                                } else {
                                    dk = 5;
                                }
                            }
                            a.pano_sure_dk = (sa * 60 + dk) as u32;
                        }
                        "pomo_tur" => a.pomo_tur = ayar_u32(a.pomo_tur as u32, d, 1, 12) as u8,
                        _ => {}
                    }
                } else if let Some((cihaz, v)) = id.strip_prefix("mavi:").and_then(|s| s.rsplit_once(':')).and_then(|(c, v)| Some((c, v.parse::<u8>().ok()?))) {
                    let v = v.min(100);
                    if a.mavi_oto != 0 {
                        // otomatik acik: kaydirici gece gucunu ayarlar
                        a.mavi_oto_guc = v.clamp(1, 100);
                    } else if cihaz == "*" {
                        for e in brightness::EKRANLAR.lock().map(|l| l.clone()).unwrap_or_default() {
                            a.mavi.insert(e.cihaz, v);
                        }
                    } else {
                        a.mavi.insert(cihaz.to_string(), v);
                    }
                    a.mavi.retain(|_, v| *v > 0);
                    self.mavi_uygula(true);
                } else if let Some(s) = id.strip_prefix("sinir:").and_then(|s| s.parse().ok()) {
                    a.dusuk_sinir = s;
                } else if let Some(s) = id.strip_prefix("saydam:").and_then(|s| s.parse::<u8>().ok()) {
                    a.saydamlik = s.clamp(30, 100);
                } else if let Some(ad) = id.strip_prefix("muzik_disla:") {
                    let k = ad.trim().to_lowercase();
                    if !k.is_empty() {
                        if a.muzik_dislanan.iter().any(|x| x.to_lowercase() == k) {
                            a.muzik_dislanan.retain(|x| x.to_lowercase() != k);
                        } else {
                            a.muzik_dislanan.push(ad.trim().to_string());
                        }
                    }
                } else if let Some(k) = id.strip_prefix("sekme:") {
                    if a.gizli_sekmeler.iter().any(|g| g == k) {
                        a.gizli_sekmeler.retain(|g| g != k);
                    } else if island::Sekme::bul(k).is_some() && a.gizli_sekmeler.len() + 1 < island::Sekme::ANA.len() {
                        // en az bir sekme acik kalmali
                        a.gizli_sekmeler.push(k.to_string());
                    }
                } else if let Some(m) = id.strip_prefix("pano+:").filter(|_| cfg!(feature = "deneme")) {
                    // deneme kapisi: panoya dokunmadan listeye ekle
                    self.ada.pano.deneme_ekle(m);
                    self.ada.ciz();
                    return;
                } else if id == "olcum" && cfg!(feature = "deneme") {
                    // deneme kapisi: 2000 kare art arda ciz, suresini gunluge yaz (hiz karsilastirmasi)
                    let t = std::time::Instant::now();
                    for _ in 0..2000 {
                        self.ada.ciz();
                    }
                    gunluk(&format!("olcum: 2000 kare {} ms", t.elapsed().as_millis()));
                    return;
                } else if let Some(v) = id.strip_prefix("surum:").filter(|_| cfg!(feature = "deneme")) {
                    // deneme kapisi: yeni surum varmis gibi guncelleme hapini goster
                    *battery::kilit(&updater::YENI) = Some(v.to_string());
                    self.ada.ciz();
                    return;
                } else if let Some(k) = id.strip_prefix("git:").filter(|_| cfg!(feature = "deneme")).and_then(island::Sekme::bul) {
                    // deneme kapisi: sekmeye gec
                    self.ada.sekme_sec(k);
                    self.ada.ciz();
                    return;
                } else if let Some(_m) = id.strip_prefix("gizlilik:").filter(|_| cfg!(feature = "deneme")) {
                    #[cfg(feature = "deneme")]
                    {
                        let mod_ = match _m {
                            "kamera" => 1,
                            "mik" => 2,
                            "ikisi" => 3,
                            _ => 0,
                        };
                        privacy::DENEME_MOD.store(mod_, std::sync::atomic::Ordering::Relaxed);
                        {
                            let mut d = battery::kilit(&privacy::DURUM);
                            d.kamera = if mod_ & 1 != 0 {
                                vec![privacy::Kullanan { anahtar: "camera".into(), ad: "Camera (Test)".into() }]
                            } else {
                                Vec::new()
                            };
                            d.mikrofon = if mod_ & 2 != 0 {
                                vec![privacy::Kullanan { anahtar: "mic".into(), ad: "Mic (Test)".into() }]
                            } else {
                                Vec::new()
                            };
                        }
                        privacy::KONUSUYOR.store(mod_ & 2 != 0, std::sync::atomic::Ordering::Relaxed);
                        privacy::konusma_uyandir();
                        self.ada.gizlilik_degisti(&self.ayar);
                        self.ada.ciz();
                    }
                    return;
                } else if id == "mavi_tazele" {
                    self.mavi_uygula(true);
                    return;
                } else if let Some(k) = id.strip_prefix("dil:") {
                    a.dil = k.to_string();
                    i18n::ayarla(k);
                    self.ada.dil_yenile();
                    // menu ve ipuclari yeni dille bastan kurulur (eski simgeler kaldirilir)
                    self.tepsi = tray::Tepsi::yeni(&self.ayar, &island::ekranlar());
                } else if let Some(veri) = id.strip_prefix("pil_ad:") {
                    if let Some((cid, ad)) = veri.split_once('\t') {
                        let temiz = ad.trim();
                        if temiz.is_empty() {
                            a.pil_adlar.remove(cid);
                        } else {
                            a.pil_adlar.insert(cid.to_string(), temiz.to_string());
                        }
                    }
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
        self.tepsi.isaretleri_esitle(&self.ayar, &island::ekranlar());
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
        WM_MOUSEMOVE => {
            ile(|u| u.ada.fare_hareket(x, y, &u.ayar));
            // raftan bir dosya tutulup cekildi: surukleme fare birakilana kadar burada surer (ada kilitli degil)
            if let Some(p) = ile(|u| u.ada.raf_cikar.take()).flatten() {
                shelf::disari_surukle(&p);
                ile(|u| u.ada.raf_cikarildi(&u.ayar));
            }
            Some(())
        }
        shelf::WM_RAF => ile(|u| match wp.0 {
            1 => u.ada.raf_geldi(&u.ayar),
            2 => {
                let yollar = shelf::GELEN.with(|g| std::mem::take(&mut *g.borrow_mut()));
                u.ada.raf_birakildi(yollar, &u.ayar);
            }
            4 => u.ada.raf_hareket(),
            _ => u.ada.raf_birakildi(Vec::new(), &u.ayar),
        }),
        WM_MOUSELEAVE => ile(|u| u.ada.fare_cikti()),
        0x0215 /* WM_CAPTURECHANGED */ => ile(|u| {
            u.ada.yakalama_gitti(&u.ayar);
            u.gorunus_kaydet();
            if let Some(i) = u.ada.istek.take() {
                u.menu_secildi(&i);
                u.ada.ciz();
            }
        }),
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
                u.ayar.ada_yer = u.ada.birakilan_yer.take();
                u.menu_secildi(&format!("ekran:{e}"));
            }
            u.gorunus_kaydet();
        }),
        0x0204 /* WM_RBUTTONDOWN */ | 0x0207 /* WM_MBUTTONDOWN */ => ile(|u| u.ada.cark_bas(x, y, &u.ayar)),
        0x0205 /* WM_RBUTTONUP */ | 0x0208 /* WM_MBUTTONUP */ => ile(|u| {
            u.ada.cark_birak(x, y, &u.ayar);
            if let Some(i) = u.ada.istek.take() {
                u.menu_secildi(&i);
                u.ada.ciz();
            }
        }),
        WM_MOUSEWHEEL => ile(|u| u.ada.tekerlek(((wp.0 >> 16) & 0xffff) as u16 as i16)),
        WM_CLIPBOARDUPDATE => ile(|u| u.ada.pano_degisti()),
        0x0102 /* WM_CHAR */ => ile(|u| {
            u.ada.tus(wp.0 as u32, &u.ayar);
            if let Some(i) = u.ada.istek.take() {
                u.menu_secildi(&i);
                u.ada.ciz();
            }
            u.konum_kaydet();
        }),
        0x0008 /* WM_KILLFOCUS */ => ile(|u| {
            u.ada.duzen_bitir();
            u.ada.odak_gitti();
            u.ada.guncelle(&u.ayar);
        }),
        WM_KALDIR => {
            if uninstall::sor_ve_baslat() {
                blue_light::sifirla();
                unsafe { PostQuitMessage(0) };
            }
            None
        }
        WM_PARLAKLIK => ile(|u| {
            // ekran listesi geldi: otomatik mavi isik varsa simdi uygulanabilir
            if MAVI_OTO.load(Ordering::Relaxed) == 1 {
                u.mavi_uygula(true);
            }
            u.ada.parlaklik_disaridan();
            u.ada.guncelle(&u.ayar)
        }),
        WM_HAVA => ile(|u| {
            u.ada.guncelle(&u.ayar);
            u.konum_kaydet();
            if u.ayar.mavi_oto != 0 {
                u.mavi_uygula(false);
            }
        }),
        WM_GUNCELLEME => ile(|u| {
            if updater::DURUM.load(std::sync::atomic::Ordering::Relaxed) == 3 {
                blue_light::sifirla();
                unsafe { PostQuitMessage(0) };
                return;
            }
            let yeni = updater::YENI.lock().ok().and_then(|y| y.clone());
            if let Some(v) = yeni {
                if u.ayar.guncelleme_bildirim && u.ayar.bildirilen_surum != v {
                    u.ayar.bildirilen_surum = v.clone();
                    u.ayar.kaydet();
                    u.ada.guncelleme_bildirimi(&v, &u.ayar);
                }
            }
            u.ada.guncelle(&u.ayar);
        }),
        WM_AG => ile(|u| {
            let olaylar: Vec<_> = battery::kilit(&network::OLAYLAR).drain(..).collect();
            for o in olaylar {
                u.ada.ag_olayi(o, &u.ayar);
            }
        }),
        WM_SES => ile(|u| u.ada.ses_degisti(&u.ayar)),
        WM_SES_CIHAZ => {
            SES_IZLE.with(|s| {
                if let Some(s) = s.try_borrow_mut().ok().as_mut().and_then(|g| g.as_mut()) {
                    s.yenile();
                }
            });
            ile(|u| u.ada.ses_cihazi_degisti())
        }
        WM_GIZLILIK => ile(|u| {
            u.ada.gizlilik_degisti(&u.ayar);
        }),
        island::refleks::WM_CIP => ile(|u| u.ada.cip_al(&u.ayar)),
        WM_INPUT => {
            if KILIT_IZLE.with(|c| c.get().0) && klavye_girdisi(lp) {
                // tus islendikten sonra gercek durumu oku (bizim saymamiz kayabilir)
                KILIT_IZLE.with(|c| c.update(|(a, _, y)| (a, true, y)));
                unsafe { SetTimer(Some(hwnd), ZAMAN_KILIT, 40, None) };
            }
            None
        }
        WM_TIMER if wp.0 == ZAMAN_KILIT => ile(|u| {
            unsafe {
                let _ = KillTimer(Some(hwnd), ZAMAN_KILIT);
            }
            KILIT_IZLE.with(|c| c.update(|(a, _, y)| (a, false, y)));
            if let Some((caps, acik)) = kilit_degisimi() {
                u.ada.kilit_degisti(caps, acik, &u.ayar);
            }
        }),
        WM_TIMER => ile(|u| match wp.0 {
            island::ZAMAN_ANIM => u.ada.anim_adim(),
            island::ZAMAN_KAPAT => u.ada.kapat_zamani(&u.ayar),
            island::ZAMAN_SANIYE => {
                u.ada.saniye(&u.ayar);
                if u.ayar.mavi_oto != 0 {
                    u.mavi_uygula(false);
                }
                u.mavi_sayac = (u.mavi_sayac + 1) % 60;
                if u.mavi_sayac == 0
                    && (MAVI_OTO.load(Ordering::Relaxed) == 1
                        || (u.ayar.mavi_oto == 0 && !u.ayar.mavi.is_empty()))
                {
                    u.mavi_uygula(true);
                }
                if u.ayar.kilit_gostergesi {
                    if let Some((caps, acik)) = kilit_degisimi() {
                        u.ada.kilit_degisti(caps, acik, &u.ayar);
                    }
                }
            }
            island::ZAMAN_CANLI => u.ada.canli_adim(&u.ayar),
            island::ZAMAN_OSD => u.ada.osd_bitti(&u.ayar),
            island::ZAMAN_GECIS => u.ada.gecis_yokla(&u.ayar),
            island::ZAMAN_IPUCU => u.ada.ipucu_zamani(),
            _ => {}
        }),
        WM_PIL => ile(|u| {
            let olaylar: Vec<battery::Olay> = battery::kilit(&battery::OLAYLAR).drain(..).collect();
            for o in &olaylar {
                u.ada.pil_olayi(o, &u.ayar);
            }
            u.simgeleri_guncelle();
            u.ada.guncelle(&u.ayar);
        }),
        WM_MUZIK => ile(|u| {
            if u.ayar.sarki_sozleri {
                if let Some(s) = battery::kilit(&media::SARKI).clone() {
                    lyrics::iste(s.baslik, s.sanatci, s.album, s.sure_ms, soz_haber);
                } else {
                    lyrics::temizle();
                    u.ada.sozler_guncellendi();
                }
            }
            if media::DEGISTI.swap(false, Ordering::Relaxed) {
                u.ada.sarki_degisti(&u.ayar);
            }
            u.ada.guncelle(&u.ayar);
        }),
        WM_SOZ => ile(|u| u.ada.sozler_guncellendi()),
        WM_DONUSTUR => ile(|u| u.ada.donustur_olay_isle(&u.ayar)),
        WM_RENK => ile(|u| u.ada.renk_secildi(&u.ayar)),
        WM_TELSIZ => ile(|u| {
            u.ayar.rahatsiz = radio::DND_ACIK.load(Ordering::Acquire);
            if u.ayar.rahatsiz {
                u.ada.bildirimleri_temizle();
            }
            u.tepsi.isaretleri_esitle(&u.ayar, &island::ekranlar());
            u.ada.guncelle(&u.ayar);
        }),
        WM_DISPLAYCHANGE | WM_DPICHANGED => ile(|u| {
            let liste = island::ekranlar();
            brightness::tara();
            u.mavi_deneme = 0;
            u.mavi_uygula(true);
            u.tepsi.ekranlari_kur(&u.ayar, &liste);
            u.ada.yerlestir(&u.ayar);
            u.ada.guncelle(&u.ayar);
        }),
        WM_SETTINGCHANGE => ile(|u| {
            if u.tepsi.tema_degisti() {
                u.simgeleri_guncelle();
            }
            if u.ayar.tema_izle {
                u.ada.ayar_uygula(&u.ayar);
                u.ada.ciz();
            }
        }),
        WM_WTSSESSION_CHANGE => {
            if wp.0 as u32 == WTS_SESSION_UNLOCK {
                ile(|u| {
                    u.mavi_deneme = 0;
                    u.mavi_uygula(true);
                });
            }
            None
        }
        WM_POWERBROADCAST => {
            if matches!(wp.0 as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) {
                gunluk("uykudan uyandi");
                let _ = kilit_degisimi();
                network::uyandi();
                ile(|u| {
                    brightness::tara();
                    u.mavi_deneme = 0;
                    u.mavi_uygula(true);
                });
                battery::simdi_oku();
                media::komut(media::Komut::Yenile);
            }
            None
        }
        #[cfg(feature = "deneme")]
        WM_COPYDATA => {
            // Deneme kapisi sadece data\deneme dosyasi varsa acik (programlar arasi komut yollamak icin)
            if lp.0 == 0 || !settings::veri_klasoru().join("deneme").exists() {
                return LRESULT(0);
            }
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
        #[cfg(feature = "deneme")]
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
        0x0016 => {
            // WM_ENDSESSION: Windows kapanirken renk egrisini eski haline getir
            if wp.0 != 0 {
                blue_light::sifirla();
            }
            None
        }
        WM_DESTROY => {
            convert::end();
            blue_light::sifirla();
            let _ = unsafe { WTSUnRegisterSessionNotification(hwnd) };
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

/// Demo pil modu yalnizca gelistirme/deneme derlemelerinde etkin; yayin derlemesinde kapali.
#[cfg(any(debug_assertions, feature = "deneme"))]
fn demo_pil_aktif() -> bool {
    std::env::var("NIMBO_DEMO_PIL").is_ok_and(|v| v == "1")
}

#[cfg(not(any(debug_assertions, feature = "deneme")))]
fn demo_pil_aktif() -> bool {
    false
}

fn main() {
    let demo_pil = demo_pil_aktif();
    // Windows'un "Yuklu uygulamalar" listesinden gelen kaldirma istegi
    if std::env::args().any(|a| a == "--uninstall") {
        let ayar = Ayarlar::ac();
        i18n::ayarla(&ayar.dil);
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        uninstall::sor_ve_baslat();
        blue_light::sifirla();
        return;
    }
    unsafe {
        // Tek kopya
        // deneme/demo surumu kendi kilidini kullanir: kullanicinin gercek Nimbo'su acikken de calisabilsin
        #[cfg(feature = "deneme")]
        let _kilit = CreateMutexW(None, true, if demo_pil { w!("Local\\AdaTekKopyaDemo") } else { w!("Local\\AdaTekKopyaDeneme") });
        #[cfg(not(feature = "deneme"))]
        let _kilit = CreateMutexW(None, true, if demo_pil { w!("Local\\AdaTekKopyaDemo") } else { w!("Local\\AdaTekKopya") });
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        gunluk("Nimbo basladi");
        let mut ayar = Ayarlar::ac();
        ayar.rahatsiz = radio::dnd_oku();
        i18n::ayarla(&ayar.dil);
        // eski surumun sabit listeden secilen sehri -> konum
        if ayar.hava_konum.is_none() {
            ayar.hava_konum = ayar.hava_sehir.take().and_then(|a| weather::eski_sehir(&a));
        }
        // Ilk acilis: kucuk kurulum penceresi (masaustu kisayolu, Windows ile baslama, Baslat menusu)
        if !demo_pil && ayar.masaustu_sorulsun {
            ayar.masaustu_sorulsun = false;
            let Some(s) = setup::goster(setup::Secim { masaustu: ayar.masaustu_kisayol, baslangic: ayar.baslangicta, baslat: ayar.uygulama_listesi }) else {
                // kurulum iptal edildi: hicbir sey yazilmadan kapan (bir sonraki acilista yine sorulur)
                gunluk("kurulum iptal edildi");
                return;
            };
            ayar.masaustu_kisayol = s.masaustu;
            ayar.baslangicta = s.baslangic;
            ayar.uygulama_listesi = s.baslat;
            ayar.kaydet();
            uninstall::masaustu_kisayolu(ayar.masaustu_kisayol);
        }
        // Baslangic kaydi elle silinmis ya da exe tasinmis olabilir: ayara uydur
        if !demo_pil && ayar.baslangicta != settings::baslangicta_mi() {
            settings::baslangic_ayarla(ayar.baslangicta);
        }
        // Windows uygulama listesi kaydi (yol ve surum guncel kalsin)
        if !demo_pil {
            uninstall::liste_kaydi(ayar.uygulama_listesi);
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
        if let Err(e) = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) {
            gunluk(&format!("oturum bildirimi dinlenemiyor: {e}"));
        }

        let mut ada = match Ada::yeni(hwnd, &ayar) {
            Ok(a) => a,
            Err(e) => {
                gunluk(&format!("cizim kurulamadi: {e}"));
                return;
            }
        };
        let liste = island::ekranlar();
        let tepsi = Tepsi::yeni(&ayar, &liste);
        ada.yerlestir(&ayar);
        let mut u = Uygulama { ayar: std::mem::take(&mut ayar), ada, tepsi, mavi_deneme: 0, mavi_sayac: 0 };
        u.ayarlari_uygula();
        u.simgeleri_guncelle();
        u.ada.guncelle(&u.ayar);
        UYG.with(|k| *k.borrow_mut() = Some(u));
        shelf::hedef_kur(hwnd);

        SetTimer(Some(hwnd), island::ZAMAN_SANIYE, 1000, None);
        battery::baslat(|| haber(WM_PIL));
        updater::baslat(|| haber(WM_GUNCELLEME));
        media::baslat(|| haber(WM_MUZIK));
        visualizer::baslat();
        brightness::baslat(|| haber(WM_PARLAKLIK));
        // otomatik mavi isik icin monitor listesi acilista da lazim (sekme acilana kadar beklemesin)
        ile(|u| {
            if u.ayar.mavi_oto != 0 {
                brightness::tara();
            }
        });
        radio::yenile(telsiz_haber);
        SES_IZLE.with(|s| *s.borrow_mut() = Some(audio::SesIzleyici::baslat(|| haber(WM_SES), || haber(WM_SES_CIHAZ))));
        privacy::baslat(|| haber(WM_GIZLILIK));
        network::baslat(|| haber(WM_AG));
        let sehir = UYG.with(|k| k.borrow().as_ref().and_then(|u| u.ayar.hava_konum.clone()));
        weather::baslat(sehir, || haber(WM_HAVA));
        // Pano gecmisi icin: pano her degistiginde WM_CLIPBOARDUPDATE gelsin
        if let Err(e) = windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd) {
            gunluk(&format!("pano dinlenemiyor: {e}"));
        }

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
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
