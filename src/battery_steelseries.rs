//! SteelSeries kablosuz kulakliklar (Arctis Nova, eski Arctis) ve fareler (Aerox, Prime, Rival).
//!
//! Sorular ve cevap bicimleri BatTray'den (github.com/MertBak/battray, MIT; providers/steelseries.rs)
//! ogrenildi; eski Arctis cevabindaki pil baytinin yeri HeadsetControl'un belgelerinden (GPL, kod alinmadi).
//! Sadece durum/pil sorusu gider.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x1038;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Yol {
    /// Arctis Nova / 7+: 0xFFC0 sayfasi, [B0] sorusu, yuzde.
    NovaYuzde,
    /// Ilk Arctis Nova 7 ailesi: ayni soru, 0-4 kademe.
    NovaKademe,
    /// Eski Arctis 1/7/9: 0xFF43 sayfasi, [06 18] sorusu.
    EskiArctis,
    /// Aerox / Prime kablosuz: arayuz 3, tek bayt soru (2.4 GHz D2, kablo 92).
    Fare(u8),
    /// Rival 3 Wireless / 650: [AA 01] sorusu.
    Rival(i32),
}

const BILINEN: &[(u16, &str, Yol)] = &[
    (0x227E, "SteelSeries Arctis Nova 7 Gen 2", Yol::NovaYuzde),
    (0x22A1, "SteelSeries Arctis Nova 7", Yol::NovaYuzde),
    (0x2258, "SteelSeries Arctis Nova 7X", Yol::NovaYuzde),
    (0x229E, "SteelSeries Arctis Nova 7X", Yol::NovaYuzde),
    (0x22AD, "SteelSeries Arctis Nova 7X", Yol::NovaYuzde),
    (0x22A5, "SteelSeries Arctis Nova 7X", Yol::NovaYuzde),
    (0x22A9, "SteelSeries Arctis Nova 7 Diablo IV", Yol::NovaYuzde),
    (0x22A7, "SteelSeries Arctis Nova 7P", Yol::NovaYuzde),
    (0x2232, "SteelSeries Arctis Nova 5", Yol::NovaYuzde),
    (0x2253, "SteelSeries Arctis Nova 5X", Yol::NovaYuzde),
    (0x22A3, "SteelSeries Arctis Nova 5P", Yol::NovaYuzde),
    (0x2202, "SteelSeries Arctis Nova 7", Yol::NovaKademe),
    (0x2206, "SteelSeries Arctis Nova 7X", Yol::NovaKademe),
    (0x220A, "SteelSeries Arctis Nova 7P", Yol::NovaKademe),
    (0x223A, "SteelSeries Arctis Nova 7 Diablo IV", Yol::NovaKademe),
    (0x227A, "SteelSeries Arctis Nova 7 WoW", Yol::NovaKademe),
    (0x22A4, "SteelSeries Arctis Nova 7X", Yol::NovaKademe),
    (0x12D7, "SteelSeries Arctis 7+", Yol::NovaKademe),
    (0x220E, "SteelSeries Arctis 7P+", Yol::NovaKademe),
    (0x1260, "SteelSeries Arctis 7", Yol::EskiArctis),
    (0x12AD, "SteelSeries Arctis 7", Yol::EskiArctis),
    // Arctis 1 Wireless ve Arctis 9 baska sorular kullaniyor; denenmeden eklenmedi (yanlis soru gitmesin).
    (0x1838, "SteelSeries Aerox 3 Wireless", Yol::Fare(0xD2)),
    (0x183A, "SteelSeries Aerox 3 Wireless", Yol::Fare(0x92)),
    (0x1878, "SteelSeries Aerox 3 Wireless", Yol::Fare(0xD2)),
    (0x187A, "SteelSeries Aerox 3 Wireless", Yol::Fare(0x92)),
    (0x1852, "SteelSeries Aerox 5 Wireless", Yol::Fare(0xD2)),
    (0x1854, "SteelSeries Aerox 5 Wireless", Yol::Fare(0x92)),
    (0x185C, "SteelSeries Aerox 5 Wireless", Yol::Fare(0xD2)),
    (0x185E, "SteelSeries Aerox 5 Wireless", Yol::Fare(0x92)),
    (0x1860, "SteelSeries Aerox 5 Wireless", Yol::Fare(0xD2)),
    (0x1862, "SteelSeries Aerox 5 Wireless", Yol::Fare(0x92)),
    (0x1858, "SteelSeries Aerox 9 Wireless", Yol::Fare(0xD2)),
    (0x185A, "SteelSeries Aerox 9 Wireless", Yol::Fare(0x92)),
    (0x1874, "SteelSeries Aerox 9 Wireless", Yol::Fare(0xD2)),
    (0x1876, "SteelSeries Aerox 9 Wireless", Yol::Fare(0x92)),
    (0x1840, "SteelSeries Prime Wireless", Yol::Fare(0xD2)),
    (0x1842, "SteelSeries Prime Wireless", Yol::Fare(0x92)),
    (0x1848, "SteelSeries Prime Mini Wireless", Yol::Fare(0xD2)),
    (0x184A, "SteelSeries Prime Mini Wireless", Yol::Fare(0x92)),
    (0x1830, "SteelSeries Rival 3 Wireless", Yol::Rival(3)),
    (0x1872, "SteelSeries Rival 3 Wireless Gen 2", Yol::Rival(3)),
    (0x1726, "SteelSeries Rival 650 Wireless", Yol::Rival(0)),
    (0x172B, "SteelSeries Rival 650 Wireless", Yol::Rival(0)),
];

/// Bu koleksiyon bu yolla konusuluyor mu.
fn uygun(d: &hidapi::DeviceInfo, yol: Yol) -> bool {
    match yol {
        Yol::NovaYuzde | Yol::NovaKademe => (d.usage_page(), d.usage()) == (0xFFC0, 0x0001),
        Yol::EskiArctis => d.usage_page() == 0xFF43,
        Yol::Fare(_) => d.interface_number() == 3,
        Yol::Rival(a) => d.interface_number() == a,
    }
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc = Vec::new();
    let mut biten: Vec<u16> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == VID) {
        let pid = d.product_id();
        if biten.contains(&pid) {
            continue;
        }
        let anahtar = format!("ss:{pid:04x}");
        let bilinen = BILINEN.iter().find(|x| x.0 == pid);
        if bilinen.is_none() && battery_hid::pilsiz_mi(&anahtar) {
            continue;
        }
        // listede olmayan yeni Nova kulakliklar da ayni sayfayi kullaniyor
        // (yalnizca adi Arctis/Nova olan, baska urune bu soru gonderilmez)
        let yol = match bilinen {
            Some(b) => b.2,
            None => {
                let ad = d.product_string().unwrap_or("").to_lowercase();
                if !(ad.contains("arctis") || ad.contains("nova")) {
                    continue;
                }
                Yol::NovaYuzde
            }
        };
        if !uygun(d, yol) {
            continue;
        }
        let Ok(dev) = d.open_device(api) else { continue };
        let Some(durum) = oku(&dev, yol) else {
            if bilinen.is_none() {
                battery_hid::basarisiz(&anahtar);
            }
            continue; // baska koleksiyon denenir
        };
        // listede olmayan cihaz (kablolu Arctis gibi) sadece gercek okuma verirse gosterilir
        if bilinen.is_none() && !matches!(durum, Durum::Okundu(_)) {
            battery_hid::basarisiz(&anahtar);
            continue;
        }
        if bilinen.is_none() {
            battery_hid::basarili(&anahtar);
        }
        biten.push(pid);
        let ad = match bilinen {
            Some(b) => b.1.to_string(),
            None => match d.product_string() {
                Some(u) if !u.is_empty() => u.to_string(),
                _ => format!("SteelSeries ({pid:04X})"),
            },
        };
        let tur = if matches!(yol, Yol::Fare(_) | Yol::Rival(_)) { "mouse" } else { "headset" };
        battery_hid::ekle(
            &mut sonuc,
            Bulunan { id: battery_hid::sabitle(format!("ss:{}", ad.to_lowercase())), ad: battery_hid::sabitle(ad), tur, durum },
        );
    }
    sonuc
}

/// None: bu koleksiyondan cevap yok. Sessiz: cevap geldi ama cihaz kapali/uykuda.
fn oku(dev: &HidDevice, yol: Yol) -> Option<Durum> {
    battery_hid::hemen_bosalt(dev);
    let mut f = [0u8; 65];
    let boy = match yol {
        Yol::NovaYuzde | Yol::NovaKademe => {
            f[1] = 0xB0;
            65
        }
        Yol::EskiArctis => {
            f[0] = 0x06;
            f[1] = 0x18;
            32
        }
        Yol::Fare(k) => {
            f[1] = k;
            65
        }
        Yol::Rival(_) => {
            f[1] = 0xAA;
            f[2] = 0x01;
            65
        }
    };
    dev.write(&f[..boy]).ok()?;
    let mut r = [0u8; 65];
    for _ in 0..6 {
        let n = match dev.read_timeout(&mut r, 300) {
            Ok(n) if n > 0 => n,
            _ => return None,
        };
        let c = match yol {
            Yol::NovaYuzde => nova_coz(&r[..n], false),
            Yol::NovaKademe => nova_coz(&r[..n], true),
            Yol::EskiArctis => eski_coz(&r[..n]),
            Yol::Fare(k) => fare_coz(&r[..n], k),
            Yol::Rival(_) => rival_coz(&r[..n]),
        };
        if c.is_some() {
            return c;
        }
    }
    None
}

fn okundu(seviye: u8, sarj: bool) -> Durum {
    Durum::Okundu(Okuma { seviye, sarj, mv: None })
}

/// [B0, ?, seviye, durum] (rapor no 0 Windows'ta atilir; basta kalirsa bir kayar).
fn nova_coz(r: &[u8], kademe: bool) -> Option<Durum> {
    let o = if r.first() == Some(&0xB0) { 0 } else if r.get(1) == Some(&0xB0) { 1 } else { return None };
    let (ham, durum) = (*r.get(o + 2)?, *r.get(o + 3)?);
    if durum == 0 {
        return Some(Durum::Sessiz);
    }
    let seviye = if kademe { ham.min(4) * 25 } else { ham.min(100) };
    Some(okundu(seviye, matches!(durum, 1 | 2)))
}

/// [06, 18, yuzde, ...]
fn eski_coz(r: &[u8]) -> Option<Durum> {
    if r.len() < 3 || r[0] != 0x06 || r[1] != 0x18 {
        return None;
    }
    if r[2] == 0 || r[2] > 100 {
        return Some(Durum::Sessiz);
    }
    Some(okundu(r[2], false))
}

/// [komut, bayt]: 7. bit sarj, kalan (kademe - 1) * 5 = yuzde; 0 = uyuyor.
fn fare_coz(r: &[u8], komut: u8) -> Option<Durum> {
    let b = if r.first() == Some(&komut) { *r.get(1)? } else if r.len() > 2 && r[0] == 0 && r[1] == komut { r[2] } else { return None };
    let kademe = b & 0x7F;
    if kademe == 0 {
        return Some(Durum::Sessiz);
    }
    if kademe > 21 {
        return None;
    }
    Some(okundu((kademe - 1) * 5, b & 0x80 != 0))
}

/// Rival 3 / Rival 650: [AA, 01, seviye, (sarj)] veya eski [seviye, ?, sarj]; basta rapor no 0 olabilir.
fn rival_coz(r: &[u8]) -> Option<Durum> {
    let g = if r.first() == Some(&0x00) { &r[1..] } else { r };
    if g.len() >= 3 && g[0] == 0xAA && g[1] == 0x01 {
        let seviye = g[2];
        if seviye == 0 {
            return Some(Durum::Sessiz);
        }
        let sarj = g.get(3).copied().unwrap_or(0) != 0;
        return Some(okundu(seviye.min(100), sarj));
    }
    if g.len() >= 3 && g[0] <= 100 {
        if g[0] == 0 && g[2] == 0 {
            return Some(Durum::Sessiz);
        }
        return Some(okundu(g[0], g[2] != 0));
    }
    None
}

#[cfg(test)]
mod testler {
    use super::*;

    fn seviye(d: Option<Durum>) -> Option<(u8, bool)> {
        match d {
            Some(Durum::Okundu(o)) => Some((o.seviye, o.sarj)),
            _ => None,
        }
    }

    #[test]
    fn cevaplar() {
        assert_eq!(seviye(nova_coz(&[0xB0, 0x03, 0x35, 0x03], false)), Some((53, false)));
        assert_eq!(seviye(nova_coz(&[0x00, 0xB0, 0x03, 80, 0x01], false)), Some((80, true)));
        assert_eq!(seviye(nova_coz(&[0xB0, 0x03, 3, 0x03], true)), Some((75, false)));
        assert!(matches!(nova_coz(&[0xB0, 0, 0, 0], false), Some(Durum::Sessiz)));
        assert_eq!(seviye(fare_coz(&[0xD2, 15], 0xD2)), Some((70, false)));
        assert_eq!(seviye(fare_coz(&[0x92, 0x80 | 17], 0x92)), Some((80, true)));
        assert_eq!(seviye(eski_coz(&[0x06, 0x18, 64, 0])), Some((64, false)));
        assert_eq!(seviye(rival_coz(&[42, 0, 1])), Some((42, true)));
    }
}
