//! CompX / Nordic tabanli hafif oyun fareleri: ATK, VXE, VGN, Lamzu, Pulsar, Attack Shark, Darmoshark,
//! Scyrox, Incott, Ninjutso... Sabit PID yerine uretici kimligi (ya da urun adi) + 0xFF02 kullanim sayfasiyla
//! taninir, boylece ayni ailenin yeni modelleri de calisir.
//!
//! 17 baytlik pil sorusu HaloBattery'den (github.com/HeyOkay/HaloBattery, MIT; providers/compx.py) alindi ve
//! 2026-12-11'de bir ATK A9 SE'de denendi. Uretici listesi ve Lamzu'nun "Aurora" yontemi BatTray'den
//! (github.com/MertBak/battray, MIT; providers/compx.rs) ogrenildi. Sadece pil sorusu gider.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

const URETICILER: &[u16] = &[
    0x3554, // CompX (Lamzu, VXE, VGN, Attack Shark, Zaopin, Darmoshark, Scyrox, Incott)
    0x373B, // ATK / VXE
    0x373E, // Lamzu
    0x37B0, // Lamzu
    0x3710, // Pulsar
    0x3555, // CompX
    // 0x25A7 (Areson) bilerek yok: bircok ucuz markanin ortak kimligi, klavyeler de var.
    // Attack Shark gibi o kimligi kullanan fareler adlarindan taniniyor.
];
const AURORA_URETICI: &[u16] = &[0x3554, 0x373E, 0x37B0];

/// Urun adi alicinin adi oldugunda ("NK mouse NANO") daha iyi bir ad.
const ADLAR: &[(u16, u16, &str)] = &[(0x373B, 0x10C9, "ATK A9 SE")];

const MARKALAR: &[&str] = &[
    "lamzu", "pulsar", "attack shark", "attackshark", "vxe", "vgn", "atk ", "darmoshark", "zaopin", "scyrox", "ninjutso",
    "incott", "hitscan",
];

/// Bu calismada en az bir kez cevap vermis cihazlar: sonra susarsa "kapali" gosterilir.
static GORULEN: Mutex<Vec<(u16, u16)>> = Mutex::new(Vec::new());

/// Adinda fare olmadigini gosteren bir kelime var mi (kucuk harfli ad). Bu cihazlara soru gitmez.
fn fare_degil(ad: &str) -> bool {
    if ["keyboard", "keypad", "headset", "audio", "microphone", "gamepad", "controller"].iter().any(|x| ad.contains(x)) {
        return true;
    }
    ad.split(|c: char| !c.is_alphanumeric()).any(|k| matches!(k, "kb" | "kbd" | "tkl" | "pcmk" | "he"))
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc = Vec::new();
    // (vid, pid) -> konusulacak koleksiyonlar
    let mut gruplar: Vec<((u16, u16), String, Vec<(&hidapi::DeviceInfo, fn(&HidDevice) -> Option<Okuma>)>)> = Vec::new();
    for d in api.device_list() {
        let (vid, pid) = (d.vendor_id(), d.product_id());
        let urun = d.product_string().unwrap_or("").to_string();
        let kucuk = urun.to_lowercase();
        if fare_degil(&kucuk) {
            continue;
        }
        let marka = MARKALAR.iter().any(|m| kucuk.contains(m));
        let yontem: fn(&HidDevice) -> Option<Okuma> = if d.usage_page() == 0xFF02 && (URETICILER.contains(&vid) || marka) {
            compx
        } else if d.usage_page() == 0xFFFF
            && d.interface_number() == 2
            && (AURORA_URETICI.contains(&vid) || kucuk.contains("lamzu"))
        {
            aurora
        } else {
            continue;
        };
        match gruplar.iter_mut().find(|g| g.0 == (vid, pid)) {
            Some(g) => {
                g.2.push((d, yontem));
                if g.1.is_empty() {
                    g.1 = urun;
                }
            }
            None => gruplar.push(((vid, pid), urun, vec![(d, yontem)])),
        }
    }
    for ((vid, pid), urun, koleksiyonlar) in gruplar {
        let anahtar = format!("compx:{vid:04x}:{pid:04x}");
        if battery_hid::pilsiz_mi(&anahtar) {
            continue;
        }
        // tum koleksiyonlar denenir; "kapali" ancak hicbiri cevap vermezse denir
        let okuma = koleksiyonlar.iter().find_map(|(d, yontem)| d.open_device(api).ok().and_then(|dev| yontem(&dev)));
        let gorulmus = GORULEN.lock().unwrap_or_else(|e| e.into_inner()).contains(&(vid, pid));
        let sabit_ad = ADLAR.iter().find(|x| x.0 == vid && x.1 == pid).map(|x| x.2);
        let durum = match okuma {
            Some(o) => {
                if !gorulmus {
                    GORULEN.lock().unwrap_or_else(|e| e.into_inner()).push((vid, pid));
                }
                battery_hid::basarili(&anahtar);
                Durum::Okundu(o)
            }
            // daha once cevap veren (ya da bilinen) cihazin alicisi takili: fare kapali/uykuda
            None if gorulmus || sabit_ad.is_some() => Durum::Sessiz,
            None => {
                // hic cevap vermeyen bilinmeyen cihaz: uc turdan sonra sorulmaz (elle taramada yine sorulur)
                battery_hid::basarisiz(&anahtar);
                continue;
            }
        };
        let ad = match sabit_ad {
            Some(a) => a.to_string(),
            None if !urun.is_empty() => battery_hid::sade_ad(&urun),
            None => format!("Mouse ({vid:04X}:{pid:04X})"),
        };
        battery_hid::ekle(
            &mut sonuc,
            Bulunan { id: battery_hid::sabitle(format!("compx:{}", ad.to_lowercase())), ad: battery_hid::sabitle(ad), tur: "mouse", durum },
        );
    }
    sonuc
}

/// 17 baytlik cerceve: [0]=08 (rapor no), [1]=04 guc sorusu, [16]=0x55 - toplam.
/// Cevap: [6]=seviye, [7]=sarj durumu, [8..10]=milivolt (buyuk uclu).
fn compx(dev: &HidDevice) -> Option<Okuma> {
    battery_hid::hemen_bosalt(dev);
    let mut f = [0u8; 17];
    f[0] = 0x08;
    f[1] = 0x04;
    let toplam: u32 = f[..16].iter().map(|&b| b as u32).sum();
    f[16] = (0x55u32.wrapping_sub(toplam) & 0xFF) as u8;
    dev.write(&f).ok()?;

    let mut buf = [0u8; 65];
    for _ in 0..4 {
        let n = match dev.read_timeout(&mut buf, 250) {
            Ok(n) if n > 0 => n,
            _ => break, // fare uyuyor veya sadece ozellik raporu destekli
        };
        if let Some(o) = compx_coz(&buf[..n]) {
            return Some(o);
        }
        sleep(Duration::from_millis(20));
    }
    // bazi surumler cevabi ozellik raporuyla verir
    let mut r = [0u8; 17];
    r[0] = 0x08;
    match dev.get_feature_report(&mut r) {
        Ok(n) => compx_coz(&r[..n]),
        Err(_) => None,
    }
}

fn compx_coz(r: &[u8]) -> Option<Okuma> {
    if r.len() < 17 || r[0] != 0x08 || r[1] != 0x04 {
        return None;
    }
    let toplam: u32 = r[..17].iter().map(|&b| b as u32).sum();
    if toplam & 0xFF != 0x55 || r[6] > 100 || r[7] > 3 {
        return None;
    }
    let mv = u16::from_be_bytes([r[8], r[9]]);
    if r[6] == 0 && r[7] == 0 && mv == 0 {
        return None; // alici cevap verdi ama fare uyuyor
    }
    Some(Okuma { seviye: r[6], sarj: r[7] != 0, mv: if mv > 0 { Some(mv) } else { None } })
}

/// Lamzu "Aurora": 64 baytlik rapor, yeni (0x83) ve eski (0x8F) pil sorusu.
fn aurora(dev: &HidDevice) -> Option<Okuma> {
    battery_hid::hemen_bosalt(dev);
    for yeni in [true, false] {
        let mut f = [0u8; 65];
        if yeni {
            f[3] = 0x02; // hedef: fare
            f[4] = 0x02;
            f[6] = 0x83;
        } else {
            f[2] = 0x02;
            f[3] = 0x8F;
            f[4] = 0x01;
        }
        let ozellik = dev.send_feature_report(&f).is_ok();
        if !ozellik && dev.write(&f).is_err() {
            continue;
        }
        sleep(Duration::from_millis(20));
        if ozellik {
            let mut r = [0u8; 65];
            if let Ok(n) = dev.get_feature_report(&mut r) {
                if let Some(o) = aurora_coz(&r[..n]) {
                    return Some(o);
                }
            }
        }
        let mut buf = [0u8; 65];
        for _ in 0..4 {
            match dev.read_timeout(&mut buf, 120) {
                Ok(n) if n > 0 => {
                    if let Some(o) = aurora_coz(&buf[..n]) {
                        return Some(o);
                    }
                }
                _ => break,
            }
        }
    }
    None
}

/// Cevap etiketi 0xA1; rapor numarasi basta olabilir de olmayabilir de.
fn aurora_coz(d: &[u8]) -> Option<Okuma> {
    let (seviye, durum) = if d.len() >= 9 && d[1] == 0xA1 && d[4] == 0x02 && d[6] == 0x83 {
        (d[8], d[7])
    } else if d.len() >= 8 && d[0] == 0xA1 && d[3] == 0x02 && d[5] == 0x83 {
        (d[7], d[6])
    } else if d.len() >= 7 && d[1] == 0xA1 && d[2] == 0x02 && d[3] == 0x8F {
        (d[6], d[5])
    } else if d.len() >= 6 && d[0] == 0xA1 && d[1] == 0x02 && d[2] == 0x8F {
        (d[5], d[4])
    } else {
        return None;
    };
    if seviye > 100 || durum > 3 || (seviye == 0 && durum == 0) {
        return None;
    }
    Some(Okuma { seviye, sarj: durum == 1, mv: None })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn compx_gercek_cevap() {
        // 2026-12-11, test edilen ATK A9 SE'nin gercek cevabi.
        let r = [0x08, 0x04, 0, 0, 0, 0x02, 0x32, 0x00, 0x0e, 0x9f, 0, 0, 0, 0, 0, 0, 0x68];
        let o = compx_coz(&r).unwrap();
        assert_eq!(o.seviye, 50);
        assert!(!o.sarj);
        assert_eq!(o.mv, Some(3743));
    }

    #[test]
    fn compx_bozuk_toplam_reddedilir() {
        let r = [0x08, 0x04, 0, 0, 0, 0x02, 0x32, 0x00, 0x0e, 0x9f, 0, 0, 0, 0, 0, 0, 0x69];
        assert!(compx_coz(&r).is_none());
    }

    #[test]
    fn aurora_cevaplari() {
        let mut y = [0u8; 65];
        y[1] = 0xA1;
        y[4] = 0x02;
        y[6] = 0x83;
        y[8] = 64;
        assert_eq!(aurora_coz(&y).map(|o| o.seviye), Some(64));
        let mut e = [0u8; 65];
        e[1] = 0xA1;
        e[2] = 0x02;
        e[3] = 0x8F;
        e[5] = 1;
        e[6] = 82;
        let o = aurora_coz(&e).unwrap();
        assert!(o.sarj && o.seviye == 82);
    }

    #[test]
    fn fare_olmayanlar() {
        assert!(fare_degil("pulsar pcmk 2 he"));
        assert!(fare_degil("vxe kb"));
        assert!(!fare_degil("pulsar x2h"));
        assert!(!fare_degil("nk mouse nano dongle"));
    }
}
