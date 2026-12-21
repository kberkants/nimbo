//! Kaldirma: tepsi menusunden ya da Windows'un "Yuklu uygulamalar" listesinden (nimbo.exe --uninstall).
//! Sadece Nimbo'nun kendi dosyalari silinir; klasorun icinde baska bir sey varsa klasor kalir.

use crate::settings::{self, exe_yolu};
use std::os::windows::process::CommandExt;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

#[cfg(not(feature = "deneme"))]
const LISTE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nimbo";
// deneme surumu gercek Nimbo'nun kayitlarina dokunmaz
#[cfg(feature = "deneme")]
const LISTE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nimbo-deneme";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn yaz_s(k: HKEY, ad: &str, deger: &str) {
    let d: Vec<u16> = deger.encode_utf16().chain(Some(0)).collect();
    let bayt = unsafe { std::slice::from_raw_parts(d.as_ptr() as *const u8, d.len() * 2) };
    unsafe {
        let _ = RegSetValueExW(k, &HSTRING::from(ad), None, REG_SZ, Some(bayt));
    }
}

fn yaz_d(k: HKEY, ad: &str, deger: u32) {
    unsafe {
        let _ = RegSetValueExW(k, &HSTRING::from(ad), None, REG_DWORD, Some(&deger.to_le_bytes()));
    }
}

/// Baslat menusundeki kisayol dosyasi (Programlar klasoru). Deneme surumu gercek kisayola dokunmaz.
fn kisayol_yolu(masaustu: bool) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    let ad = if cfg!(feature = "deneme") { "Nimbo (deneme).lnk" } else { "Nimbo.lnk" };
    unsafe {
        let p = SHGetKnownFolderPath(if masaustu { &FOLDERID_Desktop } else { &FOLDERID_Programs }, KF_FLAG_DEFAULT, None).ok()?;
        let yol = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        Some(std::path::PathBuf::from(yol?).join(ad))
    }
}

/// Baslat menusune ya da masaustune "Nimbo" kisayolunu yazar (ac) ya da siler; "nimbo" yazinca uygulama bulunsun.
fn kisayol_yaz(ac: bool, masaustu: bool) {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let Some(yol) = kisayol_yolu(masaustu) else {
        settings::gunluk("kisayol: klasor bulunamadi");
        return;
    };
    if !ac {
        let _ = std::fs::remove_file(&yol);
        return;
    }
    let exe = exe_yolu();
    let klasor = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let w = |p: &std::path::Path| HSTRING::from(p.display().to_string());
    let sonuc: windows::core::Result<()> = (|| unsafe {
        let ln: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let dosya: IPersistFile = windows::core::Interface::cast(&ln)?;
        // ayni yeri gosteriyorsa yeniden yazma
        if dosya.Load(&w(&yol), windows::Win32::System::Com::STGM(0)).is_ok() {
            let mut tampon = [0u16; 520];
            if ln.GetPath(&mut tampon, std::ptr::null_mut(), 0).is_ok() {
                let n = tampon.iter().position(|&c| c == 0).unwrap_or(0);
                if String::from_utf16_lossy(&tampon[..n]).eq_ignore_ascii_case(&exe.display().to_string()) {
                    return Ok(());
                }
            }
        }
        ln.SetPath(&w(&exe))?;
        ln.SetWorkingDirectory(&w(&klasor))?;
        ln.SetIconLocation(&w(&exe), 0)?;
        ln.SetDescription(&HSTRING::from("Nimbo"))?;
        dosya.Save(&w(&yol), true)
    })();
    if let Err(e) = sonuc {
        settings::gunluk(&format!("kisayol yazilamadi: {e}"));
    }
}

/// Masaustu kisayolunu yazar ya da siler.
pub fn masaustu_kisayolu(ac: bool) {
    kisayol_yaz(ac, true);
}

/// Windows'un "Yuklu uygulamalar" listesindeki Nimbo kaydini ve Baslat kisayolunu yazar (ac) ya da siler. Yonetici izni gerekmez.
pub fn liste_kaydi(ac: bool) {
    kisayol_yaz(ac, false);
    unsafe {
        if !ac {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(LISTE));
            return;
        }
        let exe = exe_yolu();
        let klasor = exe.parent().map(|p| p.display().to_string()).unwrap_or_default();
        let mut k = HKEY::default();
        let izin: REG_SAM_FLAGS = KEY_SET_VALUE;
        let r = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(LISTE),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            izin,
            None,
            &mut k,
            None,
        );
        if r.is_err() {
            settings::gunluk("uygulama listesi kaydi yazilamadi");
            return;
        }
        yaz_s(k, "DisplayName", if cfg!(feature = "deneme") { "Nimbo (deneme)" } else { "Nimbo" });
        yaz_s(k, "DisplayVersion", env!("CARGO_PKG_VERSION"));
        yaz_s(k, "DisplayIcon", &exe.display().to_string());
        yaz_s(k, "InstallLocation", &klasor);
        yaz_s(k, "URLInfoAbout", "https://github.com/kberkants/nimbo");
        yaz_s(k, "UninstallString", &format!("\"{}\" --uninstall", exe.display()));
        yaz_d(k, "NoModify", 1);
        yaz_d(k, "NoRepair", 1);
        let _ = RegCloseKey(k);
    }
}

/// PowerShell tek tirnakli metin icin kacis: ASCII ve tipografik tirnaklar (‘ ’ ‚ ‛) ikiye katlanir.
pub fn ps_kac(s: &str) -> String {
    let mut c = String::with_capacity(s.len());
    for ch in s.chars() {
        c.push(ch);
        if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            c.push(ch);
        }
    }
    c
}

fn ps_tirnak(s: &str) -> String {
    format!("'{}'", ps_kac(s))
}

/// Soru sorar, onaylanirsa kayitlari temizler ve silme betigini baslatir. Dogru donerse program kapanmalidir.
pub fn sor_ve_baslat() -> bool {
    let Some(ayarlari_sil) = crate::setup::kaldir_sor() else { return false };
    baslat(ayarlari_sil)
}

fn windows_klasoru() -> std::path::PathBuf {
    let mut win = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(Some(&mut win)) } as usize;
    if n == 0 || n >= win.len() {
        std::path::PathBuf::from("C:\\Windows")
    } else {
        std::path::PathBuf::from(String::from_utf16_lossy(&win[..n]))
    }
}

fn baslat(ayarlari_sil: bool) -> bool {
    let exe = exe_yolu();
    let Some(klasor) = exe.parent() else { return false };
    let ps_yolu = windows_klasoru().join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let betik = format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$exe = {exe}
$dir = {dir}
Wait-Process -Id {pid} -Timeout 20
$calisan = Get-Process nimbo | Where-Object {{ $_.Path -eq $exe }}
foreach ($p in $calisan) {{ $null = $p.CloseMainWindow() }}
if ($calisan) {{ Start-Sleep -Milliseconds 600 }}
Get-Process nimbo | Where-Object {{ $_.Path -eq $exe }} | Stop-Process -Force
if (Get-ScheduledTask -TaskName 'Nimbo Temperature') {{
    # yonetici yetkisiyle diskteki bir dosyayi degil, sabit komutu calistir
    # tek tirnak: $false ve $env:ProgramFiles burada degil, yonetici penceresinde acilsin
    $c = 'Stop-ScheduledTask -TaskName ''Nimbo Temperature'' -EA SilentlyContinue; Unregister-ScheduledTask -TaskName ''Nimbo Temperature'' -Confirm:$false -EA SilentlyContinue; Get-Process nimbo-temperature -EA SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500; $pf = Join-Path $env:ProgramFiles ''Nimbo''; foreach ($f in ''nimbo.exe'',''nimbo-temperature.exe'',''nimbo-sicaklik.exe'',''setup-temperature.ps1'',''LICENSE.txt'',''THIRD_PARTY_NOTICES.txt'',''LICENSE-PawnIO-module.txt'',''INTEL-TEST.txt'',''temperature.txt'',''temperature.txt.yeni'',''temperature.log'') {{ Remove-Item -LiteralPath (Join-Path $pf $f) -Force -EA SilentlyContinue }}; try {{ [IO.Directory]::Delete($pf) }} catch {{ }}'
    $e = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))
    Start-Process {ps} -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-EncodedCommand',$e
}}
Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) '{lnk}') -Force
Start-Sleep -Milliseconds 800
foreach ($f in 'nimbo.exe','nimbo-temperature.exe','nimbo-sicaklik.exe','setup-temperature.ps1','LICENSE.txt','THIRD_PARTY_NOTICES.txt','LICENSE-PawnIO-module.txt','INTEL-TEST.txt') {{
    Remove-Item -LiteralPath (Join-Path $dir $f) -Force
}}
if ({sil}) {{
    # klasorun tamamini degil, sadece Nimbo'nun kendi dosyalarini sil; baska bir sey varsa klasor kalir
    foreach ($d in 'data','veri') {{
        $p = Join-Path $dir $d
        foreach ($f in 'settings.json','settings.json.yeni','settings.json.bozuk','settings.json.bak','notes.json','notes.json.yeni','notes.json.bak','clipboard.json','clipboard.json.yeni','clipboard.json.bak','shelf.json','shelf.json.yeni','shelf.json.bak','nimbo.log','temperature.txt','temperature.log','hid-devices.json','nimbo-destek.txt','ogrenen-cihazlar.json.bak','deneme') {{
            Remove-Item -LiteralPath (Join-Path $p $f) -Force
        }}
        foreach ($s in 'clipboard-images','update') {{
            Remove-Item -LiteralPath (Join-Path $p $s) -Recurse -Force
        }}
        try {{ [IO.Directory]::Delete($p) }} catch {{ }}
    }}
}}
try {{ [IO.Directory]::Delete($dir) }} catch {{ }}
Remove-Item -LiteralPath $PSCommandPath -Force
"#,
        exe = ps_tirnak(&exe.display().to_string()),
        dir = ps_tirnak(&klasor.display().to_string()),
        pid = std::process::id(),
        ps = ps_tirnak(&ps_yolu.display().to_string()),
        lnk = if cfg!(feature = "deneme") { "Nimbo (deneme).lnk" } else { "Nimbo.lnk" },
        sil = if ayarlari_sil { "$true" } else { "$false" },
    );
    let rastgele = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let yol = std::env::temp_dir().join(format!("nimbo-kaldir-{}-{rastgele:x}.ps1", std::process::id()));
    // BOM: Windows PowerShell 5 Turkce karakterli yollari UTF-8 olarak okusun; create_new: var olan dosyanin ustune yazma
    let yazildi = std::fs::OpenOptions::new().write(true).create_new(true).open(&yol).and_then(|mut d| {
        use std::io::Write;
        d.write_all(format!("\u{feff}{betik}").as_bytes())
    });
    if yazildi.is_err() {
        settings::gunluk("kaldirma betigi yazilamadi");
        return false;
    }
    let r = std::process::Command::new(&ps_yolu)
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(&yol)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if r.is_err() {
        let _ = std::fs::remove_file(&yol);
        settings::gunluk("kaldirma betigi baslatilamadi");
        return false;
    }
    // sadece bizim dosyalar; klasorun tamamina dokunulmaz
    settings::baslangic_ayarla(false);
    liste_kaydi(false);
    masaustu_kisayolu(false);
    settings::gunluk("kaldirma baslatildi");
    true
}
