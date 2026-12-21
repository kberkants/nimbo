//! Ekran parlakligi: harici monitorlere kablodan (DDC/CI, VCP 0x10) parlaklik sorar ve ayarlar.
//! Monitorle konusmak yavas (her istek onlarca ms) oldugu icin hepsi ayri bir is parcaciginda yapilir;
//! kaydirici surukleniyorken arada biriken istekler tek istege indirilir.
//! DDC/CI'yi kapatmis ya da desteklemeyen monitorler "desteklemiyor" diye gorunur.

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DestroyPhysicalMonitors,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig, SetVCPFeature,
};
use windows::Win32::Foundation::HANDLE;

const PARLAKLIK: u8 = 0x10;

#[derive(Clone, Debug)]
pub struct Ekran {
    /// "\\.\DISPLAY1"
    pub cihaz: String,
    /// Monitorun adi ("A27 V2"), bulunamazsa bos
    pub ad: String,
    /// 0-100; None: monitor parlaklik ayarina izin vermiyor
    pub seviye: Option<u8>,
}

pub static EKRANLAR: Mutex<Vec<Ekran>> = Mutex::new(Vec::new());

enum Is {
    Tara,
    Ayarla(String, u8),
}

static KANAL: Mutex<Option<Sender<Is>>> = Mutex::new(None);

fn gonder(i: Is) {
    if let Some(k) = crate::battery::kilit(&KANAL).as_ref() {
        let _ = k.send(i);
    }
}

/// Monitorleri bastan bul ve parlakliklarini oku (sekme acilinca).
pub fn tara() {
    gonder(Is::Tara);
}

/// Bir monitorun parlakligini ayarla (0-100).
pub fn ayarla(cihaz: &str, seviye: u8) {
    if let Some(e) = crate::battery::kilit(&EKRANLAR).iter_mut().find(|e| e.cihaz == cihaz) {
        if e.seviye.is_some() {
            e.seviye = Some(seviye.min(100));
        }
    }
    gonder(Is::Ayarla(cihaz.to_string(), seviye.min(100)));
}

pub fn baslat(haber: fn()) {
    let (tx, rx) = mpsc::channel::<Is>();
    match std::thread::Builder::new()
        .name("parlaklik".into())
        .stack_size(256 * 1024)
        .spawn(move || dongu(rx, haber))
    {
        Ok(_) => *crate::battery::kilit(&KANAL) = Some(tx),
        Err(e) => crate::settings::gunluk(&format!("parlaklik baslatilamadi: {e}")),
    }
}

struct Tutamak {
    cihaz: String,
    h: HANDLE,
    en_cok: u32,
    hepsi: Vec<PHYSICAL_MONITOR>,
}

fn dongu(rx: Receiver<Is>, haber: fn()) {
    let mut tutamaklar: Vec<Tutamak> = Vec::new();
    while let Ok(ilk) = rx.recv() {
        // biriken isleri birlestir: bir tarama yeter, her monitor icin son ayar yeter
        let mut tara = false;
        let mut ayarlar: Vec<(String, u8)> = Vec::new();
        let mut ekle = |i: Is| match i {
            Is::Tara => tara = true,
            Is::Ayarla(c, s) => match ayarlar.iter_mut().find(|a| a.0 == c) {
                Some(a) => a.1 = s,
                None => ayarlar.push((c, s)),
            },
        };
        ekle(ilk);
        while let Ok(i) = rx.try_recv() {
            ekle(i);
        }
        if tara || tutamaklar.is_empty() {
            kapat(&mut tutamaklar);
            let mut liste = unsafe { bul(&mut tutamaklar) };
            for (c, s) in &ayarlar {
                if let Some(e) = liste.iter_mut().find(|e| &e.cihaz == c && e.seviye.is_some()) {
                    e.seviye = Some(*s);
                }
            }
            *crate::battery::kilit(&EKRANLAR) = liste;
            haber();
        }
        for (c, s) in ayarlar {
            if let Some(t) = tutamaklar.iter().find(|t| t.cihaz == c) {
                let deger = ((s as u64 * t.en_cok as u64 + 50) / 100) as u32;
                let tamam = unsafe { SetVCPFeature(t.h, PARLAKLIK, deger) } != 0;
                if !tamam {
                    // monitor mesgulse bir kez daha dene
                    std::thread::sleep(Duration::from_millis(40));
                    unsafe {
                        SetVCPFeature(t.h, PARLAKLIK, deger);
                    }
                }
            }
        }
    }
    kapat(&mut tutamaklar);
}

fn kapat(t: &mut Vec<Tutamak>) {
    for x in t.drain(..) {
        unsafe {
            let _ = DestroyPhysicalMonitors(&x.hepsi);
        }
    }
}

unsafe fn bul(tutamaklar: &mut Vec<Tutamak>) -> Vec<Ekran> {
    let adlar = monitor_adlari();
    let mut liste = Vec::new();
    for e in crate::island::ekranlar() {
        let ad = adlar.iter().find(|(c, _)| *c == e.ad).map(|(_, a)| a.clone()).unwrap_or_default();
        let mut seviye = None;
        unsafe {
            let mut n = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(e.hmon, &mut n).is_ok() && n > 0 {
                let mut hepsi = vec![PHYSICAL_MONITOR::default(); n as usize];
                if GetPhysicalMonitorsFromHMONITOR(e.hmon, &mut hepsi).is_ok() {
                    let h = hepsi[0].hPhysicalMonitor;
                    let (mut simdi, mut en_cok) = (0u32, 0u32);
                    let mut oldu = false;
                    for _ in 0..2 {
                        if GetVCPFeatureAndVCPFeatureReply(h, PARLAKLIK, None, &mut simdi, Some(&mut en_cok)) != 0 && en_cok > 0 {
                            oldu = true;
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    if oldu {
                        seviye = Some(((simdi as u64 * 100 + en_cok as u64 / 2) / en_cok as u64).min(100) as u8);
                        tutamaklar.push(Tutamak { cihaz: e.ad.clone(), h, en_cok, hepsi });
                    } else {
                        let _ = DestroyPhysicalMonitors(&hepsi);
                    }
                }
            }
        }
        liste.push(Ekran { cihaz: e.ad, ad, seviye });
    }
    liste
}

/// "\\.\DISPLAY1" -> monitorun kendi adi (EDID'den, Windows'un Ayarlar'da gosterdigi ad)
fn monitor_adlari() -> Vec<(String, String)> {
    let mut sonuc = Vec::new();
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
            return sonuc;
        }
        let mut yollar = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut kipler = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, yollar.as_mut_ptr(), &mut nm, kipler.as_mut_ptr(), None).is_err() {
            return sonuc;
        }
        for y in yollar.iter().take(np as usize) {
            let mut kaynak = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            kaynak.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            kaynak.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            kaynak.header.adapterId = y.sourceInfo.adapterId;
            kaynak.header.id = y.sourceInfo.id;
            let mut hedef = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            hedef.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            hedef.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            hedef.header.adapterId = y.targetInfo.adapterId;
            hedef.header.id = y.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut kaynak.header) != 0 || DisplayConfigGetDeviceInfo(&mut hedef.header) != 0 {
                continue;
            }
            let yazi = |v: &[u16]| String::from_utf16_lossy(&v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())]);
            sonuc.push((yazi(&kaynak.viewGdiDeviceName), yazi(&hedef.monitorFriendlyDeviceName).trim().to_string()));
        }
    }
    sonuc
}
