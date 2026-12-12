//! Hava durumu: Open-Meteo (api.open-meteo.com; ucretsiz, uyelik ve anahtar istemez). Sadece secilen yerin
//! enlem/boylami gonderilir. 15 dakikada bir, ya da yer degisince yenilenir.
//! Sehir arama: Open-Meteo'nun ucretsiz yer arama servisi (geocoding-api.open-meteo.com); sadece yazilan
//! arama metni ve dil kodu gonderilir.

use crate::settings::gunluk;
use crate::battery::kilit;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR, w};

const SUNUCU: &str = "api.open-meteo.com";

/// Basit HTTPS GET (WinHTTP). Windows'un WinRT HttpClient'i test edilen cihazlarda sertifika iptal
/// kontrolunde 0x80072F8F hatasi verdi; WinHTTP varsayilan olarak bu kontrolu yapmaz.
pub fn https_al(sunucu: &str, yol: &str) -> Result<String, String> {
    unsafe {
        let oturum = WinHttpOpen(w!("Nimbo/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if oturum.is_null() {
            return Err("WinHttpOpen".into());
        }
        let _ = WinHttpSetTimeouts(oturum, 10_000, 10_000, 10_000, 15_000);
        let kapat = |h: *mut core::ffi::c_void| {
            if !h.is_null() {
                let _ = WinHttpCloseHandle(h);
            }
        };
        let baglanti = WinHttpConnect(oturum, &HSTRING::from(sunucu), INTERNET_DEFAULT_HTTPS_PORT, 0);
        let istek = if baglanti.is_null() {
            std::ptr::null_mut()
        } else {
            WinHttpOpenRequest(baglanti, w!("GET"), &HSTRING::from(yol), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE)
        };
        let sonuc = (|| -> Result<String, String> {
            if istek.is_null() {
                return Err("baglanti kurulamadi".into());
            }
            WinHttpSendRequest(istek, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
            WinHttpReceiveResponse(istek, std::ptr::null_mut()).map_err(|e| e.to_string())?;
            durum_200(istek)?;
            let mut veri = Vec::new();
            let mut parca = [0u8; 8192];
            loop {
                let mut okunan = 0u32;
                WinHttpReadData(istek, parca.as_mut_ptr() as *mut _, parca.len() as u32, &mut okunan)
                    .map_err(|e| e.to_string())?;
                if okunan == 0 {
                    break;
                }
                veri.extend_from_slice(&parca[..okunan as usize]);
                if veri.len() > 1 << 20 {
                    return Err("cevap cok buyuk".into());
                }
            }
            String::from_utf8(veri).map_err(|e| e.to_string())
        })();
        kapat(istek);
        kapat(baglanti);
        kapat(oturum);
        sonuc
    }
}

/// Cevabin HTTP durum kodu 200 degilse hata (404/403 sayfasi dosya diye islenmesin).
unsafe fn durum_200(istek: *mut core::ffi::c_void) -> Result<(), String> {
    use windows::Win32::Networking::WinHttp::{WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpQueryHeaders};
    let mut kod = 0u32;
    let mut boy = 4u32;
    unsafe {
        WinHttpQueryHeaders(
            istek,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut kod as *mut u32 as *mut _),
            &mut boy,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.to_string())?;
    }
    if kod == 200 { Ok(()) } else { Err(format!("sunucu {kod} dondurdu")) }
}

pub fn https_indir(sunucu: &str, yol: &str) -> Result<Vec<u8>, String> {
    unsafe {
        let oturum = WinHttpOpen(w!("Nimbo/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if oturum.is_null() {
            return Err("WinHttpOpen".into());
        }
        let _ = WinHttpSetTimeouts(oturum, 10_000, 10_000, 30_000, 60_000);
        let kapat = |h: *mut core::ffi::c_void| {
            if !h.is_null() {
                let _ = WinHttpCloseHandle(h);
            }
        };
        let baglanti = WinHttpConnect(oturum, &HSTRING::from(sunucu), INTERNET_DEFAULT_HTTPS_PORT, 0);
        let istek = if baglanti.is_null() {
            std::ptr::null_mut()
        } else {
            WinHttpOpenRequest(baglanti, w!("GET"), &HSTRING::from(yol), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE)
        };
        let sonuc = (|| -> Result<Vec<u8>, String> {
            if istek.is_null() {
                return Err("baglanti kurulamadi".into());
            }
            WinHttpSendRequest(istek, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
            WinHttpReceiveResponse(istek, std::ptr::null_mut()).map_err(|e| e.to_string())?;
            durum_200(istek)?;
            let mut veri = Vec::new();
            let mut parca = [0u8; 8192];
            loop {
                let mut okunan = 0u32;
                WinHttpReadData(istek, parca.as_mut_ptr() as *mut _, parca.len() as u32, &mut okunan)
                    .map_err(|e| e.to_string())?;
                if okunan == 0 {
                    break;
                }
                veri.extend_from_slice(&parca[..okunan as usize]);
                if veri.len() > 64 << 20 {
                    return Err("cevap cok buyuk".into());
                }
            }
            Ok(veri)
        })();
        kapat(istek);
        kapat(baglanti);
        kapat(oturum);
        sonuc
    }
}

/// (ad, enlem, boylam)
const SEHIRLER: &[(&str, f32, f32)] = &[
    ("Adana", 37.00, 35.32),
    ("Ankara", 39.93, 32.86),
    ("Antalya", 36.90, 30.70),
    ("Aydın", 37.85, 27.85),
    ("Balıkesir", 39.65, 27.88),
    ("Bolu", 40.74, 31.61),
    ("Bursa", 40.19, 29.06),
    ("Çanakkale", 40.15, 26.41),
    ("Denizli", 37.78, 29.09),
    ("Diyarbakır", 37.91, 40.24),
    ("Edirne", 41.68, 26.56),
    ("Erzurum", 39.90, 41.27),
    ("Eskişehir", 39.78, 30.52),
    ("Gaziantep", 37.07, 37.38),
    ("Hatay", 36.20, 36.16),
    ("İstanbul", 41.01, 28.98),
    ("Isparta", 37.76, 30.55),
    ("İzmir", 38.42, 27.14),
    ("Kayseri", 38.73, 35.48),
    ("Kocaeli", 40.77, 29.94),
    ("Konya", 37.87, 32.48),
    ("Malatya", 38.35, 38.31),
    ("Manisa", 38.61, 27.43),
    ("Mersin", 36.80, 34.63),
    ("Muğla", 37.21, 28.36),
    ("Sakarya", 40.78, 30.40),
    ("Samsun", 41.29, 36.33),
    ("Şanlıurfa", 37.16, 38.80),
    ("Tekirdağ", 40.98, 27.51),
    ("Trabzon", 41.00, 39.72),
    ("Van", 38.50, 43.38),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gok {
    Gunes,
    Ay,
    Parcali,
    Bulut,
    Sis,
    Yagmur,
    Kar,
    Firtina,
}

pub fn gok(kod: u32, gunduz: bool) -> Gok {
    match kod {
        0 | 1 => {
            if gunduz {
                Gok::Gunes
            } else {
                Gok::Ay
            }
        }
        2 => Gok::Parcali,
        3 => Gok::Bulut,
        45 | 48 => Gok::Sis,
        51..=67 | 80..=82 => Gok::Yagmur,
        71..=77 | 85 | 86 => Gok::Kar,
        95..=99 => Gok::Firtina,
        _ => Gok::Bulut,
    }
}

pub fn gok_yazi(kod: u32) -> &'static str {
    crate::i18n::m(match kod {
        0 => "Açık",
        1 => "Çoğunlukla açık",
        2 => "Parçalı bulutlu",
        3 => "Kapalı#hava",
        45 | 48 => "Sisli",
        51..=57 => "Çisenti",
        61..=67 => "Yağmurlu",
        71..=77 => "Karlı",
        80..=82 => "Sağanak",
        85 | 86 => "Kar sağanağı",
        95..=99 => "Gök gürültülü",
        _ => "",
    })
}

#[derive(Clone, Debug)]
pub struct Saatlik {
    pub saat: u32,
    pub sicaklik: f32,
    pub kod: u32,
    pub gunduz: bool,
}

#[derive(Clone, Debug)]
pub struct Gunluk {
    /// 0 = Pazar
    pub haftagunu: u32,
    pub en_yuksek: f32,
    pub en_dusuk: f32,
    pub kod: u32,
}

#[derive(Clone, Debug)]
pub struct Hava {
    pub sehir: String,
    pub sicaklik: f32,
    pub hissedilen: f32,
    pub nem: f32,
    pub ruzgar: f32,
    pub kod: u32,
    pub gunduz: bool,
    pub saatlik: Vec<Saatlik>,
    pub gunluk: Vec<Gunluk>,
}

/// Secilen yer: ad (ekranda gorunen), enlem, boylam.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Konum {
    pub ad: String,
    pub enlem: f64,
    pub boylam: f64,
}

/// Aramada bulunan yer: konum ve yaninda gosterilen bolge/ulke ("Bavyera, Almanya").
#[derive(Clone, Debug)]
pub struct Bulunan {
    pub konum: Konum,
    pub ek: String,
}

pub static HAVA: Mutex<Option<Hava>> = Mutex::new(None);
static KANAL: Mutex<Option<Sender<Option<Konum>>>> = Mutex::new(None);
static HABER: Mutex<Option<fn()>> = Mutex::new(None);
/// Son arama: (arama metni, sonuclar). Sonuc gec gelirse ve metin degismisse atilir.
pub static ARAMA: Mutex<(String, Vec<Bulunan>)> = Mutex::new((String::new(), Vec::new()));

/// Eski surumlerin sabit listesindeki sehir adini konuma cevirir (ayar tasima).
pub fn eski_sehir(ad: &str) -> Option<Konum> {
    SEHIRLER.iter().find(|s| s.0 == ad).map(|s| Konum { ad: s.0.to_string(), enlem: s.1 as f64, boylam: s.2 as f64 })
}

/// Yer ara (arka planda). Sonuc ARAMA'ya yazilir ve pencereye haber verilir.
pub fn ara(sorgu: &str, dil: &str) {
    let sorgu = sorgu.trim().to_string();
    {
        let mut a = kilit(&ARAMA);
        a.0 = sorgu.clone();
        if sorgu.chars().count() < 2 {
            a.1.clear();
            return;
        }
    }
    // Tek kalici arama is parcacigi: yazilan her harf icin yeni is parcacigi acilmaz
    static KANAL: std::sync::OnceLock<std::sync::mpsc::Sender<(String, String)>> = std::sync::OnceLock::new();
    let tx = KANAL.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(String, String)>();
        std::thread::Builder::new()
            .name("sehir-ara".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                while let Ok(mut istek) = rx.recv() {
                    // hizli yazarken her harfe istek gitmesin: 300 ms sessizlik bekle, son metni al
                    while let Ok(yeni) = rx.recv_timeout(Duration::from_millis(300)) {
                        istek = yeni;
                    }
                    sehir_ara_yap(istek.0, istek.1);
                }
            })
            .ok();
        tx
    });
    let _ = tx.send((sorgu, dil.to_string()));
}

fn sehir_ara_yap(sorgu: String, dil: String) {
        if kilit(&ARAMA).0 != sorgu {
            return;
        }
        let kodlu: String = sorgu
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
        let yol = format!("/v1/search?name={kodlu}&count=6&language={dil}&format=json");
        let sonuc = match https_al("geocoding-api.open-meteo.com", &yol) {
            Ok(m) => serde_json::from_str::<serde_json::Value>(&m).ok().and_then(|j| {
                j["results"].as_array().map(|l| {
                    l.iter()
                        .filter_map(|r| {
                            let ad = r["name"].as_str()?.to_string();
                            let ek = [r["admin1"].as_str(), r["country"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(", ");
                            Some(Bulunan { konum: Konum { ad, enlem: r["latitude"].as_f64()?, boylam: r["longitude"].as_f64()? }, ek })
                        })
                        .collect::<Vec<_>>()
                })
            }),
            Err(e) => {
                gunluk(&format!("sehir aranamadi: {e}"));
                None
            }
        };
        let mut a = kilit(&ARAMA);
        if a.0 == sorgu {
            a.1 = sonuc.unwrap_or_default();
            drop(a);
            if let Some(h) = *kilit(&HABER) {
                h();
            }
        }
}

/// Yeri degistir (None: kapat) ve hemen yenile.
/// "Konumumu bul" sonucu: bulunan yer ya da hata yazisi. Pencere alip siler.
pub static KONUM_SONUC: Mutex<Option<Result<Konum, String>>> = Mutex::new(None);

/// Windows konum servisinden yeri bul (arka planda), sonra yerin adini bul.
/// Ad icin enlem/boylam BigDataCloud'un ucretsiz, anahtarsiz servisine gonderilir.
pub fn konum_bul(dil: &str) {
    let dil = dil.to_string();
    std::thread::spawn(move || {
        let sonuc = (|| -> Result<Konum, String> {
            use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
            let izin = Geolocator::RequestAccessAsync().and_then(|a| a.join()).map_err(|e| e.to_string())?;
            if izin != GeolocationAccessStatus::Allowed {
                return Err("izin".into());
            }
            let g = Geolocator::new().map_err(|e| e.to_string())?;
            let p = g.GetGeopositionAsync().and_then(|a| a.join()).map_err(|e| e.to_string())?;
            let c = p.Coordinate().and_then(|c| c.Point()).and_then(|n| n.Position()).map_err(|e| e.to_string())?;
            let (enlem, boylam) = ((c.Latitude * 1000.0).round() / 1000.0, (c.Longitude * 1000.0).round() / 1000.0);
            let yol = format!("/data/reverse-geocode-client?latitude={enlem}&longitude={boylam}&localityLanguage={dil}");
            let ad = https_al("api.bigdatacloud.net", &yol)
                .ok()
                .and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok())
                .and_then(|j| {
                    [&j["city"], &j["locality"], &j["principalSubdivision"]]
                        .into_iter()
                        .filter_map(|v| v.as_str())
                        .find(|s| !s.is_empty())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| crate::i18n::m("Konumum").to_string());
            Ok(Konum { ad, enlem, boylam })
        })();
        if let Err(e) = &sonuc {
            gunluk(&format!("konum bulunamadi: {e}"));
        }
        *kilit(&KONUM_SONUC) = Some(sonuc);
        if let Some(h) = *kilit(&HABER) {
            h();
        }
    });
}

pub fn sehir_sec(sehir: Option<Konum>) {
    if let Some(t) = kilit(&KANAL).as_ref() {
        let _ = t.send(sehir);
    }
}

pub fn baslat(ilk_sehir: Option<Konum>, haber: fn()) {
    let (tx, rx) = mpsc::channel::<Option<Konum>>();
    *kilit(&KANAL) = Some(tx);
    *kilit(&HABER) = Some(haber);
    std::thread::Builder::new()
        .name("hava".into())
        .stack_size(512 * 1024)
        .spawn(move || {
            let mut sehir = ilk_sehir;
            let mut hatali = 0u32;
            loop {
                if let Some(k) = sehir.as_ref() {
                    match getir(k) {
                        Ok(h) => {
                            *kilit(&HAVA) = Some(h);
                            hatali = 0;
                            haber();
                        }
                        Err(e) => {
                            hatali += 1;
                            gunluk(&format!("hava alinamadi ({}): {e}", k.ad));
                        }
                    }
                } else if kilit(&HAVA).take().is_some() {
                    haber();
                }
                // basarisizsa 2 dk sonra tekrar dene, yoksa 15 dk bekle
                let bekle = if hatali > 0 && hatali < 5 { 120 } else { 900 };
                match rx.recv_timeout(Duration::from_secs(bekle)) {
                    Ok(yeni) => {
                        sehir = yeni;
                        if sehir.is_none() {
                            *kilit(&HAVA) = None;
                            haber();
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .ok();
}

fn getir(k: &Konum) -> Result<Hava, String> {
    let (enlem, boylam) = (k.enlem, k.boylam);
    let yol = format!(
        "/v1/forecast?latitude={enlem}&longitude={boylam}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day\
         &hourly=temperature_2m,weather_code,is_day&forecast_hours=24\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=7&timezone=auto"
    );
    let metin = https_al(SUNUCU, &yol)?;
    let j: serde_json::Value = serde_json::from_str(&metin).map_err(|e| e.to_string())?;
    let c = &j["current"];
    // hata cevabi (hiz siniri vb.) ya da eksik veri: sahte 0 derece gostermek yerine hata say
    if !c["temperature_2m"].is_number() {
        return Err(j["reason"].as_str().unwrap_or("hava verisi eksik").to_string());
    }
    let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
    let mut saatlik = Vec::new();
    let h = &j["hourly"];
    if let (Some(t), Some(s), Some(k), Some(g)) =
        (h["time"].as_array(), h["temperature_2m"].as_array(), h["weather_code"].as_array(), h["is_day"].as_array())
    {
        for i in 0..t.len().min(s.len()).min(k.len()).min(g.len()) {
            // "2026-12-11T18:00"
            let saat = t[i].as_str().and_then(|x| x.get(11..13)).and_then(|x| x.parse().ok()).unwrap_or(0);
            saatlik.push(Saatlik {
                saat,
                sicaklik: f(&s[i]),
                kod: k[i].as_u64().unwrap_or(3) as u32,
                gunduz: g[i].as_u64() == Some(1),
            });
        }
    }
    let mut gunluk = Vec::new();
    let d = &j["daily"];
    if let (Some(t), Some(y), Some(a), Some(k)) =
        (d["time"].as_array(), d["temperature_2m_max"].as_array(), d["temperature_2m_min"].as_array(), d["weather_code"].as_array())
    {
        for i in 0..t.len().min(y.len()).min(a.len()).min(k.len()) {
            // "2026-12-12"
            let Some(haftagunu) = t[i].as_str().and_then(hafta_gunu) else { continue };
            gunluk.push(Gunluk { haftagunu, en_yuksek: f(&y[i]), en_dusuk: f(&a[i]), kod: k[i].as_u64().unwrap_or(3) as u32 });
        }
    }
    Ok(Hava {
        sehir: k.ad.clone(),
        sicaklik: f(&c["temperature_2m"]),
        hissedilen: f(&c["apparent_temperature"]),
        nem: f(&c["relative_humidity_2m"]),
        ruzgar: f(&c["wind_speed_10m"]),
        kod: c["weather_code"].as_u64().unwrap_or(3) as u32,
        gunduz: c["is_day"].as_u64() != Some(0),
        saatlik,
        gunluk,
    })
}

/// "YYYY-MM-DD" -> haftanin gunu (0 = Pazar), Sakamoto yontemi.
fn hafta_gunu(t: &str) -> Option<u32> {
    let y: i32 = t.get(0..4)?.parse().ok()?;
    let m: usize = t.get(5..7)?.parse().ok()?;
    let d: i32 = t.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) {
        return None;
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    Some(((y + y / 4 - y / 100 + y / 400 + T[m - 1] + d).rem_euclid(7)) as u32)
}

#[cfg(test)]
mod testler {
    #[test]
    fn hafta_gunu() {
        assert_eq!(super::hafta_gunu("2026-12-12"), Some(6)); // Cumartesi
        assert_eq!(super::hafta_gunu("2024-02-29"), Some(4)); // Persembe
    }
}
