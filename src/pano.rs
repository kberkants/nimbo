//! Pano gecmisi: son kopyalanan 50 yazi. Sabitlenenler listenin basinda, kullanicinin verdigi sirada durur. Sabitlenenler veri\pano.json'da saklanir, gerisi
//! program kapaninca silinir.

use crate::ayarlar::{gunluk, veri_klasoru};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const EN_FAZLA: usize = 50;
const EN_UZUN: usize = 20_000;

pub struct Oge {
    pub metin: String,
    pub sabit: bool,
    pub zaman: Instant,
}

pub struct Pano {
    pub ogeler: Vec<Oge>,
    /// Kendi koydugumuz yaziyi tekrar eklememek icin
    son_koydugumuz: Option<String>,
}

impl Pano {
    pub fn ac() -> Pano {
        let mut ogeler = Vec::new();
        if let Ok(m) = std::fs::read_to_string(veri_klasoru().join("pano.json")) {
            if let Ok(liste) = serde_json::from_str::<Vec<String>>(m.trim_start_matches('\u{feff}')) {
                for metin in liste {
                    ogeler.push(Oge { metin, sabit: true, zaman: Instant::now() });
                }
            }
        }
        Pano { ogeler, son_koydugumuz: None }
    }

    fn kaydet(&self) {
        let liste: Vec<&String> = self.ogeler.iter().filter(|o| o.sabit).map(|o| &o.metin).collect();
        if let Ok(m) = serde_json::to_string_pretty(&liste) {
            let gecici = veri_klasoru().join("pano.json.yeni");
            if std::fs::write(&gecici, m).is_ok() {
                let _ = std::fs::rename(&gecici, veri_klasoru().join("pano.json"));
            }
        }
    }

    /// WM_CLIPBOARDUPDATE geldiginde: panodaki yaziyi listenin basina al.
    pub fn degisti(&mut self, hwnd: HWND) -> bool {
        let Some(metin) = pano_oku(hwnd) else { return false };
        if self.son_koydugumuz.take().as_deref() == Some(metin.as_str()) {
            return false;
        }
        self.ekle(metin);
        true
    }

    /// Deneme kapisi: panoya dokunmadan listeye yazi ekle.
    pub fn deneme_ekle(&mut self, metin: &str) {
        self.ekle(metin.to_string());
    }

    fn ekle(&mut self, metin: String) {
        if metin.trim().is_empty() || metin.len() > EN_UZUN {
            return;
        }
        // sabitlenmis bir yazi tekrar kopyalandiysa yerinde kalir
        if let Some(i) = self.ogeler.iter().position(|o| o.metin == metin) {
            if self.ogeler[i].sabit {
                self.ogeler[i].zaman = Instant::now();
                return;
            }
            self.ogeler.remove(i);
        }
        // yeni yazi sabitlenenlerin hemen altina girer
        let yer = self.sabit_sayisi();
        self.ogeler.insert(yer, Oge { metin, sabit: false, zaman: Instant::now() });
        // sabit olmayanlar 20'yi gecmesin
        let mut say = 0;
        self.ogeler.retain(|o| {
            if o.sabit {
                return true;
            }
            say += 1;
            say <= EN_FAZLA
        });
    }

    /// Tiklanan ogeyi tekrar panoya koyar; liste oldugu gibi kalir (oge yerinden oynamaz).
    pub fn kopyala(&mut self, i: usize, hwnd: HWND) -> bool {
        let Some(o) = self.ogeler.get(i) else { return false };
        let metin = o.metin.clone();
        if pano_yaz(hwnd, &metin) {
            self.son_koydugumuz = Some(metin);
            return true;
        }
        false
    }

    /// Tek bir ogeyi siler.
    pub fn sil(&mut self, i: usize) {
        if i < self.ogeler.len() {
            let o = self.ogeler.remove(i);
            if o.sabit {
                self.kaydet();
            }
        }
    }

    pub fn sabit_sayisi(&self) -> usize {
        self.ogeler.iter().take_while(|o| o.sabit).count()
    }

    /// Sabitle: sabitlenenlerin sonuna tasinir. Sabitlikten cikar: sabitsizlerin basina tasinir.
    pub fn sabitle(&mut self, i: usize) {
        if i >= self.ogeler.len() {
            return;
        }
        let mut o = self.ogeler.remove(i);
        o.sabit = !o.sabit;
        let yer = self.sabit_sayisi();
        self.ogeler.insert(yer, o);
        self.kaydet();
    }

    /// Sabitlenmis bir ogeyi baska bir sabit yere tasi (surukleme sirasinda; kaydetmez).
    pub fn tasi(&mut self, i: usize, hedef: usize) -> usize {
        let n = self.sabit_sayisi();
        if i >= n || n == 0 {
            return i;
        }
        let hedef = hedef.min(n - 1);
        if hedef != i {
            let o = self.ogeler.remove(i);
            self.ogeler.insert(hedef, o);
        }
        hedef
    }

    pub fn sirayi_kaydet(&self) {
        self.kaydet();
    }

    /// Hepsini siler, sabitlenenler dahil.
    pub fn sifirla(&mut self) {
        let sabit_vardi = self.ogeler.iter().any(|o| o.sabit);
        self.ogeler.clear();
        if sabit_vardi {
            self.kaydet();
        }
        gunluk("pano sifirlandi");
    }
}

/// "2 dk", "1 sa" gibi.
pub fn ne_zaman(z: Instant) -> String {
    let s = z.elapsed();
    if s < Duration::from_secs(60) {
        crate::dil::m("şimdi").into()
    } else if s < Duration::from_secs(3600) {
        crate::dil::f("{n} dk", &[("n", &(s.as_secs() / 60).to_string())])
    } else if s < Duration::from_secs(86400) {
        crate::dil::f("{n} sa", &[("n", &(s.as_secs() / 3600).to_string())])
    } else {
        crate::dil::f("{n} gün", &[("n", &(s.as_secs() / 86400).to_string())])
    }
}

fn pano_ac(hwnd: HWND) -> bool {
    // Baska bir program panoyu tutuyor olabilir: birkac kez dene
    for _ in 0..5 {
        if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}

fn pano_oku(hwnd: HWND) -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err() || !pano_ac(hwnd) {
            return None;
        }
        let mut sonuc = None;
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT.0 as u32) {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if !p.is_null() {
                let en_fazla = GlobalSize(g) / 2;
                let mut n = 0;
                while n < en_fazla && *p.add(n) != 0 {
                    n += 1;
                }
                sonuc = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        sonuc
    }
}

fn pano_yaz(hwnd: HWND, metin: &str) -> bool {
    let w: Vec<u16> = metin.encode_utf16().chain(Some(0)).collect();
    unsafe {
        if !pano_ac(hwnd) {
            return false;
        }
        let _ = EmptyClipboard();
        let mut tamam = false;
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) {
            let p = GlobalLock(g) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                let _ = GlobalUnlock(g);
                tamam = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(g.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
        tamam
    }
}
