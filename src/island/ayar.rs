//! Ayar sayfalari: sekme secenekleri, pomodoro, hava, genel ve ana ayar cizimi, ortak ayar parcalari.

use super::*;

impl Ada {
    /// Bu sekmenin ayarlari: (menu komutu, yazi). "sinir" ozel: sinir secici.
    pub(super) fn sekme_secenekleri(&self) -> Vec<(&'static str, &'static str)> {
        match self.sekme {
            Sekme::Muzik => vec![("muzik", "Müzik kontrolü"), ("sarki", "Şarkı değişince bildir"), ("sarki_sozleri", "Senkronize şarkı sözleri")],
            Sekme::Ses => vec![("ses_gosterge", "Ses değişince gösterge aç")],
            Sekme::Pano => {
                let mut l = vec![("pano_resim", "Kopyalanan resimleri kaydet"), ("pano_sure_ac", "Geçmişi otomatik temizle")];
                // sure ayari sadece ozellik aciksa gorunur
                if self.ayar_kopya.as_ref().is_some_and(|a| a.pano_sure_acik) {
                    l.push(("pano_sure_zaman", "Silme süresi"));
                }
                l
            }
            Sekme::Pil => vec![
                ("bildirim", "Pil bildirimleri"),
                ("sinir", "Düşük pil sınırı"),
                ("hatirlat", "Oyun bitince düşük pili hatırlat"),
                ("pil_ses", "Pil uyarılarında ses çal"),
            ],
            Sekme::Sistem => vec![("ag_bildirim", "İnternet kesintilerini bildir")],
            Sekme::Hizli => vec![("cark_ayar", "Çark")],
            Sekme::Hava => vec![("hava_f", "Sıcaklık"), ("hava_mph", "Rüzgâr hızı")],
            Sekme::Saat => vec![("saat_12", "12 saatlik gösterim (AM/PM)"), ("saat_saniye", "Saniyeyi göster"), ("zaman_oyun", "Süre dolunca oyunda da göster"), ("zaman_ses", "Süre dolunca ses çal")],
            _ => Vec::new(),
        }
    }

    /// Sekme ayarlari: her satirda yazi ve sagda acik/kapali anahtari.
    pub(super) unsafe fn sekme_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let liste = self.sekme_secenekleri();
        match self.sekme {
            Sekme::Muzik => unsafe {
                self.secenek_ciz(rt, f, cx, cg, y0 + 4.0, 29.0, liste, a);
                self.muzik_disla_ciz(rt, f, cx, cg, y0 + 96.0, a);
            },
            Sekme::Saat => unsafe {
                let sol = cg / 2.0 - 8.0;
                self.secenek_ciz(rt, f, cx, sol, y0 + 4.0, 34.0, liste, a);
                self.pomo_ayar_ciz(rt, f, cx + sol + 16.0, cg - sol - 16.0, y0 + 4.0, a);
            },
            Sekme::Hava => unsafe { self.hava_ayar_ciz(rt, f, cx, cg, y0 + 4.0, a) },
            Sekme::Hizli => unsafe { self.cark_ayar_ciz(rt, f, cx, cg, y0 + 4.0, a) },
            _ => unsafe { self.secenek_ciz(rt, f, cx, cg, y0 + 4.0, 34.0, liste, a) },
        }
    }

    unsafe fn cark_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let basliklar = ["Yukarı (↑)", "Sağ (→)", "Aşağı (↓)", "Sol (←)"];
        unsafe {
            for (i, etiket) in basliklar.into_iter().enumerate() {
                let y = y0 + i as f32 * 34.0;
                let r = dikdortgen(cx, y, cg, 30.0);
                let ust = self.ustunde(&r);
                self.kutu(rt, f, r, 8.0, BEYAZ, if ust { 0.12 } else { 0.05 } * a);
                let (simge, ad) = super::cark::eylem_bilgi(&ay.cark_eylemler[i]);
                self.yazi(rt, f, crate::i18n::m(etiket), &self.b.orta, dikdortgen(cx + 12.0, y, 160.0, 30.0), BEYAZ, a);
                self.simge(rt, f, simge, &self.b.dugme, dikdortgen(cx + cg - 132.0, y, 24.0, 30.0), self.vurgu(), a);
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.sag, dikdortgen(cx + cg - 104.0, y, 92.0, 30.0), if ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((r, Eylem::CarkSlot(i)));
                self.ipucu_ekle(r, "Bu yöne atanacak eylemi değiştirmek için tıkla");
            }
        }
    }

    /// Muzik sekme ayarlarinin alt kismi: hareket etmesin diye dislanabilecek medya uygulamalari.
    unsafe fn muzik_disla_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let mut liste: Vec<String> = crate::battery::kilit(&crate::media::TUM_UYGULAMALAR).clone();
        for d in &ay.muzik_dislanan {
            if !d.is_empty() && !liste.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                liste.push(d.clone());
            }
        }
        liste.sort_by_key(|s| s.to_lowercase());
        self.muzik_uyg_liste = liste.clone();
        unsafe {
            self.yazi(rt, f, crate::i18n::m("Hareket etmesin (yoksay)"), &self.b.minik, dikdortgen(cx + 12.0, y0, cg - 24.0, 18.0), IKINCIL, a);
            if liste.is_empty() {
                self.yazi(rt, f, crate::i18n::m("Açık medya uygulaması yok"), &self.b.kucuk, dikdortgen(cx + 12.0, y0 + 22.0, cg - 24.0, 24.0), IKINCIL, a);
                return;
            }
            let (mut x, mut y, mut satir) = (cx + 12.0, y0 + 22.0, 0);
            let sag_sinir = cx + cg - 12.0;
            for (i, ad) in liste.iter().enumerate() {
                let disli = ay.muzik_dislanan.iter().any(|d| d.eq_ignore_ascii_case(ad));
                let metin = if disli { format!("✕ {ad}") } else { ad.clone() };
                let bw = (self.olc(&metin, &self.b.kucuk) + 22.0).clamp(52.0, cg - 24.0);
                if x + bw > sag_sinir && x > cx + 12.0 {
                    satir += 1;
                    if satir >= 2 {
                        break;
                    }
                    x = cx + 12.0;
                    y += 32.0;
                }
                let r = dikdortgen(x, y, bw, 26.0);
                let ust = self.ustunde(&r);
                if disli {
                    self.kutu(rt, f, r, 8.0, KIRMIZI, if ust { 0.30 } else { 0.20 } * a);
                } else {
                    self.kutu(rt, f, r, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
                }
                let yr = if disli { BEYAZ } else if ust { BEYAZ } else { IKINCIL };
                self.yazi(rt, f, &metin, &self.b.merkez, r, yr, a);
                self.bolgeler.push((r, Eylem::MuzikDisla(i)));
                self.ipucu_ekle(r, "Bu uygulama çalarken ada ve ışık hareket etmesin");
                x += bw + 8.0;
            }
        }
    }

    /// Pomodoro ayarlari: her satirda  « ‹ deger › »  dugmeleri.
    pub(super) unsafe fn pomo_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let satirlar: [(&'static str, &'static str, u32, i32); 4] = [
            ("pomo_calisma", "Pomodoro çalışma (dk)", ay.pomo_calisma, 5),
            ("pomo_mola", "Pomodoro mola (dk)", ay.pomo_mola, 5),
            ("pomo_uzun", "Pomodoro uzun mola (dk)", ay.pomo_uzun, 5),
            ("pomo_tur", "Pomodoro tur sayısı", ay.pomo_tur as u32, 0),
        ];
        unsafe {
            for (i, (k, ad, v, buyuk)) in satirlar.into_iter().enumerate() {
                let y = y0 + i as f32 * 34.0;
                self.ipucu_ekle(
                    dikdortgen(cx, y, cg, 30.0),
                    match k {
                        "pomo_calisma" => "Odaklanma süresi (dakika)",
                        "pomo_mola" => "Kısa mola süresi (dakika)",
                        "pomo_uzun" => "Tüm turlar bitince uzun mola süresi",
                        _ => "Uzun molaya kadar kaç çalışma turu yapılacağı",
                    },
                );
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.kucuk, dikdortgen(cx, y, cg - 150.0, 30.0), BEYAZ, a);
                let bx = cx + cg - 148.0;
                let dugmeler: [(f32, &str, i32); 4] = [(0.0, "«", -buyuk), (30.0, "‹", -1), (88.0, "›", 1), (118.0, "»", buyuk)];
                for (dx, ad, d) in dugmeler {
                    if d == 0 {
                        continue;
                    }
                    let r = dikdortgen(bx + dx, y + 2.0, 28.0, 26.0);
                    let ust = self.ustunde(&r);
                    self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
                    self.yazi(rt, f, ad, &self.b.merkez, r, if ust { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((r, Eylem::Adim(k, d)));
                }
                self.yazi(rt, f, &v.to_string(), &self.b.merkez_kalin, dikdortgen(bx + 58.0, y, 30.0, 30.0), BEYAZ, a);
            }
        }
    }

    /// Hava ayarlari: birim secimleri (yan yana iki dugme).
    pub(super) unsafe fn hava_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let satirlar: [(&'static str, &'static str, bool, [&'static str; 2]); 2] = [
            ("hava_f", "Sıcaklık", ay.hava_f, ["°C", "°F"]),
            ("hava_mph", "Rüzgâr hızı", ay.hava_mph, ["km/sa", "mph"]),
        ];
        unsafe {
            for (i, (k, ad, ikinci, adlar)) in satirlar.into_iter().enumerate() {
                let y = y0 + 6.0 + i as f32 * 44.0;
                self.ipucu_ekle(
                    dikdortgen(cx, y, cg, 32.0),
                    if k == "hava_f" { "Sıcaklık birimini °C veya °F olarak seç" } else { "Rüzgâr hızı birimini km/sa veya mph olarak seç" },
                );
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 280.0, 32.0), BEYAZ, a);
                for (j, ad) in adlar.into_iter().enumerate() {
                    let r = dikdortgen(cx + cg - 8.0 - 2.0 * 84.0 + j as f32 * 84.0, y, 80.0, 32.0);
                    let secili = (j == 1) == ikinci;
                    let ust = self.ustunde(&r);
                    if secili {
                        self.kutu(rt, f, r, 9.0, self.vurgu(), 0.9 * a);
                    } else {
                        self.kutu(rt, f, r, 9.0, BEYAZ, if ust { 0.14 } else { 0.07 } * a);
                    }
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.merkez, r, if secili || ust { BEYAZ } else { IKINCIL }, a);
                    if !secili {
                        self.bolgeler.push((r, Eylem::Secenek(k)));
                    }
                }
            }
        }
    }

    /// Genel ayarlar: solda anahtarlar, sagda surum ve baglantilar.
    pub(super) unsafe fn genel_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let sol = cg / 2.0 - 8.0;
        let sol_liste = vec![
            ("kilit_gosterge", "Caps / Num Lock göstergesi"),
            ("kamera_isigi", "Kamera ışığı"),
            ("mik_isigi", "Mikrofon ışığı"),
            ("oyun", "Tam ekranda gizle"),
            ("huzme", "İnce ışık modu"),
        ];
        let sag_liste = vec![
            ("buyutulmus_ince", "Tam pencerede ince şerit"),
            ("baslangic", "Başlangıçta çalış"),
            ("tema_izle", "Windows temasını izle"),
            ("guncelleme_bildirim", "Yeni sürüm bildirimleri"),
        ];
        unsafe {
            self.secenek_ciz(rt, f, cx, sol, y0 - 2.0, 30.0, sol_liste, a);
            let rx = cx + sol + 16.0;
            let rg = cg - sol - 16.0;
            self.secenek_ciz(rt, f, rx, rg, y0 - 2.0, 26.0, sag_liste, a);
            self.yazi(rt, f, &format!("Nimbo v{}", env!("CARGO_PKG_VERSION")), &self.b.minik, dikdortgen(rx + 4.0, y0 + 104.0, rg - 8.0, 14.0), IKINCIL, a);
            let yeni = crate::battery::kilit(&crate::updater::YENI).clone();
            let guncelle_durum = crate::updater::DURUM.load(std::sync::atomic::Ordering::Relaxed);
            // arka plandaki denetim yeni surum bulduysa (dugmeye hic basilmasa da) dugme "Guncelle" olur
            let durum = match crate::updater::DENETIM.load(std::sync::atomic::Ordering::Relaxed) {
                1 => 1,
                _ if yeni.is_some() => 3,
                d => d,
            };
            let etiket = match durum {
                1 => crate::i18n::m("Denetleniyor…").to_string(),
                2 => crate::i18n::m("Nimbo güncel").to_string(),
                3 => match guncelle_durum {
                    1 => crate::i18n::m("İndiriliyor…").to_string(),
                    2 => crate::i18n::m("Güncellenemedi, tekrar dene").to_string(),
                    3 => crate::i18n::m("Yeniden başlıyor…").to_string(),
                    _ => crate::i18n::f("Güncelle · {v}", &[("v", yeni.as_deref().unwrap_or(""))]),
                },
                4 => crate::i18n::m("Denetlenemedi").to_string(),
                _ => crate::i18n::m("Güncellemeleri denetle").to_string(),
            };
            let bw = (rg * 0.58 - 4.0).floor();
            let gw = rg - bw - 8.0;
            let br = dikdortgen(rx, y0 + 120.0, bw, 28.0);
            let ust = self.ustunde(&br);
            self.kutu(rt, f, br, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, S_SIFIRLA, &self.b.dugme, dikdortgen(br.left + 4.0, br.top, 24.0, 28.0), if ust || durum == 1 { BEYAZ } else { IKINCIL }, a);
            self.yazi(rt, f, &etiket, &self.b.minik, dikdortgen(br.left + 28.0, br.top, bw - 32.0, 28.0), if ust || durum == 1 { BEYAZ } else { IKINCIL }, a);
            if durum == 3 {
                // yeni surum bulunduysa ayni dugme kurar (indiriyor veya yeniden basliyorken tekrar tetikleme)
                if !matches!(guncelle_durum, 1 | 3) {
                    self.bolgeler.push((br, Eylem::Guncelle));
                }
            } else if durum != 1 {
                self.bolgeler.push((br, Eylem::Denetle));
            }
            self.ipucu_ekle(br, "Yeni Nimbo sürümü var mı kontrol et");
            let gr = dikdortgen(rx + bw + 8.0, y0 + 120.0, gw, 28.0);
            let ust = self.ustunde(&gr);
            self.kutu(rt, f, gr, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, S_BULUT, &self.b.dugme, dikdortgen(gr.left + 4.0, gr.top, 24.0, 28.0), if ust { BEYAZ } else { IKINCIL }, a);
            self.yazi(rt, f, "GitHub", &self.b.minik, dikdortgen(gr.left + 28.0, gr.top, gw - 32.0, 28.0), if ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((gr, Eylem::GithubAc));
            self.ipucu_ekle(gr, "Nimbo GitHub deposunu tarayıcıda aç");
        }
    }

    /// Acik/kapali anahtarli ayar satirlari.
    pub(super) unsafe fn secenek_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, aralik: f32, liste: Vec<(&'static str, &'static str)>, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        unsafe {
            for (i, (k, ad)) in liste.into_iter().enumerate() {
                let y = y0 + i as f32 * aralik;
                // satirlar sikisik dizildiyse (aralik < 30) kutu ve anahtar buna gore kisalir
                let sh = aralik.min(30.0);
                let dy = (sh - 30.0) / 2.0;
                let satir = dikdortgen(cx, y, cg, sh);
                if let Some(ipucu) = secenek_ipucu(k) {
                    self.ipucu_ekle(satir, ipucu);
                }
                if k == "pano_sure_zaman" {
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 280.0, 30.0), BEYAZ, a);
                    let v = ay.pano_sure_dk;
                    let gruplar: [(&'static str, String, f32); 2] = [
                        ("pano_saat", crate::i18n::f("{n} sa", &[("n", &(v / 60).to_string())]), cg - 8.0 - 250.0),
                        ("pano_dak", crate::i18n::f("{n} dk", &[("n", &(v % 60).to_string())]), cg - 8.0 - 124.0),
                    ];
                    for (kimlik, yz, dx) in gruplar {
                        let bx = cx + dx;
                        for (ox, yazi, d) in [(0.0, "‹", -1), (96.0, "›", 1)] {
                            let r = dikdortgen(bx + ox, y + 2.0, 28.0, 26.0);
                            let ust = self.ustunde(&r);
                            self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
                            self.yazi(rt, f, yazi, &self.b.merkez, r, if ust { BEYAZ } else { IKINCIL }, a);
                            self.bolgeler.push((r, Eylem::Adim(kimlik, d)));
                        }
                        self.yazi(rt, f, &yz, &self.b.merkez_kalin, dikdortgen(bx + 28.0, y, 68.0, 30.0), BEYAZ, a);
                    }
                    continue;
                }
                if k == "sinir" {
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 260.0, 30.0), BEYAZ, a);
                    let n = crate::tray::SINIRLAR.len() as f32;
                    let kg = 50.0;
                    for (j, v) in crate::tray::SINIRLAR.into_iter().enumerate() {
                        let r = dikdortgen(cx + cg - 8.0 - (n - j as f32) * (kg + 4.0), y + 2.0, kg, 26.0);
                        let secili = ay.dusuk_sinir == v;
                        let ust = self.ustunde(&r);
                        if secili {
                            self.kutu(rt, f, r, 7.0, self.vurgu(), 0.9 * a);
                        } else {
                            self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.14 } else { 0.07 } * a);
                        }
                        self.yazi(rt, f, &crate::i18n::yuzde(v), &self.b.merkez, r, if secili || ust { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, Eylem::Sinir(v)));
                    }
                    continue;
                }
                let acik = match k {
                    "muzik" => ay.muzik,
                    "sarki" => ay.sarki_degisince,
                    "sarki_sozleri" => ay.sarki_sozleri,
                    "bildirim" => ay.pil_bildirim,
                    "hatirlat" => ay.sarj_hatirlat,
                    "zaman_oyun" => ay.zaman_oyunda,
                    "pil_ses" => ay.pil_ses,
                    "zaman_ses" => ay.zaman_ses,
                    "ses_gosterge" => ay.ses_gostergesi,
                    "kilit_gosterge" => ay.kilit_gostergesi,
                    "kamera_isigi" => ay.kamera_isigi,
                    "mik_isigi" => ay.mik_isigi,
                    "oyun" => ay.oyunda_gizle,
                    "huzme" => ay.huzme,
                    "baslangic" => ay.baslangicta,
                    "rahatsiz" => ay.rahatsiz,
                    "tema_izle" => ay.tema_izle,
                    "pano_sure_ac" => ay.pano_sure_acik,
                    "pano_resim" => ay.pano_resim,
                    "ag_bildirim" => ay.ag_bildirim,
                    "guncelleme_bildirim" => ay.guncelleme_bildirim,
                    "hava_f" => ay.hava_f,
                    "hava_mph" => ay.hava_mph,
                    "saat_12" => ay.saat_12,
                    "saat_saniye" => ay.saat_saniye,
                    "buyutulmus_ince" => ay.buyutulmus_ince,
                    _ => false,
                };
                // sarki ayari muzik kapaliyken anlamsiz
                let pasif = k == "sarki" && !ay.muzik;
                let ust = self.ustunde(&satir) && !pasif;
                if ust {
                    self.kutu(rt, f, satir, 8.0, BEYAZ, 0.06 * a);
                }
                let yr = if pasif { IKINCIL } else { BEYAZ };
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y + dy, cg - 90.0, 30.0), yr, a);
                // anahtar
                let ar = dikdortgen(cx + cg - 52.0, y + dy + 6.0, 38.0, 20.0);
                let aa = if pasif { 0.4 * a } else { a };
                if acik {
                    self.kutu(rt, f, ar, 10.0, self.vurgu(), aa);
                } else {
                    self.kutu(rt, f, ar, 10.0, BEYAZ, 0.15 * aa);
                }
                let tx = if acik { ar.right - 17.0 } else { ar.left + 3.0 };
                self.kutu(rt, f, dikdortgen(tx, ar.top + 3.0, 14.0, 14.0), 7.0, BEYAZ, aa);
                if !pasif {
                    self.bolgeler.push((satir, Eylem::Secenek(k)));
                }
            }
        }
    }

    /// Kaydiricinin yuvarlak tutamagi
    pub(super) unsafe fn tutamak(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, buyuk: bool, a: f32) {
        let rr = if buyuk { 8.0 } else { 6.5 };
        unsafe {
            f.SetColor(&renk(ZEMIN, a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rr + 1.5, radiusY: rr + 1.5 }, f);
            f.SetColor(&renk(0xffffff, a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rr, radiusY: rr }, f);
        }
    }

    /// Kamera (yesil) ve mikrofon (turuncu) noktalari; x sol kenar, y orta.
    pub(super) unsafe fn isik_noktalari(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, isik: (bool, bool), a: f32) {
        let mut renkler = Vec::new();
        if isik.0 {
            renkler.push(0x22c55e);
        }
        if isik.1 {
            renkler.push(0xff9500);
        }
        // yavas nefes: hale 2 sn'de bir hafifce parlar
        let t = self.kayan_bas.elapsed().as_secs_f32();
        let hale = 0.20 + 0.14 * (t * std::f32::consts::PI).sin().abs();
        for (i, c) in renkler.into_iter().enumerate() {
            let p = Vector2 { x: x + 9.0 + i as f32 * 13.0, y };
            unsafe {
                f.SetColor(&renk(c, hale * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 6.4, radiusY: 6.4 }, f);
                f.SetColor(&renk(ZEMIN, 0.55 * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 5.2, radiusY: 5.2 }, f);
                f.SetColor(&renk(c, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 4.0, radiusY: 4.0 }, f);
            }
        }
    }

    /// Kaydirici: cubuk, tutamak, yuzde
    pub(super) unsafe fn kaydirici_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, g: f32, oran: f32, yuzde: u8, a: f32, e: Eylem) {
        unsafe {
            self.cubuk(rt, f, x, y + 9.0, g, 6.0, oran, self.vurgu(), a);
            let tx = x + g * oran.clamp(0.0, 1.0);
            self.kutu(rt, f, dikdortgen(tx - 7.0, y + 5.0, 14.0, 14.0), 7.0, 0xffffff, a);
            self.yazi(rt, f, &crate::i18n::yuzde(yuzde), &self.b.sag, dikdortgen(x + g + 4.0, y, 44.0, 24.0), BEYAZ, a);
        }
        self.bolgeler.push((dikdortgen(x - 4.0, y - 2.0, g + 8.0, 28.0), e));
    }

    /// Dogrusal renk gecisiyle bir alani doldur.
    pub(super) unsafe fn gecis(&self, rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, bas: Vector2, son: Vector2, duraklar: &[(f32, D2D1_COLOR_F)]) {
        unsafe { self.gecis_op(rt, r, yaricap, bas, son, duraklar, 1.0) }
    }

    pub(super) unsafe fn gecis_op(&self, rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, bas: Vector2, son: Vector2, duraklar: &[(f32, D2D1_COLOR_F)], op: f32) {
        let d: Vec<D2D1_GRADIENT_STOP> = duraklar.iter().map(|&(position, color)| D2D1_GRADIENT_STOP { position, color }).collect();
        // ayni gecis (konum + renk duraklari) tekrar tekrar kurulmasin
        let mut anahtar: Vec<u32> = vec![bas.x.to_bits(), bas.y.to_bits(), son.x.to_bits(), son.y.to_bits()];
        for (p, c) in duraklar {
            anahtar.extend([p.to_bits(), c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]);
        }
        unsafe {
            let onb = self.gecis_onb.borrow().iter().find(|(k, _)| *k == anahtar).map(|(_, b)| b.clone());
            let fb = match onb {
                Some(b) => b,
                None => {
                    let Ok(t) = rt.CreateGradientStopCollection(&d, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
                    let ozellik = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: bas, endPoint: son };
                    let Ok(fb) = rt.CreateLinearGradientBrush(&ozellik, None, &t) else { return };
                    let mut l = self.gecis_onb.borrow_mut();
                    if l.len() >= 24 {
                        l.clear();
                    }
                    l.push((anahtar, fb.clone()));
                    fb
                }
            };
            fb.SetOpacity(op);
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, &fb);
        }
    }

    /// Gorunus ayarlari: solda zemin / yazi / vurgu secimi, sagda serbest renk secici.
    pub(super) unsafe fn ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let g = self.gorunus;
        unsafe {
            // --- sol: hangi renk ---
            let hedefler = [
                (crate::i18n::m("Zemin"), g.zemin_renk, Some(g.zemin_saydam)),
                (crate::i18n::m("Yazı"), g.yazi_renk, Some(g.yazi_saydam)),
                (if g.vurgu.is_none() { crate::i18n::m("Vurgu (kapaktan)") } else { crate::i18n::m("Vurgu") }, self.vurgu(), None),
            ];
            for (i, (ad, c, yuzde)) in hedefler.into_iter().enumerate() {
                let r = dikdortgen(cx, y0 + 2.0 + i as f32 * 40.0, 156.0, 34.0);
                let secili = self.hedef_renk == i as u8;
                let ust = self.ustunde(&r);
                self.kutu(rt, f, r, 9.0, BEYAZ, if secili { 0.15 } else if ust { 0.09 } else { 0.05 } * a);
                self.yazi(rt, f, ad, &self.b.orta, dikdortgen(r.left + 12.0, r.top, 110.0, 34.0), if secili { BEYAZ } else { IKINCIL }, a);
                let alfa = yuzde.map(|y| y as f32 / 100.0).unwrap_or(1.0);
                let nr = dikdortgen(r.right - 30.0, r.top + 8.0, 18.0, 18.0);
                self.kutu(rt, f, nr, 9.0, c, alfa.max(0.35) * a);
                f.SetColor(&renk(0xffffff, 0.3 * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: nr, radiusX: 9.0, radiusY: 9.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                self.bolgeler.push((r, Eylem::Hedef(i as u8)));
                self.ipucu_ekle(
                    r,
                    match i {
                        0 => "Ada arka plan rengini ve saydamlığını ayarla",
                        1 => "Ada yazı rengini ve saydamlığını ayarla",
                        _ => "Etkin düğme ve vurgu rengini ayarla",
                    },
                );
            }

            // boyut kaydiricisi (sol sutunun altinda)
            self.yazi(rt, f, crate::i18n::m("Boyut"), &self.b.minik, dikdortgen(cx + 2.0, y0 + 122.0, 44.0, 24.0), IKINCIL, a);
            self.kaydirici_ciz(rt, f, cx + 46.0, y0 + 122.0, 56.0, (g.boyut as f32 - 75.0) / 75.0, g.boyut, a, Eylem::AdaBoyut);
            self.ipucu_ekle(dikdortgen(cx, y0 + 120.0, 156.0, 28.0), "Adanın genel ölçeğini büyüt veya küçült");

            // --- orta: renk alani + ton cubugu ---
            let kilitli_tema = self.tema_acik && self.hedef_renk != 2;
            let renk_su_an = self.hedef_rengi();
            let (_, s_su_an, v_su_an) = rgb_hsv(renk_su_an);
            let px = cx + 172.0;
            let sv = dikdortgen(px, y0 + 2.0, 164.0, 114.0);
            let pa = if kilitli_tema { 0.45 * a } else { a };
            self.kutu(rt, f, sv, 8.0, hsv_rgb(self.ton, 1.0, 1.0), pa);
            self.gecis(rt, sv, 8.0, Vector2 { x: sv.left, y: 0.0 }, Vector2 { x: sv.right, y: 0.0 }, &[(0.0, renk(0xffffff, pa)), (1.0, renk(0xffffff, 0.0))]);
            self.gecis(rt, sv, 8.0, Vector2 { x: 0.0, y: sv.top }, Vector2 { x: 0.0, y: sv.bottom }, &[(0.0, renk(0, 0.0)), (1.0, renk(0, pa))]);
            let mx = sv.left + s_su_an * (sv.right - sv.left);
            let my = sv.top + (1.0 - v_su_an) * (sv.bottom - sv.top);
            f.SetColor(&renk(if v_su_an > 0.6 && s_su_an < 0.5 { 0 } else { 0xffffff }, pa));
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(mx - 6.0, my - 6.0, 12.0, 12.0), radiusX: 6.0, radiusY: 6.0 }, f, 2.0, None::<&ID2D1StrokeStyle>);
            if !kilitli_tema {
                self.bolgeler.push((sv, Eylem::Sv));
                self.ipucu_ekle(sv, "Doygunluk ve parlaklık seç");
            }

            let tr = dikdortgen(px + 174.0, y0 + 2.0, 16.0, 114.0);
            let tonlar: Vec<(f32, D2D1_COLOR_F)> = (0..=6).map(|i| (i as f32 / 6.0, renk(hsv_rgb(i as f32 * 60.0, 1.0, 1.0), pa))).collect();
            self.gecis(rt, tr, 8.0, Vector2 { x: 0.0, y: tr.top }, Vector2 { x: 0.0, y: tr.bottom }, &tonlar);
            let ty = tr.top + self.ton / 360.0 * (tr.bottom - tr.top);
            f.SetColor(&renk(0xffffff, pa));
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(tr.left - 2.0, ty - 3.0, 20.0, 6.0), radiusX: 3.0, radiusY: 3.0 }, f, 2.0, None::<&ID2D1StrokeStyle>);
            if !kilitli_tema {
                let tr_hit = dikdortgen(tr.left - 4.0, tr.top, 24.0, tr.bottom - tr.top);
                self.bolgeler.push((tr_hit, Eylem::Ton));
                self.ipucu_ekle(tr_hit, "Renk tonunu seç");
            }

            // --- sag: kod, hazir renkler, saydamlik ---
            let ix = px + 204.0;
            let iw = cx + cg - ix;
            self.kutu(rt, f, dikdortgen(ix, y0 + 4.0, 20.0, 20.0), 6.0, renk_su_an, pa);
            self.yazi(rt, f, &format!("#{renk_su_an:06X}"), &self.b.orta, dikdortgen(ix + 28.0, y0 + 2.0, iw - 28.0, 24.0), BEYAZ, pa);
            let hazir: &[u32] = match self.hedef_renk {
                0 => &ZEMIN_RENKLERI,
                1 => &YAZI_RENKLERI,
                _ => &VURGU_RENKLERI,
            };
            for (i, &c) in hazir.iter().take(6).enumerate() {
                let r = dikdortgen(ix + i as f32 * 26.0, y0 + 34.0, 20.0, 20.0);
                let ust = !kilitli_tema && self.ustunde(&r);
                self.kutu(rt, f, r, 10.0, c, pa);
                f.SetColor(&renk(0xffffff, if c == renk_su_an { 0.9 } else if ust { 0.5 } else { 0.25 } * pa));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 10.0, radiusY: 10.0 }, f, if c == renk_su_an { 2.0 } else { 1.0 }, None::<&ID2D1StrokeStyle>);
                if !kilitli_tema {
                    self.bolgeler.push((en_az_hedef(r, 24.0), Eylem::HizliRenk(c)));
                }
            }
            if !kilitli_tema {
                self.ipucu_ekle(dikdortgen(ix, y0 + 32.0, 6.0 * 26.0, 24.0), "Hazır renk seç");
            }
            match self.hedef_renk {
                0 | 1 => {
                    self.yazi(rt, f, crate::i18n::m("Saydamlık"), &self.b.minik, dikdortgen(ix, y0 + 64.0, iw, 18.0), IKINCIL, a);
                    let (deger, ipucu) = if self.hedef_renk == 1 {
                        (g.yazi_saydam, "Yazıların saydamlığını ayarla")
                    } else {
                        (g.zemin_saydam, "Tüm adanın genel saydamlığını ayarla")
                    };
                    let oran = (deger as f32 - 30.0) / 70.0;
                    self.kaydirici_ciz(rt, f, ix + 6.0, y0 + 84.0, iw - 58.0, oran, deger, a, Eylem::ZeminSaydam);
                    self.ipucu_ekle(dikdortgen(ix, y0 + 64.0, iw, 46.0), ipucu);
                }
                _ => {
                    let kr = dikdortgen(ix, y0 + 70.0, 110.0, 28.0);
                    let ust = self.ustunde(&kr);
                    self.kutu(rt, f, kr, 8.0, BEYAZ, if g.vurgu.is_none() { 0.18 } else if ust { 0.12 } else { 0.06 } * a);
                    self.yazi(rt, f, crate::i18n::m("Kapaktan al"), &self.b.merkez, kr, BEYAZ, a);
                    self.bolgeler.push((kr, Eylem::Kapaktan));
                    self.ipucu_ekle(kr, "Vurgu rengini çalan şarkının albüm kapağından al");
                }
            }
            if kilitli_tema {
                let nr = dikdortgen(px, y0 + 122.0, cx + cg - px, 24.0);
                self.kutu(rt, f, nr, 7.0, BEYAZ, 0.08 * a);
                self.simge(rt, f, '\u{E72E}', &self.b.simge_kucuk, dikdortgen(nr.left + 6.0, nr.top, 16.0, nr.bottom - nr.top), IKINCIL, a);
                self.yazi(
                    rt,
                    f,
                    crate::i18n::m("Windows Açık Tema aktif · düzenlemek için Genel'den kapatın"),
                    &self.b.minik,
                    dikdortgen(nr.left + 24.0, nr.top, nr.right - nr.left - 30.0, nr.bottom - nr.top),
                    IKINCIL,
                    a,
                );
                self.ipucu_ekle(nr, "Genel ayarlarda 'Windows temasını izle' açıkken zemin ve yazı renkleri kilitlidir");
            }
        }
    }
}

fn secenek_ipucu(k: &str) -> Option<&'static str> {
    Some(match k {
        "muzik" => "Çalan müziği adada göster ve kontrol et",
        "sarki" => "Şarkı değişince kısa bildirim göster",
        "sarki_sozleri" => "Müzik sekmesinde anlık şarkı sözlerini göster",
        "ses_gosterge" => "Ses değişince adada kısa çubuk göster",
        "pano_resim" => "Kopyalanan görselleri de pano geçmişine ekle",
        "pano_sure_ac" => "Sabitlenmemiş pano öğelerini süre dolunca sil",
        "pano_sure_zaman" => "Sabitlenmemiş pano öğelerinin saklanma süresi",
        "bildirim" => "Cihaz bağlanınca veya pil azalınca bildir",
        "sinir" => "Düşük pil uyarısının verileceği yüzde",
        "hatirlat" => "Tam ekran oyun/maç bitince düşük pilleri hatırlat",
        "pil_ses" => "Pil uyarılarında kısa bildirim sesi çal",
        "ag_bildirim" => "İnternet kesilince veya geri gelince bildir",
        "guncelleme_bildirim" => "Yeni Nimbo sürümü çıkınca adada bildir",
        "saat_12" => "Saati 12 saatlik (AM/PM) biçimde göster",
        "saat_saniye" => "Saat kartında saniyeyi de göster",
        "zaman_oyun" => "Zamanlayıcı bitince oyundayken de uyar",
        "zaman_ses" => "Zamanlayıcı bitince uyarı sesi çal",
        "kilit_gosterge" => "Caps Lock / Num Lock değişince kısa göster",
        "kamera_isigi" => "Kamera kullanılırken adada yeşil ışık yak",
        "mik_isigi" => "Mikrofondan ses gelince turuncu ışık yak",
        "oyun" => "Tam ekran uygulama veya oyunda adayı gizle",
        "buyutulmus_ince" => "Bir pencere tam ekran büyütüldüğünde adayı ince şeride küçült",
        "huzme" => "Ada kapalıyken üstte müzikle dalgalanan ince ışık çizgisi",
        "baslangic" => "Bilgisayar açılınca Nimbo kendiliğinden başlasın",
        "rahatsiz" => "Tüm bildirim ve ışıkları geçici olarak sustur",
        "tema_izle" => "Windows açık/koyu temasına göre ada rengini otomatik değiştir",
        _ => return None,
    })
}
