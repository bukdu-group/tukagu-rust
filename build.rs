use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=TUKAGU_CACHE");
    println!("cargo:rerun-if-changed=build.rs");
    // No network or signing secrets during cargo build. Verify before linking,
    // and always use a fresh extraction from the signed archive.
    let status = Command::new("tukagu")
        .args([
            "setup",
            "--core-only",
            "--offline",
            "--version",
            env!("CARGO_PKG_VERSION"),
            "--target",
            &target,
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("Install the matching tukagu-cli and run tukagu setup --core-only");
    assert!(
        status.success(),
        "Tukagu SDK verification failed. Run tukagu setup --core-only --target {target}"
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=tukagu_core");
    match target.as_str() {
        "aarch64-apple-darwin" | "x86_64-apple-darwin" => {
            for lib in ["framework=Security", "framework=CoreFoundation", "iconv"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        "x86_64-pc-windows-msvc" => {
            for lib in [
                "advapi32",
                "bcrypt",
                "crypt32",
                "dbghelp",
                "iphlpapi",
                "kernel32",
                "ncrypt",
                "ntdll",
                "ole32",
                "oleaut32",
                "secur32",
                "shell32",
                "user32",
                "userenv",
                "ws2_32",
                "windowsapp",
            ] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        _ => panic!("Unsupported Tukagu target {target}"),
    }
}
