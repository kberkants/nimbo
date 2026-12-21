//! Corsair kablosuz cihazlar.
//! - Void / Void Pro / Void Elite / HS70 kulakliklar: 0xFFC5 sayfasi, [C9 64] sorusu.
//! - "Bragi" protokolu kullananlar (HS80, Virtuoso, Slipstream fareler, kablosuz klavyeler): 0xFF42
//!   sayfasi, ozellik okuma (0x02): 0x0F pil seviyesi (binde), 0x10 sarj durumu, 0x36 alicidaki cihazlar.
//! Sorular BatTray'den (github.com/MertBak/battray, MIT; providers/corsair.rs) ogrenildi. Bragi'de cihazi
//! "yazilim moduna" alan ayar komutu gonderilmez; sadece okuma sorulari gider.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x1B1C;
const VOID: &[u16] = &[
    0x0A14, 0x0A16, 0x0A17, 0x0A1A, 0x0A1D, 0x0A2B, 0x0A38, 0x0A4F, 0x0A51, 0x0A52, 0x0A55, 0x0A56, 0x0A75, 0x1B23,
    0x1B27, 0x1B29, 0x1B2A,
];

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc = Vec::new();
    let mut pidler: Vec<u16> = api.device_list().filter(|d| d.vendor_id() == VID).map(|d| d.product_id()).collect();
    pidler.sort_unstable();
    pidler.dedup();
    for pid in pidler {
        let anahtar = format!("corsair:{pid:04x}");
        if battery_hid::pilsiz_mi(&anahtar) {
            continue;
        }
        let void = VOID.contains(&pid);
        let koleksiyonlar: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VID && d.product_id() == pid)
            .filter(|d| if void { (d.usage_page(), d.usage()) == (0xFFC5, 0x0001) } else { d.usage_page() == 0xFF42 })
            .collect();
        if koleksiyonlar.is_empty() {
            continue;
        }
        // tum uygun koleksiyonlar denenir; "pili yok" ancak 3 tur ust uste cevap vermezse denir
        let mut okumalar: Vec<(u8, Durum)> = Vec::new();
        for d in &koleksiyonlar {
            let Ok(dev) = d.open_device(api) else { continue };
            if void {
                if let Some(durum) = void_oku(&dev) {
                    okumalar.push((0, durum));
                    break;
                }
            } else {
                let v = bragi_oku(&dev);
                if !v.is_empty() {
                    okumalar = v;
                    break;
                }
            }
        }
        if okumalar.is_empty() {
            if void {
                okumalar.push((0, Durum::Sessiz));
            } else {
                battery_hid::basarisiz(&anahtar);
                continue;
            }
        }
        if !void {
            battery_hid::basarili(&anahtar);
        }
        let urun = koleksiyonlar.iter().find_map(|d| d.product_string()).unwrap_or("").trim().to_string();
        let urun = battery_hid::sade_ad(&urun);
        let ad = if urun.is_empty() || pid == 0x1BA6 {
            if void { "Corsair Void".to_string() } else { format!("Corsair ({pid:04X})") }
        } else if urun.to_lowercase().starts_with("corsair") {
            urun
        } else {
            format!("Corsair {urun}")
        };
        let k = ad.to_lowercase();
        let tur = if void || ["void", "hs", "virtuoso", "headset"].iter().any(|x| k.contains(x)) {
            "headset"
        } else if ["k57", "k63", "k70", "k100", "keyboard"].iter().any(|x| k.contains(x)) {
            "keyboard"
        } else {
            "mouse"
        };
        let coklu = okumalar.len() > 1;
        for (hedef, durum) in okumalar {
            let id = if coklu { format!("corsair:{k}:{hedef:02x}") } else { format!("corsair:{k}") };
            battery_hid::ekle(
                &mut sonuc,
                Bulunan { id: battery_hid::sabitle(id), ad: battery_hid::sabitle(ad.clone()), tur, durum },
            );
        }
    }
    sonuc
}

fn void_oku(dev: &HidDevice) -> Option<Durum> {
    battery_hid::hemen_bosalt(dev);
    dev.write(&[0xC9, 0x64]).ok()?;
    let mut r = [0u8; 64];
    for _ in 0..4 {
        match dev.read_timeout(&mut r, 350) {
            Ok(n) if n > 0 => {
                if let Some(d) = void_coz(&r[..n]) {
                    return Some(d);
                }
            }
            _ => return None,
        }
    }
    None
}

/// [64, 00, seviye | mikrofon biti, B1, durum]; durum 0 kapali, 1-2 pilde, 4-5 sarj.
fn void_coz(r: &[u8]) -> Option<Durum> {
    if r.len() < 5 || r[0] != 0x64 {
        return None;
    }
    let seviye = (r[2] & 0x7F).min(100);
    match r[4] {
        0 => Some(Durum::Sessiz),
        1 | 2 => Some(Durum::Okundu(Okuma { seviye, sarj: false, mv: None })),
        4 | 5 => Some(Durum::Okundu(Okuma { seviye, sarj: true, mv: None })),
        _ => None,
    }
}

fn bragi_sor(dev: &HidDevice, hedef: u8, ozellik: u8) -> Option<u32> {
    let mut f = [0u8; 65];
    f[1] = hedef;
    f[2] = 0x02; // oku
    f[3] = ozellik;
    dev.write(&f).ok()?;
    let mut r = [0u8; 65];
    for _ in 0..4 {
        match dev.read_timeout(&mut r, 250) {
            Ok(n) if n > 0 => {
                if let Some(v) = bragi_coz(&r[..n], hedef) {
                    return v;
                }
            }
            _ => return None,
        }
    }
    None
}

/// [hedef, 02, hata, deger (3 bayt, kucuk uclu)]; basta rapor no 0 kalmis olabilir.
/// Some(None): cihaz hata kodu dondu. Baska hedefin (ya da iCUE'nun) cevabi atlanir.
fn bragi_coz(r: &[u8], hedef: u8) -> Option<Option<u32>> {
    let g = if r.len() >= 7 && r[0] == 0 && r[2] == 0x02 {
        &r[1..]
    } else if r.len() >= 6 && r[1] == 0x02 {
        r
    } else {
        return None;
    };
    if g[0] != hedef {
        return None;
    }
    if g[2] != 0 {
        return Some(None);
    }
    Some(Some(g[3] as u32 | (g[4] as u32) << 8 | (g[5] as u32) << 16))
}

fn bragi_oku(dev: &HidDevice) -> Vec<(u8, Durum)> {
    battery_hid::hemen_bosalt(dev);
    let mut hedefler = Vec::new();
    let mut alici = false;
    if let Some(maske) = bragi_sor(dev, 0x08, 0x36) {
        alici = true;
        hedefler.extend((1..=6u8).filter(|i| maske & (1 << i) != 0).map(|i| 0x08 | i));
    }
    if hedefler.is_empty() {
        hedefler.push(0x08);
    }
    let mut bulunanlar = Vec::new();
    for h in hedefler {
        if let Some(seviye) = bragi_sor(dev, h, 0x0F).filter(|&s| s <= 1000) {
            let durum = bragi_sor(dev, h, 0x10);
            let yuzde = ((seviye + 5) / 10).min(100) as u8;
            bulunanlar.push((h, Durum::Okundu(Okuma { seviye: yuzde, sarj: matches!(durum, Some(1 | 3)), mv: None })));
        }
    }
    // alici cevap verdi ama bagli cihaz susuyor: kapali
    if bulunanlar.is_empty() && alici {
        bulunanlar.push((0x08, Durum::Sessiz));
    }
    bulunanlar
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn cevaplar() {
        assert!(matches!(void_coz(&[0x64, 0, 0x80 | 68, 0xB1, 1]), Some(Durum::Okundu(Okuma { seviye: 68, sarj: false, .. }))));
        assert!(matches!(void_coz(&[0x64, 0, 45, 0xB1, 4]), Some(Durum::Okundu(Okuma { seviye: 45, sarj: true, .. }))));
        assert!(matches!(void_coz(&[0x64, 0, 0, 0xB1, 0]), Some(Durum::Sessiz)));
        assert_eq!(bragi_coz(&[0x00, 0x09, 0x02, 0x00, 0xB6, 0x03, 0x00], 0x09), Some(Some(950)));
        assert_eq!(bragi_coz(&[0x00, 0x09, 0x02, 0x00, 0xB6, 0x03, 0x00], 0x08), None);
        assert_eq!(bragi_coz(&[0x09, 0x02, 0x00, 0xB6, 0x03, 0x00], 0x09), Some(Some(950)));
        assert_eq!(bragi_coz(&[0x09, 0x02, 0x05, 0, 0, 0], 0x09), Some(None));
    }
}
