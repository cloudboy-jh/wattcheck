use crate::pd::vdo::{
    CableCurrent, CableSpeed, CableType, CableVdo, CertStatVdo, IdHeaderVdo, ProductVdo,
    UfpProductType,
};
use crate::pd::{hex_vdo, FixedPdo, FixedRdo, NegotiatedContract};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PdRevision {
    Unknown,
    Pd2_0,
    Pd3_0,
    Pd3_1Epr,
}

impl PdRevision {
    pub fn from_spec_revision(rev: u32) -> Self {
        match rev {
            0 | 1 => Self::Pd2_0,
            2 => Self::Pd3_0,
            3 => Self::Pd3_1Epr,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Pd2_0 => "USB PD 2.0",
            Self::Pd3_0 => "USB PD 3.0",
            Self::Pd3_1Epr => "USB PD 3.1 (EPR capable)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawVdoFields {
    pub id_header: Option<String>,
    pub cert_stat: Option<String>,
    pub product: Option<String>,
    pub cable_vdo1: Option<String>,
    pub cable_vdo2: Option<String>,
    pub pdos: Vec<String>,
    pub rdos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableIdentity {
    pub e_marker_present: bool,
    pub pd_revision: PdRevision,
    pub id_header: Option<IdHeaderVdo>,
    pub cert_stat: Option<CertStatVdo>,
    pub product: Option<ProductVdo>,
    pub cable: Option<CableVdo>,
    pub vendor_id: u16,
    pub product_id: u16,
    pub max_watts: u32,
    pub max_volts: u32,
    pub max_amps: f64,
    pub speed_label: String,
    pub cable_type_label: String,
    pub length_label: Option<String>,
    pub negotiated: Option<NegotiatedContract>,
    pub raw: RawVdoFields,
}

pub fn decode_sop_prime_identity(
    spec_revision: u32,
    vendor_id: u16,
    product_id: u16,
    vdos: &[u32],
) -> CableIdentity {
    let pd_revision = PdRevision::from_spec_revision(spec_revision);
    let e_marker_present = !vdos.is_empty();

    let id_header = vdos.first().copied().map(IdHeaderVdo::decode);
    let cert_stat = vdos.get(1).copied().map(CertStatVdo::decode);
    let product = vdos.get(2).copied().map(ProductVdo::decode);

    let is_active = id_header
        .map(|h| h.ufp_product_type == UfpProductType::ActiveCable)
        .unwrap_or(false);

    let cable_vdo_raw = vdos.get(3).copied();
    let cable = cable_vdo_raw.map(|v| CableVdo::decode(v, is_active));

    let (vendor_id, product_id) = if let Some(p) = product {
        (
            id_header.map(|h| h.vendor_id).unwrap_or(vendor_id),
            p.product_id,
        )
    } else {
        (
            id_header.map(|h| h.vendor_id).unwrap_or(vendor_id),
            product_id,
        )
    };

    let (max_watts, max_volts, max_amps, speed_label, cable_type_label, length_label) =
        if let Some(ref c) = cable {
            (
                c.max_watts,
                c.max_volts(),
                c.current.max_amps(),
                c.speed.label().to_string(),
                match c.cable_type {
                    CableType::Passive => "Passive",
                    CableType::Active => "Active",
                }
                .to_string(),
                c.length_bucket_label().map(str::to_string),
            )
        } else {
            (
                60,
                20,
                3.0,
                "Unknown".into(),
                "Unknown".into(),
                None,
            )
        };

    let raw = RawVdoFields {
        id_header: vdos.first().map(|v| hex_vdo(*v)),
        cert_stat: vdos.get(1).map(|v| hex_vdo(*v)),
        product: vdos.get(2).map(|v| hex_vdo(*v)),
        cable_vdo1: cable_vdo_raw.map(hex_vdo),
        cable_vdo2: vdos.get(4).map(|v| hex_vdo(*v)),
        pdos: Vec::new(),
        rdos: Vec::new(),
    };

    CableIdentity {
        e_marker_present,
        pd_revision,
        id_header,
        cert_stat,
        product,
        cable,
        vendor_id,
        product_id,
        max_watts,
        max_volts,
        max_amps,
        speed_label,
        cable_type_label,
        length_label,
        negotiated: None,
        raw,
    }
}

pub fn unchipped_fallback() -> CableIdentity {
    decode_sop_prime_identity(2, 0, 0, &[])
}

pub fn attach_pdo_rdo(identity: &mut CableIdentity, pdos: &[u32], rdos: &[u32]) {
    identity.raw.pdos = pdos.iter().map(|p| hex_vdo(*p)).collect();
    identity.raw.rdos = rdos.iter().map(|r| hex_vdo(*r)).collect();
    if let (Some(pdo_raw), Some(rdo_raw)) = (pdos.first(), rdos.first()) {
        if let (Some(pdo), Some(rdo)) = (FixedPdo::decode(*pdo_raw), FixedRdo::decode(*rdo_raw)) {
            identity.negotiated = Some(crate::pd::contract_from_pdo_rdo(&pdo, &rdo));
        }
    }
}

pub fn passive_cable_vdo(speed: CableSpeed, current: CableCurrent, max_v_encoding: u32) -> u32 {
    let speed_bits = match speed {
        CableSpeed::Usb20 => 0,
        CableSpeed::Usb32Gen1 => 1,
        CableSpeed::Usb32Gen2 => 2,
        CableSpeed::Usb4Gen3 => 3,
        CableSpeed::Usb4Gen4 => 4,
    };
    let cur_bits = match current {
        CableCurrent::UsbDefault => 0,
        CableCurrent::ThreeAmp => 1,
        CableCurrent::FiveAmp => 2,
    };
    speed_bits | (cur_bits << 5) | (max_v_encoding << 9) | (1 << 13)
}