# Integrate Tukagu into a C or C++ desktop application

Use this guide in the host project. Identify the registered app ID, exact
version and paid entry points. Use `https://tukagu.com` and read the tenant ID
from `tukagu.json` after setup. Check menu, keyboard, worker and command-line
paths. Preserve access to recovery and help.

Check `tukagu --version` and confirm `tukagu install --help` lists `core` and `sdk`.
For installation or command help, fetch the
[CLI reference](https://tukagu.com/developers/cli.md) with a shell tool.
Use a verified CLI 0.6.0 or newer and install GnuPG if missing.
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

1. Run `tukagu setup . --app APP_ID` with the registered ID. Add
   `--cmake-target NAME` if setup cannot identify a single executable.
   Run `tukagu verify .`. Commit `tukagu.json`, both public
   keys and `.gitignore` changes. Keep the generated CMake hook local.
   Use `tukagu update sdk` for requested SDK updates. CMake runs
   `tukagu verify` offline. On a configured checkout or in CI run
   `tukagu setup . --non-interactive` without login. For a different
   CMake source directory, set `-DTUKAGU_PROJECT=/absolute/app/root`.
   Reserve `tukagu update core` for requested core updates. Stop on
   verification failure. Setup automatically verifies the tukagu.com issuer key.
   At build time, read `tukagu-host.pub` and `tukagu-root.pub` from the project
   root, trim trailing line endings and embed their unpadded base64url values
   as `hostPublicKey` and `rootPublicKey`, respectively.
2. For CMake 3.20 or later review these lines added by setup after the target exists.

```cmake
include(.tukagu/Tukagu.cmake)
target_link_libraries(my_app PRIVATE Tukagu::Core)
```

3. Include `<tukagu.h>`. Follow `ABI.md` in the verified directory. Require
   `tukagu_abi_version() == 3` and create one long-lived client with the
   exact tenant, app, version, compiled `hostPublicKey` and `rootPublicKey`
   and protocol `v2`. For a v1 upgrade pass the old absolute profile path
   in `legacyDataDir` and verify the same seat is retained after going online.
   Storage defaults to `<OS data directory>/<appId>/licensing/<namespace>`.
   To override the root, pass an absolute `licenseDataDir` in the creation JSON.
   Core appends the namespace to that path.
   Use the host’s JSON library to encode configuration and parse each response.
   Reject null pointers, malformed JSON, error envelopes and denied states.
   Release every response using `tukagu_free` even on errors.
4. If the client configuration includes an EULA, check `eula_status` and call
   `eula_accept` only after explicit agreement. Call `load` on a worker.
   For activation, use `start_login` for browser sign-in or `activate_key` with
   the email and key entered privately. Keep keys out of arguments and logs.
   For `replacement_required`, show device details and allow cancellation.
   If multiple `devices` are offered, require an explicit selection. On
   confirmation send `confirm_replacement` with the `replacement_token` and
   the selected `device_id`. A single-device prompt accepts just the token.
   Observe `wait_for_change` and forward
   `resume`. Immediately before each paid operation call `require_license`
   or `require_feature` with its feature name. Only proceed on an `ok` response
   with `is_licensed` true. Join workers before `tukagu_destroy`. Use RAII in C++.
5. Run `tukagu register <executable> --version <version>` after platform signing
   in the authorized release job. Never bundle private keys,
   manage tokens or a separate Tukagu runtime. Test the installed executable,
   first online verification, offline reopen, tampering, license denial and
   expiry. Report any missing release credentials or untested targets.
