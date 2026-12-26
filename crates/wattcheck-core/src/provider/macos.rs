#[cfg(target_os = "macos")]
use super::{ports_from_cc_plist, PortProvider};
#[cfg(target_os = "macos")]
use crate::model::SystemReading;
#[cfg(target_os = "macos")]
use crate::parse::ioreg::merge_battery_adapter;
#[cfg(target_os = "macos")]
use std::io;
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(target_os = "macos")]
#[derive(Default)]
pub struct MacOsProvider;

#[cfg(target_os = "macos")]
impl PortProvider for MacOsProvider {
    fn read_ports(&self) -> io::Result<SystemReading> {
        let cc_xml = run_ioreg("IOPortTransportStateCC")?;
        let mut reading = ports_from_cc_plist(&cc_xml, false)?;
        let battery_json = run_system_profiler_power().ok();
        for port in &mut reading.ports {
            port.cable = merge_battery_adapter(port.cable.clone(), battery_json.as_ref());
        }
        Ok(reading)
    }

    fn is_demo(&self) -> bool {
        false
    }
}

#[cfg(target_os = "macos")]
fn run_ioreg(class: &str) -> io::Result<String> {
    let output = Command::new("ioreg")
        .args(["-a", "-r", "-c", class])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "ioreg failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(target_os = "macos")]
fn run_system_profiler_power() -> io::Result<serde_json::Value> {
    let output = Command::new("system_profiler")
        .args(["SPPowerDataType", "-json"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("system_profiler failed"));
    }
    let root: serde_json::Value = serde_json::from_slice(&output.stdout)?;
  Ok(root)
}