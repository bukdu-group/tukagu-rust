//! All raw pointers and ownership transfers are confined to this module.
use crate::{Config, Error, Result};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr::{self, NonNull},
};

// The Dev archive resolves this callback at link time. The compiled path
// works when launching a bundled application outside its checkout.
#[cfg(tukagu_dev)]
#[no_mangle]
pub extern "C" fn tukagu_dev_config_path() -> *const c_char {
    concat!(env!("TUKAGU_PROJECT"), "/tukagu-dev.json\0")
        .as_ptr()
        .cast()
}

type Open = unsafe extern "C" fn(*mut c_void, *const c_char) -> i32;
extern "C" {
    fn tukagu_abi_version() -> u32;
    fn tukagu_create(config: *const c_char, out: *mut *mut c_void) -> *mut c_char;
    fn tukagu_call(
        client: *const c_void,
        request: *const c_char,
        open: Option<Open>,
        user: *mut c_void,
    ) -> *mut c_char;
    fn tukagu_free(result: *mut c_char);
    fn tukagu_destroy(client: *mut c_void);
}

pub(crate) struct Native {
    handle: NonNull<c_void>,
}

// ABI 3 permits concurrent calls. The final Arc owns destruction.
unsafe impl Send for Native {}
unsafe impl Sync for Native {}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe { tukagu_destroy(self.handle.as_ptr()) };
    }
}

fn message(e: impl std::fmt::Display) -> Error {
    Error::new("invalid_response", e.to_string())
}

unsafe fn decode<T: DeserializeOwned>(p: *mut c_char) -> Result<T> {
    if p.is_null() {
        return Err(Error::new("invalid_response", "Missing native response."));
    }
    let data = unsafe { CStr::from_ptr(p) }.to_bytes().to_vec();
    unsafe { tukagu_free(p) };
    decode_envelope(serde_json::from_slice(&data).map_err(message)?)
}

fn decode_envelope<T: DeserializeOwned>(mut envelope: Value) -> Result<T> {
    if envelope.get("error").is_some() {
        return Err(serde_json::from_value(envelope).map_err(message)?);
    }
    let value = envelope
        .get_mut("ok")
        .ok_or_else(|| Error::new("invalid_response", "Invalid native response."))?
        .take();
    serde_json::from_value(value).map_err(message)
}

unsafe extern "C" fn open<F: FnMut(&str) -> bool>(ctx: *mut c_void, url: *const c_char) -> i32 {
    // The client borrows this exact F for the duration of one synchronous call.
    let handler = unsafe { &mut *ctx.cast::<F>() };
    let Ok(url) = unsafe { CStr::from_ptr(url) }.to_str() else {
        return 1;
    };
    if catch_unwind(AssertUnwindSafe(|| handler(url))).unwrap_or(false) {
        0
    } else {
        1
    }
}

impl Native {
    pub(crate) fn load(config: &Config, host_key: &str, root_key: &str) -> Result<Self> {
        let mut options = serde_json::to_value(config).map_err(message)?;
        options["rootPublicKey"] = Value::String(root_key.trim().to_owned());
        options["hostPublicKey"] = Value::String(host_key.trim().to_owned());
        let args = CString::new(options.to_string()).map_err(message)?;
        // The static ABI accepts a borrowed NUL-terminated UTF-8 configuration.
        unsafe {
            if tukagu_abi_version() != 3 {
                return Err(Error::new("abi_mismatch", "Expected Tukagu ABI 3."));
            }
            let mut handle = ptr::null_mut();
            decode::<()>(tukagu_create(args.as_ptr(), &mut handle))?;
            Ok(Self {
                handle: NonNull::new(handle)
                    .ok_or_else(|| Error::new("invalid_response", "Invalid core handle."))?,
            })
        }
    }

    pub(crate) fn request<T: DeserializeOwned>(&self, args: Value) -> Result<T> {
        self.invoke(args, None, ptr::null_mut())
    }

    pub(crate) fn login<F: FnMut(&str) -> bool>(
        &self,
        mut handler: F,
    ) -> Result<crate::LicenseActivationResult> {
        self.invoke(
            serde_json::json!({"op":"start_login"}),
            Some(open::<F>),
            ptr::from_mut(&mut handler).cast(),
        )
    }

    fn invoke<T: DeserializeOwned>(
        &self,
        args: Value,
        open: Option<Open>,
        ctx: *mut c_void,
    ) -> Result<T> {
        let request = CString::new(args.to_string()).map_err(message)?;
        unsafe {
            decode(tukagu_call(
                self.handle.as_ptr(),
                request.as_ptr(),
                open,
                ctx,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn errors_preserve_retry_data_across_native_and_tauri_boundaries() {
        let failure =
            decode_envelope::<()>(json!({"error":"Occupied", "code":"device_slot_occupied",
            "retryable":true, "details":{"available_at":1800000000}}))
            .unwrap_err();
        assert_eq!(failure.to_string(), "Occupied");
        assert_eq!(
            serde_json::to_value(&failure).unwrap(),
            json!({"message":"Occupied",
            "code":"device_slot_occupied","retryable":true,"details":{"available_at":1800000000}})
        );
        let old = decode_envelope::<()>(json!({"error":"old"})).unwrap_err();
        assert_eq!(old.code, "operation_failed");
        assert!(!old.retryable);
        assert!(decode_envelope::<()>(json!({"error":false, "ok":null})).is_err());
    }
}
