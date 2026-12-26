use crate::model::PortSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimedWattage {
    Auto,
    W60,
    W100,
    W140,
    W240,
}

impl ClaimedWattage {
    pub fn watts(self) -> Option<u32> {
        match self {
            Self::Auto => None,
            Self::W60 => Some(60),
            Self::W100 => Some(100),
            Self::W140 => Some(140),
            Self::W240 => Some(240),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto / Just Inspect",
            Self::W60 => "60W",
            Self::W100 => "100W",
            Self::W140 => "140W",
            Self::W240 => "240W",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Overclaimed,
    NoEMarker,
    NeedsLoad,
    InspectOnly,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Overclaimed => "OVERCLAIMED",
            Self::NoEMarker => "NO E-MARKER",
            Self::NeedsLoad => "NEEDS LOAD",
            Self::InspectOnly => "INSPECT",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictResult {
    pub verdict: Verdict,
    pub explanation: String,
    pub claimed_watts: Option<u32>,
}

pub fn compute_verdict(port: &PortSnapshot, claimed: ClaimedWattage) -> VerdictResult {
    let cable = &port.cable;

    if !port.connected || (!port.active && port.transports_active.is_empty() && !cable.e_marker_present)
    {
        return VerdictResult {
            verdict: Verdict::NeedsLoad,
            explanation: port.hint.clone().unwrap_or_else(|| {
                "Port looks empty. macOS only reads a cable e-marker when a charger or USB-C device is on the other end — plug one in and refresh.".into()
            }),
            claimed_watts: claimed.watts(),
        };
    }

    let claimed_watts = claimed.watts();

    if claimed == ClaimedWattage::Auto {
        return VerdictResult {
            verdict: Verdict::InspectOnly,
            explanation: format!(
                "E-marker reports up to {}W ({}V / {}A). No jacket rating selected.",
                cable.max_watts, cable.max_volts, format_amps(cable.max_amps)
            ),
            claimed_watts: None,
        };
    }

    if !cable.e_marker_present {
        let cap = 60u32;
        let explanation = format!(
            "No e-marker detected; safe max is {cap}W (20V/3A unchipped fallback). Jacket claims {}W.",
            claimed_watts.unwrap_or(0)
        );
        return VerdictResult {
            verdict: if claimed_watts.unwrap_or(0) > cap {
                Verdict::NoEMarker
            } else {
                Verdict::Pass
            },
            explanation,
            claimed_watts,
        };
    }

    let cap = cable.max_watts;
    if let Some(claimed_w) = claimed_watts {
        if claimed_w > cap {
            let epr_note = if cable.max_volts >= 48 {
                ", EPR"
            } else if cable.max_volts > 20 {
                ""
            } else {
                ", no EPR"
            };
            return VerdictResult {
                verdict: Verdict::Overclaimed,
                explanation: format!(
                    "Jacket claims {claimed_w}W, e-marker caps at {cap}W ({}V/{}{epr_note})",
                    cable.max_volts,
                    format_amps(cable.max_amps)
                ),
                claimed_watts,
            };
        }
    }

    VerdictResult {
        verdict: Verdict::Pass,
        explanation: format!(
            "E-marker supports up to {}W ({}V / {}A); jacket claim {}W is within spec.",
            cap,
            cable.max_volts,
            format_amps(cable.max_amps),
            claimed_watts.unwrap_or(0)
        ),
        claimed_watts,
    }
}

fn format_amps(a: f64) -> String {
    if (a - a.round()).abs() < 0.01 {
        format!("{}A", a.round() as u32)
    } else {
        format!("{a:.1}A")
    }
}