//! PDO / RDO decoding for negotiated contracts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FixedPdo {
    pub voltage_mv: u32,
    pub max_current_ma: u32,
    pub raw: u32,
}

impl FixedPdo {
    pub fn decode(raw: u32) -> Option<Self> {
        if (raw & 0b11) != 0 {
            return None;
        }
        let voltage_mv = ((raw >> 10) & 0x3FF) * 50;
        let max_current_ma = ((raw >> 20) & 0x3FF) * 10;
        Some(Self {
            voltage_mv,
            max_current_ma,
            raw,
        })
    }

    pub fn watts(&self) -> f64 {
        (self.voltage_mv as f64 * self.max_current_ma as f64) / 1_000_000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FixedRdo {
    pub operating_current_ma: u32,
    pub raw: u32,
}

impl FixedRdo {
    pub fn decode(raw: u32) -> Option<Self> {
        if (raw & 0b11) != 0 {
            return None;
        }
        let operating_current_ma = ((raw >> 0) & 0x3FF) * 10;
        Some(Self {
            operating_current_ma,
            raw,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NegotiatedContract {
    pub voltage_mv: u32,
    pub current_ma: u32,
    pub watts: f64,
}

pub fn contract_from_pdo_rdo(pdo: &FixedPdo, rdo: &FixedRdo) -> NegotiatedContract {
    let current_ma = rdo.operating_current_ma.min(pdo.max_current_ma);
    let watts = (pdo.voltage_mv as f64 * current_ma as f64) / 1_000_000.0;
    NegotiatedContract {
        voltage_mv: pdo.voltage_mv,
        current_ma,
        watts,
    }
}

pub fn decode_adapter_details(json: &serde_json::Value) -> Option<NegotiatedContract> {
    let watts = json.get("Wattage")?.as_i64()?;
    let volts = json
        .get("Voltage")
        .or_else(|| json.get("AdapterVoltage"))
        .and_then(|v| v.as_f64())?;
    let amps = json.get("Current").and_then(|v| v.as_f64()).or_else(|| {
        if volts > 0.0 {
            Some(watts as f64 / volts)
        } else {
            None
        }
    })?;
    Some(NegotiatedContract {
        voltage_mv: (volts * 1000.0).round() as u32,
        current_ma: (amps * 1000.0).round() as u32,
        watts: watts as f64,
    })
}