use crate::pd::identity::CableIdentity;
use crate::pd::identity::PdRevision;
use crate::verdict::{Verdict, VerdictResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortSnapshot {
    pub id: String,
    pub label: String,
    pub port_number: u32,
    pub connected: bool,
    pub active: bool,
    pub transports_active: Vec<String>,
    pub hint: Option<String>,
    pub cable: CableIdentity,
    pub verdict: Option<VerdictResult>,
    pub source_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemReading {
    pub ports: Vec<PortSnapshot>,
    pub captured_unix_ms: i64,
    pub demo: bool,
}

/// Serializable summary for cable log entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableRecordSummary {
    pub e_marker_present: bool,
    pub pd_revision: PdRevision,
    pub max_watts: u32,
    pub max_volts: u32,
    pub max_amps: f64,
    pub speed_label: String,
    pub cable_type_label: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub verdict: Option<Verdict>,
}