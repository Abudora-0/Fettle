//! Dell "Primary Battery Charge Configuration" through the BIOS WMI provider in
//! root\dcim\sysman\biosattributes. Reading and writing need admin, so both go through the helper,
//! which also checks the live bounds and the write order. See docs/dell-spike.md.

use fettle_proto::{ChargeLimit, ChargeLimitInfo, Command, HelperError, Payload};
use wmi::WMIConnection;

use super::{ChargeLimitProvider, Support};
use crate::helper;

pub struct DellProvider;

impl ChargeLimitProvider for DellProvider {
    fn detect(&self) -> Support {
        // The namespace opens for normal users even though its classes need admin.
        if WMIConnection::with_namespace_path(r"root\dcim\sysman\biosattributes").is_ok() {
            Support::NeedsHelper { vendor: "Dell".into(), method: "BIOS WMI".into() }
        } else {
            Support::NotSupported { reason: "This Dell does not expose BIOS settings to Windows".into() }
        }
    }

    fn get(&self) -> Result<ChargeLimitInfo, HelperError> {
        expect_info(helper::request(Command::ChargeLimitGet)?)
    }

    fn get_quiet(&self) -> Option<Result<ChargeLimitInfo, HelperError>> {
        helper::request_quiet(Command::ChargeLimitGet).map(|r| r.and_then(expect_info))
    }

    fn set(&self, limit: ChargeLimit) -> Result<ChargeLimitInfo, HelperError> {
        expect_info(helper::request(Command::ChargeLimitSet { limit })?)
    }
}

fn expect_info(payload: Payload) -> Result<ChargeLimitInfo, HelperError> {
    match payload {
        Payload::ChargeLimit(info) => Ok(info),
        other => Err(HelperError::Failed { message: format!("unexpected helper reply: {other:?}") }),
    }
}
