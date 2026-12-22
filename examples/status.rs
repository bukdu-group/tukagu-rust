use tukagu::{Client, Config, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://example.invalid", "example-tenant"),
    };
    let client = Client::open(
        config,
        include_str!(concat!(env!("TUKAGU_PROJECT"), "/tukagu-host.pub")),
        include_str!(concat!(env!("TUKAGU_PROJECT"), "/tukagu-root.pub")),
    )?;
    let state = client.load()?;
    println!(
        "Protocol {}. Licensed = {}",
        state.protocol, state.is_licensed
    );
    Ok(())
}
