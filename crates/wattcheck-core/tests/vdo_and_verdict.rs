use wattcheck_core::pd::identity::{decode_sop_prime_identity, passive_cable_vdo};
use wattcheck_core::pd::vdo::{CableCurrent, CableSpeed, CableVdo, IdHeaderVdo};
use wattcheck_core::provider::ports_from_cc_plist;
use wattcheck_core::verdict::{compute_verdict, ClaimedWattage, Verdict};

#[test]
fn passive_cable_id_header_decode() {
    let vdo = 0x1800_0000 | 0x1234;
    let h = IdHeaderVdo::decode(vdo);
    assert_eq!(h.vendor_id, 0x1234);
    assert!(h.is_cable());
}

#[test]
fn cable_vdo_60w_unchipped() {
    let vdo = passive_cable_vdo(CableSpeed::Usb20, CableCurrent::ThreeAmp, 0);
    let c = CableVdo::decode(vdo, false);
    assert_eq!(c.max_watts, 60);
    assert_eq!(c.speed, CableSpeed::Usb20);
}

#[test]
fn cable_vdo_100w_5a_pd3() {
    let vdo = passive_cable_vdo(CableSpeed::Usb4Gen3, CableCurrent::FiveAmp, 0);
    let c = CableVdo::decode(vdo, false);
    assert_eq!(c.max_watts, 100);
    assert_eq!(c.current, CableCurrent::FiveAmp);
}

#[test]
fn cable_vdo_240w_epr() {
    let vdo = passive_cable_vdo(CableSpeed::Usb4Gen4, CableCurrent::FiveAmp, 3);
    let c = CableVdo::decode(vdo, false);
    assert_eq!(c.max_volts(), 50);
    assert_eq!(c.max_watts, 240);
}

#[test]
fn empty_port_needs_load() {
    let xml = include_str!("fixtures/empty_port.plist");
    let reading = ports_from_cc_plist(xml, true).expect("parse");
    let port = &reading.ports[0];
    assert!(!port.connected);
    let v = compute_verdict(port, ClaimedWattage::W100);
    assert_eq!(v.verdict, Verdict::NeedsLoad);
}

#[test]
fn overclaimed_240w_label_on_100w_cable() {
    let xml = include_str!("fixtures/demo_ports.plist");
    let reading = ports_from_cc_plist(xml, true).expect("parse");
    let port = reading
        .ports
        .iter()
        .find(|p| p.port_number == 2)
        .expect("port 2");
    assert_eq!(port.cable.max_watts, 100);
    let v = compute_verdict(port, ClaimedWattage::W240);
    assert_eq!(v.verdict, Verdict::Overclaimed);
}

#[test]
fn pass_when_claim_within_marker() {
    let xml = include_str!("fixtures/demo_ports.plist");
    let reading = ports_from_cc_plist(xml, true).expect("parse");
    let port = reading
        .ports
        .iter()
        .find(|p| p.port_number == 3)
        .expect("port 3");
    assert_eq!(port.cable.max_watts, 240);
    let v = compute_verdict(port, ClaimedWattage::W240);
    assert_eq!(v.verdict, Verdict::Pass);
}

#[test]
fn no_e_marker_fallback() {
    let id = decode_sop_prime_identity(2, 0, 0, &[]);
    assert!(!id.e_marker_present);
    assert_eq!(id.max_watts, 60);
}