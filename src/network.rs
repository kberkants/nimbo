//! Ag: anlik indirme / yukleme hizi (butun ag kartlarinin sayaclari, saniyede bir), internet baglantisi
//! (Windows'un kendi "internet var mi" bilgisi). Hicbir yere istek gondermez.

use crate::battery::kilit;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

#[derive(Clone, Debug, Default)]
pub struct AgDurum {
    /// bayt / saniye
    pub indirme: f64,
    pub yukleme: f64,
    /// son 60 sn: (indirme, yukleme)
    pub gecmis: VecDeque<(f64, f64)>,
    pub cevrimici: bool,
}

#[derive(Clone, Debug)]
pub enum AgOlay {
    Koptu,
    GeriGeldi { sure: Duration },
}

pub static AG: Mutex<AgDurum> = Mutex::new(AgDurum { indirme: 0.0, yukleme: 0.0, gecmis: VecDeque::new(), cevrimici: true });
pub static OLAYLAR: Mutex<Vec<AgOlay>> = Mutex::new(Vec::new());
/// Internet koptu/geldi bildirimi acik mi (kapaliyken internet durumu yoklanmaz)
pub static BILDIRIM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Sistem sekmesi acik mi (kapaliyken ag hizi sayaclari okunmaz)
pub static IZLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ISCI: Mutex<Option<std::thread::Thread>> = Mutex::new(None);

pub fn izle(acik: bool) {
    let onceki = IZLE.swap(acik, Ordering::Release);
    if acik && !onceki {
        uyandir();
    }
}

pub fn uyandir() {
    if let Some(t) = kilit(&ISCI).as_ref() {
        t.unpark();
    }
}
/// Uykudan uyaninca bu ana kadar (ms, baslangictan beri) kopma haberi verilmez
static SUSTUR: AtomicU64 = AtomicU64::new(0);

fn baslangic() -> &'static Instant {
    static B: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    B.get_or_init(Instant::now)
}

/// Bilgisayar uyandi: bir sure sahte kopma haberi verme.
pub fn uyandi() {
    SUSTUR.store(baslangic().elapsed().as_millis() as u64 + 15_000, Ordering::Relaxed);
}

/// Her calisan ag kartinin (InterfaceLuid -> (gelen, giden)) bayt sayaci.
fn sayac() -> Option<std::collections::HashMap<u64, (u64, u64)>> {
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() {
            return None;
        }
        // tablo 1 elemanlik dizi olarak tanimli ama NumEntries kadar uzar: dizi referansi olusturmadan ham gostericiyle oku
        let n = std::ptr::addr_of!((*t).NumEntries).read() as usize;
        let satirlar: &[MIB_IF_ROW2] = if n == 0 { &[] } else { std::slice::from_raw_parts(std::ptr::addr_of!((*t).Table).cast::<MIB_IF_ROW2>(), n) };
        let mut harita = std::collections::HashMap::new();
        for s in satirlar {
            // sadece gercek kartlar (sanal/filtre katmanlari ayni trafigi bir daha sayar)
            let donanim = s.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            let filtre = s.InterfaceAndOperStatusFlags._bitfield & 2 != 0;
            if donanim && !filtre && s.OperStatus == IfOperStatusUp && s.Type != 24 {
                harita.insert(s.InterfaceLuid.Value, (s.InOctets, s.OutOctets));
            }
        }
        FreeMibTable(t as *const _);
        Some(harita)
    }
}

fn internet_var() -> bool {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|p| p.GetNetworkConnectivityLevel())
        .map(|l| l == NetworkConnectivityLevel::InternetAccess || l == NetworkConnectivityLevel::ConstrainedInternetAccess)
        .unwrap_or(false)
}

pub fn baslat(haber: fn()) {
    let _ = baslangic();
    let tutamac = std::thread::Builder::new()
        .name("ag".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut onceki: Option<std::collections::HashMap<u64, (u64, u64)>> = None;
            let mut onceki_an = Instant::now();
            let mut cevrimici = internet_var();
            kilit(&AG).cevrimici = cevrimici;
            // farkli hal kac saniyedir suruyor (kisa dalgalanmalar sayilmaz)
            let mut farkli = 0u32;
            let mut koptu_an: Option<Instant> = None;
            let mut tur = 0u64;
            loop {
                let izle_acik = IZLE.load(Ordering::Acquire);
                let bildirim_acik = BILDIRIM.load(Ordering::Relaxed);
                if izle_acik {
                    std::thread::sleep(Duration::from_secs(1));
                    tur += 1;
                    let simdi = sayac();
                    let gecen = onceki_an.elapsed().as_secs_f64().max(0.2);
                    onceki_an = Instant::now();
                    let (mut ind, mut yuk) = (0.0, 0.0);
                    if let (Some(a), Some(b)) = (&onceki, &simdi) {
                        let (mut g_top, mut y_top) = (0u64, 0u64);
                        for (luid, &(g, y)) in b {
                            if let Some(&(og, oy)) = a.get(luid) {
                                g_top = g_top.saturating_add(g.saturating_sub(og));
                                y_top = y_top.saturating_add(y.saturating_sub(oy));
                            }
                        }
                        ind = g_top as f64 / gecen;
                        yuk = y_top as f64 / gecen;
                    }
                    onceki = simdi;
                    {
                        let mut d = kilit(&AG);
                        d.indirme = ind;
                        d.yukleme = yuk;
                        d.gecmis.push_back((ind, yuk));
                        while d.gecmis.len() > 60 {
                            d.gecmis.pop_front();
                        }
                    }
                } else {
                    onceki = None;
                    if bildirim_acik {
                        std::thread::park_timeout(Duration::from_secs(3));
                    } else {
                        std::thread::park();
                        onceki_an = Instant::now();
                        continue;
                    }
                    onceki_an = Instant::now();
                }
                let mut olay = None;
                // internet: Sistem sekmesinde 2 sn'de bir, bosta bildirim acikken 3 sn'de bir; 3 kez ust uste farkliysa degismis say
                if !izle_acik || tur % 2 == 0 {
                    let var = internet_var();
                    if var != cevrimici {
                        farkli += 1;
                        if farkli >= 3 {
                            farkli = 0;
                            cevrimici = var;
                            kilit(&AG).cevrimici = var;
                            let sessiz = (baslangic().elapsed().as_millis() as u64) < SUSTUR.load(Ordering::Relaxed);
                            if !var {
                                if !sessiz && bildirim_acik {
                                    koptu_an = Some(Instant::now());
                                    olay = Some(AgOlay::Koptu);
                                }
                            } else if let Some(k) = koptu_an.take() {
                                if !sessiz && bildirim_acik {
                                    olay = Some(AgOlay::GeriGeldi { sure: k.elapsed() });
                                }
                            }
                        }
                    } else {
                        farkli = 0;
                    }
                }
                // arayuzu sadece haber varsa uyandir; Sistem sekmesi kendi saniyelik yenilemesiyle okur
                if let Some(o) = olay {
                    kilit(&OLAYLAR).push(o);
                    haber();
                }
            }
        })
        .ok();
    if let Some(t) = tutamac {
        *kilit(&ISCI) = Some(t.thread().clone());
    }
}

/// 1536000 -> "1,5 MB/s"
pub fn hiz_yazi(b: f64) -> String {
    let (d, birim) = if b >= 1e9 {
        (b / 1e9, "GB/s")
    } else if b >= 1e6 {
        (b / 1e6, "MB/s")
    } else {
        (b / 1e3, "KB/s")
    };
    let s = if d >= 100.0 || birim == "KB/s" { format!("{d:.0}") } else { format!("{d:.1}") };
    format!("{} {birim}", crate::i18n::ondalik(s))
}

#[cfg(test)]
mod testler {
    #[test]
    fn yazilar() {
        assert_eq!(super::hiz_yazi(1_536_000.0), "1,5 MB/s");
        assert_eq!(super::hiz_yazi(800.0), "1 KB/s");
    }
}
