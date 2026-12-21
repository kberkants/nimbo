//! Markadan bagimsiz pil okuma: Windows'un kendisinin bildigi piller.
//! - Bluetooth cihazlar (klasik ve BLE): Windows pil seviyesini aygitin
//!   {104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2 ozelligine yazar (Ayarlar > Bluetooth'ta gorunen yuzde).
//!   Windows bu ozelligi doldurmadiysa BLE cihazin pil servisinin (0x180F / 0x2A19) Windows'taki
//!   onbellek degeri okunur (BatTray'deki yontem, MIT; cihaza radyo uzerinden soru gitmez).
//! - Oyun kollari (Xbox ve Windows'un tanidigi digerleri): Windows.Gaming.Input pil raporu.
//! - Laptop pili: GetSystemPowerStatus.
//! Hicbir cihaza bir sey gonderilmez; sadece Windows'un zaten bildigi okunur.

use crate::battery_hid::Okuma;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName, DEVPKEY_NAME, DEVPROPTYPE};
use windows::Win32::Foundation::{CloseHandle, DEVPROPKEY, HANDLE};
use windows::core::{GUID, HSTRING};

/// Windows'un Bluetooth pil seviyesi ozelligi (0-100, tek bayt).
const BT_PIL: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
/// Cihaz su an bagli mi (DEVPKEY_Device_IsConnected). Bluetooth kapaninca aygit kaydi ve son pil degeri
/// kalir; bunu okumadan bakilirsa kapali kulaklik eski yuzdesiyle gorunmeye devam eder.
const BAGLI: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

pub struct Genel {
    /// "bt:<kap kimligi>", "kol:<ad>", "laptop"
    pub id: &'static str,
    pub ad: &'static str,
    pub tur: &'static str,
    pub okuma: Okuma,
}

use crate::battery_hid::sabitle;

/// Adindan cihaz turunu tahmin et (simge icin).
pub fn tur_tahmin(ad: &str) -> &'static str {
    let k = ad.to_lowercase();
    let var = |l: &[&str]| l.iter().any(|x| k.contains(x));
    if var(&["mouse", "fare", "mx ", "trackpad", "trackball", "stylus", "tablet"]) {
        "mouse"
    } else if var(&["keyboard", "klavye", "keys", "kbd", "numpad"]) {
        "keyboard"
    } else if var(&["controller", "gamepad", "xbox", "dualsense", "dualshock", "joy-con", "joycon", "pro controller"]) {
        "gamepad"
    } else if var(&["head", "hands-free", "hands free", "a2dp", "blackshark", "kraken", "arctis", "cloud", "bud", "pods", "airpods", "earbud", "earphone", "headphone", "ear", "kulak", "wh-", "wf-", "jbl", "beats", "speaker", "hoparl", "audio"]) {
        "headset"
    } else if var(&["ups"]) {
        "diger"
    } else {
        "diger"
    }
}

/// Bluetooth pil dugumlerini tarayan SetupDi sayici siniflari (Hands-Free dahil).
const BT_SAYICILAR: [&str; 4] = ["BTHENUM", "BTHLE", "BTHLEDEVICE", "BTHHFENUM"];

pub fn tara() -> Vec<Genel> {
    let mut liste = bluetooth();
    // HID pil sinifi: ayni cihaz Bluetooth'tan zaten geldiyse tekrar eklenmez
    for h in hid_piller() {
        let k = h.ad.to_lowercase();
        if !liste.iter().any(|x| {
            let o = x.ad.to_lowercase();
            o.contains(&k) || k.contains(&o)
        }) {
            liste.push(h);
        }
    }
    liste.extend(kollar());
    liste.extend(laptop());
    liste
}

fn ozellik(h: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO, d: &SP_DEVINFO_DATA, k: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut tip = DEVPROPTYPE::default();
    let mut tampon = vec![0u8; 512];
    let mut boy = 0u32;
    unsafe { SetupDiGetDevicePropertyW(h, d, k, &mut tip, Some(&mut tampon), Some(&mut boy), 0).ok()? };
    tampon.truncate(boy as usize);
    Some(tampon)
}

/// Bluetooth servis dugumlerinin eklerini at: "Razer ... BT Hands-Free AG" -> "Razer ... BT".
fn sade_ad(ad: &str) -> String {
    let mut s = ad.trim().to_string();
    for ek in [" Hands-Free AG", " Hands-Free", " Avrcp Transport", " A2DP SNK", " Stereo", " LE", " Audio"] {
        let n = s.len();
        if n > ek.len() + 2 && s.is_char_boundary(n - ek.len()) && s[n - ek.len()..].eq_ignore_ascii_case(ek) {
            s.truncate(s.len() - ek.len());
            s = s.trim().to_string();
        }
    }
    s
}

fn yazi(v: &[u8]) -> String {
    let u: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u).trim().to_string()
}

/// SetupDi cihaz bilgi kumesi: kapsamdan cikinca (her dalda) serbest birakilir.
struct SetupDiKaynak(HDEVINFO);

impl Drop for SetupDiKaynak {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

/// Acik cihaz dosyasi: kapsamdan cikinca (her dalda) kapatilir.
struct DosyaKaynak(HANDLE);

impl Drop for DosyaKaynak {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Bluetooth cihazlar. Bir cihazin birden cok dugumu olabilir (or. kulaklikta ses ve arama servisleri);
/// ayni kaptakiler (container) tek cihaz sayilir, adi en kisa olan alinir.
fn bluetooth() -> Vec<Genel> {
    // (kap, ad, seviye, tur)
    let mut bulunan: Vec<(String, String, u8, &'static str)> = Vec::new();
    // kap -> herhangi bir dugumu bagli mi
    let mut baglilik: Vec<(String, bool)> = Vec::new();
    let gatt = gatt_piller();
    for sayici in BT_SAYICILAR {
        let genis = HSTRING::from(sayici);
        let Ok(h) = (unsafe { SetupDiGetClassDevsW(None, &genis, None, DIGCF_ALLCLASSES | DIGCF_PRESENT) }) else { continue };
        let h = SetupDiKaynak(h);
        let mut i = 0;
        loop {
            let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if unsafe { SetupDiEnumDeviceInfo(h.0, i, &mut d) }.is_err() {
                break;
            }
            i += 1;
            let kap = ozellik(h.0, &d, &DEVPKEY_Device_ContainerId)
                .filter(|v| v.len() >= 16)
                .map(|v| v[..16].iter().map(|b| format!("{b:02x}")).collect::<String>());
            if let (Some(k), Some(b)) = (&kap, ozellik(h.0, &d, &BAGLI).and_then(|v| v.first().copied())) {
                // DEVPROP_BOOLEAN: 0 yanlis, 0xFF dogru
                match baglilik.iter_mut().find(|x| &x.0 == k) {
                    Some(x) => x.1 |= b != 0,
                    None => baglilik.push((k.clone(), b != 0)),
                }
            }
            let seviye = match ozellik(h.0, &d, &BT_PIL).and_then(|p| p.first().copied()) {
                Some(s) => s,
                // sadece cihaz dugumu (BTHLE): servis dugumlerinin adlari "Generic Attribute..." gibi
                None if sayici == "BTHLE" => match kap.as_ref().and_then(|k| gatt.iter().find(|g| &g.0 == k)) {
                    Some(g) => g.1,
                    None => continue,
                },
                None => continue,
            };
            if seviye > 100 {
                continue;
            }
            let ad = ozellik(h.0, &d, &DEVPKEY_Device_FriendlyName)
                .or_else(|| ozellik(h.0, &d, &DEVPKEY_NAME))
                .map(|v| yazi(&v))
                .unwrap_or_default();
            // tur ham addan ("... Hands-Free AG" kulaklik demek), gosterilen ad eksiz
            let tur = tur_tahmin(&ad);
            let ad = sade_ad(&ad);
            let kap = kap.unwrap_or_else(|| ad.clone());
            if ad.is_empty() {
                continue;
            }
            match bulunan.iter_mut().find(|b| b.0 == kap) {
                Some(b) => {
                    if ad.chars().count() < b.1.chars().count() {
                        b.1 = ad;
                    }
                    if b.3 == "diger" {
                        b.3 = tur;
                    }
                }
                None => bulunan.push((kap, ad, seviye, tur)),
            }
        }
    }
    bulunan
        .into_iter()
        // bagli olmadigi kesin olanlari at (ozellik hic yoksa bagli say)
        .filter(|b| baglilik.iter().find(|x| x.0 == b.0).is_none_or(|x| x.1))
        .map(|(kap, ad, seviye, tur)| Genel {
            id: sabitle(format!("bt:{kap}")),
            tur,
            ad: sabitle(ad),
            // Bluetooth sarj durumunu bildirmiyor
            okuma: Okuma { seviye, sarj: false, mv: None },
        })
        .collect()
}

/// Destek dosyasi icin Bluetooth ozeti: (ad, bagli mi, Windows pil bildiriyor mu, BLE pil servisi var mi).
/// Cihaz kimligi (GUID) verilmez; sadece ad.
pub fn bt_ozet() -> Vec<(String, bool, bool, bool)> {
    let gatt = gatt_piller();
    // kap -> (en kisa ad, bagli, pil ozelligi)
    let mut l: Vec<(String, String, bool, bool)> = Vec::new();
    for sayici in BT_SAYICILAR {
        let genis = HSTRING::from(sayici);
        let Ok(h) = (unsafe { SetupDiGetClassDevsW(None, &genis, None, DIGCF_ALLCLASSES | DIGCF_PRESENT) }) else { continue };
        let h = SetupDiKaynak(h);
        let mut i = 0;
        loop {
            let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if unsafe { SetupDiEnumDeviceInfo(h.0, i, &mut d) }.is_err() {
                break;
            }
            i += 1;
            let Some(kap) = ozellik(h.0, &d, &DEVPKEY_Device_ContainerId)
                .filter(|v| v.len() >= 16)
                .map(|v| v[..16].iter().map(|b| format!("{b:02x}")).collect::<String>())
            else {
                continue;
            };
            let ad = ozellik(h.0, &d, &DEVPKEY_Device_FriendlyName)
                .or_else(|| ozellik(h.0, &d, &DEVPKEY_NAME))
                .map(|v| sade_ad(&yazi(&v)))
                .unwrap_or_default();
            let bagli = ozellik(h.0, &d, &BAGLI).and_then(|v| v.first().copied()).is_some_and(|b| b != 0);
            let pil = ozellik(h.0, &d, &BT_PIL).and_then(|v| v.first().copied()).is_some_and(|b| b <= 100);
            match l.iter_mut().find(|x| x.0 == kap) {
                Some(x) => {
                    if !ad.is_empty() && (x.1.is_empty() || ad.chars().count() < x.1.chars().count()) {
                        x.1 = ad;
                    }
                    x.2 |= bagli;
                    x.3 |= pil;
                }
                None => l.push((kap, ad, bagli, pil)),
            }
        }
    }
    l.into_iter()
        .filter(|x| !x.1.is_empty())
        .map(|(kap, ad, bagli, pil)| {
            let servis = gatt.iter().any(|g| g.0 == kap);
            (ad, bagli, pil, servis)
        })
        .collect()
}

fn gatt_ekle(liste: &mut Vec<(String, u8)>, kap: &str, seviye: u8) {
    if let Some(x) = liste.iter_mut().find(|x| x.0 == kap) {
        x.1 = x.1.min(seviye);
    } else {
        liste.push((kap.to_string(), seviye));
    }
}

/// BLE pil servisi (0x180F) olan cihazlarin 0x2A19 pil seviyesi, Windows'un onbelleginden. (kap, seviye)
fn gatt_piller() -> Vec<(String, u8)> {
    use windows::Win32::Devices::Bluetooth::{
        BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_CACHE, BLUETOOTH_GATT_FLAG_NONE, BTH_LE_GATT_CHARACTERISTIC,
        BTH_LE_GATT_CHARACTERISTIC_VALUE, BluetoothGATTGetCharacteristicValue, BluetoothGATTGetCharacteristics,
    };
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiEnumDeviceInterfaces,
        SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows::core::PCWSTR;
    const PIL_SERVISI: GUID = GUID::from_u128(0x0000180F_0000_1000_8000_00805F9B34FB);
    let mut liste = Vec::new();
    let Ok(h) = (unsafe {
        SetupDiGetClassDevsW(Some(&PIL_SERVISI), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    }) else {
        return liste;
    };
    let h = SetupDiKaynak(h);
    let mut i = 0;
    loop {
        let mut ara = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInterfaces(h.0, None, &PIL_SERVISI, i, &mut ara) }.is_err() {
            break;
        }
        i += 1;
        let mut tampon = vec![0u64; 256];
        let detay = tampon.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        unsafe {
            (*detay).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        }
        let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if unsafe {
            SetupDiGetDeviceInterfaceDetailW(h.0, &ara, Some(detay), (tampon.len() * 8) as u32, None, Some(&mut d))
        }
        .is_err()
        {
            continue;
        }
        let Some(kap) = ozellik(h.0, &d, &DEVPKEY_Device_ContainerId)
            .filter(|v| v.len() >= 16)
            .map(|v| v[..16].iter().map(|b| format!("{b:02x}")).collect::<String>())
        else {
            continue;
        };
        let yol = unsafe { PCWSTR(std::ptr::addr_of!((*detay).DevicePath) as *const u16) };
        let bagli = ozellik(h.0, &d, &BAGLI).and_then(|v| v.first().copied()).is_some_and(|b| b != 0);
        let Ok(dosya) = (unsafe {
            CreateFileW(
                yol,
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }) else {
            continue;
        };
        let dosya = DosyaKaynak(dosya);
        let dosya_h = dosya.0;
        let oku = |bayrak: u32| -> Vec<u8> {
            let mut degerler = Vec::new();
            let mut adet = 0u16;
            let _ = unsafe { BluetoothGATTGetCharacteristics(dosya_h, None, None, &mut adet, bayrak) };
            if adet == 0 || adet >= 64 {
                return degerler;
            }
            let mut ozler = vec![BTH_LE_GATT_CHARACTERISTIC::default(); adet as usize];
            let mut gercek = 0u16;
            if unsafe { BluetoothGATTGetCharacteristics(dosya_h, None, Some(&mut ozler), &mut gercek, bayrak) }.is_err() {
                return degerler;
            }
            for o in ozler.iter().take(gercek as usize) {
                let uuid_ok = o.CharacteristicUuid.IsShortUuid != 0 && unsafe { o.CharacteristicUuid.Value.ShortUuid } == 0x2A19;
                if !uuid_ok || o.IsReadable == 0 {
                    continue;
                }
                let mut deger = [0u32; 8];
                let dp = deger.as_mut_ptr() as *mut BTH_LE_GATT_CHARACTERISTIC_VALUE;
                let ok = unsafe { BluetoothGATTGetCharacteristicValue(dosya_h, o, 32, Some(dp), None, bayrak) }.is_ok();
                if ok {
                    let boy = unsafe { (*dp).DataSize };
                    if boy >= 1 {
                        let s = unsafe { (*dp).Data[0] };
                        if s <= 100 {
                            degerler.push(s);
                        }
                    }
                }
            }
            degerler
        };
        let mut degerler = oku(BLUETOOTH_GATT_FLAG_FORCE_READ_FROM_CACHE);
        if degerler.is_empty() && bagli {
            degerler = oku(BLUETOOTH_GATT_FLAG_NONE);
        }
        for s in degerler {
            gatt_ekle(&mut liste, &kap, s);
        }
    }
    liste
}

/// Oyun kollari (Windows.Gaming.Input). Kablolu kollar pil raporu vermez, onlar atlanir.
fn kollar() -> Vec<Genel> {
    use windows::Gaming::Input::RawGameController;
    use windows::System::Power::BatteryStatus;
    let mut liste = Vec::new();
    let Ok(v) = RawGameController::RawGameControllers() else { return liste };
    for (idx, k) in v.into_iter().enumerate() {
        let Ok(r) = k.TryGetBatteryReport() else { continue };
        let kalan = r.RemainingCapacityInMilliwattHours().and_then(|x| x.Value()).ok();
        let tam = r.FullChargeCapacityInMilliwattHours().and_then(|x| x.Value()).ok();
        let (Some(kalan), Some(tam)) = (kalan, tam) else { continue };
        if tam <= 0 {
            continue;
        }
        let durum = r.Status().unwrap_or(BatteryStatus::NotPresent);
        if durum == BatteryStatus::NotPresent {
            continue;
        }
        let ad = k.DisplayName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default();
        let ad = if ad.is_empty() { "Controller".to_string() } else { ad };
        let kimlik = k
            .NonRoamableId()
            .map(|s| String::from_utf16_lossy(&s))
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{ad}#{idx}"));
        liste.push(Genel {
            id: sabitle(format!("kol:{kimlik}")),
            ad: sabitle(ad),
            tur: "gamepad",
            okuma: Okuma {
                seviye: ((kalan as f32 / tam as f32) * 100.0).round().clamp(0.0, 100.0) as u8,
                sarj: durum == BatteryStatus::Charging,
                mv: None,
            },
        });
    }
    liste
}

/// Laptop pili (masaustunde yok).
fn laptop() -> Option<Genel> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut d = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut d).ok()? };
    // 128: pil yok, 255: bilinmiyor
    if d.BatteryFlag & 128 != 0 || d.BatteryFlag == 255 || d.BatteryLifePercent > 100 {
        return None;
    }
    Some(Genel {
        id: "laptop",
        ad: "Laptop",
        tur: "laptop",
        okuma: Okuma { seviye: d.BatteryLifePercent, sarj: d.BatteryFlag & 8 != 0, mv: None },
    })
}

/// Laptopun ACPI pili disindaki tum harici pil sinifi cihazlari (USB/HID/BT/UPS) taranir.
fn harici_pil_mi(yol: &str) -> bool {
    !yol.to_lowercase().contains("acpi#")
}

fn pil_adi(ad: String, yedek: impl FnOnce() -> String) -> String {
    if ad.is_empty() { yedek() } else { ad }
}

/// Windows'un "pil" sinifindaki harici cihazlar (standart pil raporu veren fare, klavye, kulaklik, UPS...).
/// Laptopun kendi (ACPI) pili atlanir; o `laptop()` ile geliyor. Sadece okunur.
fn hid_piller() -> Vec<Genel> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, GUID_DEVCLASS_BATTERY, SP_DEVICE_INTERFACE_DATA, SetupDiEnumDeviceInterfaces,
        SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::core::PCWSTR;
    let mut liste = Vec::new();
    let Ok(h) = (unsafe {
        SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_BATTERY), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    }) else {
        return liste;
    };
    let h = SetupDiKaynak(h);
    let mut i = 0;
    loop {
        let mut ara = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInterfaces(h.0, None, &GUID_DEVCLASS_BATTERY, i, &mut ara) }.is_err() {
            break;
        }
        i += 1;
        // ayrinti: cbSize (4/8) + yol (UTF-16)
        let mut tampon = vec![0u64; 256];
        let detay = tampon.as_mut_ptr() as *mut windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        unsafe {
            (*detay).cbSize = size_of::<windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        }
        let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if unsafe {
            SetupDiGetDeviceInterfaceDetailW(h.0, &ara, Some(detay), (tampon.len() * 8) as u32, None, Some(&mut d))
        }
        .is_err()
        {
            continue;
        }
        let (yol_ptr, n) = unsafe {
            let p = std::ptr::addr_of!((*detay).DevicePath) as *const u16;
            let mut n = 0;
            while *p.add(n) != 0 && n < 900 {
                n += 1;
            }
            (p, n)
        };
        let yol = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(yol_ptr, n) });
        if !harici_pil_mi(&yol) {
            continue;
        }
        let genis = HSTRING::from(yol.as_str());
        let Ok(dosya) = (unsafe {
            CreateFileW(
                PCWSTR(genis.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }) else {
            continue;
        };
        let dosya = DosyaKaynak(dosya);
        let dosya_h = dosya.0;
        let mut dondu = 0u32;
        let mut etiket = 0u32;
        let bekle = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                dosya_h,
                0x294040,
                Some(&bekle as *const u32 as *const _),
                4,
                Some(&mut etiket as *mut u32 as *mut _),
                4,
                Some(&mut dondu),
                None,
            )
        }
        .is_ok();
        if ok && etiket != 0 {
            let sor = |seviye: u32, cikti: &mut [u8]| -> bool {
                let mut girdi = [0u8; 12];
                girdi[..4].copy_from_slice(&etiket.to_le_bytes());
                girdi[4..8].copy_from_slice(&seviye.to_le_bytes());
                let mut donen = 0u32;
                unsafe {
                    DeviceIoControl(
                        dosya_h,
                        0x294044,
                        Some(girdi.as_ptr() as *const _),
                        12,
                        Some(cikti.as_mut_ptr() as *mut _),
                        cikti.len() as u32,
                        Some(&mut donen),
                        None,
                    )
                }
                .is_ok()
            };
            let mut bilgi = [0u8; 36];
            let mut ad_ham = [0u8; 256];
            let bilgi_ok = sor(0, &mut bilgi);
            let ad = if sor(4, &mut ad_ham) { yazi(&ad_ham) } else { String::new() };
            let ad = pil_adi(ad, || {
                ozellik(h.0, &d, &DEVPKEY_Device_FriendlyName)
                    .or_else(|| ozellik(h.0, &d, &DEVPKEY_NAME))
                    .map(|v| yazi(&v))
                    .unwrap_or_default()
            });
            let mut bekle = [0u8; 20];
            bekle[..4].copy_from_slice(&etiket.to_le_bytes());
            let mut durum = [0u8; 16];
            let mut donen = 0u32;
            let durum_ok = unsafe {
                DeviceIoControl(
                    dosya_h,
                    0x29404C,
                    Some(bekle.as_ptr() as *const _),
                    20,
                    Some(durum.as_mut_ptr() as *mut _),
                    16,
                    Some(&mut donen),
                    None,
                )
            }
            .is_ok();
            if bilgi_ok && durum_ok {
                let u = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                let (_yetenek, tam) = (u(&bilgi, 0), u(&bilgi, 16));
                let (guc, kap) = (u(&durum, 0), u(&durum, 4));
                let seviye = if tam > 0 && tam != 0xFFFF_FFFF {
                    (kap as u64 * 100 / tam as u64).min(100) as u32
                } else {
                    kap.min(100)
                };
                if kap != 0xFFFF_FFFF {
                    let ad = if ad.is_empty() { "HID".to_string() } else { ad };
                    let id = if ad == "HID" {
                        let h = yol.bytes().fold(0xcbf29ce484222325u64, |a, b| (a ^ b as u64).wrapping_mul(0x100000001b3));
                        format!("hid:{h:x}")
                    } else {
                        format!("hid:{ad}")
                    };
                    liste.push(Genel {
                        id: sabitle(id),
                        tur: tur_tahmin(&ad),
                        ad: sabitle(ad),
                        okuma: Okuma { seviye: seviye as u8, sarj: guc & 4 != 0, mv: None },
                    });
                }
            }
        }
    }
    liste
}

#[cfg(test)]
mod testler {
    #[test]
    fn tarama_calisir() {
        for g in super::tara() {
            println!("{} | {} | {} | %{} sarj={}", g.id, g.ad, g.tur, g.okuma.seviye, g.okuma.sarj);
        }
    }

    #[test]
    fn tur_tahmini_genel_kelimeler() {
        assert_eq!(super::tur_tahmin("Logitech MX Ergo Trackball"), "mouse");
        assert_eq!(super::tur_tahmin("USB Numpad"), "keyboard");
        assert_eq!(super::tur_tahmin("Joycon Pair"), "gamepad");
        assert_eq!(super::tur_tahmin("AirPods Pro"), "headset");
        assert_eq!(super::tur_tahmin("Wireless Earbud"), "headset");
        assert_eq!(super::tur_tahmin("Earphone"), "headset");
        assert_eq!(super::tur_tahmin("Headphone"), "headset");
        assert_eq!(super::tur_tahmin("Stylus Pen"), "mouse");
        assert_eq!(super::tur_tahmin("Graphics Tablet"), "mouse");
        assert_eq!(super::tur_tahmin("Smart UPS"), "diger");
    }

    #[test]
    fn bluetooth_sayici_listesi() {
        assert!(super::BT_SAYICILAR.contains(&"BTHHFENUM"));
    }

    #[test]
    fn gatt_en_dusuk_seviye() {
        let mut l = Vec::new();
        super::gatt_ekle(&mut l, "kap1", 80);
        super::gatt_ekle(&mut l, "kap1", 55);
        super::gatt_ekle(&mut l, "kap2", 90);
        assert_eq!(l, vec![("kap1".to_string(), 55), ("kap2".to_string(), 90)]);
    }

    #[test]
    fn hid_harici_pil_filtresi() {
        assert!(super::harici_pil_mi(r"\\?\hid#vid_046d&pid_c539#7&1234#{0000}"));
        assert!(super::harici_pil_mi(r"\\?\usb#vid_1234&pid_5678#5&abc#{0000}"));
        assert!(super::harici_pil_mi(r"\\?\bthledevice#{0000}"));
        assert!(super::harici_pil_mi(r"\\?\bthenum#{0000}"));
        assert!(super::harici_pil_mi(r"\\?\usb#ups#1"));
        assert!(!super::harici_pil_mi(r"\\?\acpi#pnp0c0a#1#{0000}"));
        assert_eq!(super::pil_adi(String::new(), || "Yedek Ad".into()), "Yedek Ad");
        assert_eq!(super::pil_adi("Bilinen Ad".into(), || panic!("yedek cagrilmamali")), "Bilinen Ad");
    }
}
