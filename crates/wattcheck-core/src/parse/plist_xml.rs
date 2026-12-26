use base64::{engine::general_purpose::STANDARD, Engine as _};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::{Map, Number, Value};
use std::io;

/// Minimal XML plist → JSON `Value` parser for Apple `ioreg -a` dumps.
pub fn plist_from_xml(xml: &str) -> io::Result<Value> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Frame> = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if name == "key" {
                    stack.push(Frame::KeyMarker);
                } else {
                    stack.push(Frame::start(&name));
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let value = match name.as_str() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    _ => Value::Null,
                };
                attach_value(&mut stack, value);
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if name == "key" {
                    if matches!(stack.last(), Some(Frame::KeyMarker)) {
                        stack.pop();
                    }
                    buf.clear();
                    continue;
                }
                let Some(frame) = stack.pop() else {
                    break;
                };
                let value = frame.finish();
                if stack.is_empty() {
                    return Ok(value);
                }
                attach_value(&mut stack, value);
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().unwrap_or_default().trim().to_string();
                if text.is_empty() {
                    buf.clear();
                    continue;
                }
                if matches!(stack.last(), Some(Frame::KeyMarker)) {
                    stack.pop();
                    if let Some(Frame::Dict { pending_key, .. }) = stack.last_mut() {
                        *pending_key = Some(text);
                    }
                    buf.clear();
                    continue;
                }
                if let Some(top) = stack.last_mut() {
                    top.push_text(text);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, e)),
            _ => {}
        }
        buf.clear();
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "empty plist document",
    ))
}

fn attach_value(stack: &mut Vec<Frame>, value: Value) {
    let Some(parent) = stack.last_mut() else {
        return;
    };
    match parent {
        Frame::Dict { map, pending_key } => {
            let key = pending_key.take().unwrap_or_else(|| format!("_{}", map.len()));
            map.insert(key, value);
        }
        Frame::Array(items) => items.push(value),
        _ => {}
    }
}

enum Frame {
    KeyMarker,
    Dict {
        map: Map<String, Value>,
        pending_key: Option<String>,
    },
    Array(Vec<Value>),
    Scalar {
        kind: ScalarKind,
        text: String,
    },
}

enum ScalarKind {
    String,
    Integer,
    Data,
}

impl Frame {
    fn start(name: &str) -> Self {
        match name {
            "dict" | "plist" => Self::Dict {
                map: Map::new(),
                pending_key: None,
            },
            "array" => Self::Array(Vec::new()),
            "string" => Self::Scalar {
                kind: ScalarKind::String,
                text: String::new(),
            },
            "integer" => Self::Scalar {
                kind: ScalarKind::Integer,
                text: String::new(),
            },
            "data" => Self::Scalar {
                kind: ScalarKind::Data,
                text: String::new(),
            },
            _ => Self::Dict {
                map: Map::new(),
                pending_key: None,
            },
        }
    }

    fn push_text(&mut self, text: String) {
        if let Self::Scalar { text: buf, .. } = self {
            buf.push_str(&text);
        }
    }

    fn finish(self) -> Value {
        match self {
            Self::KeyMarker => Value::Null,
            Self::Dict { map, .. } => Value::Object(map),
            Self::Array(items) => Value::Array(items),
            Self::Scalar { kind, text } => match kind {
                ScalarKind::String => Value::String(text),
                ScalarKind::Integer => {
                    let n: i64 = text.parse().unwrap_or(0);
                    Value::Number(Number::from(n))
                }
                ScalarKind::Data => {
                    let bytes = STANDARD.decode(text.as_bytes()).unwrap_or_default();
                    Value::Array(
                        bytes
                            .iter()
                            .map(|b| Value::Number(Number::from(*b)))
                            .collect(),
                    )
                }
            },
        }
    }
}