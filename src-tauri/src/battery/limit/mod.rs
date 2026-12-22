//! Hardware charge limit. Providers are picked by Win32_ComputerSystem.Manufacturer.

pub mod dell;

use fettle_proto::{ChargeLimit, ChargeLimitInfo, HelperError};
use serde::{Deserialize, Serialize};
use wmi::WMIConnection;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Support {
    /// A firmware path exists, reading or writing it goes through the helper.
    NeedsHelper { vendor: String, method: String },
    /// No known path on this machine. Alerts still work.
    NotSupported { reason: String },
}

pub trait ChargeLimitProvider {
    fn detect(&self) -> Support;
    fn get(&self) -> Result<ChargeLimitInfo, HelperError>;
    /// Like `get`, but None instead of a permission prompt.
    fn get_quiet(&self) -> Option<Result<ChargeLimitInfo, HelperError>>;
    fn set(&self, limit: ChargeLimit) -> Result<ChargeLimitInfo, HelperError>;
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub manufacturer: String,
    pub model: String,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_ComputerSystem", rename_all = "PascalCase")]
struct ComputerSystem {
    manufacturer: Option<String>,
    model: Option<String>,
}

pub fn machine() -> Machine {
    WMIConnection::new()
        .and_then(|c| c.query::<ComputerSystem>())
        .ok()
        .and_then(|v| v.into_iter().next())
        .map(|cs| Machine {
            manufacturer: cs.manufacturer.unwrap_or_default().trim().to_string(),
            model: cs.model.unwrap_or_default().trim().to_string(),
        })
        .unwrap_or_default()
}

pub fn provider_for(machine: &Machine) -> Option<Box<dyn ChargeLimitProvider + Send>> {
    if machine.manufacturer.to_ascii_lowercase().starts_with("dell") {
        return Some(Box::new(dell::DellProvider));
    }
    None
}

fn current_provider() -> Result<Box<dyn ChargeLimitProvider + Send>, HelperError> {
    provider_for(&machine()).ok_or_else(|| HelperError::NotSupported { reason: "No charge limit provider for this machine".into() })
}

/// The limit as fettle last saw it. The BIOS keeps it across restarts, so an old reading is still
/// worth showing until the next one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    pub info: ChargeLimitInfo,
    /// Unix seconds.
    pub read_at: u64,
}

fn known_file() -> std::path::PathBuf {
    crate::config::dir().join("charge-limit.json")
}

fn remember(info: ChargeLimitInfo) -> Known {
    let known = Known { info, read_at: crate::drives::now_secs() };
    let _ = std::fs::create_dir_all(crate::config::dir());
    if let Ok(json) = serde_json::to_vec(&known) {
        let _ = std::fs::write(known_file(), json);
    }
    known
}

/// What can be told without a prompt: a fresh reading if the helper is installed or running,
/// otherwise the last one.
pub fn known() -> Option<Known> {
    match current_provider().ok()?.get_quiet() {
        Some(Ok(info)) => Some(remember(info)),
        _ => serde_json::from_slice(&std::fs::read(known_file()).ok()?).ok(),
    }
}

pub fn get() -> Result<ChargeLimitInfo, HelperError> {
    current_provider()?.get().map(|i| remember(i).info)
}

pub fn set(limit: ChargeLimit) -> Result<ChargeLimitInfo, HelperError> {
    current_provider()?.set(limit).map(|i| remember(i).info)
}

pub fn detect() -> Support {
    let m = machine();
    match provider_for(&m) {
        Some(p) => p.detect(),
        None => Support::NotSupported {
            reason: format!("No charge limit provider for {}", if m.manufacturer.is_empty() { "this machine" } else { &m.manufacturer }),
        },
    }
}
