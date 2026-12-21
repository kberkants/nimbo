//! Ada penceresi: secilen ekranin ust ortasinda duran, acilip kapanan serit.
//! Tek, sabit boyutlu katmanli pencere; Direct2D (yazilim modu) ile 32 bitlik bir resme cizilir ve
//! UpdateLayeredWindow ile ekrana verilir. Saydam pikseller tiklamayi alttaki pencereye gecirir.
//!
//! Acik halde ustte sekmeler vardir; farenin simgenin ustune gelmesi sekmeyi degistirir.

mod anim;
mod ayar;
pub mod cark;
mod cihaz;
mod ciz;
mod donanim;
mod donustur;
mod durum;
mod girdi;
mod hava;
mod muzik;
mod pano;
pub mod refleks;
pub(crate) mod renk;
mod saat;

use anim::{ANIM_SURUYOR, anim_kare_baslat, anim_kare_durdur};
use ciz::en_az_hedef;
use renk::{hsv_rgb, renk_yuk, rgb_hsv};

use crate::settings::{Ayarlar, gunluk};
use crate::weather::{self, Gok, Hava};
use crate::media::{self, KAPAK_BOY, Kapak, Komut, Sarki};
use crate::clipboard::{self, Pano};
use crate::shelf::{self, Raf};
use crate::battery::{self, Cihaz, Hal, Olay, OlayTur};
use crate::clock::{self, Kronometre, Zamanlayici};
use crate::audio::{self, Ses, SesDurum};
use crate::system::Sistem;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ELLIPSE, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, ID2D1BitmapBrush, ID2D1LinearGradientBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTypography,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetMonitorInfoW, HBITMAP, HDC,
    HGDIOBJ, HMONITOR, MONITORINFO, MONITORINFOEXW, SelectObject,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, KillTimer, MONITORINFOF_PRIMARY, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
};
use windows::core::{BOOL, w};
use windows_numerics::{Matrix3x2, Vector2};

/// Pencerenin sabit boyutu (dp). Cizilen serit bunun icinde ortalanir.
pub const PEN_G: f32 = 640.0;
pub const PEN_Y: f32 = 280.0;
/// Acik halin boyutu
const ACIK_G: f32 = 600.0;
const ACIK_Y: f32 = 214.0;

pub const ZAMAN_ANIM: usize = 1;
pub const ZAMAN_KAPAT: usize = 2;
pub const ZAMAN_SANIYE: usize = 3;
pub const ZAMAN_CANLI: usize = 5;
pub const ZAMAN_OSD: usize = 6;
/// Tiklama gecirirken fareyi yoklama (ana dosyadaki 7 kilit zamanlayicisi)
pub const ZAMAN_GECIS: usize = 8;
pub const ZAMAN_IPUCU: usize = 9;

const BILDIRIM_SURE: Duration = Duration::from_secs(4);

// Renkler
const ZEMIN: u32 = 0x0d0d0f;
const YESIL: u32 = 0x2fd6a0;
/// Varsayilan sabit tema rengi (loş mavi-mor)
pub const TEMA: u32 = 0x8a8ff0;
const SARI: u32 = 0xf5b342;
const KIRMIZI: u32 = 0xff5a5a;
const MAVI: u32 = 0x5aa0ff;
const BEYAZ: u32 = 0xffffff;
const IKINCIL: u32 = 0x9a9aa0;
const CIZGI: u32 = 0x6e6e74;

// Segoe Fluent Icons
const S_KULAKLIK: char = '\u{E7F6}';
const S_FARE: char = '\u{E962}';
const S_KLAVYE: char = '\u{E765}';
const S_OYNAT: char = '\u{E768}';
const S_DURAKLAT: char = '\u{E769}';
const S_SONRAKI: char = '\u{E893}';
const S_ONCEKI: char = '\u{E892}';
const S_MUZIK: char = '\u{EC4F}';
const S_SIMSEK: char = '\u{E945}';
const S_PIL_DOLU: char = '\u{E83F}';
const S_PIL_BOS: char = '\u{E851}';
const S_AG: char = '\u{E839}';
const S_AG_YOK: char = '\u{F384}';
const S_SES: char = '\u{E767}';
const S_SESSIZ: char = '\u{E74F}';
const S_MIK: char = '\u{E720}';
const S_MIK_KAPALI: char = '\u{F781}';
const S_HOPARLOR: char = '\u{E7F5}';
const S_PANO: char = '\u{F0E3}';
const S_RAF: char = '\u{ED25}';
const S_DOSYA: char = '\u{E8A5}';
const S_SAAT: char = '\u{E823}';
const S_NOT: char = '\u{E70B}';
const S_KRONO: char = '\u{E916}';
const S_BULUT: char = '\u{E753}';
const S_GUNES: char = '\u{E706}';
/// Parlaklik sekmesindeki mavi isik kaydiricisinin Eylem::Parlaklik indeksi
/// Mavi isik kaydiricilari: Eylem::Parlaklik(MAVI_IDX) = hepsi, MAVI_TABAN + k = k. ekran
const MAVI_IDX: usize = usize::MAX - 1;
const MAVI_TABAN: usize = usize::MAX / 2;
const S_AY: char = '\u{E708}';
const S_ISLEMCI: char = '\u{E950}';
const S_MONITOR: char = '\u{E7F4}';
const S_IGNE: char = '\u{E718}';
const S_COP: char = '\u{E74D}';
const S_SIFIRLA: char = '\u{E72C}';
const S_KONUM: char = '\u{E707}';
const S_DISLI: char = '\u{E713}';
const S_DONUSTUR: char = '\u{E8AB}';
const S_KAMERA: char = '\u{E722}';

/// Gorunus ayarlarinda secilebilen renkler
pub const ZEMIN_RENKLERI: [u32; 6] = [0x0d0d0f, 0x1c1c20, 0x101828, 0x1a1030, 0x0e1a16, 0x2a1414];
pub const YAZI_RENKLERI: [u32; 6] = [0xffffff, 0xf3ead8, 0xcfe3ff, 0xc9f5e3, 0xffe08a, 0xffd0e6];
pub const VURGU_RENKLERI: [u32; 5] = [TEMA, 0x5aa0ff, 0xb48cff, 0xff9f43, 0xff6b9d];

/// Adanin kendi icinden degistirilen gorunus ayarlari
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gorunus {
    pub zemin_renk: u32,
    pub zemin_saydam: u8,
    pub yazi_renk: u32,
    pub yazi_saydam: u8,
    /// None: kapaktan al
    pub vurgu: Option<u32>,
    pub acik_kalsin: bool,
    /// Ada boyutu yuzde (75-150)
    pub boyut: u8,
}

pub fn cihaz_simgesi(tur: &str) -> char {
    match tur {
        "headset" => S_KULAKLIK,
        "mouse" => S_FARE,
        "keyboard" => S_KLAVYE,
        "gamepad" => '\u{E7FC}',
        "laptop" => '\u{E7F8}',
        _ => S_PIL_DOLU,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sekme {
    Muzik,
    Ses,
    Pil,
    Pano,
    Notlar,
    Saat,
    Hava,
    Sistem,
    Parlaklik,
    Hizli,
}

impl Sekme {
    pub const ANA: [Sekme; 8] = [
        Sekme::Muzik,
        Sekme::Ses,
        Sekme::Parlaklik,
        Sekme::Pil,
        Sekme::Pano,
        Sekme::Notlar,
        Sekme::Sistem,
        Sekme::Hizli,
    ];
    pub const HEPSI: [Sekme; 10] = [
        Sekme::Muzik,
        Sekme::Ses,
        Sekme::Parlaklik,
        Sekme::Pil,
        Sekme::Pano,
        Sekme::Notlar,
        Sekme::Saat,
        Sekme::Hava,
        Sekme::Sistem,
        Sekme::Hizli,
    ];
    pub fn kimlik(self) -> &'static str {
        match self {
            Sekme::Muzik => "muzik",
            Sekme::Ses => "ses",
            Sekme::Pil => "pil",
            Sekme::Pano => "pano",
            Sekme::Notlar => "notlar",
            Sekme::Saat => "saat",
            Sekme::Hava => "hava",
            Sekme::Sistem => "sistem",
            Sekme::Parlaklik => "parlaklik",
            Sekme::Hizli => "hizli",
        }
    }
    pub fn ad_anahtar(self) -> &'static str {
        match self {
            Sekme::Muzik => "Müzik",
            Sekme::Ses => "Ses",
            Sekme::Pil => "Piller",
            Sekme::Pano => "Pano",
            Sekme::Notlar => "Notlar",
            Sekme::Saat => "Saat ve zamanlayıcı",
            Sekme::Hava => "Hava durumu",
            Sekme::Sistem => "Sistem",
            Sekme::Parlaklik => "Parlaklık",
            Sekme::Hizli => "Hızlı araçlar",
        }
    }
    pub fn ad(self) -> &'static str {
        crate::i18n::m(self.ad_anahtar())
    }
    fn simge(self) -> char {
        match self {
            Sekme::Muzik => S_MUZIK,
            Sekme::Ses => S_SES,
            Sekme::Pil => S_PIL_DOLU,
            Sekme::Pano => S_PANO,
            Sekme::Notlar => S_NOT,
            Sekme::Saat => S_SAAT,
            Sekme::Hava => S_BULUT,
            Sekme::Sistem => S_ISLEMCI,
            Sekme::Parlaklik => S_GUNES,
            Sekme::Hizli => '\u{E71D}',
        }
    }
    pub fn bul(k: &str) -> Option<Sekme> {
        Sekme::HEPSI.into_iter().find(|s| s.kimlik() == k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gorunum {
    Gizli,
    Bos,
    MuzikKisa,
    SureKisa,
    Bildirim,
    Acik,
    /// Ses degisince kisa gosterge
    SesKisa,
    /// Caps Lock / Num Lock gostergesi
    Kilit,
    /// Sadece kamera / mikrofon isigi (ince serit kapaliyken)
    Isik,
    /// Ince isik modu: ustte ince isik cizgisi
    Huzme,
    /// 15 sn suruklenebilir cikti cipi
    Cip,
}

#[derive(Clone, Debug)]
pub struct Bildirim {
    pub simge: char,
    pub renk: u32,
    pub metin: String,
    pub ek: String,
    /// Oyundayken de gosterilsin
    pub oyunda_da: bool,
    pub sure: Duration,
}

impl Bildirim {
    fn yeni(simge: char, renk: u32, metin: String, ek: String) -> Bildirim {
        Bildirim { simge, renk, metin, ek, oyunda_da: false, sure: BILDIRIM_SURE }
    }
}

/// Tiklanabilir bolgeler
#[derive(Clone, Debug, PartialEq)]
enum Eylem {
    Denetle,
    GithubAc,
    Muzik(Komut),
    Ilerleme,
    Sessiz,
    Mik,
    SesCubugu,
    Cikis(usize),
    PanoKopyala(usize),
    RafSatir(usize),
    RafSil(usize),
    RafTemizle,
    PanoSabitle(usize),
    PanoSil(usize),
    PanoSifirla,
    PanoAraAc,
    PanoAraKapat,
    PanoFiltre(u8),
    PanoGorunum(u8),
    /// Zamanlayicinin kurulan suresini degistir (saniye)
    ZamanAyar(i32),
    Pomodoro,
    Adim(&'static str, i32),
    Guncelle,
    PilTara,
    MaviSayfa,
    /// Tekerlekle ayarlanan alan: true dakika, false saniye (tiklamada bir sey yapmaz)
    /// 0 = saat, 1 = dakika, 2 = saniye
    ZamanTeker(u8),
    ZamanBasDur,
    ZamanSifirla,
    KronoBasDur,
    KronoSifirla,
    AyarAc,
    AcikKalsin,
    ZeminSaydam,
    AdaBoyut,
    /// Renk secicide hangi renk ayarlaniyor: 0 zemin, 1 yazi, 2 vurgu
    Hedef(u8),
    /// Renk alani (doygunluk/parlaklik) ve ton cubugu: suruklenir
    Sv,
    Ton,
    HizliRenk(u32),
    Kapaktan,
    /// Muzik kapagi: calan programi one getir
    KaynakAc,
    /// Gosterilen muzik kaynagini sabitle / birak
    KaynakSabit,
    /// Saat kartina tiklayinca takvim ac/kapat
    SaatKarti,
    TakvimOnceki,
    TakvimSonraki,
    /// Hava: sehir aramayi ac / kapat, bulunan yeri sec
    SehirAra,
    SehirKapat,
    SehirSec(usize),
    /// Sekmenin kendi ayarlarini ac/kapat
    SekmeAyar,
    /// Parlaklik kaydiricisi: monitor sirasi (usize::MAX: hepsi)
    Parlaklik(usize),
    /// 15 sn cikti cipi surukleme
    CipSurukle,
    /// 15 sn cikti cipinden duzenleyiciyi ac
    CipDuzenle,
    /// Hizli sekmesi ayarlarinda cark yonunu degistir (0..3)
    CarkSlot(usize),
    /// Bir ayari degistir (menu komutu)
    Secenek(&'static str),
    /// Dusuk pil siniri sec
    Sinir(u8),
    /// Program sesi kaydiricisi / sessiz dugmesi (program anahtari)
    UygSes(String),
    UygSessiz(String),
    /// Disli sayfasinda gorunum / genel secimi
    GenelSayfa(bool),
    /// Muzik kaynagi: bir onceki / sonraki, ya da dogrudan bu sira
    KaynakYon(i32),
    KaynakSec(usize),
    /// Muzik / dalga yoksayma dugmesi
    MuzikDisla(usize),
    /// Hava: Windows konumundan yeri bul
    KonumBul,
    HavaYenile,
    NotEkleAc,
    NotYeniRenk(u8),
    NotRenk(usize),
    NotKopyala(usize),
    NotSil(usize),
    SistemGorunum(bool),
    GorevKapat(usize),
    HizliWifi,
    HizliBluetooth,
    MuzikSesCubugu,
    MuzikSesAdim(i8),
    MuzikSessiz,
    EkranGoruntusu,
    EkranKilitle,
    RenkSecici,
    UykuModu,
    DonusturSec,
    DonusturBaslat(usize),
    DonusturIptal,
    DonusturKlasor,
    DonusturTemizle,
    PilAdDuzenle(usize),
}

pub struct Ekran {
    pub ad: String,
    pub alan: RECT,
    pub ana: bool,
    pub hmon: HMONITOR,
}

/// Bagli ekranlar, soldan saga.
pub fn ekranlar() -> Vec<Ekran> {
    unsafe extern "system" fn say(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let liste = unsafe { &mut *(l.0 as *mut Vec<Ekran>) };
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
            liste.push(Ekran {
                ad: String::from_utf16_lossy(&mi.szDevice[..n]),
                alan: mi.monitorInfo.rcMonitor,
                ana: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                hmon: h,
            });
        }
        BOOL(1)
    }
    let mut liste: Vec<Ekran> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(say), LPARAM(&mut liste as *mut _ as isize));
    }
    liste.sort_by_key(|e| (e.alan.left, e.alan.top));
    liste
}

fn renk(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        g: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a,
    }
}

fn dikdortgen(x: f32, y: f32, g: f32, y2: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + g, bottom: y + y2 }
}

fn icinde(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn utf16_ile<R>(s: &str, f: impl FnOnce(&[u16]) -> R) -> R {
    if s.len() <= 128 {
        let mut buf = [0u16; 128];
        let mut n = 0;
        for c in s.encode_utf16() {
            buf[n] = c;
            n += 1;
        }
        f(&buf[..n])
    } else {
        let v: Vec<u16> = s.encode_utf16().collect();
        f(&v)
    }
}

fn dk_sn(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "Razer BlackShark V2 HyperSpeed" gibi uzun adlarin kisasi.
pub fn kisa_ad(ad: &str) -> &str {
    match ad {
        "Razer BlackShark V2 HyperSpeed" => "BlackShark V2",
        "Lenovo Legion M410" => "Legion M410",
        _ => ad,
    }
}

impl Ada {
    pub(super) fn cihaz_adi<'a>(&'a self, id: &str, varsayilan: &'a str) -> &'a str {
        self.pil_adlar.get(id).map(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or_else(|| kisa_ad(varsayilan))
    }
}

struct Bicimler {
    baslik: IDWriteTextFormat,
    kucuk: IDWriteTextFormat,
    sag: IDWriteTextFormat,
    simge: IDWriteTextFormat,
    dugme: IDWriteTextFormat,
    orta: IDWriteTextFormat,
    minik: IDWriteTextFormat,
    simge_kucuk: IDWriteTextFormat,
    minik_sag: IDWriteTextFormat,
    merkez: IDWriteTextFormat,
    merkez_kalin: IDWriteTextFormat,
    dev: IDWriteTextFormat,
    sicaklik: IDWriteTextFormat,
    simge_buyuk: IDWriteTextFormat,
    buyuk_orta: IDWriteTextFormat,
    orta_merkez: IDWriteTextFormat,
    minik_merkez: IDWriteTextFormat,
    minik_sar: IDWriteTextFormat,
    dev_sol: IDWriteTextFormat,
    /// Pano onizlemesi: satir saran, ustten hizali
    onizleme: IDWriteTextFormat,
    soz_aktif: IDWriteTextFormat,
    soz_yakin: IDWriteTextFormat,
    soz_uzak: IDWriteTextFormat,
}

pub struct Ada {
    pub hwnd: HWND,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    rt: Option<ID2D1DCRenderTarget>,
    firca: Option<ID2D1SolidColorBrush>,
    tnum: Option<IDWriteTypography>,
    b: Bicimler,

    dc: HDC,
    bmp: HBITMAP,
    eski_bmp: HGDIOBJ,
    pg: i32,
    py: i32,
    /// Son karede cizilen alan (piksel); None: bir dahaki kare tum yuzeyi yeniler
    kirli: Option<RECT>,
    olcek: f32,
    konum: POINT,

    boy: (f32, f32),
    hedef: (f32, f32),
    gorunum: Gorunum,
    anim: bool,
    anim_acik: bool,
    /// animasyonun basladigi boy, hedef ve an (sureye bagli yumusak gecis)
    anim_bas: ((f32, f32), (f32, f32), Instant),
    gorunur: bool,
    canli_aralik: u32,

    fare_ustunde: bool,
    /// Windows'tan "fare cikti" haberi istendi mi (TrackMouseEvent)
    izleniyor: bool,
    /// Pencere su an tiklamayi alttaki programa geciriyor mu (WS_EX_TRANSPARENT)
    gecir: bool,
    /// Fare kapali adanin ustunde ne zamandan beri bekliyor
    gecis_bekle: Option<Instant>,
    /// Alttaki programa tiklandi: ada, fare seritten cikip yeniden gelene kadar acilmaz
    gecis_cik_bekle: bool,
    /// Onceki yoklamada (seridin ustunde mi, tus basili mi)
    gecis_onceki: (bool, bool),
    fare: (f32, f32),
    zorla_bitis: Option<Instant>,
    bildirimler: VecDeque<Bildirim>,
    bildirim_bitis: Option<Instant>,
    bolgeler: Vec<(D2D_RECT_F, Eylem)>,
    sekme_kutulari: Vec<(D2D_RECT_F, Sekme)>,
    ipuclari: Vec<(D2D_RECT_F, &'static str)>,
    ipucu_hedef: Option<(&'static str, D2D_RECT_F)>,
    ipucu_acik: bool,
    /// Bir sekmeye tiklandi: ada kapanana kadar fareyle uzerinden gecmek sekme degistirmez
    sekme_kilit: bool,
    /// Muzik kaynagi kaydirma: (basilan x, simdiki kayma)
    kaynak_kay: Option<(f32, f32)>,
    /// Birakinca yerine oturma: (baslangic, baslangic kaymasi)
    kaynak_gecis: Option<(Instant, f32)>,
    kaynaklar: Vec<media::Kaynak>,
    muzik_uyg_liste: Vec<String>,
    pub oyunda: bool,
    oyun_basladi: Option<Instant>,

    // sekmeler
    pub sekme: Sekme,
    gorunen_sekmeler: Vec<Sekme>,
    pub gorunus: Gorunus,
    /// Windows acik temayi izleme acik ve Windows acik temada
    pub tema_acik: bool,
    /// Gorunus ayari degisti: ana dongu kaydetsin
    pub gorunus_degisti: bool,
    ayar_acik: bool,
    /// Panodan son kopyalanan oge ve zamani (tik isareti icin)
    pano_kopyalanan: Option<(usize, Instant)>,
    pub raf: Raf,
    /// Raftan tutulan dosya: (sira, x, y)
    raf_tut: Option<(usize, f32, f32)>,
    cip_tut: Option<(f32, f32)>,
    cip: Option<refleks::CipDurum>,
    cark: cark::CarkDurum,
    /// Surukleme baslasin: ana dongu bunu alip disari surukler
    pub raf_cikar: Option<std::path::PathBuf>,
    /// Bir dosya adanin ustunde (birakilmayi bekliyor)
    raf_ustunde: bool,
    notlar: crate::notes::Notlar,
    not_yaz: Option<String>,
    not_yeni_renk: u8,
    not_kaydir: usize,
    pil_adlar: std::collections::BTreeMap<String, String>,
    /// Pil sekmesinde ad duzenleme: (cihaz id, yazilan metin)
    pil_duzen: Option<(String, String)>,
    sekme_gecis: Option<(Instant, i8)>,
    buyutulmus: bool,
    /// Panoda arama: yazilan suzgec
    pano_ara: Option<String>,
    pano_filtre: u8,
    /// Sabitlenmis ogeyi surukleyerek siralama: (oge, basilan y, tasindi mi)
    pano_surukle: Option<(usize, f32, bool)>,
    /// Cop kutusuna bir kez basildi: ikinci basista hepsi silinir
    pano_sil_onay: Option<Instant>,
    uyku_onay: Option<Instant>,
    sistem_gorevler: bool,
    gorevler: Vec<crate::system::Gorev>,
    gorev_kaydir: usize,
    gorev_zorla: Option<(u32, Instant)>,
    /// Monitorler ve parlakliklari (parlaklik is parcaciginin son okumasi)
    parlak: Vec<crate::brightness::Ekran>,
    /// "Hepsi" kaydiricisinin kendi degeri: tek tek monitor ayarlaninca oynamasin
    parlak_hepsi: Option<u8>,
    /// Mavi isik kaydirici surukleniyorken anlik deger
    mavi_surukle: Option<(usize, u8)>,
    /// Parlaklik sekmesinde mavi isik kaydiricilari mi gorunsun
    mavi_sayfa: bool,
    /// Sekmenin kendi ayarlari acik mi (muzik, pil, saat)
    sekme_ayar: bool,
    /// Ayarlarin son hali (sekme ayarlarini cizmek icin)
    ayar_kopya: Option<Ayarlar>,
    /// Adadan degistirilen ayar: main menu komutu gibi isler ("muzik", "sinir:20" ...)
    pub istek: Option<String>,
    surukle: Option<(D2D_RECT_F, Eylem)>,
    /// Adayi baska ekrana tasima: (basilan ekran noktasi, pencerenin o anki yeri, tasima basladi mi)
    tasima: Option<(POINT, POINT, bool)>,
    /// Tasima bitince birakilan ekran (main ayara yazar ve yerlestirir)
    pub birakilan_ekran: Option<String>,
    /// Tasima bitince birakilan yer (None: ust ortaya oturdu)
    pub birakilan_yer: Option<(f32, f32)>,
    hedef_renk: u8,
    /// Saat kartinda acik takvim: (yil, ay)
    takvim: Option<(i32, u32)>,
    /// Zamanlayiciya klavyeyle yazma: (dakika mi, yazilan rakamlar)
    duzen: Option<(u8, String)>,
    /// Kayan yazinin baslangic ani (sarki degisince sifirlanir)
    kayan_bas: Instant,
    /// Gecis animasyonunda son cizilen karenin zamani (en fazla 60 kare/sn icin)
    son_kare: Instant,
    /// Son cizimde fare konumuna bakilan alanlar ve o anki sonuclari (fare hareketinde hover degismediyse cizme)
    hover_alanlar: std::cell::RefCell<Vec<D2D_RECT_F>>,
    hover_imza: Vec<bool>,
    /// Cizim onbellekleri (cizim yuzeyi yenilenince bosaltilir)
    kapak_firca: Option<ID2D1BitmapBrush>,
    pano_bmp: std::collections::HashMap<u64, ID2D1Bitmap>,
    pano_buyuk_bmp: Option<(u64, u32, u32, ID2D1Bitmap)>,
    /// Olculen yazi genislikleri (bicim -> (metin -> dp)); her karede yeniden olculmesin
    olc_onb: std::cell::RefCell<std::collections::HashMap<usize, std::collections::HashMap<String, f32>>>,
    ekran_ust_onb: Option<(i32, Instant)>,
    gecis_onb: std::cell::RefCell<Vec<(Vec<u32>, ID2D1LinearGradientBrush)>>,
    /// Dosya rafindaki dosyalarin boyut yazisi (her cizimde diske sormamak icin)
    raf_boyut: std::collections::HashMap<std::path::PathBuf, String>,
    kayan_metin: String,
    /// Renk secicideki ton (0-360); gri renklerde ton kaybolmasin diye ayri tutulur
    ton: f32,
    pub pano: Pano,
    pano_kaydir: usize,
    pano_gorunum: u8,
    raf_sag: bool,
    zaman: Zamanlayici,
    krono: Kronometre,
    ses: Ses,
    ses_durum: SesDurum,
    ses_goster_bitis: Option<Instant>,
    /// Kapali adada ses gostergesi / Caps-Num gostergesi ne zamana kadar
    osd_bitis: Option<Instant>,
    kilit_bitis: Option<Instant>,
    /// Fare adanin ustundeyken ya da son tus basisinda (arama/yazma acik kalip kapanmasin diye)
    yazma_son: Instant,
    /// (true Caps / false Num, acik mi)
    kilit: (bool, bool),
    gizlilik: crate::privacy::Durum,
    uyg_kaydir: usize,
    cikis_kaydir: usize,
    cikis_alan: Option<D2D_RECT_F>,
    pil_kaydir: usize,
    parlak_kaydir: usize,
    parlak_toplam: usize,
    /// Program listesinin alani (tekerlekle kaydirmak icin)
    uyg_alan: Option<D2D_RECT_F>,
    /// Disli sayfasi: false gorunum (renkler), true genel ayarlar
    genel_sayfa: bool,
    sistem: Sistem,

    // ekranda gosterilenlerin kopyasi
    sarki: Option<Sarki>,
    cihazlar: Vec<Cihaz>,
    hava: Option<Hava>,
    hava_sehir: Option<String>,
    hava_aralik: u8,
    /// Hava sekmesinde sehir aranirken yazilan metin
    sehir_ara: Option<String>,
    /// Aramada secilen yer (main ayara yazar)
    pub secilen_konum: Option<weather::Konum>,
    /// "Konumumu bul" suruyor
    konum_araniyor: bool,
    kapak: Option<(Arc<Kapak>, ID2D1Bitmap)>,
    /// bostaki isaret: logonun kucugu (piksel boyu, resim)
    logo: Option<(u32, ID2D1Bitmap)>,
    sozler: Vec<crate::lyrics::SozSatir>,
    soz_anahtar: (String, String),
    soz_son_idx: Option<usize>,
    soz_gecis: Option<(Instant, f32)>,
    donustur: donustur::Durum,
}

impl Ada {
    fn bicimler_olustur(dw: &IDWriteFactory, logla: bool) -> windows::core::Result<Bicimler> {
        unsafe {
            // Simgeler Windows 11'in Segoe Fluent Icons yazi tipinde; Windows 10'da o yoksa ayni kodlari
            // tasiyan Segoe MDL2 Assets kullanilir (kutucuk gorunmesin)
            let fluent_var = {
                let mut koleksiyon = None;
                let mut sira = 0u32;
                let mut var = windows::core::BOOL(0);
                dw.GetSystemFontCollection(&mut koleksiyon, false).is_ok()
                    && koleksiyon.is_some_and(|k| k.FindFamilyName(w!("Segoe Fluent Icons"), &mut sira, &mut var).is_ok() && var.as_bool())
                    && !(cfg!(feature = "deneme") && std::env::var_os("NIMBO_MDL2").is_some())
            };
            let simge_aile = if fluent_var { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") };
            if logla && !fluent_var {
                gunluk("Segoe Fluent Icons yok: simgeler Segoe MDL2 Assets ile ciziliyor");
            }
            let dil = &crate::i18n::DILLER[crate::i18n::su_an()].0;
            let bicim = |simge: bool, kalinlik: DWRITE_FONT_WEIGHT, boyut: f32, hiza: DWRITE_TEXT_ALIGNMENT|
             -> windows::core::Result<IDWriteTextFormat> {
                let aile = if simge { simge_aile } else { w!("Segoe UI") };
                let f = dw.CreateTextFormat(
                    aile,
                    None,
                    kalinlik,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    boyut,
                    &windows::core::HSTRING::from(*dil),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetTextAlignment(hiza)?;
                if !simge && *dil == "ar" {
                    let _ = f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
                }
                let isaret = dw.CreateEllipsisTrimmingSign(&f)?;
                let kirp = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                f.SetTrimming(&kirp, &isaret)?;
                Ok(f)
            };
            let (n, k) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
            let (sol, sag, orta) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_ALIGNMENT_CENTER);
            Ok(Bicimler {
                baslik: bicim(false, k, 13.0, sol)?,
                kucuk: bicim(false, n, 12.0, sol)?,
                sag: bicim(false, k, 12.0, sag)?,
                simge: bicim(true, n, 15.0, orta)?,
                dugme: bicim(true, n, 14.0, orta)?,
                orta: bicim(false, n, 13.0, sol)?,
                minik: bicim(false, n, 11.0, sol)?,
                simge_kucuk: bicim(true, n, 11.0, orta)?,
                minik_sag: bicim(false, n, 11.0, sag)?,
                merkez: bicim(false, n, 12.0, orta)?,
                merkez_kalin: bicim(false, k, 13.0, orta)?,
                dev: bicim(false, k, 27.0, orta)?,
                sicaklik: bicim(false, k, 40.0, sol)?,
                simge_buyuk: bicim(true, n, 24.0, orta)?,
                buyuk_orta: bicim(false, k, 17.0, orta)?,
                orta_merkez: bicim(false, n, 13.0, orta)?,
                minik_merkez: bicim(false, n, 11.0, orta)?,
                minik_sar: {
                    let f = bicim(false, n, 11.0, orta)?;
                    f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                    f
                },
                dev_sol: bicim(false, k, 27.0, sol)?,
                onizleme: {
                    let f = bicim(false, n, 12.0, sol)?;
                    f.SetWordWrapping(windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_WRAP)?;
                    f.SetParagraphAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                    f
                },
                soz_aktif: bicim(false, k, 12.5, orta)?,
                soz_yakin: bicim(false, n, 11.0, orta)?,
                soz_uzak: bicim(false, n, 10.0, orta)?,
            })
        }
    }

    pub fn dil_yenile(&mut self) {
        if let Ok(b) = Self::bicimler_olustur(&self.dw, false) {
            self.b = b;
            self.olc_onb.borrow_mut().clear();
        }
    }

    pub fn yeni(hwnd: HWND, ayar: &Ayarlar) -> windows::core::Result<Ada> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let tnum = dw.CreateTypography().ok().and_then(|t| {
                t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                })
                .ok()
                .map(|()| t)
            });
            let b = Self::bicimler_olustur(&dw, true)?;
            let mut ada = Ada {
                hwnd,
                d2d,
                dw,
                rt: None,
                firca: None,
                tnum,
                b,
                dc: HDC::default(),
                bmp: HBITMAP::default(),
                eski_bmp: HGDIOBJ::default(),
                pg: 0,
                py: 0,
                kirli: None,
                olcek: 1.0,
                konum: POINT::default(),
                boy: (0.0, 0.0),
                hedef: (0.0, 0.0),
                gorunum: Gorunum::Gizli,
                anim: false,
                anim_acik: sistem_anim_acik(),
                anim_bas: ((0.0, 0.0), (0.0, 0.0), Instant::now()),
                gorunur: false,
                canli_aralik: 0,
                fare_ustunde: false,
                izleniyor: false,
                gecir: false,
                gecis_bekle: None,
                gecis_cik_bekle: false,
                gecis_onceki: (false, false),
                fare: (-1.0, -1.0),
                zorla_bitis: None,
                bildirimler: VecDeque::new(),
                bildirim_bitis: None,
                bolgeler: Vec::new(),
                sekme_kutulari: Vec::new(),
                ipuclari: Vec::new(),
                ipucu_hedef: None,
                ipucu_acik: false,
                sekme_kilit: false,
                kaynak_kay: None,
                kaynak_gecis: None,
                kaynaklar: Vec::new(),
                muzik_uyg_liste: Vec::new(),
                oyunda: false,
                oyun_basladi: None,
                sozler: Vec::new(),
                soz_anahtar: (String::new(), String::new()),
                soz_son_idx: None,
                soz_gecis: None,
                donustur: donustur::Durum::default(),
                sekme: Sekme::Muzik,
                gorunen_sekmeler: Vec::new(),
                gorunus: Gorunus {
                    zemin_renk: ZEMIN,
                    zemin_saydam: 96,
                    yazi_renk: BEYAZ,
                    yazi_saydam: 100,
                    vurgu: None,
                    acik_kalsin: false,
                    boyut: 100,
                },
                tema_acik: false,
                gorunus_degisti: false,
                ayar_acik: false,
                pano_kopyalanan: None,
                raf: Raf::ac(),
                raf_tut: None,
                cip_tut: None,
                cip: None,
                cark: Default::default(),
                raf_cikar: None,
                raf_ustunde: false,
                notlar: crate::notes::Notlar::ac(),
                not_yaz: None,
                not_yeni_renk: 0,
                not_kaydir: 0,
                pil_adlar: ayar.pil_adlar.clone(),
                pil_duzen: None,
                sekme_gecis: None,
                buyutulmus: false,
                pano_ara: None,
                pano_filtre: 0,
                pano_surukle: None,
                pano_sil_onay: None,
                uyku_onay: None,
                sistem_gorevler: false,
                gorevler: Vec::new(),
                gorev_kaydir: 0,
                gorev_zorla: None,
                parlak: Vec::new(),
                parlak_hepsi: None,
                mavi_surukle: None,
                mavi_sayfa: false,
                sekme_ayar: false,
                ayar_kopya: None,
                istek: None,
                surukle: None,
                tasima: None,
                birakilan_ekran: None,
                birakilan_yer: None,
                hedef_renk: 0,
                takvim: None,
                duzen: None,
                kayan_bas: Instant::now(),
                son_kare: Instant::now(),
                hover_alanlar: Default::default(),
                hover_imza: Vec::new(),
                kapak_firca: None,
                pano_bmp: Default::default(),
                pano_buyuk_bmp: None,
                olc_onb: Default::default(),
                ekran_ust_onb: None,
                gecis_onb: Default::default(),
                raf_boyut: Default::default(),
                kayan_metin: String::new(),
                ton: 0.0,
                pano: Pano::ac(),
                pano_kaydir: 0,
                pano_gorunum: 0,
                raf_sag: false,
                zaman: Zamanlayici::default(),
                krono: Kronometre::default(),
                ses: Ses::yeni(),
                ses_durum: SesDurum::default(),
                ses_goster_bitis: None,
                osd_bitis: None,
                kilit_bitis: None,
                yazma_son: Instant::now(),
                kilit: (true, false),
                gizlilik: Default::default(),
                uyg_kaydir: 0,
                cikis_kaydir: 0,
                cikis_alan: None,
                pil_kaydir: 0,
                parlak_kaydir: 0,
                parlak_toplam: 0,
                uyg_alan: None,
                genel_sayfa: false,
                sistem: Sistem::default(),
                sarki: None,
                cihazlar: Vec::new(),
                hava: None,
                hava_sehir: None,
                hava_aralik: 1,
                sehir_ara: None,
                secilen_konum: None,
                konum_araniyor: false,
                kapak: None,
                logo: None,
            };
            ada.sekme = Sekme::bul(&ayar.son_sekme).unwrap_or(Sekme::Muzik);
            ada.ayar_uygula(ayar);
            Ok(ada)
        }
    }

    pub(super) fn ipucu_ekle(&mut self, r: D2D_RECT_F, anahtar: &'static str) {
        self.ipuclari.push((r, anahtar));
    }

    pub(super) fn ipucu_temizle(&mut self) {
        if self.ipucu_hedef.take().is_some() || self.ipucu_acik {
            self.ipucu_acik = false;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), ZAMAN_IPUCU);
            }
        }
    }

    pub fn ipucu_zamani(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), ZAMAN_IPUCU);
        }
        if self.gorunum == Gorunum::Acik && self.fare_ustunde && self.ipucu_hedef.is_some() {
            self.ipucu_acik = true;
            if !self.anim {
                self.ciz();
            }
        }
    }

    /// Ayarlardan cizimi etkileyenleri al.
    pub fn ayar_uygula(&mut self, ayar: &Ayarlar) {
        self.gorunus = Gorunus {
            zemin_renk: ayar.zemin_renk,
            zemin_saydam: ayar.saydamlik.clamp(30, 100),
            yazi_renk: ayar.yazi_renk,
            yazi_saydam: ayar.yazi_saydamlik.clamp(30, 100),
            vurgu: ayar.vurgu,
            acik_kalsin: ayar.acik_kalsin,
            boyut: ayar.ada_boyut.clamp(75, 150),
        };
        self.tema_acik = ayar.tema_izle && crate::settings::windows_acik_tema();
        self.anim_acik = sistem_anim_acik();
        if self.tema_acik {
            // Windows acik temadayken: acik zemin, koyu yazi (kayitli renkler ve genel saydamlik korunur)
            self.gorunus.zemin_renk = 0xf2f2f5;
            self.gorunus.yazi_renk = 0x1c1c20;
            self.gorunus.yazi_saydam = 100;
        }
        self.gorunen_sekmeler = Sekme::ANA
            .into_iter()
            .filter(|s| !ayar.gizli_sekmeler.iter().any(|g| g == s.kimlik()))
            .collect();
        if !self.gorunen_sekmeler.contains(&self.sekme) {
            if let Some(&s) = self.gorunen_sekmeler.first() {
                self.sekme = s;
            }
        }
        self.hava_sehir = ayar.hava_konum.as_ref().map(|k| k.ad.clone());
        self.hava_aralik = ayar.hava_aralik;
        self.pil_adlar = ayar.pil_adlar.clone();
        self.hedef_sec(self.hedef_renk);
    }

    // ---------------- yerlesim ----------------

    /// Secilen ekrani bulur, olcegi ve konumu hesaplar; gerekirse cizim yuzeyini yeniden kurar.
    pub fn yerlestir(&mut self, ayar: &Ayarlar) {
        let liste = ekranlar();
        let ekran = ayar
            .ekran
            .as_ref()
            .and_then(|ad| liste.iter().find(|e| &e.ad == ad))
            .or_else(|| liste.iter().find(|e| e.ana))
            .or(liste.first());
        let Some(e) = ekran else { return };
        self.ekran_ust_onb = Some((e.alan.top, Instant::now()));
        let mut dx = 96u32;
        let mut dy = 96u32;
        unsafe {
            let _ = GetDpiForMonitor(e.hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        }
        let dpi_olcek = dx as f32 / 96.0;
        // 2K (1440) ekranda eski boyut; baska cozunurlukte ayni oranla kucuk/buyuk (1080p: 0.75x).
        let ek = ((e.alan.bottom - e.alan.top) as f32 / dpi_olcek / 1440.0).clamp(0.85, 1.6) * (ayar.ada_boyut.clamp(75, 150) as f32 / 100.0);
        let olcek = dpi_olcek * ek;
        let pg = (PEN_G * olcek).ceil() as i32;
        let py = (PEN_Y * olcek).ceil() as i32;
        if pg != self.pg || py != self.py || self.dc.is_invalid() {
            self.yuzey_kur(pg, py);
        }
        self.olcek = olcek;
        if let Some(rt) = &self.rt {
            unsafe { rt.SetDpi(96.0 * olcek, 96.0 * olcek) };
        }
        let genislik = e.alan.right - e.alan.left;
        let yukseklik = e.alan.bottom - e.alan.top;
        self.konum = match ayar.ada_yer {
            // serbest yer: ekranin disina tasmasin, acilinca da sigsin
            Some((fx, fy)) => {
                let pay = ((PEN_G - ACIK_G) / 2.0 * olcek) as i32;
                let x_min = e.alan.left - pay;
                let x_max = (e.alan.right - pg + pay).max(x_min);
                let x = (e.alan.left + (fx * genislik as f32) as i32 - pg / 2).clamp(x_min, x_max);
                let y = (e.alan.top + (fy * yukseklik as f32) as i32).clamp(e.alan.top, (e.alan.bottom - ((ACIK_Y + 12.0) * olcek) as i32).max(e.alan.top));
                POINT { x, y }
            }
            None => POINT { x: e.alan.left + (genislik - pg) / 2, y: e.alan.top },
        };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                self.konum.x,
                self.konum.y,
                pg,
                py,
                SWP_NOACTIVATE,
            );
        }
        self.ciz();
    }

    fn yuzey_kur(&mut self, pg: i32, py: i32) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.eski_bmp);
                let _ = DeleteObject(self.bmp.into());
                let _ = DeleteDC(self.dc);
            }
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pg,
                    biHeight: -py,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bitler: *mut core::ffi::c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bitler, None, 0) {
                Ok(b) => {
                    self.eski_bmp = SelectObject(dc, b.into());
                    self.bmp = b;
                }
                Err(e) => {
                    gunluk(&format!("CreateDIBSection: {e}"));
                    let _ = DeleteDC(dc);
                    self.dc = Default::default();
                    return;
                }
            }
            self.dc = dc;
            self.pg = pg;
            self.py = py;
            self.kirli = None;
        }
        if self.rt.is_none() {
            self.rt_kur();
        }
    }

    fn rt_kur(&mut self) {
        let ozellik = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, // ekran karti surucusu yuklenmesin: bellek
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0 * self.olcek,
            dpiY: 96.0 * self.olcek,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        unsafe {
            match self.d2d.CreateDCRenderTarget(&ozellik) {
                Ok(rt) => {
                    rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    self.firca = rt.CreateSolidColorBrush(&renk(BEYAZ, 1.0), None).ok();
                    self.rt = Some(rt);
                    self.kapak = None; // resimler eski cizim yuzeyine bagliydi
                    self.logo = None;
                    self.onbellek_temizle();
                }
                Err(e) => gunluk(&format!("CreateDCRenderTarget: {e}")),
            }
        }
    }

}

impl Drop for Ada {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.eski_bmp);
                let _ = DeleteObject(self.bmp.into());
                let _ = DeleteDC(self.dc);
            }
        }
    }
}

/// Bostaki maskotun boyu (dp); resmin en/boy orani 204:148.
const MASKOT_BOY: (f32, f32) = (41.0, 30.0);

/// Windows "Animasyonları kapat" ayarina gore arayuz animasyonlari acik mi?
fn sistem_anim_acik() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut acik: i32 = 1;
    unsafe {
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut acik as *mut i32 as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            return acik != 0;
        }
    }
    true
}

/// Windows klasoru: SystemRoot ortam degiskenine guvenmeden sistemden okunur.
fn windows_klasoru() -> std::path::PathBuf {
    let mut win = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(Some(&mut win)) } as usize;
    if n == 0 || n >= win.len() {
        std::path::PathBuf::from("C:\\Windows")
    } else {
        std::path::PathBuf::from(String::from_utf16_lossy(&win[..n]))
    }
}

/// explorer.exe tam yolu, NUL sonlandirilmis UTF-16 (kisa ad arama yolundan explorer kapmayi onler).
pub(super) fn explorer_sec() -> Vec<u16> {
    windows_klasoru().join("explorer.exe").to_string_lossy().encode_utf16().chain(Some(0)).collect()
}

/// /select,\"...\" argumanina konacak yol guvenli mi: cift tirnak veya kontrol karakteri yasak.
fn sec_yolu_guvenli(yol: &str) -> bool {
    !yol.chars().any(|c| c == '"' || c.is_control())
}

/// ShellExecuteW cagrisi; basarisizsa gunluge yazar ve false doner.
pub(super) fn shell_ac(dosya: &[u16], parametre: Option<&[u16]>) -> bool {
    if dosya.last() != Some(&0) || parametre.is_some_and(|p| p.last() != Some(&0)) {
        gunluk("shell_ac: NUL sonlandirmasiz tampon reddedildi");
        return false;
    }
    let ret = unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            w!("open"),
            windows::core::PCWSTR(dosya.as_ptr()),
            parametre.map_or(windows::core::PCWSTR::null(), |p| windows::core::PCWSTR(p.as_ptr())),
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    if (ret.0 as isize) > 32 {
        true
    } else {
        gunluk(&format!("ShellExecuteW basarisiz: kod {}", ret.0 as isize));
        false
    }
}

/// Explorer'da verilen dosyayi secili gosterir; gecersiz yolu reddeder.
pub(super) fn klasorde_goster(yol: &str) -> bool {
    if !sec_yolu_guvenli(yol) {
        gunluk("klasorde_goster: cift tirnak veya kontrol karakteri iceren yol reddedildi");
        return false;
    }
    let arg: Vec<u16> = format!("/select,\"{yol}\"").encode_utf16().chain(Some(0)).collect();
    let explorer = explorer_sec();
    shell_ac(&explorer, Some(&arg))
}

/// Farenin ekrandaki yeri (piksel).
fn imlec() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    p
}

/// Kisa gun adi (Pzt, Sal...): takvim basligindaki kisaltmalar, Pazartesi'den baslar.
fn kisa_gun(haftagunu: u32) -> String {
    crate::i18n::kisa_gunler()[((haftagunu + 6) % 7) as usize].to_string()
}

/// Isik noktalarinin seritte kapladigi yer
fn isik_ek(isik: (bool, bool)) -> f32 {
    match isik {
        (true, true) => 30.0,
        (false, false) => 0.0,
        _ => 18.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_yolu_tehlikeli_karakterleri_reddeder() {
        assert!(sec_yolu_guvenli("C:\\Users\\user\\belge.txt"));
        assert!(sec_yolu_guvenli("C:\\Users\\user\\a b\\belge (1).txt"));
        assert!(!sec_yolu_guvenli("C:\\a\"b.txt"));
        assert!(!sec_yolu_guvenli("C:\\a\nb.txt"));
        assert!(!sec_yolu_guvenli("C:\\a\0b.txt"));
    }

    #[test]
    fn shell_ac_nul_sonlandirmasiz_tamponu_reddeder() {
        assert!(!shell_ac(&[b'a' as u16], None));
        assert!(!shell_ac(&[b'a' as u16, 0], Some(&[b'b' as u16])));
    }

    #[test]
    fn explorer_yolu_explorer_exe_ile_biter() {
        let e = explorer_sec();
        assert_eq!(*e.last().unwrap(), 0);
        let s = String::from_utf16_lossy(&e[..e.len() - 1]);
        assert!(s.to_ascii_lowercase().ends_with("\\explorer.exe"), "{s}");
    }
}
