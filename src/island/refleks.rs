//! 15 sn suruklenebilir cikti cipi (ekran goruntusu ve dosya donusturucu).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_CIP: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 21;
pub const CIP_SURE: Duration = Duration::from_secs(15);

pub static BEKLEYEN_CIP: Mutex<Option<(PathBuf, bool, bool)>> = Mutex::new(None);

/// Dis is parcacigindan (screenshot / convert) adaya 15 sn suruklenebilir cip gonderir.
pub fn cip_gonder(ada_hwnd: isize, yol: PathBuf, gecici: bool) {
    cip_gonder_duzen(ada_hwnd, yol, gecici, false);
}

pub fn cip_gonder_duzen(ada_hwnd: isize, yol: PathBuf, gecici: bool, duzenlenebilir: bool) {
    if ada_hwnd == 0 {
        return;
    }
    if let Ok(mut g) = BEKLEYEN_CIP.lock() {
        if let Some((eski, eski_gecici, _)) = g.as_ref() {
            if *eski_gecici && eski != &yol {
                let _ = std::fs::remove_file(eski);
            }
        }
        *g = Some((yol, gecici, duzenlenebilir));
    }
    unsafe {
        let _ = PostMessageW(Some(HWND(ada_hwnd as *mut _)), WM_CIP, WPARAM(0), LPARAM(0));
    }
}

#[derive(Debug)]
pub struct CipDurum {
    pub yol: PathBuf,
    pub ad: String,
    pub gecici: bool,
    pub duzenlenebilir: bool,
    pub bitis: Instant,
}

impl CipDurum {
    pub fn yeni(yol: PathBuf, gecici: bool) -> Self {
        Self::yeni_duzen(yol, gecici, false)
    }

    pub fn yeni_duzen(yol: PathBuf, gecici: bool, duzenlenebilir: bool) -> Self {
        let ad = yol.file_name().and_then(|n| n.to_str()).unwrap_or("dosya").to_string();
        Self { yol, ad, gecici, duzenlenebilir, bitis: Instant::now() + CIP_SURE }
    }

    pub fn gecerli_mi(&self) -> bool {
        Instant::now() < self.bitis && self.yol.exists()
    }
}

impl Drop for CipDurum {
    fn drop(&mut self) {
        if self.gecici {
            let _ = std::fs::remove_file(&self.yol);
        }
    }
}

/// Gecici PNG yolu uretir (`%TEMP%\nimbo-chip-<ms>.png`).
pub fn gecici_png_yolu(onek: &str) -> PathBuf {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    std::env::temp_dir().join(format!("{onek}-{ms}.png"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cip_durum_ve_gecici_temizlik() {
        let yol = gecici_png_yolu("nimbo-test-cip");
        std::fs::write(&yol, b"png").unwrap();
        {
            let cip = CipDurum::yeni_duzen(yol.clone(), true, true);
            assert!(cip.duzenlenebilir);
            assert!(cip.gecerli_mi());
        }
        assert!(!yol.exists());
    }
}
