use super::{empty_port, ports_from_cc_plist, PortProvider};
use crate::model::SystemReading;
use std::io;

pub struct DemoProvider;

impl PortProvider for DemoProvider {
    fn read_ports(&self) -> io::Result<SystemReading> {
        let mut reading = ports_from_cc_plist(DEMO_IOREG_FIXTURE, true)?;
        reading.demo = true;
        Ok(reading)
    }

    fn is_demo(&self) -> bool {
        true
    }
}

/// Fixture with four synthetic ports covering verdict states.
const DEMO_IOREG_FIXTURE: &str = include_str!("../../tests/fixtures/demo_ports.plist");