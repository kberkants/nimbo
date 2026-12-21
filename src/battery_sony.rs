//! Sony DualSense / DualShock 4 pil okuyucu.
//! Cihaza hicbir sey yazilmaz (write/SetFeature yok); sadece standart HID girdi
//! raporu `read_timeout` ile dinlenir.
//! DualSense USB (0x01) / BT (0x31), DualShock 4 USB (0x01) / BT (0x11).

use crate::battery_hid::{self, Bulunan, Durum, Okuma};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x054C;

struct Model {
    pid: u16,
    ad: &'static str,
}

const MODELLER: &[Model] = &[
    Model { pid: 0x0CE6, ad: "Sony DualSense" },
    Model { pid: 0x0DF2, ad: "Sony DualSense Edge" },
    Model { pid: 0x05C4, ad: "Sony DualShock 4" },
    Model { pid: 0x09CC, ad: "Sony DualShock 4 v2" },
    Model { pid: 0x0BA0, ad: "Sony DualShock 4 Wireless Adaptor" },
];

/// DualSense standart girdi raporu: USB 0x01 (pil bayti 53), BT 0x31 (bayt 54).
fn dualsense_coz(p: &[u8]) -> Option<Okuma> {
    let b = match p.first().copied()? {
        0x01 if p.len() >= 55 => p[53],
        0x31 if p.len() >= 56 => p[54],
        _ => return None,
    };
    let ham = b & 0x0F;
    let durum = (b >> 4) & 0x0F;
    let (seviye, sarj) = match durum {
        0 => (ham, false),
        1 => (ham, true),
        2 => (100, true),
        _ => (ham, false),
    };
    Some(Okuma { seviye, sarj, mv: None })
}

/// DualShock 4 standart girdi raporu: USB 0x01 (bayt 30), BT 0x11 (bayt 32).
fn ds4_coz(p: &[u8]) -> Option<Okuma> {
    let b = match p.first().copied()? {
        0x01 if p.len() >= 31 => p[30],
        0x11 if p.len() >= 33 => p[32],
        _ => return None,
    };
    let kablo = (b & 0x10) != 0;
    let ham = b & 0x0F;
    let (seviye, sarj) = if kablo && ham >= 11 {
        (100, true)
    } else {
        (((ham as u16) * 10 + 5).min(100) as u8, false)
    };
    Some(Okuma { seviye, sarj, mv: None })
}

fn sony_coz(p: &[u8], pid: u16) -> Option<Okuma> {
    match pid {
        0x0CE6 | 0x0DF2 => dualsense_coz(p),
        0x05C4 | 0x09CC | 0x0BA0 => ds4_coz(p),
        _ => None,
    }
}

fn oku(dev: &HidDevice, pid: u16) -> Option<Okuma> {
    let mut buf = [0u8; 128];
    for _ in 0..4 {
        match dev.read_timeout(&mut buf, 120) {
            Ok(n) if n > 0 => {
                if let Some(o) = sony_coz(&buf[..n], pid) {
                    return Some(o);
                }
            }
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    None
}

pub fn tara(api: &HidApi) -> Vec<Bulunan> {
    let mut sonuc: Vec<Bulunan> = Vec::new();
    let mut gorulen: Vec<u16> = Vec::new();
    for d in api.device_list() {
        if d.vendor_id() != VID {
            continue;
        }
        let Some(model) = MODELLER.iter().find(|m| m.pid == d.product_id()) else {
            continue;
        };
        // standart oyun kolu koleksiyonu (Generic Desktop / Game Pad)
        if (d.usage_page(), d.usage()) != (0x01, 0x05) {
            continue;
        }
        if gorulen.contains(&model.pid) {
            continue;
        }
        gorulen.push(model.pid);
        let durum = match d.open_device(api) {
            Ok(dev) => match oku(&dev, model.pid) {
                Some(o) => Durum::Okundu(o),
                None => Durum::Sessiz,
            },
            Err(_) => Durum::Sessiz,
        };
        battery_hid::ekle(
            &mut sonuc,
            Bulunan {
                id: battery_hid::sabitle(format!("sony:{:x}", model.pid)),
                ad: model.ad,
                tur: "gamepad",
                durum,
            },
        );
    }
    sonuc
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dualsense_usb_raporu() {
        let mut p = vec![0u8; 55];
        p[0] = 0x01;
        p[53] = 0x0A;
        let o = dualsense_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (10, false));
        p[53] = 0x1A;
        let o = dualsense_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (10, true));
        p[53] = 0x25;
        let o = dualsense_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (100, true));
        assert!(dualsense_coz(&p[..54]).is_none());
    }

    #[test]
    fn dualsense_bt_raporu() {
        let mut p = vec![0u8; 56];
        p[0] = 0x31;
        p[54] = 0x1A;
        let o = dualsense_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (10, true));
        assert!(dualsense_coz(&p[..55]).is_none());
        p[0] = 0x02;
        assert!(dualsense_coz(&p).is_none());
    }

    #[test]
    fn ds4_usb_raporu() {
        let mut p = vec![0u8; 31];
        p[0] = 0x01;
        p[30] = 0x05;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (55, false));
        p[30] = 0x0A;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (100, false));
        p[30] = 0x1B;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (100, true));
        p[30] = 0x00;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (5, false));
        assert!(ds4_coz(&p[..30]).is_none());
    }

    #[test]
    fn ds4_bt_raporu() {
        let mut p = vec![0u8; 33];
        p[0] = 0x11;
        p[32] = 0x1B;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (100, true));
        p[32] = 0x14;
        let o = ds4_coz(&p).unwrap();
        assert_eq!((o.seviye, o.sarj), (45, false));
        assert!(ds4_coz(&p[..32]).is_none());
        p[0] = 0x02;
        assert!(ds4_coz(&p).is_none());
    }

    #[test]
    fn pid_eslesmesi() {
        let mut p = vec![0u8; 56];
        p[0] = 0x31;
        p[54] = 0x0A;
        assert!(sony_coz(&p, 0x0CE6).is_some());
        assert!(sony_coz(&p, 0x0DF2).is_some());
        assert!(sony_coz(&p, 0x05C4).is_none());
        let mut d = vec![0u8; 33];
        d[0] = 0x11;
        d[32] = 0x05;
        assert!(sony_coz(&d, 0x05C4).is_some());
        assert!(sony_coz(&d, 0x09CC).is_some());
        assert!(sony_coz(&d, 0x0BA0).is_some());
        assert!(sony_coz(&d, 0x0CE6).is_none());
    }
}
