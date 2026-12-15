//! ACP's `session/update`s as the `Event`s the transcript already reads.
//!
//! Tool calls become the KodAct tools they match (`backend::tool_call`
//! knows how to show `Read`, `Edit`, `Write`, `Bash`, `Grep`, `WebFetch`),
//! so their rows, diffs and the Files tab work unchanged. A plan becomes a
//! `TodoWrite`, which the Plan tab and the transcript's task card read.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::backend::Event;

/// Which kind of text streamed last, so a switch starts a new block.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    Text,
    Thinking,
}

/// What we know of one tool call so far: ACP sends it in pieces.
#[derive(Debug, Clone, Default)]
struct Tool {
    title: String,
    kind: String,
    status: String,
    content: Vec<Value>,
    locations: Vec<Value>,
    raw_input: Value,
    raw_output: Value,
    /// Its `ToolUse` went out.
    shown: bool,
    /// Its `ToolResult` went out.
    done: bool,
}

#[derive(Default)]
pub struct Mapper {
    tools: HashMap<String, Tool>,
    last: Option<Block>,
    plans: u32,
    /// A diff with no old text is a new file (`Dialect`).
    pub new_file_without_old_text: bool,
    /// The latest context use the agent reported: (used, size).
    pub usage: Option<(u64, u64)>,
}

/// The agent's modes as (id, name).
pub fn modes(v: &Value) -> Option<(String, Vec<(String, String)>)> {
    let current = v["currentModeId"].as_str()?.to_string();
    let list = v["availableModes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = m["id"].as_str()?.to_string();
            let name = m["name"].as_str().unwrap_or(&id).to_string();
            Some((id, name))
        })
        .collect();
    Some((current, list))
}

impl Mapper {
    pub fn new(new_file_without_old_text: bool) -> Mapper {
        Mapper {
            new_file_without_old_text,
            ..Default::default()
        }
    }

    /// One `session/update`'s `update` object.
    pub fn update(&mut self, u: &Value) -> Vec<Event> {
        let kind = u["sessionUpdate"].as_str().unwrap_or_default();
        match kind {
            "agent_message_chunk" => self.text(Block::Text, &u["content"]),
            "agent_thought_chunk" => self.text(Block::Thinking, &u["content"]),
            "tool_call" => {
                let id = u["toolCallId"].as_str().unwrap_or_default().to_string();
                let mut t = Tool::default();
                merge(&mut t, u);
                self.tools.insert(id.clone(), t);
                self.after_tool(&id, false)
            }
            "tool_call_update" => {
                let id = u["toolCallId"].as_str().unwrap_or_default().to_string();
                let t = self.tools.entry(id.clone()).or_default();
                merge(t, u);
                self.after_tool(&id, true)
            }
            "plan" => self.plan(&u["entries"]),
            "current_mode_update" => match u["currentModeId"].as_str() {
                Some(m) => vec![Event::AgentMode(m.to_string())],
                None => vec![],
            },
            "available_commands_update" => {
                let list = u["availableCommands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| {
                        Some((
                            c["name"].as_str()?.to_string(),
                            c["description"].as_str().unwrap_or_default().to_string(),
                        ))
                    })
                    .collect();
                vec![Event::AgentCommands(list)]
            }
            "usage_update" => {
                if let (Some(used), Some(size)) = (u["used"].as_u64(), u["size"].as_u64()) {
                    self.usage = Some((used, size));
                }
                vec![]
            }
            _ => vec![],
        }
    }

    fn text(&mut self, block: Block, content: &Value) -> Vec<Event> {
        let text = match content["type"].as_str() {
            Some("text") => content["text"].as_str().unwrap_or_default().to_string(),
            Some("resource_link") => format!(
                "[{}]({})",
                content["name"].as_str().unwrap_or("link"),
                content["uri"].as_str().unwrap_or_default()
            ),
            _ => String::new(),
        };
        if text.is_empty() {
            return vec![];
        }
        let mut out = vec![];
        if self.last.is_some_and(|b| b != block) {
            out.push(Event::Break);
        }
        self.last = Some(block);
        out.push(match block {
            Block::Text => Event::Text(text),
            Block::Thinking => Event::Thinking(text),
        });
        out
    }

    /// A tool call changed: show it once there is enough to show, and its
    /// result once it ends.
    fn after_tool(&mut self, id: &str, update: bool) -> Vec<Event> {
        let new_file = self.new_file_without_old_text;
        let Some(t) = self.tools.get_mut(id) else {
            return vec![];
        };
        let ended = matches!(t.status.as_str(), "completed" | "failed");
        let mut out = vec![];
        if !t.shown && (ended || ready(t, update)) {
            t.shown = true;
            let (name, input) = kodact_tool(t, new_file);
            out.push(Event::ToolUse {
                id: id.to_string(),
                name,
                input,
            });
            self.last = None;
        }
        if ended && !t.done {
            t.done = true;
            out.push(Event::ToolResult {
                id: id.to_string(),
                output: tool_output(t),
                is_error: t.status == "failed",
                images: vec![],
            });
        }
        out
    }

    /// The tool a permission request is about, as the card should show it.
    /// Shows the call first if it wasn't yet, so the card has its row.
    pub fn ask_tool(&mut self, tool_call: &Value) -> (Vec<Event>, String, String, Value) {
        let id = tool_call["toolCallId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let t = self.tools.entry(id.clone()).or_default();
        merge(t, tool_call);
        let (name, input) = kodact_tool(t, self.new_file_without_old_text);
        let mut pre = vec![];
        if !t.shown {
            t.shown = true;
            pre.push(Event::ToolUse {
                id: id.clone(),
                name: name.clone(),
                input: input.clone(),
            });
            self.last = None;
        }
        (pre, id, name, input)
    }

    fn plan(&mut self, entries: &Value) -> Vec<Event> {
        self.plans += 1;
        let id = format!("acp-plan-{}", self.plans);
        let todos: Vec<Value> = entries
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                let content = e["content"].as_str().unwrap_or_default();
                json!({
                    "content": content,
                    "activeForm": content,
                    "status": e["status"].as_str().unwrap_or("pending"),
                })
            })
            .collect();
        self.last = None;
        vec![
            Event::ToolUse {
                id: id.clone(),
                name: "TodoWrite".into(),
                input: json!({ "todos": todos }),
            },
            Event::ToolResult {
                id,
                output: String::new(),
                is_error: false,
                images: vec![],
            },
        ]
    }

    /// The turn ended: calls the agent never closed are closed now, so no
    /// row keeps spinning.
    pub fn end_turn(&mut self, cancelled: bool) -> Vec<Event> {
        let mut out = vec![];
        let mut open: Vec<&String> = self
            .tools
            .iter()
            .filter(|(_, t)| t.shown && !t.done)
            .map(|(id, _)| id)
            .collect();
        open.sort();
        for id in open {
            out.push(Event::ToolResult {
                id: id.clone(),
                output: if cancelled {
                    "Stopped".into()
                } else {
                    String::new()
                },
                is_error: cancelled,
                images: vec![],
            });
        }
        self.tools.clear();
        self.last = None;
        out
    }
}

/// Folds one message about a tool call into what we know of it. Every field
/// but the id is optional in an update.
fn merge(t: &mut Tool, u: &Value) {
    if let Some(s) = u["title"].as_str() {
        t.title = s.to_string();
    }
    if let Some(s) = u["kind"].as_str() {
        t.kind = s.to_string();
    }
    if let Some(s) = u["status"].as_str() {
        t.status = s.to_string();
    }
    if let Some(c) = u["content"].as_array() {
        t.content = c.clone();
    }
    if let Some(l) = u["locations"].as_array() {
        t.locations = l.clone();
    }
    if !u["rawInput"].is_null() {
        t.raw_input = u["rawInput"].clone();
    }
    if !u["rawOutput"].is_null() {
        t.raw_output = u["rawOutput"].clone();
    }
}

/// Enough to show a row: an edit waits for its diff (its row and the Files
/// tab are built from it), other calls only for their input.
fn ready(t: &Tool, update: bool) -> bool {
    if t.kind == "edit" {
        return diffs(t).next().is_some() || edit_from_input(&t.raw_input).is_some();
    }
    update || t.status != "pending" || !t.raw_input.is_null() || !t.content.is_empty()
}

fn diffs(t: &Tool) -> impl Iterator<Item = &Value> {
    t.content.iter().filter(|c| c["type"] == "diff")
}

fn first_str<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()))
}

fn path_of(t: &Tool) -> String {
    first_str(&t.raw_input, &["file_path", "filePath", "path", "filename"])
        .map(str::to_string)
        .or_else(|| {
            t.locations
                .iter()
                .find_map(|l| l["path"].as_str().map(str::to_string))
        })
        .or_else(|| diffs(t).find_map(|d| d["path"].as_str().map(str::to_string)))
        .unwrap_or_default()
}

/// An edit spelled out in the call's input (OpenCode's `edit` and `write`
/// tools send these before their diff).
fn edit_from_input(raw: &Value) -> Option<(String, Option<String>, String)> {
    let path = first_str(raw, &["file_path", "filePath", "path"])?.to_string();
    if let Some(new) = raw["new_string"].as_str().or(raw["newString"].as_str()) {
        let old = raw["old_string"]
            .as_str()
            .or(raw["oldString"].as_str())
            .unwrap_or_default();
        return Some((path, Some(old.to_string()), new.to_string()));
    }
    let content = raw["content"].as_str()?;
    Some((path, None, content.to_string()))
}

/// The KodAct tool a call matches, with the input `backend::tool_call`
/// reads; the agent's own input rides along under `acp`.
fn kodact_tool(t: &Tool, new_file: bool) -> (String, Value) {
    let title = if t.title.is_empty() {
        t.kind.clone()
    } else {
        t.title.clone()
    };
    let raw = &t.raw_input;
    let (name, mut input) = match t.kind.as_str() {
        "read" => ("Read".to_string(), json!({ "file_path": path_of(t) })),
        "edit" => {
            let ds: Vec<&Value> = diffs(t).collect();
            if let Some(d) = ds.first() {
                let path = d["path"].as_str().unwrap_or_default().to_string();
                let new = d["newText"].as_str().unwrap_or_default();
                match d["oldText"].as_str() {
                    None if new_file => (
                        "Write".to_string(),
                        json!({ "file_path": path, "content": new }),
                    ),
                    old => {
                        let same_file: Vec<&&Value> = ds
                            .iter()
                            .filter(|d| d["path"].as_str() == Some(&path))
                            .collect();
                        if same_file.len() > 1 {
                            let edits: Vec<Value> = same_file
                                .iter()
                                .map(|d| {
                                    json!({
                                        "old_string": d["oldText"].as_str().unwrap_or_default(),
                                        "new_string": d["newText"].as_str().unwrap_or_default(),
                                    })
                                })
                                .collect();
                            (
                                "MultiEdit".to_string(),
                                json!({ "file_path": path, "edits": edits }),
                            )
                        } else {
                            (
                                "Edit".to_string(),
                                json!({
                                    "file_path": path,
                                    "old_string": old.unwrap_or_default(),
                                    "new_string": new,
                                }),
                            )
                        }
                    }
                }
            } else if let Some((path, old, new)) = edit_from_input(raw) {
                match old {
                    Some(old) => (
                        "Edit".to_string(),
                        json!({ "file_path": path, "old_string": old, "new_string": new }),
                    ),
                    None => (
                        "Write".to_string(),
                        json!({ "file_path": path, "content": new }),
                    ),
                }
            } else {
                (
                    "Edit".to_string(),
                    json!({ "file_path": path_of(t), "old_string": "", "new_string": "" }),
                )
            }
        }
        "execute" => {
            let command = match &raw["command"] {
                Value::String(s) => s.clone(),
                Value::Array(a) => a
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => title.clone(),
            };
            let mut v = json!({ "command": command });
            if let Some(d) = raw["description"].as_str() {
                v["description"] = json!(d);
            }
            ("Bash".to_string(), v)
        }
        "search" => {
            let mut v = json!({
                "pattern": first_str(raw, &["pattern", "query", "glob"]).unwrap_or(&title),
            });
            if let Some(p) = first_str(raw, &["path", "directory"]) {
                v["path"] = json!(p);
            }
            ("Grep".to_string(), v)
        }
        "fetch" => match first_str(raw, &["url"]) {
            Some(url) => ("WebFetch".to_string(), json!({ "url": url })),
            None => match first_str(raw, &["query"]) {
                Some(q) => ("WebSearch".to_string(), json!({ "query": q })),
                None => ("WebFetch".to_string(), json!({ "url": title })),
            },
        },
        _ => (title.clone(), json!({ "description": title })),
    };
    if !raw.is_null() {
        input["acp"] = raw.clone();
    }
    (name, input)
}

/// A call's result as text: what it said, or what it changed.
fn tool_output(t: &Tool) -> String {
    let mut parts = vec![];
    for c in &t.content {
        match c["type"].as_str() {
            Some("content") => {
                if let Some(s) = c["content"]["text"].as_str() {
                    parts.push(s.to_string());
                }
            }
            Some("diff") => parts.push(format!(
                "Changed {}",
                c["path"].as_str().unwrap_or("a file")
            )),
            _ => {}
        }
    }
    if parts.is_empty() {
        match &t.raw_output {
            Value::String(s) => parts.push(s.clone()),
            Value::Null => {}
            v => {
                if let Some(s) = first_str(v, &["output", "stdout", "result", "error"]) {
                    parts.push(s.to_string());
                } else {
                    parts.push(v.to_string());
                }
            }
        }
    }
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(m: &mut Mapper, v: Value) -> Vec<Event> {
        m.update(&v)
    }

    #[test]
    fn text_and_thinking_stream_with_a_break_between_them() {
        let mut m = Mapper::default();
        let mut ev = vec![];
        ev.extend(up(
            &mut m,
            json!({"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"hm"}}),
        ));
        ev.extend(up(
            &mut m,
            json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Hi"}}),
        ));
        ev.extend(up(&mut m, json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":" there"}})));
        assert_eq!(
            ev,
            vec![
                Event::Thinking("hm".into()),
                Event::Break,
                Event::Text("Hi".into()),
                Event::Text(" there".into()),
            ]
        );
    }

    #[test]
    fn a_command_shows_as_bash_and_ends_with_its_output() {
        let mut m = Mapper::default();
        // Pending with nothing to show yet: held back.
        assert!(up(&mut m, json!({"sessionUpdate":"tool_call","toolCallId":"t1","title":"bash","kind":"execute","status":"pending"})).is_empty());
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"in_progress","rawInput":{"command":"ls -la","description":"List files"}}),
        );
        assert_eq!(
            ev,
            vec![Event::ToolUse {
                id: "t1".into(),
                name: "Bash".into(),
                input: json!({"command":"ls -la","description":"List files","acp":{"command":"ls -la","description":"List files"}}),
            }]
        );
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed","content":[{"type":"content","content":{"type":"text","text":"a.txt"}}]}),
        );
        assert_eq!(
            ev,
            vec![Event::ToolResult {
                id: "t1".into(),
                output: "a.txt".into(),
                is_error: false,
                images: vec![]
            }]
        );
        // A later update to a finished call adds nothing.
        assert!(up(
            &mut m,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed"})
        )
        .is_empty());
    }

    #[test]
    fn an_edit_waits_for_its_diff_and_a_new_file_is_a_write() {
        let mut m = Mapper::default();
        assert!(up(&mut m, json!({"sessionUpdate":"tool_call","toolCallId":"e1","title":"edit","kind":"edit","status":"in_progress"})).is_empty());
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call_update","toolCallId":"e1","content":[{"type":"diff","path":"/p/a.rs","oldText":"a","newText":"b"}]}),
        );
        assert!(
            matches!(&ev[0], Event::ToolUse { name, input, .. } if name == "Edit" && input["old_string"] == "a" && input["new_string"] == "b" && input["file_path"] == "/p/a.rs")
        );

        let mut m = Mapper {
            new_file_without_old_text: true,
            ..Default::default()
        };
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"w1","title":"write","kind":"edit","status":"pending","content":[{"type":"diff","path":"/p/new.rs","oldText":null,"newText":"fn main(){}"}]}),
        );
        assert!(
            matches!(&ev[0], Event::ToolUse { name, input, .. } if name == "Write" && input["content"] == "fn main(){}")
        );

        // Without the fix, a null old text is an edit from nothing.
        let mut m = Mapper::default();
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"w1","kind":"edit","content":[{"type":"diff","path":"/p/new.rs","newText":"x"}]}),
        );
        assert!(matches!(&ev[0], Event::ToolUse { name, .. } if name == "Edit"));
    }

    #[test]
    fn an_edit_from_its_input_and_several_diffs_in_one_file() {
        let mut m = Mapper::default();
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"e2","kind":"edit","rawInput":{"filePath":"/p/b.rs","oldString":"x","newString":"y"}}),
        );
        assert!(
            matches!(&ev[0], Event::ToolUse { name, input, .. } if name == "Edit" && input["file_path"] == "/p/b.rs" && input["new_string"] == "y")
        );
        let mut m = Mapper::default();
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"e3","kind":"edit","content":[
            {"type":"diff","path":"/p/c.rs","oldText":"1","newText":"2"},
            {"type":"diff","path":"/p/c.rs","oldText":"3","newText":"4"}]}),
        );
        assert!(
            matches!(&ev[0], Event::ToolUse { name, input, .. } if name == "MultiEdit" && input["edits"].as_array().unwrap().len() == 2)
        );
    }

    #[test]
    fn reads_searches_fetches_and_others() {
        let mut m = Mapper::default();
        let name = |ev: Vec<Event>| match &ev[0] {
            Event::ToolUse { name, input, .. } => (name.clone(), input.clone()),
            _ => panic!(),
        };
        let (n, i) = name(up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"r","kind":"read","status":"in_progress","locations":[{"path":"/p/x.md"}]}),
        ));
        assert_eq!(
            (n.as_str(), i["file_path"].as_str()),
            ("Read", Some("/p/x.md"))
        );
        let (n, i) = name(up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"s","kind":"search","rawInput":{"pattern":"fn main","path":"src"}}),
        ));
        assert_eq!(
            (n.as_str(), i["pattern"].as_str(), i["path"].as_str()),
            ("Grep", Some("fn main"), Some("src"))
        );
        let (n, i) = name(up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"f","kind":"fetch","rawInput":{"url":"https://example.com"}}),
        ));
        assert_eq!(
            (n.as_str(), i["url"].as_str()),
            ("WebFetch", Some("https://example.com"))
        );
        let (n, _) = name(up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"o","kind":"other","title":"todowrite","status":"in_progress"}),
        ));
        assert_eq!(n, "todowrite");
    }

    #[test]
    fn a_plan_is_a_task_list() {
        let mut m = Mapper::default();
        let ev = up(
            &mut m,
            json!({"sessionUpdate":"plan","entries":[
            {"content":"Read the code","priority":"high","status":"completed"},
            {"content":"Fix it","priority":"high","status":"in_progress"}]}),
        );
        let Event::ToolUse { name, input, id } = &ev[0] else {
            panic!()
        };
        assert_eq!(name, "TodoWrite");
        assert_eq!(input["todos"][1]["status"], "in_progress");
        let call = crate::backend::tool_call(name, input);
        assert_eq!(
            call.note.as_deref().map(|s| s.to_string()),
            Some("1 of 2 done".into())
        );
        assert!(matches!(&ev[1], Event::ToolResult { id: r, .. } if r == id));
    }

    #[test]
    fn modes_commands_and_usage() {
        let mut m = Mapper::default();
        assert_eq!(
            up(
                &mut m,
                json!({"sessionUpdate":"current_mode_update","currentModeId":"plan"})
            ),
            vec![Event::AgentMode("plan".into())]
        );
        assert_eq!(
            up(
                &mut m,
                json!({"sessionUpdate":"available_commands_update","availableCommands":[{"name":"init","description":"Make AGENTS.md"}]})
            ),
            vec![Event::AgentCommands(vec![(
                "init".into(),
                "Make AGENTS.md".into()
            )])]
        );
        assert!(up(
            &mut m,
            json!({"sessionUpdate":"usage_update","used":1200,"size":200000})
        )
        .is_empty());
        assert_eq!(m.usage, Some((1200, 200000)));
        assert_eq!(
            modes(
                &json!({"currentModeId":"build","availableModes":[{"id":"build","name":"Build"},{"id":"plan","name":"Plan"}]})
            ),
            Some((
                "build".into(),
                vec![
                    ("build".into(), "Build".into()),
                    ("plan".into(), "Plan".into())
                ]
            ))
        );
    }

    #[test]
    fn the_end_of_a_turn_closes_calls_left_open() {
        let mut m = Mapper::default();
        up(
            &mut m,
            json!({"sessionUpdate":"tool_call","toolCallId":"t","kind":"execute","rawInput":{"command":"sleep 9"}}),
        );
        let ev = m.end_turn(true);
        assert_eq!(
            ev,
            vec![Event::ToolResult {
                id: "t".into(),
                output: "Stopped".into(),
                is_error: true,
                images: vec![]
            }]
        );
        assert!(m.end_turn(false).is_empty());
    }
}
