//! The ACP client against scripted agents: `Core` line by line, then whole
//! processes. The process tests run this test binary itself as the agent
//! (`fake_agent`, ignored unless asked for by name), so they need nothing
//! installed and run the same on Windows.

use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use super::*;
use crate::agents::AgentKind;

/// What `Core` wrote, readable from the test.
#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);

impl Write for Out {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Out {
    /// Every message written since the last call.
    fn take(&self) -> Vec<Value> {
        let bytes = std::mem::take(&mut *self.0.lock().unwrap());
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

struct Busy;
impl dialect::Dialect for Busy {
    fn kind(&self) -> AgentKind {
        AgentKind::Omp
    }
    fn is_busy(&self, e: &RpcError) -> bool {
        e.code == -32003
    }
}

fn core(resume: Option<&str>) -> (Core, Out) {
    let out = Out::default();
    let c = Core::new(
        Box::new(dialect::Plain(AgentKind::Opencode)),
        Box::new(out.clone()),
        "/work".into(),
        resume.map(str::to_string),
    );
    (c, out)
}

fn reply(id: &Value, result: Value) -> String {
    json!({"jsonrpc":"2.0","id":id,"result":result}).to_string()
}

/// Initialize and open a session; returns the session id.
fn ready(c: &mut Core, out: &Out) {
    c.start().unwrap();
    let init = out.take().remove(0);
    assert_eq!(init["method"], "initialize");
    assert_eq!(init["params"]["protocolVersion"], 1);
    assert_eq!(init["params"]["clientCapabilities"]["terminal"], false);
    c.on_line(&reply(&init["id"], json!({"protocolVersion":1,"agentCapabilities":{"loadSession":true,"promptCapabilities":{"image":true}}})));
    let new = out.take().remove(0);
    assert_eq!(new["method"], "session/new");
    assert_eq!(new["params"]["cwd"], "/work");
    let ev = c.on_line(&reply(&new["id"], json!({"sessionId":"s1","modes":{"currentModeId":"build","availableModes":[{"id":"build","name":"Build"},{"id":"plan","name":"Plan"}]}})));
    assert_eq!(
        ev,
        vec![Event::AgentSession {
            id: "s1".into(),
            modes: vec![
                ("build".into(), "Build".into()),
                ("plan".into(), "Plan".into())
            ],
            mode: Some("build".into()),
        }]
    );
}

#[test]
fn a_message_before_the_session_opens_waits_for_it() {
    let (mut c, out) = core(None);
    c.start().unwrap();
    let init = out.take().remove(0);
    assert!(c
        .prompt(vec![json!({"type":"text","text":"hi"})])
        .unwrap()
        .is_empty());
    c.on_line(&reply(&init["id"], json!({"agentCapabilities":{}})));
    let new = out.take().remove(0);
    c.on_line(&reply(&new["id"], json!({"sessionId":"s9"})));
    let sent = out.take();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["method"], "session/prompt");
    assert_eq!(sent[0]["params"]["sessionId"], "s9");
    assert_eq!(sent[0]["params"]["prompt"][0]["text"], "hi");
}

#[test]
fn one_prompt_at_a_time_and_the_answer_ends_the_turn() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    c.prompt(vec![json!({"type":"text","text":"one"})]).unwrap();
    c.prompt(vec![json!({"type":"text","text":"two"})]).unwrap();
    let sent = out.take();
    assert_eq!(sent.len(), 1, "the second waits");
    let ev = c.on_line(&json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Done"}}}}).to_string());
    assert_eq!(ev, vec![Event::Text("Done".into())]);
    let ev = c.on_line(&reply(&sent[0]["id"], json!({"stopReason":"end_turn"})));
    assert!(matches!(&ev[0], Event::TurnEnd { error: None, .. }));
    let next = out.take();
    assert_eq!(next[0]["params"]["prompt"][0]["text"], "two");
    let ev = c.on_line(&reply(&next[0]["id"], json!({"stopReason":"refusal"})));
    assert!(matches!(&ev[0], Event::TurnEnd { error: Some(_), .. }));
}

#[test]
fn a_permission_card_is_answered_with_the_agents_option() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    let ev = c.on_line(&json!({"jsonrpc":"2.0","id":0,"method":"session/request_permission","params":{
        "sessionId":"s1",
        "toolCall":{"toolCallId":"t1","title":"rm","kind":"execute","rawInput":{"command":"rm -rf build"}},
        "options":[{"optionId":"once","name":"Allow","kind":"allow_once"},{"optionId":"no","name":"Reject","kind":"reject_once"}]}}).to_string());
    assert!(matches!(&ev[0], Event::ToolUse { name, .. } if name == "Bash"));
    let Event::Ask {
        request_id,
        tool_name,
        input,
        ..
    } = &ev[1]
    else {
        panic!("{ev:?}")
    };
    assert_eq!(tool_name, "Bash");
    assert_eq!(input["command"], "rm -rf build");
    c.answer(request_id, false, Scope::Once).unwrap();
    let sent = out.take();
    assert_eq!(sent[0]["id"], 0);
    assert_eq!(sent[0]["result"]["outcome"]["optionId"], "no");
    // A second answer to the same card sends nothing.
    c.answer(request_id, true, Scope::Once).unwrap();
    assert!(out.take().is_empty());
}

#[test]
fn stop_cancels_the_turn_and_every_open_card() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    c.prompt(vec![json!({"type":"text","text":"go"})]).unwrap();
    let prompt = out.take().remove(0);
    let ev = c.on_line(&json!({"jsonrpc":"2.0","id":"p-1","method":"session/request_permission","params":{"toolCall":{"toolCallId":"t2","kind":"edit","content":[{"type":"diff","path":"/work/a","oldText":"a","newText":"b"}]},"options":[{"optionId":"y","kind":"allow_once"}]}}).to_string());
    let Some(Event::Ask { request_id, .. }) = ev.last() else {
        panic!()
    };
    let ev = c.cancel();
    assert_eq!(
        ev,
        vec![Event::CancelAsk {
            request_id: request_id.clone()
        }]
    );
    let sent = out.take();
    assert_eq!(sent[0]["method"], "session/cancel");
    assert_eq!(sent[1]["id"], "p-1");
    assert_eq!(sent[1]["result"]["outcome"]["outcome"], "cancelled");
    let ev = c.on_line(&reply(&prompt["id"], json!({"stopReason":"cancelled"})));
    assert!(matches!(&ev[0], Event::ToolResult { is_error: true, .. }));
    assert!(matches!(&ev[1], Event::TurnEnd { error: None, .. }));
}

#[test]
fn a_reopened_session_skips_its_replay_and_falls_back_when_gone() {
    let (mut c, out) = core(Some("old"));
    c.start().unwrap();
    let init = out.take().remove(0);
    c.on_line(&reply(
        &init["id"],
        json!({"agentCapabilities":{"loadSession":true}}),
    ));
    let load = out.take().remove(0);
    assert_eq!(load["method"], "session/load");
    assert_eq!(load["params"]["sessionId"], "old");
    // The history it replays is not shown again.
    let replay = json!({"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"old words"}}}});
    assert!(c.on_line(&replay.to_string()).is_empty());
    let ev = c.on_line(&reply(&load["id"], Value::Null));
    assert!(matches!(&ev[0], Event::AgentSession { id, .. } if id == "old"));

    let (mut c, out) = core(Some("gone"));
    c.start().unwrap();
    let init = out.take().remove(0);
    c.on_line(&reply(
        &init["id"],
        json!({"agentCapabilities":{"loadSession":true}}),
    ));
    let load = out.take().remove(0);
    let ev = c.on_line(&json!({"jsonrpc":"2.0","id":load["id"],"error":{"code":-32002,"message":"Session not found"}}).to_string());
    assert!(matches!(&ev[0], Event::Status(_)));
    assert_eq!(out.take()[0]["method"], "session/new");

    // An agent that can't reopen sessions starts a new one straight away.
    let (mut c, out) = core(Some("x"));
    c.start().unwrap();
    let init = out.take().remove(0);
    c.on_line(&reply(&init["id"], json!({"agentCapabilities":{}})));
    assert_eq!(out.take()[0]["method"], "session/new");
}

#[test]
fn a_busy_agent_gets_the_message_again() {
    let out = Out::default();
    let mut c = Core::new(Box::new(Busy), Box::new(out.clone()), "/work".into(), None);
    ready(&mut c, &out);
    c.prompt(vec![json!({"type":"text","text":"again"})])
        .unwrap();
    let p = out.take().remove(0);
    let ev = c.on_line(
        &json!({"jsonrpc":"2.0","id":p["id"],"error":{"code":-32003,"message":"busy"}}).to_string(),
    );
    assert!(ev.is_empty());
    assert!(c.retry_soon);
    c.pump();
    let again = out.take();
    assert_eq!(again[0]["params"]["prompt"][0]["text"], "again");
}

#[test]
fn errors_end_the_turn_with_one_line() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    c.prompt(vec![json!({"type":"text","text":"x"})]).unwrap();
    let p = out.take().remove(0);
    let ev = c.on_line(
        &json!({"jsonrpc":"2.0","id":p["id"],"error":{"code":429,"message":"Too Many Requests"}})
            .to_string(),
    );
    assert!(matches!(&ev[0], Event::TurnEnd { error: Some(e), .. } if e.contains("rate limit")));
    // A failed start says why and refuses messages.
    let (mut c, out) = core(None);
    c.start().unwrap();
    let init = out.take().remove(0);
    let ev = c.on_line(&json!({"jsonrpc":"2.0","id":init["id"],"error":{"code":-32000,"message":"Authentication required"}}).to_string());
    assert_eq!(
        ev,
        vec![Event::Error("OpenCode: Authentication required".into())]
    );
    assert!(c.prompt(vec![]).is_err());
}

#[test]
fn the_mode_chip_maps_to_the_agents_modes() {
    let out = Out::default();
    struct Oc;
    impl dialect::Dialect for Oc {
        fn kind(&self) -> AgentKind {
            AgentKind::Opencode
        }
        fn default_mode(&self) -> &'static str {
            "build"
        }
    }
    let mut c = Core::new(Box::new(Oc), Box::new(out.clone()), "/work".into(), None);
    ready(&mut c, &out);
    let (rid, ev) = c.set_mode(ModeId::Plan);
    assert!(ev.is_empty());
    let sent = out.take().remove(0);
    assert_eq!(sent["method"], "session/set_mode");
    assert_eq!(sent["params"]["modeId"], "plan");
    let ev = c.on_line(&reply(&sent["id"], json!({})));
    assert!(
        matches!(&ev[0], Event::ControlReply { request_id, result: Ok(_) } if *request_id == rid)
    );
    let (_, _) = c.set_mode(ModeId::AcceptEdits);
    assert_eq!(out.take()[0]["params"]["modeId"], "build");
}

#[test]
fn attachments_become_acp_blocks() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    let blocks = c.blocks(&json!([
        {"type":"text","text":"look"},
        {"type":"image","source":{"type":"base64","media_type":"image/png","data":"AAA"}},
        {"type":"document","source":{"type":"base64","media_type":"application/pdf","data":"BBB"},"title":"a.pdf"}
    ]));
    assert_eq!(
        blocks.len(),
        2,
        "no embedded context offered: the PDF stays out"
    );
    assert_eq!(
        blocks[1],
        json!({"type":"image","mimeType":"image/png","data":"AAA"})
    );
}

#[test]
fn requests_this_client_doesnt_offer_are_refused() {
    let (mut c, out) = core(None);
    ready(&mut c, &out);
    assert!(c.on_line(&json!({"jsonrpc":"2.0","id":5,"method":"fs/read_text_file","params":{"path":"/etc/passwd"}}).to_string()).is_empty());
    let sent = out.take();
    assert_eq!(sent[0]["error"]["code"], -32601);
}

// ---------------------------------------------------------------- processes

const FAKE: &str = "KODACT_FAKE_ACP";

/// The scripted agent: runs only when a process test starts this binary
/// with `KODACT_FAKE_ACP` set to a scenario.
#[test]
#[ignore]
fn fake_agent() {
    let Ok(scenario) = std::env::var(FAKE) else {
        return;
    };
    let mut out = std::io::stdout();
    // libtest has printed "test fake_agent ... " without a line end.
    let _ = writeln!(out);
    let send = |out: &mut std::io::Stdout, v: Value| {
        let _ = writeln!(out, "{v}");
        let _ = out.flush();
    };
    let update = |u: Value| json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"fake-1","update":u}});
    let mut prompt_id: Option<Value> = None;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let method = m["method"].as_str().unwrap_or_default();
        match method {
            "initialize" => {
                send(
                    &mut out,
                    json!({"jsonrpc":"2.0","id":m["id"],"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false,"promptCapabilities":{"image":true}}}}),
                );
                if scenario == "die" {
                    eprintln!("fake agent: giving up");
                    std::process::exit(3);
                }
            }
            "session/new" => send(
                &mut out,
                json!({"jsonrpc":"2.0","id":m["id"],"result":{"sessionId":"fake-1","modes":{"currentModeId":"default","availableModes":[{"id":"default","name":"Default"},{"id":"plan","name":"Plan"}]}}}),
            ),
            "session/set_mode" => {
                send(&mut out, json!({"jsonrpc":"2.0","id":m["id"],"result":{}}));
                send(
                    &mut out,
                    update(
                        json!({"sessionUpdate":"current_mode_update","currentModeId":m["params"]["modeId"]}),
                    ),
                );
            }
            "session/prompt" => {
                prompt_id = Some(m["id"].clone());
                send(
                    &mut out,
                    update(
                        json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Hello"}}),
                    ),
                );
                send(
                    &mut out,
                    update(
                        json!({"sessionUpdate":"tool_call","toolCallId":"c1","title":"List","kind":"execute","status":"pending","rawInput":{"command":"ls"}}),
                    ),
                );
                send(
                    &mut out,
                    json!({"jsonrpc":"2.0","id":77,"method":"session/request_permission","params":{"sessionId":"fake-1","toolCall":{"toolCallId":"c1"},"options":[{"optionId":"ok","name":"Allow","kind":"allow_once"},{"optionId":"no","name":"Reject","kind":"reject_once"}]}}),
                );
            }
            "session/cancel" => {
                if let Some(id) = prompt_id.take() {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"cancelled"}}),
                    );
                }
            }
            "" if m["id"] == 77 => {
                if scenario == "hang" {
                    continue;
                }
                let chosen = m["result"]["outcome"]["optionId"]
                    .as_str()
                    .unwrap_or("cancelled");
                let status = if chosen == "ok" {
                    "completed"
                } else {
                    "failed"
                };
                send(
                    &mut out,
                    update(
                        json!({"sessionUpdate":"tool_call_update","toolCallId":"c1","status":status,"content":[{"type":"content","content":{"type":"text","text":format!("chose {chosen}")}}]}),
                    ),
                );
                send(
                    &mut out,
                    update(
                        json!({"sessionUpdate":"plan","entries":[{"content":"List files","priority":"high","status":"completed"}]}),
                    ),
                );
                if let Some(id) = prompt_id.take() {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"end_turn"}}),
                    );
                }
            }
            _ => {}
        }
    }
}

fn spawn_fake(scenario: &str) -> AcpSession {
    let exe = std::env::current_exe().unwrap();
    let mut cmd = std::process::Command::new(exe);
    cmd.args([
        "acp::tests::fake_agent",
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(FAKE, scenario);
    AcpSession::spawn(
        cmd,
        Box::new(dialect::Plain(AgentKind::Omp)),
        std::env::temp_dir().to_string_lossy().into_owned(),
        None,
        &[],
        "the fake agent",
    )
    .unwrap()
}

/// A session's events, readable with a time limit.
fn watch(s: &AcpSession) -> std::sync::mpsc::Receiver<Event> {
    let rx = s.events();
    let (tx, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(ev) = rx.recv_blocking() {
            if tx.send(ev).is_err() {
                break;
            }
        }
    });
    done
}

/// Events until `stop` matches one (included), or 20 seconds pass.
fn until(
    done: &std::sync::mpsc::Receiver<Event>,
    mut stop: impl FnMut(&Event) -> bool,
) -> Vec<Event> {
    let mut seen = vec![];
    while let Ok(ev) = done.recv_timeout(Duration::from_secs(20)) {
        let end = stop(&ev);
        seen.push(ev);
        if end {
            return seen;
        }
    }
    panic!("timed out; saw {seen:?}");
}

#[test]
fn a_whole_turn_with_a_card_against_a_real_process() {
    let s = spawn_fake("basic");
    let w = watch(&s);
    s.send("list my files").unwrap();
    let seen = until(&w, |e| matches!(e, Event::Ask { .. }));
    assert!(seen.contains(&Event::Text("Hello".into())));
    assert!(
        matches!(seen.iter().find(|e| matches!(e, Event::AgentSession { .. })), Some(Event::AgentSession { id, .. }) if id == "fake-1")
    );
    let Some(Event::Ask {
        request_id,
        tool_name,
        ..
    }) = seen.last()
    else {
        panic!()
    };
    assert_eq!(tool_name, "Bash");
    ChatBackend::answer(
        &s,
        request_id,
        true,
        Scope::Once,
        &Value::Null,
        &Value::Null,
        None,
    )
    .unwrap();
    let seen = until(&w, |e| matches!(e, Event::TurnEnd { .. }));
    assert!(seen.iter().any(|e| matches!(e, Event::ToolResult { id, output, is_error: false, .. } if id == "c1" && output == "chose ok")));
    assert!(seen
        .iter()
        .any(|e| matches!(e, Event::ToolUse { name, .. } if name == "TodoWrite")));
}

#[test]
fn stop_against_a_real_process() {
    let s = spawn_fake("hang");
    let w = watch(&s);
    s.send("go").unwrap();
    let seen = until(&w, |e| matches!(e, Event::Ask { .. }));
    let Some(Event::Ask { request_id, .. }) = seen.last() else {
        panic!()
    };
    let request_id = request_id.clone();
    s.interrupt().unwrap();
    let seen = until(&w, |e| matches!(e, Event::TurnEnd { .. }));
    assert!(seen.contains(&Event::CancelAsk { request_id }));
    assert!(matches!(
        seen.last(),
        Some(Event::TurnEnd { error: None, .. })
    ));
}

#[test]
fn a_dead_agent_says_why() {
    let s = spawn_fake("die");
    let w = watch(&s);
    let seen = until(&w, |e| matches!(e, Event::Exited { .. }));
    assert!(
        matches!(seen.last(), Some(Event::Exited { code: Some(3), detail }) if detail.contains("giving up"))
    );
}
