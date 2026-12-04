/* ---- Graph --------------------------------------------------------------- */
/* A small, honest slice of a dependency graph: primary scenes on the left,
   the modules and source wrappers they nest on the right. */

export const GRAPH_NODES = [
  { id: "main", label: "Main Cam", role: "primary", x: 12, y: 20 },
  { id: "code", label: "Code + Cam", role: "primary", x: 12, y: 92 },
  { id: "game", label: "Game Capture", role: "primary", x: 12, y: 164 },
  { id: "lower", label: "overlay-lower3", role: "module", x: 232, y: 8 },
  { id: "camraw", label: "cam-raw", role: "raw", x: 232, y: 68 },
  { id: "alerts", label: "alerts-stack", role: "module", x: 232, y: 128 },
  { id: "dbg", label: "test-scene-2", role: "debug", x: 232, y: 184 },
];

export const GRAPH_EDGES = [
  ["main", "lower", "ok"],
  ["main", "camraw", "ok"],
  ["code", "camraw", "ok"],
  ["code", "alerts", "ok"],
  ["game", "alerts", "ok"],
  ["game", "dbg", "warn"],
];

export function initGraph() {
  const nodes = document.getElementById("graph-nodes");
  const edges = document.getElementById("graph-edges");
  if (!nodes) return;

  const NS = "http://www.w3.org/2000/svg";
  const byId = Object.fromEntries(GRAPH_NODES.map((n) => [n.id, n]));
  const W = 150;
  const H = 28;

  for (const [from, to, status] of GRAPH_EDGES) {
    const a = byId[from];
    const b = byId[to];
    const x1 = a.x + W;
    const y1 = a.y + H / 2;
    const x2 = b.x;
    const y2 = b.y + H / 2;
    const mid = (x1 + x2) / 2;

    const path = document.createElementNS(NS, "path");
    path.setAttribute("d", `M ${x1} ${y1} C ${mid} ${y1}, ${mid} ${y2}, ${x2} ${y2}`);
    path.dataset.status = status;
    edges.append(path);
  }

  for (const node of GRAPH_NODES) {
    const g = document.createElementNS(NS, "g");
    const rect = document.createElementNS(NS, "rect");
    rect.setAttribute("x", node.x);
    rect.setAttribute("y", node.y);
    rect.setAttribute("width", W);
    rect.setAttribute("height", H);
    rect.setAttribute("rx", "6");
    rect.dataset.role = node.role;

    const text = document.createElementNS(NS, "text");
    text.setAttribute("x", node.x + 10);
    text.setAttribute("y", node.y + 18);
    text.textContent = node.label;

    g.append(rect, text);
    nodes.append(g);
  }
}
