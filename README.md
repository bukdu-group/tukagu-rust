# Tukagu for Rust

Add license activation, offline validation and paid features to a macOS or
Windows desktop app. The `tukagu` crate statically links the native Tukagu library and
provides a blocking Rust API. For Tauri 2 apps, use the
[Tukagu plugin](https://github.com/bukdu-group/tukagu-tauri).

For a coding agent, give it the [Rust instructions](AGENTS.md) or the
[C/C++ instructions](cpp/AGENTS.md) together with a prompt like this one.

> Integrate Tukagu following the linked guide. Use my existing product settings,
> protect export with the export flag, add the verified static SDK to CI, wire
> final executable signing into the release workflow and test denial and offline startup.

## Quick start

1. Follow the [shared CLI instructions](https://github.com/bukdu-group/tukagu-cli#readme) to install `tukagu-cli`,
   verify the static archive with `tukagu sdk` and provision the developer key.
2. Run `cargo add tukagu@=0.4.0` in the app crate. Put the host and trusted issuer root public keys alongside
   the following source. Use the registered tenant, product and real version.
3. Call the blocking methods on a worker. Sign and register each executable
   before its first licensing operation.

```rust
use tukagu::{Client, Config, LicenseState, Settings};

fn start() -> tukagu::Result<(Client, LicenseState)> {
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://example.invalid", "your-public-tenant"),
    };
    let client = Client::open(config, include_str!("tukagu-host.pub"), include_str!("tukagu-root.pub"))?;
    let state = client.load()?;
    Ok((client, state))
}
```

If `state.is_licensed` is false, call `client.control()?` to choose browser sign-in
or key activation. Before paid work, call `client.require_license()?` or
`client.require_feature("export")?` for a specific entitlement.

[Runnable example](examples/status.rs) · [Client API](src/lib.rs) ·
[EULA template](templates/eula.txt) · [Agent integration guide](AGENTS.md)
