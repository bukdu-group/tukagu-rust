mod sdk;
use anyhow::{ensure, Context, Result};
use aws_lc_rs::signature::{KeyPair, PqdsaKeyPair, ML_DSA_65_SIGNING};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use clap::{Parser, Subcommand};
use rand::RngCore;
use reqwest::{blocking::Client, redirect::Policy, Url};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Fetch, verify and unpack the static SDK. Prints its absolute directory.
    Sdk(sdk::Options),
    /// Create an ML-DSA-65 key pair. Keep the secret outside the repository.
    Keygen {
        /// Generate an issuer root instead of an application signing key.
        #[arg(long)]
        root: bool,
        #[arg(long)]
        secret: PathBuf,
        #[arg(long)]
        public: PathBuf,
    },
    /// Sign the final executable locally, after all platform signing.
    Sign {
        #[arg(long)]
        executable: PathBuf,
        #[arg(long, env = "TUKAGU_HOST_KEY")]
        secret: PathBuf,
        /// Public key file embedded in this host
        #[arg(long)]
        public: PathBuf,
        #[arg(long)]
        tenant: String,
        #[arg(long)]
        app: String,
        #[arg(long)]
        version: String,
        #[arg(long, value_parser=["macos", "windows"], default_value=std::env::consts::OS)]
        platform: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Publish only a detached manifest, using TUKAGU_APP_MANAGE_TOKEN.
    Publish {
        #[arg(long)]
        origin: Url,
        #[arg(long)]
        manifest: PathBuf,
    },
}

fn keygen(secret: &Path, public: &Path, root: bool) -> Result<()> {
    let mut seed = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut seed);
    let key = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &seed)
        .map_err(|_| anyhow::anyhow!("ML-DSA key generation failed"))?;
    let role = if root { "root" } else { "host" };
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    ensure!(
        public != secret && !public.try_exists()?,
        "Choose a new public key path"
    );
    let mut file = options.open(secret)?;
    writeln!(file, "ml-dsa-65:{role}:{}", B64.encode(seed))?;
    writeln!(
        fs::File::create_new(public)?,
        "{}",
        B64.encode(key.public_key().as_ref())
    )?;
    Ok(())
}

fn manifest(
    exe: &Path,
    secret: &Path,
    tenant: &str,
    app: &str,
    version: &str,
    platform: &str,
) -> Result<Value> {
    ensure!(
        [tenant, app, version]
            .iter()
            .all(|s| !s.is_empty() && *s == s.trim() && *s != "." && *s != ".."),
        "Missing or invalid application identity"
    );
    let raw = fs::read_to_string(secret)?;
    let bytes = B64.decode(
        raw.trim()
            .strip_prefix("ml-dsa-65:host:")
            .context("Expected ML-DSA-65 host secret")?,
    )?;
    let key = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &bytes)
        .map_err(|_| anyhow::anyhow!("Invalid ML-DSA-65 host seed"))?;
    let mut hasher = Sha256::new();
    io::copy(&mut fs::File::open(exe)?, &mut hasher)?;
    let hash = format!("{:x}", hasher.finalize());
    let message = serde_json::to_vec(&(
        "tukagu.host.v2",
        "ML-DSA-65",
        tenant,
        app,
        version,
        platform,
        &hash,
    ))?;
    let mut signature = vec![0; ML_DSA_65_SIGNING.signature_len()];
    let n = key
        .sign(&message, &mut signature)
        .map_err(|_| anyhow::anyhow!("Signing failed"))?;
    Ok(
        json!({"schema_version":2,"algorithm":"ML-DSA-65","tenant":tenant,"app_id":app,"version":version,"platform":platform,"sha256":hash,
        "public_key":B64.encode(key.public_key().as_ref()),"signature":B64.encode(&signature[..n])}),
    )
}

fn publish(mut origin: Url, manifest: &Path) -> Result<()> {
    ensure!(
        (origin.scheme() == "https"
            || (origin.scheme() == "http"
                && matches!(origin.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
            && origin.username().is_empty()
            && origin.password().is_none()
            && origin.path() == "/"
            && origin.fragment().is_none()
            && origin.query().is_none(),
        "Provide a trusted HTTPS origin"
    );
    let doc: Value = serde_json::from_slice(&fs::read(manifest)?)?;
    origin.path_segments_mut().unwrap().extend([
        "api",
        "v2",
        "tenants",
        doc["tenant"].as_str().context("Missing tenant")?,
        "apps",
        doc["app_id"].as_str().context("Missing app_id")?,
        "host-manifests",
    ]);
    let token = std::env::var("TUKAGU_APP_MANAGE_TOKEN")?;
    let response = Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(Policy::none())
        .build()?
        .post(origin)
        .bearer_auth(token)
        .json(&doc)
        .send()?;
    ensure!(
        response.status().is_success(),
        "Manifest publication failed ({})",
        response.status()
    );
    ensure!(
        response.json::<Value>()? == doc,
        "Server returned a different manifest"
    );
    Ok(())
}

fn main() -> Result<()> {
    match Args::parse().command {
        Action::Sdk(options) => println!("{}", sdk::install(options)?.display()),
        Action::Keygen {
            secret,
            public,
            root,
        } => keygen(&secret, &public, root)?,
        Action::Sign {
            executable,
            secret,
            public,
            tenant,
            app,
            version,
            platform,
            output,
        } => {
            let value = manifest(&executable, &secret, &tenant, &app, &version, &platform)?;
            ensure!(
                value["public_key"] == fs::read_to_string(public)?.trim(),
                "Signing key differs from host public key"
            );
            serde_json::to_writer(fs::File::create_new(output)?, &value)?;
        }
        Action::Publish { origin, manifest } => publish(origin, &manifest)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signer_preserves_the_executable_and_produces_a_pinned_signature() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("app");
        let secret = dir.path().join("secret");
        let public = dir.path().join("public");
        keygen(&secret, &public, false).unwrap();
        assert!(keygen(&secret, &public, false).is_err());
        fs::write(&exe, b"signed executable").unwrap();
        let doc = manifest(&exe, &secret, "tenant", "app", "1.0.0", "macos").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"signed executable");
        let hash = format!("{:x}", Sha256::digest(b"signed executable"));
        assert_eq!(doc["sha256"], hash);
        let key = B64
            .decode(fs::read_to_string(public).unwrap().trim())
            .unwrap();
        let key =
            aws_lc_rs::signature::UnparsedPublicKey::new(&aws_lc_rs::signature::ML_DSA_65, key);
        let signature = B64.decode(doc["signature"].as_str().unwrap()).unwrap();
        let root = dir.path().join("root");
        keygen(&root, &dir.path().join("root.pub"), true).unwrap();
        assert!(manifest(&exe, &root, "tenant", "app", "1.0.0", "macos").is_err());
        let msg = serde_json::to_vec(&(
            "tukagu.host.v2",
            "ML-DSA-65",
            "tenant",
            "app",
            "1.0.0",
            "macos",
            hash,
        ))
        .unwrap();
        key.verify(&msg, &signature).unwrap();
        assert!(key.verify(b"changed", &signature).is_err());
    }

    #[test]
    fn publish_rejects_plaintext_or_credentialed_origins_before_reading_secrets() {
        for url in [
            "http://example.test",
            "http://localhost.example",
            "https://me@example.test",
            "https://example.test/path",
        ] {
            assert!(publish(Url::parse(url).unwrap(), Path::new("unused"))
                .unwrap_err()
                .to_string()
                .contains("HTTPS"));
        }
    }
}
