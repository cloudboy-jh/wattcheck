use crate::pd::identity::{attach_pdo_rdo, decode_sop_prime_identity};
use crate::pd::pdo::decode_adapter_details;
use crate::pd::vdo::vdo_from_le_bytes;
use super::plist_xml::plist_from_xml;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct ParsedPortNode {
    pub name: String,
    pub io_class: Option<String>,
    pub port_number: Option<u32>,
    pub active: bool,
    pub transports_active: Vec<String>,
    pub metadata: BTreeMap<String, Value>,
    pub children: Vec<ParsedPortNode>,
}

#[derive(Debug, Clone)]
pub struct SopPrimeData {
    pub spec_revision: u32,
    pub vendor_id: u16,
    pub product_id: u16,
    pub vdos: Vec<u32>,
    pub pdos: Vec<u32>,
    pub rdos: Vec<u32>,
}

pub fn parse_ioreg_plist(xml: &str) -> std::io::Result<Vec<ParsedPortNode>> {
    let root: Value = plist_from_xml(xml)?;
    let mut ports = Vec::new();
    walk_nodes(&root, None, &mut ports);
    Ok(ports)
}

fn walk_nodes(value: &Value, parent_class: Option<&str>, out: &mut Vec<ParsedPortNode>) {
    match value {
        Value::Array(items) => {
            for item in items {
                walk_nodes(item, parent_class, out);
            }
        }
        Value::Object(map) => {
            if !map.contains_key("IOClass") && !map.contains_key("IORegistryEntryChildren") {
                for child in map.values() {
                    walk_nodes(child, parent_class, out);
                }
                return;
            }
            let io_class = map
                .get("IOClass")
                .and_then(string_val)
                .or_else(|| map.get("IOClassName").and_then(string_val));
            let name = map
                .get("IOName")
                .or_else(|| map.get("name"))
                .and_then(string_val)
                .unwrap_or("Port");

            let is_cc_state = io_class.as_deref() == Some("IOPortTransportStateCC")
                || name.contains("IOPortTransportStateCC");

            if is_cc_state {
                let mut children = Vec::new();
                collect_child_nodes(map, &mut children);
                let mut node = ParsedPortNode {
                    name: name.to_string(),
                    io_class: io_class.map(str::to_string),
                    port_number: extract_port_number(map),
                    active: map
                        .get("Active")
                        .and_then(bool_val)
                        .unwrap_or(false),
                    transports_active: map
                        .get("TransportsActive")
                        .and_then(parse_transport_list)
                        .unwrap_or_default(),
                    metadata: flatten_metadata(map),
                    children,
                };
                if node.port_number.is_none() {
                    node.port_number = map
                        .get("ParentBuiltInPortNumber")
                        .and_then(uint_val)
                        .map(|n| n as u32);
                }
                out.push(node);
            } else if let Some(Value::Array(kids)) = map.get("IORegistryEntryChildren") {
                for kid in kids {
                    walk_nodes(kid, io_class.as_deref(), out);
                }
            }
        }
        _ => {}
    }
}

fn collect_child_nodes(map: &serde_json::Map<String, Value>, out: &mut Vec<ParsedPortNode>) {
    let Some(Value::Array(kids)) = map.get("IORegistryEntryChildren") else {
        return;
    };
    for kid in kids {
        if let Value::Object(child_map) = kid {
            let io_class = child_map
                .get("IOClass")
                .and_then(string_val)
                .unwrap_or("");
            let name = child_map
                .get("IOName")
                .or_else(|| child_map.get("name"))
                .and_then(string_val)
                .unwrap_or("child");
            let mut nested = Vec::new();
            collect_child_nodes(child_map, &mut nested);
            let meta = flatten_metadata(child_map);
            out.push(ParsedPortNode {
                name: name.to_string(),
                io_class: Some(io_class.to_string()),
                port_number: None,
                active: child_map.get("Active").and_then(bool_val).unwrap_or(false),
                transports_active: child_map
                    .get("TransportsActive")
                    .and_then(parse_transport_list)
                    .unwrap_or_default(),
                metadata: meta,
                children: nested,
            });
        }
    }
}

pub fn find_sop_prime(node: &ParsedPortNode) -> Option<SopPrimeData> {
    for child in &node.children {
        if let Some(data) = sop_from_node(child) {
            return Some(data);
        }
        if let Some(nested) = find_sop_prime(child) {
            return Some(nested);
        }
    }
    sop_from_node(node)
}

fn sop_from_node(node: &ParsedPortNode) -> Option<SopPrimeData> {
    let class = node.io_class.as_deref()?;
    let is_sop = class.contains("IOPortTransportComponentCCUSBPDSOPp")
        || class.contains("IOPortTransportComponentCCUSBPDSOP")
        || node.name.contains("SOP'");
    if !is_sop && node.metadata.get("VDOs").is_none() {
        return None;
    }
    let meta = &node.metadata;
    let spec_revision = meta
        .get("Specification Revision")
        .or_else(|| meta.get("SpecificationRevision"))
        .and_then(uint_val)
        .unwrap_or(2) as u32;
    let vendor_id = meta
        .get("Vendor ID")
        .or_else(|| meta.get("VendorID"))
        .and_then(uint_val)
        .unwrap_or(0) as u16;
    let product_id = meta
        .get("Product ID")
        .or_else(|| meta.get("ProductID"))
        .and_then(uint_val)
        .unwrap_or(0) as u16;
    let vdos = extract_vdos(meta);
    if vdos.is_empty() && class.contains("SOP") == false {
        return None;
    }
    Some(SopPrimeData {
        spec_revision,
        vendor_id,
        product_id,
        vdos,
        pdos: extract_pdos(meta),
        rdos: extract_rdos(meta),
    })
}

pub fn build_cable_identity(sop: Option<SopPrimeData>) -> crate::pd::identity::CableIdentity {
    let Some(sop) = sop else {
        return crate::pd::identity::unchipped_fallback();
    };
    let mut id = decode_sop_prime_identity(
        sop.spec_revision,
        sop.vendor_id,
        sop.product_id,
        &sop.vdos,
    );
    if !sop.pdos.is_empty() || !sop.rdos.is_empty() {
        attach_pdo_rdo(&mut id, &sop.pdos, &sop.rdos);
    }
    id
}

pub fn merge_battery_adapter(
    mut identity: crate::pd::identity::CableIdentity,
    battery_json: Option<&serde_json::Value>,
) -> crate::pd::identity::CableIdentity {
    if identity.negotiated.is_none() {
        if let Some(json) = battery_json {
            if let Some(details) = json.get("AdapterDetails") {
                identity.negotiated = decode_adapter_details(details);
            }
        }
    }
    identity
}

fn extract_port_number(map: &serde_json::Map<String, Value>) -> Option<u32> {
    map.get("ParentBuiltInPortNumber")
        .and_then(uint_val)
        .map(|n| n as u32)
        .or_else(|| {
            map.get("PortNumber")
                .and_then(uint_val)
                .map(|n| n as u32)
        })
}

fn flatten_metadata(map: &serde_json::Map<String, Value>) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for (k, v) in map {
        if k == "IORegistryEntryChildren" {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    if let Some(Value::Object(meta)) = map.get("Metadata") {
        for (k, v) in meta {
            out.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    out
}

fn extract_vdos(meta: &BTreeMap<String, Value>) -> Vec<u32> {
    if let Some(Value::Array(arr)) = meta.get("VDOs") {
        return arr.iter().filter_map(vdo_value).collect();
    }
    if let Some(Value::Array(arr)) = meta.get("VDOs (SOP1)") {
        return arr.iter().filter_map(vdo_value).collect();
    }
    Vec::new()
}

fn extract_pdos(meta: &BTreeMap<String, Value>) -> Vec<u32> {
    meta.get("PDOs")
        .or_else(|| meta.get("SourcePDOs"))
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(vdo_value).collect())
        .unwrap_or_default()
}

fn extract_rdos(meta: &BTreeMap<String, Value>) -> Vec<u32> {
    meta.get("RDOs")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(vdo_value).collect())
        .unwrap_or_default()
}

fn vdo_value(v: &Value) -> Option<u32> {
    match v {
        Value::Array(bytes) => {
            let data: Vec<u8> = bytes
                .iter()
                .filter_map(|b| b.as_u64().map(|n| n as u8))
                .collect();
            vdo_from_le_bytes(&data)
        }
        Value::Number(i) => i.as_u64().map(|n| n as u32),
        Value::String(s) => parse_hex_vdo(s),
        _ => None,
    }
}

fn parse_hex_vdo(s: &str) -> Option<u32> {
    let t = s.trim().trim_start_matches("0x");
    u32::from_str_radix(t, 16).ok()
}

fn parse_transport_list(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::String(s) => {
            let inner = s.trim().trim_start_matches('[').trim_end_matches(']');
            Some(
                inner
                    .split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect(),
            )
        }
        Value::Array(arr) => Some(
            arr.iter()
                .filter_map(string_val)
                .map(str::to_string)
                .collect(),
        ),
        _ => None,
    }
}

fn string_val(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn bool_val(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

fn uint_val(v: &Value) -> Option<u64> {
    match v {
        Value::Number(i) => i.as_u64(),
        _ => None,
    }
}