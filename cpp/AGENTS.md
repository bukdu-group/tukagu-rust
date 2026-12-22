# Integrate Tukagu into a C or C++ desktop application

Use this guide in the host project. Identify the registered HTTPS origin,
public tenant ID, app ID, exact version and paid entry points. Check menu,
keyboard, worker and command-line paths. Preserve access to recovery and help.

1. Follow the [shared CLI steps](https://tukagu.com/developers/#cli) locally and in CI.
   Run `tukagu login`, then `tukagu setup . --cmake-target my_app`
   with the real target. Commit `tukagu.json`, both public keys and the CMake
   hook. Exclude `.tukagu/core/` from Git. CMake runs `tukagu verify` offline.
   In CI run
   `tukagu setup` from the app root before building. For a different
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
