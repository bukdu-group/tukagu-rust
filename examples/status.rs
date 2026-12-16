use tukagu::{Client, Config, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://example.invalid", "example-tenant"),
    };
    let key =
        option_env!("TUKAGU_HOST_PUBLIC_KEY").ok_or("Set TUKAGU_HOST_PUBLIC_KEY at build time")?;
    let root =
        option_env!("TUKAGU_ROOT_PUBLIC_KEY").ok_or("Set TUKAGU_ROOT_PUBLIC_KEY at build time")?;
    let client = Client::open(config, key, root)?;
    let state = client.load()?;
    println!(
        "Protocol {}. Licensed = {}",
        state.protocol, state.is_licensed
    );
    Ok(())
}
