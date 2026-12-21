//! Mavi isik filtresi: ekranlarin renk egrisini (gamma) sicaklastirir.
//! 0 = kapali (normal renkler). Program kapanirken ve 0'a cekilince renkler eski haline doner.

use windows::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::core::{PCWSTR, w};

/// Windows, ortadaki degerden cok sapan egrileri reddeder; bu sinirlar icinde kaliyoruz.
fn egri(seviye: u8) -> [[u16; 256]; 3] {
    let t = (seviye.min(100) as f32) / 100.0;
    let carpan = [1.0, 1.0 - 0.18 * t, 1.0 - 0.48 * t];
    let mut e = [[0u16; 256]; 3];
    for (k, c) in carpan.iter().enumerate() {
        for i in 0..256 {
            e[k][i] = ((i as f32 * 257.0) * c).round().clamp(0.0, 65535.0) as u16;
        }
    }
    e
}

/// Mavi isik uygulayip henuz sifirlamadigimiz ekranlar (varsa ilk orijinal egrileri)
static DEGISTIRILEN: std::sync::Mutex<std::collections::BTreeMap<String, Option<[[u16; 256]; 3]>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Her acik ekrana kendi seviyesini uygula (haritada yoksa kapali).
pub fn uygula(harita: &std::collections::BTreeMap<String, u8>) {
    let _ = uygula_oto(harita, 0);
}

/// Otomatik mavi isik: acik ekranlara haritadaki seviye ile taban degerin yuksegini uygula.
pub fn uygula_oto(harita: &std::collections::BTreeMap<String, u8>, taban: u8) -> bool {
    uygula_ekran(None, &|ad| harita.get(ad).copied().unwrap_or(0).max(taban))
}

/// Tek bir ekranin seviyesini degistir (surukleme sirasinda).
pub fn uygula_bir(cihaz: &str, seviye: u8) {
    let _ = uygula_ekran(Some(cihaz), &|_| seviye);
}

/// Hepsini normale dondur.
pub fn sifirla() {
    let _ = uygula_ekran(None, &|_| 0);
}

fn uygula_ekran(sadece: Option<&str>, seviye_ver: &dyn Fn(&str) -> u8) -> bool {
    let mut bulundu = false;
    let mut tum_ok = true;
    let mut i = 0;
    loop {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0) }.as_bool() {
            break;
        }
        i += 1;
        // bit 0: masaustune bagli
        if d.StateFlags.0 & 1 == 0 {
            continue;
        }
        let n = d.DeviceName.iter().position(|&c| c == 0).unwrap_or(d.DeviceName.len());
        let ad = String::from_utf16_lossy(&d.DeviceName[..n]);
        if sadece.is_some_and(|s| s != ad) {
            continue;
        }
        bulundu = true;
        let seviye = seviye_ver(&ad);
        if seviye > 0 {
            let e = egri(seviye);
            let basarili = unsafe {
                let dc = CreateDCW(w!("DISPLAY"), PCWSTR(d.DeviceName.as_ptr()), PCWSTR::null(), None);
                if dc.is_invalid() {
                    false
                } else {
                    let ok = {
                        let mut k = DEGISTIRILEN.lock().unwrap_or_else(|e| e.into_inner());
                        if !k.contains_key(&ad) {
                            let mut eski = [[0u16; 256]; 3];
                            let ok = GetDeviceGammaRamp(dc, eski.as_mut_ptr() as *mut _).as_bool();
                            if SetDeviceGammaRamp(dc, e.as_ptr() as *const _).as_bool() {
                                k.insert(ad.clone(), if ok { Some(eski) } else { None });
                                true
                            } else {
                                crate::settings::gunluk("mavi isik: bu ekran renk egrisini kabul etmedi");
                                false
                            }
                        } else if SetDeviceGammaRamp(dc, e.as_ptr() as *const _).as_bool() {
                            true
                        } else {
                            crate::settings::gunluk("mavi isik: bu ekran renk egrisini kabul etmedi");
                            false
                        }
                    };
                    let _ = DeleteDC(dc);
                    ok
                }
            };
            tum_ok &= basarili;
        } else {
            // hic acmadigimiz ekrana dokunma: Windows Gece Isigi / renk profili ezilmesin
            let eski = {
                let k = DEGISTIRILEN.lock().unwrap_or_else(|e| e.into_inner());
                k.get(&ad).cloned()
            };
            if let Some(orijinal) = eski {
                let e = orijinal.unwrap_or_else(|| egri(0));
                let basarili = unsafe {
                    let dc = CreateDCW(w!("DISPLAY"), PCWSTR(d.DeviceName.as_ptr()), PCWSTR::null(), None);
                    if dc.is_invalid() {
                        false
                    } else {
                        let ok = SetDeviceGammaRamp(dc, e.as_ptr() as *const _).as_bool();
                        let _ = DeleteDC(dc);
                        ok
                    }
                };
                if basarili {
                    let mut k = DEGISTIRILEN.lock().unwrap_or_else(|e| e.into_inner());
                    k.remove(&ad);
                }
            }
        }
    }
    bulundu && tum_ok
}
