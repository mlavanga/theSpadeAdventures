// Serves the built site on a free port of this machine, and under /simulated/<situation>/ the same site in a browser that
// lacks something. The situations need no special browser and never reach the page that players get.
import { createReadStream, readFileSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize, resolve, sep } from 'node:path'

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json',
}

const FAKE_ADAPTER = `{ info: { vendor: 'simulated', architecture: 'none', device: '', description: '', isFallbackAdapter: false } }`
const HAS_ADAPTER = `Object.defineProperty(navigator, 'gpu', { value: { requestAdapter: async () => (${FAKE_ADAPTER}) } })`

/** Replacements for a bundle, served as stubs/<name> below a situation. */
const STUBS = {
  'throws.js': `export default async () => { throw new Error('stub: refuses to start') }`,
  'silent.js': `export default async () => {}`,
}

/** `script` runs before boot.js, `style` comes after the page's own rules, `settings` change #boot-config. */
export const SITUATIONS = {
  // At 110 % desktop scale Chrome's window loses a pixel now and then, with any page. Pictures are compared pixel by pixel, so
  // the stage gets a size of its own: 1364x638 device pixels here.
  'fixed-stage': { style: '#stage { inset: 0 auto auto 0; width: 1240px; height: 580px }' },
  'gpu-missing': { script: HAS_ADAPTER, settings: { bundles: { gpu: { module: 'stubs/missing.js' } } } },
  'gpu-throws': { script: HAS_ADAPTER, settings: { bundles: { gpu: { module: 'stubs/throws.js' } } } },
  'gpu-silent': { script: HAS_ADAPTER, settings: { gpuStartLimitMs: 1500, bundles: { gpu: { module: 'stubs/silent.js' } } } },
  // The probe finds an adapter, but the engine of the real gpu bundle gets the browser's own answer: none.
  'gpu-vanishes': {
    script: `
      const original = navigator.gpu.requestAdapter
      let asked = 0
      navigator.gpu.requestAdapter = async function (...options) {
        asked += 1
        return asked === 1 ? ${FAKE_ADAPTER} : original.apply(this, options)
      }`,
  },
  'gl-throws': { settings: { bundles: { gl: { module: 'stubs/throws.js' } } } },
}

/** Puts a situation into the page. */
export function simulate(html, { script, style, settings = {} }) {
  const config = /(<script type="application\/json" id="boot-config">)([\s\S]*?)(<\/script>)/
  if (!config.test(html)) throw new Error('index.html has no #boot-config')
  return html
    .replace(config, (_, start, json, end) => start + JSON.stringify(merge(JSON.parse(json), settings)) + end)
    .replace('<script', () => (script ? `<script data-simulated>{${script}\n}</script>\n  <script` : '<script'))
    .replace('</head>', () => (style ? `  <style data-simulated>${style}</style>\n</head>` : '</head>'))
}

function merge(base, changes) {
  const merged = { ...base }
  for (const [key, value] of Object.entries(changes)) {
    merged[key] = typeof value === 'object' ? merge(base[key], value) : value
  }
  return merged
}

/** `encodings` tells for every path which packed forms the last browser that asked for it could unpack. */
export async function serveSite(folder) {
  const root = resolve(folder)
  const encodings = {}
  const server = createServer((request, response) => {
    encodings[request.url] = request.headers['accept-encoding'] ?? ''
    const answer = find(root, request.url)
    response.writeHead(answer ? 200 : 404, { 'cache-control': 'no-store', ...(answer && { 'content-type': TYPES[answer.type] ?? 'application/octet-stream' }) })
    if (answer?.file) createReadStream(answer.file).pipe(response)
    else response.end(answer?.text)
  })
  await new Promise(done => server.listen(0, '127.0.0.1', done))
  const { port } = server.address()
  return { port, origin: `http://localhost:${port}`, encodings, close: () => server.close() }
}

function find(root, url) {
  let path
  try {
    path = normalize(decodeURIComponent(new URL(url, 'http://localhost').pathname))
  } catch {
    return null
  }
  const [, name, rest] = path.match(/^\/simulated\/([^/]+)(\/.*)$/) ?? []
  const situation = name && (Object.hasOwn(SITUATIONS, name) ? SITUATIONS[name] : null)
  if (situation === null) return null
  if (situation) {
    if (rest === '/') return { type: '.html', text: simulate(readFileSync(join(root, 'index.html'), 'utf8'), situation) }
    if (rest.startsWith('/stubs/')) {
      const stub = rest.slice('/stubs/'.length)
      return Object.hasOwn(STUBS, stub) ? { type: '.js', text: STUBS[stub] } : null
    }
    path = rest
  }
  const file = join(root, path.endsWith('/') ? `${path}index.html` : path)
  const inside = file.startsWith(root + sep) && statSync(file, { throwIfNoEntry: false })?.isFile()
  return inside ? { type: extname(file), file } : null
}
