//! All raw pointers and ownership transfers are confined to this module.
use crate::{Config, Error, Result};
use libloading::Library;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    ptr::{self, NonNull},
};

type Open = unsafe extern "C" fn(*mut c_void, *const c_char) -> i32;
type Create = unsafe extern "C" fn(*const c_char, *mut *mut c_void) -> *mut c_char;
type Call =
    unsafe extern "C" fn(*const c_void, *const c_char, Option<Open>, *mut c_void) -> *mut c_char;
type Free = unsafe extern "C" fn(*mut c_char);
type Destroy = unsafe extern "C" fn(*mut c_void);

pub(crate) struct Native {
    handle: NonNull<c_void>,
    call: Call,
    free: Free,
    destroy: Destroy,
    _library: Library,
}

// ABI 1 permits concurrent calls. The final Arc owns destruction and keeps
// the library loaded until all outstanding method calls have returned.
unsafe impl Send for Native {}
unsafe impl Sync for Native {}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle.as_ptr()) };
    }
}

fn message(e: impl std::fmt::Display) -> Error {
    Error(e.to_string())
}

unsafe fn decode<T: DeserializeOwned>(p: *mut c_char, free: Free) -> Result<T> {
    if p.is_null() {
        return Err(Error("Missing native response.".into()));
    }
    let data = unsafe { CStr::from_ptr(p) }.to_bytes().to_vec();
    unsafe { free(p) };
    let mut envelope: Value = serde_json::from_slice(&data).map_err(message)?;
    if let Some(error) = envelope.get("error").and_then(Value::as_str) {
        return Err(Error(error.into()));
    }
    let value = envelope
        .get_mut("ok")
        .ok_or_else(|| Error("Invalid native response.".into()))?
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
    pub(crate) unsafe fn load(path: &Path, config: &Config) -> Result<Self> {
        if !path.is_absolute() {
            return Err(Error("Core library path must be absolute.".into()));
        }
        let args = CString::new(serde_json::to_vec(config).map_err(message)?).map_err(message)?;
        let library = unsafe { Library::new(path) }.map_err(message)?;
        unsafe {
            let version = library
                .get::<unsafe extern "C" fn() -> u32>(b"tukagu_abi_version")
                .map_err(message)?;
            if version() != 1 {
                return Err(Error(
                    "Unsupported Tukagu core ABI. Expected version 1.".into(),
                ));
            }
            let create = *library.get::<Create>(b"tukagu_create").map_err(message)?;
            let call = *library.get::<Call>(b"tukagu_call").map_err(message)?;
            let free = *library.get::<Free>(b"tukagu_free").map_err(message)?;
            let destroy = *library.get::<Destroy>(b"tukagu_destroy").map_err(message)?;
            let mut handle = ptr::null_mut();
            decode::<()>(create(args.as_ptr(), &mut handle), free)?;
            let handle =
                NonNull::new(handle).ok_or_else(|| Error("Invalid core handle.".into()))?;
            Ok(Self {
                handle,
                call,
                free,
                destroy,
                _library: library,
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
            decode(
                (self.call)(self.handle.as_ptr(), request.as_ptr(), open, ctx),
                self.free,
            )
        }
    }
}
