# Integrate Tukagu into a C or C++ desktop application

For the [Hello from Tukagu walkthrough](https://tukagu.com/developers.md#hello-from-tukagu),
follow its order and use this guide for the integration details. Show each
command before running it. Start with explicit CLI login, then let the
developer try the app before adding licensing. Create an `activation_key`
product and use `tukagu license grant --app APP_ID --email EMAIL --send-email`
once with the confirmed recipient. Show the example EULA before the greeting.
Set the EULA in the client configuration. Use `eula_status` and `eula_accept`
for the agreement. Prompt privately in the `activate` subcommand and call
`activate_key`.
Keep keys out of chat, commands and logs. Gate only color in native code.
Have the developer try the locked feature and activate in the registered
binary without opening a browser.

Use this guide in the host project. Identify the registered app ID, exact
version and paid entry points. Use `https://tukagu.com` and read the tenant ID
from `tukagu.json` after setup. Check menu, keyboard, worker and command-line
paths. Preserve access to recovery and help.

Fetch the [CLI guide](https://tukagu.com/developers.md#cli) with a shell tool.
Run `tukagu --version`. Use a verified CLI 0.5.1 or newer and install GnuPG if missing.
Run the commands locally. Reuse the existing business, session and product.
First setup, product creation and registration open the default browser
automatically when needed. Leave the command running while the developer
signs in on this computer, creates a business if needed and clicks Authorize.
If the browser does not open, share the printed Tukagu approval URL.
Never control the browser, use Computer Use or share codes or credentials.
Reserve `--non-interactive` for CI or a configured checkout.
Use `tukagu product create` with explicit flags only for a confirmed new product.

1. Run `tukagu setup . --app APP_ID` with the registered ID. Add
   `--cmake-target NAME` if setup cannot identify a single executable.
   Add `--tenant TENANT_ID` for
   multiple businesses. Run `tukagu verify .`. Commit `tukagu.json`, both public
   keys and the CMake hook. Exclude `.tukagu/core/` from Git. CMake runs
   `tukagu verify` offline. On a configured checkout or in CI run
   `tukagu setup . --non-interactive` without login. For a different
   CMake source directory, set `-DTUKAGU_PROJECT=/absolute/app/root`.
   Reserve `tukagu update` for requested core updates. Stop on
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
   Use the host’s JSON library to encode configuration and parse each response.
   Reject null pointers, malformed JSON, error envelopes and denied states.
   Release every response using `tukagu_free` even on errors.
4. On a worker call `load`. Start browser sign-in via `start_login` or use the
   activation-key flow if unlicensed. Observe `wait_for_change` and forward
   `resume`. Immediately before each paid operation call `require_license`
   or `require_feature` with its feature name. Only proceed on an `ok` response
   with `is_licensed` true. Join workers before `tukagu_destroy`. Use RAII in C++.
5. Run `tukagu register <executable> --version <version>` after platform signing
   in the authorized release job. Never bundle private keys,
   manage tokens or a separate Tukagu runtime. Test the installed executable,
   first online verification, offline reopen, tampering, license denial and
   expiry. Report any missing release credentials or untested targets.
