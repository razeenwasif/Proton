/* Code Visualizer: Memory, Structure, Calls, Layout, Interactive Console,
 * Value Inspector, Narration, Leaks & Diagnostics, Examples, Save/Open.
 *
 * Pure rendering helpers are exported so Node tests can verify every view
 * without a browser DOM. */

import { escapeHtml as esc } from "./html.js";

/** @typedef {import("./protocol").Dispatch} Dispatch */
/** @typedef {import("./protocol").WireEvent} WireEvent */
/** @typedef {Extract<WireEvent, { type: "trace" }>} TraceEvent */
/** @typedef {import("./protocol").JsonWire<import("./bindings/BlockView").BlockView>} BlockView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/CallNodeView").CallNodeView>} CallNodeView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/FrameView").FrameView>} FrameView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/LayoutItemView").LayoutItemView>} LayoutItemView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/LayoutView").LayoutView>} LayoutView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/StepView").StepView>} StepView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/StructureView").StructureView>} StructureView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TraceDiagnosticView").TraceDiagnosticView>} TraceDiagnosticView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TraceExampleView").TraceExampleView>} TraceExampleView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TraceLanguageView").TraceLanguageView>} TraceLanguageView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TraceLeakView").TraceLeakView>} TraceLeakView */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TraceSlot").TraceSlot>} TraceSlot */
/** @typedef {import("./protocol").JsonWire<import("./bindings/TrackedValueView").TrackedValueView>} TrackedValueView */

const PANES_KEY = "proton.cviz.panes";
const DIR_KEY = "proton.cviz.dir";
const NW = 104;
const NH = 40;

/** @param {number} bytes */
function padRowHtml(bytes) {
  return (
    `<div class="cv-field cv-padding" title="Compiler alignment padding">` +
    `<span class="cv-fname">—</span>` +
    `<span class="cv-v cv-v-pad">${bytes} byte${bytes === 1 ? "" : "s"} padding</span>` +
    `</div>`
  );
}

/**
 * Render one value tree node into HTML. Pointer resolution happens in Rust.
 * @param {TraceSlot} slot
 * @returns {string}
 */
export function renderValueHtml(slot) {
  const chg = slot.changed ? " changed" : "";
  const selectable = slot.addr
    ? ` data-track-addr="${esc(slot.addr)}" data-track-name="${esc(slot.name || slot.typeName || slot.addr)}"`
    : "";

  switch (slot.kind) {
    case "uninit": {
      const title = slot.declLine
        ? ` title="declared at line ${slot.declLine}, which has not run yet"`
        : "";
      return `<span class="cv-v cv-v-uninit" data-node="${esc(slot.id)}"${selectable}${title}>uninitialized</span>`;
    }

    case "ptr": {
      const isNull = slot.repr === "NULL" || slot.repr === "nullptr";
      const cls = [
        "cv-v",
        "cv-v-ptr",
        slot.isRef ? "ref" : "",
        isNull ? "null" : "",
        slot.overrunNote ? "overrun" : "",
        chg.trim(),
      ]
        .filter(Boolean)
        .join(" ");
      const smart = slot.smart ? `<span class="cv-tag">${esc(slot.smart)}</span>` : "";
      const title = slot.overrunNote ? ` title="${esc(slot.overrunNote)}"` : "";
      let body = "";
      if (isNull) {
        body = `<span>${esc(slot.repr)}</span>`;
      } else if (slot.isFunc) {
        body = `<span>${esc(slot.repr || "fn")}</span>`;
      } else {
        const glyph = slot.isRef ? "&amp;" : "●";
        const val =
          slot.strPreview != null
            ? `<span class="cv-v-str">${esc(JSON.stringify(slot.strPreview))}</span>`
            : `<span class="cv-addr">${esc(slot.pointsTo || slot.repr)}</span>`;
        const dyn = slot.dynamicType
          ? `<span class="cv-tag">${esc(slot.dynamicType)}</span>`
          : "";
        body = `<span>${glyph}</span>${val}${dyn}`;
      }
      return `<span class="${cls}" data-node="${esc(slot.id)}"${selectable}${title}>${smart}${body}</span>`;
    }

    case "string":
      return `<span class="cv-v cv-v-str${chg}" data-node="${esc(slot.id)}"${selectable}>${esc(slot.repr)}</span>`;

    case "struct":
    case "union": {
      const sum = slot.summary
        ? `<div class="cv-v-summary">${esc(slot.summary)}</div>`
        : "";
      const fields = slot.children
        .map((c) => {
          const baseCls = c.isBase ? " base" : "";
          const pad = c.paddingAfter ? padRowHtml(c.paddingAfter) : "";
          return (
            `<div class="cv-field${baseCls}">` +
            `<span class="cv-fname"${c.isBase ? ' title="inherited base subobject"' : ""}>${esc(c.name)}</span>` +
            `<div class="cv-vval">${renderValueHtml(c)}</div>` +
            `</div>${pad}`
          );
        })
        .join("");
      const tail = slot.tailPadding ? padRowHtml(slot.tailPadding) : "";
      return `<div class="cv-v cv-v-struct" data-node="${esc(slot.id)}">${sum}${fields}${tail}</div>`;
    }

    case "array": {
      const cells = slot.children
        .map(
          (c, i) =>
            `<div class="cv-cell"><span class="cv-idx">${i}</span><div class="cv-vval">${renderValueHtml(c)}</div></div>`,
        )
        .join("");
      const more =
        slot.truncated && slot.totalCount != null
          ? `<span class="cv-more">… ${slot.totalCount} total</span>`
          : "";
      return `<div class="cv-v cv-v-array" data-node="${esc(slot.id)}">${cells}${more}</div>`;
    }

    case "bytes":
      return `<span class="cv-v cv-v-bytes" data-node="${esc(slot.id)}">${esc(slot.repr)}</span>`;

    case "error":
      return `<span class="cv-v cv-v-err" data-node="${esc(slot.id)}">${esc(slot.repr || "unreadable")}</span>`;

    default:
      return `<span class="cv-v cv-v-prim${chg}" data-node="${esc(slot.id)}"${selectable}>${esc(slot.repr || "?")}</span>`;
  }
}

/**
 * Render one variable row.
 * @param {TraceSlot} slot
 * @returns {string}
 */
export function slotHtml(slot) {
  const argCls = slot.isArg ? " arg" : "";
  const title = slot.typeName ? ` title="${esc(slot.typeName)}"` : "";
  return (
    `<div class="cv-var${argCls}">` +
    `<span class="cv-vname"${title}>${esc(slot.name)}</span>` +
    `<div class="cv-vval">${renderValueHtml(slot)}</div>` +
    `</div>`
  );
}

/**
 * Render one stack frame card.
 * @param {FrameView} frame
 * @param {boolean} isTop
 * @returns {string}
 */
export function frameHtml(frame, isTop) {
  const args = frame.slots.filter((s) => s.isArg);
  const locals = frame.slots.filter((s) => !s.isArg);
  let body = "";
  if (args.length) {
    body += `<div class="cv-sec-lbl">parameters</div>${args.map(slotHtml).join("")}`;
  }
  if (locals.length) {
    if (args.length) body += `<div class="cv-sec-lbl">locals</div>`;
    body += locals.map(slotHtml).join("");
  }
  if (!args.length && !locals.length) {
    body = `<div class="cv-sec-lbl">no variables</div>`;
  }
  return (
    `<div class="frame${isTop ? " top" : ""}" data-node="${esc(frame.id)}">` +
    `<div class="fh"><span>${esc(frame.func)}</span><span class="dim" style="margin-left:auto">L${frame.line}</span></div>` +
    `<div class="fb">${body}</div>` +
    `</div>`
  );
}

/**
 * Render one heap block card.
 * @param {BlockView} block
 * @returns {string}
 */
export function blockHtml(block) {
  const cls = [
    "block",
    block.freed ? "freed" : "",
    block.fresh ? "fresh" : "",
    block.changed ? "changed" : "",
  ]
    .filter(Boolean)
    .join(" ");
  const kind = block.kind && block.kind !== block.typeName ? block.kind : "";
  const size = block.size ? `${block.size}B` : "";
  const off = block.offset ? `+${block.offset}` : "";
  const bits = [size, kind, off].filter(Boolean).join(" · ");
  const atLine = block.line != null ? ` @ L${block.line}` : "";
  const tag = block.freed ? `<span class="cv-freed-tag">freed</span>` : "";

  let inner = "";
  if (block.slots.length === 1 && !block.slots[0].name) {
    const s = block.slots[0];
    const short = block.addr.slice(-6);
    inner = `<div class="cv-var"><span class="cv-vname" title="${esc(block.addr)}">${esc(short)}</span><div class="cv-vval">${renderValueHtml(s)}</div></div>`;
  } else {
    inner = block.slots
      .map((s, idx) => {
        const pad = s.paddingAfter ? padRowHtml(s.paddingAfter) : "";
        return (
          `<div class="cv-var">` +
          `<span class="cv-vname"${s.typeName ? ` title="${esc(s.typeName)}"` : ""}>${esc(s.name || `[${idx}]`)}</span>` +
          `<div class="cv-vval">${renderValueHtml(s)}</div>` +
          `</div>${pad}`
        );
      })
      .join("");
  }

  return (
    `<div class="${cls}" data-node="${esc(block.id)}" data-addr="${esc(block.addr)}">` +
    `<div class="fh"><span>${esc(block.typeName)}</span><span class="cv-meta">${esc(bits)}${esc(atLine)}</span>${tag}</div>` +
    `<div class="fb">${inner}</div>` +
    `</div>`
  );
}

/**
 * Render array bar charts and linked/tree/cyclic SVG graphs for the Structure pane.
 * @param {StructureView | null | undefined} structure
 * @returns {string}
 */
export function renderStructureHtml(structure) {
  if (!structure) {
    return `<div class="cv-empty">Press <b>Trace</b> to inspect data structures.</div>`;
  }

  const arraysHtml = structure.arrays
    .map((arr) => {
      const n = arr.values.length;
      const w = Math.max(220, n * 34);
      const h = 112;
      const lo = Math.min(0, ...arr.values);
      const hi = Math.max(0, ...arr.values, 1);
      const span = hi - lo || 1;
      const zero = h - ((0 - lo) / span) * h;
      const bw = w / n;
      const bars = arr.values
        .map((v, i) => {
          const bh = Math.abs(v / span) * h;
          const y = v >= 0 ? zero - bh : zero;
          const hot = arr.changed[i] ? " hot" : "";
          return (
            `<rect x="${(i * bw + bw * 0.15).toFixed(1)}" y="${Math.min(y, zero).toFixed(1)}" ` +
            `width="${(bw * 0.7).toFixed(1)}" height="${Math.max(2, bh).toFixed(1)}" rx="2" class="cv-sbar${hot}"/>` +
            `<text x="${(i * bw + bw / 2).toFixed(1)}" y="${h + 15}" class="cv-bars-idx">${v}</text>`
          );
        })
        .join("");
      return (
        `<div class="cv-bars">` +
        `<div class="cv-bars-head"><span class="cv-bars-name">${esc(arr.name)}</span><span class="dim">${n} elements</span></div>` +
        `<svg class="cv-bars-svg" viewBox="0 0 ${w} ${h + 22}" preserveAspectRatio="xMinYMid meet">` +
        `<line x1="0" y1="${zero.toFixed(1)}" x2="${w}" y2="${zero.toFixed(1)}" class="cv-bars-axis"/>` +
        bars +
        `</svg></div>`
      );
    })
    .join("");

  if (structure.kind === "none" || !structure.nodes.length) {
    if (arraysHtml) return arraysHtml;
    return `<div class="cv-empty">No arrays or linked structures at this step.</div>`;
  }

  const byAddr = new Map(structure.nodes.map((n) => [n.addr, n]));
  const xs = structure.nodes.map((n) => n.x);
  const ys = structure.nodes.map((n) => n.y);
  const minX = Math.min(...xs);
  const minY = Math.min(...ys);
  const maxX = Math.max(...xs);
  const maxY = Math.max(...ys);
  const vw = maxX - minX + NW + 44;
  const vh = maxY - minY + NH + 56;
  const vx = minX - 22;
  const vy = minY - 34;

  const edgesSvg = structure.edges
    .map((e) => {
      const a = byAddr.get(e.fromAddr);
      const b = byAddr.get(e.toAddr);
      if (!a || !b) return "";
      let d;
      if (Math.abs(a.y - b.y) < 2) {
        const right = b.x > a.x;
        const sx = a.x + (right ? NW : 0);
        const sy = a.y + NH / 2;
        const ex = b.x + (right ? 0 : NW);
        const ey = b.y + NH / 2;
        d = `M ${sx} ${sy} L ${ex} ${ey}`;
      } else {
        const x1 = a.x + NW / 2;
        const y1 = a.y + NH;
        const x2 = b.x + NW / 2;
        const y2 = b.y;
        d = `M ${x1} ${y1} C ${x1} ${y1 + 24}, ${x2} ${y2 - 24}, ${x2} ${y2}`;
      }
      return `<path d="${d}" class="cv-shape-edge" marker-end="url(#cv-sh-arrow)"/>`;
    })
    .join("");

  const rootsSvg = structure.nodes
    .flatMap((n) =>
      n.roots.slice(0, 1).map(
        (rName) =>
          `<text x="${n.x + NW / 2}" y="${n.y - 12}" class="cv-shape-root">${esc(rName)}</text>` +
          `<line x1="${n.x + NW / 2}" y1="${n.y - 8}" x2="${n.x + NW / 2}" y2="${n.y - 1}" class="cv-shape-rootline"/>`,
      ),
    )
    .join("");

  const nodesSvg = structure.nodes
    .map(
      (n) =>
        `<g class="cv-shape-node" transform="translate(${n.x},${n.y})" data-track-addr="${esc(n.addr)}" data-track-name="${esc(n.label)}">` +
        `<rect width="${NW}" height="${NH}" rx="7" class="cv-shape-rect${n.changed ? " changed" : ""}"/>` +
        `<text x="${NW / 2}" y="18" class="cv-shape-label">${esc(n.label)}</text>` +
        `<text x="${NW / 2}" y="31" class="cv-shape-sub">${esc(n.sub)}</text>` +
        `</g>`,
    )
    .join("");

  const head =
    `<div class="cv-shape-head"><span class="cv-shape-kind">${esc(structure.kind)}</span>` +
    `<span class="dim">${structure.nodes.length} object${structure.nodes.length === 1 ? "" : "s"}, ` +
    `${structure.edges.length} reference${structure.edges.length === 1 ? "" : "s"}</span></div>`;

  const graphSvg =
    `<svg class="cv-shape-svg" viewBox="${vx} ${vy} ${vw} ${vh}">` +
    `<defs><marker id="cv-sh-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">` +
    `<path d="M 0 0 L 10 5 L 0 10 z" fill="var(--accent)"/></marker></defs>` +
    edgesSvg +
    rootsSvg +
    nodesSvg +
    `</svg>`;

  return arraysHtml + head + graphSvg;
}

/**
 * Render chronological call tree rows.
 * @param {CallNodeView[]} calls
 * @returns {string}
 */
export function renderCallsHtml(calls) {
  if (!calls.length) {
    return `<div class="cv-empty">no calls in this trace</div>`;
  }
  return calls
    .map((node) => {
      const cls = ["cv-call", node.active ? "active" : "", node.current ? "current" : ""]
        .filter(Boolean)
        .join(" ");
      const pad = 8 + Math.max(0, node.depth - 1) * 14;
      const args = node.args
        .map((a) => `<span class="cv-call-arg">${esc(a)}</span>`)
        .join(`<span class="dim">, </span>`);
      const ret = node.ret ? `<span class="cv-call-ret">→ ${esc(node.ret)}</span>` : "";
      return (
        `<div class="${cls}" style="padding-left:${pad}px" data-cv-jump-step="${node.entry}">` +
        `<span class="cv-call-sig"><span class="cv-call-fn">${esc(node.func)}</span>` +
        `<span class="dim">(</span>${args}<span class="dim">)</span></span>` +
        ret +
        `<span class="cv-call-steps">${node.entry + 1}–${node.exit + 1}</span>` +
        `</div>`
      );
    })
    .join("");
}

/**
 * Render one address section inside Layout pane.
 * @param {string} title
 * @param {LayoutItemView[]} items
 * @returns {string}
 */
function renderLayoutSectionHtml(title, items) {
  if (!items.length) {
    return `<div class="cv-lay-section"><div class="cv-lay-head">${esc(title)}</div><div class="cv-empty">empty</div></div>`;
  }
  const max = Math.max(...items.map((i) => i.size), 1);
  const rows = items
    .map((it) => {
      const pct = Math.max(4, Math.round((it.size / max) * 100));
      const shortAddr = it.addr.length > 10 ? "0x" + it.addr.slice(-8) : it.addr;
      const gap = it.gapFar
        ? `<div class="cv-lay-gap far">⋯</div>`
        : it.gapAfter
          ? `<div class="cv-lay-gap">${it.gapAfter} byte${it.gapAfter === 1 ? "" : "s"} unused</div>`
          : "";
      return (
        `<div class="cv-lay-row" data-track-addr="${esc(it.addr)}" data-track-name="${esc(it.name)}">` +
        `<span class="cv-lay-addr">${esc(shortAddr)}</span>` +
        `<div class="cv-lay-bar"><div class="cv-lay-fill" style="width:${pct}%"></div></div>` +
        `<span class="cv-lay-size">${it.size}B</span>` +
        `<span class="cv-lay-name">${esc(it.name)}</span>` +
        `<span class="cv-lay-type">${esc(it.typeName)}</span>` +
        `</div>${gap}`
      );
    })
    .join("");
  return `<div class="cv-lay-section"><div class="cv-lay-head">${esc(title)}</div>${rows}</div>`;
}

/**
 * Render physical memory layout pane.
 * @param {LayoutView | null | undefined} layout
 * @returns {string}
 */
export function renderLayoutHtml(layout) {
  if (!layout) return `<div class="cv-empty">Press <b>Trace</b> to inspect layout.</div>`;
  if (!layout.supported) {
    return `<div class="cv-empty">${esc(layout.note || "Layout not available for this language.")}</div>`;
  }
  return renderLayoutSectionHtml("Stack", layout.stack) + renderLayoutSectionHtml("Heap", layout.heap);
}

/**
 * Render inline SVG sparkline for tracked numeric history.
 * @param {TrackedValueView} tracked
 * @param {number} step
 * @param {number} steps
 * @returns {string}
 */
export function renderSparkSvg(tracked, step, steps) {
  const pts = tracked.spark || [];
  if (pts.length < 2) return "";
  const w = 110;
  const h = 22;
  const vals = pts.map((p) => p.value);
  const lo = Math.min(...vals);
  const hi = Math.max(...vals);
  const span = hi - lo || 1;
  const maxStep = Math.max(1, steps - 1);
  /** @param {number} s */
  const xOf = (s) => 3 + (s / maxStep) * (w - 6);
  /** @param {number} v */
  const yOf = (v) => h - 3 - ((v - lo) / span) * (h - 6);
  const poly = pts.map((p) => `${xOf(p.step).toFixed(1)},${yOf(p.value).toFixed(1)}`).join(" ");
  let dot = "";
  const cur = pts.find((p) => p.step === step);
  if (cur) {
    dot = `<circle cx="${xOf(cur.step).toFixed(1)}" cy="${yOf(cur.value).toFixed(1)}" r="2.6" class="cv-spark-dot"/>`;
  }
  return `<polyline points="${poly}" fill="none" class="cv-spark-line"/>${dot}`;
}

/**
 * Render leaks / double-free banner HTML.
 * @param {TraceLeakView[]} leaks
 * @param {boolean} doubleFree
 * @param {number | null} doubleFreeLine
 * @returns {string}
 */
export function renderLeaksHtml(leaks, doubleFree, doubleFreeLine) {
  if (!doubleFree && !leaks.length) return "";
  let html = "";
  if (doubleFree) {
    const at = doubleFreeLine ? ` at line ${doubleFreeLine}` : "";
    html += `<div class="cv-leak-head err">Double free detected${esc(at)}</div>`;
  }
  if (leaks.length) {
    const total = leaks.reduce((a, b) => a + b.size, 0);
    html += `<div class="cv-leak-head">${leaks.length} leaked block${leaks.length === 1 ? "" : "s"} (${total}B still allocated at exit)</div>`;
    html += leaks
      .slice(0, 6)
      .map(
        (l) =>
          `<div class="cv-leak-row"><span>${esc(l.addr)}</span> · <span>${l.size}B</span>` +
          `${l.line != null ? ` · allocated at L${l.line}` : ""}` +
          `${l.kind ? ` (${esc(l.kind)})` : ""}</div>`,
      )
      .join("");
  }
  return html;
}

/**
 * Render diagnostics & compiler/runtime errors HTML.
 * @param {TraceDiagnosticView[]} diagnostics
 * @param {TraceDiagnosticView[]} warnings
 * @param {string | null} errorDetail
 * @returns {string}
 */
export function renderDiagnosticsHtml(diagnostics, warnings, errorDetail) {
  const items = [
    ...diagnostics.map((d) => ({ ...d, severity: d.severity || "error" })),
    ...warnings.map((w) => ({ ...w, severity: w.severity || "warning" })),
  ];
  if (!items.length && !errorDetail) return "";
  const rows = items
    .map(
      (d) =>
        `<div class="cv-diag-row ${esc(d.severity)}"${d.line ? ` data-cv-goto-line="${d.line}"` : ""}>` +
        `<span class="cv-diag-loc">${d.line ? `L${d.line}` : d.severity}</span>` +
        `<span class="cv-diag-msg">${esc(d.message)}</span>` +
        `</div>`,
    )
    .join("");
  const raw =
    !items.length && errorDetail
      ? `<pre class="cv-diag-raw">${esc(errorDetail)}</pre>`
      : "";
  return rows + raw;
}

/**
 * Mount and coordinate the Visualizer dock controller.
 * @param {{
 *   root: Document,
 *   dispatch: Dispatch,
 *   showDock: (panel: string) => void,
 *   token: (name: string) => string,
 * }} opts
 */
export function createVisualizer({ root, dispatch, showDock, token }) {
  /** @type {Set<"memory" | "structure" | "calls" | "layout">} */
  const openPanes = loadSavedPanes();
  /** @type {"rows" | "cols"} */
  let stackDir = loadSavedDir();
  let expanded = false;
  let playing = false;
  /** @type {number | null} */
  let playTimer = null;
  let speedMs = 500;
  let stdinOpen = false;
  let examplesLoaded = false;
  /** @type {TraceEvent | null} */
  let lastEvent = null;

  const panel = () => /** @type {HTMLElement | null} */ (root.querySelector('[data-panel="visualizer"]'));
  /** @param {string} sel */
  const el = (sel) => /** @type {HTMLElement | null} */ (panel()?.querySelector(sel) ?? null);

  function loadSavedPanes() {
    try {
      const raw = localStorage.getItem(PANES_KEY);
      if (raw) {
        const list = JSON.parse(raw);
        if (Array.isArray(list)) {
          const valid = list.filter((v) => v === "memory" || v === "structure" || v === "calls" || v === "layout");
          if (valid.length) return new Set(valid);
        }
      }
    } catch {
      /* storage blocked */
    }
    return new Set(["memory"]);
  }

  function savePanes() {
    try {
      localStorage.setItem(PANES_KEY, JSON.stringify([...openPanes]));
    } catch {
      /* storage blocked */
    }
  }

  function loadSavedDir() {
    try {
      const raw = localStorage.getItem(DIR_KEY);
      if (raw === "cols" || raw === "rows") return raw;
    } catch {
      /* storage blocked */
    }
    return "rows";
  }

  function applyPaneLayout() {
    const p = panel();
    if (!p) return;
    p.querySelectorAll("[data-cv-view-btn]").forEach((b) => {
      const name = /** @type {HTMLElement} */ (b).dataset.cvViewBtn;
      const on = openPanes.has(/** @type {any} */ (name));
      b.classList.toggle("on", on);
      b.setAttribute("aria-pressed", String(on));
    });
    const stack = el("[data-cv-stack]");
    if (stack) {
      stack.classList.toggle("cols", stackDir === "cols");
    }
    const dirBtn = el("[data-cv-dir]");
    if (dirBtn) {
      dirBtn.textContent = stackDir === "cols" ? "Side by side" : "Stacked";
    }
    p.querySelectorAll("[data-cv-pane]").forEach((pane) => {
      const h = /** @type {HTMLElement} */ (pane);
      h.hidden = !openPanes.has(/** @type {any} */ (h.dataset.cvPane));
    });
    requestAnimationFrame(drawPointerEdges);
  }

  /** @param {boolean} on */
  function setExpanded(on) {
    expanded = on;
    const ws = root.querySelector('.workspace[data-ws="codex"]');
    if (ws) ws.classList.toggle("cv-expanded", on);
    const btn = el("[data-cv-expand]");
    if (btn) {
      btn.classList.toggle("on", on);
      btn.title = on ? "Dock Visualizer back to side panel (Esc)" : "Expand Visualizer to full width";
      btn.setAttribute("aria-pressed", String(on));
    }
    requestAnimationFrame(drawPointerEdges);
  }

  function stopPlaying() {
    playing = false;
    if (playTimer != null) {
      window.clearTimeout(playTimer);
      playTimer = null;
    }
    updateTransportButtons();
  }

  function schedulePlayTick() {
    if (!playing) return;
    if (!lastEvent || lastEvent.step >= Math.max(0, lastEvent.steps - 1)) {
      stopPlaying();
      return;
    }
    playTimer = window.setTimeout(() => {
      if (!playing || !lastEvent) return;
      if (lastEvent.step >= lastEvent.steps - 1) {
        stopPlaying();
        return;
      }
      dispatch({ type: "traceStep", by: 1 });
      schedulePlayTick();
    }, speedMs);
  }

  function startPlaying() {
    if (!lastEvent || lastEvent.steps <= 1) return;
    if (lastEvent.step >= lastEvent.steps - 1) {
      dispatch({ type: "traceSeek", step: 0 });
    }
    playing = true;
    updateTransportButtons();
    schedulePlayTick();
  }

  function updateTransportButtons() {
    const playBtn = el("[data-cv-play]");
    if (playBtn) {
      const useEl = playBtn.querySelector("use");
      if (useEl) useEl.setAttribute("href", playing ? "#i-pause" : "#i-play");
      playBtn.title = playing ? "Pause (Space)" : "Play (Space)";
      playBtn.classList.toggle("on", playing);
    }
    const steps = lastEvent?.steps ?? 0;
    const step = lastEvent?.step ?? 0;
    const prevDisable = steps <= 1 || step <= 0;
    const nextDisable = steps <= 1 || step >= steps - 1;
    pQueryAll("[data-trace-first], [data-trace-nudge='-1']").forEach((b) => {
      /** @type {HTMLButtonElement} */ (b).disabled = prevDisable;
    });
    pQueryAll("[data-trace-last], [data-trace-nudge='1'], [data-cv-over], [data-cv-out]").forEach((b) => {
      /** @type {HTMLButtonElement} */ (b).disabled = nextDisable;
    });
    if (playBtn) /** @type {HTMLButtonElement} */ (playBtn).disabled = steps <= 1;
  }

  /** @param {string} sel */
  function pQueryAll(sel) {
    const p = panel();
    return p ? [...p.querySelectorAll(sel)] : [];
  }

  function drawPointerEdges() {
    const canvas = /** @type {HTMLElement | null} */ (root.getElementById("cv-canvas"));
    const svg = /** @type {SVGSVGElement | null} */ (root.getElementById("cv-edges"));
    if (!canvas || !svg) return;
    if (!canvas.offsetParent || !openPanes.has("memory")) return;

    [...svg.querySelectorAll("path")].forEach((p) => p.remove());
    const origin = canvas.getBoundingClientRect();
    const view = lastEvent?.view ?? null;
    if (!view) return;

    const pairs = view.edges
      .filter((edge) => edge.kind === "points" || edge.kind === "dangling")
      .map((edge) => ({
        slot: canvas.querySelector(`[data-node="${CSS.escape(edge.from)}"]`),
        target: canvas.querySelector(`[data-node="${CSS.escape(edge.to)}"]`),
        dangling: edge.kind === "dangling",
      }));

    pairs.forEach(({ slot, target, dangling }) => {
      if (!slot) return;
      const dx = canvas.scrollLeft - origin.left;
      const dy = canvas.scrollTop - origin.top;

      if (!target) {
        if (!dangling) return;
        const a = slot.getBoundingClientRect();
        const x1 = a.right + dx;
        const y1 = a.top + a.height / 2 + dy;

        const stub = document.createElementNS("http://www.w3.org/2000/svg", "path");
        stub.setAttribute("d", `M${x1} ${y1} L${x1 + 34} ${y1}`);
        stub.setAttribute("fill", "none");
        stub.setAttribute("stroke", token("--err"));
        stub.setAttribute("stroke-width", "1.6");
        stub.setAttribute("stroke-dasharray", "4 3");
        svg.appendChild(stub);

        const gone = document.createElementNS("http://www.w3.org/2000/svg", "path");
        gone.setAttribute("d", `M${x1 + 38} ${y1 - 4} l8 8 M${x1 + 46} ${y1 - 4} l-8 8`);
        gone.setAttribute("fill", "none");
        gone.setAttribute("stroke", token("--err"));
        gone.setAttribute("stroke-width", "1.6");
        gone.setAttribute("stroke-linecap", "round");
        svg.appendChild(gone);
        return;
      }

      const a = slot.getBoundingClientRect();
      const b = target.getBoundingClientRect();
      const y1 = a.top + a.height / 2 + dy;
      const xTo = b.left + dx - 5;
      const yTo = b.top + 11 + dy;

      const sameColumn = a.left + dx > xTo;
      let d;
      if (sameColumn) {
        const lane = xTo - 15;
        const x1 = a.left + dx - 5;
        d = `M${x1} ${y1} C ${lane} ${y1}, ${lane} ${yTo}, ${xTo} ${yTo}`;
      } else {
        const x1 = a.right + dx;
        const bend = (xTo - x1) * 0.55;
        d = `M${x1} ${y1} C ${x1 + bend} ${y1}, ${xTo - bend} ${yTo}, ${xTo} ${yTo}`;
      }

      const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
      path.setAttribute("d", d);
      path.setAttribute("fill", "none");
      path.setAttribute("stroke-width", "1.6");
      path.setAttribute("stroke", dangling ? token("--err") : token("--info"));
      path.setAttribute("marker-end", dangling ? "url(#ahr)" : "url(#ah)");
      if (dangling) path.setAttribute("stroke-dasharray", "4 3");
      svg.appendChild(path);
    });
  }

  /**
   * Populate examples dropdown without overwriting selection needlessly.
   * @param {TraceExampleView[]} examples
   */
  function renderExamplesSelect(examples) {
    const select = /** @type {HTMLSelectElement | null} */ (el("[data-cv-examples]"));
    if (!select) return;
    if (!examples.length) {
      select.innerHTML = `<option value="">Examples…</option>`;
      return;
    }
    const existingCount = select.dataset.count;
    if (existingCount === String(examples.length)) return;
    select.dataset.count = String(examples.length);
    /** @type {Map<string, TraceExampleView[]>} */
    const byLang = new Map();
    for (const ex of examples) {
      let group = byLang.get(ex.language);
      if (!group) {
        group = [];
        byLang.set(ex.language, group);
      }
      group.push(ex);
    }
    const groups = [...byLang.entries()]
      .map(([lang, list]) => {
        const opts = list
          .map((e) => `<option value="${esc(e.id)}">${esc(e.title)}${e.stdin ? " (stdin)" : ""}</option>`)
          .join("");
        return `<optgroup label="${esc(lang.toUpperCase())}">${opts}</optgroup>`;
      })
      .join("");
    select.innerHTML = `<option value="">Examples…</option>${groups}`;
  }

  /** @param {TraceEvent} event */
  function render(event) {
    lastEvent = event;
    if (event.state === "running" && panel()?.style.display === "none") {
      showDock("visualizer");
    }

    const busy = event.state === "running" || event.state === "waitingInput";
    const subject = el("[data-trace-subject]");
    if (subject) subject.textContent = event.subject || "no trace";

    const status = el("[data-trace-status]");
    if (status) {
      status.textContent = event.message || "press ␣ct or click Trace";
      status.className =
        "chip" +
        (event.state === "failed"
          ? " err"
          : event.state === "waitingInput"
            ? " warn"
            : event.state === "running"
              ? " accent"
              : "");
    }

    const meta = el("[data-trace-meta]");
    if (meta) {
      meta.textContent = event.view
        ? `depth ${event.view.stackDepth} · ${event.view.heapCount} heap`
        : "";
    }

    const runBtn = /** @type {HTMLButtonElement | null} */ (el("[data-cv-run]"));
    const intBtn = /** @type {HTMLButtonElement | null} */ (el("[data-cv-interactive]"));
    const stopBtn = /** @type {HTMLButtonElement | null} */ (el("[data-cv-stop]"));
    const saveBtn = /** @type {HTMLButtonElement | null} */ (el("[data-cv-save]"));
    if (runBtn) runBtn.disabled = busy;
    if (intBtn) intBtn.disabled = busy;
    if (stopBtn) stopBtn.hidden = !busy;
    if (saveBtn) saveBtn.disabled = event.steps === 0;

    renderExamplesSelect(event.examples || []);

    // Stdin drawer: hide when an interactive session is active.
    const stdinWrap = el("[data-cv-stdin-wrap]");
    const stdinArea = /** @type {HTMLTextAreaElement | null} */ (el("[data-cv-stdin]"));
    const stdinBtn = el("[data-cv-stdin-toggle]");
    if (stdinArea && document.activeElement !== stdinArea && event.stdin !== undefined) {
      if (event.stdin && !stdinArea.value) {
        stdinArea.value = event.stdin;
        stdinOpen = true;
      }
    }
    if (stdinWrap) stdinWrap.hidden = event.interactive || !stdinOpen;
    if (stdinBtn) {
      stdinBtn.classList.toggle("on", stdinOpen && !event.interactive);
      stdinBtn.toggleAttribute("disabled", event.interactive);
    }

    // Interactive console bar
    const con = el("[data-cv-console]");
    const conState = el("[data-cv-console-state]");
    const conInput = /** @type {HTMLInputElement | null} */ (el("[data-cv-console-input]"));
    const conSend = /** @type {HTMLButtonElement | null} */ (el("[data-cv-console-send]"));
    const conEof = /** @type {HTMLButtonElement | null} */ (el("[data-cv-console-eof]"));
    const showConsole = event.interactive || event.state === "waitingInput";
    if (con) con.hidden = !showConsole;
    if (showConsole) {
      const waiting = event.state === "waitingInput";
      if (conState) {
        conState.textContent = waiting
          ? "waiting for input"
          : event.state === "running"
            ? "running"
            : event.state;
        conState.className = "cv-con-state " + (waiting ? "waiting" : "running");
      }
      if (conInput) {
        conInput.disabled = !waiting;
        if (waiting && document.activeElement !== conInput) conInput.focus();
      }
      if (conSend) conSend.disabled = !waiting;
      if (conEof) conEof.disabled = !waiting && event.state !== "running";
    }

    // Scrubber & step counter
    const scrub = /** @type {HTMLInputElement | null} */ (el("[data-trace-scrub]"));
    if (scrub) {
      scrub.max = String(Math.max(0, event.steps - 1));
      scrub.value = String(event.step);
      scrub.disabled = event.steps === 0;
    }
    const counter = el("[data-trace-step]");
    if (counter) {
      counter.textContent = event.steps ? `${event.step + 1} / ${event.steps}` : "—";
    }

    // Narration bar
    const nar = el("[data-cv-narration]");
    if (nar) {
      if (event.view?.narration) {
        const line = event.view.narrationLine
          ? `<span class="cv-nar-line">${esc(event.view.narrationLine)}</span>`
          : "";
        nar.innerHTML = `${line}<span class="cv-nar-what">${esc(event.view.narration)}</span>`;
        nar.hidden = false;
      } else {
        nar.innerHTML = "";
        nar.hidden = true;
      }
    }

    // Value Inspector & scrubber ticks
    const insp = el("[data-cv-inspector]");
    const ticks = el("[data-cv-ticks]");
    if (insp && event.tracked) {
      const t = event.tracked;
      const val = t.currentValue != null ? ` = ${t.currentValue}` : "";
      const cnt = t.changeSteps.length
        ? `${t.changeSteps.length} change${t.changeSteps.length === 1 ? "" : "s"}`
        : "never changes";
      const prevDisabled = !t.changeSteps.some((s) => s < event.step) ? " disabled" : "";
      const nextDisabled = !t.changeSteps.some((s) => s > event.step) ? " disabled" : "";
      const sparkSvg = renderSparkSvg(t, event.step, event.steps);
      insp.innerHTML =
        `<span class="cv-insp-label">${esc(t.name)}${esc(val)}</span>` +
        `<span class="cv-insp-count">${esc(cnt)}</span>` +
        `<button class="cv-btn" data-cv-prev-change${prevDisabled} title="Previous change">◀ prev</button>` +
        `<button class="cv-btn" data-cv-next-change${nextDisabled} title="Next change">next ▶</button>` +
        (sparkSvg ? `<svg class="cv-spark" viewBox="0 0 110 22" aria-hidden="true">${sparkSvg}</svg>` : "") +
        `<button class="cv-btn ghost" data-cv-clear-sel title="Stop tracking">✕</button>`;
      insp.hidden = false;
    } else if (insp) {
      insp.innerHTML = "";
      insp.hidden = true;
    }

    if (ticks) {
      if (event.tracked && event.tracked.changeSteps.length && event.steps > 1) {
        const max = event.steps - 1;
        ticks.innerHTML = event.tracked.changeSteps
          .map(
            (s) =>
              `<span class="cv-tick${s === event.step ? " at" : ""}" style="left:${((s / max) * 100).toFixed(2)}%"></span>`,
          )
          .join("");
      } else {
        ticks.innerHTML = "";
      }
    }

    // 4 sub-panes
    const stackEl = el("[data-trace-stack]");
    const heapEl = el("[data-trace-heap]");
    const structEl = el("[data-cv-structure]");
    const callsEl = el("[data-cv-calls]");
    const layoutEl = el("[data-cv-layout]");
    const outEl = el("[data-trace-stdout]");

    const view = event.view;
    if (!view) {
      if (stackEl) stackEl.innerHTML = `<div class="cv-empty">Press <b>Trace</b> or <b>␣ct</b> to trace this buffer.</div>`;
      if (heapEl) heapEl.innerHTML = "";
      if (structEl) structEl.innerHTML = renderStructureHtml(null);
      if (callsEl) callsEl.innerHTML = renderCallsHtml([]);
      if (layoutEl) layoutEl.innerHTML = renderLayoutHtml(null);
      if (outEl) outEl.innerHTML = "";
    } else {
      if (stackEl) {
        // Outermost first at top, innermost highlighted at bottom (matching Code-Visualizer).
        const frames = [...view.frames].reverse();
        const framesHtml = frames
          .map((f, idx) => frameHtml(f, idx === frames.length - 1))
          .join("");
        const globalsHtml = view.globals.length
          ? `<div class="frame"><div class="fh"><span>globals</span></div><div class="fb">${view.globals.map(slotHtml).join("")}</div></div>`
          : "";
        stackEl.innerHTML = `<div class="mem-h">Stack</div>${globalsHtml}${framesHtml}`;
      }
      if (heapEl) {
        heapEl.innerHTML =
          `<div class="mem-h">Heap</div>` +
          (view.heap.length
            ? view.heap.map(blockHtml).join("")
            : `<div class="dim">nothing allocated</div>`);
      }
      if (structEl && openPanes.has("structure")) {
        structEl.innerHTML = renderStructureHtml(view.structure);
      }
      if (callsEl && openPanes.has("calls")) {
        callsEl.innerHTML = renderCallsHtml(view.calls);
        callsEl.querySelector(".cv-call.current")?.scrollIntoView({ block: "nearest" });
      }
      if (layoutEl && openPanes.has("layout")) {
        layoutEl.innerHTML = renderLayoutHtml(view.layout);
      }
      if (outEl) {
        outEl.innerHTML =
          esc(view.stdout) +
          (view.stdoutPending ? `<span class="cv-out-pending">${esc(view.stdoutPending)}</span>` : "");
      }
    }

    // Leaks & Diagnostics
    const leaksEl = el("[data-cv-leaks]");
    if (leaksEl) {
      const html = renderLeaksHtml(event.leaks || [], !!event.doubleFree, event.doubleFreeLine ?? null);
      leaksEl.innerHTML = html;
      leaksEl.hidden = !html;
    }

    const diagEl = el("[data-cv-diagnostics]");
    if (diagEl) {
      const html = renderDiagnosticsHtml(
        event.diagnostics || [],
        event.warnings || [],
        event.state === "failed" ? event.errorDetail ?? null : null,
      );
      diagEl.innerHTML = html;
      diagEl.hidden = !html;
    }

    // Toolchain readiness note
    const toolEl = el("[data-cv-toolnote]");
    if (toolEl) {
      const notReady = (event.languages || []).filter((l) => !l.ready);
      const curLang = event.language
        ? (event.languages || []).find((l) => l.id === event.language)
        : null;
      if (curLang && !curLang.ready) {
        toolEl.innerHTML = `<b>${esc(curLang.name)}:</b> ${esc(curLang.reason)}${curLang.hint ? ` — <code>${esc(curLang.hint)}</code>` : ""}`;
        toolEl.hidden = false;
      } else if (event.state === "empty" && notReady.length && event.languages?.length) {
        toolEl.textContent = `Ready backends: ${(event.languages || []).filter((l) => l.ready).map((l) => l.name).join(", ") || "none"}`;
        toolEl.hidden = false;
      } else {
        toolEl.hidden = true;
      }
    }

    applyPaneLayout();
    updateTransportButtons();
  }

  /* ── DOM event delegation ─────────────────────────────────────────── */

  const p = panel();
  if (p) {
    p.addEventListener("input", (e) => {
      const scrub = /** @type {HTMLElement | null} */ (/** @type {Element} */ (e.target).closest?.("[data-trace-scrub]"));
      if (scrub) {
        stopPlaying();
        dispatch({ type: "traceSeek", step: Number(/** @type {HTMLInputElement} */ (scrub).value) });
      }
    });

    p.addEventListener("change", async (e) => {
      const t = /** @type {HTMLElement} */ (e.target);
      if (t.matches("[data-cv-examples]")) {
        const id = /** @type {HTMLSelectElement} */ (t).value;
        if (!id) return;
        stopPlaying();
        dispatch({ type: "traceLoadExample", id });
        /** @type {HTMLSelectElement} */ (t).value = "";
        return;
      }
      if (t.matches("[data-cv-speed]")) {
        speedMs = Number(/** @type {HTMLSelectElement} */ (t).value) || 500;
        if (playing) {
          stopPlaying();
          startPlaying();
        }
        return;
      }
      if (t.matches("[data-cv-open-file]")) {
        const input = /** @type {HTMLInputElement} */ (t);
        const file = input.files?.[0];
        if (!file) return;
        const json = await file.text();
        input.value = "";
        stopPlaying();
        dispatch({ type: "traceLoadJson", json, name: file.name });
      }
    });

    p.addEventListener("click", (e) => {
      const target = /** @type {Element} */ (e.target);
      if (target.closest("[data-cv-run]")) {
        stopPlaying();
        const stdin = /** @type {HTMLTextAreaElement | null} */ (el("[data-cv-stdin]"))?.value ?? "";
        dispatch({ type: "traceWithStdin", stdin });
        return;
      }
      if (target.closest("[data-cv-interactive]")) {
        stopPlaying();
        dispatch({ type: "traceInteractive" });
        return;
      }
      if (target.closest("[data-cv-stop]") || target.closest("[data-cv-console-stop]")) {
        stopPlaying();
        dispatch({ type: "traceStop" });
        return;
      }
      if (target.closest("[data-cv-console-send]")) {
        const inp = /** @type {HTMLInputElement | null} */ (el("[data-cv-console-input]"));
        if (!inp || inp.disabled) return;
        const text = inp.value;
        inp.value = "";
        dispatch({ type: "traceSendInput", text });
        return;
      }
      if (target.closest("[data-cv-console-eof]")) {
        dispatch({ type: "traceEndInput" });
        return;
      }
      if (target.closest("[data-cv-stdin-toggle]")) {
        stdinOpen = !stdinOpen;
        const wrap = el("[data-cv-stdin-wrap]");
        if (wrap) wrap.hidden = !stdinOpen;
        const btn = el("[data-cv-stdin-toggle]");
        if (btn) btn.classList.toggle("on", stdinOpen);
        if (stdinOpen) el("[data-cv-stdin]")?.focus();
        return;
      }
      if (target.closest("[data-cv-save]")) {
        dispatch({ type: "traceSave" });
        return;
      }
      if (target.closest("[data-cv-open]")) {
        el("[data-cv-open-file]")?.click();
        return;
      }
      if (target.closest("[data-cv-expand]")) {
        setExpanded(!expanded);
        return;
      }
      if (target.closest("[data-cv-dir]")) {
        stackDir = stackDir === "rows" ? "cols" : "rows";
        try {
          localStorage.setItem(DIR_KEY, stackDir);
        } catch {
          /* storage blocked */
        }
        applyPaneLayout();
        return;
      }
      const viewBtn = /** @type {HTMLElement | null} */ (target.closest("[data-cv-view-btn]"));
      if (viewBtn) {
        const view = /** @type {"memory" | "structure" | "calls" | "layout"} */ (viewBtn.dataset.cvViewBtn);
        if (/** @type {MouseEvent} */ (e).shiftKey) {
          openPanes.clear();
          openPanes.add(view);
        } else if (openPanes.has(view)) {
          if (openPanes.size > 1) openPanes.delete(view);
        } else {
          openPanes.add(view);
        }
        savePanes();
        if (lastEvent) render(lastEvent);
        else applyPaneLayout();
        return;
      }
      if (target.closest("[data-trace-first]")) {
        stopPlaying();
        dispatch({ type: "traceSeek", step: 0 });
        return;
      }
      if (target.closest("[data-trace-last]")) {
        stopPlaying();
        dispatch({ type: "traceSeek", step: Math.max(0, (lastEvent?.steps ?? 1) - 1) });
        return;
      }
      const nudge = /** @type {HTMLElement | null} */ (target.closest("[data-trace-nudge]"));
      if (nudge) {
        stopPlaying();
        dispatch({ type: "traceStep", by: Number(nudge.dataset.traceNudge) });
        return;
      }
      if (target.closest("[data-cv-play]")) {
        if (playing) stopPlaying();
        else startPlaying();
        return;
      }
      if (target.closest("[data-cv-over]")) {
        stopPlaying();
        dispatch({ type: "traceStepOver" });
        return;
      }
      if (target.closest("[data-cv-out]")) {
        stopPlaying();
        dispatch({ type: "traceStepOut" });
        return;
      }
      if (target.closest("[data-cv-prev-change]")) {
        stopPlaying();
        dispatch({ type: "traceJumpChange", dir: -1 });
        return;
      }
      if (target.closest("[data-cv-next-change]")) {
        stopPlaying();
        dispatch({ type: "traceJumpChange", dir: 1 });
        return;
      }
      if (target.closest("[data-cv-clear-sel]")) {
        dispatch({ type: "traceSelectAddr", addr: null, name: null });
        return;
      }
      const jump = /** @type {HTMLElement | null} */ (target.closest("[data-cv-jump-step]"));
      if (jump) {
        stopPlaying();
        dispatch({ type: "traceSeek", step: Number(jump.dataset.cvJumpStep) });
        return;
      }
      const track = /** @type {HTMLElement | null} */ (target.closest("[data-track-addr]"));
      if (track) {
        dispatch({
          type: "traceSelectAddr",
          addr: track.dataset.trackAddr ?? null,
          name: track.dataset.trackName ?? null,
        });
      }
    });

    p.addEventListener("keydown", (e) => {
      const ke = /** @type {KeyboardEvent} */ (e);
      const t = /** @type {HTMLElement | null} */ (ke.target);
      if (t?.matches("[data-cv-console-input]") && ke.key === "Enter") {
        ke.preventDefault();
        const inp = /** @type {HTMLInputElement} */ (t);
        if (!inp.disabled) {
          const text = inp.value;
          inp.value = "";
          dispatch({ type: "traceSendInput", text });
        }
        return;
      }
      if (t?.matches("[data-cv-stdin]") && ke.key === "Enter" && (ke.ctrlKey || ke.metaKey)) {
        ke.preventDefault();
        stopPlaying();
        dispatch({ type: "traceWithStdin", stdin: /** @type {HTMLTextAreaElement} */ (t).value });
        return;
      }
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) {
        if (ke.key === "Escape" && expanded) {
          ke.preventDefault();
          setExpanded(false);
        }
        return;
      }
      if (ke.key === "Escape" && expanded) {
        ke.preventDefault();
        ke.stopPropagation();
        setExpanded(false);
        return;
      }
      if (ke.key === " ") {
        ke.preventDefault();
        ke.stopPropagation();
        if (playing) stopPlaying();
        else startPlaying();
        return;
      }
      if (ke.key === "ArrowDown") {
        ke.preventDefault();
        ke.stopPropagation();
        stopPlaying();
        dispatch({ type: "traceStepOver" });
        return;
      }
      if (ke.key === "ArrowUp") {
        ke.preventDefault();
        ke.stopPropagation();
        stopPlaying();
        dispatch({ type: "traceStepOut" });
        return;
      }
      if (ke.key === "Home") {
        ke.preventDefault();
        ke.stopPropagation();
        stopPlaying();
        dispatch({ type: "traceSeek", step: 0 });
        return;
      }
      if (ke.key === "End" && lastEvent) {
        ke.preventDefault();
        ke.stopPropagation();
        stopPlaying();
        dispatch({ type: "traceSeek", step: Math.max(0, lastEvent.steps - 1) });
        return;
      }
      const by = { ArrowLeft: -1, ArrowRight: 1, "[": -1, "]": 1 }[ke.key];
      if (by !== undefined) {
        ke.preventDefault();
        ke.stopPropagation();
        stopPlaying();
        dispatch({ type: "traceStep", by: ke.shiftKey ? by * 10 : by });
      }
    }, true);

    root.getElementById("cv-canvas")?.addEventListener("scroll", drawPointerEdges);
    new ResizeObserver(drawPointerEdges).observe(p);
  }

  applyPaneLayout();

  return {
    render,
    redrawEdges: drawPointerEdges,
    onShow() {
      if (!examplesLoaded) {
        examplesLoaded = true;
        dispatch({ type: "traceListExamples" });
      }
      applyPaneLayout();
    },
    isExpanded: () => expanded,
    setExpanded,
  };
}
