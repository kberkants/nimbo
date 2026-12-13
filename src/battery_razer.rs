//! Razer kablosuz fareler (ve ayni komutu anlayan diger Razer cihazlar).
//!
//! 90 baytlik Razer ozellik raporu: sinif 0x07 (guc), komut 0x80 pil seviyesi (0-255), 0x84 sarj durumu.
//! Cerceve bicimi BatTray'den (github.com/MertBak/battray, MIT) ve razer-battery-report'tan ogrenildi;
//! cihaz/islem kimligi listesi openrazer'in (GPL) surucu tablosundaki bilgilerden derlendi, kod alinmadi.
//! Sadece okuma sorusu gider.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};
use std::thread::sleep;
use std::time::Duration;

const VID: u16 = 0x1532;
/// Kendi surucusu olan (battery_hid::SURUCULER) Razer cihazlari.
const ATLA: &[u16] = &[0x0565, 0x056E];

/// (PID, ad, islem kimligi). Ayni farenin kablo ve alici halleri ayni adi paylasir.
const BILINEN: &[(u16, &str, u8)] = &[
    (0x0024, "Razer Mamba 2012", 0xFF),
    (0x0025, "Razer Mamba 2012", 0xFF),
    (0x0044, "Razer Mamba", 0xFF),
    (0x0045, "Razer Mamba", 0xFF),
    (0x0059, "Razer Lancehead", 0x3F),
    (0x005A, "Razer Lancehead", 0x3F),
    (0x006F, "Razer Lancehead Wireless", 0x3F),
    (0x0070, "Razer Lancehead Wireless", 0x3F),
    (0x0072, "Razer Mamba Wireless", 0x3F),
    (0x0073, "Razer Mamba Wireless", 0x3F),
    (0x0062, "Razer Atheris", 0x1F),
    (0x0077, "Razer Pro Click", 0x1F),
    (0x0080, "Razer Pro Click", 0x1F),
    (0x007A, "Razer Viper Ultimate", 0x3F),
    (0x007B, "Razer Viper Ultimate", 0x3F),
    (0x007C, "Razer DeathAdder V2 Pro", 0x3F),
    (0x007D, "Razer DeathAdder V2 Pro", 0x3F),
    (0x0083, "Razer Basilisk X HyperSpeed", 0x1F),
    (0x0086, "Razer Basilisk Ultimate", 0x1F),
    (0x0088, "Razer Basilisk Ultimate", 0x1F),
    (0x008F, "Razer Naga Pro", 0x1F),
    (0x0090, "Razer Naga Pro", 0x1F),
    (0x0094, "Razer Orochi V2", 0x1F),
    (0x0095, "Razer Orochi V2", 0x1F),
    (0x00E0, "Razer Orochi V2", 0x1F),
    (0x009A, "Razer Pro Click Mini", 0x1F),
    (0x009C, "Razer DeathAdder V2 X HyperSpeed", 0x1F),
    (0x009E, "Razer Viper Mini SE", 0x1F),
    (0x009F, "Razer Viper Mini SE", 0x1F),
    (0x00AC, "Razer Viper Mini SE", 0x1F),
    (0x00AD, "Razer Viper Mini SE", 0x1F),
    (0x00A5, "Razer Viper V2 Pro", 0x1F),
    (0x00A6, "Razer Viper V2 Pro", 0x1F),
    (0x00A7, "Razer Naga V2 Pro", 0x1F),
    (0x00A8, "Razer Naga V2 Pro", 0x1F),
    (0x00B4, "Razer Naga V2 HyperSpeed", 0x1F),
    (0x00AA, "Razer Basilisk V3 Pro", 0x1F),
    (0x00AB, "Razer Basilisk V3 Pro", 0x1F),
    (0x00CC, "Razer Basilisk V3 Pro 35K", 0x1F),
    (0x00CD, "Razer Basilisk V3 Pro 35K", 0x1F),
    (0x00D6, "Razer Basilisk V3 Pro 35K", 0x1F),
    (0x00D7, "Razer Basilisk V3 Pro 35K", 0x1F),
    (0x00B9, "Razer Basilisk V3 X HyperSpeed", 0x1F),
    (0x00D3, "Razer Basilisk Mobile", 0x1F),
    (0x00D4, "Razer Basilisk Mobile", 0x1F),
    (0x00AF, "Razer Cobra Pro", 0x1F),
    (0x00B0, "Razer Cobra Pro", 0x1F),
    (0x00DA, "Razer Cobra HyperSpeed", 0x1F),
    (0x00DB, "Razer Cobra HyperSpeed", 0x1F),
    (0x00B3, "Razer HyperPolling Wireless", 0x1F),
    (0x00B6, "Razer DeathAdder V3 Pro", 0x1F),
    (0x00B7, "Razer DeathAdder V3 Pro", 0x1F),
    (0x00C2, "Razer DeathAdder V3 Pro", 0x1F),
    (0x00C3, "Razer DeathAdder V3 Pro", 0x1F),
    (0x00C4, "Razer DeathAdder V3 HyperSpeed", 0x1F),
    (0x00C5, "Razer DeathAdder V3 HyperSpeed", 0x1F),
    (0x00BE, "Razer DeathAdder V4 Pro", 0x1F),
    (0x00BF, "Razer DeathAdder V4 Pro", 0x1F),
    (0x00B8, "Razer Viper V3 HyperSpeed", 0x1F),
    (0x00C0, "Razer Viper V3 Pro", 0x1F),
    (0x00C1, "Razer Viper V3 Pro", 0x1F),
    (0x00DE, "Razer Viper V3 Pro SE", 0x1F),
    (0x00DF, "Razer Viper V3 Pro SE", 0x1F),
    (0x00E5, "Razer Viper V4 Pro", 0x1F),
    (0x00E6, "Razer Viper V4 Pro", 0x1F),
    (0x00C7, "Razer Pro Click V2 Vertical", 0x1F),
    (0x00C8, "Razer Pro Click V2 Vertical", 0x1F),
    (0x00D0, "Razer Pro Click V2", 0x1F),
    (0x00D1, "Razer Pro Click V2", 0x1F),
];

#[derive(Debug, PartialEq)]
enum Cevap {
    Tamam(u8),
    /// Mesgul, zaman asimi: cihaz uyuyor ya da alicidan ulasilamadi.
    Uyuyor,
    /// Komut desteklenmiyor: bu cihazin pili yok.
    Yok,
}

fn cerceve(islem: u8, komut: u8) -> [u8; 91] {
    let mut f = [0u8; 91];
    f[2] = islem;
    f[6] = 0x02; // veri boyu
    f[7] = 0x07; // guc sinifi
    f[8] = komut;
    f[89] = f[3..89].iter().fold(0, |a, b| a ^ b);
    f
}

/// None: bu koleksiyon 90 baytlik raporu almiyor.
fn sor(dev: &HidDevice, islem: u8, komut: u8) -> Option<Cevap> {
    dev.send_feature_report(&cerceve(islem, komut)).ok()?;
    // kablosuz alicinin fareye iletip cevap almasi ~150 ms
    sleep(Duration::from_millis(165));
    let mut uyuyor_goruldu = false;
    for _ in 0..3 {
        let mut r = [0u8; 91];
        let n = dev.get_feature_report(&mut r).ok()?;
        match coz(&r[..n], komut) {
            // mesgul ya da baska bir sorunun cevabi: soruyu yeniden gondermeden biraz sonra tekrar oku
            None => {}
            Some(Cevap::Uyuyor) if r[1] == 0x01 => {
                uyuyor_goruldu = true;
            }
            Some(c) => return Some(c),
        }
        sleep(Duration::from_millis(50));
    }
    if uyuyor_goruldu { Some(Cevap::Uyuyor) } else { None }
}

/// Cevap ancak sinif (0x07) ve komut sorulanla ayniysa kabul edilir (openrazer de boyle eslestiriyor).
fn coz(r: &[u8], komut: u8) -> Option<Cevap> {
    if r.len() < 11 || r[7] != 0x07 || r[8] != komut {
        return None;
    }
    match r[1] {
        0x02 => Some(Cevap::Tamam(r[10])),
        0x01 | 0x04 => Some(Cevap::Uyuyor),
        0x03 | 0x05 => Some(Cevap::Yok),
        _ => None,
    }
}

fn yuzde(ham: u8) -> u8 {
    ((ham as u32 * 100 + 127) / 255).min(100) as u8
}

fn tur_tahmin(ad: &str) -> &'static str {
    let k = ad.to_lowercase();
    if ["blackwidow", "huntsman", "deathstalker", "ornata", "cynosa", "keyboard"].iter().any(|x| k.contains(x)) {
        "keyboard"
    } else if ["barracuda", "kraken", "nari", "hammerhead", "headset"].iter().any(|x| k.contains(x)) {
        "headset"
    } else {
        "mouse"
    }
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc = Vec::new();
    let mut pidler: Vec<u16> = api.device_list().filter(|d| d.vendor_id() == VID).map(|d| d.product_id()).collect();
    pidler.sort_unstable();
    pidler.dedup();
    for pid in pidler {
        if ATLA.contains(&pid) {
            continue;
        }
        let anahtar = format!("razer:{pid:04x}");
        if battery_hid::pilsiz_mi(&anahtar) {
            continue;
        }
        let bilinen = BILINEN.iter().find(|x| x.0 == pid);
        let mut koleksiyonlar: Vec<_> = api.device_list().filter(|d| d.vendor_id() == VID && d.product_id() == pid).collect();
        // kontrol raporu genelde ilk arayuzde
        koleksiyonlar.sort_by_key(|d| d.interface_number().max(0));
        let urun = koleksiyonlar.iter().find_map(|d| d.product_string()).unwrap_or("").to_string();
        let ad = match bilinen {
            Some(b) => b.1.to_string(),
            None if !urun.is_empty() => battery_hid::sade_ad(&urun),
            None => format!("Razer ({pid:04X})"),
        };
        let islemler: &[u8] = match bilinen {
            Some(b) => std::slice::from_ref(&b.2),
            None => &[0x1F, 0x3F, 0xFF],
        };
        let mut sonuc_durum: Option<Durum> = None;
        let mut rapor_var = false;
        'kol: for k in &koleksiyonlar {
            let Ok(dev) = k.open_device(api) else { continue };
            for &islem in islemler {
                let Some(c) = sor(&dev, islem, 0x80) else { continue 'kol };
                rapor_var = true;
                match c {
                    Cevap::Tamam(ham) => {
                        let sarj = matches!(sor(&dev, islem, 0x84), Some(Cevap::Tamam(1)));
                        // uyuyan farenin alicisi 0 dondurur
                        sonuc_durum = Some(if ham == 0 && !sarj {
                            Durum::Sessiz
                        } else {
                            Durum::Okundu(Okuma { seviye: yuzde(ham), sarj, mv: None })
                        });
                        break 'kol;
                    }
                    Cevap::Uyuyor => sonuc_durum = Some(Durum::Sessiz),
                    Cevap::Yok => {}
                }
            }
            if sonuc_durum.is_some() {
                break; // bu koleksiyon konusuyor; "desteklenmiyor" dediyse digerleri de denenir
            }
        }
        let durum = match sonuc_durum {
            Some(d) => d,
            // bilinen kablosuz farenin alicisi takili ama cevap yok
            None if bilinen.is_some() => Durum::Sessiz,
            None => {
                // 90 baytlik rapor yok ya da komutu tanimiyor: pili yok
                battery_hid::pilsiz_isaretle(anahtar);
                continue;
            }
        };
        // listede olmayan cihaz sadece gercek bir okuma verirse gosterilir (kablolu klavye "kapali" gorunmesin)
        if bilinen.is_none() && !matches!(durum, Durum::Okundu(_)) {
            if rapor_var {
                battery_hid::basarisiz(&anahtar); // uc tur ust uste okunamazsa birakilir
            } else {
                battery_hid::pilsiz_isaretle(anahtar);
            }
            continue;
        }
        battery_hid::basarili(&anahtar);
        let tur = if bilinen.is_some() { "mouse" } else { tur_tahmin(&ad) };
        battery_hid::ekle(
            &mut sonuc,
            Bulunan { id: battery_hid::sabitle(format!("razer:{}", ad.to_lowercase())), ad: battery_hid::sabitle(ad), tur, durum },
        );
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn cerceve_ozeti() {
        let f = cerceve(0x1F, 0x80);
        assert_eq!(f[89], 0x02 ^ 0x07 ^ 0x80);
        assert_eq!(f[2], 0x1F);
    }

    #[test]
    fn cevap() {
        let mut r = [0u8; 91];
        r[1] = 0x02;
        r[7] = 0x07;
        r[8] = 0x80;
        r[10] = 128;
        assert_eq!(coz(&r, 0x80), Some(Cevap::Tamam(128)));
        assert_eq!(yuzde(128), 50);
        assert_eq!(yuzde(255), 100);
        r[1] = 0x05;
        assert_eq!(coz(&r, 0x80), Some(Cevap::Yok));
        r[1] = 0x04;
        assert_eq!(coz(&r, 0x80), Some(Cevap::Uyuyor));
        // baska komutun cevabi kabul edilmez
        assert_eq!(coz(&r, 0x84), None);
    }
}
