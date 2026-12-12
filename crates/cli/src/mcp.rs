use std::io::{BufRead, Write};
use std::path::PathBuf;

use puppetcraft_engine::{AccessPolicy, Session};
use serde_json::{Value, json};

pub fn run_stdio_mcp(read_root: PathBuf, write_root: PathBuf) -> Result<(), String> {
    let read_canon = std::fs::canonicalize(&read_root).map_err(|e| format!("invalid --automation-read-root {}: {e}", read_root.display()))?;
    let write_canon = std::fs::canonicalize(&write_root).map_err(|e| format!("invalid --automation-write-root {}: {e}", write_root.display()))?;
    if !read_canon.is_dir() {
        return Err(format!("--automation-read-root is not a directory: {}", read_canon.display()));
    }
    if !write_canon.is_dir() {
        return Err(format!("--automation-write-root is not a directory: {}", write_canon.display()));
    }

    let mut session = Session::default();
    session.access = AccessPolicy { read_roots: vec![read_canon], write_roots: vec![write_canon] };

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = handle_jsonrpc_line(&mut session, trimmed) {
            let serialized = serde_json::to_string(&response).map_err(|e| format!("serialize error: {e}"))?;
            writeln!(out, "{serialized}").map_err(|e| format!("stdout write error: {e}"))?;
            out.flush().map_err(|e| format!("stdout flush error: {e}"))?;
        }
    }
    Ok(())
}

pub fn handle_jsonrpc_line(session: &mut Session, line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(err) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("parse error: {err}") }
            }));
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications without an `id` produce no JSON-RPC response.
    let id = id?;

    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "puppetcraft-cli", "version": env!("CARGO_PKG_VERSION") }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => {
            let tools: Vec<Value> = Session::commands()
                .into_iter()
                .map(|cmd| {
                    json!({
                        "name": cmd.id,
                        "description": cmd.description,
                        "inputSchema": { "type": "object", "additionalProperties": true }
                    })
                })
                .collect();
            json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": tools } })
        }
        "tools/call" => {
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match session.execute(tool_name, &args) {
                Ok(result) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": result.to_string() }],
                        "isError": false
                    }
                }),
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": err.to_string() }],
                        "isError": true
                    }
                }),
            }
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method not found: {other}") }
        }),
    };

    Some(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_lists_tools_and_executes_command() {
        let mut session = Session::default();
        session.access = AccessPolicy { read_roots: vec![PathBuf::from("/sandbox/read")], write_roots: vec![PathBuf::from("/sandbox/write")] };

        let init = handle_jsonrpc_line(&mut session, r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#).expect("init response");
        assert_eq!(init["result"]["serverInfo"]["name"], "puppetcraft-cli");

        let list = handle_jsonrpc_line(&mut session, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).expect("tools/list response");
        let tools = list["result"]["tools"].as_array().expect("tools array");
        assert!(tools.iter().any(|t| t["name"] == "doc.rename"));
        assert!(tools.iter().any(|t| t["name"] == "scene.snapshot"));

        let call = handle_jsonrpc_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"doc.rename","arguments":{"title":"MCP Puppet"}}}"#,
        )
        .expect("tools/call response");
        assert_eq!(call["result"]["isError"], false);
        assert_eq!(session.document.title, "MCP Puppet");

        // Enforce AccessPolicy: writing outside write_root must fail.
        let denied = handle_jsonrpc_line(
            &mut session,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"doc.save","arguments":{"path":"/etc/escape.puppetcraft"}}}"#,
        )
        .expect("denied response");
        assert_eq!(denied["result"]["isError"], true);
    }
}
