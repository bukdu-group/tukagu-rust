//! Blocking Rust interface to the Tukagu desktop SDK. Offload network calls from UI threads.
mod native;
mod types;
use serde_json::json;
use std::{sync::Arc, time::Duration};
pub use types::*;

/// Copy this template into the host, edit it and replace every placeholder.
pub const EULA_TEMPLATE: &str = include_str!("../templates/eula.txt");

/// Machine-readable failure. Use the code for decisions and the message for diagnostics.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Error {
    #[serde(default = "default_code")]
    pub code: String,
    #[serde(alias = "error")]
    pub message: String,
    #[serde(default)]
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

fn default_code() -> String {
    "operation_failed".into()
}

impl Error {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable: false,
            details: None,
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

/// Clones share a single license, refresh scheduler and device identity.
#[derive(Clone)]
pub struct Client(Arc<native::Native>);

impl Client {
    /// Pin both the developer and issuer public keys with include_str!(). Call load() separately.
    pub fn open(config: Config, host_public_key: &str, root_public_key: &str) -> Result<Self> {
        Ok(Self(Arc::new(native::Native::load(
            &config,
            host_public_key,
            root_public_key,
        )?)))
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
    /// Confirm a single offered device, including legacy replacement prompts.
    pub fn confirm_replacement(&self, token: &str) -> Result<LicenseActivationResult> {
        self.0.request(replacement_request(token, None)?)
    }
    /// Confirm the user's choice from the devices returned by activation.
    pub fn confirm_replacement_for_device(
        &self,
        token: &str,
        device_id: &str,
    ) -> Result<LicenseActivationResult> {
        self.0.request(replacement_request(token, Some(device_id))?)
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
            .map_err(|_| Error::new("invalid_timeout", "Timeout exceeds u32 milliseconds."))?;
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

fn replacement_request(token: &str, device_id: Option<&str>) -> Result<serde_json::Value> {
    let mut request = json!({"op":"confirm_replacement","replacement_token":token});
    if let Some(id) = device_id {
        if id.trim().is_empty() {
            return Err(Error::new("invalid_device", "Choose a device to replace."));
        }
        request["device_id"] = json!(id);
    }
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_replacement_omits_device_id() {
        let result: LicenseActivationResult = serde_json::from_value(json!({
            "status":"replacement_required","replacement_token":"token","current_device_name":"Office"
        })).unwrap();
        assert!(result.devices.is_empty());
        assert_eq!(result.current_device_name.as_deref(), Some("Office"));
        assert_eq!(
            replacement_request("token", None).unwrap(),
            json!({"op":"confirm_replacement","replacement_token":"token"})
        );
    }

    #[test]
    fn selected_device_uses_its_id_only() {
        let result: LicenseActivationResult = serde_json::from_value(json!({
            "status":"replacement_required","replacement_token":"token",
            "devices":[{"id":"1","name":null},{"id":"2","name":"Office","offline_until":1800000000}]
        }))
        .unwrap();
        assert_eq!(result.devices[0].offline_until, None);
        assert_eq!(
            serde_json::to_value(&result).unwrap()["devices"][1]["offline_until"],
            1800000000
        );
        assert_eq!(
            replacement_request("token", Some(&result.devices[1].id)).unwrap(),
            json!({"op":"confirm_replacement","replacement_token":"token","device_id":"2"})
        );
        assert!(replacement_request("token", Some(" ")).is_err());
    }
}
