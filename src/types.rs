use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct LicenseState {
    pub is_licensed: bool,
    /// Stable presentation code. Authorization still requires the native guard.
    pub license_code: Option<String>,
    pub license_status: Option<String>,
    pub heartbeat_frequency: i64,
    pub next_check_at: Option<i64>,
    pub offline_until: Option<i64>,
    pub feature_flags: Vec<String>,
    pub protocol: String,
    pub public_tenant_id: Option<String>,
    pub network_minimum_version: u8,
    pub minimum_license_version: u8,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct EulaState {
    pub accepted: bool,
    pub eula_version: String,
    pub eula_change_summary: String,
    pub eula_hash: String,
    pub eula_text: String,
    pub app_name: String,
    pub company_name: String,
    pub accepted_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct LicenseControlResponse {
    pub app_id: String,
    pub license_control_type: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct LatestDownloadInfo {
    pub app_id: String,
    pub os: String,
    pub version: String,
    pub url: String,
}

/// One device offered for replacement on this seat. Use the ID even if names repeat.
#[derive(Serialize, Deserialize, Clone)]
pub struct ReplacementDevice {
    pub id: String,
    pub name: Option<String>,
    pub last_seen_at: Option<String>,
    /// End of this device's offline access in Unix seconds, if known.
    pub offline_until: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct LicenseActivationResult {
    pub status: String,
    pub state: Option<LicenseState>,
    pub message: Option<String>,
    pub replacement_token: Option<String>,
    pub current_device_name: Option<String>,
    pub current_device_last_seen_at: Option<String>,
    /// Empty for older cores. Multiple devices require an explicit selection.
    #[serde(default)]
    pub devices: Vec<ReplacementDevice>,
}

/// Application-owned, fully rendered terms. Changing text or version requires consent again.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Eula {
    pub app_name: String,
    pub company_name: String,
    pub version: String,
    pub text: String,
    #[serde(default)]
    pub change_summary: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Auto,
    V1,
    V2,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Sso,
    ActivationKey,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub api_base: String,
    /// Absolute license storage root. Defaults to the app's licensing directory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_data_dir: Option<PathBuf>,
    pub public_tenant_id: Option<String>,
    pub protocol: Option<Protocol>,
    pub license_control_type: Option<Control>,
    #[serde(default)]
    pub heartbeat_frequency: u32,
    pub eula: Option<Eula>,
}

impl Settings {
    /// A tenant-scoped client for a new application. Supply legacy_data_dir when upgrading an earlier v1 installation.
    pub fn v2(api_base: impl Into<String>, tenant: impl Into<String>) -> Self {
        Self {
            api_base: api_base.into(),
            license_data_dir: None,
            public_tenant_id: Some(tenant.into()),
            protocol: Some(Protocol::V2),
            license_control_type: None,
            heartbeat_frequency: 0,
            eula: None,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub app_id: String,
    pub app_version: String,
    /// Absolute path to a previous v1 installation. Only read during migration.
    pub legacy_data_dir: Option<PathBuf>,
    #[serde(flatten)]
    pub settings: Settings,
}
