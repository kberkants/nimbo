//! Sag alttaki (saatin yanindaki) simgeler ve sag tik menusu.
//! Cihaz simgesi resimleri battery-hub'in assets/tray (koyu gorev cubugu) ve assets/tray-light
//! (acik gorev cubugu) klasorlerinden (MIT, bkz. icons/LICENSE-battery-hub.txt); exe'ye gomulu.

use crate::island::{Ekran, kisa_ad};
use crate::settings::{self, Ayarlar};
use crate::battery::{Cihaz, Hal};
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::{HSTRING, PWSTR};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

pub const SINIRLAR: [u8; 4] = [10, 15, 20, 30];

struct CihazSimgesi {
    id: String,
    resim: String,
    ipucu: String,
    simge: TrayIcon,
}

pub struct Tepsi {
    menu: Menu,
    ekran_alt: Submenu,
    ekran_ogeler: Vec<(String, CheckMenuItem)>,
    m_cizgi: CheckMenuItem,
    m_oyun: CheckMenuItem,
    m_baslangic: CheckMenuItem,
    sekme_ogeler: Vec<(&'static str, CheckMenuItem)>,
    simgeler: Vec<CihazSimgesi>,
    ana: Option<TrayIcon>,
    acik_tema: bool,
}

fn acik_tema() -> bool {
    settings::kayit_dword_oku_yol(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "SystemUsesLightTheme",
    ) == Some(1)
}

fn png_coz(veri: &[u8]) -> Option<Icon> {
    let mut d = png::Decoder::new(std::io::Cursor::new(veri));
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let bilgi = r.next_frame(&mut buf).ok()?;
    buf.truncate(bilgi.buffer_size());
    let rgba = match bilgi.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Icon::from_rgba(rgba, bilgi.width, bilgi.height).ok()
}

fn gomulu(ad: &str) -> Option<&'static [u8]> {
    SIMGELER.iter().find(|(a, _)| *a == ad).map(|(_, v)| *v)
}

/// battery-hub'in dosya adlari: tray-<tur>-<5'in kati>.png, -charging, -offline.
fn cihaz_resim_adi(c: &Cihaz, acik: bool) -> String {
    let klasor = if acik { "acik" } else { "koyu" };
    let tur = match c.tur {
        "headset" | "mouse" | "keyboard" => format!("-{}", c.tur),
        _ => String::new(),
    };
    let son = match c.hal {
        Hal::Kapali { .. } => "offline".to_string(),
        Hal::Acik { sarj: true, .. } => "charging".to_string(),
        Hal::Acik { seviye, .. } => ((((seviye.min(100) as u32) + 2) / 5) * 5).to_string(),
    };
    let ad = format!("{klasor}/tray{tur}-{son}.png");
    if gomulu(&ad).is_some() { ad } else { format!("{klasor}/tray-{son}.png") }
}

fn ipucu(c: &Cihaz) -> String {
    let ad = kisa_ad(c.ad);
    match c.hal {
        Hal::Acik { seviye, sarj: true } => crate::i18n::f("{ad}: {s}, şarj oluyor", &[("ad", ad), ("s", &crate::i18n::yuzde(seviye))]),
        Hal::Acik { seviye, .. } => format!("{ad}: {}", crate::i18n::yuzde(seviye)),
        Hal::Kapali { son: Some(s) } => crate::i18n::f("{ad}: kapalı ya da uykuda (son {s})", &[("ad", ad), ("s", &crate::i18n::yuzde(s))]),
        Hal::Kapali { son: None } => crate::i18n::f("{ad}: kapalı ya da uykuda", &[("ad", ad)]),
    }
}

/// Programin kendi simgesi: gorev cubugu rengine uygun kucuk bir serit (ada).
fn ana_resim(acik: bool) -> Option<Icon> {
    let n = 32usize;
    let mut v = vec![0u8; n * n * 4];
    let (r, g, b) = if acik { (20u8, 20u8, 22u8) } else { (245u8, 245u8, 245u8) };
    // 26x12'lik yuvarlak serit, ortada
    let (x0, y0, x1, y1, yc) = (3.0f32, 10.0f32, 29.0f32, 22.0f32, 6.0f32);
    for y in 0..n {
        for x in 0..n {
            // 4x4 ornekleyerek yumusak kenar
            let mut kap = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f32 + (sx as f32 + 0.5) / 4.0;
                    let py = y as f32 + (sy as f32 + 0.5) / 4.0;
                    let cx = px.clamp(x0 + yc, x1 - yc);
                    let cy = py.clamp(y0 + yc, y1 - yc);
                    if (px - cx).powi(2) + (py - cy).powi(2) <= yc * yc {
                        kap += 1;
                    }
                }
            }
            let i = (y * n + x) * 4;
            v[i] = r;
            v[i + 1] = g;
            v[i + 2] = b;
            v[i + 3] = (kap * 255 / 16) as u8;
        }
    }
    // ortada yesil bir nokta
    for y in 14..18 {
        for x in 22..26 {
            let i = (y * n + x) * 4;
            v[i] = 0x2f;
            v[i + 1] = 0xd6;
            v[i + 2] = 0xa0;
            v[i + 3] = 255;
        }
    }
    Icon::from_rgba(v, n as u32, n as u32).ok()
}

impl Tepsi {
    pub fn yeni(ayar: &Ayarlar, ekranlar: &[Ekran]) -> Tepsi {
        let menu = Menu::new();
        let ekran_alt = Submenu::new(crate::i18n::m("Ekran"), true);
        let kutu = |id: &str, ad: &'static str, acik: bool| CheckMenuItem::with_id(id, crate::i18n::m(ad), true, acik, None);
        let m_cizgi = kutu("cizgi", "Boştayken simge", ayar.ince_cizgi);
        let m_oyun = kutu("oyun", "Oyunda gizle", ayar.oyunda_gizle);
        let m_baslangic = kutu("baslangic", "Başlangıçta çalış", ayar.baslangicta);
        let sekme_alt = Submenu::new(crate::i18n::m("Sekmeler"), true);
        let mut sekme_ogeler = Vec::new();
        for s in crate::island::Sekme::HEPSI {
            let o = CheckMenuItem::with_id(
                format!("sekme:{}", s.kimlik()),
                s.ad(),
                true,
                !ayar.gizli_sekmeler.iter().any(|g| g == s.kimlik()),
                None,
            );
            let _ = sekme_alt.append(&o);
            sekme_ogeler.push((s.kimlik(), o));
        }
        let dil_alt = Submenu::new(format!("{} / Language", crate::i18n::m("Dil")), true);
        let sistem = CheckMenuItem::with_id("dil:", crate::i18n::m("Sistem dili"), true, ayar.dil.is_empty(), None);
        let _ = dil_alt.append(&sistem);
        let _ = dil_alt.append(&PredefinedMenuItem::separator());
        for (kod, ad) in crate::i18n::DILLER {
            let _ = dil_alt.append(&CheckMenuItem::with_id(format!("dil:{kod}"), ad, true, ayar.dil == kod, None));
        }
        let goster = MenuItem::with_id("goster", crate::i18n::m("Adayı göster"), true, None);
        let oku = MenuItem::with_id("oku", crate::i18n::m("Pilleri şimdi oku"), true, None);
        let cik = MenuItem::with_id("cik", crate::i18n::m("Çıkış"), true, None);
        let ayrac = PredefinedMenuItem::separator();
        let ayrac2 = PredefinedMenuItem::separator();
        let ayrac3 = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[
            &goster,
            &oku,
            &ayrac,
            &ekran_alt,
            &sekme_alt,
            &dil_alt,
            &PredefinedMenuItem::separator(),
            &m_cizgi,
            &m_oyun,
            &ayrac2,
            &m_baslangic,
            &ayrac3,
            &cik,
        ]);
        let mut t = Tepsi {
            menu,
            ekran_alt,
            ekran_ogeler: Vec::new(),
            m_cizgi,
            m_oyun,
            m_baslangic,
            sekme_ogeler,
            simgeler: Vec::new(),
            ana: None,
            acik_tema: acik_tema(),
        };
        t.ekranlari_kur(ayar, ekranlar);
        t
    }

    /// Ekran alt menusunu bagli ekranlara gore yeniden kurar.
    pub fn ekranlari_kur(&mut self, ayar: &Ayarlar, ekranlar: &[Ekran]) {
        for (_, o) in self.ekran_ogeler.drain(..) {
            let _ = self.ekran_alt.remove(&o);
        }
        let secili = ayar
            .ekran
            .clone()
            .filter(|a| ekranlar.iter().any(|e| &e.ad == a))
            .or_else(|| ekranlar.iter().find(|e| e.ana).map(|e| e.ad.clone()));
        for (i, e) in ekranlar.iter().enumerate() {
            let g = e.alan.right - e.alan.left;
            let y = e.alan.bottom - e.alan.top;
            let ana = if e.ana { format!(", {}", crate::i18n::m("ana")) } else { String::new() };
            let ad = format!("{}{ana}  ({g}×{y})", crate::i18n::f("Ekran {n}", &[("n", &(i + 1).to_string())]));
            let o = CheckMenuItem::with_id(format!("ekran:{}", e.ad), ad, true, secili.as_deref() == Some(&e.ad), None);
            let _ = self.ekran_alt.append(&o);
            self.ekran_ogeler.push((e.ad.clone(), o));
        }
    }

    /// Menudeki isaretleri ayarlarla esitler (Windows tiklayinca kendisi de degistiriyor).
    pub fn isaretleri_esitle(&self, ayar: &Ayarlar, ekranlar: &[Ekran]) {
        let secili = ayar
            .ekran
            .clone()
            .filter(|a| ekranlar.iter().any(|e| &e.ad == a))
            .or_else(|| ekranlar.iter().find(|e| e.ana).map(|e| e.ad.clone()));
        for (ad, o) in &self.ekran_ogeler {
            o.set_checked(secili.as_deref() == Some(ad));
        }
        self.m_cizgi.set_checked(ayar.ince_cizgi);
        self.m_oyun.set_checked(ayar.oyunda_gizle);
        self.m_baslangic.set_checked(ayar.baslangicta);
        for (k, o) in &self.sekme_ogeler {
            o.set_checked(!ayar.gizli_sekmeler.iter().any(|g| g == k));
        }
    }

    fn simge_kur(&self, id: &str, resim: Icon, ipucu: &str) -> Option<TrayIcon> {
        TrayIconBuilder::new()
            .with_id(id)
            .with_icon(resim)
            .with_tooltip(ipucu)
            .with_menu(Box::new(self.menu.clone()))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| settings::gunluk(&format!("simge kurulamadi ({id}): {e}")))
            .ok()
    }

    pub fn tema_degisti(&mut self) -> bool {
        let t = acik_tema();
        if t != self.acik_tema {
            self.acik_tema = t;
            // resimler yeniden secilsin
            for s in &mut self.simgeler {
                s.resim.clear();
            }
            self.ana = None;
            true
        } else {
            false
        }
    }

    /// Simgeleri cihazlarin son durumuna gore kurar. Yeni simge eklendiyse true doner.
    pub fn guncelle(&mut self, ayar: &Ayarlar, cihazlar: &[Cihaz]) -> bool {
        let mut yeni_var = false;
        let istenen: Vec<&Cihaz> = if ayar.sag_alt_simgeler { cihazlar.iter().collect() } else { Vec::new() };
        // artik olmayanlari kaldir (TrayIcon dusunce simge silinir)
        self.simgeler.retain(|s| istenen.iter().any(|c| format!("cihaz:{}", c.id) == s.id));
        for c in istenen {
            let id = format!("cihaz:{}", c.id);
            let resim = cihaz_resim_adi(c, self.acik_tema);
            let ip = ipucu(c);
            match self.simgeler.iter_mut().find(|s| s.id == id) {
                Some(s) => {
                    if s.resim != resim {
                        if let Some(r) = gomulu(&resim).and_then(png_coz) {
                            let _ = s.simge.set_icon(Some(r));
                        }
                        s.resim = resim;
                    }
                    if s.ipucu != ip {
                        let _ = s.simge.set_tooltip(Some(&ip));
                        s.ipucu = ip;
                    }
                }
                None => {
                    if let Some(r) = gomulu(&resim).and_then(png_coz) {
                        if let Some(simge) = self.simge_kur(&id, r, &ip) {
                            self.simgeler.push(CihazSimgesi { id, resim, ipucu: ip, simge });
                            yeni_var = true;
                        }
                    }
                }
            }
        }
        // Hic cihaz simgesi yoksa menuye ulasilabilsin diye programin kendi simgesi
        if self.simgeler.is_empty() {
            if self.ana.is_none() {
                // programin kendi simgesi (exe'ye gomulu); yoksa cizilen serit
                let r = Icon::from_resource(1, Some((32, 32))).ok().or_else(|| ana_resim(self.acik_tema));
                if let Some(r) = r {
                    self.ana = self.simge_kur("ana", r, "Nimbo");
                    yeni_var = true;
                }
            }
        } else {
            self.ana = None;
        }
        yeni_var
    }
}

/// Windows yeni simgeleri ^ okunun icine saklar. Bu exe'nin henuz karar verilmemis
/// (IsPromoted degeri olmayan) simgelerini disari cikarir; kullanicinin sonradan sakladiklarina dokunmaz.
pub fn simgeleri_one_al() {
    let exe = settings::exe_yolu().to_string_lossy().to_lowercase();
    unsafe {
        let mut kok = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(r"Control Panel\NotifyIconSettings"), None, KEY_READ, &mut kok)
            .is_err()
        {
            return;
        }
        let mut i = 0u32;
        loop {
            let mut ad = [0u16; 128];
            let mut boy = ad.len() as u32;
            if RegEnumKeyExW(kok, i, Some(PWSTR(ad.as_mut_ptr())), &mut boy, None, None, None, None).is_err() {
                break;
            }
            i += 1;
            let alt = String::from_utf16_lossy(&ad[..boy as usize]);
            let yol = format!(r"Control Panel\NotifyIconSettings\{alt}");
            let mut k = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(&yol), None, KEY_READ | KEY_SET_VALUE, &mut k).is_err() {
                continue;
            }
            let bizim = settings::kayit_yazi_oku(k, "ExecutablePath").is_some_and(|p| p.to_lowercase() == exe);
            if bizim && settings::kayit_dword_oku(k, "IsPromoted").is_none() {
                let bir = 1u32.to_le_bytes();
                let _ = RegSetValueExW(k, &HSTRING::from("IsPromoted"), None, REG_DWORD, Some(&bir));
                settings::gunluk(&format!("simge one alindi: {alt}"));
            }
            let _ = RegCloseKey(k);
        }
        let _ = RegCloseKey(kok);
    }
}
