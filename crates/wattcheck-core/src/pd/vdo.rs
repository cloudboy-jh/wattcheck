//! USB Power Delivery 3.x VDO decoders (mirrors field layout used by WhatCable).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UfpProductType {
    Undefined,
    PdUsbHub,
    PdUsbPeripheral,
    PassiveCable,
    ActiveCable,
    Ama,
    Vpd,
    Other,
}

impl UfpProductType {
    pub fn from_bits(bits: u32) -> Self {
        match bits & 0b111 {
            0 => Self::Undefined,
            1 => Self::PdUsbHub,
            2 => Self::PdUsbPeripheral,
            3 => Self::PassiveCable,
            4 => Self::ActiveCable,
            5 => Self::Ama,
            6 => Self::Vpd,
            _ => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Undefined => "Unspecified",
            Self::PdUsbHub => "USB Hub",
            Self::PdUsbPeripheral => "USB Peripheral",
            Self::PassiveCable => "Passive cable",
            Self::ActiveCable => "Active cable",
            Self::Ama => "Alternate Mode Adapter",
            Self::Vpd => "VCONN-powered device",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DfpProductType {
    Undefined,
    PdUsbHub,
    Host,
    PowerBrick,
    Reserved,
}

impl DfpProductType {
    pub fn from_bits(bits: u32) -> Self {
        match bits & 0b111 {
            0 => Self::Undefined,
            1 => Self::PdUsbHub,
            2 => Self::Host,
            3 => Self::PowerBrick,
            _ => Self::Reserved,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Undefined => "Unspecified",
            Self::PdUsbHub => "USB Hub",
            Self::Host => "Host",
            Self::PowerBrick => "Power Brick",
            Self::Reserved => "Unspecified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdHeaderVdo {
    pub usb_comm_host: bool,
    pub usb_comm_device: bool,
    pub modal_operation: bool,
    pub ufp_product_type: UfpProductType,
    pub dfp_product_type: DfpProductType,
    pub vendor_id: u16,
}

impl IdHeaderVdo {
    pub fn decode(vdo: u32) -> Self {
        Self {
            usb_comm_host: (vdo >> 31) & 1 == 1,
            usb_comm_device: (vdo >> 30) & 1 == 1,
            modal_operation: (vdo >> 26) & 1 == 1,
            ufp_product_type: UfpProductType::from_bits((vdo >> 27) & 0b111),
            dfp_product_type: DfpProductType::from_bits((vdo >> 23) & 0b111),
            vendor_id: (vdo & 0xFFFF) as u16,
        }
    }

    pub fn is_cable(self) -> bool {
        matches!(
            self.ufp_product_type,
            UfpProductType::PassiveCable | UfpProductType::ActiveCable
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableSpeed {
    Usb20,
    Usb32Gen1,
    Usb32Gen2,
    Usb4Gen3,
    Usb4Gen4,
}

impl CableSpeed {
    pub fn from_bits(bits: u32) -> Option<Self> {
        match bits & 0b111 {
            0 => Some(Self::Usb20),
            1 => Some(Self::Usb32Gen1),
            2 => Some(Self::Usb32Gen2),
            3 => Some(Self::Usb4Gen3),
            4 => Some(Self::Usb4Gen4),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Usb20 => "USB 2.0 only",
            Self::Usb32Gen1 => "USB 3.2 Gen 1 (5 Gbps)",
            Self::Usb32Gen2 => "USB 3.2 Gen 2 (10 Gbps)",
            Self::Usb4Gen3 => "USB4 Gen 3 (40 Gbps)",
            Self::Usb4Gen4 => "USB4 Gen 4 (80 Gbps)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableCurrent {
    UsbDefault,
    ThreeAmp,
    FiveAmp,
}

impl CableCurrent {
    pub fn from_bits(bits: u32) -> Option<Self> {
        match bits & 0b11 {
            0 => Some(Self::UsbDefault),
            1 => Some(Self::ThreeAmp),
            2 => Some(Self::FiveAmp),
            _ => None,
        }
    }

    pub fn max_amps(self) -> f64 {
        match self {
            Self::UsbDefault | Self::ThreeAmp => 3.0,
            Self::FiveAmp => 5.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UsbDefault => "USB default (≤3 A)",
            Self::ThreeAmp => "3 A",
            Self::FiveAmp => "5 A",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableType {
    Passive,
    Active,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CableVdo {
    pub speed: CableSpeed,
    pub current: CableCurrent,
    pub max_watts: u32,
    pub cable_type: CableType,
    pub max_voltage_encoded: u32,
    pub cable_latency_encoded: u32,
    pub epr_capable: bool,
    pub raw: u32,
}

impl CableVdo {
    pub fn decode(vdo: u32, is_active: bool) -> Self {
        let speed_bits = vdo & 0b111;
        let speed = CableSpeed::from_bits(speed_bits).unwrap_or(CableSpeed::Usb20);
        let current_bits = (vdo >> 5) & 0b11;
        let current = CableCurrent::from_bits(current_bits).unwrap_or(CableCurrent::UsbDefault);
        let max_v = (vdo >> 9) & 0b11;
        let latency_bits = (vdo >> 13) & 0b1111;
        let epr_capable = (vdo >> 17) & 1 == 1;
        let cable_type = if is_active {
            CableType::Active
        } else {
            CableType::Passive
        };

        let volts: f64 = match max_v {
            3 => 50.0,
            _ => 20.0,
        };
        let deliverable_volts = volts.min(48.0);
        let watts = (deliverable_volts * current.max_amps()).round() as u32;

        Self {
            speed,
            current,
            max_watts: watts,
            cable_type,
            max_voltage_encoded: max_v,
            cable_latency_encoded: latency_bits,
            epr_capable,
            raw: vdo,
        }
    }

    pub fn max_volts(&self) -> u32 {
        match self.max_voltage_encoded {
            3 => 50,
            _ => 20,
        }
    }

    pub fn length_bucket_label(&self) -> Option<&'static str> {
        match self.cable_latency_encoded {
            0b0001 => Some("< 1 m (~10 ns)"),
            0b0010 => Some("1–2 m (~20 ns)"),
            0b0011 => Some("2–3 m (~30 ns)"),
            0b0100 => Some("3–4 m (~40 ns)"),
            0b0101 => Some("4–5 m (~50 ns)"),
            0b0110 => Some("5–6 m (~60 ns)"),
            0b0111 => Some("6–7 m (~70 ns)"),
            0b1000 => Some("> 7 m (~80 ns)"),
            0b1001 if self.cable_type == CableType::Active => Some("optical ~10 m"),
            0b1010 if self.cable_type == CableType::Active => Some("optical ~20 m"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertStatVdo {
    pub xid: u32,
}

impl CertStatVdo {
    pub fn decode(vdo: u32) -> Self {
        Self { xid: vdo }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductVdo {
    pub bcd_device: u16,
    pub product_id: u16,
}

impl ProductVdo {
    pub fn decode(vdo: u32) -> Self {
        Self {
            bcd_device: ((vdo >> 16) & 0xFFFF) as u16,
            product_id: (vdo & 0xFFFF) as u16,
        }
    }
}

pub fn vdo_from_le_bytes(data: &[u8]) -> Option<u32> {
    if data.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
}

pub fn hex_vdo(v: u32) -> String {
    format!("0x{v:08X}")
}