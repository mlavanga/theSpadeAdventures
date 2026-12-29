// The rules of web/boot.js: `node --test bins/thespade-server/page-tests/*.mjs`
import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import {
  chooseBundle, clearUp, download, fallbackAddress, fullLength, isSoftwareRenderer, limitVisibleTime, makeRoom, probeWebAssembly, probeWebGl2, probeWebGpu,
  readRequest, readState, wakeSound,
} from '../../../web/boot.js'

const INTEL = 'ANGLE (Intel, Mesa Intel(R) UHD Graphics (CML GT2), OpenGL ES 3.2)'
const GL = { renderer: INTEL, software: false }
const SOFTWARE_GL = { renderer: 'ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero)), SwiftShader driver)', software: true }
const NO_API = { api: false, adapter: null }
const NO_ADAPTER = { api: true, adapter: null }
const REAL = { api: true, adapter: { vendor: 'intel', architecture: 'gen-9', software: false } }
const FALLBACK = { api: true, adapter: { vendor: 'google', architecture: 'swiftshader', software: true } }

const NOTHING_ASKED = { backend: null, gpuFailure: null }
const ask = backend => ({ backend, gpuFailure: null })

// [situation, what the browser has, what the address asks for, expected choice]
const DECISIONS = [
  ['the base game, which has one bundle', { webgpu: null, webgl2: GL }, NOTHING_ASKED, { bundle: 'gl', reason: 'only-bundle', messages: [] }],
  ['WebGL2 drawn by the processor', { webgpu: null, webgl2: SOFTWARE_GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'only-bundle', messages: ['software'] }],
  ['no WebGL2', { webgpu: null, webgl2: null }, NOTHING_ASKED, { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }],
  ['no SIMD, whatever else there is', { webassembly: false, webgpu: REAL, webgl2: null }, NOTHING_ASKED,
    { bundle: null, reason: 'no-simd', messages: ['old'] }],

  // From here on with a second bundle for WebGPU
  ['no WebGPU API', { webgpu: NO_API, webgl2: GL }, NOTHING_ASKED, { bundle: 'gl', reason: 'no-webgpu', messages: [] }],
  ['WebGPU API without an adapter', { webgpu: NO_ADAPTER, webgl2: GL }, NOTHING_ASKED, { bundle: 'gl', reason: 'no-adapter', messages: [] }],
  ['a real adapter', { webgpu: REAL, webgl2: GL }, NOTHING_ASKED, { bundle: 'gpu', reason: 'real-adapter', messages: [] }],
  ['a real adapter and no WebGL2', { webgpu: REAL, webgl2: null }, NOTHING_ASKED, { bundle: 'gpu', reason: 'real-adapter', messages: [] }],
  ['only a software adapter', { webgpu: FALLBACK, webgl2: GL }, NOTHING_ASKED, { bundle: 'gl', reason: 'software-adapter', messages: [] }],
  ['?backend=gl although a real adapter exists', { webgpu: REAL, webgl2: GL }, ask('gl'), { bundle: 'gl', reason: 'requested', messages: [] }],
  ['?backend=gpu accepts a software adapter, for tests', { webgpu: FALLBACK, webgl2: GL }, ask('gpu'),
    { bundle: 'gpu', reason: 'requested', messages: ['software'] }],
  ['?backend=gpu without an adapter', { webgpu: NO_ADAPTER, webgl2: GL }, ask('gpu'), { bundle: 'gl', reason: 'no-adapter', messages: [] }],
  ['a failed gpu bundle is never tried twice', { webgpu: REAL, webgl2: GL }, { backend: 'gpu', gpuFailure: 'timeout' },
    { bundle: 'gl', reason: 'gpu-failed', messages: [] }],
]

for (const [situation, probe, request, expected] of DECISIONS) {
  test(`choice: ${situation}`, () => assert.deepEqual(chooseBundle({ webassembly: true, ...probe }, request), expected))
}

test('this browser engine knows SIMD, one without it is told apart', () => {
  assert.equal(probeWebAssembly(WebAssembly), true)
  assert.equal(probeWebAssembly({ validate: () => false }), false)
  assert.equal(probeWebAssembly(undefined), false)
})

test('the reload address keeps everything else, says why, and cannot loop', () => {
  const address = fallbackAddress('http://localhost:8080/gioco/?backend=gpu&scene=flat#qui', 'not ready after 30 s')
  const { pathname, search, hash, searchParams } = new URL(address)
  assert.deepEqual([pathname, hash, searchParams.get('scene')], ['/gioco/', '#qui', 'flat'])
  assert.deepEqual(readRequest(search), { backend: 'gl', gpuFailure: 'not ready after 30 s' })
  assert.deepEqual(readRequest('?backend=vulkan'), { backend: null, gpuFailure: null })
  assert.ok(new URL(fallbackAddress('http://localhost/', 'x'.repeat(5000))).searchParams.get('gpu-failed').length <= 200)
  assert.notEqual(readRequest(new URL(fallbackAddress('http://localhost/', '')).search).gpuFailure, null)
})

test('software renderers are recognised by name', () => {
  for (const name of [
    SOFTWARE_GL.renderer, 'ANGLE (Mesa, llvmpipe (LLVM 21.1.8, 256 bits), OpenGL 4.5)', 'softpipe', 'Software Rasterizer',
    'Apple Software Renderer', 'ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0, D3D11)',
  ]) assert.equal(isSoftwareRenderer(name), true, name)
  for (const name of [
    INTEL, 'Intel(R) HD Graphics, or similar', 'ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0, D3D11)',
    'ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)', 'Apple GPU', '',
  ]) assert.equal(isSoftwareRenderer(name), false, name)
})

test('the state can be asked for at any time, also before the program is loaded and after a trap', () => {
  assert.deepEqual(readState({ state: () => '{"frames":3}' }), { frames: 3 })
  assert.deepEqual(readState({ state: () => { throw new TypeError('wasm is undefined') } }), { stateError: 'TypeError: wasm is undefined' })
  assert.deepEqual(readState({}), {}, 'a build without test hooks has no state')
})

/** Runs `body` with clocks that only move when it says so. */
const withClock = (apis, body) => async () => {
  mock.timers.enable({ apis })
  try {
    await body(milliseconds => mock.timers.tick(milliseconds))
  } finally {
    mock.timers.reset()
  }
}

test('the start limit counts only the time in which the page is visible', withClock(['setInterval'], tick => {
  let visible = false
  let expired = 0
  limitVisibleTime({ limitMs: 1000, isVisible: () => visible, expired: () => (expired += 1) })
  tick(10_000)
  assert.equal(expired, 0, 'a hidden tab draws no pictures, so it cannot be late')
  visible = true
  tick(750)
  assert.equal(expired, 0)
  tick(500)
  assert.equal(expired, 1)
  tick(10_000)
  assert.equal(expired, 1, 'it expires once')
}))

test('the start limit can be called off', withClock(['setInterval'], tick => {
  const stop = limitVisibleTime({ limitMs: 1000, isVisible: () => true, expired: () => assert.fail('called off') })
  tick(500)
  stop()
  tick(10_000)
}))

test('the length of a download is only believed if it is that of the unpacked file', () => {
  const length = headers => fullLength(new Headers(headers))
  assert.equal(length({ 'content-length': '1000' }), 1000)
  assert.equal(length({ 'content-length': '300', 'content-encoding': 'gzip' }), null)
  assert.equal(length({ 'content-length': '300', 'content-encoding': 'gzip', 'x-full-length': '1000' }), 1000)
  assert.equal(length({}), null)
})

/** A server that sends these pieces and then goes on or falls silent. */
const sender = (pieces, { ends = true, headers = {} } = {}) => async (_, { signal }) =>
  new Response(new ReadableStream({
    start(controller) {
      for (const size of pieces) controller.enqueue(new Uint8Array(size))
      if (ends) controller.close()
      signal.addEventListener('abort', () => { if (!ends) controller.error(signal.reason) })
    },
  }), { headers })

test('a download tells its share and leaves the answer to the browser', async () => {
  const shares = []
  const fetch = sender([25, 50, 25], { headers: { 'content-length': '100' } })
  const { response, finished } = await download(fetch, 'game.wasm', 1000, share => shares.push(share))
  assert.equal((await response.arrayBuffer()).byteLength, 100)
  await finished
  assert.deepEqual(shares, [0.25, 0.75, 1])
  const unknown = await download(sender([10]), 'game.wasm', 1000, share => shares.push(share))
  await unknown.finished
  assert.equal(shares.at(-1), null)
})

test('a download that falls silent fails, and so does a missing file', withClock(['setTimeout'], async tick => {
  const { response, finished } = await download(sender([10], { ends: false }), 'game.wasm', 1000, () => {})
  const body = assert.rejects(response.arrayBuffer(), /nothing arrives any more: game\.wasm/)
  const count = assert.rejects(finished, /nothing arrives any more/)
  await new Promise(resolve => setImmediate(resolve))
  tick(1001)
  await Promise.all([body, count])
  const missing = async () => new Response('', { status: 404 })
  await assert.rejects(download(missing, 'game.wasm', 1000, () => {}), /404 game\.wasm/)
}))

test('the WebGPU probe tells a real adapter from a software one and survives every failure', async () => {
  const probe = answer => probeWebGpu({ requestAdapter: answer }, 20)
  assert.deepEqual(await probeWebGpu(undefined, 20), { api: false, adapter: null })
  assert.deepEqual(await probe(async () => null), { api: true, adapter: null })
  const real = { info: { vendor: 'intel', architecture: 'gen-9', device: '', description: '', isFallbackAdapter: false } }
  assert.equal((await probe(async () => real)).adapter.software, false)
  assert.equal((await probe(async () => ({ info: { vendor: 'google', isFallbackAdapter: true } }))).adapter.software, true)
  assert.equal((await probe(async () => ({ isFallbackAdapter: true, info: {} }))).adapter.software, true)
  assert.match((await probe(async () => { throw new Error('device removed') })).error, /device removed/)
  assert.match((await probe(() => new Promise(() => {}))).error, /20 ms/)
})

/** A document whose canvases offer WebGL2 with this renderer; `slow` refuses contexts that must be fast. */
function documentWith({ renderer, slow = false, released = [] }) {
  const context = {
    RENDERER: 0x1f01,
    getParameter: name => (name === 0x9246 ? renderer : 'WebKit WebGL'),
    getExtension: name => {
      if (name === 'WEBGL_debug_renderer_info') return { UNMASKED_RENDERER_WEBGL: 0x9246 }
      return name === 'WEBGL_lose_context' ? { loseContext: () => released.push(renderer) } : null
    },
  }
  const getContext = (kind, options) =>
    kind === 'webgl2' && renderer && !(slow && options?.failIfMajorPerformanceCaveat) ? context : null
  return { createElement: () => ({ getContext }) }
}

test('the WebGL2 probe reports the renderer, believes the browser and gives its context back', () => {
  const released = []
  assert.deepEqual(probeWebGl2(documentWith({ renderer: INTEL, released })), GL)
  assert.equal(released.length, 1)
  assert.equal(probeWebGl2(documentWith({ renderer: null })), null)
  assert.deepEqual(probeWebGl2(documentWith({ renderer: SOFTWARE_GL.renderer })), SOFTWARE_GL)
  assert.deepEqual(probeWebGl2(documentWith({ renderer: 'Generic Renderer', slow: true })), { renderer: 'Generic Renderer', software: true })
})

test('clearing up asks for more than any browser gives, and goes on whatever the answer is', () => {
  const asked = []
  const refusing = class { constructor(size) { asked.push(size); throw new RangeError('Array buffer allocation failed') } }
  const giving = class { constructor(size) { asked.push(size) } }
  for (const ArrayBuffer of [refusing, giving]) clearUp({ ArrayBuffer })
  assert.equal(asked.length, 2)
  // Firefox ends at 16 GB. From 32 GB on Chrome refuses at once, without having cleared up.
  for (const size of asked) assert.ok(size > 16 * 2 ** 30 && size < 32 * 2 ** 30, `${size}`)
})

test('after a reload the old game gets several chances to go before anything is downloaded, and the first visit waits for nothing', async () => {
  const visit = async type => {
    const asked = []
    const window = {
      ArrayBuffer: class { constructor() { asked.push(waited) } },
      performance: { getEntriesByType: name => (name === 'navigation' && type ? [{ type }] : []) },
      setTimeout: (done, time) => { waited += time; queueMicrotask(done) },
    }
    let waited = 0
    await makeRoom(window)
    return { asked, waited }
  }
  const again = await visit('reload')
  // Measured: the browser lets go of the old game up to half a second later. Whoever waits must not notice it.
  assert.ok(again.asked.length >= 4 && again.asked[0] === 0, `${again.asked}`)
  assert.ok(again.waited >= 500 && again.waited <= 700, `${again.waited} ms`)
  // Safari below 15 knows no such entry
  for (const type of ['navigate', 'back_forward', null]) assert.deepEqual(await visit(type), { asked: [0], waited: 0 }, type)
})

test('sound waits for a key or a click, and Safari gets it back after an interruption', async () => {
  class Context extends EventTarget {
    state = 'suspended'
    resumed = 0
    async resume() { this.resumed += 1 }
    become(state) {
      this.state = state
      this.dispatchEvent(new Event('statechange'))
    }
  }
  const window = Object.assign(new EventTarget(), { AudioContext: Context })
  const press = () => window.dispatchEvent(new Event('keydown'))
  wakeSound(window)
  const sound = new window.AudioContext()
  assert.ok(sound instanceof Context)
  assert.equal(sound.resumed, 0)
  press()
  assert.equal(sound.resumed, 1)
  sound.become('running')
  press()
  assert.equal(sound.resumed, 1)
  sound.become('suspended')
  press()
  assert.equal(sound.resumed, 1, 'the game has silenced itself, for example because the page is hidden')
  sound.become('interrupted')
  press()
  assert.equal(sound.resumed, 2)
  sound.become('closed')
  press()
  assert.equal(sound.resumed, 2)
})
