/* ---- Graph --------------------------------------------------------------- */
/* A small, honest slice of a dependency graph: primary scenes on the left,
   the modules and source wrappers they nest on the right. */

const GRAPH_NODES = [
  { id: "main", label: "Main Cam", role: "primary", x: 12, y: 20 },
  { id: "code", label: "Code + Cam", role: "primary", x: 12, y: 92 },
  { id: "game", label: "Game Capture", role: "primary", x: 12, y: 164 },
  { id: "lower", label: "overlay-lower3", role: "module", x: 232, y: 8 },
  { id: "camraw", label: "cam-raw", role: "raw", x: 232, y: 68 },
  { id: "alerts", label: "alerts-stack", role: "module", x: 232, y: 128 },
  { id: "dbg", label: "test-scene-2", role: "debug", x: 232, y: 184 },
];

const GRAPH_EDGES = [
  ["main", "lower", "ok"],
  ["main", "camraw", "ok"],
  ["code", "camraw", "ok"],
  ["code", "alerts", "ok"],
  ["game", "alerts", "ok"],
  ["game", "dbg", "warn"],
];

// Nodes are fixed-size boxes; an edge leaves the right side of one node and
// enters the left side of the next at mid-height. The graph panel and the
// hero deck both draw from these, so the two pictures cannot drift apart.
const NODE_WIDTH = 150;
const NODE_HEIGHT = 28;
const NODE_RADIUS = 6;
const LABEL_INSET = 10;
const LABEL_BASELINE = 18;

const nodeById = Object.fromEntries(GRAPH_NODES.map((n) => [n.id, n]));

function edgeShapes() {
  return GRAPH_EDGES.map(([from, to, status]) => {
    const a = nodeById[from];
    const b = nodeById[to];
    const x1 = a.x + NODE_WIDTH;
    const y1 = a.y + NODE_HEIGHT / 2;
    const x2 = b.x;
    const y2 = b.y + NODE_HEIGHT / 2;
    const mid = (x1 + x2) / 2;
    return { d: `M ${x1} ${y1} C ${mid} ${y1}, ${mid} ${y2}, ${x2} ${y2}`, status };
  });
}

function nodeShape(node) {
  return {
    x: node.x,
    y: node.y,
    width: NODE_WIDTH,
    height: NODE_HEIGHT,
    rx: NODE_RADIUS,
    labelX: node.x + LABEL_INSET,
    labelY: node.y + LABEL_BASELINE,
  };
}

/** SVG markup for the edges, for screens rendered from a template string. */
export function graphEdgesMarkup() {
  return edgeShapes()
    .map(({ d, status }) => `<path d="${d}" data-status="${status}" />`)
    .join("");
}

/** SVG markup for the nodes, for screens rendered from a template string. */
export function graphNodesMarkup() {
  return GRAPH_NODES.map((node) => {
    const { x, y, width, height, rx, labelX, labelY } = nodeShape(node);
    return `<g><rect x="${x}" y="${y}" width="${width}" height="${height}" rx="${rx}" data-role="${node.role}" /><text x="${labelX}" y="${labelY}">${node.label}</text></g>`;
  }).join("");
}

export function initGraph() {
  const nodes = document.getElementById("graph-nodes");
  const edges = document.getElementById("graph-edges");
  if (!nodes) return;

  const NS = "http://www.w3.org/2000/svg";

  for (const { d, status } of edgeShapes()) {
    const path = document.createElementNS(NS, "path");
    path.setAttribute("d", d);
    path.dataset.status = status;
    edges.append(path);
  }

  for (const node of GRAPH_NODES) {
    const shape = nodeShape(node);
    const g = document.createElementNS(NS, "g");
    const rect = document.createElementNS(NS, "rect");
    rect.setAttribute("x", shape.x);
    rect.setAttribute("y", shape.y);
    rect.setAttribute("width", shape.width);
    rect.setAttribute("height", shape.height);
    rect.setAttribute("rx", shape.rx);
    rect.dataset.role = node.role;

    const text = document.createElementNS(NS, "text");
    text.setAttribute("x", shape.labelX);
    text.setAttribute("y", shape.labelY);
    text.textContent = node.label;

    g.append(rect, text);
    nodes.append(g);
  }
}
