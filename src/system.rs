//! Sistem: islemci ve bellek kullanimi, ekran karti kullanimi ve sicakligi.
//! Sadece Sistem sekmesi acikken saniyede bir olculur; baska zaman hic calismaz.
//! Ekran karti sicakligi, Gorev Yoneticisi'nin kullandigi D3DKMT sorgusuyla okunur (yonetici izni gerekmez).
//! Islemci sicakligi: yonetici yetkisiyle calisan nimbo-temperature.exe (PawnIO) Program Files\Nimbo\temperature.txt'ye yazar;
//! burada sadece o dosya okunur. Yardimci calismiyorsa Gorev Zamanlayici'daki "Nimbo Sicaklik" gorevi baslatilir.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{PCWSTR, w};

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Luid {
    alt: u32,
    ust: i32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct KmtKart {
    h: u32,
    luid: Luid,
    kaynak: u32,
    hassas: i32,
}
#[repr(C)]
struct KmtListe {
    n: u32,
    p: *mut KmtKart,
}
#[repr(C)]
struct KmtSorgu {
    h: u32,
    tur: u32,
    veri: *mut core::ffi::c_void,
    boyut: u32,
}
#[repr(C)]
#[derive(Default)]
struct KartPerf {
    fiziksel: u32,
    bellek_frekans: u64,
    en_bellek_frekans: u64,
    en_bellek_frekans_oc: u64,
    bellek_bant: u64,
    pcie_bant: u64,
    fan: u32,
    guc: u32,
    /// onda bir derece
    sicaklik: u32,
    guc_durumu: u8,
}
const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;

#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTEnumAdapters2(p: *mut KmtListe) -> i32;
    fn D3DKMTQueryAdapterInfo(p: *mut KmtSorgu) -> i32;
    fn D3DKMTCloseAdapter(p: *const u32) -> i32;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Olcum {
    pub islemci: f32,
    pub bellek_kullanilan: f32,
    pub bellek_toplam: f32,
    pub kart: Option<f32>,
    pub kart_sicaklik: Option<f32>,
    pub islemci_sicaklik: Option<f32>,
    /// Nimbo'nun kendi bellegi (MB) ve islemci kullanimi (%, tum cekirdeklerin yuzdesi)
    pub nimbo_bellek: f32,
    pub nimbo_islemci: f32,
}

#[derive(Default)]
struct Ortak {
    acik: std::sync::atomic::AtomicBool,
    veri: std::sync::Mutex<(Olcum, Vec<f32>)>,
}

#[derive(Default)]
pub struct Sistem {
    pub son: Olcum,
    /// Son 60 saniyenin islemci kullanimi
    pub gecmis: Vec<f32>,
    ortak: Option<std::sync::Arc<Ortak>>,
    isci: Option<std::thread::Thread>,
}

impl Drop for Sistem {
    fn drop(&mut self) {
        if let Some(o) = &self.ortak {
            o.acik.store(false, std::sync::atomic::Ordering::Release);
        }
        if let Some(t) = &self.isci {
            t.unpark();
        }
    }
}

impl Sistem {
    pub fn olc(&mut self) {
        use std::sync::atomic::Ordering;
        if self.ortak.is_none() {
            let ortak = std::sync::Arc::new(Ortak::default());
            let o2 = ortak.clone();
            let h = std::thread::Builder::new()
                .name("sistem".into())
                .stack_size(256 * 1024)
                .spawn(move || {
                    let mut olcucu = Olcucu::default();
                    loop {
                        if !o2.acik.load(Ordering::Acquire) {
                            olcucu.dinlen();
                            std::thread::park();
                            continue;
                        }
                        olcucu.olc();
                        *crate::battery::kilit(&o2.veri) = (olcucu.son, olcucu.gecmis.clone());
                        std::thread::park_timeout(std::time::Duration::from_secs(1));
                    }
                })
                .ok()
                .map(|j| j.thread().clone());
            self.ortak = Some(ortak);
            self.isci = h;
        }
        if let Some(o) = &self.ortak {
            if !o.acik.swap(true, Ordering::Release) {
                if let Some(t) = &self.isci {
                    t.unpark();
                }
            }
            let (son, gecmis) = crate::battery::kilit(&o.veri).clone();
            self.son = son;
            self.gecmis = gecmis;
        }
    }

    /// Sekme kapaninca: bir sonraki acilista ilk olcum sifirdan baslasin.
    pub fn dinlen(&mut self) {
        if let Some(o) = &self.ortak {
            o.acik.store(false, std::sync::atomic::Ordering::Release);
        }
    }
}

#[derive(Default)]
struct Olcucu {
    onceki: Option<(u64, u64)>,
    sorgu: Option<(PDH_HQUERY, PDH_HCOUNTER)>,
    kartlar: Option<Vec<u32>>,
    pub son: Olcum,
    /// Son 60 saniyenin islemci kullanimi
    pub gecmis: Vec<f32>,
    son_baslatma: Option<std::time::Instant>,
    kart_sayac_yok: bool,
    nimbo_onceki: Option<(u64, std::time::Instant)>,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

impl Drop for Olcucu {
    fn drop(&mut self) {
        if let Some((q, _)) = self.sorgu.take() {
            unsafe {
                let _ = PdhCloseQuery(q);
            }
        }
        for h in self.kartlar.take().unwrap_or_default() {
            unsafe {
                D3DKMTCloseAdapter(&h);
            }
        }
    }
}

impl Olcucu {
    pub fn olc(&mut self) {
        let mut o = Olcum::default();
        // islemci
        unsafe {
            let (mut bos, mut cek, mut kul) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut bos), Some(&mut cek), Some(&mut kul)).is_ok() {
                let (b, t) = (ft(bos), ft(cek) + ft(kul));
                if let Some((ob, ot)) = self.onceki {
                    let dt = t.saturating_sub(ot);
                    if dt > 0 {
                        o.islemci = (1.0 - b.saturating_sub(ob) as f32 / dt as f32).clamp(0.0, 1.0) * 100.0;
                    }
                }
                self.onceki = Some((b, t));
            }
        }
        // bellek
        unsafe {
            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                let gb = 1024.0 * 1024.0 * 1024.0;
                o.bellek_toplam = m.ullTotalPhys as f32 / gb;
                o.bellek_kullanilan = (m.ullTotalPhys - m.ullAvailPhys) as f32 / gb;
            }
        }
        // Nimbo'nun kendisi
        unsafe {
            use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
            use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
            use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
            let p = GetCurrentProcess();
            let mut pm = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            if K32GetProcessMemoryInfo(p, &mut pm as *mut _ as *mut PROCESS_MEMORY_COUNTERS, pm.cb).as_bool() {
                o.nimbo_bellek = pm.PrivateUsage as f32 / (1024.0 * 1024.0);
            }
            let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u).is_ok() {
                let toplam = ft(k) + ft(u);
                let simdi = std::time::Instant::now();
                if let Some((ot, oz)) = self.nimbo_onceki {
                    let dt = simdi.duration_since(oz).as_secs_f64() * 1e7;
                    let mut si = SYSTEM_INFO::default();
                    GetSystemInfo(&mut si);
                    if dt > 0.0 {
                        o.nimbo_islemci = (toplam.saturating_sub(ot) as f64 / dt / si.dwNumberOfProcessors.max(1) as f64 * 100.0) as f32;
                    }
                }
                self.nimbo_onceki = Some((toplam, simdi));
            }
        }
        o.kart = self.kart_kullanim();
        o.kart_sicaklik = self.kart_sicaklik();
        o.islemci_sicaklik = self.islemci_sicaklik();
        self.son = o;
        self.gecmis.push(o.islemci);
        if self.gecmis.len() > 60 {
            self.gecmis.remove(0);
        }
    }

    /// Sekme kapaninca: bir sonraki acilista ilk olcum sifirdan baslasin.
    pub fn dinlen(&mut self) {
        self.onceki = None;
        self.nimbo_onceki = None;
    }

    /// Yardimcinin yazdigi son sicaklik (10 sn'den eskiyse yok sayilir).
    fn islemci_sicaklik(&mut self) -> Option<f32> {
        // yeni yardimci sicakligi yonetici-korumali Program Files\Nimbo'ya yazar; eski surum data klasorune yazardi: en tazesi okunur
        let mut adaylar = vec![crate::settings::veri_klasoru().join("temperature.txt")];
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            adaylar.insert(0, std::path::PathBuf::from(pf).join("Nimbo").join("temperature.txt"));
        }
        let en_taze = adaylar
            .into_iter()
            .filter_map(|y| {
                let g = std::fs::metadata(&y).and_then(|m| m.modified()).ok()?.elapsed().unwrap_or(std::time::Duration::ZERO);
                Some((g, y))
            })
            .min_by_key(|(g, _)| *g);
        let taze = en_taze.as_ref().is_some_and(|(g, _)| g.as_secs() < 10);
        let yol = en_taze.map(|(_, y)| y).unwrap_or_default();
        if taze {
            BASARISIZ.store(0, std::sync::atomic::Ordering::Relaxed);
        }
        if !taze {
            yardimci_baslat(&mut self.son_baslatma);
            return None;
        }
        std::fs::read_to_string(&yol).ok()?.trim().parse().ok()
    }

    fn kart_kullanim(&mut self) -> Option<f32> {
        unsafe {
            if self.kart_sayac_yok {
                return None;
            }
            if self.sorgu.is_none() {
                let mut q = PDH_HQUERY::default();
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                    return None;
                }
                let mut c = PDH_HCOUNTER::default();
                // Turkce Windows'ta sayac adlari cevrilmis olur: Ingilizce adla ekle
                if PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) != 0 {
                    // sayac yok: sorguyu kapat ve bir daha deneme
                    let _ = PdhCloseQuery(q);
                    self.kart_sayac_yok = true;
                    return None;
                }
                PdhCollectQueryData(q);
                self.sorgu = Some((q, c));
                return None; // ilk olcum iki ornek ister
            }
            let (q, c) = self.sorgu?;
            if PdhCollectQueryData(q) != 0 {
                return None;
            }
            let (mut boyut, mut adet) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut boyut, &mut adet, None);
            if boyut == 0 {
                return None;
            }
            let n = (boyut as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) + 1;
            let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(n);
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut boyut, &mut adet, Some(buf.as_mut_ptr())) != 0 {
                return None;
            }
            if adet as usize > n {
                return None;
            }
            buf.set_len(adet as usize);
            // sadece gecerli okumalar (CStatus 0 / 1); NaN ya da bozuk deger %NaN gostermesin
            let top: f64 = buf
                .iter()
                .filter(|i| i.FmtValue.CStatus == 0 || i.FmtValue.CStatus == 1)
                .map(|i| i.FmtValue.Anonymous.doubleValue)
                .filter(|v| v.is_finite())
                .sum();
            Some(top.clamp(0.0, 100.0) as f32)
        }
    }

    fn kart_sicaklik(&mut self) -> Option<f32> {
        unsafe {
            if self.kartlar.is_none() {
                let mut l = KmtListe { n: 0, p: std::ptr::null_mut() };
                if D3DKMTEnumAdapters2(&mut l) >= 0 && l.n > 0 {
                    let mut v = vec![KmtKart::default(); l.n as usize];
                    l.p = v.as_mut_ptr();
                    if D3DKMTEnumAdapters2(&mut l) >= 0 {
                        self.kartlar = Some(v.iter().take(l.n as usize).map(|k| k.h).collect());
                    }
                }
            }
            let mut en: Option<f32> = None;
            let mut sorgu_ok = false;
            if let Some(kartlar) = self.kartlar.as_ref() {
                for &h in kartlar {
                    let mut p = KartPerf::default();
                    let mut s = KmtSorgu {
                        h,
                        tur: KMTQAITYPE_ADAPTERPERFDATA,
                        veri: &mut p as *mut _ as *mut _,
                        boyut: size_of::<KartPerf>() as u32,
                    };
                    if D3DKMTQueryAdapterInfo(&mut s) >= 0 {
                        sorgu_ok = true;
                        if p.sicaklik > 0 && p.sicaklik < 1500 {
                            let t = p.sicaklik as f32 / 10.0;
                            en = Some(en.map_or(t, |e: f32| e.max(t)));
                        }
                    }
                }
                if !sorgu_ok && !kartlar.is_empty() {
                    for &h in kartlar {
                        let _ = D3DKMTCloseAdapter(&h);
                    }
                    self.kartlar = None;
                }
            }
            en
        }
    }
}

static BASARISIZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// "Nimbo Sicaklik" gorevini calistir (en fazla dakikada bir dener). Gorev yoksa sessizce gecer.
pub fn yardimci_baslat(son: &mut Option<std::time::Instant>) {
    // ise yaramazsa (gorev yok / calismiyor) aralik 1, 2, 4... en fazla 32 dakikaya uzar
    let n = BASARISIZ.fetch_add(0, std::sync::atomic::Ordering::Relaxed).min(5);
    if son.is_some_and(|z| z.elapsed().as_secs() < 60 << n) {
        return;
    }
    BASARISIZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *son = Some(std::time::Instant::now());
    use std::os::windows::process::CommandExt;
    let exe = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("schtasks.exe")).unwrap_or_else(|| "schtasks.exe".into());
    // gorev adi: kendi kurulumumuzda "Nimbo Sicaklik", yayin paketindeki setup-temperature.ps1'de "Nimbo Temperature"
    std::thread::spawn(move || {
        for ad in ["Nimbo Sicaklik", "Nimbo Temperature"] {
            let ok = std::process::Command::new(&exe)
                .args(["/run", "/tn", ad])
                .creation_flags(0x0800_0000) // pencere acma
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                break;
            }
        }
    });
}

#[derive(Clone, Debug)]
pub struct Gorev {
    pub pid: u32,
    pub hwnd: isize,
    pub ad: String,
    pub ram_mb: f32,
}

/// Gorunur penceresi olan acik uygulamalari toplam bellegiyle listeler (en cok RAM ustte).
pub fn gorevler_listele() -> Vec<Gorev> {
    use std::collections::HashMap;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId,
        IsWindowVisible, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn pencere_say(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
                return windows::core::BOOL(1);
            }
            if (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0) != 0 {
                return windows::core::BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid != GetCurrentProcessId() {
                let pencereler = &mut *(lp.0 as *mut Vec<(u32, isize)>);
                if !pencereler.iter().any(|&(p, _)| p == pid) {
                    pencereler.push((pid, hwnd.0 as isize));
                }
            }
            windows::core::BOOL(1)
        }
    }

    let mut pencereler: Vec<(u32, isize)> = Vec::new();
    let mut pid_exe: HashMap<u32, String> = HashMap::new();
    let mut exe_ram: HashMap<String, f32> = HashMap::new();

    unsafe {
        let _ = EnumWindows(Some(pencere_say), LPARAM(&mut pencereler as *mut _ as isize));
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut pe = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                    let tam = String::from_utf16_lossy(&pe.szExeFile[..n]);
                    let ad = tam.strip_suffix(".exe").or_else(|| tam.strip_suffix(".EXE")).unwrap_or(&tam).to_string();
                    let anahtar = ad.to_lowercase();
                    let mut mb = 0.0f32;
                    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pe.th32ProcessID) {
                        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                        if K32GetProcessMemoryInfo(h, &mut pmc, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).as_bool() {
                            mb = pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
                        }
                        let _ = CloseHandle(h);
                    }
                    *exe_ram.entry(anahtar).or_insert(0.0) += mb;
                    pid_exe.insert(pe.th32ProcessID, ad);
                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }

    let mut goruldu = std::collections::HashSet::new();
    let mut liste = Vec::new();
    for (pid, hwnd) in pencereler {
        let Some(ad) = pid_exe.get(&pid) else { continue };
        let k = ad.to_lowercase();
        if matches!(k.as_str(), "explorer" | "textinputhost" | "applicationframehost" | "shellexperiencehost" | "searchhost") {
            continue;
        }
        if !goruldu.insert(k.clone()) {
            continue;
        }
        let ram_mb = exe_ram.get(&k).copied().unwrap_or(0.0);
        liste.push(Gorev { pid, hwnd, ad: ad.clone(), ram_mb });
    }
    liste.sort_by(|a, b| b.ram_mb.partial_cmp(&a.ram_mb).unwrap_or(std::cmp::Ordering::Equal));
    liste.truncate(25);
    liste
}

pub fn gorev_kapat(pid: u32, hwnd: isize, zorla: bool) {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    unsafe {
        if zorla {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
        } else {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
