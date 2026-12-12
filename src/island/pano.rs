//! Pano ve dosya rafi sekmeleri.

use super::*;

impl Ada {
    pub(super) unsafe fn pano_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        unsafe {
            let n = self.pano.ogeler.len();
            let sabitler = self.pano.sabit_sayisi();
            if let Some(sorgu) = self.pano_ara.clone() {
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
                let baslik = if n == 0 { crate::i18n::m("Son kopyalananlar").to_string() } else { format!("{} · {n}", crate::i18n::m("Son kopyalananlar")) };
                self.yazi(rt, f, &baslik, &self.b.minik, dikdortgen(cx, y0, 300.0, 20.0), IKINCIL, a);
                if n > 0 {
                    // ara ve sabitlenmemisleri temizle
                    let ar = dikdortgen(cx + cg - 66.0, y0 - 2.0, 30.0, 24.0);
                    let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 30.0, 24.0);
                    let onay = self.pano_sil_onay.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    for (r, sim, e) in [(ar, '\u{E721}', Eylem::PanoAraAc), (sr, S_COP, Eylem::PanoSifirla)] {
                        let ust = self.ustunde(&r);
                        let kirmizi = onay && e == Eylem::PanoSifirla;
                        if kirmizi {
                            self.kutu(rt, f, r, 8.0, KIRMIZI, 0.85 * a);
                        } else {
                            self.kutu(rt, f, r, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                        }
                        self.simge(rt, f, sim, &self.b.dugme, r, if ust || kirmizi { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, e));
                    }
                }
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
            let bas = self.pano_kaydir.min(m.saturating_sub(5));
            // uzun ya da cok satirli ogenin ustune gelince tam metin (satir no, metin)
            let mut ipucu: Option<(usize, String)> = None;
            for (j, &i) in gorunen.iter().skip(bas).take(5).enumerate() {
                let o = &self.pano.ogeler[i];
                let (sabit, zaman) = (o.sabit, o.zaman);
                let metin: String = o.metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
                let y = y0 + 26.0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                let satir_ust = self.ustunde(&satir);
                if satir_ust {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                    let ham = &self.pano.ogeler[i];
                    if ham.resim.is_none() && (ham.metin.trim().contains('\n') || self.olc(&metin, &self.b.kucuk) > cg - 132.0) {
                        ipucu = Some((j, ham.metin.trim().chars().take(600).collect()));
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
            if let Some((j, tam)) = ipucu {
                // fare satirin ustunde duruyorsa tam metin kutusu (ilk satirlar sagda/solda kirpilmasin diye 8 satirla sinirli)
                let genislik = cg - 24.0;
                let satirlar: usize = tam.lines().map(|l| (l.chars().count() as f32 * 6.6 / (genislik - 20.0)).ceil().max(1.0) as usize).sum::<usize>().min(8);
                // kutu sekme cubuguna ya da adanin altina tasmasin: satirin altinda/ustunde hangi taraf genisse oraya, sigacak kadar
                let sy = y0 + 26.0 + j as f32 * 26.0;
                let (ust_bos, alt_bos) = (sy - 2.0 - (y0 - 4.0), alt - (sy + 26.0));
                let altta = alt_bos >= satirlar as f32 * 17.0 + 14.0 || alt_bos >= ust_bos;
                let sigan = (((if altta { alt_bos } else { ust_bos }) - 14.0) / 17.0).floor().max(1.0) as usize;
                let yuk = satirlar.min(sigan) as f32 * 17.0 + 14.0;
                let ky = if altta { sy + 26.0 } else { sy - yuk - 2.0 };
                let kr = dikdortgen(cx + 12.0, ky, genislik, yuk);
                self.kutu(rt, f, kr, 8.0, ZEMIN, 0.97 * a);
                self.kutu(rt, f, kr, 8.0, BEYAZ, 0.12 * a);
                self.yazi(rt, f, &tam, &self.b.onizleme, dikdortgen(kr.left + 10.0, kr.top + 6.0, genislik - 20.0, yuk - 12.0), BEYAZ, a);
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

    pub(super) unsafe fn raf_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let n = self.raf.dosyalar.len();
            if self.raf_ustunde {
                self.kutu(rt, f, dikdortgen(cx - 4.0, y0 - 4.0, cg + 8.0, 5.0 * 26.0 + 36.0), 12.0, self.vurgu(), 0.18 * a);
            }
            if n == 0 {
                let m = if self.raf_ustunde { "Bırak, rafa girsin" } else { "Dosyayı adanın üstüne bırak, sonra istediğin yere sürükle" };
                self.ortada_yazi(rt, f, S_RAF, crate::i18n::m(m), cx, cg, y0 + 6.0, a);
                return;
            }
            self.yazi(rt, f, &crate::i18n::f("Raf · {n}", &[("n", &n.to_string())]), &self.b.orta, dikdortgen(cx + 4.0, y0 - 2.0, cg - 80.0, 24.0), IKINCIL, a);
            let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 30.0, 24.0);
            let ust = self.ustunde(&sr);
            self.kutu(rt, f, sr, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
            self.simge(rt, f, S_COP, &self.b.dugme, sr, if ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((sr, Eylem::RafTemizle));
            for (j, yol) in self.raf.dosyalar.clone().iter().enumerate() {
                let y = y0 + 26.0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                if self.ustunde(&satir) {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                }
                self.simge(rt, f, S_DOSYA, &self.b.dugme, dikdortgen(cx, y, 28.0, 24.0), IKINCIL, a);
                let ad = yol.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| yol.to_string_lossy().to_string());
                self.yazi(rt, f, &ad, &self.b.kucuk, dikdortgen(cx + 30.0, y, cg - 140.0, 24.0), BEYAZ, a);
                let boyut = self.raf_boyut.entry(yol.clone()).or_insert_with(|| shelf::boyut_yazisi(yol)).clone();
                self.yazi(rt, f, &boyut, &self.b.minik_sag, dikdortgen(cx + cg - 104.0, y, 72.0, 24.0), IKINCIL, a);
                let xr = dikdortgen(cx + cg - 28.0, y, 26.0, 24.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.25 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.6 * a });
                self.bolgeler.push((xr, Eylem::RafSil(j)));
                self.bolgeler.push((dikdortgen(cx, y, cg - 34.0, 24.0), Eylem::RafSatir(j)));
            }
        }
    }
}
