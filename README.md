# Tukagu for Rust

Add license activation, offline validation and paid features to a macOS or
Windows desktop app. The `tukagu` crate loads the native Tukagu library and
provides a blocking Rust API. For Tauri 2 apps, use the
[Tukagu plugin](https://github.com/bukdu-group/tukagu-tauri).

## Quick start

1. Check [Tukagu Rust releases](https://github.com/bukdu-group/tukagu-rust/releases)
   for a published crate and native library for your target. Run `cargo add tukagu`
   in your app crate and match the library to the resolved crate version.
2. Bundle `libtukagu_core.dylib` (macOS) or `tukagu_core.dll` (Windows).
   Verify the release checksum and signature before loading it.
3. On a worker thread, open one client and load the license. Replace the example
   values with your app ID, app version (positive major), HTTPS origin and public tenant ID.

```rust
use std::path::Path;
use tukagu::{Client, Config, LicenseState, Settings};

/// # Safety
/// The caller must supply the absolute path to the trusted, bundled library.
unsafe fn start(library: &Path) -> tukagu::Result<(Client, LicenseState)> {
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://example.invalid", "your-public-tenant"),
    };
    let client = unsafe { Client::open(library, config) }?;
    let state = client.load()?;
    Ok((client, state))
}
```

If `state.is_licensed` is false, call `client.control()?` to choose browser sign-in
or key activation. Before paid work, call `client.require_license()?` or
`client.require_feature("export")?` for a specific entitlement.

[Runnable example](examples/status.rs) · [Client API](src/lib.rs) ·
[EULA template](templates/eula.txt) · [Agent integration guide](AGENTS.md)
