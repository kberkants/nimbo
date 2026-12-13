//! Cihazlardan pil okuma.
//!
//! Okuma yontemleri HaloBattery'den (github.com/HeyOkay/HaloBattery, MIT lisansli) alindi:
//! - Razer BlackShark V2 HyperSpeed: providers/blackshark_mtk.py
//! - ATK / CompX fareler: providers/pulsar.py ve providers/compx.py
//! Ikisi de 2026-12-11'de test edilen cihazlarda Python ile denendi ve cevap verdi.
//! Lenovo Legion M410'un yontemi Eart123/m410-battery-monitor'dan (MIT): fare pilini kendisi
//! gonderiyor, sadece dinleniyor. Bu henuz test edilen cihazlarda denenmedi.
//! Cihazlara sadece "pilin kac?" sorusu gider; ayar degistiren bir sey gonderilmez.
//!
//! MonsGeek M1 V5 VIA klavye yok: yazilimi (hangshengkeji/qmk_firmware, tri-mode dali,
//! keyboards/akko/m1_v5_uk) pili sadece klavyenin kendi isiklarinda gosteriyor, bilgisayara
//! gondermiyor. VIA ozel kanalinda (wls.h via_custom_defined_id) pil sorusu yok.

use hidapi::{HidApi, HidDevice};
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::sleep;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Okuma {
    pub seviye: u8,
    pub sarj: bool,
    #[allow(dead_code)]
    pub mv: Option<u16>,
}

/// Bir cihazin bu turdaki durumu.
#[derive(Clone, Copy, Debug)]
pub enum Durum {
    /// Cevap verdi.
    Okundu(Okuma),
    /// Alicisi takili ama cihaz cevap vermedi (kapali ya da uykuda).
    Sessiz,
    /// Alicisi da takili degil.
    Yok,
}

pub struct Surucu {
    /// Kayitta kullanilan anahtar. Ayni cihazin kablo ve alici halleri ayni anahtari paylasir.
    pub id: &'static str,
    pub urun: &'static str,
    #[allow(dead_code)]
    pub uretici: &'static str,
    /// cihaz turu: headset, mouse, keyboard.
    pub tur: &'static str,
    pub vid: u16,
    pub pid: u16,
    /// (usage page, usage): konusulacak HID koleksiyonu.
    pub kullanim: (u16, u16),
    pub oku: fn(&HidDevice) -> Option<Okuma>,
}

/// Desteklenen cihazlar. Ayni id'li satirlarda ilk cevap veren kazanir (kablo once,
/// cunku kablo takiliyken alici susar).
pub const SURUCULER: &[Surucu] = &[
    Surucu {
        id: "razer-blackshark-v2-hs",
        urun: "Razer BlackShark V2 HyperSpeed",
        uretici: "Razer",
        tur: "headset",
        vid: 0x1532,
        pid: 0x056E, // kulaklik USB-C kabloyla takiliyken
        kullanim: (0xFF14, 0x0001),
        oku: blackshark_kablo,
    },
    Surucu {
        id: "razer-blackshark-v2-hs",
        urun: "Razer BlackShark V2 HyperSpeed",
        uretici: "Razer",
        tur: "headset",
        vid: 0x1532,
        pid: 0x0565, // 2.4 GHz alici
        kullanim: (0xFF14, 0x0001),
        oku: blackshark_alici,
    },
    Surucu {
        id: "atk-a9-se",
        urun: "ATK A9 SE",
        uretici: "ATK",
        tur: "mouse",
        vid: 0x373B,
        pid: 0x10C9, // "NK mouse NANO" alicisi
        kullanim: (0xFF02, 0x0002),
        oku: compx,
    },
    Surucu {
        id: "legion-m410",
        urun: "Lenovo Legion M410",
        uretici: "Lenovo",
        tur: "mouse",
        vid: 0x17EF,
        pid: 0x6197, // kabloyla takili: sarj oluyor
        kullanim: (0xFF1C, 0x0092),
        oku: legion_kablo,
    },
    Surucu {
        id: "legion-m410",
        urun: "Lenovo Legion M410",
        uretici: "Lenovo",
        tur: "mouse",
        vid: 0x17EF,
        pid: 0x6198, // kablosuz alici
        kullanim: (0xFF1C, 0x0092),
        oku: legion_alici,
    },
];

/// Tani: bagli tum HID cihazlarini data\hid-devices.json dosyasina yazar (VID, PID, kullanim sayfasi).
/// Yeni bir cihaz destegi istenirken bu dosya paylasilir. Cihazlara hicbir sey gonderilmez. Cihaz sayisini dondurur.
pub fn tani_yaz() -> Option<usize> {
    let mut api = HidApi::new().ok()?;
    let _ = api.refresh_devices();
    let liste: Vec<serde_json::Value> = api
        .device_list()
        .map(|d| {
            serde_json::json!({
                "vid": format!("0x{:04X}", d.vendor_id()),
                "pid": format!("0x{:04X}", d.product_id()),
                "usage_page": format!("0x{:04X}", d.usage_page()),
                "usage": format!("0x{:04X}", d.usage()),
                "uretici": d.manufacturer_string().unwrap_or(""),
                "urun": d.product_string().unwrap_or(""),
            })
        })
        .collect();
    let n = liste.len();
    let m = serde_json::to_string_pretty(&liste).ok()?;
    std::fs::write(crate::settings::veri_klasoru().join("hid-devices.json"), m).ok()?;
    Some(n)
}

/// Bu turda bulunan bir cihaz. Marka modulleri (Logitech, Razer...) adlari cihazdan okudugu icin
/// kimlik ve ad calisirken uretilir; `sabitle` ile bir kez saklanir.
pub struct Bulunan {
    pub id: &'static str,
    pub ad: &'static str,
    pub tur: &'static str,
    pub durum: Durum,
}

/// Cihaz kimlik ve adlari pil listesinde &'static str olarak tutuluyor; her biri bir kez saklanir.
pub fn sabitle(s: String) -> &'static str {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static HAVUZ: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut h = HAVUZ.lock().unwrap_or_else(|e| e.into_inner());
    let h = h.get_or_insert_with(HashSet::new);
    if let Some(&v) = h.get(s.as_str()) {
        return v;
    }
    let v: &'static str = Box::leak(s.into_boxed_str());
    h.insert(v);
    v
}

fn derece(d: &Durum) -> u8 {
    match d {
        Durum::Yok => 0,
        Durum::Sessiz => 1,
        Durum::Okundu(_) => 2,
    }
}

/// Listeye ekler; ayni kimlik zaten varsa daha iyi durumu (Yok < Sessiz < Okundu) tutar.
pub fn ekle(liste: &mut Vec<Bulunan>, b: Bulunan) {
    match liste.iter_mut().find(|x| x.id == b.id) {
        Some(x) => {
            if derece(&b.durum) > derece(&x.durum) {
                *x = b;
            }
        }
        None => liste.push(b),
    }
}

/// Sabit tablodaki cihazlar ve marka modullerinin buldugu cihazlar.
pub fn tara(api: &mut HidApi) -> Vec<Bulunan> {
    let _ = api.refresh_devices();
    let mut sonuc: Vec<Bulunan> = Vec::new();
    for s in SURUCULER {
        if sonuc.iter().any(|x| x.id == s.id && matches!(x.durum, Durum::Okundu(_))) {
            continue; // ayni cihaz baska yoldan zaten okundu
        }
        let bilgi = api.device_list().find(|d| {
            d.vendor_id() == s.vid
                && d.product_id() == s.pid
                && (d.usage_page(), d.usage()) == s.kullanim
        });
        let durum = match bilgi {
            None => Durum::Yok,
            Some(b) => match b.open_device(api) {
                Ok(dev) => match (s.oku)(&dev) {
                    Some(o) => Durum::Okundu(o),
                    None => Durum::Sessiz,
                },
                Err(_) => Durum::Sessiz,
            },
        };
        ekle(&mut sonuc, Bulunan { id: s.id, ad: s.urun, tur: s.tur, durum });
    }
    for b in crate::battery_logitech::tara(api).into_iter().chain(crate::battery_razer::tara(api)) {
        ekle(&mut sonuc, b);
    }
    sonuc
}

/// Pil ozelligi olmadigi anlasilan cihazlar (anahtar: marka modulu verir). Her turda yeniden sorulmasin
/// diye tutulur; elle taramada temizlenir.
static PILSIZ: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn pilsiz_mi(anahtar: &str) -> bool {
    PILSIZ.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x == anahtar)
}

pub fn pilsiz_isaretle(anahtar: String) {
    let mut l = PILSIZ.lock().unwrap_or_else(|e| e.into_inner());
    if !l.contains(&anahtar) {
        l.push(anahtar);
    }
}

pub fn onbellek_temizle() {
    PILSIZ.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Bekleyen cevaplari beklemeden at (0 ms).
pub fn hemen_bosalt(dev: &HidDevice) {
    let mut buf = [0u8; 128];
    for _ in 0..64 {
        match dev.read_timeout(&mut buf, 0) {
            Ok(n) if n > 0 => continue,
            _ => return,
        }
    }
}

/// Ayni USB arayuzunun HID koleksiyonlarini eslemek icin yolun ortak kismi:
/// `\\?\hid#vid_046d&pid_c539&mi_02&col01#8&2a3b&0&0000#{..}` -> `\\?\hid#vid_046d&pid_c539&mi_02#8&2a3b&0`
/// ("&colNN" ve ornek kimligindeki son koleksiyon sayaci atilir).
pub fn yol_koku(yol: &str) -> String {
    let k = yol.to_ascii_lowercase();
    let p: Vec<&str> = k.split('#').collect();
    if p.len() < 3 {
        return k;
    }
    let arayuz = match p[1].find("&col") {
        Some(i) => &p[1][..i],
        None => p[1],
    };
    let ornek = match p[2].rfind('&') {
        Some(i) => &p[2][..i],
        None => p[2],
    };
    format!("{}#{}#{}", p[0], arayuz, ornek)
}

/// Kuyrukta bekleyen eski cevaplari at.
fn bosalt(dev: &HidDevice) {
    let mut buf = [0u8; 65];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 30) {
            Ok(n) if n > 0 => continue,
            _ => return,
        }
    }
}

// ---------------- Razer BlackShark V2 HyperSpeed (MediaTek) ----------------

static BS_SIRA: AtomicU8 = AtomicU8::new(0);
const BS_PIL: u8 = 0x21;
const BS_SARJ: u8 = 0x2A;

fn blackshark_alici(dev: &HidDevice) -> Option<Okuma> {
    blackshark(dev, 0x80)
}

fn blackshark_kablo(dev: &HidDevice) -> Option<Okuma> {
    blackshark(dev, 0x00)
}

fn blackshark(dev: &HidDevice, alan: u8) -> Option<Okuma> {
    bosalt(dev);
    let seviye = bs_sor(dev, alan, BS_PIL)?;
    if seviye > 100 {
        return None;
    }
    let sarj = bs_sor(dev, alan, BS_SARJ).map(|v| v > 0).unwrap_or(false);
    Some(Okuma { seviye, sarj, mv: None })
}

/// 64 baytlik GET cercevesi: [0]=02 rapor no, [2]=60|sira, [6]=04, [9]=alan, [10]=komut,
/// [62]=0..61'in XOR'u.
fn bs_sor(dev: &HidDevice, alan: u8, komut: u8) -> Option<u8> {
    let sira = BS_SIRA.fetch_add(1, Ordering::Relaxed) & 0x1F;
    let mut f = [0u8; 64];
    f[0] = 0x02;
    f[2] = 0x60 | sira;
    f[6] = 0x04;
    f[9] = alan;
    f[10] = komut;
    f[62] = f[..62].iter().fold(0, |a, b| a ^ b);
    dev.write(&f).ok()?;

    let mut buf = [0u8; 65];
    for _ in 0..6 {
        let n = dev.read_timeout(&mut buf, 200).ok()?;
        if n == 0 {
            continue;
        }
        let mut p = &buf[..n];
        if p[0] == 0x02 {
            p = &p[1..]; // Windows rapor numarasini basta birakir
        }
        if let Some(v) = bs_coz(p, sira, alan, komut) {
            return Some(v);
        }
    }
    None
}

fn bs_coz(p: &[u8], sira: u8, alan: u8, komut: u8) -> Option<u8> {
    if p.len() < 62 {
        return None;
    }
    if p[1] & 0x1F != sira || p[7] != 0x80 {
        return None;
    }
    if p[8] != alan && !(alan == 0 && p[8] == 0x80) {
        return None;
    }
    if p[9] != komut || p[10] != 0x01 || !(1..=48).contains(&p[11]) {
        return None;
    }
    let x = p[..61].iter().fold(0u8, |a, b| a ^ b);
    if p[61] != x && p[61] != x ^ 0x02 {
        return None;
    }
    Some(p[12])
}

// ---------------- ATK / CompX fareler ----------------

/// 17 baytlik cerceve: [0]=08 (rapor no), [1]=04 guc sorusu, [16]=0x55 - toplam.
/// Cevap: [6]=seviye, [7]=kablo takili mi, [8..10]=milivolt (buyuk uclu).
fn compx(dev: &HidDevice) -> Option<Okuma> {
    bosalt(dev);
    let mut f = [0u8; 17];
    f[0] = 0x08;
    f[1] = 0x04;
    let toplam: u32 = f[..16].iter().map(|&b| b as u32).sum();
    f[16] = (0x55u32.wrapping_sub(toplam) & 0xFF) as u8;
    dev.write(&f).ok()?;

    let mut buf = [0u8; 65];
    for _ in 0..4 {
        let n = dev.read_timeout(&mut buf, 250).ok()?;
        if n == 0 {
            break; // fare uyuyor
        }
        if let Some(o) = compx_coz(&buf[..n]) {
            return Some(o);
        }
        sleep(Duration::from_millis(20));
    }
    None
}

fn compx_coz(r: &[u8]) -> Option<Okuma> {
    if r.len() < 17 || r[0] != 0x08 || r[1] != 0x04 {
        return None;
    }
    let toplam: u32 = r[..17].iter().map(|&b| b as u32).sum();
    if toplam & 0xFF != 0x55 || r[6] > 100 {
        return None;
    }
    let mv = u16::from_be_bytes([r[8], r[9]]);
    Some(Okuma {
        seviye: r[6],
        sarj: r[7] != 0,
        mv: if mv > 0 { Some(mv) } else { None },
    })
}

// ---------------- Lenovo Legion M410 ----------------

const LEGION_RAPOR: u8 = 0x04;
const LEGION_ALICI: u8 = 0x32;
const LEGION_KABLO: u8 = 0x52;

fn legion_alici(dev: &HidDevice) -> Option<Okuma> {
    legion(dev, LEGION_ALICI, false)
}

fn legion_kablo(dev: &HidDevice) -> Option<Okuma> {
    legion(dev, LEGION_KABLO, true)
}

/// Fare FF1C:0092 koleksiyonuna kendiliginden [04, komut, .., .., .., .., .., .., seviye]
/// gonderiyor. Hicbir sey yazilmaz; 1,5 saniye dinlenir.
fn legion(dev: &HidDevice, komut: u8, sarj: bool) -> Option<Okuma> {
    let mut buf = [0u8; 65];
    let bitis = std::time::Instant::now() + Duration::from_millis(1500);
    while std::time::Instant::now() < bitis {
        let n = dev.read_timeout(&mut buf, 100).ok()?;
        if let Some(seviye) = legion_coz(&buf[..n], komut) {
            return Some(Okuma { seviye, sarj, mv: None });
        }
    }
    None
}

fn legion_coz(r: &[u8], komut: u8) -> Option<u8> {
    if r.len() > 8 && r[0] == LEGION_RAPOR && r[1] == komut && r[8] <= 100 {
        Some(r[8])
    } else {
        None
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn legion_cevap() {
        let r = [0x04, 0x32, 0, 0, 0, 0, 0, 0, 77, 0];
        assert_eq!(legion_coz(&r, LEGION_ALICI), Some(77));
        assert_eq!(legion_coz(&r, LEGION_KABLO), None);
        assert_eq!(legion_coz(&[0x04, 0x32, 0, 0, 0, 0, 0, 0, 200], LEGION_ALICI), None);
    }

    #[test]
    fn compx_gercek_cevap() {
        // 2026-12-11, test edilen ATK A9 SE'nin gercek cevabi.
        let r = [
            0x08, 0x04, 0, 0, 0, 0x02, 0x32, 0x00, 0x0e, 0x9f, 0, 0, 0, 0, 0, 0, 0x68,
        ];
        let o = compx_coz(&r).unwrap();
        assert_eq!(o.seviye, 50);
        assert!(!o.sarj);
        assert_eq!(o.mv, Some(3743));
    }

    #[test]
    fn compx_bozuk_toplam_reddedilir() {
        let r = [
            0x08, 0x04, 0, 0, 0, 0x02, 0x32, 0x00, 0x0e, 0x9f, 0, 0, 0, 0, 0, 0, 0x69,
        ];
        assert!(compx_coz(&r).is_none());
    }
}
