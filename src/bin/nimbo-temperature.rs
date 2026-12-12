// Nimbo sicaklik yardimcisi: AMD Ryzen islemcinin sicakligini (Tctl) PawnIO surucusuyla okur ve
// nimbo.exe'nin yanindaki data\temperature.txt dosyasina yazar. Nimbo'nun kendisi yonetici izni olmadan
// calisir; bu kucuk yardimci ise Gorev Zamanlayici'dan "en yuksek yetkiyle" baslatilir.
//
// Okuma yontemi LibreHardwareMonitor'dan (MPL-2.0): AMDFamily17 modulunun "ioctl_read_smn"
// islevi, SMN adresi 0x00059800 (THM_TCON_CUR_TMP). Modul: namazso/PawnIO.Modules (LGPL-2.1+),
// moduller\AMDFamily17.bin olarak programin icine gomulur.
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

static MODUL: &[u8] = include_bytes!("../../modules/AMDFamily17.bin");

const IOCTL_YUKLE: u32 = 0xA1B2_2084;
const IOCTL_CALISTIR: u32 = 0xA1B2_2104;
const SMN_SICAKLIK: u64 = 0x0005_9800;

fn veri_klasoru() -> PathBuf {
    // Yetkili kopya korumali klasorden calisir; veriyi Nimbo'nun veri klasorune (ilk arguman) yazar.
    if let Some(a) = std::env::args_os().nth(1) {
        return PathBuf::from(a);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("data")))
        .unwrap_or_else(|| PathBuf::from("data"))
}

fn gunluk(metin: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(veri_klasoru().join("temperature.log")) {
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
}

impl Pawn {
    fn ac() -> windows::core::Result<Pawn> {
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
            DeviceIoControl(h, IOCTL_YUKLE, Some(MODUL.as_ptr() as *const _), MODUL.len() as u32, None, 0, Some(&mut donen), None)?;
            // Diger izleme programlariyla PCI erisimini paylasmak icin ortak kilit
            let pci = CreateMutexW(None, false, w!("Global\\Access_PCI")).ok();
            Ok(Pawn { h, pci })
        }
    }

    fn smn_oku(&self, adres: u64) -> Option<u32> {
        let mut giris = [0u8; 40];
        let ad = b"ioctl_read_smn";
        giris[..ad.len()].copy_from_slice(ad);
        giris[32..40].copy_from_slice(&adres.to_le_bytes());
        let mut cikis = [0u64; 1];
        let mut donen = 0u32;
        unsafe {
            let kilitli = match self.pci {
                Some(m) => {
                    let w = WaitForSingleObject(m, 50);
                    w == WAIT_OBJECT_0 || w == WAIT_ABANDONED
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
        Some(cikis[0] as u32)
    }

    /// Tctl (derece). Aralik secimi bitleri kuruluysa 49 derece kaydirilir (Linux k10temp ile ayni).
    fn sicaklik(&self) -> Option<f32> {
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
    let pawn = loop {
        match Pawn::ac() {
            Ok(p) => break p,
            Err(e) => {
                gunluk(&format!("PawnIO acilamadi: {e}"));
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    };
    let mut bos = 0u32;
    loop {
        if ada_calisiyor() {
            bos = 0;
            if let Some(t) = pawn.sicaklik() {
                yaz(t);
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
