//! Ses: varsayilan cikisin seviyesi ve sessizi, varsayilan mikrofonun sessizi, cikis cihazlari
//! arasinda gecis. Ana is parcaciginda (COM hazir) kullanilir.
//!
//! Cikis cihazi degistirmek icin Windows'un belgelenmemis IPolicyConfig arabirimi kullanilir
//! (Windows'un kendi ses ayarlari da bunu kullanir; EarTrumpet, SoundSwitch gibi programlarla ayni yol).

#![allow(non_snake_case)]

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
    eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, interface};
#[allow(unused_imports)]
use windows_core as _;

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, a: PCWSTR, b: *mut *mut core::ffi::c_void) -> HRESULT;
    fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut *mut core::ffi::c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, a: PCWSTR, b: *mut core::ffi::c_void, c: *mut core::ffi::c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
    fn GetShareMode(&self, a: PCWSTR, b: *mut core::ffi::c_void) -> HRESULT;
    fn SetShareMode(&self, a: PCWSTR, b: *mut core::ffi::c_void) -> HRESULT;
    fn GetPropertyValue(&self, a: PCWSTR, b: *const PROPERTYKEY, c: *mut core::ffi::c_void) -> HRESULT;
    fn SetPropertyValue(&self, a: PCWSTR, b: *const PROPERTYKEY, c: *mut core::ffi::c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: i32) -> HRESULT;
    fn SetEndpointVisibility(&self, a: PCWSTR, b: i32) -> HRESULT;
}
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[derive(Clone, Debug)]
pub struct Cikis {
    pub id: String,
    pub ad: String,
    pub varsayilan: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SesDurum {
    pub seviye: f32,
    pub sessiz: bool,
    /// None: mikrofon yok
    pub mik_sessiz: Option<bool>,
    pub cikislar: Vec<Cikis>,
}

pub struct Ses {
    sayici: Option<IMMDeviceEnumerator>,
}

fn cihaz_id(c: &IMMDevice) -> Option<String> {
    unsafe {
        let p = c.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn cihaz_adi(c: &IMMDevice) -> String {
    unsafe {
        let Ok(depo) = c.OpenPropertyStore(STGM_READ) else { return String::new() };
        let Ok(deger) = depo.GetValue(&PKEY_Device_FriendlyName) else { return String::new() };
        match PropVariantToStringAlloc(&deger) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            Err(_) => String::new(),
        }
    }
}

/// "Kulaklik (Razer BlackShark V2 HS)" gibi adlari kisalt: parantez icini tercih et.
pub fn kisa_cihaz_adi(ad: &str) -> String {
    if let (Some(a), Some(b)) = (ad.find('('), ad.rfind(')')) {
        if b > a + 1 {
            let ic = ad[a + 1..b].trim();
            let dis = ad[..a].trim();
            if !ic.is_empty() && !dis.is_empty() {
                return format!("{dis} · {ic}");
            }
        }
    }
    ad.to_string()
}

impl Ses {
    pub fn yeni() -> Ses {
        let sayici = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
        Ses { sayici }
    }

    fn varsayilan(&self, yon: EDataFlow) -> Option<IMMDevice> {
        unsafe { self.sayici.as_ref()?.GetDefaultAudioEndpoint(yon, eConsole).ok() }
    }

    fn hacim(&self, yon: EDataFlow) -> Option<IAudioEndpointVolume> {
        let c = self.varsayilan(yon)?;
        unsafe { c.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok() }
    }

    /// Seviye ve sessiz bilgisi (her cizimde okunabilecek kadar ucuz).
    pub fn seviye(&self) -> (f32, bool) {
        match self.hacim(eRender) {
            Some(h) => unsafe {
                (
                    h.GetMasterVolumeLevelScalar().unwrap_or(0.0),
                    h.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                )
            },
            None => (0.0, false),
        }
    }

    pub fn durum(&self) -> SesDurum {
        let (seviye, sessiz) = self.seviye();
        let mik_sessiz = self.hacim(eCapture).map(|h| unsafe { h.GetMute().map(|b| b.as_bool()).unwrap_or(false) });
        SesDurum { seviye, sessiz, mik_sessiz, cikislar: self.cikislar() }
    }

    pub fn cikislar(&self) -> Vec<Cikis> {
        let mut v = Vec::new();
        let varsayilan = self.varsayilan(eRender).and_then(|c| cihaz_id(&c));
        unsafe {
            let Some(s) = self.sayici.as_ref() else { return v };
            let Ok(liste) = s.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return v };
            let n = liste.GetCount().unwrap_or(0);
            for i in 0..n {
                if let Ok(c) = liste.Item(i) {
                    if let Some(id) = cihaz_id(&c) {
                        let ad = cihaz_adi(&c);
                        v.push(Cikis { varsayilan: varsayilan.as_deref() == Some(&id), id, ad });
                    }
                }
            }
        }
        v
    }

    pub fn seviye_ayarla(&self, s: f32) {
        if let Some(h) = self.hacim(eRender) {
            unsafe {
                let _ = h.SetMasterVolumeLevelScalar(s.clamp(0.0, 1.0), std::ptr::null());
                if s > 0.0 {
                    let _ = h.SetMute(false, std::ptr::null());
                }
            }
        }
    }

    pub fn sessiz_degistir(&self) {
        if let Some(h) = self.hacim(eRender) {
            unsafe {
                let m = h.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = h.SetMute(!m, std::ptr::null());
            }
        }
    }

    pub fn mik_degistir(&self) {
        if let Some(h) = self.hacim(eCapture) {
            unsafe {
                let m = h.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let _ = h.SetMute(!m, std::ptr::null());
            }
        }
    }

    /// Bu cikisi varsayilan yapar (oyun, muzik ve konusma icin).
    pub fn varsayilan_yap(&self, id: &str) -> bool {
        unsafe {
            let Ok(pc) = CoCreateInstance::<_, IUnknown>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else { return false };
            let Ok(pc) = pc.cast::<IPolicyConfig>() else { return false };
            let w: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let mut tamam = true;
            for rol in [eConsole.0, eMultimedia.0, 2] {
                tamam &= pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), rol).is_ok();
            }
            crate::ayarlar::gunluk(&format!("ses cikisi degisti: {tamam}"));
            tamam
        }
    }
}
