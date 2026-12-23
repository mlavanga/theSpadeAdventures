// All browser checks of spike S1 in one command (REPORT.md has the results):
//   node spikes/s1-web/verify.mjs [--out <folder>] [--only <text>] [--list]
// Needs the bundles: cargo xtask build-web -p spike-s1-web --backend both --out dist/spikes/s1-web
// Copies the page next to them, opens it in the installed browsers, writes verify.json and screenshots, and exits with 0 only
// if every rule of every case holds.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { conditions, LOOK_AFTER_CONTINUE, openPage, ROOT, SITE, WEBGPU_SWITCHES } from './tools/open.mjs'
import { decodePng, looksDrawn } from './tools/png.mjs'
import { judge } from './tools/rules.mjs'
import { serveSite } from './tools/site.mjs'

const { values: options } = parseArgs({
  options: {
    out: { type: 'string', default: join(ROOT, 'artifacts/M0/s1-web') }, only: { type: 'string', default: '' },
    list: { type: 'boolean', default: false },
  },
})

const SCREEN = [1920, 1080]
/** An address of the network, answered by this machine: no browser calls it secure, and nobody outside can reach it. */
const OUTSIDE = 'spade.test'
const NETWORK = `--host-resolver-rules=MAP ${OUTSIDE} 127.0.0.1`
/** Chrome without the graphics card draws WebGL with the processor, but only because Playwright allows it: a stock Chrome 155 has
 * no WebGL then. The second pair of switches is what its players see. */
const SOFTWARE = ['--disable-gpu']
const NO_WEBGL = ['--disable-gpu', '--disable-software-rasterizer']
const MESSAGE = name => `window.__thespade?.state().boot.choice && document.getElementById('message-${name}').checkVisibility()`

/** Each case: how to open the page and what has to come out. `path` is relative to the site. */
const CASES = {
  // The three browsers as they are installed.
  'chrome': { expected: { bundle: 'gl', reason: 'no-adapter' } },
  'chrome-fullscreen': { fullscreen: true, expected: { bundle: 'gl', reason: 'no-adapter', pixels: SCREEN } },
  'brave': { browser: 'brave', expected: { bundle: 'gl', reason: 'no-adapter' } },
  'brave-fullscreen': { browser: 'brave', fullscreen: true, expected: { bundle: 'gl', reason: 'no-adapter', pixels: SCREEN } },
  'firefox': { browser: 'firefox', expected: { bundle: 'gl', reason: 'no-webgpu' } },
  'firefox-fullscreen': { browser: 'firefox', fullscreen: true, expected: { bundle: 'gl', reason: 'no-webgpu', pixels: SCREEN } },

  // The address decides.
  'chrome-asks-gl': {
    path: '/?backend=gl', switches: WEBGPU_SWITCHES, note: 'a real adapter is there, and still gl is used',
    expected: { bundle: 'gl', reason: 'requested' },
  },
  'chrome-asks-gpu-without-adapter': { path: '/?backend=gpu', expected: { bundle: 'gl', reason: 'no-adapter' } },

  // Messages.
  'chrome-http-from-network': {
    host: OUTSIDE, switches: [NETWORK],
    expected: { bundle: 'gl', reason: 'insecure-origin', messages: ['https'] },
  },
  'chrome-software-renderer': {
    switches: SOFTWARE, wait: MESSAGE('software'),
    expected: { bundle: 'gl', reason: 'no-adapter', messages: ['software'], outcome: 'waits' },
  },
  'chrome-software-renderer-from-network': {
    host: OUTSIDE, switches: [NETWORK, ...SOFTWARE], wait: MESSAGE('software'), note: 'two messages at once',
    expected: { bundle: 'gl', reason: 'insecure-origin', messages: ['software', 'https'], outcome: 'waits' },
  },
  'chrome-software-renderer-play-anyway': {
    switches: SOFTWARE, wait: MESSAGE('software'), evaluate: LOOK_AFTER_CONTINUE,
    expected: { bundle: 'gl', reason: 'no-adapter', messages: ['software'] },
  },
  'chrome-no-webgl2': {
    switches: NO_WEBGL, wait: MESSAGE('webgl'), expected: { bundle: null, reason: 'no-webgl2', messages: ['webgl'] },
  },
  'chrome-gl-throws': {
    path: '/simulated/gl-throws/', wait: MESSAGE('failure'),
    expected: { bundle: 'gl', reason: 'no-adapter', messages: ['failure'], outcome: 'fails' },
  },

  // The gpu bundle on a real adapter, chosen by boot.js itself.
  'chrome-webgpu': { switches: WEBGPU_SWITCHES, expected: { bundle: 'gpu', reason: 'real-adapter' } },

  'chrome-webgpu-by-software-only': {
    switches: ['--enable-unsafe-webgpu'], note: 'the only adapter is SwiftShader, which is slower than WebGL2 on the GPU',
    expected: { bundle: 'gl', reason: 'software-adapter' },
  },

  // A gpu bundle that does not come up ends on gl by itself.
  'chrome-gpu-file-missing': { path: '/simulated/gpu-missing/', expected: { bundle: 'gl', reason: 'gpu-failed' } },
  'chrome-gpu-throws': { path: '/simulated/gpu-throws/', expected: { bundle: 'gl', reason: 'gpu-failed' } },
  'chrome-gpu-never-ready': { path: '/simulated/gpu-silent/', expected: { bundle: 'gl', reason: 'gpu-failed' } },
  'chrome-gpu-adapter-vanishes': {
    path: '/simulated/gpu-vanishes/', note: 'the real gpu bundle finds no adapter and panics, so page errors belong to this case',
    expected: { bundle: 'gl', reason: 'gpu-failed', pageErrors: true },
  },
}

if (options.list) {
  console.log(Object.keys(CASES).join('\n'))
  process.exit(0)
}
const missing = ['gl', 'gpu'].filter(bundle => !existsSync(join(SITE, bundle, 'spike-s1-web_bg.wasm')))
if (missing.length) {
  console.error(`no ${missing.join(' and ')} bundle; run: cargo xtask build-web -p spike-s1-web --backend both --out dist/spikes/s1-web`)
  process.exit(2)
}
const page = join(import.meta.dirname, 'web')
for (const file of readdirSync(page)) copyFileSync(join(page, file), join(SITE, file))

const out = resolve(options.out)
const shots = join(out, 'verify')
mkdirSync(shots, { recursive: true })
const site = await serveSite(SITE)
const report = { ok: true, partial: Boolean(options.only), conditions: conditions(), cases: {} }
for (const [name, { path = '/', host, expected, note, ...how }] of Object.entries(CASES)) {
  if (!name.includes(options.only)) continue
  const origin = host ? `http://${host}:${site.port}` : site.origin
  const shot = join(shots, `${name}.png`)
  const run = await openPage({ ...how, url: origin + path, shot })
  const rules = judge(run, expected)
  if (expected.bundle !== null && !expected.outcome) {
    const drawn = existsSync(shot) && looksDrawn(decodePng(readFileSync(shot)))
    rules.push({ rule: 'screenshot shows the scene', ok: drawn, found: `verify/${name}.png` })
  }
  const ok = rules.every(rule => rule.ok)
  const acceptEncoding = Object.entries(site.encodings).find(([file]) => file.endsWith('.wasm'))?.[1]
  for (const file of Object.keys(site.encodings)) delete site.encodings[file]
  report.ok &&= ok
  const { state = {}, messages, messagesAfterwards, url } = run.value ?? {}
  report.cases[name] = {
    ok, browser: run.browser, address: path, note, switches: how.switches, rules, url, acceptEncoding,
    probe: state.boot?.probe, choice: state.boot?.choice, request: state.boot?.request, timeline: state.boot?.timeline,
    messages, messagesAfterwards, state, page: run.page, failure: run.failure, errors: run.errors, console: run.console,
  }
  const faults = rules.filter(rule => !rule.ok).map(rule => `\n     ${rule.rule}: ${JSON.stringify(rule.found)}`)
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${run.browser ?? 'no browser'}, ${state.boot?.choice?.bundle ?? 'nothing'} (${state.boot?.choice?.reason}), ${state.frames ?? 0} frames${faults.join('')}`)
}
site.close()
writeFileSync(join(out, 'verify.json'), `${JSON.stringify(report, null, 2)}\n`)
console.log(`${report.ok ? 'all rules hold' : 'some rules are broken'}; details in ${join(out, 'verify.json')}`)
process.exit(report.ok && Object.keys(report.cases).length ? 0 : 1)
