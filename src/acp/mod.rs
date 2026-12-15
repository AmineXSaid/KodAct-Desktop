//! One client for every coding CLI that speaks ACP (Agent Client Protocol:
//! JSON-RPC over the child's stdin and stdout). OpenCode and OMP run
//! through it; what each does its own way lives in `dialects/`.
//!
//! Threads, as `backend.rs` does it: a reader thread per process turns its
//! lines into `Event`s. The protocol's state (`Core`) sits behind a mutex
//! that the reader and the app's calls share, and is plain code with no
//! process in it, so the tests drive it line by line.
//!
//! A chat's first message may come before the agent is ready (initialize,
//! then a new or reopened session): it waits in `queue` and goes out when
//! the session opens. Messages sent while a reply runs wait there too,
//! since ACP takes one prompt at a time.

pub mod dialect;
pub mod dialects;
pub mod map;
pub mod permission;
pub mod transport;

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::agents::AgentKind;
use crate::backend::{ChatBackend, Event, Scope};
use crate::modes::ModeId;
use dialect::Dialect;
use permission::Choice;
use transport::{Incoming, RpcError, Wire};

/// The ACP version this client speaks.
pub const PROTOCOL_VERSION: u64 = 1;

/// What a request we sent was for, so its answer is read right.
enum Pending {
    Initialize,
    /// `session/new`, or `session/load` when `load`.
    Session {
        load: bool,
    },
    /// A prompt: its answer ends the turn. Kept whole for a busy retry.
    Prompt {
        prompt: Value,
    },
    /// A mode switch the app asked for, under the app's request id.
    SetMode {
        request_id: String,
        mode: String,
    },
    /// Its answer changes nothing here.
    Quiet,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Starting,
    Ready,
    Failed,
}

/// The protocol's state for one agent process.
pub struct Core {
    dialect: Box<dyn Dialect>,
    wire: Wire,
    phase: Phase,
    cwd: String,
    /// The agent's session to reopen, from an earlier run.
    resume: Option<String>,
    session: Option<String>,
    pending: HashMap<u64, Pending>,
    /// Prompts waiting for the session, or for the reply that runs.
    queue: VecDeque<Value>,
    /// The prompt that runs: its request id and when it went out.
    turn: Option<(u64, Instant)>,
    /// Open permission cards: our request id → (the agent's id, its options).
    asks: HashMap<String, (Value, Vec<Choice>)>,
    map: map::Mapper,
    modes: Vec<(String, String)>,
    /// A mode asked for before the session opened.
    wanted_mode: Option<String>,
    can_load: bool,
    /// A reopened session replays its history first: the app has it already.
    loading: bool,
    images: bool,
    embedded: bool,
    next_id: u64,
    /// A busy agent turned a prompt away: try again shortly.
    pub retry_soon: bool,
}

impl Core {
    pub fn new(
        dialect: Box<dyn Dialect>,
        out: Box<dyn Write + Send>,
        cwd: String,
        resume: Option<String>,
    ) -> Core {
        let map = map::Mapper::new(dialect.diff_without_old_text_is_new_file());
        Core {
            dialect,
            wire: Wire::new(out),
            phase: Phase::Starting,
            cwd,
            resume,
            session: None,
            pending: HashMap::new(),
            queue: VecDeque::new(),
            turn: None,
            asks: HashMap::new(),
            map,
            modes: vec![],
            wanted_mode: None,
            can_load: false,
            loading: false,
            images: false,
            embedded: false,
            next_id: 1,
            retry_soon: false,
        }
    }

    pub fn kind(&self) -> AgentKind {
        self.dialect.kind()
    }

    fn app_id(&mut self, what: &str) -> String {
        let id = format!("acp-{what}-{}", self.next_id);
        self.next_id += 1;
        id
    }

    /// The handshake's first step.
    pub fn start(&mut self) -> Result<(), String> {
        let params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "clientCapabilities": self.dialect.client_capabilities(),
            "clientInfo": { "name": "kodact-desktop", "title": "KodAct", "version": env!("CARGO_PKG_VERSION") },
        });
        let id = self.wire.request("initialize", params)?;
        self.pending.insert(id, Pending::Initialize);
        Ok(())
    }

    fn open_session(&mut self, load: bool) -> Result<(), String> {
        let mut params = json!({ "cwd": self.cwd, "mcpServers": [] });
        let method = if load {
            params["sessionId"] = json!(self.resume.clone().unwrap_or_default());
            self.loading = true;
            "session/load"
        } else {
            "session/new"
        };
        let id = self.wire.request(method, params)?;
        self.pending.insert(id, Pending::Session { load });
        Ok(())
    }

    /// One line the agent wrote.
    pub fn on_line(&mut self, line: &str) -> Vec<Event> {
        match transport::classify(line) {
            Incoming::Response { id, result } => match self.pending.remove(&id) {
                Some(p) => self.on_response(p, result),
                None => vec![],
            },
            Incoming::Request { id, method, params } => self.on_request(id, &method, &params),
            Incoming::Notification { method, params } => {
                if method == "session/update" && !self.loading {
                    self.map.update(&params["update"])
                } else {
                    vec![]
                }
            }
            Incoming::Junk => vec![],
        }
    }

    fn on_response(&mut self, p: Pending, result: Result<Value, RpcError>) -> Vec<Event> {
        match p {
            Pending::Initialize => match result {
                Ok(r) => {
                    let caps = &r["agentCapabilities"];
                    self.can_load = caps["loadSession"].as_bool().unwrap_or(false);
                    self.images = caps["promptCapabilities"]["image"]
                        .as_bool()
                        .unwrap_or(false);
                    self.embedded = caps["promptCapabilities"]["embeddedContext"]
                        .as_bool()
                        .unwrap_or(false);
                    let load = self.resume.is_some() && self.can_load;
                    match self.open_session(load) {
                        Ok(()) => vec![],
                        Err(e) => self.fail(e),
                    }
                }
                Err(e) => {
                    let text = self.dialect.error_text(&e);
                    self.fail(text)
                }
            },
            Pending::Session { load } => match result {
                Ok(r) => {
                    self.loading = false;
                    let id = if load {
                        self.resume.clone().unwrap_or_default()
                    } else {
                        r["sessionId"].as_str().unwrap_or_default().to_string()
                    };
                    // What a replayed history left behind isn't this run's.
                    let _ = self.map.end_turn(false);
                    let (mode, modes) = map::modes(&r["modes"]).unwrap_or_default();
                    self.modes = modes.clone();
                    self.session = Some(id.clone());
                    self.phase = Phase::Ready;
                    let mut out = vec![Event::AgentSession {
                        id,
                        modes,
                        mode: Some(mode).filter(|m| !m.is_empty()),
                    }];
                    if let Some(m) = self.wanted_mode.take() {
                        let rid = self.app_id("mode");
                        out.extend(self.switch_mode(rid, m));
                    }
                    out.extend(self.pump());
                    out
                }
                Err(e) if load => {
                    // The agent no longer has it: carry on in a new one.
                    self.loading = false;
                    self.resume = None;
                    let mut out = vec![Event::Status(format!(
                        "{} couldn't reopen this conversation, so it starts a new one.",
                        self.kind().label()
                    ))];
                    if let Err(e2) = self.open_session(false) {
                        out.extend(self.fail(e2));
                    }
                    let _ = e;
                    out
                }
                Err(e) => {
                    let text = self.dialect.error_text(&e);
                    self.fail(text)
                }
            },
            Pending::Prompt { prompt } => {
                let ms = self
                    .turn
                    .take()
                    .map_or(0, |(_, t)| t.elapsed().as_millis() as u64);
                match result {
                    Err(e) if self.dialect.is_busy(&e) => {
                        self.queue.push_front(prompt);
                        self.retry_soon = true;
                        vec![]
                    }
                    Ok(r) => {
                        let stop = r["stopReason"].as_str().unwrap_or("end_turn");
                        let mut out = self.map.end_turn(stop == "cancelled");
                        out.push(Event::TurnEnd {
                            ms,
                            usage: self.usage(),
                            error: stop_error(stop),
                            cost: None,
                        });
                        out.extend(self.pump());
                        out
                    }
                    Err(e) => {
                        let mut out = self.map.end_turn(true);
                        out.push(Event::TurnEnd {
                            ms,
                            usage: None,
                            error: Some(self.dialect.error_text(&e)),
                            cost: None,
                        });
                        out.extend(self.pump());
                        out
                    }
                }
            }
            Pending::SetMode { request_id, mode } => {
                let result = match result {
                    Ok(_) => Ok(json!({ "mode": mode })),
                    Err(e) => Err(self.dialect.error_text(&e)),
                };
                vec![Event::ControlReply { request_id, result }]
            }
            Pending::Quiet => vec![],
        }
    }

    fn usage(&self) -> Option<crate::context::Usage> {
        self.map.usage.map(|(used, _)| crate::context::Usage {
            input: used,
            cache_creation: 0,
            cache_read: 0,
            output: 0,
            estimated: false,
        })
    }

    fn fail(&mut self, text: String) -> Vec<Event> {
        self.phase = Phase::Failed;
        self.queue.clear();
        vec![Event::Error(text)]
    }

    fn on_request(&mut self, id: Value, method: &str, params: &Value) -> Vec<Event> {
        if method != "session/request_permission" {
            let _ = self.wire.respond_error(
                &id,
                -32601,
                &format!("{method} isn't offered by this client"),
            );
            return vec![];
        }
        if self.loading {
            let _ = self.wire.respond(&id, permission::cancelled());
            return vec![];
        }
        let (mut out, tool_use_id, tool_name, input) = self.map.ask_tool(&params["toolCall"]);
        let request_id = self.app_id("ask");
        self.asks
            .insert(request_id.clone(), (id, permission::choices(params)));
        out.push(Event::Ask {
            request_id,
            tool_use_id,
            tool_name,
            input,
            suggestions: Value::Null,
        });
        out
    }

    /// Sends the next waiting prompt, if the agent is free.
    pub fn pump(&mut self) -> Vec<Event> {
        self.retry_soon = false;
        if self.phase != Phase::Ready || self.turn.is_some() {
            return vec![];
        }
        let Some(prompt) = self.queue.pop_front() else {
            return vec![];
        };
        let params = json!({ "sessionId": self.session, "prompt": prompt });
        match self.wire.request("session/prompt", params) {
            Ok(id) => {
                self.pending.insert(id, Pending::Prompt { prompt });
                self.turn = Some((id, Instant::now()));
                vec![]
            }
            Err(e) => self.fail(e),
        }
    }

    /// Your message, as ACP content blocks.
    pub fn prompt(&mut self, blocks: Vec<Value>) -> Result<Vec<Event>, String> {
        if self.phase == Phase::Failed {
            return Err(format!("{} isn't running", self.kind().label()));
        }
        self.queue.push_back(Value::Array(blocks));
        Ok(self.pump())
    }

    /// The app's message blocks (`attach::content_blocks`) as ACP's.
    pub fn blocks(&self, content: &Value) -> Vec<Value> {
        let mut out = vec![];
        for b in content.as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("text") => out.push(json!({ "type": "text", "text": b["text"] })),
                Some("image") if self.images => out.push(json!({
                    "type": "image",
                    "mimeType": b["source"]["media_type"],
                    "data": b["source"]["data"],
                })),
                Some("document") if self.embedded => out.push(json!({
                    "type": "resource",
                    "resource": {
                        "uri": format!("attachment:///{}", b["title"].as_str().unwrap_or("document.pdf")),
                        "mimeType": b["source"]["media_type"],
                        "blob": b["source"]["data"],
                    }
                })),
                _ => {}
            }
        }
        if out.is_empty() {
            out.push(json!({ "type": "text", "text": "" }));
        }
        out
    }

    /// Stop: the agent is told, and every card it left open is answered
    /// as cancelled, as the protocol asks.
    pub fn cancel(&mut self) -> Vec<Event> {
        let mut out = vec![];
        if let Some(s) = self.session.clone() {
            if self.turn.is_some() {
                let _ = self
                    .wire
                    .notify("session/cancel", json!({ "sessionId": s }));
            }
        }
        let mut asks: Vec<(String, (Value, Vec<Choice>))> = self.asks.drain().collect();
        asks.sort_by(|a, b| a.0.cmp(&b.0));
        for (request_id, (id, _)) in asks {
            let _ = self.wire.respond(&id, permission::cancelled());
            out.push(Event::CancelAsk { request_id });
        }
        out
    }

    pub fn answer(&mut self, request_id: &str, allow: bool, scope: Scope) -> Result<(), String> {
        let Some((id, choices)) = self.asks.remove(request_id) else {
            return Ok(());
        };
        self.wire.respond(
            &id,
            permission::outcome(permission::pick(&choices, allow, scope)),
        )
    }

    /// KodAct's mode chip, as the agent's mode: Plan is its plan mode, every
    /// other chip its default one (the app itself decides what those let
    /// through without a card).
    pub fn set_mode(&mut self, mode: ModeId) -> (String, Vec<Event>) {
        let target = if mode == ModeId::Plan {
            self.dialect.plan_mode()
        } else {
            self.dialect.default_mode()
        }
        .to_string();
        let rid = self.app_id("mode");
        if self.phase != Phase::Ready {
            self.wanted_mode = Some(target);
            return (
                rid.clone(),
                vec![Event::ControlReply {
                    request_id: rid,
                    result: Ok(json!({})),
                }],
            );
        }
        let ev = self.switch_mode(rid.clone(), target);
        (rid, ev)
    }

    fn switch_mode(&mut self, rid: String, target: String) -> Vec<Event> {
        // An agent without that mode stays as it is; the app's own rules
        // still apply, so the chip isn't refused.
        if !self.modes.iter().any(|(id, _)| *id == target) {
            return vec![Event::ControlReply {
                request_id: rid,
                result: Ok(json!({})),
            }];
        }
        let params = json!({ "sessionId": self.session, "modeId": target });
        match self.wire.request("session/set_mode", params) {
            Ok(id) => {
                self.pending.insert(
                    id,
                    Pending::SetMode {
                        request_id: rid,
                        mode: target,
                    },
                );
                vec![]
            }
            Err(e) => vec![Event::ControlReply {
                request_id: rid,
                result: Err(e),
            }],
        }
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), String> {
        let Some(s) = self.session.clone() else {
            return Ok(());
        };
        let params = json!({ "sessionId": s, "modelId": self.dialect.model_id(model) });
        let id = self.wire.request("session/set_model", params)?;
        self.pending.insert(id, Pending::Quiet);
        Ok(())
    }
}

/// How a turn that ended early reads.
fn stop_error(stop: &str) -> Option<String> {
    match stop {
        "refusal" => Some("The agent declined to go on with this.".into()),
        "max_tokens" => Some("The reply reached the model's length limit.".into()),
        "max_turn_requests" => Some("The agent reached its limit of steps for one message.".into()),
        _ => None,
    }
}

// ---------------------------------------------------------------- the process

/// One chat's ACP agent. Dropping it ends the process.
pub struct AcpSession {
    kind: AgentKind,
    core: Arc<Mutex<Core>>,
    tx: async_channel::Sender<Event>,
    events: async_channel::Receiver<Event>,
    child: Arc<Mutex<Child>>,
}

/// Writes to the child's stdin; closed (`None`) when the session drops.
struct Stdin(Arc<Mutex<Option<std::process::ChildStdin>>>);

impl Write for Stdin {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        match self.0.lock().unwrap().as_mut() {
            Some(w) => w.write(b),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "closed",
            )),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self.0.lock().unwrap().as_mut() {
            Some(w) => w.flush(),
            None => Ok(()),
        }
    }
}

impl AcpSession {
    /// Starts `cmd` (its program, arguments and environment already set by
    /// the dialect) and opens a session in `cwd`, or reopens `resume`.
    /// `prelude` goes to stdin first (a remote launch's environment).
    pub fn spawn(
        mut cmd: Command,
        dialect: Box<dyn Dialect>,
        cwd: String,
        resume: Option<String>,
        prelude: &[u8],
        what: &str,
    ) -> Result<AcpSession, String> {
        let kind = dialect.kind();
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("could not start {what}: {e}"))?;
        let mut stdin = child.stdin.take();
        if !prelude.is_empty() {
            if let Some(w) = stdin.as_mut() {
                w.write_all(prelude)
                    .and_then(|_| w.flush())
                    .map_err(|e| format!("could not reach {what}: {e}"))?;
            }
        }
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let mut stderr = child.stderr.take().ok_or("no stderr")?;
        let child = Arc::new(Mutex::new(child));
        let stdin = Arc::new(Mutex::new(stdin));
        let core = Arc::new(Mutex::new(Core::new(
            dialect,
            Box::new(Stdin(stdin.clone())),
            cwd,
            resume,
        )));
        let (tx, rx) = async_channel::unbounded();

        let tail = Arc::new(Mutex::new(String::new()));
        let err_tail = tail.clone();
        let err_thread = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = stderr.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut t = err_tail.lock().unwrap();
                t.push_str(&String::from_utf8_lossy(&buf[..n]));
                if t.len() > 8192 {
                    let cut = t.len() - 4096;
                    let cut = (cut..t.len())
                        .find(|i| t.is_char_boundary(*i))
                        .unwrap_or(t.len());
                    t.drain(..cut);
                }
            }
        });

        core.lock().unwrap().start()?;

        let reader_core = core.clone();
        let reader_tx = tx.clone();
        let waiter = child.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let (events, retry) = {
                    let mut c = reader_core.lock().unwrap();
                    let ev = c.on_line(&line);
                    (ev, std::mem::take(&mut c.retry_soon))
                };
                for ev in events {
                    if reader_tx.send_blocking(ev).is_err() {
                        return;
                    }
                }
                if retry {
                    let core = reader_core.clone();
                    let tx = reader_tx.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(800));
                        let events = core.lock().unwrap().pump();
                        for ev in events {
                            let _ = tx.send_blocking(ev);
                        }
                    });
                }
            }
            // Closing our side lets a stubborn agent see the end too.
            stdin.lock().unwrap().take();
            let _ = err_thread.join();
            let code = waiter.lock().unwrap().wait().ok().and_then(|s| s.code());
            let detail = {
                let t = tail.lock().unwrap();
                let lines: Vec<&str> = t.lines().collect();
                lines[lines.len().saturating_sub(6)..].join("\n")
            };
            let _ = reader_tx.send_blocking(Event::Exited { code, detail });
        });

        Ok(AcpSession {
            kind,
            core,
            tx,
            events: rx,
            child,
        })
    }

    fn emit(&self, events: Vec<Event>) {
        for ev in events {
            let _ = self.tx.send_blocking(ev);
        }
    }
}

impl ChatBackend for AcpSession {
    fn kind(&self) -> AgentKind {
        self.kind
    }
    fn events(&self) -> async_channel::Receiver<Event> {
        self.events.clone()
    }
    fn send(&self, text: &str) -> Result<(), String> {
        let ev = self
            .core
            .lock()
            .unwrap()
            .prompt(vec![json!({ "type": "text", "text": text })])?;
        self.emit(ev);
        Ok(())
    }
    fn send_content(&self, content: Value) -> Result<(), String> {
        let ev = {
            let mut c = self.core.lock().unwrap();
            let blocks = c.blocks(&content);
            c.prompt(blocks)?
        };
        self.emit(ev);
        Ok(())
    }
    fn interrupt(&self) -> Result<(), String> {
        let ev = self.core.lock().unwrap().cancel();
        self.emit(ev);
        Ok(())
    }
    fn answer(
        &self,
        request_id: &str,
        allow: bool,
        scope: Scope,
        _input: &Value,
        _suggestions: &Value,
        _note: Option<&str>,
    ) -> Result<(), String> {
        self.core.lock().unwrap().answer(request_id, allow, scope)
    }
    fn set_model(&self, model: &str) -> Result<(), String> {
        self.core.lock().unwrap().set_model(model)
    }
    fn set_mode(&self, mode: ModeId) -> Result<String, String> {
        let (id, ev) = self.core.lock().unwrap().set_mode(mode);
        // Queued now, read later: the app files the request under its id
        // before its event loop gets to the answer.
        self.emit(ev);
        Ok(id)
    }
}

impl Drop for AcpSession {
    fn drop(&mut self) {
        let _ = self.core.lock().unwrap().cancel();
        let _ = self.child.lock().unwrap().kill();
    }
}

#[cfg(test)]
mod tests;
