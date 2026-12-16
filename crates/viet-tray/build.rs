use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=viet-tray.rc");
    println!("cargo:rerun-if-changed=viet-tray.manifest");
    println!("cargo:rerun-if-changed=../../assets/logo.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let res_obj = out_dir.join("viet_tray_res.o");

    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    let status = Command::new(&windres)
        .args(["viet-tray.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    match status {
        Ok(st) if st.success() => {
            println!("cargo:rustc-link-arg-bin=viet-tray={}", res_obj.display());
        }
        Ok(st) => {
            if profile == "release" {
                panic!("windres failed with exit status {st}");
            }
            println!("cargo:warning=windres exited with {st}, building without embedded resources");
        }
        Err(e) => {
            if profile == "release" {
                panic!("windres failed to execute: {e}");
            }
            println!("cargo:warning=windres not available ({e}), building without embedded resources");
        }
    }
}
