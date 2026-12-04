# Site scripts

Browser ES modules, served as written; there is no bundler. `main.js` is the
only entry point that `index.html` loads.

## Modules

| Path | Responsibility |
| --- | --- |
| `main.js` | Runs every initialiser in order, then loads `background/index.js` after load and an idle slot. |
| `frame-state.js` | `frameState`: scroll progress and pointer position, recorded per event and sampled once per frame by the background. |
| `activity.js` | One policy for decorative motion: intersection, tab visibility, reduced motion and the visitor's pause. |
| `chrome/` | Page chrome: `reveals`, `toast`, `copy`, `tabs`, `lightbox` and the `motion` pause toggle. |
| `theme/` | `scheme.js` (light/dark toggle), `accent.js` (scene-accent colour roles), `color.js` (OKLCH maths), `tokens.js` (`cssVar`, reads a CSS custom property). |
| `demos/` | App-screen recreations. `fixtures.js` holds the shared scene, channel and accent data. `meter.js` is the segmented meter. `live`, `mixer`, `stats`, `graph` and `deck` are the panels. `graph.js` owns the graph geometry the deck reuses. |
| `background/` | WebGL background. `index.js` (`initBackground`, theme/accent wiring), `capabilities.js` (WebGL probe, tiers, pixel-ratio cap), `driver.js` (frame loop, resize, context loss), `network.js` and `network-shaders.js` (three.js), `traffic.js` (pixi.js). |
| `mesh.js`, `spring.js` | Lattice geometry and spring physics shared by the background layers. |
| `release/` | `model.js` validates a release and owns the marker rules (`releaseMarkers`) that both renderers apply; `html.js` rewrites authored HTML at deploy; `dom.js` updates the live page; `refresh.js` is the optional browser lookup. `model.js` and `html.js` touch no DOM, so the Node tools import them too. |

Dependencies point one way: `main.js` imports the features; `demos/`
imports `theme/`, `chrome/toast.js` and `activity.js`; `chrome/` and
`theme/scheme.js` import `activity.js`; `background/` imports
`frame-state.js`, `activity.js`, `mesh.js`, `spring.js` and `theme/tokens.js`.
Nothing imports `demos/` or `background/` except `main.js`. Those two talk
only through the events below.

## Window events

Modules that do not import each other communicate through `CustomEvent`s
dispatched on `window`. The names are plain strings. A typo does not throw:
the retint or burst just stops happening, so search for both the dispatch and
the listener when you rename one.

| Event | Dispatched by | `detail` | Listened to by |
| --- | --- | --- | --- |
| `scenedeck:theme` | `theme/scheme.js`, on toggle or a system change while no choice is stored | `{ dark: boolean }` | `theme/accent.js` re-derives the selected accent for the new mode. `background/index.js` retints each layer, then emits `appearance:repaint`. |
| `scenedeck:accent` | `theme/accent.js` `applyAccent()` | `{ hex: string, hue: number, chroma: number }` (OKLCH hue in degrees, capped chroma) | `background/index.js` retints the network edges and the lead packet colour, then emits `appearance:repaint`. |
| `scenedeck:take` | `demos/live.js`, on a scene card click | `{ index: number }` (scene position) | `background/driver.js` springs a traffic burst unless the tab is hidden or motion is off, then emits `mesh:burst`. |
| `scenedeck:motion` | `activity.js` `setMotionPaused()` | none | `activity.js`: every `watchActivity` watcher re-checks its policy. Private to that module. |
| `appearance:repaint` | `background/index.js` after a theme or accent change | none | `background/driver.js` repaints each drawable layer once if the tab is visible. Static frames under reduced motion depend on it. |
| `mesh:burst` | `background/driver.js` after a take | none | `background/traffic.js` marks every third packet hot. |

`scenedeck:theme` has two listeners, and their order depends on whether the
visitor picked an accent before the deferred background started. Both orders
converge: the background keeps the selected accent across theme changes, and
`accent.js` answers the theme change with a fresh `scenedeck:accent`, which
repaints again.
