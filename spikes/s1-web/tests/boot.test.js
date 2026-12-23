import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import {
  chooseBundle, fallbackAddress, httpsAddress, isSoftwareRenderer, limitVisibleTime, probeWebGl2, probeWebGpu, readRequest, readState,
} from '../web/boot.js'

const INTEL_GL = 'ANGLE (Intel, Mesa Intel(R) UHD Graphics (CML GT2), OpenGL ES 3.2)'
const GL = { renderer: INTEL_GL, software: false }
const SOFTWARE_GL = { renderer: 'ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero)), SwiftShader driver)', software: true }
const NO_API = { api: false, adapter: null }
const NO_ADAPTER = { api: true, adapter: null }
const REAL = { api: true, adapter: { vendor: 'intel', architecture: 'gen-9', software: false } }
const FALLBACK = { api: true, adapter: { vendor: 'google', architecture: 'swiftshader', software: true } }

const NOTHING_ASKED = { backend: null, gpuFailure: null }
const ask = backend => ({ backend, gpuFailure: null })

// [situation, probe, request, expected choice]
const DECISIONS = [
  ['no WebGPU API (Firefox here)', { secure: true, webgpu: NO_API, webgl2: GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'no-webgpu', messages: [] }],
  ['WebGPU API without an adapter (Chrome and Brave here)', { secure: true, webgpu: NO_ADAPTER, webgl2: GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'no-adapter', messages: [] }],
  ['a real adapter', { secure: true, webgpu: REAL, webgl2: GL }, NOTHING_ASKED,
    { bundle: 'gpu', reason: 'real-adapter', messages: [] }],
  ['a real adapter and no WebGL2', { secure: true, webgpu: REAL, webgl2: null }, NOTHING_ASKED,
    { bundle: 'gpu', reason: 'real-adapter', messages: [] }],
  ['only a software adapter', { secure: true, webgpu: FALLBACK, webgl2: GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'software-adapter', messages: [] }],
  ['an http address on the network', { secure: false, webgpu: NO_API, webgl2: GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'insecure-origin', messages: ['https'] }],
  ['WebGL2 drawn by the processor', { secure: true, webgpu: NO_ADAPTER, webgl2: SOFTWARE_GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'no-adapter', messages: ['software'] }],
  ['software WebGL2 on an http address', { secure: false, webgpu: NO_API, webgl2: SOFTWARE_GL }, NOTHING_ASKED,
    { bundle: 'gl', reason: 'insecure-origin', messages: ['software', 'https'] }],
  ['neither WebGL2 nor WebGPU', { secure: true, webgpu: NO_API, webgl2: null }, NOTHING_ASKED,
    { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }],
  ['no WebGL2 on an http address, where https might still help', { secure: false, webgpu: NO_API, webgl2: null }, NOTHING_ASKED,
    { bundle: null, reason: 'no-webgl2', messages: ['webgl', 'https'] }],

  ['?backend=gl although a real adapter exists', { secure: true, webgpu: REAL, webgl2: GL }, ask('gl'),
    { bundle: 'gl', reason: 'requested', messages: [] }],
  ['?backend=gl without WebGL2', { secure: true, webgpu: REAL, webgl2: null }, ask('gl'),
    { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }],
  ['?backend=gpu with a real adapter', { secure: true, webgpu: REAL, webgl2: GL }, ask('gpu'),
    { bundle: 'gpu', reason: 'requested', messages: [] }],
  ['?backend=gpu accepts a software adapter, for tests', { secure: true, webgpu: FALLBACK, webgl2: GL }, ask('gpu'),
    { bundle: 'gpu', reason: 'requested', messages: ['software'] }],
  ['?backend=gpu without an adapter', { secure: true, webgpu: NO_ADAPTER, webgl2: GL }, ask('gpu'),
    { bundle: 'gl', reason: 'no-adapter', messages: [] }],
  ['?backend=gpu on an http address', { secure: false, webgpu: NO_API, webgl2: GL }, ask('gpu'),
    { bundle: 'gl', reason: 'insecure-origin', messages: ['https'] }],

  ['the reload after the gpu bundle failed', { secure: true, webgpu: REAL, webgl2: GL }, { backend: 'gl', gpuFailure: 'timeout' },
    { bundle: 'gl', reason: 'gpu-failed', messages: [] }],
  ['a failed gpu bundle is never tried twice', { secure: true, webgpu: REAL, webgl2: GL }, { backend: 'gpu', gpuFailure: 'timeout' },
    { bundle: 'gl', reason: 'gpu-failed', messages: [] }],
  ['the gpu bundle failed and there is no WebGL2', { secure: true, webgpu: REAL, webgl2: null }, { backend: 'gl', gpuFailure: 'timeout' },
    { bundle: null, reason: 'no-webgl2', messages: ['webgl'] }],
]

for (const [situation, probe, request, expected] of DECISIONS) {
  test(`choice: ${situation}`, () => {
    const input = structuredClone({ probe, request })
    assert.deepEqual(chooseBundle(probe, request), expected)
    assert.deepEqual(chooseBundle(probe, request), expected, 'the same question has the same answer')
    assert.deepEqual({ probe, request }, input, 'the input is left alone')
  })
}

test('the address chooses the bundle only with a known value', () => {
  assert.deepEqual(readRequest('?backend=gl'), { backend: 'gl', gpuFailure: null })
  assert.deepEqual(readRequest('?scene=flat&backend=gpu'), { backend: 'gpu', gpuFailure: null })
  assert.deepEqual(readRequest('?backend=vulkan'), { backend: null, gpuFailure: null })
  assert.deepEqual(readRequest(''), { backend: null, gpuFailure: null })
})

test('the reload address keeps everything else, says why, and cannot loop', () => {
  const address = fallbackAddress('http://localhost:8080/gioco/?backend=gpu&scene=flat#qui', 'not ready after 30 s')
  const { pathname, search, hash, searchParams } = new URL(address)
  assert.equal(pathname, '/gioco/')
  assert.equal(hash, '#qui')
  assert.equal(searchParams.get('scene'), 'flat')
  assert.deepEqual(readRequest(search), { backend: 'gl', gpuFailure: 'not ready after 30 s' })
  const choice = chooseBundle({ secure: true, webgpu: REAL, webgl2: GL }, readRequest(search))
  assert.deepEqual(choice, { bundle: 'gl', reason: 'gpu-failed', messages: [] })
})

test('a long failure text is cut before it goes into the address', () => {
  const { searchParams } = new URL(fallbackAddress('http://localhost/', 'x'.repeat(5000)))
  assert.ok(searchParams.get('gpu-failed').length <= 200)
})

test('an empty failure text still marks the reload', () => {
  assert.notEqual(readRequest(new URL(fallbackAddress('http://localhost/', '')).search).gpuFailure, null)
})

test('the https address keeps host, path and parameters', () => {
  assert.equal(httpsAddress('http://spade.test:8080/?seed=7', 8443), 'https://spade.test:8443/?seed=7')
  assert.equal(httpsAddress('http://192.168.1.20:8080/', 8443), 'https://192.168.1.20:8443/')
  assert.equal(httpsAddress('http://[fd00::1]:8080/', 8443), 'https://[fd00::1]:8443/')
  assert.equal(httpsAddress('http://spade.test:8080/', 443), 'https://spade.test/')
})

test('software renderers are recognised by name', () => {
  for (const name of [
    SOFTWARE_GL.renderer,
    'ANGLE (Mesa, llvmpipe (LLVM 21.1.8, 256 bits), OpenGL 4.5)',
    'llvmpipe, or similar',
    'softpipe',
    'Software Rasterizer',
    'Apple Software Renderer',
    'ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0, D3D11)',
  ]) assert.equal(isSoftwareRenderer(name), true, name)
  for (const name of [
    INTEL_GL,
    'Intel(R) HD Graphics, or similar',
    'ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0, D3D11)',
    'ANGLE (AMD, AMD Radeon RX 6600 (RADV NAVI23), OpenGL 4.6)',
    'ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)',
    'Generic Renderer',
    '',
  ]) assert.equal(isSoftwareRenderer(name), false, name)
})

test('the state can be asked for at any time, also before the program is loaded and after a trap', () => {
  assert.deepEqual(readState({ state: () => '{"frames":3}' }), { frames: 3 })
  const notLoaded = { state: () => { throw new TypeError('wasm is undefined') } }
  assert.deepEqual(readState(notLoaded), { stateError: 'TypeError: wasm is undefined' })
  assert.deepEqual(readState({}), {}, 'a build without test hooks has no state')
})

test('the start limit counts only the time in which the page is visible', () => {
  mock.timers.enable({ apis: ['setInterval'] })
  try {
    let visible = false
    let expired = 0
    limitVisibleTime({ limitMs: 1000, isVisible: () => visible, expired: () => (expired += 1) })
    mock.timers.tick(10_000)
    assert.equal(expired, 0, 'a hidden tab draws no frames, so it cannot be late')
    visible = true
    mock.timers.tick(750)
    assert.equal(expired, 0)
    mock.timers.tick(500)
    assert.equal(expired, 1)
    mock.timers.tick(10_000)
    assert.equal(expired, 1, 'it fires once')
  } finally {
    mock.timers.reset()
  }
})

test('the start limit can be called off', () => {
  mock.timers.enable({ apis: ['setInterval'] })
  try {
    const stop = limitVisibleTime({ limitMs: 1000, isVisible: () => true, expired: () => assert.fail('called off') })
    mock.timers.tick(500)
    stop()
    mock.timers.tick(10_000)
  } finally {
    mock.timers.reset()
  }
})

test('the WebGPU probe tells a real adapter from a software one and survives every failure', async () => {
  const gpu = answer => ({ requestAdapter: answer })
  assert.deepEqual(await probeWebGpu(undefined, 50), { api: false, adapter: null })
  assert.deepEqual(await probeWebGpu(gpu(async () => null), 50), { api: true, adapter: null })

  const real = { info: { vendor: 'intel', architecture: 'gen-9', device: '', description: '', isFallbackAdapter: false } }
  assert.deepEqual(await probeWebGpu(gpu(async () => real), 50), {
    api: true, adapter: { vendor: 'intel', architecture: 'gen-9', device: '', description: '', software: false },
  })
  const swiftshader = { info: { vendor: 'google', architecture: 'swiftshader', isFallbackAdapter: true } }
  assert.equal((await probeWebGpu(gpu(async () => swiftshader), 50)).adapter.software, true)
  const olderBrowser = { isFallbackAdapter: true, info: {} }
  assert.equal((await probeWebGpu(gpu(async () => olderBrowser), 50)).adapter.software, true)
  const unmarked = { info: { vendor: 'mesa', architecture: '', description: 'llvmpipe (LLVM 21.1.8, 256 bits)' } }
  assert.equal((await probeWebGpu(gpu(async () => unmarked), 50)).adapter.software, true)

  const broken = await probeWebGpu(gpu(async () => { throw new Error('device removed') }), 50)
  assert.equal(broken.adapter, null)
  assert.match(broken.error, /device removed/)
  const silent = await probeWebGpu(gpu(() => new Promise(() => {})), 20)
  assert.equal(silent.adapter, null)
  assert.match(silent.error, /20 ms/)
})

test('the WebGPU probe asks for the adapter the engine will ask for', async () => {
  const asked = []
  await probeWebGpu({ requestAdapter: async options => (asked.push(options), null) }, 50)
  assert.deepEqual(asked, [{ powerPreference: 'high-performance' }])
})

/** A document whose canvases offer WebGL2 with this renderer; `slow` refuses contexts that must be fast. */
function documentWith({ renderer, slow = false, released = [] }) {
  const context = {
    RENDERER: 0x1f01,
    getParameter: name => (name === 0x9246 ? renderer : 'WebKit WebGL'),
    getExtension: name => {
      if (name === 'WEBGL_debug_renderer_info') return { UNMASKED_RENDERER_WEBGL: 0x9246 }
      if (name === 'WEBGL_lose_context') return { loseContext: () => released.push(renderer) }
      return null
    },
  }
  return {
    createElement: () => ({
      getContext: (kind, options) =>
        kind === 'webgl2' && renderer && !(slow && options?.failIfMajorPerformanceCaveat) ? context : null,
    }),
  }
}

test('the WebGL2 probe reports the renderer and gives its context back', () => {
  const released = []
  assert.deepEqual(probeWebGl2(documentWith({ renderer: INTEL_GL, released })), { renderer: INTEL_GL, software: false })
  assert.equal(released.length, 1)
  assert.equal(probeWebGl2(documentWith({ renderer: null })), null)
})

test('the WebGL2 probe believes the browser when it calls WebGL slow', () => {
  assert.deepEqual(probeWebGl2(documentWith({ renderer: SOFTWARE_GL.renderer })), SOFTWARE_GL)
  assert.deepEqual(probeWebGl2(documentWith({ renderer: 'Generic Renderer', slow: true })), {
    renderer: 'Generic Renderer', software: true,
  })
})
