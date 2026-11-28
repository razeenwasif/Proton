//! The Visualizer, as the editor sees it.
//!
//! `proton-trace` owns the tracer process and the format. This owns which run
//! is open, which step you are on, derived analysis (diffs, narration, call
//! tree, structure graphs, memory layout, change history), and turning the
//! current step into something the pane can draw.
//!
//! **One step at a time crosses the bridge.** A 63-step linked list is 178 KB
//! of JSON; a thousand-step run is megabytes, and none of it is on screen at
//! once. This is the same discipline the editor uses for text — the core sends
//! the window you can see and nothing more — and it is what keeps stepping
//! through a long trace as cheap as stepping through a short one.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use proton_trace::format::{
    address, Block, Diagnostic, Event as TraceEvent, Example, Frame, Status, Step, Value,
};
use proton_trace::{
    edges, load_examples, EdgeKind, Graph, LiveReply, LiveSession, Reply, Run, Trace, Tracer,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const GAP_LIMIT: u64 = 4096;
const NW: f64 = 104.0;
const NH: f64 = 40.0;
const HGAP: f64 = 26.0;
const VGAP: f64 = 60.0;

/* ── what the pane draws ──────────────────────────────────────────── */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum TraceState {
    /// Nothing has been traced.
    Empty,
    /// The tracer is starting, compiling, or running.
    Running,
    /// Interactive session paused waiting for user stdin.
    WaitingInput,
    Ready,
    Failed,
}

/// One value, flattened for display.
///
/// The tree is kept — a struct's fields are its children — because the pane
/// draws nested boxes, but every node carries its own address so the arrows
/// can be measured between the exact slots rather than between containers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TraceSlot {
    /// A stable path: `fib@3:n`, `heap:0x7c8700.next`.
    pub id: String,
    pub name: String,
    pub type_name: String,
    /// Variant kind (`prim`, `ptr`, `string`, `struct`, `union`, `array`, `bytes`, `uninit`, `error`, `unknown`).
    pub kind: String,
    /// What to show: `42`, `NULL`, `"hello"`, or empty for a container.
    pub repr: String,
    /// The value's own address, which is where an arrow leaves from and how value tracking keys it.
    pub addr: Option<String>,
    pub size: Option<u64>,
    /// Set when this slot is a pointer, so the pane knows to draw an edge.
    pub points_to: Option<String>,
    pub str_preview: Option<String>,
    pub summary: Option<String>,
    pub smart: Option<String>,
    pub dynamic_type: Option<String>,
    pub is_ref: bool,
    pub is_func: bool,
    pub is_arg: bool,
    pub is_base: bool,
    pub changed: bool,
    pub overrun_note: Option<String>,
    pub decl_line: Option<u32>,
    pub padding_after: Option<u64>,
    pub tail_padding: Option<u64>,
    pub truncated: bool,
    pub total_count: Option<u64>,
    pub children: Vec<TraceSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct FrameView {
    pub id: String,
    pub func: String,
    pub line: u32,
    pub depth: u32,
    pub slots: Vec<TraceSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BlockView {
    pub id: String,
    pub addr: String,
    pub size: u64,
    /// The source line that allocated it.
    pub line: Option<u32>,
    pub type_name: String,
    pub kind: Option<String>,
    pub offset: u64,
    pub slots: Vec<TraceSlot>,
    /// Freed at this step. Still drawn, because the arrow into it is the bug.
    pub freed: bool,
    /// Allocated for the first time on this step.
    pub fresh: bool,
    /// At least one scalar inside this block changed on this step.
    pub changed: bool,
}

/// One arrow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct EdgeView {
    pub from: String,
    pub to: String,
    pub kind: EdgeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "lowercase")]
pub enum EdgeState {
    Points,
    Null,
    /// Into freed memory — the thing the tool exists to show.
    Dangling,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CallNodeView {
    pub id: usize,
    pub func: String,
    pub depth: u32,
    pub entry: usize,
    pub exit: usize,
    pub args: Vec<String>,
    pub ret: Option<String>,
    pub active: bool,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StructureNodeView {
    pub addr: String,
    pub label: String,
    pub sub: String,
    pub x: f64,
    pub y: f64,
    pub changed: bool,
    pub roots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StructureEdgeView {
    pub from_addr: String,
    pub to_addr: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ArrayBarView {
    pub name: String,
    pub values: Vec<f64>,
    pub changed: Vec<bool>,
    pub addrs: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StructureView {
    /// `none`, `list`, `tree`, `cyclic`, or `graph`.
    pub kind: String,
    pub nodes: Vec<StructureNodeView>,
    pub edges: Vec<StructureEdgeView>,
    pub arrays: Vec<ArrayBarView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct LayoutItemView {
    pub addr: String,
    pub size: u64,
    pub name: String,
    pub type_name: String,
    pub gap_after: Option<u64>,
    pub gap_far: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct LayoutView {
    pub supported: bool,
    pub note: Option<String>,
    pub stack: Vec<LayoutItemView>,
    pub heap: Vec<LayoutItemView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TrackedPoint {
    pub step: usize,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TrackedValueView {
    pub addr: String,
    pub name: String,
    pub current_value: Option<String>,
    pub change_steps: Vec<usize>,
    pub spark: Vec<TrackedPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TraceDiagnosticView {
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
    pub severity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TraceLeakView {
    pub addr: String,
    pub size: u64,
    pub line: Option<u32>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TraceExampleView {
    pub id: String,
    pub title: String,
    pub language: String,
    pub stdin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TraceLanguageView {
    pub id: String,
    pub name: String,
    pub ready: bool,
    pub reason: String,
    pub hint: String,
}

/// Everything needed to draw one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub index: usize,
    pub line: u32,
    pub func: String,
    /// The crash, when this is where it happened.
    pub signal: bool,
    pub frames: Vec<FrameView>,
    pub globals: Vec<TraceSlot>,
    pub heap: Vec<BlockView>,
    pub edges: Vec<EdgeView>,
    /// Everything the program had printed by this step — the format carries a
    /// byte offset rather than a copy per step.
    pub stdout: String,
    /// What the program will still print after this step in batch mode.
    pub stdout_pending: String,
    pub narration_line: Option<String>,
    pub narration: Option<String>,
    pub stack_depth: usize,
    pub heap_count: usize,
    pub structure: StructureView,
    pub calls: Vec<CallNodeView>,
    pub layout: LayoutView,
}

#[derive(Debug, Clone)]
struct CallNode {
    id: usize,
    func: String,
    depth: u32,
    entry: usize,
    exit: usize,
    args: Vec<String>,
    children: Vec<CallNode>,
    ret: Option<String>,
}

/* ── the state the workspace holds ────────────────────────────────── */

pub struct Visualizer {
    root: PathBuf,
    tracer: Option<Tracer>,
    run: Option<Run>,
    live: Option<LiveSession>,
    live_language: String,
    live_source: String,
    live_steps: Vec<Step>,
    live_stdout: String,
    trace: Option<Trace>,
    sigs: Vec<HashMap<String, String>>,
    writes: HashMap<String, Vec<usize>>,
    call_tree: Vec<CallNode>,
    step: usize,
    state: TraceState,
    message: String,
    /// What was traced, for the pane's header.
    subject: String,
    language: String,
    stdin: String,
    selected_addr: Option<String>,
    selected_name: Option<String>,
    examples_cache: Option<Vec<Example>>,
    languages_cache: Vec<TraceLanguageView>,
}

impl std::fmt::Debug for Visualizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visualizer")
            .field("state", &self.state)
            .field("step", &self.step)
            .field("steps", &self.trace.as_ref().map_or(0, |t| t.steps.len()))
            .finish()
    }
}

impl Default for Visualizer {
    fn default() -> Self {
        Visualizer {
            root: PathBuf::new(),
            tracer: None,
            run: None,
            live: None,
            live_language: String::new(),
            live_source: String::new(),
            live_steps: Vec::new(),
            live_stdout: String::new(),
            trace: None,
            sigs: Vec::new(),
            writes: HashMap::new(),
            call_tree: Vec::new(),
            step: 0,
            state: TraceState::Empty,
            message: String::new(),
            subject: String::new(),
            language: String::new(),
            stdin: String::new(),
            selected_addr: None,
            selected_name: None,
            examples_cache: None,
            languages_cache: Vec::new(),
        }
    }
}

impl Visualizer {
    pub fn new(root: impl Into<PathBuf>) -> Visualizer {
        Visualizer {
            root: root.into(),
            ..Visualizer::default()
        }
    }

    pub fn state(&self) -> TraceState {
        self.state
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn subject(&self) -> &str {
        &self.subject
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn stdin(&self) -> &str {
        &self.stdin
    }

    pub fn set_stdin(&mut self, stdin: impl Into<String>) {
        self.stdin = stdin.into();
    }

    pub fn step_index(&self) -> usize {
        self.step
    }

    pub fn steps(&self) -> usize {
        self.trace.as_ref().map_or(0, |t| t.steps.len())
    }

    pub fn is_busy(&self) -> bool {
        self.run.is_some() || self.live.is_some()
    }

    pub fn is_interactive(&self) -> bool {
        self.live.is_some()
    }

    fn ensure_tracer(&mut self) -> Result<&Tracer, String> {
        if self.tracer.is_none() {
            let checkout = proton_trace::server::vendored(&self.root);
            let tracer = Tracer::start(&checkout)?;
            self.languages_cache = tracer
                .languages()
                .iter()
                .map(|l| TraceLanguageView {
                    id: l.id.clone(),
                    name: l.name.clone(),
                    ready: l.ready,
                    reason: l.reason.clone(),
                    hint: l.hint.clone(),
                })
                .collect();
            self.tracer = Some(tracer);
        }
        Ok(self.tracer.as_ref().expect("just started"))
    }

    fn load_examples_cached(&mut self) -> &[Example] {
        if self.examples_cache.is_none() {
            let checkout = proton_trace::server::vendored(&self.root);
            self.examples_cache = Some(load_examples(&checkout));
        }
        self.examples_cache.as_deref().unwrap_or(&[])
    }

    /// Examples shipped with `vendor/code-visualizer`, cached on first lookup.
    pub fn examples(&mut self) -> Vec<TraceExampleView> {
        self.load_examples_cached()
            .iter()
            .map(|e| TraceExampleView {
                id: e.id.clone(),
                title: e.title.clone(),
                language: e.language.clone(),
                stdin: e.stdin.clone(),
            })
            .collect()
    }

    pub fn example_source(&mut self, id: &str) -> Option<Example> {
        self.load_examples_cached()
            .iter()
            .find(|e| e.id == id)
            .cloned()
    }

    pub fn ensure_metadata(&mut self) {
        let _ = self.load_examples_cached();
        let _ = self.ensure_tracer();
    }

    pub fn languages(&self) -> Vec<TraceLanguageView> {
        self.languages_cache.clone()
    }

    /// Trace a file with optional upfront stdin (falls back to `self.stdin` when `None`).
    pub fn trace(&mut self, path: &Path, source: &str) -> Result<(), String> {
        let existing = if self.stdin.is_empty() {
            None
        } else {
            Some(self.stdin.clone())
        };
        self.trace_with_stdin(path, source, existing.as_deref())
    }

    pub fn trace_with_stdin(
        &mut self,
        path: &Path,
        source: &str,
        stdin: Option<&str>,
    ) -> Result<(), String> {
        let Some(language) = Tracer::language_for(path) else {
            return Err(format!(
                "no tracer for {} — C, C++, Python and TypeScript are supported",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
        };

        if let Some(s) = stdin {
            self.stdin = s.to_string();
        }
        let stdin_arg = if self.stdin.is_empty() {
            None
        } else {
            Some(self.stdin.clone())
        };

        let _ = self.stop();
        self.ensure_tracer()?;
        let tracer = self.tracer.as_ref().expect("just started");
        tracer.readiness(language)?;

        self.run = Some(tracer.trace_with_stdin(language, source, stdin_arg.as_deref()));
        self.state = TraceState::Running;
        self.language = language.to_string();
        self.subject = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.message = format!("tracing {}…", self.subject);
        Ok(())
    }

    /// Start an interactive tracing session where the traced program can wait for input.
    pub fn start_interactive(&mut self, path: &Path, source: &str) -> Result<(), String> {
        let Some(language) = Tracer::language_for(path) else {
            return Err(format!(
                "no tracer for {} — C, C++, Python and TypeScript are supported",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
        };

        let _ = self.stop();
        self.ensure_tracer()?;
        let tracer = self.tracer.as_ref().expect("just started");
        tracer.readiness(language)?;

        self.live_language = language.to_string();
        self.live_source = source.to_string();
        self.live_steps.clear();
        self.live_stdout.clear();
        self.trace = None;
        self.sigs.clear();
        self.writes.clear();
        self.call_tree.clear();
        self.step = 0;

        self.live = Some(tracer.start_interactive(language, source));
        self.state = TraceState::Running;
        self.language = language.to_string();
        self.subject = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.message = format!("interactive run: {}…", self.subject);
        Ok(())
    }

    pub fn send_input(&mut self, text: String) -> bool {
        let Some(live) = &self.live else {
            return false;
        };
        live.send_input(text);
        self.state = TraceState::Running;
        self.message = format!("running ({} steps)…", self.live_steps.len());
        true
    }

    pub fn end_input(&mut self) -> bool {
        let Some(live) = &self.live else {
            return false;
        };
        live.end_input();
        self.state = TraceState::Running;
        self.message = "input closed, finishing…".into();
        true
    }

    pub fn stop(&mut self) -> bool {
        let mut stopped = false;
        if let Some(run) = self.run.take() {
            run.cancel();
            stopped = true;
        }
        if let Some(live) = self.live.take() {
            live.stop();
            stopped = true;
        }
        if stopped {
            if self.steps() > 0 {
                self.state = TraceState::Ready;
                self.message = format!("stopped ({} steps)", self.steps());
            } else {
                self.state = TraceState::Empty;
                self.message = "stopped".into();
            }
        }
        stopped
    }

    fn adopt_trace(&mut self, trace: Trace, reset_step: bool) {
        let (sigs, writes) = build_index(&trace);
        let call_tree = build_call_tree(&trace.steps);
        self.sigs = sigs;
        self.writes = writes;
        self.call_tree = call_tree;
        self.language = trace.language.clone();

        if reset_step {
            self.step = 0;
        } else if trace.steps.is_empty() {
            self.step = 0;
        } else {
            self.step = self.step.min(trace.steps.len() - 1);
        }

        // Clear tracked selection if the address no longer exists anywhere in the trace.
        if let Some(ref addr) = self.selected_addr {
            let exists = self.sigs.iter().any(|s| s.contains_key(addr));
            if !exists {
                self.selected_addr = None;
                self.selected_name = None;
            }
        }

        self.trace = Some(trace);
    }

    /// Drain batch and interactive runs. `true` when something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;

        if let Some(run) = &mut self.run {
            let replies = run.poll();
            let finished = run.is_done();
            for reply in replies {
                match reply {
                    Reply::Started => {}
                    Reply::Finished(trace) => {
                        let ok_steps = trace.status.has_steps() && !trace.steps.is_empty();
                        self.state = if ok_steps {
                            TraceState::Ready
                        } else {
                            TraceState::Failed
                        };
                        self.message = status_summary(&trace);
                        self.adopt_trace(*trace, true);
                        changed = true;
                    }
                    Reply::Failed { text } => {
                        self.state = TraceState::Failed;
                        self.message = text;
                        changed = true;
                    }
                    Reply::Cancelled => {
                        self.state = TraceState::Empty;
                        self.message = "cancelled".into();
                        changed = true;
                    }
                }
            }
            if finished {
                self.run = None;
            }
        }

        if let Some(live) = &mut self.live {
            let replies = live.poll();
            let finished = live.is_done();
            for reply in replies {
                match reply {
                    LiveReply::Update(payload) => {
                        changed = true;
                        let was_at_end = self.steps() == 0 || self.step + 1 >= self.steps();
                        if !payload.steps.is_empty() {
                            self.live_steps.extend(payload.steps);
                        }
                        if !payload.stdout.is_empty() || payload.result.is_some() {
                            self.live_stdout = payload.stdout;
                        }

                        let mut trace = Trace {
                            language: if payload.language.is_empty() {
                                self.live_language.clone()
                            } else {
                                payload.language
                            },
                            status: Status::Ok,
                            source: self.live_source.clone(),
                            stdin: String::new(),
                            stdout: self.live_stdout.clone(),
                            steps: self.live_steps.clone(),
                            exit_code: None,
                            error: payload.error.clone(),
                            diagnostics: Vec::new(),
                            warnings: Vec::new(),
                            double_free: false,
                            double_free_line: None,
                            leaks: Vec::new(),
                        };

                        if let Some(res) = payload.result {
                            trace.status = res.status;
                            if let Some(out) = res.stdout {
                                trace.stdout = out;
                            }
                            trace.exit_code = res.exit_code;
                            trace.error = res.error;
                            trace.diagnostics = res.diagnostics;
                            trace.warnings = res.warnings;
                            trace.double_free = res.double_free;
                            trace.double_free_line = res.double_free_line;
                            trace.leaks = res.leaks;
                        }

                        let total = trace.steps.len();
                        let reset_to_end = was_at_end && total > 0;
                        self.adopt_trace(trace, false);
                        if reset_to_end {
                            self.step = total - 1;
                        }

                        match payload.status.as_str() {
                            "running" => {
                                self.state = TraceState::Running;
                                self.message = if total > 0 {
                                    format!("{total} steps — running…")
                                } else {
                                    format!("interactive run: {}…", self.subject)
                                };
                            }
                            "needs_input" => {
                                self.state = TraceState::WaitingInput;
                                self.message = format!("{total} steps — waiting for input");
                            }
                            "done" => {
                                let t = self.trace.as_ref().expect("just adopted");
                                let ok_steps = t.status.has_steps() && !t.steps.is_empty();
                                self.state = if ok_steps {
                                    TraceState::Ready
                                } else {
                                    TraceState::Failed
                                };
                                self.message = status_summary(t);
                            }
                            "unsupported" => {
                                self.state = TraceState::Failed;
                                self.message = payload
                                    .error
                                    .unwrap_or_else(|| "interactive mode unsupported".into());
                            }
                            other => {
                                self.state = if self.steps() > 0 {
                                    TraceState::Ready
                                } else {
                                    TraceState::Empty
                                };
                                self.message = other.to_string();
                            }
                        }
                    }
                    LiveReply::Failed { text } => {
                        self.state = TraceState::Failed;
                        self.message = text;
                        changed = true;
                    }
                    LiveReply::Stopped => {
                        self.state = if self.steps() > 0 {
                            TraceState::Ready
                        } else {
                            TraceState::Empty
                        };
                        self.message = "stopped".into();
                        changed = true;
                    }
                }
            }
            if finished {
                self.live = None;
            }
        }

        changed
    }

    /// Move to a step, clamped. `true` when it moved.
    pub fn seek(&mut self, to: usize) -> bool {
        let last = self.steps().saturating_sub(1);
        let to = to.min(last);
        let moved = to != self.step;
        self.step = to;
        moved
    }

    pub fn nudge(&mut self, by: i64) -> bool {
        let to = (self.step as i64 + by).max(0) as usize;
        self.seek(to)
    }

    /// Step over any nested calls starting at the current step.
    pub fn step_over(&mut self) -> bool {
        let Some(trace) = &self.trace else {
            return false;
        };
        let Some(cur) = trace.steps.get(self.step) else {
            return false;
        };
        let d = cur.stack.len();
        let target = ((self.step + 1)..trace.steps.len())
            .find(|&j| trace.steps[j].stack.len() <= d)
            .unwrap_or_else(|| trace.steps.len().saturating_sub(1));
        self.seek(target)
    }

    /// Step out of the current frame.
    pub fn step_out(&mut self) -> bool {
        let Some(trace) = &self.trace else {
            return false;
        };
        let Some(cur) = trace.steps.get(self.step) else {
            return false;
        };
        let d = cur.stack.len();
        let target = ((self.step + 1)..trace.steps.len())
            .find(|&j| trace.steps[j].stack.len() < d)
            .unwrap_or_else(|| trace.steps.len().saturating_sub(1));
        self.seek(target)
    }

    pub fn select_addr(&mut self, addr: Option<String>, name: Option<String>) {
        self.selected_addr = addr.filter(|a| !a.is_empty());
        self.selected_name = if self.selected_addr.is_some() {
            name.filter(|n| !n.is_empty())
        } else {
            None
        };
    }

    pub fn jump_change(&mut self, dir: i64) -> bool {
        let Some(ref addr) = self.selected_addr else {
            return false;
        };
        let Some(steps) = self.writes.get(addr) else {
            return false;
        };
        let target = if dir < 0 {
            steps.iter().copied().rev().find(|&s| s < self.step)
        } else {
            steps.iter().copied().find(|&s| s > self.step)
        };
        target.is_some_and(|to| self.seek(to))
    }

    pub fn tracked_view(&self) -> Option<TrackedValueView> {
        let addr = self.selected_addr.as_ref()?;
        let step = self.trace.as_ref()?.steps.get(self.step)?;
        let labels = label_map(step);
        let name = labels
            .get(addr)
            .cloned()
            .or_else(|| self.selected_name.clone())
            .unwrap_or_else(|| addr.clone());
        let current_value = self.sigs.get(self.step).and_then(|s| s.get(addr)).cloned();
        let change_steps = self.writes.get(addr).cloned().unwrap_or_default();
        let spark = numeric_history(&self.sigs, addr);
        Some(TrackedValueView {
            addr: addr.clone(),
            name,
            current_value,
            change_steps,
            spark,
        })
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.trace.as_ref()?.exit_code
    }

    pub fn error_detail(&self) -> Option<String> {
        self.trace.as_ref()?.error.clone()
    }

    pub fn diagnostics(&self) -> Vec<TraceDiagnosticView> {
        self.trace
            .as_ref()
            .map(|t| diagnostic_views(&t.diagnostics, "error"))
            .unwrap_or_default()
    }

    pub fn warnings(&self) -> Vec<TraceDiagnosticView> {
        self.trace
            .as_ref()
            .map(|t| diagnostic_views(&t.warnings, "warning"))
            .unwrap_or_default()
    }

    pub fn leaks(&self) -> Vec<TraceLeakView> {
        self.trace
            .as_ref()
            .map(|t| {
                t.leaks
                    .iter()
                    .map(|l| TraceLeakView {
                        addr: l.addr.clone(),
                        size: l.size,
                        line: l.line,
                        kind: l.kind.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn double_free(&self) -> bool {
        self.trace.as_ref().is_some_and(|t| t.double_free)
    }

    pub fn double_free_line(&self) -> Option<u32> {
        self.trace.as_ref()?.double_free_line
    }

    /// Save the loaded trace under `<root>/.proton/traces/<stem>-<ts>.trace.json`.
    pub fn save_trace(&self) -> Result<PathBuf, String> {
        let Some(ref trace) = self.trace else {
            return Err("nothing to save — trace a program first".into());
        };
        let dir = self.root.join(".proton").join("traces");
        std::fs::create_dir_all(&dir)
            .map_err(|err| format!("could not create {}: {err}", dir.display()))?;
        let stem = Path::new(&self.subject)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "trace".into());
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("{stem}-{ts}.trace.json"));
        let json = serde_json::to_string_pretty(trace)
            .map_err(|err| format!("could not serialise trace: {err}"))?;
        std::fs::write(&path, json)
            .map_err(|err| format!("could not write {}: {err}", path.display()))?;
        Ok(path)
    }

    /// Load a previously saved trace JSON string.
    pub fn load_json(&mut self, json: &str, name: &str) -> Result<(), String> {
        let trace: Trace =
            serde_json::from_str(json).map_err(|err| format!("not a valid trace file: {err}"))?;
        let _ = self.stop();
        self.subject = if name.trim().is_empty() {
            "saved trace".into()
        } else {
            name.trim().to_string()
        };
        self.stdin = trace.stdin.clone();
        self.state = if trace.status.has_steps() && !trace.steps.is_empty() {
            TraceState::Ready
        } else {
            TraceState::Failed
        };
        self.message = status_summary(&trace);
        self.adopt_trace(trace, true);
        Ok(())
    }

    /// Export current trace JSON if present.
    pub fn export_json(&self) -> Option<String> {
        serde_json::to_string_pretty(self.trace.as_ref()?).ok()
    }

    /// The source line the current step is about to execute, so the editor can
    /// follow along.
    pub fn current_line(&self) -> Option<u32> {
        self.trace.as_ref()?.steps.get(self.step).map(|s| s.line)
    }

    /// The current step, rendered.
    pub fn view(&self) -> Option<StepView> {
        let trace = self.trace.as_ref()?;
        let step = trace.steps.get(self.step)?;
        Some(render(
            trace,
            step,
            self.step,
            &self.sigs,
            &self.call_tree,
        ))
    }
}

/* ── helpers & derived analysis ───────────────────────────────────── */

fn status_summary(trace: &Trace) -> String {
    match (&trace.error, trace.status) {
        (Some(error), _) if !error.trim().is_empty() => first_line(error),
        (_, Status::Ok) => {
            if let Some(code) = trace.exit_code.filter(|&c| c != 0) {
                format!("{} steps · exit {}", trace.steps.len(), code)
            } else {
                format!("{} steps", trace.steps.len())
            }
        }
        (_, status) => format!("{status:?}"),
    }
}

fn diagnostic_views(items: &[Diagnostic], default_severity: &str) -> Vec<TraceDiagnosticView> {
    items
        .iter()
        .map(|d| TraceDiagnosticView {
            line: d.line,
            column: d.column,
            message: d.message.clone(),
            severity: d
                .severity
                .clone()
                .unwrap_or_else(|| default_severity.to_string()),
        })
        .collect()
}

fn parse_addr_num(hex: Option<&str>) -> Option<u64> {
    hex.and_then(address)
}

fn scalar_of(value: &Value) -> Option<String> {
    match value {
        Value::Prim { repr, .. } => Some(repr.clone()),
        Value::String { str, .. } => Some(format!("{str:?}")),
        Value::Uninit { .. } => Some("(uninitialized)".into()),
        Value::Ptr {
            repr, target, str, ..
        } => {
            if let Some(r) = repr {
                Some(r.clone())
            } else if let Some(s) = str {
                Some(format!("{target} {s:?}"))
            } else {
                Some(target.clone())
            }
        }
        _ => None,
    }
}

fn short_value(value: &Value) -> String {
    match value {
        Value::String { str, .. } => format!("{str:?}"),
        Value::Ptr { repr, target, .. } => repr.clone().unwrap_or_else(|| target.clone()),
        Value::Uninit { .. } => "?".into(),
        Value::Prim { repr, .. } => repr.clone(),
        other => other.type_name().to_string(),
    }
}

fn signature(step: &Step) -> HashMap<String, String> {
    fn walk(node: &Value, sig: &mut HashMap<String, String>) {
        if let Some(ref addr) = node.at().addr {
            if let Some(s) = scalar_of(node) {
                sig.insert(addr.clone(), s);
            }
        }
        match node {
            Value::Struct { fields, .. } | Value::Union { fields, .. } => {
                for f in fields {
                    walk(&f.value, sig);
                }
            }
            Value::Array { elems, .. } => {
                for e in elems {
                    walk(e, sig);
                }
            }
            _ => {}
        }
    }

    let mut sig = HashMap::new();
    for frame in &step.stack {
        for var in frame.args.iter().chain(&frame.locals) {
            walk(&var.value, &mut sig);
        }
    }
    for var in &step.globals {
        walk(&var.value, &mut sig);
    }
    for block in &step.heap {
        walk(&block.value, &mut sig);
    }
    sig
}

fn build_index(trace: &Trace) -> (Vec<HashMap<String, String>>, HashMap<String, Vec<usize>>) {
    let sigs: Vec<HashMap<String, String>> = trace.steps.iter().map(signature).collect();
    let mut writes: HashMap<String, Vec<usize>> = HashMap::new();
    for i in 1..sigs.len() {
        let prev = &sigs[i - 1];
        let cur = &sigs[i];
        for (addr, val) in cur {
            if let Some(before) = prev.get(addr) {
                if before != val {
                    writes.entry(addr.clone()).or_default().push(i);
                }
            }
        }
    }
    (sigs, writes)
}

fn diff_sigs(prev: &HashMap<String, String>, cur: &HashMap<String, String>) -> HashSet<String> {
    let mut changed = HashSet::new();
    for (addr, val) in cur {
        if let Some(before) = prev.get(addr) {
            if before != val {
                changed.insert(addr.clone());
            }
        }
    }
    changed
}

fn numeric_history(sigs: &[HashMap<String, String>], addr: &str) -> Vec<TrackedPoint> {
    let mut pts = Vec::new();
    for (i, sig) in sigs.iter().enumerate() {
        let Some(raw) = sig.get(addr) else {
            continue;
        };
        if let Some(n) = parse_numeric_scalar(raw) {
            pts.push(TrackedPoint { step: i, value: n });
        }
    }
    pts
}

fn parse_numeric_scalar(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let body = s.strip_prefix('-').unwrap_or(s);
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if body.bytes().filter(|&b| b == b'.').count() > 1 {
        return None;
    }
    if body.starts_with('.') || body.ends_with('.') {
        return None;
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn label_map(step: &Step) -> HashMap<String, String> {
    fn walk(node: &Value, path: &str, out: &mut HashMap<String, String>) {
        if let Some(ref addr) = node.at().addr {
            out.entry(addr.clone()).or_insert_with(|| path.to_string());
        }
        match node {
            Value::Struct { fields, .. } | Value::Union { fields, .. } => {
                for f in fields {
                    let next = if path.is_empty() {
                        f.name.clone()
                    } else {
                        format!("{path}.{}", f.name)
                    };
                    walk(&f.value, &next, out);
                }
            }
            Value::Array { elems, .. } => {
                for (i, e) in elems.iter().enumerate() {
                    walk(e, &format!("{path}[{i}]"), out);
                }
            }
            _ => {}
        }
    }

    let mut out = HashMap::new();
    for frame in &step.stack {
        for var in frame.args.iter().chain(&frame.locals) {
            walk(&var.value, &var.name, &mut out);
        }
    }
    for var in &step.globals {
        walk(&var.value, &var.name, &mut out);
    }
    for block in &step.heap {
        let short_addr = if block.addr.len() > 6 {
            &block.addr[block.addr.len() - 6..]
        } else {
            &block.addr
        };
        let prefix = format!(
            "{}@{}",
            block.elem_type.as_deref().unwrap_or("block"),
            short_addr
        );
        walk(&block.value, &prefix, &mut out);
    }
    out
}

fn narrate(trace: &Trace, sigs: &[HashMap<String, String>], index: usize) -> (Option<String>, Option<String>) {
    if index == 0 || index >= trace.steps.len() {
        return (None, None);
    }
    let step = &trace.steps[index];
    let prev_step = &trace.steps[index - 1];
    let prev = &sigs[index - 1];
    let cur = &sigs[index];
    let mut parts: Vec<String> = Vec::new();

    for ret in &step.returns {
        let val = ret
            .value
            .as_ref()
            .map(short_value)
            .unwrap_or_default();
        parts.push(if val.is_empty() {
            format!("{} returned", ret.func)
        } else {
            format!("{} returned {val}", ret.func)
        });
    }

    if step.stack.len() > prev_step.stack.len() {
        if let Some(top) = step.stack.first() {
            let args: Vec<String> = top.args.iter().map(|a| short_value(&a.value)).collect();
            parts.push(format!("called {}({})", top.func, args.join(", ")));
        }
    }

    let labels = label_map(step);
    let mut changes = 0usize;
    let mut keys: Vec<&String> = cur.keys().collect();
    keys.sort();
    for addr in keys {
        let val = &cur[addr];
        let Some(before) = prev.get(addr) else {
            continue;
        };
        if before == val {
            continue;
        }
        let name = labels.get(addr).unwrap_or(addr);
        if before == "(uninitialized)" {
            parts.push(format!("{name} = {val}"));
        } else {
            parts.push(format!("{name}: {before} → {val}"));
        }
        changes += 1;
        if changes >= 4 {
            break;
        }
    }

    let before_blocks: HashSet<&str> = prev_step.heap.iter().map(|b| b.addr.as_str()).collect();
    let mut allocs = 0usize;
    for b in &step.heap {
        if !before_blocks.contains(b.addr.as_str()) {
            parts.push(format!(
                "allocated {} ({}B)",
                b.elem_type.as_deref().unwrap_or("block"),
                b.size
            ));
            allocs += 1;
            if allocs >= 2 {
                break;
            }
        }
    }

    if step.freed.len() > prev_step.freed.len() {
        let gone = step.freed.len() - prev_step.freed.len();
        parts.push(format!(
            "freed {gone} block{}",
            if gone == 1 { "" } else { "s" }
        ));
    }

    if parts.is_empty() {
        return (None, None);
    }

    let line_src = prev_step
        .line
        .checked_sub(1)
        .and_then(|l| trace.source.lines().nth(l as usize))
        .map(|s| {
            let trimmed = s.trim();
            if trimmed.chars().count() > 72 {
                let mut out: String = trimmed.chars().take(69).collect();
                out.push_str("...");
                out
            } else {
                trimmed.to_string()
            }
        });

    (line_src, Some(parts.join(" · ")))
}

/* ── call tree ────────────────────────────────────────────────────── */

fn build_call_tree(steps: &[Step]) -> Vec<CallNode> {
    let mut roots: Vec<CallNode> = Vec::new();
    let mut open: Vec<CallNode> = Vec::new();
    let mut next_id = 0usize;

    let mut close_into = |mut node: CallNode, exit_step: usize, ret: Option<String>, open: &mut Vec<CallNode>| {
        node.exit = exit_step;
        if ret.is_some() {
            node.ret = ret;
        }
        if let Some(parent) = open.last_mut() {
            parent.children.push(node);
        } else {
            roots.push(node);
        }
    };

    for (i, step) in steps.iter().enumerate() {
        let frames: Vec<&Frame> = step.stack.iter().rev().collect();
        let mut rets: Vec<String> = step
            .returns
            .iter()
            .map(|r| r.value.as_ref().map(short_value).unwrap_or_default())
            .collect();

        while !rets.is_empty() && !open.is_empty() {
            let node = open.pop().unwrap();
            let ret = Some(rets.remove(0)).filter(|s| !s.is_empty());
            close_into(node, i.saturating_sub(1), ret, &mut open);
        }

        while open.len() > frames.len() {
            let node = open.pop().unwrap();
            close_into(node, i.saturating_sub(1), None, &mut open);
        }

        let mut mismatch_at = None;
        for d in 0..open.len() {
            if open[d].func != frames[d].func {
                mismatch_at = Some(d);
                break;
            }
        }
        if let Some(d) = mismatch_at {
            while open.len() > d {
                let node = open.pop().unwrap();
                close_into(node, i.saturating_sub(1), None, &mut open);
            }
        }

        for d in open.len()..frames.len() {
            let f = frames[d];
            open.push(CallNode {
                id: next_id,
                func: f.func.clone(),
                depth: (d + 1) as u32,
                entry: i,
                exit: i,
                args: f.args.iter().map(|a| short_value(&a.value)).collect(),
                children: Vec::new(),
                ret: None,
            });
            next_id += 1;
        }

        for n in &mut open {
            n.exit = i;
        }
    }

    let last = steps.len().saturating_sub(1);
    while let Some(node) = open.pop() {
        close_into(node, last, None, &mut open);
    }

    roots
}

fn flatten_call_tree(roots: &[CallNode], current_step: usize) -> Vec<CallNodeView> {
    let mut deepest_id: Option<usize> = None;
    let mut deepest_depth: u32 = 0;

    fn find_deepest(
        node: &CallNode,
        step: usize,
        deepest_id: &mut Option<usize>,
        deepest_depth: &mut u32,
    ) {
        if step < node.entry || step > node.exit {
            return;
        }
        if deepest_id.is_none() || node.depth > *deepest_depth {
            *deepest_id = Some(node.id);
            *deepest_depth = node.depth;
        }
        for c in &node.children {
            find_deepest(c, step, deepest_id, deepest_depth);
        }
    }

    for r in roots {
        find_deepest(r, current_step, &mut deepest_id, &mut deepest_depth);
    }

    let mut out = Vec::new();
    fn emit(node: &CallNode, step: usize, deepest: Option<usize>, out: &mut Vec<CallNodeView>) {
        out.push(CallNodeView {
            id: node.id,
            func: node.func.clone(),
            depth: node.depth,
            entry: node.entry,
            exit: node.exit,
            args: node.args.clone(),
            ret: node.ret.clone(),
            active: step >= node.entry && step <= node.exit,
            current: Some(node.id) == deepest,
        });
        for c in &node.children {
            emit(c, step, deepest, out);
        }
    }

    for r in roots {
        emit(r, current_step, deepest_id, &mut out);
    }
    out
}

/* ── structure graphs & numeric array bars ────────────────────────── */

fn find_arrays(step: &Step, changed: &HashSet<String>) -> Vec<ArrayBarView> {
    fn consider(name: String, node: &Value, changed: &HashSet<String>, out: &mut Vec<ArrayBarView>) {
        let Value::Array { elems, .. } = node else {
            return;
        };
        if elems.len() < 2 {
            return;
        }
        let mut values = Vec::with_capacity(elems.len());
        let mut hot = Vec::with_capacity(elems.len());
        let mut addrs = Vec::with_capacity(elems.len());
        for e in elems {
            let Value::Prim { repr, at, .. } = e else {
                return;
            };
            let Some(v) = parse_numeric_scalar(repr) else {
                return;
            };
            values.push(v);
            hot.push(at.addr.as_ref().is_some_and(|a| changed.contains(a)));
            addrs.push(at.addr.clone());
        }
        out.push(ArrayBarView {
            name,
            values,
            changed: hot,
            addrs,
        });
    }

    let mut out = Vec::new();
    for frame in &step.stack {
        for var in frame.args.iter().chain(&frame.locals) {
            consider(var.name.clone(), &var.value, changed, &mut out);
        }
    }
    for block in &step.heap {
        let short_addr = if block.addr.len() > 4 {
            &block.addr[block.addr.len() - 4..]
        } else {
            &block.addr
        };
        let label = format!(
            "{} {}",
            block.elem_type.as_deref().unwrap_or("block"),
            short_addr
        );
        consider(label, &block.value, changed, &mut out);
    }
    out
}

fn node_label(block: &Block) -> String {
    match &block.value {
        Value::Struct { fields, .. } | Value::Union { fields, .. } => {
            let summary_opt = if let Value::Struct { summary, .. } = &block.value {
                summary.as_ref()
            } else {
                None
            };
            for f in fields {
                if matches!(f.value, Value::Prim { .. } | Value::String { .. }) {
                    return short_value(&f.value);
                }
            }
            if let Some(s) = summary_opt {
                return s.clone();
            }
        }
        Value::Array { elems, count, .. } => {
            let items: Vec<String> = elems
                .iter()
                .take(4)
                .map(|e| match e {
                    Value::Ptr { repr: None, r#type, .. } => {
                        if r#type.is_empty() {
                            "obj".into()
                        } else {
                            r#type.clone()
                        }
                    }
                    other => short_value(other),
                })
                .collect();
            let suffix = if count.unwrap_or(0) > 4 { ", …" } else { "" };
            return format!("[{}{suffix}]", items.join(", "));
        }
        Value::Prim { .. } | Value::String { .. } => return short_value(&block.value),
        _ => {}
    }
    block
        .elem_type
        .clone()
        .unwrap_or_else(|| "block".to_string())
}

fn block_changed(block: &Block, changed: &HashSet<String>) -> bool {
    fn walk(n: &Value, changed: &HashSet<String>) -> bool {
        if n.at().addr.as_ref().is_some_and(|a| changed.contains(a)) {
            return true;
        }
        n.children().into_iter().any(|c| walk(c, changed))
    }
    walk(&block.value, changed)
}

fn build_structure(step: &Step, changed: &HashSet<String>) -> StructureView {
    let arrays = find_arrays(step, changed);
    let blocks = &step.heap;
    if blocks.is_empty() {
        return StructureView {
            kind: "none".into(),
            nodes: Vec::new(),
            edges: Vec::new(),
            arrays,
        };
    }

    let block_nums: Vec<Option<u64>> = blocks.iter().map(|b| address(&b.addr)).collect();
    let mut exact: HashMap<u64, usize> = HashMap::new();
    for (idx, num) in block_nums.iter().enumerate() {
        if let Some(n) = *num {
            exact.insert(n, idx);
        }
    }

    let owner = |target: &str| -> Option<usize> {
        let t = address(target)?;
        if t == 0 {
            return None;
        }
        if let Some(&idx) = exact.get(&t) {
            return Some(idx);
        }
        for (idx, b) in blocks.iter().enumerate() {
            if let Some(s) = block_nums[idx] {
                if t > s && t < s + b.size {
                    return Some(idx);
                }
            }
        }
        None
    };

    let mut outs: Vec<Vec<(String, Option<usize>)>> = vec![Vec::new(); blocks.len()];
    let mut graph_edges: Vec<(usize, usize, String)> = Vec::new();
    for (idx, b) in blocks.iter().enumerate() {
        fn walk(
            node: &Value,
            path: &str,
            owner: &dyn Fn(&str) -> Option<usize>,
            list: &mut Vec<(String, Option<usize>)>,
        ) {
            match node {
                Value::Ptr { target, .. } => {
                    if !target.is_empty() {
                        list.push((path.to_string(), owner(target)));
                    }
                }
                Value::Struct { fields, .. } | Value::Union { fields, .. } => {
                    for f in fields {
                        walk(&f.value, &f.name, owner, list);
                    }
                }
                Value::Array { elems, .. } => {
                    for (i, e) in elems.iter().enumerate() {
                        walk(e, &format!("[{i}]"), owner, list);
                    }
                }
                _ => {}
            }
        }
        let mut list = Vec::new();
        walk(&b.value, "", &owner, &mut list);
        for (label, to_opt) in &list {
            if let Some(to) = to_opt {
                graph_edges.push((idx, *to, label.clone()));
            }
        }
        outs[idx] = list;
    }

    let mut roots_for: Vec<Vec<String>> = vec![Vec::new(); blocks.len()];
    let mut root_indices: Vec<usize> = Vec::new();
    let mut seen_roots: HashSet<usize> = HashSet::new();
    for frame in &step.stack {
        for var in frame.args.iter().chain(&frame.locals) {
            fn walk_root(
                node: &Value,
                var_name: &str,
                owner: &dyn Fn(&str) -> Option<usize>,
                seen: &mut HashSet<usize>,
                roots_for: &mut [Vec<String>],
                order: &mut Vec<usize>,
            ) {
                match node {
                    Value::Ptr { target, .. } => {
                        if !target.is_empty() {
                            if let Some(target_idx) = owner(target) {
                                roots_for[target_idx].push(var_name.to_string());
                                if seen.insert(target_idx) {
                                    order.push(target_idx);
                                }
                            }
                        }
                    }
                    Value::Struct { fields, .. } | Value::Union { fields, .. } => {
                        for f in fields {
                            walk_root(&f.value, var_name, owner, seen, roots_for, order);
                        }
                    }
                    Value::Array { elems, .. } => {
                        for e in elems {
                            walk_root(e, var_name, owner, seen, roots_for, order);
                        }
                    }
                    _ => {}
                }
            }
            walk_root(
                &var.value,
                &var.name,
                &owner,
                &mut seen_roots,
                &mut roots_for,
                &mut root_indices,
            );
        }
    }

    // Classify graph: cycles -> DAG/shared -> list -> tree -> graph.
    let n = blocks.len();
    let mut mark = vec![0u8; n]; // 0 = white, 1 = grey, 2 = black
    fn has_cycle(u: usize, outs: &[Vec<(String, Option<usize>)>], mark: &mut [u8]) -> bool {
        mark[u] = 1;
        for (_, to_opt) in &outs[u] {
            if let Some(v) = to_opt {
                if mark[*v] == 1 {
                    return true;
                }
                if mark[*v] == 0 && has_cycle(*v, outs, mark) {
                    return true;
                }
            }
        }
        mark[u] = 2;
        false
    }
    let mut cyclic = false;
    for i in 0..n {
        if mark[i] == 0 && has_cycle(i, &outs, &mut mark) {
            cyclic = true;
            break;
        }
    }

    let mut indeg = vec![0usize; n];
    for &(_, to, _) in &graph_edges {
        indeg[to] += 1;
    }
    let max_out = outs
        .iter()
        .map(|l| l.iter().filter(|o| o.1.is_some()).count())
        .max()
        .unwrap_or(0);
    let shared = indeg.iter().any(|&d| d > 1);
    let kind = if cyclic {
        "cyclic"
    } else if shared {
        "graph"
    } else if max_out <= 1 {
        "list"
    } else if max_out <= 4 {
        "tree"
    } else {
        "graph"
    };

    let head_idx = root_indices
        .iter()
        .copied()
        .find(|&idx| indeg[idx] == 0)
        .or_else(|| (0..n).find(|&idx| indeg[idx] == 0))
        .unwrap_or(0);

    let mut positions: Vec<Option<(f64, f64)>> = vec![None; n];
    match kind {
        "list" => {
            let mut seen = HashSet::new();
            let mut cur = Some(head_idx);
            let mut i = 0usize;
            while let Some(u) = cur {
                if !seen.insert(u) {
                    break;
                }
                positions[u] = Some(((i as f64) * (NW + HGAP), 0.0));
                i += 1;
                cur = outs[u].iter().find_map(|o| o.1);
            }
            let mut stray = 0usize;
            for idx in 0..n {
                if positions[idx].is_none() {
                    positions[idx] = Some(((stray as f64) * (NW + HGAP), NH + VGAP));
                    stray += 1;
                }
            }
        }
        "tree" => {
            let mut widths: Vec<Option<f64>> = vec![None; n];
            let mut guard = HashSet::new();
            fn measure(
                u: usize,
                outs: &[Vec<(String, Option<usize>)>],
                widths: &mut [Option<f64>],
                guard: &mut HashSet<usize>,
            ) -> f64 {
                if !guard.insert(u) {
                    return 1.0;
                }
                let kids = &outs[u];
                if kids.is_empty() {
                    widths[u] = Some(1.0);
                    return 1.0;
                }
                let w: f64 = kids
                    .iter()
                    .map(|(_, k)| k.map_or(1.0, |v| measure(v, outs, widths, guard)))
                    .sum();
                let w = w.max(1.0);
                widths[u] = Some(w);
                w
            }
            measure(head_idx, &outs, &mut widths, &mut guard);

            let mut placed = HashSet::new();
            fn place(
                u: usize,
                x0: f64,
                depth: usize,
                outs: &[Vec<(String, Option<usize>)>],
                widths: &[Option<f64>],
                positions: &mut [Option<(f64, f64)>],
                placed: &mut HashSet<usize>,
            ) {
                if !placed.insert(u) {
                    return;
                }
                let mut x = x0;
                let mut centres = Vec::new();
                for (_, k_opt) in &outs[u] {
                    let w = k_opt.and_then(|v| widths[v]).unwrap_or(1.0);
                    if let Some(v) = *k_opt {
                        place(v, x, depth + 1, outs, widths, positions, placed);
                        centres.push(x + w / 2.0);
                    } else {
                        centres.push(x + 0.5);
                    }
                    x += w;
                }
                let cx = if centres.is_empty() {
                    x0 + widths[u].unwrap_or(1.0) / 2.0
                } else {
                    (centres[0] + centres[centres.len() - 1]) / 2.0
                };
                positions[u] = Some(((cx - 0.5) * (NW + HGAP), (depth as f64) * (NH + VGAP)));
            }
            place(
                head_idx,
                0.0,
                0,
                &outs,
                &widths,
                &mut positions,
                &mut placed,
            );

            let max_y = positions
                .iter()
                .flatten()
                .map(|p| p.1)
                .fold(0.0f64, f64::max);
            let mut stray = 0usize;
            for idx in 0..n {
                if positions[idx].is_none() {
                    positions[idx] = Some(((stray as f64) * (NW + HGAP), max_y + NH + VGAP));
                    stray += 1;
                }
            }
        }
        "cyclic" => {
            let r = ((n as f64) * (NW + HGAP) / (2.0 * std::f64::consts::PI)).max(90.0);
            for (i, pos) in positions.iter_mut().enumerate() {
                let angle = (i as f64 / n as f64) * 2.0 * std::f64::consts::PI
                    - std::f64::consts::FRAC_PI_2;
                *pos = Some((r + r * angle.cos(), r + r * angle.sin()));
            }
        }
        _ => {
            let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
            for (i, pos) in positions.iter_mut().enumerate() {
                *pos = Some((
                    ((i % cols) as f64) * (NW + HGAP),
                    ((i / cols) as f64) * (NH + VGAP),
                ));
            }
        }
    }

    let nodes = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let (x, y) = positions[i].unwrap_or((0.0, 0.0));
            let short = if b.addr.len() > 4 {
                &b.addr[b.addr.len() - 4..]
            } else {
                &b.addr
            };
            let sub = format!("{} {short}", b.elem_type.as_deref().unwrap_or(""))
                .trim()
                .to_string();
            StructureNodeView {
                addr: b.addr.clone(),
                label: node_label(b),
                sub,
                x,
                y,
                changed: block_changed(b, changed),
                roots: roots_for[i].clone(),
            }
        })
        .collect();

    let edges = graph_edges
        .into_iter()
        .map(|(from, to, label)| StructureEdgeView {
            from_addr: blocks[from].addr.clone(),
            to_addr: blocks[to].addr.clone(),
            label,
        })
        .collect();

    StructureView {
        kind: kind.into(),
        nodes,
        edges,
        arrays,
    }
}

/* ── physical memory layout ───────────────────────────────────────── */

fn build_layout(language: &str, step: &Step) -> LayoutView {
    if language == "python" {
        return LayoutView {
            supported: false,
            note: Some(
                "Python objects have identity, not an address layout — this view applies to C and C++."
                    .into(),
            ),
            stack: Vec::new(),
            heap: Vec::new(),
        };
    }

    #[derive(Clone)]
    struct RawItem {
        addr_num: u64,
        addr: String,
        size: u64,
        name: String,
        type_name: String,
    }

    let mut stack_items = Vec::new();
    for frame in &step.stack {
        for var in frame.args.iter().chain(&frame.locals) {
            let at = var.value.at();
            if let (Some(addr_str), Some(size)) = (&at.addr, at.size.filter(|&s| s > 0)) {
                if let Some(addr_num) = address(addr_str) {
                    stack_items.push(RawItem {
                        addr_num,
                        addr: addr_str.clone(),
                        size,
                        name: format!("{}.{}", frame.func, var.name),
                        type_name: var.value.type_name().to_string(),
                    });
                }
            }
        }
    }
    stack_items.sort_by(|a, b| b.addr_num.cmp(&a.addr_num));

    let mut heap_items = Vec::new();
    for b in &step.heap {
        if let Some(addr_num) = address(&b.addr) {
            heap_items.push(RawItem {
                addr_num,
                addr: b.addr.clone(),
                size: b.size,
                name: b.elem_type.clone().unwrap_or_else(|| "block".into()),
                type_name: format!(
                    "{}@L{}",
                    b.kind.as_deref().unwrap_or("heap"),
                    b.line.unwrap_or(0)
                ),
            });
        }
    }
    heap_items.sort_by(|a, b| a.addr_num.cmp(&b.addr_num));

    fn with_gaps(items: Vec<RawItem>, descending: bool) -> Vec<LayoutItemView> {
        let mut out = Vec::with_capacity(items.len());
        for i in 0..items.len() {
            let it = &items[i];
            let mut gap_after = None;
            let mut gap_far = false;
            if let Some(next) = items.get(i + 1) {
                let gap = if descending {
                    it.addr_num.saturating_sub(next.addr_num + next.size)
                } else {
                    next.addr_num.saturating_sub(it.addr_num + it.size)
                };
                if gap > GAP_LIMIT {
                    gap_far = true;
                } else if gap > 0 {
                    gap_after = Some(gap);
                }
            }
            out.push(LayoutItemView {
                addr: it.addr.clone(),
                size: it.size,
                name: it.name.clone(),
                type_name: it.type_name.clone(),
                gap_after,
                gap_far,
            });
        }
        out
    }

    LayoutView {
        supported: true,
        note: None,
        stack: with_gaps(stack_items, true),
        heap: with_gaps(heap_items, false),
    }
}

/* ── rendering one step ───────────────────────────────────────────── */

struct RenderCtx<'a> {
    changed: &'a HashSet<String>,
    freed: &'a HashSet<u64>,
    block_ranges: &'a [(String, u64, u64)],
}

fn render(
    trace: &Trace,
    step: &Step,
    index: usize,
    sigs: &[HashMap<String, String>],
    call_tree: &[CallNode],
) -> StepView {
    let graph = Graph::of(step);
    let freed_strs: Vec<&str> = step.freed.iter().map(|a| a.addr.as_str()).collect();
    let freed_nums: HashSet<u64> = step
        .freed
        .iter()
        .filter_map(|a| address(&a.addr))
        .collect();
    let block_ranges: Vec<(String, u64, u64)> = step
        .heap
        .iter()
        .filter(|b| b.size > 0)
        .filter_map(|b| address(&b.addr).map(|s| (b.addr.clone(), b.size, s + b.size)))
        .collect();

    let changed = if index > 0 && index < sigs.len() {
        diff_sigs(&sigs[index - 1], &sigs[index])
    } else {
        HashSet::new()
    };

    let ctx = RenderCtx {
        changed: &changed,
        freed: &freed_nums,
        block_ranges: &block_ranges,
    };

    let frames = step
        .stack
        .iter()
        .map(|frame| {
            let arg_count = frame.args.len();
            let slots = frame
                .args
                .iter()
                .enumerate()
                .map(|(i, var)| (true, i, var))
                .chain(
                    frame
                        .locals
                        .iter()
                        .enumerate()
                        .map(|(i, var)| (false, arg_count + i, var)),
                )
                .map(|(is_arg, _, var)| {
                    slot(
                        &format!("{}:{}", frame.id, var.name),
                        &var.name,
                        &var.value,
                        is_arg,
                        false,
                        None,
                        &ctx,
                    )
                })
                .collect();
            FrameView {
                id: frame.id.clone(),
                func: frame.func.clone(),
                line: frame.line,
                depth: frame.depth,
                slots,
            }
        })
        .collect();

    let prev_blocks: HashSet<&str> = if index > 0 {
        trace.steps[index - 1]
            .heap
            .iter()
            .map(|b| b.addr.as_str())
            .collect()
    } else {
        HashSet::new()
    };

    let heap = step
        .heap
        .iter()
        .map(|block| {
            let id = format!("heap:{}", block.addr);
            let slots = match &block.value {
                Value::Struct { fields, .. } => {
                    let (field_gaps, _) = padding_gaps(&block.value);
                    fields
                        .iter()
                        .enumerate()
                        .map(|(idx, f)| {
                            slot(
                                &format!("{id}.{}", f.name),
                                &f.name,
                                &f.value,
                                false,
                                f.is_base,
                                field_gaps.get(&idx).copied(),
                                &ctx,
                            )
                        })
                        .collect()
                }
                other => vec![slot(&id, "", other, false, false, None, &ctx)],
            };
            BlockView {
                slots,
                type_name: block
                    .elem_type
                    .clone()
                    .unwrap_or_else(|| block.value.type_name().to_string()),
                kind: block.kind.clone(),
                offset: block.offset,
                freed: freed_strs.contains(&block.addr.as_str()),
                fresh: index > 0 && !prev_blocks.contains(block.addr.as_str()),
                changed: block_changed(block, &changed),
                id,
                addr: block.addr.clone(),
                size: block.size,
                line: block.line,
            }
        })
        .collect();

    let edges = edges(step, &graph)
        .into_iter()
        .map(|edge| EdgeView {
            from: edge.from,
            to: edge.to,
            kind: match edge.kind {
                EdgeKind::Points => EdgeState::Points,
                EdgeKind::Null => EdgeState::Null,
                EdgeKind::Dangling => EdgeState::Dangling,
                EdgeKind::Unknown => EdgeState::Unknown,
            },
        })
        .collect();

    let split_at = step.stdout_len.min(trace.stdout.len());
    let stdout = trace
        .stdout
        .as_bytes()
        .get(..split_at)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    let stdout_pending = trace
        .stdout
        .as_bytes()
        .get(split_at..)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();

    let (narration_line, narration) = narrate(trace, sigs, index);
    let structure = build_structure(step, &changed);
    let calls = flatten_call_tree(call_tree, index);
    let layout = build_layout(&trace.language, step);

    StepView {
        index,
        line: step.line,
        func: step.func.clone(),
        signal: step.event == TraceEvent::Signal,
        frames,
        globals: step
            .globals
            .iter()
            .map(|var| {
                slot(
                    &format!("global:{}", var.name),
                    &var.name,
                    &var.value,
                    false,
                    false,
                    None,
                    &ctx,
                )
            })
            .collect(),
        heap,
        edges,
        stdout,
        stdout_pending,
        narration_line,
        narration,
        stack_depth: step.stack.len(),
        heap_count: step.heap.len(),
        structure,
        calls,
        layout,
    }
}

fn padding_gaps(node: &Value) -> (HashMap<usize, u64>, Option<u64>) {
    let Value::Struct { at, fields, .. } = node else {
        return (HashMap::new(), None);
    };
    let (Some(base), Some(total_size)) = (at.address(), at.size) else {
        return (HashMap::new(), None);
    };
    if fields.is_empty() {
        return (HashMap::new(), None);
    }
    let mut spans = Vec::with_capacity(fields.len());
    for (idx, f) in fields.iter().enumerate() {
        let fat = f.value.at();
        let (Some(a), Some(s)) = (fat.address(), fat.size.filter(|&s| s > 0)) else {
            return (HashMap::new(), None);
        };
        spans.push((idx, a, a + s));
    }
    spans.sort_by_key(|s| s.1);
    let mut gaps = HashMap::new();
    for i in 0..(spans.len() - 1) {
        let hole = spans[i + 1].1.saturating_sub(spans[i].2);
        if hole > 0 {
            gaps.insert(spans[i].0, hole);
        }
    }
    let tail = (base + total_size).saturating_sub(spans.last().unwrap().2);
    (gaps, (tail > 0).then_some(tail))
}

fn overrun_note(target: &str, block_ranges: &[(String, u64, u64)]) -> Option<String> {
    let t = address(target)?;
    if t == 0 {
        return None;
    }
    for (addr, size, end) in block_ranges {
        if t >= *end && t < *end + 64 {
            return Some(format!(
                "points {} byte(s) past the end of the {size}-byte block at {addr}",
                t - *end
            ));
        }
    }
    None
}

fn kind_name(value: &Value) -> &'static str {
    match value {
        Value::Prim { .. } => "prim",
        Value::Ptr { .. } => "ptr",
        Value::String { .. } => "string",
        Value::Struct { .. } => "struct",
        Value::Union { .. } => "union",
        Value::Array { .. } => "array",
        Value::Bytes { .. } => "bytes",
        Value::Uninit { .. } => "uninit",
        Value::Error { .. } => "error",
        Value::Unknown => "unknown",
    }
}

fn slot(
    id: &str,
    name: &str,
    value: &Value,
    is_arg: bool,
    is_base: bool,
    padding_after: Option<u64>,
    ctx: &RenderCtx<'_>,
) -> TraceSlot {
    let changed = value
        .at()
        .addr
        .as_ref()
        .is_some_and(|a| ctx.changed.contains(a));

    let mut points_to = None;
    let mut str_preview = None;
    let mut summary = None;
    let mut smart = None;
    let mut dynamic_type = None;
    let mut is_ref = false;
    let mut is_func = false;
    let mut overrun = None;
    let mut decl_line = None;
    let mut tail_padding = None;
    let mut truncated = false;
    let mut total_count = None;

    let repr = match value {
        Value::Prim { repr, .. } => repr.clone(),
        Value::Ptr {
            target,
            repr,
            str,
            is_func: func,
            is_ref: r,
            smart: sm,
            dynamic_type: dyn_t,
            ..
        } => {
            points_to = Some(target.clone());
            str_preview = str.clone();
            is_func = *func;
            is_ref = *r;
            smart = sm.clone();
            dynamic_type = dyn_t.clone();
            if repr.is_none() && !is_func {
                let _ = ctx.freed;
                overrun = overrun_note(target, ctx.block_ranges);
            }
            repr.clone().unwrap_or_else(|| target.clone())
        }
        Value::String { str, .. } => format!("{str:?}"),
        Value::Uninit { decl_line: dl, .. } => {
            decl_line = *dl;
            "uninitialized".into()
        }
        Value::Error { msg, .. } => msg.clone(),
        Value::Bytes { at, .. } => format!("{} bytes — type unknown", at.size.unwrap_or(0)),
        Value::Struct { summary: sum, .. } => {
            summary = sum.clone();
            String::new()
        }
        Value::Array {
            count,
            truncated: tr,
            ..
        } => {
            truncated = *tr;
            total_count = *count;
            String::new()
        }
        Value::Union { .. } | Value::Unknown => String::new(),
    };

    let children = match value {
        Value::Struct { fields, .. } => {
            let (gaps, tail) = padding_gaps(value);
            tail_padding = tail;
            fields
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    slot(
                        &format!("{id}.{}", f.name),
                        &f.name,
                        &f.value,
                        false,
                        f.is_base,
                        gaps.get(&i).copied(),
                        ctx,
                    )
                })
                .collect()
        }
        Value::Union { fields, .. } => fields
            .iter()
            .map(|f| {
                slot(
                    &format!("{id}.{}", f.name),
                    &f.name,
                    &f.value,
                    false,
                    f.is_base,
                    None,
                    ctx,
                )
            })
            .collect(),
        Value::Array { elems, .. } => elems
            .iter()
            .enumerate()
            .map(|(i, e)| slot(&format!("{id}[{i}]"), &format!("[{i}]"), e, false, false, None, ctx))
            .collect(),
        _ => Vec::new(),
    };

    let _ = parse_addr_num(value.at().addr.as_deref());

    TraceSlot {
        id: id.to_string(),
        name: name.to_string(),
        type_name: value.type_name().to_string(),
        kind: kind_name(value).to_string(),
        repr,
        addr: value.at().addr.clone(),
        size: value.at().size,
        points_to,
        str_preview,
        summary,
        smart,
        dynamic_type,
        is_ref,
        is_func,
        is_arg,
        is_base,
        changed,
        overrun_note: overrun,
        decl_line,
        padding_after,
        tail_padding,
        truncated,
        total_count,
        children,
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_real_linked_list_and_recursion_traces() {
        let traces_dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/code-visualizer/web/traces");
        let ll_path = traces_dir.join("02_linked_list.c.json");
        if !ll_path.is_file() {
            return;
        }
        let ll_json = std::fs::read_to_string(&ll_path).unwrap();
        let mut viz = Visualizer::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        viz.load_json(&ll_json, "02_linked_list.c").unwrap();
        assert_eq!(viz.state(), TraceState::Ready);
        assert!(viz.steps() > 3);

        // Scan the run to find the peak linked-list step before free() releases the heap.
        let view = (0..viz.steps())
            .filter_map(|i| {
                viz.seek(i);
                viz.view()
            })
            .max_by_key(|v| v.structure.nodes.len())
            .expect("step view");
        assert!(!view.structure.nodes.is_empty());
        assert!(
            matches!(view.structure.kind.as_str(), "list" | "cyclic" | "graph" | "tree"),
            "unexpected structure kind: {}",
            view.structure.kind
        );
        assert!(view.layout.supported);
        assert!(!view.calls.is_empty());

        // Find a step with narration and test value tracking.
        let mut found_narration = false;
        for i in 1..viz.steps() {
            viz.seek(i);
            let v = viz.view().unwrap();
            if v.narration.is_some() {
                found_narration = true;
                break;
            }
        }
        assert!(found_narration, "expected at least one narrated step");
    }

    #[test]
    fn tracks_variable_changes_and_steps_over_and_out() {
        let mut viz = Visualizer::new(std::env::temp_dir());
        let json = r#"{
          "language": "c",
          "status": "ok",
          "source": "int helper(int a) {\n  a = a + 1;\n  return a;\n}\nint main() {\n  int x = 1;\n  x = helper(x);\n  return 0;\n}\n",
          "stdout": "hello world",
          "steps": [
            {
              "step": 0, "line": 6, "func": "main", "stdout_len": 5,
              "stack": [{"id": "main@0", "func": "main", "line": 6, "depth": 0, "args": [],
                "locals": [{"name": "x", "value": {"kind": "uninit", "addr": "0x100", "size": 4, "type": "int"}}]}]
            },
            {
              "step": 1, "line": 7, "func": "main", "stdout_len": 5,
              "stack": [{"id": "main@0", "func": "main", "line": 7, "depth": 0, "args": [],
                "locals": [{"name": "x", "value": {"kind": "prim", "addr": "0x100", "size": 4, "type": "int", "repr": "1"}}]}]
            },
            {
              "step": 2, "line": 2, "func": "helper", "stdout_len": 5,
              "stack": [
                {"id": "helper@1", "func": "helper", "line": 2, "depth": 1,
                 "args": [{"name": "a", "value": {"kind": "prim", "addr": "0x90", "size": 4, "type": "int", "repr": "1"}}], "locals": []},
                {"id": "main@0", "func": "main", "line": 7, "depth": 0, "args": [],
                 "locals": [{"name": "x", "value": {"kind": "prim", "addr": "0x100", "size": 4, "type": "int", "repr": "1"}}]}
              ]
            },
            {
              "step": 3, "line": 3, "func": "helper", "stdout_len": 11,
              "stack": [
                {"id": "helper@1", "func": "helper", "line": 3, "depth": 1,
                 "args": [{"name": "a", "value": {"kind": "prim", "addr": "0x90", "size": 4, "type": "int", "repr": "2"}}], "locals": []},
                {"id": "main@0", "func": "main", "line": 7, "depth": 0, "args": [],
                 "locals": [{"name": "x", "value": {"kind": "prim", "addr": "0x100", "size": 4, "type": "int", "repr": "1"}}]}
              ]
            },
            {
              "step": 4, "line": 8, "func": "main", "stdout_len": 11,
              "returns": [{"func": "helper", "value": {"kind": "prim", "type": "int", "repr": "2"}}],
              "stack": [{"id": "main@0", "func": "main", "line": 8, "depth": 0, "args": [],
                "locals": [{"name": "x", "value": {"kind": "prim", "addr": "0x100", "size": 4, "type": "int", "repr": "2"}}]}]
            }
          ]
        }"#;
        viz.load_json(json, "test.c").unwrap();
        assert_eq!(viz.steps(), 5);

        // Select x at 0x100: changes at step 1 (uninit -> 1) and step 4 (1 -> 2).
        viz.select_addr(Some("0x100".into()), Some("x".into()));
        let tracked = viz.tracked_view().expect("tracked");
        assert_eq!(tracked.change_steps, vec![1, 4]);
        assert_eq!(tracked.spark.len(), 4);

        assert!(viz.jump_change(1));
        assert_eq!(viz.step_index(), 1);
        let view1 = viz.view().unwrap();
        assert_eq!(view1.stdout, "hello");
        assert_eq!(view1.stdout_pending, " world");
        assert!(view1.narration.as_deref().unwrap().contains("x = 1"));

        // Step into helper (step 2), then step out -> step 4.
        viz.seek(2);
        assert!(viz.step_out());
        assert_eq!(viz.step_index(), 4);
        let view4 = viz.view().unwrap();
        assert!(view4
            .calls
            .iter()
            .any(|c| c.func == "helper" && c.ret.as_deref() == Some("2")));

        // Save and reload via .proton/traces.
        let root = std::env::temp_dir().join(format!("proton-trace-save-{}", std::process::id()));
        viz.root = root.clone();
        let saved = viz.save_trace().expect("save");
        assert!(saved.is_file());
        let reloaded = std::fs::read_to_string(&saved).unwrap();
        let mut viz2 = Visualizer::new(&root);
        viz2.load_json(&reloaded, "reloaded.c").unwrap();
        assert_eq!(viz2.steps(), 5);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn python_layout_reports_unsupported_note_and_arrays_render_bars() {
        let traces_dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/code-visualizer/web/traces");
        let py_path = traces_dir.join("06_insertion_sort.py.json");
        if !py_path.is_file() {
            return;
        }
        let py_json = std::fs::read_to_string(&py_path).unwrap();
        let mut viz = Visualizer::new(std::env::temp_dir());
        viz.load_json(&py_json, "06_insertion_sort.py").unwrap();
        viz.seek(viz.steps().saturating_sub(1));
        let view = viz.view().unwrap();
        assert!(!view.layout.supported);
        assert!(view.layout.note.is_some());
        assert!(!view.structure.arrays.is_empty(), "expected array bars for insertion sort");
    }
}
