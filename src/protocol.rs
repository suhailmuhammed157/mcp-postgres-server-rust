// src/protocol.rs
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── Incoming ───────────────────────────────────────────────────────────────
#[derive(Deserialize, Debug)]
pub struct Request {
    pub id:     Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

// ── Outgoing ───────────────────────────────────────────────────────────────
// MCP should have a single response type, which can be either a success or an error.
// The presence of the "result" field indicates success, while the presence of the "error" field indicates an error.
// Both fields are optional, but at least one must be present.
#[derive(Serialize)]
pub struct Response {
    pub jsonrpc: String,
    pub id:      Option<Value>,

    #[serde(skip_serializing_if = "Option::is_none")] //omit the key if none on serialization
    pub result: Option<Value>,

    #[serde(skip_serializing_if = "Option::is_none")] //omit the key if none on serialization
    pub error: Option<ErrorObj>,
}

/// Protocol-level errors (unknown method, bad JSON, etc.)
#[derive(Serialize)]
pub struct ErrorObj {
    pub code:    i32,
    pub message: String,
}

impl Response {
    pub fn ok(id:Option<Value>, result:Option<Value>)->Self{
        Self {
            jsonrpc: "2.0".into(),
            id,
            result,
            error: None
        }
    }

    pub fn err(id:Option<Value>, code:i32, message:impl Into<String>)->Self{
        Self {
            jsonrpc: "2.0".into(),
            id,
            result: None,
            error: Some(ErrorObj { code, message:message.into() })
        }
    }
}

pub mod codes {
    pub const PARSE_ERROR:      i32 = -32700;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INTERNAL_ERROR:   i32 = -32603;
}