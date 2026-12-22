use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=TUKAGU_CACHE");
    println!("cargo:rerun-if-changed=build.rs");
    // Cargo runs this script in the adapter crate, including for Tauri.
    // Vendored adapters live in <project>/.tukagu/rust. Registry builds need
    // the host's path because Cargo does not expose the consuming crate here.
    println!("cargo:rerun-if-env-changed=TUKAGU_PROJECT");
    let crate_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let project = if crate_dir.ends_with(".tukagu/rust") {
        crate_dir.parent().unwrap().parent().unwrap().to_path_buf()
    } else {
        env::var_os("TUKAGU_PROJECT")
            .map(PathBuf::from)
            .unwrap_or(crate_dir)
    };
    // SDK examples embed the public files from the same app as the core pin.
    println!("cargo:rustc-env=TUKAGU_PROJECT={}", project.display());
    let pin = project.join("tukagu.json");
    assert!(
        pin.is_file(),
        "Missing {}. Run tukagu setup or set TUKAGU_PROJECT to the absolute app root.",
        pin.display()
    );
    println!("cargo:rerun-if-changed={}", pin.display());

    let status = Command::new("tukagu")
        .arg("setup")
        .arg(project)
        .args([
            "--core-only",
            "--offline",
            "--abi",
            "3",
            "--target",
            &target,
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("Install tukagu-cli and run tukagu setup --core-only in the app root");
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
