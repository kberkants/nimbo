//! Ayarlar (veri\ayarlar.json), gunluk (veri\ada.log) ve "baslangicta calis" kaydi.
//! Dosyalar exe'nin yanindaki veri klasorunde durur; %APPDATA% kullanilmaz.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Ayarlar {
    /// Adanin durdugu ekran (ornegin \\.\DISPLAY2). Yoksa ana ekran.
    pub ekran: Option<String>,
    pub sag_alt_simgeler: bool,
    pub pil_bildirim: bool,
    pub dusuk_sinir: u8,
    pub muzik: bool,
    pub sarki_degisince: bool,
    pub ince_cizgi: bool,
    pub oyunda_gizle: bool,
    pub baslangicta: bool,
    /// Panelin zemin saydamligi (%40-100)
    pub saydamlik: u8,
    /// Kapali sekmeler: "muzik", "ses", "pil", "pano", "saat", "hava", "sistem"
    pub gizli_sekmeler: Vec<String>,
    pub son_sekme: String,
    /// Zamanlayici bitince oyundayken de goster
    pub zaman_oyunda: bool,
    /// Oyun bitince pili dusuk cihazlari hatirlat
    pub sarj_hatirlat: bool,
    /// Eski surumlerin sehir adi; acilista hava_konum'a tasinir
    #[serde(skip_serializing)]
    pub hava_sehir: Option<String>,
    pub hava_konum: Option<crate::hava::Konum>,
    /// Ada icindeki gorunus ayarlari
    pub zemin_renk: u32,
    pub yazi_renk: u32,
    pub yazi_saydamlik: u8,
    /// None: muzikte kapak renginden
    pub vurgu: Option<u32>,
    /// Ada hep acik kalsin
    pub acik_kalsin: bool,
    /// Arayuz dili: "" = Windows'un dili, yoksa "tr", "en"...
    pub dil: String,
}

impl Default for Ayarlar {
    fn default() -> Self {
        Ayarlar {
            ekran: None,
            sag_alt_simgeler: true,
            pil_bildirim: true,
            dusuk_sinir: 20,
            muzik: true,
            sarki_degisince: true,
            ince_cizgi: true,
            oyunda_gizle: true,
            baslangicta: true,
            saydamlik: 96,
            gizli_sekmeler: Vec::new(),
            son_sekme: "muzik".into(),
            zaman_oyunda: true,
            sarj_hatirlat: true,
            hava_sehir: None,
            hava_konum: None,
            zemin_renk: 0x0d0d0f,
            yazi_renk: 0xffffff,
            yazi_saydamlik: 100,
            vurgu: None,
            acik_kalsin: false,
            dil: String::new(),
        }
    }
}

pub fn exe_yolu() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ada.exe"))
}

pub fn veri_klasoru() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| {
        let k = exe_yolu()
            .parent()
            .map(|p| p.join("veri"))
            .unwrap_or_else(|| PathBuf::from("veri"));
        let _ = fs::create_dir_all(&k);
        k
    })
}

impl Ayarlar {
    pub fn ac() -> Ayarlar {
        let yol = veri_klasoru().join("ayarlar.json");
        match fs::read_to_string(&yol) {
            Ok(m) => match serde_json::from_str(m.trim_start_matches('\u{feff}')) {
                Ok(a) => a,
                Err(e) => {
                    gunluk(&format!("ayarlar.json bozuk, varsayilanlar kullaniliyor: {e}"));
                    Ayarlar::default()
                }
            },
            Err(_) => Ayarlar::default(),
        }
    }

    pub fn kaydet(&self) {
        let yol = veri_klasoru().join("ayarlar.json");
        let gecici = veri_klasoru().join("ayarlar.json.yeni");
        if let Ok(m) = serde_json::to_string_pretty(self) {
            if fs::write(&gecici, m).is_ok() {
                let _ = fs::rename(&gecici, &yol);
            }
        }
    }
}

/// veri\ada.log'a zamanli bir satir yazar; 256 KB'i gecerse eski yarisini atar.
pub fn gunluk(metin: &str) {
    let yol = veri_klasoru().join("ada.log");
    if let Ok(m) = fs::metadata(&yol) {
        if m.len() > 256 * 1024 {
            if let Ok(eski) = fs::read(&yol) {
                let yari = eski.len() / 2;
                let kes = eski[yari..].iter().position(|&b| b == b'\n').map_or(yari, |i| yari + i + 1);
                let _ = fs::write(&yol, &eski[kes..]);
            }
        }
    }
    let z = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&yol) {
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {metin}",
            z.wYear, z.wMonth, z.wDay, z.wHour, z.wMinute, z.wSecond
        );
    }
}

// ---------------- kayit defteri ----------------

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_AD: &str = "Nimbo";
/// Programin eski adiyla kalan baslangic kaydi
const ESKI_RUN_AD: &str = "Ada";

fn anahtar_ac(yol: &str, izin: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let mut k = HKEY::default();
    let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(yol), None, izin, &mut k) };
    if r.is_ok() { Some(k) } else { None }
}

/// HKCU altindaki bir yazi degerini okur.
pub fn kayit_yazi_oku(k: HKEY, ad: &str) -> Option<String> {
    let mut boyut: u32 = 0;
    let ad = HSTRING::from(ad);
    unsafe {
        if RegQueryValueExW(k, PCWSTR(ad.as_ptr()), None, None, None, Some(&mut boyut)).is_err() || boyut == 0 {
            return None;
        }
        let mut buf = vec![0u16; (boyut as usize).div_ceil(2)];
        if RegQueryValueExW(k, PCWSTR(ad.as_ptr()), None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut boyut))
            .is_err()
        {
            return None;
        }
        while buf.last() == Some(&0) {
            buf.pop();
        }
        Some(String::from_utf16_lossy(&buf))
    }
}

pub fn kayit_dword_oku(k: HKEY, ad: &str) -> Option<u32> {
    let mut v: u32 = 0;
    let mut boyut: u32 = 4;
    let ad = HSTRING::from(ad);
    let r = unsafe {
        RegQueryValueExW(k, PCWSTR(ad.as_ptr()), None, None, Some(&mut v as *mut u32 as *mut u8), Some(&mut boyut))
    };
    if r.is_ok() { Some(v) } else { None }
}

pub fn kayit_dword_oku_yol(yol: &str, ad: &str) -> Option<u32> {
    let k = anahtar_ac(yol, KEY_READ)?;
    let v = kayit_dword_oku(k, ad);
    unsafe {
        let _ = RegCloseKey(k);
    }
    v
}

fn calistirma_komutu() -> String {
    format!("\"{}\"", exe_yolu().display())
}

/// Baslangicta calis kaydi su an bu exe'yi mi gosteriyor?
pub fn baslangicta_mi() -> bool {
    let Some(k) = anahtar_ac(RUN, KEY_READ) else { return false };
    let v = kayit_yazi_oku(k, RUN_AD);
    unsafe {
        let _ = RegCloseKey(k);
    }
    v.map(|s| s.eq_ignore_ascii_case(&calistirma_komutu())).unwrap_or(false)
}

pub fn baslangic_ayarla(ac: bool) {
    let Some(k) = anahtar_ac(RUN, KEY_SET_VALUE) else {
        gunluk("Run anahtari acilamadi");
        return;
    };
    unsafe {
        let _ = RegDeleteValueW(k, &HSTRING::from(ESKI_RUN_AD));
        if ac {
            let deger: Vec<u16> = calistirma_komutu().encode_utf16().chain(Some(0)).collect();
            let bayt = std::slice::from_raw_parts(deger.as_ptr() as *const u8, deger.len() * 2);
            let _ = RegSetValueExW(k, &HSTRING::from(RUN_AD), None, REG_SZ, Some(bayt));
        } else {
            let _ = RegDeleteValueW(k, &HSTRING::from(RUN_AD));
        }
        let _ = RegCloseKey(k);
    }
}
