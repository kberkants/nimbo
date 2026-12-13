//! Kamera ve mikrofon kullanim isigi. Windows hangi programin kamerayi ya da mikrofonu kullandigini
//! HKCU\...\CapabilityAccessManager\ConsentStore altina yazar (gorev cubugundaki mikrofon simgesi de buradan
//! gelir): kullanimdaki programda LastUsedTimeStart dolu, LastUsedTimeStop 0'dir.
//! Kayit defteri degisince Windows haber verir (RegNotifyChangeKeyValue); ayrica 10 sn'de bir bakilir.
//! Hicbir cihaza dokunulmaz, sadece okunur.

use crate::battery::kilit;
use std::sync::Mutex;
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegCloseKey,
    RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{HSTRING, PCWSTR, PWSTR};

const KOK: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

#[derive(Clone, Debug, PartialEq)]
pub struct Kullanan {
    /// Kucuk harf anahtar ("discord")
    pub anahtar: String,
    /// Gosterilen ad ("Discord")
    pub ad: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Durum {
    pub kamera: Vec<Kullanan>,
    pub mikrofon: Vec<Kullanan>,
}

pub static DURUM: Mutex<Durum> = Mutex::new(Durum { kamera: Vec::new(), mikrofon: Vec::new() });

/// Mikrofon kullanan bir program varken gercekten konusuluyor mu (ses seviyesi esigi asti)
pub static KONUSUYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Mikrofon isigi ayari acik mi (kapaliyken ses seviyesi olculmez)
pub static MIK_ACIK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static KONUSMA_ISCI: Mutex<Option<std::thread::Thread>> = Mutex::new(None);
/// Sadece deneme derlemesinde: kamera/mikrofon isiklarini canli onizlemek icin (0=normal, 1=kam, 2=mik, 3=ikisi)
#[cfg(feature = "deneme")]
pub static DENEME_MOD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn konusma_uyandir() {
    if let Some(t) = kilit(&KONUSMA_ISCI).as_ref() {
        t.unpark();
    }
}

/// Varsayilan mikrofonun anlik ses seviyesine bakar (sadece okur). Konusma baslayinca/bitince `haber` cagrilir.
fn konusma_izle(haber: fn()) {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    let tutamac = std::thread::Builder::new()
        .name("konusma".into())
        .stack_size(128 * 1024)
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut sayac: Option<IAudioMeterInformation> = None;
            let mut son_ses: Option<Instant> = None;
            let mut son_acik = Instant::now();
            loop {
                #[cfg(feature = "deneme")]
                if DENEME_MOD.load(Ordering::Relaxed) & 2 != 0 {
                    KONUSUYOR.store(true, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
                // program bazli degil: varsayilan mikrofonda ses varsa yanar
                // mikrofonu kullanan program yoksa tamamen uyu; gizlilik ya da ayar acilinca uyanir
                let kullaniliyor = MIK_ACIK.load(Ordering::Relaxed) && !kilit(&DURUM).mikrofon.is_empty();
                if !kullaniliyor {
                    sayac = None;
                    if KONUSUYOR.swap(false, Ordering::Relaxed) {
                        haber();
                    }
                    std::thread::park();
                    continue;
                }
                {
                    // cihaz degisebilir: ara sira yeniden bul
                    if sayac.is_none() || son_acik.elapsed() > Duration::from_secs(30) {
                        son_acik = Instant::now();
                        sayac = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                            .ok()
                            .and_then(|e| e.GetDefaultAudioEndpoint(eCapture, eConsole).ok())
                            .and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok());
                    }
                    match sayac.as_ref().map(|s| s.GetPeakValue()) {
                        Some(Ok(p)) if p > 0.04 => son_ses = Some(Instant::now()),
                        Some(Err(_)) => sayac = None, // cihaz degisti/gecersiz: sonraki turda yeniden bul
                        _ => {}
                    }
                    let aktif = son_ses.is_some_and(|t| t.elapsed() < Duration::from_millis(900));
                    std::thread::sleep(Duration::from_millis(if aktif { 100 } else { 250 }));
                }
                let simdi = kullaniliyor && son_ses.is_some_and(|t| t.elapsed() < Duration::from_millis(900));
                if KONUSUYOR.swap(simdi, Ordering::Relaxed) != simdi {
                    haber();
                }
            }
        })
        .ok();
    if let Some(t) = tutamac {
        *kilit(&KONUSMA_ISCI) = Some(t.thread().clone());
    }
}

pub fn baslat(haber: fn()) {
    konusma_izle(haber);
    std::thread::Builder::new()
        .name("gizlilik".into())
        .stack_size(128 * 1024)
        .spawn(move || unsafe {
            let mut kok = HKEY::default();
            let acik = RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KOK), None, KEY_NOTIFY | KEY_READ, &mut kok).is_ok();
            let olay = CreateEventW(None, false, false, None).ok();
            let mut kurulu = false;
            loop {
                #[cfg(feature = "deneme")]
                if DENEME_MOD.load(std::sync::atomic::Ordering::Relaxed) != 0 {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    continue;
                }
                if acik && !kurulu {
                    if let Some(o) = olay {
                        kurulu = RegNotifyChangeKeyValue(kok, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, Some(o), true).is_ok();
                    }
                }
                let yeni = Durum { kamera: tara("webcam"), mikrofon: tara("microphone") };
                let mikrofon_var = !yeni.mikrofon.is_empty();
                let degisti = {
                    let mut d = kilit(&DURUM);
                    if *d != yeni {
                        *d = yeni;
                        true
                    } else {
                        false
                    }
                };
                if mikrofon_var {
                    konusma_uyandir();
                }
                if degisti {
                    haber();
                }
                match (acik, olay) {
                    (true, Some(o)) => {
                        // degisiklikler arka arkaya gelir: kisa bekleyip toplu bak
                        if WaitForSingleObject(o, 60_000) == WAIT_OBJECT_0 {
                            kurulu = false;
                            std::thread::sleep(std::time::Duration::from_millis(300));
                        }
                    }
                    _ => std::thread::sleep(std::time::Duration::from_secs(5)),
                }
            }
            #[allow(unreachable_code)]
            {
                if let Some(o) = olay {
                    let _ = CloseHandle(o);
                }
            }
        })
        .ok();
}

fn alt_anahtarlar(k: HKEY) -> Vec<String> {
    let mut v = Vec::new();
    let mut i = 0;
    loop {
        let mut ad = [0u16; 512];
        let mut n = ad.len() as u32;
        let r = unsafe { RegEnumKeyExW(k, i, Some(PWSTR(ad.as_mut_ptr())), &mut n, None, None, None, None) };
        if r.is_err() {
            break;
        }
        v.push(String::from_utf16_lossy(&ad[..n as usize]));
        i += 1;
    }
    v
}

fn qword(k: HKEY, ad: &str) -> Option<u64> {
    let mut v: u64 = 0;
    let mut boy = 8u32;
    let ad = HSTRING::from(ad);
    let r = unsafe { RegQueryValueExW(k, PCWSTR(ad.as_ptr()), None, None, Some(&mut v as *mut u64 as *mut u8), Some(&mut boy)) };
    if r.is_ok() { Some(v) } else { None }
}

fn ac(ust: HKEY, yol: &str) -> Option<HKEY> {
    let mut k = HKEY::default();
    unsafe { RegOpenKeyExW(ust, &HSTRING::from(yol), None, KEY_READ, &mut k).is_ok().then_some(k) }
}

fn kullaniliyor(k: HKEY) -> bool {
    qword(k, "LastUsedTimeStop") == Some(0) && qword(k, "LastUsedTimeStart").is_some_and(|s| s > 0)
}

/// "Microsoft.WindowsCamera_8wekyb3d8bbwe" -> "WindowsCamera"; "C:#...#Discord.exe" -> "Discord"
fn ad_bul(anahtar: &str, paketsiz: bool) -> String {
    if paketsiz {
        let dosya = anahtar.rsplit('#').next().unwrap_or(anahtar);
        let exe = dosya.strip_suffix(".exe").or_else(|| dosya.strip_suffix(".EXE")).unwrap_or(dosya);
        crate::audio::guzel_ad(exe)
    } else {
        let p = anahtar.split('_').next().unwrap_or(anahtar);
        p.rsplit('.').next().unwrap_or(p).to_string()
    }
}

/// "webcam" ya da "microphone" icin su an kullanan programlar.
fn tara(tur: &str) -> Vec<Kullanan> {
    let mut v: Vec<Kullanan> = Vec::new();
    let Some(k) = ac(HKEY_CURRENT_USER, &format!(r"{KOK}\{tur}")) else { return v };
    let mut ekle = |ad: String| {
        let anahtar = ad.to_lowercase();
        if !v.iter().any(|x| x.anahtar == anahtar) {
            v.push(Kullanan { anahtar, ad });
        }
    };
    for alt in alt_anahtarlar(k) {
        if alt == "NonPackaged" {
            if let Some(np) = ac(k, "NonPackaged") {
                for a in alt_anahtarlar(np) {
                    if let Some(x) = ac(np, &a) {
                        if kullaniliyor(x) {
                            ekle(ad_bul(&a, true));
                        }
                        unsafe {
                            let _ = RegCloseKey(x);
                        }
                    }
                }
                unsafe {
                    let _ = RegCloseKey(np);
                }
            }
            continue;
        }
        if let Some(x) = ac(k, &alt) {
            if kullaniliyor(x) {
                ekle(ad_bul(&alt, false));
            }
            unsafe {
                let _ = RegCloseKey(x);
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(k);
    }
    v
}

#[cfg(test)]
mod testler {
    #[test]
    fn adlar() {
        assert_eq!(super::ad_bul("C:#Users#x#AppData#Local#Discord#app-1.0.9#Discord.exe", true), "Discord");
        assert_eq!(super::ad_bul("Microsoft.WindowsCamera_8wekyb3d8bbwe", false), "WindowsCamera");
    }
}
