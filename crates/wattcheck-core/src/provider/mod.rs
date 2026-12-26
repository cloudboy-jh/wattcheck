mod demo;

#[cfg(target_os = "macos")]
mod macos;

use crate::model::{PortSnapshot, SystemReading};
use crate::parse::ioreg::{build_cable_identity, find_sop_prime, merge_battery_adapter, parse_ioreg_plist};
use crate::verdict::{compute_verdict, ClaimedWattage};
use std::io;

pub trait PortProvider: Send + Sync {
    fn read_ports(&self) -> io::Result<SystemReading>;
    fn is_demo(&self) -> bool;
}

pub struct CombinedProvider {
    inner: Box<dyn PortProvider>,
    claimed: ClaimedWattage,
}

impl CombinedProvider {
    pub fn new(demo: bool, claimed: ClaimedWattage) -> Self {
        let inner: Box<dyn PortProvider> = if demo {
            Box::new(demo::DemoProvider)
        } else {
            #[cfg(target_os = "macos")]
            {
                Box::new(macos::MacOsProvider::default())
            }
            #[cfg(not(target_os = "macos"))]
            {
                Box::new(demo::DemoProvider)
            }
        };
        Self { inner, claimed }
    }

    pub fn set_claimed(&mut self, claimed: ClaimedWattage) {
        self.claimed = claimed;
    }

    pub fn refresh(&self) -> io::Result<SystemReading> {
        let mut reading = self.inner.read_ports()?;
        for port in &mut reading.ports {
            port.verdict = Some(compute_verdict(port, self.claimed));
        }
        Ok(reading)
    }
}

pub fn ports_from_cc_plist(xml: &str, demo: bool) -> io::Result<SystemReading> {
    let nodes = parse_ioreg_plist(xml)?;
    let captured_unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut ports = Vec::new();
    for (idx, node) in nodes.into_iter().enumerate() {
        let sop = find_sop_prime(&node);
        let cable = build_cable_identity(sop);
        let port_number = node.port_number.unwrap_or((idx + 1) as u32);
        let connected = node.active || !node.transports_active.is_empty() || cable.e_marker_present;
        let label = format!("Port {port_number}");
        let hint = if !connected {
            Some("macOS only exposes the cable e-marker after something is plugged into the far end of the cable.".into())
        } else {
            None
        };
        let mut snap = PortSnapshot {
            id: format!("port-{port_number}"),
            label,
            port_number,
            connected,
            active: node.active,
            transports_active: node.transports_active,
            hint,
            cable,
            verdict: None,
            source_name: if demo { "fixture" } else { "ioreg" }.into(),
        };
        snap.cable = merge_battery_adapter(snap.cable, None);
        ports.push(snap);
    }
    if ports.is_empty() {
        ports.push(empty_port(1));
    }
    Ok(SystemReading {
        ports,
        captured_unix_ms,
        demo,
    })
}

fn empty_port(n: u32) -> PortSnapshot {
    PortSnapshot {
        id: format!("port-{n}"),
        label: format!("Port {n}"),
        port_number: n,
        connected: false,
        active: false,
        transports_active: Vec::new(),
        hint: Some(
            "No IOPortTransportStateCC nodes found — empty port or unsupported hardware.".into(),
        ),
        cable: crate::pd::identity::unchipped_fallback(),
        verdict: None,
        source_name: "empty".into(),
    }
}

pub use demo::DemoProvider;

#[cfg(target_os = "macos")]
pub use macos::MacOsProvider;