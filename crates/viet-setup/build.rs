use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn forward_slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn main() {
    println!("cargo:rerun-if-changed=viet-setup.rc");
    println!("cargo:rerun-if-changed=viet-setup.manifest");
    println!("cargo:rerun-if-changed=../../assets/logo.ico");
    println!("cargo:rerun-if-changed=../../target/release/viet_tsf.dll");
    println!("cargo:rerun-if-changed=../../target/release/viet-tray.exe");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let is_release = profile == "release";

    // Embed icon + UAC manifest only on the final `viet-setup` binary, never on `cargo test` runners.
    let res_obj = out_dir.join("viet_setup_res.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    let status = Command::new(&windres)
        .args(["viet-setup.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    match status {
        Ok(st) if st.success() => {
            println!("cargo:rustc-link-arg-bin=viet-setup={}", res_obj.display());
        }
        Ok(st) => {
            if is_release {
                panic!("windres failed with exit status {st}");
            }
            println!("cargo:warning=windres exited with {st}, building debug without resources");
        }
        Err(e) => {
            if is_release {
                panic!("windres failed to execute: {e}");
            }
            println!("cargo:warning=windres not available ({e}), building debug without resources");
        }
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let dll_path = repo_root.join("target/release/viet_tsf.dll");
    let tray_path = repo_root.join("target/release/viet-tray.exe");
    let ico_path = repo_root.join("assets/logo.ico");

    let has_dll = dll_path.is_file();
    let has_tray = tray_path.is_file();
    let has_ico = ico_path.is_file();

    if is_release && (!has_dll || !has_tray || !has_ico) {
        panic!(
            "Missing release artifacts ({}, {}, {}). Run: cargo build --release -p viet-tsf -p viet-tray",
            dll_path.display(),
            tray_path.display(),
            ico_path.display()
        );
    }

    let payloads_rs = out_dir.join("payloads.rs");
    let code = if has_dll && has_tray && has_ico {
        format!(
            "pub const PAYLOADS_READY: bool = true;\n\
             pub const VIET_TSF_DLL: &[u8] = include_bytes!({:?});\n\
             pub const VIET_TRAY_EXE: &[u8] = include_bytes!({:?});\n\
             pub const LOGO_ICO: &[u8] = include_bytes!({:?});\n",
            forward_slash(&dll_path),
            forward_slash(&tray_path),
            forward_slash(&ico_path)
        )
    } else if has_ico {
        format!(
            "pub const PAYLOADS_READY: bool = false;\n\
             pub const VIET_TSF_DLL: &[u8] = &[];\n\
             pub const VIET_TRAY_EXE: &[u8] = &[];\n\
             pub const LOGO_ICO: &[u8] = include_bytes!({:?});\n",
            forward_slash(&ico_path)
        )
    } else {
        "pub const PAYLOADS_READY: bool = false;\n\
         pub const VIET_TSF_DLL: &[u8] = &[];\n\
         pub const VIET_TRAY_EXE: &[u8] = &[];\n\
         pub const LOGO_ICO: &[u8] = &[];\n"
            .to_string()
    };

    fs::write(&payloads_rs, code).expect("write OUT_DIR/payloads.rs");
}
