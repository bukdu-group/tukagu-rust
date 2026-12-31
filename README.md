# Tukagu for Rust

Add license activation, offline validation and paid features to a macOS or
Windows desktop app. The `tukagu` crate statically links the native Tukagu library and
provides a blocking Rust API. For Tauri 2 apps, run `tukagu setup` at the app root to install the Tauri SDK.

After `tukagu setup` and `tukagu verify`, give a coding agent the installed
`.tukagu/AGENTS.md` and a prompt like this one.

> Integrate Tukagu following the linked guide. Use my existing product settings,
> protect export with the export flag, add the verified static SDK to CI, wire
> final executable signing into the release workflow and test denial and offline startup.

## Core and SDK versions

Setup pins Core and the SDK independently in `tukagu.json`. Commit that file,
both public keys, dependency changes and the updated `.gitignore`. Keep
generated files and links under `.tukagu/` local. Run `tukagu setup` on
each build machine before installing frontend dependencies or building.
A configured checkout needs no login. Cargo runs `tukagu verify` offline.
Run `tukagu update` in the project to update the CLI, Core and SDK together.
Outside a project it updates only the CLI. To update one component, use
`tukagu update cli`, `tukagu update core` or `tukagu update sdk`.
To pin an exact version use `tukagu use core X.Y.Z` or `tukagu use sdk X.Y.Z`.
The CLI selects the SDK for your project. Rust, Tauri and C/C++ each have
their own version. Setup downloads signed SDK archives from [Tukagu releases](https://github.com/bukdu-group/tukagu-releases/releases).

With Core 0.7.0 and SDK 0.5.0 or later, `replacement_required` can include
multiple entries in `result.devices`. Show a table with device names, short
IDs and local offline expiration times. `device.offline_until` is in Unix
seconds. Show “Unknown” for `None`. Ask the user which device to deactivate.
On confirmation call `client.confirm_replacement_for_device(token, &device.id)`.
Use `client.confirm_replacement(token)` for a single device or a legacy prompt.

For a Rust adapter outside `.tukagu/rust`, set `TUKAGU_PROJECT` to the
absolute path of the directory containing `tukagu.json` before running Cargo.

## Quick start

1. Follow the [CLI instructions](https://tukagu.com/developers/#cli), then run
   `tukagu setup .` from the application crate. Approve access in the browser if asked.
2. Setup adds the local Rust SDK and writes two public keys in the project root.
   Use the registered tenant, product and real version.
   Embed both public keys at compile time. End users need neither key files
   nor environment variables.
3. Call the blocking methods on a worker. Run `tukagu register <executable>`
   after platform signing and before its first licensing operation.

```rust
use tukagu::{Client, Config, LicenseState, Settings};

fn start() -> tukagu::Result<(Client, LicenseState)> {
    let config = Config {
        app_id: "com.example.editor".into(),
        app_version: "1.0.0".into(),
        legacy_data_dir: None,
        settings: Settings::v2("https://tukagu.com", "your-public-tenant"),
    };
    let client = Client::open(config, include_str!("../tukagu-host.pub"), include_str!("../tukagu-root.pub"))?;
    let state = client.load()?;
    Ok((client, state))
}
```

Core stores license state under the OS data directory in
`<appId>/licensing/<namespace>`. For a custom root, set
`config.settings.license_data_dir = Some(absolute_path)` on a mutable config
before opening the client. The SDK adds the issuer, tenant and app namespace.
`legacy_data_dir` only identifies the previous profile for import.

If `state.is_licensed` is false, call `client.control()?` to choose browser sign-in
or key activation. Before paid work, call `client.require_license()?` or
`client.require_feature("export")?` for a specific entitlement.

The [terminal example](examples/status.rs) uses the project directory resolved
by the SDK build script to find both public files. If you copy the example into
your app’s `src/main.rs`, use the relative paths shown above.

[Client API](src/lib.rs) ·
[EULA template](templates/eula.txt) · [SDK releases](https://github.com/bukdu-group/tukagu-releases/releases)

Use the [default licensing layouts](AGENTS.md#default-licensing-layouts)
to implement the screens in your application. Choose the view using the
activation status, license code and structured error fields.

## Test licensing locally

Run `tukagu dev on` to set `"mode": "dev"` in `tukagu.json` and rebuild to link
the offline simulator. Run `tukagu dev off` to set `"mode": "prod"`. A missing
mode selects Production Core. These choices apply to both debug and optimized
builds. Projects upgrading from the old `enabled` flag must run `tukagu dev on`
once to select Dev Core.

Runtime scenarios live in `tukagu-dev.json` beside `tukagu.json`. An absent
file uses the initial settings. Scenario changes need no rebuild. Your team
decides whether to commit this file. Never put credentials in it.

```sh
tukagu dev on
tukagu dev reset
tukagu verify --verbose
```

Launch the rebuilt app. For first run, accept the test agreement if present,
then enter `tester@example.test` and one of these Dev Core keys.
Activation keys are case-insensitive. Try `tukagu-test-success` and
`TuKaGu-TeSt-LiMiT` to check lowercase and mixed-case input.

| Test activation key | Expected result |
| --- | --- |
| `TUKAGU-TEST-SUCCESS` | Activate and allow licensed work |
| `TUKAGU-TEST-EXPIRED` | Expire the license and deny access |
| `TUKAGU-TEST-REVOKED` | Revoke the license and deny access |
| `TUKAGU-TEST-LIMIT` | Select Test laptop to see the retry time for its remaining hour of offline access. Then select Test desktop to transfer immediately |
| `TUKAGU-TEST-OCCUPIED` | Show a slot occupied by an offline device, with a retry time one hour from now |
| `TUKAGU-TEST-ERROR` | Simulate a network error without changing the license |

Use any other dummy value to test an invalid key. Never enter a real key.

Use `tukagu dev set` with one or more options. It validates the whole command and
writes `tukagu-dev.json` once. Omitted settings and the build mode stay unchanged.
Use `--project DIR` to target a different checkout.

```sh
tukagu dev set --eula accepted --license unlicensed
tukagu dev set --license licensed --network offline --features core,export
```

| Option | Values | Initial setting |
| --- | --- | --- |
| `--eula` | `unaccepted`, `accepted` | `unaccepted` |
| `--license` | `licensed`, `unlicensed`, `expired`, `revoked` | `unlicensed` |
| `--auth` | `activation-key`, `sso` | `activation-key` |
| `--network` | `online`, `offline` | `online` |
| `--features` | Comma-separated list such as `core,export`. Use `--features=` to clear the list. | `core` |

For browser testing, run `tukagu dev set --auth sso --license unlicensed --network online`
and open sign-in. The temporary loopback page offers test outcomes, including
cancellation. It requires no credentials and expires after two minutes.

Use `tukagu dev status` to inspect the settings. `tukagu dev reset` restores
the initial settings and keeps the current build selection. Acceptance and
activation persist across launches. CLI changes apply to the running Dev
Core on the next read and through its change listener. Use the app's
normal reload flow for screens that read consent or activation method once.
Try `tukagu dev set --license revoked` during a licensed operation and verify
that the next protected action is denied. Simulated offline operation keeps
an existing grant and prevents new activation. No test operation consumes
a seat or contacts the production service.

**Before distribution**, run `tukagu dev off`, rebuild, perform platform
signing and run `tukagu register --auto --dry-run` on the final package's
executable or release folder. Registration checks the actual binary. Changing
the setting leaves existing binaries unchanged. Never ship a Dev Core build.
