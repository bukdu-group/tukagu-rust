use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap();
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
    println!(
        "cargo:rerun-if-changed={}",
        project.join("tukagu-dev.json").display()
    );
    println!("cargo:rustc-check-cfg=cfg(tukagu_dev)");
    let pin = project.join("tukagu.json");
    assert!(
        pin.is_file(),
        "Missing {}. Run tukagu setup or set TUKAGU_PROJECT to the absolute app root.",
        pin.display()
    );
    println!("cargo:rerun-if-changed={}", pin.display());

    // Use the exact directory that passed offline verification for this pin.
    let verified = Command::new("tukagu")
        .arg("verify")
        .arg(&project)
        .args(["--abi", "3", "--target", &target, "--format", "json"])
        .output()
        .expect("Install the signed Tukagu CLI on PATH from https://tukagu.com/developers/#cli");
    assert!(
        verified.status.success(),
        "Core verification failed. Update the CLI and run tukagu setup in {}.\n{}",
        project.display(),
        String::from_utf8_lossy(&verified.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&verified.stdout).expect("Expected JSON from tukagu verify");
    assert_eq!(report["verified"], true, "Core has not been verified");
    match report["mode"].as_str() {
        Some("prod") => {}
        Some("dev") => println!("cargo:rustc-cfg=tukagu_dev"),
        _ => panic!("Missing or invalid Tukagu mode"),
    }
    let path = report["core_path"].as_str().expect("Invalid Core path");
    let out = PathBuf::from(path);
    assert!(
        out.is_absolute() && !path.contains(['\n', '\r']) && out.is_dir(),
        "Invalid verified Core directory"
    );
    println!("cargo:rerun-if-changed={}", out.display());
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
