//! Ses dalgasi: hoparlore giden sesi (WASAPI "loopback") dinleyip frekans bantlarina boler.
//! Muzigi calan program biliniyorsa sadece onun sesi dinlenir (Discord gibi baska sesler cubuklari oynatmasin);
//! bilinmiyorsa ya da olmazsa tum ses.
//! Sadece ada muzik gosterirken calisir (ISTEK); baska zaman ses aygitini hic acmaz.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, eConsole, eRender,
};
use windows::core::Interface;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};

pub const BANT: usize = 16;
const N: usize = 1024;

/// Ana is parcacigi dalga gosterirken true yapar.
pub static ISTEK: AtomicBool = AtomicBool::new(false);
/// 0..1 arasi bant seviyeleri (bastan sona: bas -> tiz)
pub static CUBUKLAR: Mutex<[f32; BANT]> = Mutex::new([0.0; BANT]);

/// Dalga is parcacigi (iste(true) uyandirsin diye)
static ISCI: Mutex<Option<std::thread::Thread>> = Mutex::new(None);

/// Hann penceresi bir kez hesaplanir
fn pencere_tablosu() -> &'static [f32; N] {
    static T: std::sync::OnceLock<[f32; N]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0f32; N];
        for (i, v) in t.iter_mut().enumerate() {
            *v = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (N - 1) as f32).cos();
        }
        t
    })
}

pub fn baslat() {
    let tutamac = std::thread::Builder::new()
        .name("dalga".into())
        .stack_size(256 * 1024)
        .spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut d = Dinleyici::default();
            loop {
                if !ISTEK.load(Ordering::Acquire) {
                    if d.istemci.is_some() {
                        d.kapat();
                        *crate::battery::kilit(&CUBUKLAR) = [0.0; BANT];
                    }
                    std::thread::park();
                    continue;
                }
                d.adim();
                std::thread::sleep(Duration::from_millis(30));
            }
        });
    match tutamac {
        Ok(t) => *crate::battery::kilit(&ISCI) = Some(t.thread().clone()),
        Err(e) => crate::settings::gunluk(&format!("dalga baslatilamadi: {e}")),
    }
}

/// Uyuyan is parcacigini hemen uyandirmak icin
pub fn iste(acik: bool) {
    let onceki = ISTEK.swap(acik, Ordering::Release);
    if acik && !onceki {
        if let Some(t) = crate::battery::kilit(&ISCI).as_ref() {
            t.unpark();
        }
    }
}

#[derive(Default)]
struct Dinleyici {
    istemci: Option<IAudioClient>,
    yakala: Option<IAudioCaptureClient>,
    kanal: usize,
    bit: u16,
    float_mi: bool,
    hz: f32,
    halka: std::collections::VecDeque<f32>,
    son_veri: Option<Instant>,
    son_kontrol: Option<Instant>,
    son_hata: Option<Instant>,
    tepe: f32,
    uyarildi: bool,
    /// Su an dinlenen muzik sureci (None: tum ses)
    pid: Option<u32>,
    duzgun: [f32; BANT],
    /// Bant sinirlari (FFT sirasi); ornekleme hizi degisince yeniden hesaplanir
    bant_k: [(usize, usize); BANT],
    bant_hz: f32,
}

/// Programa ozel dinleme acilinca haber veren nesne.
#[windows::core::implement(IActivateAudioInterfaceCompletionHandler)]
struct Bitti(std::sync::mpsc::SyncSender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Bitti_Impl {
    fn ActivateCompleted(&self, _: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let _ = self.0.try_send(());
        Ok(())
    }
}

/// Muzik kaynaginin ("Chrome", "Spotify" ...) ana surecinin kimligi.
fn kaynak_pid() -> Option<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let kaynak = crate::battery::kilit(&crate::media::SARKI).as_ref()?.kaynak.to_lowercase();
    if kaynak.is_empty() {
        return None;
    }
    let exe = match kaynak.as_str() {
        "edge" => "msedge.exe".to_string(),
        k => format!("{k}.exe"),
    };
    let mut liste: Vec<(u32, u32, String)> = Vec::new();
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut var = Process32FirstW(h, &mut e).is_ok();
        while var {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            liste.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()));
            var = Process32NextW(h, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(h);
    }
    // ayni adli surecler icinde ebeveyni baska program olan: tarayicinin ana sureci (sekmeler onun altinda)
    liste
        .iter()
        .filter(|p| p.2 == exe)
        .find(|p| !liste.iter().any(|q| q.0 == p.1 && q.2 == exe))
        .map(|p| p.0)
}

/// PROPVARIANT'in VT_BLOB hali (x64 yerlesimi)
#[repr(C)]
struct Blob {
    vt: u16,
    r: [u16; 3],
    boy: u32,
    veri: *const u8,
}

impl Dinleyici {
    /// Sadece verilen surecin (ve altindakilerin) sesini dinle.
    unsafe fn surec_ac(&mut self, pid: u32) -> windows::core::Result<()> {
        unsafe {
            let p = AUDIOCLIENT_ACTIVATION_PARAMS {
                ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                    ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                        TargetProcessId: pid,
                        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                    },
                },
            };
            let blob = Blob { vt: 65, r: [0; 3], boy: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, veri: &p as *const _ as *const u8 };
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let isleyici: IActivateAudioInterfaceCompletionHandler = Bitti(tx).into();
            let is = ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IAudioClient::IID,
                Some(&blob as *const Blob as *const _),
                &isleyici,
            )?;
            rx.recv_timeout(Duration::from_secs(2)).map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            let mut sonuc = windows::core::HRESULT(0);
            let mut arayuz: Option<windows::core::IUnknown> = None;
            is.GetActivateResult(&mut sonuc, &mut arayuz)?;
            sonuc.ok()?;
            let istemci: IAudioClient = arayuz.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?.cast()?;
            // bu modda karisim bicimi sorulamiyor: 48 kHz stereo float iste, Windows donustursun
            let bicim = WAVEFORMATEX {
                wFormatTag: 3,
                nChannels: 2,
                nSamplesPerSec: 48000,
                nAvgBytesPerSec: 48000 * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            istemci.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                2_000_000,
                0,
                &bicim,
                None,
            )?;
            let yakala: IAudioCaptureClient = istemci.GetService()?;
            istemci.Start()?;
            self.kanal = 2;
            self.bit = 32;
            self.float_mi = true;
            self.hz = 48000.0;
            self.istemci = Some(istemci);
            self.yakala = Some(yakala);
            self.halka = std::collections::VecDeque::from(vec![0.0; N]);
            Ok(())
        }
    }

    unsafe fn ac(&mut self) -> windows::core::Result<()> {
        self.pid = kaynak_pid();
        if let Some(pid) = self.pid {
            match unsafe { self.surec_ac(pid) } {
                Ok(()) => return Ok(()),
                Err(e) => {
                    if !self.uyarildi {
                        self.uyarildi = true;
                        crate::settings::gunluk(&format!("muzik sureci dinlenemedi, tum ses dinlenecek: {e}"));
                    }
                }
            }
        }
        unsafe {
            let say: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let cihaz = say.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let istemci: IAudioClient = cihaz.Activate(CLSCTX_ALL, None)?;
            let bicim = istemci.GetMixFormat()?;
            let b = *bicim;
            self.kanal = b.nChannels.max(1) as usize;
            self.bit = b.wBitsPerSample;
            self.float_mi = if b.wFormatTag == 3 {
                true
            } else if b.wFormatTag == 0xFFFE && b.cbSize >= 22 {
                // WAVEFORMATEXTENSIBLE::SubFormat (offset 24, 16 bayt): KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
                const IEEE_FLOAT_GUID: [u8; 16] = [3, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71];
                let alt = std::slice::from_raw_parts((bicim as *const u8).add(24), 16);
                alt == IEEE_FLOAT_GUID
            } else {
                false
            };
            self.hz = (b.nSamplesPerSec as f32).max(8000.0);
            let sonuc = istemci.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, bicim, None);
            CoTaskMemFree(Some(bicim as *const _));
            sonuc?;
            let yakala: IAudioCaptureClient = istemci.GetService()?;
            istemci.Start()?;
            self.istemci = Some(istemci);
            self.yakala = Some(yakala);
            self.halka = std::collections::VecDeque::from(vec![0.0; N]);
            Ok(())
        }
    }

    fn kapat(&mut self) {
        if let Some(i) = self.istemci.take() {
            unsafe {
                let _ = i.Stop();
            }
        }
        self.yakala = None;
        self.tepe = 0.0;
        self.duzgun = [0.0; BANT];
    }

    unsafe fn adim(&mut self) {
        // varsayilan cikis degismis olabilir: ara sira yeniden ac
        let simdi = Instant::now();
        // sadece dinlenecek surec degistiyse yeniden ac (her seferinde kapatmak sesi kesiyordu)
        let kontrol = self.son_kontrol.is_none_or(|k| simdi - k > Duration::from_secs(5));
        if kontrol {
            self.son_kontrol = Some(simdi);
        }
        if self.istemci.is_none() || (kontrol && kaynak_pid() != self.pid) {
            if self.istemci.is_none() && self.son_hata.is_some_and(|h| simdi.saturating_duration_since(h) < Duration::from_millis(1500)) {
                return;
            }
            self.kapat();
            if unsafe { self.ac() }.is_err() {
                self.son_hata = Some(simdi);
                return;
            }
            self.son_hata = None;
        }
        let Some(y) = self.yakala.clone() else { return };
        let mut geldi = false;
        unsafe {
            loop {
                let Ok(n) = y.GetNextPacketSize() else {
                    self.kapat();
                    return;
                };
                if n == 0 {
                    break;
                }
                let mut veri: *mut u8 = std::ptr::null_mut();
                let mut kare = 0u32;
                let mut bayrak = 0u32;
                if y.GetBuffer(&mut veri, &mut kare, &mut bayrak, None, None).is_err() {
                    break;
                }
                let sessiz = bayrak & 2 != 0; // AUDCLNT_BUFFERFLAGS_SILENT
                for i in 0..kare as usize {
                    let mut t = 0.0f32;
                    if !sessiz && !veri.is_null() {
                        for k in 0..self.kanal {
                            let j = i * self.kanal + k;
                            t += match self.bit {
                                16 => std::ptr::read_unaligned((veri as *const i16).add(j)) as f32 / 32768.0,
                                32 => {
                                    if self.float_mi {
                                        let v = std::ptr::read_unaligned((veri as *const f32).add(j));
                                        if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }
                                    } else {
                                        std::ptr::read_unaligned((veri as *const i32).add(j)) as f32 / 2_147_483_648.0
                                    }
                                }
                                24 => {
                                    let b = veri.add(j * 3);
                                    (i32::from_le_bytes([0, *b, *b.add(1), *b.add(2)]) >> 8) as f32 / 8_388_608.0
                                }
                                _ => 0.0,
                            };
                        }
                    }
                    self.halka.push_back(t / self.kanal as f32);
                }
                let _ = y.ReleaseBuffer(kare);
                geldi = true;
            }
        }
        if self.halka.len() > N {
            let fazla = self.halka.len() - N;
            self.halka.drain(..fazla);
        }
        if geldi {
            self.son_veri = Some(simdi);
        } else if self.son_veri.is_none_or(|s| simdi - s > Duration::from_millis(120)) {
            // ses yok: cubuklar sonsun
            for v in self.halka.iter_mut() {
                *v = 0.0;
            }
        }
        self.hesapla();
    }

    fn hesapla(&mut self) {
        if self.halka.len() < N {
            return;
        }
        let mut re = [0f32; N];
        let mut im = [0f32; N];
        let tablo = pencere_tablosu();
        for i in 0..N {
            re[i] = self.halka[i] * tablo[i];
        }
        fft(&mut re, &mut im);
        // logaritmik bantlar: 50 Hz .. 14 kHz
        if self.bant_hz != self.hz {
            let (alt, ust) = (50.0f32, 14000.0f32.min(self.hz / 2.0 - 100.0));
            for b in 0..BANT {
                let f0 = alt * (ust / alt).powf(b as f32 / BANT as f32);
                let f1 = alt * (ust / alt).powf((b + 1) as f32 / BANT as f32);
                let k0 = ((f0 / self.hz * N as f32) as usize).clamp(1, N / 2 - 1);
                let k1 = ((f1 / self.hz * N as f32) as usize).max(k0 + 1).min(N / 2);
                self.bant_k[b] = (k0, k1);
            }
            self.bant_hz = self.hz;
        }
        let mut bantlar = [0f32; BANT];
        for (b, deger) in bantlar.iter_mut().enumerate() {
            let (k0, k1) = self.bant_k[b];
            let mut m = 0f32;
            for k in k0..k1 {
                m = m.max((re[k] * re[k] + im[k] * im[k]).sqrt());
            }
            // tizlere biraz agirlik ver ki tum cubuklar hareket etsin
            *deger = m * (1.0 + b as f32 * 0.12);
        }
        // sese gore olcekle: yavasca dusen tepe degerine gore
        let en = bantlar.iter().cloned().fold(0f32, f32::max);
        // alt sinir dusuk: muzik kisikken de cubuklar tam boyda oynasin (sessizlikte ise duz kalsin)
        self.tepe = (self.tepe * 0.965).max(en).max(0.0015);
        if en < 0.0004 {
            bantlar = [0f32; BANT];
        }
        let mut sonuc = [0f32; BANT];
        for b in 0..BANT {
            let hedef = (bantlar[b] / self.tepe).clamp(0.0, 1.0).powf(0.7);
            let d = &mut self.duzgun[b];
            // hizli yuksel, yavas in
            *d += (hedef - *d) * if hedef > *d { 0.6 } else { 0.18 };
            sonuc[b] = *d;
        }
        *crate::battery::kilit(&CUBUKLAR) = sonuc;
    }
}

/// Yerinde, 2'nin kuvveti boyutlu basit FFT.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut boy = 2;
    while boy <= n {
        let aci = -2.0 * std::f32::consts::PI / boy as f32;
        let (wr, wi) = (aci.cos(), aci.sin());
        for bas in (0..n).step_by(boy) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..boy / 2 {
                let (a, b) = (bas + k, bas + k + boy / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let yeni = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = yeni;
            }
        }
        boy <<= 1;
    }
}
