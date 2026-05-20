use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    protocol::{Request, Response, codes},
    tools,
};

// Parses one line and routes it to the right handler.
// Returns None for notifications (no "id" field = no reply expected).
pub async fn handle(line: &str, pool: &PgPool) -> Option<Response> {
    // Try to parse as a Request — return a parse error if malformed
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            // Can't echo an id back — we never parsed one
            return Some(Response::err(None, codes::PARSE_ERROR, e.to_string()));
        }
    };

    // Notifications have no "id" — MCP says don't reply to them
    if req.id.is_none() {
        return None;
    }

    let id = req.id.clone();

    let result = match req.method.as_str() {
        "initialize" => handle_initialize(),
        "tools/list" => handle_tools_list(),
        "tools/call" => handle_tools_call(req.params, pool).await,
        _ => {
            return Some(Response::err(
                id,
                codes::METHOD_NOT_FOUND,
                format!("unknown method: {}", req.method),
            ));
        }
    };

    Some(Response::ok(id, Some(result)))
}

// Returns server info and capabilities — called once at startup
fn handle_initialize() -> serde_json::Value {
    json!({
        "protocolVersion": "2024-11-05",
        "serverInfo": {
            "name":    "mcp-postgres-server",
            "version": "0.1.0"
        },
        "capabilities": {
            "tools": {}  // signals we support the tools feature
        }
    })
}

// Returns the list of tools Claude can call
fn handle_tools_list() -> serde_json::Value {
    json!({
        "tools": [
            {
                "name": "list_schema",
                "description": "List all tables and columns in the PostgreSQL database",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "run_query",
                "description": "Run a read-only SELECT query",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "sql": {
                            "type": "string",
                            "description": "A SELECT SQL statement"
                        }
                    },
                    "required": ["sql"]
                }
            },
            {
              "name": "get_procedure",
              "description": "Fetch the full source code and signature of a stored procedure or function",
              "inputSchema": {
                "type": "object",
                "properties": {
                      "schema": {
                        "type": "string",
                        "description": "Schema name — defaults to public if not provided"
                        },
                    "name": {
                      "type": "string",
                      "description": "Exact name of the procedure or function"
                    }
                },
              "required": ["name"]   // schema is optional
              }
            }
        ]
    })
}

async fn handle_tools_call(params: Option<serde_json::Value>, pool: &PgPool) -> serde_json::Value {
    // Pull "name" and "arguments" out of params
    let name = params
        .as_ref()
        .and_then(|p| p["name"].as_str())
        .unwrap_or("");

    let args = params.as_ref().and_then(|p| p.get("arguments"));

    eprintln!("[mcp] tool={} args={:?}", name, args);

    match name {
        "list_schema" => match tools::list_schema(pool).await {
            Ok(data) => tool_ok(data),
            Err(e) => tool_err(e.to_string()),
        },

        "run_query" => {
            // Extract the "sql" argument — return a tool error if missing
            let sql = match args.and_then(|a| a["sql"].as_str()) {
                Some(s) => s,
                None => return tool_err("missing required argument: sql".into()),
            };

            match tools::run_query(pool, sql).await {
                Ok(rows) => tool_ok(rows),
                Err(e) => tool_err(e.to_string()),
            }
        }
        "get_procedure" => {
            let name = match args.and_then(|a| a["name"].as_str()) {
                Some(s) => s,
                None => return tool_err("missing required argument: name".into()),
            };

            let schema = args.and_then(|a| a["schema"].as_str()).unwrap_or("public");

            match tools::get_procedure(pool, schema, name).await {
                Ok(data) => tool_ok(data),
                Err(e) => tool_err(e.to_string()),
            }
        }

        _ => tool_err(format!("unknown tool: {}", name)),
    }
}

/// Successful tool response — wraps data in the MCP content envelope
fn tool_ok(data: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": data.to_string() }],
        "isError": false
    })
}

/// Tool-level error — isError:true inside result, NOT the JSON-RPC error field
fn tool_err(msg: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": format!("Error: {}", msg) }],
        "isError": true
    })
}
