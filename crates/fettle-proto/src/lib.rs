//! JSON lines protocol spoken over the named pipe between fettle and fettle-helper.
//! Every message is one line of JSON. The helper only accepts the commands below.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

/// Pipe name. The helper appends nothing else, the ACL limits it to the current user SID.
pub const PIPE_NAME: &str = r"\\.\pipe\fettle-helper-v1";

/// How long the helper stays alive without a request.
pub const IDLE_EXIT_SECS: u64 = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub version: u32,
    pub id: u64,
    pub command: Command,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum Command {
    ChargeLimitGet,
    ChargeLimitSet { limit: ChargeLimit },
    SmartRead { disk_number: u32 },
    MftScan { volume: char },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Response {
    pub version: u32,
    pub id: u64,
    pub result: Result<Payload, HelperError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum Payload {
    ChargeLimit { limit: ChargeLimit },
    Done,
    Smart { attributes: Vec<SmartAttribute>, overall_ok: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HelperError {
    VersionMismatch { expected: u32 },
    NotSupported { reason: String },
    BiosPasswordRequired,
    Failed { message: String },
}

/// Dell "Primary Battery Charge Configuration" modes, plus a plain stop limit for other brands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ChargeLimit {
    Off,
    Standard,
    Express,
    PrimarilyAc,
    Adaptive,
    Custom { start: u8, stop: u8 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SmartAttribute {
    pub id: u8,
    pub name: String,
    pub value: u8,
    pub worst: u8,
    pub threshold: u8,
    pub raw: u64,
    pub flagged: bool,
}

impl Request {
    pub fn new(id: u64, command: Command) -> Self {
        Self { version: PROTOCOL_VERSION, id, command }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trips_as_one_line() {
        let req = Request::new(7, Command::ChargeLimitSet { limit: ChargeLimit::Custom { start: 50, stop: 80 } });
        let line = serde_json::to_string(&req).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), req);
    }

    #[test]
    fn unknown_command_is_rejected() {
        let line = r#"{"version":1,"id":1,"command":{"type":"RunShell","cmd":"calc"}}"#;
        assert!(serde_json::from_str::<Request>(line).is_err());
    }
}
