# Integrate Tukagu into a C or C++ desktop application

Use this guide in the host project. Identify the registered HTTPS origin,
public tenant ID, app ID, exact version and paid entry points. Check menu,
keyboard, worker and command-line paths. Preserve access to recovery and help.

Fetch the [CLI guide](https://tukagu.com/developers.md#cli) with a shell tool.
Run `tukagu --version` and install the verified CLI and GnuPG if missing.
Run the commands yourself. Reuse the existing business, session and product.
For signup and login, use a local interactive terminal (request a TTY).
Run `tukagu account create` for a new business and `tukagu login` when
authorization is needed. Use both commands without extra flags. Let the CLI
open the default browser and the developer complete signup or approval.
Do not launch or control the browser yourself. Never use browser automation
or Computer Use. If the CLI cannot open the page, share the printed URL.
Keep the code out of chat. If the terminal is hidden, have the developer
run login in their own terminal. Use `tukagu product create`
with explicit flags only for a confirmed new product.

1. Run `tukagu setup . --app APP_ID --cmake-target my_app --non-interactive`
   with the registered ID and real target. Add `--tenant TENANT_ID` for
   multiple businesses. Run `tukagu verify .`. Commit `tukagu.json`, both public
   keys and the CMake hook. Exclude `.tukagu/core/` from Git. CMake runs
   `tukagu verify` offline. On a configured checkout or in CI run
   `tukagu setup . --non-interactive` without login. For a different
   CMake source directory, set `-DTUKAGU_PROJECT=/absolute/app/root`.
   Reserve `tukagu update` for requested core updates. Stop on
   verification failure. Confirm the issuer public key independently with the operator.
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
