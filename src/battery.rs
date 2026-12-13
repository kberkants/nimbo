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
                tur_yap(&mut api, ilk);
                ilk = false;
                if !bekleyen {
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
const BAGLANDI_ARA: Duration = Duration::from_secs(30 * 60);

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

fn tur_yap(api: &mut hidapi::HidApi, ilk: bool) {
    let sonuclar = battery_hid::tara(api);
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
            if let Some(tur) = olay_bul(onceki, hal, sinir, ilk, yeni_gelen) {
                if let Hal::Acik { seviye, .. } = hal {
                    olaylar.push(Olay { tur, ad: s.ad, cihaz_tur: s.tur, seviye });
                }
            }
            yeni.push(Cihaz { id: s.id, ad: s.ad, tur: s.tur, hal });
        }
        // Markadan bagimsiz: Bluetooth, oyun kollari, laptop pili
        for g in crate::battery_generic::tara() {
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
            if let Some(tur) = olay_bul(onceki, hal, sinir, ilk, yeni_gelen) {
                olaylar.push(Olay { tur, ad: g.ad, cihaz_tur: g.tur, seviye: g.okuma.seviye });
            }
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
    if !(genel_id.starts_with("bt:") || genel_id.starts_with("hid:")) || marka.id.starts_with("bt:") {
        return false;
    }
    let a = marka.ad.to_lowercase();
    let b = genel_ad.to_lowercase();
    let b = b.trim();
    b.chars().count() >= 4 && (a.contains(b) || b.contains(a.as_str()))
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
        if !sarj && seviye <= KRITIK {
            return Some(OlayTur::Kritik);
        }
        if sinir > 0 && !sarj && seviye <= sinir {
            return Some(OlayTur::Azaldi);
        }
        return Some(OlayTur::Baglandi);
    }
    if sarj && !eski_sarj && eski_acik {
        return Some(OlayTur::SarjBasladi);
    }
    if sarj && seviye >= 100 && eski_seviye.is_some_and(|e| e < 100) {
        return Some(OlayTur::Doldu);
    }
    if !sarj && seviye <= KRITIK && eski_seviye.is_none_or(|e| e > KRITIK) {
        return Some(OlayTur::Kritik);
    }
    if sinir > 0 && !sarj && seviye <= sinir && eski_seviye.is_none_or(|e| e > sinir) {
        return Some(OlayTur::Azaldi);
    }
    None
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kurallar() {
        let a = |s, c| Hal::Acik { seviye: s, sarj: c };
        assert_eq!(olay_bul(None, a(50, false), 20, true, true), None);
        assert_eq!(olay_bul(None, a(15, false), 20, true, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(Hal::Kapali { son: Some(50) }), a(50, false), 20, false, true), Some(OlayTur::Baglandi));
        // uykudan uyandi: baglandi denmez
        assert_eq!(olay_bul(Some(Hal::Kapali { son: Some(50) }), a(50, false), 20, false, false), None);
        assert_eq!(olay_bul(Some(a(50, false)), a(50, true), 20, false, true), Some(OlayTur::SarjBasladi));
        assert_eq!(olay_bul(Some(a(99, true)), a(100, true), 20, false, true), Some(OlayTur::Doldu));
        assert_eq!(olay_bul(Some(a(21, false)), a(20, false), 20, false, true), Some(OlayTur::Azaldi));
        assert_eq!(olay_bul(Some(a(19, false)), a(18, false), 20, false, true), None);
        assert_eq!(olay_bul(Some(a(6, false)), a(5, false), 20, false, true), Some(OlayTur::Kritik));
    }

    #[test]
    fn bluetooth_ikizi() {
        let c = Cihaz { id: "logi:logitech mx master 3s", ad: "Logitech MX Master 3S", tur: "mouse", hal: Hal::Kapali { son: None } };
        assert!(ayni_cihaz(&c, "bt:abc", "MX Master 3S"));
        assert!(!ayni_cihaz(&c, "bt:abc", "MX"));
        assert!(!ayni_cihaz(&c, "kol:x", "MX Master 3S"));
        assert!(!ayni_cihaz(&c, "bt:abc", "Galaxy Buds"));
    }
}
