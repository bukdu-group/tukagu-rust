use tukagu::{Client, Config, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var_os("TUKAGU_CORE")
        .ok_or("Set TUKAGU_CORE to the absolute path of your trusted SDK binary.")?;
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://example.invalid", "example-tenant"),
    };
    // SAFETY: this developer-only demo expects a trusted path from the person running it.
    let client = unsafe { Client::open(path, config) }?;
    let state = client.load()?;
    println!(
        "Protocol {}. Licensed = {}",
        state.protocol, state.is_licensed
    );
    Ok(())
}
