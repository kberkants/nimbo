//! Format donusturucu sekmesi: resim, ses, video ve belge formatlarini orijinalin yaninda donusturur.

use super::*;
use crate::convert::{self, Kind, Outcome, To, documents};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub enum Is {
    #[default]
    Bos,
    Hazir {
        kind: Kind,
        files: Vec<String>,
        offers: Vec<To>,
    },
    Calisiyor {
        job: u64,
        to: To,
        part: f32,
        files: Vec<String>,
        stop: Arc<AtomicBool>,
    },
    Bitti(Outcome),
}

#[derive(Default)]
pub struct Durum {
    pub is: Is,
    pub hata: Option<String>,
    pub son_is: u64,
}

fn dosya_adi(yol: &str) -> String {
    Path::new(yol).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn secim_ozeti(kind: Kind, files: &[String]) -> String {
    if files.len() == 1 {
        return dosya_adi(&files[0]);
    }
    let n = files.len().to_string();
    let anahtar = match kind {
        Kind::Picture => "{n} resim",
        Kind::Sound => "{n} ses dosyası",
        Kind::Video => "{n} video",
        Kind::Document => "{n} belge",
        Kind::Pdf => "{n} PDF",
        Kind::Sheet => "{n} tablo",
        Kind::Slides => "{n} sunum",
    };
    crate::i18n::f(anahtar, &[("n", &n)])
}

impl Ada {
    pub(super) unsafe fn donustur_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        let h = alt - y0;
        let vurgu = self.vurgu();
        unsafe {
            match &self.donustur.is {
                Is::Bos => {
                    let kutu = dikdortgen(cx, y0 + 2.0, cg, h - 6.0);
                    if self.raf_ustunde {
                        self.kutu(rt, f, kutu, 12.0, vurgu, 0.16 * a);
                    } else {
                        self.kutu(rt, f, kutu, 12.0, BEYAZ, 0.04 * a);
                    }
                    self.simge(rt, f, S_DONUSTUR, &self.b.simge_buyuk, dikdortgen(cx, y0 + 6.0, cg, 30.0), if self.raf_ustunde { vurgu } else { IKINCIL }, a);
                    let baslik = if self.raf_ustunde { "Bırak, dönüştürülsün" } else { "Dosya seç veya buraya sürükle" };
                    self.yazi(rt, f, crate::i18n::m(baslik), &self.b.orta_merkez, dikdortgen(cx + 12.0, y0 + 38.0, cg - 24.0, 22.0), BEYAZ, a);
                    self.yazi(rt, f, crate::i18n::m("Resim · Ses · Video · Belge"), &self.b.minik_merkez, dikdortgen(cx + 12.0, y0 + 58.0, cg - 24.0, 18.0), IKINCIL, a);
                    let bw = (self.olc(crate::i18n::m("Dosya seç"), &self.b.merkez) + 28.0).clamp(100.0, 180.0);
                    let br = dikdortgen(cx + cg / 2.0 - bw / 2.0, y0 + 82.0, bw, 28.0);
                    let ust = self.ustunde(&br);
                    self.kutu(rt, f, br, 9.0, vurgu, if ust { 1.0 } else { 0.85 } * a);
                    self.yazi(rt, f, crate::i18n::m("Dosya seç"), &self.b.merkez_kalin, br, ZEMIN, a);
                    self.bolgeler.push((br, Eylem::DonusturSec));
                    if let Some(err) = &self.donustur.hata {
                        self.yazi(rt, f, err, &self.b.minik_merkez, dikdortgen(cx + 12.0, y0 + 114.0, cg - 24.0, 18.0), KIRMIZI, a);
                    }
                }
                Is::Hazir { kind, files, offers, .. } => {
                    let ozet = secim_ozeti(*kind, files);
                    let offers = offers.clone();
                    let belge_mi = kind.is_document();
                    let temiz_r = dikdortgen(cx + cg - 28.0, y0 + 2.0, 28.0, 26.0);
                    let ust_x = self.ustunde(&temiz_r);
                    self.kutu(rt, f, temiz_r, 7.0, BEYAZ, if ust_x { 0.16 } else { 0.06 } * a);
                    self.simge(rt, f, '\u{E711}', &self.b.dugme, temiz_r, if ust_x { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((temiz_r, Eylem::DonusturTemizle));
                    self.simge(rt, f, S_DOSYA, &self.b.dugme, dikdortgen(cx, y0 + 2.0, 24.0, 26.0), vurgu, a);
                    self.yazi(rt, f, &ozet, &self.b.baslik, dikdortgen(cx + 28.0, y0 + 2.0, cg - 64.0, 26.0), BEYAZ, a);
                    if offers.is_empty() {
                        let uyari = if belge_mi { "Microsoft Office veya LibreOffice gerekli" } else { "Bu dosya türü dönüştürülemiyor" };
                        self.yazi(rt, f, crate::i18n::m(uyari), &self.b.orta_merkez, dikdortgen(cx + 12.0, y0 + 54.0, cg - 24.0, 24.0), IKINCIL, a);
                    } else {
                        self.yazi(rt, f, crate::i18n::m("Hedef biçimi seç:"), &self.b.minik, dikdortgen(cx + 4.0, y0 + 34.0, cg - 8.0, 18.0), IKINCIL, a);
                        let (mut x, mut y) = (cx, y0 + 58.0);
                        for (i, to) in offers.iter().enumerate() {
                            let ad = to.label();
                            let bw = (self.olc(ad, &self.b.merkez_kalin) + 28.0).clamp(58.0, 140.0);
                            if x + bw > cx + cg && x > cx {
                                x = cx;
                                y += 36.0;
                            }
                            let r = dikdortgen(x, y, bw, 30.0);
                            let ust = self.ustunde(&r);
                            self.kutu(rt, f, r, 8.0, if ust { vurgu } else { BEYAZ }, if ust { 0.30 } else { 0.09 } * a);
                            self.yazi(rt, f, ad, &self.b.merkez_kalin, r, BEYAZ, a);
                            self.bolgeler.push((r, Eylem::DonusturBaslat(i)));
                            x += bw + 8.0;
                        }
                    }
                    if let Some(err) = &self.donustur.hata {
                        self.yazi(rt, f, err, &self.b.minik, dikdortgen(cx + 4.0, alt - 22.0, cg - 8.0, 18.0), KIRMIZI, a);
                    }
                }
                Is::Calisiyor { to, part, files, .. } => {
                    let ad = files.first().map(|s| dosya_adi(s)).unwrap_or_default();
                    let baslik = format!("{ad}  →  {}", to.label());
                    let oran = part.clamp(0.0, 1.0);
                    let yuzde = crate::i18n::yuzde((oran * 100.0).round());
                    self.yazi(rt, f, &baslik, &self.b.orta_merkez, dikdortgen(cx + 12.0, y0 + 16.0, cg - 24.0, 24.0), BEYAZ, a);
                    self.cubuk(rt, f, cx + 36.0, y0 + 52.0, cg - 110.0, 6.0, oran, vurgu, a);
                    self.yazi(rt, f, &yuzde, &self.b.sag, dikdortgen(cx + cg - 68.0, y0 + 43.0, 44.0, 24.0), BEYAZ, a);
                    let bw = (self.olc(crate::i18n::m("İptal"), &self.b.merkez) + 28.0).clamp(80.0, 140.0);
                    let br = dikdortgen(cx + cg / 2.0 - bw / 2.0, y0 + 82.0, bw, 28.0);
                    let ust = self.ustunde(&br);
                    self.kutu(rt, f, br, 8.0, KIRMIZI, if ust { 0.35 } else { 0.20 } * a);
                    self.yazi(rt, f, crate::i18n::m("İptal"), &self.b.merkez, br, BEYAZ, a);
                    self.bolgeler.push((br, Eylem::DonusturIptal));
                }
                Is::Bitti(o) => {
                    let basarili = !o.made.is_empty();
                    let sim = if basarili { '\u{E73E}' } else { '\u{E783}' };
                    let renk_s = if basarili { YESIL } else { KIRMIZI };
                    self.simge(rt, f, sim, &self.b.simge_buyuk, dikdortgen(cx, y0 + 6.0, cg, 28.0), renk_s, a);
                    let baslik = if o.made.len() == 1 {
                        crate::i18n::f("Kaydedildi: {ad}", &[("ad", &dosya_adi(&o.made[0]))])
                    } else if basarili {
                        crate::i18n::f("{n} dosya kaydedildi", &[("n", &o.made.len().to_string())])
                    } else if o.stopped {
                        crate::i18n::m("İptal edildi").to_string()
                    } else if !o.why.is_empty() {
                        o.why.clone()
                    } else {
                        crate::i18n::m("Bu dosya dönüştürülemedi").to_string()
                    };
                    let alt_yazi = if basarili && o.failed.is_empty() && !o.stopped {
                        crate::i18n::m("Orijinal dosyanın yanında").to_string()
                    } else if !o.failed.is_empty() && basarili {
                        crate::i18n::f("Dönüştürülemeyen: {n}", &[("n", &o.failed.len().to_string())])
                    } else {
                        String::new()
                    };
                    self.yazi(rt, f, &baslik, &self.b.orta_merkez, dikdortgen(cx + 12.0, y0 + 36.0, cg - 24.0, 22.0), BEYAZ, a);
                    if !alt_yazi.is_empty() {
                        self.yazi(rt, f, &alt_yazi, &self.b.minik_merkez, dikdortgen(cx + 12.0, y0 + 58.0, cg - 24.0, 18.0), IKINCIL, a);
                    }
                    let yeni_ad = crate::i18n::m("Yeni dosya");
                    let yeni_w = (self.olc(yeni_ad, &self.b.merkez) + 26.0).clamp(90.0, 160.0);
                    if basarili {
                        let klasor_ad = crate::i18n::m("Klasörde göster");
                        let klasor_w = (self.olc(klasor_ad, &self.b.merkez) + 26.0).clamp(110.0, 190.0);
                        let top_w = klasor_w + 10.0 + yeni_w;
                        let sx = cx + cg / 2.0 - top_w / 2.0;
                        let kr = dikdortgen(sx, y0 + 84.0, klasor_w, 28.0);
                        let yr = dikdortgen(sx + klasor_w + 10.0, y0 + 84.0, yeni_w, 28.0);
                        let k_ust = self.ustunde(&kr);
                        let y_ust = self.ustunde(&yr);
                        self.kutu(rt, f, kr, 8.0, vurgu, if k_ust { 1.0 } else { 0.85 } * a);
                        self.yazi(rt, f, klasor_ad, &self.b.merkez_kalin, kr, ZEMIN, a);
                        self.kutu(rt, f, yr, 8.0, BEYAZ, if y_ust { 0.16 } else { 0.08 } * a);
                        self.yazi(rt, f, yeni_ad, &self.b.merkez, yr, BEYAZ, a);
                        self.bolgeler.push((kr, Eylem::DonusturKlasor));
                        self.bolgeler.push((yr, Eylem::DonusturTemizle));
                    } else {
                        let yr = dikdortgen(cx + cg / 2.0 - yeni_w / 2.0, y0 + 84.0, yeni_w, 28.0);
                        let y_ust = self.ustunde(&yr);
                        self.kutu(rt, f, yr, 8.0, BEYAZ, if y_ust { 0.18 } else { 0.09 } * a);
                        self.yazi(rt, f, yeni_ad, &self.b.merkez, yr, BEYAZ, a);
                        self.bolgeler.push((yr, Eylem::DonusturTemizle));
                    }
                }
            }
        }
    }

    pub fn donustur_dosya_al(&mut self, yollar: Vec<String>) {
        if yollar.is_empty() {
            return;
        }
        if matches!(self.donustur.is, Is::Calisiyor { .. }) {
            self.donustur.hata = Some(crate::i18n::m("Önce devam eden dönüşümü bekle").into());
            return;
        }
        match convert::together(&yollar) {
            Some((kind, files)) => {
                let engine = documents::engine(kind);
                let offers = convert::offers(kind, &files, engine);
                self.donustur.is = Is::Hazir { kind, files, offers };
                self.donustur.hata = None;
            }
            None => {
                self.donustur.hata = Some(crate::i18n::m("Bu dosya türü dönüştürülemiyor").into());
            }
        }
        if !self.anim {
            self.ciz();
        }
    }

    pub(super) fn donustur_baslat(&mut self, i: usize) {
        let (kind, files, to) = match &self.donustur.is {
            Is::Hazir { kind, files, offers, .. } => {
                let Some(&to) = offers.get(i) else { return };
                (*kind, files.clone(), to)
            }
            _ => return,
        };
        self.donustur.son_is += 1;
        let job = self.donustur.son_is;
        let stop = convert::start(job, files.clone(), kind, to, crate::donustur_haber);
        self.donustur.is = Is::Calisiyor { job, to, part: 0.0, files, stop };
        self.donustur.hata = None;
        if !self.anim {
            self.ciz();
        }
    }

    pub(super) fn donustur_iptal(&mut self) {
        if let Is::Calisiyor { stop, .. } = &self.donustur.is {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn donustur_temizle(&mut self) {
        if !matches!(self.donustur.is, Is::Calisiyor { .. }) {
            self.donustur.is = Is::Bos;
            self.donustur.hata = None;
        }
    }

    pub(super) fn donustur_klasor(&self) {
        if let Is::Bitti(o) = &self.donustur.is {
            if let Some(p) = o.made.first() {
                let arg: Vec<u16> = format!("/select,\"{}\"", p).encode_utf16().chain(Some(0)).collect();
                unsafe {
                    windows::Win32::UI::Shell::ShellExecuteW(
                        None,
                        windows::core::w!("open"),
                        windows::core::w!("explorer.exe"),
                        windows::core::PCWSTR(arg.as_ptr()),
                        None,
                        windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
                    );
                }
            }
        }
    }

    pub fn donustur_olay_isle(&mut self, ayar: &Ayarlar) {
        for olay in convert::olaylari_al() {
            match olay {
                convert::Olay::Dosyalar(files) => {
                    self.sekme = Sekme::Pano;
                    self.pano_gorunum = 2;
                    self.donustur_dosya_al(files);
                    self.goster(20, ayar);
                }
                convert::Olay::Ilerleme { is, oran } => {
                    if let Is::Calisiyor { job, part, .. } = &mut self.donustur.is {
                        if *job == is {
                            *part = oran;
                            if !self.anim {
                                self.ciz();
                            }
                        }
                    }
                }
                convert::Olay::Bitti { is, sonuc } => {
                    if let Is::Calisiyor { job, .. } = &self.donustur.is {
                        if *job == is {
                            if let Some(yol) = sonuc.made.first() {
                                self.cip = Some(refleks::CipDurum::yeni(std::path::PathBuf::from(yol), false));
                            }
                            self.donustur.is = Is::Bitti(sonuc);
                            self.sekme = Sekme::Pano;
                            self.pano_gorunum = 2;
                            self.goster(12, ayar);
                            if !self.anim {
                                self.ciz();
                            }
                        }
                    }
                }
            }
        }
    }
}
