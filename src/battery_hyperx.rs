//! HyperX kablosuz kulaklik pil okuyucu.
//! Her model icin yalnizca bilinen pil sorgu raporlari gonderilir (ayar/komut yok);
//! cihaz cevap vermezse Sessiz doner, kisa/gecersiz paketler reddedilir.
//! Protokoller HaloBattery (MIT) ve HeadsetControl kaynaklarindan alindi.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Aile {
    Cloud2Hp,
    Cloud2Kingston,
    CloudAlpha,
    Cloud3,
    CloudFlight,
}

fn aile(vid: u16, pid: u16) -> Option<Aile> {
    match (vid, pid) {
        (0x03F0, 0x018B) => Some(Aile::Cloud2Hp),
        (0x0951, 0x1718) => Some(Aile::Cloud2Kingston),
        (0x03F0, 0x098D) => Some(Aile::CloudAlpha),
        (0x03F0, 0x05B7) => Some(Aile::Cloud3),
        (0x0951, 0x16C4) | (0x0951, 0x1723) => Some(Aile::CloudFlight),
        _ => None,
    }
}

fn koleksiyon_uygun(a: Aile, sayfa: u16, kullanim: u16) -> bool {
    match a {
        Aile::Cloud2Hp => (sayfa, kullanim) == (0xFF90, 0x0303),
        Aile::Cloud2Kingston => (sayfa, kullanim) == (0xFF13, 0x0001),
        Aile::CloudAlpha => (sayfa, kullanim) == (0xFF43, 0x0202),
        Aile::Cloud3 => (sayfa, kullanim) == (0xFF13, 0x0001),
        Aile::CloudFlight => matches!(sayfa, 0xFF53 | 0xFF90) && kullanim == 0x0303,
    }
}

fn ad(a: Aile) -> &'static str {
    match a {
        Aile::Cloud2Hp | Aile::Cloud2Kingston => "HyperX Cloud II Wireless",
        Aile::CloudAlpha => "HyperX Cloud Alpha Wireless",
        Aile::Cloud3 => "HyperX Cloud III Wireless",
        Aile::CloudFlight => "HyperX Cloud Flight Wireless",
    }
}

// ---------------- HyperX Cloud II Wireless (HP: 03F0:018B) ----------------
// 52 baytlik output raporu: 06 FF BB <komut> 00 ...
// Cevap 20 bayt, komutu yankilar; seviye [7], sarj [4] (1 = sarj).

fn cloud2_hp_coz(p: &[u8], komut: u8) -> Option<u8> {
    if p.len() < 8 || p[0] != 0x06 || p[1] != 0xFF || p[2] != 0xBB || p[3] != komut {
        return None;
    }
    match komut {
        0x02 => {
            let s = p[7];
            (s <= 100).then_some(s)
        }
        0x03 => (p[4] <= 1).then_some(p[4]),
        _ => None,
    }
}

fn cloud2_hp_sor(dev: &HidDevice, komut: u8) -> Option<u8> {
    let mut istek = [0u8; 52];
    istek[0] = 0x06;
    istek[1] = 0xFF;
    istek[2] = 0xBB;
    istek[3] = komut;
    dev.write(&istek).ok()?;
    let mut buf = [0u8; 20];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 300) {
            Ok(n) if n > 0 => {
                if let Some(v) = cloud2_hp_coz(&buf[..n], komut) {
                    return Some(v);
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

fn cloud2_hp_oku(dev: &HidDevice) -> Option<Okuma> {
    let seviye = cloud2_hp_sor(dev, 0x02)?;
    let sarj = cloud2_hp_sor(dev, 0x03).is_some_and(|v| v == 1);
    Some(Okuma { seviye, sarj, mv: None })
}

// ---------------- HyperX Cloud II Wireless (Kingston: 0951:1718) ----------------
// 62 baytlik output raporu: 06 00 02 00 9A 00 00 68 4A 8E 0A 00 00 00 BB <komut> 00 ...
// Cevap report 0x0B: 0B 00 BB <komut> ...; seviye [7], sarj [4] (1 sarj, 2 dolu).

fn cloud2_kingston_coz(p: &[u8], komut: u8) -> Option<u8> {
    if p.len() < 8 || p[0] != 0x0B || p[2] != 0xBB || p[3] != komut {
        return None;
    }
    match komut {
        0x02 => {
            let s = p[7];
            (s <= 100).then_some(s)
        }
        0x03 => (p[4] <= 2).then_some(p[4]),
        _ => None,
    }
}

fn cloud2_kingston_sor(dev: &HidDevice, komut: u8) -> Option<u8> {
    battery_hid::hemen_bosalt(dev);
    let mut istek = [0u8; 62];
    istek[..15].copy_from_slice(&[
        0x06, 0x00, 0x02, 0x00, 0x9A, 0x00, 0x00, 0x68, 0x4A, 0x8E, 0x0A, 0x00, 0x00, 0x00, 0xBB,
    ]);
    istek[15] = komut;
    dev.write(&istek).ok()?;
    let mut buf = [0u8; 64];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 300) {
            Ok(n) if n > 0 => {
                if let Some(v) = cloud2_kingston_coz(&buf[..n], komut) {
                    return Some(v);
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

fn cloud2_kingston_oku(dev: &HidDevice) -> Option<Okuma> {
    let seviye = cloud2_kingston_sor(dev, 0x02)?;
    let sarj = cloud2_kingston_sor(dev, 0x03).is_some_and(|v| matches!(v, 1 | 2));
    Some(Okuma { seviye, sarj, mv: None })
}

// ---------------- HyperX Cloud Alpha Wireless (03F0:098D) ----------------
// 31 baytlik output raporu: 21 BB <secici> 00 ...
// Cevap: 21 BB <secici> <deger> ...; secici 03 baglanti, 0C sarj, 0B seviye.

fn cloud_alpha_coz(p: &[u8], secici: u8) -> Option<u8> {
    if p.len() < 4 || p[0] != 0x21 || p[1] != 0xBB || p[2] != secici {
        return None;
    }
    match secici {
        0x03 | 0x0C => (p[3] <= 1).then_some(p[3]),
        0x0B => {
            let s = p[3];
            (s <= 100).then_some(s)
        }
        _ => None,
    }
}

fn cloud_alpha_sor(dev: &HidDevice, secici: u8) -> Option<u8> {
    let mut istek = [0u8; 31];
    istek[0] = 0x21;
    istek[1] = 0xBB;
    istek[2] = secici;
    dev.write(&istek).ok()?;
    let mut buf = [0u8; 64];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 300) {
            Ok(n) if n > 0 => {
                if let Some(v) = cloud_alpha_coz(&buf[..n], secici) {
                    return Some(v);
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

fn cloud_alpha_oku(dev: &HidDevice) -> Option<Okuma> {
    // baglanti: 1 = kulaklik kapali/baglanti yok
    if cloud_alpha_sor(dev, 0x03)? == 0x01 {
        return None;
    }
    let sarj = match cloud_alpha_sor(dev, 0x0C) {
        Some(v) if v <= 1 => v == 1,
        _ => false,
    };
    let seviye = cloud_alpha_sor(dev, 0x0B)?;
    Some(Okuma { seviye, sarj, mv: None })
}

// ---------------- HyperX Cloud III Wireless (03F0:05B7) ----------------
// 62 baytlik output raporu: 66 <komut> 00 ...
// Cevap: 66 <komut veya yanit kimligi> <durum1> <durum2> <deger> ...
// Pil: komut 0x89 / yanit 0x0D, seviye [4] (durum1 veya durum2 sifir degilse).
// Sarj: komut 0x8A / yanit 0x0C, deger [2] (0 desarj, 1 sarj, 2 dolu).

fn cloud3_coz(p: &[u8], komut: u8) -> Option<u8> {
    if p.len() < 5 || p[0] != 0x66 {
        return None;
    }
    match komut {
        0x89 => {
            if !matches!(p[1], 0x89 | 0x0D) || (p[2] == 0 && p[3] == 0) {
                return None;
            }
            let s = p[4];
            (s <= 100).then_some(s)
        }
        0x8A => {
            if !matches!(p[1], 0x8A | 0x0C) {
                return None;
            }
            (p[2] <= 2).then_some(p[2])
        }
        _ => None,
    }
}

fn cloud3_sor(dev: &HidDevice, komut: u8) -> Option<u8> {
    let mut istek = [0u8; 62];
    istek[0] = 0x66;
    istek[1] = komut;
    dev.write(&istek).ok()?;
    let mut buf = [0u8; 62];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 300) {
            Ok(n) if n > 0 => {
                if let Some(v) = cloud3_coz(&buf[..n], komut) {
                    return Some(v);
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

fn cloud3_oku(dev: &HidDevice) -> Option<Okuma> {
    let seviye = cloud3_sor(dev, 0x89)?;
    let sarj = cloud3_sor(dev, 0x8A).is_some_and(|v| matches!(v, 1 | 2));
    Some(Okuma { seviye, sarj, mv: None })
}

// ---------------- HyperX Cloud Flight (0951:16C4 / 0951:1723) ----------------
// 20 baytlik output raporu: 21 FF 05 00 ...
// Cevap 15 veya 20 bayt; gerilim [3..5] buyuk uclu milivolt.

fn flight_seviye(voltage: u16) -> u8 {
    if voltage <= 3648 {
        ((0.00125 * voltage as f64).round() as i64).clamp(0, 100) as u8
    } else if voltage > 3975 {
        100
    } else {
        let v = voltage as f64;
        let y = 0.00000002547505 * v.powi(4) - 0.0003900299 * v.powi(3) + 2.238321 * v * v
            - 5706.256 * v
            + 5452299.0;
        y.round().clamp(0.0, 100.0) as u8
    }
}

fn flight_coz(p: &[u8]) -> Option<(u8, bool)> {
    if p.len() != 15 && p.len() != 20 {
        return None;
    }
    let mv = ((p[3] as u16) << 8) | p[4] as u16;
    if mv == 0 {
        return None;
    }
    let sarj = mv > 0x100B;
    Some((flight_seviye(mv), sarj))
}

fn cloud_flight_oku(dev: &HidDevice) -> Option<Okuma> {
    let mut istek = [0u8; 20];
    istek[0] = 0x21;
    istek[1] = 0xFF;
    istek[2] = 0x05;
    dev.write(&istek).ok()?;
    let mut buf = [0u8; 20];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 300) {
            Ok(n) if n > 0 => {
                if let Some((seviye, sarj)) = flight_coz(&buf[..n]) {
                    return Some(Okuma { seviye, sarj, mv: None });
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

fn aile_oku(a: Aile, dev: &HidDevice) -> Option<Okuma> {
    match a {
        Aile::Cloud2Hp => cloud2_hp_oku(dev),
        Aile::Cloud2Kingston => cloud2_kingston_oku(dev),
        Aile::CloudAlpha => cloud_alpha_oku(dev),
        Aile::Cloud3 => cloud3_oku(dev),
        Aile::CloudFlight => cloud_flight_oku(dev),
    }
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc: Vec<Bulunan> = Vec::new();
    let mut gorulen: Vec<(u16, u16)> = Vec::new();
    for d in api.device_list() {
        let (vid, pid) = (d.vendor_id(), d.product_id());
        let Some(a) = aile(vid, pid) else { continue };
        if !koleksiyon_uygun(a, d.usage_page(), d.usage()) {
            continue;
        }
        if gorulen.contains(&(vid, pid)) {
            continue;
        }
        gorulen.push((vid, pid));
        let durum = match d.open_device(api) {
            Ok(dev) => match aile_oku(a, &dev) {
                Some(o) => Durum::Okundu(o),
                None => Durum::Sessiz,
            },
            Err(_) => Durum::Sessiz,
        };
        battery_hid::ekle(
            &mut sonuc,
            Bulunan {
                id: battery_hid::sabitle(format!("hyperx:{pid:x}")),
                ad: ad(a),
                tur: "headset",
                durum,
            },
        );
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn aile_ve_koleksiyon() {
        assert_eq!(aile(0x03F0, 0x018B), Some(Aile::Cloud2Hp));
        assert_eq!(aile(0x0951, 0x1718), Some(Aile::Cloud2Kingston));
        assert_eq!(aile(0x03F0, 0x098D), Some(Aile::CloudAlpha));
        assert_eq!(aile(0x03F0, 0x05B7), Some(Aile::Cloud3));
        assert_eq!(aile(0x0951, 0x16C4), Some(Aile::CloudFlight));
        assert_eq!(aile(0x0951, 0x1723), Some(Aile::CloudFlight));
        assert_eq!(aile(0x03F0, 0x0000), None);
        assert!(koleksiyon_uygun(Aile::Cloud2Hp, 0xFF90, 0x0303));
        assert!(koleksiyon_uygun(Aile::Cloud2Kingston, 0xFF13, 0x0001));
        assert!(koleksiyon_uygun(Aile::CloudAlpha, 0xFF43, 0x0202));
        assert!(koleksiyon_uygun(Aile::Cloud3, 0xFF13, 0x0001));
        assert!(koleksiyon_uygun(Aile::CloudFlight, 0xFF53, 0x0303));
        assert!(koleksiyon_uygun(Aile::CloudFlight, 0xFF90, 0x0303));
        assert!(!koleksiyon_uygun(Aile::Cloud2Hp, 0xFF13, 0x0001));
    }

    #[test]
    fn cloud2_hp_ayristirma() {
        let mut p = vec![0u8; 20];
        p[0] = 0x06;
        p[1] = 0xFF;
        p[2] = 0xBB;
        p[3] = 0x02;
        p[7] = 64;
        assert_eq!(cloud2_hp_coz(&p, 0x02), Some(64));
        assert_eq!(cloud2_hp_coz(&p, 0x03), None);
        p[3] = 0x03;
        p[4] = 1;
        assert_eq!(cloud2_hp_coz(&p, 0x03), Some(1));
        p[4] = 2;
        assert_eq!(cloud2_hp_coz(&p, 0x03), None);
        p[3] = 0x02;
        p[7] = 101;
        assert_eq!(cloud2_hp_coz(&p, 0x02), None);
        assert_eq!(cloud2_hp_coz(&p[..7], 0x02), None);
        p[0] = 0x07;
        assert_eq!(cloud2_hp_coz(&p, 0x02), None);
    }

    #[test]
    fn cloud2_kingston_ayristirma() {
        let mut p = vec![0u8; 64];
        p[0] = 0x0B;
        p[2] = 0xBB;
        p[3] = 0x02;
        p[7] = 48;
        assert_eq!(cloud2_kingston_coz(&p, 0x02), Some(48));
        p[3] = 0x03;
        p[4] = 2;
        assert_eq!(cloud2_kingston_coz(&p, 0x03), Some(2));
        p[4] = 3;
        assert_eq!(cloud2_kingston_coz(&p, 0x03), None);
        p[3] = 0x02;
        p[7] = 120;
        assert_eq!(cloud2_kingston_coz(&p, 0x02), None);
        assert_eq!(cloud2_kingston_coz(&p[..7], 0x02), None);
        p[0] = 0x0A;
        assert_eq!(cloud2_kingston_coz(&p, 0x02), None);
    }

    #[test]
    fn cloud_alpha_ayristirma() {
        let mut p = vec![0u8; 64];
        p[0] = 0x21;
        p[1] = 0xBB;
        p[2] = 0x0B;
        p[3] = 77;
        assert_eq!(cloud_alpha_coz(&p, 0x0B), Some(77));
        assert_eq!(cloud_alpha_coz(&p, 0x03), None);
        p[2] = 0x03;
        p[3] = 1;
        assert_eq!(cloud_alpha_coz(&p, 0x03), Some(1));
        p[3] = 2;
        assert_eq!(cloud_alpha_coz(&p, 0x03), None);
        p[2] = 0x0C;
        p[3] = 1;
        assert_eq!(cloud_alpha_coz(&p, 0x0C), Some(1));
        p[2] = 0x0B;
        p[3] = 101;
        assert_eq!(cloud_alpha_coz(&p, 0x0B), None);
        assert_eq!(cloud_alpha_coz(&p[..3], 0x0B), None);
        p[0] = 0x22;
        assert_eq!(cloud_alpha_coz(&p, 0x0B), None);
    }

    #[test]
    fn cloud3_ayristirma() {
        let mut p = vec![0u8; 62];
        p[0] = 0x66;
        p[1] = 0x89;
        p[2] = 0x0E;
        p[3] = 0xD7;
        p[4] = 48;
        assert_eq!(cloud3_coz(&p, 0x89), Some(48));
        assert_eq!(cloud3_coz(&p, 0x8A), None);
        p[1] = 0x0D;
        assert_eq!(cloud3_coz(&p, 0x89), Some(48));
        p[2] = 0;
        p[3] = 0;
        assert_eq!(cloud3_coz(&p, 0x89), None);
        p[2] = 1;
        p[4] = 101;
        assert_eq!(cloud3_coz(&p, 0x89), None);
        p[1] = 0x8A;
        p[2] = 1;
        assert_eq!(cloud3_coz(&p, 0x8A), Some(1));
        p[1] = 0x0C;
        p[2] = 2;
        assert_eq!(cloud3_coz(&p, 0x8A), Some(2));
        p[2] = 3;
        assert_eq!(cloud3_coz(&p, 0x8A), None);
        assert_eq!(cloud3_coz(&p[..4], 0x8A), None);
        p[0] = 0x67;
        assert_eq!(cloud3_coz(&p, 0x8A), None);
    }

    #[test]
    fn cloud_flight_ayristirma() {
        let mut p = vec![0u8; 20];
        p[3] = (3850u16 >> 8) as u8;
        p[4] = 3850u16 as u8;
        let (s, c) = flight_coz(&p).unwrap();
        assert!(!c);
        assert!(s > 0 && s <= 100);
        assert!(flight_coz(&p[..15]).is_some());
        assert!(flight_coz(&p[..14]).is_none());
        let mut uzun = p.clone();
        uzun.push(0);
        assert!(flight_coz(&uzun).is_none());
        // 0x100B uzeri sarj, seviye 100
        let mut c = vec![0u8; 15];
        c[3] = (4108u16 >> 8) as u8;
        c[4] = 4108u16 as u8;
        assert_eq!(flight_coz(&c), Some((100, true)));
        // 4107 sarj degil
        c[3] = (4107u16 >> 8) as u8;
        c[4] = 4107u16 as u8;
        assert_eq!(flight_coz(&c), Some((100, false)));
        // sifir gerilim gecersiz
        let sifir = vec![0u8; 20];
        assert_eq!(flight_coz(&sifir), None);
        assert_eq!(flight_seviye(3200), 4);
        assert_eq!(flight_seviye(3600), 5);
        assert_eq!(flight_seviye(4000), 100);
    }
}
