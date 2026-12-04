// GLSL for the three.js network: shared presentation and projection chunks,
// then the edge and node programs that buildNetwork() compiles.

export const PRESENT = /* glsl */ `
  uniform float uCeil;
  uniform float uStrength;
  uniform float uInk;
  uniform vec3  uSurface;

  vec3 present(vec3 add) {
    float y = max(dot(add, vec3(0.2126, 0.7152, 0.0722)), 1e-4);
    add *= min(1.0, uCeil / y) * uStrength;

    float density = clamp(dot(add, vec3(0.2126, 0.7152, 0.0722)) / max(uCeil, 1e-4), 0.0, 1.0);
    vec3 outc = max(mix(uSurface + add, mix(uSurface, uSurface * 0.42, density * 0.4), uInk), 0.0);

    // three.js only injects its output encoding into its own materials, so a
    // ShaderMaterial has to encode to sRGB itself.
    return mix(outc * 12.92,
               1.055 * pow(outc, vec3(0.41666)) - 0.055,
               step(vec3(0.0031308), outc));
  }
`;

// The layout sits in the instance buffers unmoved, in CSS pixels; parallax and
// scroll arrive as one uniform per frame. That keeps the per-frame cost at a
// uniform write instead of re-uploading every instance from the CPU.
export const PROJECT = /* glsl */ `
  uniform vec2 uShift;     // mesh.js parallaxShift(): px moved at parallax rate 1
  uniform vec2 uViewport;  // CSS px

  float aspect() {
    return uViewport.x / uViewport.y;
  }

  // Pixels to clip space, as mesh.js nodeAt() would place the point.
  vec2 project(vec2 px, float rate) {
    vec2 moved = px + uShift * rate;
    return vec2(moved.x / uViewport.x * 2.0 - 1.0, 1.0 - moved.y / uViewport.y * 2.0);
  }

  float pxToClipY(float px) {
    return px * 2.0 / uViewport.y;
  }
`;

export const EDGE_VERT = /* glsl */ `
  attribute vec4 aSeg;    // CSS px x0, y0, x1, y1
  attribute vec2 aMeta;   // parallax rate, dim
  varying vec2 vUv;
  varying float vDim;
  uniform float uEdgePx;

  void main() {
    vUv = uv;
    vDim = aMeta.y;

    vec2 a = project(aSeg.xy, aMeta.x);
    vec2 b = project(aSeg.zw, aMeta.x);
    // Normalise in pixel proportions, then convert back, so a diagonal edge is
    // the same visual weight as a horizontal one.
    vec2 d = vec2((b.x - a.x) * aspect(), b.y - a.y);
    float len = max(length(d), 1e-6);
    vec2 n = vec2(-d.y, d.x) / len;

    vec2 p = mix(a, b, uv.x) + vec2(n.x / aspect(), n.y) * (uv.y - 0.5) * pxToClipY(uEdgePx);
    gl_Position = vec4(p, 0.0, 1.0);
  }
`;

export const EDGE_FRAG = /* glsl */ `
  precision highp float;
  varying vec2 vUv;
  varying float vDim;
  uniform vec3 uLine;

  void main() {
    // Soft across the width so a 1.5px line has an edge rather than a stair.
    float cov = 1.0 - smoothstep(0.2, 0.5, abs(vUv.y - 0.5));
    gl_FragColor = vec4(present(uLine * vDim) * cov, cov);
  }
`;

export const NODE_VERT = /* glsl */ `
  attribute vec4 aNode;   // CSS px x, y, half-size; parallax rate
  attribute vec2 aMeta;   // dim, hub
  varying vec2 vUv;
  varying float vDim;
  varying float vHub;

  void main() {
    vUv = uv;
    vDim = aMeta.x;
    vHub = aMeta.y;
    vec2 p = project(aNode.xy, aNode.w) + vec2(position.x / aspect(), position.y) * pxToClipY(aNode.z) * 2.0;
    gl_Position = vec4(p, 0.0, 1.0);
  }
`;

export const NODE_FRAG = /* glsl */ `
  precision highp float;
  varying vec2 vUv;
  varying float vDim;
  varying float vHub;
  uniform vec3 uLine;
  uniform vec3 uNode;

  void main() {
    float r = length(vUv - 0.5) * 2.0;
    float cov = 1.0 - smoothstep(0.55, 1.0, r);
    if (cov < 0.004) discard;

    // Junctions read brighter than the lattice points they sit among.
    vec3 tint = mix(uNode, uLine, 0.3);
    gl_FragColor = vec4(present(tint * vDim * (1.0 + vHub * 1.4)) * cov, cov);
  }
`;
