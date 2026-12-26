use crate::model::{CableRecordSummary, PortSnapshot};
use crate::verdict::ClaimedWattage;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableLogEntry {
    pub id: String,
    pub label: String,
    pub notes: String,
    pub saved_unix_ms: i64,
    pub claimed: ClaimedWattage,
    pub port_label: String,
    pub summary: CableRecordSummary,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CableLog {
    pub version: u32,
    pub entries: Vec<CableLogEntry>,
}

impl CableLog {
    pub const CURRENT_VERSION: u32 = 1;

    pub fn load() -> io::Result<Self> {
        let path = default_log_path();
        if !path.exists() {
            return Ok(Self {
                version: Self::CURRENT_VERSION,
                entries: Vec::new(),
            });
        }
        let data = fs::read_to_string(path)?;
        let mut log: Self = serde_json::from_str(&data).unwrap_or_default();
        if log.version == 0 {
            log.version = Self::CURRENT_VERSION;
        }
        Ok(log)
    }

    pub fn save(&self) -> io::Result<()> {
        let path = default_log_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)?;
        fs::write(path, data)
    }

    pub fn upsert(&mut self, entry: CableLogEntry) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
        self.entries.sort_by(|a, b| b.saved_unix_ms.cmp(&a.saved_unix_ms));
    }
}

pub fn default_log_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(home) = dirs_home() {
            return home
                .join("Library/Application Support/wattcheck/cables.json");
        }
    }
    if let Some(home) = dirs_home() {
        return home.join(".config/wattcheck/cables.json");
    }
    PathBuf::from("cables.json")
}

fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn entry_from_port(
    port: &PortSnapshot,
    label: &str,
    notes: &str,
    claimed: ClaimedWattage,
) -> CableLogEntry {
    let id = format!(
        "{}-{}-{:04X}-{:04X}",
        port.port_number, port.cable.max_watts, port.cable.vendor_id, port.cable.product_id
    );
    CableLogEntry {
        id,
        label: label.to_string(),
        notes: notes.to_string(),
        saved_unix_ms: unix_ms_now(),
        claimed,
        port_label: port.label.clone(),
        summary: CableRecordSummary {
            e_marker_present: port.cable.e_marker_present,
            pd_revision: port.cable.pd_revision,
            max_watts: port.cable.max_watts,
            max_volts: port.cable.max_volts,
            max_amps: port.cable.max_amps,
            speed_label: port.cable.speed_label.clone(),
            cable_type_label: port.cable.cable_type_label.clone(),
            vendor_id: port.cable.vendor_id,
            product_id: port.cable.product_id,
            verdict: port.verdict.as_ref().map(|v| v.verdict),
        },
    }
}