/// Best-effort USB-IF vendor lookup for common cable / PD controller vendors.
pub fn vendor_name(vid: u16) -> Option<&'static str> {
    match vid {
        0x05AC => Some("Apple"),
        0x2917 => Some("Anker"),
        0x291A => Some("Anker"),
        0x050D => Some("Belkin"),
        0x2C4D => Some("Cable Matters"),
        0x04B4 => Some("Cypress / Infineon"),
        0x0BDA => Some("Realtek"),
        0x1A86 => Some("WCH"),
        0x2E99 => Some("Hynetek"),
        0x17E9 => Some("DisplayLink"),
        0x2109 => Some("VIA Labs"),
        0x0424 => Some("Microchip / SMSC"),
        _ => None,
    }
}

/// Short display: `Apple (0x05AC)` or hex only.
pub fn vendor_label(vid: u16) -> String {
    match vendor_name(vid) {
        Some(name) => format!("{name} (0x{vid:04X})"),
        None if vid == 0 => "Unknown (0x0000)".into(),
        None => format!("0x{vid:04X}"),
    }
}