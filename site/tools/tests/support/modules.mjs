import { registerHooks } from 'node:module'

// Several site modules read browser globals when they load (activity.js keeps
// the reduced-motion query) or hold state across calls (accent.js remembers
// its theme listener). A cached copy would keep the fakes of whichever test
// imported it first, so each test loads its own copy of the whole module graph.

const SITE = new URL('../../../', import.meta.url).href
let generation = 0

const isSiteModule = url => url.startsWith(`${SITE}scripts/`) || url.startsWith(`${SITE}vendor/`)

/**
 * Returns `load(path)`, which imports `site/scripts/<path>` with every site
 * script and vendor bundle it reaches loaded afresh for this test. `vendor`
 * maps a bundle file name (`pixi.min.js`) to module source that replaces it.
 */
export function freshScripts(t, { vendor = {} } = {}) {
  const id = ++generation
  const hooks = registerHooks({
    resolve(specifier, context, next) {
      const resolved = next(specifier, context)
      if (!isSiteModule(resolved.url)) return resolved
      return { ...resolved, url: `${resolved.url.split('?')[0]}?fresh=${id}` }
    },
    load(url, context, next) {
      const path = url.split('?')[0]
      const stub = path.startsWith(`${SITE}vendor/`) && vendor[path.slice(`${SITE}vendor/`.length)]
      if (stub) return { format: 'module', shortCircuit: true, source: stub }
      return next(url, context)
    },
  })
  t.after(() => hooks.deregister())
  return path => import(new URL(`scripts/${path}`, SITE).href)
}
