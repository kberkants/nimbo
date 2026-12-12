//! Sag alttaki (saatin yanindaki) simgeler ve sag tik menusu.

use crate::island::Ekran;
use crate::settings::{self, Ayarlar};
use crate::battery::Cihaz;
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::{HSTRING, PWSTR};

pub const SINIRLAR: [u8; 4] = [10, 15, 20, 30];

pub struct Tepsi {
    menu: Menu,
    ekran_alt: Submenu,
    ekran_ogeler: Vec<(String, CheckMenuItem)>,
    m_cizgi: CheckMenuItem,
    m_oyun: CheckMenuItem,
    m_baslangic: CheckMenuItem,
    m_liste: CheckMenuItem,
    m_rahatsiz: CheckMenuItem,
    m_kisayol: CheckMenuItem,
    m_dislama: CheckMenuItem,
    mavi_oto_ogeler: Vec<(u8, CheckMenuItem)>,
    pano_sure_ogeler: Vec<(u32, CheckMenuItem)>,
    sekme_ogeler: Vec<(&'static str, CheckMenuItem)>,
    ana: Option<TrayIcon>,
    acik_tema: bool,
}

fn acik_tema() -> bool {
    settings::kayit_dword_oku_yol(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "SystemUsesLightTheme",
    ) == Some(1)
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
        let m_liste = kutu("liste", "Windows uygulama listesinde göster", ayar.uygulama_listesi);
        let m_kaldir = MenuItem::with_id("kaldir", crate::i18n::m("Nimbo'yu kaldır…"), true, None);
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
        let m_rahatsiz = kutu("rahatsiz", "Rahatsız etme (bildirimleri sustur)", ayar.rahatsiz);
        let m_kisayol = kutu("kisayollar", "Genel kısayollar (Ctrl+Alt+N/V/S/M/D)", ayar.kisayollar);
        let m_dislama = kutu("pano_dislama", "Parola yöneticilerinden kopyalananı kaydetme", ayar.pano_dislama);
        let mavi_alt = Submenu::new(crate::i18n::m("Mavi ışık otomatiği"), true);
        let mut mavi_oto_ogeler = Vec::new();
        for (v, ad) in [(0u8, "Kapalı"), (1, "Gün batımında aç"), (2, "Saat aralığında aç (21:00–07:00)")] {
            let o = CheckMenuItem::with_id(format!("mavi_oto:{v}"), crate::i18n::m(ad), true, ayar.mavi_oto == v, None);
            let _ = mavi_alt.append(&o);
            mavi_oto_ogeler.push((v, o));
        }
        let pano_alt = Submenu::new(crate::i18n::m("Pano"), true);
        let mut pano_sure_ogeler = Vec::new();
        for (v, ad) in [(0u32, "Geçmişi kendiliğinden silme"), (10, "10 dakika sonra sil"), (60, "1 saat sonra sil"), (480, "8 saat sonra sil")] {
            let o = CheckMenuItem::with_id(format!("pano_sure:{v}"), crate::i18n::m(ad), true, ayar.pano_sure_dk == v, None);
            let _ = pano_alt.append(&o);
            pano_sure_ogeler.push((v, o));
        }
        let _ = pano_alt.append(&PredefinedMenuItem::separator());
        let _ = pano_alt.append(&m_dislama);
        let m_hid = MenuItem::with_id("hid_tani", crate::i18n::m("Cihaz listesini dosyaya yaz"), true, None);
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
            &m_rahatsiz,
            &m_kisayol,
            &mavi_alt,
            &pano_alt,
            &m_hid,
            &ayrac2,
            &m_baslangic,
            &m_liste,
            &ayrac3,
            &m_kaldir,
            &cik,
        ]);
        let mut t = Tepsi {
            menu,
            ekran_alt,
            ekran_ogeler: Vec::new(),
            m_cizgi,
            m_oyun,
            m_baslangic,
            m_liste,
            m_rahatsiz,
            m_kisayol,
            m_dislama,
            mavi_oto_ogeler,
            pano_sure_ogeler,
            sekme_ogeler,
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
        self.m_liste.set_checked(ayar.uygulama_listesi);
        self.m_rahatsiz.set_checked(ayar.rahatsiz);
        self.m_kisayol.set_checked(ayar.kisayollar);
        self.m_dislama.set_checked(ayar.pano_dislama);
        for (v, o) in &self.mavi_oto_ogeler {
            o.set_checked(ayar.mavi_oto == *v);
        }
        for (v, o) in &self.pano_sure_ogeler {
            o.set_checked(ayar.pano_sure_dk == *v);
        }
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
            self.ana = None;
            true
        } else {
            false
        }
    }

    /// Tepsiye programin kendi simgesini koyar (menuye ulasmak icin). Yeni simge eklendiyse true doner.
    pub fn guncelle(&mut self, _ayar: &Ayarlar, _cihazlar: &[Cihaz]) -> bool {
        if self.ana.is_some() {
            return false;
        }
        // programin kendi simgesi (exe'ye gomulu); yoksa cizilen serit
        let r = Icon::from_resource(1, Some((32, 32))).ok().or_else(|| ana_resim(self.acik_tema));
        if let Some(r) = r {
            self.ana = self.simge_kur("ana", r, "Nimbo");
            return self.ana.is_some();
        }
        false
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
