//! Asking the tracer to run something.
//!
//! A trace is seconds of compiling and stepping, so it goes on a worker and
//! comes back through a mailbox — the same arrangement `proton-lsp` and
//! `proton-agent` use, for the same reason. The core stays synchronous and
//! drains this on the heartbeat it already has.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use crate::format::{Example, SessionPayload, Trace};
use crate::server::Server;

/// What a language backend can do here, and why not when it cannot.
#[derive(Debug, Clone, Deserialize)]
pub struct Language {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub implemented: bool,
    /// Implemented *and* usable on this machine. The distinction is the whole
    /// point of the endpoint: "not built yet" and "you are missing gdb" want
    /// different reactions.
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub hint: String,
}

#[derive(Deserialize)]
struct Languages {
    #[serde(default)]
    languages: Vec<Language>,
}

/// What a running trace reports back.
#[derive(Debug)]
pub enum Reply {
    Started,
    Finished(Box<Trace>),
    Failed { text: String },
    Cancelled,
}

/// A trace in flight.
pub struct Run {
    replies: Receiver<Reply>,
    stop: Arc<AtomicBool>,
    done: bool,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Run").field("done", &self.done).finish()
    }
}

impl Run {
    /// Take whatever has arrived. Never blocks.
    pub fn poll(&mut self) -> Vec<Reply> {
        let mut out = Vec::new();
        loop {
            match self.replies.try_recv() {
                Ok(reply) => {
                    if !matches!(reply, Reply::Started) {
                        self.done = true;
                    }
                    out.push(reply);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !self.done {
                        self.done = true;
                        out.push(Reply::Failed {
                            text: "the tracer worker stopped unexpectedly".into(),
                        });
                    }
                    break;
                }
            }
        }
        out
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// The worker checks this before it sends. A trace already in the
    /// compiler cannot be interrupted, so cancelling means "throw away the
    /// answer", not "stop the work".
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The tracer, once it is up.
#[derive(Debug)]
pub struct Tracer {
    server: Server,
    languages: Vec<Language>,
}

impl Tracer {
    /// Start the tracer and ask it what it can do.
    pub fn start(root: &Path) -> Result<Tracer, String> {
        let server = Server::start(root)?;
        let languages = fetch_languages(server.base_url()).unwrap_or_default();
        Ok(Tracer { server, languages })
    }

    pub fn languages(&self) -> &[Language] {
        &self.languages
    }

    /// Which language a file is, by extension. `None` is an ordinary answer.
    pub fn language_for(path: &Path) -> Option<&'static str> {
        Some(
            match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
                "c" | "h" => "c",
                "cpp" | "cc" | "cxx" | "hpp" => "cpp",
                "py" => "python",
                "ts" | "tsx" => "typescript",
                _ => return None,
            },
        )
    }

    /// Whether a language will actually run here, with the reason if not.
    pub fn readiness(&self, language: &str) -> Result<(), String> {
        match self.languages.iter().find(|l| l.id == language) {
            Some(l) if l.ready => Ok(()),
            Some(l) => Err(if l.hint.is_empty() {
                format!("{}: {}", l.name, l.reason)
            } else {
                format!("{}: {} — {}", l.name, l.reason, l.hint)
            }),
            None => Err(format!("no backend for {language}")),
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.server.is_running()
    }

    /// Trace a program. Returns at once; the answer arrives in the mailbox.
    pub fn trace(&self, language: &str, source: &str) -> Run {
        self.trace_with_stdin(language, source, None)
    }

    /// Trace a program with optional upfront stdin.
    pub fn trace_with_stdin(&self, language: &str, source: &str, stdin: Option<&str>) -> Run {
        let url = format!("{}/api/trace", self.server.base_url());
        let mut body = serde_json::json!({ "language": language, "source": source });
        if let Some(input) = stdin.filter(|s| !s.is_empty()) {
            body["stdin"] = serde_json::Value::String(input.to_string());
        }

        let (tx, replies) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);

        let _ = std::thread::Builder::new()
            .name("proton-trace".into())
            .spawn(move || {
                let _ = tx.send(Reply::Started);
                let outcome = run(&url, &body, &worker_stop);
                let _ = tx.send(outcome);
            });

        Run {
            replies,
            stop,
            done: false,
        }
    }

    /// Start an interactive tracing session where the program can pause for stdin.
    pub fn start_interactive(&self, language: &str, source: &str) -> LiveSession {
        let base = self.server.base_url().to_string();
        let language = language.to_string();
        let source = source.to_string();

        let (tx, replies) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);

        let _ = std::thread::Builder::new()
            .name("proton-trace-live".into())
            .spawn(move || {
                run_live(&base, &language, &source, &tx, &cmd_rx, &worker_stop);
            });

        LiveSession {
            replies,
            commands: cmd_tx,
            stop,
            done: false,
        }
    }

    /// Query examples from the running server.
    pub fn examples(&self) -> Vec<Example> {
        fetch_examples(self.server.base_url()).unwrap_or_default()
    }
}

#[derive(Deserialize)]
struct ExamplesResponse {
    #[serde(default)]
    examples: Vec<Example>,
}

/// Read shipped examples directly from `<checkout>/examples`, mirroring `server/app.py`.
pub fn load_examples(root: &Path) -> Vec<Example> {
    let dir = root.join("examples");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            if path.is_file() {
                path.file_name().map(|n| n.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    names.sort();

    let mut out = Vec::new();
    for name in names {
        let path = dir.join(&name);
        let Some(language) = Tracer::language_for(&path) else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let stdin_path = dir.join(format!("{name}.stdin"));
        let stdin = std::fs::read_to_string(stdin_path).unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().replace('_', " "))
            .unwrap_or_else(|| name.clone());
        out.push(Example {
            id: name,
            title: stem,
            language: language.to_string(),
            source,
            stdin,
        });
    }
    out
}

/// What an interactive session reports back.
#[derive(Debug)]
pub enum LiveReply {
    Update(Box<SessionPayload>),
    Failed { text: String },
    Stopped,
}

enum LiveCommand {
    SendInput(String),
    EndInput,
    Stop,
}

/// An interactive session in flight.
pub struct LiveSession {
    replies: Receiver<LiveReply>,
    commands: mpsc::Sender<LiveCommand>,
    stop: Arc<AtomicBool>,
    done: bool,
}

impl std::fmt::Debug for LiveSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveSession").field("done", &self.done).finish()
    }
}

impl LiveSession {
    /// Take whatever has arrived. Never blocks.
    pub fn poll(&mut self) -> Vec<LiveReply> {
        let mut out = Vec::new();
        loop {
            match self.replies.try_recv() {
                Ok(reply) => {
                    let finished = match &reply {
                        LiveReply::Update(payload) => !matches!(
                            payload.status.as_str(),
                            "running" | "needs_input"
                        ),
                        LiveReply::Failed { .. } | LiveReply::Stopped => true,
                    };
                    if finished {
                        self.done = true;
                    }
                    out.push(reply);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !self.done {
                        self.done = true;
                        out.push(LiveReply::Failed {
                            text: "the interactive tracer worker stopped unexpectedly".into(),
                        });
                    }
                    break;
                }
            }
        }
        out
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn send_input(&self, text: impl Into<String>) {
        let _ = self.commands.send(LiveCommand::SendInput(text.into()));
    }

    pub fn end_input(&self) {
        let _ = self.commands.send(LiveCommand::EndInput);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.commands.send(LiveCommand::Stop);
    }
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn post_session(url: &str, body: &serde_json::Value) -> Result<SessionPayload, String> {
    let mut response = ureq::post(url)
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .header("content-type", "application/json")
        .send_json(body)
        .map_err(|err| format!("the interactive tracer did not answer: {err}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("could not read the interactive trace: {err}"))?;
    serde_json::from_str::<SessionPayload>(&text)
        .map_err(|err| format!("the interactive trace did not parse: {err}"))
}

fn run_live(
    base: &str,
    language: &str,
    source: &str,
    tx: &mpsc::Sender<LiveReply>,
    cmd_rx: &mpsc::Receiver<LiveCommand>,
    stop: &AtomicBool,
) {
    let start_url = format!("{base}/api/session/start");
    let poll_url = format!("{base}/api/session/poll");
    let input_url = format!("{base}/api/session/input");
    let eof_url = format!("{base}/api/session/eof");
    let stop_url = format!("{base}/api/session/stop");

    let start_body = serde_json::json!({ "language": language, "source": source });
    let mut payload = match post_session(&start_url, &start_body) {
        Ok(p) => p,
        Err(text) => {
            let _ = tx.send(LiveReply::Failed { text });
            return;
        }
    };

    let mut session_id = payload.id.clone();

    loop {
        if stop.load(Ordering::Relaxed) {
            if let Some(ref id) = session_id {
                let _ = post_session(&stop_url, &serde_json::json!({ "id": id }));
            }
            let _ = tx.send(LiveReply::Stopped);
            return;
        }

        if payload.id.is_some() {
            session_id = payload.id.clone();
        }
        let status = payload.status.clone();
        let _ = tx.send(LiveReply::Update(Box::new(payload)));

        match status.as_str() {
            "running" => {
                // Drain stop or eager input commands before issuing the next long poll.
                if let Ok(cmd) = cmd_rx.try_recv() {
                    if let Some(ref id) = session_id {
                        match cmd {
                            LiveCommand::Stop => {
                                let _ = post_session(&stop_url, &serde_json::json!({ "id": id }));
                                let _ = tx.send(LiveReply::Stopped);
                                return;
                            }
                            LiveCommand::SendInput(text) => {
                                match post_session(
                                    &input_url,
                                    &serde_json::json!({ "id": id, "text": text }),
                                ) {
                                    Ok(next) => {
                                        payload = next;
                                        continue;
                                    }
                                    Err(text) => {
                                        let _ = tx.send(LiveReply::Failed { text });
                                        return;
                                    }
                                }
                            }
                            LiveCommand::EndInput => {
                                match post_session(&eof_url, &serde_json::json!({ "id": id })) {
                                    Ok(next) => {
                                        payload = next;
                                        continue;
                                    }
                                    Err(text) => {
                                        let _ = tx.send(LiveReply::Failed { text });
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
                let Some(ref id) = session_id else {
                    return;
                };
                match post_session(&poll_url, &serde_json::json!({ "id": id })) {
                    Ok(next) => payload = next,
                    Err(text) => {
                        let _ = tx.send(LiveReply::Failed { text });
                        return;
                    }
                }
            }
            "needs_input" => {
                let cmd = match cmd_rx.recv() {
                    Ok(c) => c,
                    Err(_) => {
                        if let Some(ref id) = session_id {
                            let _ = post_session(&stop_url, &serde_json::json!({ "id": id }));
                        }
                        let _ = tx.send(LiveReply::Stopped);
                        return;
                    }
                };
                let Some(ref id) = session_id else {
                    return;
                };
                match cmd {
                    LiveCommand::SendInput(text) => {
                        match post_session(
                            &input_url,
                            &serde_json::json!({ "id": id, "text": text }),
                        ) {
                            Ok(next) => payload = next,
                            Err(text) => {
                                let _ = tx.send(LiveReply::Failed { text });
                                return;
                            }
                        }
                    }
                    LiveCommand::EndInput => {
                        match post_session(&eof_url, &serde_json::json!({ "id": id })) {
                            Ok(next) => payload = next,
                            Err(text) => {
                                let _ = tx.send(LiveReply::Failed { text });
                                return;
                            }
                        }
                    }
                    LiveCommand::Stop => {
                        let _ = post_session(&stop_url, &serde_json::json!({ "id": id }));
                        let _ = tx.send(LiveReply::Stopped);
                        return;
                    }
                }
            }
            _ => return,
        }
    }
}

fn run(url: &str, body: &serde_json::Value, stop: &AtomicBool) -> Reply {
    // Generous: compiling and stepping a program is seconds, and upstream's
    // own watchdog is what should decide a program is too slow, not this.
    let response = ureq::post(url)
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .header("content-type", "application/json")
        .send_json(body);

    if stop.load(Ordering::Relaxed) {
        return Reply::Cancelled;
    }

    let mut response = match response {
        Ok(response) => response,
        Err(err) => {
            return Reply::Failed {
                text: format!("the tracer did not answer: {err}"),
            }
        }
    };

    let text = match response.body_mut().read_to_string() {
        Ok(text) => text,
        Err(err) => {
            return Reply::Failed {
                text: format!("could not read the trace: {err}"),
            }
        }
    };

    // A trace that will not parse means the format moved. Say that, rather
    // than showing an empty pane.
    match serde_json::from_str::<Trace>(&text) {
        Ok(trace) => Reply::Finished(Box::new(trace)),
        Err(err) => Reply::Failed {
            text: format!("the trace did not parse — the format may have changed: {err}"),
        },
    }
}

fn fetch_languages(base: &str) -> Option<Vec<Language>> {
    let mut response = ureq::get(format!("{base}/api/languages"))
        .config()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .call()
        .ok()?;
    let text = response.body_mut().read_to_string().ok()?;
    Some(serde_json::from_str::<Languages>(&text).ok()?.languages)
}

fn fetch_examples(base: &str) -> Option<Vec<Example>> {
    let mut response = ureq::get(format!("{base}/api/examples"))
        .config()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .call()
        .ok()?;
    let text = response.body_mut().read_to_string().ok()?;
    Some(serde_json::from_str::<ExamplesResponse>(&text).ok()?.examples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_examples_and_stdin_sidecars_from_checkout() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/code-visualizer");
        if !root.join("examples").is_dir() {
            return;
        }
        let examples = load_examples(&root);
        assert!(!examples.is_empty(), "expected shipped examples");
        assert!(examples.iter().any(|e| e.language == "c"));
        assert!(examples.iter().any(|e| e.language == "cpp"));
        assert!(examples.iter().any(|e| e.language == "python"));
        assert!(examples.iter().any(|e| e.language == "typescript"));

        let py_in = examples
            .iter()
            .find(|e| e.id == "07_reading_input.py")
            .expect("07_reading_input.py");
        assert!(!py_in.stdin.is_empty(), "expected .stdin sidecar");

        let c_in = examples
            .iter()
            .find(|e| e.id == "08_reading_input.c")
            .expect("08_reading_input.c");
        assert!(!c_in.stdin.is_empty(), "expected .stdin sidecar");
    }
}
