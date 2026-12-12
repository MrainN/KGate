use std::fs;
use std::path::Path;

fn main() {
    // Generate embedded license table from ../../motor/licenses (sorted by filename).
    let licenses_dir = Path::new("../../motor/licenses");
    println!("cargo:rerun-if-changed=../../motor/licenses");
    println!("cargo:rerun-if-changed=../../katalog.json");
    println!("cargo:rerun-if-changed=../../motor/goodbyedpi.exe");
    println!("cargo:rerun-if-changed=../../motor/WinDivert.dll");
    println!("cargo:rerun-if-changed=../../motor/WinDivert64.sys");

    let mut entries: Vec<String> = fs::read_dir(licenses_dir)
        .expect("motor/licenses directory must exist")
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    entries.sort();

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest = Path::new(&out_dir).join("lisanslar_gomulu.rs");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let abs_licenses = Path::new(&manifest_dir).join("../../motor/licenses");

    let mut code = String::from("pub const GOMULU_LISANSLAR: &[(&str, &str)] = &[\n");
    for name in &entries {
        let full = abs_licenses.join(name);
        let full_str = full.to_str().expect("UTF-8 path").replace('\\', "/");
        code.push_str(&format!(
            "    ({name:?}, include_str!({full_str:?})),\n"
        ));
    }
    code.push_str("];\n");
    fs::write(&dest, code).expect("failed to write lisanslar_gomulu.rs");

    // DLL arama sırasını sıkılaştır: bağımlı DLL'ler yalnız System32'den yüklensin.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");

    tauri_build::build();
}
