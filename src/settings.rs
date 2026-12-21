//! Ayarlar (data\settings.json), gunluk (data\nimbo.log) ve "baslangicta calis" kaydi.
//! Dosyalar exe'nin yanindaki veri klasorunde durur; %APPDATA% kullanilmaz.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Adanin ekrandaki yeri (orta x, ust y; ekranin orani olarak). Yoksa ust orta.
    pub ada_yer: Option<(f32, f32)>,
    /// Kapali adaya tiklama alttaki programa gecsin; ada fare biraz bekleyince acilir
    pub tikla_gecir: bool,
    /// Ince isik modu: ada kapaliyken ustte sadece ince bir isik cizgisi (muzikle dalgalanir)
    pub huzme: bool,
    pub pil_bildirim: bool,
    pub dusuk_sinir: u8,
    /// Hava tahmini araligi: 1 = saatlik, 4 = 4 saatlik, 24 = gunluk
    #[serde(default = "bir")]
    pub hava_aralik: u8,
    pub muzik: bool,
    pub sarki_degisince: bool,
    pub ince_cizgi: bool,
    pub oyunda_gizle: bool,
    pub baslangicta: bool,
    /// Windows'un "Yuklu uygulamalar" listesinde gorunsun mu (kaldirabilmek icin)
    pub uygulama_listesi: bool,
    /// Masaustunde Nimbo kisayolu olsun mu
    pub masaustu_kisayol: bool,
    /// Masaustu kisayolu sorusu daha sorulmadi (bir kez sorulur)
    pub masaustu_sorulsun: bool,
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
    pub hava_konum: Option<crate::weather::Konum>,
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
    /// Pil uyarilarinda ses cal
    pub pil_ses: bool,
    /// Zamanlayici dolunca ses cal
    pub zaman_ses: bool,
    /// Ses degisince kisa gosterge
    pub ses_gostergesi: bool,
    /// Caps Lock / Num Lock basinca kisa gosterge
    pub kilit_gostergesi: bool,
    /// Ada boyutu yuzde (75-150); 100 = ekrana gore otomatik boyut
    pub ada_boyut: u8,
    /// Windows acik temadayken ada acik renkli olsun
    pub tema_izle: bool,
    /// Internet kopunca / gelince bildirim
    pub ag_bildirim: bool,
    /// Kamera / mikrofon kullanilirken isik
    pub kamera_isigi: bool,
    pub mik_isigi: bool,
    /// Panoda kopyalanan resimleri de tut (en fazla 5)
    pub pano_resim: bool,
    /// Hava: Fahrenheit ve mil/saat
    pub hava_f: bool,
    pub hava_mph: bool,
    /// Saat 12 saatlik (AM/PM) gosterilsin
    pub saat_12: bool,
    /// Pomodoro: calisma / mola / uzun mola dakikasi ve tur sayisi
    pub pomo_calisma: u32,
    pub pomo_mola: u32,
    pub pomo_uzun: u32,
    pub pomo_tur: u8,
    /// Nimbo'nun yeni surumu cikinca haber ver
    pub guncelleme_bildirim: bool,
    /// En son haber verilen surum (ayni surumu tekrar soylememek icin)
    pub bildirilen_surum: String,
    /// Ayar dosyasi bicimi (ileride eski dosyalari tasimak icin)
    pub sema: u32,
    /// Mavi isik filtresi gucu, ekran basina ("\\\\.\\DISPLAY1" -> 0..100); yoksa kapali
    pub mavi: std::collections::BTreeMap<String, u8>,
    /// Saat kartinda saniye gorunsun
    pub saat_saniye: bool,
    /// Rahatsiz etme / sunum modu: bildirim, sarki, ses/kilit gostergesi ve gizlilik isiklari susar (kayit edilmez)
    #[serde(skip)]
    pub rahatsiz: bool,
    /// Mavi isik otomatigi: 0 kapali, 1 gun batimi (havadan, yoksa saat), 2 saat araligi
    pub mavi_oto: u8,
    /// Otomatik mavi isik gucu (%)
    pub mavi_oto_guc: u8,
    /// Saat araligi: dakika olarak (gece yarisindan beri), ornek 21:00 = 1260
    pub mavi_bas: u32,
    pub mavi_bit: u32,
    /// Pano: sabitlenmemis ogeler bu kadar dakika sonra silinsin (0 = kapali)
    pub pano_sure_dk: u32,
    /// Pano otomatik silme acik mi (sure 0 ise yine bir sey silinmez)
    pub pano_sure_acik: bool,
    /// Pano: bu programlardan kopyalananlar hic kaydedilmez (parola yoneticileri)
    pub pano_dislanan: Vec<String>,
    /// Muzik / dalga: bu uygulamalardan gelen medya yoksayilir ("chrome", "spotify"...)
    pub muzik_dislanan: Vec<String>,
    /// On plandaki pencere buyutulmus (maximized) iken ince isik cubuguna kucul
    pub buyutulmus_ince: bool,
    /// Muzik sekmesinde LRCLIB uzerinden senkronize sarki sozleri
    pub sarki_sozleri: bool,
    /// 4 yonlu hizli cark eylemleri: [Yukari, Sag, Asagi, Sol]
    pub cark_eylemler: [String; 4],
    /// Pil sekmesi: kullanicinin verdigi ozel cihaz adlari (cihaz id -> ad)
    pub pil_adlar: std::collections::BTreeMap<String, String>,
}

impl Default for Ayarlar {
    fn default() -> Self {
        Ayarlar {
            ekran: None,
            ada_yer: None,
            tikla_gecir: true,
            huzme: false,
            pil_bildirim: true,
            dusuk_sinir: 20,
            hava_aralik: 1,
            muzik: true,
            sarki_degisince: true,
            ince_cizgi: true,
            oyunda_gizle: true,
            baslangicta: false,
            uygulama_listesi: true,
            masaustu_kisayol: false,
            masaustu_sorulsun: true,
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
            pil_ses: true,
            zaman_ses: true,
            ses_gostergesi: true,
            kilit_gostergesi: true,
            ada_boyut: 100,
            tema_izle: false,
            ag_bildirim: true,
            kamera_isigi: true,
            mik_isigi: true,
            pano_resim: true,
            hava_f: false,
            hava_mph: false,
            saat_12: false,
            pomo_calisma: 25,
            pomo_mola: 5,
            pomo_uzun: 15,
            pomo_tur: 4,
            guncelleme_bildirim: true,
            bildirilen_surum: String::new(),
            sema: 1,
            mavi: Default::default(),
            saat_saniye: true,
            rahatsiz: false,
            mavi_oto: 0,
            mavi_oto_guc: 50,
            mavi_bas: 21 * 60,
            mavi_bit: 7 * 60,
            pano_sure_dk: 0,
            pano_sure_acik: false,
            pano_dislanan: ["keepass.exe", "keepassxc.exe", "1password.exe", "bitwarden.exe", "lastpass.exe", "dashlane.exe", "enpass.exe"]
                .into_iter()
                .map(String::from)
                .collect(),
            muzik_dislanan: Vec::new(),
            buyutulmus_ince: false,
            sarki_sozleri: true,
            cark_eylemler: ["renk".into(), "ekran".into(), "mik".into(), "pano".into()],
            pil_adlar: std::collections::BTreeMap::new(),
        }
    }
}

pub fn exe_yolu() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("nimbo.exe"))
}

pub fn veri_klasoru() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| {
        let ana = exe_yolu().parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let k = ana.join("data");
        eski_veriyi_tasi(&ana, &k);
        let _ = fs::create_dir_all(&k);
        k
    })
}

/// 0.1.2 ve oncesinde klasor ve dosya adlari Turkceydi (veri, ayarlar.json...). Ilk acilista yenilerine tasir.
fn eski_veriyi_tasi(ana: &std::path::Path, yeni: &std::path::Path) {
    let eski = ana.join("veri");
    if !eski.is_dir() {
        return;
    }
    // Klasor bir butun olarak tasinamazsa (icinde acik dosya vs.) ya da data zaten varsa, parca parca tasi.
    if !yeni.exists() && fs::rename(&eski, yeni).is_ok() {
    } else {
        let _ = fs::create_dir_all(yeni);
        if let Ok(d) = fs::read_dir(&eski) {
            for e in d.flatten() {
                let hedef = yeni.join(e.file_name());
                if !hedef.exists() {
                    let _ = fs::rename(e.path(), hedef);
                }
            }
        }
        let _ = fs::remove_dir(&eski);
    }
    for (a, b) in [
        ("ayarlar.json", "settings.json"),
        ("pano.json", "clipboard.json"),
        ("raf.json", "shelf.json"),
        ("pano-resimler", "clipboard-images"),
        ("sicaklik.txt", "temperature.txt"),
        ("sicaklik.log", "temperature.log"),
        ("guncelleme", "update"),
    ] {
        let (ea, eb) = (yeni.join(a), yeni.join(b));
        if ea.exists() && !eb.exists() {
            let _ = fs::rename(&ea, &eb);
        }
    }
}

static YAZMA_KORUMA: AtomicBool = AtomicBool::new(false);

impl Ayarlar {
    pub fn ac() -> Ayarlar {
        let yol = veri_klasoru().join("settings.json");
        for deneme in 0..4 {
            match fs::read_to_string(&yol) {
                Ok(m) => {
                    return match serde_json::from_str(m.trim_start_matches('\u{feff}')) {
                        Ok(a) => a,
                        Err(e) => {
                            gunluk(&format!("settings.json bozuk, varsayilanlar kullaniliyor: {e}"));
                            // sonraki kayit bozuk dosyanin ustune yazmasin
                            if fs::copy(&yol, yol.with_extension("json.bozuk")).is_err() {
                                gunluk("settings.json bozuk, yedek yazilamadi; uzerine yazilmayacak");
                                YAZMA_KORUMA.store(true, Ordering::Relaxed);
                            }
                            Ayarlar::default()
                        }
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ayarlar::default(),
                Err(e) if deneme == 3 => {
                    gunluk(&format!("settings.json okunamadi, uzerine yazilmayacak: {e}"));
                    YAZMA_KORUMA.store(true, Ordering::Relaxed);
                    return Ayarlar::default();
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
            }
        }
        Ayarlar::default()
    }

    pub fn kaydet(&self) {
        if YAZMA_KORUMA.load(Ordering::Relaxed) {
            gunluk("settings.json yazma korumasi acik, kaydedilmedi");
            return;
        }
        let yol = veri_klasoru().join("settings.json");
        let gecici = veri_klasoru().join("settings.json.yeni");
        if let Ok(m) = serde_json::to_string_pretty(self) {
            if let Err(e) = fs::write(&gecici, m) {
                gunluk(&format!("settings.json yazilamadi ({}): {e}", gecici.display()));
            } else {
                yer_degistir(&gecici, &yol);
            }
        }
    }
}

/// Gecici dosyayi asil dosyanin yerine koy; antivirus anlik kilitlerse birkac kez dener.
pub fn yer_degistir(gecici: &std::path::Path, yol: &std::path::Path) {
    for deneme in 0..4 {
        match fs::rename(gecici, yol) {
            Ok(()) => return,
            Err(e) if deneme == 3 => gunluk(&format!("dosya kaydedilemedi ({}): {e}", yol.display())),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(120)),
        }
    }
}

/// data\nimbo.log'a zamanli bir satir yazar; 256 KB'i gecerse eski yarisini atar.
pub fn gunluk(metin: &str) {
    // birden cok is parcacigi ayni anda yazip kirpmasin
    static KILIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
    let yol = veri_klasoru().join("nimbo.log");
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
#[cfg(not(feature = "deneme"))]
const RUN_AD: &str = "Nimbo";
#[cfg(feature = "deneme")]
const RUN_AD: &str = "Nimbo-deneme";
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

/// Windows acik temada mi (uygulamalar icin)?
pub fn windows_acik_tema() -> bool {
    kayit_dword_oku_yol(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(1)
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

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn pil_adlar_ayar_uyumu() {
        let eski: Ayarlar = serde_json::from_str("{}").unwrap();
        assert!(eski.pil_adlar.is_empty());

        let mut a = Ayarlar::default();
        a.pil_adlar.insert("razer:1".into(), "Kulaklığım".into());
        let json = serde_json::to_string(&a).unwrap();
        let okunan: Ayarlar = serde_json::from_str(&json).unwrap();
        assert_eq!(okunan.pil_adlar.get("razer:1").map(String::as_str), Some("Kulaklığım"));
    }
}

fn bir() -> u8 {
    1
}
