//! Markadan bagimsiz standart USB/HID pil okuyucu.
//! HID feature raporlarindaki Battery Strength (0x06/0x20) veya Battery System
//! RemainingCapacity (0x85/0x66) alanini okur; varsa Charging (0x85/0x44) ve
//! ACPresent (0x85/0xD0) ile sarj durumunu alir.
//! Cihaza hicbir sey yazilmaz (SetFeature/write yok); dosya salt okunur ve
//! paylasimli acilir, boylece sistem fare/klavyesi kilitlenmez.

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::HidApi;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HIDP_CAPS, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidD_FreePreparsedData, HidD_GetFeature,
    HidD_GetPreparsedData, HidP_Feature, HidP_GetCaps, HidP_GetUsageValue, HidP_GetValueCaps,
    PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::core::{HSTRING, PCWSTR};

const PIL_SAYFA: u16 = 0x06;
const PIL_GUC: u16 = 0x20;
const BATARYA_SAYFA: u16 = 0x85;
const KALAN_KAPASITE: u16 = 0x66;
const SARJ: u16 = 0x44;
const AC_TAKILI: u16 = 0xD0;

/// (logical_min..=logical_max) araligindaki ham degeri 0..=100 yuzdesine cevirir.
/// Aralik disindaki deger kirpilir; gecersiz aralikta 0 doner.
pub fn olcekle(deger: i32, logical_min: i32, logical_max: i32) -> u8 {
    if logical_max <= logical_min {
        return 0;
    }
    let d = (deger as i64).clamp(logical_min as i64, logical_max as i64);
    let aralik = logical_max as i64 - logical_min as i64;
    let oran = (d - logical_min as i64) * 100;
    ((oran + aralik / 2) / aralik).clamp(0, 100) as u8
}

/// Charging veya ACPresent degerlerinden herhangi biri sifirdan farkliysa sarj say.
fn sarj_mi(sarj: Option<i32>, ac: Option<i32>) -> bool {
    sarj.is_some_and(|v| v != 0) || ac.is_some_and(|v| v != 0)
}

/// Deger kapsami verilen kullanimi kapsiyor mu? (tek kullanim ya da kullanim araligi)
fn kapsam_icerir(c: &HIDP_VALUE_CAPS, kullanim: u16) -> bool {
    if c.IsRange != 0 {
        let r = unsafe { c.Anonymous.Range };
        (r.UsageMin..=r.UsageMax).contains(&kullanim)
    } else {
        let u = unsafe { c.Anonymous.NotRange.Usage };
        u == kullanim
    }
}

fn kapsam_bul(vcaps: &[HIDP_VALUE_CAPS], sayfa: u16, kullanim: u16) -> Option<HIDP_VALUE_CAPS> {
    vcaps.iter().copied().find(|c| c.UsagePage == sayfa && kapsam_icerir(c, kullanim))
}

enum Sonuc {
    /// Acilamadi ya da hazirlanamadi: pilsiz isaretlenmez.
    Atla,
    /// Pil alani yok: 10 dakika atlanir.
    Pilsiz,
    /// Pil alani var ama okunamadi.
    Sessiz,
    Okundu(Okuma),
}

/// Acik HID dosyasi ve preparsed veri: hangi dala girilirse girilsin serbest kalir.
struct Kaynak {
    dosya: HANDLE,
    pp: Option<PHIDP_PREPARSED_DATA>,
}

impl Drop for Kaynak {
    fn drop(&mut self) {
        if let Some(pp) = self.pp.take() {
            unsafe {
                let _ = HidD_FreePreparsedData(pp);
            }
        }
        unsafe {
            let _ = CloseHandle(self.dosya);
        }
    }
}

/// Feature raporundan tek bir kullanimi okur.
fn alan_oku(
    dosya: HANDLE,
    pp: PHIDP_PREPARSED_DATA,
    caps: &HIDP_CAPS,
    alan: &HIDP_VALUE_CAPS,
    kullanim: u16,
) -> Option<i32> {
    let uzunluk = caps.FeatureReportByteLength as usize;
    if uzunluk == 0 || uzunluk > 4096 {
        return None;
    }
    let mut buf = vec![0u8; uzunluk];
    buf[0] = alan.ReportID;
    if unsafe { HidD_GetFeature(dosya, buf.as_mut_ptr() as *mut _, buf.len() as u32) } == 0 {
        return None;
    }
    let mut deger = 0u32;
    let durum = unsafe {
        HidP_GetUsageValue(
            HidP_Feature,
            alan.UsagePage,
            Some(alan.LinkCollection),
            kullanim,
            &mut deger,
            pp,
            &buf[..],
        )
    };
    if durum != HIDP_STATUS_SUCCESS || deger > i32::MAX as u32 {
        return None;
    }
    Some(deger as i32)
}

fn cihaz_oku(yol: &str) -> Sonuc {
    let genis = HSTRING::from(yol);
    let dosya = match unsafe {
        CreateFileW(
            PCWSTR(genis.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    } {
        Ok(h) => h,
        Err(_) => return Sonuc::Atla,
    };
    let mut kaynak = Kaynak { dosya, pp: None };

    let mut pp = PHIDP_PREPARSED_DATA::default();
    if unsafe { HidD_GetPreparsedData(dosya, &mut pp) } == 0 {
        return Sonuc::Atla;
    }
    kaynak.pp = Some(pp);

    let mut caps = HIDP_CAPS::default();
    if unsafe { HidP_GetCaps(pp, &mut caps) } != HIDP_STATUS_SUCCESS {
        return Sonuc::Atla;
    }
    let adet = caps.NumberFeatureValueCaps as usize;
    if adet == 0 || caps.FeatureReportByteLength == 0 {
        return Sonuc::Pilsiz;
    }
    let mut vcaps = vec![HIDP_VALUE_CAPS::default(); adet];
    let mut n = caps.NumberFeatureValueCaps;
    if unsafe { HidP_GetValueCaps(HidP_Feature, vcaps.as_mut_ptr(), &mut n, pp) } != HIDP_STATUS_SUCCESS {
        return Sonuc::Atla;
    }
    vcaps.truncate((n as usize).min(adet));

    let pil = match kapsam_bul(&vcaps, PIL_SAYFA, PIL_GUC) {
        Some(c) => (c, PIL_GUC),
        None => match kapsam_bul(&vcaps, BATARYA_SAYFA, KALAN_KAPASITE) {
            Some(c) => (c, KALAN_KAPASITE),
            None => return Sonuc::Pilsiz,
        },
    };
    let (pil, pil_kullanim) = pil;
    let Some(ham) = alan_oku(dosya, pp, &caps, &pil, pil_kullanim) else {
        return Sonuc::Sessiz;
    };
    let seviye = olcekle(ham, pil.LogicalMin, pil.LogicalMax);

    let sarj = kapsam_bul(&vcaps, BATARYA_SAYFA, SARJ).and_then(|c| alan_oku(dosya, pp, &caps, &c, SARJ));
    let ac = kapsam_bul(&vcaps, BATARYA_SAYFA, AC_TAKILI).and_then(|c| alan_oku(dosya, pp, &caps, &c, AC_TAKILI));

    Sonuc::Okundu(Okuma { seviye, sarj: sarj_mi(sarj, ac), mv: None })
}

/// Standart pil bildiren HID cihazlarini tarar. Cihaza yazmaz.
pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc: Vec<Bulunan> = Vec::new();
    let mut gorulen: Vec<String> = Vec::new();
    for d in api.device_list() {
        let yol = d.path().to_string_lossy().into_owned();
        if gorulen.contains(&yol) {
            continue;
        }
        gorulen.push(yol.clone());
        let anahtar = format!("hidstd:{yol}");
        if battery_hid::pilsiz_mi(&anahtar) {
            continue;
        }
        let durum = match cihaz_oku(&yol) {
            Sonuc::Atla => continue,
            Sonuc::Pilsiz => {
                battery_hid::pilsiz_isaretle(anahtar);
                continue;
            }
            Sonuc::Sessiz => Durum::Sessiz,
            Sonuc::Okundu(o) => Durum::Okundu(o),
        };
        let ham_ad = d
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                d.manufacturer_string()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("HID {:04X}:{:04X}", d.vendor_id(), d.product_id()));
        let ad = battery_hid::sade_ad(&ham_ad);
        let ad = if ad.is_empty() { ham_ad } else { ad };
        if sonuc.iter().any(|x| x.ad.eq_ignore_ascii_case(&ad) && matches!(x.durum, Durum::Okundu(_))) {
            continue;
        }
        let tur = crate::battery_generic::tur_tahmin(&ad);
        battery_hid::ekle(
            &mut sonuc,
            Bulunan { id: battery_hid::sabitle(anahtar), ad: battery_hid::sabitle(ad), tur, durum },
        );
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn olcekle_sinirlar() {
        assert_eq!(olcekle(0, 0, 100), 0);
        assert_eq!(olcekle(50, 0, 100), 50);
        assert_eq!(olcekle(100, 0, 100), 100);
        assert_eq!(olcekle(-5, 0, 100), 0);
        assert_eq!(olcekle(150, 0, 100), 100);
    }

    #[test]
    fn olcekle_yuvarlama_ve_negatif() {
        assert_eq!(olcekle(1, 0, 3), 33);
        assert_eq!(olcekle(2, 0, 3), 67);
        assert_eq!(olcekle(5, 0, 10), 50);
        assert_eq!(olcekle(-10, -20, 0), 50);
        assert_eq!(olcekle(0, -20, 0), 100);
        assert_eq!(olcekle(-20, -20, 0), 0);
        assert_eq!(olcekle(128, 0, 255), 50);
    }

    #[test]
    fn olcekle_gecersiz_aralik() {
        assert_eq!(olcekle(5, 0, 0), 0);
        assert_eq!(olcekle(5, 10, 0), 0);
        assert_eq!(olcekle(5, 10, 10), 0);
    }

    #[test]
    fn sarj_yorumu() {
        assert!(!sarj_mi(None, None));
        assert!(!sarj_mi(Some(0), Some(0)));
        assert!(sarj_mi(Some(1), None));
        assert!(sarj_mi(None, Some(1)));
        assert!(sarj_mi(Some(0), Some(1)));
    }

    #[test]
    fn kapsam_tek_ve_aralik() {
        let mut tek = HIDP_VALUE_CAPS { UsagePage: PIL_SAYFA, ..Default::default() };
        tek.Anonymous.NotRange.Usage = PIL_GUC;
        assert!(kapsam_icerir(&tek, PIL_GUC));
        assert!(!kapsam_icerir(&tek, 0x21));

        let mut aralik = HIDP_VALUE_CAPS { UsagePage: BATARYA_SAYFA, IsRange: 1, ..Default::default() };
        aralik.Anonymous.Range.UsageMin = 0x40;
        aralik.Anonymous.Range.UsageMax = 0x45;
        assert!(kapsam_icerir(&aralik, SARJ));
        assert!(!kapsam_icerir(&aralik, KALAN_KAPASITE));

        let liste = [tek, aralik];
        assert!(kapsam_bul(&liste, PIL_SAYFA, PIL_GUC).is_some());
        assert!(kapsam_bul(&liste, BATARYA_SAYFA, SARJ).is_some());
        assert!(kapsam_bul(&liste, BATARYA_SAYFA, KALAN_KAPASITE).is_none());
        assert!(kapsam_bul(&liste, PIL_SAYFA, SARJ).is_none());
    }
}
