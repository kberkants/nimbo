//! Dosya rafi: dosyayi adanin ustune birakirsin, burada yolu durur; sonra istedigin yere surukleyip alirsin.
//! Dosyalar yerinde kalir (kopyalanmaz), raf sadece kisayol gibi tutar.

use crate::settings::{gunluk, veri_klasoru};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, LPARAM, POINTL, S_OK, WPARAM};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget,
    IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{BHID_DataObject, DragQueryFileW, HDROP, IShellItem, IShellItemArray, SHCreateItemFromParsingName, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{BOOL, HRESULT, PCWSTR, Ref, Result, implement};

pub const EN_FAZLA: usize = 5;

/// Pencereye giden haber: wParam 1 = dosya adanin ustunde, 2 = birakildi, 3 = vazgecildi, 4 = surukleniyor
pub const WM_RAF: u32 = 0x8000 + 12;
/// Suruklenen dosyanin ekrandaki X koordinati (fiziksel piksel)
pub static SURUKLE_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

pub struct Raf {
    pub dosyalar: Vec<PathBuf>,
    yazma_koruma: bool,
}

impl Raf {
    pub fn ac() -> Raf {
        let yol = veri_klasoru().join("shelf.json");
        let mut yazma_koruma = false;
        let mut dosyalar = Vec::new();
        match std::fs::read_to_string(&yol) {
            Ok(m) => match serde_json::from_str::<Vec<PathBuf>>(m.trim_start_matches('\u{feff}')) {
                Ok(liste) => dosyalar = liste,
                Err(e) => {
                    gunluk(&format!("shelf.json bozuk, varsayilanlar kullaniliyor: {e}"));
                    if std::fs::copy(&yol, yol.with_extension("json.bozuk")).is_err() {
                        yazma_koruma = true;
                    }
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                gunluk(&format!("shelf.json okunamadi, uzerine yazilmayacak: {e}"));
                yazma_koruma = true;
            }
        }
        let mut r = Raf { dosyalar, yazma_koruma };
        r.olmayanlari_at();
        r
    }

    fn kaydet(&self) {
        if self.yazma_koruma {
            return;
        }
        if let Ok(m) = serde_json::to_string_pretty(&self.dosyalar) {
            let gecici = veri_klasoru().join("shelf.json.yeni");
            if std::fs::write(&gecici, m).is_ok() {
                crate::settings::yer_degistir(&gecici, &veri_klasoru().join("shelf.json"));
            }
        }
    }

    /// Silinmis ya da tasinmis dosyalar raftan duser; koku (cikarilmis USB/ag surucusu) yoksa kayit kalir.
    pub fn olmayanlari_at(&mut self) {
        let once = self.dosyalar.len();
        self.dosyalar.retain(|p| {
            if p.exists() {
                return true;
            }
            let Some(kok) = p.ancestors().last() else { return true };
            kok.as_os_str().is_empty() || !kok.exists()
        });
        if self.dosyalar.len() != once {
            self.kaydet();
        }
    }

    pub fn ekle(&mut self, yeni: Vec<PathBuf>) {
        for p in yeni {
            self.dosyalar.retain(|d| d != &p);
            self.dosyalar.insert(0, p);
        }
        self.dosyalar.truncate(EN_FAZLA);
        self.kaydet();
    }

    pub fn sil(&mut self, i: usize) {
        if i < self.dosyalar.len() {
            self.dosyalar.remove(i);
            self.kaydet();
        }
    }

    pub fn bosalt(&mut self) {
        self.dosyalar.clear();
        self.kaydet();
    }
}

/// "2,4 MB" gibi.
pub fn boyut_yazisi(yol: &Path) -> String {
    let Ok(m) = std::fs::metadata(yol) else { return String::new() };
    if m.is_dir() {
        return String::new();
    }
    let b = m.len() as f64;
    if b < 1024.0 {
        format!("{} B", b as u64)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else {
        format!("{:.1} GB", b / 1024.0 / 1024.0 / 1024.0)
    }
}

// ---------------- adanin ustune birakma ----------------

thread_local! {
    /// Birakilan ama henuz rafa alinmamis dosyalar
    pub static GELEN: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

#[implement(IDropTarget)]
struct Hedef {
    pencere: isize,
    kabul: std::sync::atomic::AtomicBool,
    son_x: std::sync::atomic::AtomicI32,
}

impl Hedef {
    fn haber(&self, n: usize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.pencere as *mut _)), WM_RAF, WPARAM(n), LPARAM(0));
        }
    }
}

/// Dosya mi geliyor? Explorer bazen QueryGetData'ya hayir der ama veriyi verir; o yuzden kabaca kabul edilir, birakirken bakilir.
fn dosya_var_mi(veri: &IDataObject) -> bool {
    let bicim = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    if unsafe { veri.QueryGetData(&bicim) }.is_ok() {
        return true;
    }
    // kabuk ogeleri ("Shell IDList Array"): dosya/klasor, ama metin ya da resim degil
    let kimlik = unsafe { windows::Win32::System::DataExchange::RegisterClipboardFormatW(windows::core::w!("Shell IDList Array")) };
    if kimlik == 0 {
        return false;
    }
    let kabuk = FORMATETC { cfFormat: kimlik as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    unsafe { veri.QueryGetData(&kabuk) }.is_ok()
}

fn yollari_oku(veri: &IDataObject) -> Vec<PathBuf> {
    let bicim = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let mut yollar = Vec::new();
    unsafe {
        let Ok(mut m) = veri.GetData(&bicim) else { return yollar };
        if m.tymed == TYMED_HGLOBAL.0 as u32 && !m.u.hGlobal.0.is_null() {
            let h = HDROP(m.u.hGlobal.0);
            let n = DragQueryFileW(h, 0xFFFF_FFFF, None);
            for i in 0..n {
                let uzun = DragQueryFileW(h, i, None) as usize;
                let mut tampon = vec![0u16; uzun + 1];
                let yazilan = DragQueryFileW(h, i, Some(&mut tampon)) as usize;
                if yazilan > 0 {
                    yollar.push(PathBuf::from(String::from_utf16_lossy(&tampon[..yazilan])));
                }
            }
        }
        ReleaseStgMedium(&mut m);
    }
    yollar
}

/// CF_HDROP yoksa kabuk ogelerinden yol al.
fn yollari_kabuktan(veri: &IDataObject) -> Vec<PathBuf> {
    let mut yollar = Vec::new();
    unsafe {
        let Ok(dizi) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(veri) else { return yollar };
        let n = dizi.GetCount().unwrap_or(0);
        for i in 0..n {
            if let Ok(oge) = dizi.GetItemAt(i) {
                if let Ok(ad) = oge.GetDisplayName(SIGDN_FILESYSPATH) {
                    if let Ok(y) = ad.to_string() {
                        if !y.is_empty() {
                            yollar.push(PathBuf::from(y));
                        }
                    }
                    windows::Win32::System::Com::CoTaskMemFree(Some(ad.0 as *const _));
                }
            }
        }
    }
    yollar
}

impl IDropTarget_Impl for Hedef_Impl {
    fn DragEnter(&self, veri: Ref<'_, IDataObject>, _tus: MODIFIERKEYS_FLAGS, nokta: &POINTL, etki: *mut DROPEFFECT) -> Result<()> {
        // gercekten dosya yolu var mi: sadece bicim adina bakmak tarayici/uygulama metinlerinde yanilir
        let var = veri.as_ref().is_some_and(|v| dosya_var_mi(v) && (!yollari_oku(v).is_empty() || !yollari_kabuktan(v).is_empty()));
        self.kabul.store(var, std::sync::atomic::Ordering::Relaxed);
        if !etki.is_null() {
            unsafe { *etki = if var { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        }
        if var {
            SURUKLE_X.store(nokta.x, std::sync::atomic::Ordering::Relaxed);
            self.son_x.store(nokta.x, std::sync::atomic::Ordering::Relaxed);
            self.haber(1);
        }
        Ok(())
    }

    fn DragOver(&self, _tus: MODIFIERKEYS_FLAGS, nokta: &POINTL, etki: *mut DROPEFFECT) -> Result<()> {
        let kabul = self.kabul.load(std::sync::atomic::Ordering::Relaxed);
        if !etki.is_null() {
            unsafe {
                *etki = if kabul && (*etki & DROPEFFECT_COPY) != DROPEFFECT_NONE {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        if kabul {
            SURUKLE_X.store(nokta.x, std::sync::atomic::Ordering::Relaxed);
            let once = self.son_x.load(std::sync::atomic::Ordering::Relaxed);
            if (nokta.x - once).abs() >= 4 {
                self.son_x.store(nokta.x, std::sync::atomic::Ordering::Relaxed);
                self.haber(4);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.kabul.store(false, std::sync::atomic::Ordering::Relaxed);
        self.haber(3);
        Ok(())
    }

    fn Drop(&self, veri: Ref<'_, IDataObject>, _tus: MODIFIERKEYS_FLAGS, nokta: &POINTL, etki: *mut DROPEFFECT) -> Result<()> {
        self.kabul.store(false, std::sync::atomic::Ordering::Relaxed);
        SURUKLE_X.store(nokta.x, std::sync::atomic::Ordering::Relaxed);
        let mut yollar = veri.as_ref().map(yollari_oku).unwrap_or_default();
        if yollar.is_empty() {
            yollar = veri.as_ref().map(yollari_kabuktan).unwrap_or_default();
        }
        if !etki.is_null() {
            unsafe { *etki = if yollar.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY } };
        }
        if !yollar.is_empty() {
            GELEN.with(|g| g.borrow_mut().extend(yollar));
            self.haber(2);
        } else {
            self.haber(3);
        }
        Ok(())
    }
}

/// Adanin penceresini birakma hedefi yapar.
pub fn hedef_kur(hwnd: HWND) {
    unsafe {
        let _ = OleInitialize(None);
        let hedef: IDropTarget = Hedef {
            pencere: hwnd.0 as isize,
            kabul: std::sync::atomic::AtomicBool::new(false),
            son_x: std::sync::atomic::AtomicI32::new(0),
        }
        .into();
        if let Err(e) = RegisterDragDrop(hwnd, &hedef) {
            gunluk(&format!("dosya rafi birakma hedefi kurulamadi: {e}"));
        }
    }
}

// ---------------- raftan disari surukleme ----------------

#[implement(IDropSource)]
struct Kaynak;

impl IDropSource_Impl for Kaynak_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, tus: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if tus.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _etki: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Dosyayi tutup baska bir programa / klasore birakmak icin (fare birakilana kadar bekler).
/// Dosya yerinde kalir: sadece kopyalama ve kisayol izni verilir.
pub fn disari_surukle(yol: &Path) {
    let w: Vec<u16> = yol.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    unsafe {
        let oge: IShellItem = match SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None) {
            Ok(o) => o,
            Err(e) => {
                gunluk(&format!("raf: dosya bulunamadi: {e}"));
                return;
            }
        };
        let veri: IDataObject = match oge.BindToHandler(None, &BHID_DataObject) {
            Ok(v) => v,
            Err(e) => {
                gunluk(&format!("raf: surukleme verisi alinamadi: {e}"));
                return;
            }
        };
        let kaynak: IDropSource = Kaynak.into();
        let mut etki = DROPEFFECT_NONE;
        let _ = DoDragDrop(&veri, &kaynak, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut etki);
    }
}
