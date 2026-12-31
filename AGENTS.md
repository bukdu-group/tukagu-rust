# Integrate Tukagu into a Rust desktop app

Use this guide when a developer asks you to add Tukagu to a host application.
Apply the integration in the host repository. Resolve SDK file links relative
to this guide. Run Cargo commands in the consuming crate.

## 1. Identify the host and the product

- Locate the application crate in the Cargo workspace. Follow its startup,
  state management, UI or command dispatch, lifecycle hooks and packaging steps.
  Look for existing licensing and reuse the host's integration points.
- If the app uses Tauri 2, follow the
  Tauri guide installed by `tukagu setup` at the app root in `.tukagu/AGENTS.md`.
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
| Public tenant ID | Let the CLI select a sole business and read its ID from `tukagu.json`. The client accepts 1–128 ASCII letters, digits, dots, underscores or hyphens. |
| App ID and version | Use the exact registered ID and the actual app version. |
| Access policy | Establish whether the whole app or selected operations are paid. Use the product's exact feature names. |
| Optional agreement | Obtain approved text, version, app and company names, and any change summary. |

Keep server signing keys and administrative credentials out of the host.
If a target or required native artifact is unavailable, identify it precisely
and complete the independent integration work you can verify.

## 2. Verify and link the static SDK

This guide ships with the signed SDK in `.tukagu/AGENTS.md`. After setup,
run `tukagu verify .` before using it. If setup and verification just
succeeded, continue with the integration steps below.
Check `tukagu --version` and confirm `tukagu install --help` lists `--framework`.
For installation or command help, fetch the
[CLI reference](https://tukagu.com/developers/cli.md) with a shell tool.
Use the latest signed CLI and install GnuPG if missing.
For first setup, reuse the session, business and product already confirmed
in this workflow. Skip discovery for a configured checkout.

If needed, run `tukagu login` and wait for the developer to click Authorize.
On a headless machine, have them run `tukagu login --no-browser` privately.
Never control the browser or share codes or credentials.
For discovery, run `tukagu business list` first. If empty, offer a trial
with `tukagu business create --trial` or help them accept an invitation.
Wait for confirmation and list again. Use a sole business automatically.
For several, ask by name and run `tukagu business select "NAME"`.
Run `tukagu product list` before creating anything. Use `tukagu product create`
with explicit flags only for a confirmed new product.

Use macOS arm64 or Intel, or Windows x64 MSVC. Setup records the compatible native core in
`tukagu.json`. Keep that pin independent of the Rust crate version. Run
`tukagu update core` only for an explicitly requested core upgrade.
Run these commands in the application crate. Cargo runs `tukagu verify` offline.
Commit the public keys, both pins in `tukagu.json` and `.gitignore` changes.
Keep generated `.tukagu/` adapters local. Use `tukagu update sdk` for requested SDK updates.
Stop on verification failure.

Use the confirmed app ID for first setup. On a configured checkout or in CI,
omit `--app` and `--tenant` and restore the pinned core without login.

```sh
tukagu setup . --app APP_ID
tukagu verify .
```

Review the public `tukagu.json`, the local dependency under `.tukagu/rust`
and Cargo lockfile changes. Setup automatically verifies the tukagu.com
issuer key. Embed `tukagu-root.pub` and `tukagu-host.pub` from the project
root. Keep the host secret outside the repository. Never generate an issuer
key during integration. For an existing v1 app, set `legacy_data_dir` to the absolute
path of its old profile containing p1 and p3. Keep the tenant, app ID and
issuer stable. Test first launch online, retry after interruption, then
offline launch with the same seat. Keep signing
secrets out of prompts, source, logs and app resources. Run `tukagu register <executable>` after the host’s final signing step
in the trusted release job before distribution. Preserve native installer and update signing.
Read the version from the same source used by the host. Test with a disposable
product. Never upload an unapproved production build.

## 3. Initialize one client

Use a blocking worker for SDK calls. In an async host, use its blocking task
pool. Keep one long-lived client per server, tenant and app, and share
`Client::clone()` with services and workers. The clones share state and timers.

```rust
use tukagu::{Client, Config, Eula, Settings};

fn open_tukagu(
    tenant: &str,
    app_id: &str,
    version: &str,
    terms: Option<Eula>,
) -> tukagu::Result<Client> {
    let mut settings = Settings::v2("https://tukagu.com", tenant);
    settings.eula = terms;
    let config = Config {
        app_id: app_id.into(),
        app_version: version.into(),
        legacy_data_dir: None,
        settings,
    };
    Client::open(config, include_str!("../tukagu-host.pub"), include_str!("../tukagu-root.pub"))
}
```

Use the host's normal error type to propagate failures. On initialization
failure show a recoverable error and keep paid operations disabled. The core
owns the per-user cache and device credential. License files default to
`<OS data directory>/<appId>/licensing/<namespace>`. For a custom root set
`settings.license_data_dir = Some(absolute_path)`. Use one root for all
processes that share the same license. Keep `legacy_data_dir` for imports only.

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

To configure terms, copy the template at `.tukagu/rust/templates/eula.txt` or use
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
| `replacement_required` | Show a device table with names, short IDs and local offline expiration times (`offline_until` in Unix seconds, or “Unknown” if missing or null). Allow cancellation. If `devices.len() > 1`, require an explicit choice and call `client.confirm_replacement_for_device(token, &device.id)` after confirmation. Otherwise confirm with `client.confirm_replacement(token)`. Process the returned result again. |
| Error or unknown result | Keep access closed, show an actionable message and allow retry. |

Prevent duplicate submissions. Keep sign-in URLs, activation keys and
replacement tokens out of logs and persistent UI storage. For a user-requested
device deactivation, call `client.deactivate()?` and apply the returned state.
With per-seat activation keys, the key stays assigned to the seat. Keep the
device active on ordinary shutdown.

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

- Confirm the installed executable matches the signed digest. Verify first
  launch online and offline relaunch. An altered signature or executable must
  block paid work. Confirm there is no standalone Tukagu runtime dependency.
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
`.tukagu/rust/src/lib.rs` and `.tukagu/rust/src/types.rs` to resolve
questions about signatures for the selected version.

## Default licensing layouts

Build these screens in the host's UI toolkit. Reuse existing screens and
branding when customized. Use one activation panel with an optional app
icon, heading, short explanation, controls and a primary action. Use a wider
scrollable panel for terms and devices. Keep actions reachable on small
windows, support keyboard navigation and screen readers, and localize labels
and dates. Hide optional purchase, renewal, upgrade, download and support
links unless the product supplies trusted destinations.

Read `LicenseState.license_code.as_deref()` and `LicenseActivationResult.status`.
Handle `tukagu::Error` via `code`, `retryable` and optional `details`. Read
`details["available_at"]` as an optional integer. Keep blocking work off the UI thread.

Use the latest native state to choose the view. A failed request can leave a
valid license active. Recheck the cached state after a denial and apply a
newer event before showing a conflicting form error. Never use display codes
to grant access. Disable duplicate submissions. Show field errors beside
the input, associate them with that control and clear them on edit. Keep
operational errors in a visible status area. Never display raw diagnostics,
tokens or signing keys. Keep activation keys out of messages and logs.
Time values are Unix seconds except `last_seen_at` (ISO 8601). Format times
in the user's time zone.

Activation keys are case-insensitive. Accept typed and pasted keys in any
letter case. On submission, trim surrounding whitespace and map ASCII
`a`–`z` to `A`–`Z` in the key only. Preserve separators and the user's
original input after a failed attempt. Use the same path for test and
production keys. Leave the email, device IDs and replacement tokens unchanged.

| Trigger | Default presentation and actions |
| --- | --- |
| Startup | Show “Checking license…” only while pending. If the app supplies terms, resolve them first. Avoid flashing the activation form before the initial result. |
| First or changed EULA | Show app, publisher, version, scrollable agreement and any change summary above it. **Agree** saves explicit acceptance. **Quit** or return to the free area on decline. Save or load failed? Keep the gate closed and offer **Retry**. |
| `unlicensed` with `activation_key` | “Welcome to {app}”, email and activation key fields, **Activate license**, optional **Purchase license**. Keep entries on a failed attempt and clear secrets on success. |
| `invalid_email`, `email_mismatch`, `invalid_activation_key` | Mark the email for email errors. For an invalid pair show “Check your email and activation key” beside the key. Do not infer which credential exists. |
| `unlicensed` with `sso` | **Sign in via browser** opens the system browser once. While pending show “Finish signing in in your browser”. Offer another attempt after cancellation, rejection or timeout. Do not start overlapping sessions. |
| `license_not_found` | “No license found for this account.” Offer **Use another account** and optional **Purchase license**. |
| `replacement_required` | “Device limit reached”. Show radio rows with name, short ID, last active date and **Offline access expires**. Use “Unknown” for missing dates. Start with no selection. Explain that the selected device will be deactivated. Enable **Move license to this computer** only after selection. Submit its full ID and the current token once. **Cancel** discards both. |
| `device_slot_occupied` | Explain that offline access can keep a slot occupied. Show the local retry time from `details.available_at`, or offer support if unknown. Keep the existing activation intact and offer another device or **Try again**. |
| `device_list_changed`, `replacement_token_invalid`, `replacement_token_expired` | Discard the choice and token. Offer **Start activation again** to obtain a fresh list. |
| `approved`, `licensed`, `licensed_offline` | Enter the application when the native license is active. Skip a success dialog. When offline access is nearly over, show a dismissible deadline notice with **Check license again**. |
| `offline_access_expired` | “Connect to refresh your license.” Show the deadline if known, then **Check license again**. |
| `network_unavailable`, `request_timeout`, `temporary_failure`, `rate_limited` | Keep the current form or valid working state. Explain the interruption and allow retry when appropriate. Avoid automatic retry loops. |
| `license_expired` | “Your license has expired.” Offer **Renew license** and **Check license again**. Only show a subscription date if explicitly known. |
| `license_revoked` | “This device is no longer authorized.” Offer **Activate another license** or **Contact support**. |
| `feature_unavailable` | Explain the missing feature near that action, with **Upgrade** and **Close**. Leave other licensed work available. |
| License lost while running | Stop new protected operations. Preserve unsaved work, use the app's safe stopping policy and show the relevant recovery action. |
| `unregistered_build`, `invalid_signature`, `build_revoked`, `build_verification_failed` | Explain that this build could not be verified. Offer **Get official version** and **Quit**. Never offer a verification bypass. |
| License settings | Show license state, enabled features and offline deadline. **Deactivate this device** requires a confirmation naming the device. Stay active until confirmed by Core. |
| Unknown status or error | Keep protected work gated unless a current native guard succeeds. Show a short generic failure with **Retry** or **Contact support**. Never guess the reason from English text. |

Test the flows below with Dev Core. Also test a stale selection, a missing
deadline, duplicate device names, an unknown code, and expiry during work
using controlled responses in UI tests. Verify production build failures
separately. The simulator does not verify executables.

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
