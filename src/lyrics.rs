//! Senkronize sarki sozleri: LRCLIB (lrclib.net; ucretsiz, anahtar istemez).
//! Sadece calan sarkinin adi, sanatcisi, albumu ve suresi gonderilir.

use crate::battery::kilit;
use crate::settings::gunluk;
use serde_json::Value;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq)]
pub struct SozSatir {
    pub ms: u32,
    pub metin: String,
}

#[derive(Clone, Default)]
pub struct SozDurum {
    pub anahtar: (String, String),
    pub satirlar: Vec<SozSatir>,
    pub yukleniyor: bool,
}

static NESIL: AtomicU64 = AtomicU64::new(0);

pub static SOZLER: Mutex<SozDurum> = Mutex::new(SozDurum {
    anahtar: (String::new(), String::new()),
    satirlar: Vec::new(),
    yukleniyor: false,
});

const SURE_TOLERANS_MS: u64 = 3_000;
const GURULTU: [&str; 9] = ["official", "video", "audio", "lyric", "visuali", "remaster", "hd", "4k", "mv"];

/// "[mm:ss]" / "[mm:ss.xx]" / "[mm:ss.xxx]" zaman damgalarini ayiklar.
pub fn parse_lrc(s: &str) -> Vec<SozSatir> {
    let mut out = Vec::new();
    for raw in s.lines() {
        let mut rest = raw.trim_start();
        let mut stamps = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            match damga_coz(&after[..end]) {
                Some(ms) => stamps.push(ms),
                None => break,
            }
            rest = &after[end + 1..];
        }
        let metin = rest.trim();
        out.extend(stamps.into_iter().map(|ms| SozSatir { ms, metin: metin.to_string() }));
    }
    out.sort_by_key(|l| l.ms);
    out
}

fn damga_coz(t: &str) -> Option<u32> {
    let (mm, rest) = t.split_once(':')?;
    let mm: u32 = mm.trim().parse().ok()?;
    let (ss, frac) = rest.split_once('.').unwrap_or((rest, ""));
    let ss: u32 = ss.parse().ok()?;
    if ss >= 60 || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u32>().ok()? * 100,
        2 => frac.parse::<u32>().ok()? * 10,
        _ => frac[..3].parse::<u32>().ok()?,
    };
    mm.checked_mul(60_000)?.checked_add(ss.checked_mul(1_000)?)?.checked_add(frac_ms)
}

/// Verilen konumda soylenen satir (baslamis en son satir).
pub fn aktif_satir(satirlar: &[SozSatir], konum_ms: u64) -> Option<usize> {
    let n = satirlar.partition_point(|l| l.ms as u64 <= konum_ms);
    n.checked_sub(1)
}

fn gurultu_at(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(['(', '[']) {
        let close = if rest.as_bytes()[i] == b'(' { ')' } else { ']' };
        let Some(j) = rest[i..].find(close) else { break };
        let inner = rest[i + 1..i + j].to_lowercase();
        out.push_str(&rest[..i]);
        if !GURULTU.iter().any(|w| inner.contains(w)) {
            out.push_str(&rest[i..=i + j]);
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Video basliklarindan ("Sanatci - Sarki (Official Video)" / "SanatciVEVO") temiz (baslik, sanatci) cikarir.
pub fn baslik_temizle(baslik: &str, sanatci: &str) -> (String, String) {
    let mut t = gurultu_at(baslik);
    if let Some((left, _)) = t.split_once(" | ") {
        t = left.trim().to_string();
    }
    let mut a = sanatci.trim().trim_end_matches(" - Topic").to_string();
    if a.to_ascii_lowercase().ends_with("vevo") {
        a.truncate(a.len() - 4);
        a = a.trim().to_string();
    }
    for sep in [" - ", " \u{2013} ", " \u{2014} "] {
        if let Some((l, r)) = t.split_once(sep) {
            a = l.trim().to_string();
            t = r.trim().to_string();
            break;
        }
    }
    (t, a)
}

fn url_kodla(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn senkron_ayikla(v: &Value) -> Option<Vec<SozSatir>> {
    let satirlar = parse_lrc(v.get("syncedLyrics")?.as_str()?);
    (!satirlar.is_empty()).then_some(satirlar)
}

fn ara(baslik: &str, sanatci: &str, sure_ms: u64) -> Option<Vec<SozSatir>> {
    let yol = format!("/api/search?artist_name={}&track_name={}", url_kodla(sanatci), url_kodla(baslik));
    let metin = crate::weather::https_al("lrclib.net", &yol).ok()?;
    let Value::Array(sonuclar) = serde_json::from_str::<Value>(&metin).ok()? else { return None };
    let yakin = |h: &&Value| {
        if sure_ms == 0 {
            let esit = |alan: &str, beklenen: &str| {
                h.get(alan)
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| s.trim().to_lowercase() == beklenen.trim().to_lowercase())
            };
            return esit("trackName", baslik) && esit("artistName", sanatci);
        }
        let d = h.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0) * 1000.0;
        (d - sure_ms as f64).abs() <= SURE_TOLERANS_MS as f64
    };
    sonuclar.iter().filter(yakin).find_map(senkron_ayikla)
}

fn getir(baslik: &str, sanatci: &str, album: &str, sure_ms: u64) -> Vec<SozSatir> {
    let tam = format!(
        "/api/get?artist_name={}&track_name={}&album_name={}&duration={}",
        url_kodla(sanatci),
        url_kodla(baslik),
        url_kodla(album),
        sure_ms / 1000
    );
    if let Ok(metin) = crate::weather::https_al("lrclib.net", &tam) {
        if let Ok(v) = serde_json::from_str::<Value>(&metin) {
            if let Some(s) = senkron_ayikla(&v) {
                return s;
            }
        }
    }
    if let Some(s) = ara(baslik, sanatci, sure_ms) {
        return s;
    }
    let (t, a) = baslik_temizle(baslik, sanatci);
    if (t.as_str(), a.as_str()) == (baslik, sanatci) || t.is_empty() {
        return Vec::new();
    }
    ara(&t, &a, sure_ms).unwrap_or_default()
}

/// Calan sarki degistiginde arka planda sozleri getirir (ayni sarki icin tekrar istemez).
pub fn iste(baslik: String, sanatci: String, album: String, sure_ms: u64, haber: fn()) {
    if baslik.is_empty() {
        temizle();
        haber();
        return;
    }
    let anahtar = (baslik.clone(), sanatci.clone());
    {
        let mut d = kilit(&SOZLER);
        if d.anahtar == anahtar {
            return;
        }
        d.anahtar = anahtar.clone();
        d.satirlar.clear();
        d.yukleniyor = true;
    }
    haber();
    let anahtar_kapat = anahtar.clone();
    let nesil = NESIL.fetch_add(1, Ordering::AcqRel) + 1;
    if let Err(e) = std::thread::Builder::new()
        .name("sozler".into())
        .stack_size(512 * 1024)
        .spawn(move || {
            let satirlar = getir(&baslik, &sanatci, &album, sure_ms);
            gunluk(&format!("sozler: {} - {} -> {} satir", sanatci, baslik, satirlar.len()));
            let mut d = kilit(&SOZLER);
            if d.anahtar == anahtar_kapat && NESIL.load(Ordering::Acquire) == nesil {
                d.satirlar = satirlar;
                d.yukleniyor = false;
            }
            drop(d);
            haber();
        })
    {
        let mut d = kilit(&SOZLER);
        if d.anahtar == anahtar && NESIL.load(Ordering::Acquire) == nesil {
            d.yukleniyor = false;
        }
        drop(d);
        gunluk(&format!("sozler: iplik baslatilamadi: {e}"));
        haber();
    }
}

pub fn temizle() {
    NESIL.fetch_add(1, Ordering::AcqRel);
    let mut d = kilit(&SOZLER);
    d.anahtar = (String::new(), String::new());
    d.satirlar.clear();
    d.yukleniyor = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(ms: u32, metin: &str) -> SozSatir {
        SozSatir { ms, metin: metin.into() }
    }

    #[test]
    fn video_basliklari_temizlenir() {
        assert_eq!(baslik_temizle("Ariana Grande - 7 rings (Official Video)", "ArianaGrandeVevo"), ("7 rings".into(), "Ariana Grande".into()));
        assert_eq!(baslik_temizle("Blinding Lights [Official Audio]", "The Weeknd - Topic"), ("Blinding Lights".into(), "The Weeknd".into()));
        assert_eq!(baslik_temizle("Dark Romance | Playlist", "Beautii"), ("Dark Romance".into(), "Beautii".into()));
        assert_eq!(baslik_temizle("Yesterday", "The Beatles"), ("Yesterday".into(), "The Beatles".into()));
    }

    #[test]
    fn coklu_zaman_damgasi_ve_etiket_ayiklama() {
        let v = parse_lrc("[ar:Someone]\n[ti:Song]\n[00:12.50][01:02]Chorus\n[00:05.1] Verse one \n[00:01.250]Hi\nno stamp");
        assert_eq!(v, [s(1_250, "Hi"), s(5_100, "Verse one"), s(12_500, "Chorus"), s(62_000, "Chorus")]);
    }

    #[test]
    fn zaman_damgasi_tasmasi_none_doner() {
        assert_eq!(damga_coz("71582:47.295"), Some(u32::MAX));
        assert_eq!(damga_coz("71582:47.296"), None);
        assert_eq!(damga_coz("71583:00"), None);
    }

    #[test]
    fn aktif_satir_konuma_gore_secilir() {
        let v = [s(5_000, "a"), s(9_000, "b"), s(12_000, "c")];
        assert_eq!(aktif_satir(&v, 4_999), None);
        assert_eq!(aktif_satir(&[], 10), None);
        assert_eq!(aktif_satir(&v, 5_000), Some(0));
        assert_eq!(aktif_satir(&v, 11_999), Some(1));
        assert_eq!(aktif_satir(&v, 99_000), Some(2));
    }
}
