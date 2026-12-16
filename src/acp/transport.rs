//! JSON-RPC 2.0 over a child's stdin and stdout, one message per line, as
//! ACP sends it. This file only frames and sorts messages; what they mean
//! is `mod.rs`'s business.

use std::io::Write;

use serde_json::{json, Value};

/// An error a JSON-RPC peer answered with.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Value,
}

/// One line from the agent, sorted.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// The answer to one of our requests.
    Response {
        id: u64,
        result: Result<Value, RpcError>,
    },
    /// The agent asks us something and waits (`session/request_permission`).
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    /// The agent tells us something (`session/update`).
    Notification { method: String, params: Value },
    /// Anything else: a log line some CLIs print on stdout, or an answer
    /// to an id we never sent. Skipped.
    Junk,
}

/// Sorts one line. Lines that are not a JSON object are junk, so a CLI
/// that prints a banner before it speaks ACP still works.
pub fn classify(line: &str) -> Incoming {
    let line = line.trim();
    if !line.starts_with('{') {
        return Incoming::Junk;
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Incoming::Junk;
    };
    let method = v["method"].as_str().map(str::to_string);
    let has_id = v.get("id").is_some_and(|i| !i.is_null());
    match (method, has_id) {
        (Some(method), true) => Incoming::Request {
            id: v["id"].clone(),
            method,
            params: v.get("params").cloned().unwrap_or(Value::Null),
        },
        (Some(method), false) => Incoming::Notification {
            method,
            params: v.get("params").cloned().unwrap_or(Value::Null),
        },
        (None, true) => {
            // Ours are numbers; some peers echo them back as strings.
            let id = v["id"]
                .as_u64()
                .or_else(|| v["id"].as_str().and_then(|s| s.parse().ok()));
            let Some(id) = id else {
                return Incoming::Junk;
            };
            let result = match v.get("error").filter(|e| !e.is_null()) {
                Some(e) => Err(RpcError {
                    code: e["code"].as_i64().unwrap_or(0),
                    message: e["message"].as_str().unwrap_or_default().to_string(),
                    data: e.get("data").cloned().unwrap_or(Value::Null),
                }),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            };
            Incoming::Response { id, result }
        }
        (None, false) => Incoming::Junk,
    }
}

/// Our side of the wire: numbers our requests and writes each message as
/// one line.
pub struct Wire {
    out: Box<dyn Write + Send>,
    next: u64,
}

impl Wire {
    pub fn new(out: Box<dyn Write + Send>) -> Wire {
        Wire { out, next: 1 }
    }

    fn line(&mut self, v: &Value) -> Result<(), String> {
        writeln!(self.out, "{v}")
            .and_then(|_| self.out.flush())
            .map_err(|e| format!("could not reach the agent: {e}"))
    }

    /// Sends a request; returns its id, which its answer will carry.
    pub fn request(&mut self, method: &str, params: Value) -> Result<u64, String> {
        let id = self.next;
        self.next += 1;
        self.line(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        Ok(id)
    }

    pub fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.line(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    pub fn respond(&mut self, id: &Value, result: Value) -> Result<(), String> {
        self.line(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    pub fn respond_error(&mut self, id: &Value, code: i64, message: &str) -> Result<(), String> {
        self.line(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_responses_requests_notifications_and_junk() {
        assert_eq!(
            classify(r#"{"jsonrpc":"2.0","id":3,"result":{"a":1}}"#),
            Incoming::Response {
                id: 3,
                result: Ok(json!({"a": 1}))
            }
        );
        assert_eq!(
            classify(r#"{"jsonrpc":"2.0","id":"4","error":{"code":-32003,"message":"busy"}}"#),
            Incoming::Response {
                id: 4,
                result: Err(RpcError {
                    code: -32003,
                    message: "busy".into(),
                    data: Value::Null
                })
            }
        );
        assert!(matches!(
            classify(r#"{"jsonrpc":"2.0","id":0,"method":"session/request_permission","params":{}}"#),
            Incoming::Request { method, .. } if method == "session/request_permission"
        ));
        assert!(matches!(
            classify(r#"{"jsonrpc":"2.0","method":"session/update","params":{"x":1}}"#),
            Incoming::Notification { method, .. } if method == "session/update"
        ));
        assert_eq!(classify("opencode v1.2 starting"), Incoming::Junk);
        assert_eq!(classify("{not json"), Incoming::Junk);
        assert_eq!(classify("running 1 test"), Incoming::Junk);
    }

    #[test]
    fn numbers_requests_and_writes_one_line_each() {
        let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
        struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Shared {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().write(b)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut w = Wire::new(Box::new(Shared(buf.clone())));
        assert_eq!(w.request("initialize", json!({})).unwrap(), 1);
        assert_eq!(w.request("session/new", json!({})).unwrap(), 2);
        w.notify("session/cancel", json!({"sessionId": "s"}))
            .unwrap();
        let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[2]["method"], "session/cancel");
        assert!(lines[2].get("id").is_none());
    }
}
