//! Pano gecmisi: son kopyalanan 50 yazi. Sabitlenenler listenin basinda, kullanicinin verdigi sirada durur. Sabitlenenler data\clipboard.json'da saklanir, gerisi
//! program kapaninca silinir.

use crate::settings::{gunluk, veri_klasoru};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::Foundation::GlobalFree;
use windows::core::w;
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};

const EN_FAZLA: usize = 50;
const EN_UZUN: usize = 20_000;

pub struct Oge {
    pub metin: String,
    pub sabit: bool,
    pub zaman: Instant,
    /// Resimse: tam boy dosyada (data\clipboard-images), bellekte sadece kucuk onizleme
    pub resim: Option<Resim>,
}

pub const KUCUK_G: u32 = 68;
pub const KUCUK_Y: u32 = 40;
const EN_BUYUK_RESIM: usize = 48 * 1024 * 1024;

pub struct Resim {
    pub dosya: std::path::PathBuf,
    /// KUCUK_G x KUCUK_Y, BGRA
    pub kucuk: Vec<u8>,
    pub(crate) hash: u64,
    /// Sabitlenmis resim dosyasi uygulama kapaninca silinmez
    pub(crate) kalici: bool,
}

impl Resim {
    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn buyuk_onizleme(&self, max_g: u32, max_y: u32) -> Option<(u32, u32, Vec<u8>)> {
        let d = std::fs::read(&self.dosya).ok()?;
        dib_olcekle(&d, max_g, max_y)
    }
}

impl Drop for Resim {
    fn drop(&mut self) {
        if !self.kalici {
            let _ = std::fs::remove_file(&self.dosya);
        }
    }
}

fn resim_klasoru() -> std::path::PathBuf {
    veri_klasoru().join("clipboard-images")
}

pub struct Pano {
    pub ogeler: Vec<Oge>,
    /// Kendi koydugumuz yaziyi tekrar eklememek icin
    son_koydugumuz: Option<String>,
    son_resim: Option<u64>,
    /// En fazla kac resim tutulur (0 = resimler kapali)
    pub resim_siniri: usize,
    yazma_koruma: bool,
}

impl Pano {
    pub fn ac() -> Pano {
        let yol = veri_klasoru().join("clipboard.json");
        let mut yazma_koruma = false;
        let mut ogeler = Vec::new();
        let mut korunacak = Vec::new();
        let klasor = resim_klasoru();
        match std::fs::read_to_string(&yol) {
            Ok(m) => match serde_json::from_str::<Vec<String>>(m.trim_start_matches('\u{feff}')) {
                Ok(liste) => {
                    for metin in liste {
                        let p = std::path::PathBuf::from(&metin);
                        if p.parent() == Some(klasor.as_path()) {
                            if p.exists() {
                                if let Some(o) = resim_yukle(p.clone()) {
                                    korunacak.push(p);
                                    ogeler.push(o);
                                }
                            }
                        } else {
                            ogeler.push(Oge { metin, sabit: true, zaman: Instant::now(), resim: None });
                        }
                    }
                }
                Err(e) => {
                    gunluk(&format!("clipboard.json bozuk, varsayilanlar kullaniliyor: {e}"));
                    if std::fs::copy(&yol, yol.with_extension("json.bozuk")).is_err() {
                        yazma_koruma = true;
                    }
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                gunluk(&format!("clipboard.json okunamadi, uzerine yazilmayacak: {e}"));
                yazma_koruma = true;
            }
        }
        // onceki oturumdan kalan, sabitlenmemis resim dosyalari
        if let Ok(d) = std::fs::read_dir(&klasor) {
            for e in d.flatten() {
                let p = e.path();
                if !korunacak.contains(&p) {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        Pano { ogeler, son_koydugumuz: None, son_resim: None, resim_siniri: 5, yazma_koruma }
    }

    /// Sabitlenmemis ogelerden `dk` dakikadan eski olanlari sil (resimlerin dosyasi da silinir). Bir sey silindiyse true.
    pub fn suresi_dolanlari_at(&mut self, dk: u32) -> bool {
        if dk == 0 {
            return false;
        }
        let sinir = std::time::Duration::from_secs(dk as u64 * 60);
        let once = self.ogeler.len();
        self.ogeler.retain(|o| o.sabit || o.zaman.elapsed() < sinir);
        self.ogeler.len() != once
    }

    fn kaydet(&self) {
        if self.yazma_koruma {
            return;
        }
        let liste: Vec<String> = self
            .ogeler
            .iter()
            .filter(|o| o.sabit)
            .map(|o| o.resim.as_ref().map_or_else(|| o.metin.clone(), |r| r.dosya.to_string_lossy().into_owned()))
            .collect();
        if let Ok(m) = serde_json::to_string_pretty(&liste) {
            let gecici = veri_klasoru().join("clipboard.json.yeni");
            if std::fs::write(&gecici, m).is_ok() {
                crate::settings::yer_degistir(&gecici, &veri_klasoru().join("clipboard.json"));
            }
        }
    }

    /// WM_CLIPBOARDUPDATE geldiginde: panodaki yaziyi listenin basina al.
    pub fn degisti(&mut self, hwnd: HWND, dislanan: &[String]) -> bool {
        if !dislanan.is_empty() && kopyalayan_dislanmis(dislanan) {
            return false;
        }
        let Some(metin) = pano_oku(hwnd) else {
            return self.resim_degisti(hwnd);
        };
        self.son_resim = None;
        if self.son_koydugumuz.take().as_deref() == Some(metin.as_str()) {
            return false;
        }
        self.ekle(metin)
    }

    /// Deneme kapisi: panoya dokunmadan listeye yazi ekle.
    #[allow(dead_code)]
    pub fn deneme_ekle(&mut self, metin: &str) {
        self.ekle(metin.to_string());
    }

    fn ekle(&mut self, metin: String) -> bool {
        if metin.trim().is_empty() || metin.len() > EN_UZUN {
            return false;
        }
        // sabitlenmis bir yazi tekrar kopyalandiysa yerinde kalir
        if let Some(i) = self.ogeler.iter().position(|o| o.resim.is_none() && o.metin == metin) {
            if self.ogeler[i].sabit {
                self.ogeler[i].zaman = Instant::now();
                return true;
            }
            self.ogeler.remove(i);
        }
        // yeni yazi sabitlenenlerin hemen altina girer
        let yer = self.sabit_sayisi();
        self.ogeler.insert(yer, Oge { metin, sabit: false, zaman: Instant::now(), resim: None });
        // sabit olmayanlar 20'yi gecmesin
        let mut say = 0;
        self.ogeler.retain(|o| {
            if o.sabit {
                return true;
            }
            say += 1;
            say <= EN_FAZLA
        });
        true
    }

    /// Panoda yazi yok: resim varsa listeye ekle.
    fn resim_degisti(&mut self, hwnd: HWND) -> bool {
        self.son_koydugumuz = None;
        if self.resim_siniri == 0 {
            return false;
        }
        let Some(dib) = resim_oku(hwnd) else { return false };
        let Some((en, boy, kucuk)) = dib_kucult(&dib) else { return false };
        let hash = resim_hash(&dib);
        if self.son_resim.take() == Some(hash) {
            return false;
        }
        // ayni resim zaten varsa eskisi gider, yenisi basa gelir
        if let Some(i) = self.ogeler.iter().position(|o| o.resim.as_ref().is_some_and(|r| r.hash == hash)) {
            if self.ogeler[i].sabit {
                self.ogeler[i].zaman = Instant::now();
                return true;
            }
            self.ogeler.remove(i);
        }
        let klasor = resim_klasoru();
        let _ = std::fs::create_dir_all(&klasor);
        let ad = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dosya = klasor.join(format!("{ad}.bmp"));
        let mut b = Vec::with_capacity(14 + dib.len());
        b.extend_from_slice(b"BM");
        b.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(14 + dib_piksel_basi(&dib).unwrap_or(40) as u32).to_le_bytes());
        b.extend_from_slice(&dib);
        if std::fs::write(&dosya, b).is_err() {
            return false;
        }
        let yer = self.sabit_sayisi();
        self.ogeler.insert(
            yer,
            Oge { metin: crate::i18n::f("Resim {en}×{boy}", &[("en", &en.to_string()), ("boy", &boy.to_string())]), sabit: false, zaman: Instant::now(), resim: Some(Resim { dosya, kucuk, hash, kalici: false }) },
        );
        // sabit olmayan resimler sinirda kalsin (en eskiler gider)
        let mut say = 0;
        let sinir = self.resim_siniri;
        self.ogeler.retain(|o| {
            if o.sabit || o.resim.is_none() {
                return true;
            }
            say += 1;
            say <= sinir
        });
        true
    }

    /// Verilen metni panoya yazar (notlar vb. disaridan kopyalama icin).
    pub fn metin_kopyala(&mut self, hwnd: HWND, metin: &str) -> bool {
        if pano_yaz(hwnd, metin) {
            self.son_koydugumuz = Some(metin.to_string());
            return true;
        }
        false
    }

    /// Tiklanan ogeyi tekrar panoya koyar; liste oldugu gibi kalir (oge yerinden oynamaz).
    pub fn kopyala(&mut self, i: usize, hwnd: HWND) -> bool {
        let Some(o) = self.ogeler.get(i) else { return false };
        if let Some(r) = &o.resim {
            let hash = r.hash;
            let Ok(b) = std::fs::read(&r.dosya) else { return false };
            if b.len() > 14 && resim_yaz(hwnd, &b[14..]) {
                self.son_resim = Some(hash);
                return true;
            }
            return false;
        }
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
            let mut o = self.ogeler.remove(i);
            if let Some(r) = o.resim.as_mut() {
                r.kalici = false;
            }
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
        if let Some(r) = o.resim.as_mut() {
            r.kalici = o.sabit;
        }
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
        for o in &mut self.ogeler {
            if let Some(r) = o.resim.as_mut() {
                r.kalici = false;
            }
        }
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
        crate::i18n::m("şimdi").into()
    } else if s < Duration::from_secs(3600) {
        crate::i18n::f("{n} dk", &[("n", &(s.as_secs() / 60).to_string())])
    } else if s < Duration::from_secs(86400) {
        crate::i18n::f("{n} sa", &[("n", &(s.as_secs() / 3600).to_string())])
    } else {
        crate::i18n::f("{n} gün", &[("n", &(s.as_secs() / 86400).to_string())])
    }
}

fn resim_hash(dib: &[u8]) -> u64 {
    dib.iter().step_by((dib.len() / 4096).max(1)).fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3)) ^ dib.len() as u64
}

fn resim_yukle(dosya: std::path::PathBuf) -> Option<Oge> {
    let b = std::fs::read(&dosya).ok()?;
    if b.len() <= 14 {
        return None;
    }
    let dib = &b[14..];
    let (en, boy, kucuk) = dib_kucult(dib)?;
    Some(Oge {
        metin: crate::i18n::f("Resim {en}×{boy}", &[("en", &en.to_string()), ("boy", &boy.to_string())]),
        sabit: true,
        zaman: Instant::now(),
        resim: Some(Resim { dosya, kucuk, hash: resim_hash(dib), kalici: true }),
    })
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

/// Sifre yoneticileri ve benzeri programlar kopyaladiklari seyin gecmise alinmamasini bu iki bicimle isteyebilir.
fn gizli_kopya(hwnd: HWND) -> bool {
    unsafe {
        let dislanan = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if dislanan != 0 && IsClipboardFormatAvailable(dislanan).is_ok() {
            return true;
        }
        let gecmis = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if gecmis != 0 && IsClipboardFormatAvailable(gecmis).is_ok() {
            if !pano_ac(hwnd) {
                // okunamadi: guvenli taraf, gizli say (parola yoneticisinden gelmis olabilir)
                return true;
            }
            let mut yasak = false;
            if let Ok(h) = GetClipboardData(gecmis) {
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u32;
                if !p.is_null() {
                    // 0 = geçmişe alma
                    yasak = GlobalSize(g) >= 4 && *p == 0;
                    let _ = GlobalUnlock(g);
                }
            }
            let _ = CloseClipboard();
            return yasak;
        }
        false
    }
}

/// Panoya son yazan programin exe adi dislama listesinde mi (parola yoneticisi gibi)?
fn kopyalayan_dislanmis(liste: &[String]) -> bool {
    use windows::Win32::System::DataExchange::GetClipboardOwner;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        let Ok(sahip) = GetClipboardOwner() else { return false };
        let mut pid = 0u32;
        GetWindowThreadProcessId(sahip, Some(&mut pid));
        if pid == 0 {
            return false;
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut tampon = [0u16; 520];
        let mut n = tampon.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(tampon.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if !ok {
            return false;
        }
        let yol = String::from_utf16_lossy(&tampon[..n as usize]).to_lowercase();
        let exe = yol.rsplit(['\\', '/']).next().unwrap_or("");
        liste.iter().any(|d| d.trim().eq_ignore_ascii_case(exe))
    }
}

fn pano_oku(hwnd: HWND) -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err() || gizli_kopya(hwnd) || !pano_ac(hwnd) {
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
            if !tamam {
                // pano sahiplenmediyse bellek bizde kalir
                let _ = GlobalFree(Some(g));
            }
        }
        let _ = CloseClipboard();
        tamam
    }
}

/// DIB'in piksel verisinin basladigi yer (baslik + renk maskeleri + palet).
fn dib_piksel_basi(d: &[u8]) -> Option<usize> {
    if d.len() < 40 {
        return None;
    }
    let u = |o: usize| u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
    let boyut = u(0) as usize;
    if boyut < 40 || boyut > d.len() {
        return None;
    }
    let sikistirma = u(16);
    let renkler = u(32) as usize;
    let ek = if sikistirma == 3 && boyut == 40 { 12 } else { 0 };
    boyut.checked_add(ek)?.checked_add(renkler.checked_mul(4)?)
}

/// 24 ve 32 bit DIB'ten en-boy oranini koruyarak `max_g x max_y` icine sigan BGRA onizleme uretir.
pub fn dib_olcekle(d: &[u8], max_g: u32, max_y: u32) -> Option<(u32, u32, Vec<u8>)> {
    let bas = dib_piksel_basi(d)?;
    let u = |o: usize| u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
    let (g, y) = (u(4) as i32, u(8) as i32);
    let bit = u16::from_le_bytes([d[14], d[15]]) as usize;
    let sikistirma = u(16);
    if g <= 0 || y == 0 || !(bit == 24 || bit == 32) || !(sikistirma == 0 || sikistirma == 3) || max_g == 0 || max_y == 0 {
        return None;
    }
    let (g, ust_alt, yuk) = (g as usize, y < 0, y.unsigned_abs() as usize);
    let adim = g.checked_mul(bit)?.div_ceil(32).checked_mul(4)?;
    if bas.checked_add(adim.checked_mul(yuk)?)? > d.len() {
        return None;
    }
    let olcek = (max_g as f32 / g as f32).min(max_y as f32 / yuk as f32).min(1.0);
    let og = ((g as f32 * olcek).round() as u32).max(1);
    let oy = ((yuk as f32 * olcek).round() as u32).max(1);
    let bayt = bit / 8;
    let mut cikti = vec![255u8; (og * oy * 4) as usize];
    for ty in 0..oy {
        for tx in 0..og {
            let (mut t, mut n) = ([0u32; 3], 0u32);
            for sy_i in 0..3 {
                for sx_i in 0..3 {
                    let sx = ((tx as f32 + (sx_i as f32 + 0.5) / 3.0) * g as f32 / og as f32) as usize;
                    let sy = ((ty as f32 + (sy_i as f32 + 0.5) / 3.0) * yuk as f32 / oy as f32) as usize;
                    let (sx, sy) = (sx.min(g - 1), sy.min(yuk - 1));
                    let satir = if ust_alt { sy } else { yuk - 1 - sy };
                    let p = bas + satir * adim + sx * bayt;
                    t[0] += d[p] as u32;
                    t[1] += d[p + 1] as u32;
                    t[2] += d[p + 2] as u32;
                    n += 1;
                }
            }
            let o = ((ty * og + tx) * 4) as usize;
            cikti[o] = (t[0] / n) as u8;
            cikti[o + 1] = (t[1] / n) as u8;
            cikti[o + 2] = (t[2] / n) as u8;
        }
    }
    Some((og, oy, cikti))
}

/// 24 ve 32 bit DIB'ten (en, boy, KUCUK_G x KUCUK_Y BGRA onizleme): ortadan kirpilarak sigdirilir.
fn dib_kucult(d: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let bas = dib_piksel_basi(d)?;
    let u = |o: usize| u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
    let (g, y) = (u(4) as i32, u(8) as i32);
    let bit = u16::from_le_bytes([d[14], d[15]]) as usize;
    let sikistirma = u(16);
    if g <= 0 || y == 0 || !(bit == 24 || bit == 32) || !(sikistirma == 0 || sikistirma == 3) {
        return None;
    }
    let (g, ust_alt, yuk) = (g as usize, y < 0, y.unsigned_abs() as usize);
    let adim = g.checked_mul(bit)?.div_ceil(32).checked_mul(4)?;
    if bas.checked_add(adim.checked_mul(yuk)?)? > d.len() {
        return None;
    }
    let bayt = bit / 8;
    let olcek = (KUCUK_G as f32 / g as f32).max(KUCUK_Y as f32 / yuk as f32);
    let mut cikti = vec![255u8; (KUCUK_G * KUCUK_Y * 4) as usize];
    let (mx, my) = (g as f32 / 2.0, yuk as f32 / 2.0);
    for ty in 0..KUCUK_Y {
        for tx in 0..KUCUK_G {
            let (mut t, mut n) = ([0u32; 3], 0u32);
            for oy in 0..3 {
                for ox in 0..3 {
                    let sx = mx + (tx as f32 + (ox as f32 + 0.5) / 3.0 - KUCUK_G as f32 / 2.0) / olcek;
                    let sy = my + (ty as f32 + (oy as f32 + 0.5) / 3.0 - KUCUK_Y as f32 / 2.0) / olcek;
                    let (sx, sy) = ((sx as usize).min(g - 1), (sy as usize).min(yuk - 1));
                    let satir = if ust_alt { sy } else { yuk - 1 - sy };
                    let p = bas + satir * adim + sx * bayt;
                    t[0] += d[p] as u32;
                    t[1] += d[p + 1] as u32;
                    t[2] += d[p + 2] as u32;
                    n += 1;
                }
            }
            let o = ((ty * KUCUK_G + tx) * 4) as usize;
            cikti[o] = (t[0] / n) as u8;
            cikti[o + 1] = (t[1] / n) as u8;
            cikti[o + 2] = (t[2] / n) as u8;
        }
    }
    Some((g as u32, yuk as u32, cikti))
}

fn resim_oku(hwnd: HWND) -> Option<Vec<u8>> {
    unsafe {
        if IsClipboardFormatAvailable(CF_DIB.0 as u32).is_err() || gizli_kopya(hwnd) || !pano_ac(hwnd) {
            return None;
        }
        let mut sonuc = None;
        if let Ok(h) = GetClipboardData(CF_DIB.0 as u32) {
            let g = HGLOBAL(h.0);
            let boy = GlobalSize(g);
            let p = GlobalLock(g) as *const u8;
            if !p.is_null() && boy > 40 && boy <= EN_BUYUK_RESIM {
                sonuc = Some(std::slice::from_raw_parts(p, boy).to_vec());
            }
            if !p.is_null() {
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        sonuc
    }
}

fn resim_yaz(hwnd: HWND, dib: &[u8]) -> bool {
    unsafe {
        if !pano_ac(hwnd) {
            return false;
        }
        let _ = EmptyClipboard();
        let mut tamam = false;
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) {
            let p = GlobalLock(g) as *mut u8;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(dib.as_ptr(), p, dib.len());
                let _ = GlobalUnlock(g);
                tamam = SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(g.0))).is_ok();
            }
            if !tamam {
                let _ = GlobalFree(Some(g));
            }
        }
        let _ = CloseClipboard();
        tamam
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dib_olcekle_en_boy_orani() {
        // 200x100 32-bit DIB -> max 100x100 icinde 100x50 olmali
        let mut d = vec![0u8; 40 + 200 * 100 * 4];
        d[0..4].copy_from_slice(&40u32.to_le_bytes());
        d[4..8].copy_from_slice(&200i32.to_le_bytes());
        d[8..12].copy_from_slice(&100i32.to_le_bytes());
        d[12..14].copy_from_slice(&1u16.to_le_bytes());
        d[14..16].copy_from_slice(&32u16.to_le_bytes());
        let (og, oy, px) = dib_olcekle(&d, 100, 100).unwrap();
        assert_eq!((og, oy), (100, 50));
        assert_eq!(px.len(), 100 * 50 * 4);
        assert!(dib_olcekle(&d[..20], 100, 100).is_none());
    }
}
