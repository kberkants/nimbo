//! Yerel hizli notlar ve tek satirlik dogal dil hatirlaticilari (`data/notes.json`).

use crate::settings::{veri_klasoru, yer_degistir};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const EN_FAZLA: usize = 30;
pub const NOT_RENKLERI: [u32; 6] = [0xf5b342, 0x8a8ff0, 0x2fd6a0, 0x5aa0ff, 0xff6b9d, 0xff8a4c];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Not {
    pub metin: String,
    pub hatirlat_epok: Option<u64>,
    #[serde(default)]
    pub bildirildi: bool,
    #[serde(default)]
    pub renk: u8,
}

pub struct Notlar {
    pub ogeler: Vec<Not>,
    yazma_koruma: bool,
}

fn simdi_epok() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// "18:30 ara", "ara 18:30", "20dk mola", "2sa toplanti" gibi ifadelerden sure/saat cikarir.
pub fn hatirlatma_ayristir(girdi: &str, simdi: u64, simdi_saat_dk: (u16, u16)) -> (String, Option<u64>) {
    let parcalar: Vec<&str> = girdi.split_whitespace().collect();
    if parcalar.is_empty() {
        return (String::new(), None);
    }
    let mut zaman: Option<u64> = None;
    let mut kalacak = Vec::new();
    for (idx, p) in parcalar.iter().enumerate() {
        let uc = idx == 0 || idx + 1 == parcalar.len();
        if zaman.is_none() && uc {
            if let Some(ek) = goreli_coz(p) {
                zaman = Some(simdi + ek);
                continue;
            }
            if let Some((h, m)) = saat_coz(p) {
                let simdi_dk = simdi_saat_dk.0 as i64 * 60 + simdi_saat_dk.1 as i64;
                let hedef_dk = h as i64 * 60 + m as i64;
                let fark_dk = if hedef_dk > simdi_dk { hedef_dk - simdi_dk } else { hedef_dk + 24 * 60 - simdi_dk };
                zaman = Some((simdi - simdi % 60) + (fark_dk as u64) * 60);
                continue;
            }
        }
        kalacak.push(*p);
    }
    let metin = if kalacak.is_empty() { girdi.trim().to_string() } else { kalacak.join(" ") };
    (metin, zaman)
}

fn goreli_coz(tok: &str) -> Option<u64> {
    let k = tok.to_ascii_lowercase();
    for (ek, carpan) in [("dk", 60u64), ("min", 60), ("m", 60), ("sa", 3600), ("h", 3600)] {
        if let Some(num) = k.strip_suffix(ek) {
            if let Ok(n) = num.parse::<u64>() {
                if n > 0 && n <= 1440 {
                    return Some(n * carpan);
                }
            }
        }
    }
    None
}

fn saat_coz(tok: &str) -> Option<(u16, u16)> {
    let (hs, ms) = tok.split_once(':')?;
    if hs.len() > 2 || ms.len() != 2 {
        return None;
    }
    let h = hs.parse::<u16>().ok()?;
    let m = ms.parse::<u16>().ok()?;
    (h < 24 && m < 60).then_some((h, m))
}

impl Notlar {
    pub fn ac() -> Self {
        let yol = veri_klasoru().join("notes.json");
        let mut yazma_koruma = false;
        let ogeler = match std::fs::read_to_string(&yol) {
            Ok(m) => match serde_json::from_str::<Vec<Not>>(m.trim_start_matches('\u{feff}')) {
                Ok(liste) => liste,
                Err(e) => {
                    crate::settings::gunluk(&format!("notes.json bozuk, varsayilanlar kullaniliyor: {e}"));
                    if std::fs::copy(&yol, yol.with_extension("json.bozuk")).is_err() {
                        yazma_koruma = true;
                    }
                    Vec::new()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                crate::settings::gunluk(&format!("notes.json okunamadi, uzerine yazilmayacak: {e}"));
                yazma_koruma = true;
                Vec::new()
            }
        };
        Notlar { ogeler, yazma_koruma }
    }

    pub fn kaydet(&self) {
        if self.yazma_koruma {
            return;
        }
        if let Ok(m) = serde_json::to_string_pretty(&self.ogeler) {
            let gecici = veri_klasoru().join("notes.json.yeni");
            if std::fs::write(&gecici, m).is_ok() {
                yer_degistir(&gecici, &veri_klasoru().join("notes.json"));
            }
        }
    }

    pub fn ekle(&mut self, girdi: &str, renk: u8) {
        let t = girdi.trim();
        if t.is_empty() {
            return;
        }
        let z = crate::clock::simdi();
        let (metin, hatirlat_epok) = hatirlatma_ayristir(t, simdi_epok(), (z.saat, z.dakika));
        self.ogeler.insert(0, Not { metin, hatirlat_epok, bildirildi: false, renk: renk % NOT_RENKLERI.len() as u8 });
        self.ogeler.truncate(EN_FAZLA);
        self.kaydet();
    }

    pub fn renk_degistir(&mut self, i: usize) {
        if let Some(n) = self.ogeler.get_mut(i) {
            n.renk = (n.renk + 1) % NOT_RENKLERI.len() as u8;
            self.kaydet();
        }
    }

    pub fn sil(&mut self, i: usize) {
        if i < self.ogeler.len() {
            self.ogeler.remove(i);
            self.kaydet();
        }
    }

    /// Zamani gelmis hatirlaticilari dondurur ve bildirildi olarak isaretler.
    pub fn vadesi_gelenler(&mut self) -> Vec<String> {
        let s = simdi_epok();
        let mut cikti = Vec::new();
        let mut degisti = false;
        for n in &mut self.ogeler {
            if !n.bildirildi && n.hatirlat_epok.is_some_and(|t| t <= s) {
                n.bildirildi = true;
                cikti.push(n.metin.clone());
                degisti = true;
            }
        }
        if degisti {
            self.kaydet();
        }
        cikti
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatirlatma_goreli_ve_saat() {
        assert_eq!(hatirlatma_ayristir("30dk mola", 1000, (12, 0)), ("mola".into(), Some(2800)));
        assert_eq!(hatirlatma_ayristir("toplanti 2sa", 1000, (12, 0)), ("toplanti".into(), Some(8200)));
        assert_eq!(hatirlatma_ayristir("18:30 ara", 10_000, (18, 0)), ("ara".into(), Some(11_760)));
        assert_eq!(hatirlatma_ayristir("18:30 ara", 10_000, (19, 0)), ("ara".into(), Some(94_560)));
        // saniye artigi atilir: 18:30:00'da tetiklenir
        assert_eq!(hatirlatma_ayristir("18:30 ara", 10_030, (18, 0)), ("ara".into(), Some(11_820)));
        assert_eq!(hatirlatma_ayristir("duz not", 1000, (12, 0)), ("duz not".into(), None));
    }
}
