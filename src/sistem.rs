//! Sistem: islemci ve bellek kullanimi, ekran karti kullanimi ve sicakligi.
//! Sadece Sistem sekmesi acikken saniyede bir olculur; baska zaman hic calismaz.
//! Ekran karti sicakligi, Gorev Yoneticisi'nin kullandigi D3DKMT sorgusuyla okunur (yonetici izni gerekmez).
//! Islemci sicakligi: yonetici yetkisiyle calisan ada-sicaklik.exe (PawnIO) veri\sicaklik.txt'ye yazar;
//! burada sadece o dosya okunur. Yardimci calismiyorsa Gorev Zamanlayici'daki "Nimbo Sicaklik" gorevi baslatilir.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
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
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Olcum {
    pub islemci: f32,
    pub bellek_kullanilan: f32,
    pub bellek_toplam: f32,
    pub kart: Option<f32>,
    pub kart_sicaklik: Option<f32>,
    pub islemci_sicaklik: Option<f32>,
}

#[derive(Default)]
pub struct Sistem {
    onceki: Option<(u64, u64)>,
    sorgu: Option<(PDH_HQUERY, PDH_HCOUNTER)>,
    kartlar: Option<Vec<u32>>,
    pub son: Olcum,
    /// Son 60 saniyenin islemci kullanimi
    pub gecmis: Vec<f32>,
    son_baslatma: Option<std::time::Instant>,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

impl Sistem {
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
    }

    /// Yardimcinin yazdigi son sicaklik (10 sn'den eskiyse yok sayilir).
    fn islemci_sicaklik(&mut self) -> Option<f32> {
        let yol = crate::ayarlar::veri_klasoru().join("sicaklik.txt");
        let taze = std::fs::metadata(&yol)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|z| z.elapsed().ok())
            .is_some_and(|g| g.as_secs() < 10);
        if !taze {
            yardimci_baslat(&mut self.son_baslatma);
            return None;
        }
        std::fs::read_to_string(&yol).ok()?.trim().parse().ok()
    }

    fn kart_kullanim(&mut self) -> Option<f32> {
        unsafe {
            if self.sorgu.is_none() {
                let mut q = PDH_HQUERY::default();
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                    return None;
                }
                let mut c = PDH_HCOUNTER::default();
                // Turkce Windows'ta sayac adlari cevrilmis olur: Ingilizce adla ekle
                if PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) != 0 {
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
            buf.set_len(adet as usize);
            let top: f64 = buf.iter().map(|i| i.FmtValue.Anonymous.doubleValue).sum();
            Some(top.clamp(0.0, 100.0) as f32)
        }
    }

    fn kart_sicaklik(&mut self) -> Option<f32> {
        unsafe {
            if self.kartlar.is_none() {
                let mut l = KmtListe { n: 0, p: std::ptr::null_mut() };
                D3DKMTEnumAdapters2(&mut l);
                let mut v = vec![KmtKart::default(); l.n as usize];
                l.p = v.as_mut_ptr();
                let tamam = l.n > 0 && D3DKMTEnumAdapters2(&mut l) >= 0;
                self.kartlar = Some(if tamam { v.iter().take(l.n as usize).map(|k| k.h).collect() } else { Vec::new() });
            }
            let mut en: Option<f32> = None;
            for &h in self.kartlar.as_ref()? {
                let mut p = KartPerf::default();
                let mut s = KmtSorgu {
                    h,
                    tur: KMTQAITYPE_ADAPTERPERFDATA,
                    veri: &mut p as *mut _ as *mut _,
                    boyut: size_of::<KartPerf>() as u32,
                };
                if D3DKMTQueryAdapterInfo(&mut s) >= 0 && p.sicaklik > 0 && p.sicaklik < 1500 {
                    let t = p.sicaklik as f32 / 10.0;
                    en = Some(en.map_or(t, |e: f32| e.max(t)));
                }
            }
            en
        }
    }
}

/// "Nimbo Sicaklik" gorevini calistir (en fazla dakikada bir dener). Gorev yoksa sessizce gecer.
pub fn yardimci_baslat(son: &mut Option<std::time::Instant>) {
    if son.is_some_and(|z| z.elapsed().as_secs() < 60) {
        return;
    }
    *son = Some(std::time::Instant::now());
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("schtasks")
        .args(["/run", "/tn", "Nimbo Sicaklik"])
        .creation_flags(0x0800_0000) // pencere acma
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}
