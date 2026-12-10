//! Blocking Rust interface to the Tukagu desktop SDK. Offload network calls from UI threads.
mod native;
mod types;
use serde_json::json;
use std::{path::Path, sync::Arc, time::Duration};
pub use types::*;

/// Copy this template into the host, edit it and replace every placeholder.
pub const EULA_TEMPLATE: &str = include_str!("../templates/eula.txt");

#[derive(Debug)]
pub struct Error(String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

/// Clones share a single license, refresh scheduler and device identity.
#[derive(Clone)]
pub struct Client(Arc<native::Native>);

impl Client {
    /// Open a compiled native core. Load the license separately with load().
    ///
    /// # Safety
    /// Supply an absolute path to a trusted, compatible Tukagu binary bundled
    /// with your app. Loading arbitrary native code can compromise the process.
    pub unsafe fn open(library: impl AsRef<Path>, config: Config) -> Result<Self> {
        Ok(Self(Arc::new(unsafe {
            native::Native::load(library.as_ref(), &config)
        }?)))
    }
    pub fn load(&self) -> Result<LicenseState> {
        self.0.request(json!({"op":"load"}))
    }
    pub fn cached(&self) -> Result<LicenseState> {
        self.0.request(json!({"op":"cached"}))
    }
    pub fn control(&self) -> Result<LicenseControlResponse> {
        self.0.request(json!({"op":"control"}))
    }
    /// Return true if the browser opened. Do not reenter this client during the callback.
    pub fn start_login(&self, open: impl FnMut(&str) -> bool) -> Result<LicenseActivationResult> {
        self.0.login(open)
    }
    pub fn activate_key(
        &self,
        email: &str,
        activation_key: &str,
    ) -> Result<LicenseActivationResult> {
        self.0
            .request(json!({"op":"activate_key","email":email,"activation_key":activation_key}))
    }
    pub fn confirm_replacement(&self, token: &str) -> Result<LicenseActivationResult> {
        self.0
            .request(json!({"op":"confirm_replacement","replacement_token":token}))
    }
    pub fn deactivate(&self) -> Result<LicenseState> {
        self.0.request(json!({"op":"deactivate"}))
    }
    pub fn latest_download_info(&self, os: &str) -> Result<LatestDownloadInfo> {
        self.0.request(json!({"op":"latest_download_info","os":os}))
    }
    pub fn heartbeat(&self) -> Result<()> {
        self.0.request(json!({"op":"heartbeat"}))
    }
    pub fn resume(&self) -> Result<()> {
        self.0.request(json!({"op":"resume"}))
    }
    /// Use immediately before a protected native operation.
    pub fn require_license(&self) -> Result<LicenseState> {
        self.0.request(json!({"op":"require_license"}))
    }
    pub fn require_feature(&self, feature: &str) -> Result<LicenseState> {
        self.0
            .request(json!({"op":"require_feature","feature":feature}))
    }
    /// One listener per client. Intermediate updates can be coalesced.
    pub fn wait_for_change(&self, timeout: Duration) -> Result<Option<LicenseState>> {
        let timeout_ms = u32::try_from(timeout.as_millis())
            .map_err(|_| Error("Timeout exceeds u32 milliseconds.".into()))?;
        self.0
            .request(json!({"op":"wait_for_change","timeout_ms":timeout_ms}))
    }
    pub fn eula_status(&self) -> Result<EulaState> {
        self.0.request(json!({"op":"eula_status"}))
    }
    pub fn eula_accept(&self) -> Result<EulaState> {
        self.0.request(json!({"op":"eula_accept"}))
    }
}
