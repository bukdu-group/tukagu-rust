# Integrate Tukagu into a Rust desktop app

Use this guide when a developer asks you to add Tukagu to a host application.
Apply the integration in the host repository. Resolve SDK file links relative
to this guide. Run Cargo commands in the consuming crate.

## 1. Identify the host and the product

- Locate the application crate in the Cargo workspace. Follow its startup,
  state management, UI or command dispatch, lifecycle hooks and packaging steps.
  Look for existing licensing and reuse the host's integration points.
- If the app uses Tauri 2, follow the
  [Tauri integration guide](https://github.com/bukdu-group/tukagu-tauri/blob/main/AGENTS.md).
  Its plugin manages the Rust client. Use this guide directly for other Rust
  desktop apps on macOS and Windows.
- Identify which operations need a license and which require a particular
  feature flag. Trace every entry point, including menus, keyboard shortcuts,
  CLI commands and background jobs. Keep activation, help and recovery reachable.
- Get the following values from the developer's request, trusted project
  configuration or product settings. Ask for any missing decisions together.
  Never invent production values or change the host's version to pass validation.

| Input | What to check |
| --- | --- |
| Server origin | HTTPS scheme and host, with optional port. Omit API paths, credentials, query and fragment. |
| Public tenant ID | Use the registered, case-sensitive ID. The client accepts 1–128 ASCII letters, digits, dots, underscores or hyphens. |
| App ID and version | Use the exact registered ID and the actual app version. The major version must be positive. |
| Access policy | Establish whether the whole app or selected operations are paid. Use the product's exact feature names. |
| Optional agreement | Obtain approved text, version, app and company names, and any change summary. |

Keep server signing keys and administrative credentials out of the host.
If a target or required native artifact is unavailable, identify it precisely
and complete the independent integration work you can verify.

## 2. Add the crate and native library

1. Check [official releases](https://github.com/bukdu-group/tukagu-rust/releases)
   for the crate version, supported targets and matching native assets. Prefer
   the host's compatible pinned version. Otherwise choose a published stable
   release that covers the requested targets.
2. Verify the `tukagu` crate on crates.io matches the release and points to
   [bukdu-group/tukagu-rust](https://github.com/bukdu-group/tukagu-rust).
   Verify the native package's published checksum and signature. If the
   release, crate or binary is missing or mismatched, report the exact blocker
   before adding a dependency or running downloaded code.
3. Set `TUKAGU_VERSION` to the confirmed numeric release version. From the
   app crate, run the command below. In a workspace, use the consuming
   manifest or follow its shared dependency policy. Check the resolved version
   in the lockfile and include the dependency in CI.

```sh
cargo add "tukagu@=${TUKAGU_VERSION}"
```

Package `libtukagu_core.dylib` on macOS or `tukagu_core.dll` on Windows for
the target CPU architecture. Include the library in the host's signing and
installer steps. Verify the installed path on each target.

Derive an absolute library path from the trusted application installation.
Opening it executes native code. Keep the path under native host control and
reject paths supplied by UI input, network responses or user-selected profiles.
The wrapper checks ABI 1 when it opens the library. Use matching SDK versions
even when the ABI number agrees.

## 3. Initialize one client

Use a blocking worker for SDK calls. In an async host, use its blocking task
pool. Keep one long-lived client per server, tenant and app, and share
`Client::clone()` with services and workers. The clones share state and timers.

```rust
use std::path::Path;
use tukagu::{Client, Config, Eula, Settings};

/// # Safety
/// The host must verify the bundled library and its absolute path first.
unsafe fn open_tukagu(
    library: &Path,
    origin: &str,
    tenant: &str,
    app_id: &str,
    version: &str,
    terms: Option<Eula>,
) -> tukagu::Result<Client> {
    let mut settings = Settings::v2(origin, tenant);
    settings.eula = terms;
    let config = Config {
        app_id: app_id.into(),
        app_version: version.into(),
        legacy_data_dir: None,
        settings,
    };
    unsafe { Client::open(library, config) }
}
```

Use the host's normal error type to propagate failures. On initialization
failure show a recoverable error and keep paid operations disabled. The core
owns the per-user cache and device credential. Let it manage both across
launches and profile changes.

## 4. Resolve startup in order

1. Start with access pending. Keep the app responsive and protected jobs paused.
2. If terms are configured, call `client.eula_status()?`. When `accepted` is
   false, display `eula_text`, `eula_version` and the change summary. Call
   `client.eula_accept()?` only after explicit agreement. Keep the protected
   path closed on decline or failure. Skip both calls when terms are absent.
3. For a persistent UI, start the state listener described below. Call
   `client.load()?` once and use the returned `LicenseState` to resolve startup.
   A successful call can return `is_licensed == false`. Show activation in that
   case. For an error, offer a retry. Reveal the app, agreement, activation or
   error as soon as that view is ready, including when a splash screen is present.
4. Use `client.cached()?` for subsequent display snapshots. Before the initial
   load its state can be the unlicensed default. Treat `license_status` as
   display text. Timestamps such as `offline_until` are Unix seconds.

To configure terms, copy [the template](templates/eula.txt) or use
`tukagu::EULA_TEMPLATE` as a starting point. Have the developer finalize it.
Build `Eula { app_name, company_name, version, text, change_summary }` from
the rendered agreement and remove every template placeholder. Changes to the
text or version require fresh consent. License guards check entitlements
independently of EULA acceptance.

## 5. Handle activation and seat management

When activation is needed, read `client.control()?.license_control_type`.
Present the method selected by the product.

| Method or result | Action |
| --- | --- |
| `sso` | Call `client.start_login(open_browser)` on a worker. The synchronous callback receives `&str` and returns `true` if the system browser opened. Avoid reentering the client from the callback. |
| `activation_key` | Validate the email and key beside their inputs, then call `client.activate_key(email, key)`. Clear sensitive fields on success. |
| `approved` | Apply the returned `state`. Require an active state before unlocking the UI. If the state is absent, reload and handle the result. |
| `replacement_required` | Show the message and available device details. Offer cancel. On confirmation, pass the returned token to `client.confirm_replacement(token)` and process the result again. |
| Error or unknown result | Keep access closed, show an actionable message and allow retry. |

Prevent duplicate submissions. Keep sign-in URLs, activation keys and
replacement tokens out of logs and persistent UI storage. For a user-requested
seat release call `client.deactivate()?` and apply the returned state. Preserve
the seat on ordinary shutdown.

## 6. Guard operations and observe changes

Run the guard in the shared native path immediately before each paid side
effect. For queued work, check when executing the job. A feature guard also
checks the license. Replace `export` with a flag registered for the product.

```rust
fn export_document(
    client: &tukagu::Client,
    render: impl FnOnce() -> Vec<u8>,
) -> tukagu::Result<Vec<u8>> {
    client.require_feature("export")?;
    Ok(render())
}
```

Use `client.require_license()?` for work available to every licensed user.
Propagate denial before invoking the protected code. Keep any required consent
check in this path too. UI visibility and previously saved booleans are
insufficient authorization.

- Run one `wait_for_change(Duration::from_secs(1))` loop per client on a worker.
  On `Ok(Some(state))`, send the latest state to the UI thread. Updates may
  coalesce. On `Ok(None)`, check for shutdown and continue. Handle errors
  without a tight retry loop. Stop and join the listener on shutdown.
- Forward wake and focus to `client.resume()?`. The core handles expiry,
  scheduled refresh and configured heartbeats. `settings.heartbeat_frequency`
  is in seconds and defaults to zero. Use `heartbeat()` only for an explicit
  manual heartbeat. Avoid a second set of timers.
- If the host offers product downloads, `client.latest_download_info(os)?`
  returns the version and URL. Keep installation in the host's update flow.

## 7. Verify the host

Run the host's build and tests, then launch the packaged app from outside its
source directory. Use a disposable test product for actions that change seats.

- Start unlicensed and attempt paid work directly. Verify the guard returns
  an error before producing a file, dispatching a job or changing data.
- Activate with the configured method. Verify an allowed operation succeeds
  and a missing feature is denied. Verify cancellation preserves the existing seat.
- Restart with a valid cached grant, then exercise offline startup, expiry,
  resume, deactivation and a server-confirmed revocation on refresh.
- If terms are enabled, test first consent, relaunch and a revised agreement.
  Check that failures and pending consent always lead to a reachable UI.

Set `APP_CRATE` to the consuming crate’s package name. From the host workspace
root, run these checks with the app’s usual feature flags.

```sh
cargo check -p "$APP_CRATE"
cargo test -p "$APP_CRATE"
```

Report the changed host files, guarded operations, target platforms tested,
checks that passed and any missing inputs or unverified scenarios. Use
[the client methods](src/lib.rs) and [public types](src/types.rs) to resolve
questions about signatures for the selected version.
