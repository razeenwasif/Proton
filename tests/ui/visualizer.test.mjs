import test from "node:test";
import assert from "node:assert/strict";

import {
  renderValueHtml,
  slotHtml,
  frameHtml,
  blockHtml,
  renderStructureHtml,
  renderCallsHtml,
  renderLayoutHtml,
  renderSparkSvg,
  renderLeaksHtml,
  renderDiagnosticsHtml,
} from "../../ui/visualizer.js";

test("renderValueHtml handles primitives, pointers, structs with padding, and arrays", () => {
  const ptrSlot = {
    id: "main@0:p",
    name: "p",
    typeName: "Node *",
    kind: "ptr",
    repr: "0x2000",
    addr: "0x1000",
    size: 8,
    pointsTo: "0x2000",
    strPreview: null,
    summary: null,
    smart: "unique_ptr",
    dynamicType: "Derived",
    isRef: false,
    isFunc: false,
    isArg: false,
    isBase: false,
    changed: true,
    overrunNote: "points 4 byte(s) past end",
    declLine: null,
    paddingAfter: null,
    tailPadding: null,
    truncated: false,
    totalCount: null,
    children: [],
  };
  const html = renderValueHtml(ptrSlot);
  assert.match(html, /cv-v-ptr/);
  assert.match(html, /overrun/);
  assert.match(html, /changed/);
  assert.match(html, /unique_ptr/);
  assert.match(html, /Derived/);
  assert.match(html, /data-track-addr="0x1000"/);

  const structSlot = {
    id: "main@0:s",
    name: "s",
    typeName: "Pair",
    kind: "struct",
    repr: "",
    addr: "0x3000",
    size: 8,
    pointsTo: null,
    strPreview: null,
    summary: "Pair(a, b)",
    smart: null,
    dynamicType: null,
    isRef: false,
    isFunc: false,
    isArg: false,
    isBase: false,
    changed: false,
    overrunNote: null,
    declLine: null,
    paddingAfter: null,
    tailPadding: 3,
    truncated: false,
    totalCount: null,
    children: [
      {
        id: "main@0:s.c",
        name: "c",
        typeName: "char",
        kind: "prim",
        repr: "'x'",
        addr: "0x3000",
        size: 1,
        pointsTo: null,
        strPreview: null,
        summary: null,
        smart: null,
        dynamicType: null,
        isRef: false,
        isFunc: false,
        isArg: false,
        isBase: false,
        changed: false,
        overrunNote: null,
        declLine: null,
        paddingAfter: 3,
        tailPadding: null,
        truncated: false,
        totalCount: null,
        children: [],
      },
    ],
  };
  const sh = slotHtml(structSlot);
  assert.match(sh, /Pair\(a, b\)/);
  assert.match(sh, /3 bytes padding/);
});

test("frameHtml & blockHtml render params, locals, freed & fresh flags", () => {
  const fHtml = frameHtml(
    {
      id: "helper@1",
      func: "helper",
      line: 4,
      depth: 1,
      slots: [
        {
          id: "helper@1:n",
          name: "n",
          typeName: "int",
          kind: "prim",
          repr: "5",
          addr: "0x10",
          size: 4,
          pointsTo: null,
          strPreview: null,
          summary: null,
          smart: null,
          dynamicType: null,
          isRef: false,
          isFunc: false,
          isArg: true,
          isBase: false,
          changed: false,
          overrunNote: null,
          declLine: null,
          paddingAfter: null,
          tailPadding: null,
          truncated: false,
          totalCount: null,
          children: [],
        },
      ],
    },
    true,
  );
  assert.match(fHtml, /frame top/);
  assert.match(fHtml, /parameters/);
  assert.match(fHtml, /L4/);

  const bHtml = blockHtml({
    id: "heap:0xdead",
    addr: "0xdead",
    size: 16,
    line: 9,
    typeName: "Node",
    kind: "malloc",
    offset: 0,
    freed: true,
    fresh: true,
    changed: false,
    slots: [],
  });
  assert.match(bHtml, /block freed fresh/);
  assert.match(bHtml, /freed/);
  assert.match(bHtml, /16B · malloc @ L9/);
});

test("renderStructureHtml draws array bars and linked node SVG", () => {
  const html = renderStructureHtml({
    kind: "list",
    nodes: [
      { addr: "0x1", label: "10", sub: "Node 0x1", x: 0, y: 0, changed: true, roots: ["head"] },
      { addr: "0x2", label: "20", sub: "Node 0x2", x: 130, y: 0, changed: false, roots: [] },
    ],
    edges: [{ fromAddr: "0x1", toAddr: "0x2", label: "next" }],
    arrays: [{ name: "arr", values: [3, 1, 2], changed: [false, true, false], addrs: [null, null, null] }],
  });
  assert.match(html, /cv-bars-svg/);
  assert.match(html, /cv-sbar hot/);
  assert.match(html, /list/);
  assert.match(html, /head/);
  assert.match(html, /cv-shape-edge/);
});

test("renderCallsHtml, renderLayoutHtml, sparkline, leaks & diagnostics", () => {
  const callsHtml = renderCallsHtml([
    { id: 0, func: "main", depth: 1, entry: 0, exit: 5, args: [], ret: "0", active: true, current: false },
    { id: 1, func: "fib", depth: 2, entry: 1, exit: 4, args: ["3"], ret: "2", active: true, current: true },
  ]);
  assert.match(callsHtml, /cv-call active current/);
  assert.match(callsHtml, /data-cv-jump-step="1"/);
  assert.match(callsHtml, /→ 2/);

  const layHtml = renderLayoutHtml({
    supported: true,
    note: null,
    stack: [{ addr: "0x7ff0", size: 4, name: "main.x", typeName: "int", gapAfter: 4, gapFar: false }],
    heap: [{ addr: "0x500", size: 16, name: "Node", typeName: "malloc@L5", gapAfter: null, gapFar: false }],
  });
  assert.match(layHtml, /4 bytes unused/);
  assert.match(layHtml, /main\.x/);

  const spark = renderSparkSvg(
    {
      addr: "0x1",
      name: "i",
      currentValue: "2",
      changeSteps: [1, 2],
      spark: [
        { step: 0, value: 0 },
        { step: 1, value: 1 },
        { step: 2, value: 2 },
      ],
    },
    2,
    4,
  );
  assert.match(spark, /cv-spark-line/);
  assert.match(spark, /cv-spark-dot/);

  const leaks = renderLeaksHtml([{ addr: "0x50", size: 24, line: 7, kind: "malloc" }], true, 12);
  assert.match(leaks, /Double free detected at line 12/);
  assert.match(leaks, /1 leaked block \(24B still allocated at exit\)/);

  const diags = renderDiagnosticsHtml(
    [{ line: 3, column: 5, message: "undeclared <x>", severity: "error" }],
    [],
    null,
  );
  assert.match(diags, /undeclared &lt;x&gt;/);
});
