<div align="center">

<img src="brand/proton-icon.svg" width="96" height="96" alt="Proton">

# Proton

**One native modal workbench for every engineering instrument.**

*Code editing, live execution memory visualization, Jupyter + Colab GPU/TPU notebooks, spreadsheets, digital circuit simulation, formal logic proving, parametric B-Rep CAD, and multi-agent AI — unified under a sub-millisecond Rust core and shared Vim modal engine.*

[![Rust 1.82+](https://img.shields.io/badge/Rust-1.82%2B-orange?style=flat-square&logo=rust)](Cargo.toml)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri)](crates/proton-shell)
[![Platform](https://img.shields.io/badge/macOS-14%2B%20Apple%20Silicon-111116?style=flat-square&logo=apple)](docs/ARCHITECTURE.md)
[![Architecture](https://img.shields.io/badge/Workspace-23%20Crates%20%C2%B7%206%20Modes-ec6a88?style=flat-square)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-34d399?style=flat-square)](Cargo.toml)

<p>
  <a href="#why-proton">Why Proton</a> ·
  <a href="#the-six-modes">The Six Modes</a> ·
  <a href="#measured-benchmarks">Benchmarks</a> ·
  <a href="#proton-vs-fragmented-toolchains">Comparison</a> ·
  <a href="#architecture--workspace">Architecture</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#keybindings">Keybindings</a> ·
  <a href="#documentation">Documentation</a>
</p>

</div>

---

Every mode in Proton reads and writes a real, version-controllable document inside one deterministic Rust shell (`proton-core`). Instead of juggling separate Electron IDEs, browser notebooks, opaque spreadsheets, external simulators, and standalone CAD suites, Proton gives every discipline the same modal verbs, the same fuzzy finder (`⌘K` Telescope), the same multi-agent dock, and plain-text formats that diff cleanly in Git.

## Why Proton

- **Zero-Electron Native Core** — Pure Rust backend (`proton-core`) paired with a lightweight Tauri v2 / native WebKit shell, GPU-accelerated terminal rendering, macOS vibrancy glass, notch-aware full-screen safe-area handling, First-Launch Initial Setup wizard, and 7 live-switchable palettes led by **Antigravity Obsidian** (`antigravity-obsidian`, `aura-dark`, `tokyo-night`, `one-dark`, `catppuccin`, `nord`, `gruvbox-dark`).
- **Modal Editing as an Application Service** — One shared Vim engine resolves abstract verbs (`Delete·Line`, `y`, `d`, `p`, `␣` leader, `:` Ex commands) across all six modes: `dd` deletes a code line in Codex, a cell in Data, or a row in Excel.
- **Git-Diffable Everything** — Workbooks (`Name.sheet/`), digital circuits (`Name.circuit/`), theories & proofs (`.logic`, `.l4f`, `.proof`), parametric parts/assemblies/drawings/PCBs (`.part`, `.assembly`, `.drawing`, `.schematic`, `.board`), notebooks (`.ipynb`), and agent threads (`.proton/chats/`) are plain text so both humans and AI agents can inspect, diff, and patch them directly.
- **Multi-Agent AI on Your Existing Subscriptions** — Connect **Claude Code**, **Codex** (`gpt-6-astra` via app-server protocol), **Gemini**, and **Antigravity** (`agy`) using your own sign-ins—no copy-pasted API keys. Includes inline per-hunk diff review, one-click Undo on agent file writes, explicit Run/Skip command approval, and KaTeX equation rendering.
- **Remote-SSH & Dev Containers Without Compromise** — Attach to remote machines over multiplexed `ssh -T` NDJSON stdio (`proton-shell --remote-server`) while keeping the UI at full local frame rate, or develop inside `devcontainer.json` containers across **Docker**, **Graviton**, **Podman**, and **nerdctl** with automatic host↔container path mapping for LSP, DAP, Jupyter kernels, terminals, and agent tools.
- **Native Code Visualizer** — Built-in execution scrubber alongside Codex displaying live heap graphs, stack frames, and pointer edges step-by-step via [Code-Visualizer](docs/CODE-VISUALIZER.md).
- **Sandboxed Local Knowledge Library + MCP Server** — Index local Markdown vaults and PDFs with local BM25 passage ranking and clickable line/page citations (`[[file.md § Section L124-143]]`, `[[book.pdf § Ch. 6 p. 701]]`). Strictly scoped to folders declared in `.proton/settings.json` (no symlink escape), and also exported standalone via `proton-mcp` for external CLI clients.

---

## The Six Modes

Each mode isolates its own project workspace context (defaulting to `~/Proton/<Mode>` on first visit, while projects opened in multiple modes stay synchronized):

| Chord | Mode | Core Crates | File Formats | Highlights |
| :---: | :--- | :--- | :--- | :--- |
| `⌃1` | **Codex** | `proton-text`, `proton-syntax`, `proton-lsp`, `proton-dap`, `proton-vcs`, `proton-term`, `proton-trace` | Any source / `.tex` / `.bib` / PDF | Rope-backed buffers, viewport-scoped tree-sitter, out-of-process LSP & DAP, `clangd`/`clang-format`, splits, GPU terminal, Native Code Visualizer, Dev Containers, Remote-SSH, multi-agent dock, mobile Logcat/layout inspector |
| `⌃2` | **Data** | `proton-data` | `.ipynb` | Jupyter notebooks rendered in Codex chrome; auto-resolves `PROTON_PYTHON`, `.venv`, kernelspecs, container kernels, or Google Colab GPU/TPU runtimes; side-by-side dataframe tables, KaTeX markdown, cell-level Agent proposals |
| `⌃3` | **Excel** | `proton-sheet` | `Name.sheet/`, `.xlsx`, `.csv`, `.tsv` | Git-diffable workbook folders (`workbook.json` + `.cells`), 140+ Excel functions, incremental dependency-DAG recalc, `#CYCLE!` detection, virtualized grid, Vim + spreadsheet shortcuts, charts, Data↔Sheet dataframe bridge, `@sheet` tools |
| `⌃4` | **Circuit** | `proton-circuit` | `Name.circuit/`, `.dig` | Compatible with hneemann's [Digital](https://github.com/hneemann/Digital); gate-delay & high-speed CPU clock simulation, live wire coloring, test tables & waveform graphs, Quine–McCluskey minimization, K-maps, Verilog/VHDL/SVG export, `@circuit` tools |
| `⌃5` | **Logic** | `proton-logic` | `.logic`, `.l4f`, `.proof` | Instant truth tables, tautology/equivalence/validity checks, countermodels & semantic tableaux, K-maps, finite model finder (8-queens in `16 ms`), Fitch natural deduction / sequent calculus / resolution checker & prover, Circuit export, `@logic` tools |
| `⌃6` | **CAD** | `proton-cad`, `proton-board` | `.part`, `.assembly`, `.drawing`, `.schematic`, `.board` | Textual parametric B-Rep kernel (constrained sketches, extrude/revolve/sweep/loft/shell/sheet-metal, exact STL/3MF/STEP), assembly mates/BOM/exploded views, PC/watercooling library & tube routing, engineering drawings (PDF/SVG/DXF), KiCad-compatible PCB schematic/board layout with IPC-7351B footprints, DRC & Gerber export, `@cad` tools |

> **Workspace Evolution:** Former creative modes (Design, Model, Game, Canvas, Diffuse, Video) moved to a dedicated application, LaTeX/Reader moved to **Quark**, and standalone Chat/Notebook moved to **Baryon**. Codex continues to edit `.tex`/`.bib` with `texlab`, and Proton's built-in PDF viewer opens PDFs from any mode.

---

## Measured Benchmarks

All figures below come directly from release-build measurements and browser harnesses in the repository ([`docs/PERF-AUDIT-2026-10-13.md`](docs/PERF-AUDIT-2026-10-13.md), [`design/DESIGN.md`](design/DESIGN.md), and [`crates/proton-logic/`](crates/proton-logic/)):

### Core, Engine & Incremental Workloads

| Benchmark | Measured Result | Baseline / Previous | Improvement | Source |
| :--- | :---: | :---: | :---: | :--- |
| Idle core heartbeat (`Session::poll`) | **0.4–0.6 µs** | — | Sub-microsecond idle | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| Cached login-shell `PATH` restore on launch | **0.1 ms** | 130–150 ms (`zsh -l`) | **~1,400× faster** | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| Restore 6 saved workspaces (release) | **< 3 ms** warm / **11 ms** cold | — | No lazy-stub overhead needed | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| WebKit mode initialization + JS parse | **~9 ms** total (~4 ms init + ~5 ms parse) | — | All modes ready at boot | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| Finite model finder: all 92 solutions of 8-queens | **16 ms** | — | Native `proton-logic` solver | [`crates/proton-logic`](crates/proton-logic/) |
| Incremental library re-walk (40 notes, 1 edited, local embeddings) | **32 ms** | 2.2 s full re-walk | **~68× faster** | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| Large 38 MB / 1,230-page textbook view bytes | **22 ms** | 190 ms | **8.6× faster** | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |
| Large 38 MB / 1,230-page document undo | **20 µs** | 73 ms | **3,650× faster** | [`PERF-AUDIT`](docs/PERF-AUDIT-2026-10-13.md) |

### GPU Terminal Renderer (`tests/ui/terminal-bench.html`)

Measured on a **52 × 100** terminal grid scrolling colored build logs one line per frame (two instanced GPU draws — cell colors then rasterized glyph atlas — while keeping an invisible DOM layer synced after 150 ms idle for native text selection, clipboard copy, and screen-reader accessibility):

| Process Budget per Frame | Proton GPU Renderer | DOM Text Renderer | Speedup | Source |
| :--- | :---: | :---: | :---: | :--- |
| Web process | **1.8 ms** | 4.7 ms | **2.6× faster** | [`DESIGN.md`](design/DESIGN.md) |
| WebKit GPU process | **0.6 ms** | 3.5 ms | **5.8× faster** | [`DESIGN.md`](design/DESIGN.md) |
| **Combined frame time** | **2.4 ms** | **8.2 ms** | **3.4× faster** | [`terminal-bench.html`](tests/ui/terminal-bench.html) |

Reproducible interactive UI benchmarks are included under `tests/ui/`:
- [`tests/ui/terminal-bench.html`](tests/ui/terminal-bench.html) — streaming colored build-log frame latency
- [`tests/ui/circuit-bench.html`](tests/ui/circuit-bench.html) — **2,502 parts / 5,004 wires** panned across 7 zoom levels against a **16.7 ms (60 fps)** budget

---

## Proton vs. Fragmented Toolchains

| Capability | Proton | Electron IDEs (VS Code / Cursor) | Terminal Editors (Neovim) | Separate Specialist Apps *(Jupyter + Excel + Digital + FreeCAD/KiCad)* |
| :--- | :--- | :--- | :--- | :--- |
| **Runtime & Shell** | Native **Rust core + Tauri v2 WebKit**; GPU terminal & vibrancy | Bundled Chromium + Node.js per window | Terminal UI (no native WebGL/CAD/plots) | 5–6 independent runtimes & window systems |
| **Modal Editing** | **Application-wide Vim verb service** across all 6 modes | Per-editor extension (breaks in notebooks/grids/tools) | Editor & terminal only | Unavailable or inconsistent |
| **Engineering Instruments** | Code, Jupyter/Colab, Excel, Circuits, Logic, Parametric CAD & PCB in one window | Code + basic notebook extensions | Code only | Context-switch across separate apps |
| **Git-Diffable Storage** | **Plain-text formats everywhere** (`.sheet/`, `.circuit/`, `.part`, `.logic`, `.ipynb`) | Binary/opaque extension state for grids & CAD | Text files only | Binary `.xlsx`, `.FCStd`, `.dig` XML, separate exports |
| **Remote & Containers** | **Native UI + remote Rust core over `ssh -T` NDJSON**; Graviton/Docker/Podman/nerdctl path mapping | Remote extension host inside container/SSH | SSH terminal session (no rich plots/3D/CAD) | Manual tunneling or X11/VNC forwarding |
| **AI Agent Integration** | **Claude, Codex, Gemini & Antigravity** with per-hunk diff, 1-click Undo, sandboxed BM25 MCP library & cross-mode `@sheet`/`@circuit`/`@logic`/`@cad` | Extension-scoped chat/composer | Third-party plugins | Siloed web chats without shared workspace context |
| **Code Execution Viz** | **Native Code Visualizer** (heap graph, stack frames, pointer scrubber) | External debuggers / separate tools | External debuggers | Separate tools |

---

## Architecture & Workspace

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  ui/  (Tauri v2 WebKit Shell · 7 Obsidian Palettes · GPU Terminal)      │
│  Codex · Data · Excel · Circuit · Logic · CAD · Visualizer · Agent Dock │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │ Deterministic JSON Commands / Events
                                │ (In-process IPC  or  SSH NDJSON stdio)
┌───────────────────────────────▼─────────────────────────────────────────┐
│  crates/proton-core  (Zero UI dependencies · Mode Registry · Vim Bus)   │
├───────────────┬───────────────────────────────┬─────────────────────────┤
│ Core Services │ Language, Trace & AI          │ Domain Engines          │
│ • proton-text │ • proton-syntax (Tree-sitter) │ • proton-data (Jupyter) │
│ • proton-index│ • proton-lsp / proton-dap     │ • proton-sheet (Excel)  │
│ • proton-vcs  │ • proton-agent / claude       │ • proton-circuit        │
│ • proton-term │ • proton-council              │ • proton-logic          │
│ • proton-lib  │ • proton-mcp (MCP server)     │ • proton-cad            │
│ • proton-plugin (Wasmtime) · proton-container │ • proton-board (PCB)    │
│               │ • proton-trace (Visualizer)   │                         │
└───────────────┴───────────────────────────────┴─────────────────────────┘
```

### Workspace Layout (23 Crates + UI & Docs)

| Path | Role |
| :--- | :--- |
| [`crates/proton-core/`](crates/proton-core/) | Headless workspace core — command/event bus, mode registry, modal engine, editor state |
| [`crates/proton-shell/`](crates/proton-shell/) | Tauri v2 macOS desktop shell, native vibrancy backdrop, IPC bridge & `--remote-server` |
| [`crates/proton-text/`](crates/proton-text/) | Rope-backed buffers (`ropey`), undo tree, Vim motions & text objects |
| [`crates/proton-syntax/`](crates/proton-syntax/) | Tree-sitter incremental parsing & viewport-scoped syntax highlighting |
| [`crates/proton-index/`](crates/proton-index/) | Telescope fuzzy matcher, file walker & background ripgrep search |
| [`crates/proton-lsp/`](crates/proton-lsp/) | Non-blocking Language Server Protocol client & process supervision |
| [`crates/proton-dap/`](crates/proton-dap/) | Out-of-process Debug Adapter Protocol client |
| [`crates/proton-vcs/`](crates/proton-vcs/) | Git status & buffer gutter diffs via `gix` / `gix-imara-diff` |
| [`crates/proton-term/`](crates/proton-term/) | PTY process management & diffed screen state for the GPU terminal |
| [`crates/proton-trace/`](crates/proton-trace/) | Native [Code-Visualizer](docs/CODE-VISUALIZER.md) trace consumer |
| [`crates/proton-container/`](crates/proton-container/) | `devcontainer.json` discovery, lifecycle hooks & Graviton/Docker/Podman/nerdctl path mapping |
| [`crates/proton-agent/`](crates/proton-agent/) | Streaming model runtime, SSE framing & workspace tool execution |
| [`crates/proton-claude/`](crates/proton-claude/) | Host adapters for Claude Code, Codex, Gemini & Antigravity CLIs |
| [`crates/proton-council/`](crates/proton-council/) | Blind tournament & multi-model family review orchestration |
| [`crates/proton-library/`](crates/proton-library/) | Local Markdown/PDF passage chunker, BM25 ranker & citation resolver |
| [`crates/proton-mcp/`](crates/proton-mcp/) | Standalone MCP binary serving `proton-library` to external AI clients |
| [`crates/proton-plugin/`](crates/proton-plugin/) | Wasmtime component-model plugin sandbox with epoch preemption & capability grants |
| [`crates/proton-data/`](crates/proton-data/) | `.ipynb` document engine & ZMQ Jupyter kernel bridge (local, container & Colab) |
| [`crates/proton-sheet/`](crates/proton-sheet/) | Spreadsheet engine — 140+ functions, incremental recalc, `.sheet/` & `.xlsx` |
| [`crates/proton-circuit/`](crates/proton-circuit/) | Digital logic simulator, Digital `.dig` loader, Quine–McCluskey & HDL export |
| [`crates/proton-logic/`](crates/proton-logic/) | Propositional/FO solver, semantic tableaux, finite model finder & proof checker |
| [`crates/proton-cad/`](crates/proton-cad/) | Parametric B-Rep geometry kernel, sketch solver, assemblies, drawings & STEP/STL/3MF |
| [`crates/proton-board/`](crates/proton-board/) | Schematic capture, KiCad footprint interop, IPC-7351B rules, DRC & Gerber export |
| [`ui/`](ui/) | Frontend application — all 6 modes, 7 themes, Telescope, onboarding & Code Visualizer |
| [`brand/`](brand/) | Vector icon, monochrome mark, PNG sizes 16→1024 & `.ico` ([details](brand/README.md)) |
| [`design/`](design/) | Full design system & Antigravity Obsidian UI specifications ([DESIGN.md](design/DESIGN.md)) |
| [`docs/`](docs/) | Architecture, stack rationale, subsystems, benchmarks & landing page |

---

## Quick Start

### Prerequisites

- **Rust `1.82+`** and Cargo
- **`cmake`** on `PATH` *(required because tree-sitter compiles its Wasm runtime against wasmtime's C API)*:
  - macOS: `brew install cmake`
  - Linux: install `cmake` via your distribution package manager
  - Windows: MSYS2 `mingw-w64-*-cmake`
- **Node.js & npm** *(for UI type-checking, unit tests, and Playwright harnesses)*

### Build, Run & Verify

```bash
# 1. Initialize the vendored Code Visualizer submodule
git submodule update --init

# 2. Run the native Tauri desktop app
cargo run -p proton-shell

# 3. Build a release installer bundle
cargo tauri build

# 4. Run Rust workspace tests
cargo test --workspace
```

```bash
# Frontend checks, unit tests & isolated Playwright suite
node ui/serve.mjs                # Serve UI harness standalone → http://localhost:5178
npm ci && npm run check          # Type-check UI modules & generated TS contracts
npm run test:unit                # Ordering, CAD, Remote-SSH, Container, Colab & Visualizer unit tests
npx playwright install chromium
npm run test:browser             # Full browser suite + preview smoke tests
```

---

## Agent, Notebook & MCP Setup

### Supported AI Engines

Configure your preferred provider in **Settings → AI & models** (`⌘,`). Proton drives each CLI using your existing sign-in—credentials never leave your local auth store:

| Engine | Invocation Protocol | Sign In | Override Env Var |
| :--- | :--- | :--- | :--- |
| **Codex** (`gpt-6-astra` default) | `codex app-server` | `codex login` | `PROTON_CODEX_BIN` |
| **Claude Code** | `claude` (`stream-json`) | `claude` | `PROTON_CLAUDE_BIN` |
| **Gemini** | `gemini --experimental-acp` | `gemini` | `PROTON_GEMINI_BIN` |
| **Antigravity** (`Gemini 4 Argon` default) | `agy` (`stream-json`) | `agy` | `PROTON_AGY_BIN` |

### Data Mode Python Kernel

Cells select the first environment containing `ipykernel` from `PROTON_PYTHON`, active Dev Container Python, project `.venv` / `venv` / `.env`, notebook `metadata.kernelspec`, or your login `PATH`:

```bash
python3 -m venv .venv && .venv/bin/python -m pip install ipykernel
```

### Standalone Library MCP (`proton-mcp`)

Expose your indexed Markdown notes and PDFs to Claude Code, Gemini CLI, or any MCP client offline with zero per-query cost:

```bash
# macOS bundle path (Linux: /usr/lib/Proton/proton-mcp, Windows: beside Proton.exe)
claude mcp add proton -- /Applications/Proton.app/Contents/Resources/proton-mcp
```

---

## Keybindings

Bare digits remain Vim motion counts, so top-level mode switching uses `⌃`:

| Shortcut | Action |
| :--- | :--- |
| `⌃1` – `⌃6` | Switch modes (**Codex**, **Data**, **Excel**, **Circuit**, **Logic**, **CAD**) |
| `⌘K` | Open **Telescope** fuzzy picker (files, symbols, cells, traces) |
| `␣` | **Leader** key (Normal mode) |
| `␣ff` / `␣fg` / `␣fl` | Find files / Live grep / Search local Library |
| `␣w` | Window split controls |
| `␣ku` / `␣kr` / `␣ks` / `␣ki` | Start/rebuild/stop/init **Dev Container** |
| `⌘⇧O` / `:ssh <host>` | Connect via **Remote-SSH** |
| `` ⌃` `` | Toggle GPU terminal |
| `i` / `v` / `⎋` | Insert / Visual / Normal mode |
| `:` | Ex command line (`:ssh`, `:container`, `:sort`, `:filter`, etc.) |
| `⌘,` | Open Settings |

---

## Documentation

| Document | Topic |
| :--- | :--- |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Crate layout, core/UI seam, capability matrix & milestones |
| [`docs/STACK.md`](docs/STACK.md) | Technical choices: Rust, `ropey`, tree-sitter, Wasmtime & renderer evaluation |
| [`design/DESIGN.md`](design/DESIGN.md) | Antigravity Obsidian design system, typography & GPU terminal architecture |
| [`docs/CODE-VISUALIZER.md`](docs/CODE-VISUALIZER.md) | Native Code Visualizer integration & trace protocol |
| [`docs/DEVCONTAINERS.md`](docs/DEVCONTAINERS.md) | `devcontainer.json`, Graviton/Docker/Podman/nerdctl & path mapping |
| [`docs/REMOTE_SSH.md`](docs/REMOTE_SSH.md) | Remote-SSH architecture, NDJSON protocol & port forwarding |
| [`docs/EXCEL.md`](docs/EXCEL.md) | Spreadsheet engine, formula grammar & `.sheet/` format |
| [`docs/CIRCUIT.md`](docs/CIRCUIT.md) | Digital simulator, `.circuit/` / `.dig` support & HDL export |
| [`docs/LOGIC.md`](docs/LOGIC.md) | Logic language, finite model finder & proof checker |
| [`docs/CAD.md`](docs/CAD.md) | Parametric B-Rep CAD kernel, assemblies, drawings & PCB design |
| [`docs/PERF-AUDIT-2026-10-13.md`](docs/PERF-AUDIT-2026-10-13.md) | Performance audit methodology & release measurements |
| [`brand/README.md`](brand/README.md) | Brand assets, SVG master & icon export pipeline |
