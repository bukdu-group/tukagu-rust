use std::{path::PathBuf, time::Duration};
use tukagu::{Client, Config, Eula, Settings};

fn config(dir: &std::path::Path) -> Config {
    Config {
        app_id: format!(
            "com.example.sdk-test.{}",
            dir.file_name().unwrap().to_string_lossy()
        ),
        app_version: "1.2.0".into(),
        legacy_data_dir: Some(dir.to_owned()),
        settings: Settings::v2("https://example.invalid", "tenant-a"),
    }
}

// Own only the unique test namespace we created. The actual SDK chooses its OS path.
struct TestCache(PathBuf);

impl TestCache {
    fn create(cfg: &Config) -> Self {
        use sha2::{Digest, Sha256};
        let tenant = cfg.settings.public_tenant_id.as_deref().unwrap_or("");
        let scope = format!("{}\x1f{tenant}\x1f{}", cfg.settings.api_base, cfg.app_id);
        let base = dirs::data_local_dir().unwrap().join("tukagu");
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join(format!("{:x}", Sha256::digest(scope.as_bytes())));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestCache {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn open(config: Config) -> tukagu::Result<Client> {
    Client::open(config, &"A".repeat(2603), &format!("B{}", "A".repeat(2602)))
}

// Sign the actual test executable with an ephemeral test-only seed.
fn signed_client(config: Config, cache: &TestCache) -> Client {
    use aws_lc_rs::signature::{KeyPair, PqdsaKeyPair, ML_DSA_65_SIGNING};
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
    use sha2::{Digest, Sha256};
    let key = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &[7; 32]).unwrap();
    let public = B64.encode(key.public_key().as_ref());
    let hash = format!(
        "{:x}",
        Sha256::digest(std::fs::read(std::env::current_exe().unwrap()).unwrap())
    );
    let platform = std::env::consts::OS;
    let message = serde_json::to_vec(&(
        "tukagu.host.v2",
        "ML-DSA-65",
        "tenant-a",
        &config.app_id,
        &config.app_version,
        platform,
        &hash,
    ))
    .unwrap();
    let mut sig = vec![0; ML_DSA_65_SIGNING.signature_len()];
    key.sign(&message, &mut sig).unwrap();
    let doc = serde_json::json!({"schema_version":2,"algorithm":"ML-DSA-65","tenant":"tenant-a","app_id":config.app_id,"version":config.app_version,
        "platform":platform,"sha256":hash,"public_key":public,"signature":B64.encode(sig)});
    std::fs::write(cache.0.join(format!("host-{hash}.json")), doc.to_string()).unwrap();
    Client::open(config, &public, &"A".repeat(2603)).unwrap()
}

#[test]
fn empty_install_denies_access_and_signals_state_changes() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path());
    let cache = TestCache::create(&cfg);
    let client = signed_client(cfg, &cache);
    assert!(!client.cached().unwrap().is_licensed);
    assert!(client.eula_status().is_err());
    let listener = client.clone();
    let event = std::thread::spawn(move || {
        listener
            .wait_for_change(Duration::from_secs(3))
            .unwrap()
            .unwrap()
    });
    let state = client.load().unwrap();
    assert!(!state.is_licensed);
    assert_eq!(state.protocol, "v2");
    assert_eq!(state.public_tenant_id.as_deref(), Some("tenant-a"));
    assert!(!event.join().unwrap().is_licensed);
    assert!(client
        .wait_for_change(Duration::from_millis(10))
        .unwrap()
        .is_none());
    client.resume().unwrap();
    assert!(client.require_license().is_err());
    assert!(client.require_feature("export").is_err());
    assert!(client.heartbeat().is_err());
}

#[test]
fn acceptance_tracks_the_actual_terms() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path());
    let _cache = TestCache::create(&cfg);
    cfg.settings.eula = Some(Eula {
        app_name: "Editor".into(),
        company_name: "Example".into(),
        version: "1".into(),
        text: "Terms for Editor".into(),
        change_summary: String::new(),
    });
    {
        let client = open(cfg.clone()).unwrap();
        assert!(!client.eula_status().unwrap().accepted);
        assert!(client.eula_accept().unwrap().accepted);
    }
    assert!(open(cfg.clone()).unwrap().eula_status().unwrap().accepted);
    cfg.settings
        .eula
        .as_mut()
        .unwrap()
        .text
        .push_str(" (revised)");
    assert!(!open(cfg.clone()).unwrap().eula_status().unwrap().accepted);
    cfg.settings.eula.as_mut().unwrap().text = tukagu::EULA_TEMPLATE.into();
    assert!(open(cfg).is_err());
}

#[test]
fn invalid_settings_fail_at_creation() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path());
    cfg.settings.public_tenant_id = None;
    assert!(open(cfg).is_err());
    let mut cfg = config(dir.path());
    cfg.legacy_data_dir = Some("relative".into());
    assert!(open(cfg).is_err());
}

#[test]
fn login_passes_only_the_browser_url_to_the_host() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut cfg = config(dir.path());
    cfg.settings.api_base = format!("http://{}", listener.local_addr().unwrap());
    let mut legacy = cfg.clone();
    legacy.settings.protocol = Some(tukagu::Protocol::V1);
    assert!(open(legacy).is_err());
    let app_id = cfg.app_id.clone();
    let url = format!(
        "{}/api/v2/tenants/tenant-a/local/login?session=demo",
        cfg.settings.api_base
    );
    let expected = url.clone();
    let cache = TestCache::create(&cfg);
    let client = signed_client(cfg, &cache);
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut buffer = [0; 4096];
        let bytes = stream.read(&mut buffer).unwrap();
        assert!(buffer[..bytes].starts_with(b"POST /api/v2/tenants/tenant-a/local/start_sso "));
        let body=serde_json::json!({"schema_version":2,"public_tenant_id":"tenant-a","app_id":app_id,"expires_at":2000000000,"poll_after_seconds":1,"login_url":url,"activation_id":"id","polling_token":"test-only"}).to_string();
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
    });
    let mut opened = None;
    let result = client.start_login(|url| {
        opened = Some(url.to_owned());
        false
    });
    assert_eq!(opened.as_deref(), Some(expected.as_str()));
    assert!(result.is_err());
    server.join().unwrap();
}
