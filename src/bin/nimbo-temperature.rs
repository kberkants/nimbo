// Nimbo sicaklik yardimcisi: AMD Ryzen (Tctl) ya da Intel (paket sicakligi) islemcinin sicakligini PawnIO surucusuyla okur ve
// kendi (yonetici-korumali) klasorundeki temperature.txt dosyasina yazar; Nimbo orayi okur. Nimbo'nun kendisi yonetici izni olmadan
// calisir; bu kucuk yardimci ise Gorev Zamanlayici'dan "en yuksek yetkiyle" baslatilir.
//
// Okuma yontemi LibreHardwareMonitor'dan (MPL-2.0): AMDFamily17 modulunun "ioctl_read_smn"
// islevi, SMN adresi 0x00059800 (THM_TCON_CUR_TMP). Modul: namazso/PawnIO.Modules (LGPL-2.1+),
// modules\AMDFamily17.bin olarak programin icine gomulur.
// Intel: IntelMSR modulunun "ioctl_read_msr" islevi; sicaklik = TjMax (MSR 0x1A2, bit 16-23) -
// dijital okuma (MSR 0x1B1 paket, yoksa 0x19C cekirdek, bit 16-22). Modul: modules\IntelMSR.bin.
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0, WAIT_ABANDONED};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Threading::{
    CreateMutexW, OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
};
use windows::core::w;

static MODUL_AMD: &[u8] = include_bytes!("../../modules/AMDFamily17.bin");
static MODUL_INTEL: &[u8] = include_bytes!("../../modules/IntelMSR.bin");

const IOCTL_YUKLE: u32 = 0xA1B2_2084;
const IOCTL_CALISTIR: u32 = 0xA1B2_2104;
const SMN_SICAKLIK: u64 = 0x0005_9800;
const MSR_SICAKLIK_HEDEFI: u64 = 0x1A2;
const MSR_PAKET_DURUMU: u64 = 0x1B1;
const MSR_CEKIRDEK_DURUMU: u64 = 0x19C;

/// Islemci ureticisi Intel mi? (CPUID yaprak 0: "GenuineIntel")
fn intel_mi() -> bool {
    let r = std::arch::x86_64::__cpuid(0);
    let mut ad = [0u8; 12];
    ad[0..4].copy_from_slice(&r.ebx.to_le_bytes());
    ad[4..8].copy_from_slice(&r.edx.to_le_bytes());
    ad[8..12].copy_from_slice(&r.ecx.to_le_bytes());
    &ad == b"GenuineIntel"
}

fn veri_klasoru() -> PathBuf {
    // Yetkili program kendi (yonetici-korumali) klasorune yazar; normal programlarin yazabildigi bir klasore yetkiyle yazmaz.
    // Nimbo bu dosyayi okur (Program Files klasoru herkes tarafindan okunabilir).
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Yol (ya da kendisi) bir sembolik baglanti / kavsak mi? Yetkili kopya veri klasorune yazar; normal bir program klasoru
/// ya da dosyayi baska bir yere yonlendirirse yetkili yazma yanlis dosyaya gitmesin.
fn yonlendirme(yol: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE: u32 = 0x400;
    std::fs::symlink_metadata(yol).map(|m| m.file_attributes() & REPARSE != 0).unwrap_or(false)
}

/// Veri klasoru ve hedef dosya guvenli mi (yonlendirme yok)?
fn guvenli(dosya: &std::path::Path) -> bool {
    dosya.parent().is_some_and(|k| !yonlendirme(k)) && !yonlendirme(dosya)
}

fn gunluk(metin: &str) {
    use std::io::Write;
    let yol = veri_klasoru().join("temperature.log");
    if !guvenli(&yol) {
        return;
    }
    if let Ok(m) = std::fs::metadata(&yol) {
        if m.len() > 64 * 1024 {
            if let Ok(icerik) = std::fs::read_to_string(&yol) {
                let mut yari = icerik.len() / 2;
                while !icerik.is_char_boundary(yari) {
                    yari += 1;
                }
                let kalan = icerik[yari..].find('\n').map(|i| &icerik[yari + i + 1..]).unwrap_or(&icerik[yari..]);
                let _ = std::fs::write(&yol, kalan);
            }
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&yol) {
        let _ = writeln!(f, "{metin}");
    }
}

/// Ada calisiyor mu? (tek kopya kilidi acik mi)
fn ada_calisiyor() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\AdaTekKopya")) } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            true
        }
        Err(_) => false,
    }
}

struct Pawn {
    h: HANDLE,
    pci: Option<HANDLE>,
    intel: bool,
}

impl Pawn {
    fn ac() -> windows::core::Result<Pawn> {
        let intel = intel_mi();
        let modul = if intel { MODUL_INTEL } else { MODUL_AMD };
        unsafe {
            let h = CreateFileW(
                w!("\\\\?\\GLOBALROOT\\Device\\PawnIO"),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )?;
            let mut donen = 0u32;
            if let Err(e) = DeviceIoControl(h, IOCTL_YUKLE, Some(modul.as_ptr() as *const _), modul.len() as u32, None, 0, Some(&mut donen), None) {
                let _ = CloseHandle(h);
                return Err(e);
            }
            // Diger izleme programlariyla PCI erisimini paylasmak icin ortak kilit
            let pci = CreateMutexW(None, false, w!("Global\\Access_PCI")).ok();
            Ok(Pawn { h, pci, intel })
        }
    }

    fn smn_oku(&self, adres: u64) -> Option<u32> {
        self.oku("ioctl_read_smn", adres).map(|v| v as u32)
    }

    fn msr_oku(&self, msr: u64) -> Option<u64> {
        self.oku("ioctl_read_msr", msr)
    }

    fn oku(&self, islev: &str, adres: u64) -> Option<u64> {
        let mut giris = [0u8; 40];
        let ad = islev.as_bytes();
        giris[..ad.len()].copy_from_slice(ad);
        giris[32..40].copy_from_slice(&adres.to_le_bytes());
        let mut cikis = [0u64; 1];
        let mut donen = 0u32;
        unsafe {
            let kilitli = match self.pci {
                Some(m) => {
                    let w = WaitForSingleObject(m, 50);
                    if w != WAIT_OBJECT_0 && w != WAIT_ABANDONED {
                        return None;
                    }
                    true
                }
                None => false,
            };
            let sonuc = DeviceIoControl(
                self.h,
                IOCTL_CALISTIR,
                Some(giris.as_ptr() as *const _),
                giris.len() as u32,
                Some(cikis.as_mut_ptr() as *mut _),
                8,
                Some(&mut donen),
                None,
            );
            if kilitli {
                if let Some(m) = self.pci {
                    let _ = ReleaseMutex(m);
                }
            }
            sonuc.ok()?;
        }
        Some(cikis[0])
    }

    /// Intel: TjMax - dijital okuma (paket; olmazsa cekirdek).
    fn intel_sicaklik(&self) -> Option<f32> {
        let mut tjmax = self
            .msr_oku(MSR_SICAKLIK_HEDEFI)
            .map(|v| ((v >> 16) & 0xFF) as f32)
            .unwrap_or(100.0);
        if tjmax < 60.0 || tjmax > 130.0 {
            tjmax = 100.0;
        }
        for msr in [MSR_PAKET_DURUMU, MSR_CEKIRDEK_DURUMU] {
            if let Some(d) = self.msr_oku(msr) {
                if d & (1 << 31) != 0 {
                    let t = tjmax - ((d >> 16) & 0x7F) as f32;
                    if (-20.0..150.0).contains(&t) {
                        return Some(t);
                    }
                }
            }
        }
        None
    }

    /// Tctl (derece). Aralik secimi bitleri kuruluysa 49 derece kaydirilir (Linux k10temp ile ayni).
    fn sicaklik(&self) -> Option<f32> {
        if self.intel {
            return self.intel_sicaklik();
        }
        let ham = self.smn_oku(SMN_SICAKLIK)?;
        let kaydir = ham & 0x80000 != 0 || ham & 0x30000 == 0x30000;
        let mut t = (ham >> 21) as f32 * 0.125;
        if kaydir {
            t -= 49.0;
        }
        if (-20.0..150.0).contains(&t) { Some(t) } else { None }
    }
}

fn yaz(t: f32) {
    let k = veri_klasoru();
    let gecici = k.join("temperature.txt.yeni");
    if !guvenli(&gecici) || !guvenli(&k.join("temperature.txt")) {
        return;
    }
    if std::fs::write(&gecici, format!("{t:.1}")).is_ok() {
        let _ = std::fs::rename(&gecici, k.join("temperature.txt"));
    }
}

fn main() {
    // tek kopya
    let _kilit = unsafe { CreateMutexW(None, true, w!("Local\\AdaSicaklikTek")) };
    if unsafe { windows::Win32::Foundation::GetLastError() } == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
        return;
    }
    let mut ac_hata = 0u32;
    let mut bos = 0u32;
    let pawn = loop {
        match Pawn::ac() {
            Ok(p) => break p,
            Err(e) => {
                if ac_hata == 0 || ac_hata % 10 == 0 {
                    gunluk(&format!("PawnIO acilamadi: {e}"));
                }
                ac_hata = ac_hata.saturating_add(1);
                if !ada_calisiyor() {
                    bos += 1;
                    if bos > 120 {
                        return;
                    }
                } else {
                    bos = 0;
                }
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    };
    gunluk(&format!("PawnIO acildi, islemci: {}", if pawn.intel { "Intel" } else { "AMD" }));
    bos = 0;
    let mut ilk = true;
    loop {
        if ada_calisiyor() {
            bos = 0;
            match pawn.sicaklik() {
                Some(t) => {
                    if ilk {
                        gunluk(&format!("ilk okuma: {t:.1}"));
                        ilk = false;
                    }
                    yaz(t);
                }
                None => {
                    if ilk {
                        gunluk("sicaklik okunamadi (destek yok ya da modul reddetti)");
                        ilk = false;
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        } else {
            // Ada kapaliysa okumaya gerek yok; uzun sure kapali kalirsa cik (oturum acilinca yine baslar)
            bos += 1;
            if bos > 720 {
                return;
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}
