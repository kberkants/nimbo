//! Wi-Fi ve Bluetooth telsizlerini dogrudan okur ve acar/kapatir (WinRT Windows.Devices.Radios).

use std::sync::atomic::{AtomicBool, Ordering};

pub static WIFI_ACIK: AtomicBool = AtomicBool::new(false);
pub static BT_ACIK: AtomicBool = AtomicBool::new(false);
pub static DND_ACIK: AtomicBool = AtomicBool::new(false);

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
    let op = Radio::RequestAccessAsync().map_err(|e| e.to_string())?;
    if op.join().ok() != Some(RadioAccessStatus::Allowed) {
        return Err("telsiz izni yok".into());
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

// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED
const WNF_QUIET_HOURS: [u32; 2] = [0xA3BF_1C75, 0x0D83_063E];
const CLSID_QUIET_HOURS: windows::core::GUID = windows::core::GUID::from_u128(0xF53321FA_34F8_4B7F_B9A3_361877CB94CF);
const IID_IQUIET_HOURS_SETTINGS: windows::core::GUID = windows::core::GUID::from_u128(0x6BFF4732_81EC_4FFB_AE67_B6C1BC29631F);

#[repr(C)]
struct QuietHoursVtbl {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
    get_user_selected_profile: unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut u16) -> windows::core::HRESULT,
    put_user_selected_profile: unsafe extern "system" fn(*mut core::ffi::c_void, windows::core::PCWSTR) -> windows::core::HRESULT,
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoCreateInstance(
        rclsid: *const windows::core::GUID,
        punkouter: *mut core::ffi::c_void,
        dwclscontext: u32,
        riid: *const windows::core::GUID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> windows::core::HRESULT;
}

struct QuietHours(std::ptr::NonNull<*const QuietHoursVtbl>);

impl QuietHours {
    fn vtbl(&self) -> Option<&QuietHoursVtbl> {
        unsafe { self.0.as_ref().as_ref() }
    }

    fn as_raw(&self) -> *mut core::ffi::c_void {
        self.0.as_ptr().cast()
    }
}

impl Drop for QuietHours {
    fn drop(&mut self) {
        if let Some(vtbl) = self.vtbl() {
            unsafe {
                (vtbl.release)(self.as_raw());
            }
        }
    }
}

unsafe fn quiet_hours_ac() -> Result<QuietHours, String> {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut ptr = std::mem::MaybeUninit::<*mut core::ffi::c_void>::zeroed();
        // CLSCTX_ALL = 0x17
        let hr = CoCreateInstance(&CLSID_QUIET_HOURS, std::ptr::null_mut(), 0x17, &IID_IQUIET_HOURS_SETTINGS, ptr.as_mut_ptr());
        if hr.is_err() {
            return Err(format!("QuietHours COM: 0x{:08X}", hr.0 as u32));
        }
        let raw = ptr.assume_init().cast::<*const QuietHoursVtbl>();
        std::ptr::NonNull::new(raw)
            .map(QuietHours)
            .ok_or_else(|| format!("QuietHours COM: 0x{:08X}", hr.0 as u32))
    }
}

fn dnd_oku_com() -> Result<bool, String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    unsafe {
        let obj = quiet_hours_ac()?;
        let vtbl = obj.vtbl().ok_or_else(|| "QuietHours vtbl null".to_string())?;
        let mut p: *mut u16 = std::ptr::null_mut();
        let hr = (vtbl.get_user_selected_profile)(obj.as_raw(), &mut p);
        if hr.is_ok() && !p.is_null() {
            let mut n = 0usize;
            while *p.add(n) != 0 {
                n += 1;
            }
            let profil = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            CoTaskMemFree(Some(p as *const core::ffi::c_void));
            Ok(!profil.eq_ignore_ascii_case("Microsoft.QuietHoursProfile.Unrestricted"))
        } else {
            Err(format!("get_UserSelectedProfile: 0x{:08X}", hr.0 as u32))
        }
    }
}

pub fn dnd_oku() -> bool {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::{s, w};
    type QueryFn = unsafe extern "system" fn(*const [u32; 2], *const core::ffi::c_void, *const core::ffi::c_void, *mut u32, *mut u32, *mut u32) -> i32;
    let acik = dnd_oku_com().unwrap_or_else(|_| unsafe {
        GetModuleHandleW(w!("ntdll.dll"))
            .ok()
            .and_then(|m| GetProcAddress(m, s!("NtQueryWnfStateData")))
            .is_some_and(|p| {
                let f: QueryFn = std::mem::transmute(p);
                let (mut stamp, mut val, mut sz) = (0u32, 0u32, 4u32);
                f(&WNF_QUIET_HOURS, std::ptr::null(), std::ptr::null(), &mut stamp, &mut val, &mut sz) >= 0 && val != 0
            })
    });
    DND_ACIK.store(acik, Ordering::Release);
    acik
}

pub fn dnd_yenile(haber: fn()) {
    std::thread::Builder::new()
        .name("dnd-oku".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let _ = dnd_oku();
            haber();
        })
        .ok();
}

pub fn dnd_ayarla(acik: bool, haber: fn()) {
    use windows::core::w;
    DND_ACIK.store(acik, Ordering::Release);
    std::thread::Builder::new()
        .name("dnd-ayarla".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            unsafe {
                match quiet_hours_ac() {
                    Ok(obj) => {
                        if let Some(vtbl) = obj.vtbl() {
                            let profil = if acik {
                                w!("Microsoft.QuietHoursProfile.PriorityOnly")
                            } else {
                                w!("Microsoft.QuietHoursProfile.Unrestricted")
                            };
                            let hr = (vtbl.put_user_selected_profile)(obj.as_raw(), profil);
                            if hr.is_err() {
                                crate::settings::gunluk(&format!("dnd put_UserSelectedProfile: 0x{:08X}", hr.0 as u32));
                            }
                        }
                    }
                    Err(e) => crate::settings::gunluk(&e),
                }
            }
            let _ = dnd_oku();
            haber();
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canli_telsiz_okuma() {
        oku_ve_guncelle().unwrap();
    }

    #[test]
    fn canli_dnd_okuma() {
        dnd_oku_com().unwrap();
    }
}
