use anyhow::{anyhow, ensure, Context, Result};
use reqwest::blocking::Client;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLIC_KEY: &[u8] = include_bytes!("../tukagu-release.asc");
const MAX_ZIP: u64 = 256 * 1024 * 1024;

#[derive(clap::Args)]
pub struct Options {
    /// Require a specific SDK version, as selected by the binding
    #[arg(long)]
    version: Option<String>,
    /// Rust target triple or universal-apple-darwin
    #[arg(long)]
    target: Option<String>,
    /// Require previously downloaded signed assets
    #[arg(long)]
    offline: bool,
    /// Override the directory for signed downloads
    #[arg(long, env = "TUKAGU_CACHE")]
    cache: Option<PathBuf>,
    /// Extract verified files into a build-specific directory
    #[arg(long)]
    out: Option<PathBuf>,
}

fn target(input: Option<&str>) -> Result<(&'static str, &'static str)> {
    match input.unwrap_or(std::env::consts::OS) {
        "macos" | "aarch64-apple-darwin" | "x86_64-apple-darwin" | "universal-apple-darwin" => {
            Ok(("universal-apple-darwin", "libtukagu_core.a"))
        }
        "windows" | "x86_64-pc-windows-msvc" => Ok(("x86_64-pc-windows-msvc", "tukagu_core.lib")),
        _ => Err(anyhow!("Unsupported Tukagu target")),
    }
}

fn signed_hash(dir: &Path, file: &str) -> Result<String> {
    // Use only the embedded release key, even if other keys are trusted locally.
    // Verify a private snapshot so a cache change cannot race parsing.
    let work = tempfile::tempdir()?;
    let root = work.path();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    }
    fs::write(root.join("release.asc"), PUBLIC_KEY)?;
    for name in ["SHA256SUMS", "SHA256SUMS.asc"] {
        let mut data = Vec::new();
        fs::File::open(dir.join(name))?
            .take(65537)
            .read_to_end(&mut data)?;
        ensure!(data.len() <= 65536, "Oversized release metadata");
        fs::write(root.join(name), data)?;
    }
    ensure!(
        Command::new("gpg")
            .current_dir(root)
            .args([
                "--no-options",
                "--batch",
                "--homedir",
                ".",
                "--output",
                "release.gpg",
                "--dearmor",
                "release.asc"
            ])
            .status()
            .context("Install GnuPG with gpg and gpgv")?
            .success(),
        "Corrupt SDK trust anchor"
    );
    ensure!(
        Command::new("gpgv")
            .current_dir(root)
            .args(["--homedir", ".", "--keyring"])
            .arg("./release.gpg")
            .args(["SHA256SUMS.asc", "SHA256SUMS"])
            .status()?
            .success(),
        "Invalid Tukagu release signature"
    );
    let sums = fs::read_to_string(root.join("SHA256SUMS"))?;
    let mut matches = sums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, name)| *name == file);
    let (digest, _) = matches
        .next()
        .context("Missing SDK checksum for pinned target and version")?;
    ensure!(
        matches.next().is_none()
            && digest.len() == 64
            && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "Ambiguous or malformed SDK checksum"
    );
    Ok(digest.to_owned())
}

fn extract(dir: &Path, out: &Path, stem: &str, library: &str) -> Result<()> {
    let name = format!("{stem}.zip");
    let expected = signed_hash(dir, &name)?;
    let mut bytes = Vec::new();
    fs::File::open(dir.join(name))?
        .take(MAX_ZIP + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_ZIP && format!("{:x}", Sha256::digest(&bytes)) == expected,
        "Incorrect Tukagu SDK checksum"
    );
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    fs::create_dir_all(out)?;
    // Extract only known regular files. Never trust paths or links in a ZIP.
    for file in ["ABI.md", "tukagu.h", library] {
        let mut input = archive.by_name(&format!("{stem}/{file}"))?;
        ensure!(
            input.is_file() && input.size() <= MAX_ZIP,
            "Unexpected SDK entry"
        );
        let mut tmp = tempfile::NamedTempFile::new_in(out)?;
        io::copy(&mut input, &mut tmp)?;
        tmp.persist(out.join(file))?;
    }
    Ok(())
}

pub fn install(options: Options) -> Result<PathBuf> {
    ensure!(
        options.version.as_deref().unwrap_or(VERSION) == VERSION,
        "Install tukagu-cli matching the SDK version"
    );
    let (triple, library) = target(options.target.as_deref())?;
    let stem = format!("tukagu-core-{VERSION}-{triple}");
    let dir = options
        .cache
        .or_else(|| dirs::cache_dir().map(|p| p.join("tukagu")))
        .context("Set TUKAGU_CACHE")?
        .join(&stem);
    let out = options.out.unwrap_or_else(|| dir.join("sdk"));
    if !options.offline {
        fs::create_dir_all(&dir)?;
        let client = Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(180))
            .build()?;
        let stage = tempfile::tempdir_in(&dir)?;
        let files = ["SHA256SUMS", "SHA256SUMS.asc", &format!("{stem}.zip")];
        for file in files {
            let url = format!(
                "https://github.com/bukdu-group/tukagu-rust/releases/download/v{VERSION}/{file}"
            );
            let response = client.get(url).send()?.error_for_status()?;
            let limit = if file.ends_with(".zip") {
                MAX_ZIP
            } else {
                65536
            };
            let mut dest = fs::File::create_new(stage.path().join(file))?;
            ensure!(
                io::copy(&mut response.take(limit + 1), &mut dest)? <= limit,
                "Download too large"
            );
        }
        extract(stage.path(), &out, &stem, library)?;
        for file in files {
            fs::rename(stage.path().join(file), dir.join(file))?;
        }
    } else {
        extract(&dir, &out, &stem, library)
            .context("Cannot verify cached SDK. Run tukagu sdk for this target")?;
    }
    Ok(out.canonicalize()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unsigned_or_mismatched_artifacts() {
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("sdk");
        let sdk = "tukagu-core-0.4.0-universal-apple-darwin";
        fs::write(
            root.path().join("SHA256SUMS"),
            format!("{}  {sdk}.zip", "0".repeat(64)),
        )
        .unwrap();
        assert!(extract(root.path(), &out, sdk, "libtukagu_core.a").is_err());
        assert!(!out.exists());
        assert!(target(Some("aarch64-pc-windows-msvc")).is_err());
        assert_eq!(
            target(Some("aarch64-apple-darwin")).unwrap(),
            target(Some("x86_64-apple-darwin")).unwrap()
        );
    }
}
