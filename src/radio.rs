//! Wi-Fi ve Bluetooth telsizlerini dogrudan okur ve acar/kapatir (WinRT Windows.Devices.Radios).

use std::sync::atomic::{AtomicBool, Ordering};

pub static WIFI_ACIK: AtomicBool = AtomicBool::new(false);
pub static BT_ACIK: AtomicBool = AtomicBool::new(false);

pub fn yenile(haber: fn()) {
    std::thread::Builder::new()
        .name("telsiz".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let _ = oku_ve_guncelle();
            haber();
        })
        .ok();
}

pub fn degistir(bt: bool, haber: fn()) {
    std::thread::Builder::new()
        .name("telsiz-degistir".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            if let Err(e) = degistir_ic(bt) {
                crate::settings::gunluk(&format!("telsiz: {e}"));
            }
            let _ = oku_ve_guncelle();
            haber();
        })
        .ok();
}

fn oku_ve_guncelle() -> Result<(), String> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let liste = Radio::GetRadiosAsync().map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
    let mut wifi = false;
    let mut bt = false;
    for r in &liste {
        let tur = r.Kind().ok();
        let acik = r.State().ok() == Some(RadioState::On);
        if tur == Some(RadioKind::WiFi) && acik {
            wifi = true;
        } else if tur == Some(RadioKind::Bluetooth) && acik {
            bt = true;
        }
    }
    WIFI_ACIK.store(wifi, Ordering::Release);
    BT_ACIK.store(bt, Ordering::Release);
    Ok(())
}

fn degistir_ic(bt: bool) -> Result<(), String> {
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if let Ok(op) = Radio::RequestAccessAsync() {
        if op.join().ok() != Some(RadioAccessStatus::Allowed) {
            return Err("telsiz izni yok".into());
        }
    }
    let hedef = if bt { RadioKind::Bluetooth } else { RadioKind::WiFi };
    let liste = Radio::GetRadiosAsync().map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
    for r in &liste {
        if r.Kind().ok() == Some(hedef) {
            let acik = r.State().ok() == Some(RadioState::On);
            let yeni = if acik { RadioState::Off } else { RadioState::On };
            r.SetStateAsync(yeni).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canli_telsiz_okuma() {
        oku_ve_guncelle().unwrap();
    }
}
