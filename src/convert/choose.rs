//! Windows dosya secme penceresi (arka planda STA is parcaciginda calisir).

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, PCWSTR, Result};

use super::endings;
use crate::i18n::m;
use crate::settings::gunluk;

fn pattern() -> String {
    endings().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")
}

fn pick() -> Result<Vec<String>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
        let baslik = HSTRING::from(m("Dönüştürülecek dosyalar"));
        dialog.SetTitle(&baslik)?;
        let pattern = HSTRING::from(pattern());
        let ad = HSTRING::from(m("Dönüştürülebilir dosyalar"));
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(ad.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }])?;
        dialog.Show(None)?;
        let items = dialog.GetResults()?;
        let path = |i| -> Result<String> {
            let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            Ok(s)
        };
        (0..items.GetCount()?).map(path).collect()
    }
}

pub fn choose(haber: fn()) {
    static UP: AtomicBool = AtomicBool::new(false);
    if UP.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("dosya-sec".into()).spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if let Ok(files) = pick() {
            super::secilen_ekle(files);
            haber();
        }
        UP.store(false, Ordering::Relaxed);
    });
    if let Err(e) = spawned {
        UP.store(false, Ordering::Relaxed);
        gunluk(&format!("dosya secme penceresi acilamadi: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::kind_of;
    use super::*;

    #[test]
    fn dosya_penceresi_donusturulebilir_uzantilari_listeler() {
        let p = pattern();
        assert!(p.starts_with("*.png;") && p.contains(";*.mp3;") && p.ends_with("*.pdf"));
        assert!(p.split(';').all(|e| kind_of(&e.replace('*', "a")).is_some()));
    }
}
