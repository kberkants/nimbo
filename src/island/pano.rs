//! Pano ve dosya rafi sekmeleri.

use super::*;

impl Ada {
    pub(super) unsafe fn pano_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        unsafe {
            if self.raf_ustunde {
                let yari = cg / 2.0 - 5.0;
                let yuk = alt - y0 - 2.0;
                let sol = dikdortgen(cx, y0, yari, yuk);
                let sag = dikdortgen(cx + cg / 2.0 + 5.0, y0, yari, yuk);
                let vurgu = self.vurgu();
                for (r, aktif, sim, baslik, aciklama) in [
                    (sol, !self.raf_sag, S_RAF, "Rafa koy", "Dosyayı geçici tut, sonra sürükle"),
                    (sag, self.raf_sag, S_DONUSTUR, "Dönüştür", "Resim · Ses · Video · Belge"),
                ] {
                    self.kutu(rt, f, r, 12.0, if aktif { vurgu } else { BEYAZ }, if aktif { 0.22 } else { 0.06 } * a);
                    if aktif {
                        f.SetColor(&renk(vurgu, 0.75 * a));
                        rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 12.0, radiusY: 12.0 }, f, 1.5, None::<&ID2D1StrokeStyle>);
                    }
                    self.simge(rt, f, sim, &self.b.simge_buyuk, dikdortgen(r.left, r.top + 34.0, yari, 36.0), if aktif { vurgu } else { IKINCIL }, a);
                    self.yazi(rt, f, crate::i18n::m(baslik), &self.b.buyuk_orta, dikdortgen(r.left + 8.0, r.top + 74.0, yari - 16.0, 26.0), BEYAZ, a);
                    self.yazi(rt, f, crate::i18n::m(aciklama), &self.b.minik_merkez, dikdortgen(r.left + 8.0, r.top + 102.0, yari - 16.0, 20.0), IKINCIL, a);
                }
                return;
            }
            let n = self.pano.ogeler.len();
            let sabitler = self.pano.sabit_sayisi();
            if self.pano_gorunum == 0 && self.pano_ara.is_some() {
                let sorgu = self.pano_ara.clone().unwrap_or_default();
                // arama kutusu baslik yerinde
                let kr = dikdortgen(cx, y0 - 4.0, cg - 36.0, 26.0);
                self.kutu(rt, f, kr, 8.0, BEYAZ, 0.16 * a);
                self.simge(rt, f, '\u{E721}', &self.b.dugme, dikdortgen(kr.left + 4.0, kr.top, 22.0, 26.0), IKINCIL, a);
                let (metin, rm) = if sorgu.is_empty() { (format!("|  {}", crate::i18n::m("Panoda ara…")), IKINCIL) } else { (format!("{sorgu}|"), BEYAZ) };
                self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(kr.left + 30.0, kr.top, cg - 80.0, 26.0), rm, a);
                let xr = dikdortgen(cx + cg - 30.0, y0 - 4.0, 30.0, 26.0);
                let ust = self.ustunde(&xr);
                self.kutu(rt, f, xr, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((xr, Eylem::PanoAraKapat));
            } else {
                let mut fx = cx;
                for (fid, anahtar) in [(0u8, "Tümü"), (1, "Yazı"), (2, "Resim"), (3, "Link")] {
                    let ad = crate::i18n::m(anahtar);
                    let fw = (self.olc(ad, &self.b.minik) + 16.0).max(38.0);
                    let fr = dikdortgen(fx, y0 - 2.0, fw, 22.0);
                    let sec = self.pano_gorunum == 0 && self.pano_filtre == fid;
                    let ust = self.ustunde(&fr);
                    self.kutu(rt, f, fr, 7.0, if sec { self.vurgu() } else { BEYAZ }, if sec { 0.35 } else if ust { 0.14 } else { 0.06 } * a);
                    self.yazi(rt, f, ad, &self.b.minik_merkez, fr, if sec || ust { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((fr, Eylem::PanoFiltre(fid)));
                    fx += fw + 5.0;
                }
                // ayirici + Raf ve Donustur dugmeleri
                f.SetColor(&renk(BEYAZ, 0.14 * a));
                rt.DrawLine(Vector2 { x: fx + 2.0, y: y0 + 2.0 }, Vector2 { x: fx + 2.0, y: y0 + 16.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                fx += 8.0;
                let raf_n = self.raf.dosyalar.len();
                let raf_ad = if raf_n > 0 { format!("{} · {raf_n}", crate::i18n::m("Raf")) } else { crate::i18n::m("Raf").to_string() };
                let don_ad = crate::i18n::m("Dönüştür").to_string();
                for (gid, sim, ad) in [(1u8, S_RAF, raf_ad), (2, S_DONUSTUR, don_ad)] {
                    let tw = self.olc(&ad, &self.b.minik);
                    let gw = (tw + 32.0).max(56.0);
                    let gr = dikdortgen(fx, y0 - 2.0, gw, 22.0);
                    let sec = self.pano_gorunum == gid;
                    let ust = self.ustunde(&gr);
                    self.kutu(rt, f, gr, 7.0, if sec { self.vurgu() } else { BEYAZ }, if sec { 0.35 } else if ust { 0.14 } else { 0.06 } * a);
                    self.simge(rt, f, sim, &self.b.simge_kucuk, dikdortgen(gr.left + 6.0, gr.top, 14.0, 22.0), if sec || ust { BEYAZ } else { IKINCIL }, a);
                    self.yazi(rt, f, &ad, &self.b.minik, dikdortgen(gr.left + 22.0, gr.top, tw + 4.0, 22.0), if sec || ust { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((gr, Eylem::PanoGorunum(gid)));
                    fx += gw + 5.0;
                }
                if self.pano_gorunum == 0 && n > 0 {
                    // ara ve sabitlenmemisleri temizle
                    let ar = dikdortgen(cx + cg - 64.0, y0 - 2.0, 28.0, 22.0);
                    let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 28.0, 22.0);
                    let onay = self.pano_sil_onay.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    for (r, sim, e) in [(ar, '\u{E721}', Eylem::PanoAraAc), (sr, S_COP, Eylem::PanoSifirla)] {
                        let ust = self.ustunde(&r);
                        let kirmizi = onay && e == Eylem::PanoSifirla;
                        if kirmizi {
                            self.kutu(rt, f, r, 7.0, KIRMIZI, 0.85 * a);
                        } else {
                            self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                        }
                        self.simge(rt, f, sim, &self.b.dugme, r, if ust || kirmizi { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, e));
                    }
                } else if self.pano_gorunum == 1 && !self.raf.dosyalar.is_empty() {
                    let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 28.0, 22.0);
                    let ust = self.ustunde(&sr);
                    self.kutu(rt, f, sr, 7.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                    self.simge(rt, f, S_COP, &self.b.dugme, sr, if ust { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((sr, Eylem::RafTemizle));
                }
            }
            if self.pano_gorunum == 1 {
                self.raf_icerik(rt, f, cx, cg, y0 + 26.0, a);
                return;
            }
            if self.pano_gorunum == 2 {
                self.donustur_ciz(rt, f, cx, cg, y0 + 24.0, alt, a);
                return;
            }
            if n == 0 {
                self.ortada_yazi(rt, f, S_PANO, crate::i18n::m("Kopyaladığın yazılar burada görünür"), cx, cg, y0 + 6.0, a);
                return;
            }
            let gorunen = self.pano_gorunen();
            let m = gorunen.len();
            if m == 0 {
                self.yazi(rt, f, crate::i18n::m("Sonuç yok"), &self.b.merkez, dikdortgen(cx, y0 + 60.0, cg, 24.0), IKINCIL, a);
                return;
            }
            let arama = self.pano_ara.as_deref().is_some_and(|s| !s.is_empty());
            self.pano_kaydir = self.pano_kaydir.min(m.saturating_sub(5));
            let bas = self.pano_kaydir;
            // fare satirin ustunde duruyorsa Gezgin tarzi onizleme karti (metin/link/resim)
            enum PanoOnizle {
                Metin { j: usize, metin: String, bilgi: String },
                Resim { hs: u64, bilgi: String, idx: usize },
            }
            let mut onizle: Option<PanoOnizle> = None;
            for (j, &i) in gorunen.iter().skip(bas).take(5).enumerate() {
                let o = &self.pano.ogeler[i];
                let (sabit, zaman) = (o.sabit, o.zaman);
                let metin: String = o.metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
                let y = y0 + 26.0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                let satir_ust = self.ustunde(&satir);
                let govde = dikdortgen(cx + 28.0, y, cg - 58.0, 24.0);
                let govde_ust = self.ustunde(&govde);
                if satir_ust {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                }
                if govde_ust {
                    let ham = &self.pano.ogeler[i];
                    let ne_z = if sabit && ham.resim.is_some() {
                        crate::i18n::m("oturum").to_string()
                    } else if sabit {
                        crate::i18n::m("sabit").to_string()
                    } else {
                        clipboard::ne_zaman(zaman)
                    };
                    if let Some(res) = &ham.resim {
                        onizle = Some(PanoOnizle::Resim {
                            hs: res.hash(),
                            bilgi: format!("{} · {ne_z}", metin),
                            idx: i,
                        });
                    } else {
                        let ham_t = ham.metin.trim();
                        let tur_k = if pano_oge_turu(ham) == 3 { "Link" } else { "Yazı" };
                        let kar = ham_t.chars().count();
                        let sat_n = ham_t.lines().count().max(1);
                        let kar_y = crate::i18n::f("{n} karakter", &[("n", &kar.to_string())]);
                        let bilgi = if sat_n > 1 {
                            let sat_y = crate::i18n::f("{n} satır", &[("n", &sat_n.to_string())]);
                            format!("{} · {kar_y} · {sat_y} · {ne_z}", crate::i18n::m(tur_k))
                        } else {
                            format!("{} · {kar_y} · {ne_z}", crate::i18n::m(tur_k))
                        };
                        onizle = Some(PanoOnizle::Metin {
                            j,
                            metin: ham_t.chars().take(600).collect(),
                            bilgi,
                        });
                    }
                }
                // sabitlenenlerle digerleri arasinda ince cizgi
                if !arama && i == sabitler && sabitler > 0 && j > 0 {
                    f.SetColor(&renk(BEYAZ, 0.08 * a));
                    rt.DrawLine(Vector2 { x: cx + 6.0, y: y - 1.0 }, Vector2 { x: cx + cg - 6.0, y: y - 1.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                }
                let ir = dikdortgen(cx, y, 26.0, 24.0);
                let igne_ust = self.ustunde(&ir);
                self.simge(rt, f, S_IGNE, &self.b.dugme, ir, if sabit { self.vurgu() } else { IKINCIL }, if sabit || igne_ust { a } else { 0.45 * a });
                self.bolgeler.push((ir, Eylem::PanoSabitle(i)));
                let kucuk = self.pano.ogeler[i].resim.as_ref().map(|r| r.hash());
                if let Some(hs) = kucuk {
                    // resim: solda kucuk onizleme, yaninda boyutu
                    let ozellik = D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0,
                        dpiY: 96.0,
                    };
                    if !self.pano_bmp.contains_key(&hs) {
                        if self.pano_bmp.len() >= 16 {
                            self.pano_bmp.clear();
                        }
                        if let Some(px) = self.pano.ogeler[i].resim.as_ref().map(|r| &r.kucuk) {
                            if let Ok(bmp) = rt.CreateBitmap(D2D_SIZE_U { width: clipboard::KUCUK_G, height: clipboard::KUCUK_Y }, Some(px.as_ptr() as *const _), clipboard::KUCUK_G * 4, &ozellik) {
                                self.pano_bmp.insert(hs, bmp);
                            }
                        }
                    }
                    if let Some(bmp) = self.pano_bmp.get(&hs) {
                        let hedef = dikdortgen(cx + 30.0, y + 2.0, 36.0, 20.0);
                        rt.DrawBitmap(bmp, Some(&hedef), a, windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    }
                    self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(cx + 72.0, y, cg - 174.0, 24.0), BEYAZ, a);
                } else {
                    self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(cx + 30.0, y, cg - 132.0, 24.0), BEYAZ, a);
                }
                // sag: sabitlenmislerde ustune gelince siralama oklari, yoksa zaman / tik
                let yeni_kopya = self.pano_kopyalanan.is_some_and(|(k, t)| k == i && t.elapsed() < Duration::from_millis(1500));
                let tutulan = self.pano_surukle.is_some_and(|(k, _, t)| k == i && t);
                if tutulan {
                    self.kutu(rt, f, satir, 6.0, self.vurgu(), 0.25 * a);
                }
                if sabit && (satir_ust || tutulan) && !arama && sabitler > 1 {
                    // tutup surukle isareti
                    self.simge(rt, f, '\u{E76F}', &self.b.dugme, dikdortgen(cx + cg - 62.0, y, 30.0, 24.0), IKINCIL, a);
                } else if yeni_kopya {
                    self.yazi(rt, f, crate::i18n::m("Kopyalandı"), &self.b.minik_sag, dikdortgen(cx + cg - 112.0, y, 78.0, 24.0), self.vurgu(), a);
                } else {
                    let ne = if sabit && self.pano.ogeler[i].resim.is_some() { crate::i18n::m("oturum").to_string() } else if sabit { crate::i18n::m("sabit").to_string() } else { clipboard::ne_zaman(zaman) };
                    self.yazi(rt, f, &ne, &self.b.minik_sag, dikdortgen(cx + cg - 94.0, y, 60.0, 24.0), IKINCIL, a);
                }
                // sadece bu ogeyi sil
                let xr = dikdortgen(cx + cg - 28.0, y, 26.0, 24.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.25 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.6 * a });
                self.bolgeler.push((xr, Eylem::PanoSil(i)));
                self.bolgeler.push((dikdortgen(cx + 28.0, y, cg - 58.0, 24.0), Eylem::PanoKopyala(i)));
            }
            if let Some(on) = onizle {
                let (arka, kenar, arka_a) = if self.tema_acik { (0xffffff, 0x1c1c20, 0.98) } else { (0x1b1b20, BEYAZ, 0.96) };
                match on {
                    PanoOnizle::Metin { j, metin, bilgi } => {
                        let genislik = cg - 24.0;
                        let satirlar: usize = metin.lines().map(|l| (l.chars().count() as f32 * 6.6 / (genislik - 20.0)).ceil().max(1.0) as usize).sum::<usize>().clamp(1, 5);
                        let sy = y0 + 26.0 + j as f32 * 26.0;
                        let (ust_bos, alt_bos) = (sy - 2.0 - (y0 - 4.0), alt - (sy + 26.0));
                        let altta = alt_bos >= satirlar as f32 * 17.0 + 32.0 || alt_bos >= ust_bos;
                        let sigan = (((if altta { alt_bos } else { ust_bos }) - 32.0) / 17.0).floor().max(1.0) as usize;
                        let yuk = satirlar.min(sigan) as f32 * 17.0 + 32.0;
                        let ky = if altta { sy + 26.0 } else { (sy - yuk - 2.0).max(y0 - 2.0) };
                        let kr = dikdortgen(cx + 12.0, ky, genislik, yuk);
                        self.kutu(rt, f, kr, 8.0, arka, arka_a * a);
                        f.SetColor(&renk(kenar, 0.22 * a));
                        rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: kr, radiusX: 8.0, radiusY: 8.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                        self.yazi(rt, f, &metin, &self.b.onizleme, dikdortgen(kr.left + 10.0, kr.top + 6.0, genislik - 20.0, yuk - 26.0), BEYAZ, a);
                        self.yazi(rt, f, &bilgi, &self.b.minik, dikdortgen(kr.left + 10.0, kr.bottom - 20.0, genislik - 20.0, 16.0), IKINCIL, a);
                    }
                    PanoOnizle::Resim { hs, bilgi, idx } => {
                        let ozellik = D2D1_BITMAP_PROPERTIES {
                            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                            dpiX: 96.0,
                            dpiY: 96.0,
                        };
                        if self.pano_buyuk_bmp.as_ref().is_none_or(|b| b.0 != hs) {
                            self.pano_buyuk_bmp = None;
                            if let Some((bg, by, px)) = self.pano.ogeler.get(idx).and_then(|o| o.resim.as_ref()).and_then(|r| r.buyuk_onizleme(240, 102)) {
                                if let Ok(bmp) = rt.CreateBitmap(D2D_SIZE_U { width: bg, height: by }, Some(px.as_ptr() as *const _), bg * 4, &ozellik) {
                                    self.pano_buyuk_bmp = Some((hs, bg, by, bmp));
                                }
                            }
                        }
                        let (bg, by, bmp_opt) = if let Some((_, bg, by, bmp)) = &self.pano_buyuk_bmp {
                            (*bg as f32, *by as f32, Some(bmp.clone()))
                        } else if let Some(bmp) = self.pano_bmp.get(&hs) {
                            (clipboard::KUCUK_G as f32 * 2.0, clipboard::KUCUK_Y as f32 * 2.0, Some(bmp.clone()))
                        } else {
                            (160.0, 90.0, None)
                        };
                        let card_h = (alt - (y0 + 26.0)).max(88.0);
                        let card_w = (bg + 16.0).clamp(150.0, 260.0);
                        let kr = dikdortgen(cx + cg - card_w - 6.0, y0 + 24.0, card_w, card_h);
                        self.kutu(rt, f, kr, 9.0, arka, arka_a * a);
                        f.SetColor(&renk(kenar, 0.24 * a));
                        rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: kr, radiusX: 9.0, radiusY: 9.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                        if let Some(bmp) = bmp_opt {
                            let max_iw = card_w - 16.0;
                            let max_ih = card_h - 26.0;
                            let sc = (max_iw / bg.max(1.0)).min(max_ih / by.max(1.0)).min(1.0);
                            let dw = bg * sc;
                            let dh = by * sc;
                            let dx = kr.left + (card_w - dw) / 2.0;
                            let dy = kr.top + 6.0 + (max_ih - dh) / 2.0;
                            rt.DrawBitmap(&bmp, Some(&dikdortgen(dx, dy, dw, dh)), a, windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        }
                        self.yazi(rt, f, &bilgi, &self.b.minik_merkez, dikdortgen(kr.left + 8.0, kr.bottom - 20.0, card_w - 16.0, 16.0), IKINCIL, a);
                    }
                }
            }
            // kaydirma cubugu: listenin neresindeyiz
            if m > 5 {
                let (ty, tk) = (y0 + 28.0, 5.0 * 26.0 - 6.0);
                let tx = cx + cg + 7.0;
                self.kutu(rt, f, dikdortgen(tx, ty, 3.0, tk), 1.5, BEYAZ, 0.08 * a);
                let boy = (tk * 5.0 / m as f32).max(14.0);
                let yer = (tk - boy) * bas as f32 / (m - 5) as f32;
                self.kutu(rt, f, dikdortgen(tx, ty + yer, 3.0, boy), 1.5, BEYAZ, 0.45 * a);
            }
        }
    }

    unsafe fn raf_icerik(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let n = self.raf.dosyalar.len();
            if n == 0 {
                self.ortada_yazi(rt, f, S_RAF, crate::i18n::m("Dosyayı adanın üstüne bırak, sonra istediğin yere sürükle"), cx, cg, y0 - 8.0, a);
                return;
            }
            let mut raf_ipucu: Option<(usize, String, String)> = None;
            for (j, yol) in self.raf.dosyalar.clone().iter().enumerate() {
                let y = y0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                let govde = dikdortgen(cx, y, cg - 34.0, 24.0);
                if self.ustunde(&satir) {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                }
                self.simge(rt, f, S_DOSYA, &self.b.dugme, dikdortgen(cx, y, 28.0, 24.0), IKINCIL, a);
                let ad = yol.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| yol.to_string_lossy().to_string());
                self.yazi(rt, f, &ad, &self.b.kucuk, dikdortgen(cx + 30.0, y, cg - 140.0, 24.0), BEYAZ, a);
                let boyut = self.raf_boyut.entry(yol.clone()).or_insert_with(|| shelf::boyut_yazisi(yol)).clone();
                if self.ustunde(&govde) {
                    let ext = yol.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_uppercase()).unwrap_or_else(|| "—".into());
                    raf_ipucu = Some((j, ad, format!("{ext} · {boyut}")));
                }
                self.yazi(rt, f, &boyut, &self.b.minik_sag, dikdortgen(cx + cg - 104.0, y, 72.0, 24.0), IKINCIL, a);
                let xr = dikdortgen(cx + cg - 28.0, y, 26.0, 24.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.25 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.6 * a });
                self.bolgeler.push((xr, Eylem::RafSil(j)));
                self.bolgeler.push((govde, Eylem::RafSatir(j)));
            }
            if let Some((j, ad, bilgi)) = raf_ipucu {
                let sy = y0 + j as f32 * 26.0;
                let ky = if sy + 26.0 + 44.0 <= y0 + 130.0 { sy + 26.0 } else { (sy - 46.0).max(y0 - 2.0) };
                let kr = dikdortgen(cx + 12.0, ky, cg - 24.0, 44.0);
                let (arka, kenar, arka_a) = if self.tema_acik { (0xffffff, 0x1c1c20, 0.98) } else { (0x1b1b20, BEYAZ, 0.96) };
                self.kutu(rt, f, kr, 8.0, arka, arka_a * a);
                f.SetColor(&renk(kenar, 0.22 * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: kr, radiusX: 8.0, radiusY: 8.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                self.yazi(rt, f, &ad, &self.b.kucuk, dikdortgen(kr.left + 10.0, kr.top + 4.0, cg - 44.0, 18.0), BEYAZ, a);
                self.yazi(rt, f, &bilgi, &self.b.minik, dikdortgen(kr.left + 10.0, kr.top + 22.0, cg - 44.0, 16.0), IKINCIL, a);
            }
        }
    }

    pub(super) unsafe fn notlar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let secili_renk = crate::notes::NOT_RENKLERI[self.not_yeni_renk as usize % crate::notes::NOT_RENKLERI.len()];
            let kr = dikdortgen(cx, y0 - 2.0, cg - 116.0, 28.0);
            let aktif = self.not_yaz.is_some();
            self.kutu(rt, f, kr, 8.0, if aktif { secili_renk } else { BEYAZ }, if aktif { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, '\u{E70F}', &self.b.dugme, dikdortgen(kr.left + 4.0, kr.top, 24.0, 28.0), if aktif { secili_renk } else { IKINCIL }, a);
            if let Some(y) = &self.not_yaz {
                let metin = format!("{y}|");
                self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(kr.left + 30.0, kr.top, kr.right - kr.left - 36.0, 28.0), BEYAZ, a);
            } else {
                self.yazi(rt, f, crate::i18n::m("Not veya hatırlatıcı yaz (ör. 18:30 ara, 20dk mola)"), &self.b.kucuk, dikdortgen(kr.left + 30.0, kr.top, kr.right - kr.left - 36.0, 28.0), IKINCIL, a);
            }
            self.bolgeler.push((kr, Eylem::NotEkleAc));

            // yeni not icin 6 renk noktasi
            let mut rx = cx + cg - 108.0;
            for (ci, &c) in crate::notes::NOT_RENKLERI.iter().enumerate() {
                let hit = dikdortgen(rx, y0 + 2.0, 18.0, 20.0);
                let pt = Vector2 { x: rx + 9.0, y: y0 + 12.0 };
                let sec = self.not_yeni_renk as usize == ci;
                f.SetColor(&renk(c, if sec || self.ustunde(&hit) { 1.0 } else { 0.72 } * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: pt, radiusX: 6.0, radiusY: 6.0 }, f);
                if sec {
                    f.SetColor(&renk(BEYAZ, 0.95 * a));
                    rt.DrawEllipse(&D2D1_ELLIPSE { point: pt, radiusX: 7.5, radiusY: 7.5 }, f, 1.3, None::<&ID2D1StrokeStyle>);
                }
                self.bolgeler.push((hit, Eylem::NotYeniRenk(ci as u8)));
                rx += 18.0;
            }

            let toplam = self.notlar.ogeler.len();
            if toplam == 0 {
                self.ortada_yazi(rt, f, S_NOT, crate::i18n::m("Henüz not yok"), cx, cg, y0 + 18.0, a);
                return;
            }
            self.not_kaydir = self.not_kaydir.min(toplam.saturating_sub(4));
            let bas = self.not_kaydir;
            let gx = 10.0;
            let kw = (cg - 3.0 * gx) / 4.0;
            let kh = 114.0;
            let ky = y0 + 34.0;

            for (slot, idx) in (bas..(bas + 4).min(toplam)).enumerate() {
                let n = self.notlar.ogeler[idx].clone();
                let kx = cx + slot as f32 * (kw + gx);
                let kr = dikdortgen(kx, ky, kw, kh);
                let rc = crate::notes::NOT_RENKLERI[n.renk as usize % crate::notes::NOT_RENKLERI.len()];
                let ust = self.ustunde(&kr);
                self.kutu(rt, f, kr, 12.0, rc, if ust { 0.24 } else { 0.17 } * a);
                f.SetColor(&renk(rc, 0.55 * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: kr, radiusX: 12.0, radiusY: 12.0 }, f, 1.2, None::<&ID2D1StrokeStyle>);

                // kart ustu: renk degistirme noktasi, hatirlatma ikonu, silme dugmesi
                let rr = dikdortgen(kx + 4.0, ky + 4.0, 20.0, 20.0);
                let r_pt = Vector2 { x: kx + 14.0, y: ky + 14.0 };
                f.SetColor(&renk(rc, if self.ustunde(&rr) { 1.0 } else { 0.85 } * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: r_pt, radiusX: 5.5, radiusY: 5.5 }, f);
                f.SetColor(&renk(BEYAZ, 0.5 * a));
                rt.DrawEllipse(&D2D1_ELLIPSE { point: r_pt, radiusX: 5.5, radiusY: 5.5 }, f, 0.8, None::<&ID2D1StrokeStyle>);
                self.bolgeler.push((rr, Eylem::NotRenk(idx)));
                self.ipucu_ekle(rr, "Rengi değiştir");

                if n.hatirlat_epok.is_some() && !n.bildirildi {
                    self.simge(rt, f, S_SAAT, &self.b.simge_kucuk, dikdortgen(kx + 24.0, ky + 4.0, 18.0, 20.0), rc, a);
                }

                let xr = dikdortgen(kx + kw - 24.0, ky + 4.0, 20.0, 20.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.30 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.simge_kucuk, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.75 * a });
                self.bolgeler.push((xr, Eylem::NotSil(idx)));

                // kart govdesi (sarilmis metin, tiklayinca kopyalar)
                let body = dikdortgen(kx + 8.0, ky + 26.0, kw - 16.0, kh - 34.0);
                self.yazi(rt, f, &n.metin, &self.b.onizleme, body, BEYAZ, a);
                self.bolgeler.push((dikdortgen(kx, ky + 24.0, kw, kh - 24.0), Eylem::NotKopyala(idx)));
            }

            if toplam > 4 {
                self.kutu(rt, f, dikdortgen(cx, y0 + 151.0, cg, 3.0), 1.5, BEYAZ, 0.08 * a);
                let boy = (cg * 4.0 / toplam as f32).max(24.0);
                let yer = (cg - boy) * bas as f32 / (toplam - 4) as f32;
                self.kutu(rt, f, dikdortgen(cx + yer, y0 + 151.0, boy, 3.0), 1.5, BEYAZ, 0.45 * a);
            }
        }
    }
}

/// Pano ogesini turune ayirir: 1 = yazi, 2 = resim, 3 = link.
pub(super) fn pano_oge_turu(o: &crate::clipboard::Oge) -> u8 {
    if o.resim.is_some() {
        2
    } else {
        let t = o.metin.trim();
        if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www.") {
            3
        } else {
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pano_tur_ayrimi() {
        let o = |m: &str, r: bool| crate::clipboard::Oge {
            metin: m.to_string(),
            zaman: std::time::Instant::now(),
            sabit: false,
            resim: if r { Some(crate::clipboard::Resim { dosya: std::path::PathBuf::new(), kucuk: Vec::new(), hash: 1, kalici: false }) } else { None },
        };
        assert_eq!(pano_oge_turu(&o("merhaba", false)), 1);
        assert_eq!(pano_oge_turu(&o("", true)), 2);
        assert_eq!(pano_oge_turu(&o("https://github.com", false)), 3);
        assert_eq!(pano_oge_turu(&o("www.example.com", false)), 3);
    }
}
