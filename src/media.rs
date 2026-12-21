//! Windows'un medya oturumundan (ytm-rs, Spotify, tarayici...) calan sarkiyi okur:
//! ad, sanatci, kaynak program, sure ve konum, kapak resmi (ve ondan cikan vurgu rengi).
//! Onceki / oynat-duraklat / sonraki / konuma git komutlarini gonderir.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Oturum,
    GlobalSystemMediaTransportControlsSessionManager as Yonetici,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Calma,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::Shell::SHCreateMemStream;

use crate::battery::kilit;

/// Kapak: KAPAK_BOY x KAPAK_BOY, BGRA (on carpilmis), ve ondan cikan vurgu rengi (0xRRGGBB).
pub const KAPAK_BOY: u32 = 112;
pub struct Kapak {
    pub bgra: Vec<u8>,
    pub renk: u32,
}

#[derive(Clone, Default)]
pub struct Sarki {
    pub baslik: String,
    pub sanatci: String,
    pub album: String,
    pub kaynak: String,
    pub caliyor: bool,
    /// Sarki suresi (ms); 0 ise bilinmiyor.
    pub sure_ms: u64,
    /// `okundu` anindaki konum (ms).
    pub konum_ms: u64,
    pub okundu: Option<Instant>,
    pub kapak: Option<Arc<Kapak>>,
}

impl Sarki {
    /// Su anki konum: calarken okunduktan beri gecen sure eklenir.
    pub fn simdiki_konum(&self) -> u64 {
        let mut k = self.konum_ms;
        if self.caliyor {
            if let Some(o) = self.okundu {
                k += o.elapsed().as_millis() as u64;
            }
        }
        if self.sure_ms > 0 { k.min(self.sure_ms) } else { k }
    }

    fn ayni_gorunum(&self, b: &Sarki) -> bool {
        self.baslik == b.baslik
            && self.sanatci == b.sanatci
            && self.caliyor == b.caliyor
            && self.sure_ms == b.sure_ms
            && self.kaynak == b.kaynak
            && self.kapak.is_some() == b.kapak.is_some()
            // konum kendiliginden ilerliyor; 2 sn'den fazla kayma (ileri/geri sarma) degisiklik sayilir
            && self.simdiki_konum().abs_diff(b.simdiki_konum()) < 2000
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Komut {
    Onceki,
    OynatDuraklat,
    Sonraki,
    /// Sarkida bu konuma git (ms)
    Konum(u64),
    Yenile,
}

/// Su anki oturum (yoksa None).
pub static SARKI: Mutex<Option<Sarki>> = Mutex::new(None);
/// Son okumada sarki degisti mi (pencere okuyunca sifirlar).
pub static DEGISTI: AtomicBool = AtomicBool::new(false);
/// Muzik ozelligi acik mi.
pub static ACIK: AtomicBool = AtomicBool::new(true);
/// Oyundayken daha seyrek bak.
pub static YAVAS: AtomicBool = AtomicBool::new(false);
static KANAL: Mutex<Option<Sender<Komut>>> = Mutex::new(None);

/// Medya calan programlar (Windows'un medya oturumlari), sirasiyla.
#[derive(Clone, Debug, PartialEq)]
pub struct Kaynak {
    /// Program kimligi + ayni programin kacinci oturumu ("chrome.exe#1")
    pub id: String,
    pub ad: String,
    pub caliyor: bool,
    /// Adada gosterilen bu mu
    pub secili: bool,
    /// Secili ve kullanici sabitledi (baska kaynak calmaya baslasa da degismez)
    pub sabit: bool,
}
pub static KAYNAKLAR: Mutex<Vec<Kaynak>> = Mutex::new(Vec::new());
/// Kullanicinin hareket etmesin diye disladigi uygulama adlari (kucuk harf)
pub static DISLANAN: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// O an medya oturumu olan tum uygulamalar (dislananlar dahil)
pub static TUM_UYGULAMALAR: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Gosterilen kaynak (None: Windows'un simdiki oturumu)
static SECILI: Mutex<Option<String>> = Mutex::new(None);
/// Kullanici kaynagi sabitledi mi
static SABIT: AtomicBool = AtomicBool::new(false);
/// Kendiliginden gecilmeden onceki kaynaklar (en son en sonda): calan biter/durursa bunlara donulur
static ONCEKILER: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Son ileri/geri sarma: (hedef ms, an). Program eski konumu bildirmeye devam ederse bu kullanilir.
static SARMA: Mutex<Option<(u64, Instant)>> = Mutex::new(None);

/// Kullanici bu kaynagi secti: goster, dugmeler ona gitsin ve sabitlensin.
pub fn kaynak_sec(id: &str) {
    *kilit(&SECILI) = Some(id.to_string());
    SABIT.store(true, Ordering::Relaxed);
    kilit(&ONCEKILER).clear();
    komut(Komut::Yenile);
}

/// Sabitlemeyi ac/kapat (secili kaynak icin).
pub fn sabit_degistir() {
    SABIT.fetch_xor(true, Ordering::Relaxed);
    komut(Komut::Yenile);
}

/// Kendiliginden kaynak degistir (sabit degilken): eskisini geri donus listesine koy.
fn otomatik_gec(id: &str) {
    let mut s = kilit(&SECILI);
    if s.as_deref() == Some(id) {
        return;
    }
    let mut o = kilit(&ONCEKILER);
    if let Some(eski) = s.take() {
        o.retain(|x| *x != eski);
        o.push(eski);
        if o.len() > 6 {
            o.remove(0);
        }
    }
    o.retain(|x| x != id);
    *s = Some(id.to_string());
}

/// Butun oturumlar ve kimlikleri (dislanan uygulamalar filtrelenir, tum adlar TUM_UYGULAMALAR'a yazilir).
fn oturumlar(y: &Yonetici) -> Vec<(String, Oturum)> {
    let mut v: Vec<(String, Oturum)> = Vec::new();
    let mut adlar: Vec<String> = Vec::new();
    let dislanan = kilit(&DISLANAN).clone();
    let Ok(liste) = y.GetSessions() else {
        *kilit(&TUM_UYGULAMALAR) = adlar;
        return v;
    };
    let n = liste.Size().unwrap_or(0);
    for i in 0..n {
        let Ok(o) = liste.GetAt(i) else { continue };
        let aumid = o.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
        let ad = kaynak_adi(&aumid);
        if !ad.is_empty() && !adlar.iter().any(|x| x.eq_ignore_ascii_case(&ad)) {
            adlar.push(ad.clone());
        }
        if dislanan.iter().any(|d| d == &ad.to_lowercase()) {
            continue;
        }
        let sira = v.iter().filter(|(id, _)| id.rsplit_once('#').map(|x| x.0) == Some(aumid.as_str())).count();
        v.push((format!("{aumid}#{sira}"), o));
    }
    *kilit(&TUM_UYGULAMALAR) = adlar;
    v
}

/// Gosterilecek oturum: secilen varsa o, yoksa Windows'un simdiki oturumu.
fn secili_oturum(y: &Yonetici) -> Option<(String, Oturum)> {
    secili_oturum_listeden(y, &oturumlar(y))
}

fn secili_oturum_listeden(y: &Yonetici, liste: &[(String, Oturum)]) -> Option<(String, Oturum)> {
    if liste.is_empty() {
        return None;
    }
    let secili = kilit(&SECILI).clone();
    if let Some(id) = secili {
        if let Some(x) = liste.iter().find(|(i, _)| *i == id) {
            return Some(x.clone());
        }
    }
    if let Ok(simdiki) = y.GetCurrentSession() {
        if let Ok(aumid) = simdiki.SourceAppUserModelId().map(|s| s.to_string_lossy()) {
            if let Some(x) = liste.iter().find(|(i, _)| i.rsplit_once('#').map(|x| x.0) == Some(aumid.as_str())) {
                return Some(x.clone());
            }
        }
    }
    liste.first().cloned()
}

fn caliyor_mu(o: &Oturum) -> bool {
    o.GetPlaybackInfo().and_then(|b| b.PlaybackStatus()).map(|d| d == Calma::Playing).unwrap_or(false)
}

pub fn komut(k: Komut) {
    // sarmada cubuk hemen yeni yere gecsin (programin cevabini bekleme)
    if let Komut::Konum(ms) = k {
        *kilit(&SARMA) = Some((ms, Instant::now()));
        if let Some(s) = kilit(&SARKI).as_mut() {
            s.konum_ms = ms;
            s.okundu = Some(Instant::now());
        }
    }
    if let Some(t) = kilit(&KANAL).as_ref() {
        let _ = t.send(k);
    }
}

pub fn baslat(haber: fn()) {
    let (tx, rx) = mpsc::channel::<Komut>();
    *kilit(&KANAL) = Some(tx);
    std::thread::Builder::new()
        .name("muzik".into())
        .stack_size(512 * 1024)
        .spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let wic: Option<IWICImagingFactory> =
                unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };
            let mut yonetici: Option<Yonetici> = None;
            let mut ilk = true;
            // kapak: hangi sarki icin, kac kez denendi
            let mut kapak_anahtar = String::new();
            let mut kapak: Option<Arc<Kapak>> = None;
            let mut kapak_deneme = 0u8;
            let mut kapak_son_deneme: Option<Instant> = None;
            // bu turda calan bir kaynak var mi (yoksa daha seyrek bakilir)
            let mut biri_caliyor = false;
            // secili kaynak ne zamandan beri calmiyor
            let mut sessiz_bas: Option<(String, Instant)> = None;
            loop {
                if ACIK.load(Ordering::Relaxed) {
                    if yonetici.is_none() {
                        yonetici = Yonetici::RequestAsync().and_then(|o| o.join()).ok();
                    }
                    // kaynak listesi; yeni calmaya baslayan bir kaynak olursa ona gec
                    let mut oturum_secili: Option<Oturum> = None;
                    if let Some(y) = yonetici.as_ref() {
                        let liste = oturumlar(y);
                        // her oturumun calma durumu turda bir kez okunur
                        let calan: Vec<bool> = liste.iter().map(|(_, o)| caliyor_mu(o)).collect();
                        biri_caliyor = calan.iter().any(|c| *c);
                        let onceki = kilit(&KAYNAKLAR).clone();
                        // sabitlenen kaynak kapandiysa: ayni uygulamanin tek kalan oturumu varsa sabitlemeyi ona tasi
                        let sec = kilit(&SECILI).clone();
                        if SABIT.load(Ordering::Relaxed) && !sec.as_ref().is_some_and(|s| liste.iter().any(|(i, _)| i == s)) {
                            let yeni = sec.as_deref().and_then(|s| {
                                let uygulama = s.rsplit_once('#').map(|x| x.0).unwrap_or(s);
                                let mut ayni = liste.iter().filter(|(i, _)| i.rsplit_once('#').map(|x| x.0).unwrap_or(i.as_str()) == uygulama);
                                match (ayni.next(), ayni.next()) {
                                    (Some((id, _)), None) => Some(id.clone()),
                                    _ => None,
                                }
                            });
                            if let Some(id) = yeni {
                                *kilit(&SECILI) = Some(id);
                            } else {
                                SABIT.store(false, Ordering::Relaxed);
                            }
                        }
                        let sabit = SABIT.load(Ordering::Relaxed);
                        if !sabit {
                            for ((id, _), c) in liste.iter().zip(&calan) {
                                if !ilk && *c && !onceki.iter().any(|k| k.id == *id && k.caliyor) {
                                    otomatik_gec(id);
                                }
                            }
                            // gosterilen kaynak durdu/kapandi: baska calan varsa 2 sn sonra ona,
                            // hic calan yoksa yalnizca kaynak kapandiysa hemen oncekine don; durakladiysa yerinde kal
                            let sec = kilit(&SECILI).clone();
                            if let Some(sec) = sec {
                                let sira = liste.iter().position(|(i, _)| *i == sec);
                                let caliyor = sira.is_some_and(|i| calan[i]);
                                if caliyor {
                                    sessiz_bas = None;
                                } else {
                                    let bas = match &sessiz_bas {
                                        Some((i, t)) if *i == sec => *t,
                                        _ => {
                                            sessiz_bas = Some((sec.clone(), Instant::now()));
                                            Instant::now()
                                        }
                                    };
                                    let gecen = bas.elapsed();
                                    let calan_baska = liste.iter().zip(&calan).filter(|(_, c)| **c).map(|((i, _), _)| i.clone()).collect::<Vec<_>>();
                                    let oncekiler = kilit(&ONCEKILER).clone();
                                    let hedef = if !calan_baska.is_empty() && gecen >= Duration::from_secs(2) {
                                        // calanlardan en son gosterileni, yoksa ilki
                                        oncekiler.iter().rev().find(|o| calan_baska.contains(o)).cloned().or_else(|| calan_baska.first().cloned())
                                    } else if calan_baska.is_empty() && sira.is_none() {
                                        oncekiler.iter().rev().find(|o| liste.iter().any(|(i, _)| i == *o)).cloned()
                                    } else {
                                        None
                                    };
                                    if let Some(h) = hedef {
                                        *kilit(&SECILI) = Some(h.clone());
                                        kilit(&ONCEKILER).retain(|x| *x != h);
                                        sessiz_bas = None;
                                    }
                                }
                            }
                        }
                        let secili = secili_oturum_listeden(y, &liste);
                        oturum_secili = secili.as_ref().map(|x| x.1.clone());
                        let secili = secili.map(|x| x.0);
                        let yeni: Vec<Kaynak> = liste
                            .iter()
                            .zip(&calan)
                            .map(|((id, _), c)| Kaynak {
                                id: id.clone(),
                                ad: kaynak_adi(id.rsplit_once('#').map(|x| x.0).unwrap_or(id)),
                                caliyor: *c,
                                secili: secili.as_deref() == Some(id.as_str()),
                                sabit: sabit && secili.as_deref() == Some(id.as_str()),
                            })
                            .collect();
                        if yeni != onceki {
                            *kilit(&KAYNAKLAR) = yeni;
                            haber();
                        }
                    }
                    let oturum = oturum_secili;
                    // medya ozellikleri bir kez alinir (sarki + kapak ayni nesneden)
                    let ozellik = oturum.as_ref().and_then(|o| o.TryGetMediaPropertiesAsync().and_then(|a| a.join()).ok());
                    let mut yeni = oturum.as_ref().zip(ozellik.as_ref()).and_then(|(o, p)| oku(o, p));
                    // sardiktan sonra program bir sure eski konumu bildirebilir: beklenen konumu kullan
                    if let Some(s) = yeni.as_mut() {
                        let mut sarma = kilit(&SARMA);
                        if let Some((hedef, t)) = *sarma {
                            let beklenen = if s.caliyor { hedef + t.elapsed().as_millis() as u64 } else { hedef };
                            if t.elapsed() > Duration::from_secs(4) || s.konum_ms.abs_diff(beklenen) < 1500 {
                                *sarma = None;
                            } else {
                                s.konum_ms = if s.sure_ms > 0 { beklenen.min(s.sure_ms) } else { beklenen };
                            }
                        }
                    }
                    if let Some(s) = yeni.as_mut() {
                        let anahtar = format!("{}\u{1}{}", s.baslik, s.sanatci);
                        if anahtar != kapak_anahtar {
                            kapak_anahtar = anahtar;
                            kapak = None;
                            kapak_deneme = 0;
                            kapak_son_deneme = None;
                        }
                        // kapak bazen sarki adindan biraz sonra gelir: birkac kez dene, olmazsa sogumadan sonra yine dene
                        if kapak.is_none()
                            && (kapak_deneme < 4 || kapak_son_deneme.is_some_and(|t| t.elapsed() >= Duration::from_secs(30)))
                        {
                            if kapak_deneme >= 4 {
                                kapak_deneme = 0;
                            }
                            kapak_deneme += 1;
                            kapak_son_deneme = Some(Instant::now());
                            kapak = wic.as_ref().zip(ozellik.as_ref()).and_then(|(w, p)| kapak_oku(p, w)).map(Arc::new);
                        }
                        s.kapak = kapak.clone();
                    }
                    let mut eski = kilit(&SARKI);
                    let degisti = match (&*eski, &yeni) {
                        (Some(a), Some(b)) => !a.ayni_gorunum(b),
                        (None, None) => false,
                        _ => true,
                    };
                    if degisti {
                        let sarki_degisti = match (&*eski, &yeni) {
                            (Some(a), Some(b)) => a.baslik != b.baslik || a.sanatci != b.sanatci,
                            (None, Some(b)) => !b.baslik.is_empty(),
                            _ => false,
                        };
                        if sarki_degisti && !ilk && yeni.as_ref().is_some_and(|s| s.caliyor) {
                            DEGISTI.store(true, Ordering::Relaxed);
                        }
                        *eski = yeni;
                        drop(eski);
                        haber();
                    } else if let (Some(a), Some(b)) = (eski.as_mut(), yeni) {
                        // gorunen bir sey degismedi ama konumu tazele
                        a.konum_ms = b.konum_ms;
                        a.okundu = b.okundu;
                    }
                    ilk = false;
                } else {
                    let a = kilit(&SARKI).take().is_some();
                    let b = {
                        let mut k = kilit(&KAYNAKLAR);
                        let var = !k.is_empty();
                        k.clear();
                        var
                    };
                    if a || b {
                        haber();
                    }
                }

                // hicbir sey calmiyorsa 2 sn'de bir bakmak yeter (dugme komutlari yine aninda islenir)
                let bekle = if YAVAS.load(Ordering::Relaxed) || !ACIK.load(Ordering::Relaxed) {
                    5000
                } else if biri_caliyor || kilit(&SARKI).as_ref().is_some_and(|s| s.caliyor) {
                    1000
                } else {
                    2000
                };
                match rx.recv_timeout(Duration::from_millis(bekle)) {
                    Ok(mut k) => {
                        // surukleme sirasinda biriken sarma komutlarindan sadece sonuncusu islenir
                        if matches!(k, Komut::Konum(_)) {
                            while let Ok(s) = rx.try_recv() {
                                if matches!(s, Komut::Konum(_)) {
                                    k = s;
                                } else {
                                    let _ = kilit(&KANAL).as_ref().map(|t| t.send(s));
                                    break;
                                }
                            }
                        }
                        if let Some(o) = yonetici.as_ref().and_then(secili_oturum).map(|x| x.1) {
                            let sonuc = match k {
                                Komut::Onceki => o.TrySkipPreviousAsync().and_then(|a| a.join()),
                                Komut::OynatDuraklat => o.TryTogglePlayPauseAsync().and_then(|a| a.join()),
                                Komut::Sonraki => o.TrySkipNextAsync().and_then(|a| a.join()),
                                Komut::Konum(ms) => {
                                    o.TryChangePlaybackPositionAsync(ms as i64 * 10_000).and_then(|a| a.join())
                                }
                                Komut::Yenile => Ok(true),
                            };
                            if !matches!(k, Komut::Yenile) {
                                crate::settings::gunluk(&format!("muzik komutu {k:?}: {sonuc:?}"));
                            }
                        }
                        // komuttan sonra durumu cabuk guncelle
                        std::thread::sleep(Duration::from_millis(150));
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        })
        .ok();
}

/// "Spotify.exe", "308046B0AF4A39CB" gibi kimliklerden okunabilir bir ad.
fn kaynak_adi(id: &str) -> String {
    let son = id.rsplit(['\\', '/', '!']).next().unwrap_or(id);
    let ad = son.strip_suffix(".exe").or_else(|| son.strip_suffix(".EXE")).unwrap_or(son);
    let kucuk = ad.to_lowercase();
    if kucuk.contains("spotify") {
        "Spotify".into()
    } else if kucuk.contains("chrome") {
        "Chrome".into()
    } else if kucuk.contains("msedge") {
        "Edge".into()
    } else if kucuk.contains("firefox") {
        "Firefox".into()
    } else if kucuk.contains("opera") {
        "Opera".into()
    } else if kucuk.contains("ytm") {
        "ytm-rs".into()
    } else {
        ad.to_string()
    }
}

fn oku(o: &Oturum, p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Sarki> {
    let caliyor = o
        .GetPlaybackInfo()
        .and_then(|b| b.PlaybackStatus())
        .map(|d| d == Calma::Playing)
        .unwrap_or(false);
    let baslik = p.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
    let sanatci = p.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
    let album = p.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default();
    if baslik.is_empty() && sanatci.is_empty() {
        return None;
    }
    let kaynak = o.SourceAppUserModelId().map(|s| kaynak_adi(&s.to_string_lossy())).unwrap_or_default();
    let (mut sure_ms, mut konum_ms) = (0u64, 0u64);
    if let Ok(z) = o.GetTimelineProperties() {
        let bas = z.StartTime().map(|t| t.duration).unwrap_or(0);
        let son = z.EndTime().map(|t| t.duration).unwrap_or(0);
        let kon = z.Position().map(|t| t.duration).unwrap_or(0);
        sure_ms = son.saturating_sub(bas).max(0) as u64 / 10_000;
        konum_ms = kon.saturating_sub(bas).max(0) as u64 / 10_000;
        // Konum, son guncellendigi andaki deger: calarken aradan gecen sureyi ekle
        if caliyor {
            if let Ok(g) = z.LastUpdatedTime() {
                let simdi = unsafe { GetSystemTimeAsFileTime() };
                let simdi = ((simdi.dwHighDateTime as i64) << 32) | simdi.dwLowDateTime as i64;
                let fark = simdi.saturating_sub(g.universal_time) / 10_000;
                if (0..6 * 3600 * 1000).contains(&fark) {
                    konum_ms += fark as u64;
                }
            }
        }
        if sure_ms > 0 {
            konum_ms = konum_ms.min(sure_ms);
        }
    }
    Some(Sarki {
        baslik,
        sanatci,
        album,
        kaynak,
        caliyor,
        sure_ms,
        konum_ms,
        okundu: Some(Instant::now()),
        kapak: None,
    })
}

/// Kapak resmini okur, ortadan kare kirpip KAPAK_BOY'a kucultur.
fn kapak_oku(p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties, wic: &IWICImagingFactory) -> Option<Kapak> {
    let ref_ = p.Thumbnail().ok()?;
    let akis = ref_.OpenReadAsync().and_then(|a| a.join()).ok()?;
    let boy_u64 = akis.Size().ok()?;
    if boy_u64 == 0 || boy_u64 > 8 * 1024 * 1024 {
        return None;
    }
    let boy = boy_u64 as u32;
    let tampon = Buffer::Create(boy).ok()?;
    let ib = akis.ReadAsync(&tampon, boy, InputStreamOptions::None).and_then(|a| a.join()).ok()?;
    let n = ib.Length().ok()? as usize;
    let mut bayt = vec![0u8; n];
    DataReader::FromBuffer(&ib).and_then(|r| r.ReadBytes(&mut bayt)).ok()?;

    unsafe {
        let akis = SHCreateMemStream(Some(&bayt))?;
        let coz = wic.CreateDecoderFromStream(&akis, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let kare = coz.GetFrame(0).ok()?;
        let (mut g, mut y) = (0u32, 0u32);
        kare.GetSize(&mut g, &mut y).ok()?;
        if g == 0 || y == 0 {
            return None;
        }
        // kisa kenar KAPAK_BOY olacak sekilde kucult, sonra ortadan kare kes
        let k = KAPAK_BOY as f32 / g.min(y) as f32;
        let (sg, sy) = (((g as f32 * k).round() as u32).max(KAPAK_BOY), ((y as f32 * k).round() as u32).max(KAPAK_BOY));
        let olcek = wic.CreateBitmapScaler().ok()?;
        olcek.Initialize(&kare, sg, sy, WICBitmapInterpolationModeFant).ok()?;
        let cevir = wic.CreateFormatConverter().ok()?;
        cevir
            .Initialize(&olcek, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        let r = WICRect {
            X: ((sg - KAPAK_BOY) / 2) as i32,
            Y: ((sy - KAPAK_BOY) / 2) as i32,
            Width: KAPAK_BOY as i32,
            Height: KAPAK_BOY as i32,
        };
        let mut bgra = vec![0u8; (KAPAK_BOY * KAPAK_BOY * 4) as usize];
        cevir.CopyPixels(&r, KAPAK_BOY * 4, &mut bgra).ok()?;
        let renk = vurgu_rengi(&bgra);
        Some(Kapak { bgra, renk })
    }
}

/// Kapagin ortalama renginden, koyu zeminde secilecek kadar canli bir vurgu rengi.
fn vurgu_rengi(bgra: &[u8]) -> u32 {
    // Doygun pikselleri daha agir say: gri/siyah alanlar rengi soldurmasin
    let (mut r, mut g, mut b, mut top) = (0f32, 0f32, 0f32, 0f32);
    for p in bgra.chunks_exact(4) {
        let (pb, pg, pr) = (p[0] as f32, p[1] as f32, p[2] as f32);
        let mx = pr.max(pg).max(pb);
        let mn = pr.min(pg).min(pb);
        let a = 0.05 + (mx - mn) / 255.0;
        r += pr * a;
        g += pg * a;
        b += pb * a;
        top += a;
    }
    if top <= 0.0 {
        return 0x2fd6a0;
    }
    let (r, g, b) = (r / top / 255.0, g / top / 255.0, b / top / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    if mx <= 0.0 || d / mx < 0.12 {
        return 0x2fd6a0; // renksiz kapak: varsayilan yesil
    }
    let mut h = if mx == r {
        ((g - b) / d) % 6.0
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;
    if h < 0.0 {
        h += 360.0;
    }
    let s = (d / mx).max(0.5).min(0.85);
    let v = mx.max(0.85);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |f: f32| (((f + m) * 255.0).round() as u32).min(255);
    (to(r1) << 16) | (to(g1) << 8) | to(b1)
}

/// Kapaga tiklaninca calan programin penceresini one getirir (en iyi tahmin: program adi, kaynak
/// kimligiyle eslesen ilk gorunen pencere). Bulamazsa false.
pub fn kaynagi_one_getir(id: &str) -> bool {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let aumid = id.rsplit_once('#').map(|x| x.0).unwrap_or(id).to_lowercase();
    if aumid.is_empty() {
        return false;
    }
    struct Ara {
        aumid: String,
        bulunan: Option<HWND>,
    }
    unsafe extern "system" fn gez(h: HWND, p: LPARAM) -> windows::core::BOOL {
        unsafe {
            let a = &mut *(p.0 as *mut Ara);
            if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return true.into();
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let Ok(ph) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
            let mut tampon = [0u16; 520];
            let mut n = tampon.len() as u32;
            let tamam = QueryFullProcessImageNameW(ph, PROCESS_NAME_FORMAT(0), windows::core::PWSTR(tampon.as_mut_ptr()), &mut n).is_ok();
            let _ = CloseHandle(ph);
            if tamam {
                let yol = String::from_utf16_lossy(&tampon[..n as usize]).to_lowercase();
                let ad = yol.rsplit('\\').next().unwrap_or("").strip_suffix(".exe").unwrap_or_else(|| yol.rsplit('\\').next().unwrap_or("")).to_string();
                let aranan = a.aumid.strip_suffix(".exe").unwrap_or(&a.aumid);
                if ad.len() >= 3 && aranan.len() >= 3 && (a.aumid.contains(&ad) || ad.contains(aranan)) {
                    a.bulunan = Some(h);
                    return false.into();
                }
            }
            true.into()
        }
    }
    let mut a = Ara { aumid, bulunan: None };
    unsafe {
        let _ = EnumWindows(Some(gez), LPARAM(&mut a as *mut Ara as isize));
        let Some(h) = a.bulunan else { return false };
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // tiklama bizim penceremizden geldi; yine de Windows arka plandan one almayi engelleyebilir
        windows::Win32::UI::Input::KeyboardAndMouse::keybd_event(0x12, 0, Default::default(), 0);
        windows::Win32::UI::Input::KeyboardAndMouse::keybd_event(0x12, 0, windows::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(h);
    }
    true
}

#[cfg(test)]
mod testler {
    #[test]
    fn dislanan_eslesme() {
        let ad = super::kaynak_adi("chrome.exe");
        assert_eq!(ad, "Chrome");
        let dislanan = vec!["chrome".to_string()];
        assert!(dislanan.iter().any(|d| d == &ad.to_lowercase()));
    }
}
