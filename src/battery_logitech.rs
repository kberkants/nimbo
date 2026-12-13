//! Logitech HID++ 2.0 pil okuma: Unifying / Lightspeed / Bolt alicilari ve kabloyla takili cihazlar.
//!
//! Yontem (HID++ 2.0 ozellik tablosu: 0x0000 kok, 0x0005 ad/tur, 0x1000 pil durumu, 0x1001 pil gerilimi,
//! 0x1004 birlesik pil, 0x1F20 ADC olcumu) Logitech'in acik HID++ belgelerinden ve BatTray'den
//! (github.com/MertBak/battray, MIT) ogrenildi; gerilim -> yuzde tablosu BatTray'deki ile ayni.
//! Cihaza sadece okuma sorulari gider (ping, ozellik bul, ad oku, pil oku); ayar yazan komut yok.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const VID: u16 = 0x046D;
const UZUN: u8 = 0x11;
const KISA: u8 = 0x10;
/// Yazilim kimligi: cevaplari G HUB gibi diger programlarinkinden ayirmak icin.
const SW: u8 = 0x0A;
const KABLOLU: u8 = 0xFF;

#[derive(Clone, Copy, Debug)]
enum PilYolu {
    Birlesik(u8),
    Durum(u8),
    Gerilim(u8),
    Adc(u8),
}

#[derive(Clone, Copy)]
struct Kayit {
    id: &'static str,
    ad: &'static str,
    tur: &'static str,
    pil: PilYolu,
}

/// (alici yolu kokü + yuva) -> bulunan cihaz. Kapanan cihaz "kapali" gorunsun diye tutulur.
static KAYITLAR: Mutex<Vec<(String, Kayit)>> = Mutex::new(Vec::new());

#[derive(Debug)]
enum Hata {
    /// Cevap gelmedi.
    Zaman,
    /// Cihaz ya da alici hata kodu dondu (cihaz kapali, yuva bos, ozellik yok...).
    Ret,
}

struct Hat<'a> {
    uzun: &'a HidDevice,
    kisa: Option<&'a HidDevice>,
}

impl Hat<'_> {
    fn sor(&self, yuva: u8, ozellik: u8, fonk: u8, param: &[u8]) -> Result<[u8; 20], Hata> {
        let fs = (fonk << 4) | SW;
        let mut f = [0u8; 20];
        f[0] = UZUN;
        f[1] = yuva;
        f[2] = ozellik;
        f[3] = fs;
        for (i, &p) in param.iter().take(16).enumerate() {
            f[4 + i] = p;
        }
        self.uzun.write(&f).map_err(|_| Hata::Ret)?;
        let bitis = Instant::now() + Duration::from_millis(300);
        let mut buf = [0u8; 64];
        while Instant::now() < bitis {
            if let Ok(n) = self.uzun.read_timeout(&mut buf, 15) {
                if n >= 7 && buf[0] == UZUN && buf[1] == yuva {
                    if buf[2] == 0xFF && buf[3] == ozellik && buf[4] == fs {
                        return Err(Hata::Ret);
                    }
                    if buf[2] == ozellik && buf[3] == fs {
                        let mut r = [0u8; 20];
                        r[..n.min(20)].copy_from_slice(&buf[..n.min(20)]);
                        return Ok(r);
                    }
                }
            }
            if let Some(k) = self.kisa {
                // HID++ 1.0 hata cevabi kisa raporla gelir: [10, yuva, 8F, ozellik, fonk|sw, kod]
                if let Ok(n) = k.read_timeout(&mut buf, 0) {
                    if n >= 6 && buf[0] == KISA && buf[1] == yuva && buf[2] == 0x8F && buf[3] == ozellik && buf[4] == fs {
                        return Err(Hata::Ret);
                    }
                }
            }
        }
        Err(Hata::Zaman)
    }

    /// Cihaz HID++ 2.0 konusuyor mu.
    fn ping(&self, yuva: u8) -> Result<bool, Hata> {
        let r = self.sor(yuva, 0x00, 1, &[0, 0, 0x5A])?;
        Ok(r[4] >= 2 && r[6] == 0x5A)
    }

    fn ozellik(&self, yuva: u8, kimlik: u16) -> Option<u8> {
        let r = self.sor(yuva, 0x00, 0, &kimlik.to_be_bytes()).ok()?;
        if r[4] == 0 { None } else { Some(r[4]) }
    }

    fn ad(&self, yuva: u8) -> Option<(String, Option<u8>)> {
        let oz = self.ozellik(yuva, 0x0005)?;
        let uzunluk = self.sor(yuva, oz, 0, &[]).ok()?[4] as usize;
        let mut ad = Vec::new();
        while ad.len() < uzunluk.min(64) {
            let r = self.sor(yuva, oz, 1, &[ad.len() as u8]).ok()?;
            let parca: Vec<u8> = r[4..20].iter().copied().take_while(|&b| b != 0).collect();
            if parca.is_empty() {
                break;
            }
            ad.extend(parca);
        }
        ad.truncate(uzunluk);
        let tur = self.sor(yuva, oz, 2, &[]).ok().map(|r| r[4]);
        let ad = String::from_utf8_lossy(&ad).trim().to_string();
        if ad.is_empty() { None } else { Some((ad, tur)) }
    }

    fn pil_yolu(&self, yuva: u8) -> Option<PilYolu> {
        if let Some(i) = self.ozellik(yuva, 0x1004) {
            return Some(PilYolu::Birlesik(i));
        }
        if let Some(i) = self.ozellik(yuva, 0x1000) {
            return Some(PilYolu::Durum(i));
        }
        if let Some(i) = self.ozellik(yuva, 0x1001) {
            return Some(PilYolu::Gerilim(i));
        }
        self.ozellik(yuva, 0x1F20).map(PilYolu::Adc)
    }

    fn pil(&self, yuva: u8, yol: PilYolu) -> Result<Option<Okuma>, Hata> {
        Ok(match yol {
            PilYolu::Birlesik(i) => birlesik_coz(&self.sor(yuva, i, 1, &[])?[4..8]),
            PilYolu::Durum(i) => durum_coz(&self.sor(yuva, i, 0, &[])?[4..7]),
            PilYolu::Gerilim(i) => gerilim_coz(&self.sor(yuva, i, 0, &[])?[4..7]),
            PilYolu::Adc(i) => adc_coz(&self.sor(yuva, i, 0, &[])?[4..7]),
        })
    }
}

/// 0x1004 durum: [yuzde, seviye bitleri, sarj durumu, dis guc].
/// Sarj durumu: 0 pilde, 1 sarj, 2 yavas sarj, 3 doldu (kablo takili), 4+ hata.
fn birlesik_coz(p: &[u8]) -> Option<Okuma> {
    if p[2] >= 4 {
        return None;
    }
    let seviye = if p[0] > 0 && p[0] <= 100 {
        p[0]
    } else {
        match p[1] {
            x if x & 8 != 0 => 100,
            x if x & 4 != 0 => 60,
            x if x & 2 != 0 => 20,
            x if x & 1 != 0 => 5,
            _ => return None,
        }
    };
    Some(Okuma { seviye, sarj: matches!(p[2], 1..=3), mv: None })
}

/// 0x1000: [yuzde, sonraki yuzde, durum]. Durum 1/2/4 sarj, 3 dolu (kablo takili), 5+ hata.
/// "Dolu" da sarj sayilir; yoksa "Doldu" bildirimi hic gelmez.
fn durum_coz(p: &[u8]) -> Option<Okuma> {
    if p[0] > 100 || p[2] > 4 {
        return None;
    }
    if p[0] == 0 && p[2] == 0 {
        return None;
    }
    let seviye = if p[2] == 3 && p[0] == 0 { 100 } else { p[0] };
    Some(Okuma { seviye, sarj: matches!(p[2], 1..=4), mv: None })
}

/// 0x1001: [mV (buyuk uclu, 2 bayt), bayraklar]; bayrak 7. bit = sarj oluyor.
fn gerilim_coz(p: &[u8]) -> Option<Okuma> {
    let mv = u16::from_be_bytes([p[0], p[1]]);
    if !(3000..=4500).contains(&mv) {
        return None;
    }
    Some(Okuma { seviye: gerilimden_yuzde(mv), sarj: p[2] & 0x80 != 0, mv: Some(mv) })
}

/// 0x1F20 (bazi kulakliklar): [mV (2 bayt), bayraklar]; 1. bit gecerli, 2. bit sarj.
fn adc_coz(p: &[u8]) -> Option<Okuma> {
    let mv = u16::from_be_bytes([p[0], p[1]]);
    if !(3000..=4500).contains(&mv) || p[2] & 1 == 0 {
        return None;
    }
    Some(Okuma { seviye: gerilimden_yuzde(mv), sarj: p[2] & 2 != 0, mv: Some(mv) })
}

fn gerilimden_yuzde(mv: u16) -> u8 {
    const T: &[(u16, u8)] = &[
        (4186, 100),
        (4067, 90),
        (3989, 80),
        (3922, 70),
        (3859, 60),
        (3811, 50),
        (3778, 40),
        (3751, 30),
        (3717, 20),
        (3671, 10),
        (3500, 0),
    ];
    if mv >= T[0].0 {
        return 100;
    }
    for w in T.windows(2) {
        let ((ust, ust_y), (alt, alt_y)) = (w[0], w[1]);
        if mv >= alt {
            return alt_y + ((mv - alt) as u32 * (ust_y - alt_y) as u32 / (ust - alt) as u32) as u8;
        }
    }
    0
}

fn tur_bul(ad: &str, tur: Option<u8>) -> &'static str {
    match tur {
        Some(0 | 2) => "keyboard",
        Some(3..=5) => "mouse",
        Some(8 | 14 | 15) => "headset",
        Some(12) => "gamepad",
        _ => match crate::battery_generic::tur_tahmin(ad) {
            "diger" => "mouse",
            t => t,
        },
    }
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc = Vec::new();
    let mut gorulen: Vec<String> = Vec::new();
    let liste: Vec<_> = api.device_list().filter(|d| d.vendor_id() == VID).collect();
    for d in &liste {
        let uzun_mu = matches!((d.usage_page(), d.usage()), (0xFF00, 0x0002) | (0xFF43, 0x0202));
        if !uzun_mu {
            continue;
        }
        let kok = battery_hid::yol_koku(&d.path().to_string_lossy());
        if gorulen.contains(&kok) {
            continue;
        }
        gorulen.push(kok.clone());
        let Ok(uzun) = d.open_device(api) else { continue };
        let kisa = liste
            .iter()
            .find(|k| (k.usage_page(), k.usage()) == (0xFF00, 0x0001) && battery_hid::yol_koku(&k.path().to_string_lossy()) == kok)
            .and_then(|k| k.open_device(api).ok());
        battery_hid::hemen_bosalt(&uzun);
        if let Some(k) = &kisa {
            battery_hid::hemen_bosalt(k);
        }
        let hat = Hat { uzun: &uzun, kisa: kisa.as_ref() };
        let urun = d.product_string().unwrap_or("").to_string();
        let alici = (0xC500..=0xC5FF).contains(&d.product_id()) || urun.to_ascii_lowercase().contains("receiver");
        let yuvalar: &[u8] = if alici { &[1, 2, 3, 4, 5, 6] } else { &[KABLOLU] };
        for &yuva in yuvalar {
            if let Some(b) = yuva_oku(&hat, &kok, yuva, &urun) {
                battery_hid::ekle(&mut sonuc, b);
            }
        }
    }
    sonuc
}

fn yuva_oku(hat: &Hat, kok: &str, yuva: u8, urun: &str) -> Option<Bulunan> {
    let anahtar = format!("{kok}|{yuva}");
    if battery_hid::pilsiz_mi(&anahtar) {
        return None;
    }
    let kayitli = KAYITLAR.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == anahtar).map(|x| x.1);
    if let Some(k) = kayitli {
        return match hat.pil(yuva, k.pil) {
            Ok(Some(o)) => Some(Bulunan { id: k.id, ad: k.ad, tur: k.tur, durum: Durum::Okundu(o) }),
            Ok(None) => Some(Bulunan { id: k.id, ad: k.ad, tur: k.tur, durum: Durum::Sessiz }),
            Err(hata) => {
                // cihaz kapali olabilir; ya da yuvaya baska bir cihaz eslendi: bir dahakine bastan bak.
                // Zaman asiminda ping de zaman asimina ugrar; sadece hata kodu donunce bakilir.
                if matches!(hata, Hata::Ret) && matches!(hat.ping(yuva), Ok(true)) {
                    KAYITLAR.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.0 != anahtar);
                }
                Some(Bulunan { id: k.id, ad: k.ad, tur: k.tur, durum: Durum::Sessiz })
            }
        };
    }
    match hat.ping(yuva) {
        Ok(true) => {}
        // HID++ 1.0 (eski cihaz): pil sorusu farkli, desteklenmiyor
        Ok(false) => {
            battery_hid::pilsiz_isaretle(anahtar);
            return None;
        }
        // bos yuva ya da kapali cihaz: sonra yine bakilir
        Err(_) => return None,
    }
    let Some(pil) = hat.pil_yolu(yuva) else {
        battery_hid::pilsiz_isaretle(anahtar);
        return None;
    };
    let (ad, tur) = hat.ad(yuva).unwrap_or_else(|| (if urun.is_empty() { "Logitech".to_string() } else { urun.to_string() }, None));
    let ad = if ad.to_ascii_lowercase().contains("logi") { ad } else { format!("Logitech {ad}") };
    let k = Kayit {
        id: battery_hid::sabitle(format!("logi:{}", ad.to_lowercase())),
        tur: tur_bul(&ad, tur),
        ad: battery_hid::sabitle(ad),
        pil,
    };
    KAYITLAR.lock().unwrap_or_else(|e| e.into_inner()).push((anahtar, k));
    let durum = match hat.pil(yuva, pil) {
        Ok(Some(o)) => Durum::Okundu(o),
        _ => Durum::Sessiz,
    };
    Some(Bulunan { id: k.id, ad: k.ad, tur: k.tur, durum })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn gerilim_tablosu() {
        assert_eq!(gerilimden_yuzde(4200), 100);
        assert_eq!(gerilimden_yuzde(3811), 50);
        assert_eq!(gerilimden_yuzde(3400), 0);
    }

    #[test]
    fn cevaplar() {
        let o = birlesik_coz(&[73, 4, 0, 0]).unwrap();
        assert_eq!((o.seviye, o.sarj), (73, false));
        let o = birlesik_coz(&[0, 8, 3, 1]).unwrap();
        assert_eq!((o.seviye, o.sarj), (100, true));
        assert!(birlesik_coz(&[50, 4, 4, 0]).is_none());
        assert!(durum_coz(&[100, 100, 3]).unwrap().sarj);
        let o = durum_coz(&[40, 30, 1]).unwrap();
        assert_eq!((o.seviye, o.sarj), (40, true));
        assert!(durum_coz(&[40, 30, 6]).is_none());
        let o = gerilim_coz(&[0x0F, 0x1A, 0x80]).unwrap(); // 3866 mV
        assert!(o.sarj && (60..=61).contains(&o.seviye));
        assert!(adc_coz(&[0x0F, 0x1A, 0x00]).is_none());
    }

    #[test]
    fn kok() {
        assert_eq!(
            battery_hid::yol_koku(r"\\?\HID#VID_046D&PID_C539&MI_02&Col02#8&abc&0&0001#{4d1e55b2}"),
            battery_hid::yol_koku(r"\\?\HID#VID_046D&PID_C539&MI_02&Col01#8&abc&0&0000#{4d1e55b2}")
        );
        assert_ne!(
            battery_hid::yol_koku(r"\\?\HID#VID_046D&PID_C539&MI_02&Col02#8&abc&0&0001#{4d1e55b2}"),
            battery_hid::yol_koku(r"\\?\HID#VID_046D&PID_C539&MI_01&Col01#8&abd&0&0000#{4d1e55b2}")
        );
    }
}
