// Derleme adimi: programin simgesini exe'ye ekler.
use std::{env, fs, path::Path};

fn main() {
    let kok = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=icons/nimbo.rc");
    println!("cargo:rerun-if-changed=icons/nimbo.ico");
    simge_gom(&kok);
}

/// Programin simgesini (icons/nimbo.ico) Windows SDK'daki rc.exe ile derleyip exe'ye ekler.
/// rc.exe bulunamazsa sessizce gecer (program simgesiz derlenir).
fn simge_gom(kok: &str) {
    let rc_yol = Path::new(kok).join("icons").join("nimbo.rc");
    let bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut surumler: Vec<_> = match fs::read_dir(bin) {
        Ok(d) => d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("x64").join("rc.exe").exists()).collect(),
        Err(_) => return,
    };
    surumler.sort();
    let Some(son) = surumler.last() else { return };
    let rc = son.join("x64").join("rc.exe");
    let res = Path::new(&env::var("OUT_DIR").unwrap()).join("nimbo.res");
    let tamam = std::process::Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&rc_yol)
        .current_dir(Path::new(kok).join("icons"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if tamam {
        println!("cargo:rustc-link-arg-bin=nimbo={}", res.display());
    }
}
