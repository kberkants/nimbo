//! Pil okuma is parcacigi. 60 saniyede bir (ya da istenince hemen) cihazlari okur, son durumu
//! ortak listeye koyar, olaylari (baglandi, sarj basladi, doldu, azaldi) kuyruga ekler ve
//! pencereye haber verir.

use crate::battery_hid::{self, Durum};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hal {
    Acik { seviye: u8, sarj: bool },
    /// Alicisi takili ama cihaz cevap vermiyor (kapali ya da uykuda).
    Kapali { son: Option<u8> },
}

#[derive(Clone, Debug)]
pub struct Cihaz {
    pub id: &'static str,
    pub ad: &'static str,
    /// headset, mouse, keyboard
    pub tur: &'static str,
    pub hal: Hal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OlayTur {
    Baglandi,
    SarjBasladi,
    Doldu,
    Seviye,
    Azaldi,
    /// %5'in altina indi: oyundayken de gosterilir
    Kritik,
}

#[derive(Clone, Debug)]
pub struct Olay {
    pub tur: OlayTur,
    pub ad: &'static str,
    pub cihaz_tur: &'static str,
    pub seviye: u8,
}

/// Alicisi takili olan cihazlar (son tur).
pub static CIHAZLAR: Mutex<Vec<Cihaz>> = Mutex::new(Vec::new());
pub static OLAYLAR: Mutex<VecDeque<Olay>> = Mutex::new(VecDeque::new());
pub const KRITIK: u8 = 5;
/// Dusuk pil siniri (%).
pub static SINIR: AtomicU8 = AtomicU8::new(20);
static TETIK: Mutex<Option<Sender<()>>> = Mutex::new(None);

pub fn kilit<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Okuma turunu hemen baslatir.
/// Elle baslatilan tarama suruyor mu (arayuzde "Taraniyor" icin)
pub static TARANIYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tarama dugmesi: ayni okuma, ama bitene kadar TARANIYOR yanar.
pub fn tara_istegi() {
    TARANIYOR.store(true, Ordering::Relaxed);
    // pili olmadigi bilinen cihazlara elle taramada yeniden sorulur
    battery_hid::onbellek_temizle();
    simdi_oku();
}

pub fn simdi_oku() {
    if let Some(t) = kilit(&TETIK).as_ref() {
        let _ = t.send(());
    }
}

pub fn baslat(haber: fn()) {
    let (tx, rx) = mpsc::channel::<()>();
    *kilit(&TETIK) = Some(tx);
    std::thread::Builder::new()
        .name("pil".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            // oyun kolu pil raporu (WinRT) icin
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let mut api = loop {
                match hidapi::HidApi::new() {
                    Ok(a) => break a,
                    Err(e) => {
                        crate::settings::gunluk(&format!("hidapi acilamadi: {e}"));
                        std::thread::sleep(Duration::from_secs(10));
                    }
                }
            };
            let mut ilk = true;
            let mut bekleyen = false;
            loop {
                // Elle tarama yalnizca TARANIYOR true iken baslar; en az 800 ms gosterilir.
                let elle = TARANIYOR.load(Ordering::Relaxed);
                let bas = std::time::Instant::now();
                tur_yap(&mut api, ilk);
                ilk = false;
                if elle && !bekleyen {
                    let gecen = bas.elapsed();
                    let en_az = Duration::from_millis(800);
                    if gecen < en_az {
                        std::thread::sleep(en_az - gecen);
                    }
                }
                if elle && !bekleyen {
                    TARANIYOR.store(false, Ordering::Relaxed);
                }
                haber();
                if bekleyen {
                    bekleyen = false;
                    continue;
                }
                match rx.recv_timeout(Duration::from_secs(60)) {
                    Ok(()) => {
                        while rx.try_recv().is_ok() {}
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if rx.try_recv().is_ok() {
                            bekleyen = true;
                            while rx.try_recv().is_ok() {}
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .ok();
}

/// Bir cihaz en son ne zaman listede goruldu. Uykudan uyanan kablosuz cihazlar icin "baglandi" denmesin diye:
/// sadece uzun suredir (BAGLANDI_ARA) hic gorulmeyen ya da ilk kez gelen cihaz "baglandi" sayilir.
static SON_GORULME: Mutex<Vec<(&'static str, std::time::Instant)>> = Mutex::new(Vec::new());
static SON_UYARI: Mutex<Vec<(&'static str, u8)>> = Mutex::new(Vec::new());
static SON_DOLDU: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
const BAGLANDI_ARA: Duration = Duration::from_secs(30 * 60);

fn uyari_tohumla(id: &'static str, seviye: u8, sarj: bool, sinir: u8) {
    if sarj {
        return;
    }
    if let Some((esik, _)) = pil_esigi(seviye, sinir) {
        let mut l = kilit(&SON_UYARI);
        if !l.iter().any(|x| x.0 == id) {
            l.push((id, esik));
        }
    }
}

fn uyari_sifirla(id: &'static str, seviye: u8, sarj: bool) {
    if sarj {
        kilit(&SON_UYARI).retain(|x| x.0 != id);
    } else {
        kilit(&SON_UYARI).retain(|x| x.0 != id || seviye < x.1.saturating_add(5));
    }
    if !sarj || seviye <= 95 {
        kilit(&SON_DOLDU).retain(|&x| x != id);
    }
}

fn doldu_izinli(id: &'static str) -> bool {
    let mut l = kilit(&SON_DOLDU);
    if l.contains(&id) {
        false
    } else {
        l.push(id);
        true
    }
}

fn uyari_izinli(id: &'static str, seviye: u8, sarj: bool, sinir: u8) -> bool {
    let Some((esik, _)) = pil_esigi(seviye, sinir) else { return false };
    if sarj {
        return false;
    }
    let mut l = kilit(&SON_UYARI);
    match l.iter_mut().find(|x| x.0 == id) {
        Some(x) if esik < x.1 => {
            x.1 = esik;
            true
        }
        Some(_) => false,
        None => {
            l.push((id, esik));
            true
        }
    }
}

/// Cihaz uzun suredir yoksa (ya da hic gorulmediyse) true; her cagrida son gorulmeyi tazeler.
fn uzun_suredir_yoktu(id: &'static str) -> bool {
    let simdi = std::time::Instant::now();
    let mut l = kilit(&SON_GORULME);
    match l.iter_mut().find(|x| x.0 == id) {
        Some(x) => {
            let uzun = simdi.duration_since(x.1) >= BAGLANDI_ARA;
            x.1 = simdi;
            uzun
        }
        None => {
            l.push((id, simdi));
            true
        }
    }
}

/// Demo pil modu yalnizca gelistirme/deneme derlemelerinde etkin; yayin derlemesinde kapali.
#[cfg(any(debug_assertions, feature = "deneme"))]
fn demo_pil() -> bool {
    std::env::var("NIMBO_DEMO_PIL").is_ok_and(|v| v == "1")
}

fn tur_yap(api: &mut hidapi::HidApi, ilk: bool) {
    #[cfg(any(debug_assertions, feature = "deneme"))]
    if demo_pil() {
        let (sonuclar, geneller) = demo_cihazlar();
        tur_isle(sonuclar, geneller, ilk);
        return;
    }
    let sonuclar = battery_hid::tara(api);
    let geneller = crate::battery_generic::tara();
    tur_isle(sonuclar, geneller, ilk);
}

/// Yalnizca NIMBO_DEMO_PIL=1 iken donanim yerine kullanilan ornek cihazlar.
#[cfg(any(debug_assertions, feature = "deneme"))]
fn demo_cihazlar() -> (Vec<battery_hid::Bulunan>, Vec<crate::battery_generic::Genel>) {
    use crate::battery_generic::Genel;
    use crate::battery_hid::{Bulunan, Durum, Okuma};
    let b = |id: &'static str, ad: &'static str, tur: &'static str, seviye: u8, sarj: bool| Bulunan {
        id,
        ad,
        tur,
        durum: Durum::Okundu(Okuma { seviye, sarj, mv: None }),
    };
    let g = |id: &'static str, ad: &'static str, tur: &'static str, seviye: u8, sarj: bool| Genel {
        id,
        ad,
        tur,
        okuma: Okuma { seviye, sarj, mv: None },
    };
    let sonuclar = vec![
        b("logi:logitech mx master 3s", "Logitech MX Master 3S", "mouse", 85, false),
        b("razer:razer viper v2 pro", "Razer Viper V2 Pro", "mouse", 60, false),
        b("compx:vxe r1 pro", "VXE R1 Pro", "mouse", 45, false),
        b("ss:steelseries arctis nova 7", "SteelSeries Arctis Nova 7", "headset", 72, false),
        b("corsair:corsair void elite", "Corsair Void Elite", "headset", 38, true),
        b("sony:ce6", "Sony DualSense", "gamepad", 90, false),
        b("hyperx:5b7", "HyperX Cloud III Wireless", "headset", 55, false),
        b("hidstd:demo-tablet", "Tablet", "mouse", 65, false),
    ];
    let geneller = vec![
        g("bt:demo-airpods", "AirPods Pro", "headset", 70, false),
        g("kol:demo-xbox", "Xbox Wireless Controller", "gamepad", 82, true),
    ];
    (sonuclar, geneller)
}

fn tur_isle(sonuclar: Vec<battery_hid::Bulunan>, geneller: Vec<crate::battery_generic::Genel>, ilk: bool) {
    let sinir = SINIR.load(Ordering::Relaxed);
    let mut yeni: Vec<Cihaz> = Vec::new();
    let mut olaylar: Vec<Olay> = Vec::new();
    {
        let eski: Vec<Cihaz> = kilit(&CIHAZLAR).clone(); // kilit tarama boyunca tutulmaz
        for s in sonuclar {
            let hal = match s.durum {
                Durum::Yok => continue,
                Durum::Okundu(o) => Hal::Acik { seviye: o.seviye, sarj: o.sarj },
                Durum::Sessiz => {
                    let son = eski.iter().find(|c| c.id == s.id).and_then(|c| match c.hal {
                        Hal::Acik { seviye, .. } => Some(seviye),
                        Hal::Kapali { son } => son,
                    });
                    Hal::Kapali { son }
                }
            };
            let onceki = eski.iter().find(|c| c.id == s.id).map(|c| c.hal);
            let acik = matches!(hal, Hal::Acik { .. });
            // alici takiliyken (uykuda olsa bile) cihaz "burada" sayilir: uykudan uyaninca "baglandi" denmez
            let uzun = uzun_suredir_yoktu(s.id);
            let yeni_gelen = acik && uzun && !matches!(onceki, Some(Hal::Acik { .. }));
            if let Hal::Acik { seviye, sarj } = hal {
                if ilk {
                    uyari_tohumla(s.id, seviye, sarj, sinir);
                }
            }
            if let Some(tur) = olay_bul(onceki, hal, sinir, ilk, yeni_gelen) {
                if let Hal::Acik { seviye, sarj } = hal {
                    let izin = match tur {
                        OlayTur::Seviye | OlayTur::Azaldi | OlayTur::Kritik => uyari_izinli(s.id, seviye, sarj, sinir),
                        OlayTur::Doldu => doldu_izinli(s.id),
                        _ => true,
                    };
                    if izin {
                        olaylar.push(Olay { tur, ad: s.ad, cihaz_tur: s.tur, seviye });
                    }
                }
            }
            if let Hal::Acik { seviye, sarj } = hal {
                uyari_sifirla(s.id, seviye, sarj);
            }
            yeni.push(Cihaz { id: s.id, ad: s.ad, tur: s.tur, hal });
        }
        // Markadan bagimsiz: Bluetooth, oyun kollari, laptop pili
        for g in geneller {
            if yeni.iter().any(|c| c.id == g.id) {
                continue;
            }
            if let Some(pos) = yeni.iter().position(|c| ayni_cihaz(c, g.id, g.ad)) {
                if matches!(yeni[pos].hal, Hal::Acik { .. }) {
                    continue;
                }
                // alici takili ama cihaz Bluetooth'a gecmis: kapali marka girdisini canli Bluetooth okumasiyla degistir
                yeni.remove(pos);
            }
            let hal = Hal::Acik { seviye: g.okuma.seviye, sarj: g.okuma.sarj };
            let onceki = eski.iter().find(|c| c.id == g.id).map(|c| c.hal);
            let yeni_gelen = uzun_suredir_yoktu(g.id) && !matches!(onceki, Some(Hal::Acik { .. }));
            if ilk {
                uyari_tohumla(g.id, g.okuma.seviye, g.okuma.sarj, sinir);
            }
            if let Some(tur) = olay_bul(onceki, hal, sinir, ilk, yeni_gelen) {
                let izin = match tur {
                    OlayTur::Seviye | OlayTur::Azaldi | OlayTur::Kritik => {
                        uyari_izinli(g.id, g.okuma.seviye, g.okuma.sarj, sinir)
                    }
                    OlayTur::Doldu => doldu_izinli(g.id),
                    _ => true,
                };
                if izin {
                    olaylar.push(Olay { tur, ad: g.ad, cihaz_tur: g.tur, seviye: g.okuma.seviye });
                }
            }
            uyari_sifirla(g.id, g.okuma.seviye, g.okuma.sarj);
            yeni.push(Cihaz { id: g.id, ad: g.ad, tur: g.tur, hal });
        }
    }
    *kilit(&CIHAZLAR) = yeni;
    if !olaylar.is_empty() {
        kilit(&OLAYLAR).extend(olaylar);
    }
}

/// Bluetooth (ya da HID pil sinifi) girdisi, marka okuyucusunun zaten okudugu cihaz mi?
/// Ornek: Bluetooth'la bagli "MX Master 3S" hem `logi:` hem `bt:` olarak gelir. Adlardan biri
/// otekini iceriyorsa ayni cihaz sayilir (marka okuyucusu sarj bilgisini de verdigi icin o kalir).
fn ayni_cihaz(marka: &Cihaz, genel_id: &str, genel_ad: &str) -> bool {
    if marka.id.starts_with("sony:") && genel_id.starts_with("kol:") {
        let b = genel_ad.trim().to_lowercase();
        let sony = ["dualsense", "dualshock", "sony", "playstation", "ps4", "ps5"];
        return sony.iter().any(|k| b.contains(k)) || b == "wireless controller";
    }
    if !(genel_id.starts_with("bt:") || genel_id.starts_with("hid:")) || marka.id.starts_with("bt:") {
        return false;
    }
    let a = marka.ad.to_lowercase();
    let b = genel_ad.to_lowercase();
    let b = b.trim();
    b.chars().count() >= 4 && (a.contains(b) || b.contains(a.as_str()))
}

fn pil_esigi(seviye: u8, sinir: u8) -> Option<(u8, OlayTur)> {
    if seviye == 0 || seviye > 90 {
        return None;
    }
    if seviye <= KRITIK {
        return Some((seviye, OlayTur::Kritik));
    }
    let esik = if seviye <= 20 { ((seviye + 4) / 5) * 5 } else { ((seviye + 9) / 10) * 10 };
    let tur = if sinir > 0 && seviye <= sinir { OlayTur::Azaldi } else { OlayTur::Seviye };
    Some((esik, tur))
}

/// Pil Paneli'ndeki kurallarin adaya uyarlanmis hali.
/// `yeni_gelen`: cihaz uzun suredir yoktu (uykudan uyanma degil); sadece o zaman "baglandi" denir.
fn olay_bul(onceki: Option<Hal>, simdi: Hal, sinir: u8, ilk: bool, yeni_gelen: bool) -> Option<OlayTur> {
    let Hal::Acik { seviye, sarj } = simdi else { return None };
    let (eski_acik, eski_seviye, eski_sarj) = match onceki {
        Some(Hal::Acik { seviye, sarj }) => (true, Some(seviye), sarj),
        Some(Hal::Kapali { son }) => (false, son, false),
        None => (false, None, false),
    };
    if !eski_acik && !ilk && yeni_gelen {
        // pili zaten azsa "baglandi" yerine uyari ver, yoksa uyari bir daha hic gelmez
        if let Some((_, tur)) = pil_esigi(seviye, sinir).filter(|_| !sarj && sinir > 0 && seviye <= sinir) {
            return Some(tur);
        }
        return Some(OlayTur::Baglandi);
    }
    if sarj && seviye >= 100 && eski_seviye.is_some_and(|e| e < 100) {
        return Some(OlayTur::Doldu);
    }
    if sarj && !eski_sarj && eski_acik {
        return Some(OlayTur::SarjBasladi);
    }
    if !sarj {
        if let Some((esik, tur)) = pil_esigi(seviye, sinir) {
            if ilk && !matches!(tur, OlayTur::Azaldi | OlayTur::Kritik) {
                return None;
            }
            let eski_esik = eski_seviye.and_then(|e| pil_esigi(e, sinir)).map(|x| x.0);
            if eski_esik.is_none_or(|e| esik < e) {
                return Some(tur);
            }
        }
    }
    None
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kurallar() {
        let a = |s, c| Hal::Acik { seviye: s, sarj: c };
        assert_eq!(olay_bul(None, a(85, false), 20, true, true), None);
        assert_eq!(olay_bul(None, a(50, false), 20, true, true), None);
        assert_eq!(olay_bul(None, a(15, false), 20, true, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(Hal::Kapali { son: Some(50) }), a(50, false), 20, false, true), Some(OlayTur::Baglandi));
        // uykudan uyandi: baglandi denmez
        assert_eq!(olay_bul(Some(Hal::Kapali { son: Some(50) }), a(50, false), 20, false, false), None);
        assert_eq!(olay_bul(Some(a(50, false)), a(50, true), 20, false, true), Some(OlayTur::SarjBasladi));
        assert_eq!(olay_bul(Some(a(99, true)), a(100, true), 20, false, true), Some(OlayTur::Doldu));
        // sarja takilirken ayni turda %100'e gecmisse Doldu kacmasin
        assert_eq!(olay_bul(Some(a(99, false)), a(100, true), 20, false, true), Some(OlayTur::Doldu));
        // 100 -> 20 arasi her %10 dususte: 90, 80, ..., 30, 20
        assert_eq!(olay_bul(Some(a(100, false)), a(99, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(91, false)), a(90, false), 20, false, true), Some(OlayTur::Seviye));
        assert_eq!(olay_bul(Some(a(90, false)), a(89, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(81, false)), a(80, false), 20, false, true), Some(OlayTur::Seviye));
        assert_eq!(olay_bul(Some(a(31, false)), a(30, false), 20, false, true), Some(OlayTur::Seviye));
        // 20, 15, 10, 5, 4, 3, 2, 1 esikleri
        assert_eq!(olay_bul(Some(a(21, false)), a(20, false), 20, false, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(a(20, false)), a(19, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(16, false)), a(15, false), 20, false, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(a(15, false)), a(14, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(11, false)), a(10, false), 20, false, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(a(10, false)), a(9, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(6, false)), a(5, false), 20, false, true), Some(OlayTur::Kritik));
        assert_eq!(olay_bul(Some(a(5, false)), a(4, false), 20, false, true), Some(OlayTur::Kritik));
        assert_eq!(olay_bul(Some(a(4, false)), a(3, false), 20, false, true), Some(OlayTur::Kritik));
        assert_eq!(olay_bul(Some(a(3, false)), a(2, false), 20, false, true), Some(OlayTur::Kritik));
        assert_eq!(olay_bul(Some(a(2, false)), a(1, false), 20, false, true), Some(OlayTur::Kritik));
    }

    #[test]
    fn bluetooth_ikizi() {
        let c = Cihaz { id: "logi:logitech mx master 3s", ad: "Logitech MX Master 3S", tur: "mouse", hal: Hal::Kapali { son: None } };
        assert!(ayni_cihaz(&c, "bt:abc", "MX Master 3S"));
        assert!(!ayni_cihaz(&c, "bt:abc", "MX"));
        assert!(!ayni_cihaz(&c, "kol:x", "MX Master 3S"));
        assert!(!ayni_cihaz(&c, "bt:abc", "Galaxy Buds"));
    }

    #[test]
    fn sony_kol_ikizi() {
        let ds = Cihaz { id: "sony:ce6", ad: "Sony DualSense", tur: "gamepad", hal: Hal::Kapali { son: None } };
        assert!(ayni_cihaz(&ds, "kol:abc", "DualSense Wireless Controller"));
        assert!(ayni_cihaz(&ds, "kol:abc", "Wireless Controller"));
        assert!(!ayni_cihaz(&ds, "kol:abc", "Xbox Wireless Controller"));
        let ds4 = Cihaz { id: "sony:5c4", ad: "Sony DualShock 4", tur: "gamepad", hal: Hal::Kapali { son: None } };
        assert!(ayni_cihaz(&ds4, "kol:abc", "Wireless Controller"));
        assert!(!ayni_cihaz(&ds4, "kol:abc", "Xbox Wireless Controller"));
        assert!(!ayni_cihaz(&ds, "bt:abc", "DualSense Wireless Controller"));
    }

    static TEST_KILIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn sifirla() {
        *kilit(&CIHAZLAR) = Vec::new();
        kilit(&OLAYLAR).clear();
        kilit(&SON_GORULME).clear();
        kilit(&SON_UYARI).clear();
        kilit(&SON_DOLDU).clear();
        SINIR.store(20, Ordering::Relaxed);
    }

    struct Izole(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

    impl Drop for Izole {
        fn drop(&mut self) {
            sifirla();
        }
    }

    fn izole() -> Izole {
        let g = TEST_KILIT.lock().unwrap_or_else(|e| e.into_inner());
        sifirla();
        Izole(g)
    }

    fn acik(id: &'static str, ad: &'static str, tur: &'static str, seviye: u8, sarj: bool) -> battery_hid::Bulunan {
        battery_hid::Bulunan {
            id,
            ad,
            tur,
            durum: Durum::Okundu(battery_hid::Okuma { seviye, sarj, mv: None }),
        }
    }

    fn genel(id: &'static str, ad: &'static str, tur: &'static str, seviye: u8, sarj: bool) -> crate::battery_generic::Genel {
        crate::battery_generic::Genel {
            id,
            ad,
            tur,
            okuma: battery_hid::Okuma { seviye, sarj, mv: None },
        }
    }

    #[test]
    fn tum_markalar_tur_isle_ile_algilanir() {
        let _t = izole();
        let sonuclar = vec![
            acik("logi:logitech mx master 3s", "Logitech MX Master 3S", "mouse", 85, false),
            acik("razer:razer viper v2 pro", "Razer Viper V2 Pro", "mouse", 60, false),
            acik("compx:vxe r1 pro", "VXE R1 Pro", "mouse", 45, false),
            acik("ss:steelseries arctis nova 7", "SteelSeries Arctis Nova 7", "headset", 72, false),
            acik("corsair:corsair void elite", "Corsair Void Elite", "headset", 38, true),
            acik("sony:ce6", "Sony DualSense", "gamepad", 90, false),
            acik("sony:5c4", "Sony DualShock 4", "gamepad", 64, false),
            acik("hyperx:1718", "HyperX Cloud II Wireless", "headset", 50, false),
            acik("hyperx:5b7", "HyperX Cloud III Wireless", "headset", 55, false),
            acik("hyperx:98d", "HyperX Cloud Alpha Wireless", "headset", 77, false),
            acik("hyperx:16c4", "HyperX Cloud Flight Wireless", "headset", 33, false),
            acik("hidstd:demo-tablet", "Tablet", "mouse", 65, false),
        ];
        let geneller = vec![
            genel("bt:demo-airpods", "AirPods Pro", "headset", 70, false),
            genel("kol:demo-xbox", "Xbox Wireless Controller", "gamepad", 82, true),
            genel("laptop", "Laptop", "laptop", 95, true),
        ];
        tur_isle(sonuclar, geneller, true);
        let cihazlar = kilit(&CIHAZLAR).clone();
        assert_eq!(cihazlar.len(), 15);
        let bul = |id: &str| cihazlar.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("eksik cihaz: {id}"));
        for (id, seviye, sarj) in [
            ("logi:logitech mx master 3s", 85u8, false),
            ("razer:razer viper v2 pro", 60, false),
            ("compx:vxe r1 pro", 45, false),
            ("ss:steelseries arctis nova 7", 72, false),
            ("corsair:corsair void elite", 38, true),
            ("sony:ce6", 90, false),
            ("sony:5c4", 64, false),
            ("hyperx:1718", 50, false),
            ("hyperx:5b7", 55, false),
            ("hyperx:98d", 77, false),
            ("hyperx:16c4", 33, false),
            ("hidstd:demo-tablet", 65, false),
            ("bt:demo-airpods", 70, false),
            ("kol:demo-xbox", 82, true),
            ("laptop", 95, true),
        ] {
            assert_eq!(bul(id).hal, Hal::Acik { seviye, sarj }, "{id}");
        }
        assert_eq!(bul("sony:ce6").tur, "gamepad");
        assert_eq!(bul("hyperx:5b7").tur, "headset");
        assert_eq!(bul("laptop").tur, "laptop");
        assert_eq!(bul("hidstd:demo-tablet").tur, "mouse");
    }

    #[test]
    fn logi_bt_ve_sony_kol_cift_karti_tekillestirir() {
        let _t = izole();
        let sonuclar = vec![
            acik("logi:logitech mx master 3s", "Logitech MX Master 3S", "mouse", 85, false),
            acik("sony:ce6", "Sony DualSense", "gamepad", 70, false),
            acik("sony:5c4", "Sony DualShock 4", "gamepad", 62, false),
        ];
        let geneller = vec![
            genel("bt:mx", "MX Master 3S", "mouse", 60, false),
            genel("kol:dualsense", "DualSense Wireless Controller", "gamepad", 75, false),
            genel("kol:ds4", "Wireless Controller", "gamepad", 66, false),
        ];
        tur_isle(sonuclar, geneller, true);
        let cihazlar = kilit(&CIHAZLAR).clone();
        assert_eq!(cihazlar.len(), 3);
        assert!(cihazlar.iter().any(|c| c.id == "logi:logitech mx master 3s" && c.hal == Hal::Acik { seviye: 85, sarj: false }));
        assert!(cihazlar.iter().any(|c| c.id == "sony:ce6" && c.hal == Hal::Acik { seviye: 70, sarj: false }));
        assert!(cihazlar.iter().any(|c| c.id == "sony:5c4" && c.hal == Hal::Acik { seviye: 62, sarj: false }));
        assert!(!cihazlar.iter().any(|c| c.id.starts_with("bt:") || c.id.starts_with("kol:")));
    }

    #[test]
    fn ikinci_turda_azaldi_kritik_sarj_doldu_olaylari() {
        let _t = izole();
        let ilk_sonuclar = vec![
            acik("logi:azaldi", "Logitech Azaldi", "mouse", 30, false),
            acik("logi:kritik", "Logitech Kritik", "mouse", 25, false),
            acik("razer:sarj", "Razer Sarj", "mouse", 50, false),
            acik("ss:doldu", "SteelSeries Doldu", "headset", 99, true),
        ];
        tur_isle(ilk_sonuclar, Vec::new(), true);
        assert!(kilit(&OLAYLAR).is_empty(), "ilk turda olay beklenmiyordu");
        let ikinci_sonuclar = vec![
            acik("logi:azaldi", "Logitech Azaldi", "mouse", 15, false),
            acik("logi:kritik", "Logitech Kritik", "mouse", 4, false),
            acik("razer:sarj", "Razer Sarj", "mouse", 50, true),
            acik("ss:doldu", "SteelSeries Doldu", "headset", 100, true),
        ];
        tur_isle(ikinci_sonuclar, Vec::new(), false);
        let olaylar: Vec<Olay> = kilit(&OLAYLAR).iter().cloned().collect();
        assert_eq!(olaylar.len(), 4);
        let var = |tur: OlayTur, ad: &str, seviye: u8| olaylar.iter().any(|o| o.tur == tur && o.ad == ad && o.seviye == seviye);
        assert!(var(OlayTur::Azaldi, "Logitech Azaldi", 15));
        assert!(var(OlayTur::Kritik, "Logitech Kritik", 4));
        assert!(var(OlayTur::SarjBasladi, "Razer Sarj", 50));
        assert!(var(OlayTur::Doldu, "SteelSeries Doldu", 100));
    }
}
