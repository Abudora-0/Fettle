//! JSON lines protocol spoken over the named pipe between fettle and fettle-helper.
//! Every message is one line of JSON. The helper only accepts the commands below.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

/// The full pipe name is this prefix plus the client's user SID, so two users never share a pipe.
pub const PIPE_PREFIX: &str = r"\\.\pipe\fettle-helper-v1-";

/// How long the helper stays alive without a request.
pub const IDLE_EXIT_SECS: u64 = 60;

/// Longest accepted request line. Anything bigger is a bug or an attack.
pub const MAX_LINE: usize = 16 * 1024;

pub fn pipe_name(user_sid: &str) -> String {
    format!("{PIPE_PREFIX}{user_sid}")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u32,
    pub id: u64,
    pub command: Command,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Command {
    Ping,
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
    Pong,
    ChargeLimit(ChargeLimitInfo),
    Smart { attributes: Vec<SmartAttribute>, overall_ok: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HelperError {
    VersionMismatch { expected: u32 },
    BadRequest { message: String },
    NotSupported { reason: String },
    BiosPasswordRequired,
    OutOfRange { message: String },
    Failed { message: String },
}

impl std::fmt::Display for HelperError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HelperError::VersionMismatch { expected } => write!(f, "helper speaks protocol {expected}"),
            HelperError::BadRequest { message } => write!(f, "bad request: {message}"),
            HelperError::NotSupported { reason } => write!(f, "{reason}"),
            HelperError::BiosPasswordRequired => write!(f, "a BIOS admin password is set, so the setting cannot be changed from Windows"),
            HelperError::OutOfRange { message } => write!(f, "{message}"),
            HelperError::Failed { message } => write!(f, "{message}"),
        }
    }
}

/// Firmware charge modes. Dell calls these "Primary Battery Charge Configuration".
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ChargeLimit {
    Standard,
    Express,
    PrimarilyAc,
    Adaptive,
    Custom { start: u8, stop: u8 },
}

/// What the firmware reports right now, plus what it accepts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChargeLimitInfo {
    pub limit: ChargeLimit,
    /// Modes this firmware offers, in the order it lists them.
    pub modes: Vec<String>,
    pub start_bounds: (u8, u8),
    pub stop_bounds: (u8, u8),
    /// Minimum distance between start and stop.
    pub min_gap: u8,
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

    #[test]
    fn extra_fields_are_rejected() {
        let line = r#"{"version":1,"id":1,"command":{"type":"Ping"},"exec":"calc"}"#;
        assert!(serde_json::from_str::<Request>(line).is_err());
    }

    #[test]
    fn response_with_error_round_trips() {
        let resp = Response { version: 1, id: 3, result: Err(HelperError::BiosPasswordRequired) };
        let line = serde_json::to_string(&resp).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&line).unwrap(), resp);
    }

    #[test]
    fn pipe_name_is_per_user() {
        assert_eq!(pipe_name("S-1-5-21-1"), r"\\.\pipe\fettle-helper-v1-S-1-5-21-1");
    }
}
