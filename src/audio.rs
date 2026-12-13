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
    /// Ses cikaran programlar
    pub uygulamalar: Vec<Uygulama>,
}

pub struct Ses {
    sayici: Option<IMMDeviceEnumerator>,
    /// Kaydirici surukleme sirasinda her adimda oturumlari yeniden taramamak icin: (program, zaman, kulplar)
    uyg_onbellek: std::cell::RefCell<Option<(String, std::time::Instant, Vec<windows::Win32::Media::Audio::ISimpleAudioVolume>)>>,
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
        Ses { sayici, uyg_onbellek: std::cell::RefCell::new(None) }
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
        SesDurum { seviye, sessiz, mik_sessiz, cikislar: self.cikislar(), uygulamalar: self.uygulamalar() }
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
        // cikis degisiyor: eski cihazin oturum kulplari artik gecersiz
        *self.uyg_onbellek.borrow_mut() = None;
        unsafe {
            let Ok(pc) = CoCreateInstance::<_, IUnknown>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else { return false };
            let Ok(pc) = pc.cast::<IPolicyConfig>() else { return false };
            let w: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let mut tamam = true;
            for rol in [eConsole.0, eMultimedia.0, 2] {
                tamam &= pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), rol).is_ok();
            }
            crate::settings::gunluk(&format!("ses cikisi degisti: {tamam}"));
            tamam
        }
    }
}

// ---------------- program basina ses ----------------

/// Ses cikaran bir program (ayni exe'nin butun oturumlari tek satir).
#[derive(Clone, Debug)]
pub struct Uygulama {
    /// exe adi, kucuk harf ("discord")
    pub anahtar: String,
    /// Gosterilen ad ("Discord")
    pub ad: String,
    pub seviye: f32,
    pub sessiz: bool,
    /// Su an ses cikariyor mu
    pub aktif: bool,
}

/// Surec kimliginden exe adi ("Discord").
pub fn surec_adi(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut tampon = [0u16; 520];
        let mut n = tampon.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(tampon.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let yol = String::from_utf16_lossy(&tampon[..n as usize]);
        let dosya = yol.rsplit('\\').next()?.to_string();
        Some(dosya.strip_suffix(".exe").or_else(|| dosya.strip_suffix(".EXE")).unwrap_or(&dosya).to_string())
    }
}

/// "msedge" -> "Edge", "discord" -> "Discord"
pub fn guzel_ad(exe: &str) -> String {
    let k = exe.to_lowercase();
    let bilinen = [
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("opera", "Opera"),
        ("brave", "Brave"),
        ("discord", "Discord"),
        ("spotify", "Spotify"),
        ("leagueclientuxrender", "League"),
        ("league of legends", "League"),
        ("cs2", "CS2"),
        ("steam", "Steam"),
        ("steamwebhelper", "Steam"),
        ("ytm-rs", "ytm-rs"),
        ("vlc", "VLC"),
        ("teams", "Teams"),
        ("ms-teams", "Teams"),
        ("zoom", "Zoom"),
        ("whatsapp", "WhatsApp"),
    ];
    if let Some((_, a)) = bilinen.iter().find(|(e, _)| *e == k) {
        return a.to_string();
    }
    let mut c = exe.chars();
    match c.next() {
        Some(i) => i.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

impl Ses {
    fn oturumlar(&self) -> Vec<(String, windows::Win32::Media::Audio::ISimpleAudioVolume, bool)> {
        use windows::Win32::Media::Audio::{AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume};
        let mut v = Vec::new();
        let Some(c) = self.varsayilan(eRender) else { return v };
        unsafe {
            let Ok(yon) = c.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return v };
            let Ok(say) = yon.GetSessionEnumerator() else { return v };
            let n = say.GetCount().unwrap_or(0);
            for i in 0..n {
                let Ok(o) = say.GetSession(i) else { continue };
                let Ok(o2) = o.cast::<IAudioSessionControl2>() else { continue };
                // Windows sistem sesleri: kendi kaydiricisi var, listede gosterme
                if o2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                    continue;
                }
                let pid = o2.GetProcessId().unwrap_or(0);
                if pid == 0 || pid == std::process::id() {
                    continue;
                }
                let Some(exe) = surec_adi(pid) else { continue };
                let aktif = o.GetState().map(|d| d == AudioSessionStateActive).unwrap_or(false);
                let Ok(h) = o.cast::<ISimpleAudioVolume>() else { continue };
                v.push((exe, h, aktif));
            }
        }
        v
    }

    /// Ses cikaran programlar: once su an calanlar, sonra ada gore.
    pub fn uygulamalar(&self) -> Vec<Uygulama> {
        let mut liste: Vec<Uygulama> = Vec::new();
        for (exe, h, aktif) in self.oturumlar() {
            let anahtar = exe.to_lowercase();
            let (seviye, sessiz) = unsafe { (h.GetMasterVolume().unwrap_or(1.0), h.GetMute().map(|b| b.as_bool()).unwrap_or(false)) };
            match liste.iter_mut().find(|u| u.anahtar == anahtar) {
                Some(u) => {
                    u.aktif |= aktif;
                    if aktif {
                        u.seviye = seviye;
                        u.sessiz = sessiz;
                    }
                }
                None => liste.push(Uygulama { ad: guzel_ad(&exe), anahtar, seviye, sessiz, aktif }),
            }
        }
        liste.sort_by(|a, b| b.aktif.cmp(&a.aktif).then_with(|| a.ad.to_lowercase().cmp(&b.ad.to_lowercase())));
        liste
    }

    /// Bir programin butun oturumlarinin sesini ayarla.
    pub fn uygulama_seviye(&self, anahtar: &str, s: f32) {
        let mut onbellek = self.uyg_onbellek.borrow_mut();
        // ayni program ve 2 sn'den taze ise onceki taramanin kulplari kullanilir; yeni ses oturumu acildiysa en gec 2 sn sonra yakalanir
        let gecerli = matches!(&*onbellek, Some((a, t, _)) if a == anahtar && t.elapsed() < std::time::Duration::from_secs(2));
        if !gecerli {
            let aranan = anahtar.to_lowercase();
            let kulplar: Vec<_> = self.oturumlar().into_iter().filter(|(e, _, _)| e.to_lowercase() == aranan).map(|(_, h, _)| h).collect();
            *onbellek = Some((anahtar.to_string(), std::time::Instant::now(), kulplar));
        }
        if let Some((_, _, kulplar)) = &*onbellek {
            for h in kulplar {
                unsafe {
                    let _ = h.SetMasterVolume(s.clamp(0.0, 1.0), std::ptr::null());
                    if s > 0.0 {
                        let _ = h.SetMute(false, std::ptr::null());
                    }
                }
            }
        }
    }

    pub fn uygulama_sessiz(&self, anahtar: &str) {
        let aranan = anahtar.to_lowercase();
        let liste = self.oturumlar();
        // uygulamanin tum oturumlari sessizse ac, degilse hepsini sustur
        let simdi = liste
            .iter()
            .filter(|(e, _, _)| e.to_lowercase() == aranan)
            .all(|(_, h, _)| unsafe { h.GetMute().map(|b| b.as_bool()).unwrap_or(false) });
        for (exe, h, _) in liste {
            if exe.to_lowercase() == aranan {
                unsafe {
                    let _ = h.SetMute(!simdi, std::ptr::null());
                }
            }
        }
    }
}

// ---------------- ses degisince haber (ses gostergesi) ----------------

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::{AUDIO_VOLUME_NOTIFICATION_DATA, ERole, IMMNotificationClient, IMMNotificationClient_Impl, DEVICE_STATE};

/// Son bildirilen seviye (0-1000) ve sessiz bilgisi (ust bit).
pub static SON_SES: AtomicU32 = AtomicU32::new(u32::MAX);
static HABER_SES: Mutex<Option<fn()>> = Mutex::new(None);
static HABER_CIHAZ: Mutex<Option<fn()>> = Mutex::new(None);

#[windows::core::implement(IAudioEndpointVolumeCallback)]
struct SesDinle;

impl IAudioEndpointVolumeCallback_Impl for SesDinle_Impl {
    fn OnNotify(&self, veri: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if veri.is_null() {
            return Ok(());
        }
        let d = unsafe { &*veri };
        let deger = (d.fMasterVolume.clamp(0.0, 1.0) * 1000.0).round() as u32 | if d.bMuted.as_bool() { 1 << 31 } else { 0 };
        if SON_SES.swap(deger, Ordering::Relaxed) != deger {
            if let Some(h) = *HABER_SES.lock().unwrap_or_else(|e| e.into_inner()) {
                h();
            }
        }
        Ok(())
    }
}

#[windows::core::implement(IMMNotificationClient)]
struct CihazDinle;

impl IMMNotificationClient_Impl for CihazDinle_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, akis: EDataFlow, rol: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        if akis == eRender && rol == eConsole {
            if let Some(h) = *HABER_CIHAZ.lock().unwrap_or_else(|e| e.into_inner()) {
                h();
            }
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Varsayilan cikisin ses degisikliklerini dinler. Cikis cihazi degisince `yenile` cagrilmali.
pub struct SesIzleyici {
    hacim: Option<IAudioEndpointVolume>,
    geri: Option<IAudioEndpointVolumeCallback>,
    sayici: Option<IMMDeviceEnumerator>,
    cihaz_geri: Option<IMMNotificationClient>,
}

impl SesIzleyici {
    pub fn baslat(ses_degisti: fn(), cihaz_degisti: fn()) -> SesIzleyici {
        *HABER_SES.lock().unwrap_or_else(|e| e.into_inner()) = Some(ses_degisti);
        *HABER_CIHAZ.lock().unwrap_or_else(|e| e.into_inner()) = Some(cihaz_degisti);
        let mut s = SesIzleyici { hacim: None, geri: None, sayici: None, cihaz_geri: None };
        unsafe {
            s.sayici = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            if let Some(say) = s.sayici.as_ref() {
                let g: IMMNotificationClient = CihazDinle.into();
                if say.RegisterEndpointNotificationCallback(&g).is_ok() {
                    s.cihaz_geri = Some(g);
                }
            }
        }
        s.yenile();
        s
    }

    /// Varsayilan cikisi (yeniden) dinlemeye basla.
    pub fn yenile(&mut self) {
        unsafe {
            if let (Some(h), Some(g)) = (self.hacim.take(), self.geri.as_ref()) {
                let _ = h.UnregisterControlChangeNotify(g);
            }
            let Some(say) = self.sayici.as_ref() else { return };
            let Ok(c) = say.GetDefaultAudioEndpoint(eRender, eConsole) else { return };
            let Ok(h) = c.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { return };
            // mevcut degeri sakla ki ilk haber "degisti" sayilmasin
            let s = h.GetMasterVolumeLevelScalar().unwrap_or(0.0);
            let m = h.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            SON_SES.store((s * 1000.0).round() as u32 | if m { 1 << 31 } else { 0 }, Ordering::Relaxed);
            let g: IAudioEndpointVolumeCallback = self.geri.take().unwrap_or_else(|| SesDinle.into());
            if h.RegisterControlChangeNotify(&g).is_ok() {
                self.hacim = Some(h);
            }
            self.geri = Some(g);
        }
    }
}

impl Drop for SesIzleyici {
    fn drop(&mut self) {
        unsafe {
            if let (Some(h), Some(g)) = (self.hacim.as_ref(), self.geri.as_ref()) {
                let _ = h.UnregisterControlChangeNotify(g);
            }
            if let (Some(s), Some(g)) = (self.sayici.as_ref(), self.cihaz_geri.as_ref()) {
                let _ = s.UnregisterEndpointNotificationCallback(g);
            }
        }
    }
}
